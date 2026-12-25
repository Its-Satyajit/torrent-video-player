//! Ownership and filesystem safety tests for managed download cleanup.
//! Every test uses temporary directories and an isolated database.

use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use torrent_video_player::core::state::AppSettings;
use torrent_video_player::library::LibraryManager;
use torrent_video_player::persistence::Database;
use torrent_video_player::torrent::ownership::{
    DatabaseFileTracker, DeleteOutcome, FileFingerprint, ManagedFileTracker, delete_owned_file,
    verify_owned_file,
};

fn claim_file(
    db: &Arc<Database>,
    root: &std::path::Path,
    relative: &str,
    info_hash: &str,
    file_index: usize,
) -> PathBuf {
    let relative_path = std::path::Path::new(relative);
    let absolute = root.join(relative_path);
    if let Some(parent) = absolute.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    // Claim only when this process created the file (create_new).
    let file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&absolute)
        .unwrap();
    let fingerprint = FileFingerprint::of_file(&file).unwrap();
    drop(file);
    let canonical_root = std::fs::canonicalize(root).unwrap();
    let canonical_file = std::fs::canonicalize(&absolute).unwrap();
    let tracker = DatabaseFileTracker::new(Some(db.clone()));
    tracker.record_created(
        info_hash,
        file_index,
        &canonical_root,
        relative_path,
        &canonical_file,
        fingerprint,
    );
    canonical_file
}

fn record_for(
    db: &Database,
    info_hash: &str,
) -> torrent_video_player::persistence::managed_downloads::ManagedDownloadRecord {
    db.list_managed_downloads_for(info_hash)
        .unwrap()
        .into_iter()
        .next()
        .unwrap()
}

#[test]
fn app_created_file_is_claimed_and_safely_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Movie.2020.1080p.mkv", "hash-a", 0);
    assert!(path.is_file());
    let record = record_for(&db, "hash-a");
    assert!(record.ownership_verified);
    assert!(verify_owned_file(&record).is_ok());

    assert_eq!(delete_owned_file(&record), DeleteOutcome::Deleted);
    assert!(!path.exists());
    // The root directory stays (v1 never removes directories).
    assert!(tmp.path().exists());
}

#[test]
fn pre_existing_and_unowned_files_are_never_claimed_or_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = tmp.path().join("UserOwned.mkv");
    std::fs::write(&path, b"user data").unwrap();

    // A pre-existing file yields no ownership record; cleanup has nothing to act on.
    assert!(db.list_managed_downloads().unwrap().is_empty());
    assert!(path.exists());

    // Local media has no managed record at all.
    let local = tmp.path().join("LocalClip.mp4");
    std::fs::write(&local, b"local").unwrap();
    assert!(db.list_managed_downloads().unwrap().is_empty());
    assert!(local.exists());
}

#[test]
fn path_traversal_outside_managed_root_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let root = tmp.path().join("managed");
    std::fs::create_dir_all(&root).unwrap();
    let outside = tmp.path().join("outside.mkv");
    std::fs::write(&outside, b"outside").unwrap();

    let fine = claim_file(&db, &root, "inside.mkv", "hash-b", 0);
    let mut record = record_for(&db, "hash-b");
    // Forge a record that tries to escape the managed root.
    record.relative_path = "../outside.mkv".to_string();
    record.managed_file_path = outside.to_string_lossy().to_string();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(outside.exists());
    assert!(fine.exists());
}

#[test]
fn file_outside_managed_root_is_refused_even_with_absolute_record() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let root = tmp.path().join("managed");
    std::fs::create_dir_all(&root).unwrap();
    let inside = claim_file(&db, &root, "inside.mkv", "hash-c", 0);
    let other = tmp.path().join("other.mkv");
    std::fs::write(&other, b"other").unwrap();

    let mut record = record_for(&db, "hash-c");
    // Swapped managed path points elsewhere; relative path still says inside.
    record.managed_file_path = other.to_string_lossy().to_string();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(other.exists());
    assert!(inside.exists());
}

#[cfg(unix)]
#[test]
fn symlink_cannot_redirect_cleanup() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let root = tmp.path().join("managed");
    std::fs::create_dir_all(&root).unwrap();
    let target = tmp.path().join("victim.mkv");
    std::fs::write(&target, b"user file").unwrap();
    let link = root.join("link.mkv");
    symlink(&target, &link).unwrap();

    let _real = claim_file(&db, &root, "real.mkv", "hash-d", 0);
    let mut record = record_for(&db, "hash-d");
    // A trustworthy-looking record whose path is now a symlink.
    record.relative_path = "link.mkv".to_string();
    record.managed_file_path = link.to_string_lossy().to_string();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(target.exists());
    assert!(std::fs::symlink_metadata(&link).is_ok());
}

#[cfg(unix)]
#[test]
fn symlinked_parent_directory_is_refused() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let root = tmp.path().join("managed");
    std::fs::create_dir_all(&root).unwrap();
    let outside = tmp.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("Movie.mkv"), b"user").unwrap();
    symlink(&outside, root.join("linked")).unwrap();

    let inside = claim_file(&db, &root, "safe.mkv", "hash-e", 0);
    let mut record = record_for(&db, "hash-e");
    record.relative_path = "linked/Movie.mkv".to_string();
    record.managed_file_path = root.join("linked/Movie.mkv").to_string_lossy().to_string();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(outside.join("Movie.mkv").exists());
    assert!(inside.exists());
}

#[test]
fn fingerprint_mismatch_prevents_deletion() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Changed.mkv", "hash-f", 0);
    let record = record_for(&db, "hash-f");
    std::fs::write(
        &path,
        b"a different, larger payload written by someone else",
    )
    .unwrap();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(path.exists());
}

#[test]
fn replaced_file_with_stale_record_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Replaced.mkv", "hash-g", 0);
    let record = record_for(&db, "hash-g");
    let original_len = std::fs::metadata(&path).unwrap().len();
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, vec![0u8; original_len as usize]).unwrap();
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(path.exists());
}

#[test]
fn cleanup_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Twice.mkv", "hash-h", 0);
    let record = record_for(&db, "hash-h");
    assert_eq!(delete_owned_file(&record), DeleteOutcome::Deleted);
    assert!(!path.exists());
    assert_eq!(delete_owned_file(&record), DeleteOutcome::AlreadyMissing);
    assert!(!path.exists());
}

#[test]
fn unverified_record_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Unverified.mkv", "hash-i", 0);
    let mut record = record_for(&db, "hash-i");
    record.ownership_verified = false;
    assert!(matches!(
        delete_owned_file(&record),
        DeleteOutcome::Refused(_)
    ));
    assert!(path.exists());
}

#[test]
fn interrupted_cleanup_marker_survives_and_reads_back() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let path = claim_file(&db, tmp.path(), "Crash.mkv", "hash-j", 0);
    let record = record_for(&db, "hash-j");
    db.mark_managed_cleanup_started(record.id, 100).unwrap();
    let interrupted = db.list_interrupted_cleanups().unwrap();
    assert_eq!(interrupted.len(), 1);
    assert_eq!(interrupted[0].info_hash, "hash-j");
    // Restart-safe: file still present so recovery can verify and remove it.
    assert!(path.exists());
    assert!(verify_owned_file(&interrupted[0]).is_ok());
}

#[test]
fn keep_downloaded_files_defaults_off_and_persists_across_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("library.sqlite3");
    {
        let db = Arc::new(Database::open(&db_path).unwrap());
        assert!(db.schema_version().unwrap() >= 11);
        let library = LibraryManager::new(Some(db.clone()));
        let settings = library.load_settings();
        assert_eq!(settings, AppSettings::default());
        assert!(!settings.keep_downloaded_files, "default must be OFF");

        let mut updated = settings;
        updated.keep_downloaded_files = true;
        library.save_settings(&updated).unwrap();
    }
    // Re-open: the choice persisted through the existing settings table.
    {
        let db = Arc::new(Database::open(&db_path).unwrap());
        let library = LibraryManager::new(Some(db));
        let settings = library.load_settings();
        assert!(settings.keep_downloaded_files);
    }
}
