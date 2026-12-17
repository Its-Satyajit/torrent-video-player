use crate::core::errors::{AppError, Result};
use std::future::Future;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};
use tokio::sync::Mutex;
use tokio::task::spawn_blocking;
use tokio_util::sync::CancellationToken;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Application-level abstraction over a seekable video byte source.
pub trait VideoSource: Send + Sync {
    fn open(&self) -> BoxFuture<'_, Result<()>>;
    fn read_at(&self, offset: u64, length: usize) -> BoxFuture<'_, Result<Vec<u8>>>;
    fn size(&self) -> BoxFuture<'_, Result<u64>>;
    fn close(&self) -> BoxFuture<'_, Result<()>>;
}

/// Local filesystem source (used by tests and as a reference implementation).
pub struct LocalFileSource {
    path: PathBuf,
    size: u64,
}

impl LocalFileSource {
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let meta = std::fs::metadata(&path)?;
        if !meta.is_file() {
            return Err(AppError::InvalidInput(format!(
                "not a file: {}",
                path.display()
            )));
        }
        Ok(Self {
            path,
            size: meta.len(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl VideoSource for LocalFileSource {
    fn open(&self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async {
            let meta = tokio::fs::metadata(&self.path).await?;
            if !meta.is_file() {
                return Err(AppError::InvalidInput(format!(
                    "not a file: {}",
                    self.path.display()
                )));
            }
            Ok(())
        })
    }

    fn read_at(&self, offset: u64, length: usize) -> BoxFuture<'_, Result<Vec<u8>>> {
        let path = self.path.clone();
        let size = self.size;
        Box::pin(async move {
            if offset > size {
                return Ok(Vec::new());
            }
            let max_len = (size - offset).min(length as u64) as usize;
            if max_len == 0 {
                return Ok(Vec::new());
            }
            spawn_blocking(move || -> Result<Vec<u8>> {
                use std::io::{Read, Seek};
                let mut file = std::fs::File::open(&path)?;
                file.seek(SeekFrom::Start(offset))?;
                let mut buf = vec![0u8; max_len];
                let mut filled = 0;
                while filled < max_len {
                    let n = file.read(&mut buf[filled..])?;
                    if n == 0 {
                        break;
                    }
                    filled += n;
                }
                buf.truncate(filled);
                Ok(buf)
            })
            .await
            .map_err(|e| AppError::Io(format!("read task failed: {e}")))?
        })
    }

    fn size(&self) -> BoxFuture<'_, Result<u64>> {
        let path = self.path.clone();
        Box::pin(async move {
            let meta = tokio::fs::metadata(&path).await?;
            Ok(meta.len())
        })
    }

    fn close(&self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

/// Torrent file source backed by librqbit's `FileStream`.
///
/// The stream is kept behind an async mutex and every `read_at` seeks to the
/// requested offset. Missing pieces are waited for by librqbit's file stream;
/// cancellation is applied by the adapter (`blocking_read`).
pub struct TorrentVideoSource<S> {
    inner: Mutex<Option<S>>,
    len: u64,
    label: String,
}

impl<S> TorrentVideoSource<S>
where
    S: AsyncRead + AsyncSeek + Send + Unpin,
{
    pub fn new(stream: S, len: u64, label: impl Into<String>) -> Self {
        Self {
            inner: Mutex::new(Some(stream)),
            len,
            label: label.into(),
        }
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

impl<S> VideoSource for TorrentVideoSource<S>
where
    S: AsyncRead + AsyncSeek + Send + Unpin,
{
    fn open(&self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let guard = self.inner.lock().await;
            if guard.is_none() {
                return Err(AppError::Cancelled);
            }
            Ok(())
        })
    }

    fn read_at(&self, offset: u64, length: usize) -> BoxFuture<'_, Result<Vec<u8>>> {
        Box::pin(async move {
            if offset >= self.len {
                return Ok(Vec::new());
            }
            let want = ((self.len - offset).min(length as u64)) as usize;
            if want == 0 {
                return Ok(Vec::new());
            }
            let mut guard = self.inner.lock().await;
            let stream = guard.as_mut().ok_or(AppError::Cancelled)?;
            stream
                .seek(SeekFrom::Start(offset))
                .await
                .map_err(|e| AppError::Torrent(format!("stream seek failed: {e}")))?;
            let mut buf = vec![0u8; want];
            let mut filled = 0;
            while filled < want {
                let n = stream
                    .read(&mut buf[filled..])
                    .await
                    .map_err(|e| AppError::Torrent(format!("stream read failed: {e}")))?;
                if n == 0 {
                    break;
                }
                filled += n;
            }
            buf.truncate(filled);
            Ok(buf)
        })
    }

    fn size(&self) -> BoxFuture<'_, Result<u64>> {
        Box::pin(async move { Ok(self.len) })
    }

    fn close(&self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let mut guard = self.inner.lock().await;
            *guard = None;
            Ok(())
        })
    }
}

/// Maximum bytes served by one mpv read callback invocation. Short reads are
/// allowed by libmpv and keep buffer memory bounded.
pub const MAX_BLOCKING_READ: usize = 1024 * 1024;

/// Block on a `VideoSource::read_at` from a non-Tokio thread (libmpv's demux
/// thread), interruptible by cancellation. Never call this from the GPUI or a
/// Tokio worker thread.
pub fn blocking_read(
    source: &Arc<dyn VideoSource>,
    runtime: &tokio::runtime::Handle,
    offset: u64,
    length: usize,
    cancel: &CancellationToken,
) -> Result<Vec<u8>> {
    let length = length.min(MAX_BLOCKING_READ);
    let source = source.clone();
    let cancel_inner = cancel.clone();
    runtime.block_on(async move {
        tokio::select! {
            biased;
            _ = cancel_inner.cancelled() => Err(AppError::Cancelled),
            result = source.read_at(offset, length) => result,
        }
    })
}

/// Blocking helper for protocol `size`/`close` callbacks.
pub fn blocking_close(
    source: &Arc<dyn VideoSource>,
    runtime: &tokio::runtime::Handle,
) {
    let source = source.clone();
    runtime.block_on(async move {
        let _ = source.close().await;
    });
}
