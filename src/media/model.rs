//! Persisted media-library model: one [`MediaItem`] per playable video file,
//! grouped into movies / series at display time. Assets (subtitles, artwork)
//! are attached to the item and survive torrent-session cleanup.

use crate::media::classify::{VideoFormat, clean_title};
use crate::media::inspect::Inspection;
use crate::media::subtitles::SubtitleAsset;
use crate::media::{ArtworkType, ClassificationSource, SubtitleFormat, VideoCategory};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VideoFileAsset {
    pub id: String,
    pub torrent_file_index: usize,
    pub relative_path: String,
    pub size: u64,
    pub resolution: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub sample: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SubtitleAssetRecord {
    pub id: String,
    pub torrent_file_index: usize,
    pub companion_file_index: Option<usize>,
    pub relative_path: String,
    pub format: SubtitleFormat,
    pub language: Option<String>,
    pub flags: Vec<String>,
    pub associated_video_index: Option<usize>,
    /// Downloaded local copy, when it has been retrieved through the engine.
    pub local_path: Option<String>,
    pub user_assigned: bool,
}

impl SubtitleAssetRecord {
    pub fn from_asset(
        info_hash: &str,
        asset: &SubtitleAsset,
        associated_video_index: Option<usize>,
    ) -> Self {
        Self {
            id: format!("{info_hash}:sub:{}", asset.torrent_file_index),
            torrent_file_index: asset.torrent_file_index,
            companion_file_index: asset.companion_file_index,
            relative_path: asset.relative_path.clone(),
            format: asset.format,
            language: asset.language.clone(),
            flags: asset.flags.clone(),
            associated_video_index,
            local_path: None,
            user_assigned: false,
        }
    }

    pub fn language_label(&self) -> String {
        match &self.language {
            Some(code) => crate::media::subtitles::language_name(code)
                .unwrap_or(code.as_str())
                .to_string(),
            None => "Unknown".to_string(),
        }
    }

    pub fn display_label(&self) -> String {
        let mut label = self.language_label();
        if self.flags.iter().any(|f| f == "hearing-impaired") {
            label.push_str(" (HI)");
        }
        if self.flags.iter().any(|f| f == "forced") {
            label.push_str(" (Forced)");
        }
        label
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArtworkAssetRecord {
    pub id: String,
    pub torrent_file_index: usize,
    pub relative_path: String,
    pub role: ArtworkType,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// Cached display image (downscaled JPEG) produced after validation.
    pub display_path: Option<String>,
    /// Preserved original image file.
    pub original_path: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub validated: bool,
    pub user_selected: bool,
    /// Detection confidence (higher wins when picking the automatic poster).
    #[serde(default)]
    pub confidence: f32,
    /// Set when the artwork came from an external metadata provider rather
    /// than the torrent.
    #[serde(default)]
    pub external_url: Option<String>,
}

impl ArtworkAssetRecord {
    pub fn available(&self) -> bool {
        self.validated
            && self
                .display_path
                .as_deref()
                .is_some_and(|p| std::path::Path::new(p).is_file())
    }
}

/// Provenance for metadata supplied by an external provider. Only
/// non-sensitive match evidence is stored here (no credentials or request
/// URLs); user corrections always win over these values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MetadataProvenance {
    pub provider: String,
    pub external_id: String,
    /// Extra provider identifiers (for example `anilist` + `mal`).
    #[serde(default)]
    pub external_ids: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub matched_title: Option<String>,
    #[serde(default)]
    pub matched_title_field: Option<String>,
    #[serde(default)]
    pub confidence: f32,
    /// Item fields that this match actually supplied (title, year, genres,
    /// overview, poster, episode_title, ...).
    #[serde(default)]
    pub supplied_fields: Vec<String>,
    #[serde(default)]
    pub evidence: Option<crate::media::external::MatchEvidence>,
    #[serde(default)]
    pub matched_at: i64,
}

/// Where a library item's video came from, kept so the item can be re-added
/// after its torrent row and playback history are gone. Absent on items that
/// were created before this was recorded.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MediaOrigin {
    /// The reference the user supplied: a magnet link, a `.torrent` URL or a
    /// `.torrent` path.
    pub reference: String,
    /// Search plugin that supplied the result, when it is known.
    #[serde(default)]
    pub engine: Option<String>,
}

impl MediaOrigin {
    pub fn new(reference: &str, engine: Option<&str>) -> Option<Self> {
        let reference = reference.trim();
        if reference.is_empty() {
            return None;
        }
        Some(Self {
            reference: reference.to_string(),
            engine: engine.map(str::to_string),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MediaItem {
    pub id: String,
    pub info_hash: String,
    pub torrent_id: String,
    pub torrent_name: String,
    /// How this item can be re-added once its torrent is removed.
    #[serde(default)]
    pub origin: Option<MediaOrigin>,
    pub title: String,
    pub series_title: Option<String>,
    pub category: VideoCategory,
    pub format: VideoFormat,
    pub tags: Vec<String>,
    pub genres: Vec<String>,
    pub confidence: f32,
    pub source: ClassificationSource,
    pub overview: Option<String>,
    pub external_provider: Option<String>,
    pub external_id: Option<String>,
    /// Which provider supplied the match and the evidence behind it.
    #[serde(default)]
    pub metadata_provenance: Option<MetadataProvenance>,
    pub year: Option<u16>,
    pub resolution: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub user_corrected: bool,
    /// Poster currently used (user selection or automatic).
    pub poster_path: Option<String>,
    pub poster_torrent_file_index: Option<usize>,
    pub user_poster_path: Option<String>,
    pub user_poster_file_index: Option<usize>,
    /// Chosen subtitle for this item (overrides the global preferred language).
    #[serde(default)]
    pub preferred_subtitle_id: Option<String>,
    pub backdrop_path: Option<String>,
    pub video: VideoFileAsset,
    pub subtitles: Vec<SubtitleAssetRecord>,
    pub artwork: Vec<ArtworkAssetRecord>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl MediaItem {
    /// Remember the reference this item came from, so it stays recoverable
    /// after the torrent or its history entry is removed.
    pub fn attach_origin(&mut self, reference: &str, engine: Option<&str>) {
        if let Some(origin) = MediaOrigin::new(reference, engine) {
            self.origin = Some(origin);
        }
    }

    /// The stored add reference, when this item can be restored.
    pub fn origin_reference(&self) -> Option<&str> {
        self.origin
            .as_ref()
            .map(|origin| origin.reference.as_str())
            .filter(|reference| !reference.is_empty())
    }

    pub fn id_for(info_hash: &str, file_index: usize) -> String {
        format!("{info_hash}:{file_index}")
    }

    /// True when the classification confidence is not high.
    pub fn is_uncertain(&self) -> bool {
        crate::media::classify::confidence_band(self.confidence)
            != crate::media::classify::ConfidenceBand::High
    }

    pub fn is_series(&self) -> bool {
        matches!(
            self.format,
            VideoFormat::TvEpisode | VideoFormat::SeriesCollection
        )
    }

    /// Grouping key for series entries (normalized series title).
    pub fn series_key(&self) -> Option<String> {
        if !self.is_series() {
            return None;
        }
        self.series_title.as_deref().map(|title| {
            title
                .to_ascii_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    /// Display title of the series entry (falls back to the item title).
    pub fn series_display_title(&self) -> String {
        self.series_title
            .clone()
            .unwrap_or_else(|| self.title.clone())
    }

    pub fn poster(&self) -> Option<&str> {
        self.poster_path.as_deref()
    }

    pub fn subtitle_languages(&self) -> Vec<String> {
        let mut languages: Vec<String> = Vec::new();
        for subtitle in &self.subtitles {
            if let Some(code) = &subtitle.language
                && !languages.contains(code)
            {
                languages.push(code.clone());
            }
        }
        languages
    }

    /// The subtitle to use automatically for a preferred language.
    pub fn preferred_subtitle(
        &self,
        preferred_language: Option<&str>,
    ) -> Option<&SubtitleAssetRecord> {
        if let Some(language) = preferred_language {
            let candidates: Vec<&SubtitleAssetRecord> = self
                .subtitles
                .iter()
                .filter(|s| s.language.as_deref() == Some(language))
                .collect();
            // Prefer a non-hearing-impaired track, then the first one.
            candidates
                .iter()
                .find(|s| !s.flags.iter().any(|f| f == "hearing-impaired"))
                .copied()
                .or_else(|| candidates.first().copied())
        } else {
            None
        }
    }

    /// Episode label like `S01E02` when known.
    pub fn episode_label(&self) -> Option<String> {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => Some(format!("S{s:02}E{e:02}")),
            (None, Some(e)) => Some(format!("E{e:02}")),
            _ => None,
        }
    }

    /// Label for an episode entry in a playlist: `S01E02 · Title`.
    pub fn episode_entry_label(&self) -> String {
        match self.episode_label() {
            Some(label) if !self.title.trim().is_empty() && self.title != label => {
                format!("{label} · {}", self.title)
            }
            Some(label) => label,
            None => self.title.clone(),
        }
    }

    pub fn apply_user_category(&mut self, category: VideoCategory) {
        self.category = category;
        self.source = ClassificationSource::UserCorrection;
        self.user_corrected = true;
        self.tags.retain(|t| t != "user-category");
        self.tags.push("user-category".to_string());
        self.updated_at = crate::core::state::now_unix();
    }

    /// Select a user poster from the associated artwork candidates.
    pub fn set_preferred_subtitle(&mut self, subtitle_id: Option<String>) -> bool {
        if let Some(id) = &subtitle_id
            && !self.subtitles.iter().any(|s| &s.id == id)
        {
            return false;
        }
        self.preferred_subtitle_id = subtitle_id;
        self.updated_at = crate::core::state::now_unix();
        true
    }

    /// Assign or unassign a subtitle file to this item's video (user
    /// correction of an incorrect or missing association).
    pub fn reassign_subtitle(&mut self, subtitle_id: &str, assigned: bool) -> bool {
        let video_index = self.video.torrent_file_index;
        let Some(subtitle) = self.subtitles.iter_mut().find(|s| s.id == subtitle_id) else {
            return false;
        };
        subtitle.user_assigned = true;
        subtitle.associated_video_index = if assigned { Some(video_index) } else { None };
        self.updated_at = crate::core::state::now_unix();
        true
    }

    pub fn set_user_poster(&mut self, artwork_id: &str) -> bool {
        let Some(asset) = self.artwork.iter_mut().find(|a| a.id == artwork_id) else {
            return false;
        };
        asset.user_selected = true;
        self.user_poster_path = asset.display_path.clone();
        self.user_poster_file_index = Some(asset.torrent_file_index);
        if asset.display_path.is_some() {
            self.poster_path = asset.display_path.clone();
            self.poster_torrent_file_index = Some(asset.torrent_file_index);
        }
        for other in self.artwork.iter_mut() {
            if other.id != artwork_id {
                other.user_selected = false;
            }
        }
        self.updated_at = crate::core::state::now_unix();
        true
    }

    /// Reset to automatic poster selection (clears the user override).
    pub fn reset_user_poster(&mut self) {
        self.user_poster_path = None;
        self.user_poster_file_index = None;
        for asset in &mut self.artwork {
            asset.user_selected = false;
        }
        self.updated_at = crate::core::state::now_unix();
    }

    /// Apply the automatic poster selection: the best available validated
    /// poster, never overriding a user selection.
    pub fn apply_automatic_poster(&mut self) {
        if self.user_poster_path.is_some() {
            return;
        }
        let mut available: Vec<&ArtworkAssetRecord> =
            self.artwork.iter().filter(|a| a.available()).collect();
        available.sort_by(|a, b| {
            let external_rank = |art: &ArtworkAssetRecord| {
                if art.external_url.is_some() { 0 } else { 1 }
            };
            let role_rank = |role: ArtworkType| match role {
                ArtworkType::SeriesPoster | ArtworkType::MoviePoster => 0,
                ArtworkType::SeasonPoster => 1,
                ArtworkType::Backdrop => 2,
                ArtworkType::Banner => 3,
                ArtworkType::EpisodeThumbnail => 4,
                ArtworkType::Thumbnail => 5,
                ArtworkType::Unknown => 6,
            };
            external_rank(a)
                .cmp(&external_rank(b))
                .then_with(|| {
                    b.confidence
                        .partial_cmp(&a.confidence)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| role_rank(a.role).cmp(&role_rank(b.role)))
                .then_with(|| {
                    a.season
                        .unwrap_or(u32::MAX)
                        .cmp(&b.season.unwrap_or(u32::MAX))
                })
                .then_with(|| a.torrent_file_index.cmp(&b.torrent_file_index))
        });
        // Prefer a validated poster; if the torrent contains only other image
        // roles (backdrop, banner, thumbnail), still use the best image as the
        // poster rather than falling back to a monogram.
        let best = available
            .iter()
            .copied()
            .find(|a| a.role.is_poster())
            .or_else(|| available.first().copied());
        if let Some(asset) = best {
            self.poster_path = asset.display_path.clone();
            self.poster_torrent_file_index = Some(asset.torrent_file_index);
        }
        let backdrop = available
            .iter()
            .copied()
            .find(|a| matches!(a.role, ArtworkType::Backdrop | ArtworkType::Banner));
        if let Some(asset) = backdrop {
            self.backdrop_path = asset.display_path.clone();
        }
    }

    /// Build the media items for an inspected torrent: one item per video
    /// file (episodes become separate items grouped by series at display
    /// time). Sample files do not get an item unless they are the only
    /// videos.
    pub fn from_inspection(inspection: &Inspection, torrent_id: &str) -> Vec<MediaItem> {
        let now = crate::core::state::now_unix();
        let mut videos: Vec<_> = inspection.videos.iter().collect();
        if videos.iter().any(|v| !v.sample) {
            videos.retain(|v| !v.sample);
        }
        let mut items = Vec::new();
        let fallback_poster = inspection.poster_candidate().cloned();
        for (position, video) in videos.iter().enumerate() {
            let id = MediaItem::id_for(&inspection.info_hash, video.file_index);
            let is_series = inspection.is_series();
            let video_title = clean_title(&video.relative_path);
            let title = if is_series {
                video_title
                    .clone()
                    .or_else(|| inspection.classification.series_title.clone())
                    .unwrap_or_else(|| inspection.name.clone())
            } else {
                inspection
                    .classification
                    .title
                    .clone()
                    .or(video_title)
                    .unwrap_or_else(|| inspection.name.clone())
            };
            let mut subtitles: Vec<SubtitleAssetRecord> = Vec::new();
            for subtitle in &inspection.subtitles {
                if subtitle.associated_video_index == Some(video.file_index) {
                    subtitles.push(SubtitleAssetRecord::from_asset(
                        &inspection.info_hash,
                        subtitle,
                        Some(video.file_index),
                    ));
                }
            }
            for subtitle in &inspection.unassociated_subtitles {
                let include = if subtitle.ambiguous {
                    subtitle.candidate_video_indices.contains(&video.file_index)
                } else {
                    position == 0
                };
                if include {
                    subtitles.push(SubtitleAssetRecord::from_asset(
                        &inspection.info_hash,
                        subtitle,
                        None,
                    ));
                }
            }
            let artwork: Vec<ArtworkAssetRecord> = inspection
                .artwork
                .iter()
                .map(|candidate| ArtworkAssetRecord {
                    id: format!(
                        "{}:art:{}",
                        inspection.info_hash, candidate.torrent_file_index
                    ),
                    torrent_file_index: candidate.torrent_file_index,
                    relative_path: candidate.relative_path.clone(),
                    role: if candidate.role == ArtworkType::EpisodeThumbnail
                        && candidate.episode != video.episode
                        && candidate.episode.is_some()
                    {
                        ArtworkType::Unknown
                    } else {
                        candidate.role
                    },
                    season: candidate.season,
                    episode: candidate.episode,
                    display_path: None,
                    original_path: None,
                    width: None,
                    height: None,
                    validated: false,
                    user_selected: false,
                    confidence: candidate.confidence,
                    external_url: None,
                })
                .collect();
            let mut item = MediaItem {
                id,
                info_hash: inspection.info_hash.clone(),
                torrent_id: torrent_id.to_string(),
                torrent_name: inspection.name.clone(),
                // Stamped by the caller that holds the add reference.
                origin: None,
                title,
                series_title: inspection.classification.series_title.clone(),
                category: inspection.classification.primary_category,
                format: inspection.classification.format,
                tags: inspection.classification.tags.clone(),
                genres: inspection.classification.genres.clone(),
                confidence: inspection.classification.confidence,
                source: inspection.classification.source,
                overview: None,
                external_provider: None,
                external_id: None,
                metadata_provenance: None,
                year: inspection.classification.year,
                resolution: video
                    .resolution
                    .clone()
                    .or_else(|| inspection.classification.resolution.clone()),
                season: if is_series {
                    video.season
                } else {
                    video.season.or(inspection.classification.season)
                },
                episode: if is_series {
                    video.episode
                } else {
                    video.episode.or(inspection.classification.episode)
                },
                user_corrected: false,
                poster_path: None,
                poster_torrent_file_index: None,
                user_poster_path: None,
                user_poster_file_index: None,
                preferred_subtitle_id: None,
                backdrop_path: None,
                video: VideoFileAsset {
                    id: format!("{}:video:{}", inspection.info_hash, video.file_index),
                    torrent_file_index: video.file_index,
                    relative_path: video.relative_path.clone(),
                    size: video.size,
                    resolution: video.resolution.clone(),
                    season: video.season,
                    episode: video.episode,
                    sample: video.sample,
                },
                subtitles,
                artwork,
                created_at: now,
                updated_at: now,
            };
            // Remember the automatic poster file index for later fetching.
            if let Some(poster) = &fallback_poster {
                item.poster_torrent_file_index = Some(poster.torrent_file_index);
            }
            items.push(item);
        }
        items
    }
}

impl MediaItem {
    /// Merge freshly derived items with an existing persisted item, keeping
    /// everything the user corrected or that was already fetched: user
    /// category, user poster, downloaded subtitles, validated artwork and
    /// external metadata enrichment.
    pub fn merge_with_existing(existing: &MediaItem, mut fresh: MediaItem) -> MediaItem {
        if existing.user_corrected {
            fresh.category = existing.category;
            fresh.source = ClassificationSource::UserCorrection;
            fresh.user_corrected = true;
            fresh.tags = existing.tags.clone();
        }
        fresh.preferred_subtitle_id = existing.preferred_subtitle_id.clone();
        fresh.created_at = existing.created_at;
        fresh.updated_at = crate::core::state::now_unix();
        if existing.external_provider.is_some() {
            fresh.external_provider = existing.external_provider.clone();
            fresh.external_id = existing.external_id.clone();
            fresh.metadata_provenance = existing.metadata_provenance.clone();
            fresh.title = existing.title.clone();
            fresh.series_title = existing.series_title.clone();
            fresh.year = existing.year;
            fresh.overview = existing.overview.clone();
            if !existing.genres.is_empty() {
                fresh.genres = existing.genres.clone();
            }
        }
        for subtitle in &mut fresh.subtitles {
            if let Some(old) = existing
                .subtitles
                .iter()
                .find(|old| old.torrent_file_index == subtitle.torrent_file_index)
            {
                subtitle.local_path = old.local_path.clone();
                subtitle.user_assigned = old.user_assigned;
                if old.user_assigned {
                    subtitle.associated_video_index = old.associated_video_index;
                }
            }
        }
        for artwork in &mut fresh.artwork {
            if let Some(old) = existing.artwork.iter().find(|old| old.id == artwork.id) {
                artwork.display_path = old.display_path.clone();
                artwork.original_path = old.original_path.clone();
                artwork.width = old.width;
                artwork.height = old.height;
                artwork.validated = old.validated;
                artwork.user_selected = old.user_selected;
                artwork.external_url = old.external_url.clone();
                if old.validated {
                    artwork.role = old.role;
                }
            }
        }
        fresh.poster_path = existing.poster_path.clone();
        fresh.poster_torrent_file_index = existing.poster_torrent_file_index;
        fresh.user_poster_path = existing.user_poster_path.clone();
        fresh.user_poster_file_index = existing.user_poster_file_index;
        fresh.backdrop_path = existing.backdrop_path.clone();
        // A fresh item carries the reference it was just added with; anything
        // else keeps the stored one so a re-inspection never loses it.
        if fresh.origin.is_none() {
            fresh.origin = existing.origin.clone();
        }
        fresh
    }
}

/// One season inside a TV/anime series group.
#[derive(Clone, Debug, PartialEq)]
pub struct SeasonGroup {
    pub season: Option<u32>,
    /// Season poster when validated artwork for that season exists.
    pub poster_path: Option<String>,
    pub episodes: Vec<MediaItem>,
}

/// A TV / anime series entry grouping its episodes by season.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesGroup {
    pub key: String,
    pub title: String,
    pub category: VideoCategory,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub overview: Option<String>,
    pub seasons: Vec<SeasonGroup>,
    pub episode_count: usize,
}

/// Every episode of the same series as `current`, ordered by season and then
/// episode (the order a player steps through). Empty when `current` is not part
/// of a series.
/// True when `title` normalises to `key` (see [`MediaItem::series_key`]).
///
/// Comparing without building the key keeps the per-frame playlist scan free of
/// one heap allocation per media item.
fn series_key_matches(title: &str, key: &str) -> bool {
    let mut expected = key.chars();
    let mut wrote_any = false;
    let mut pending_separator = false;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            if wrote_any && pending_separator && expected.next() != Some(' ') {
                return false;
            }
            if expected.next() != Some(ch.to_ascii_lowercase()) {
                return false;
            }
            wrote_any = true;
            pending_separator = false;
        } else if wrote_any {
            pending_separator = true;
        }
    }
    expected.next().is_none()
}

pub fn series_playlist(items: &[MediaItem], current: &MediaItem) -> Vec<MediaItem> {
    let Some(key) = current.series_key() else {
        return Vec::new();
    };
    let mut episodes: Vec<MediaItem> = items
        .iter()
        .filter(|item| {
            item.series_title
                .as_deref()
                .is_some_and(|title| series_key_matches(title, &key))
        })
        .cloned()
        .collect();
    episodes.sort_by(|a, b| {
        a.season
            .unwrap_or(u32::MAX)
            .cmp(&b.season.unwrap_or(u32::MAX))
            .then_with(|| {
                a.episode
                    .unwrap_or(u32::MAX)
                    .cmp(&b.episode.unwrap_or(u32::MAX))
            })
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    episodes
}

/// The episodes before and after `current` in its series.
pub fn episode_neighbors(
    items: &[MediaItem],
    current: &MediaItem,
) -> (Option<MediaItem>, Option<MediaItem>) {
    let playlist = series_playlist(items, current);
    let Some(position) = playlist.iter().position(|item| item.id == current.id) else {
        return (None, None);
    };
    (
        position
            .checked_sub(1)
            .and_then(|index| playlist.get(index))
            .cloned(),
        playlist.get(position + 1).cloned(),
    )
}

/// Library content organized into media items rather than raw torrents.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaLibraryView {
    pub movies: Vec<MediaItem>,
    pub series: Vec<SeriesGroup>,
    pub other: Vec<MediaItem>,
}

/// Group persisted media items into movies, TV/anime series (with seasons and
/// episodes) and other videos. Adult items are hidden unless enabled.
pub fn group_media_items(items: &[MediaItem], show_adult: bool) -> MediaLibraryView {
    let mut view = MediaLibraryView::default();
    let mut series_map: Vec<SeriesGroup> = Vec::new();
    // Index into `series_map` by series key and by (series, season) so grouping
    // stays linear: the library is regrouped on every frame it is shown.
    let mut series_index: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut season_index: std::collections::HashMap<(usize, Option<u32>), usize> =
        std::collections::HashMap::new();
    for item in items {
        if item.category.is_adult() && !show_adult {
            continue;
        }
        if let Some(key) = item.series_key() {
            let group_at = match series_index.get(&key) {
                Some(index) => *index,
                None => {
                    series_map.push(SeriesGroup {
                        key: key.clone(),
                        title: item.series_display_title(),
                        category: if item.category == VideoCategory::Anime {
                            VideoCategory::Anime
                        } else {
                            VideoCategory::TvShow
                        },
                        poster_path: None,
                        backdrop_path: None,
                        overview: None,
                        seasons: Vec::new(),
                        episode_count: 0,
                    });
                    let index = series_map.len() - 1;
                    series_index.insert(key, index);
                    index
                }
            };
            let group = &mut series_map[group_at];
            if group.poster_path.is_none() {
                group.poster_path = item.poster_path.clone();
            }
            if group.backdrop_path.is_none() {
                group.backdrop_path = item.backdrop_path.clone();
            }
            if group.overview.is_none() {
                group.overview = item.overview.clone();
            }
            if group.category != VideoCategory::Anime && item.category == VideoCategory::Anime {
                group.category = VideoCategory::Anime;
            }
            let season_at = match season_index.get(&(group_at, item.season)) {
                Some(index) => *index,
                None => {
                    group.seasons.push(SeasonGroup {
                        season: item.season,
                        poster_path: None,
                        episodes: Vec::new(),
                    });
                    let index = group.seasons.len() - 1;
                    season_index.insert((group_at, item.season), index);
                    index
                }
            };
            let season_entry = &mut series_map[group_at].seasons[season_at];
            if season_entry.poster_path.is_none()
                && let Some(art) = item.artwork.iter().find(|a| {
                    a.available() && a.role == ArtworkType::SeasonPoster && a.season == item.season
                })
            {
                season_entry.poster_path = art.display_path.clone();
            }
            season_entry.episodes.push(item.clone());
            series_map[group_at].episode_count += 1;
            continue;
        }
        let is_other = matches!(item.category, VideoCategory::Other | VideoCategory::Unknown)
            || matches!(
                item.format,
                VideoFormat::Compilation | VideoFormat::Tutorial | VideoFormat::ShortFilm
            );
        if is_other {
            view.other.push(item.clone());
        } else {
            view.movies.push(item.clone());
        }
    }
    for group in &mut series_map {
        group.seasons.sort_by(|a, b| {
            a.season
                .unwrap_or(u32::MAX)
                .cmp(&b.season.unwrap_or(u32::MAX))
        });
        for season in &mut group.seasons {
            season.episodes.sort_by(|a, b| {
                a.episode
                    .unwrap_or(u32::MAX)
                    .cmp(&b.episode.unwrap_or(u32::MAX))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                    .then_with(|| a.video.torrent_file_index.cmp(&b.video.torrent_file_index))
            });
            if season.poster_path.is_none() {
                season.poster_path = season
                    .episodes
                    .iter()
                    .find_map(|episode| episode.poster_path.clone());
            }
        }
        group.seasons.sort_by_key(|s| s.season.unwrap_or(u32::MAX));
    }
    view.movies.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    view.series = series_map;
    view.series
        .sort_by_key(|series| series.title.to_lowercase());
    view.other.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::MediaFile;
    use crate::media::kinds::MediaRules;

    fn inspection(paths: &[&str], name: &str) -> Inspection {
        let files: Vec<MediaFile> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| MediaFile::new(i, *p, 10_000))
            .collect();
        Inspection::from_files("deadbeef", name, &files, &MediaRules::default())
    }

    #[test]
    fn builds_one_item_per_episode_with_own_subtitles_and_shared_artwork() {
        let inspection = inspection(
            &[
                "Season 01/Show.S01E01.mkv",
                "Season 01/Show.S01E02.mkv",
                "Season 01/Show.S01E01.en.srt",
                "Season 01/Show.S01E02.en.srt",
                "Season 01/poster.jpg",
                "Season 01/Show.S01E01-thumb.jpg",
            ],
            "Show.Season.01",
        );
        let items = MediaItem::from_inspection(&inspection, "torrent-1");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].episode, Some(1));
        assert_eq!(items[1].episode, Some(2));
        assert_eq!(items[0].subtitles.len(), 1);
        assert_eq!(
            items[0].subtitles[0].relative_path,
            "Season 01/Show.S01E01.en.srt"
        );
        assert_eq!(
            items[1].subtitles[0].relative_path,
            "Season 01/Show.S01E02.en.srt"
        );
        assert_eq!(items[0].subtitle_languages(), vec!["en"]);
        assert_eq!(items[0].series_key(), Some("show".to_string()));
        assert!(items[0].is_series());
        // Episode thumbnail only keeps its role on the matching episode.
        let roles_e1: Vec<ArtworkType> = items[0].artwork.iter().map(|a| a.role).collect();
        let roles_e2: Vec<ArtworkType> = items[1].artwork.iter().map(|a| a.role).collect();
        assert!(roles_e1.contains(&ArtworkType::EpisodeThumbnail));
        assert!(!roles_e2.contains(&ArtworkType::EpisodeThumbnail));
        assert_eq!(items[0].id, "deadbeef:0");
    }

    #[test]
    fn user_poster_and_category_corrections_are_retained() {
        let inspection = inspection(
            &["Movie.2020.mkv", "poster.jpg", "backdrop.jpg"],
            "Movie.2020.1080p",
        );
        let mut items = MediaItem::from_inspection(&inspection, "t");
        assert_eq!(items.len(), 1);
        let item = &mut items[0];
        assert_eq!(item.category, VideoCategory::Movie);
        item.apply_user_category(VideoCategory::Documentary);
        assert_eq!(item.category, VideoCategory::Documentary);
        assert_eq!(item.source, ClassificationSource::UserCorrection);
        assert!(item.user_corrected);

        // Mark one artwork validated and select it as user poster.
        let poster_id = item.artwork[0].id.clone();
        item.artwork[0].validated = true;
        item.artwork[0].display_path = Some("/cache/poster.jpg".into());
        assert!(item.set_user_poster(&poster_id));
        assert_eq!(item.poster_path.as_deref(), Some("/cache/poster.jpg"));
        assert_eq!(item.user_poster_path.as_deref(), Some("/cache/poster.jpg"));
        assert!(item.artwork[0].user_selected);

        // Automatic selection must never override the user's choice.
        item.apply_automatic_poster();
        assert_eq!(item.poster_path.as_deref(), Some("/cache/poster.jpg"));

        item.reset_user_poster();
        assert!(item.user_poster_path.is_none());
        item.apply_automatic_poster();
        assert_eq!(item.poster_path.as_deref(), Some("/cache/poster.jpg"));
    }

    #[test]
    fn automatic_poster_handles_multiple_images_and_falls_back_across_roles() {
        let tmp = tempfile::tempdir().unwrap();
        let movie_inspection = inspection(
            &["Movie.2020.mkv", "stills/one.jpg", "two.png"],
            "Movie.2020.1080p",
        );
        let mut items = MediaItem::from_inspection(&movie_inspection, "t");
        let item = &mut items[0];
        for art in &mut item.artwork {
            let path = tmp.path().join(format!("{}.jpg", art.torrent_file_index));
            std::fs::write(&path, b"jpeg").unwrap();
            art.display_path = Some(path.to_string_lossy().to_string());
            art.validated = true;
        }
        item.apply_automatic_poster();
        let first_poster = item.poster_path.clone().expect("poster chosen");
        assert!(
            first_poster.ends_with("2.jpg"),
            "root image wins: {first_poster}"
        );

        // If the best image cannot be read, the next validated image is used.
        let _ = std::fs::remove_file(&first_poster);
        item.apply_automatic_poster();
        let second_poster = item.poster_path.clone().expect("fallback poster");
        assert!(
            second_poster.ends_with("1.jpg"),
            "next image wins: {second_poster}"
        );

        // A torrent whose only image is a backdrop still gets it as poster.
        let only_backdrop = inspection(&["Movie.mkv", "backdrop.jpg"], "Movie.2020.1080p");
        let mut items = MediaItem::from_inspection(&only_backdrop, "t2");
        let item = &mut items[0];
        let path = tmp.path().join("backdrop.jpg");
        std::fs::write(&path, b"jpeg").unwrap();
        item.artwork[0].display_path = Some(path.to_string_lossy().to_string());
        item.artwork[0].validated = true;
        item.apply_automatic_poster();
        assert_eq!(item.poster_path.as_deref(), Some(path.to_str().unwrap()));
    }

    #[test]
    fn groups_a_long_anime_batch_as_one_series_instead_of_thousands_of_cards() {
        let name = "[台配] 海贼王 (One Piece) (Episode 1-1155 + Specials + Movie) (Taiwanese Mandarin Chinese Dub) (Matching Soft Subs) [国语][中文配音] (航海王) (海賊王)";
        let mut paths: Vec<String> = (1..=1155)
            .map(|episode| format!("[台配] 海贼王 - {episode:04}.mp4"))
            .collect();
        paths.push("Special 01.mp4".to_string());
        paths.push("One Piece Movie 2020.mp4".to_string());
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let batch = inspection(&refs, name);
        assert_eq!(batch.classification.format, VideoFormat::SeriesCollection);
        assert_eq!(
            batch.classification.series_title.as_deref(),
            Some("海贼王 (One Piece)")
        );
        let items = MediaItem::from_inspection(&batch, "t1");
        assert_eq!(items.len(), 1157);
        assert_eq!(
            items.iter().filter(|item| item.episode.is_some()).count(),
            1155
        );
        let view = group_media_items(&items, true);
        assert_eq!(view.series.len(), 1, "one series card, not 1157 cards");
        assert!(view.movies.is_empty(), "no episode becomes a movie card");
        assert!(view.other.is_empty(), "no episode lands in Other");
        assert_eq!(view.series[0].title, "海贼王 (One Piece)");
        assert_eq!(view.series[0].seasons.len(), 1);
        assert_eq!(view.series[0].episode_count, 1157);
    }

    #[test]
    fn groups_episodes_into_seasons_and_keeps_movies_separate() {
        let series_inspection = inspection(
            &[
                "Season 01/Show.S01E02.mkv",
                "Season 01/Show.S01E01.mkv",
                "Season 02/Show.S02E01.mkv",
                "random.exe",
            ],
            "Show.Season.01",
        );
        let mut items = MediaItem::from_inspection(&series_inspection, "t1");
        let movie_inspection = inspection(&["Movie.2020.mkv"], "Movie.2020.1080p");
        let movie = MediaItem::from_inspection(&movie_inspection, "t2");
        items.extend(movie);
        let clip_inspection = inspection(&["clip.mp4"], "clip");
        let clip = MediaItem::from_inspection(&clip_inspection, "t3");
        // Unknown category item without structure lands in "other".
        assert_eq!(clip[0].category, VideoCategory::Unknown);
        items.extend(clip);

        let view = group_media_items(&items, false);
        assert_eq!(view.series.len(), 1, "one series group for the episodes");
        let series = &view.series[0];
        assert_eq!(series.title, "Show");
        assert_eq!(series.seasons.len(), 2, "season 1 and season 2");
        assert_eq!(series.episode_count, 3);
        assert_eq!(series.seasons[0].season, Some(1));
        assert_eq!(series.seasons[0].episodes.len(), 2);
        assert_eq!(series.seasons[0].episodes[0].episode, Some(1));
        assert_eq!(series.seasons[0].episodes[1].episode, Some(2));
        assert_eq!(series.seasons[1].season, Some(2));
        assert_eq!(series.seasons[1].episodes.len(), 1);
        assert_eq!(view.movies.len(), 1);
        assert_eq!(view.movies[0].title, "Movie");
        assert_eq!(view.other.len(), 1);
    }

    #[test]
    fn merge_keeps_user_corrections_posters_and_cached_assets() {
        let inspection = inspection(
            &["Movie.2020.mkv", "Movie.en.srt", "poster.jpg"],
            "Movie.2020.1080p",
        );
        let mut existing = MediaItem::from_inspection(&inspection, "t").remove(0);
        existing.apply_user_category(VideoCategory::Documentary);
        let poster_id = existing.artwork[0].id.clone();
        existing.artwork[0].validated = true;
        existing.artwork[0].display_path = Some("/cache/poster.jpg".into());
        existing.artwork[0].role = ArtworkType::MoviePoster;
        assert!(existing.set_user_poster(&poster_id));
        existing.subtitles[0].local_path = Some("/cache/sub.srt".into());
        existing.overview = Some("External overview".into());
        existing.external_provider = Some("tmdb".into());
        existing.title = "Verified Title".into();

        let fresh = MediaItem::from_inspection(&inspection, "t").remove(0);
        let merged = MediaItem::merge_with_existing(&existing, fresh);
        assert_eq!(merged.category, VideoCategory::Documentary);
        assert!(merged.user_corrected);
        assert_eq!(merged.poster_path.as_deref(), Some("/cache/poster.jpg"));
        assert_eq!(
            merged.user_poster_path.as_deref(),
            Some("/cache/poster.jpg")
        );
        assert_eq!(
            merged.subtitles[0].local_path.as_deref(),
            Some("/cache/sub.srt")
        );
        assert!(merged.artwork[0].validated);
        assert_eq!(merged.title, "Verified Title");
        assert_eq!(merged.external_provider.as_deref(), Some("tmdb"));
        assert_eq!(merged.created_at, existing.created_at);
    }

    #[test]
    fn series_playlist_orders_across_seasons_and_finds_neighbors() {
        let episodes = MediaItem::from_inspection(
            &inspection(
                &["Show.S01E01.mkv", "Show.S01E02.mkv", "Show.S02E01.mkv"],
                "Show.Season.01",
            ),
            "hash",
        );
        let movie = MediaItem::from_inspection(
            &inspection(&["Movie.2020.mkv"], "Movie.2020.1080p"),
            "moviehash",
        );
        // Deliberately out of order: the playlist sorts by season then episode.
        let mut all: Vec<MediaItem> = episodes.iter().rev().cloned().collect();
        all.extend(movie.iter().cloned());
        let lookup = |label: &str| {
            all.iter()
                .find(|item| item.episode_label().as_deref() == Some(label))
                .expect("episode present")
                .clone()
        };

        let playlist = series_playlist(&all, &lookup("S01E02"));
        let labels: Vec<String> = playlist
            .iter()
            .filter_map(|item| item.episode_label())
            .collect();
        assert_eq!(labels, vec!["S01E01", "S01E02", "S02E01"]);

        let (previous, next) = episode_neighbors(&all, &lookup("S01E02"));
        assert_eq!(
            previous.and_then(|item| item.episode_label()),
            Some("S01E01".to_string())
        );
        assert_eq!(
            next.and_then(|item| item.episode_label()),
            Some("S02E01".to_string())
        );
        let (previous_first, _) = episode_neighbors(&all, &lookup("S01E01"));
        assert!(previous_first.is_none(), "first episode has no previous");
        let (_, next_last) = episode_neighbors(&all, &lookup("S02E01"));
        assert!(next_last.is_none(), "last episode has no next");

        let movie_item = &movie[0];
        assert!(series_playlist(&all, movie_item).is_empty());
        assert_eq!(episode_neighbors(&all, movie_item), (None, None));
        assert!(lookup("S01E02").episode_entry_label().contains("S01E02"));
    }

    #[test]
    fn preferred_subtitle_prefers_non_hi_track_of_that_language() {
        let inspection = inspection(
            &[
                "Movie.mkv",
                "Movie.en.hi.srt",
                "Movie.en.srt",
                "Movie.hi.srt",
            ],
            "Movie.2020.1080p",
        );
        let items = MediaItem::from_inspection(&inspection, "t");
        let item = &items[0];
        let en = item.preferred_subtitle(Some("en")).unwrap();
        assert_eq!(en.relative_path, "Movie.en.srt");
        let hi = item.preferred_subtitle(Some("hi")).unwrap();
        assert_eq!(hi.relative_path, "Movie.hi.srt");
        assert!(item.preferred_subtitle(Some("ja")).is_none());
        assert!(item.preferred_subtitle(None).is_none());
    }

    #[test]
    fn legacy_media_item_json_without_provenance_still_loads() {
        let inspection = inspection(&["Movie.2020.1080p.mkv"], "Movie.2020.1080p");
        let item = &MediaItem::from_inspection(&inspection, "t")[0];
        let mut value = serde_json::to_value(item).unwrap();
        value.as_object_mut().unwrap().remove("metadata_provenance");
        let decoded: MediaItem = serde_json::from_value(value).unwrap();
        assert!(decoded.metadata_provenance.is_none());
        assert_eq!(decoded.id, item.id);
    }

    #[test]
    fn legacy_media_item_json_without_an_origin_still_loads() {
        let inspection = inspection(&["Movie.2020.1080p.mkv"], "Movie.2020.1080p");
        let item = &MediaItem::from_inspection(&inspection, "t")[0];
        let mut value = serde_json::to_value(item).unwrap();
        value.as_object_mut().unwrap().remove("origin");
        let decoded: MediaItem = serde_json::from_value(value).unwrap();
        assert!(decoded.origin.is_none());
        assert!(decoded.origin_reference().is_none());
        assert_eq!(decoded.id, item.id);
    }

    #[test]
    fn origin_round_trips_and_merge_prefers_a_fresh_one() {
        let inspection = inspection(&["Movie.2020.1080p.mkv"], "Movie.2020.1080p");
        let mut existing = MediaItem::from_inspection(&inspection, "t").remove(0);
        existing.attach_origin("magnet:?xt=urn:btih:deadbeef", Some("demo"));
        let restored: MediaItem =
            serde_json::from_str(&serde_json::to_string(&existing).unwrap()).unwrap();
        assert_eq!(
            restored.origin_reference(),
            Some("magnet:?xt=urn:btih:deadbeef")
        );
        assert_eq!(
            restored.origin.as_ref().unwrap().engine.as_deref(),
            Some("demo")
        );

        // An inspection registered again without a reference keeps the stored
        // one instead of leaving the item unrecoverable.
        let fresh = MediaItem::from_inspection(&inspection, "t").remove(0);
        let merged = MediaItem::merge_with_existing(&existing, fresh);
        assert_eq!(
            merged.origin_reference(),
            Some("magnet:?xt=urn:btih:deadbeef")
        );

        // A fresh item that knows its reference replaces the stored one.
        let mut restamped = MediaItem::from_inspection(&inspection, "t").remove(0);
        restamped.attach_origin("https://example.test/again.torrent", None);
        let merged = MediaItem::merge_with_existing(&existing, restamped);
        assert_eq!(
            merged.origin_reference(),
            Some("https://example.test/again.torrent")
        );
        assert!(merged.origin.as_ref().unwrap().engine.is_none());
    }

    #[test]
    fn empty_reference_is_never_stored_as_an_origin() {
        let inspection = inspection(&["Movie.2020.1080p.mkv"], "Movie.2020.1080p");
        let mut item = MediaItem::from_inspection(&inspection, "t").remove(0);
        item.attach_origin("   ", None);
        assert!(item.origin.is_none());
    }

    #[test]
    fn merge_keeps_existing_provenance_and_user_corrections() {
        let inspection = inspection(&["Movie.2020.1080p.mkv"], "Movie.2020.1080p");
        let original = MediaItem::from_inspection(&inspection, "t").remove(0);
        let mut existing = original.clone();
        existing.external_provider = Some("tvmaze".to_string());
        existing.external_id = Some("77".to_string());
        existing.metadata_provenance = Some(MetadataProvenance {
            provider: "tvmaze".to_string(),
            external_id: "77".to_string(),
            matched_title: Some("Matched".to_string()),
            confidence: 0.9,
            supplied_fields: vec!["title".to_string()],
            ..Default::default()
        });
        existing.apply_user_category(VideoCategory::Anime);
        let fresh = MediaItem::from_inspection(&inspection, "t").remove(0);
        let merged = MediaItem::merge_with_existing(&existing, fresh);
        assert_eq!(merged.category, VideoCategory::Anime);
        assert!(merged.user_corrected);
        assert_eq!(merged.metadata_provenance, existing.metadata_provenance);
        assert_eq!(merged.external_provider.as_deref(), Some("tvmaze"));
    }
}
