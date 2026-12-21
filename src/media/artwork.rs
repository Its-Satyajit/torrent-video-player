//! Artwork detection, validation and processing.
//!
//! Image files in a torrent are only *candidates* until their content has
//! been validated: the file list gives names, folders and sizes; the bytes
//! are decoded with strict limits before anything is used as a poster.

use crate::media::MediaFile;
use crate::media::classify::{VideoClassification, VideoFormat, parse_episode, season_from_folder};
use crate::media::kinds::{MediaRules, file_stem_of, parent_dir_of};
use image::ImageReader;
use image::imageops::FilterType;
use regex::Regex;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtworkType {
    MoviePoster,
    SeriesPoster,
    SeasonPoster,
    EpisodeThumbnail,
    Backdrop,
    Banner,
    Thumbnail,
    Unknown,
}

impl ArtworkType {
    pub fn as_str(self) -> &'static str {
        match self {
            ArtworkType::MoviePoster => "movie_poster",
            ArtworkType::SeriesPoster => "series_poster",
            ArtworkType::SeasonPoster => "season_poster",
            ArtworkType::EpisodeThumbnail => "episode_thumbnail",
            ArtworkType::Backdrop => "backdrop",
            ArtworkType::Banner => "banner",
            ArtworkType::Thumbnail => "thumbnail",
            ArtworkType::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "movie_poster" => ArtworkType::MoviePoster,
            "series_poster" => ArtworkType::SeriesPoster,
            "season_poster" => ArtworkType::SeasonPoster,
            "episode_thumbnail" => ArtworkType::EpisodeThumbnail,
            "backdrop" => ArtworkType::Backdrop,
            "banner" => ArtworkType::Banner,
            "thumbnail" => ArtworkType::Thumbnail,
            "unknown" => ArtworkType::Unknown,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            ArtworkType::MoviePoster => "Movie poster",
            ArtworkType::SeriesPoster => "Series poster",
            ArtworkType::SeasonPoster => "Season poster",
            ArtworkType::EpisodeThumbnail => "Episode thumbnail",
            ArtworkType::Backdrop => "Backdrop",
            ArtworkType::Banner => "Banner",
            ArtworkType::Thumbnail => "Thumbnail",
            ArtworkType::Unknown => "Unidentified image",
        }
    }

    pub fn is_poster(self) -> bool {
        matches!(
            self,
            ArtworkType::MoviePoster | ArtworkType::SeriesPoster | ArtworkType::SeasonPoster
        )
    }
}

/// An image file identified from the torrent file list as possible artwork.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtworkCandidate {
    pub torrent_file_index: usize,
    pub relative_path: String,
    pub size: u64,
    pub role: ArtworkType,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub confidence: f32,
}

fn artwork_re(pattern: &'static str) -> &'static Regex {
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

fn season_marker_re() -> &'static Regex {
    artwork_re(r"(?i)(?:^|[^a-z0-9])(?:season|s)[\s._-]*(\d{1,2})(?:[^0-9]|$)")
}
fn episode_marker_re() -> &'static Regex {
    artwork_re(r"(?i)(?:^|[^a-z0-9])(?:episode|ep|e)[\s._-]*(\d{1,3})(?:[^0-9]|$)")
}

/// Classify one image file into an artwork role using its name and folder.
fn classify_image_name(
    path: &str,
    is_series: bool,
) -> (ArtworkType, Option<u32>, Option<u32>, f32) {
    let stem = file_stem_of(path).to_ascii_lowercase();
    let dir = parent_dir_of(path);
    let tokens: Vec<&str> = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let has = |needle: &str| tokens.contains(&needle);
    let folder_season = season_from_folder(&dir);
    let stem_season = season_marker_re()
        .captures(&stem)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok());
    let stem_episode = episode_marker_re()
        .captures(&stem)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok());
    let episode_from_name = parse_episode(file_stem_of(path)).map(|t| t.episode);
    let episode = episode_from_name.or(stem_episode);

    // Screenshots / previews / samples are not posters or artwork roles.
    if stem.contains("screenshot")
        || stem.contains("screen")
        || has("preview")
        || has("sample")
        || has("contact")
    {
        return (ArtworkType::Unknown, None, None, 0.0);
    }
    if stem.contains("thumbnail") || has("thumb") || has("still") {
        if let Some(ep) = episode {
            return (
                ArtworkType::EpisodeThumbnail,
                stem_season.or(folder_season),
                Some(ep),
                0.65,
            );
        }
        return (ArtworkType::Thumbnail, None, None, 0.5);
    }
    if stem.contains("backdrop")
        || stem.contains("fanart")
        || stem.contains("landscape")
        || stem.contains("background")
    {
        return (ArtworkType::Backdrop, None, None, 0.8);
    }
    if has("banner") {
        return (ArtworkType::Banner, None, None, 0.8);
    }
    if stem_season.is_some() && (stem.contains("season") || stem.starts_with('s')) {
        return (ArtworkType::SeasonPoster, stem_season, None, 0.85);
    }
    if stem.contains("poster") || stem.contains("cover") || stem.contains("folder") {
        if let Some(season) = folder_season {
            return (ArtworkType::SeasonPoster, Some(season), None, 0.8);
        }
        let confidence = if stem.contains("poster") { 0.9 } else { 0.75 };
        let role = if is_series {
            ArtworkType::SeriesPoster
        } else {
            ArtworkType::MoviePoster
        };
        return (role, None, None, confidence);
    }
    if has("movie") || has("film") {
        return (ArtworkType::MoviePoster, None, None, 0.75);
    }
    if has("series") || has("show") {
        return (ArtworkType::SeriesPoster, None, None, 0.75);
    }
    if let Some(ep) = episode {
        return (
            ArtworkType::EpisodeThumbnail,
            stem_season.or(folder_season),
            Some(ep),
            0.7,
        );
    }
    if stem.contains("poster") {
        return (ArtworkType::MoviePoster, None, None, 0.9);
    }
    (ArtworkType::Unknown, None, None, 0.0)
}

/// Any image in a torrent can be used as a poster, but obvious screenshots,
/// previews and contact sheets are ranked below real cover images.
fn fallback_poster_confidence(path: &str, size: u64) -> f32 {
    let stem = file_stem_of(path).to_ascii_lowercase();
    let tokens: Vec<&str> = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let has = |needle: &str| tokens.contains(&needle);
    if stem.contains("screenshot")
        || stem.contains("screen")
        || has("preview")
        || has("sample")
        || has("contact")
    {
        return 0.05;
    }
    let depth = path.matches(['/', '\\']).count() as f32;
    let size_bonus = (size as f32 / (8.0 * 1024.0 * 1024.0)).min(0.07);
    (0.35 - depth * 0.04 + size_bonus).clamp(0.10, 0.42)
}

/// Detect artwork candidates in the actual torrent file list. Does not
/// download anything: the result is a plan. Every image is at least a
/// low-confidence poster fallback; named poster/cover files still win.
pub fn detect_artwork(
    files: &[MediaFile],
    rules: &MediaRules,
    classification: &VideoClassification,
) -> Vec<ArtworkCandidate> {
    let is_series = matches!(
        classification.format,
        VideoFormat::TvEpisode | VideoFormat::SeriesCollection
    ) || matches!(
        classification.primary_category,
        crate::media::classify::VideoCategory::TvShow
    );
    let mut out: Vec<ArtworkCandidate> = Vec::new();
    let preferred_poster = if is_series {
        ArtworkType::SeriesPoster
    } else {
        ArtworkType::MoviePoster
    };
    for file in files {
        if rules.classify_path(&file.path) != crate::media::kinds::AssetKind::Artwork {
            continue;
        }
        let (role, season, episode, confidence) = classify_image_name(&file.path, is_series);
        let (role, confidence) = if role == ArtworkType::Unknown {
            (
                preferred_poster,
                fallback_poster_confidence(&file.path, file.size),
            )
        } else {
            (role, confidence)
        };
        out.push(ArtworkCandidate {
            torrent_file_index: file.index,
            relative_path: file.path.clone(),
            size: file.size,
            role,
            season,
            episode,
            confidence,
        });
    }
    out.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.torrent_file_index.cmp(&b.torrent_file_index))
    });
    out
}

/// The best automatically selected artwork for a role.
pub fn best_for_role(
    candidates: &[ArtworkCandidate],
    role: ArtworkType,
) -> Option<&ArtworkCandidate> {
    candidates
        .iter()
        .filter(|c| c.role == role && c.role != ArtworkType::Unknown)
        .max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.torrent_file_index.cmp(&a.torrent_file_index))
        })
}

/// Best poster candidate for a classified item. Named poster/cover images
/// rank by confidence; generic images are valid low-confidence fallbacks, with
/// the preferred role breaking ties and the first file index as final tie-break.
pub fn best_poster<'a>(
    candidates: &'a [ArtworkCandidate],
    classification: &VideoClassification,
) -> Option<&'a ArtworkCandidate> {
    let is_series = matches!(
        classification.format,
        VideoFormat::TvEpisode | VideoFormat::SeriesCollection
    ) || matches!(
        classification.primary_category,
        crate::media::classify::VideoCategory::TvShow
    );
    let preferred = if is_series {
        ArtworkType::SeriesPoster
    } else {
        ArtworkType::MoviePoster
    };
    let mut posters: Vec<&ArtworkCandidate> = candidates
        .iter()
        .filter(|c| c.role.is_poster() || c.role == ArtworkType::Unknown)
        .collect();
    let tier = |candidate: &ArtworkCandidate| {
        if candidate.confidence < 0.5 {
            3
        } else if candidate.role == preferred {
            0
        } else if candidate.role.is_poster() && candidate.role != ArtworkType::SeasonPoster {
            1
        } else {
            2
        }
    };
    posters.sort_by(|a, b| {
        let (tier_a, tier_b) = (tier(a), tier(b));
        tier_a
            .cmp(&tier_b)
            .then_with(|| {
                if tier_a == 2 {
                    a.season
                        .unwrap_or(u32::MAX)
                        .cmp(&b.season.unwrap_or(u32::MAX))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| {
                b.confidence
                    .partial_cmp(&a.confidence)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.season
                    .unwrap_or(u32::MAX)
                    .cmp(&b.season.unwrap_or(u32::MAX))
            })
            .then_with(|| a.torrent_file_index.cmp(&b.torrent_file_index))
    });
    posters.into_iter().next()
}

/// Demote a landscape image that was guessed to be a poster into a backdrop.
pub fn aspect_adjusted_role(role: ArtworkType, width: u32, height: u32) -> ArtworkType {
    if height == 0 {
        return role;
    }
    let ratio = width as f32 / height as f32;
    if role.is_poster() && ratio > 1.4 {
        ArtworkType::Backdrop
    } else {
        role
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageLimits {
    pub max_bytes: u64,
    pub max_dimension: u32,
    pub max_pixels: u64,
    pub poster_max_width: u32,
    pub poster_max_height: u32,
    pub max_alloc_bytes: u64,
}

impl Default for ImageLimits {
    fn default() -> Self {
        Self {
            max_bytes: 12 * 1024 * 1024,
            max_dimension: 8000,
            max_pixels: 36_000_000,
            poster_max_width: 480,
            poster_max_height: 720,
            max_alloc_bytes: 128 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageRejection {
    TooLarge(u64),
    Empty,
    UnsupportedFormat(String),
    Corrupt(String),
    DimensionsTooLarge(u32, u32),
}

impl std::fmt::Display for ImageRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageRejection::TooLarge(bytes) => {
                write!(f, "image file is too large ({bytes} bytes)")
            }
            ImageRejection::Empty => write!(f, "image file is empty"),
            ImageRejection::UnsupportedFormat(fmt) => {
                write!(f, "unsupported image format: {fmt}")
            }
            ImageRejection::Corrupt(err) => write!(f, "image could not be decoded: {err}"),
            ImageRejection::DimensionsTooLarge(w, h) => {
                write!(f, "image dimensions are too large ({w}x{h})")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedImage {
    pub format: &'static str,
    pub width: u32,
    pub height: u32,
    /// True when the file extension does not match the decoded content.
    pub extension_mismatch: bool,
}

#[derive(Clone, Debug)]
pub struct ProcessedArtwork {
    pub validated: ValidatedImage,
    /// Downscaled JPEG data for display in the app.
    pub poster_jpeg: Vec<u8>,
    /// Original bytes, preserved unchanged so the asset is never lost.
    pub original: Vec<u8>,
}

fn looks_like_avif(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (bytes[8..12].starts_with(b"avif") || bytes[8..12].starts_with(b"avis"))
}

fn format_name(format: image::ImageFormat) -> Option<&'static str> {
    Some(match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::WebP => "webp",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::Bmp => "bmp",
        _ => return None,
    })
}

fn extension_matches(ext: &str, format: &str) -> bool {
    matches!(
        (ext, format),
        ("jpg" | "jpeg", "jpeg")
            | ("png", "png")
            | ("webp", "webp")
            | ("gif", "gif")
            | ("bmp", "bmp")
            | ("avif", "avif")
    )
}

/// Validate image bytes and produce a bounded poster rendering.
///
/// Content decides the format (never the extension); every decode is bounded
/// by [`ImageLimits`], and corrupt or oversized images are rejected without
/// panicking.
pub fn validate_and_process(
    bytes: &[u8],
    declared_ext: Option<&str>,
    limits: &ImageLimits,
) -> Result<ProcessedArtwork, ImageRejection> {
    if bytes.is_empty() {
        return Err(ImageRejection::Empty);
    }
    if bytes.len() as u64 > limits.max_bytes {
        return Err(ImageRejection::TooLarge(bytes.len() as u64));
    }
    if looks_like_avif(bytes) {
        return Err(ImageRejection::UnsupportedFormat(
            "AVIF is recognised but not decodable by the current image stack".into(),
        ));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?;
    let detected = reader
        .format()
        .and_then(format_name)
        .ok_or_else(|| ImageRejection::UnsupportedFormat("unrecognised image data".into()))?;

    let mut header_reader = ImageReader::new(Cursor::new(bytes));
    let mut header_limits = image::Limits::default();
    header_limits.max_alloc = Some(limits.max_alloc_bytes);
    header_reader.limits(header_limits);
    let (width, height) = header_reader
        .with_guessed_format()
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?
        .into_dimensions()
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?;
    if width == 0
        || height == 0
        || width > limits.max_dimension
        || height > limits.max_dimension
        || (width as u64) * (height as u64) > limits.max_pixels
    {
        return Err(ImageRejection::DimensionsTooLarge(width, height));
    }

    let mut decode_reader = ImageReader::new(Cursor::new(bytes));
    let mut decode_limits = image::Limits::default();
    decode_limits.max_image_width = Some(limits.max_dimension);
    decode_limits.max_image_height = Some(limits.max_dimension);
    decode_limits.max_alloc = Some(limits.max_alloc_bytes);
    decode_reader.limits(decode_limits);
    let decoded = decode_reader
        .with_guessed_format()
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?
        .decode()
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?;
    let (width, height) = (decoded.width(), decoded.height());
    let rgb = decoded.to_rgb8();
    let thumbnail = if width > limits.poster_max_width || height > limits.poster_max_height {
        let scaled = image::DynamicImage::ImageRgb8(rgb).resize(
            limits.poster_max_width,
            limits.poster_max_height,
            FilterType::Triangle,
        );
        scaled.to_rgb8()
    } else {
        rgb
    };
    let mut poster_jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut poster_jpeg, 85);
    encoder
        .encode_image(&thumbnail)
        .map_err(|e| ImageRejection::Corrupt(e.to_string()))?;

    let extension_mismatch = declared_ext
        .map(|ext| !extension_matches(&ext.to_ascii_lowercase(), detected))
        .unwrap_or(false);
    Ok(ProcessedArtwork {
        validated: ValidatedImage {
            format: detected,
            width,
            height,
            extension_mismatch,
        },
        poster_jpeg,
        original: bytes.to_vec(),
    })
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(64)
        .collect()
}

/// Deterministic cache path for a processed artwork image.
pub fn artwork_cache_path(cache_dir: &Path, info_hash: &str, file_index: usize) -> PathBuf {
    cache_dir.join(format!("art-{}-{file_index}.jpg", sanitize(info_hash)))
}

/// Deterministic path of the preserved original artwork file.
pub fn artwork_original_path(
    cache_dir: &Path,
    info_hash: &str,
    file_index: usize,
    ext: &str,
) -> PathBuf {
    let safe_ext: String = ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(5)
        .collect::<String>()
        .to_ascii_lowercase();
    cache_dir.join(format!(
        "art-{}-{file_index}.orig.{}",
        sanitize(info_hash),
        if safe_ext.is_empty() {
            "img"
        } else {
            &safe_ext
        }
    ))
}

/// Write processed artwork and its original to the cache directory.
pub fn store_artwork(
    cache_dir: &Path,
    info_hash: &str,
    file_index: usize,
    declared_ext: Option<&str>,
    processed: &ProcessedArtwork,
) -> std::io::Result<(PathBuf, PathBuf)> {
    std::fs::create_dir_all(cache_dir)?;
    let display_path = artwork_cache_path(cache_dir, info_hash, file_index);
    let original_path = artwork_original_path(
        cache_dir,
        info_hash,
        file_index,
        declared_ext.unwrap_or(processed.validated.format),
    );
    std::fs::write(&display_path, &processed.poster_jpeg)?;
    std::fs::write(&original_path, &processed.original)?;
    Ok((display_path, original_path))
}

/// Recognise image files by extension (helper for the file picker).
pub fn is_artwork_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "avif" | "gif" | "bmp"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::classify::{VideoFormat, classify_torrent};
    use crate::media::kinds::MediaRules;

    fn files(paths: &[&str]) -> Vec<MediaFile> {
        paths
            .iter()
            .enumerate()
            .map(|(i, p)| MediaFile {
                index: i,
                path: p.to_string(),
                size: 100_000,
            })
            .collect()
    }

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let img = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    fn sample_jpeg(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let img = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 64])
        });
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
        encoder.encode_image(&img).unwrap();
        out
    }

    #[test]
    fn detects_movie_poster_and_cover_names() {
        let rules = MediaRules::default();
        let (classification, _) = classify_torrent(
            "Movie.2020.1080p.mkv",
            &files(&["Movie.2020.1080p.mkv"]),
            &rules,
        );
        let candidates = detect_artwork(
            &files(&["Movie.2020.1080p.mkv", "poster.jpg", "release.nfo"]),
            &rules,
            &classification,
        );
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].role, ArtworkType::MoviePoster);
        assert!(candidates[0].confidence >= 0.85);

        let candidates =
            detect_artwork(&files(&["Movie.mkv", "COVER.PNG"]), &rules, &classification);
        assert_eq!(candidates[0].role, ArtworkType::MoviePoster);
        assert_eq!(
            best_poster(&candidates, &classification)
                .unwrap()
                .relative_path,
            "COVER.PNG"
        );
    }

    #[test]
    fn detects_series_season_and_episode_artwork() {
        let rules = MediaRules::default();
        let series_files = files(&[
            "Season 01/Show.S01E01.mkv",
            "Season 01/Show.S01E02.mkv",
            "Season 01/poster.jpg",
            "season02.jpg",
            "Season 01/Show.S01E01-thumb.jpg",
            "fanart.jpg",
            "banner.jpg",
            "random_picture.jpg",
        ]);
        let (classification, _) = classify_torrent("Show.Season.01.1080p", &series_files, &rules);
        assert_eq!(classification.format, VideoFormat::SeriesCollection);
        let candidates = detect_artwork(&series_files, &rules, &classification);
        let find = |path: &str| {
            candidates
                .iter()
                .find(|c| c.relative_path == path)
                .unwrap_or_else(|| panic!("missing candidate {path}: {candidates:?}"))
        };
        assert_eq!(find("Season 01/poster.jpg").role, ArtworkType::SeasonPoster);
        assert_eq!(find("Season 01/poster.jpg").season, Some(1));
        assert_eq!(find("season02.jpg").role, ArtworkType::SeasonPoster);
        assert_eq!(find("season02.jpg").season, Some(2));
        assert_eq!(
            find("Season 01/Show.S01E01-thumb.jpg").role,
            ArtworkType::EpisodeThumbnail
        );
        assert_eq!(find("Season 01/Show.S01E01-thumb.jpg").episode, Some(1));
        assert_eq!(find("fanart.jpg").role, ArtworkType::Backdrop);
        assert_eq!(find("banner.jpg").role, ArtworkType::Banner);
        // Random images become low-confidence poster fallbacks, but a named
        // poster still wins when several images are present.
        assert_eq!(find("random_picture.jpg").role, ArtworkType::SeriesPoster);
        assert!(find("random_picture.jpg").confidence < 0.5);
        assert_eq!(
            best_poster(&candidates, &classification)
                .unwrap()
                .relative_path,
            "Season 01/poster.jpg"
        );
    }

    #[test]
    fn treats_any_torrent_image_as_poster_and_handles_multiple_images() {
        let rules = MediaRules::default();
        let (classification, _) = classify_torrent(
            "Movie.2020.1080p.mkv",
            &files(&["Movie.2020.1080p.mkv"]),
            &rules,
        );

        // A torrent with only generic images still gets a poster candidate.
        let generic = detect_artwork(
            &files(&["Movie.2020.1080p.mkv", "stills/one.jpg", "two.png"]),
            &rules,
            &classification,
        );
        let best = best_poster(&generic, &classification).expect("generic image is a poster");
        assert_eq!(best.role, ArtworkType::MoviePoster);
        // Root-level image ranks above a nested one at the same size.
        assert_eq!(best.relative_path, "two.png");

        // A named poster beats any number of generic images.
        let mixed = detect_artwork(
            &files(&[
                "Movie.2020.1080p.mkv",
                "one.jpg",
                "two.jpg",
                "art/folder.jpg",
            ]),
            &rules,
            &classification,
        );
        assert_eq!(
            best_poster(&mixed, &classification).unwrap().relative_path,
            "art/folder.jpg"
        );

        // Screenshot-only torrents still fall back to the image as a poster.
        let screenshots = detect_artwork(
            &files(&["Movie.mkv", "screenshot_01.jpg", "screenshot_02.jpg"]),
            &rules,
            &classification,
        );
        let best = best_poster(&screenshots, &classification).expect("fallback image");
        assert!(best.confidence < 0.2);
    }

    #[test]
    fn validates_real_images_and_scales_posters() {
        let limits = ImageLimits::default();
        let png = validate_and_process(&sample_png(1000, 1500), Some("png"), &limits).unwrap();
        assert_eq!(png.validated.format, "png");
        assert_eq!((png.validated.width, png.validated.height), (1000, 1500));
        assert!(!png.validated.extension_mismatch);
        let decoded = image::load_from_memory(&png.poster_jpeg).unwrap();
        assert!(decoded.width() <= limits.poster_max_width);
        assert!(decoded.height() <= limits.poster_max_height);
        assert_eq!(png.original, sample_png(1000, 1500));

        let jpg = validate_and_process(&sample_jpeg(300, 450), Some("jpg"), &limits).unwrap();
        assert_eq!(jpg.validated.format, "jpeg");
    }

    #[test]
    fn rejects_corrupt_oversized_and_misnamed_images() {
        let limits = ImageLimits::default();
        assert!(matches!(
            validate_and_process(b"", Some("jpg"), &limits),
            Err(ImageRejection::Empty)
        ));
        assert!(matches!(
            validate_and_process(b"this is not an image", Some("jpg"), &limits),
            Err(ImageRejection::UnsupportedFormat(_)) | Err(ImageRejection::Corrupt(_))
        ));
        let mut truncated = sample_png(20, 20);
        truncated.truncate(30);
        assert!(matches!(
            validate_and_process(&truncated, Some("png"), &limits),
            Err(ImageRejection::Corrupt(_)) | Err(ImageRejection::DimensionsTooLarge(_, _))
        ));
        let big = sample_png(50, 50);
        let mut tight = limits.clone();
        tight.max_bytes = 10;
        assert!(matches!(
            validate_and_process(&big, Some("png"), &tight),
            Err(ImageRejection::TooLarge(_))
        ));
        let mut tiny_dims = limits.clone();
        tiny_dims.max_dimension = 32;
        assert!(matches!(
            validate_and_process(&sample_png(64, 64), Some("png"), &tiny_dims),
            Err(ImageRejection::DimensionsTooLarge(64, 64))
        ));
    }

    #[test]
    fn detects_extension_mismatch_from_content() {
        let limits = ImageLimits::default();
        let png_bytes = sample_png(40, 60);
        let processed = validate_and_process(&png_bytes, Some("jpg"), &limits).unwrap();
        assert_eq!(processed.validated.format, "png");
        assert!(processed.validated.extension_mismatch);
        // Content decides, not the extension: it still decodes.
        assert!(image::load_from_memory(&processed.poster_jpeg).is_ok());
    }

    #[test]
    fn recognises_avif_but_reports_it_unsupported() {
        let limits = ImageLimits::default();
        let mut fake = vec![0u8, 0, 0, 0x20];
        fake.extend_from_slice(b"ftypavif");
        fake.extend_from_slice(&[0u8; 64]);
        assert!(matches!(
            validate_and_process(&fake, Some("avif"), &limits),
            Err(ImageRejection::UnsupportedFormat(_))
        ));
    }

    #[test]
    fn landscape_poster_guess_is_demoted_to_backdrop() {
        assert_eq!(
            aspect_adjusted_role(ArtworkType::MoviePoster, 1920, 1080),
            ArtworkType::Backdrop
        );
        assert_eq!(
            aspect_adjusted_role(ArtworkType::MoviePoster, 600, 900),
            ArtworkType::MoviePoster
        );
    }

    #[test]
    fn stores_processed_artwork_and_preserves_original() {
        let tmp = tempfile::tempdir().unwrap();
        let png_bytes = sample_png(120, 180);
        let processed =
            validate_and_process(&png_bytes, Some("png"), &ImageLimits::default()).unwrap();
        let (display, original) =
            store_artwork(tmp.path(), "ABC123", 4, Some("png"), &processed).unwrap();
        assert!(display.exists() && original.exists());
        assert_eq!(std::fs::read(&original).unwrap(), png_bytes);
        assert_eq!(original.extension().unwrap(), "png");
    }
}
