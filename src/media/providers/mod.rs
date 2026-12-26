//! Third-party provider platform: capabilities, API key storage, quota
//! ledger, response cache, request engine and metadata/availability services.
//!
//! Providers are optional and never required by the app. Metadata lookups try
//! TMDB first and fall back through opt-in keyless providers (TVmaze, AniList)
//! and OMDb when a provider has no key / is disabled, is cooling down, is out
//! of daily budget or has no confident match. Keys live in
//! `<data_dir>/providers.json` (mode 0600 on Unix, written atomically), never
//! in settings rows, logs, UI state or backups. Responses are cached in the
//! `provider_cache` table so repeated titles do not spend quota again.
//!
//! Capabilities are modelled separately from metadata lookup: availability
//! links (TMDB Watch Providers / JustWatch) are a distinct capability in
//! [`crate::media::availability`], not a metadata fallback entry.

mod anilist;
mod tvmaze;

use crate::core::errors::Result as AppResult;
use crate::core::state::now_unix;
use crate::media::availability::{self, AvailabilityInfo};
use crate::media::classify::VideoCategory;
use crate::media::external;
use crate::media::external::{
    ExternalKind, ExternalMatch, ExternalQuery, ProviderFailure, ProviderFailureKind,
    evaluate_candidate, normalized_title,
};
use crate::persistence::Database;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Search responses (including "no confident match") stay cached this long.
pub const SEARCH_TTL_SECS: i64 = 7 * 24 * 60 * 60;
/// Season/episode and detail responses stay cached this long.
pub const DETAILS_TTL_SECS: i64 = 30 * 24 * 60 * 60;
/// Cooldown after a provider asked us to slow down (HTTP 429 / quota).
const RATE_LIMIT_COOLDOWN_SECS: i64 = 15 * 60;
/// Cooldown after network/HTTP errors before trying a provider again.
const UNAVAILABLE_COOLDOWN_SECS: i64 = 60;

const DEFAULT_TMDB_BASE: &str = "https://api.themoviedb.org/3";
const DEFAULT_TMDB_IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w342";
const DEFAULT_OMDB_BASE: &str = "https://www.omdbapi.com";
const DEFAULT_TVMAZE_BASE: &str = "https://api.tvmaze.com";
const DEFAULT_ANILIST_BASE: &str = "https://graphql.anilist.co";

/// Version prefix for all cache keys (bump when normalized request identity or
/// cached payload shape changes).
pub const CACHE_SCHEMA_VERSION: &str = "v1";

/// Capability a provider can supply. Capabilities are distinct: a provider
/// listed for metadata lookup is not assumed to provide subtitles, skip
/// timestamps, availability links or account sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Metadata,
    Artwork,
    Subtitles,
    SkipTimestamps,
    Availability,
    AccountSync,
}

impl Capability {
    pub fn as_str(self) -> &'static str {
        match self {
            Capability::Metadata => "metadata",
            Capability::Artwork => "artwork",
            Capability::Subtitles => "subtitles",
            Capability::SkipTimestamps => "skip_timestamps",
            Capability::Availability => "availability",
            Capability::AccountSync => "account_sync",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Capability::Metadata => "Metadata",
            Capability::Artwork => "Artwork",
            Capability::Subtitles => "Subtitles",
            Capability::SkipTimestamps => "Skip markers",
            Capability::Availability => "Availability",
            Capability::AccountSync => "Account sync",
        }
    }
}

/// One external provider the app knows how to talk to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Tmdb,
    Omdb,
    Tvmaze,
    Anilist,
}

impl ProviderId {
    /// Display/settings order. Metadata lookup order is query-dependent (see
    /// [`ProviderId::metadata_order`]).
    pub const ALL: [ProviderId; 4] = [
        ProviderId::Tmdb,
        ProviderId::Omdb,
        ProviderId::Tvmaze,
        ProviderId::Anilist,
    ];

    /// Providers that can run a metadata lookup for `category`, in priority
    /// order. TMDB first; anime prefers AniList before generic TV data; TVmaze
    /// is the TV fallback; OMDb is the last generic fallback.
    pub fn metadata_order(category: VideoCategory) -> Vec<ProviderId> {
        if category == VideoCategory::Anime {
            vec![
                ProviderId::Tmdb,
                ProviderId::Anilist,
                ProviderId::Tvmaze,
                ProviderId::Omdb,
            ]
        } else {
            vec![ProviderId::Tmdb, ProviderId::Tvmaze, ProviderId::Omdb]
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "tmdb",
            ProviderId::Omdb => "omdb",
            ProviderId::Tvmaze => "tvmaze",
            ProviderId::Anilist => "anilist",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str().eq_ignore_ascii_case(value.trim()))
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "TMDB",
            ProviderId::Omdb => "OMDb",
            ProviderId::Tvmaze => "TVmaze",
            ProviderId::Anilist => "AniList",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ProviderId::Tmdb => {
                "The Movie Database: titles, overviews, genres, posters, episode details and legal streaming availability (via JustWatch). Requires a free TMDB API key (v3)."
            }
            ProviderId::Omdb => {
                "Open Movie Database: fallback titles, plots, genres and posters. Free plan: 1,000 requests per day."
            }
            ProviderId::Tvmaze => {
                "TVmaze: TV series, seasons and episode metadata with artwork. No key needed. Free API data is CC BY-SA 4.0 (attribution required)."
            }
            ProviderId::Anilist => {
                "AniList: anime metadata with romaji/English/native titles, synonyms, episode stills and artwork. No key needed."
            }
        }
    }

    pub fn key_placeholder(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "TMDB API key",
            ProviderId::Omdb => "OMDb API key",
            ProviderId::Tvmaze | ProviderId::Anilist => "",
        }
    }

    pub fn requires_key(self) -> bool {
        matches!(self, ProviderId::Tmdb | ProviderId::Omdb)
    }

    pub fn capabilities(self) -> &'static [Capability] {
        match self {
            ProviderId::Tmdb => &[
                Capability::Metadata,
                Capability::Artwork,
                Capability::Availability,
            ],
            ProviderId::Omdb => &[Capability::Metadata, Capability::Artwork],
            ProviderId::Tvmaze => &[Capability::Metadata, Capability::Artwork],
            ProviderId::Anilist => &[Capability::Metadata, Capability::Artwork],
        }
    }

    fn env_key(self) -> Option<&'static str> {
        match self {
            ProviderId::Tmdb => Some("SWARMIO_TMDB_API_KEY"),
            ProviderId::Omdb => Some("SWARMIO_OMDB_API_KEY"),
            ProviderId::Tvmaze | ProviderId::Anilist => None,
        }
    }

    pub fn env_key_name(self) -> &'static str {
        self.env_key().unwrap_or("")
    }

    /// Daily request budget on the provider's free plan, when it has one.
    pub fn daily_limit(self) -> Option<u32> {
        match self {
            ProviderId::Tmdb => None,
            ProviderId::Omdb => Some(1_000),
            // TVmaze: 20 calls / 10 s per IP; AniList: 30–90 calls / min.
            ProviderId::Tvmaze | ProviderId::Anilist => None,
        }
    }

    /// Minimum spacing between requests. Keeps us below documented rate
    /// limits without needing retries:
    /// - TVmaze public API: 20 calls / 10 s per IP -> 600 ms (100/min).
    /// - AniList: currently degraded to 30 requests / min -> 2000 ms (30/min).
    fn min_interval(self) -> Duration {
        match self {
            ProviderId::Tmdb | ProviderId::Omdb => Duration::from_millis(250),
            ProviderId::Tvmaze => Duration::from_millis(600),
            ProviderId::Anilist => Duration::from_millis(2_000),
        }
    }

    /// Bounded automatic retries for transient failures (network errors,
    /// timeouts, HTTP 5xx). Every attempt is throttled and counted in quota.
    fn max_retries(self) -> u32 {
        match self {
            ProviderId::Tmdb | ProviderId::Tvmaze | ProviderId::Anilist => 1,
            ProviderId::Omdb => 0,
        }
    }
}

/// Endpoint overrides (environment or tests). Image base is TMDB-only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    pub tmdb_base: String,
    pub tmdb_image_base: String,
    pub omdb_base: String,
    pub tvmaze_base: String,
    pub anilist_base: String,
}

impl Endpoints {
    pub fn from_env() -> Self {
        let read = |name: &str, default: &str| {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        Self {
            tmdb_base: read("SWARMIO_TMDB_BASE_URL", DEFAULT_TMDB_BASE),
            tmdb_image_base: read("SWARMIO_TMDB_IMAGE_BASE", DEFAULT_TMDB_IMAGE_BASE),
            omdb_base: read("SWARMIO_OMDB_BASE_URL", DEFAULT_OMDB_BASE),
            tvmaze_base: read("SWARMIO_TVMAZE_BASE_URL", DEFAULT_TVMAZE_BASE),
            anilist_base: read("SWARMIO_ANILIST_BASE_URL", DEFAULT_ANILIST_BASE),
        }
    }

    fn base_for(&self, provider: ProviderId) -> &str {
        match provider {
            ProviderId::Tmdb => &self.tmdb_base,
            ProviderId::Omdb => &self.omdb_base,
            ProviderId::Tvmaze => &self.tvmaze_base,
            ProviderId::Anilist => &self.anilist_base,
        }
    }
}

impl ProviderId {
    fn is_enabled_in(self, data: &PersistedProviders) -> bool {
        data.enabled.get(self.as_str()).copied().unwrap_or(false)
    }
}

/// Where a provider's key comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    None,
    Stored,
    Environment,
}

/// UI-facing state of one provider. Never carries the key itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProviderStatus {
    pub provider: ProviderId,
    pub display_name: &'static str,
    pub requires_key: bool,
    /// Usable right now (key present for keyed providers, opt-in toggle for
    /// keyless providers; not rejected/cooling/out of budget).
    pub enabled: bool,
    pub capabilities: Vec<Capability>,
    pub key_state: KeyState,
    pub usage_today: u32,
    pub daily_limit: Option<u32>,
    pub cached_responses: usize,
    pub last_test: Option<ProviderTestResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyState {
    NotConfigured,
    Configured,
    ConfiguredFromEnvironment,
    /// Keyless provider that the user has not opted into.
    Disabled,
    KeyRejected,
    CoolingDown,
    DailyLimitReached,
}

impl KeyState {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyState::NotConfigured => "not_configured",
            KeyState::Configured => "configured",
            KeyState::ConfiguredFromEnvironment => "configured_from_environment",
            KeyState::Disabled => "disabled",
            KeyState::KeyRejected => "key_rejected",
            KeyState::CoolingDown => "cooling_down",
            KeyState::DailyLimitReached => "daily_limit_reached",
        }
    }

    /// A key is configured or a keyless provider is enabled.
    pub fn is_configured(self) -> bool {
        matches!(
            self,
            KeyState::Configured | KeyState::ConfiguredFromEnvironment
        )
    }
}

/// Result of an explicit "Test" from Settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProviderTestResult {
    pub ok: bool,
    /// Short message safe to display (never the key or a URL).
    pub message: String,
}

impl ProviderTestResult {
    fn ok() -> Self {
        Self {
            ok: true,
            message: "Connection OK".to_string(),
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct UsageEntry {
    day: i64,
    count: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistedProviders {
    #[serde(default)]
    keys: BTreeMap<String, String>,
    #[serde(default)]
    usage: BTreeMap<String, UsageEntry>,
    /// Non-secret opt-in flags for keyless providers (absent = disabled).
    #[serde(default)]
    enabled: BTreeMap<String, bool>,
}

/// Days since the Unix epoch; a new UTC day resets daily counters.
fn day_number(now: i64) -> i64 {
    now.div_euclid(86_400)
}

/// Key + daily usage store backed by `<data_dir>/providers.json`.
///
/// Custom `Debug` never prints keys. On Unix the file is created with mode
/// 0600 and written via a temporary file + rename.
pub struct SecretStore {
    path: PathBuf,
    data: PersistedProviders,
}

impl fmt::Debug for SecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let configured: Vec<&str> = ProviderId::ALL
            .iter()
            .filter(|p| self.data.keys.contains_key(p.as_str()))
            .map(|p| p.as_str())
            .collect();
        let enabled_keyless: Vec<&str> = ProviderId::ALL
            .iter()
            .filter(|p| !p.requires_key() && p.is_enabled_in(&self.data))
            .map(|p| p.as_str())
            .collect();
        f.debug_struct("SecretStore")
            .field("path", &self.path)
            .field("configured", &configured)
            .field("enabled_keyless", &enabled_keyless)
            .finish_non_exhaustive()
    }
}

impl SecretStore {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("providers.json");
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<PersistedProviders>(&text).ok())
            .unwrap_or_default();
        Self { path, data }
    }

    fn save(&self) -> AppResult<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
        }
        let json = serde_json::to_string_pretty(&self.data)
            .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
        let tmp = self.path.with_extension("json.tmp");
        {
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            use std::io::Write;
            let mut file = options
                .open(&tmp)
                .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
            file.write_all(json.as_bytes())
                .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
            file.write_all(b"\n")
                .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, &self.path)
            .map_err(|e| crate::core::errors::AppError::Persistence(e.to_string()))?;
        Ok(())
    }

    fn env_key(provider: ProviderId) -> Option<String> {
        provider
            .env_key()
            .and_then(|name| std::env::var(name).ok())
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
    }

    /// The effective key for a provider: the stored key, else the environment.
    pub fn key(&self, provider: ProviderId) -> Option<String> {
        self.data
            .keys
            .get(provider.as_str())
            .cloned()
            .or_else(|| Self::env_key(provider))
    }

    pub fn key_source(&self, provider: ProviderId) -> KeySource {
        if self.data.keys.contains_key(provider.as_str()) {
            KeySource::Stored
        } else if Self::env_key(provider).is_some() {
            KeySource::Environment
        } else {
            KeySource::None
        }
    }

    fn provider_enabled(&self, provider: ProviderId) -> bool {
        if provider.requires_key() {
            return self.key(provider).is_some();
        }
        provider.is_enabled_in(&self.data)
    }

    fn set_provider_enabled(&mut self, provider: ProviderId, enabled: bool) -> AppResult<()> {
        self.data
            .enabled
            .insert(provider.as_str().to_string(), enabled);
        self.save()
    }

    fn set_key(&mut self, provider: ProviderId, key: &str) -> AppResult<()> {
        self.data
            .keys
            .insert(provider.as_str().to_string(), key.to_string());
        self.save()
    }

    fn remove_key(&mut self, provider: ProviderId) -> AppResult<()> {
        self.data.keys.remove(provider.as_str());
        self.save()
    }

    pub fn usage_today(&self, provider: ProviderId, now: i64) -> u32 {
        let day = day_number(now);
        self.data
            .usage
            .get(provider.as_str())
            .filter(|entry| entry.day == day)
            .map(|entry| entry.count)
            .unwrap_or(0)
    }

    fn record_request(&mut self, provider: ProviderId, now: i64) -> AppResult<u32> {
        let day = day_number(now);
        let entry = self
            .data
            .usage
            .entry(provider.as_str().to_string())
            .or_default();
        if entry.day != day {
            entry.day = day;
            entry.count = 0;
        }
        entry.count = entry.count.saturating_add(1);
        let count = entry.count;
        self.save()?;
        Ok(count)
    }
}

/// Cache facade over the `provider_cache` table. Works without a database
/// (in-memory test coordinators): every read misses and writes are no-ops.
pub struct ProviderCache {
    db: Option<Arc<Database>>,
}

impl fmt::Debug for ProviderCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderCache")
            .field("backed_by_database", &self.db.is_some())
            .finish()
    }
}

impl ProviderCache {
    fn new(db: Option<Arc<Database>>) -> Self {
        Self { db }
    }

    fn get(&self, key: &str, now: i64) -> Option<String> {
        self.db
            .as_ref()
            .and_then(|db| db.provider_cache_get(key, now).ok().flatten())
    }

    fn put(&self, key: &str, provider: ProviderId, payload: &str, now: i64, ttl_secs: i64) {
        if let Some(db) = &self.db {
            let _ = db.provider_cache_put(key, provider.as_str(), payload, now, now + ttl_secs);
        }
    }

    pub fn clear_provider(&self, provider: ProviderId) -> usize {
        self.db
            .as_ref()
            .and_then(|db| db.provider_cache_clear_provider(provider.as_str()).ok())
            .unwrap_or(0)
    }

    pub fn clear_all(&self) -> usize {
        self.db
            .as_ref()
            .and_then(|db| db.provider_cache_clear_all().ok())
            .unwrap_or(0)
    }

    pub fn purge_expired(&self, now: i64) {
        if let Some(db) = &self.db {
            let _ = db.provider_cache_purge_expired(now);
        }
    }

    pub fn count(&self, provider: Option<ProviderId>, now: i64) -> usize {
        self.db
            .as_ref()
            .and_then(|db| {
                db.provider_cache_count(provider.map(ProviderId::as_str), now)
                    .ok()
            })
            .unwrap_or(0)
    }
}

#[derive(Default)]
struct ProviderRuntime {
    last_request_at: Option<Instant>,
    unavailable_until: Option<Instant>,
    key_rejected: bool,
    last_test: Option<ProviderTestResult>,
}

/// Shared provider service owned by the coordinator.
pub struct ProviderService {
    store: Mutex<SecretStore>,
    runtime: Mutex<BTreeMap<ProviderId, ProviderRuntime>>,
    cache: ProviderCache,
    endpoints: Mutex<Endpoints>,
    client: reqwest::Client,
    enabled: AtomicBool,
    timeout: Duration,
}

impl fmt::Debug for ProviderService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderService")
            .field("enabled", &self.enabled.load(Ordering::Relaxed))
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

fn build_url(base: &str, path: &str, params: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        serializer.append_pair(key, value);
    }
    let base = base.trim_end_matches('/');
    let path = path.trim_matches('/');
    if path.is_empty() {
        format!("{base}/?{}", serializer.finish())
    } else {
        format!("{base}/{path}?{}", serializer.finish())
    }
}

/// Validate a user-entered API key without echoing it back in errors.
fn validate_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Enter an API key first".to_string());
    }
    if key.len() > 512 || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(
            "That does not look like an API key (use the plain key, no spaces)".to_string(),
        );
    }
    Ok(key.to_string())
}

fn success_message(provider: ProviderId) -> String {
    format!("{} key accepted", provider.display_name())
}

impl ProviderService {
    pub fn new(data_dir: &Path, db: Option<Arc<Database>>, enabled: bool) -> Self {
        let store = SecretStore::load(data_dir);
        let cache = ProviderCache::new(db);
        cache.purge_expired(now_unix());
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .user_agent(concat!("swarmio/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            store: Mutex::new(store),
            runtime: Mutex::new(BTreeMap::new()),
            cache,
            endpoints: Mutex::new(Endpoints::from_env()),
            client,
            enabled: AtomicBool::new(enabled),
            timeout: Duration::from_secs(8),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    /// Override provider endpoints (tests, or future custom deployments).
    pub fn set_endpoints(&self, endpoints: Endpoints) {
        if let Ok(mut current) = self.endpoints.lock() {
            *current = endpoints;
        }
    }

    fn endpoints_snapshot(&self) -> Result<Endpoints, ProviderFailure> {
        self.endpoints
            .lock()
            .map(|endpoints| endpoints.clone())
            .map_err(|_| ProviderFailure::unavailable("provider endpoints unavailable"))
    }

    /// Key, base URL and image base for a keyed provider.
    fn keyed_config(
        &self,
        provider: ProviderId,
    ) -> Result<(String, String, String), ProviderFailure> {
        let store = self
            .store
            .lock()
            .map_err(|_| ProviderFailure::unavailable("provider key store unavailable"))?;
        let key = store
            .key(provider)
            .ok_or_else(ProviderFailure::invalid_key)?;
        let endpoints = self.endpoints_snapshot()?;
        Ok((
            key,
            endpoints.base_for(provider).to_string(),
            endpoints.tmdb_image_base.clone(),
        ))
    }

    /// Base URL and image base for a keyless provider.
    fn keyless_config(&self, provider: ProviderId) -> Result<(String, String), ProviderFailure> {
        let endpoints = self.endpoints_snapshot()?;
        Ok((
            endpoints.base_for(provider).to_string(),
            endpoints.tmdb_image_base.clone(),
        ))
    }

    /// Store or replace a keyed provider's API key. The key is validated,
    /// persisted and never returned or logged.
    pub fn set_key(&self, provider: ProviderId, key: &str) -> Result<ProviderStatus, String> {
        if !provider.requires_key() {
            return Err(format!(
                "{} does not use an API key",
                provider.display_name()
            ));
        }
        let key = validate_key(key)?;
        let mut store = self
            .store
            .lock()
            .map_err(|_| "provider key store unavailable".to_string())?;
        store
            .set_key(provider, &key)
            .map_err(|e| format!("could not store the key: {e}"))?;
        drop(store);
        self.reset_failures(provider);
        crate::logging::log(
            "providers",
            format!("key updated provider={}", provider.as_str()),
        );
        Ok(self.status(provider))
    }

    pub fn remove_key(&self, provider: ProviderId) -> ProviderStatus {
        if provider.requires_key() {
            if let Ok(mut store) = self.store.lock() {
                let _ = store.remove_key(provider);
            }
            self.reset_failures(provider);
            // Remove cached responses fetched through this provider.
            self.cache.clear_provider(provider);
            crate::logging::log(
                "providers",
                format!("key removed provider={}", provider.as_str()),
            );
        }
        self.status(provider)
    }

    /// Opt a keyless provider in or out. Disabling clears its cache so the
    /// next enable starts clean (mirrors removing a key).
    pub fn set_provider_enabled(
        &self,
        provider: ProviderId,
        enabled: bool,
    ) -> Result<ProviderStatus, String> {
        if provider.requires_key() {
            return Err(format!(
                "{} uses an API key; save or remove the key instead",
                provider.display_name()
            ));
        }
        let mut store = self
            .store
            .lock()
            .map_err(|_| "provider key store unavailable".to_string())?;
        store
            .set_provider_enabled(provider, enabled)
            .map_err(|e| format!("could not store the provider setting: {e}"))?;
        drop(store);
        self.reset_failures(provider);
        if !enabled {
            self.cache.clear_provider(provider);
        }
        crate::logging::log(
            "providers",
            format!(
                "provider {} provider={}",
                if enabled { "enabled" } else { "disabled" },
                provider.as_str()
            ),
        );
        Ok(self.status(provider))
    }

    pub fn clear_cache(&self) -> usize {
        let removed = self.cache.clear_all();
        crate::logging::log("providers", format!("cache cleared entries={removed}"));
        removed
    }

    fn reset_failures(&self, provider: ProviderId) {
        if let Ok(mut runtime) = self.runtime.lock() {
            let entry = runtime.entry(provider).or_default();
            entry.unavailable_until = None;
            entry.key_rejected = false;
            entry.last_test = None;
        }
    }

    fn note_failure(&self, provider: ProviderId, failure: &ProviderFailure) {
        let cooldown = match failure.kind {
            ProviderFailureKind::InvalidKey => {
                if let Ok(mut runtime) = self.runtime.lock() {
                    runtime.entry(provider).or_default().key_rejected = true;
                }
                return;
            }
            ProviderFailureKind::RateLimited => failure
                .retry_after_secs
                .map(|secs| secs.clamp(30, 6 * 3600) as i64)
                .unwrap_or(RATE_LIMIT_COOLDOWN_SECS),
            ProviderFailureKind::Unavailable
            | ProviderFailureKind::Timeout
            | ProviderFailureKind::ProviderError
            | ProviderFailureKind::MalformedResponse => UNAVAILABLE_COOLDOWN_SECS,
        };
        if let Ok(mut runtime) = self.runtime.lock() {
            let entry = runtime.entry(provider).or_default();
            entry.unavailable_until =
                Some(Instant::now() + Duration::from_secs(cooldown.max(1) as u64));
        }
    }

    fn cooling_down(&self, provider: ProviderId) -> bool {
        self.runtime
            .lock()
            .ok()
            .and_then(|runtime| runtime.get(&provider).and_then(|r| r.unavailable_until))
            .is_some_and(|until| Instant::now() < until)
    }

    fn key_rejected(&self, provider: ProviderId) -> bool {
        self.runtime
            .lock()
            .ok()
            .and_then(|runtime| runtime.get(&provider).map(|r| r.key_rejected))
            .unwrap_or(false)
    }

    fn daily_limit_reached(&self, provider: ProviderId, now: i64) -> bool {
        let Some(limit) = provider.daily_limit() else {
            return false;
        };
        self.store
            .lock()
            .map(|store| store.usage_today(provider, now) >= limit)
            .unwrap_or(false)
    }

    /// Whether a provider is configured/enabled and not blocked by a failure.
    fn provider_available(&self, provider: ProviderId, now: i64) -> bool {
        let configured = self
            .store
            .lock()
            .map(|store| store.provider_enabled(provider))
            .unwrap_or(false);
        configured
            && !self.key_rejected(provider)
            && !self.cooling_down(provider)
            && !self.daily_limit_reached(provider, now)
    }

    /// Snapshot for the Settings screen and debug state. Runs no network I/O.
    pub fn statuses(&self) -> Vec<ProviderStatus> {
        ProviderId::ALL
            .into_iter()
            .map(|provider| self.status(provider))
            .collect()
    }

    pub fn status(&self, provider: ProviderId) -> ProviderStatus {
        let now = now_unix();
        let (source, enabled_flag, usage_today) = match self.store.lock() {
            Ok(store) => (
                store.key_source(provider),
                store.provider_enabled(provider),
                store.usage_today(provider, now),
            ),
            Err(_) => (KeySource::None, false, 0),
        };
        let key_state = if provider.requires_key() {
            if source == KeySource::None {
                KeyState::NotConfigured
            } else if self.key_rejected(provider) {
                KeyState::KeyRejected
            } else if self.cooling_down(provider) {
                KeyState::CoolingDown
            } else if self.daily_limit_reached(provider, now) {
                KeyState::DailyLimitReached
            } else if source == KeySource::Environment {
                KeyState::ConfiguredFromEnvironment
            } else {
                KeyState::Configured
            }
        } else if !enabled_flag {
            KeyState::Disabled
        } else if self.cooling_down(provider) {
            KeyState::CoolingDown
        } else if self.daily_limit_reached(provider, now) {
            KeyState::DailyLimitReached
        } else {
            KeyState::Configured
        };
        let enabled = key_state.is_configured();
        let last_test = self
            .runtime
            .lock()
            .ok()
            .and_then(|runtime| runtime.get(&provider).and_then(|r| r.last_test.clone()));
        ProviderStatus {
            provider,
            display_name: provider.display_name(),
            requires_key: provider.requires_key(),
            enabled,
            capabilities: provider.capabilities().to_vec(),
            key_state,
            usage_today,
            daily_limit: provider.daily_limit(),
            cached_responses: self.cache.count(Some(provider), now),
            last_test,
        }
    }

    pub fn cache_count(&self) -> usize {
        self.cache.count(None, now_unix())
    }

    /// Test hook: set today's usage counter for a provider.
    #[doc(hidden)]
    pub fn set_usage_for_test(&self, provider: ProviderId, count: u32) {
        if let Ok(mut store) = self.store.lock() {
            let day = day_number(now_unix());
            store
                .data
                .usage
                .insert(provider.as_str().to_string(), UsageEntry { day, count });
            let _ = store.save();
        }
    }

    /// Wait until the provider's minimum request interval has passed.
    async fn throttle(&self, provider: ProviderId) {
        let wait = {
            let Ok(mut runtime) = self.runtime.lock() else {
                return;
            };
            let entry = runtime.entry(provider).or_default();
            let now = Instant::now();
            match entry.last_request_at {
                Some(last) => {
                    let earliest = last + provider.min_interval();
                    if now < earliest {
                        entry.last_request_at = Some(earliest);
                        earliest - now
                    } else {
                        entry.last_request_at = Some(now);
                        Duration::ZERO
                    }
                }
                None => {
                    entry.last_request_at = Some(now);
                    Duration::ZERO
                }
            }
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }

    /// One HTTP request through the cache, rate limiter, quota ledger and
    /// bounded transient retry. The response body is returned verbatim; only
    /// callers cache it, after validating/parsing it, so malformed responses
    /// and provider error bodies never enter the cache.
    async fn fetched(
        &self,
        provider: ProviderId,
        request: FetchRequest<'_>,
        cache_key: &str,
    ) -> Result<FetchedBody, ProviderFailure> {
        let now = now_unix();
        if let Some(body) = self.cache.get(cache_key, now) {
            return Ok(FetchedBody {
                body,
                from_cache: true,
            });
        }
        let max_retries = provider.max_retries();
        let mut attempt = 0u32;
        loop {
            let attempt_now = now_unix();
            if self.daily_limit_reached(provider, attempt_now) {
                return Err(ProviderFailure::rate_limited());
            }
            self.throttle(provider).await;
            // Count every attempt before it is sent so a crash cannot make us
            // forget quota usage; retries are counted too.
            if let Ok(mut store) = self.store.lock() {
                let _ = store.record_request(provider, attempt_now);
            }
            let outcome = match &request {
                FetchRequest::Get(url) => self.send_get(provider, url).await,
                FetchRequest::PostJson(url, body) => self.send_post(provider, url, body).await,
            };
            match outcome {
                Ok(body) => {
                    return Ok(FetchedBody {
                        body,
                        from_cache: false,
                    });
                }
                Err((failure, retryable)) => {
                    if retryable && attempt < max_retries {
                        attempt += 1;
                        tokio::time::sleep(Duration::from_millis(250)).await;
                        continue;
                    }
                    return Err(failure);
                }
            }
        }
    }

    fn cache_store(&self, provider: ProviderId, cache_key: &str, body: &str, ttl_secs: i64) {
        self.cache
            .put(cache_key, provider, body, now_unix(), ttl_secs);
    }

    async fn send_get(
        &self,
        provider: ProviderId,
        url: &str,
    ) -> Result<String, (ProviderFailure, bool)> {
        let response = self
            .client
            .get(url)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(request_error)?;
        self.interpret_response(provider, response).await
    }

    async fn send_post(
        &self,
        provider: ProviderId,
        url: &str,
        body: &str,
    ) -> Result<String, (ProviderFailure, bool)> {
        let response = self
            .client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .timeout(self.timeout)
            .send()
            .await
            .map_err(request_error)?;
        self.interpret_response(provider, response).await
    }

    async fn interpret_response(
        &self,
        provider: ProviderId,
        response: reqwest::Response,
    ) -> Result<String, (ProviderFailure, bool)> {
        let status = response.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err((ProviderFailure::invalid_key(), false));
        }
        if status.as_u16() == 429 {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<u64>().ok());
            let mut failure = ProviderFailure::rate_limited();
            failure.retry_after_secs = retry_after;
            return Err((failure, false));
        }
        // GraphQL validation errors come back as HTTP 400 with an errors body;
        // surface the body to the provider parser for classification.
        if status.as_u16() == 400 && provider == ProviderId::Anilist {
            return response.text().await.map_err(request_body_error);
        }
        if status.is_server_error() {
            return Err((
                ProviderFailure::unavailable(format!("provider returned HTTP {}", status.as_u16())),
                true,
            ));
        }
        if !status.is_success() {
            return Err((
                ProviderFailure::unavailable(format!("provider returned HTTP {}", status.as_u16())),
                false,
            ));
        }
        response.text().await.map_err(request_body_error)
    }

    /// Look up a title through configured providers in priority order.
    /// Returns `Ok(None)` when no confident match exists, or `Err` with a
    /// sanitized summary when every configured provider failed.
    pub async fn lookup(&self, query: &ExternalQuery) -> Result<Option<ExternalMatch>, String> {
        if !self.enabled() {
            return Ok(None);
        }
        let now = now_unix();
        let mut errors: Vec<String> = Vec::new();
        for provider in ProviderId::metadata_order(query.category) {
            if !self.provider_available(provider, now) {
                continue;
            }
            let outcome = match provider {
                ProviderId::Tmdb => match self.keyed_config(provider) {
                    Ok((key, base, image_base)) => {
                        self.lookup_tmdb(&key, &base, &image_base, query).await
                    }
                    Err(_) => continue,
                },
                ProviderId::Omdb => match self.keyed_config(provider) {
                    Ok((key, base, _)) => self.lookup_omdb(&key, &base, query).await,
                    Err(_) => continue,
                },
                ProviderId::Tvmaze => match self.keyless_config(provider) {
                    Ok((base, _)) => tvmaze::lookup(self, &base, query).await,
                    Err(_) => continue,
                },
                ProviderId::Anilist => match self.keyless_config(provider) {
                    Ok((base, _)) => anilist::lookup(self, &base, query).await,
                    Err(_) => continue,
                },
            };
            match outcome {
                Ok(Some(matched)) => return Ok(Some(matched)),
                Ok(None) => {}
                Err(failure) => {
                    self.note_failure(provider, &failure);
                    errors.push(format!("{}: {}", provider.display_name(), failure.message));
                }
            }
        }
        if errors.is_empty() {
            Ok(None)
        } else {
            Err(errors.join("; "))
        }
    }

    async fn lookup_tmdb(
        &self,
        key: &str,
        base: &str,
        image_base: &str,
        query: &ExternalQuery,
    ) -> Result<Option<ExternalMatch>, ProviderFailure> {
        let prefer_tv = query.prefers_tv();
        let (kind, search_path) = if prefer_tv {
            (ExternalKind::Tv, "search/tv")
        } else {
            (ExternalKind::Movie, "search/movie")
        };
        let title_key = normalized_title(&query.title);
        let year_string = query.year.map(|year| year.to_string());
        let year_param = if prefer_tv {
            "first_air_date_year"
        } else {
            "year"
        };
        let mut params: Vec<(&str, &str)> = vec![("api_key", key), ("query", &query.title)];
        let cache_key = match &year_string {
            Some(year) => {
                params.push((year_param, year.as_str()));
                format!("{CACHE_SCHEMA_VERSION}:tmdb:{search_path}:{title_key}:y{year}")
            }
            None => format!("{CACHE_SCHEMA_VERSION}:tmdb:{search_path}:{title_key}:y-"),
        };
        let url = build_url(base, search_path, &params);
        let fetched = self
            .fetched(ProviderId::Tmdb, FetchRequest::Get(&url), &cache_key)
            .await?;
        let mut candidates =
            external::parse_tmdb_search(&fetched.body, kind, query.category, image_base)?;
        if !fetched.from_cache {
            self.cache_store(ProviderId::Tmdb, &cache_key, &fetched.body, SEARCH_TTL_SECS);
        }
        if candidates.is_empty() && query.year.is_some() {
            // A year mismatch in the provider's filter can hide a valid result;
            // retry once without the year filter (cached separately).
            let retry_key = format!("{CACHE_SCHEMA_VERSION}:tmdb:{search_path}:{title_key}:y-");
            let retry_url = build_url(
                base,
                search_path,
                &[("api_key", key), ("query", &query.title)],
            );
            let fetched = self
                .fetched(ProviderId::Tmdb, FetchRequest::Get(&retry_url), &retry_key)
                .await?;
            candidates =
                external::parse_tmdb_search(&fetched.body, kind, query.category, image_base)?;
            if !fetched.from_cache {
                self.cache_store(ProviderId::Tmdb, &retry_key, &fetched.body, SEARCH_TTL_SECS);
            }
        }
        let Some(mut matched) = select_best_candidate(query, candidates) else {
            return Ok(None);
        };
        if matched.kind == ExternalKind::Tv
            && let (Some(season), Some(episode)) = (query.season, query.episode)
        {
            let path = format!("tv/{}/season/{season}", matched.external_id);
            let url = build_url(base, &path, &[("api_key", key)]);
            let cache_key = format!(
                "{CACHE_SCHEMA_VERSION}:tmdb:season:{}:{season}",
                matched.external_id
            );
            if let Ok(fetched) = self
                .fetched(ProviderId::Tmdb, FetchRequest::Get(&url), &cache_key)
                .await
            {
                let parsed = serde_json::from_str::<serde_json::Value>(&fetched.body)
                    .ok()
                    .and_then(|_| {
                        external::parse_episode_response(&fetched.body, episode, image_base)
                    });
                if !fetched.from_cache
                    && serde_json::from_str::<serde_json::Value>(&fetched.body).is_ok()
                {
                    self.cache_store(
                        ProviderId::Tmdb,
                        &cache_key,
                        &fetched.body,
                        DETAILS_TTL_SECS,
                    );
                }
                if let Some(info) = parsed {
                    matched.episode_title = info.title;
                    matched.episode_thumbnail_url = info.thumbnail_url;
                    matched.set_episode_note("applied");
                } else if parsed.is_none() {
                    matched.set_episode_note("skipped_unverified_order");
                }
            }
            matched.season_poster_url = matched.poster_url.clone();
        }
        Ok(Some(matched))
    }

    async fn lookup_omdb(
        &self,
        key: &str,
        base: &str,
        query: &ExternalQuery,
    ) -> Result<Option<ExternalMatch>, ProviderFailure> {
        let prefer_tv = query.prefers_tv();
        let type_param = if prefer_tv { "series" } else { "movie" };
        let title_key = normalized_title(&query.title);
        let year_string = query.year.map(|year| year.to_string());
        let mut params: Vec<(&str, &str)> =
            vec![("apikey", key), ("s", &query.title), ("type", type_param)];
        let cache_key = match &year_string {
            Some(year) => {
                params.push(("y", year.as_str()));
                format!("{CACHE_SCHEMA_VERSION}:omdb:search:{type_param}:{title_key}:y{year}")
            }
            None => format!("{CACHE_SCHEMA_VERSION}:omdb:search:{type_param}:{title_key}:y-"),
        };
        let url = build_url(base, "", &params);
        let fetched = self
            .fetched(ProviderId::Omdb, FetchRequest::Get(&url), &cache_key)
            .await?;
        let mut candidates = external::parse_omdb_search(&fetched.body, query.category)?;
        if !fetched.from_cache {
            self.cache_store(ProviderId::Omdb, &cache_key, &fetched.body, SEARCH_TTL_SECS);
        }
        if candidates.is_empty() && query.year.is_some() {
            let retry_key =
                format!("{CACHE_SCHEMA_VERSION}:omdb:search:{type_param}:{title_key}:y-");
            let retry_url = build_url(
                base,
                "",
                &[("apikey", key), ("s", &query.title), ("type", type_param)],
            );
            let fetched = self
                .fetched(ProviderId::Omdb, FetchRequest::Get(&retry_url), &retry_key)
                .await?;
            candidates = external::parse_omdb_search(&fetched.body, query.category)?;
            if !fetched.from_cache {
                self.cache_store(ProviderId::Omdb, &retry_key, &fetched.body, SEARCH_TTL_SECS);
            }
        }
        let Some(mut matched) = select_best_candidate(query, candidates) else {
            return Ok(None);
        };
        // Detail request (1 extra call) for plot, genres and the full poster.
        let details_url = build_url(
            base,
            "",
            &[
                ("apikey", key),
                ("i", &matched.external_id),
                ("plot", "short"),
            ],
        );
        let details_key = format!(
            "{CACHE_SCHEMA_VERSION}:omdb:details:{}",
            matched.external_id
        );
        match self
            .fetched(
                ProviderId::Omdb,
                FetchRequest::Get(&details_url),
                &details_key,
            )
            .await
        {
            Ok(fetched) => match external::parse_omdb_details(&fetched.body) {
                Ok(details) => {
                    if !fetched.from_cache {
                        self.cache_store(
                            ProviderId::Omdb,
                            &details_key,
                            &fetched.body,
                            DETAILS_TTL_SECS,
                        );
                    }
                    if details.overview.is_some() {
                        matched.overview = details.overview;
                    }
                    if !details.genres.is_empty() {
                        matched.genres = details.genres;
                    }
                    if details.poster_url.is_some() {
                        matched.poster_url = details.poster_url;
                    }
                }
                Err(failure) => self.note_failure(ProviderId::Omdb, &failure),
            },
            Err(failure) => {
                // Keep the matched title; remember the provider failure.
                self.note_failure(ProviderId::Omdb, &failure);
            }
        }
        if matched.kind == ExternalKind::Tv {
            matched.season_poster_url = matched.poster_url.clone();
        }
        Ok(Some(matched))
    }

    /// Streaming availability capability (TMDB Watch Providers / JustWatch).
    /// Separate from metadata lookup: never returns playable video sources,
    /// only legal offer links. Cached per title for 24 h (region is parsed
    /// locally, so switching region reuses the cached response).
    pub async fn fetch_availability(
        &self,
        kind: ExternalKind,
        tmdb_id: &str,
        region: &str,
    ) -> Result<Option<AvailabilityInfo>, String> {
        let Some(region) = availability::normalize_region(region) else {
            return Err("enter a two-letter region code (e.g. US)".to_string());
        };
        let path =
            availability::watch_providers_path(kind, tmdb_id).map_err(|failure| failure.message)?;
        let configured = self
            .store
            .lock()
            .map(|store| store.provider_enabled(ProviderId::Tmdb))
            .unwrap_or(false);
        if !configured {
            return Err("TMDB API key is not configured".to_string());
        }
        let now = now_unix();
        if !self.provider_available(ProviderId::Tmdb, now) {
            return Err("TMDB is not available right now".to_string());
        }
        let (key, base, image_base) = self
            .keyed_config(ProviderId::Tmdb)
            .map_err(|failure| format!("TMDB: {}", failure.message))?;
        let url = build_url(&base, &path, &[("api_key", &key)]);
        let cache_key = availability::cache_key(kind, tmdb_id);
        let fetched = match self
            .fetched(ProviderId::Tmdb, FetchRequest::Get(&url), &cache_key)
            .await
        {
            Ok(fetched) => fetched,
            Err(failure) => {
                self.note_failure(ProviderId::Tmdb, &failure);
                return Err(format!("TMDB: {}", failure.message));
            }
        };
        let parsed = match availability::parse_watch_providers(&fetched.body, &region, &image_base)
        {
            Ok(parsed) => parsed,
            Err(failure) => {
                self.note_failure(ProviderId::Tmdb, &failure);
                return Err(format!("TMDB: {}", failure.message));
            }
        };
        if !fetched.from_cache {
            self.cache_store(
                ProviderId::Tmdb,
                &cache_key,
                &fetched.body,
                availability::AVAILABILITY_TTL_SECS,
            );
        }
        Ok(parsed)
    }

    /// Test a provider configuration without storing anything. A typed key is
    /// used for keyed providers when present; keyless providers test their
    /// public endpoint. Costs one provider request when a request is sent.
    pub async fn test_provider(
        &self,
        provider: ProviderId,
        typed_key: Option<&str>,
    ) -> ProviderTestResult {
        let key = if provider.requires_key() {
            match typed_key.map(str::trim).filter(|key| !key.is_empty()) {
                Some(key) => match validate_key(key) {
                    Ok(key) => Some(key),
                    Err(message) => return ProviderTestResult::failed(message),
                },
                None => match self.store.lock().ok().and_then(|store| store.key(provider)) {
                    Some(key) => Some(key),
                    None => return ProviderTestResult::failed("No API key configured"),
                },
            }
        } else {
            None
        };
        let Ok(endpoints) = self.endpoints_snapshot() else {
            return ProviderTestResult::failed("Provider endpoints unavailable");
        };
        let now = now_unix();
        if self.daily_limit_reached(provider, now) {
            return ProviderTestResult::failed("Daily request limit reached; try again tomorrow");
        }
        self.throttle(provider).await;
        if let Ok(mut store) = self.store.lock() {
            let _ = store.record_request(provider, now);
        }
        let request = match provider {
            ProviderId::Tmdb => {
                let key = key.as_deref().unwrap_or_default();
                (
                    build_url(&endpoints.tmdb_base, "configuration", &[("api_key", key)]),
                    None,
                )
            }
            ProviderId::Omdb => {
                let key = key.as_deref().unwrap_or_default();
                (
                    build_url(
                        &endpoints.omdb_base,
                        "",
                        &[("apikey", key), ("s", "test"), ("type", "movie")],
                    ),
                    None,
                )
            }
            ProviderId::Tvmaze => (
                build_url(&endpoints.tvmaze_base, "search/shows", &[("q", "test")]),
                None,
            ),
            ProviderId::Anilist => (
                endpoints.anilist_base.clone(),
                Some(
                    r#"{"query":"{ Page(page: 1, perPage: 1) { media(search: \"test\", type: ANIME) { id } } }"}"#
                        .to_string(),
                ),
            ),
        };
        let (url, body) = request;
        let response = {
            let builder = if let Some(body) = body.as_deref() {
                self.client
                    .post(&url)
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(body.to_string())
            } else {
                self.client.get(&url)
            };
            builder.timeout(self.timeout).send().await
        };
        let result = match response {
            Err(error) => {
                let failure = if error.is_timeout() {
                    ProviderFailure::timeout()
                } else {
                    ProviderFailure::unavailable(format!("network error: {}", error.without_url()))
                };
                self.note_failure(provider, &failure);
                ProviderTestResult::failed(failure.message)
            }
            Ok(response) => {
                let status = response.status();
                if status.as_u16() == 401 || status.as_u16() == 403 {
                    self.note_failure(provider, &ProviderFailure::invalid_key());
                    ProviderTestResult::failed("The provider rejected this API key")
                } else if status.as_u16() == 429 {
                    let retry_after = response
                        .headers()
                        .get("retry-after")
                        .and_then(|value| value.to_str().ok())
                        .and_then(|value| value.trim().parse::<u64>().ok());
                    let mut failure = ProviderFailure::rate_limited();
                    failure.retry_after_secs = retry_after;
                    self.note_failure(provider, &failure);
                    ProviderTestResult::failed("Rate limit or daily quota reached")
                } else if !status.is_success() {
                    let failure = ProviderFailure::unavailable(format!(
                        "Provider returned HTTP {}",
                        status.as_u16()
                    ));
                    self.note_failure(provider, &failure);
                    ProviderTestResult::failed(failure.message)
                } else {
                    match response.text().await {
                        Err(error) => {
                            let failure = if error.is_timeout() {
                                ProviderFailure::timeout()
                            } else {
                                ProviderFailure::unavailable(format!(
                                    "response unreadable: {}",
                                    error.without_url()
                                ))
                            };
                            self.note_failure(provider, &failure);
                            ProviderTestResult::failed(failure.message)
                        }
                        Ok(body) => match self.validate_test_body(provider, &body) {
                            Ok(()) => {
                                self.reset_failures(provider);
                                ProviderTestResult::ok()
                            }
                            Err(failure) => {
                                self.note_failure(provider, &failure);
                                ProviderTestResult::failed(failure.message)
                            }
                        },
                    }
                }
            }
        };
        if let Ok(mut runtime) = self.runtime.lock() {
            runtime.entry(provider).or_default().last_test = Some(result.clone());
        }
        result
    }

    fn validate_test_body(&self, provider: ProviderId, body: &str) -> Result<(), ProviderFailure> {
        match provider {
            ProviderId::Omdb => {
                if let Some(failure) = external::omdb_error_classify(body) {
                    return Err(failure);
                }
                serde_json::from_str::<serde_json::Value>(body)
                    .map(|_| ())
                    .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))
            }
            ProviderId::Tmdb => {
                let value: serde_json::Value = serde_json::from_str(body).map_err(|_| {
                    ProviderFailure::malformed("the provider response was unreadable")
                })?;
                if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
                    return Err(ProviderFailure::provider_error(
                        "the provider reported an error",
                    ));
                }
                Ok(())
            }
            ProviderId::Tvmaze => {
                let value: serde_json::Value = serde_json::from_str(body).map_err(|_| {
                    ProviderFailure::malformed("the provider response was unreadable")
                })?;
                if !value.is_array() && !value.is_object() {
                    return Err(ProviderFailure::malformed(
                        "the provider response had an unexpected shape",
                    ));
                }
                Ok(())
            }
            ProviderId::Anilist => {
                let value: serde_json::Value = serde_json::from_str(body).map_err(|_| {
                    ProviderFailure::malformed("the provider response was unreadable")
                })?;
                if let Some(errors) = value.get("errors").and_then(|v| v.as_array()) {
                    if !errors.is_empty() {
                        return Err(anilist::classify_graphql_errors(errors));
                    }
                    return Ok(());
                }
                if value.get("data").is_none() {
                    return Err(ProviderFailure::malformed(
                        "the provider response had an unexpected shape",
                    ));
                }
                Ok(())
            }
        }
    }

    /// Backwards-compatible alias for [`ProviderService::test_provider`].
    pub async fn test_key(
        &self,
        provider: ProviderId,
        typed_key: Option<&str>,
    ) -> ProviderTestResult {
        self.test_provider(provider, typed_key).await
    }

    /// Human line for the last test/status (used in logs and notices).
    pub fn test_notice(provider: ProviderId, result: &ProviderTestResult) -> String {
        if result.ok {
            if provider.requires_key() {
                success_message(provider)
            } else {
                format!("{}: {}", provider.display_name(), result.message)
            }
        } else {
            format!("{}: {}", provider.display_name(), result.message)
        }
    }
}

/// Select and score the best accepted candidate.
fn select_best_candidate(
    query: &ExternalQuery,
    candidates: Vec<ExternalMatch>,
) -> Option<ExternalMatch> {
    let mut best: Option<ExternalMatch> = None;
    for mut candidate in candidates {
        let accepted = evaluate_candidate(query, &mut candidate);
        if accepted
            && best
                .as_ref()
                .is_none_or(|current| candidate.confidence > current.confidence)
        {
            best = Some(candidate);
        }
    }
    best
}

enum FetchRequest<'a> {
    Get(&'a str),
    PostJson(&'a str, &'a str),
}

struct FetchedBody {
    body: String,
    from_cache: bool,
}

fn request_error(error: reqwest::Error) -> (ProviderFailure, bool) {
    if error.is_timeout() {
        (ProviderFailure::timeout(), true)
    } else {
        (
            ProviderFailure::unavailable(format!("network error: {}", error.without_url())),
            true,
        )
    }
}

fn request_body_error(error: reqwest::Error) -> (ProviderFailure, bool) {
    if error.is_timeout() {
        (ProviderFailure::timeout(), true)
    } else {
        (
            ProviderFailure::unavailable(format!("response unreadable: {}", error.without_url())),
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::classify::{VideoCategory, VideoFormat};
    use crate::media::external::ExternalQuery;

    fn query(title: &str, year: Option<u16>) -> ExternalQuery {
        ExternalQuery {
            title: title.to_string(),
            year,
            category: VideoCategory::Movie,
            format: VideoFormat::FeatureFilm,
            season: None,
            episode: None,
        }
    }

    #[test]
    fn secret_store_round_trips_and_redacts_debug() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = SecretStore::load(tmp.path());
        assert_eq!(store.key(ProviderId::Tmdb), None);
        store
            .set_key(ProviderId::Tmdb, "super-secret-tmdb-key")
            .unwrap();
        assert_eq!(
            store.key(ProviderId::Tmdb).as_deref(),
            Some("super-secret-tmdb-key")
        );
        assert_eq!(store.key_source(ProviderId::Tmdb), KeySource::Stored);
        // Debug never prints a key.
        let debug = format!("{store:?}");
        assert!(!debug.contains("super-secret"), "{debug}");
        // Reloads from disk.
        let reloaded = SecretStore::load(tmp.path());
        assert_eq!(
            reloaded.key(ProviderId::Tmdb).as_deref(),
            Some("super-secret-tmdb-key")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(tmp.path().join("providers.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        let mut store = reloaded;
        store.remove_key(ProviderId::Tmdb).unwrap();
        assert_eq!(store.key(ProviderId::Tmdb), None);
        let json = std::fs::read_to_string(tmp.path().join("providers.json")).unwrap();
        assert!(!json.contains("super-secret"));
    }

    #[test]
    fn daily_usage_counts_reset_on_a_new_day() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = SecretStore::load(tmp.path());
        let day_one = 20_000 * 86_400 + 100;
        assert_eq!(store.usage_today(ProviderId::Omdb, day_one), 0);
        assert_eq!(store.record_request(ProviderId::Omdb, day_one).unwrap(), 1);
        assert_eq!(store.record_request(ProviderId::Omdb, day_one).unwrap(), 2);
        assert_eq!(store.usage_today(ProviderId::Omdb, day_one), 2);
        let day_two = day_one + 86_400;
        assert_eq!(store.usage_today(ProviderId::Omdb, day_two), 0);
        assert_eq!(store.record_request(ProviderId::Omdb, day_two).unwrap(), 1);
        // Persisted.
        let reloaded = SecretStore::load(tmp.path());
        assert_eq!(reloaded.usage_today(ProviderId::Omdb, day_two), 1);
    }

    #[test]
    fn limit_reached_blocks_only_the_limited_provider() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let service = ProviderService::new(tmp.path(), Some(db), true);
        assert!(!service.daily_limit_reached(ProviderId::Omdb, now_unix()));
        if let Ok(mut store) = service.store.lock() {
            for _ in 0..1_000 {
                let _ = store.record_request(ProviderId::Omdb, now_unix());
            }
        }
        assert!(service.daily_limit_reached(ProviderId::Omdb, now_unix()));
        assert!(!service.daily_limit_reached(ProviderId::Tmdb, now_unix()));
        service.set_key(ProviderId::Omdb, "01234567").unwrap();
        assert_eq!(
            service.status(ProviderId::Omdb).key_state,
            KeyState::DailyLimitReached
        );
    }

    #[test]
    fn key_validation_rejects_empty_and_whitespace_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let service = ProviderService::new(tmp.path(), None, true);
        assert!(service.set_key(ProviderId::Tmdb, "   ").is_err());
        assert!(service.set_key(ProviderId::Tmdb, "two words").is_err());
        let status = service.set_key(ProviderId::Tmdb, "abc123").unwrap();
        assert_eq!(status.key_state, KeyState::Configured);
        let status = service.remove_key(ProviderId::Tmdb);
        assert_eq!(status.key_state, KeyState::NotConfigured);
    }

    #[test]
    fn provider_cache_honours_ttl_and_provider_scope() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let cache = ProviderCache::new(Some(db));
        let now = 20_000 * 86_400;
        cache.put(
            "tmdb:search:movie:dune:y2021",
            ProviderId::Tmdb,
            "{}",
            now,
            100,
        );
        assert_eq!(
            cache
                .get("tmdb:search:movie:dune:y2021", now + 50)
                .as_deref(),
            Some("{}")
        );
        assert_eq!(cache.get("tmdb:search:movie:dune:y2021", now + 100), None);
        assert_eq!(cache.count(Some(ProviderId::Tmdb), now + 50), 1);
        assert_eq!(cache.count(None, now + 50), 1);
        assert_eq!(cache.count(None, now + 100), 0);
        cache.put(
            "omdb:search:movie:dune:y2021",
            ProviderId::Omdb,
            "{}",
            now,
            100,
        );
        assert_eq!(cache.clear_provider(ProviderId::Tmdb), 1);
        assert_eq!(cache.count(Some(ProviderId::Omdb), now + 1), 1);
        assert_eq!(cache.clear_all(), 1);
        assert_eq!(cache.count(None, now + 1), 0);
    }

    #[test]
    fn disabled_service_makes_no_lookup() {
        let tmp = tempfile::tempdir().unwrap();
        let service = ProviderService::new(tmp.path(), None, false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let outcome = runtime.block_on(service.lookup(&query("Dune", Some(2021))));
        assert_eq!(outcome, Ok(None));
    }

    #[test]
    fn endpoints_build_urls_without_leaking_query_into_paths() {
        assert_eq!(
            build_url(
                "https://api.themoviedb.org/3",
                "search/movie",
                &[("query", "a b")]
            ),
            "https://api.themoviedb.org/3/search/movie?query=a+b"
        );
        assert_eq!(
            build_url("https://www.omdbapi.com/", "", &[("s", "dune")]),
            "https://www.omdbapi.com/?s=dune"
        );
    }
}
