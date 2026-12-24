use crate::core::errors::{AppError, Result};
use crate::streaming::stream::{VideoSource, blocking_read};
use libmpv_sys as sys;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

pub const PROTOCOL_NAME: &str = "tvs";

struct StreamEntry {
    source: Arc<dyn VideoSource>,
    size: u64,
    runtime: Handle,
}

/// Registry mapping unpredictable per-stream tokens to `VideoSource`s.
pub struct StreamRegistry {
    entries: Mutex<HashMap<String, StreamEntry>>,
    counter: AtomicU64,
}

impl Default for StreamRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamRegistry {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            counter: AtomicU64::new(1),
        }
    }

    pub fn register(&self, source: Arc<dyn VideoSource>, size: u64, runtime: Handle) -> String {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let token = random_token(n);
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(
                token.clone(),
                StreamEntry {
                    source,
                    size,
                    runtime,
                },
            );
        }
        token
    }

    pub fn unregister(&self, token: &str) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.remove(token);
        }
    }

    pub fn contains(&self, token: &str) -> bool {
        self.entries
            .lock()
            .map(|entries| entries.contains_key(token))
            .unwrap_or(false)
    }

    pub fn uri_for_token(token: &str) -> String {
        format!("{PROTOCOL_NAME}://{token}")
    }

    fn get(&self, token: &str) -> Option<(Arc<dyn VideoSource>, u64, Handle)> {
        let entries = self.entries.lock().ok()?;
        entries
            .get(token)
            .map(|e| (e.source.clone(), e.size, e.runtime.clone()))
    }
}

/// Ownership guard for the raw registry pointer passed to libmpv.
pub struct StreamProtocolGuard {
    registry_ptr: *const StreamRegistry,
}

impl Drop for StreamProtocolGuard {
    fn drop(&mut self) {
        if !self.registry_ptr.is_null() {
            unsafe {
                drop(Arc::from_raw(self.registry_ptr));
            }
            self.registry_ptr = std::ptr::null();
        }
    }
}

/// Token derived from per-process OS-seeded `RandomState` keys plus the
/// registration counter, so it is not predictable from pid/time alone.
fn random_token(counter: u64) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::with_capacity(32);
    for round in 0..2u64 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u64(counter);
        hasher.write_u64(round);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.write_u128(nanos);
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

struct StreamCookie {
    source: Arc<dyn VideoSource>,
    size: u64,
    runtime: Handle,
    position: AtomicU64,
    cancelled: CancellationToken,
}

/// Register the `tvs://` custom protocol on an mpv instance.
///
/// # Safety
/// `ctx` must be a valid `mpv_handle` created by `mpv_create`, and must not be
/// destroyed before the returned guard.
pub unsafe fn register_stream_protocol(
    ctx: *mut sys::mpv_handle,
    registry: Arc<StreamRegistry>,
) -> Result<StreamProtocolGuard> {
    let registry_ptr = Arc::into_raw(registry);
    let protocol = CString::new(PROTOCOL_NAME).map_err(|e| AppError::Player(e.to_string()))?;
    let rc = unsafe {
        sys::mpv_stream_cb_add_ro(
            ctx,
            protocol.as_ptr(),
            registry_ptr as *mut c_void,
            Some(open_callback),
        )
    };
    if rc < 0 {
        unsafe {
            drop(Arc::from_raw(registry_ptr));
        }
        let err = unsafe { CStr::from_ptr(sys::mpv_error_string(rc)) };
        return Err(AppError::Player(format!(
            "failed to register stream protocol: {}",
            err.to_string_lossy()
        )));
    }
    Ok(StreamProtocolGuard { registry_ptr })
}

unsafe extern "C" fn open_callback(
    user_data: *mut c_void,
    uri: *mut c_char,
    info: *mut sys::mpv_stream_cb_info,
) -> std::os::raw::c_int {
    if user_data.is_null() || uri.is_null() || info.is_null() {
        return sys::mpv_error_MPV_ERROR_LOADING_FAILED;
    }
    let registry = unsafe { &*(user_data as *const StreamRegistry) };
    let uri = unsafe { CStr::from_ptr(uri) }.to_string_lossy();
    let Some(rest) = uri
        .strip_prefix("tvs://")
        .or_else(|| uri.strip_prefix("tvs:"))
    else {
        return sys::mpv_error_MPV_ERROR_LOADING_FAILED;
    };
    let token = rest
        .trim_start_matches('/')
        .split(['?', '#', '/'])
        .next()
        .unwrap_or("");
    let Some((source, size, runtime)) = registry.get(token) else {
        return sys::mpv_error_MPV_ERROR_LOADING_FAILED;
    };
    let cookie = Box::new(StreamCookie {
        source,
        size,
        runtime,
        position: AtomicU64::new(0),
        cancelled: CancellationToken::new(),
    });
    unsafe {
        (*info).cookie = Box::into_raw(cookie) as *mut c_void;
        (*info).read_fn = Some(read_callback);
        (*info).seek_fn = Some(seek_callback);
        (*info).size_fn = Some(size_callback);
        (*info).close_fn = Some(close_callback);
        (*info).cancel_fn = Some(cancel_callback);
    }
    0
}

unsafe extern "C" fn read_callback(cookie: *mut c_void, buf: *mut c_char, nbytes: u64) -> i64 {
    if cookie.is_null() || buf.is_null() || nbytes == 0 {
        return 0;
    }
    let cookie = unsafe { &*(cookie as *const StreamCookie) };
    if cookie.cancelled.is_cancelled() {
        return -1;
    }
    let offset = cookie.position.load(Ordering::SeqCst);
    if offset >= cookie.size {
        return 0;
    }
    let want = (nbytes as usize).min(crate::streaming::stream::MAX_BLOCKING_READ);
    match blocking_read(
        &cookie.source,
        &cookie.runtime,
        offset,
        want,
        &cookie.cancelled,
    ) {
        Ok(bytes) => {
            if bytes.is_empty() {
                return 0;
            }
            let n = bytes.len();
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf as *mut u8, n);
            }
            cookie.position.store(offset + n as u64, Ordering::SeqCst);
            n as i64
        }
        Err(_) => -1,
    }
}

unsafe extern "C" fn seek_callback(cookie: *mut c_void, offset: i64) -> i64 {
    if cookie.is_null() || offset < 0 {
        return sys::mpv_error_MPV_ERROR_GENERIC as i64;
    }
    let cookie = unsafe { &*(cookie as *const StreamCookie) };
    let offset = offset as u64;
    if offset > cookie.size {
        return sys::mpv_error_MPV_ERROR_GENERIC as i64;
    }
    cookie.position.store(offset, Ordering::SeqCst);
    offset as i64
}

unsafe extern "C" fn size_callback(cookie: *mut c_void) -> i64 {
    if cookie.is_null() {
        return sys::mpv_error_MPV_ERROR_UNSUPPORTED as i64;
    }
    let cookie = unsafe { &*(cookie as *const StreamCookie) };
    cookie.size.min(i64::MAX as u64) as i64
}

unsafe extern "C" fn close_callback(cookie: *mut c_void) {
    if cookie.is_null() {
        return;
    }
    let cookie = unsafe { Box::from_raw(cookie as *mut StreamCookie) };
    cookie.cancelled.cancel();
    // Never block mpv's stream thread waiting for an in-flight read that may
    // be stalled on missing torrent pieces: spawn the close on the runtime so
    // switching videos cannot wedge the next load.
    let source = cookie.source.clone();
    let runtime = cookie.runtime.clone();
    runtime.spawn(async move {
        let _ = source.close().await;
    });
}

unsafe extern "C" fn cancel_callback(cookie: *mut c_void) {
    if cookie.is_null() {
        return;
    }
    let cookie = unsafe { &*(cookie as *const StreamCookie) };
    cookie.cancelled.cancel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unique_and_prefixed() {
        let reg = StreamRegistry::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.bin");
        std::fs::write(&path, b"hello").unwrap();
        let source: Arc<dyn VideoSource> =
            Arc::new(crate::streaming::stream::LocalFileSource::new(&path).unwrap());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let a = reg.register(source.clone(), 5, rt.handle().clone());
        let b = reg.register(source, 5, rt.handle().clone());
        assert_ne!(a, b);
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!a.contains(&std::process::id().to_string()));
        assert!(StreamRegistry::uri_for_token(&a).starts_with("tvs://"));
        assert!(reg.get(&a).is_some());
        reg.unregister(&a);
        assert!(reg.get(&a).is_none());
    }

    struct HangingCloseSource;

    impl VideoSource for HangingCloseSource {
        fn open(&self) -> crate::streaming::stream::BoxFuture<'_, crate::core::errors::Result<()>> {
            Box::pin(async { Ok(()) })
        }
        fn read_at(
            &self,
            _offset: u64,
            _length: usize,
        ) -> crate::streaming::stream::BoxFuture<'_, crate::core::errors::Result<Vec<u8>>> {
            Box::pin(async { Ok(Vec::new()) })
        }
        fn size(
            &self,
        ) -> crate::streaming::stream::BoxFuture<'_, crate::core::errors::Result<u64>> {
            Box::pin(async { Ok(0) })
        }
        fn close(
            &self,
        ) -> crate::streaming::stream::BoxFuture<'_, crate::core::errors::Result<()>> {
            Box::pin(async {
                std::future::pending::<()>().await;
                Ok(())
            })
        }
    }

    #[test]
    fn close_callback_does_not_block_on_a_stalled_stream() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let cookie = Box::new(StreamCookie {
            source: Arc::new(HangingCloseSource),
            size: 10,
            runtime: rt.handle().clone(),
            position: AtomicU64::new(0),
            cancelled: CancellationToken::new(),
        });
        let raw = Box::into_raw(cookie) as *mut c_void;
        // If close waited on the pending source close, this would hang.
        unsafe { close_callback(raw) };
    }
}
