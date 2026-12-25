//! Ownership records for files created by the app's torrent engine and the
//! verification used immediately before automatic cleanup.
//!
//! Safety rule: a file may only be removed when there is a verified ownership
//! record, the path is still inside that record's managed root without
//! symlinks, and the file on disk still has the recorded fingerprint.

use crate::core::errors::{AppError, Result};
use crate::core::state::now_unix;
use crate::persistence::Database;
use crate::persistence::managed_downloads::ManagedDownloadRecord;
use crate::torrent::files::{safe_join, validate_relative_path};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub size: u64,
    pub mtime_ns: i64,
    pub dev: u64,
    pub ino: u64,
}

impl FileFingerprint {
    pub fn from_metadata(meta: &Metadata) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Self {
                size: meta.len(),
                mtime_ns: meta
                    .mtime()
                    .saturating_mul(1_000_000_000)
                    .saturating_add(meta.mtime_nsec()),
                dev: meta.dev(),
                ino: meta.ino(),
            }
        }
        #[cfg(not(unix))]
        {
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
                .unwrap_or(0);
            Self {
                size: meta.len(),
                mtime_ns,
                dev: 0,
                ino: 0,
            }
        }
    }

    pub fn of_file(file: &std::fs::File) -> Option<Self> {
        file.metadata().ok().map(|m| Self::from_metadata(&m))
    }
}

/// Implemented by the coordinator-owned persistence layer so the torrent
/// storage can record ownership at the exact moment it creates a file.
pub trait ManagedFileTracker: Send + Sync {
    fn record_created(
        &self,
        info_hash: &str,
        file_index: usize,
        managed_root: &Path,
        relative_path: &Path,
        absolute_path: &Path,
        fingerprint: FileFingerprint,
    );
}

/// SQLite-backed tracker. Does nothing when persistence is unavailable.
pub struct DatabaseFileTracker {
    db: Option<Arc<Database>>,
}

impl DatabaseFileTracker {
    pub fn new(db: Option<Arc<Database>>) -> Self {
        Self { db }
    }
}

impl ManagedFileTracker for DatabaseFileTracker {
    fn record_created(
        &self,
        info_hash: &str,
        file_index: usize,
        managed_root: &Path,
        relative_path: &Path,
        absolute_path: &Path,
        fingerprint: FileFingerprint,
    ) {
        let Some(db) = &self.db else {
            return;
        };
        let now = now_unix();
        if let Err(e) = db.record_managed_download_created(
            info_hash,
            file_index,
            &managed_root.to_string_lossy(),
            &relative_path.to_string_lossy(),
            &absolute_path.to_string_lossy(),
            fingerprint.size,
            fingerprint.mtime_ns,
            fingerprint.dev,
            fingerprint.ino,
            now,
        ) {
            tracing::warn!(%e, "could not record managed download ownership");
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteOutcome {
    /// The file is already gone; nothing was removed.
    AlreadyMissing,
    /// The verified owned file was deleted.
    Deleted,
    /// Ownership could not be proven, so the file was preserved.
    Refused(String),
    /// The filesystem refused the delete; the record must be kept.
    Failed(String),
}

/// Verify that `record` still authorizes deleting exactly one regular file.
/// Returns the resolved path on success. Any ambiguity refuses deletion.
pub fn verify_owned_file(record: &ManagedDownloadRecord) -> std::result::Result<PathBuf, String> {
    if !record.ownership_verified {
        return Err("ownership record is not verified".into());
    }
    if record.cleaned_at.is_some() {
        return Err("ownership record is already cleaned".into());
    }
    let root_raw = Path::new(&record.managed_root);
    if record.managed_root.trim().is_empty() || !root_raw.is_absolute() {
        return Err("managed root is not an absolute path".into());
    }
    let relative = Path::new(&record.relative_path);
    validate_relative_path(relative).map_err(|e| format!("invalid managed relative path: {e}"))?;
    let root = std::fs::canonicalize(root_raw)
        .map_err(|e| format!("managed root cannot be resolved: {e}"))?;
    let expected =
        safe_join(&root, relative).map_err(|e| format!("managed path is unsafe: {e}"))?;
    let meta = match std::fs::symlink_metadata(&expected) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(expected);
        }
        Err(e) => return Err(format!("cannot inspect managed file: {e}")),
    };
    if meta.file_type().is_symlink() {
        return Err("managed path is a symlink".into());
    }
    if !meta.is_file() {
        return Err("managed path is not a regular file".into());
    }
    // If the record stores an absolute path it must still resolve to the exact
    // path derived from root + relative path (relocation/replacement is not
    // silently accepted).
    let stored = Path::new(&record.managed_file_path);
    if !stored.as_os_str().is_empty() {
        let stored_canonical = std::fs::canonicalize(stored)
            .map_err(|e| format!("recorded path cannot be resolved: {e}"))?;
        if stored_canonical != expected {
            return Err("recorded path no longer matches managed root".into());
        }
        if !stored_canonical.starts_with(&root) {
            return Err("managed file escaped its managed root".into());
        }
    }
    let fingerprint = FileFingerprint::from_metadata(&meta);
    let size_ok = record.file_size == Some(fingerprint.size);
    let mtime_ok = record.file_mtime_ns == Some(fingerprint.mtime_ns);
    let identity_ok = match (record.file_dev, record.file_ino) {
        (Some(dev), Some(ino)) => dev == fingerprint.dev && ino == fingerprint.ino,
        _ => false,
    };
    if !(size_ok && mtime_ok && identity_ok) {
        return Err("file fingerprint does not match the ownership record".into());
    }
    Ok(expected)
}

/// Delete a single ownership-verified file, non-recursively. Never touches
/// directories and never follows symlinks.
pub fn delete_owned_file(record: &ManagedDownloadRecord) -> DeleteOutcome {
    // Check existence first so a missing file is an idempotent success even
    // when the fingerprint would no longer match (there is nothing to delete).
    let root = Path::new(&record.managed_root);
    let relative = Path::new(&record.relative_path);
    if let Ok(canonical_root) = std::fs::canonicalize(root)
        && let Ok(expected) = safe_join(&canonical_root, relative)
        && matches!(
            std::fs::symlink_metadata(&expected),
            Err(ref e) if e.kind() == std::io::ErrorKind::NotFound
        )
    {
        return DeleteOutcome::AlreadyMissing;
    }
    let path = match verify_owned_file(record) {
        Ok(path) => path,
        Err(reason) => return DeleteOutcome::Refused(reason),
    };
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DeleteOutcome::AlreadyMissing,
        Err(e) => DeleteOutcome::Failed(e.to_string()),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            DeleteOutcome::Refused("managed path is no longer a regular file".into())
        }
        Ok(_) => match std::fs::remove_file(&path) {
            Ok(()) => DeleteOutcome::Deleted,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => DeleteOutcome::AlreadyMissing,
            Err(e) => DeleteOutcome::Failed(e.to_string()),
        },
    }
}

/// Best-effort `safe_join` error conversion for callers that only need a bool.
pub fn path_is_inside_root(root: &Path, relative: &Path) -> Result<bool> {
    let canonical_root = std::fs::canonicalize(root)
        .map_err(|e| AppError::Io(format!("cannot resolve managed root: {e}")))?;
    let path = safe_join(&canonical_root, relative)?;
    Ok(path.starts_with(&canonical_root))
}
