//! `SearchPluginManager`: installs and runs qBittorrent Nova 3 search plugins.
//!
//! Plugins are third-party Python code. Installing from a URL or path only
//! *copies bytes* — nothing is executed until the caller passes the user's
//! explicit trust confirmation (see `docs/SEARCH_PLUGINS.md`). Every Nova run
//! goes through [`crate::search::nova`] with its own process, timeout,
//! cancellation flag, private working directory and scrubbed environment.

use crate::core::events::AppEvent;
use crate::core::state::now_unix;
use crate::persistence::Database;
use crate::persistence::search_plugins::SavedSearchPlugin;
use crate::search::nova::{self, Limits, PythonRuntime, Workspace};
use crate::search::plugin::{
    EngineCapability, engine_supports_category, parse_capabilities, parse_engine_names,
    parse_header, validate_engine_name,
};
use crate::search::results::{SearchResult, dedupe_results, parse_results};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// Maximum size of a plugin source file or a URL-fetched plugin body.
pub const MAX_PLUGIN_BYTES: u64 = 1024 * 1024;
/// Maximum size of a torrent downloaded through a plugin handler.
pub const MAX_DOWNLOADED_TORRENT_BYTES: u64 = 5 * 1024 * 1024;

pub const DEFAULT_SEARCH_TIMEOUT: Duration = Duration::from_secs(45);
pub const DEFAULT_CONTROL_TIMEOUT: Duration = Duration::from_secs(20);
pub const DEFAULT_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// An installed plugin, merged from the database, the file system and the
/// Nova capabilities output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledPlugin {
    pub engine: String,
    pub name: String,
    pub site_url: String,
    pub categories: Vec<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub source_url: Option<String>,
    pub enabled: bool,
    pub installed_at: i64,
    /// Set when Nova could not import the plugin, or when the runtime is
    /// missing; `None` means the plugin loaded cleanly.
    pub last_error: Option<String>,
}

impl InstalledPlugin {
    fn to_saved(&self) -> SavedSearchPlugin {
        SavedSearchPlugin {
            engine: self.engine.clone(),
            name: self.name.clone(),
            site_url: self.site_url.clone(),
            categories: self.categories.join(" "),
            version: self.version.clone(),
            author: self.author.clone(),
            source_url: self.source_url.clone(),
            enabled: self.enabled,
            installed_at: self.installed_at,
            last_error: self.last_error.clone(),
        }
    }

    fn from_saved(saved: &SavedSearchPlugin) -> Self {
        Self {
            engine: saved.engine.clone(),
            name: saved.name.clone(),
            site_url: saved.site_url.clone(),
            categories: saved
                .categories
                .split_whitespace()
                .map(|c| c.to_string())
                .collect(),
            version: saved.version.clone(),
            author: saved.author.clone(),
            source_url: saved.source_url.clone(),
            enabled: saved.enabled,
            installed_at: saved.installed_at,
            last_error: saved.last_error.clone(),
        }
    }
}

/// What to search for.
#[derive(Clone, Debug)]
pub struct SearchRequest {
    pub query: String,
    /// One of [`crate::search::plugin::CATEGORIES`].
    pub category: String,
    /// Engines to run; empty means "every enabled engine".
    pub engines: Vec<String>,
}

/// Per-engine outcome reported alongside the merged results.
#[derive(Clone, Debug, Default)]
pub struct EngineReport {
    pub engine: String,
    pub engine_name: String,
    /// Error text for a failed engine run (plugin exception, timeout, ...).
    pub error: Option<String>,
    pub result_count: usize,
    pub malformed: usize,
    pub elapsed_ms: u64,
}

/// Filesystem layout of the search feature.
#[derive(Clone, Debug)]
pub struct SearchPaths {
    pub root: PathBuf,
    pub nova_dir: PathBuf,
    pub engines_dir: PathBuf,
    pub work_dir: PathBuf,
    /// Persistent, application-owned `$HOME` for plugin processes (caches and
    /// per-plugin data live here instead of the user's real home).
    pub plugin_home: PathBuf,
    pub torrents_dir: PathBuf,
}

impl SearchPaths {
    pub fn new(data_dir: &Path) -> Self {
        let root = data_dir.join("search");
        let nova_dir = root.join("nova3");
        Self {
            engines_dir: nova_dir.join("engines"),
            work_dir: root.join("work"),
            plugin_home: root.join("plugin-home"),
            torrents_dir: root.join("torrents"),
            nova_dir,
            root,
        }
    }
}

pub struct SearchPluginManager {
    paths: SearchPaths,
    db: Option<Arc<Database>>,
    python: std::result::Result<PythonRuntime, String>,
    runtime_error: Option<String>,
    plugins: Vec<InstalledPlugin>,
    search_timeout: Duration,
    control_timeout: Duration,
    download_timeout: Duration,
}

impl SearchPluginManager {
    /// Prepare the runtime, detect Python and load installed plugins. Cheap:
    /// it never runs plugin code (that happens in `refresh`).
    pub fn new(data_dir: &Path, db: Option<Arc<Database>>) -> Self {
        let paths = SearchPaths::new(data_dir);
        let runtime_error = nova::materialize_runtime(&paths.nova_dir).err();
        // Plugins resolve caches through `Path.home()`; give them a standard
        // XDG layout inside our own directory.
        for sub in [".local/share", ".cache"] {
            let _ = std::fs::create_dir_all(paths.plugin_home.join(sub));
        }
        let python = match &runtime_error {
            Some(error) => Err(error.clone()),
            None => nova::detect_python(),
        };
        let mut manager = Self {
            paths,
            db,
            python,
            runtime_error,
            plugins: Vec::new(),
            search_timeout: DEFAULT_SEARCH_TIMEOUT,
            control_timeout: DEFAULT_CONTROL_TIMEOUT,
            download_timeout: DEFAULT_DOWNLOAD_TIMEOUT,
        };
        manager.reload_from_disk();
        manager
    }

    /// Override timeouts (used by tests to keep the suite fast).
    pub fn set_timeouts(&mut self, search: Duration, control: Duration, download: Duration) {
        self.search_timeout = search;
        self.control_timeout = control;
        self.download_timeout = download;
    }

    pub fn paths(&self) -> &SearchPaths {
        &self.paths
    }

    pub fn python(&self) -> std::result::Result<&PythonRuntime, &str> {
        self.python.as_ref().map_err(|e| e.as_str())
    }

    pub fn runtime_error(&self) -> Option<&str> {
        self.runtime_error.as_deref()
    }

    pub fn plugins(&self) -> &[InstalledPlugin] {
        &self.plugins
    }

    /// Reload the plugin list from the database and the engines directory
    /// without running anything.
    pub fn reload_from_disk(&mut self) {
        let saved = self
            .db
            .as_ref()
            .and_then(|db| db.list_search_plugins().ok())
            .unwrap_or_default();
        let mut by_engine: HashMap<String, InstalledPlugin> = saved
            .iter()
            .map(|s| (s.engine.clone(), InstalledPlugin::from_saved(s)))
            .collect();
        let on_disk = self.engine_files();
        for engine in &on_disk {
            by_engine
                .entry(engine.clone())
                .or_insert_with(|| InstalledPlugin {
                    engine: engine.clone(),
                    name: engine.clone(),
                    site_url: String::new(),
                    categories: Vec::new(),
                    version: self.header_of(engine).version,
                    author: self.header_of(engine).author,
                    source_url: None,
                    enabled: true,
                    installed_at: now_unix(),
                    last_error: None,
                });
        }
        let mut plugins: Vec<InstalledPlugin> = by_engine
            .into_values()
            .filter(|plugin| on_disk.contains(&plugin.engine))
            .collect();
        plugins.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then(a.engine.cmp(&b.engine))
        });
        self.plugins = plugins;
    }

    fn engine_files(&self) -> Vec<String> {
        let mut engines = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.paths.engines_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("py") {
                    continue;
                }
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                    && validate_engine_name(stem).is_ok()
                {
                    engines.push(stem.to_string());
                }
            }
        }
        engines.sort();
        engines
    }

    fn header_of(&self, engine: &str) -> crate::search::plugin::PluginHeader {
        std::fs::read_to_string(self.paths.engines_dir.join(format!("{engine}.py")))
            .map(|source| parse_header(&source))
            .unwrap_or_default()
    }

    fn work_subdir(&self, prefix: &str, id: u64) -> PathBuf {
        self.paths.work_dir.join(format!("{prefix}-{id}"))
    }

    fn workspace<'a>(&'a self, workdir: &'a Path) -> Workspace<'a> {
        Workspace {
            workdir,
            home: &self.paths.plugin_home,
        }
    }

    /// Ask Nova for importable engines and capabilities, then record the
    /// metadata (and any load errors) on every installed plugin.
    pub fn refresh(&mut self) -> Vec<InstalledPlugin> {
        let Ok(python) = self.python.clone() else {
            return self.plugins.clone();
        };
        let workdir = self.work_subdir("caps", now_unix() as u64);
        let limits = Limits::new(self.control_timeout);
        let names_outcome = nova::run_nova(
            &python.path,
            &self.paths.nova_dir,
            "nova2.py",
            &["--capabilities".into(), "--names".into()],
            self.workspace(&workdir),
            limits,
            None,
        );
        let names: Vec<String> = names_outcome
            .as_ref()
            .map(|o| parse_engine_names(&o.stdout))
            .unwrap_or_default();
        let caps_outcome = nova::run_nova(
            &python.path,
            &self.paths.nova_dir,
            "nova2.py",
            &["--capabilities".into()],
            self.workspace(&workdir),
            limits,
            None,
        );
        let capabilities: HashMap<String, EngineCapability> = caps_outcome
            .as_ref()
            .map(|o| parse_capabilities(&o.stdout))
            .unwrap_or_default()
            .into_iter()
            .map(|cap| (cap.engine.clone(), cap))
            .collect();
        let _ = std::fs::remove_dir_all(&workdir);

        let mut updated = Vec::with_capacity(self.plugins.len());
        for plugin in &self.plugins {
            let mut plugin = plugin.clone();
            if names.iter().any(|name| name == &plugin.engine) {
                plugin.last_error = None;
                if let Some(cap) = capabilities.get(&plugin.engine) {
                    if !cap.name.is_empty() {
                        plugin.name = cap.name.clone();
                    }
                    plugin.site_url = cap.url.clone();
                    plugin.categories = cap.categories.clone();
                }
            } else {
                plugin.last_error = Some(self.diagnose_import(&python, &plugin.engine));
            }
            if let Some(db) = &self.db {
                let _ = db.save_search_plugin(&plugin.to_saved());
            }
            updated.push(plugin);
        }
        self.plugins = updated;
        self.plugins.clone()
    }

    /// Capture the import error for a plugin Nova refused to import. Nova's
    /// `import_engine()` swallows the exception, so this is the only way to
    /// show the user *why* a plugin failed to load.
    fn diagnose_import(&self, python: &PythonRuntime, engine: &str) -> String {
        let workdir = self.work_subdir("diag", now_unix() as u64);
        let code = "import sys, importlib; sys.path.append(sys.argv[1]); \
                    module = importlib.import_module('engines.' + sys.argv[2]); \
                    getattr(module, sys.argv[2])";
        let args = vec![
            self.paths.nova_dir.to_string_lossy().to_string(),
            engine.to_string(),
        ];
        let outcome = nova::run_python_code(
            &python.path,
            code,
            &args,
            self.workspace(&workdir),
            Limits::new(self.control_timeout),
            None,
        );
        let _ = std::fs::remove_dir_all(&workdir);
        match outcome {
            Ok(outcome) if !outcome.success() => {
                let text = outcome.stderr.trim();
                if text.is_empty() {
                    format!(
                        "Nova could not import the plugin (exit code {:?})",
                        outcome.exit_code.unwrap_or(-1)
                    )
                } else {
                    error_tail(text)
                }
            }
            Ok(_) => "Nova could not import the plugin".to_string(),
            Err(error) => error,
        }
    }

    fn upsert_plugin(&mut self, plugin: InstalledPlugin) {
        if let Some(db) = &self.db {
            let _ = db.save_search_plugin(&plugin.to_saved());
        }
        match self
            .plugins
            .iter_mut()
            .find(|existing| existing.engine == plugin.engine)
        {
            Some(existing) => *existing = plugin,
            None => self.plugins.push(plugin),
        }
        self.plugins.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then(a.engine.cmp(&b.engine))
        });
    }

    /// Install (or update) a plugin from a local file.
    ///
    /// The caller must already have the user's explicit trust confirmation:
    /// this writes the file into `engines/` and runs Nova's capabilities
    /// check, which imports (executes) the plugin module.
    pub fn install_file(
        &mut self,
        source_path: &Path,
        source_url: Option<String>,
    ) -> std::result::Result<InstalledPlugin, String> {
        let python = self
            .python
            .clone()
            .map_err(|error| format!("search runtime unavailable: {error}"))?;
        let file_name = source_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "plugin path has no file name".to_string())?;
        let lower = file_name.to_ascii_lowercase();
        if lower.ends_with(".zip") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            return Err(
                "packaged plugin archives are not supported: extract the archive and install the \
                 .py plugin file inside it"
                    .into(),
            );
        }
        if !lower.ends_with(".py") {
            return Err(format!(
                "'{file_name}' is not a qBittorrent search plugin: expected a .py file"
            ));
        }
        let engine = file_name.trim_end_matches(".py").to_string();
        validate_engine_name(&engine)?;
        let metadata = std::fs::metadata(source_path)
            .map_err(|e| format!("cannot read {}: {e}", source_path.display()))?;
        if !metadata.is_file() {
            return Err(format!("{} is not a file", source_path.display()));
        }
        if metadata.len() == 0 {
            return Err(format!("{} is empty", source_path.display()));
        }
        if metadata.len() > MAX_PLUGIN_BYTES {
            return Err(format!(
                "plugin file is too large ({} bytes, max {MAX_PLUGIN_BYTES})",
                metadata.len()
            ));
        }
        let source = std::fs::read(source_path)
            .map_err(|e| format!("cannot read {}: {e}", source_path.display()))?;
        let header = parse_header(&String::from_utf8_lossy(&source));
        self.install_source(&engine, &source, header, source_url, &python)
    }

    fn install_source(
        &mut self,
        engine: &str,
        source: &[u8],
        header: crate::search::plugin::PluginHeader,
        source_url: Option<String>,
        python: &PythonRuntime,
    ) -> std::result::Result<InstalledPlugin, String> {
        let target = self.paths.engines_dir.join(format!("{engine}.py"));
        let previous = std::fs::read(&target).ok();
        std::fs::write(&target, source)
            .map_err(|e| format!("cannot write {}: {e}", target.display()))?;

        // Nova's own import check: `--capabilities --names` lists exactly the
        // engines Nova's `import_engine()` could import.
        let workdir = self.work_subdir("install", now_unix() as u64);
        let limits = Limits::new(self.control_timeout);
        let names_outcome = nova::run_nova(
            &python.path,
            &self.paths.nova_dir,
            "nova2.py",
            &["--capabilities".into(), "--names".into()],
            self.workspace(&workdir),
            limits,
            None,
        );
        let importable = names_outcome
            .as_ref()
            .map(|outcome| {
                parse_engine_names(&outcome.stdout)
                    .iter()
                    .any(|name| name == engine)
            })
            .unwrap_or(false);
        if !importable {
            let error = self.diagnose_import(python, engine);
            let _ = std::fs::remove_dir_all(&workdir);
            match previous {
                Some(bytes) => {
                    let _ = std::fs::write(&target, bytes);
                }
                None => {
                    let _ = std::fs::remove_file(&target);
                }
            }
            return Err(format!("plugin failed to load: {error}"));
        }

        // Metadata from Nova's capabilities XML.
        let caps_outcome = nova::run_nova(
            &python.path,
            &self.paths.nova_dir,
            "nova2.py",
            &["--capabilities".into()],
            self.workspace(&workdir),
            limits,
            None,
        );
        let _ = std::fs::remove_dir_all(&workdir);
        let capability = caps_outcome.as_ref().ok().and_then(|outcome| {
            parse_capabilities(&outcome.stdout)
                .into_iter()
                .find(|cap| cap.engine == engine)
        });
        let existing = self.plugins.iter().find(|p| p.engine == engine).cloned();
        let plugin = InstalledPlugin {
            engine: engine.to_string(),
            name: capability
                .as_ref()
                .filter(|cap| !cap.name.is_empty())
                .map(|cap| cap.name.clone())
                .unwrap_or_else(|| engine.to_string()),
            site_url: capability
                .as_ref()
                .map(|cap| cap.url.clone())
                .unwrap_or_default(),
            categories: capability.map(|cap| cap.categories).unwrap_or_default(),
            version: header.version,
            author: header.author,
            source_url: source_url.or_else(|| existing.as_ref().and_then(|p| p.source_url.clone())),
            enabled: existing.as_ref().map(|p| p.enabled).unwrap_or(true),
            installed_at: existing
                .as_ref()
                .map(|p| p.installed_at)
                .unwrap_or_else(now_unix),
            last_error: None,
        };
        self.upsert_plugin(plugin.clone());
        Ok(plugin)
    }

    /// Download a plugin source from an HTTP(S) URL and install it.
    ///
    /// Fetching never executes anything; installation runs the pod.
    pub fn install_url(&mut self, url: &str) -> std::result::Result<InstalledPlugin, String> {
        let parsed = url::Url::parse(url.trim()).map_err(|e| format!("invalid plugin URL: {e}"))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(format!(
                "unsupported plugin URL scheme: {} (use http or https)",
                parsed.scheme()
            ));
        }
        let bytes = fetch_url(&parsed, MAX_PLUGIN_BYTES)?;
        let file_name = parsed
            .path_segments()
            .and_then(|mut segments| segments.next_back())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| "plugin URL has no file name".to_string())?;
        let decoded = crate::search::results::percent_decode(file_name);
        let lower = decoded.to_ascii_lowercase();
        if !lower.ends_with(".py") {
            return Err(format!(
                "'{decoded}' is not a qBittorrent search plugin: expected a .py file"
            ));
        }
        let engine = decoded.trim_end_matches(".py").to_string();
        validate_engine_name(&engine)?;
        let header = parse_header(&String::from_utf8_lossy(&bytes));
        let python = self
            .python
            .clone()
            .map_err(|error| format!("search runtime unavailable: {error}"))?;
        self.install_source(
            &engine,
            &bytes,
            header,
            Some(url.trim().to_string()),
            &python,
        )
    }

    pub fn remove(&mut self, engine: &str) -> std::result::Result<(), String> {
        validate_engine_name(engine)?;
        let path = self.paths.engines_dir.join(format!("{engine}.py"));
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
        }
        if let Some(db) = &self.db {
            let _ = db.delete_search_plugin(engine);
        }
        self.plugins.retain(|plugin| plugin.engine != engine);
        Ok(())
    }

    pub fn set_enabled(&mut self, engine: &str, enabled: bool) -> std::result::Result<(), String> {
        let Some(plugin) = self.plugins.iter_mut().find(|p| p.engine == engine) else {
            return Err(format!("no installed plugin named '{engine}'"));
        };
        plugin.enabled = enabled;
        if let Some(db) = &self.db {
            let _ = db.set_search_plugin_enabled(engine, enabled);
        }
        Ok(())
    }

    /// Engines that should run for a request, with display names.
    pub fn resolve_engines(&self, request: &SearchRequest) -> Vec<(String, String)> {
        self.plugins
            .iter()
            .filter(|plugin| plugin.enabled && plugin.last_error.is_none())
            .filter(|plugin| engine_supports_category(&plugin.categories, &request.category))
            .filter(|plugin| {
                request.engines.is_empty() || request.engines.iter().any(|e| e == &plugin.engine)
            })
            .map(|plugin| (plugin.engine.clone(), plugin.name.clone()))
            .collect()
    }

    /// Run a search in the background: one Nova process per engine, all in
    /// parallel, merged and deduplicated into one `AppEvent::SearchFinished`.
    /// Returns immediately.
    pub fn search(
        &self,
        request: SearchRequest,
        request_id: u64,
        cancel: Arc<AtomicBool>,
        tx: Sender<AppEvent>,
    ) {
        let Ok(python) = self.python.clone() else {
            let reminder = self
                .python
                .clone()
                .err()
                .unwrap_or_else(|| "search runtime unavailable".into());
            let _ = tx.send(AppEvent::SearchFinished {
                request_id,
                results: Vec::new(),
                reports: vec![EngineReport {
                    engine: String::new(),
                    engine_name: "Search runtime".into(),
                    error: Some(reminder),
                    ..Default::default()
                }],
                elapsed_ms: 0,
                cancelled: false,
            });
            return;
        };
        let engines = self.resolve_engines(&request);
        let nova_dir = self.paths.nova_dir.clone();
        let work_root = self.paths.work_dir.clone();
        let plugin_home = self.paths.plugin_home.clone();
        let timeout = self.search_timeout;
        let query = request.query.clone();
        let category = request.category.clone();

        std::thread::spawn(move || {
            let started = Instant::now();
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            let engine_count = engines.len();
            for (engine, engine_name) in engines {
                let done_tx = done_tx.clone();
                let python = python.path.clone();
                let nova_dir = nova_dir.clone();
                let plugin_home = plugin_home.clone();
                let workdir = work_root.join(format!("search-{request_id}-{engine}"));
                let query = query.clone();
                let category = category.clone();
                let cancel = cancel.clone();
                std::thread::spawn(move || {
                    let outcome = nova::run_nova(
                        &python,
                        &nova_dir,
                        "nova2.py",
                        &[engine.clone(), category.clone(), query.clone()],
                        Workspace {
                            workdir: &workdir,
                            home: &plugin_home,
                        },
                        Limits::new(timeout),
                        Some(cancel.as_ref()),
                    );
                    let _ = std::fs::remove_dir_all(&workdir);
                    let (results, report) = match outcome {
                        Ok(outcome) => {
                            let mut report = EngineReport {
                                engine: engine.clone(),
                                engine_name: engine_name.clone(),
                                elapsed_ms: outcome.duration_ms,
                                ..Default::default()
                            };
                            if outcome.cancelled {
                                // A cancelled engine is not an error.
                                (Vec::new(), report)
                            } else if outcome.timed_out {
                                report.error =
                                    Some(format!("timed out after {}s", timeout.as_secs()));
                                (Vec::new(), report)
                            } else {
                                let (results, malformed) =
                                    parse_results(&outcome.stdout, &engine, &engine_name);
                                report.malformed = malformed;
                                report.result_count = results.len();
                                if outcome.exit_code != Some(0) {
                                    report.error = Some(error_from_outcome(&outcome));
                                    report.result_count = 0;
                                    (Vec::new(), report)
                                } else {
                                    (results, report)
                                }
                            }
                        }
                        Err(error) => (
                            Vec::new(),
                            EngineReport {
                                engine: engine.clone(),
                                engine_name: engine_name.clone(),
                                error: Some(error),
                                ..Default::default()
                            },
                        ),
                    };
                    let _ = done_tx.send((results, report));
                });
            }
            drop(done_tx);

            let mut results: Vec<SearchResult> = Vec::new();
            let mut reports: Vec<EngineReport> = Vec::new();
            for _ in 0..engine_count {
                match done_rx.recv() {
                    Ok((mut engine_results, report)) => {
                        results.append(&mut engine_results);
                        reports.push(report);
                    }
                    Err(_) => break,
                }
            }
            reports.sort_by(|a, b| a.engine.cmp(&b.engine));
            let cancelled = cancel.load(Ordering::Relaxed);
            // Highest seed count first; unknown seed counts sink to the end.
            results.sort_by_key(|result| std::cmp::Reverse(result.seeds));
            let results = dedupe_results(results);
            let _ = tx.send(AppEvent::SearchFinished {
                request_id,
                results,
                reports,
                elapsed_ms: started.elapsed().as_millis() as u64,
                cancelled,
            });
        });
    }

    /// Download a torrent through the plugin's own download flow:
    /// `nova2dl.py <engine> <link>` runs the plugin's `download_torrent()`
    /// when it defines one, otherwise Nova's `helpers.download_file()`.
    /// Returns the path of a validated `.torrent` file inside our data dir.
    pub fn download_torrent(
        &self,
        engine: &str,
        link: &str,
    ) -> std::result::Result<PathBuf, String> {
        let python = self
            .python
            .clone()
            .map_err(|error| format!("search runtime unavailable: {error}"))?;
        if !self.plugins.iter().any(|p| p.engine == engine) {
            return Err(format!("no installed plugin named '{engine}'"));
        }
        let workdir = self.work_subdir("dl", now_unix() as u64);
        let outcome = nova::run_nova(
            &python.path,
            &self.paths.nova_dir,
            "nova2dl.py",
            &[engine.to_string(), link.to_string()],
            self.workspace(&workdir),
            Limits::new(self.download_timeout),
            None,
        )?;
        let cleanup = |workdir: &Path| {
            let _ = std::fs::remove_dir_all(workdir);
        };
        if outcome.timed_out {
            cleanup(&workdir);
            return Err(format!(
                "the download handler timed out after {}s",
                self.download_timeout.as_secs()
            ));
        }
        if outcome.exit_code != Some(0) {
            cleanup(&workdir);
            return Err(error_from_outcome(&outcome));
        }
        // `download_file()` prints "<temp path> <url>"; custom handlers print
        // the same shape. Take the last non-empty stdout line.
        let line = outcome
            .stdout
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .ok_or_else(|| "the plugin download handler printed nothing".to_string())?
            .trim();
        let path_text = line
            .split_whitespace()
            .next()
            .ok_or_else(|| "the plugin download handler printed no file path".to_string())?;
        let downloaded = PathBuf::from(path_text);
        if !downloaded.is_file() {
            cleanup(&workdir);
            return Err(format!(
                "the plugin download handler did not produce a file ({path_text})"
            ));
        }
        let metadata = std::fs::metadata(&downloaded)
            .map_err(|e| format!("cannot read downloaded torrent: {e}"))?;
        if metadata.len() == 0 || metadata.len() > MAX_DOWNLOADED_TORRENT_BYTES {
            let _ = std::fs::remove_file(&downloaded);
            cleanup(&workdir);
            return Err(format!(
                "downloaded file is not a usable torrent ({} bytes)",
                metadata.len()
            ));
        }
        let bytes = std::fs::read(&downloaded)
            .map_err(|e| format!("cannot read downloaded torrent: {e}"))?;
        let _ = std::fs::remove_file(&downloaded);
        cleanup(&workdir);
        if !looks_like_torrent(&bytes) {
            return Err(
                "the downloaded file is not a valid .torrent (bencoded info dictionary missing)"
                    .into(),
            );
        }
        std::fs::create_dir_all(&self.paths.torrents_dir)
            .map_err(|e| format!("cannot create {}: {e}", self.paths.torrents_dir.display()))?;
        let target = self
            .paths
            .torrents_dir
            .join(format!("{engine}-{}.torrent", now_unix()));
        std::fs::write(&target, &bytes)
            .map_err(|e| format!("cannot save downloaded torrent: {e}"))?;
        Ok(target)
    }
}

/// True when the bytes look like a bencoded torrent with an `info`
/// dictionary — enough to reject HTML error pages and partial downloads
/// before the torrent engine sees them.
pub fn looks_like_torrent(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || bytes[0] != b'd' || bytes[bytes.len() - 1] != b'e' {
        return false;
    }
    let window = &bytes[..bytes.len().min(64 * 1024)];
    window.windows(6).any(|w| w == b"4:info")
}

fn error_from_outcome(outcome: &nova::Outcome) -> String {
    let stderr = outcome.stderr.trim();
    if stderr.is_empty() {
        format!(
            "plugin failed (exit code {})",
            outcome.exit_code.unwrap_or(-1)
        )
    } else {
        error_tail(stderr)
    }
}

/// The useful part of a Python traceback is its last line (the exception and
/// its message); keep that, bounded for the UI.
fn error_tail(text: &str) -> String {
    let last = text
        .lines()
        .rev()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("");
    if last.chars().count() > 300 {
        format!("{}…", last.chars().take(300).collect::<String>())
    } else {
        last.to_string()
    }
}

/// Fetch a URL with a size cap (plugin source download).
fn fetch_url(url: &url::Url, limit: u64) -> std::result::Result<Vec<u8>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start HTTP client: {e}"))?;
    runtime.block_on(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()
            .map_err(|e| format!("cannot start HTTP client: {e}"))?;
        let response = client
            .get(url.clone())
            .send()
            .await
            .map_err(|e| format!("cannot fetch plugin: {e}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "cannot fetch plugin: HTTP {} from {}",
                response.status().as_u16(),
                url
            ));
        }
        if let Some(length) = response.content_length()
            && length > limit
        {
            return Err(format!(
                "plugin download is too large ({length} bytes, max {limit})"
            ));
        }
        let mut body: Vec<u8> = Vec::new();
        let mut response = response;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("cannot fetch plugin: {e}"))?
        {
            if body.len() as u64 + chunk.len() as u64 > limit {
                return Err(format!("plugin download exceeds the {limit} byte limit"));
            }
            body.extend_from_slice(&chunk);
        }
        if body.is_empty() {
            return Err("the plugin URL returned an empty file".into());
        }
        Ok(body)
    })
}
