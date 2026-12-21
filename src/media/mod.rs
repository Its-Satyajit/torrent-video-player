//! Media services shared by Discover, Library and Playback:
//!
//! - [`kinds`]: asset classification (video / subtitle / artwork / other)
//! - [`classify`]: content classification from local evidence with confidence
//! - [`subtitles`]: subtitle detection, language identification, association
//! - [`artwork`]: artwork detection, safe validation and poster processing
//! - [`external`]: optional external metadata provider (disabled by default)
//! - [`inspect`]: metadata inspection and the shared media model
//!
//! Everything here is deterministic and free of UI/engine state so it can be
//! unit-tested directly.

pub mod artwork;
pub mod availability;
pub mod classify;
pub mod external;
pub mod inspect;
pub mod kinds;
pub mod model;
pub mod providers;
pub mod subtitles;

pub use artwork::{
    ArtworkCandidate, ArtworkType, ImageLimits, ImageRejection, ProcessedArtwork, ValidatedImage,
};
pub use classify::{
    ClassificationSource, ConfidenceBand, VideoCandidate, VideoCategory, VideoClassification,
    VideoFormat,
};
pub use kinds::{AssetKind, MediaRules};
pub use subtitles::{SubtitleAsset, SubtitleFormat};

/// A file from a torrent file list (index, path, size) used by the media
/// services. Kept separate from engine views so the services stay testable.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MediaFile {
    pub index: usize,
    pub path: String,
    pub size: u64,
}

impl MediaFile {
    pub fn new(index: usize, path: impl Into<String>, size: u64) -> Self {
        Self {
            index,
            path: path.into(),
            size,
        }
    }
}

/// Split a file list into the asset groups defined by the media rules.
#[derive(Clone, Debug, Default)]
pub struct FileGroups {
    pub videos: Vec<MediaFile>,
    pub subtitles: Vec<MediaFile>,
    pub artwork: Vec<MediaFile>,
    pub supporting: Vec<MediaFile>,
    pub unrelated: Vec<MediaFile>,
}

impl FileGroups {
    pub fn from_files(files: &[MediaFile], rules: &MediaRules) -> Self {
        let mut groups = Self::default();
        for file in files {
            match rules.classify_path(&file.path) {
                AssetKind::Video => groups.videos.push(file.clone()),
                AssetKind::Subtitle => groups.subtitles.push(file.clone()),
                AssetKind::Artwork => groups.artwork.push(file.clone()),
                AssetKind::Supporting => groups.supporting.push(file.clone()),
                AssetKind::Unrelated => groups.unrelated.push(file.clone()),
            }
        }
        groups
    }
}

/// Normalize a magnet's `xt=urn:btih:` value to a lowercase 40-character hex
/// infohash. Accepts 40-char hex and 32-char base32.
pub fn infohash_from_magnet(link: &str) -> Option<String> {
    if link.len() < 8 || !link[..8].eq_ignore_ascii_case("magnet:?") {
        return None;
    }
    for part in link["magnet:?".len()..].split('&') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        if !key.eq_ignore_ascii_case("xt") {
            continue;
        }
        let value = value.trim();
        let Some(hash) = value
            .strip_prefix("urn:btih:")
            .or_else(|| value.strip_prefix("URN:BTIH:"))
        else {
            continue;
        };
        if let Some(hex) = normalize_infohash(hash) {
            return Some(hex);
        }
    }
    None
}

/// Lowercase 40-char hex from a hex or base32 infohash string.
pub fn normalize_infohash(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() == 40 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(trimmed.to_ascii_lowercase());
    }
    if trimmed.len() == 32 {
        return base32_decode_hex(trimmed);
    }
    None
}

fn base32_decode_hex(input: &str) -> Option<String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut buffer: u64 = 0;
    let mut bits: u32 = 0;
    let mut out = Vec::with_capacity(20);
    for c in input.trim().bytes() {
        let value = ALPHABET.iter().position(|a| *a == c.to_ascii_uppercase())? as u64;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    if out.len() != 20 {
        return None;
    }
    Some(out.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_magnet_infohashes_from_hex_and_base32() {
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let magnet = format!("magnet:?xt=urn:btih:{hex}&dn=Some+Torrent");
        assert_eq!(infohash_from_magnet(&magnet).as_deref(), Some(hex));
        assert_eq!(
            infohash_from_magnet(&format!("magnet:?dn=x&xt=urn:btih:{}", hex.to_uppercase()))
                .as_deref(),
            Some(hex)
        );
        // Base32 of the same 20 bytes.
        let base32 = "AERUKZ4JVPG66AJDIVTYTK6N54ASGRLH";
        assert_eq!(normalize_infohash(base32).as_deref(), Some(hex));
        assert_eq!(
            base32_decode_hex("AERUKZ4JVPG66AJDIVTYTK6N54ASGRLH"),
            Some(hex.to_string())
        );
        assert_eq!(infohash_from_magnet("magnet:?dn=no-xt"), None);
        assert_eq!(normalize_infohash("not-a-hash"), None);
    }

    #[test]
    fn splits_files_into_asset_groups() {
        let rules = MediaRules::default();
        let files = vec![
            MediaFile::new(0, "Movie.mkv", 100),
            MediaFile::new(1, "Movie.en.srt", 10),
            MediaFile::new(2, "poster.jpg", 20),
            MediaFile::new(3, "release.nfo", 1),
            MediaFile::new(4, "readme.exe", 5),
        ];
        let groups = FileGroups::from_files(&files, &rules);
        assert_eq!(groups.videos.len(), 1);
        assert_eq!(groups.subtitles.len(), 1);
        assert_eq!(groups.artwork.len(), 1);
        assert_eq!(groups.supporting.len(), 1);
        assert_eq!(groups.unrelated.len(), 1);
    }
}
