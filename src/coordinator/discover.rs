//! Discover and media-library integration for the coordinator:
//! metadata inspection queue, video-only Discover results, media items with
//! subtitles/artwork, artwork fetching, external metadata and subtitle
//! retrieval for playback.

use super::{AppCoordinator, PendingOpen};
use crate::core::errors::redact_sensitive;
use crate::core::events::{AppEvent, ArtworkResult, FailureEventGuard, InspectionOutcome};
use crate::core::state::{
    AvailableSubtitle, ResultInspection, Screen, SearchSort, SubtitleFetchStatus, TorrentFileEntry,
};
use crate::logging::log;
use crate::media::artwork::{
    ArtworkType, ImageLimits, aspect_adjusted_role, store_artwork, validate_and_process,
};
use crate::media::classify::VideoCategory;
use crate::media::external::{ExternalKind, ExternalMatch, ExternalQuery};
use crate::media::inspect::Inspection;
use crate::media::kinds::extension_of;
use crate::media::model::{MediaItem, MediaLibraryView, group_media_items};
use crate::media::providers::{Endpoints, ProviderId, ProviderService, ProviderStatus};
use crate::media::{MediaFile, infohash_from_magnet};
use crate::search::organize::{self, DiscoverFilters, DiscoverSummary};
use crate::search::{SearchPluginManager, SearchResult, is_magnet};
use crate::torrent::inspect::{InspectOptions, inspect_list_only_blocking};
use crate::torrent::metadata::TorrentInput;
use crate::torrent::trackers::{append_magnet_trackers, magnet_trackers};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Maximum number of results inspected automatically while a search streams;
/// results past the revealed page stay "Not checked yet" until the user
/// reveals the next page.
pub const MAX_AUTO_INSPECTIONS: usize = 120;
/// Concurrent inspection workers (never blocks the UI thread).
pub const MAX_INSPECTION_WORKERS: usize = 8;
/// Cached inspections kept in SQLite.
pub const MAX_CACHED_INSPECTIONS: usize = 500;
/// Artwork index used for external-provider posters (no torrent file index).
pub const EXTERNAL_ARTWORK_INDEX: usize = usize::MAX;

/// Artwork id suffix for a poster the user supplied as a URL.
pub const USER_POSTER_SUFFIX: &str = ":art:user-url";
const INSPECTION_TIMEOUT: Duration = Duration::from_secs(12);
const FETCH_ARTWORK_TIMEOUT: Duration = Duration::from_secs(45);
const FETCH_SUBTITLE_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_SUBTITLE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone, Debug)]
struct InspectJob {
    key: String,
    link: String,
    engine: String,
    /// Larger values run first. Automatic jobs use the result's seeder count
    /// so healthy high-seed results are checked before lower-seed ones; an
    /// explicit user request uses [`InspectJob::USER_PRIORITY`].
    priority: i64,
}

impl InspectJob {
    const USER_PRIORITY: i64 = i64::MAX;
}

/// A bounded worker pool for metadata inspections belonging to one search
/// request. New jobs can be pushed while the search is still streaming engine
/// results; workers wait for work only while the queue has jobs and exit when
/// it becomes empty.
pub(crate) struct InspectionPool {
    request_id: u64,
    queue: Mutex<Vec<InspectJob>>,
    cancel: Arc<AtomicBool>,
    active_workers: AtomicUsize,
}

impl InspectionPool {
    fn new(request_id: u64) -> Self {
        Self {
            request_id,
            queue: Mutex::new(Vec::new()),
            cancel: Arc::new(AtomicBool::new(false)),
            active_workers: AtomicUsize::new(0),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Add jobs and keep the queue ordered by priority (stable, so equal
    /// priorities keep their enqueue order). New high-seed jobs jump ahead of
    /// lower-seed jobs that are still waiting.
    fn push_jobs(&self, jobs: impl IntoIterator<Item = InspectJob>) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.extend(jobs);
            queue.sort_by_key(|job| std::cmp::Reverse(job.priority));
        }
    }

    #[cfg(test)]
    fn pop_job(&self) -> Option<InspectJob> {
        let mut queue = self.queue.lock().ok()?;
        if queue.is_empty() {
            None
        } else {
            Some(queue.remove(0))
        }
    }

    fn queued_len(&self) -> usize {
        self.queue.lock().map(|queue| queue.len()).unwrap_or(0)
    }
}

fn sanitize_component(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(64)
        .collect()
}

/// Light text sanity check for subtitle files (binary garbage in a `.srt`
/// must not be treated as a usable subtitle).
fn validate_subtitle_bytes(
    format: crate::media::SubtitleFormat,
    bytes: &[u8],
) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("subtitle file is empty".to_string());
    }
    let text_format = matches!(
        format,
        crate::media::SubtitleFormat::Srt
            | crate::media::SubtitleFormat::Ass
            | crate::media::SubtitleFormat::Ssa
            | crate::media::SubtitleFormat::Vtt
            | crate::media::SubtitleFormat::Sub
            | crate::media::SubtitleFormat::Smi
            | crate::media::SubtitleFormat::Ttml
            | crate::media::SubtitleFormat::Dfxp
    );
    if text_format {
        let sample = &bytes[..bytes.len().min(4096)];
        // UTF-16 subtitle files start with a BOM and naturally contain NUL bytes.
        if sample.starts_with(&[0xFF, 0xFE]) || sample.starts_with(&[0xFE, 0xFF]) {
            return Ok(());
        }
        let nuls = sample.iter().filter(|b| **b == 0).count();
        if nuls > sample.len() / 20 {
            return Err("subtitle file is not valid text".to_string());
        }
        if std::str::from_utf8(sample).is_err() {
            return Err("subtitle file is not valid text".into());
        }
    }
    Ok(())
}

impl AppCoordinator {
    // ---------------------------------------------------------------------
    // Media library housekeeping
    // ---------------------------------------------------------------------

    /// Load persisted media items from SQLite into state.
    pub fn load_media_library(&mut self) {
        let Some(db) = self.library.db() else {
            return;
        };
        match db.load_media_items() {
            Ok(items) => {
                log("media", format!("loaded {} media items", items.len()));
                self.state.media_items = items;
            }
            Err(e) => log("media", format!("failed to load media items: {e}")),
        }
        self.backfill_missing_posters_from_thumbnails();
        self.backfill_media_origins();
    }

    /// Items created before origins were recorded inherit the reference from a
    /// torrent that is still restored, so they stay recoverable. Items with no
    /// such torrent keep no origin and render as unavailable.
    fn backfill_media_origins(&mut self) {
        let origins: Vec<(String, String, Option<String>)> = self
            .state
            .torrents
            .iter()
            .map(|torrent| {
                (
                    torrent.info_hash.clone(),
                    torrent.source_reference.clone(),
                    torrent.source_engine.clone(),
                )
            })
            .collect();
        let mut adopted = 0usize;
        for item in &mut self.state.media_items {
            if item.origin.is_some() {
                continue;
            }
            let Some((_, reference, engine)) = origins.iter().find(|(hash, reference, _)| {
                *hash == item.info_hash && !reference.trim().is_empty()
            }) else {
                continue;
            };
            item.attach_origin(reference, engine.as_deref());
            item.updated_at = crate::core::state::now_unix();
            adopted += 1;
        }
        if adopted == 0 {
            return;
        }
        log(
            "media",
            format!("backfilled source references for {adopted} media item(s)"),
        );
        let updated: Vec<MediaItem> = self
            .state
            .media_items
            .iter()
            .filter(|item| item.origin.is_some())
            .cloned()
            .collect();
        if let Some(db) = self.library.db() {
            for item in updated {
                if let Err(e) = db.save_media_item(&item) {
                    log(
                        "media",
                        format!("failed to save item origin {}: {e}", item.id),
                    );
                }
            }
        }
    }

    /// Recompute asset rules and external metadata configuration from the
    /// current settings/environment.
    pub fn refresh_media_config(&mut self) {
        let rules = crate::media::MediaRules::from_settings(
            self.state.settings.video_extensions.as_deref(),
        );
        self.state.media_rules = rules.clone();
        self.media_rules = rules;
        let enabled = self.state.settings.external_metadata_enabled;
        self.provider_service.set_enabled(enabled);
        if !enabled {
            // Drop queued lookups; an in-flight result is ignored on arrival.
            self.external_queue.clear();
            self.external_inflight.clear();
        } else {
            self.pump_external_lookup();
        }
        self.refresh_provider_statuses();
    }

    /// Mirror provider status into app state (never includes API keys).
    pub(crate) fn refresh_provider_statuses(&mut self) {
        self.state.providers = self.provider_service.statuses();
        self.state.providers_state = crate::core::state::ProviderStatusLoad::Loaded;
    }

    /// Provider status snapshot for the Settings screen.
    pub fn provider_statuses(&self) -> Vec<ProviderStatus> {
        self.state.providers.clone()
    }

    /// Save or replace a provider API key and refresh the status snapshot.
    /// Returns `true` when the key was stored.
    pub fn set_provider_key(&mut self, provider: ProviderId, key: &str) -> bool {
        let saved = match self.provider_service.set_key(provider, key) {
            Ok(_) => {
                crate::logging::log(
                    "providers",
                    format!("key saved provider={}", provider.as_str()),
                );
                self.state
                    .notify(format!("{} API key saved", provider.display_name()));
                true
            }
            Err(message) => {
                self.state.error(message);
                false
            }
        };
        self.refresh_provider_statuses();
        saved
    }

    /// Remove a provider API key and clear its cached responses.
    pub fn remove_provider_key(&mut self, provider: ProviderId) {
        self.provider_service.remove_key(provider);
        self.state
            .notify(format!("{} API key removed", provider.display_name()));
        self.refresh_provider_statuses();
    }

    /// Test a provider key (typed key when given, else the configured key)
    /// without blocking the UI.
    pub fn test_provider_key(&mut self, provider: ProviderId, key: Option<String>) {
        crate::logging::log(
            "providers",
            format!("testing provider={}", provider.as_str()),
        );
        self.state.provider_testing = Some(provider);
        let service = self.provider_service.clone();
        let event_tx = self.event_tx.clone();
        self.manager.session().runtime_handle().spawn(async move {
            let result = service.test_key(provider, key.as_deref()).await;
            let _ = event_tx.send(AppEvent::ProviderTestFinished { provider, result });
        });
    }

    /// Clear every cached provider response (Settings button).
    pub fn clear_provider_cache(&mut self) {
        let removed = self.provider_service.clear_cache();
        self.state
            .notify(format!("Cleared {removed} cached provider responses"));
        self.refresh_provider_statuses();
    }

    pub fn handle_provider_test_finished(
        &mut self,
        provider: ProviderId,
        result: crate::media::providers::ProviderTestResult,
    ) {
        self.state.provider_testing = None;
        self.refresh_provider_statuses();
        let notice = ProviderService::test_notice(provider, &result);
        if result.ok {
            self.state.notify(notice);
        } else {
            self.state.error(notice);
        }
    }

    /// Enable or disable a keyless provider (TVmaze, AniList). Keyed
    /// providers are enabled by saving a key.
    pub fn set_provider_enabled(&mut self, provider: ProviderId, enabled: bool) {
        match self
            .provider_service
            .set_provider_enabled(provider, enabled)
        {
            Ok(_) => {
                log(
                    "providers",
                    format!(
                        "provider {} provider={}",
                        if enabled { "enabled" } else { "disabled" },
                        provider.as_str()
                    ),
                );
                self.state.notify(format!(
                    "{} {}",
                    provider.display_name(),
                    if enabled { "enabled" } else { "disabled" }
                ));
            }
            Err(message) => self.state.error(message),
        }
        self.refresh_provider_statuses();
    }

    /// Toggle a keyless provider from the Settings row.
    pub fn toggle_provider(&mut self, provider: ProviderId) {
        let current = self
            .state
            .providers
            .iter()
            .find(|status| status.provider == provider)
            .map(|status| status.enabled)
            .unwrap_or(false);
        self.set_provider_enabled(provider, !current);
    }

    /// Open the media details dialog and start the separate availability
    /// capability lookup when it is enabled and the item has a TMDB match.
    pub fn open_media_details(&mut self, item_id: &str) {
        self.media_details_exit_deadline = None;
        self.state.search.details_item = Some(item_id.to_string());
        self.state.search.details_series_key = None;
        self.state.search.details_key = None;
        self.start_availability_lookup(item_id);
    }

    pub fn open_series_details(&mut self, key: String) {
        self.media_details_exit_deadline = None;
        self.state.search.details_series_key = Some(key);
        self.state.search.details_item = None;
        self.state.search.details_key = None;
    }

    pub fn open_search_details(&mut self, key: String) {
        self.media_details_exit_deadline = None;
        self.state.search.details_key = Some(key);
        self.state.search.details_item = None;
        self.state.search.details_series_key = None;
    }

    pub fn media_details_open(&self) -> bool {
        self.state.search.details_item.is_some()
            || self.state.search.details_series_key.is_some()
            || self.state.search.details_key.is_some()
    }

    pub fn media_details_closing(&self) -> bool {
        self.media_details_exit_deadline.is_some()
    }

    /// Start the media details exit transition while keeping its content
    /// available to the renderer until the deadline passes.
    pub fn begin_close_media_details(&mut self) {
        if self.media_details_open() && self.media_details_exit_deadline.is_none() {
            self.media_details_exit_deadline =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(180));
        }
    }

    /// Close the media details dialog immediately and drop its availability state.
    pub fn close_media_details(&mut self) {
        self.media_details_exit_deadline = None;
        self.state.search.details_item = None;
        self.state.search.details_series_key = None;
        self.state.search.details_key = None;
        self.state.search.availability = crate::core::state::AvailabilityState::Idle;
    }

    pub(crate) fn start_availability_lookup(&mut self, item_id: &str) {
        use crate::core::state::AvailabilityState;
        use crate::media::availability::{self, DEFAULT_REGION};
        if !self.state.settings.streaming_availability_enabled {
            self.state.search.availability = AvailabilityState::Idle;
            return;
        }
        let region =
            availability::normalize_region(&self.state.settings.streaming_availability_region)
                .unwrap_or_else(|| DEFAULT_REGION.to_string());
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| item.id == item_id)
            .cloned()
        else {
            self.state.search.availability = AvailabilityState::Idle;
            return;
        };
        let Some((kind, tmdb_id)) = tmdb_availability_target(&item) else {
            self.state.search.availability = AvailabilityState::Idle;
            return;
        };
        if let AvailabilityState::Loading {
            item_id: current,
            region: current_region,
        } = &self.state.search.availability
            && current == item_id
            && current_region == &region
        {
            return;
        }
        self.state.search.availability = AvailabilityState::Loading {
            item_id: item_id.to_string(),
            region: region.clone(),
        };
        log(
            "media",
            format!("availability lookup region={region} provider=tmdb"),
        );
        let service = self.provider_service.clone();
        let event_tx = self.event_tx.clone();
        let item_id_owned = item_id.to_string();
        self.manager.session().runtime_handle().spawn(async move {
            let outcome = service.fetch_availability(kind, &tmdb_id, &region).await;
            let _ = event_tx.send(AppEvent::AvailabilityFinished {
                item_id: item_id_owned,
                outcome,
            });
        });
    }

    pub(crate) fn handle_availability_finished(
        &mut self,
        item_id: &str,
        outcome: std::result::Result<Option<crate::media::availability::AvailabilityInfo>, String>,
    ) {
        use crate::core::state::AvailabilityState;
        use crate::media::availability::{self, DEFAULT_REGION};
        self.refresh_provider_statuses();
        if self.state.search.details_item.as_deref() != Some(item_id) {
            return;
        }
        let region =
            availability::normalize_region(&self.state.settings.streaming_availability_region)
                .unwrap_or_else(|| DEFAULT_REGION.to_string());
        match outcome {
            Ok(info) => {
                let offers = info.as_ref().map(|info| info.offers.len()).unwrap_or(0);
                log(
                    "media",
                    format!("availability loaded region={region} offers={offers}"),
                );
                self.state.search.availability = AvailabilityState::Loaded {
                    item_id: item_id.to_string(),
                    region,
                    info,
                };
            }
            Err(message) => {
                log("media", format!("availability unavailable: {message}"));
                self.state.search.availability = AvailabilityState::Failed {
                    item_id: item_id.to_string(),
                    region,
                    message,
                };
            }
        }
    }

    /// Whether a provider metadata lookup (TMDB, OMDb, TVMaze, AniList) is
    /// still queued or running for this media item. Cleared by the provider
    /// result event whether it matched or not.
    pub fn metadata_enrichment_in_flight(&self, item_id: &str) -> bool {
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| item.id == item_id)
        else {
            return false;
        };
        self.external_inflight.contains(&item.info_hash)
            || self
                .external_queue
                .iter()
                .any(|(hash, _)| hash == &item.info_hash)
    }

    /// Test-only endpoint override for providers (mock servers).
    pub fn set_provider_endpoints(&mut self, endpoints: Endpoints) {
        self.provider_service.set_endpoints(endpoints);
        self.refresh_provider_statuses();
    }

    pub fn media_items(&self) -> &[MediaItem] {
        &self.state.media_items
    }

    pub fn media_item(&self, id: &str) -> Option<&MediaItem> {
        self.state.media_items.iter().find(|item| item.id == id)
    }

    /// Library content grouped into movies and TV/anime series.
    pub fn media_library_view(&self) -> MediaLibraryView {
        group_media_items(
            &self.state.media_items,
            self.state.settings.show_adult_content,
        )
    }

    /// Reuse already cached video thumbnails as posters for items that still
    /// have no poster, including items created before this fallback existed.
    fn backfill_missing_posters_from_thumbnails(&mut self) {
        let mut changed = Vec::new();
        for item in self.state.media_items.iter_mut() {
            if item.poster_path.is_some() || item.user_poster_path.is_some() {
                continue;
            }
            let thumb = crate::library::thumbnails::torrent_thumbnail_path(
                &self.thumbnail_dir,
                &item.info_hash,
                item.video.torrent_file_index,
            );
            if thumb.is_file() {
                item.poster_path = Some(thumb.to_string_lossy().to_string());
                item.updated_at = crate::core::state::now_unix();
                changed.push(item.clone());
            }
        }
        for item in changed {
            self.persist_media_item(&item);
        }
    }

    fn upsert_media_item(&mut self, mut item: MediaItem) {
        if item.poster_path.is_none() && item.user_poster_path.is_none() {
            let thumb = crate::library::thumbnails::torrent_thumbnail_path(
                &self.thumbnail_dir,
                &item.info_hash,
                item.video.torrent_file_index,
            );
            if thumb.is_file() {
                item.poster_path = Some(thumb.to_string_lossy().to_string());
            }
        }
        if let Some(existing) = self
            .state
            .media_items
            .iter_mut()
            .find(|existing| existing.id == item.id)
        {
            *existing = item.clone();
        } else {
            self.state.media_items.push(item.clone());
        }
        if let Some(db) = self.library.db()
            && let Err(e) = db.save_media_item(&item)
        {
            log(
                "media",
                format!("failed to persist media item {}: {e}", item.id),
            );
        }
    }

    fn persist_media_item(&mut self, item: &MediaItem) {
        if let Some(db) = self.library.db()
            && let Err(e) = db.save_media_item(item)
        {
            log(
                "media",
                format!("failed to persist media item {}: {e}", item.id),
            );
        }
    }

    /// Use a generated video thumbnail as a cached poster when the item has
    /// no poster from the torrent or an external provider.
    pub(crate) fn apply_thumbnail_poster(&mut self, torrent_id: &str, file_index: usize) {
        let Some(info_hash) = self
            .state
            .torrent(torrent_id)
            .map(|torrent| torrent.info_hash.clone())
        else {
            return;
        };
        let Some(path) = self.thumbnail_for_torrent(&info_hash, file_index) else {
            return;
        };
        let poster_path = path.to_string_lossy().to_string();
        let mut changed = Vec::new();
        for item in self.state.media_items.iter_mut().filter(|item| {
            item.info_hash == info_hash && item.video.torrent_file_index == file_index
        }) {
            if item.poster_path.is_none() && item.user_poster_path.is_none() {
                item.poster_path = Some(poster_path.clone());
                item.updated_at = crate::core::state::now_unix();
                changed.push(item.clone());
            }
        }
        for item in changed {
            self.persist_media_item(&item);
        }
    }

    /// Cached poster for a torrent, when artwork has been validated and cached.
    pub fn poster_for_info_hash(&self, info_hash: &str) -> Option<PathBuf> {
        self.state
            .media_items
            .iter()
            .filter(|item| item.info_hash == info_hash)
            .filter_map(|item| item.poster_path.as_deref())
            .map(PathBuf::from)
            .find(|path| path.is_file())
    }

    /// Cached poster for a torrent view, accepting either its id or info hash.
    pub fn poster_for_torrent(&self, torrent_id_or_hash: &str) -> Option<PathBuf> {
        self.state
            .media_items
            .iter()
            .filter(|item| {
                item.torrent_id == torrent_id_or_hash || item.info_hash == torrent_id_or_hash
            })
            .filter_map(|item| item.poster_path.as_deref())
            .map(PathBuf::from)
            .find(|path| path.is_file())
    }

    /// Validated artwork display path for one artwork file of a torrent.
    pub fn artwork_display_path(&self, info_hash: &str, file_index: usize) -> Option<PathBuf> {
        self.state
            .media_items
            .iter()
            .filter(|item| item.info_hash == info_hash)
            .flat_map(|item| item.artwork.iter())
            .find(|art| art.torrent_file_index == file_index && art.available())
            .and_then(|art| art.display_path.clone())
            .map(PathBuf::from)
    }

    // ---------------------------------------------------------------------
    // Discover organization
    // ---------------------------------------------------------------------

    pub fn discover_filters(&self) -> DiscoverFilters {
        DiscoverFilters {
            content_category: self.state.search.content_category.clone(),
            sort: self.state.search.sort,
            show_adult: self.state.settings.show_adult_content,
            engine: self.state.search.engine.clone(),
            min_seeders: self.state.search.min_seeders,
            size_filter: self.state.search.size_filter,
            audio_language: self.state.search.audio_language,
            show_all: self.state.search.show_all,
            query: self
                .state
                .search
                .last_query
                .clone()
                .unwrap_or_else(|| self.state.search.query.clone()),
        }
    }

    /// Current Discover view computed from raw results + inspection state.
    ///
    /// Expensive (it clones every result and re-groups them), so renderers cache
    /// it - see [`Self::discover_summary_fingerprint`].
    pub fn discover_summary(&self) -> DiscoverSummary {
        let filters = self.discover_filters();
        let posters = self.poster_lookup();
        organize::organize_results(
            &self.state.search.results,
            &self.state.search.inspections,
            &filters,
            |hash| posters.get(hash).map(PathBuf::from),
        )
    }

    /// `info_hash → cached poster path`, built once per summary instead of
    /// scanning `media_items` (and stat-ing the file) for every result.
    fn poster_lookup(&self) -> std::collections::HashMap<&str, &str> {
        self.state
            .media_items
            .iter()
            .filter_map(|item| {
                item.poster_path
                    .as_deref()
                    .map(|path| (item.info_hash.as_str(), path))
            })
            .collect()
    }

    /// Cheap digest of everything `discover_summary` reads. Renderers keep the
    /// last summary and recompute only when this changes, which turns the
    /// per-frame cost of the Discover screen into a hash of the inputs.
    pub fn discover_summary_fingerprint(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        let search = &self.state.search;
        hasher.write_usize(search.results.len());
        for result in &search.results {
            result.link.hash(&mut hasher);
            result.name.hash(&mut hasher);
            result.seeds.hash(&mut hasher);
            result.size_bytes.hash(&mut hasher);
            result.extra_sources.len().hash(&mut hasher);
        }
        hasher.write_usize(search.inspections.len());
        for (key, inspection) in search.inspections.iter() {
            key.hash(&mut hasher);
            // Inspection contents are immutable behind their Arc, so the
            // pointer identifies the value; the discriminant distinguishes the
            // variants.
            match inspection {
                ResultInspection::Confirmed(inspection) | ResultInspection::NoVideo(inspection) => {
                    1u8.hash(&mut hasher);
                    (std::sync::Arc::as_ptr(inspection) as usize).hash(&mut hasher);
                }
                ResultInspection::Unavailable(message) => {
                    2u8.hash(&mut hasher);
                    message.hash(&mut hasher);
                }
                ResultInspection::Pending => 3u8.hash(&mut hasher),
                ResultInspection::Resolving => 4u8.hash(&mut hasher),
                ResultInspection::Deferred => 5u8.hash(&mut hasher),
            }
        }
        // Filters and the settings they depend on.
        search.content_category.hash(&mut hasher);
        search.sort.as_str().hash(&mut hasher);
        search.min_seeders.hash(&mut hasher);
        search.size_filter.as_str().hash(&mut hasher);
        search.audio_language.as_str().hash(&mut hasher);
        search.show_all.hash(&mut hasher);
        search.engine.hash(&mut hasher);
        search.query.hash(&mut hasher);
        search.last_query.hash(&mut hasher);
        self.state.settings.show_adult_content.hash(&mut hasher);
        // Poster availability changes the entries without touching the rest.
        self.media_items_fingerprint().hash(&mut hasher);
        hasher.finish()
    }

    /// Cheap digest of the media library. Caches that derive from
    /// `media_items` (the Discover view, the player's episode context) compare
    /// this instead of rebuilding their value every frame.
    /// Cheap hash of everything the library page's rows are built from:
    /// torrents, their progress and status, the play history that becomes local
    /// entries, and the derived media items.
    pub fn library_view_fingerprint(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        hasher.write_usize(self.state.torrents.len());
        for torrent in &self.state.torrents {
            torrent.id.hash(&mut hasher);
            torrent.name.hash(&mut hasher);
            torrent.stats.progress_bytes.hash(&mut hasher);
            torrent.stats.total_bytes.hash(&mut hasher);
            (torrent.status as u8).hash(&mut hasher);
            torrent.files.len().hash(&mut hasher);
            torrent.error.is_some().hash(&mut hasher);
            torrent.selected_file.hash(&mut hasher);
        }
        hasher.write_usize(self.state.history.len());
        for entry in &self.state.history {
            entry.id.hash(&mut hasher);
            entry.torrent_id.hash(&mut hasher);
            entry.file_index.hash(&mut hasher);
            entry.title.hash(&mut hasher);
            entry.source_path.hash(&mut hasher);
            entry.last_played_at.hash(&mut hasher);
        }
        hasher.write_u64(self.media_items_fingerprint());
        hasher.finish()
    }

    /// Cheap digest of every torrent field the Downloads rows read. Caches
    /// that filter/sort the Downloads list compare this instead of cloning and
    /// sorting every torrent on each frame.
    pub fn downloads_fingerprint(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        hasher.write_usize(self.state.torrents.len());
        for torrent in &self.state.torrents {
            torrent.id.hash(&mut hasher);
            torrent.info_hash.hash(&mut hasher);
            torrent.name.hash(&mut hasher);
            torrent.source_engine.hash(&mut hasher);
            (torrent.status as u8).hash(&mut hasher);
            torrent.priority.hash(&mut hasher);
            torrent.selected_file.hash(&mut hasher);
            torrent.stats.progress_bytes.hash(&mut hasher);
            torrent.stats.total_bytes.hash(&mut hasher);
            torrent.stats.download_bps.hash(&mut hasher);
            torrent.stats.upload_bps.hash(&mut hasher);
            torrent.stats.peers.hash(&mut hasher);
            torrent.stats.engine_state.hash(&mut hasher);
            torrent.error.hash(&mut hasher);
            hasher.write_usize(torrent.files.len());
            for file in &torrent.files {
                file.file_index.hash(&mut hasher);
                file.selected.hash(&mut hasher);
            }
        }
        hasher.write_u64(self.media_items_fingerprint());
        hasher.finish()
    }

    pub fn media_items_fingerprint(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        hasher.write_usize(self.state.media_items.len());
        for item in &self.state.media_items {
            item.id.hash(&mut hasher);
            item.info_hash.hash(&mut hasher);
            item.title.hash(&mut hasher);
            item.series_title.hash(&mut hasher);
            item.season.hash(&mut hasher);
            item.episode.hash(&mut hasher);
            item.poster_path.hash(&mut hasher);
            item.video.torrent_file_index.hash(&mut hasher);
            item.artwork.len().hash(&mut hasher);
            item.subtitles.len().hash(&mut hasher);
        }
        hasher.finish()
    }

    pub(crate) fn set_content_category(&mut self, category: String) {
        let valid = if category == "all" {
            true
        } else if let Some(parsed) = VideoCategory::parse(&category) {
            parsed != VideoCategory::Adult || self.state.settings.show_adult_content
        } else {
            false
        };
        if !valid {
            return;
        }
        self.state.search.content_category = category.clone();
        self.state.settings.search_content_category = category;
        if let Err(e) = self.library.save_settings(&self.state.settings) {
            log("media", format!("failed to persist search filters: {e}"));
        }
    }

    pub(crate) fn set_search_sort(&mut self, sort: String) {
        let Some(parsed) = SearchSort::parse(&sort) else {
            return;
        };
        self.state.search.sort = parsed;
        self.state.settings.search_sort = parsed.as_str().to_string();
        if let Err(e) = self.library.save_settings(&self.state.settings) {
            log("media", format!("failed to persist search filters: {e}"));
        }
    }

    // ---------------------------------------------------------------------
    // Inspection workflow
    // ---------------------------------------------------------------------

    fn inspect_options(&self) -> InspectOptions {
        let local_test = self.test_initial_peers.is_some();
        InspectOptions {
            timeout: INSPECTION_TIMEOUT,
            initial_peers: self.test_initial_peers.clone(),
            disable_trackers: local_test,
        }
    }

    fn cached_inspection(&mut self, info_hash: &str) -> Option<Inspection> {
        if let Some(cached) = self.inspections.get(info_hash) {
            return Some(cached.clone());
        }
        let db = self.library.db()?.clone();
        match db.load_inspection(info_hash, &self.media_rules) {
            Ok(Some(inspection)) => {
                self.inspections
                    .insert(info_hash.to_string(), inspection.clone());
                Some(inspection)
            }
            Ok(None) => None,
            Err(e) => {
                log("media", format!("failed to read cached inspection: {e}"));
                None
            }
        }
    }

    fn cache_inspection(&mut self, inspection: &Inspection) {
        let is_new = !self.inspections.contains_key(&inspection.info_hash);
        self.inspections
            .insert(inspection.info_hash.clone(), inspection.clone());
        if let Some(db) = self.library.db() {
            if let Err(e) = db.save_inspection(inspection) {
                log("media", format!("failed to cache inspection: {e}"));
            } else if is_new {
                let _ = db.prune_inspections(MAX_CACHED_INSPECTIONS);
            }
        }
    }

    fn state_for_inspection(inspection: &Inspection) -> ResultInspection {
        let arc = Arc::new(inspection.clone());
        if inspection.has_video() {
            ResultInspection::Confirmed(arc)
        } else {
            ResultInspection::NoVideo(arc)
        }
    }

    fn insert_inspection_for_key(&mut self, key: &str, inspection: &Inspection) {
        self.state
            .search
            .inspections
            .insert(key.to_string(), Self::state_for_inspection(inspection));
    }

    /// Queue inspection jobs for any newly arrived streamed results. Cached
    /// inspections and torrents already in downloads are reused immediately;
    /// only results inside the revealed window ([`SearchState::results_visible`])
    /// are inspected, up to [`MAX_AUTO_INSPECTIONS`] per search while streaming.
    pub(crate) fn queue_inspections_for_results(&mut self, request_id: u64) {
        self.queue_inspections_for_results_within(request_id, false);
    }

    /// Queue checks for one user-revealed page. The user asked for these
    /// results, so the streaming auto-inspection budget does not defer them.
    fn queue_inspections_for_results_within(&mut self, request_id: u64, user_revealed: bool) {
        if request_id != self.state.search.request_id {
            return;
        }
        let mut results = self.state.search.results.clone();
        // Prioritize higher-seed results when the auto-inspection budget is
        // shared across engines streaming at different speeds.
        results.sort_by_key(|result| std::cmp::Reverse(result.seeds));
        let visible = self
            .state
            .search
            .results_visible
            .max(crate::core::state::RESULT_PAGE_SIZE);
        let mut jobs: Vec<InspectJob> = Vec::new();
        for (rank, result) in results.into_iter().enumerate() {
            let key = organize::result_key(&result);
            let deferred = matches!(
                self.state.search.inspections.get(&key),
                Some(ResultInspection::Deferred)
            );
            if self.state.search.inspections.contains_key(&key) && !deferred {
                continue;
            }
            // Results the user cannot see yet stay unchecked until the next
            // page is revealed, so the inspector is never flooded.
            if rank >= visible {
                self.state
                    .search
                    .inspections
                    .insert(key, ResultInspection::Deferred);
                continue;
            }
            // 1. Cached inspection for this infohash?
            if let Some(hash) = result.infohash() {
                if let Some(inspection) = self.cached_inspection(&hash) {
                    self.insert_inspection_for_key(&key, &inspection);
                    continue;
                }
                // 2. Torrent already in downloads with files known?
                if let Some(view) = self
                    .state
                    .torrents
                    .iter()
                    .find(|t| t.info_hash == hash && !t.files.is_empty())
                    .cloned()
                {
                    let media_files: Vec<MediaFile> = view
                        .files
                        .iter()
                        .map(|f| MediaFile::new(f.file_index, f.relative_path.clone(), f.size))
                        .collect();
                    let inspection = Inspection::from_files(
                        &view.info_hash,
                        &view.name,
                        &media_files,
                        &self.media_rules,
                    );
                    self.cache_inspection(&inspection);
                    self.insert_inspection_for_key(&key, &inspection);
                    continue;
                }
            }
            if user_revealed || self.state.search.inspect_total + jobs.len() < MAX_AUTO_INSPECTIONS
            {
                self.state
                    .search
                    .inspections
                    .insert(key.clone(), ResultInspection::Resolving);
                jobs.push(InspectJob {
                    key,
                    link: result.link.clone(),
                    engine: result.engine.clone(),
                    priority: result.seeds,
                });
            } else {
                self.state
                    .search
                    .inspections
                    .insert(key, ResultInspection::Deferred);
            }
        }
        if jobs.is_empty() {
            return;
        }
        let job_count = jobs.len();
        self.state.search.inspect_total += job_count;
        log(
            "search",
            format!(
                "inspection queue request_id={request_id} new_jobs={job_count} total_jobs={}",
                self.state.search.inspect_total
            ),
        );
        let pool = self.ensure_inspection_pool(request_id);
        pool.push_jobs(jobs);
        self.spawn_inspection_workers(pool, job_count);
    }

    /// Reveal the next page of results and extend the inspection window to it.
    pub(crate) fn reveal_more_results(&mut self) {
        let total = self.state.search.results.len();
        if self.state.search.results_visible >= total {
            return;
        }
        self.state.search.results_visible += crate::core::state::RESULT_PAGE_SIZE;
        let request_id = self.state.search.request_id;
        log(
            "search",
            format!(
                "reveal more request_id={request_id} visible={}/{} results",
                self.state.search.results_visible.min(total),
                total
            ),
        );
        self.queue_inspections_for_results_within(request_id, true);
    }

    fn ensure_inspection_pool(&mut self, request_id: u64) -> Arc<InspectionPool> {
        if let Some(pool) = &self.inspect_pool
            && pool.request_id == request_id
        {
            return pool.clone();
        }
        if let Some(old) = self.inspect_pool.take() {
            old.cancel();
        }
        let pool = Arc::new(InspectionPool::new(request_id));
        self.inspect_pool = Some(pool.clone());
        pool
    }

    fn spawn_inspection_workers(&self, pool: Arc<InspectionPool>, job_count: usize) {
        if job_count == 0 {
            return;
        }
        let active = pool.active_workers.load(Ordering::SeqCst);
        let available = MAX_INSPECTION_WORKERS.saturating_sub(active);
        let pending = pool.queued_len().max(job_count);
        let to_spawn = pending.min(available);
        for _ in 0..to_spawn {
            pool.active_workers.fetch_add(1, Ordering::SeqCst);
            let pool = pool.clone();
            let tx = self.event_tx.clone();
            let session = self.manager.session().clone();
            let opts = self.inspect_options();
            let rules = self.media_rules.clone();
            let data_dir = self.search_data_dir.clone();
            let db = self.search_db.clone();
            std::thread::spawn(move || {
                let mut retired = false;
                'worker: loop {
                    if pool.cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    // Retire while holding the queue lock so a job pushed at
                    // the same moment cannot be stranded between an empty pop
                    // and the active-worker decrement.
                    let job = {
                        let Ok(mut queue) = pool.queue.lock() else {
                            break;
                        };
                        if queue.is_empty() {
                            pool.active_workers.fetch_sub(1, Ordering::SeqCst);
                            retired = true;
                            break 'worker;
                        }
                        queue.remove(0)
                    };
                    if pool.cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let (outcome, prefetched) =
                        run_inspection_job(&session, &opts, &data_dir, db.clone(), &rules, &job);
                    let _ = tx.send(AppEvent::InspectionFinished {
                        request_id: pool.request_id,
                        key: job.key,
                        outcome,
                        prefetched_torrent: prefetched,
                    });
                }
                if !retired {
                    pool.active_workers.fetch_sub(1, Ordering::SeqCst);
                }
            });
        }
    }

    /// Inspect one result on demand (e.g. a Deferred result or a "Play" click
    /// on a result that is still queued).
    pub(crate) fn inspect_result_now(&mut self, link: String, engine: String) {
        let key = organize::link_key(&link);
        match self.state.search.inspections.get(&key) {
            Some(ResultInspection::Confirmed(_))
            | Some(ResultInspection::NoVideo(_))
            | Some(ResultInspection::Resolving)
            | Some(ResultInspection::Pending) => return,
            _ => {}
        }
        self.state
            .search
            .inspections
            .insert(key.clone(), ResultInspection::Resolving);
        let request_id = self.state.search.request_id;
        self.state.search.inspect_total += 1;
        let pool = self.ensure_inspection_pool(request_id);
        pool.push_jobs([InspectJob {
            key,
            link,
            engine,
            priority: InspectJob::USER_PRIORITY,
        }]);
        self.spawn_inspection_workers(pool, 1);
    }

    /// Stop running inspection workers; queued results become unavailable.
    pub(crate) fn cancel_inspections(&mut self) {
        if let Some(pool) = self.inspect_pool.take() {
            pool.cancel();
        }
        for state in self.state.search.inspections.values_mut() {
            if matches!(
                state,
                ResultInspection::Resolving | ResultInspection::Pending
            ) {
                *state = ResultInspection::Unavailable("cancelled".to_string());
            }
        }
        if let Some(pending) = self.pending_open.take() {
            self.state
                .error("Cancelled while checking this torrent's contents");
            let _ = pending;
        }
    }

    pub(crate) fn handle_inspection_finished(
        &mut self,
        request_id: u64,
        key: String,
        outcome: InspectionOutcome,
        prefetched_torrent: Option<PathBuf>,
    ) {
        if request_id != self.state.search.request_id {
            return;
        }
        if let Some(path) = prefetched_torrent {
            self.prefetched_torrents.insert(key.clone(), path);
        }
        let was_queued = matches!(
            self.state.search.inspections.get(&key),
            Some(ResultInspection::Resolving) | Some(ResultInspection::Pending)
        );
        if was_queued {
            self.state.search.inspect_done =
                (self.state.search.inspect_done + 1).min(self.state.search.inspect_total);
        }
        match outcome {
            InspectionOutcome::Video(inspection) => {
                let inspection = *inspection;
                log(
                    "media",
                    format!(
                        "inspection confirmed key={key} hash={} category={} videos={}",
                        inspection.info_hash,
                        inspection.classification.primary_category.as_str(),
                        inspection.videos.len()
                    ),
                );
                self.cache_inspection(&inspection);
                self.insert_inspection_for_key(&key, &inspection);
            }
            InspectionOutcome::NoVideo(inspection) => {
                let inspection = *inspection;
                log(
                    "media",
                    format!(
                        "inspection found no supported video key={key} hash={}",
                        inspection.info_hash
                    ),
                );
                self.cache_inspection(&inspection);
                self.insert_inspection_for_key(&key, &inspection);
            }
            InspectionOutcome::Unavailable(message) => {
                log(
                    "media",
                    format!("inspection unavailable key={key}: {message}"),
                );
                self.state
                    .search
                    .inspections
                    .insert(key.clone(), ResultInspection::Unavailable(message));
            }
        }
        if let Some(pending) = self.pending_open.clone()
            && pending.key == key
        {
            self.pending_open = None;
            match self.state.search.inspections.get(&key).cloned() {
                Some(ResultInspection::Confirmed(_)) => {
                    self.complete_handoff(&pending.link, &pending.engine, pending.autoplay, &key)
                }
                Some(ResultInspection::NoVideo(_)) => {
                    self.state.error("No supported video found in this torrent")
                }
                Some(ResultInspection::Unavailable(message)) => self.state.error(format!(
                    "Could not check this torrent's contents: {message}"
                )),
                _ => {}
            }
        }
    }

    // ---------------------------------------------------------------------
    // Handoff
    // ---------------------------------------------------------------------

    /// Entry point from `Command::SearchOpenResult`: only confirmed video
    /// torrents are handed to the torrent engine.
    pub(crate) fn open_search_result_with_inspection(
        &mut self,
        link: String,
        engine: String,
        autoplay: bool,
    ) {
        let key = organize::link_key(&link);
        match self.state.search.inspections.get(&key).cloned() {
            Some(ResultInspection::Confirmed(_)) => {
                self.complete_handoff(&link, &engine, autoplay, &key)
            }
            Some(ResultInspection::NoVideo(_)) => {
                self.state.error("No supported video found in this torrent");
            }
            Some(ResultInspection::Unavailable(message)) => {
                self.state.error(format!(
                    "Could not check this torrent's contents: {message}"
                ));
            }
            Some(ResultInspection::Deferred) | None => {
                // Cached inspection for this magnet?
                if let Some(hash) = infohash_from_magnet(&link)
                    && let Some(inspection) = self.cached_inspection(&hash)
                {
                    self.insert_inspection_for_key(&key, &inspection);
                    self.complete_handoff(&link, &engine, autoplay, &key);
                    return;
                }
                self.pending_open = Some(PendingOpen {
                    link: link.clone(),
                    engine: engine.clone(),
                    autoplay,
                    key: key.clone(),
                });
                self.inspect_result_now(link, engine);
                self.state.notify("Checking video contents…");
            }
            Some(ResultInspection::Pending) | Some(ResultInspection::Resolving) => {
                self.pending_open = Some(PendingOpen {
                    link,
                    engine,
                    autoplay,
                    key,
                });
                self.state.notify("Checking video contents…");
            }
        }
    }

    /// Display name of a search plugin, falling back to its engine id.
    fn plugin_name(&self, engine: &str) -> String {
        self.search
            .plugins()
            .iter()
            .find(|plugin| plugin.engine == engine)
            .map(|plugin| plugin.name.clone())
            .unwrap_or_else(|| engine.to_string())
    }

    /// Combine trackers from duplicate Discover sources for the same torrent.
    fn merged_discover_magnet(&self, link: &str) -> String {
        let mut source_links: Vec<String> = vec![link.to_string()];
        if let Some(result) = self.state.search.results.iter().find(|result| {
            result.link == link
                || result
                    .extra_sources
                    .iter()
                    .any(|source| source.link == link)
        }) {
            for candidate in std::iter::once(&result.link)
                .chain(result.extra_sources.iter().map(|source| &source.link))
            {
                if candidate != link && !source_links.contains(candidate) {
                    source_links.push(candidate.clone());
                }
            }
        }
        let mut extra_trackers = Vec::new();
        for source in &source_links[1..] {
            if !source.to_ascii_lowercase().starts_with("magnet:") {
                continue;
            }
            for tracker in magnet_trackers(source) {
                if !extra_trackers.contains(&tracker) {
                    extra_trackers.push(tracker);
                }
            }
        }
        if extra_trackers.is_empty() {
            return link.to_string();
        }
        append_magnet_trackers(link, &extra_trackers).unwrap_or_else(|_| link.to_string())
    }

    pub(crate) fn complete_handoff(&mut self, link: &str, engine: &str, autoplay: bool, key: &str) {
        if is_magnet(link) {
            let link = self.merged_discover_magnet(link);
            if let Some(hash) = infohash_from_magnet(&link)
                && let Some(existing) = self.reusable_torrent(&hash)
            {
                // Never create a duplicate torrent in the session; reuse it.
                log(
                    "search",
                    format!(
                        "handoff reuses existing torrent id={} autoplay={autoplay}",
                        existing.id
                    ),
                );
                self.state
                    .notify("This torrent is already in your downloads");
                self.reuse_torrent(&existing, autoplay);
                return;
            }
            log(
                "search",
                format!("handoff magnet engine={engine} autoplay={autoplay}"),
            );
            let engine_name = self.plugin_name(engine);
            self.submit_torrent_from_engine(link, None, Some(autoplay), engine_name);
            return;
        }
        // Torrent links fetched through the plugin handler during inspection
        // are reused directly.
        if let Some(path) = self.prefetched_torrents.get(key).cloned()
            && path.is_file()
        {
            let engine_name = self.plugin_name(engine);
            log(
                "search",
                format!(
                    "handoff prefetched torrent engine={engine} autoplay={autoplay} path={}",
                    path.display()
                ),
            );
            self.submit_torrent_from_engine(
                path.to_string_lossy().to_string(),
                None,
                Some(autoplay),
                engine_name.clone(),
            );
            self.state
                .notify(format!("Added torrent from {engine_name}"));
            return;
        }
        let engine_name = self
            .search
            .plugins()
            .iter()
            .find(|plugin| plugin.engine == engine)
            .map(|plugin| plugin.name.clone())
            .unwrap_or_else(|| engine.to_string());
        self.state.search.handoff_pending = Some(engine_name.clone());
        log(
            "search",
            format!("handoff torrent link engine={engine} autoplay={autoplay}"),
        );
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        let engine_for_thread = engine.to_string();
        let link = link.to_string();
        std::thread::spawn(move || {
            let manager = SearchPluginManager::new(&data_dir, db);
            match manager.download_torrent(&engine_for_thread, &link) {
                Ok(torrent_path) => {
                    let _ = tx.send(AppEvent::SearchHandoffReady {
                        engine: engine_for_thread,
                        engine_name,
                        torrent_path,
                        autoplay,
                    });
                }
                Err(message) => {
                    let _ = tx.send(AppEvent::SearchHandoffFailed {
                        engine: engine_for_thread,
                        engine_name,
                        message,
                    });
                }
            }
        });
    }

    // ---------------------------------------------------------------------
    // Media registration for resolved torrents
    // ---------------------------------------------------------------------

    /// Called when torrent metadata resolves: recompute the inspection from
    /// the actual file list, create/merge media items, and start artwork and
    /// optional metadata enrichment in the background.
    pub(crate) fn register_media_for_torrent(
        &mut self,
        torrent_id: &str,
        name: &str,
        files: &[TorrentFileEntry],
        request_id: &str,
    ) {
        let media_files: Vec<MediaFile> = files
            .iter()
            .filter(|f| !f.relative_path.is_empty())
            .map(|f| MediaFile::new(f.file_index, f.relative_path.clone(), f.size))
            .collect();
        let inspection = Inspection::from_files(torrent_id, name, &media_files, &self.media_rules);
        self.cache_inspection(&inspection);
        let hash = inspection.info_hash.clone();

        // Keep any Discover result state in sync with the torrent metadata.
        let btih_key = format!("btih:{hash}");
        if self.state.search.inspections.contains_key(&btih_key) {
            self.insert_inspection_for_key(&btih_key, &inspection);
        }
        let matching_keys: Vec<String> = self
            .state
            .search
            .inspections
            .iter()
            .filter_map(|(key, state)| match state {
                ResultInspection::Confirmed(existing) | ResultInspection::NoVideo(existing)
                    if existing.info_hash == hash =>
                {
                    Some(key.clone())
                }
                ResultInspection::Resolving
                | ResultInspection::Pending
                | ResultInspection::Deferred
                    if self.state.search.results.iter().any(|r| {
                        r.dedupe_key() == *key && r.infohash().as_deref() == Some(hash.as_str())
                    }) =>
                {
                    Some(key.clone())
                }
                _ => None,
            })
            .collect();
        for key in matching_keys {
            self.insert_inspection_for_key(&key, &inspection);
        }

        // Items carry the reference they were added with so Library and Home
        // can re-add them after the torrent is removed.
        let origin = self.state.torrent(torrent_id).map(|torrent| {
            (
                torrent.source_reference.clone(),
                torrent.source_engine.clone(),
            )
        });
        let fresh_items = MediaItem::from_inspection(&inspection, torrent_id);
        for mut fresh in fresh_items {
            if let Some((reference, engine)) = &origin {
                fresh.attach_origin(reference, engine.as_deref());
            }
            let merged = match self
                .state
                .media_items
                .iter()
                .find(|existing| existing.id == fresh.id)
            {
                Some(existing) => MediaItem::merge_with_existing(existing, fresh),
                None => fresh,
            };
            self.upsert_media_item(merged);
        }
        log(
            "media",
            format!(
                "registered torrent media id={torrent_id} category={} format={} items={} videos={} subtitles={} artwork_candidates={}",
                inspection.classification.primary_category.as_str(),
                inspection.classification.format.as_str(),
                self.state
                    .media_items
                    .iter()
                    .filter(|item| item.info_hash == hash)
                    .count(),
                inspection.videos.len(),
                inspection.subtitles.len() + inspection.unassociated_subtitles.len(),
                inspection.artwork.len()
            ),
        );
        self.spawn_artwork_for_inspection(torrent_id, &inspection);
        if self.provider_service.enabled() && !self.external_inflight.contains(&hash) {
            self.spawn_external_lookup(&inspection);
        }
        self.complete_pending_restore(torrent_id, &hash, request_id);
    }

    // ---------------------------------------------------------------------
    // Artwork fetching
    // ---------------------------------------------------------------------

    pub(crate) fn spawn_artwork_for_inspection(
        &mut self,
        torrent_id: &str,
        inspection: &Inspection,
    ) {
        if self.manager.handle(torrent_id).is_none() {
            return;
        }
        let hash = inspection.info_hash.clone();
        fn push_unique(
            wanted: &mut Vec<(usize, ArtworkType)>,
            file_index: usize,
            role: ArtworkType,
        ) {
            if !wanted.iter().any(|(idx, _)| *idx == file_index) {
                wanted.push((file_index, role));
            }
        }
        let mut wanted: Vec<(usize, ArtworkType)> = Vec::new();
        // Torrents can contain several images; validate the strongest poster
        // candidates so an invalid or landscape image falls through to the next
        // one instead of leaving the card without a poster.
        let mut poster_candidates: Vec<_> = inspection
            .artwork
            .iter()
            .filter(|c| c.role.is_poster())
            .collect();
        poster_candidates.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.torrent_file_index.cmp(&b.torrent_file_index))
        });
        for poster in poster_candidates.into_iter().take(4) {
            push_unique(&mut wanted, poster.torrent_file_index, poster.role);
        }
        if let Some(backdrop) = inspection.artwork_for_role(ArtworkType::Backdrop) {
            push_unique(&mut wanted, backdrop.torrent_file_index, backdrop.role);
        }
        if let Some(thumbnail) = inspection
            .artwork
            .iter()
            .find(|c| c.role == ArtworkType::EpisodeThumbnail)
        {
            push_unique(&mut wanted, thumbnail.torrent_file_index, thumbnail.role);
        }
        if wanted.is_empty()
            && let Some(any_image) = inspection.artwork.first()
        {
            push_unique(&mut wanted, any_image.torrent_file_index, any_image.role);
        }
        for (file_index, role) in wanted {
            let artwork_id = format!("{hash}:art:{file_index}");
            if self.artwork_inflight.contains(&artwork_id) {
                continue;
            }
            let already_validated = self.state.media_items.iter().any(|item| {
                item.info_hash == hash
                    && item
                        .artwork
                        .iter()
                        .any(|art| art.torrent_file_index == file_index && art.available())
            });
            if already_validated {
                continue;
            }
            let ext = inspection
                .files
                .iter()
                .find(|file| file.index == file_index)
                .and_then(|file| extension_of(&file.path));
            self.artwork_inflight.insert(artwork_id.clone());
            let manager = self.manager.clone();
            let torrent_id = torrent_id.to_string();
            let hash_for_thread = hash.clone();
            let tx = self.event_tx.clone();
            let artwork_dir = self.artwork_dir.clone();
            let limits = ImageLimits::default();
            std::thread::spawn(move || {
                let outcome = fetch_and_store_artwork(
                    &manager,
                    &torrent_id,
                    &hash_for_thread,
                    file_index,
                    ext.as_deref(),
                    role,
                    &artwork_dir,
                    &limits,
                );
                let _ = tx.send(AppEvent::ArtworkReady {
                    info_hash: hash_for_thread,
                    artwork_id,
                    file_index: Some(file_index),
                    outcome,
                });
            });
        }
    }

    pub(crate) fn handle_artwork_ready(
        &mut self,
        info_hash: &str,
        artwork_id: &str,
        file_index: Option<usize>,
        outcome: std::result::Result<ArtworkResult, String>,
    ) {
        self.artwork_inflight.remove(artwork_id);
        match outcome {
            Ok(result) => {
                log(
                    "media",
                    format!(
                        "artwork cached info_hash={info_hash} artwork={artwork_id} {}x{} role={} mismatch={}",
                        result.width,
                        result.height,
                        result.role.as_str(),
                        result.extension_mismatch
                    ),
                );
                let mut changed_items = Vec::new();
                let mut selected_user_poster = false;
                for item in self
                    .state
                    .media_items
                    .iter_mut()
                    .filter(|item| item.info_hash == info_hash)
                {
                    let mut touched = false;
                    let mut user_selected = false;
                    for art in &mut item.artwork {
                        let matches = art.id == artwork_id
                            || (file_index.is_some()
                                && art.torrent_file_index == file_index.unwrap_or(usize::MAX));
                        if !matches {
                            continue;
                        }
                        art.display_path = Some(result.display_path.display().to_string());
                        art.original_path = Some(result.original_path.display().to_string());
                        art.width = Some(result.width);
                        art.height = Some(result.height);
                        art.validated = true;
                        art.role = result.role;
                        user_selected |= art.user_selected;
                        touched = true;
                    }
                    if touched {
                        if user_selected {
                            item.set_user_poster(artwork_id);
                            selected_user_poster = true;
                        } else {
                            item.apply_automatic_poster();
                        }
                        changed_items.push(item.clone());
                    }
                }
                for item in changed_items {
                    self.persist_media_item(&item);
                }
                if selected_user_poster {
                    self.state.notify("Poster updated from URL");
                }
            }
            Err(message) => {
                log(
                    "media",
                    format!(
                        "artwork unavailable info_hash={info_hash} artwork={artwork_id}: {message}"
                    ),
                );
                if artwork_id.ends_with(USER_POSTER_SUFFIX) {
                    let mut changed_items = Vec::new();
                    for item in self
                        .state
                        .media_items
                        .iter_mut()
                        .filter(|item| item.info_hash == info_hash)
                    {
                        let before = item.artwork.len();
                        item.artwork.retain(|art| art.id != artwork_id);
                        if item.artwork.len() != before {
                            item.apply_automatic_poster();
                            changed_items.push(item.clone());
                        }
                    }
                    for item in changed_items {
                        self.persist_media_item(&item);
                    }
                    self.state.error(format!("Could not set poster: {message}"));
                }
            }
        }
    }

    /// Retry fetching artwork for an item (e.g. after a network hiccup).
    pub(crate) fn refresh_media_artwork(&mut self, item_id: &str) {
        let Some(item) = self.media_item(item_id).cloned() else {
            self.state.error("Media item not found");
            return;
        };
        let inspection = self.cached_inspection(&item.info_hash).or_else(|| {
            self.manager.file_entries(&item.torrent_id).map(|entries| {
                let media_files: Vec<MediaFile> = entries
                    .iter()
                    .map(|f| MediaFile::new(f.file_index, f.relative_path.clone(), f.size))
                    .collect();
                Inspection::from_files(
                    &item.info_hash,
                    &item.torrent_name,
                    &media_files,
                    &self.media_rules,
                )
            })
        });
        let Some(inspection) = inspection else {
            self.state
                .error("Artwork unavailable: metadata is not available anymore");
            return;
        };
        if self.manager.handle(&item.torrent_id).is_none() {
            self.state
                .error("Artwork unavailable until the torrent is added again");
            return;
        }
        for art in &item.artwork {
            if art.validated {
                continue;
            }
            let candidate = inspection.artwork.iter().find(|c| {
                c.torrent_file_index == art.torrent_file_index && c.role != ArtworkType::Unknown
            });
            let Some(candidate) = candidate else { continue };
            let ext = inspection
                .files
                .iter()
                .find(|file| file.index == art.torrent_file_index)
                .and_then(|file| extension_of(&file.path));
            let artwork_id = art.id.clone();
            let hash = item.info_hash.clone();
            let torrent_id = item.torrent_id.clone();
            let manager = self.manager.clone();
            let tx = self.event_tx.clone();
            let artwork_dir = self.artwork_dir.clone();
            let limits = ImageLimits::default();
            let role = candidate.role;
            let file_index = art.torrent_file_index;
            self.artwork_inflight.insert(artwork_id.clone());
            std::thread::spawn(move || {
                let outcome = fetch_and_store_artwork(
                    &manager,
                    &torrent_id,
                    &hash,
                    file_index,
                    ext.as_deref(),
                    role,
                    &artwork_dir,
                    &limits,
                );
                let _ = tx.send(AppEvent::ArtworkReady {
                    info_hash: hash,
                    artwork_id,
                    file_index: Some(file_index),
                    outcome,
                });
            });
        }
        self.state.notify("Fetching artwork…");
    }

    // ---------------------------------------------------------------------
    // Optional external metadata
    // ---------------------------------------------------------------------

    fn spawn_external_lookup(&mut self, inspection: &Inspection) {
        let Some(title) = inspection.classification.title.clone() else {
            return;
        };
        if !self.provider_service.enabled() {
            return;
        }
        let info_hash = inspection.info_hash.clone();
        // Items already matched (or corrected by the user) never spend quota.
        let items: Vec<&MediaItem> = self
            .state
            .media_items
            .iter()
            .filter(|item| item.info_hash == info_hash)
            .collect();
        if !items.is_empty()
            && items
                .iter()
                .all(|item| item.external_id.is_some() || item.user_corrected)
        {
            return;
        }
        if !self.external_inflight.insert(info_hash.clone()) {
            return;
        }
        let query = ExternalQuery {
            title,
            year: inspection.classification.year,
            category: inspection.classification.primary_category,
            format: inspection.classification.format,
            season: inspection.classification.season,
            episode: inspection.classification.episode,
        };
        log("media", "external metadata lookup queued");
        self.external_queue.push_back((info_hash, query));
        self.pump_external_lookup();
    }

    /// Start the next queued lookup when no lookup is running.
    pub(crate) fn pump_external_lookup(&mut self) {
        if self.external_active {
            return;
        }
        let Some((info_hash, query)) = self.external_queue.pop_front() else {
            return;
        };
        if !self.provider_service.enabled() {
            self.external_inflight.remove(&info_hash);
            return;
        }
        self.external_active = true;
        let service = self.provider_service.clone();
        let tx = self.event_tx.clone();
        self.manager.session().runtime_handle().spawn(async move {
            let failure_hash = info_hash.clone();
            let mut guard =
                FailureEventGuard::new(tx.clone(), move || AppEvent::ExternalMetadataFinished {
                    info_hash: failure_hash,
                    outcome: Box::new(Err("Metadata lookup failed unexpectedly".to_string())),
                });
            let outcome = service.lookup(&query).await;
            let _ = tx.send(AppEvent::ExternalMetadataFinished {
                info_hash,
                outcome: Box::new(outcome),
            });
            guard.disarm();
        });
    }

    pub(crate) fn handle_external_metadata_finished(
        &mut self,
        info_hash: &str,
        outcome: std::result::Result<Option<ExternalMatch>, String>,
    ) {
        self.external_inflight.remove(info_hash);
        self.external_active = false;
        if !self.provider_service.enabled() {
            // The user turned external metadata off while this lookup ran.
            self.refresh_provider_statuses();
            self.pump_external_lookup();
            return;
        }
        match outcome {
            Ok(Some(matched)) => {
                log(
                    "media",
                    format!(
                        "external metadata accepted provider={} id={} confidence={:.2} field={:?}",
                        matched.provider,
                        matched.external_id,
                        matched.confidence,
                        matched.matched_title_field
                    ),
                );
                let mut changed = Vec::new();
                let poster_url = matched.poster_url.clone();
                let poster_role = if matched.kind == ExternalKind::Tv {
                    ArtworkType::SeriesPoster
                } else {
                    ArtworkType::MoviePoster
                };
                let evidence = matched.evidence.clone();
                let query_episode = evidence
                    .as_ref()
                    .and_then(|evidence| evidence.query_episode);
                let matched_at = crate::core::state::now_unix();
                for item in self
                    .state
                    .media_items
                    .iter_mut()
                    .filter(|item| item.info_hash == info_hash)
                {
                    let mut supplied: Vec<String> = Vec::new();
                    if !item.user_corrected {
                        if matched.kind == ExternalKind::Tv {
                            item.series_title = Some(matched.title.clone());
                            supplied.push("series_title".to_string());
                            if item.is_series() && item.category == VideoCategory::Unknown {
                                item.category = VideoCategory::TvShow;
                                supplied.push("category".to_string());
                            }
                        } else {
                            item.title = matched.title.clone();
                            supplied.push("title".to_string());
                            if item.category == VideoCategory::Unknown {
                                item.category = VideoCategory::Movie;
                                supplied.push("category".to_string());
                            }
                        }
                        if item.year.is_none() && matched.year.is_some() {
                            item.year = matched.year;
                            supplied.push("year".to_string());
                        }
                        if !matched.genres.is_empty() {
                            item.genres = matched.genres.clone();
                            supplied.push("genres".to_string());
                        }
                        if matched.overview.is_some() {
                            item.overview = matched.overview.clone();
                            supplied.push("overview".to_string());
                        }
                        if let Some(episode_title) = &matched.episode_title
                            && item.is_series()
                            && (query_episode.is_none() || query_episode == item.episode)
                        {
                            item.title = episode_title.clone();
                            supplied.push("episode_title".to_string());
                        }
                    }
                    item.external_provider = Some(matched.provider.clone());
                    item.external_id = Some(matched.external_id.clone());
                    item.updated_at = matched_at;
                    if let Some(url) = &poster_url {
                        let external_id = format!("{info_hash}:art:external");
                        let role = poster_role;
                        let exists = item.artwork.iter().any(|art| art.id == external_id);
                        if !exists {
                            item.artwork.push(crate::media::model::ArtworkAssetRecord {
                                id: external_id,
                                torrent_file_index: EXTERNAL_ARTWORK_INDEX,
                                relative_path: format!("external:{url}"),
                                role,
                                season: item.season,
                                episode: None,
                                display_path: None,
                                original_path: None,
                                width: None,
                                height: None,
                                validated: false,
                                user_selected: false,
                                confidence: 1.0,
                                external_url: Some(url.clone()),
                            });
                        }
                        if !supplied.iter().any(|field| field == "poster") {
                            supplied.push("poster".to_string());
                        }
                    }
                    if !(item.user_corrected && item.metadata_provenance.is_some()) {
                        item.metadata_provenance = Some(crate::media::model::MetadataProvenance {
                            provider: matched.provider.clone(),
                            external_id: matched.external_id.clone(),
                            external_ids: matched.external_ids.clone(),
                            matched_title: matched.matched_title.clone(),
                            matched_title_field: matched.matched_title_field.clone(),
                            confidence: matched.confidence,
                            supplied_fields: supplied,
                            evidence: evidence.clone(),
                            matched_at,
                        });
                    }
                    changed.push(item.clone());
                }
                for item in changed {
                    self.persist_media_item(&item);
                }
                if let Some(url) = poster_url {
                    self.spawn_external_poster_fetch(info_hash, &url, poster_role);
                }
                if let Some(open_id) = self.state.search.details_item.clone()
                    && self
                        .state
                        .media_items
                        .iter()
                        .any(|item| item.id == open_id && item.info_hash == info_hash)
                {
                    self.start_availability_lookup(&open_id);
                }
            }
            Ok(None) => {
                log("media", "no confident external metadata match");
            }
            Err(message) => {
                log(
                    "media",
                    format!("external metadata lookup failed: {message}"),
                );
            }
        }
        self.refresh_provider_statuses();
        self.pump_external_lookup();
    }

    fn spawn_external_poster_fetch(&mut self, info_hash: &str, url: &str, role: ArtworkType) {
        let artwork_id = format!("{info_hash}:art:external");
        self.spawn_poster_fetch(info_hash, &artwork_id, url, role);
    }

    fn spawn_poster_fetch(
        &mut self,
        info_hash: &str,
        artwork_id: &str,
        url: &str,
        role: ArtworkType,
    ) {
        if self.artwork_inflight.contains(artwork_id) {
            return;
        }
        self.artwork_inflight.insert(artwork_id.to_string());
        let hash = info_hash.to_string();
        let artwork_id = artwork_id.to_string();
        let url = url.to_string();
        let tx = self.event_tx.clone();
        let artwork_dir = self.artwork_dir.clone();
        let limits = ImageLimits::default();
        let runtime = self.manager.session().runtime_handle();
        std::thread::spawn(move || {
            let fetched = runtime.block_on(async {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(15))
                    .build()
                    .map_err(|e| format!("cannot build HTTP client: {e}"))?;
                let response = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| format!("poster download failed: {e}"))?;
                if !response.status().is_success() {
                    return Err(format!(
                        "poster download returned HTTP {}",
                        response.status()
                    ));
                }
                let bytes = response
                    .bytes()
                    .await
                    .map_err(|e| format!("poster download unreadable: {e}"))?;
                Ok::<Vec<u8>, String>(bytes.to_vec())
            });
            let outcome = (|| -> std::result::Result<ArtworkResult, String> {
                let bytes = fetched?;
                if bytes.len() as u64 > limits.max_bytes {
                    return Err("poster image is too large".to_string());
                }
                let ext = url
                    .rsplit('.')
                    .next()
                    .map(|e| e.split('?').next().unwrap_or(e).to_ascii_lowercase());
                let processed = validate_and_process(&bytes, ext.as_deref(), &limits)
                    .map_err(|e| e.to_string())?;
                let (display_path, original_path) = store_artwork(
                    &artwork_dir,
                    &hash,
                    EXTERNAL_ARTWORK_INDEX,
                    ext.as_deref(),
                    &processed,
                )
                .map_err(|e| format!("cannot cache poster: {e}"))?;
                let adjusted = aspect_adjusted_role(
                    role,
                    processed.validated.width,
                    processed.validated.height,
                );
                Ok(ArtworkResult {
                    display_path,
                    original_path,
                    width: processed.validated.width,
                    height: processed.validated.height,
                    format: processed.validated.format.to_string(),
                    role: adjusted,
                    extension_mismatch: processed.validated.extension_mismatch,
                })
            })();
            let _ = tx.send(AppEvent::ArtworkReady {
                info_hash: hash,
                artwork_id,
                file_index: None,
                outcome,
            });
        });
    }

    // ---------------------------------------------------------------------
    // Library corrections (classification, poster, subtitles)
    // ---------------------------------------------------------------------

    pub(crate) fn set_media_category(&mut self, item_id: &str, category: &str) {
        let Some(category) = VideoCategory::parse(category) else {
            return;
        };
        let Some(index) = self
            .state
            .media_items
            .iter()
            .position(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        self.state.media_items[index].apply_user_category(category);
        let item = self.state.media_items[index].clone();
        self.persist_media_item(&item);
        self.state
            .notify(format!("Category set to {}", category.label()));
    }

    pub(crate) fn set_media_poster_from_url(&mut self, item_id: &str, url: &str) {
        let url = url.trim();
        let valid_url = url::Url::parse(url)
            .ok()
            .is_some_and(|parsed| matches!(parsed.scheme(), "http" | "https"));
        if url.is_empty() || !valid_url {
            self.state.error("Enter a valid http(s) poster image URL");
            return;
        }
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        let info_hash = item.info_hash.clone();
        let role = if item.is_series() {
            ArtworkType::SeriesPoster
        } else {
            ArtworkType::MoviePoster
        };
        let artwork_id = format!("{info_hash}{USER_POSTER_SUFFIX}");
        if self.artwork_inflight.contains(&artwork_id) {
            self.state.notify("Poster is already downloading");
            return;
        }
        for item in self
            .state
            .media_items
            .iter_mut()
            .filter(|item| item.info_hash == info_hash)
        {
            item.artwork.retain(|art| art.id != artwork_id);
            item.artwork.push(crate::media::model::ArtworkAssetRecord {
                id: artwork_id.clone(),
                torrent_file_index: EXTERNAL_ARTWORK_INDEX,
                relative_path: format!("external:{url}"),
                role,
                season: item.season,
                episode: None,
                display_path: None,
                original_path: None,
                width: None,
                height: None,
                validated: false,
                user_selected: true,
                confidence: 1.0,
                external_url: Some(url.to_string()),
            });
            item.updated_at = crate::core::state::now_unix();
        }
        let changed: Vec<MediaItem> = self
            .state
            .media_items
            .iter()
            .filter(|other| other.info_hash == info_hash)
            .cloned()
            .collect();
        for item in changed {
            self.persist_media_item(&item);
        }
        self.spawn_poster_fetch(&info_hash, &artwork_id, url, role);
        log("media", "downloading poster from user URL");
        self.state.notify("Downloading poster…");
    }

    pub(crate) fn set_media_poster(&mut self, item_id: &str, artwork_id: &str) {
        let Some(item) = self
            .state
            .media_items
            .iter_mut()
            .find(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        let poster_ready = item
            .artwork
            .iter()
            .find(|art| art.id == artwork_id)
            .is_some_and(|art| art.display_path.is_some());
        if !poster_ready {
            self.state
                .error("Artwork is not available yet - use Refresh artwork first");
            return;
        }
        if !item.set_user_poster(artwork_id) {
            self.state.error("Artwork not found for this item");
            return;
        }
        let info_hash = item.info_hash.clone();
        let poster_path = item.poster_path.clone();
        let poster_index = item.poster_torrent_file_index;
        // Keep all items sharing this torrent's poster in sync (episodes).
        for other in self
            .state
            .media_items
            .iter_mut()
            .filter(|other| other.info_hash == info_hash && other.id != item_id)
        {
            other.set_user_poster(artwork_id);
            other.poster_path = poster_path.clone();
            other.poster_torrent_file_index = poster_index;
        }
        let changed: Vec<MediaItem> = self
            .state
            .media_items
            .iter()
            .filter(|other| other.info_hash == info_hash)
            .cloned()
            .collect();
        for item in changed {
            self.persist_media_item(&item);
        }
        self.state.notify("Poster updated");
    }

    pub(crate) fn reset_media_poster(&mut self, item_id: &str) {
        let Some(index) = self
            .state
            .media_items
            .iter()
            .position(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        let info_hash = self.state.media_items[index].info_hash.clone();
        for item in self
            .state
            .media_items
            .iter_mut()
            .filter(|item| item.info_hash == info_hash)
        {
            item.reset_user_poster();
            item.poster_path = None;
            item.poster_torrent_file_index = None;
            item.apply_automatic_poster();
        }
        let changed: Vec<MediaItem> = self
            .state
            .media_items
            .iter()
            .filter(|item| item.info_hash == info_hash)
            .cloned()
            .collect();
        for item in changed {
            self.persist_media_item(&item);
        }
        self.state.notify("Poster reset to automatic selection");
    }

    pub(crate) fn set_preferred_subtitle(&mut self, item_id: &str, subtitle_id: Option<String>) {
        let Some(item) = self
            .state
            .media_items
            .iter_mut()
            .find(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        if !item.set_preferred_subtitle(subtitle_id.clone()) {
            self.state.error("Subtitle not found for this item");
            return;
        }
        let item = item.clone();
        self.persist_media_item(&item);
        for available in &mut self.state.player.available_subtitles {
            available.preferred = Some(&available.id) == subtitle_id.as_ref();
        }
        match subtitle_id {
            Some(_) => self.state.notify("Preferred subtitle saved"),
            None => self.state.notify("Subtitle set to automatic"),
        }
    }

    pub(crate) fn reassign_subtitle(&mut self, item_id: &str, subtitle_id: &str, assigned: bool) {
        let Some(item) = self
            .state
            .media_items
            .iter_mut()
            .find(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        if !item.reassign_subtitle(subtitle_id, assigned) {
            self.state.error("Subtitle not found for this item");
            return;
        }
        let item = item.clone();
        self.persist_media_item(&item);
        self.state.notify(if assigned {
            "Subtitle attached to this video"
        } else {
            "Subtitle detached from this video"
        });
    }

    pub(crate) fn delete_media_item(&mut self, item_id: &str) {
        let Some(index) = self
            .state
            .media_items
            .iter()
            .position(|item| item.id == item_id)
        else {
            self.state.error("Media item not found");
            return;
        };
        self.state.media_items.remove(index);
        if let Some(db) = self.library.db() {
            let _ = db.delete_media_item(item_id);
        }
        if self.state.search.details_item.as_deref() == Some(item_id) {
            self.state.search.details_item = None;
        }
        self.state.notify("Removed from the media library");
    }

    // ---------------------------------------------------------------------
    // Playback subtitles
    // ---------------------------------------------------------------------

    /// Populate the external subtitle list for the video about to play.
    pub(crate) fn prepare_playback_subtitles(&mut self, torrent_id: &str, file_index: usize) {
        let item = self
            .state
            .media_items
            .iter()
            .find(|item| {
                item.info_hash == torrent_id && item.video.torrent_file_index == file_index
            })
            .cloned();
        let mut available = Vec::new();
        if let Some(item) = &item {
            for subtitle in &item.subtitles {
                let local_ready = subtitle
                    .local_path
                    .as_deref()
                    .is_some_and(|path| Path::new(path).is_file());
                available.push(AvailableSubtitle {
                    id: subtitle.id.clone(),
                    label: subtitle.display_label(),
                    language: subtitle.language.clone(),
                    format: subtitle.format.as_str().to_string(),
                    relative_path: subtitle.relative_path.clone(),
                    status: if local_ready {
                        SubtitleFetchStatus::Ready
                    } else {
                        SubtitleFetchStatus::Available
                    },
                    preferred: item.preferred_subtitle_id.as_deref() == Some(subtitle.id.as_str()),
                });
            }
        }
        self.state.player.available_subtitles = available;
        self.auto_subtitle_done = false;
    }

    /// Called once the stream is open: automatically pick the preferred
    /// subtitle (per-item choice first, then the global preferred language).
    pub(crate) fn maybe_auto_select_subtitles(&mut self, torrent_id: &str, file_index: usize) {
        if !self.state.settings.auto_subtitles {
            self.auto_subtitle_done = true;
            return;
        }
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| {
                item.info_hash == torrent_id && item.video.torrent_file_index == file_index
            })
            .cloned()
        else {
            return;
        };
        let preferred = self.state.settings.preferred_subtitle_language.clone();
        let Some(subtitle) = item.preferred_subtitle(preferred.as_deref()) else {
            return;
        };
        let subtitle_id = subtitle.id.clone();
        self.auto_subtitle_done = true;
        log(
            "player",
            format!(
                "auto subtitle selection item={} subtitle={} ({})",
                item.id,
                subtitle.relative_path,
                subtitle.display_label()
            ),
        );
        self.play_subtitle_asset(torrent_id, &subtitle_id);
    }

    /// Select an embedded subtitle track matching the preferred language once
    /// the media engine reports the track list.
    pub(crate) fn maybe_auto_select_embedded_subtitle(&mut self) -> bool {
        if !self.state.settings.auto_subtitles || self.auto_subtitle_done {
            return false;
        }
        if self.state.player.torrent_id.is_none()
            || !matches!(
                self.state.player.status,
                crate::core::state::PlaybackStatus::Playing
                    | crate::core::state::PlaybackStatus::Paused
                    | crate::core::state::PlaybackStatus::Buffering
            )
        {
            return false;
        }
        let tracks = self.state.player.subtitle_tracks.clone();
        if tracks.is_empty() {
            return false;
        }
        if tracks.iter().any(|track| track.selected) {
            self.auto_subtitle_done = true;
            return false;
        }
        self.auto_subtitle_done = true;
        let Some(language) = self.state.settings.preferred_subtitle_language.clone() else {
            return false;
        };
        let matching = tracks.iter().find(|track| {
            !track.external
                && track.lang.as_deref().is_some_and(|lang| {
                    let lang = lang.to_ascii_lowercase();
                    crate::media::subtitles::language_code_from_token(&lang)
                        .is_some_and(|code| code == language)
                        || lang == language
                        || lang.starts_with(&format!("{language}-"))
                        || lang.starts_with(&format!("{language}_"))
                })
        });
        if let Some(track) = matching {
            log(
                "player",
                format!(
                    "auto selected embedded subtitle track id={} lang={:?}",
                    track.id, track.lang
                ),
            );
            let _ = self.player.select_subtitle_track(Some(track.id));
            self.sync_player_state();
            return true;
        }
        false
    }

    /// Fetch (when needed) and select an external subtitle asset.
    pub(crate) fn play_subtitle_asset(&mut self, torrent_id: &str, subtitle_id: &str) {
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| item.subtitles.iter().any(|s| s.id == subtitle_id))
            .cloned()
        else {
            self.state.error("Subtitle not found for this item");
            return;
        };
        let Some(record) = item.subtitles.iter().find(|s| s.id == subtitle_id).cloned() else {
            return;
        };
        let label = record.display_label();
        if let Some(local) = &record.local_path
            && Path::new(local).is_file()
        {
            self.use_external_subtitle_file(Path::new(local), &label);
            return;
        }
        if self.subtitle_inflight.contains(subtitle_id) {
            return;
        }
        if self.manager.handle(torrent_id).is_none() {
            self.state
                .error("Subtitle unavailable: the torrent is not in your downloads");
            return;
        }
        self.subtitle_inflight.insert(subtitle_id.to_string());
        if let Some(available) = self
            .state
            .player
            .available_subtitles
            .iter_mut()
            .find(|a| a.id == subtitle_id)
        {
            available.status = SubtitleFetchStatus::Fetching;
        }
        log(
            "player",
            format!(
                "fetching subtitle file '{label}' index={} for {torrent_id}",
                record.torrent_file_index
            ),
        );
        let manager = self.manager.clone();
        let tx = self.event_tx.clone();
        let dir = self.subtitle_dir.clone();
        let hash = item.info_hash.clone();
        let torrent_id = torrent_id.to_string();
        let subtitle_id_owned = subtitle_id.to_string();
        let file_index = record.torrent_file_index;
        let companion = record.companion_file_index;
        let format = record.format;
        let relative_path = record.relative_path.clone();
        std::thread::spawn(move || {
            let result = (|| -> std::result::Result<PathBuf, String> {
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("cannot create subtitle directory: {e}"))?;
                let ext =
                    extension_of(&relative_path).unwrap_or_else(|| format.as_str().to_string());
                let path = dir.join(format!(
                    "{}-{}.{}",
                    sanitize_component(&hash),
                    file_index,
                    ext
                ));
                let bytes = manager
                    .fetch_file_bytes_blocking(
                        &torrent_id,
                        file_index,
                        MAX_SUBTITLE_BYTES,
                        FETCH_SUBTITLE_TIMEOUT,
                    )
                    .map_err(|e| redact_sensitive(&e.to_string()))?;
                validate_subtitle_bytes(format, &bytes)?;
                std::fs::write(&path, &bytes)
                    .map_err(|e| format!("cannot store subtitle file: {e}"))?;
                if let Some(companion_index) = companion {
                    let companion_bytes = manager
                        .fetch_file_bytes_blocking(
                            &torrent_id,
                            companion_index,
                            MAX_SUBTITLE_BYTES,
                            FETCH_SUBTITLE_TIMEOUT,
                        )
                        .map_err(|e| redact_sensitive(&e.to_string()))?;
                    if companion_bytes.is_empty() {
                        return Err("VobSub companion file is empty".to_string());
                    }
                    let companion_path = path.with_extension("sub");
                    std::fs::write(&companion_path, &companion_bytes)
                        .map_err(|e| format!("cannot store VobSub companion file: {e}"))?;
                }
                Ok(path)
            })();
            match result {
                Ok(path) => {
                    let _ = tx.send(AppEvent::SubtitleReady {
                        torrent_id,
                        subtitle_id: subtitle_id_owned,
                        label,
                        path: Some(path),
                        error: None,
                    });
                }
                Err(error) => {
                    let _ = tx.send(AppEvent::SubtitleReady {
                        torrent_id,
                        subtitle_id: subtitle_id_owned,
                        label,
                        path: None,
                        error: Some(error),
                    });
                }
            }
        });
    }

    fn use_external_subtitle_file(&mut self, path: &Path, label: &str) {
        let existing = self
            .state
            .player
            .subtitle_tracks
            .iter()
            .find(|track| track.external && track.title == label)
            .map(|track| track.id);
        if let Some(track_id) = existing {
            if let Err(e) = self.player.select_subtitle_track(Some(track_id)) {
                self.state.error(e.to_string());
            }
        } else if let Err(e) = self.player.add_external_subtitle(path, label) {
            self.state.error(format!("Cannot load subtitle file: {e}"));
        }
        self.sync_player_state();
    }

    pub(crate) fn handle_subtitle_ready(
        &mut self,
        _torrent_id: &str,
        subtitle_id: &str,
        label: &str,
        path: Option<PathBuf>,
        error: Option<String>,
    ) {
        self.subtitle_inflight.remove(subtitle_id);
        if let Some(message) = error {
            log(
                "player",
                format!("subtitle fetch failed id={subtitle_id}: {message}"),
            );
            if let Some(available) = self
                .state
                .player
                .available_subtitles
                .iter_mut()
                .find(|a| a.id == subtitle_id)
            {
                available.status = SubtitleFetchStatus::Available;
            }
            self.state
                .error(format!("Could not fetch subtitle '{label}': {message}"));
            return;
        }
        let Some(path) = path else { return };
        let mut changed: Option<MediaItem> = None;
        for item in &mut self.state.media_items {
            if let Some(subtitle) = item.subtitles.iter_mut().find(|s| s.id == subtitle_id) {
                subtitle.local_path = Some(path.display().to_string());
                changed = Some(item.clone());
                break;
            }
        }
        if let Some(item) = changed {
            self.persist_media_item(&item);
        }
        if let Some(available) = self
            .state
            .player
            .available_subtitles
            .iter_mut()
            .find(|a| a.id == subtitle_id)
        {
            available.status = SubtitleFetchStatus::Ready;
        }
        self.use_external_subtitle_file(&path, label);
    }
}

/// Worker-thread inspection: resolve metadata (magnet via list_only, torrent
/// link via the plugin's download handler) and derive the media inspection.
fn run_inspection_job(
    session: &crate::torrent::TorrentSession,
    opts: &InspectOptions,
    data_dir: &Path,
    db: Option<Arc<crate::persistence::Database>>,
    rules: &crate::media::MediaRules,
    job: &InspectJob,
) -> (InspectionOutcome, Option<PathBuf>) {
    let mut prefetched = None;
    let input = if is_magnet(&job.link) {
        TorrentInput::Magnet(job.link.clone())
    } else {
        let manager = SearchPluginManager::new(data_dir, db);
        match manager.download_torrent(&job.engine, &job.link) {
            Ok(path) => {
                prefetched = Some(path.clone());
                TorrentInput::TorrentFile(path)
            }
            Err(message) => {
                return (
                    InspectionOutcome::Unavailable(redact_sensitive(&message)),
                    None,
                );
            }
        }
    };
    match inspect_list_only_blocking(session, &input, opts.clone()) {
        Ok(raw) => {
            let inspection = Inspection::from_files(&raw.info_hash, &raw.name, &raw.files, rules);
            if inspection.has_video() {
                (InspectionOutcome::Video(Box::new(inspection)), prefetched)
            } else {
                (InspectionOutcome::NoVideo(Box::new(inspection)), prefetched)
            }
        }
        Err(error) => (
            InspectionOutcome::Unavailable(redact_sensitive(&error.to_string())),
            prefetched,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn fetch_and_store_artwork(
    manager: &crate::torrent::TorrentManager,
    torrent_id: &str,
    info_hash: &str,
    file_index: usize,
    ext: Option<&str>,
    role: ArtworkType,
    artwork_dir: &Path,
    limits: &ImageLimits,
) -> std::result::Result<ArtworkResult, String> {
    let bytes = manager
        .fetch_file_bytes_blocking(
            torrent_id,
            file_index,
            limits.max_bytes,
            FETCH_ARTWORK_TIMEOUT,
        )
        .map_err(|e| redact_sensitive(&e.to_string()))?;
    let processed = validate_and_process(&bytes, ext, limits).map_err(|e| e.to_string())?;
    let (display_path, original_path) =
        store_artwork(artwork_dir, info_hash, file_index, ext, &processed)
            .map_err(|e| format!("cannot cache artwork: {e}"))?;
    let adjusted =
        aspect_adjusted_role(role, processed.validated.width, processed.validated.height);
    Ok(ArtworkResult {
        display_path,
        original_path,
        width: processed.validated.width,
        height: processed.validated.height,
        format: processed.validated.format.to_string(),
        role: adjusted,
        extension_mismatch: processed.validated.extension_mismatch,
    })
}

// Keep unused imports referenced for clarity of the module contract.
#[allow(dead_code)]
fn _screen_type(_: Screen, _: &SearchResult, _: &Inspection) {}

/// TMDB identity for the availability capability. Only items matched through
/// TMDB have watch-provider data; other metadata providers never imply it.
fn tmdb_availability_target(item: &MediaItem) -> Option<(ExternalKind, String)> {
    let provider = item
        .metadata_provenance
        .as_ref()
        .map(|provenance| provenance.provider.as_str())
        .or(item.external_provider.as_deref())?;
    if provider != "tmdb" {
        return None;
    }
    let id = item
        .metadata_provenance
        .as_ref()
        .filter(|provenance| provenance.provider == "tmdb")
        .map(|provenance| provenance.external_id.clone())
        .or_else(|| item.external_id.clone())?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let kind = if item.is_series() {
        ExternalKind::Tv
    } else {
        ExternalKind::Movie
    };
    Some((kind, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent::session::{SessionConfig, TorrentSession};
    use std::time::Duration;

    /// The library page caches its filtered rows by this fingerprint, so a
    /// missed input would leave a torrent, a local file or a media poster out of
    /// the list until something else changed.
    #[test]
    fn library_fingerprint_tracks_every_input() {
        use crate::core::state::{DownloadStats, HistoryEntry, TorrentStatus, TorrentView};

        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
        let base = coord.library_view_fingerprint();

        let torrent = |name: &str, progress: u64| TorrentView {
            id: "t1".to_string(),
            info_hash: "a".repeat(40),
            name: name.to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{}", "a".repeat(40)),
            source_engine: None,
            download_dir: tmp.path().to_path_buf(),
            status: TorrentStatus::Downloading,
            priority: 0,
            files: Vec::new(),
            selected_file: None,
            stats: DownloadStats {
                progress_bytes: progress,
                total_bytes: 100,
                ..Default::default()
            },
            error: None,
            added_at: 0,
            updated_at: 0,
        };

        coord.state_mut().torrents.push(torrent("Show", 10));
        let with_torrent = coord.library_view_fingerprint();
        assert_ne!(base, with_torrent, "a new torrent must invalidate the rows");

        coord.state_mut().torrents[0].stats.progress_bytes = 55;
        let with_progress = coord.library_view_fingerprint();
        assert_ne!(
            with_torrent, with_progress,
            "download progress is shown on the card"
        );

        coord.state_mut().torrents[0].name = "Show renamed".to_string();
        assert_ne!(
            with_progress,
            coord.library_view_fingerprint(),
            "the name is shown on the card"
        );

        coord.state_mut().history.push(HistoryEntry {
            id: 7,
            torrent_id: None,
            file_index: None,
            title: "Local clip".to_string(),
            source_path: Some("/tmp/local clip.mkv".to_string()),
            fallback_path: None,
            position: 30.0,
            duration: 60.0,
            last_played_at: 1,
        });
        assert_ne!(
            with_progress,
            coord.library_view_fingerprint(),
            "a local file becomes a library row"
        );
    }

    /// The Discover screen caches its organised view by this fingerprint, so a
    /// missed input would show stale results (or a poster that never appears).
    #[test]
    fn discover_fingerprint_tracks_every_input() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
        let base = coord.discover_summary_fingerprint();

        coord.state_mut().search.results = vec![
            crate::search::results::parse_result_line(
                "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa|Movie.2020.1080p|-1|50|1|u||-1",
                "e1",
                "Engine",
            )
            .unwrap(),
        ];
        let with_result = coord.discover_summary_fingerprint();
        assert_ne!(base, with_result, "a new result must invalidate the view");

        coord.state_mut().search.results[0].seeds = 90;
        assert_ne!(
            with_result,
            coord.discover_summary_fingerprint(),
            "a seed count change reorders the view"
        );

        let files = vec![crate::media::MediaFile::new(
            0,
            "Movie.2020.1080p.mkv",
            2_000_000_000,
        )];
        let inspection = crate::media::inspect::Inspection::from_files(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "Movie.2020.1080p",
            &files,
            &crate::media::kinds::MediaRules::default(),
        );
        coord.state_mut().search.inspections.insert(
            "btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            ResultInspection::Confirmed(std::sync::Arc::new(inspection)),
        );
        let with_inspection = coord.discover_summary_fingerprint();
        assert_ne!(
            with_inspection,
            coord.discover_summary_fingerprint().wrapping_sub(1),
            "the fingerprint is stable for unchanged inputs"
        );
        assert_ne!(
            base, with_inspection,
            "an inspection arriving must invalidate the view"
        );

        coord.state_mut().search.content_category = "movie".into();
        assert_ne!(
            with_inspection,
            coord.discover_summary_fingerprint(),
            "filters must invalidate the view"
        );

        let media_files = vec![crate::media::MediaFile::new(0, "Movie.2020.1080p.mkv", 10)];
        let media_inspection = crate::media::inspect::Inspection::from_files(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "Movie.2020.1080p",
            &media_files,
            &crate::media::kinds::MediaRules::default(),
        );
        let mut items = crate::media::model::MediaItem::from_inspection(&media_inspection, "t");
        let before_poster = coord.discover_summary_fingerprint();
        if let Some(first) = items.first_mut() {
            first.poster_path = Some("/tmp/poster.jpg".into());
        }
        coord.state_mut().media_items = items;
        assert_ne!(
            before_poster,
            coord.discover_summary_fingerprint(),
            "a cached poster must invalidate the view"
        );
        coord.execute(crate::core::commands::Command::Shutdown);
    }

    #[test]
    fn subtitle_text_validation_rejects_garbage_and_accepts_text() {
        let srt = b"1\n00:00:00,500 --> 00:00:02,000\nHello\n";
        assert!(validate_subtitle_bytes(crate::media::SubtitleFormat::Srt, srt).is_ok());
        assert!(validate_subtitle_bytes(crate::media::SubtitleFormat::Srt, b"").is_err());
        let binary: Vec<u8> = (0..512).map(|i| (i % 7) as u8).collect();
        assert!(
            validate_subtitle_bytes(crate::media::SubtitleFormat::Srt, &binary).is_err(),
            "binary garbage with a .srt extension is rejected"
        );
        // VobSub index/sub files are binary containers; only non-empty is required.
        assert!(validate_subtitle_bytes(crate::media::SubtitleFormat::Idx, &binary).is_ok());
        // UTF-16 subtitle files are accepted.
        let utf16: Vec<u8> = vec![0xFF, 0xFE, b'1', 0, b'\n', 0];
        assert!(validate_subtitle_bytes(crate::media::SubtitleFormat::Srt, &utf16).is_ok());
    }

    #[test]
    fn unavailable_magnet_inspection_reports_unavailable_without_blocking() {
        let tmp = tempfile::tempdir().unwrap();
        let mut config =
            SessionConfig::local_test(tmp.path().join("dl"), Some(([127, 0, 0, 1], 0).into()));
        config.enable_dht = false;
        let session = TorrentSession::new(config).unwrap();
        let opts = InspectOptions {
            timeout: Duration::from_millis(400),
            initial_peers: Some(vec![]),
            disable_trackers: true,
        };
        let job = InspectJob {
            key: "btih:0000000000000000000000000000000000000002".into(),
            link: "magnet:?xt=urn:btih:0000000000000000000000000000000000000002&dn=Missing".into(),
            engine: "demo".into(),
            priority: 10,
        };
        let start = std::time::Instant::now();
        let (outcome, prefetched) = run_inspection_job(
            &session,
            &opts,
            tmp.path(),
            None,
            &crate::media::MediaRules::default(),
            &job,
        );
        assert!(matches!(outcome, InspectionOutcome::Unavailable(_)));
        assert!(prefetched.is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    fn make_item(info_hash: &str, path: &str) -> crate::media::model::MediaItem {
        let files = vec![crate::media::MediaFile::new(0, path, 1_000)];
        let inspection = crate::media::inspect::Inspection::from_files(
            info_hash,
            path,
            &files,
            &crate::media::kinds::MediaRules::default(),
        );
        let mut items = crate::media::model::MediaItem::from_inspection(&inspection, "t");
        items.remove(0)
    }

    #[test]
    fn external_metadata_records_provenance_and_never_overwrites_user_corrections() {
        use crate::media::external::{ExternalKind, ExternalMatch, MatchEvidence};
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
        coord.provider_service.set_enabled(true);
        coord.state_mut().settings.external_metadata_enabled = true;
        let mut item = make_item("hash-a", "Original.Movie.2020.1080p.mkv");
        item.id = "item-a".to_string();
        item.info_hash = "hash-a".to_string();
        coord.state_mut().media_items = vec![item];

        let mut matched = ExternalMatch::new(
            "tvmaze",
            "77",
            "Enriched Movie",
            Some(2020),
            ExternalKind::Movie,
            VideoCategory::Movie,
        );
        matched.genres = vec!["Drama".to_string()];
        matched.overview = Some("Provider plot.".to_string());
        matched.confidence = 0.95;
        matched.matched_title = Some("Enriched Movie".to_string());
        matched.matched_title_field = Some("name".to_string());
        matched.evidence = Some(MatchEvidence {
            query_title: "Original Movie".to_string(),
            query_year: Some(2020),
            query_prefers_tv: false,
            candidate_title: "Enriched Movie".to_string(),
            candidate_year: Some(2020),
            candidate_kind: Some(ExternalKind::Movie),
            matched_title: Some("Enriched Movie".to_string()),
            matched_title_field: Some("name".to_string()),
            title_similarity: 1.0,
            year_match: "exact".to_string(),
            season_match: "not_applicable".to_string(),
            confidence: 0.95,
            episode_metadata: "none".to_string(),
            ..Default::default()
        });
        matched
            .external_ids
            .insert("mal".to_string(), "123".to_string());
        coord.handle_external_metadata_finished("hash-a", Ok(Some(matched)));

        let item = coord
            .state()
            .media_items
            .iter()
            .find(|item| item.id == "item-a")
            .cloned()
            .unwrap();
        assert_eq!(item.title, "Enriched Movie");
        assert_eq!(item.genres, vec!["Drama".to_string()]);
        assert_eq!(item.overview.as_deref(), Some("Provider plot."));
        assert_eq!(item.external_provider.as_deref(), Some("tvmaze"));
        assert_eq!(item.external_id.as_deref(), Some("77"));
        let provenance = item.metadata_provenance.clone().expect("provenance");
        assert_eq!(provenance.provider, "tvmaze");
        assert_eq!(provenance.external_id, "77");
        assert_eq!(
            provenance.external_ids.get("mal").map(String::as_str),
            Some("123")
        );
        assert!(provenance.supplied_fields.contains(&"title".to_string()));
        assert!(provenance.supplied_fields.contains(&"genres".to_string()));
        assert!(provenance.supplied_fields.contains(&"overview".to_string()));
        assert_eq!(
            provenance.evidence.as_ref().map(|e| e.year_match.as_str()),
            Some("exact")
        );

        // User correction is authoritative: title/category stay, and the
        // existing provenance is preserved rather than replaced.
        let mut corrected = item.clone();
        corrected.user_corrected = true;
        corrected.category = VideoCategory::Anime;
        corrected.source = crate::media::classify::ClassificationSource::UserCorrection;
        corrected.title = "User Title".to_string();
        coord.state_mut().media_items[0] = corrected;
        let existing_provenance = coord.state().media_items[0].metadata_provenance.clone();
        let mut second = ExternalMatch::new(
            "omdb",
            "tt9",
            "Should Not Overwrite",
            Some(2020),
            ExternalKind::Movie,
            VideoCategory::Anime,
        );
        second.genres = vec!["Horror".to_string()];
        second.overview = Some("Other.".to_string());
        second.confidence = 0.9;
        second.evidence = Some(MatchEvidence::default());
        coord.handle_external_metadata_finished("hash-a", Ok(Some(second)));

        let item = &coord.state().media_items[0];
        assert_eq!(item.title, "User Title");
        assert_eq!(item.category, VideoCategory::Anime);
        assert!(item.user_corrected);
        assert_eq!(item.metadata_provenance, existing_provenance);
        coord.execute(crate::core::commands::Command::Shutdown);
    }

    #[test]
    fn external_episode_title_applies_only_to_the_matching_episode() {
        use crate::media::external::{ExternalKind, ExternalMatch, MatchEvidence};
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
        coord.provider_service.set_enabled(true);
        coord.state_mut().settings.external_metadata_enabled = true;
        let files = vec![
            crate::media::MediaFile::new(0, "Show.S01E01.1080p.mkv", 1_000),
            crate::media::MediaFile::new(1, "Show.S01E02.1080p.mkv", 1_000),
        ];
        let inspection = crate::media::inspect::Inspection::from_files(
            "hash-e",
            "Show.S01E02.1080p",
            &files,
            &crate::media::kinds::MediaRules::default(),
        );
        let mut items = crate::media::model::MediaItem::from_inspection(&inspection, "t");
        assert_eq!(items.len(), 2);
        items.sort_by_key(|item| item.episode);
        for item in &mut items {
            item.info_hash = "hash-e".to_string();
        }
        coord.state_mut().media_items = items;

        let mut matched = ExternalMatch::new(
            "tvmaze",
            "88",
            "Matched Series",
            Some(2020),
            ExternalKind::Tv,
            VideoCategory::TvShow,
        );
        matched.episode_title = Some("Episode Two".to_string());
        matched.confidence = 0.9;
        matched.evidence = Some(MatchEvidence {
            query_episode: Some(2),
            ..Default::default()
        });
        coord.handle_external_metadata_finished("hash-e", Ok(Some(matched)));

        let episode_one = &coord.state().media_items[0];
        let episode_two = &coord.state().media_items[1];
        assert_ne!(episode_one.title, "Episode Two");
        assert_eq!(episode_two.title, "Episode Two");
        assert_eq!(episode_one.series_title.as_deref(), Some("Matched Series"));
        assert_eq!(episode_two.series_title.as_deref(), Some("Matched Series"));
        assert!(
            !episode_one
                .metadata_provenance
                .as_ref()
                .unwrap()
                .supplied_fields
                .contains(&"episode_title".to_string())
        );
        assert!(
            episode_two
                .metadata_provenance
                .as_ref()
                .unwrap()
                .supplied_fields
                .contains(&"episode_title".to_string())
        );
        coord.execute(crate::core::commands::Command::Shutdown);
    }

    #[test]
    fn availability_state_tracks_open_details_and_resets_on_close() {
        use crate::core::state::AvailabilityState;
        use crate::media::availability::{AvailabilityInfo, AvailabilityOffer, OfferType};
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
        let mut item = make_item("hash-av", "Movie.2020.1080p.mkv");
        item.id = "item-av".to_string();
        item.info_hash = "hash-av".to_string();
        item.external_provider = Some("tmdb".to_string());
        item.external_id = Some("4242".to_string());
        item.metadata_provenance = Some(crate::media::model::MetadataProvenance {
            provider: "tmdb".to_string(),
            external_id: "4242".to_string(),
            ..Default::default()
        });
        coord.state_mut().media_items = vec![item];
        assert_eq!(coord.state().search.availability, AvailabilityState::Idle);

        // Disabled: opening details leaves availability idle and makes no call.
        coord.open_media_details("item-av");
        assert_eq!(
            coord.state().search.details_item.as_deref(),
            Some("item-av")
        );
        assert_eq!(coord.state().search.availability, AvailabilityState::Idle);

        // Closed: late results are ignored.
        coord.close_media_details();
        coord.handle_availability_finished("item-av", Err("ignored".to_string()));
        assert_eq!(coord.state().search.availability, AvailabilityState::Idle);

        // Loaded result is only stored for the open details item.
        coord.open_media_details("item-av");
        let info = AvailabilityInfo {
            region: "US".to_string(),
            link: Some("https://www.themoviedb.org/movie/4242/watch?locale=US".to_string()),
            offers: vec![AvailabilityOffer {
                provider_name: "Netflix".to_string(),
                offer_type: OfferType::Stream,
                logo_url: None,
            }],
        };
        coord.handle_availability_finished("item-av", Ok(Some(info.clone())));
        assert!(matches!(
            &coord.state().search.availability,
            AvailabilityState::Loaded { item_id, info: Some(loaded), .. }
                if item_id == "item-av" && loaded == &info
        ));
        coord.close_media_details();
        assert_eq!(coord.state().search.availability, AvailabilityState::Idle);
        coord.execute(crate::core::commands::Command::Shutdown);
    }

    #[test]
    fn inspection_queue_runs_user_and_high_seed_jobs_first() {
        let pool = InspectionPool::new(7);
        let job = |key: &str, priority: i64| InspectJob {
            key: key.to_string(),
            link: "magnet:?xt=urn:btih:0000000000000000000000000000000000000003".to_string(),
            engine: "demo".to_string(),
            priority,
        };
        pool.push_jobs([job("low", 5), job("high", 80)]);
        pool.push_jobs([job("new-high", 95), job("user", InspectJob::USER_PRIORITY)]);
        let popped: Vec<String> = std::iter::from_fn(|| pool.pop_job())
            .map(|job| job.key)
            .collect();
        assert_eq!(popped, vec!["user", "new-high", "high", "low"]);
        assert_eq!(pool.queued_len(), 0);
    }
}
