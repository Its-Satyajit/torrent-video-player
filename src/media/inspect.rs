//! The result of inspecting a torrent's actual file list: videos, subtitles,
//! artwork candidates and the content classification.
//!
//! Inspections are pure functions of (info_hash, name, files) so they can be
//! cached, persisted and recomputed deterministically.

use crate::media::MediaFile;
use crate::media::artwork::{ArtworkCandidate, ArtworkType, best_poster, detect_artwork};
use crate::media::classify::{
    VideoCandidate, VideoCategory, VideoClassification, VideoFormat, classify_torrent,
};
use crate::media::kinds::MediaRules;
use crate::media::subtitles::{SubtitleAsset, associate_subtitles};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectionStatus {
    /// At least one supported video file exists.
    Confirmed,
    /// Metadata resolved, but the torrent has no supported video file.
    NoVideo,
}

impl InspectionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            InspectionStatus::Confirmed => "confirmed",
            InspectionStatus::NoVideo => "no_video",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "confirmed" => InspectionStatus::Confirmed,
            "no_video" => InspectionStatus::NoVideo,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    pub info_hash: String,
    pub name: String,
    pub files: Vec<MediaFile>,
    pub classification: VideoClassification,
    pub videos: Vec<VideoCandidate>,
    /// Subtitles that matched a video unambiguously.
    pub subtitles: Vec<SubtitleAsset>,
    /// Detected subtitle files that could not be attached automatically
    /// (ambiguous or unmatched). Preserved, never discarded.
    pub unassociated_subtitles: Vec<SubtitleAsset>,
    pub artwork: Vec<ArtworkCandidate>,
    pub total_size: u64,
    pub status: InspectionStatus,
    pub inspected_at: i64,
}

impl Inspection {
    pub fn from_files(
        info_hash: &str,
        name: &str,
        files: &[MediaFile],
        rules: &MediaRules,
    ) -> Self {
        let total_size = files.iter().map(|f| f.size).sum();
        let (classification, videos) = classify_torrent(name, files, rules);
        let video_files: Vec<MediaFile> = files
            .iter()
            .filter(|f| rules.classify_path(&f.path) == crate::media::kinds::AssetKind::Video)
            .cloned()
            .collect();
        let subtitle_files: Vec<MediaFile> = files
            .iter()
            .filter(|f| rules.classify_path(&f.path) == crate::media::kinds::AssetKind::Subtitle)
            .cloned()
            .collect();
        let artwork = detect_artwork(files, rules, &classification);
        let subtitle_assets = associate_subtitles(&video_files, &subtitle_files);
        let (subtitles, unassociated_subtitles): (Vec<_>, Vec<_>) = subtitle_assets
            .into_iter()
            .partition(|s| s.associated_video_index.is_some());
        let status = if video_files.is_empty() {
            InspectionStatus::NoVideo
        } else {
            InspectionStatus::Confirmed
        };
        Self {
            info_hash: info_hash.to_string(),
            name: name.to_string(),
            files: files.to_vec(),
            classification,
            videos,
            subtitles,
            unassociated_subtitles,
            artwork,
            total_size,
            status,
            inspected_at: crate::core::state::now_unix(),
        }
    }

    pub fn has_video(&self) -> bool {
        self.status == InspectionStatus::Confirmed
    }

    pub fn main_video(&self) -> Option<&VideoCandidate> {
        crate::media::classify::pick_main_video(&self.videos)
    }

    pub fn video_for_index(&self, file_index: usize) -> Option<&VideoCandidate> {
        self.videos.iter().find(|v| v.file_index == file_index)
    }

    /// Subtitles associated with one video file (plus ambiguous ones that
    /// list this video as a candidate, marked ambiguous for the UI).
    pub fn subtitles_for_video(&self, file_index: usize) -> Vec<&SubtitleAsset> {
        self.subtitles
            .iter()
            .filter(|s| s.associated_video_index == Some(file_index))
            .chain(
                self.unassociated_subtitles
                    .iter()
                    .filter(|s| s.ambiguous && s.candidate_video_indices.contains(&file_index)),
            )
            .collect()
    }

    /// Subtitle languages known for this torrent, de-duplicated.
    pub fn subtitle_languages(&self) -> Vec<String> {
        let mut languages: Vec<String> = Vec::new();
        for asset in self
            .subtitles
            .iter()
            .chain(self.unassociated_subtitles.iter())
        {
            if let Some(code) = &asset.language
                && !languages.contains(code)
            {
                languages.push(code.clone());
            }
        }
        languages
    }

    /// Automatically selected poster candidate.
    pub fn poster_candidate(&self) -> Option<&ArtworkCandidate> {
        best_poster(&self.artwork, &self.classification)
    }

    /// Candidate for one artwork role.
    pub fn artwork_for_role(&self, role: ArtworkType) -> Option<&ArtworkCandidate> {
        crate::media::artwork::best_for_role(&self.artwork, role)
    }

    pub fn videos_for_category(&self) -> bool {
        matches!(
            self.classification.primary_category,
            VideoCategory::Movie
                | VideoCategory::TvShow
                | VideoCategory::Anime
                | VideoCategory::MusicVideo
                | VideoCategory::Concert
                | VideoCategory::Sports
                | VideoCategory::Documentary
                | VideoCategory::Educational
                | VideoCategory::Adult
                | VideoCategory::Other
                | VideoCategory::Unknown
        )
    }

    /// True when the torrent is series-shaped (episodes / season collection).
    pub fn is_series(&self) -> bool {
        matches!(
            self.classification.format,
            VideoFormat::TvEpisode | VideoFormat::SeriesCollection
        )
    }

    /// Identity of the *content* rather than of the torrent: the same release
    /// re-uploaded gets a new infohash but keeps its title and its video bytes.
    /// Deliberately coarse - it is only used to warn about likely duplicates,
    /// never to merge or hide anything.
    pub fn content_key(&self) -> Option<String> {
        if self.videos.is_empty() {
            return None;
        }
        let title = self
            .classification
            .title
            .clone()
            .or_else(|| self.classification.series_title.clone())?;
        let normalized: String = title
            .to_lowercase()
            .chars()
            .filter(|ch| ch.is_alphanumeric())
            .collect();
        if normalized.is_empty() {
            return None;
        }
        let video_bytes: u64 = self.videos.iter().map(|video| video.size).sum();
        if video_bytes == 0 {
            return None;
        }
        Some(format!("{normalized}:{video_bytes}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(paths: &[&str]) -> Vec<MediaFile> {
        paths
            .iter()
            .enumerate()
            .map(|(i, p)| MediaFile::new(i, *p, 50_000))
            .collect()
    }

    #[test]
    fn builds_a_confirmed_video_inspection_for_a_mixed_torrent() {
        let rules = MediaRules::default();
        let list = files(&[
            "Movie.2020.1080p.mkv",
            "Movie.2020.1080p.en.srt",
            "Movie.2020.1080p.hi.srt",
            "poster.jpg",
            "release.nfo",
            "setup.exe",
        ]);
        let inspection = Inspection::from_files("abc", "Movie.2020.1080p", &list, &rules);
        assert_eq!(inspection.status, InspectionStatus::Confirmed);
        assert_eq!(inspection.videos.len(), 1);
        assert_eq!(inspection.subtitles.len(), 2);
        assert_eq!(inspection.unassociated_subtitles.len(), 0);
        assert_eq!(inspection.subtitle_languages(), vec!["en", "hi"]);
        assert_eq!(
            inspection.poster_candidate().unwrap().relative_path,
            "poster.jpg"
        );
        assert_eq!(
            inspection.classification.primary_category,
            VideoCategory::Movie
        );
        assert_eq!(
            inspection.classification.resolution.as_deref(),
            Some("1080p")
        );
        assert_eq!(inspection.total_size, 6 * 50_000);
    }

    #[test]
    fn non_video_torrents_are_marked_no_video() {
        let rules = MediaRules::default();
        for list in [
            files(&["setup.exe", "readme.txt"]),
            files(&["game.iso", "data.bin"]),
            files(&["album.mp3", "track.flac", "cover.jpg"]),
        ] {
            let inspection = Inspection::from_files("abc", "Not A Video", &list, &rules);
            assert_eq!(inspection.status, InspectionStatus::NoVideo);
            assert!(inspection.videos.is_empty());
            assert!(!inspection.has_video());
        }
    }

    #[test]
    fn unsupported_video_extensions_alone_do_not_confirm_video() {
        let rules = MediaRules::default();
        let inspection = Inspection::from_files("abc", "clip", &files(&["clip.rmvb"]), &rules);
        assert_eq!(inspection.status, InspectionStatus::NoVideo);
    }

    #[test]
    fn mixed_content_keeps_video_eligible_and_separates_assets() {
        let rules = MediaRules::default();
        let list = files(&[
            "Show.S01E01.1080p.mkv",
            "Show.S01E02.1080p.mkv",
            "Show.S01E01.en.srt",
            "Show.S01E02.en.srt",
            "Extras/Sample.mkv",
            "Season 01/thumb.jpg",
            "extras/installer.exe",
        ]);
        let inspection = Inspection::from_files("abc", "Show.Season.01", &list, &rules);
        assert_eq!(inspection.status, InspectionStatus::Confirmed);
        assert_eq!(inspection.videos.len(), 3);
        assert_eq!(
            inspection.main_video().unwrap().relative_path,
            "Show.S01E01.1080p.mkv"
        );
        let subs_e1 = inspection.subtitles_for_video(0);
        let subs_e2 = inspection.subtitles_for_video(1);
        assert_eq!(subs_e1.len(), 1);
        assert_eq!(subs_e2.len(), 1);
        assert_eq!(subs_e2[0].relative_path, "Show.S01E02.en.srt");
        assert!(
            !inspection.files.iter().any(|f| f.path.ends_with(".exe")
                && inspection.videos.iter().any(|v| v.file_index == f.index)),
            "unrelated files are never video candidates"
        );
    }
}
