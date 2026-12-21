//! Third-party metadata providers: API key storage, quota ledger, response
//! cache and provider fallback.
//!
//! Providers are optional and never required by the app. Lookups try TMDB
//! first and fall back to OMDb when the first provider has no key, is cooling
//! down, is out of daily budget or has no confident match. Keys live in
//! `<data_dir>/providers.json` (mode 0600 on Unix, written atomically), never
//! in settings rows, logs, UI state or backups. Responses are cached in the
//! `provider_cache` table so repeated titles do not spend quota again.

use crate::core::errors::Result as AppResult;
use crate::core::state::now_unix;
use crate::media::external::{
    self, EXTERNAL_ACCEPT_CONFIDENCE, ExternalKind, ExternalMatch, ExternalQuery, ProviderFailure,
    ProviderFailureKind, normalized_title, score_match,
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

/// One external metadata provider the app knows how to talk to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Tmdb,
    Omdb,
}

impl ProviderId {
    /// Lookup order: richer provider first, fallback second.
    pub const ALL: [ProviderId; 2] = [ProviderId::Tmdb, ProviderId::Omdb];

    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "tmdb",
            ProviderId::Omdb => "omdb",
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
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ProviderId::Tmdb => {
                "The Movie Database: titles, overviews, genres, posters and episode details. Requires a free TMDB API key (v3)."
            }
            ProviderId::Omdb => {
                "Open Movie Database: fallback titles, plots, genres and posters. Free plan: 1,000 requests per day."
            }
        }
    }

    pub fn key_placeholder(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "TMDB API key",
            ProviderId::Omdb => "OMDb API key",
        }
    }

    fn env_key(self) -> &'static str {
        match self {
            ProviderId::Tmdb => "TVP_TMDB_API_KEY",
            ProviderId::Omdb => "TVP_OMDB_API_KEY",
        }
    }

    pub fn env_key_name(self) -> &'static str {
        self.env_key()
    }

    /// Daily request budget on the provider's free plan, when it has one.
    pub fn daily_limit(self) -> Option<u32> {
        match self {
            ProviderId::Tmdb => None,
            ProviderId::Omdb => Some(1_000),
        }
    }

    /// Minimum spacing between requests. Keeps us far below provider rate
    /// limits without needing retries.
    fn min_interval(self) -> Duration {
        Duration::from_millis(250)
    }
}

/// Endpoint overrides (environment or tests). Image base is TMDB-only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    pub tmdb_base: String,
    pub tmdb_image_base: String,
    pub omdb_base: String,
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
            tmdb_base: read("TVP_TMDB_BASE_URL", DEFAULT_TMDB_BASE),
            tmdb_image_base: read("TVP_TMDB_IMAGE_BASE", DEFAULT_TMDB_IMAGE_BASE),
            omdb_base: read("TVP_OMDB_BASE_URL", DEFAULT_OMDB_BASE),
        }
    }

    fn base_for(&self, provider: ProviderId) -> &str {
        match provider {
            ProviderId::Tmdb => &self.tmdb_base,
            ProviderId::Omdb => &self.omdb_base,
        }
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
            KeyState::KeyRejected => "key_rejected",
            KeyState::CoolingDown => "cooling_down",
            KeyState::DailyLimitReached => "daily_limit_reached",
        }
    }

    /// Configured enough to be used for lookups.
    pub fn is_configured(self) -> bool {
        !matches!(self, KeyState::NotConfigured)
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
        f.debug_struct("SecretStore")
            .field("path", &self.path)
            .field("configured", &configured)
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
        std::env::var(provider.env_key())
            .ok()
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
            .user_agent(concat!("torrent-video-player/", env!("CARGO_PKG_VERSION")))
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

    fn config(&self, provider: ProviderId) -> Result<(String, String, String), ProviderFailure> {
        let store = self
            .store
            .lock()
            .map_err(|_| ProviderFailure::unavailable("provider key store unavailable"))?;
        let key = store
            .key(provider)
            .ok_or_else(ProviderFailure::invalid_key)?;
        let endpoints = self
            .endpoints
            .lock()
            .map_err(|_| ProviderFailure::unavailable("provider endpoints unavailable"))?;
        Ok((
            key,
            endpoints.base_for(provider).to_string(),
            endpoints.tmdb_image_base.clone(),
        ))
    }

    /// Store or replace a provider key. The key is validated, persisted and
    /// never returned or logged.
    pub fn set_key(&self, provider: ProviderId, key: &str) -> Result<ProviderStatus, String> {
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
        self.status(provider)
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
            ProviderFailureKind::Unavailable => UNAVAILABLE_COOLDOWN_SECS,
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

    /// Snapshot for the Settings screen and debug state. Runs no network I/O.
    pub fn statuses(&self) -> Vec<ProviderStatus> {
        ProviderId::ALL
            .into_iter()
            .map(|provider| self.status(provider))
            .collect()
    }

    pub fn status(&self, provider: ProviderId) -> ProviderStatus {
        let now = now_unix();
        let (source, usage_today) = match self.store.lock() {
            Ok(store) => (store.key_source(provider), store.usage_today(provider, now)),
            Err(_) => (KeySource::None, 0),
        };
        let key_state = if source == KeySource::None {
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
        };
        let last_test = self
            .runtime
            .lock()
            .ok()
            .and_then(|runtime| runtime.get(&provider).and_then(|r| r.last_test.clone()));
        ProviderStatus {
            provider,
            display_name: provider.display_name(),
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

    /// One HTTP GET through the cache and daily budget. The response body is
    /// returned verbatim; provider error bodies are classified and never
    /// cached.
    async fn cached_get(
        &self,
        provider: ProviderId,
        url: &str,
        cache_key: &str,
        ttl_secs: i64,
    ) -> Result<String, ProviderFailure> {
        let now = now_unix();
        if let Some(body) = self.cache.get(cache_key, now) {
            return Ok(body);
        }
        if self.daily_limit_reached(provider, now) {
            return Err(ProviderFailure::rate_limited());
        }
        self.throttle(provider).await;
        // Count the request before sending so a crash cannot make us forget it.
        if let Ok(mut store) = self.store.lock() {
            let _ = store.record_request(provider, now);
        }
        let response = self
            .client
            .get(url)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| {
                let reason = e.without_url();
                ProviderFailure::unavailable(format!("network error: {reason}"))
            })?;
        let status = response.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(ProviderFailure::invalid_key());
        }
        if status.as_u16() == 429 {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<u64>().ok());
            let mut failure = ProviderFailure::rate_limited();
            failure.retry_after_secs = retry_after;
            return Err(failure);
        }
        if !status.is_success() {
            return Err(ProviderFailure::unavailable(format!(
                "provider returned HTTP {}",
                status.as_u16()
            )));
        }
        let body = response.text().await.map_err(|e| {
            let reason = e.without_url();
            ProviderFailure::unavailable(format!("response unreadable: {reason}"))
        })?;
        // OMDb reports invalid keys and quota exhaustion as HTTP 200 bodies.
        if provider == ProviderId::Omdb
            && let Some(failure) = external::omdb_error_classify(&body)
        {
            return Err(failure);
        }
        self.cache.put(cache_key, provider, &body, now, ttl_secs);
        Ok(body)
    }

    /// Look up a title through the configured providers in priority order.
    /// Returns `Ok(None)` when no confident match exists, or `Err` with a
    /// sanitized summary when every configured provider failed.
    pub async fn lookup(&self, query: &ExternalQuery) -> Result<Option<ExternalMatch>, String> {
        if !self.enabled() {
            return Ok(None);
        }
        let now = now_unix();
        let mut errors: Vec<String> = Vec::new();
        for provider in ProviderId::ALL {
            let source = self
                .store
                .lock()
                .map(|store| store.key_source(provider))
                .unwrap_or(KeySource::None);
            if source == KeySource::None {
                continue;
            }
            if self.key_rejected(provider) || self.cooling_down(provider) {
                continue;
            }
            if self.daily_limit_reached(provider, now) {
                continue;
            }
            let Ok((key, base, image_base)) = self.config(provider) else {
                continue;
            };
            let outcome = match provider {
                ProviderId::Tmdb => self.lookup_tmdb(&key, &base, &image_base, query).await,
                ProviderId::Omdb => self.lookup_omdb(&key, &base, query).await,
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
                format!("tmdb:{search_path}:{title_key}:y{year}")
            }
            None => format!("tmdb:{search_path}:{title_key}:y-"),
        };
        let url = build_url(base, search_path, &params);
        let body = self
            .cached_get(ProviderId::Tmdb, &url, &cache_key, SEARCH_TTL_SECS)
            .await?;
        let mut candidates =
            external::parse_search_response(&body, kind, query.category, image_base);
        if candidates.is_empty() && query.year.is_some() {
            // A year mismatch in the provider's filter can hide a valid result;
            // retry once without the year filter (cached separately).
            let retry_key = format!("tmdb:{search_path}:{title_key}:y-");
            let retry_url = build_url(
                base,
                search_path,
                &[("api_key", key), ("query", &query.title)],
            );
            let body = self
                .cached_get(ProviderId::Tmdb, &retry_url, &retry_key, SEARCH_TTL_SECS)
                .await?;
            candidates = external::parse_search_response(&body, kind, query.category, image_base);
        }
        let mut best: Option<ExternalMatch> = None;
        for mut candidate in candidates {
            candidate.confidence = score_match(
                &query.title,
                query.year,
                prefer_tv,
                &candidate.title,
                candidate.year,
                candidate.kind,
            );
            if candidate.confidence >= EXTERNAL_ACCEPT_CONFIDENCE
                && best
                    .as_ref()
                    .is_none_or(|current| candidate.confidence > current.confidence)
            {
                best = Some(candidate);
            }
        }
        let Some(mut matched) = best else {
            return Ok(None);
        };
        if matched.kind == ExternalKind::Tv
            && let (Some(season), Some(episode)) = (query.season, query.episode)
        {
            let path = format!("tv/{}/season/{season}", matched.external_id);
            let url = build_url(base, &path, &[("api_key", key)]);
            let cache_key = format!("tmdb:season:{}:{season}", matched.external_id);
            if let Ok(body) = self
                .cached_get(ProviderId::Tmdb, &url, &cache_key, DETAILS_TTL_SECS)
                .await
                && let Some(info) = external::parse_episode_response(&body, episode, image_base)
            {
                matched.episode_title = info.title;
                matched.episode_thumbnail_url = info.thumbnail_url;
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
                format!("omdb:search:{type_param}:{title_key}:y{year}")
            }
            None => format!("omdb:search:{type_param}:{title_key}:y-"),
        };
        let url = build_url(base, "", &params);
        let body = self
            .cached_get(ProviderId::Omdb, &url, &cache_key, SEARCH_TTL_SECS)
            .await?;
        let mut candidates = external::parse_omdb_search(&body, query.category)?;
        if candidates.is_empty() && query.year.is_some() {
            let retry_key = format!("omdb:search:{type_param}:{title_key}:y-");
            let retry_url = build_url(
                base,
                "",
                &[("apikey", key), ("s", &query.title), ("type", type_param)],
            );
            let body = self
                .cached_get(ProviderId::Omdb, &retry_url, &retry_key, SEARCH_TTL_SECS)
                .await?;
            candidates = external::parse_omdb_search(&body, query.category)?;
        }
        let mut best: Option<ExternalMatch> = None;
        for mut candidate in candidates {
            candidate.confidence = score_match(
                &query.title,
                query.year,
                prefer_tv,
                &candidate.title,
                candidate.year,
                candidate.kind,
            );
            if candidate.confidence >= EXTERNAL_ACCEPT_CONFIDENCE
                && best
                    .as_ref()
                    .is_none_or(|current| candidate.confidence > current.confidence)
            {
                best = Some(candidate);
            }
        }
        let Some(mut matched) = best else {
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
        let details_key = format!("omdb:details:{}", matched.external_id);
        match self
            .cached_get(
                ProviderId::Omdb,
                &details_url,
                &details_key,
                DETAILS_TTL_SECS,
            )
            .await
        {
            Ok(body) => {
                if let Ok(details) = external::parse_omdb_details(&body) {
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
            }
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

    /// Test a key without storing it. `typed_key` is used when the user pasted
    /// a new key into the Settings field; otherwise the configured key is
    /// tested. Costs one provider request when a request is sent.
    pub async fn test_key(
        &self,
        provider: ProviderId,
        typed_key: Option<&str>,
    ) -> ProviderTestResult {
        let key = match typed_key.map(str::trim).filter(|key| !key.is_empty()) {
            Some(key) => match validate_key(key) {
                Ok(key) => key,
                Err(message) => return ProviderTestResult::failed(message),
            },
            None => match self.store.lock().ok().and_then(|store| store.key(provider)) {
                Some(key) => key,
                None => return ProviderTestResult::failed("No API key configured"),
            },
        };
        let Ok(endpoints) = self.endpoints.lock().map(|e| e.clone()) else {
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
        let (url, base) = match provider {
            ProviderId::Tmdb => (
                build_url(&endpoints.tmdb_base, "configuration", &[("api_key", &key)]),
                endpoints.tmdb_base.clone(),
            ),
            ProviderId::Omdb => (
                build_url(
                    &endpoints.omdb_base,
                    "",
                    &[("apikey", &key), ("s", "test"), ("type", "movie")],
                ),
                endpoints.omdb_base.clone(),
            ),
        };
        let _ = base;
        let result = match self.client.get(&url).timeout(self.timeout).send().await {
            Err(error) => {
                let reason = error.without_url();
                let failure = ProviderFailure::unavailable(format!("network error: {reason}"));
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
                            let reason = error.without_url();
                            ProviderTestResult::failed(format!("Response unreadable: {reason}"))
                        }
                        Ok(body) => {
                            let failure = if provider == ProviderId::Omdb {
                                external::omdb_error_classify(&body)
                            } else {
                                None
                            };
                            match failure {
                                Some(failure) => {
                                    self.note_failure(provider, &failure);
                                    ProviderTestResult::failed(failure.message)
                                }
                                None => {
                                    self.reset_failures(provider);
                                    ProviderTestResult::ok()
                                }
                            }
                        }
                    }
                }
            }
        };
        if let Ok(mut runtime) = self.runtime.lock() {
            runtime.entry(provider).or_default().last_test = Some(result.clone());
        }
        result
    }

    /// Human line for the last test/status (used in logs and notices).
    pub fn test_notice(provider: ProviderId, result: &ProviderTestResult) -> String {
        if result.ok {
            success_message(provider)
        } else {
            format!("{}: {}", provider.display_name(), result.message)
        }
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
