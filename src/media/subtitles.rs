//! Subtitle detection, language identification and subtitle-to-video
//! association.
//!
//! External subtitle files are first-class media assets: they are detected
//! from the torrent file list (without downloading them) and associated with
//! the matching video using filename, base name, episode marker and VobSub
//! companion relationships. Ambiguous matches are never forced.

use crate::media::MediaFile;
use crate::media::classify::parse_episode;
use crate::media::kinds::{extension_of, file_stem_of, parent_dir_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleFormat {
    Srt,
    Ass,
    Ssa,
    Vtt,
    Sub,
    Idx,
    Sup,
    Smi,
    Ttml,
    Dfxp,
}

impl SubtitleFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "srt" => SubtitleFormat::Srt,
            "ass" => SubtitleFormat::Ass,
            "ssa" => SubtitleFormat::Ssa,
            "vtt" => SubtitleFormat::Vtt,
            "sub" => SubtitleFormat::Sub,
            "idx" => SubtitleFormat::Idx,
            "sup" => SubtitleFormat::Sup,
            "smi" | "sami" => SubtitleFormat::Smi,
            "ttml" => SubtitleFormat::Ttml,
            "dfxp" => SubtitleFormat::Dfxp,
            _ => return None,
        })
    }

    pub fn from_path(path: &str) -> Option<Self> {
        extension_of(path).and_then(|ext| Self::from_extension(&ext))
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SubtitleFormat::Srt => "srt",
            SubtitleFormat::Ass => "ass",
            SubtitleFormat::Ssa => "ssa",
            SubtitleFormat::Vtt => "vtt",
            SubtitleFormat::Sub => "sub",
            SubtitleFormat::Idx => "idx",
            SubtitleFormat::Sup => "sup",
            SubtitleFormat::Smi => "smi",
            SubtitleFormat::Ttml => "ttml",
            SubtitleFormat::Dfxp => "dfxp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SubtitleFormat::Srt => "SRT",
            SubtitleFormat::Ass => "ASS",
            SubtitleFormat::Ssa => "SSA",
            SubtitleFormat::Vtt => "VTT",
            SubtitleFormat::Sub => "SUB",
            SubtitleFormat::Idx => "VobSub (IDX/SUB)",
            SubtitleFormat::Sup => "PGS (SUP)",
            SubtitleFormat::Smi => "SAMI",
            SubtitleFormat::Ttml => "TTML",
            SubtitleFormat::Dfxp => "DFXP",
        }
    }
}

/// Known language names by canonical ISO 639-1 code.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("hi", "Hindi"),
    ("ja", "Japanese"),
    ("bn", "Bengali"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("ko", "Korean"),
    ("zh", "Chinese"),
    ("ar", "Arabic"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("it", "Italian"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("ml", "Malayalam"),
    ("kn", "Kannada"),
    ("gu", "Gujarati"),
    ("mr", "Marathi"),
    ("pa", "Punjabi"),
    ("ur", "Urdu"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("tr", "Turkish"),
    ("sv", "Swedish"),
    ("no", "Norwegian"),
    ("da", "Danish"),
    ("fi", "Finnish"),
    ("el", "Greek"),
    ("he", "Hebrew"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
    ("id", "Indonesian"),
    ("cs", "Czech"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("uk", "Ukrainian"),
    ("fa", "Persian"),
];

/// Language name for a canonical code.
pub fn language_name(code: &str) -> Option<&'static str> {
    LANGUAGES
        .iter()
        .find(|(c, _)| *c == code.to_ascii_lowercase())
        .map(|(_, name)| *name)
}

/// Canonical code for a language token (ISO 639-1, 639-2/B, 639-2/T or the
/// English language name).
pub fn language_code_from_token(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    let aliases: &[(&str, &[&str])] = &[
        ("en", &["en", "eng", "english"]),
        ("hi", &["hi", "hin", "hindi"]),
        ("ja", &["ja", "jpn", "jp", "japanese"]),
        ("bn", &["bn", "ben", "bengali", "bangla"]),
        ("es", &["es", "spa", "esp", "spanish", "espanol"]),
        ("fr", &["fr", "fre", "fra", "french", "francais"]),
        ("de", &["de", "ger", "deu", "german", "deutsch"]),
        ("ko", &["ko", "kor", "korean"]),
        (
            "zh",
            &["zh", "chi", "zho", "chs", "cht", "chinese", "mandarin"],
        ),
        ("ar", &["ar", "ara", "arabic"]),
        ("pt", &["pt", "por", "portuguese"]),
        ("ru", &["ru", "rus", "russian"]),
        ("it", &["it", "ita", "italian"]),
        ("ta", &["ta", "tam", "tamil"]),
        ("te", &["te", "tel", "telugu"]),
        ("ml", &["ml", "mal", "malayalam"]),
        ("kn", &["kn", "kan", "kannada"]),
        ("gu", &["gu", "guj", "gujarati"]),
        ("mr", &["mr", "mar", "marathi"]),
        ("pa", &["pa", "pan", "punjabi"]),
        ("ur", &["ur", "urd", "urdu"]),
        ("nl", &["nl", "dut", "nld", "dutch"]),
        ("pl", &["pl", "pol", "polish"]),
        ("tr", &["tr", "tur", "turkish"]),
        ("sv", &["sv", "swe", "swedish"]),
        ("no", &["no", "nor", "norwegian"]),
        ("da", &["da", "dan", "danish"]),
        ("fi", &["fi", "fin", "finnish"]),
        ("el", &["el", "gre", "ell", "greek"]),
        ("he", &["he", "heb", "hebrew"]),
        ("th", &["th", "tha", "thai"]),
        ("vi", &["vi", "vie", "vietnamese"]),
        ("id", &["id", "ind", "indonesian"]),
        ("cs", &["cs", "cze", "ces", "czech"]),
        ("hu", &["hu", "hun", "hungarian"]),
        ("ro", &["ro", "rum", "ron", "romanian"]),
        ("uk", &["uk", "ukr", "ukrainian"]),
        ("fa", &["fa", "per", "fas", "persian", "farsi"]),
    ];
    aliases
        .iter()
        .find(|(_, names)| names.contains(&lower.as_str()))
        .map(|(code, _)| *code)
}

fn is_flag_token(token: &str) -> bool {
    matches!(
        token.to_ascii_lowercase().as_str(),
        "sdh" | "cc" | "forced" | "default" | "full" | "foreign" | "commentary"
    )
}

/// Split a subtitle file stem into tokens on `.`, `_`, `-`, spaces and
/// brackets, keeping the original case.
fn tokens_of(text: &str) -> Vec<&str> {
    text.split(['.', '_', '-', ' ', '[', ']', '(', ')', '+'])
        .filter(|token| !token.is_empty())
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleNameInfo {
    pub language: Option<String>,
    pub flags: Vec<String>,
    /// The filename stem with trailing language/flag tokens removed.
    pub core_base: String,
}

fn strip_extension_and_language(stem: &str) -> SubtitleNameInfo {
    let tokens = tokens_of(stem);
    let mut flags: Vec<String> = Vec::new();
    let mut language: Option<&'static str> = None;
    let mut pending_hi = false;
    let mut cut_index = tokens.len();
    // Walk from the right; language/flag tokens form a trailing metadata run.
    let mut index = tokens.len();
    while index > 0 {
        index -= 1;
        let token = tokens[index];
        let lower = token.to_ascii_lowercase();
        if lower == "hi" {
            if language.is_some() {
                flags.push("hearing-impaired".to_string());
            } else {
                pending_hi = true;
            }
            cut_index = index;
            continue;
        }
        if is_flag_token(&lower) {
            flags.push(match lower.as_str() {
                "sdh" => "hearing-impaired".to_string(),
                other => other.to_string(),
            });
            cut_index = index;
            continue;
        }
        if let Some(code) = language_code_from_token(&lower) {
            if language.is_none() {
                language = Some(code);
            } else if code == "hi" {
                flags.push("hearing-impaired".to_string());
            }
            cut_index = index;
            continue;
        }
        break;
    }
    if pending_hi {
        if language.is_none() {
            language = Some("hi");
        } else {
            flags.push("hearing-impaired".to_string());
        }
    }
    flags.sort();
    flags.dedup();
    SubtitleNameInfo {
        language: language.map(|c| c.to_string()),
        flags,
        core_base: tokens[..cut_index].join("."),
    }
}

/// Detect the subtitle language from its filename stem. Returns `None` when
/// no language indicator is present instead of guessing.
pub fn detect_language(path: &str) -> Option<String> {
    strip_extension_and_language(file_stem_of(path)).language
}

/// Flags such as hearing-impaired / forced from the filename.
pub fn detect_flags(path: &str) -> Vec<String> {
    strip_extension_and_language(file_stem_of(path)).flags
}

/// One detected subtitle asset (before persistence).
#[derive(Clone, Debug, PartialEq)]
pub struct SubtitleAsset {
    pub torrent_file_index: usize,
    pub relative_path: String,
    pub size: u64,
    pub format: SubtitleFormat,
    /// Canonical ISO 639-1 code; `None` means Unknown.
    pub language: Option<String>,
    pub flags: Vec<String>,
    /// The video file index this subtitle is associated with, if unambiguous.
    pub associated_video_index: Option<usize>,
    /// VobSub `.sub` companion file index for an `.idx` primary.
    pub companion_file_index: Option<usize>,
    pub companion_path: Option<String>,
    /// Set when more than one video matched; the association is not automatic.
    pub ambiguous: bool,
    pub candidate_video_indices: Vec<usize>,
}

impl SubtitleAsset {
    pub fn language_label(&self) -> String {
        match &self.language {
            Some(code) => language_name(code).unwrap_or(code.as_str()).to_string(),
            None => "Unknown".to_string(),
        }
    }

    /// Human label used in the player and library: language plus any flags.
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

    /// True when this subtitle uses a companion `.sub` file that must be
    /// retrieved together with it.
    pub fn has_companion(&self) -> bool {
        self.companion_file_index.is_some()
    }
}

/// Associate subtitle files with video files.
///
/// `videos` and `subtitles` are the already-filtered torrent file lists. The
/// result contains one asset per subtitle file (companion VobSub `.sub`
/// files are folded into their `.idx` asset).
pub fn associate_subtitles(
    videos: &[MediaFile],
    subtitle_files: &[MediaFile],
) -> Vec<SubtitleAsset> {
    // Map lower(dir + stem) -> companion file for VobSub pairs.
    let mut sub_by_key: std::collections::HashMap<(String, String), &MediaFile> =
        std::collections::HashMap::new();
    for file in subtitle_files {
        if extension_of(&file.path).as_deref() == Some("sub") {
            sub_by_key.insert(
                (
                    parent_dir_of(&file.path).to_ascii_lowercase(),
                    file_stem_of(&file.path).to_ascii_lowercase(),
                ),
                file,
            );
        }
    }
    let mut idx_keys: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    for file in subtitle_files {
        if extension_of(&file.path).as_deref() == Some("idx") {
            idx_keys.insert((
                parent_dir_of(&file.path).to_ascii_lowercase(),
                file_stem_of(&file.path).to_ascii_lowercase(),
            ));
        }
    }

    let mut assets = Vec::new();
    for file in subtitle_files {
        let Some(format) = SubtitleFormat::from_path(&file.path) else {
            continue;
        };
        let key = (
            parent_dir_of(&file.path).to_ascii_lowercase(),
            file_stem_of(&file.path).to_ascii_lowercase(),
        );
        // A `.sub` with a sibling `.idx` is the VobSub companion of that idx.
        if format == SubtitleFormat::Sub && idx_keys.contains(&key) {
            continue;
        }
        let info = strip_extension_and_language(file_stem_of(&file.path));
        let mut flags = info.flags.clone();
        let mut companion: Option<&MediaFile> = None;
        if format == SubtitleFormat::Idx
            && let Some(sub) = sub_by_key.get(&key)
        {
            companion = Some(*sub);
            flags.push("vobsub".to_string());
        }
        flags.sort();
        flags.dedup();
        assets.push(SubtitleAsset {
            torrent_file_index: file.index,
            relative_path: file.path.clone(),
            size: file.size,
            format,
            language: info.language.clone(),
            flags,
            associated_video_index: None,
            companion_file_index: companion.map(|c| c.index),
            companion_path: companion.map(|c| c.path.clone()),
            ambiguous: false,
            candidate_video_indices: Vec::new(),
        });
    }

    // Association pass.
    let stems: Vec<String> = videos
        .iter()
        .map(|v| file_stem_of(&v.path).to_ascii_lowercase())
        .collect();
    let parents: Vec<String> = videos
        .iter()
        .map(|v| parent_dir_of(&v.path).to_ascii_lowercase())
        .collect();
    let episodes: Vec<Option<crate::media::classify::EpisodeTag>> = videos
        .iter()
        .map(|v| {
            let stem = file_stem_of(&v.path);
            parse_episode(stem).or_else(|| parse_episode(&parent_dir_of(&v.path)))
        })
        .collect();

    for asset in &mut assets {
        let stem_lower = file_stem_of(&asset.relative_path).to_ascii_lowercase();
        let info = strip_extension_and_language(file_stem_of(&asset.relative_path));
        let core_lower = info.core_base.to_ascii_lowercase();
        let parent = parent_dir_of(&asset.relative_path).to_ascii_lowercase();
        let sub_episode = parse_episode(file_stem_of(&asset.relative_path))
            .or_else(|| parse_episode(&parent_dir_of(&asset.relative_path)));

        let mut matches: Vec<usize> = Vec::new();
        // 1. Exact base name (ignoring case).
        for (i, stem) in stems.iter().enumerate() {
            if *stem == stem_lower {
                matches.push(i);
            }
        }
        if matches.is_empty() && !core_lower.is_empty() {
            // 2. Base name with trailing language/flag tokens removed.
            for (i, stem) in stems.iter().enumerate() {
                if *stem == core_lower {
                    matches.push(i);
                }
            }
        }
        if matches.is_empty()
            && let Some(tag) = &sub_episode
        {
            // 3. Episode identifier match (same season/episode), same folder
            // or one side at the root.
            for (i, video_episode) in episodes.iter().enumerate() {
                let Some(video_episode) = video_episode else {
                    continue;
                };
                if video_episode.episode != tag.episode {
                    continue;
                }
                let season_ok = match (tag.season, video_episode.season) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                let folder_ok = parent.is_empty() || parents[i].is_empty() || parents[i] == parent;
                if season_ok && folder_ok {
                    matches.push(i);
                }
            }
        }
        matches.sort_unstable();
        matches.dedup();
        if matches.len() == 1 {
            asset.associated_video_index = Some(videos[matches[0]].index);
            asset.candidate_video_indices = vec![videos[matches[0]].index];
        } else if matches.len() > 1 {
            asset.ambiguous = true;
            asset.candidate_video_indices = matches.iter().map(|i| videos[*i].index).collect();
        }
    }
    assets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, usize)]) -> Vec<MediaFile> {
        entries
            .iter()
            .map(|(path, index)| MediaFile {
                index: *index,
                path: path.to_string(),
                size: 10_000,
            })
            .collect()
    }

    #[test]
    fn detects_languages_from_codes_and_names() {
        assert_eq!(detect_language("Movie.en.srt").as_deref(), Some("en"));
        assert_eq!(detect_language("Movie.eng.srt").as_deref(), Some("en"));
        assert_eq!(detect_language("Movie.Hindi.srt").as_deref(), Some("hi"));
        assert_eq!(detect_language("Movie.jpn.ass").as_deref(), Some("ja"));
        assert_eq!(detect_language("Movie.bengali.vtt").as_deref(), Some("bn"));
        assert_eq!(detect_language("Movie.es.srt").as_deref(), Some("es"));
        assert_eq!(detect_language("Movie.fre.srt").as_deref(), Some("fr"));
        assert_eq!(detect_language("Movie.ger.srt").as_deref(), Some("de"));
        assert_eq!(detect_language("Movie.kor.srt").as_deref(), Some("ko"));
        assert_eq!(detect_language("Movie.srt"), None);
        assert_eq!(detect_language("Some.Release.Name.srt"), None);
        assert_eq!(language_name("hi"), Some("Hindi"));
        assert_eq!(language_name("en"), Some("English"));
    }

    #[test]
    fn hearing_impaired_suffix_is_a_flag_not_a_second_language() {
        let info = strip_extension_and_language("Movie.en.hi");
        assert_eq!(info.language.as_deref(), Some("en"));
        assert!(info.flags.iter().any(|f| f == "hearing-impaired"));

        let bare = strip_extension_and_language("Movie.hi");
        assert_eq!(bare.language.as_deref(), Some("hi"));
        let forced = strip_extension_and_language("Movie.fr.forced");
        assert_eq!(forced.language.as_deref(), Some("fr"));
        assert!(forced.flags.iter().any(|f| f == "forced"));
    }

    #[test]
    fn associates_subtitles_with_the_matching_video() {
        let videos = files(&[("Movie.mkv", 0)]);
        let subs = files(&[("Movie.en.srt", 1), ("Movie.hi.srt", 2), ("Movie.ass", 3)]);
        let assets = associate_subtitles(&videos, &subs);
        assert_eq!(assets.len(), 3);
        for asset in &assets {
            assert_eq!(
                asset.associated_video_index,
                Some(0),
                "{:?}",
                asset.relative_path
            );
            assert!(!asset.ambiguous);
        }
        assert_eq!(assets[0].language.as_deref(), Some("en"));
        assert_eq!(assets[1].language.as_deref(), Some("hi"));
        assert_eq!(assets[2].language, None);
        assert_eq!(assets[2].format, SubtitleFormat::Ass);
    }

    #[test]
    fn episode_subtitles_associate_with_their_own_episode_only() {
        let videos = files(&[
            ("Season 01/Show.S01E01.mkv", 0),
            ("Season 01/Show.S01E02.mkv", 1),
        ]);
        let subs = files(&[
            ("Season 01/Show.S01E01.en.srt", 2),
            ("Season 01/Show.S01E01.hi.srt", 3),
            ("Season 01/Show.S01E02.en.srt", 4),
        ]);
        let assets = associate_subtitles(&videos, &subs);
        assert_eq!(assets[0].associated_video_index, Some(0));
        assert_eq!(assets[1].associated_video_index, Some(0));
        assert_eq!(assets[2].associated_video_index, Some(1));
        assert_eq!(assets[0].language.as_deref(), Some("en"));
        assert_eq!(assets[2].language.as_deref(), Some("en"));
    }

    #[test]
    fn episode_match_works_with_release_tokens_in_the_video_name() {
        let videos = files(&[
            ("Show.S01E01.1080p.WEB-DL.mkv", 0),
            ("Show.S01E02.1080p.WEB-DL.mkv", 1),
        ]);
        let subs = files(&[("Show.S01E02.en.srt", 5)]);
        let assets = associate_subtitles(&videos, &subs);
        assert_eq!(assets[0].associated_video_index, Some(1));
    }

    #[test]
    fn vobsub_idx_and_sub_are_one_asset_with_a_companion() {
        let videos = files(&[("Movie.mkv", 0)]);
        let subs = files(&[("Movie.idx", 1), ("Movie.sub", 2)]);
        let assets = associate_subtitles(&videos, &subs);
        assert_eq!(assets.len(), 1, "the .sub companion must be folded in");
        let asset = &assets[0];
        assert_eq!(asset.format, SubtitleFormat::Idx);
        assert_eq!(asset.companion_file_index, Some(2));
        assert_eq!(asset.companion_path.as_deref(), Some("Movie.sub"));
        assert_eq!(asset.associated_video_index, Some(0));
        assert!(asset.flags.iter().any(|f| f == "vobsub"));
    }

    #[test]
    fn ambiguous_and_unmatched_subtitles_are_not_forced_onto_a_video() {
        let videos = files(&[
            ("Season 01/Show.S01E01.1080p.mkv", 0),
            ("Season 01/Show.S01E01.720p.mkv", 1),
        ]);
        let subs = files(&[
            ("Season 01/Show.S01E01.en.srt", 2),
            ("Random.Extras.en.srt", 3),
        ]);
        let assets = associate_subtitles(&videos, &subs);
        assert!(assets[0].ambiguous);
        assert_eq!(assets[0].associated_video_index, None);
        assert_eq!(assets[0].candidate_video_indices, vec![0, 1]);
        assert_eq!(assets[1].associated_video_index, None);
        assert!(!assets[1].ambiguous);
        assert_eq!(assets[1].language.as_deref(), Some("en"));
    }

    #[test]
    fn supports_every_required_subtitle_format() {
        for (name, format) in [
            ("a.srt", SubtitleFormat::Srt),
            ("a.ass", SubtitleFormat::Ass),
            ("a.ssa", SubtitleFormat::Ssa),
            ("a.vtt", SubtitleFormat::Vtt),
            ("a.sub", SubtitleFormat::Sub),
            ("a.idx", SubtitleFormat::Idx),
            ("a.sup", SubtitleFormat::Sup),
            ("a.smi", SubtitleFormat::Smi),
            ("a.sami", SubtitleFormat::Smi),
            ("a.ttml", SubtitleFormat::Ttml),
            ("a.dfxp", SubtitleFormat::Dfxp),
        ] {
            assert_eq!(SubtitleFormat::from_path(name), Some(format), "{name}");
        }
    }
}
