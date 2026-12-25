use crate::torrent::files::safe_join;
use crate::torrent::ownership::{FileFingerprint, ManagedFileTracker};
use anyhow::{Context, bail};
use librqbit::storage::filesystem::{FilesystemStorageFactory, OurFileExt};
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};
use std::any::TypeId;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::IoSlice;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// Filesystem storage that opens torrent files lazily, only when the engine
/// actually reads/writes/verifies them. Unlike librqbit's default storage it
/// does not create or `set_len` every file in the torrent during add, so an
/// unselected entry never touches disk and a validation error or cancellation
/// has no filesystem side effects.
struct LazyFsInner {
    output_folder: PathBuf,
    info_hash: String,
    tracker: Option<Arc<dyn ManagedFileTracker>>,
    override_overwrite: bool,
    paths: RwLock<Vec<Option<PathBuf>>>,
    files: Mutex<HashMap<usize, Arc<File>>>,
}

struct LazyFilesystemStorage {
    inner: Arc<LazyFsInner>,
}

/// Factory wrapper passed through `AddTorrentOptions.storage_factory`.
#[derive(Clone)]
struct LazyFilesystemStorageFactory {
    output_folder: PathBuf,
    tracker: Option<Arc<dyn ManagedFileTracker>>,
}

impl LazyFilesystemStorageFactory {
    fn new(output_folder: PathBuf, tracker: Option<Arc<dyn ManagedFileTracker>>) -> Self {
        Self {
            output_folder,
            tracker,
        }
    }
}

pub fn boxed_lazy_fs_factory(
    output_folder: PathBuf,
    tracker: Option<Arc<dyn ManagedFileTracker>>,
) -> BoxStorageFactory {
    LazyFilesystemStorageFactory::new(output_folder, tracker).boxed()
}

impl LazyFsInner {
    fn relative_path(&self, file_id: usize) -> anyhow::Result<PathBuf> {
        let paths = self
            .paths
            .read()
            .map_err(|_| anyhow::anyhow!("storage path lock poisoned"))?;
        paths
            .get(file_id)
            .and_then(|p| p.clone())
            .with_context(|| format!("no such file index {file_id}"))
    }

    fn open_file(&self, file_id: usize, create: bool) -> anyhow::Result<Arc<File>> {
        let mut files = self
            .files
            .lock()
            .map_err(|_| anyhow::anyhow!("storage file lock poisoned"))?;
        if let Some(file) = files.get(&file_id) {
            return Ok(file.clone());
        }
        let relative = self.relative_path(file_id)?;
        let path = safe_join(&self.output_folder, &relative)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        if create {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("cannot create directory {}", parent.display()))?;
            }
            // Re-check after creating parents to avoid following a symlink
            // introduced since validation.
            let path = safe_join(&self.output_folder, &relative)
                .map_err(|e| anyhow::anyhow!(e.to_string()))?;
            // Ownership is claimed only when create_new succeeds atomically.
            // A pre-existing file (user-owned, legacy, or unverified) is
            // opened without overwriting and is never claimed.
            let created_now = match OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .open(&path)
            {
                Ok(file) => Some(Arc::new(file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => {
                    return Err(anyhow::anyhow!(
                        "error creating new file {}: {e}",
                        path.display()
                    ));
                }
            };
            let file = match created_now {
                Some(file) => {
                    if let Some(tracker) = &self.tracker {
                        let canonical_root = std::fs::canonicalize(&self.output_folder)
                            .unwrap_or_else(|_| self.output_folder.clone());
                        let canonical_file =
                            std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                        if let Some(fingerprint) = FileFingerprint::of_file(&file) {
                            tracker.record_created(
                                &self.info_hash,
                                file_id,
                                &canonical_root,
                                &relative,
                                &canonical_file,
                                fingerprint,
                            );
                        }
                    }
                    file
                }
                None => {
                    if self.override_overwrite {
                        Arc::new(
                            OpenOptions::new()
                                .read(true)
                                .write(true)
                                .open(&path)
                                .with_context(|| {
                                    format!("error opening {} in read/write mode", path.display())
                                })?,
                        )
                    } else {
                        return Err(anyhow::anyhow!(
                            "refusing to overwrite existing file {}",
                            path.display()
                        ));
                    }
                }
            };
            files.insert(file_id, file.clone());
            return Ok(file);
        }
        // Read path: never create files/directories. Missing files simply read
        // as errors, which librqbit's initial check treats as missing pieces.
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .with_context(|| format!("error opening {} for reading", path.display()))?;
        let file = Arc::new(file);
        files.insert(file_id, file.clone());
        Ok(file)
    }
}

impl StorageFactory for LazyFilesystemStorageFactory {
    type Storage = LazyFilesystemStorage;

    fn create(
        &self,
        shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<Self::Storage> {
        Ok(LazyFilesystemStorage {
            inner: Arc::new(LazyFsInner {
                output_folder: self.output_folder.clone(),
                info_hash: shared.info_hash.as_string(),
                tracker: self.tracker.clone(),
                // App torrents are re-added/resumed with the same paths; the
                // app validates every path before download starts.
                override_overwrite: true,
                paths: RwLock::new(Vec::new()),
                files: Mutex::new(HashMap::new()),
            }),
        })
    }

    fn is_type_id(&self, type_id: TypeId) -> bool {
        // librqbit's JSON resume persistence requires filesystem storage.
        // This storage has the same path/overwrite semantics and is serialized
        // identically (only_files + output_folder).
        type_id == TypeId::of::<FilesystemStorageFactory>() || type_id == TypeId::of::<Self>()
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

impl TorrentStorage for LazyFilesystemStorage {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        // Do not create directories or files here. Just record intended paths;
        // opening happens when the selected file is written or verified.
        let mut paths = self
            .inner
            .paths
            .write()
            .map_err(|_| anyhow::anyhow!("storage path lock poisoned"))?;
        *paths = metadata
            .file_infos
            .iter()
            .map(|fi| {
                if fi.attrs.padding {
                    None
                } else {
                    Some(fi.relative_filename.clone())
                }
            })
            .collect();
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        let file = self.inner.open_file(file_id, false)?;
        file.pread_exact(offset, buf)
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let file = self.inner.open_file(file_id, true)?;
        file.pwrite_all(offset, buf)
    }

    fn pwrite_all_vectored(
        &self,
        file_id: usize,
        offset: u64,
        bufs: [IoSlice<'_>; 2],
    ) -> anyhow::Result<usize> {
        let total = bufs[0].len() + bufs[1].len();
        if total == 0 {
            return Ok(0);
        }
        let file = self.inner.open_file(file_id, true)?;
        file.pwrite_all_vectored(offset, bufs)
    }

    fn remove_file(&self, file_id: usize, filename: &Path) -> anyhow::Result<()> {
        if let Ok(mut files) = self.inner.files.lock() {
            files.remove(&file_id);
        }
        let path = safe_join(&self.inner.output_folder, filename)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        if path.exists() {
            std::fs::remove_file(&path)
                .with_context(|| format!("error removing {}", path.display()))?;
        }
        Ok(())
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let full = self.inner.output_folder.join(path);
        if !full.is_dir() {
            bail!("cannot remove dir: {full:?} is not a directory")
        }
        if std::fs::read_dir(&full)?.count() == 0 {
            std::fs::remove_dir(&full).with_context(|| format!("error removing {full:?}"))?;
        }
        Ok(())
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        let file = self.inner.open_file(file_id, true)?;
        file.set_len(length)
            .with_context(|| format!("error setting file length for file index {file_id}"))?;
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(LazyFilesystemStorage {
            inner: self.inner.clone(),
        }))
    }
}
