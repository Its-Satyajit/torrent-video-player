//! Deterministic video-content classification from local evidence only:
//! torrent title, video filenames and folder structure.
//!
//! Every rule is evidence-based and carries a confidence score. When the
//! evidence is weak the category stays `Unknown` instead of guessing.

use crate::media::MediaFile;
use crate::media::kinds::{extension_of, file_name_of, file_stem_of, parent_dir_of};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCategory {
    Movie,
    TvShow,
    Anime,
    MusicVideo,
    Concert,
    Sports,
    Documentary,
    Educational,
    Adult,
    Other,
    Unknown,
}

impl VideoCategory {
    pub const ALL: &'static [VideoCategory] = &[
        VideoCategory::Movie,
        VideoCategory::TvShow,
        VideoCategory::Anime,
        VideoCategory::MusicVideo,
        VideoCategory::Concert,
        VideoCategory::Sports,
        VideoCategory::Documentary,
        VideoCategory::Educational,
        VideoCategory::Adult,
        VideoCategory::Other,
        VideoCategory::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            VideoCategory::Movie => "movie",
            VideoCategory::TvShow => "tv_show",
            VideoCategory::Anime => "anime",
            VideoCategory::MusicVideo => "music_video",
            VideoCategory::Concert => "concert",
            VideoCategory::Sports => "sports",
            VideoCategory::Documentary => "documentary",
            VideoCategory::Educational => "educational",
            VideoCategory::Adult => "adult",
            VideoCategory::Other => "other",
            VideoCategory::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoCategory::Movie => "Movie",
            VideoCategory::TvShow => "TV Show",
            VideoCategory::Anime => "Anime",
            VideoCategory::MusicVideo => "Music Video",
            VideoCategory::Concert => "Concert",
            VideoCategory::Sports => "Sports",
            VideoCategory::Documentary => "Documentary",
            VideoCategory::Educational => "Educational",
            VideoCategory::Adult => "Adult",
            VideoCategory::Other => "Other",
            VideoCategory::Unknown => "Unknown",
        }
    }

    pub fn is_adult(self) -> bool {
        matches!(self, VideoCategory::Adult)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoFormat {
    FeatureFilm,
    TvEpisode,
    SeriesCollection,
    ShortFilm,
    MusicPerformance,
    LiveEvent,
    Tutorial,
    Compilation,
    Unknown,
}

impl VideoFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            VideoFormat::FeatureFilm => "feature_film",
            VideoFormat::TvEpisode => "tv_episode",
            VideoFormat::SeriesCollection => "series_collection",
            VideoFormat::ShortFilm => "short_film",
            VideoFormat::MusicPerformance => "music_performance",
            VideoFormat::LiveEvent => "live_event",
            VideoFormat::Tutorial => "tutorial",
            VideoFormat::Compilation => "compilation",
            VideoFormat::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "feature_film" => VideoFormat::FeatureFilm,
            "tv_episode" => VideoFormat::TvEpisode,
            "series_collection" => VideoFormat::SeriesCollection,
            "short_film" => VideoFormat::ShortFilm,
            "music_performance" => VideoFormat::MusicPerformance,
            "live_event" => VideoFormat::LiveEvent,
            "tutorial" => VideoFormat::Tutorial,
            "compilation" => VideoFormat::Compilation,
            "unknown" => VideoFormat::Unknown,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoFormat::FeatureFilm => "Feature film",
            VideoFormat::TvEpisode => "TV episode",
            VideoFormat::SeriesCollection => "Series collection",
            VideoFormat::ShortFilm => "Short film",
            VideoFormat::MusicPerformance => "Music performance",
            VideoFormat::LiveEvent => "Live event",
            VideoFormat::Tutorial => "Tutorial",
            VideoFormat::Compilation => "Compilation",
            VideoFormat::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassificationSource {
    Filename,
    TorrentMetadata,
    ExternalMetadata,
    UserCorrection,
    Unknown,
}

impl ClassificationSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ClassificationSource::Filename => "filename",
            ClassificationSource::TorrentMetadata => "torrent_metadata",
            ClassificationSource::ExternalMetadata => "external_metadata",
            ClassificationSource::UserCorrection => "user_correction",
            ClassificationSource::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "filename" => ClassificationSource::Filename,
            "torrent_metadata" => ClassificationSource::TorrentMetadata,
            "external_metadata" => ClassificationSource::ExternalMetadata,
            "user_correction" => ClassificationSource::UserCorrection,
            "unknown" => ClassificationSource::Unknown,
            _ => return None,
        })
    }
}

/// Confidence bands used by the UI.
pub const CONFIDENCE_HIGH: f32 = 0.7;
pub const CONFIDENCE_MEDIUM: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfidenceBand {
    High,
    Medium,
    Low,
}

pub fn confidence_band(confidence: f32) -> ConfidenceBand {
    if confidence >= CONFIDENCE_HIGH {
        ConfidenceBand::High
    } else if confidence >= CONFIDENCE_MEDIUM {
        ConfidenceBand::Medium
    } else {
        ConfidenceBand::Low
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VideoClassification {
    pub primary_category: VideoCategory,
    pub format: VideoFormat,
    pub tags: Vec<String>,
    pub genres: Vec<String>,
    pub confidence: f32,
    pub source: ClassificationSource,
    /// Display title derived from the actual filename/torrent name (never
    /// external metadata unless that lookup succeeded).
    pub title: Option<String>,
    /// Series title when the content is an episode/series collection.
    pub series_title: Option<String>,
    pub year: Option<u16>,
    pub resolution: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

impl Default for VideoClassification {
    fn default() -> Self {
        Self {
            primary_category: VideoCategory::Unknown,
            format: VideoFormat::Unknown,
            tags: Vec::new(),
            genres: Vec::new(),
            confidence: 0.0,
            source: ClassificationSource::Unknown,
            title: None,
            series_title: None,
            year: None,
            resolution: None,
            season: None,
            episode: None,
        }
    }
}

impl VideoClassification {
    pub fn is_adult(&self) -> bool {
        self.primary_category.is_adult()
    }

    pub fn is_uncertain(&self) -> bool {
        confidence_band(self.confidence) != ConfidenceBand::High
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

/// One video candidate inside a torrent, with the per-file evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoCandidate {
    pub file_index: usize,
    pub relative_path: String,
    pub size: u64,
    pub resolution: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub sample: bool,
}

/// Episode marker parsed from a filename or folder name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpisodeTag {
    pub season: Option<u32>,
    pub episode: u32,
}

fn re(pattern: &'static str) -> &'static Regex {
    static CACHE: OnceLock<std::sync::Mutex<Vec<(&'static str, &'static Regex)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    let mut guard = cache.lock().expect("regex cache poisoned");
    if let Some((_, compiled)) = guard.iter().find(|(p, _)| *p == pattern) {
        return compiled;
    }
    let compiled = Box::leak(Box::new(Regex::new(pattern).expect("valid regex")));
    guard.push((pattern, compiled));
    compiled
}

fn season_episode_re() -> &'static Regex {
    re(r"(?i)(?:^|[^a-z0-9])s(\d{1,2})[\s._-]?e(\d{1,3})(?:[^0-9]|$)")
}
fn x_episode_re() -> &'static Regex {
    re(r"(?i)(?:^|[^a-z0-9])(\d{1,2})x(\d{1,3})(?:[^0-9]|$)")
}
fn season_episode_words_re() -> &'static Regex {
    re(r"(?i)\bseason[\s._-]*(\d{1,2})[\s._-]*episode[\s._-]*(\d{1,3})\b")
}
fn episode_word_re() -> &'static Regex {
    re(r"(?i)\b(?:episode|ep)[\s._-]*(\d{1,3})\b")
}
fn anime_group_re() -> &'static Regex {
    re(r"^\s*\[[^\]]+\]")
}
fn anime_number_re() -> &'static Regex {
    re(r"(?:^|\s)-\s*(\d{1,3})(?:v\d)?(?:\s|\[|\(|$)")
}
fn season_folder_re() -> &'static Regex {
    re(r"(?i)^season[\s._-]*(\d{1,2})$")
}
fn year_re() -> &'static Regex {
    re(r"(?:^|[^0-9])((?:19|20)\d{2})(?:[^0-9]|$)")
}
fn resolution_re() -> &'static Regex {
    re(r"(?i)(?:^|[^a-z0-9])(2160p|1440p|1080p|720p|576p|480p|360p|4k)(?:[^a-z0-9]|$)")
}
fn bracket_group_re() -> &'static Regex {
    re(r"\[[^\]]*\]")
}
fn separators_re() -> &'static Regex {
    re(r"[._]+")
}

/// Parse an episode marker from a filename or path.
pub fn parse_episode(text: &str) -> Option<EpisodeTag> {
    if let Some(caps) = season_episode_re().captures(text) {
        return Some(EpisodeTag {
            season: caps.get(1).and_then(|m| m.as_str().parse().ok()),
            episode: caps.get(2).and_then(|m| m.as_str().parse().ok())?,
        });
    }
    if let Some(caps) = season_episode_words_re().captures(text) {
        return Some(EpisodeTag {
            season: caps.get(1).and_then(|m| m.as_str().parse().ok()),
            episode: caps.get(2).and_then(|m| m.as_str().parse().ok())?,
        });
    }
    if let Some(caps) = x_episode_re().captures(text) {
        // Avoid matching a year range or resolution such as 1920x1080.
        let season: u32 = caps.get(1)?.as_str().parse().ok()?;
        let episode: u32 = caps.get(2)?.as_str().parse().ok()?;
        if season <= 50 && episode <= 500 {
            return Some(EpisodeTag {
                season: Some(season),
                episode,
            });
        }
    }
    if anime_group_re().is_match(text)
        && let Some(caps) = anime_number_re().captures(text)
    {
        return Some(EpisodeTag {
            season: None,
            episode: caps.get(1)?.as_str().parse().ok()?,
        });
    }
    if let Some(caps) = episode_word_re().captures(text) {
        return Some(EpisodeTag {
            season: None,
            episode: caps.get(1)?.as_str().parse().ok()?,
        });
    }
    None
}

/// Season number from a folder name such as `Season 01`.
pub fn season_from_folder(dir: &str) -> Option<u32> {
    let last = dir.rsplit('/').next()?.trim();
    season_folder_re()
        .captures(last)
        .and_then(|caps| caps.get(1))
        .and_then(|m| m.as_str().parse().ok())
}

/// Resolution tag from a title or filename (`1080p`, `2160p`, `720p`, ...).
pub fn parse_resolution(text: &str) -> Option<String> {
    resolution_re()
        .captures(text)
        .and_then(|caps| caps.get(1))
        .map(|m| {
            let value = m.as_str().to_ascii_lowercase();
            if value == "4k" {
                "2160p".to_string()
            } else {
                value
            }
        })
}

/// Release year from a title/filename (1900–2035).
pub fn parse_year(text: &str) -> Option<u16> {
    let mut found = None;
    for caps in year_re().captures_iter(text) {
        if let Some(m) = caps.get(1)
            && let Ok(year) = m.as_str().parse::<u16>()
            && (1900..=2035).contains(&year)
        {
            found = Some(year);
        }
    }
    found
}

fn cleaned_tokens(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

fn has_token(tokens: &[String], needles: &[&str]) -> bool {
    tokens.iter().any(|t| needles.iter().any(|n| n == t))
}

fn has_phrase(lower: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| lower.contains(p))
}

/// Release-quality tokens that commonly accompany a movie release name.
fn has_release_tokens(tokens: &[String]) -> bool {
    has_token(
        tokens,
        &[
            "bluray", "blu", "brrip", "bdrip", "webrip", "web", "webdl", "hdtv", "dvdrip", "remux",
            "x264", "x265", "h264", "h265", "hevc", "avc", "aac", "dts", "atmos", "proper",
            "repack", "extended", "unrated", "imax",
        ],
    ) || has_phrase(
        &tokens.join(" "),
        &["web-dl", "web dl", "blu-ray", "blu ray", "hdrip"],
    )
}

const ADULT_TOKENS: &[&str] = &[
    "porn",
    "porno",
    "pornography",
    "xxx",
    "hentai",
    "nsfw",
    "brazzers",
    "onlyfans",
    "fansly",
    "xnxx",
    "xvideos",
    "pornhub",
    "jav",
    "r18",
    "ahegao",
    "futanari",
    "rule34",
    "r34",
    "e621",
    "dildo",
    "vibrator",
    "buttplug",
    "fleshlight",
    "blowjob",
    "handjob",
    "footjob",
    "titjob",
    "rimjob",
    "creampie",
    "bukkake",
    "gangbang",
    "deepthroat",
    "cunnilingus",
    "fellatio",
    "bdsm",
    "camgirl",
    "camboy",
    "chaturbate",
    "erotica",
    "masturbation",
    "masturbate",
    "masturbating",
    "ejaculation",
    "ejaculate",
    "ejaculating",
];

/// Words that appear in adult content but also in mainstream titles
/// ("The Naked Gun", "Hardcore Henry", "Striptease", "Ecchi" anime). A single
/// one is never enough to classify content as Adult; two or more together are.
const ADULT_WEAK_TOKENS: &[&str] = &[
    "ecchi",
    "doujinshi",
    "lewd",
    "erotic",
    "smut",
    "softcore",
    "hardcore",
    "bondage",
    "shibari",
    "stripper",
    "striptease",
    "naked",
    "nude",
    "nudes",
    "nudity",
    "topless",
    "bottomless",
    "upskirt",
    "downblouse",
    "nipslip",
    "orgasm",
    "penis",
    "vagina",
    "pussy",
];

const ANIME_TOKENS: &[&str] = &[
    "anime",
    "ova",
    "ona",
    "fansub",
    "horriblesubs",
    "subsplease",
];

const CONCERT_TOKENS: &[&str] = &[
    "concert",
    "unplugged",
    "symphony",
    "orchestra",
    "philharmonic",
];
const CONCERT_PHRASES: &[&str] = &[
    "live at",
    "live in",
    "live from",
    "live concert",
    "full concert",
    "live performance",
    "in concert",
    "world tour",
];

const MUSIC_VIDEO_PHRASES: &[&str] = &[
    "music video",
    "official video",
    "official music video",
    "lyric video",
    "lyrics video",
    "vevo",
];

const SPORTS_TOKENS: &[&str] = &[
    "nba",
    "nfl",
    "nhl",
    "mlb",
    "ufc",
    "wwe",
    "fifa",
    "uefa",
    "olympics",
    "olympiad",
    "wimbledon",
    "espn",
    "motogp",
    "wrestlemania",
    "boxing",
];
const SPORTS_PHRASES: &[&str] = &[
    "premier league",
    "la liga",
    "serie a",
    "champions league",
    "world cup",
    "super bowl",
    "world series",
    "grand prix",
    "formula 1",
    "full match",
    "match highlights",
    "live match",
    "matchday",
    "sports",
];

const DOCUMENTARY_TOKENS: &[&str] = &["documentary", "documentaries", "docuseries", "docu"];
const DOCUMENTARY_PHRASES: &[&str] = &[
    "national geographic",
    "bbc horizon",
    "the making of",
    "true crime",
];

const EDUCATIONAL_TOKENS: &[&str] = &[
    "tutorial",
    "tutorials",
    "course",
    "courses",
    "lecture",
    "lectures",
    "lesson",
    "lessons",
    "udemy",
    "coursera",
    "masterclass",
    "bootcamp",
    "workshop",
    "training",
    "webinar",
    "education",
    "educational",
    "programming",
];
const EDUCATIONAL_PHRASES: &[&str] = &["crash course", "how to", "step by step", "e-learning"];

/// Conservative adult check for a bare title/name (before a torrent's actual
/// file list is known). Uses the same unambiguous token/phrase set as the
/// full classifier.
pub fn text_looks_adult(text: &str) -> bool {
    let tokens = cleaned_tokens(text);
    let lower = text.to_lowercase();
    detect_adult(&tokens, &lower) >= CONFIDENCE_MEDIUM
}

fn detect_adult(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, ADULT_TOKENS)
        || has_phrase(
            lower,
            &[
                "r-18",
                "18+",
                "x-rated",
                "explicit nudity",
                "explicit-nudity",
            ],
        )
    {
        score += 0.9;
    }
    // Explicit stems so "masturbation"/"ejaculating" match in all forms.
    if tokens
        .iter()
        .any(|t| t.starts_with("masturbat") || t.starts_with("ejaculat"))
    {
        score += 0.85;
    }
    if has_phrase(
        lower,
        &[
            "adult video",
            "adult movie",
            "xxx movie",
            "adult content",
            "adult-only",
            "adult only",
        ],
    ) {
        score += 0.2;
    }
    // Ambiguous words only count in combination; one alone stays below the
    // medium-confidence threshold so mainstream titles are not misclassified.
    let weak = ADULT_WEAK_TOKENS
        .iter()
        .filter(|word| tokens.iter().any(|token| token == *word))
        .count();
    if weak > 0 {
        score += 0.25 * weak.min(2) as f32;
    }
    score.min(1.0)
}

fn detect_documentary(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, DOCUMENTARY_TOKENS) {
        score += 0.85;
    }
    if has_phrase(lower, DOCUMENTARY_PHRASES) {
        score += 0.4;
    }
    score.min(1.0)
}

fn detect_sports(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, SPORTS_TOKENS) {
        score += 0.8;
    }
    if has_phrase(lower, SPORTS_PHRASES) {
        score += 0.55;
    }
    score.min(1.0)
}

fn detect_educational(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, EDUCATIONAL_TOKENS) {
        score += 0.8;
    }
    if has_phrase(lower, EDUCATIONAL_PHRASES) {
        score += 0.4;
    }
    score.min(1.0)
}

fn detect_concert(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, CONCERT_TOKENS) {
        score += 0.85;
    }
    if has_phrase(lower, CONCERT_PHRASES) {
        score += 0.6;
    }
    score.min(1.0)
}

fn detect_music_video(tokens: &[String], lower: &str) -> f32 {
    let mut score: f32 = 0.0;
    if has_phrase(lower, MUSIC_VIDEO_PHRASES) {
        score += 0.8;
    }
    if has_token(tokens, &["mv"]) && tokens.len() <= 6 {
        score += 0.3;
    }
    score.min(1.0)
}

fn detect_anime(text: &str, tokens: &[String], lower: &str, anime_episode_shape: bool) -> f32 {
    let mut score: f32 = 0.0;
    if has_token(tokens, &["anime"]) || lower.contains("anime") {
        score += 0.85;
    }
    if has_token(tokens, ANIME_TOKENS) {
        score += 0.5;
    }
    if anime_episode_shape {
        score += 0.55;
    }
    if has_phrase(text, &["sub indo", "batch"]) && anime_episode_shape {
        score += 0.1;
    }
    score.min(1.0)
}

/// True for `[Group] Title - 01 [1080p]` style release names.
fn anime_episode_shape(stem: &str) -> bool {
    anime_group_re().is_match(stem) && anime_number_re().is_match(stem)
}

/// True when the last extension of a name is a media-related extension, so
/// names like `Show.Season.01` keep their dotted year/season part.
fn file_name_has_media_extension(name: &str) -> bool {
    use crate::media::kinds::{
        DEFAULT_ARTWORK_EXTENSIONS, DEFAULT_SUBTITLE_EXTENSIONS, DEFAULT_VIDEO_EXTENSIONS,
    };
    let Some(ext) = extension_of(name) else {
        return false;
    };
    DEFAULT_VIDEO_EXTENSIONS.contains(&ext.as_str())
        || DEFAULT_SUBTITLE_EXTENSIONS.contains(&ext.as_str())
        || DEFAULT_ARTWORK_EXTENSIONS.contains(&ext.as_str())
}

/// Clean a release name into a readable title derived only from the actual
/// file/torrent name: brackets removed, release tags and episode markers cut,
/// separators turned into spaces.
pub fn clean_title(name: &str) -> Option<String> {
    let stem = if file_name_has_media_extension(name) {
        file_stem_of(name)
    } else {
        file_name_of(name)
    };
    let mut text = bracket_group_re().replace_all(stem, " ").into_owned();
    text = text.replace(['.', '_'], " ");
    // Cut at the release year or resolution/episode marker.
    let cut_patterns = [
        r"(?i)(?:^|\s)(?:s\d{1,2}[\s._-]?e\d{1,3})(?:\s|$)",
        r"(?i)(?:^|\s)(?:season[\s._-]*\d{1,2})(?:\s|$)",
        r"(?i)(?:^|\s)(?:\d{1,2}x\d{1,3})(?:\s|$)",
        r"(?:^|\s)-\s*\d{1,3}(?:v\d)?(?:\s|$)",
        r"(?i)(?:^|\s)(?:2160p|1440p|1080p|720p|576p|480p|360p|4k)(?:\s|$)",
        r"(?i)(?:^|\s)(?:bluray|blu-ray|brrip|bdrip|webrip|web-dl|webdl|hdtv|dvdrip|remux|x264|x265|h264|h265|hevc|aac|dts)(?:\s|$)",
        r"(?:^|\s)(?:19|20)\d{2}(?:\s|$)",
    ];
    let mut cut = text.len();
    for pattern in cut_patterns {
        if let Some(found) = re(pattern).find(&text) {
            cut = cut.min(found.start());
        }
    }
    text.truncate(cut);
    text = separators_re().replace_all(&text, " ").into_owned();
    let cleaned = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| matches!(c, '-' | '(' | '[' | ' ' | ':'))
        .to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Classify a torrent from its name and video files.
pub fn classify_torrent(
    torrent_name: &str,
    files: &[MediaFile],
    rules: &crate::media::kinds::MediaRules,
) -> (VideoClassification, Vec<VideoCandidate>) {
    let video_files: Vec<&MediaFile> = files
        .iter()
        .filter(|f| rules.is_video_path(&f.path))
        .collect();
    let mut candidates: Vec<VideoCandidate> = Vec::new();
    let mut episode_tags: Vec<Option<EpisodeTag>> = Vec::new();
    for file in &video_files {
        let dir = parent_dir_of(&file.path);
        let folder_season = season_from_folder(&dir);
        let stem = file_stem_of(&file.path);
        let mut tag = parse_episode(stem).or_else(|| parse_episode(&dir));
        if let Some(tag) = &mut tag
            && tag.season.is_none()
        {
            tag.season = folder_season;
        }
        let resolution = parse_resolution(&file.path).or_else(|| parse_resolution(torrent_name));
        candidates.push(VideoCandidate {
            file_index: file.index,
            relative_path: file.path.clone(),
            size: file.size,
            resolution,
            season: tag.as_ref().and_then(|t| t.season),
            episode: tag.as_ref().map(|t| t.episode),
            sample: crate::media::kinds::looks_like_sample(&file.path),
        });
        episode_tags.push(tag);
    }

    let main_candidates: Vec<usize> = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.sample)
        .map(|(i, _)| i)
        .collect();
    let main_count = main_candidates.len();
    let tagged_count = episode_tags.iter().flatten().count();

    let names_text = {
        let mut parts = vec![torrent_name.to_string()];
        for file in &video_files {
            parts.push(file.path.clone());
        }
        parts.join(" ")
    };
    let lower = names_text.to_ascii_lowercase();
    let tokens = cleaned_tokens(&names_text);

    let folder_anime = video_files.iter().any(|f| {
        parent_dir_of(&f.path)
            .to_ascii_lowercase()
            .contains("anime")
    });
    let anime_shapes = video_files
        .iter()
        .filter(|f| anime_episode_shape(file_stem_of(&f.path)))
        .count();
    let anime_score = detect_anime(
        torrent_name,
        &tokens,
        &lower,
        anime_shapes > 0 && anime_shapes * 2 >= main_count.max(1),
    ) + if folder_anime { 0.3 } else { 0.0 };

    let adult_score = detect_adult(&tokens, &lower);
    let documentary_score = detect_documentary(&tokens, &lower);
    let sports_score = detect_sports(&tokens, &lower);
    let educational_score = detect_educational(&tokens, &lower);
    let concert_score = detect_concert(&tokens, &lower);
    let music_video_score = detect_music_video(&tokens, &lower);

    let year =
        parse_year(torrent_name).or_else(|| video_files.iter().find_map(|f| parse_year(&f.path)));
    let resolution = candidates
        .iter()
        .find(|c| !c.sample && c.resolution.is_some())
        .and_then(|c| c.resolution.clone())
        .or_else(|| parse_resolution(torrent_name));

    // Structure
    let has_episodes = tagged_count > 0 && tagged_count * 2 >= main_count.max(1);
    let series_collection = tagged_count >= 2 || main_count > 1 && has_episodes;
    let tv_score = if series_collection {
        0.85
    } else if tagged_count == 1 {
        0.8
    } else {
        0.0
    };
    let movie_score = if main_count >= 1 && !has_episodes && main_count <= 2 {
        let mut score: f32 = 0.35;
        if year.is_some() {
            score += 0.15;
        }
        if resolution.is_some() {
            score += 0.1;
        }
        if has_release_tokens(&tokens) {
            score += 0.1;
        }
        if main_count == 1 {
            score += 0.05;
        }
        score
    } else {
        0.0
    };

    let mut tags: Vec<String> = Vec::new();
    let mut genres: Vec<String> = Vec::new();
    let mut best: (VideoCategory, f32) = (VideoCategory::Unknown, 0.0);
    let consider = |category: VideoCategory, score: f32, best: &mut (VideoCategory, f32)| {
        if score > best.1 {
            *best = (category, score);
        }
    };

    if adult_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Adult, adult_score, &mut best);
    }
    // A sports documentary is a documentary with sports as its genre, not a
    // recording of a live event.
    let sports_documentary = documentary_score >= CONFIDENCE_MEDIUM && sports_score > 0.0;
    if sports_documentary {
        consider(
            VideoCategory::Documentary,
            (documentary_score + 0.05).min(1.0),
            &mut best,
        );
        genres.push("Sports".to_string());
        tags.push("sports-documentary".to_string());
        tags.push("sports".to_string());
    } else if sports_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Sports, sports_score, &mut best);
    }
    if documentary_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Documentary, documentary_score, &mut best);
    }
    if educational_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Educational, educational_score, &mut best);
    }
    if concert_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Concert, concert_score, &mut best);
    }
    if music_video_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::MusicVideo, music_video_score, &mut best);
    }
    if anime_score >= 0.5 {
        consider(VideoCategory::Anime, anime_score.min(1.0), &mut best);
    }
    if tv_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::TvShow, tv_score, &mut best);
    }
    if movie_score >= CONFIDENCE_MEDIUM {
        consider(VideoCategory::Movie, movie_score.min(0.9), &mut best);
    }
    // Multi-video collections without episode markers stay Other when there is
    // some structure signal, otherwise Unknown.
    if best.1 == 0.0 && main_count > 1 {
        let collection_evidence = has_token(&tokens, &["collection", "anthology", "compilation"]);
        consider(
            VideoCategory::Other,
            if collection_evidence { 0.55 } else { 0.0 },
            &mut best,
        );
    }

    let uncertain = best.1 < CONFIDENCE_MEDIUM;
    let primary_category = if uncertain {
        VideoCategory::Unknown
    } else {
        best.0
    };
    let mut confidence = best.1;
    if primary_category != VideoCategory::Unknown && (year.is_some() || resolution.is_some()) {
        confidence = (confidence + 0.05).min(1.0);
    }
    confidence = (confidence * 100.0).round() / 100.0;

    // Format
    let format = match primary_category {
        VideoCategory::Anime => {
            if series_collection {
                VideoFormat::SeriesCollection
            } else if tagged_count >= 1 {
                VideoFormat::TvEpisode
            } else {
                VideoFormat::FeatureFilm
            }
        }
        VideoCategory::TvShow => {
            if series_collection {
                VideoFormat::SeriesCollection
            } else {
                VideoFormat::TvEpisode
            }
        }
        VideoCategory::Concert => VideoFormat::MusicPerformance,
        VideoCategory::MusicVideo => VideoFormat::MusicPerformance,
        VideoCategory::Sports => VideoFormat::LiveEvent,
        VideoCategory::Educational => VideoFormat::Tutorial,
        VideoCategory::Movie => {
            if main_count > 1 {
                VideoFormat::Compilation
            } else {
                VideoFormat::FeatureFilm
            }
        }
        VideoCategory::Documentary => {
            if series_collection {
                VideoFormat::SeriesCollection
            } else {
                VideoFormat::FeatureFilm
            }
        }
        VideoCategory::Adult => {
            if series_collection {
                VideoFormat::SeriesCollection
            } else {
                VideoFormat::FeatureFilm
            }
        }
        VideoCategory::Other => VideoFormat::Compilation,
        VideoCategory::Unknown => {
            if series_collection {
                VideoFormat::SeriesCollection
            } else if tagged_count >= 1 {
                VideoFormat::TvEpisode
            } else if main_count > 1 {
                VideoFormat::Compilation
            } else {
                VideoFormat::Unknown
            }
        }
    };

    // Descriptive tags from the signals that fired (evidence, not guesses).
    if adult_score > 0.0 {
        tags.push("adult".to_string());
    }
    if anime_score > 0.0 {
        tags.push("anime".to_string());
    }
    if concert_score > 0.0 {
        tags.push("concert".to_string());
    }
    if music_video_score > 0.0 {
        tags.push("music-video".to_string());
    }
    if sports_score > 0.0 {
        tags.push("sports".to_string());
    }
    if documentary_score > 0.0 {
        tags.push("documentary".to_string());
    }
    if educational_score > 0.0 {
        tags.push("educational".to_string());
    }
    if has_episodes {
        tags.push("episode".to_string());
    }
    if series_collection {
        tags.push("series".to_string());
    }
    if candidates.iter().any(|c| c.sample) {
        tags.push("has-sample".to_string());
    }
    if let Some(res) = &resolution {
        tags.push(format!("resolution:{res}"));
    }
    if let Some(y) = year {
        tags.push(format!("year:{y}"));
    }
    tags.sort();
    tags.dedup();

    let main_video_path = main_candidates
        .first()
        .and_then(|i| candidates.get(*i))
        .map(|c| c.relative_path.clone());
    let title = main_video_path
        .as_deref()
        .and_then(clean_title)
        .or_else(|| clean_title(torrent_name));
    let series_title = match format {
        VideoFormat::TvEpisode | VideoFormat::SeriesCollection => {
            clean_title(torrent_name).or_else(|| title.clone())
        }
        _ => None,
    };
    let first_tag = main_candidates
        .iter()
        .find_map(|i| episode_tags.get(*i).cloned().flatten());
    let season = first_tag.as_ref().and_then(|t| t.season);
    let episode = first_tag.as_ref().map(|t| t.episode);
    let source = if video_files.is_empty() {
        ClassificationSource::Unknown
    } else if has_episodes || anime_shapes > 0 || parse_episode(torrent_name).is_some() {
        ClassificationSource::Filename
    } else {
        ClassificationSource::TorrentMetadata
    };

    // Genre hints that are unambiguously present in the name.
    if has_phrase(&lower, &["sci-fi", "scifi", "science fiction"]) {
        genres.push("Sci-Fi".to_string());
    }
    if has_phrase(&lower, &["horror"]) {
        genres.push("Horror".to_string());
    }
    if has_phrase(&lower, &["comedy"]) {
        genres.push("Comedy".to_string());
    }
    if has_phrase(&lower, &["action"]) {
        genres.push("Action".to_string());
    }
    genres.sort();
    genres.dedup();

    (
        VideoClassification {
            primary_category,
            format,
            tags,
            genres,
            confidence,
            source,
            title,
            series_title,
            year,
            resolution,
            season,
            episode,
        },
        candidates,
    )
}

/// Pick the most likely main video among confirmed video candidates.
///
/// Never returns a sample when a non-sample video exists; prefers the largest
/// non-sample video, which is the main feature in mixed-content torrents.
pub fn pick_main_video(candidates: &[VideoCandidate]) -> Option<&VideoCandidate> {
    let non_sample: Vec<&VideoCandidate> = candidates.iter().filter(|c| !c.sample).collect();
    let pool = if non_sample.is_empty() {
        candidates.iter().collect::<Vec<_>>()
    } else {
        non_sample
    };
    let mut best: Option<&VideoCandidate> = None;
    for candidate in pool {
        if best.is_none_or(|current| candidate.size > current.size) {
            best = Some(candidate);
        }
    }
    best
}

/// Check whether a file extension is one the classifier knows as a video.
pub fn is_known_video_path(path: &str) -> bool {
    extension_of(path)
        .is_some_and(|ext| crate::media::kinds::DEFAULT_VIDEO_EXTENSIONS.contains(&ext.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::MediaFile;
    use crate::media::kinds::MediaRules;

    fn files(paths: &[&str]) -> Vec<MediaFile> {
        paths
            .iter()
            .enumerate()
            .map(|(i, p)| MediaFile {
                index: i,
                path: p.to_string(),
                size: 1_000_000,
            })
            .collect()
    }

    fn classify(name: &str, paths: &[&str]) -> (VideoClassification, Vec<VideoCandidate>) {
        classify_torrent(name, &files(paths), &MediaRules::default())
    }

    #[test]
    fn parses_episode_patterns() {
        assert_eq!(
            parse_episode("Show.S02E12.1080p.mkv"),
            Some(EpisodeTag {
                season: Some(2),
                episode: 12
            })
        );
        assert_eq!(
            parse_episode("Show 1x01 Pilot.mkv"),
            Some(EpisodeTag {
                season: Some(1),
                episode: 1
            })
        );
        assert_eq!(
            parse_episode("Show Season 1 Episode 4.mkv"),
            Some(EpisodeTag {
                season: Some(1),
                episode: 4
            })
        );
        assert_eq!(
            parse_episode("[SubsPlease] Anime Title - 07 (1080p).mkv"),
            Some(EpisodeTag {
                season: None,
                episode: 7
            })
        );
        assert_eq!(parse_episode("Movie Title (2019).mkv"), None);
        assert_eq!(parse_episode("clip 1920x1080.mkv"), None);
        assert_eq!(season_from_folder("Show/Season 02"), Some(2));
        assert_eq!(season_from_folder("Show/Extras"), None);
    }

    #[test]
    fn classifies_a_standalone_movie() {
        let (c, _) = classify(
            "The.Movie.Title.2019.1080p.BluRay.x264",
            &["The.Movie.Title.2019.1080p.BluRay.x264.mkv"],
        );
        assert_eq!(c.primary_category, VideoCategory::Movie);
        assert_eq!(c.format, VideoFormat::FeatureFilm);
        assert_eq!(c.year, Some(2019));
        assert_eq!(c.resolution.as_deref(), Some("1080p"));
        assert!(c.confidence >= CONFIDENCE_HIGH);
        assert_eq!(c.title.as_deref(), Some("The Movie Title"));
    }

    #[test]
    fn classifies_tv_episode_and_season_collection() {
        let (single, _) = classify(
            "My.Show.S01E01.720p.WEB-DL",
            &["My.Show.S01E01.720p.WEB-DL.mkv"],
        );
        assert_eq!(single.primary_category, VideoCategory::TvShow);
        assert_eq!(single.format, VideoFormat::TvEpisode);
        assert_eq!(single.season, Some(1));
        assert_eq!(single.episode, Some(1));
        assert_eq!(single.series_title.as_deref(), Some("My Show"));

        let (collection, candidates) = classify(
            "My.Show.Season.01.1080p",
            &[
                "Season 01/My.Show.S01E01.mkv",
                "Season 01/My.Show.S01E02.mkv",
                "Season 01/My.Show.S01E03.mkv",
            ],
        );
        assert_eq!(collection.primary_category, VideoCategory::TvShow);
        assert_eq!(collection.format, VideoFormat::SeriesCollection);
        assert_eq!(candidates.len(), 3);
        assert!(candidates.iter().all(|c| c.season == Some(1)));
        assert_eq!(candidates[2].episode, Some(3));
    }

    #[test]
    fn classifies_anime_movie_and_episode() {
        let (movie, _) = classify(
            "Anime Movie Title (2020) 1080p",
            &["Anime.Movie.Title.2020.1080p.mkv"],
        );
        assert_eq!(movie.primary_category, VideoCategory::Anime);
        assert_eq!(movie.format, VideoFormat::FeatureFilm);
        assert!(movie.has_tag("anime"));

        let (episode, _) = classify(
            "[SubsPlease] Some Anime - 05 (1080p)",
            &["[SubsPlease] Some Anime - 05 (1080p).mkv"],
        );
        assert_eq!(episode.primary_category, VideoCategory::Anime);
        assert_eq!(episode.format, VideoFormat::TvEpisode);
        assert_eq!(episode.episode, Some(5));
    }

    #[test]
    fn classifies_music_video_and_concert() {
        let (mv, _) = classify(
            "Artist - Song (Official Music Video) 1080p",
            &["Artist - Song Official Music Video.mp4"],
        );
        assert_eq!(mv.primary_category, VideoCategory::MusicVideo);
        assert_eq!(mv.format, VideoFormat::MusicPerformance);

        let (concert, _) = classify(
            "Band Name Live at Wembley Concert 2019 1080p",
            &["Band.Live.At.Wembley.2019.mkv"],
        );
        assert_eq!(concert.primary_category, VideoCategory::Concert);
        assert_eq!(concert.format, VideoFormat::MusicPerformance);
    }

    #[test]
    fn classifies_sports_and_sports_documentaries_differently() {
        let (live, _) = classify(
            "NBA Finals Game 7 Full Match 2023 720p",
            &["NBA.Finals.Game7.2023.mkv"],
        );
        assert_eq!(live.primary_category, VideoCategory::Sports);
        assert_eq!(live.format, VideoFormat::LiveEvent);

        let (doc, _) = classify(
            "The Last Dance Documentary NBA 2020 1080p",
            &["The.Last.Dance.Documentary.2020.mkv"],
        );
        assert_eq!(doc.primary_category, VideoCategory::Documentary);
        assert!(doc.has_tag("sports-documentary"));
        assert!(doc.genres.iter().any(|g| g == "Sports"));
    }

    #[test]
    fn classifies_documentary_and_educational() {
        let (doc, _) = classify(
            "Planet Earth Documentary 1080p",
            &["Planet.Earth.Documentary.mkv"],
        );
        assert_eq!(doc.primary_category, VideoCategory::Documentary);

        let (edu, _) = classify(
            "Rust Programming Tutorial Course Lesson 1",
            &["Rust.Programming.Tutorial.Lesson.01.mp4"],
        );
        assert_eq!(edu.primary_category, VideoCategory::Educational);
        assert_eq!(edu.format, VideoFormat::Tutorial);
    }

    #[test]
    fn adult_classification_is_conservative() {
        let (adult, _) = classify("Studio XXX Compilation 1080p", &["Studio.XXX.mkv"]);
        assert_eq!(adult.primary_category, VideoCategory::Adult);
        assert!(adult.is_adult());

        // An ambiguous word alone must not mark content as adult.
        let (ambiguous, _) = classify("Sex Education 2019 1080p", &["Sex.Education.2019.mkv"]);
        assert_ne!(ambiguous.primary_category, VideoCategory::Adult);
        let (title_only, _) = classify("The Adult Life of Birds", &["birds.mkv"]);
        assert_ne!(title_only.primary_category, VideoCategory::Adult);

        // Mainstream titles with a single ambiguous word stay non-adult.
        for (title, file) in [
            ("The Naked Gun 1988 1080p", "The.Naked.Gun.1988.1080p.mkv"),
            ("Hardcore Henry 2015 1080p", "Hardcore.Henry.2015.1080p.mkv"),
            ("Striptease 1996 1080p", "Striptease.1996.1080p.mkv"),
            ("Ecchi Anime Show S01E01", "Ecchi.Anime.Show.S01E01.mkv"),
        ] {
            let (mainstream, _) = classify(title, &[file]);
            assert_ne!(
                mainstream.primary_category,
                VideoCategory::Adult,
                "{title} must not be classified Adult"
            );
        }

        // Explicit terms and phrases still classify as Adult.
        for (title, file) in [
            ("BDSM Compilation 1080p", "BDSM.Compilation.1080p.mkv"),
            ("Rule34 Compilation 1080p", "Rule34.Compilation.1080p.mkv"),
            ("X-Rated Collection 1080p", "X-Rated.Collection.1080p.mkv"),
            ("Masturbation Guide 1080p", "Masturbation.Guide.1080p.mkv"),
        ] {
            let (explicit, _) = classify(title, &[file]);
            assert_eq!(explicit.primary_category, VideoCategory::Adult, "{title}");
        }

        // Two ambiguous tokens together are strong enough to hide.
        let (combined, _) = classify("Naked Nudes Compilation 1080p", &["Naked.Nudes.mkv"]);
        assert_eq!(combined.primary_category, VideoCategory::Adult);
    }

    #[test]
    fn ambiguous_title_and_unknown_video_type_stay_unknown() {
        let (ambiguous, _) = classify("Some Random Release", &["Some.Random.Release.mkv"]);
        assert_eq!(ambiguous.primary_category, VideoCategory::Unknown);
        assert!(ambiguous.confidence < CONFIDENCE_MEDIUM);
        assert!(ambiguous.is_uncertain());

        let (clip, _) = classify("clip", &["clip.mp4"]);
        assert_eq!(clip.primary_category, VideoCategory::Unknown);
        assert_eq!(clip.format, VideoFormat::Unknown);
    }

    #[test]
    fn sample_files_are_not_the_main_video() {
        let (_, candidates) = classify(
            "Movie.2020.1080p",
            &["movie.2020.1080p.mkv", "Sample/sample.mkv"],
        );
        let main = pick_main_video(&candidates).unwrap();
        assert_eq!(main.relative_path, "movie.2020.1080p.mkv");
        assert!(candidates.iter().any(|c| c.sample));
    }

    #[test]
    fn cleaning_titles_keeps_words_and_drops_release_tags() {
        assert_eq!(
            clean_title("My_Great_Film.2018.1080p.BluRay.x264-GROUP.mkv").as_deref(),
            Some("My Great Film")
        );
        assert_eq!(
            clean_title("[Group] Anime Name - 03 [1080p].mkv").as_deref(),
            Some("Anime Name")
        );
    }
}
