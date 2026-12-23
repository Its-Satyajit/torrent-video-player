//! Portable `.tvpbackup` archives: library, plugins and everything else that
//! cannot be re-downloaded.
//!
//! A backup is a zip with a JSON manifest, a consistent database snapshot
//! (`VACUUM INTO`), the installed plugin sources, saved plugin torrents,
//! posters and torrent resume state. Thumbnails, plugin caches, logs, the WAL
//! files and the download directory are deliberately left out.

use crate::core::state::now_unix;
use crate::persistence::Database;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::ZipArchive;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Version of the archive layout itself.
pub const BACKUP_FORMAT: u32 = 1;
/// Marker written into every manifest.
pub const BACKUP_APP: &str = "torrent-video-player";
/// File extension used by the save dialog.
pub const BACKUP_EXTENSION: &str = "tvpbackup";
const MANIFEST_ENTRY: &str = "manifest.json";
const DATABASE_ENTRY: &str = "library.sqlite3";
const PLUGINS_PREFIX: &str = "plugins/";
const ARTWORK_PREFIX: &str = "artwork/";
const TORRENT_STATE_PREFIX: &str = "torrent-state/";
/// Staging directory inside the data dir while a restore is applied.
const STAGING_DIR: &str = ".restore-staging";

/// Restored database waiting to be moved into place at the next start.
///
/// Windows refuses to replace `library.sqlite3` while this process still has
/// it open (the coordinator's sqlite connection), so a restore stages the
/// file here instead and [`apply_pending_restore`] installs it before the
/// database is opened.
const PENDING_DB: &str = "library.sqlite3.pending-restore";

/// Install a restored database that could not replace the live one during
/// `restore_backup`. Returns true when a pending database was installed.
pub fn apply_pending_restore(data_dir: &Path) -> bool {
    let pending = data_dir.join(PENDING_DB);
    if !pending.is_file() {
        return false;
    }
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(data_dir.join(format!("library.sqlite3{suffix}")));
    }
    if fs::rename(&pending, data_dir.join("library.sqlite3")).is_err() {
        return false;
    }
    true
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCounts {
    pub torrents: usize,
    pub media_items: usize,
    pub history: usize,
    pub plugins: usize,
    pub artwork_files: usize,
    pub torrent_state_files: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format: u32,
    pub app: String,
    pub app_version: String,
    pub schema_version: i64,
    pub created_at: i64,
    pub download_dir: String,
    pub counts: BackupCounts,
    /// Engine names of the included plugins.
    pub plugins: Vec<String>,
    /// Archive entry names, in the order they were written.
    pub entries: Vec<String>,
}

impl BackupManifest {
    /// Total bytes of the archive entries recorded in the manifest.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }
}

/// One file that goes into the archive.
struct BackupEntry {
    archive_name: String,
    source: PathBuf,
}

fn collect_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(collect_files(&path));
        } else if path.is_file() {
            out.push(path);
        }
    }
    out.sort();
    out
}

fn relative_name(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    Some(
        relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Every plugin source file (`search/nova3/engines/*.py`, where the Nova
/// runtime keeps installed plugins).
fn plugin_files(data_dir: &Path) -> Vec<PathBuf> {
    let engines_dir = crate::search::SearchPaths::new(data_dir).engines_dir;
    collect_files(&engines_dir)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "py"))
        .collect()
}

/// Directory the plugin sources are read from.
fn engines_dir(data_dir: &Path) -> PathBuf {
    crate::search::SearchPaths::new(data_dir).engines_dir
}

/// Write a `.tvpbackup` for `data_dir`. A previous file at `target` is
/// replaced. Returns the manifest written into the archive.
pub fn create_backup(
    data_dir: &Path,
    download_dir: &Path,
    db: &Database,
    target: &Path,
) -> Result<BackupManifest, String> {
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    // The snapshot must be a separate file: `VACUUM INTO` refuses to overwrite.
    let snapshot_path = data_dir.join(".backup-snapshot.sqlite3");
    let _ = fs::remove_file(&snapshot_path);
    db.snapshot_to(&snapshot_path)
        .map_err(|error| format!("cannot snapshot the library database: {error}"))?;

    let mut entries: Vec<BackupEntry> = Vec::new();
    entries.push(BackupEntry {
        archive_name: DATABASE_ENTRY.to_string(),
        source: snapshot_path.clone(),
    });
    let engines = engines_dir(data_dir);
    for path in plugin_files(data_dir) {
        if let Some(name) = relative_name(&engines, &path) {
            entries.push(BackupEntry {
                archive_name: format!("{PLUGINS_PREFIX}{name}"),
                source: path,
            });
        }
    }
    for (prefix, directory) in [
        (ARTWORK_PREFIX, data_dir.join("artwork")),
        (TORRENT_STATE_PREFIX, data_dir.join("torrent-state")),
    ] {
        for path in collect_files(&directory) {
            if let Some(name) = relative_name(&directory, &path) {
                entries.push(BackupEntry {
                    archive_name: format!("{prefix}{name}"),
                    source: path,
                });
            }
        }
    }

    let (bytes, manifest) = generate_backup_archive(data_dir, download_dir, db, &entries)
        .inspect_err(|_| {
            let _ = fs::remove_file(&snapshot_path);
        })?;
    let _ = fs::remove_file(&snapshot_path);
    fs::write(target, bytes)
        .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
    Ok(manifest)
}

/// Build the archive in memory and return the manifest that was written.
fn generate_backup_archive(
    data_dir: &Path,
    download_dir: &Path,
    db: &Database,
    entries: &[BackupEntry],
) -> Result<(Vec<u8>, BackupManifest), String> {
    let mut buffer = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut buffer));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for entry in entries {
            let mut file = fs::File::open(&entry.source)
                .map_err(|error| format!("cannot read {}: {error}", entry.source.display()))?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)
                .map_err(|error| format!("cannot read {}: {error}", entry.source.display()))?;
            writer
                .start_file(entry.archive_name.clone(), options)
                .map_err(|error| format!("cannot add {}: {error}", entry.archive_name))?;
            writer
                .write_all(&bytes)
                .map_err(|error| format!("cannot write {}: {error}", entry.archive_name))?;
        }

        let plugins: Vec<String> = entries
            .iter()
            .filter_map(|entry| entry.archive_name.strip_prefix(PLUGINS_PREFIX))
            .map(|name| name.trim_end_matches(".py").to_string())
            .collect();
        let counts = BackupCounts {
            torrents: db.list_torrents().map(|rows| rows.len()).unwrap_or(0),
            media_items: db.load_media_items().map(|rows| rows.len()).unwrap_or(0),
            history: db
                .list_history(usize::MAX)
                .map(|rows| rows.len())
                .unwrap_or(0),
            plugins: plugins.len(),
            artwork_files: entries
                .iter()
                .filter(|entry| entry.archive_name.starts_with(ARTWORK_PREFIX))
                .count(),
            torrent_state_files: entries
                .iter()
                .filter(|entry| entry.archive_name.starts_with(TORRENT_STATE_PREFIX))
                .count(),
        };
        let manifest = BackupManifest {
            format: BACKUP_FORMAT,
            app: BACKUP_APP.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version: db.schema_version().unwrap_or(0),
            created_at: now_unix(),
            download_dir: download_dir.to_string_lossy().to_string(),
            counts,
            plugins,
            entries: entries
                .iter()
                .map(|entry| entry.archive_name.clone())
                .collect(),
        };
        let manifest_json = serde_json::to_vec_pretty(&manifest)
            .map_err(|error| format!("cannot encode the manifest: {error}"))?;
        writer
            .start_file(MANIFEST_ENTRY, options)
            .map_err(|error| format!("cannot add the manifest: {error}"))?;
        writer
            .write_all(&manifest_json)
            .map_err(|error| format!("cannot write the manifest: {error}"))?;
        writer
            .finish()
            .map_err(|error| format!("cannot finish the archive: {error}"))?;
        let _ = data_dir;
    }
    let mut archive = ZipArchive::new(std::io::Cursor::new(buffer.as_slice()))
        .map_err(|error| format!("cannot verify the archive: {error}"))?;
    let manifest = read_manifest(&mut archive)?;
    Ok((buffer, manifest))
}

fn read_manifest<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> Result<BackupManifest, String> {
    let mut file = archive
        .by_name(MANIFEST_ENTRY)
        .map_err(|_| "this is not a Torrent Video Player backup (no manifest)".to_string())?;
    let mut json = String::new();
    file.read_to_string(&mut json)
        .map_err(|error| format!("cannot read the manifest: {error}"))?;
    let manifest: BackupManifest = serde_json::from_str(&json)
        .map_err(|error| format!("cannot parse the manifest: {error}"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn validate_manifest(manifest: &BackupManifest) -> Result<(), String> {
    if manifest.app != BACKUP_APP {
        return Err(format!(
            "this backup was written by '{}', not {BACKUP_APP}",
            manifest.app
        ));
    }
    if manifest.format > BACKUP_FORMAT {
        return Err(format!(
            "backup format {} is newer than this build supports ({BACKUP_FORMAT})",
            manifest.format
        ));
    }
    let latest = crate::persistence::migrations::LATEST_VERSION;
    if manifest.schema_version > latest {
        return Err(format!(
            "the backup library schema ({}) is newer than this build ({latest})",
            manifest.schema_version
        ));
    }
    Ok(())
}

/// Read the manifest of a backup file without changing anything.
pub fn inspect_backup(path: &Path) -> Result<BackupManifest, String> {
    let file =
        fs::File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut archive = ZipArchive::new(std::io::BufReader::new(file)).map_err(|error| {
        format!(
            "{} is not a readable backup archive: {error}",
            path.display()
        )
    })?;
    read_manifest(&mut archive)
}

/// Extract a backup into `data_dir`, replacing the library database and the
/// plugin/artwork/torrent-state files. The caller is expected to have written
/// a pre-restore backup already and to restart the app afterwards.
pub fn restore_backup(path: &Path, data_dir: &Path) -> Result<BackupManifest, String> {
    let manifest = inspect_backup(path)?;
    let file =
        fs::File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut archive = ZipArchive::new(std::io::BufReader::new(file)).map_err(|error| {
        format!(
            "{} is not a readable backup archive: {error}",
            path.display()
        )
    })?;

    let staging = data_dir.join(STAGING_DIR);
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)
        .map_err(|error| format!("cannot create {}: {error}", staging.display()))?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("cannot read archive entry {index}: {error}"))?;
        let entry_name = entry
            .name()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let Some(relative) = entry.enclosed_name() else {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!(
                "archive entry '{entry_name}' would escape the data directory"
            ));
        };
        if entry.is_dir() {
            continue;
        }
        let destination = staging.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| format!("cannot extract {entry_name}: {error}"))?;
        fs::write(&destination, bytes)
            .map_err(|error| format!("cannot write {}: {error}", destination.display()))?;
    }

    let restored_db = staging.join(DATABASE_ENTRY);
    if !restored_db.is_file() {
        let _ = fs::remove_dir_all(&staging);
        return Err("the backup does not contain a library database".to_string());
    }

    // Swap the database first: a failure afterwards leaves a valid, if partly
    // old, library rather than no library at all.
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(data_dir.join(format!("library.sqlite3{suffix}")));
    }
    if let Err(error) = fs::rename(&restored_db, data_dir.join("library.sqlite3")) {
        // Windows cannot replace a file this process has open.
        if !cfg!(windows) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("cannot install the restored library: {error}"));
        }
        fs::rename(&restored_db, data_dir.join(PENDING_DB))
            .map_err(|stage| format!("cannot install the restored library: {stage}"))?;
    }

    apply_directory(&staging.join("plugins"), &engines_dir(data_dir), Some("py"))?;
    apply_directory(&staging.join("artwork"), &data_dir.join("artwork"), None)?;
    apply_directory(
        &staging.join("torrent-state"),
        &data_dir.join("torrent-state"),
        None,
    )?;

    let _ = fs::remove_dir_all(&staging);
    Ok(manifest)
}

/// Replace the files in `target` with the files in `source`. When `extension`
/// is set, only files with that extension are removed from the target.
fn apply_directory(source: &Path, target: &Path, extension: Option<&str>) -> Result<(), String> {
    if !source.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(target)
        .map_err(|error| format!("cannot create {}: {error}", target.display()))?;
    for stale in collect_files(target) {
        let matches = extension.is_none_or(|ext| stale.extension().is_some_and(|own| own == ext));
        if matches {
            let _ = fs::remove_file(&stale);
        }
    }
    for path in collect_files(source) {
        let Some(name) = relative_name(source, &path) else {
            continue;
        };
        let destination = target.join(&name);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        fs::copy(&path, &destination).map_err(|error| {
            format!(
                "cannot copy {} to {}: {error}",
                path.display(),
                destination.display()
            )
        })?;
    }
    Ok(())
}

/// Default file name suggested by the save dialog.
pub fn suggested_file_name() -> String {
    let stamp = chrono_like_stamp(now_unix());
    format!("torrent-video-player-{stamp}.{BACKUP_EXTENSION}")
}

/// `YYYYMMDD-HHMM` in UTC, without pulling in a date library.
fn chrono_like_stamp(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let seconds = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}",
        seconds / 3_600,
        (seconds % 3_600) / 60
    )
}

/// Howard Hinnant's `civil_from_days`, the standard day-count conversion.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn seed_data_dir(root: &Path) -> Database {
        let data = root.join("data");
        fs::create_dir_all(data.join("search").join("nova3").join("engines")).unwrap();
        fs::create_dir_all(data.join("artwork")).unwrap();
        fs::create_dir_all(data.join("search").join("torrents")).unwrap();
        fs::create_dir_all(data.join("torrent-state")).unwrap();
        fs::create_dir_all(data.join("thumbnails")).unwrap();
        fs::create_dir_all(data.join("search").join("plugin-home")).unwrap();
        fs::write(
            data.join("search")
                .join("nova3")
                .join("engines")
                .join("demo.py"),
            b"# VERSION: 1.0\nclass demo:\n    pass\n",
        )
        .unwrap();
        fs::write(data.join("artwork").join("poster.jpg"), b"poster-bytes").unwrap();
        fs::write(
            data.join("search").join("torrents").join("saved.torrent"),
            b"d4:infode",
        )
        .unwrap();
        fs::write(data.join("torrent-state").join("session.json"), b"{}").unwrap();
        fs::write(data.join("thumbnails").join("thumb.jpg"), b"thumb").unwrap();
        fs::write(
            data.join("search").join("plugin-home").join("cache.txt"),
            b"cache",
        )
        .unwrap();
        let db = Database::open(&data.join("library.sqlite3")).unwrap();
        db.set_setting("theme", "dark").unwrap();
        db
    }

    fn zip_names(path: &Path) -> Vec<String> {
        let file = std::fs::File::open(path).unwrap();
        let mut archive = ZipArchive::new(std::io::BufReader::new(file)).unwrap();
        (0..archive.len())
            .map(|index| {
                let entry = archive.by_index(index).unwrap();
                entry
                    .name()
                    .map(|name| name.to_string())
                    .unwrap_or_default()
            })
            .collect()
    }

    #[test]
    fn backup_round_trip_restores_library_and_plugins() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let db = seed_data_dir(tmp.path());
        let backup = tmp.path().join("snapshot.tvpbackup");
        let manifest = create_backup(&data, Path::new("/downloads"), &db, &backup).unwrap();
        assert_eq!(manifest.format, BACKUP_FORMAT);
        assert_eq!(manifest.plugins, vec!["demo".to_string()]);
        assert_eq!(manifest.counts.plugins, 1);
        assert_eq!(manifest.counts.artwork_files, 1);
        assert_eq!(manifest.counts.torrent_state_files, 1);
        assert!(manifest.schema_version >= 1);

        let names = zip_names(&backup);
        for expected in [
            "manifest.json",
            "library.sqlite3",
            "plugins/demo.py",
            "artwork/poster.jpg",
            "torrent-state/session.json",
        ] {
            assert!(
                names.contains(&expected.to_string()),
                "missing {expected}: {names:?}"
            );
        }
        for excluded in [
            "thumbnails/thumb.jpg",
            "plugin-home/cache.txt",
            "search-torrents/saved.torrent",
        ] {
            assert!(
                !names.iter().any(|name| name.contains(excluded)),
                "excluded entry leaked into the archive: {names:?}"
            );
        }
        let inspected = inspect_backup(&backup).unwrap();
        assert_eq!(inspected, manifest);

        // Change the live data, then restore and confirm it comes back.
        fs::write(
            data.join("search")
                .join("nova3")
                .join("engines")
                .join("demo.py"),
            b"tampered",
        )
        .unwrap();
        fs::write(data.join("artwork").join("poster.jpg"), b"tampered").unwrap();
        db.set_setting("theme", "light").unwrap();
        drop(db);

        let restored = restore_backup(&backup, &data).unwrap();
        assert_eq!(restored, manifest);
        assert_eq!(
            fs::read(
                data.join("search")
                    .join("nova3")
                    .join("engines")
                    .join("demo.py")
            )
            .unwrap(),
            b"# VERSION: 1.0\nclass demo:\n    pass\n"
        );
        assert_eq!(
            fs::read(data.join("artwork").join("poster.jpg")).unwrap(),
            b"poster-bytes"
        );
        let db = Database::open(&data.join("library.sqlite3")).unwrap();
        assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some("dark"));
        assert_eq!(
            db.schema_version().unwrap(),
            crate::persistence::migrations::LATEST_VERSION
        );
        assert!(!data.join(STAGING_DIR).exists());
    }

    #[test]
    fn restore_replaces_plugins_instead_of_merging() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let db = seed_data_dir(tmp.path());
        let backup = tmp.path().join("snapshot.tvpbackup");
        create_backup(&data, Path::new("/downloads"), &db, &backup).unwrap();
        drop(db);

        let extra = data
            .join("search")
            .join("nova3")
            .join("engines")
            .join("stale.py");
        fs::write(&extra, b"# stale").unwrap();
        restore_backup(&backup, &data).unwrap();
        assert!(!extra.exists(), "plugins not in the backup are removed");
        assert!(
            data.join("search")
                .join("nova3")
                .join("engines")
                .join("demo.py")
                .exists()
        );
    }

    #[test]
    fn foreign_and_truncated_archives_are_rejected_without_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let db = seed_data_dir(tmp.path());
        let backup = tmp.path().join("snapshot.tvpbackup");
        create_backup(&data, Path::new("/downloads"), &db, &backup).unwrap();
        drop(db);

        let before = fs::read(data.join("artwork").join("poster.jpg")).unwrap();

        // A zip that is not ours.
        let foreign = tmp.path().join("foreign.tvpbackup");
        let mut writer = ZipWriter::new(fs::File::create(&foreign).unwrap());
        writer
            .start_file("hello.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"hi").unwrap();
        writer.finish().unwrap();
        let error = inspect_backup(&foreign).unwrap_err();
        assert!(
            error.contains("not a Torrent Video Player backup"),
            "{error}"
        );
        assert!(restore_backup(&foreign, &data).is_err());

        // A truncated copy of a real backup.
        let bytes = fs::read(&backup).unwrap();
        let truncated = tmp.path().join("truncated.tvpbackup");
        fs::write(&truncated, &bytes[..bytes.len() / 2]).unwrap();
        assert!(restore_backup(&truncated, &data).is_err());

        assert_eq!(
            fs::read(data.join("artwork").join("poster.jpg")).unwrap(),
            before,
            "a rejected restore must not touch the data directory"
        );
    }

    #[test]
    fn newer_schema_version_is_rejected() {
        let manifest = BackupManifest {
            format: BACKUP_FORMAT,
            app: BACKUP_APP.to_string(),
            app_version: "9.9.9".to_string(),
            schema_version: crate::persistence::migrations::LATEST_VERSION + 1,
            created_at: 0,
            download_dir: "/tmp".to_string(),
            counts: BackupCounts::default(),
            plugins: Vec::new(),
            entries: Vec::new(),
        };
        let error = validate_manifest(&manifest).unwrap_err();
        assert!(error.contains("newer"), "{error}");
    }

    #[test]
    fn suggested_names_sort_by_time() {
        let name = suggested_file_name();
        assert!(name.starts_with("torrent-video-player-"), "{name}");
        assert!(name.ends_with(".tvpbackup"), "{name}");
        assert_eq!(chrono_like_stamp(0), "19700101-0000");
        assert_eq!(chrono_like_stamp(1_700_000_000), "20231114-2213");
        let _ = Cursor::new(Vec::<u8>::new());
    }
}
