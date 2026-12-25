//! Per-boot structured application lifecycle log.
//!
//! The log is a single file (`<data_dir>/app.log`) truncated on every boot so
//! it only contains the current session. Every entry has a UTC millisecond
//! timestamp, severity, component and optional correlation ID. Messages are
//! redacted, flattened to one line and flushed immediately so a crash or kill
//! still leaves the steps leading up to it on disk.

use crate::core::errors::redact_sensitive;
use serde::Serialize;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static LOG_FILE: Mutex<Option<File>> = Mutex::new(None);
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static NEXT_SCOPE_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CURRENT_CORRELATION_ID: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// One parsed lifecycle-log record returned by [`read_entries`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub severity: String,
    pub component: String,
    pub correlation_id: Option<String>,
    pub message: String,
}

/// Truncate the log file at `path` and make it the destination for [`log`].
pub fn init(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    {
        let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(file);
    }
    {
        let mut path_guard = LOG_PATH.lock().unwrap_or_else(|e| e.into_inner());
        *path_guard = Some(path.to_path_buf());
    }
    log(
        "boot",
        format!(
            "=== torrent-video-player {} starting (pid {}) log={} ===",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            path.display()
        ),
    );
    Ok(())
}

/// Path of the active lifecycle log, if [`init`] succeeded.
pub fn log_path() -> Option<PathBuf> {
    LOG_PATH.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Assign a correlation ID for all log calls made inside `f` on this thread.
///
/// This keeps commands, their immediate state transitions and bridge UI
/// actions grouped under one stable ID (`cmd-12`, `evt-3`, `ui-7`, ...).
pub fn with_scope<R>(prefix: &str, f: impl FnOnce() -> R) -> R {
    let id = format!("{prefix}-{}", NEXT_SCOPE_ID.fetch_add(1, Ordering::Relaxed));
    let previous = CURRENT_CORRELATION_ID.with(|cell| cell.borrow_mut().replace(id.clone()));
    let result = f();
    CURRENT_CORRELATION_ID.with(|cell| {
        *cell.borrow_mut() = previous;
    });
    result
}

fn current_correlation_id() -> Option<String> {
    CURRENT_CORRELATION_ID.with(|cell| cell.borrow().clone())
}

/// Append one lifecycle entry. No-op until [`init`] succeeds; newlines are
/// escaped and magnet/URL secrets are redacted.
pub fn log(component: &str, message: impl AsRef<str>) {
    let severity = match component {
        "error" | "panic" => "ERROR",
        _ => "INFO",
    };
    log_entry(severity, component, message.as_ref());
}

/// Append a structured entry with an explicit severity and optional
/// correlation ID. Prefer [`log`] inside [`with_scope`] unless an explicit
/// severity (for example `WARN` or `ERROR`) is needed.
pub fn log_with(severity: &str, component: &str, correlation_id: Option<&str>, message: &str) {
    let normalized = severity.to_ascii_uppercase();
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(file) = guard.as_mut() else {
        return;
    };
    let redacted = redact_sensitive(message);
    let single_line = redacted.replace('\r', "").replace('\n', "\\n");
    let cid = correlation_id
        .map(str::to_string)
        .or_else(current_correlation_id)
        .unwrap_or_else(|| "-".to_string());
    let _ = writeln!(
        file,
        "[{}] [{}] [{}] [cid={}] {}",
        format_timestamp(),
        normalized,
        component,
        cid,
        single_line
    );
    let _ = file.flush();
}

fn log_entry(severity: &str, component: &str, message: &str) {
    log_with(severity, component, None, message);
}

/// Read parsed entries from the current lifecycle log, newest last.
pub fn read_entries() -> Vec<LogEntry> {
    let Some(path) = log_path() else {
        return Vec::new();
    };
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    content.lines().filter_map(parse_line).collect()
}

/// Parse one structured log line produced by [`log_with`].
pub fn parse_line(line: &str) -> Option<LogEntry> {
    fn take_bracket(input: &str) -> Option<(&str, &str)> {
        let rest = input.strip_prefix('[')?;
        let (value, rest) = rest.split_once(']')?;
        Some((value, rest.strip_prefix(' ').unwrap_or(rest)))
    }

    let (timestamp, rest) = take_bracket(line)?;
    let (severity, rest) = take_bracket(rest)?;
    let (component, rest) = take_bracket(rest)?;
    let (cid_field, message) = take_bracket(rest)?;
    let correlation_id = cid_field
        .strip_prefix("cid=")
        .filter(|value| *value != "-")
        .map(str::to_string);
    Some(LogEntry {
        timestamp: timestamp.to_string(),
        severity: severity.to_string(),
        component: component.to_string(),
        correlation_id,
        message: message.to_string(),
    })
}

fn format_timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let secs = elapsed.as_secs() as i64;
    let millis = elapsed.subsec_millis();
    let date = crate::core::state::format_date(secs);
    let second_of_day = secs.rem_euclid(86_400);
    format!(
        "{date}T{:02}:{:02}:{:02}.{millis:03}Z",
        second_of_day / 3600,
        (second_of_day % 3600) / 60,
        second_of_day % 60
    )
}

#[cfg(test)]
fn close_for_test() {
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = None;
    let mut path_guard = LOG_PATH.lock().unwrap_or_else(|e| e.into_inner());
    *path_guard = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn logs_redacted_single_line_and_truncates_on_reboot() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("app.log");
        init(&path).unwrap();
        log(
            "test",
            "first line\nmagnet:?xt=urn:btih:abc&tr=https://tracker.example/announce?passkey=secret https://user:pass@example.com/a.torrent?token=secret",
        );
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("[INFO] [boot] [cid=-]"));
        assert!(content.contains("[test] [cid=-] first line\\n"));
        assert!(content.contains("magnet:<redacted>"));
        assert!(!content.contains("passkey"));
        assert!(!content.contains("user:pass"));
        assert!(!content.contains("token=secret"));

        init(&path).unwrap();
        log("test", "second boot marker");
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(!content.contains("first line"));
        assert!(content.contains("second boot marker"));
        close_for_test();
    }

    #[test]
    fn scoped_entries_are_structured_and_parsed() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("app.log");
        init(&path).unwrap();
        with_scope("cmd", || {
            log("command", "click magnet:?xt=urn:btih:secret");
            log_with("WARN", "test", None, "heads up");
        });
        log("panic", "boom\nsecond line");
        // The logger is process-wide, so tests running in parallel append their
        // own boot, command and panic entries to this file too; keep only the
        // four entries this test wrote.
        let entries: Vec<_> = read_entries()
            .into_iter()
            .filter(|entry| {
                entry.component == "boot"
                    || entry.message.starts_with("click magnet:")
                    || entry.message == "heads up"
                    || entry.message.starts_with("boom")
            })
            .collect();
        assert_eq!(entries.len(), 4, "entries: {entries:#?}");
        assert_eq!(entries[0].component, "boot");
        assert_eq!(entries[1].component, "command");
        assert_eq!(entries[1].severity, "INFO");
        let cid = entries[1].correlation_id.clone().expect("scope cid");
        assert!(cid.starts_with("cmd-"));
        assert_eq!(entries[2].correlation_id.as_deref(), Some(cid.as_str()));
        assert_eq!(entries[2].severity, "WARN");
        assert_eq!(entries[3].severity, "ERROR");
        assert_eq!(entries[3].message, "boom\\nsecond line");
        assert!(entries[1].message.contains("magnet:<redacted>"));
        assert!(!entries[1].message.contains("secret"));
        assert!(entries[0].timestamp.ends_with('Z'));
        close_for_test();
    }
}
