use crate::core::errors::Result;
use crate::persistence::Database;

/// Persisted qBittorrent search plugin record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSearchPlugin {
    pub engine: String,
    pub name: String,
    pub site_url: String,
    /// Space-separated category list, as Nova reports it.
    pub categories: String,
    pub version: Option<String>,
    pub author: Option<String>,
    pub source_url: Option<String>,
    pub enabled: bool,
    pub installed_at: i64,
    /// Last time the plugin source file was installed or replaced.
    pub updated_at: i64,
    pub last_error: Option<String>,
}

impl Database {
    pub fn save_search_plugin(&self, plugin: &SavedSearchPlugin) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO search_plugins
                (engine, name, site_url, categories, version, author, source_url, enabled, installed_at, updated_at, last_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(engine) DO UPDATE SET
                name = excluded.name,
                site_url = excluded.site_url,
                categories = excluded.categories,
                version = excluded.version,
                author = excluded.author,
                source_url = excluded.source_url,
                enabled = excluded.enabled,
                updated_at = excluded.updated_at,
                last_error = excluded.last_error",
            rusqlite::params![
                plugin.engine,
                plugin.name,
                plugin.site_url,
                plugin.categories,
                plugin.version,
                plugin.author,
                plugin.source_url,
                plugin.enabled as i64,
                plugin.installed_at,
                plugin.updated_at,
                plugin.last_error,
            ],
        )?;
        Ok(())
    }

    pub fn list_search_plugins(&self) -> Result<Vec<SavedSearchPlugin>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT engine, name, site_url, categories, version, author, source_url,
                    enabled, installed_at, updated_at, last_error
             FROM search_plugins ORDER BY name COLLATE NOCASE, engine",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SavedSearchPlugin {
                engine: row.get(0)?,
                name: row.get(1)?,
                site_url: row.get(2)?,
                categories: row.get(3)?,
                version: row.get(4)?,
                author: row.get(5)?,
                source_url: row.get(6)?,
                enabled: row.get::<_, i64>(7)? != 0,
                installed_at: row.get(8)?,
                updated_at: row.get(9)?,
                last_error: row.get(10)?,
            })
        })?;
        let mut plugins = Vec::new();
        for row in rows {
            plugins.push(row?);
        }
        Ok(plugins)
    }

    pub fn delete_search_plugin(&self, engine: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM search_plugins WHERE engine = ?1", [engine])?;
        Ok(())
    }

    pub fn set_search_plugin_enabled(&self, engine: &str, enabled: bool) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE search_plugins SET enabled = ?2 WHERE engine = ?1",
            rusqlite::params![engine, enabled as i64],
        )?;
        Ok(())
    }
}
