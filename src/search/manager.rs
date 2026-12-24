//! `SearchPluginManager`: installs and runs qBittorrent Nova 3 search plugins.
//!
//! Plugins are third-party Python code. Installing from a URL or path only
//! *copies bytes* — nothing is executed until the caller passes the user's
//! explicit trust confirmation (see `docs/SEARCH_PLUGINS.md`). Every Nova run
//! goes through [`crate::search::nova`] with its own process, timeout,
//! cancellation flag, private working directory and scrubbed environment.

use crate::core::events::AppEvent;
use crate::core::state::now_unix;
use crate::logging::log;
use crate::persistence::Database;
use crate::persistence::reliability::{SavedReliability, reliability_map};
use crate::persistence::search_plugins::SavedSearchPlugin;
use crate::search::nova::{self, Limits, PythonRuntime, Workspace};
use crate::search::plugin::{
    EngineCapability, engine_supports_category, parse_capabilities, parse_engine_names,
    parse_header, validate_engine_name,
};
use crate::search::reliability::{
    AUTO_DISABLE_MAX_SUCCESS_RATE, AUTO_DISABLE_MIN_SAMPLES, EngineOutcome, Reliability,
    median_latency,
};
use crate::search::results::{SearchResult, dedupe_results, parse_results};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Maximum size of a plugin source file or a URL-fetched plugin body.
pub const MAX_PLUGIN_BYTES: u64 = 1024 * 1024;
/// Maximum size of a torrent downloaded through a plugin handler.
pub const MAX_DOWNLOADED_TORRENT_BYTES: u64 = 5 * 1024 * 1024;

pub const DEFAULT_SEARCH_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_CONTROL_TIMEOUT: Duration = Duration::from_secs(20);
pub const DEFAULT_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);
/// Maximum number of plugin search processes running at once. Four installed
/// plugins run together; 30+ plugins are queued instead of spawning 30+
/// Python processes simultaneously.
pub const DEFAULT_MAX_CONCURRENT_ENGINES: usize = 6;
/// Every Nth search promotes the weakest-scoring engine to the front of the
/// queue, so a fixed or updated plugin can climb back out of last place.
pub const RELIABILITY_EXPLORATION_EVERY: u64 = 5;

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
    /// Last time the plugin source file was installed or replaced.
    pub updated_at: i64,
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
            updated_at: self.updated_at,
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
            updated_at: saved.updated_at.max(saved.installed_at),
            last_error: saved.last_error.clone(),
        }
    }
}

/// Result of checking one installed plugin against its saved source URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginUpdateOutcome {
    /// The source bytes differed and were installed.
    Updated(InstalledPlugin),
    /// The source returned the same bytes as the installed plugin.
    UpToDate(InstalledPlugin),
}

impl PluginUpdateOutcome {
    pub fn plugin(&self) -> &InstalledPlugin {
        match self {
            Self::Updated(plugin) | Self::UpToDate(plugin) => plugin,
        }
    }

    pub fn updated(&self) -> bool {
        matches!(self, Self::Updated(_))
    }

    /// User-facing one-line result for a single-plugin update action.
    pub fn message(&self) -> String {
        match self {
            Self::Updated(plugin) => match plugin.version.as_deref() {
                Some(version) => format!("Updated {} to v{version}", plugin.name),
                None => format!("Updated {} from its source", plugin.name),
            },
            Self::UpToDate(plugin) => format!("{} is already up to date", plugin.name),
        }
    }
}

/// Summary of checking every URL-installed plugin for updates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginUpdateSummary {
    /// Display names of plugins whose source changed and was installed.
    pub updated: Vec<String>,
    pub up_to_date: usize,
    /// `(engine, error)` for plugins whose check or install failed.
    pub failed: Vec<(String, String)>,
    /// Installed from a local file, so there is no source URL to check.
    pub skipped_local: usize,
}

impl PluginUpdateSummary {
    pub fn checked(&self) -> usize {
        self.updated.len() + self.up_to_date + self.failed.len()
    }

    pub fn has_failures(&self) -> bool {
        !self.failed.is_empty()
    }

    /// User-facing summary for a manual check or an automatic update pass.
    pub fn message(&self) -> String {
        if self.checked() == 0 {
            return if self.skipped_local > 0 {
                "No URL-installed plugins to update".to_string()
            } else {
                "No plugins installed to update".to_string()
            };
        }
        let mut parts = Vec::new();
        if !self.updated.is_empty() {
            parts.push(format!("updated {}", self.updated.join(", ")));
        }
        if self.up_to_date > 0 {
            parts.push(format!("{} up to date", self.up_to_date));
        }
        if !self.failed.is_empty() {
            let details = self
                .failed
                .iter()
                .map(|(engine, error)| format!("{engine}: {error}"))
                .collect::<Vec<_>>()
                .join("; ");
            parts.push(format!("{} failed ({details})", self.failed.len()));
        }
        format!(
            "Checked {} plugin source(s): {}",
            self.checked(),
            parts.join(", ")
        )
    }
}

/// Categories this app cares about, each with a stable representative query
/// for the Plugins page self-test. Non-video categories (books, games,
/// pictures, software) are deliberately not tested.
pub const PLUGIN_TEST_CATEGORIES: [(&str, &str); 4] = [
    ("movies", "matrix"),
    ("tv", "breaking bad"),
    ("anime", "naruto"),
    ("music", "lofi"),
];
/// Fallback query for plugins that only declare the `all` category.
pub const PLUGIN_TEST_ALL_QUERY: &str = "matrix";

/// Categories and queries to test a plugin with: its declared video-related
/// categories only, or `all` when it declares no categories at all.
pub fn plugin_test_queries(categories: &[String]) -> Vec<(String, String)> {
    let mut queries: Vec<(String, String)> = PLUGIN_TEST_CATEGORIES
        .iter()
        .filter(|(category, _)| categories.iter().any(|declared| declared == category))
        .map(|(category, query)| (category.to_string(), query.to_string()))
        .collect();
    if queries.is_empty() && categories.is_empty() {
        queries.push(("all".to_string(), PLUGIN_TEST_ALL_QUERY.to_string()));
    }
    queries
}

/// Outcome of one predefined test query for a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginTestCategoryResult {
    pub category: String,
    pub query: String,
    pub result_count: usize,
    pub malformed: usize,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

impl PluginTestCategoryResult {
    pub fn passed(&self) -> bool {
        self.error.is_none()
    }
}

/// Result of testing one installed plugin on the Plugins page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginTestReport {
    pub engine: String,
    pub name: String,
    pub categories: Vec<PluginTestCategoryResult>,
}

impl PluginTestReport {
    pub fn passed_count(&self) -> usize {
        self.categories
            .iter()
            .filter(|result| result.passed())
            .count()
    }

    pub fn all_passed(&self) -> bool {
        !self.categories.is_empty() && self.categories.iter().all(|result| result.passed())
    }

    /// One-line summary for state and accessibility labels.
    pub fn summary(&self) -> String {
        if self.categories.is_empty() {
            return "No video-related categories declared (only anime, movies, TV and music are tested)"
                .to_string();
        }
        let parts = self
            .categories
            .iter()
            .map(|result| match &result.error {
                Some(error) => format!("{}: failed ({error})", result.category),
                None => format!("{}: {} result(s)", result.category, result.result_count),
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{} of {} category tests answered: {parts}",
            self.passed_count(),
            self.categories.len()
        )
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

/// A plugin disabled automatically after enough failed searches in the
/// categories it supports.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoDisabledPlugin {
    pub engine: String,
    pub name: String,
    /// Categories that contributed failed history to the decision.
    pub categories: Vec<String>,
    pub samples: u32,
    pub successes: u32,
    pub failures: u32,
    pub success_rate: f32,
}

impl AutoDisabledPlugin {
    /// One-line summary for notifications and plugin status messages.
    pub fn summary(&self) -> String {
        format!(
            "{} ({}: {}/{} succeeded)",
            self.name,
            self.categories.join(", "),
            self.successes,
            self.samples
        )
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
    max_concurrent_engines: usize,
    /// Live `(engine, category)` scores, loaded from the database and updated
    /// after every finished engine. Shared with the search thread.
    reliability: Arc<Mutex<HashMap<(String, String), Reliability>>>,
    /// Last single-result answer per engine: `(normalized query, result key)`.
    /// Used to detect plugins that return the same lone result for every query.
    single_result_history: Arc<Mutex<HashMap<String, (String, String)>>>,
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
        let reliability = db
            .as_ref()
            .and_then(|db| db.load_engine_reliability().ok())
            .map(reliability_map)
            .unwrap_or_default();
        let mut manager = Self {
            paths,
            db,
            python,
            runtime_error,
            plugins: Vec::new(),
            search_timeout: DEFAULT_SEARCH_TIMEOUT,
            control_timeout: DEFAULT_CONTROL_TIMEOUT,
            download_timeout: DEFAULT_DOWNLOAD_TIMEOUT,
            max_concurrent_engines: DEFAULT_MAX_CONCURRENT_ENGINES,
            reliability: Arc::new(Mutex::new(reliability)),
            single_result_history: Arc::new(Mutex::new(HashMap::new())),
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

    /// Override the bounded per-search engine concurrency (tests / tuning).
    pub fn set_max_concurrent_engines(&mut self, max_concurrent: usize) {
        self.max_concurrent_engines = max_concurrent.max(1);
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

    /// Re-detect the Python runtime after the user installed or changed it.
    /// Returns the runtime description (`Python 3.x.y`) or the error message.
    /// Does not run any plugin code; the caller can trigger a normal refresh.
    pub fn recheck_python(&mut self) -> std::result::Result<String, String> {
        if self.runtime_error.is_none() {
            self.python = nova::detect_python();
        }
        match &self.python {
            Ok(runtime) => Ok(format!("Python {}", runtime.version)),
            Err(error) => Err(error.clone()),
        }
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
                    updated_at: now_unix(),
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
        let now = now_unix();
        let installed_at = existing.as_ref().map(|p| p.installed_at).unwrap_or(now);
        let updated_at = if existing.is_some() {
            now
        } else {
            installed_at
        };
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
            installed_at,
            updated_at,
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

    /// Re-fetch one installed plugin from its saved `source_url` and install
    /// it when the bytes changed. Local-file plugins have no source URL.
    pub fn update_plugin(
        &mut self,
        engine: &str,
    ) -> std::result::Result<PluginUpdateOutcome, String> {
        validate_engine_name(engine)?;
        let plugin = self
            .plugins
            .iter()
            .find(|plugin| plugin.engine == engine)
            .cloned()
            .ok_or_else(|| format!("no installed plugin named '{engine}'"))?;
        let source_url = plugin.source_url.clone().ok_or_else(|| {
            format!(
                "{} was installed from a local file and has no source URL to update from",
                plugin.name
            )
        })?;
        let parsed = url::Url::parse(source_url.trim())
            .map_err(|e| format!("invalid plugin source URL: {e}"))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(format!(
                "unsupported plugin source URL scheme: {}",
                parsed.scheme()
            ));
        }
        let bytes = fetch_url(&parsed, MAX_PLUGIN_BYTES)?;
        let target = self.paths.engines_dir.join(format!("{engine}.py"));
        let current = std::fs::read(&target).unwrap_or_default();
        if current == bytes {
            return Ok(PluginUpdateOutcome::UpToDate(plugin));
        }
        let header = parse_header(&String::from_utf8_lossy(&bytes));
        let python = self
            .python
            .clone()
            .map_err(|error| format!("search runtime unavailable: {error}"))?;
        let updated = self.install_source(
            engine,
            &bytes,
            header,
            Some(source_url.trim().to_string()),
            &python,
        )?;
        log("search", format!("plugin updated engine={engine}"));
        Ok(PluginUpdateOutcome::Updated(updated))
    }

    /// Check every URL-installed plugin for a changed source file and install
    /// the updates. Local-file plugins are skipped.
    pub fn update_all_from_sources(&mut self) -> PluginUpdateSummary {
        let engines: Vec<String> = self
            .plugins
            .iter()
            .map(|plugin| plugin.engine.clone())
            .collect();
        let mut summary = PluginUpdateSummary::default();
        for engine in engines {
            let Some(plugin) = self.plugins.iter().find(|p| p.engine == engine) else {
                continue;
            };
            if plugin.source_url.is_none() {
                summary.skipped_local += 1;
                continue;
            }
            match self.update_plugin(&engine) {
                Ok(PluginUpdateOutcome::Updated(plugin)) => {
                    summary.updated.push(plugin.name);
                }
                Ok(PluginUpdateOutcome::UpToDate(_)) => summary.up_to_date += 1,
                Err(error) => {
                    log(
                        "search",
                        format!("plugin update failed engine={engine}: {error}"),
                    );
                    summary.failed.push((engine, error));
                }
            }
        }
        summary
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
            let _ = db.clear_engine_reliability(engine);
        }
        if let Ok(mut scores) = self.reliability.lock() {
            scores.retain(|(known, _), _| known != engine);
        }
        self.plugins.retain(|plugin| plugin.engine != engine);
        Ok(())
    }

    /// Every known `(engine, category)` score, sorted, for the debug snapshot.
    pub fn reliability_snapshot(&self) -> Vec<(String, String, Reliability)> {
        let Ok(scores) = self.reliability.lock() else {
            return Vec::new();
        };
        let mut rows: Vec<(String, String, Reliability)> = scores
            .iter()
            .map(|((engine, category), score)| (engine.clone(), category.clone(), *score))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        rows
    }

    /// Seed an engine's score (tests and tuning).
    pub fn set_engine_reliability(&mut self, engine: &str, category: &str, score: Reliability) {
        if let Ok(mut scores) = self.reliability.lock() {
            scores.insert((engine.to_string(), category.to_string()), score);
        }
    }

    /// Forget an engine's score everywhere, so it starts from the neutral prior.
    pub fn reset_engine_reliability(&mut self, engine: &str) {
        if let Ok(mut scores) = self.reliability.lock() {
            scores.retain(|(known, _), _| known != engine);
        }
        if let Some(db) = &self.db
            && let Err(error) = db.clear_engine_reliability(engine)
        {
            log(
                "search",
                format!("failed to reset reliability for {engine}: {error}"),
            );
        }
        log("search", format!("reliability reset engine={engine}"));
    }

    /// Disable enabled plugins whose category-scoped reliability training
    /// shows repeated failures. A plugin only runs for `all` plus the
    /// categories it declares; rows for undeclared categories are ignored,
    /// and one healthy supported category protects the plugin from being
    /// disabled because another category failed. Returns what was disabled.
    pub fn auto_disable_unreliable_plugins(&mut self) -> Vec<AutoDisabledPlugin> {
        let scores = self
            .reliability
            .lock()
            .map(|scores| scores.clone())
            .unwrap_or_default();
        let candidates: Vec<AutoDisabledPlugin> = self
            .plugins
            .iter()
            .filter_map(|plugin| evaluate_auto_disable(plugin, &scores))
            .collect();
        let mut disabled = Vec::new();
        for candidate in candidates {
            if self.set_enabled(&candidate.engine, false).is_ok() {
                log(
                    "search",
                    format!(
                        "auto-disabled unreliable plugin engine={} categories={:?} samples={} successes={} failures={} success_rate={:.2}",
                        candidate.engine,
                        candidate.categories,
                        candidate.samples,
                        candidate.successes,
                        candidate.failures,
                        candidate.success_rate
                    ),
                );
                disabled.push(candidate);
            }
        }
        disabled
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

    /// Run a search in the background: one Nova process per engine with
    /// bounded concurrency. Results are streamed with
    /// `AppEvent::SearchEngineFinished` as each engine finishes, then merged and
    /// deduplicated into one final `AppEvent::SearchFinished`. Returns
    /// immediately.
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
        let mut engines = self.resolve_engines(&request);
        let nova_dir = self.paths.nova_dir.clone();
        let work_root = self.paths.work_dir.clone();
        let plugin_home = self.paths.plugin_home.clone();
        let timeout = self.search_timeout;
        let max_concurrent = self.max_concurrent_engines.max(1);
        let query = request.query.clone();
        let category = request.category.clone();

        // Reliability steers the queue: engines that have proven reliable for
        // this category start first, and every fifth search the weakest engine
        // is promoted so a fixed or updated plugin can earn its way back.
        let scores = self
            .reliability
            .lock()
            .map(|scores| scores.clone())
            .unwrap_or_default();
        engines.sort_by(|a, b| {
            let left = reliability_lookup(&scores, &a.0, &category).ordering_key();
            let right = reliability_lookup(&scores, &b.0, &category).ordering_key();
            right
                .partial_cmp(&left)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        if request_id.is_multiple_of(RELIABILITY_EXPLORATION_EVERY)
            && engines.len() > 2
            && let Some(underdog) = engines.pop()
        {
            engines.insert(0, underdog);
        }
        let engine_timeouts: HashMap<String, Duration> = engines
            .iter()
            .map(|(engine, _)| {
                (
                    engine.clone(),
                    reliability_lookup(&scores, engine, &category).timeout(timeout),
                )
            })
            .collect();
        let reliability = self.reliability.clone();
        let reliability_db = self.db.clone();
        let total = engines.len();
        let single_result_history = self.single_result_history.clone();

        std::thread::spawn(move || {
            let started = Instant::now();
            let (done_tx, done_rx) = std::sync::mpsc::channel::<(
                String,
                String,
                Vec<SearchResult>,
                EngineReport,
                (bool, bool),
            )>();
            let mut pending_engines = engines.into_iter();
            let mut in_flight = 0usize;
            let mut completed = 0usize;
            let mut finished_latencies: Vec<u64> = Vec::new();
            let mut all_results: Vec<SearchResult> = Vec::new();
            let mut all_reports: Vec<EngineReport> = Vec::new();

            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                while in_flight < max_concurrent
                    && !cancel.load(Ordering::Relaxed)
                    && let Some((engine, engine_name)) = pending_engines.next()
                {
                    let done_tx = done_tx.clone();
                    let python = python.path.clone();
                    let nova_dir = nova_dir.clone();
                    let plugin_home = plugin_home.clone();
                    let workdir = work_root.join(format!("search-{request_id}-{engine}"));
                    let query = query.clone();
                    let category = category.clone();
                    let cancel = cancel.clone();
                    let single_result_history = single_result_history.clone();
                    let engine_timeout = engine_timeouts.get(&engine).copied().unwrap_or(timeout);
                    in_flight += 1;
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
                            Limits::new(engine_timeout),
                            Some(cancel.as_ref()),
                        );
                        let mut flags = (false, false);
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
                                    // A cancelled engine is not an error, and
                                    // it says nothing about the engine.
                                    flags.0 = true;
                                    (Vec::new(), report)
                                } else if outcome.timed_out {
                                    flags.1 = true;
                                    report.error = Some(format!(
                                        "timed out after {}s",
                                        engine_timeout.as_secs()
                                    ));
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
                                    } else if let Some(reason) = is_suspicious_single_result(
                                        &query,
                                        &results,
                                        &engine,
                                        &single_result_history,
                                    ) {
                                        // A plugin that answers different queries with
                                        // one unrelated/identical row is broken.
                                        report.error = Some(reason);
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
                        let _ = done_tx.send((engine, engine_name, results, report, flags));
                    });
                }
                if in_flight == 0 {
                    break;
                }
                let Ok((engine, engine_name, results, report, flags)) = done_rx.recv() else {
                    break;
                };
                in_flight -= 1;
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                completed += 1;
                log_engine_report(&engine, &engine_name, &report);
                let (engine_cancelled, engine_timed_out) = flags;
                if !engine_cancelled {
                    let outcome = EngineOutcome {
                        ok: report.error.is_none(),
                        timed_out: engine_timed_out,
                        results: report.result_count,
                        malformed: report.malformed,
                        elapsed_ms: report.elapsed_ms,
                        reference_ms: median_latency(&finished_latencies),
                    };
                    finished_latencies.push(report.elapsed_ms);
                    record_reliability(
                        &reliability,
                        reliability_db.as_ref(),
                        &engine,
                        &category,
                        &outcome,
                    );
                }
                let event_results = results.clone();
                all_results.extend(results);
                all_reports.push(report.clone());
                let _ = tx.send(AppEvent::SearchEngineFinished {
                    request_id,
                    results: event_results,
                    report,
                    completed,
                    total,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
            drop(done_tx);

            all_reports.sort_by(|a, b| a.engine.cmp(&b.engine));
            let cancelled = cancel.load(Ordering::Relaxed);
            // Highest seed count first; unknown seed counts sink to the end.
            all_results.sort_by_key(|result| std::cmp::Reverse(result.seeds));
            let results = dedupe_results(all_results);
            let _ = tx.send(AppEvent::SearchFinished {
                request_id,
                results,
                reports: all_reports,
                elapsed_ms: started.elapsed().as_millis() as u64,
                cancelled,
            });
        });
    }

    /// Test an installed plugin with the predefined video-category queries.
    /// Runs one Nova process per tested category in parallel and does not
    /// record reliability outcomes, so a manual test never affects training.
    pub fn test_plugin(&self, engine: &str) -> std::result::Result<PluginTestReport, String> {
        let plugin = self
            .plugins
            .iter()
            .find(|plugin| plugin.engine == engine)
            .ok_or_else(|| format!("no installed plugin named '{engine}'"))?;
        let python = self
            .python
            .clone()
            .map_err(|error| format!("search runtime unavailable: {error}"))?;
        let queries = plugin_test_queries(&plugin.categories);
        let name = plugin.name.clone();
        if queries.is_empty() {
            return Ok(PluginTestReport {
                engine: engine.to_string(),
                name,
                categories: Vec::new(),
            });
        }
        let handles: Vec<_> = queries
            .into_iter()
            .map(|(category, query)| {
                let python = python.path.clone();
                let nova_dir = self.paths.nova_dir.clone();
                let plugin_home = self.paths.plugin_home.clone();
                let work_root = self.paths.work_dir.clone();
                let engine = engine.to_string();
                let engine_name = name.clone();
                let timeout = self.search_timeout;
                std::thread::spawn(move || {
                    let workdir = work_root.join(format!("test-{engine}-{category}"));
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
                        None,
                    );
                    let _ = std::fs::remove_dir_all(&workdir);
                    let mut result = PluginTestCategoryResult {
                        category: category.clone(),
                        query,
                        result_count: 0,
                        malformed: 0,
                        elapsed_ms: 0,
                        error: None,
                    };
                    match outcome {
                        Ok(outcome) => {
                            result.elapsed_ms = outcome.duration_ms;
                            if outcome.timed_out {
                                result.error = Some(format!(
                                    "timed out after {}s",
                                    timeout.as_secs()
                                ));
                            } else if outcome.exit_code != Some(0) {
                                result.error = Some(error_from_outcome(&outcome));
                            } else {
                                let (results, malformed) =
                                    parse_results(&outcome.stdout, &engine, &engine_name);
                                result.result_count = results.len();
                                result.malformed = malformed;
                            }
                        }
                        Err(error) => result.error = Some(error),
                    }
                    log(
                        "search",
                        format!(
                            "plugin test engine={engine} category={category} query={} results={} malformed={} elapsed_ms={} error={:?}",
                            result.query,
                            result.result_count,
                            result.malformed,
                            result.elapsed_ms,
                            result.error
                        ),
                    );
                    result
                })
            })
            .collect();
        let mut results = Vec::with_capacity(handles.len());
        for handle in handles {
            let result = handle.join().unwrap_or_else(|_| PluginTestCategoryResult {
                category: "unknown".to_string(),
                query: String::new(),
                result_count: 0,
                malformed: 0,
                elapsed_ms: 0,
                error: Some("plugin test worker panicked".to_string()),
            });
            results.push(result);
        }
        results.sort_by_key(|result| {
            PLUGIN_TEST_CATEGORIES
                .iter()
                .position(|(category, _)| *category == result.category)
                .unwrap_or(usize::MAX)
        });
        Ok(PluginTestReport {
            engine: engine.to_string(),
            name,
            categories: results,
        })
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
/// Category-aware auto-disable check for one plugin. Only `all` and the
/// plugin's declared categories are considered. Legacy rows without outcome
/// breakdown are ignored, and any supported category with trustworthy healthy
/// history keeps the plugin enabled.
fn evaluate_auto_disable(
    plugin: &InstalledPlugin,
    scores: &HashMap<(String, String), Reliability>,
) -> Option<AutoDisabledPlugin> {
    if !plugin.enabled || plugin.last_error.is_some() {
        return None;
    }
    let mut relevant = vec!["all".to_string()];
    for category in &plugin.categories {
        if category != "all" && !relevant.contains(category) {
            relevant.push(category.clone());
        }
    }
    let mut contributing = Vec::new();
    let mut samples = 0u32;
    let mut successes = 0u32;
    let mut failures = 0u32;
    for category in relevant {
        let Some(score) = scores.get(&(plugin.engine.clone(), category.clone())) else {
            continue;
        };
        if score.success_rate().is_none() || score.samples == 0 {
            continue;
        }
        if score.protects_from_auto_disable() {
            return None;
        }
        samples = samples.saturating_add(score.samples);
        successes = successes.saturating_add(score.successes);
        failures = failures.saturating_add(score.failures);
        contributing.push(category);
    }
    if samples < AUTO_DISABLE_MIN_SAMPLES || successes + failures == 0 {
        return None;
    }
    let success_rate = successes as f32 / (successes + failures) as f32;
    if success_rate >= AUTO_DISABLE_MAX_SUCCESS_RATE {
        return None;
    }
    Some(AutoDisabledPlugin {
        engine: plugin.engine.clone(),
        name: plugin.name.clone(),
        categories: contributing,
        samples,
        successes,
        failures,
        success_rate,
    })
}

fn is_suspicious_single_result(
    query: &str,
    results: &[SearchResult],
    engine: &str,
    history: &Arc<Mutex<HashMap<String, (String, String)>>>,
) -> Option<String> {
    if results.len() != 1 {
        return None;
    }
    let result = &results[0];
    let key = result.dedupe_key();
    let normalized_query = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let repeated = history
        .lock()
        .ok()
        .map(|mut map| {
            let previous = map.insert(engine.to_string(), (normalized_query.clone(), key.clone()));
            previous.is_some_and(|(prev_query, prev_key)| {
                prev_key == key && prev_query != normalized_query
            })
        })
        .unwrap_or(false);
    if repeated {
        return Some("returned the same single result for a different query".to_string());
    }
    None
}

/// Score of one engine for one category, falling back to its `all` score and
/// finally to the neutral prior.
fn reliability_lookup(
    scores: &HashMap<(String, String), Reliability>,
    engine: &str,
    category: &str,
) -> Reliability {
    scores
        .get(&(engine.to_string(), category.to_string()))
        .or_else(|| scores.get(&(engine.to_string(), "all".to_string())))
        .copied()
        .unwrap_or_else(Reliability::neutral)
}

/// Fold one finished engine into the shared score map and persist it.
fn record_reliability(
    scores: &Arc<Mutex<HashMap<(String, String), Reliability>>>,
    db: Option<&Arc<Database>>,
    engine: &str,
    category: &str,
    outcome: &EngineOutcome,
) {
    let updated = {
        let Ok(mut guard) = scores.lock() else {
            return;
        };
        let entry = guard
            .entry((engine.to_string(), category.to_string()))
            .or_insert_with(Reliability::neutral);
        entry.record(outcome);
        *entry
    };
    log(
        "search",
        format!(
            "reliability engine={engine} category={category} score={:.3} samples={} latency_ms={} successes={} failures={} timeouts={}",
            updated.score,
            updated.samples,
            updated.latency_ms,
            updated.successes,
            updated.failures,
            updated.timeouts
        ),
    );
    let Some(db) = db else {
        return;
    };
    let row = SavedReliability {
        engine: engine.to_string(),
        category: category.to_string(),
        score: updated.score,
        samples: updated.samples,
        latency_ms: updated.latency_ms,
        successes: updated.successes,
        failures: updated.failures,
        timeouts: updated.timeouts,
        last_latency_ms: updated.last_latency_ms,
        last_results: updated.last_results,
        updated_at: now_unix(),
    };
    if let Err(error) = db.save_engine_reliability(&row) {
        log(
            "search",
            format!("failed to persist reliability for {engine}: {error}"),
        );
    }
}

fn log_engine_report(engine: &str, engine_name: &str, report: &EngineReport) {
    if let Some(error) = &report.error {
        log(
            "search",
            format!(
                "engine={engine} name={engine_name:?} failed elapsed_ms={} error={error}",
                report.elapsed_ms
            ),
        );
    } else if report.result_count == 0 {
        log(
            "search",
            format!(
                "engine={engine} name={engine_name:?} returned 0 results elapsed_ms={}",
                report.elapsed_ms
            ),
        );
    } else {
        log(
            "search",
            format!(
                "engine={engine} name={engine_name:?} results={} malformed={} elapsed_ms={}",
                report.result_count, report.malformed, report.elapsed_ms
            ),
        );
    }
}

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
///
/// Redirects are followed manually and each hop resolves the hostname to a
/// reachable address (racing all DNS results), because some networks drop
/// packets to one CDN address while another address for the same hostname
/// works. Transient network errors and 429/5xx responses are retried.
fn fetch_url(url: &url::Url, limit: u64) -> std::result::Result<Vec<u8>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start HTTP client: {e}"))?;
    runtime.block_on(async move {
        let attempts = 3;
        let mut last_error = String::new();
        for attempt in 0..attempts {
            match fetch_plugin_following_redirects(url, limit).await {
                Ok(bytes) => return Ok(bytes),
                Err((message, retryable)) if retryable && attempt + 1 < attempts => {
                    last_error = message;
                    tokio::time::sleep(Duration::from_millis(300 * (attempt as u64 + 1))).await;
                }
                Err((message, _)) => return Err(message),
            }
        }
        Err(last_error)
    })
}

async fn fetch_plugin_following_redirects(
    url: &url::Url,
    limit: u64,
) -> std::result::Result<Vec<u8>, (String, bool)> {
    let mut current = url.clone();
    for redirects in 0..=5 {
        let response = fetch_plugin_hop(&current).await?;
        let status = response.status();
        if status.is_redirection() {
            if redirects == 5 {
                return Err(("cannot fetch plugin: too many redirects".into(), false));
            }
            let Some(location) = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
            else {
                return Err((
                    format!(
                        "cannot fetch plugin: HTTP {} redirect without a location",
                        status.as_u16()
                    ),
                    false,
                ));
            };
            current = current.join(location).map_err(|e| {
                (
                    format!("cannot fetch plugin: invalid redirect location: {e}"),
                    false,
                )
            })?;
            if !matches!(current.scheme(), "http" | "https") {
                return Err((
                    format!(
                        "cannot fetch plugin: unsupported redirect scheme '{}'",
                        current.scheme()
                    ),
                    false,
                ));
            }
            continue;
        }
        if !status.is_success() {
            let retryable = status.as_u16() == 429 || status.is_server_error();
            return Err((
                format!(
                    "cannot fetch plugin: HTTP {} from {}",
                    status.as_u16(),
                    current
                ),
                retryable,
            ));
        }
        if let Some(length) = response.content_length()
            && length > limit
        {
            return Err((
                format!("plugin download is too large ({length} bytes, max {limit})"),
                false,
            ));
        }
        let mut body: Vec<u8> = Vec::new();
        let mut response = response;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| (format!("cannot fetch plugin: {e}"), true))?
        {
            if body.len() as u64 + chunk.len() as u64 > limit {
                return Err((
                    format!("plugin download exceeds the {limit} byte limit"),
                    false,
                ));
            }
            body.extend_from_slice(&chunk);
        }
        if body.is_empty() {
            return Err(("the plugin URL returned an empty file".into(), false));
        }
        return Ok(body);
    }
    Err(("cannot fetch plugin: too many redirects".into(), false))
}

async fn fetch_plugin_hop(
    url: &url::Url,
) -> std::result::Result<reqwest::Response, (String, bool)> {
    let host = url
        .host_str()
        .ok_or_else(|| ("cannot fetch plugin: URL has no host".to_string(), false))?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| ("cannot fetch plugin: URL has no port".to_string(), false))?;
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TorrentVideoPlayer");
    if host.parse::<std::net::IpAddr>().is_err() {
        let address = first_reachable_address(host, port).await?;
        builder = builder.resolve(host, address);
    }
    let client = builder
        .build()
        .map_err(|e| (format!("cannot start HTTP client: {e}"), false))?;
    client
        .get(url.clone())
        .send()
        .await
        .map_err(|e| (format!("cannot fetch plugin: {e}"), true))
}

/// Resolve `host` and race TCP connections to every returned address, so a
/// blackholed CDN IP does not stall the request.
async fn first_reachable_address(
    host: &str,
    port: u16,
) -> std::result::Result<std::net::SocketAddr, (String, bool)> {
    let mut addresses: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| (format!("cannot resolve {host}: {e}"), true))?
        .collect();
    addresses.sort_by_key(|address| if address.is_ipv4() { 0 } else { 1 });
    addresses.dedup();
    if addresses.is_empty() {
        return Err((format!("cannot resolve {host}: no addresses"), true));
    }
    let attempts = addresses.into_iter().map(|address| {
        Box::pin(async move {
            match tokio::time::timeout(
                Duration::from_secs(4),
                tokio::net::TcpStream::connect(address),
            )
            .await
            {
                Ok(Ok(stream)) => {
                    drop(stream);
                    Ok(address)
                }
                Ok(Err(error)) => Err(format!("connect {address}: {error}")),
                Err(_) => Err(format!("connect {address}: timed out")),
            }
        })
            as std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = std::result::Result<std::net::SocketAddr, String>,
                        > + Send,
                >,
            >
    });
    match futures::future::select_ok(attempts).await {
        Ok((address, _)) => Ok(address),
        Err(error) => Err((format!("cannot reach {host}: {error}"), true)),
    }
}

#[cfg(test)]
mod single_result_tests {
    use super::*;

    fn result(name: &str, link: &str) -> SearchResult {
        SearchResult {
            link: link.to_string(),
            name: name.to_string(),
            size_bytes: 0,
            seeds: 0,
            leech: 0,
            engine_url: "https://example.invalid".to_string(),
            desc_link: None,
            pub_date: None,
            engine: "demo".to_string(),
            engine_name: "Demo".to_string(),
            extra_sources: Vec::new(),
        }
    }

    #[test]
    fn same_single_result_for_different_queries_is_suspicious() {
        let history = Arc::new(Mutex::new(HashMap::new()));
        let results = vec![result("Dune.2021.1080p", "magnet:?xt=urn:btih:abc")];
        assert!(
            is_suspicious_single_result("dune", &results, "demo", &history).is_none(),
            "first query can be legitimate"
        );
        assert!(
            is_suspicious_single_result("dune part two", &results, "demo", &history).is_some(),
            "same lone result for a different query is a broken plugin"
        );
    }

    #[test]
    fn same_query_repeating_is_not_flagged_as_plugin_broken() {
        let history = Arc::new(Mutex::new(HashMap::new()));
        let results = vec![result("Dune.2021.1080p", "magnet:?xt=urn:btih:abc")];
        assert!(is_suspicious_single_result("dune", &results, "demo", &history).is_none());
        assert!(is_suspicious_single_result("dune", &results, "demo", &history).is_none());
    }
}
