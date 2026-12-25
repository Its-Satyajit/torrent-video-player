use rusqlite::Connection;

/// Ordered migrations. Never edit an applied migration; append a new one.
const MIGRATIONS: &[&str] = &[
    // v1: initial schema
    r#"
CREATE TABLE IF NOT EXISTS torrents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    info_hash TEXT NOT NULL UNIQUE,
    source_reference TEXT NOT NULL,
    torrent_name TEXT NOT NULL,
    download_directory TEXT NOT NULL,
    status TEXT NOT NULL,
    selected_file INTEGER,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS torrent_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    torrent_id INTEGER NOT NULL REFERENCES torrents(id) ON DELETE CASCADE,
    file_index INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    selected INTEGER NOT NULL DEFAULT 0,
    is_video INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_torrent_files_torrent
    ON torrent_files(torrent_id);

CREATE TABLE IF NOT EXISTS playback_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    torrent_id TEXT,
    file_index INTEGER,
    title TEXT NOT NULL,
    source_path TEXT,
    position REAL NOT NULL DEFAULT 0,
    duration REAL NOT NULL DEFAULT 0,
    last_played_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_playback_history_torrent_file
    ON playback_history(torrent_id, file_index);
CREATE UNIQUE INDEX IF NOT EXISTS idx_playback_history_source
    ON playback_history(source_path);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
"#,
    // v2: SQLite requires conflict targets to match a non-partial unique index
    r#"
DROP INDEX IF EXISTS idx_playback_history_source;
CREATE UNIQUE INDEX idx_playback_history_source
    ON playback_history(source_path);
"#,
    // v3: per-download queue priority
    r#"
ALTER TABLE torrents ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
"#,
    // v4: resolved local path for torrent playback history fallback
    r#"
ALTER TABLE playback_history ADD COLUMN fallback_path TEXT;
"#,
    // v5: installed qBittorrent search plugins
    r#"
CREATE TABLE IF NOT EXISTS search_plugins (
    engine TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    site_url TEXT NOT NULL DEFAULT '',
    categories TEXT NOT NULL DEFAULT '',
    version TEXT,
    author TEXT,
    source_url TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    installed_at INTEGER NOT NULL,
    last_error TEXT
);
"#,
    // v6: cached metadata inspections and media-library items (classification,
    // subtitles, artwork)
    r#"
CREATE TABLE IF NOT EXISTS media_inspections (
    info_hash TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    total_size INTEGER NOT NULL,
    files_json TEXT NOT NULL,
    status TEXT NOT NULL,
    inspected_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_inspections_inspected
    ON media_inspections(inspected_at);

CREATE TABLE IF NOT EXISTS media_items (
    id TEXT PRIMARY KEY,
    info_hash TEXT NOT NULL,
    torrent_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_items_info_hash
    ON media_items(info_hash);
"#,
    // v7: per engine/category reliability scores that order the search queue
    r#"
CREATE TABLE IF NOT EXISTS engine_reliability (
    engine TEXT NOT NULL,
    category TEXT NOT NULL,
    score REAL NOT NULL,
    samples INTEGER NOT NULL,
    latency_ms INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (engine, category)
);
"#,
    // v8: which search plugin a torrent came from (NULL when added by hand)
    r#"
ALTER TABLE torrents ADD COLUMN source_engine TEXT;
"#,
    // v9: cached third-party API responses (metadata providers)
    r#"
CREATE TABLE IF NOT EXISTS provider_cache (
    key TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    payload TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_cache_provider
    ON provider_cache(provider);
CREATE INDEX IF NOT EXISTS idx_provider_cache_expires
    ON provider_cache(expires_at);
"#,
    // v10: plugin last-update timestamps and richer reliability breakdown
    r#"
ALTER TABLE search_plugins ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;
UPDATE search_plugins SET updated_at = installed_at WHERE updated_at = 0;
ALTER TABLE engine_reliability ADD COLUMN successes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE engine_reliability ADD COLUMN failures INTEGER NOT NULL DEFAULT 0;
ALTER TABLE engine_reliability ADD COLUMN timeouts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE engine_reliability ADD COLUMN last_latency_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE engine_reliability ADD COLUMN last_results INTEGER NOT NULL DEFAULT 0;
"#,
    // v11: explicit ownership records for files the app's torrent engine
    // created, plus cleanup bookkeeping. Only verified rows may be cleaned.
    r#"
CREATE TABLE IF NOT EXISTS managed_downloads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    info_hash TEXT NOT NULL,
    file_index INTEGER NOT NULL,
    managed_root TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    managed_file_path TEXT NOT NULL,
    file_size INTEGER,
    file_mtime_ns INTEGER,
    file_dev INTEGER,
    file_ino INTEGER,
    ownership_verified INTEGER NOT NULL DEFAULT 0,
    cleanup_started_at INTEGER,
    cleaned_at INTEGER,
    last_cleanup_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(info_hash, file_index)
);

CREATE INDEX IF NOT EXISTS idx_managed_downloads_info_hash
    ON managed_downloads(info_hash);
"#,
];

pub const LATEST_VERSION: i64 = MIGRATIONS.len() as i64;

pub fn run_migrations(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if current > LATEST_VERSION {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "database schema version {current} is newer than supported {LATEST_VERSION}"
        )));
    }
    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let version = (index + 1) as i64;
        if version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}
