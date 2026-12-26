//! Asset classification for torrent files: video, subtitle, artwork,
//! supporting metadata and unrelated content.
//!
//! The extension lists live in [`MediaRules`] so they can be configured
//! instead of being hard-coded at each call site.

use std::path::Path;

/// The default supported video extensions. Kept in one place so the torrent
/// engine's `is_video` call can share the same base list.
pub const DEFAULT_VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "ogv", "3gp",
    "vob", "flv",
];

/// Subtitle formats the player can use (directly or through libmpv/VobSub).
pub const DEFAULT_SUBTITLE_EXTENSIONS: &[&str] = &[
    "srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi", "sami", "ttml", "dfxp",
];

/// Image formats recognised as potential artwork. Decode support is checked
/// separately when the image is validated (AVIF is recognised but the image
/// stack has no decoder here).
pub const DEFAULT_ARTWORK_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "avif", "gif"];

/// Small files that belong to a release but are neither media nor video.
pub const DEFAULT_SUPPORTING_EXTENSIONS: &[&str] = &[
    "nfo", "txt", "sfv", "md5", "sha1", "url", "m3u", "m3u8", "cue", "log", "readme", "diz",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Video,
    Subtitle,
    Artwork,
    Supporting,
    Unrelated,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AssetKind::Video => "video",
            AssetKind::Subtitle => "subtitle",
            AssetKind::Artwork => "artwork",
            AssetKind::Supporting => "supporting",
            AssetKind::Unrelated => "unrelated",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AssetKind::Video => "Video",
            AssetKind::Subtitle => "Subtitle",
            AssetKind::Artwork => "Artwork",
            AssetKind::Supporting => "Supporting file",
            AssetKind::Unrelated => "Other file",
        }
    }
}

/// Configurable extension lists used to classify torrent files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaRules {
    pub video_extensions: Vec<String>,
    pub subtitle_extensions: Vec<String>,
    pub artwork_extensions: Vec<String>,
    pub supporting_extensions: Vec<String>,
}

impl Default for MediaRules {
    fn default() -> Self {
        let lower = |list: &[&str]| list.iter().map(|e| e.to_string()).collect::<Vec<_>>();
        Self {
            video_extensions: lower(DEFAULT_VIDEO_EXTENSIONS),
            subtitle_extensions: lower(DEFAULT_SUBTITLE_EXTENSIONS),
            artwork_extensions: lower(DEFAULT_ARTWORK_EXTENSIONS),
            supporting_extensions: lower(DEFAULT_SUPPORTING_EXTENSIONS),
        }
    }
}

impl MediaRules {
    /// Defaults with the video list replaced by a comma-separated extension
    /// list (for example from the `SWARMIO_VIDEO_EXTENSIONS` environment variable
    /// or the `video_extensions` setting). Invalid/empty entries are ignored.
    pub fn with_video_extension_csv(csv: &str) -> Self {
        let mut rules = Self::default();
        let parsed: Vec<String> = csv
            .split([',', ' ', ';'])
            .map(|entry| entry.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|entry| !entry.is_empty() && entry.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        if !parsed.is_empty() {
            rules.video_extensions = parsed;
        }
        rules
    }

    fn has(list: &[String], ext: &str) -> bool {
        list.iter().any(|entry| entry == ext)
    }

    /// Classify one path by its extension.
    pub fn classify_path(&self, path: &str) -> AssetKind {
        let Some(ext) = extension_of(path) else {
            return AssetKind::Unrelated;
        };
        if Self::has(&self.video_extensions, &ext) {
            return AssetKind::Video;
        }
        if Self::has(&self.subtitle_extensions, &ext) {
            return AssetKind::Subtitle;
        }
        if Self::has(&self.artwork_extensions, &ext) {
            return AssetKind::Artwork;
        }
        if Self::has(&self.supporting_extensions, &ext) {
            return AssetKind::Supporting;
        }
        AssetKind::Unrelated
    }

    pub fn is_video_path(&self, path: &str) -> bool {
        self.classify_path(path) == AssetKind::Video
    }

    /// Resolve the active rules: the explicit setting wins, then the
    /// `SWARMIO_VIDEO_EXTENSIONS` environment variable, then the defaults.
    pub fn from_settings(video_extensions: Option<&str>) -> Self {
        if let Some(csv) = video_extensions
            && !csv.trim().is_empty()
        {
            return Self::with_video_extension_csv(csv);
        }
        if let Ok(env_csv) = std::env::var("SWARMIO_VIDEO_EXTENSIONS")
            && !env_csv.trim().is_empty()
        {
            return Self::with_video_extension_csv(&env_csv);
        }
        Self::default()
    }
}

/// Lower-case extension without the dot, if any.
pub fn extension_of(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .filter(|ext| !ext.is_empty())
}

/// File name without directories.
pub fn file_name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Stem (filename without the last extension).
pub fn file_stem_of(path: &str) -> &str {
    let name = file_name_of(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

/// Directory part of a torrent-relative path using `/` separators; empty for
/// a top-level file.
pub fn parent_dir_of(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    match normalized.rfind('/') {
        Some(pos) => normalized[..pos].to_string(),
        None => String::new(),
    }
}

/// True when the file name marks a release sample (never chosen as the main
/// video, but still counted as a video file for eligibility).
pub fn looks_like_sample(path: &str) -> bool {
    let stem = file_stem_of(path).to_ascii_lowercase();
    let tokens: Vec<&str> = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    tokens.iter().any(|t| *t == "sample" || *t == "trailer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_video_extensions_cover_the_required_formats() {
        let rules = MediaRules::default();
        for ext in [
            "mkv", "mp4", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "ogv",
            "3gp", "vob",
        ] {
            assert!(
                rules.is_video_path(&format!("Movie.{ext}")),
                "{ext} must be a video extension"
            );
        }
        assert!(rules.is_video_path("Folder/EPISODE.MKV"));
        assert!(!rules.is_video_path("movie.rmvb"), "unsupported extension");
        assert!(!rules.is_video_path("readme.txt"));
    }

    #[test]
    fn classifies_assets_into_separate_kinds() {
        let rules = MediaRules::default();
        assert_eq!(rules.classify_path("Movie.mkv"), AssetKind::Video);
        assert_eq!(rules.classify_path("Movie.en.srt"), AssetKind::Subtitle);
        assert_eq!(rules.classify_path("Movie.idx"), AssetKind::Subtitle);
        assert_eq!(rules.classify_path("poster.jpg"), AssetKind::Artwork);
        assert_eq!(rules.classify_path("poster.avif"), AssetKind::Artwork);
        assert_eq!(rules.classify_path("release.nfo"), AssetKind::Supporting);
        assert_eq!(rules.classify_path("setup.exe"), AssetKind::Unrelated);
        assert_eq!(rules.classify_path("song.mp3"), AssetKind::Unrelated);
        assert_eq!(rules.classify_path("noextension"), AssetKind::Unrelated);
    }

    #[test]
    fn video_extensions_are_configurable() {
        let rules = MediaRules::with_video_extension_csv(" .MKV, mp4, rmvb ");
        assert!(rules.is_video_path("a.mkv"));
        assert!(rules.is_video_path("a.rmvb"));
        assert!(!rules.is_video_path("a.webm"), "replaced default list");
        assert_eq!(
            MediaRules::with_video_extension_csv("").video_extensions,
            MediaRules::default().video_extensions
        );
    }

    #[test]
    fn path_helpers_handle_windows_and_unix_separators() {
        assert_eq!(file_name_of("Season 01/Show.mkv"), "Show.mkv");
        assert_eq!(file_name_of("Show.mkv"), "Show.mkv");
        assert_eq!(file_stem_of("Season 01/Show.S01E01.mkv"), "Show.S01E01");
        assert_eq!(parent_dir_of("Season 01/Show.mkv"), "Season 01");
        assert_eq!(parent_dir_of("Show.mkv"), "");
        assert!(looks_like_sample("Sample/movie-sample.mkv"));
        assert!(!looks_like_sample("Movie.2019.mkv"));
    }
}
