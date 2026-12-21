//! Cached third-party API responses.
//!
//! Entries are keyed by provider + endpoint + normalised parameters and hold
//! the raw response body. Expired entries are ignored on read and purged on
//! startup or when the cache is cleared from Settings.

use crate::core::errors::Result;
use crate::persistence::Database;

impl Database {
    /// Returns the cached body for `key` when it has not expired.
    pub fn provider_cache_get(&self, key: &str, now: i64) -> Result<Option<String>> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT payload FROM provider_cache WHERE key = ?1 AND expires_at > ?2")?;
        let mut rows = stmt.query(rusqlite::params![key, now])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn provider_cache_put(
        &self,
        key: &str,
        provider: &str,
        payload: &str,
        fetched_at: i64,
        expires_at: i64,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO provider_cache(key, provider, payload, fetched_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(key) DO UPDATE SET
                provider = excluded.provider,
                payload = excluded.payload,
                fetched_at = excluded.fetched_at,
                expires_at = excluded.expires_at",
            rusqlite::params![key, provider, payload, fetched_at, expires_at],
        )?;
        Ok(())
    }

    /// Remove every cached response for one provider.
    pub fn provider_cache_clear_provider(&self, provider: &str) -> Result<usize> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM provider_cache WHERE provider = ?1", [provider])?)
    }

    /// Remove every cached response.
    pub fn provider_cache_clear_all(&self) -> Result<usize> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM provider_cache", [])?)
    }

    /// Remove entries that are no longer valid at `now`.
    pub fn provider_cache_purge_expired(&self, now: i64) -> Result<usize> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM provider_cache WHERE expires_at <= ?1", [now])?)
    }

    /// Number of unexpired cache entries, optionally for one provider.
    pub fn provider_cache_count(&self, provider: Option<&str>, now: i64) -> Result<usize> {
        let conn = self.lock()?;
        let count: i64 = match provider {
            Some(provider) => conn.query_row(
                "SELECT COUNT(*) FROM provider_cache WHERE provider = ?1 AND expires_at > ?2",
                rusqlite::params![provider, now],
                |row| row.get(0),
            )?,
            None => conn.query_row(
                "SELECT COUNT(*) FROM provider_cache WHERE expires_at > ?1",
                [now],
                |row| row.get(0),
            )?,
        };
        Ok(count.max(0) as usize)
    }
}
