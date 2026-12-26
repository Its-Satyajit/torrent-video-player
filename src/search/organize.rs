//! Organization of raw plugin search results into the Discover view:
//! deduplication by torrent identity, video-only filtering, content-category
//! views, adult visibility, provider filtering and sorting.

use crate::core::state::{
    DiscoverAudioLanguage, DiscoverSizeFilter, ResultInspection, SearchSort, now_unix,
};
use crate::media::VideoCategory;
use crate::search::SearchResult;
use std::collections::HashMap;
use std::path::PathBuf;

/// Reliable key for one result (magnet infohash or normalized link).
pub fn result_key(result: &SearchResult) -> String {
    result.dedupe_key()
}

/// Key for a bare link (used before results are parsed).
pub fn link_key(link: &str) -> String {
    if let Some(hash) = crate::media::infohash_from_magnet(link) {
        format!("btih:{hash}")
    } else {
        format!("link:{}", link.trim())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoverFilters {
    /// `all` or a [`VideoCategory`] value.
    pub content_category: String,
    pub sort: SearchSort,
    /// Show Adult / NSFW results (off by default).
    pub show_adult: bool,
    /// Limit to one provider (engine id).
    pub engine: Option<String>,
    /// Minimum seeder count (`0` = any).
    pub min_seeders: i64,
    /// File-size range filter.
    pub size_filter: DiscoverSizeFilter,
    /// Audio language filter.
    pub audio_language: DiscoverAudioLanguage,
    /// Include non-video, unavailable and not-yet-checked results.
    pub show_all: bool,
    /// Search term the results were fetched for. Used by the Recommended sort
    /// to prefer titles close to what the user actually asked for.
    pub query: String,
}

impl Default for DiscoverFilters {
    fn default() -> Self {
        Self {
            content_category: "all".to_string(),
            sort: SearchSort::Recommended,
            show_adult: false,
            engine: None,
            min_seeders: 0,
            size_filter: DiscoverSizeFilter::Any,
            audio_language: DiscoverAudioLanguage::Any,
            show_all: false,
            query: String::new(),
        }
    }
}

/// Language tokens that indicate a subtitle-only release. Releases whose only
/// language marker is one of these must not match an audio-language filter.
fn split_release_tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .map(|token| token.to_ascii_lowercase())
        .filter(|token| !token.is_empty())
        .collect()
}

fn language_aliases(language: DiscoverAudioLanguage) -> &'static [&'static str] {
    match language {
        DiscoverAudioLanguage::Any => &[],
        DiscoverAudioLanguage::English => &["english", "eng"],
        DiscoverAudioLanguage::Hindi => &["hindi", "hin"],
        DiscoverAudioLanguage::Spanish => &["spanish", "spa", "esp", "castellano", "latino"],
        DiscoverAudioLanguage::French => &["french", "fre", "fra", "truefrench"],
        DiscoverAudioLanguage::German => &["german", "ger", "deu", "deutsch"],
        DiscoverAudioLanguage::Japanese => &["japanese", "jpn", "jap"],
        DiscoverAudioLanguage::Korean => &["korean", "kor"],
        DiscoverAudioLanguage::Chinese => &["chinese", "chi", "zho", "mandarin", "cantonese"],
        DiscoverAudioLanguage::Russian => &["russian", "rus"],
        DiscoverAudioLanguage::Portuguese => &["portuguese", "por", "ptbr"],
        DiscoverAudioLanguage::Arabic => &["arabic", "ara"],
        DiscoverAudioLanguage::Tamil => &["tamil", "tam"],
        DiscoverAudioLanguage::Telugu => &["telugu", "tel"],
    }
}

/// Detect audio languages from release-title metadata. Language names and
/// short codes count; subtitle markers such as SUBBED/ESUB/HARDSUB do not.
pub fn detect_audio_languages(text: &str) -> Vec<DiscoverAudioLanguage> {
    let tokens = split_release_tokens(text);
    let mut languages = Vec::new();
    for language in DiscoverAudioLanguage::ALL.iter().copied() {
        if language == DiscoverAudioLanguage::Any {
            continue;
        }
        if tokens
            .iter()
            .any(|token| language_aliases(language).contains(&token.as_str()))
        {
            languages.push(language);
        }
    }
    languages
}

fn entry_matches_audio_language(entry: &DiscoverEntry, language: DiscoverAudioLanguage) -> bool {
    if language == DiscoverAudioLanguage::Any {
        return true;
    }
    let mut texts: Vec<&str> = vec![entry.result.name.as_str()];
    if let Some(inspection) = entry.inspection.inspection() {
        for video in &inspection.videos {
            texts.push(video.relative_path.as_str());
        }
    }
    texts
        .into_iter()
        .any(|text| detect_audio_languages(text).contains(&language))
}

#[derive(Clone, Debug)]
pub struct DiscoverEntry {
    /// Position in the raw results list (stable for debug ids).
    pub index: usize,
    pub result: SearchResult,
    pub inspection: ResultInspection,
    pub provider_count: usize,
    pub poster: Option<PathBuf>,
    /// How many results (including this one) look like the same release under
    /// different infohashes. `1` means no likely duplicate.
    pub same_content: usize,
}

#[derive(Clone, Debug, Default)]
pub struct DiscoverSummary {
    pub entries: Vec<DiscoverEntry>,
    /// Confirmed torrents with video (after dedupe, before the category filter).
    pub confirmed: usize,
    /// Results currently being inspected.
    pub checking: usize,
    /// Results confirmed to contain no supported video.
    pub no_video: usize,
    /// Results whose metadata could not be resolved.
    pub unavailable: usize,
    /// Adult results hidden because the setting is off.
    pub hidden_adult: usize,
    /// Results beyond the inspection budget (not checked yet).
    pub deferred: usize,
}

/// Score one entry for the Recommended sort: title closeness to the query,
/// confirmed-video status, quality markers, seeders/leechers, provider source
/// count and a sensible file-size band.
fn recommended_score(entry: &DiscoverEntry, query: &str) -> f64 {
    recommended_score_at(entry, query, now_unix())
}

fn recommended_score_at(entry: &DiscoverEntry, query: &str, now: i64) -> f64 {
    let name = entry
        .inspection
        .inspection()
        .and_then(|inspection| inspection.classification.title.clone())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| entry.result.name.clone());

    let inspection_rank = match entry.inspection {
        ResultInspection::Confirmed(_) => 20.0,
        ResultInspection::Pending | ResultInspection::Resolving => 0.0,
        ResultInspection::NoVideo(_)
        | ResultInspection::Unavailable(_)
        | ResultInspection::Deferred => -25.0,
    };

    let size_bytes = entry
        .inspection
        .inspection()
        .map(|inspection| inspection.total_size as i64)
        .filter(|size| *size > 0)
        .unwrap_or(entry.result.size_bytes);

    inspection_rank
        + title_closeness_score(query, &name)
        + quality_score(&name)
        + seeders_score(entry.result.seeds)
        + leechers_score(entry.result.leech)
        + sources_score(entry.provider_count)
        + size_suitability_score(size_bytes)
        + age_score(entry.result.pub_date, now)
        - release_quality_penalty(&name)
}

fn title_closeness_score(query: &str, name: &str) -> f64 {
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| token.len() > 1)
        .map(|token| token.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return 0.0;
    }
    let name = name.to_lowercase();
    let matched = tokens.iter().filter(|token| name.contains(*token)).count();
    (matched as f64 / tokens.len() as f64) * 40.0
}

fn title_tokens(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

fn quality_score(name: &str) -> f64 {
    let name = name.to_lowercase();
    let tokens = title_tokens(&name);
    let has = |marker: &str| tokens.iter().any(|token| token == marker);
    let mut score: f64 = 0.0;
    for (marker, points) in [
        ("2160p", 10.0),
        ("4k", 8.0),
        ("1080p", 7.0),
        ("720p", 3.0),
        ("bluray", 4.0),
        ("webrip", 2.0),
        ("hevc", 2.0),
        ("x265", 2.0),
        ("10bit", 1.0),
    ] {
        if has(marker) {
            score += points;
        }
    }
    if has("web") && has("dl") || name.contains("web-dl") {
        score += 3.0;
    }
    // `HDR` must be its own token/prefix: `HDRip` is not an HDR release.
    if tokens
        .iter()
        .any(|token| token == "hdr" || token.starts_with("hdr10"))
    {
        score += 3.0;
    }
    score.min(20.0)
}

/// Confidence-damaging release types (camera/telecine/hall prints) must not
/// outrank clean WEB/Blu-ray rips just because they have many seeders.
fn release_quality_penalty(name: &str) -> f64 {
    let tokens = title_tokens(name);
    let has = |marker: &str| tokens.iter().any(|token| token == marker);
    let mut penalty: f64 = 0.0;
    if has("cam") || has("camrip") || has("hdcam") {
        penalty += 35.0;
    }
    if has("ts")
        || has("hdts")
        || has("hdtd")
        || has("tc")
        || has("hdtc")
        || has("telesync")
        || has("telecine")
    {
        penalty += 35.0;
    }
    if has("hallprint")
        || tokens
            .windows(2)
            .any(|pair| pair == ["hall", "print"] || pair == ["hall", "prints"])
    {
        penalty += 30.0;
    }
    penalty.min(40.0)
}

fn seeders_score(seeds: i64) -> f64 {
    ((seeds.max(0) as f64 + 1.0).ln() * 5.0).min(18.0)
}

fn leechers_score(leech: i64) -> f64 {
    ((leech.max(0) as f64 + 1.0).ln() * 1.5).min(5.0)
}

fn sources_score(provider_count: usize) -> f64 {
    (provider_count.saturating_sub(1) as f64 * 4.0).min(12.0)
}

fn size_suitability_score(bytes: i64) -> f64 {
    if bytes <= 0 {
        return 0.0;
    }
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb < 0.1 {
        -6.0
    } else if gb < 0.5 {
        0.0
    } else if gb <= 4.0 {
        8.0
    } else if gb <= 12.0 {
        10.0
    } else if gb <= 25.0 {
        6.0
    } else {
        2.0
    }
}

/// Freshness bonus: newer uploads get a small boost (max 8 points) that
/// decays over roughly two weeks, so age helps without overpowering title
/// match and quality.
fn age_score(pub_date: Option<i64>, now: i64) -> f64 {
    let Some(published) = pub_date.filter(|date| *date > 0) else {
        return 0.0;
    };
    let age_days = ((now - published).max(0) as f64) / 86_400.0;
    8.0 * (-age_days / 14.0).exp()
}

/// Organize search results into the Discover view.
///
/// `poster_lookup(info_hash)` returns a cached poster path when artwork for
/// that torrent is already available locally.
pub fn organize_results(
    results: &[SearchResult],
    inspections: &HashMap<String, ResultInspection>,
    filters: &DiscoverFilters,
    poster_lookup: impl Fn(&str) -> Option<PathBuf>,
) -> DiscoverSummary {
    // 1. Attach inspection state.
    let mut entries: Vec<DiscoverEntry> = Vec::new();
    for (index, result) in results.iter().enumerate() {
        let key = result_key(result);
        let inspection = inspections
            .get(&key)
            .cloned()
            .unwrap_or(ResultInspection::Pending);
        entries.push(DiscoverEntry {
            index,
            result: result.clone(),
            inspection,
            provider_count: 1 + result.extra_sources.len(),
            poster: None,
            same_content: 1,
        });
    }

    // 2. Deduplicate inspected results by infohash: a magnet and a torrent-file
    // result can point at the same torrent, and providers often return the same
    // release twice. Results that could not be inspected have no infohash, so
    // they stay as they are.
    let mut confirmed_pos: HashMap<String, usize> = HashMap::new();
    let mut seen = 0;
    while seen < entries.len() {
        let infohash = match &entries[seen].inspection {
            ResultInspection::Confirmed(inspection) | ResultInspection::NoVideo(inspection) => {
                Some(inspection.info_hash.clone())
            }
            _ => None,
        };
        if let Some(hash) = infohash.clone()
            && let Some(&existing_index) = confirmed_pos.get(&hash)
        {
            let merged = entries.remove(seen);
            let existing = &mut entries[existing_index];
            existing.provider_count += merged.provider_count;
            let mut add_sources = merged.result.sources();
            for source in add_sources.drain(..) {
                if source.link != existing.result.link
                    && !existing
                        .result
                        .extra_sources
                        .iter()
                        .any(|e| e.link == source.link)
                {
                    existing.result.extra_sources.push(source);
                }
            }
            if merged.result.seeds > existing.result.seeds {
                let previous = std::mem::replace(&mut existing.result, merged.result);
                existing.index = merged.index;
                existing
                    .result
                    .extra_sources
                    .push(crate::search::DuplicateSource {
                        engine: previous.engine,
                        engine_name: previous.engine_name,
                        link: previous.link,
                        seeds: previous.seeds,
                        leech: previous.leech,
                    });
            }
            continue;
        }
        if let Some(hash) = infohash {
            confirmed_pos.insert(hash, seen);
        }
        seen += 1;
    }

    // 2b. Flag likely duplicates: a different infohash for the same release
    // (re-uploaded) is never merged, but the card warns about it.
    {
        let mut by_content: HashMap<String, Vec<usize>> = HashMap::new();
        for (position, entry) in entries.iter().enumerate() {
            let Some(inspection) = entry.inspection.inspection() else {
                continue;
            };
            if let Some(key) = inspection.content_key() {
                by_content.entry(key).or_default().push(position);
            }
        }
        for positions in by_content.values() {
            if positions.len() < 2 {
                continue;
            }
            for position in positions {
                entries[*position].same_content = positions.len();
            }
        }
    }

    // 3. Counters, adult visibility, provider filter and video-only filtering.
    let mut summary = DiscoverSummary::default();
    let mut kept: Vec<DiscoverEntry> = Vec::new();
    for mut entry in entries {
        // Confirmed results use the deterministic inspection classifier;
        // pending/resolving results fall back to the same conservative adult
        // tokens on the title so explicit Adult/NSFW rows are never shown
        // while their metadata is still being resolved.
        let classified_adult = entry
            .inspection
            .inspection()
            .is_some_and(|inspection| inspection.classification.is_adult());
        let title_adult = entry.inspection.inspection().is_none()
            && crate::media::classify::text_looks_adult(&entry.result.name);
        if (classified_adult || title_adult) && !filters.show_adult {
            summary.hidden_adult += 1;
            continue;
        }
        if let Some(engine) = &filters.engine
            && &entry.result.engine != engine
            && !entry
                .result
                .extra_sources
                .iter()
                .any(|s| &s.engine == engine)
        {
            continue;
        }
        match &entry.inspection {
            ResultInspection::Confirmed(inspection) => {
                summary.confirmed += 1;
                entry.poster = poster_lookup(&inspection.info_hash);
            }
            ResultInspection::Pending | ResultInspection::Resolving => summary.checking += 1,
            ResultInspection::NoVideo(_) => summary.no_video += 1,
            ResultInspection::Unavailable(_) => summary.unavailable += 1,
            ResultInspection::Deferred => summary.deferred += 1,
        }
        if !filters.show_all {
            match &entry.inspection {
                ResultInspection::Confirmed(_)
                | ResultInspection::Pending
                | ResultInspection::Resolving => {}
                _ => continue,
            }
        }
        if filters.content_category != "all" {
            if filters.content_category == "adult" && !filters.show_adult {
                continue;
            }
            let matches = match &entry.inspection {
                ResultInspection::Confirmed(inspection) => {
                    inspection.classification.primary_category.as_str() == filters.content_category
                }
                _ => false,
            };
            if !matches {
                continue;
            }
        }
        if !entry_matches_audio_language(&entry, filters.audio_language) {
            continue;
        }
        if filters.min_seeders > 0 && entry.result.seeds < filters.min_seeders {
            continue;
        }
        if filters.size_filter != DiscoverSizeFilter::Any {
            let bytes = entry
                .inspection
                .inspection()
                .map(|inspection| inspection.total_size as i64)
                .filter(|size| *size > 0)
                .unwrap_or(entry.result.size_bytes);
            if !filters.size_filter.matches(bytes) {
                continue;
            }
        }
        kept.push(entry);
    }

    // 4. Sort. Relevance keeps the plugin result order.
    match filters.sort {
        SearchSort::Recommended => kept.sort_by(|a, b| {
            let score = |entry: &DiscoverEntry| recommended_score(entry, &filters.query);
            score(b)
                .partial_cmp(&score(a))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.index.cmp(&b.index))
        }),
        SearchSort::Relevance => kept.sort_by_key(|entry| entry.index),
        // Confirmed video results stay on top of the default view (ordered by
        // seeds inside the group) so newly arrived unchecked results never push
        // already checked videos down. Checking results come next; checked
        // non-video/unavailable/deferred rows sink below when shown.
        SearchSort::Seeds => kept.sort_by(|a, b| {
            fn rank(entry: &DiscoverEntry) -> u8 {
                match entry.inspection {
                    ResultInspection::Confirmed(_) => 0,
                    ResultInspection::Pending | ResultInspection::Resolving => 1,
                    ResultInspection::NoVideo(_)
                    | ResultInspection::Unavailable(_)
                    | ResultInspection::Deferred => 2,
                }
            }
            rank(a)
                .cmp(&rank(b))
                .then_with(|| b.result.seeds.cmp(&a.result.seeds))
                .then_with(|| a.index.cmp(&b.index))
        }),
        SearchSort::Size => kept.sort_by(|a, b| {
            let size = |entry: &DiscoverEntry| {
                entry
                    .inspection
                    .inspection()
                    .map(|inspection| inspection.total_size as i64)
                    .filter(|size| *size > 0)
                    .unwrap_or(entry.result.size_bytes)
            };
            size(b).cmp(&size(a)).then_with(|| a.index.cmp(&b.index))
        }),
        SearchSort::Date => kept.sort_by(|a, b| {
            b.result
                .pub_date
                .unwrap_or(0)
                .cmp(&a.result.pub_date.unwrap_or(0))
                .then_with(|| a.index.cmp(&b.index))
        }),
        SearchSort::Title => kept.sort_by(|a, b| {
            let title = |entry: &DiscoverEntry| {
                entry
                    .inspection
                    .inspection()
                    .and_then(|inspection| inspection.classification.title.clone())
                    .unwrap_or_else(|| entry.result.name.clone())
                    .to_ascii_lowercase()
            };
            title(a).cmp(&title(b)).then_with(|| a.index.cmp(&b.index))
        }),
    }
    summary.entries = kept;
    summary
}

/// Content category chips shown on Discover, in display order. Adult is only
/// included when the setting is on.
pub fn content_categories(show_adult: bool) -> Vec<(&'static str, &'static str)> {
    let mut out = vec![("all", "All Videos")];
    for category in [
        VideoCategory::Movie,
        VideoCategory::TvShow,
        VideoCategory::Anime,
        VideoCategory::MusicVideo,
        VideoCategory::Concert,
        VideoCategory::Sports,
        VideoCategory::Documentary,
        VideoCategory::Educational,
    ] {
        out.push((category.as_str(), category.label()));
    }
    if show_adult {
        out.push((VideoCategory::Adult.as_str(), VideoCategory::Adult.label()));
    }
    out.push((VideoCategory::Other.as_str(), "Other"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::ResultInspection;
    use crate::media::MediaFile;
    use crate::media::inspect::Inspection;
    use crate::media::kinds::MediaRules;
    use crate::search::results::parse_result_line;
    use std::sync::Arc;

    fn result(line: &str, engine: &str) -> SearchResult {
        let mut result = parse_result_line(line, engine, engine).unwrap();
        result.extra_sources.clear();
        result
    }

    fn inspection(hash: &str, name: &str, paths: &[&str]) -> Arc<Inspection> {
        let files: Vec<MediaFile> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| MediaFile::new(i, *p, 1000))
            .collect();
        Arc::new(Inspection::from_files(
            hash,
            name,
            &files,
            &MediaRules::default(),
        ))
    }

    #[test]
    fn keeps_only_confirmed_video_results_by_default() {
        let results = vec![
            result(
                "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa|Movie.2020.1080p|-1|50|1|u||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb|Linux.ISO|-1|90|1|u||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:cccccccccccccccccccccccccccccccccccccccc|Unknown.Thing|-1|10|1|u||-1",
                "e1",
            ),
        ];
        let mut inspections = HashMap::new();
        let a = inspection(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "Movie.2020.1080p",
            &["Movie.2020.1080p.mkv", "Movie.en.srt"],
        );
        let b = inspection(
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "Linux.ISO",
            &["Linux.ISO"],
        );
        inspections.insert(
            "btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            ResultInspection::Confirmed(a),
        );
        inspections.insert(
            "btih:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            ResultInspection::NoVideo(b),
        );
        inspections.insert(
            "btih:cccccccccccccccccccccccccccccccccccccccc".into(),
            ResultInspection::Unavailable("timeout".into()),
        );
        let summary = organize_results(&results, &inspections, &DiscoverFilters::default(), |_| {
            None
        });
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.confirmed, 1);
        assert_eq!(summary.no_video, 1);
        assert_eq!(summary.unavailable, 1);
        assert!(summary.entries[0].inspection.is_confirmed());
        // Subtitle availability is carried by the inspection, not guessed.
        let confirmed = summary.entries[0].inspection.inspection().unwrap();
        assert_eq!(confirmed.subtitle_languages(), vec!["en"]);
    }

    #[test]
    fn deduplicates_by_infohash_and_preserves_providers() {
        let hex = "dddddddddddddddddddddddddddddddddddddddd";
        let magnet = result(
            &format!("magnet:?xt=urn:btih:{hex}|Movie.2020.1080p|-1|50|1|u||-1"),
            "e1",
        );
        let mut other = result(
            &format!("magnet:?xt=urn:btih:{hex}|Movie.2020.1080p|-1|80|1|u||-1"),
            "e2",
        );
        other.extra_sources.clear();
        let unrelated = result(
            "magnet:?xt=urn:btih:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee|Other.2021.1080p|-1|5|1|u||-1",
            "e1",
        );
        let mut inspections = HashMap::new();
        inspections.insert(
            format!("btih:{hex}"),
            ResultInspection::Confirmed(inspection(
                hex,
                "Movie.2020.1080p",
                &["Movie.2020.1080p.mkv"],
            )),
        );
        let summary = organize_results(
            &[magnet, other, unrelated],
            &inspections,
            &DiscoverFilters::default(),
            |_| None,
        );
        // Same infohash collapses to one entry listing both providers; the
        // unrelated title with a different infohash stays separate.
        assert_eq!(summary.entries.len(), 2);
        let merged = summary
            .entries
            .iter()
            .find(|e| e.inspection.is_confirmed())
            .unwrap();
        assert_eq!(merged.provider_count, 2);
        let sources = merged.result.sources();
        let engines: Vec<&str> = sources.iter().map(|s| s.engine.as_str()).collect();
        assert!(engines.contains(&"e1") && engines.contains(&"e2"));
    }

    #[test]
    fn duplicates_without_video_are_merged_by_infohash_too() {
        let hex = "ffffffffffffffffffffffffffffffffffffffff";
        let link = format!("magnet:?xt=urn:btih:{hex}|Linux.ISO|-1|50|1|u||-1");
        let first = result(&link, "e1");
        let mut second = result(&link, "e2");
        second.seeds = 90;
        let mut inspections = HashMap::new();
        inspections.insert(
            format!("btih:{hex}"),
            ResultInspection::NoVideo(inspection(hex, "Linux.ISO", &["Linux.ISO"])),
        );
        let filters = DiscoverFilters {
            sort: SearchSort::Seeds,
            show_all: true,
            ..Default::default()
        };
        let summary = organize_results(&[first, second], &inspections, &filters, |_| None);
        assert_eq!(
            summary.entries.len(),
            1,
            "the same torrent from two providers is one row, even without video"
        );
        assert_eq!(summary.no_video, 1);
        let merged = &summary.entries[0];
        assert_eq!(merged.provider_count, 2);
        let sources = merged.result.sources();
        let engines: Vec<&str> = sources
            .iter()
            .map(|source| source.engine.as_str())
            .collect();
        assert!(engines.contains(&"e1") && engines.contains(&"e2"));
        assert_eq!(merged.result.seeds, 90, "the better-seeded provider wins");
    }

    #[test]
    fn warns_about_the_same_release_under_another_infohash() {
        let first_hash = "1111111111111111111111111111111111111111";
        let second_hash = "2222222222222222222222222222222222222222";
        let results = vec![
            result(
                &format!("magnet:?xt=urn:btih:{first_hash}|Movie.2020.1080p|-1|50|1|u||-1"),
                "e1",
            ),
            result(
                &format!("magnet:?xt=urn:btih:{second_hash}|Movie.2020.1080p|-1|40|1|u||-1"),
                "e2",
            ),
        ];
        let mut inspections = HashMap::new();
        inspections.insert(
            format!("btih:{first_hash}"),
            ResultInspection::Confirmed(inspection(
                first_hash,
                "Movie.2020.1080p",
                &["Movie.2020.1080p.mkv"],
            )),
        );
        inspections.insert(
            format!("btih:{second_hash}"),
            ResultInspection::Confirmed(inspection(
                second_hash,
                "Movie.2020.1080p",
                &["Movie.2020.1080p.mkv"],
            )),
        );
        let summary = organize_results(&results, &inspections, &DiscoverFilters::default(), |_| {
            None
        });
        assert_eq!(
            summary.entries.len(),
            2,
            "different infohashes stay separate results"
        );
        assert!(
            summary.entries.iter().all(|entry| entry.same_content == 2),
            "both rows know they look like the same release"
        );

        // A different size means different content, so no warning.
        inspections.insert(
            format!("btih:{second_hash}"),
            ResultInspection::Confirmed(inspection(
                second_hash,
                "Movie.2020.720p",
                &["Movie.2020.720p.mkv", "sample.mkv"],
            )),
        );
        let summary = organize_results(&results, &inspections, &DiscoverFilters::default(), |_| {
            None
        });
        assert!(
            summary.entries.iter().all(|entry| entry.same_content == 1),
            "a different release is not flagged"
        );
    }

    #[test]
    fn organizes_by_content_category_and_adult_setting() {
        let mut inspections = HashMap::new();
        let movie = result(
            "magnet:?xt=urn:btih:1111111111111111111111111111111111111111|The.Movie.2020.1080p|-1|20|1|u||-1",
            "e1",
        );
        let series = result(
            "magnet:?xt=urn:btih:2222222222222222222222222222222222222222|My.Show.S01E01.1080p|-1|30|1|u||-1",
            "e1",
        );
        let anime = result(
            "magnet:?xt=urn:btih:3333333333333333333333333333333333333333|[SubsPlease] Anime - 01 (1080p)|-1|40|1|u||-1",
            "e1",
        );
        let adult = result(
            "magnet:?xt=urn:btih:4444444444444444444444444444444444444444|Studio.XXX.Compilation.1080p|-1|60|1|u||-1",
            "e1",
        );
        inspections.insert(
            "btih:1111111111111111111111111111111111111111".into(),
            ResultInspection::Confirmed(inspection(
                "1111111111111111111111111111111111111111",
                "The.Movie.2020.1080p",
                &["The.Movie.2020.1080p.mkv"],
            )),
        );
        inspections.insert(
            "btih:2222222222222222222222222222222222222222".into(),
            ResultInspection::Confirmed(inspection(
                "2222222222222222222222222222222222222222",
                "My.Show.S01E01.1080p",
                &["My.Show.S01E01.1080p.mkv"],
            )),
        );
        inspections.insert(
            "btih:3333333333333333333333333333333333333333".into(),
            ResultInspection::Confirmed(inspection(
                "3333333333333333333333333333333333333333",
                "[SubsPlease] Anime - 01 (1080p)",
                &["[SubsPlease] Anime - 01 (1080p).mkv"],
            )),
        );
        inspections.insert(
            "btih:4444444444444444444444444444444444444444".into(),
            ResultInspection::Confirmed(inspection(
                "4444444444444444444444444444444444444444",
                "Studio.XXX.Compilation.1080p",
                &["Studio.XXX.Compilation.1080p.mkv"],
            )),
        );
        let all = [movie, series, anime, adult];

        // Default: adult hidden, all three others shown.
        let summary = organize_results(&all, &inspections, &DiscoverFilters::default(), |_| None);
        assert_eq!(summary.entries.len(), 3);
        assert_eq!(summary.hidden_adult, 1);

        // Adult enabled: shows up, and its category chip exists.
        let enabled = DiscoverFilters {
            show_adult: true,
            ..Default::default()
        };
        let summary = organize_results(&all, &inspections, &enabled, |_| None);
        assert_eq!(summary.entries.len(), 4);
        assert!(
            content_categories(true)
                .iter()
                .any(|(id, _)| *id == "adult")
        );
        assert!(
            !content_categories(false)
                .iter()
                .any(|(id, _)| *id == "adult")
        );

        // Category filters.
        let movies = DiscoverFilters {
            content_category: "movie".into(),
            ..Default::default()
        };
        let summary = organize_results(&all, &inspections, &movies, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.engine, "e1");
        let tv = DiscoverFilters {
            content_category: "tv_show".into(),
            ..Default::default()
        };
        assert_eq!(
            organize_results(&all, &inspections, &tv, |_| None)
                .entries
                .len(),
            1
        );
        let anime_filter = DiscoverFilters {
            content_category: "anime".into(),
            ..Default::default()
        };
        assert_eq!(
            organize_results(&all, &inspections, &anime_filter, |_| None)
                .entries
                .len(),
            1
        );
    }

    #[test]
    fn respects_user_correction_sorting_and_provider_filter() {
        let mut inspections = HashMap::new();
        let a = result(
            "magnet:?xt=urn:btih:5555555555555555555555555555555555555555|Some.Clip|-1|10|1|e1||-1",
            "e1",
        );
        let b = result(
            "magnet:?xt=urn:btih:6666666666666666666666666666666666666666|Movie.2020.1080p|-1|40|1|e2||-1",
            "e2",
        );
        // Unknown by filename, but user corrected to Documentary.
        let mut corrected = (*inspection(
            "5555555555555555555555555555555555555555",
            "Some.Clip",
            &["Some.Clip.mkv"],
        ))
        .clone();
        let mut item = crate::media::model::MediaItem::from_inspection(&corrected, "t").remove(0);
        item.apply_user_category(VideoCategory::Documentary);
        corrected.classification.primary_category = item.category;
        inspections.insert(
            "btih:5555555555555555555555555555555555555555".into(),
            ResultInspection::Confirmed(Arc::new(corrected)),
        );
        inspections.insert(
            "btih:6666666666666666666666666666666666666666".into(),
            ResultInspection::Confirmed(inspection(
                "6666666666666666666666666666666666666666",
                "Movie.2020.1080p",
                &["Movie.2020.1080p.mkv"],
            )),
        );

        let docs = DiscoverFilters {
            content_category: "documentary".into(),
            ..Default::default()
        };
        let summary = organize_results(&[a.clone(), b.clone()], &inspections, &docs, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.seeds, 10);

        let e2_only = DiscoverFilters {
            engine: Some("e2".into()),
            ..Default::default()
        };
        let summary = organize_results(&[a.clone(), b.clone()], &inspections, &e2_only, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.seeds, 40);

        let by_size = DiscoverFilters {
            sort: SearchSort::Size,
            ..Default::default()
        };
        let summary = organize_results(&[a, b], &inspections, &by_size, |_| None);
        assert_eq!(summary.entries.len(), 2);
    }

    #[test]
    fn hides_obvious_adult_titles_while_pending() {
        let results = vec![
            result(
                "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567|PublicAgent%20XXX%201080p|-1|5|1|u||-1",
                "aio_free",
            ),
            result(
                "magnet:?xt=urn:btih:abcdef0123456789abcdef0123456789abcdef01|The%20Night%20Agent%20S03E01|-1|5|1|u||-1",
                "aio_free",
            ),
        ];
        let mut filters = DiscoverFilters {
            sort: SearchSort::Relevance,
            ..Default::default()
        };
        let summary = organize_results(&results, &HashMap::new(), &filters, |_| None);
        assert_eq!(summary.hidden_adult, 1);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.name, "The Night Agent S03E01");
        filters.show_adult = true;
        let summary = organize_results(&results, &HashMap::new(), &filters, |_| None);
        assert_eq!(summary.hidden_adult, 0);
        assert_eq!(summary.entries.len(), 2);
    }
    #[test]
    fn applies_minimum_seeders_and_file_size_filters() {
        let small = result(
            "magnet:?xt=urn:btih:7777777777777777777777777777777777777777|Small.720p|104857600|5|1|e1||-1",
            "e1",
        );
        let big = result(
            "magnet:?xt=urn:btih:8888888888888888888888888888888888888888|Big.1080p|3221225472|40|2|e1||-1",
            "e1",
        );
        let results = vec![small, big];
        let inspections = HashMap::new();
        let seeds = DiscoverFilters {
            min_seeders: 10,
            show_all: true,
            ..Default::default()
        };
        let summary = organize_results(&results, &inspections, &seeds, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.seeds, 40);

        let under = DiscoverFilters {
            size_filter: DiscoverSizeFilter::Under500Mb,
            show_all: true,
            ..Default::default()
        };
        let summary = organize_results(&results, &inspections, &under, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.seeds, 5);

        let large = DiscoverFilters {
            size_filter: DiscoverSizeFilter::From2GbTo10Gb,
            show_all: true,
            ..Default::default()
        };
        let summary = organize_results(&results, &inspections, &large, |_| None);
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].result.seeds, 40);

        // Specific size ranges exclude results with unknown (-1) size.
        let unknown = result(
            "magnet:?xt=urn:btih:9999999999999999999999999999999999999999|Unknown|-1|50|1|e1||-1",
            "e1",
        );
        let summary = organize_results(
            &[unknown],
            &HashMap::new(),
            &DiscoverFilters {
                size_filter: DiscoverSizeFilter::Under500Mb,
                show_all: true,
                ..Default::default()
            },
            |_| None,
        );
        assert!(summary.entries.is_empty());
    }

    #[test]
    fn detects_audio_languages_and_ignores_subtitle_only_markers() {
        assert_eq!(
            detect_audio_languages("Movie.2024.1080p.Hindi.English.WEB-DL"),
            vec![DiscoverAudioLanguage::English, DiscoverAudioLanguage::Hindi]
        );
        assert_eq!(
            detect_audio_languages("Movie.Hindi.1080p"),
            vec![DiscoverAudioLanguage::Hindi]
        );
        assert!(
            detect_audio_languages("Movie.2024.1080p.ENGSUB.ESUB").is_empty(),
            "subtitle-only markers are not audio languages"
        );
        assert!(
            detect_audio_languages("Movie.2024.FRENCH.GERMAN")
                .contains(&DiscoverAudioLanguage::French)
        );
    }

    #[test]
    fn filters_results_by_audio_language() {
        let results = vec![
            result(
                "magnet:?xt=urn:btih:1111111111111111111111111111111111111111|Movie.Hindi.1080p|-1|50|1|u||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:2222222222222222222222222222222222222222|Movie.French.1080p|-1|50|1|u||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:3333333333333333333333333333333333333333|Movie.English.1080p|-1|50|1|u||-1",
                "e1",
            ),
        ];
        let summary = organize_results(
            &results,
            &HashMap::new(),
            &DiscoverFilters {
                audio_language: DiscoverAudioLanguage::Hindi,
                show_all: true,
                ..Default::default()
            },
            |_| None,
        );
        assert_eq!(summary.entries.len(), 1);
        assert!(summary.entries[0].result.name.contains("Hindi"));
    }

    #[test]
    fn default_seeds_sort_keeps_confirmed_video_results_on_top() {
        let confirmed_low = result(
            "magnet:?xt=urn:btih:1010101010101010101010101010101010101010|Movie.Low.2020.1080p|-1|10|1|e1||-1",
            "e1",
        );
        let pending_high = result(
            "magnet:?xt=urn:btih:2020202020202020202020202020202020202020|Pending.High.2020.1080p|-1|500|1|e1||-1",
            "e1",
        );
        let confirmed_mid = result(
            "magnet:?xt=urn:btih:3030303030303030303030303030303030303030|Movie.Mid.2020.1080p|-1|40|1|e1||-1",
            "e1",
        );
        let pending_mid = result(
            "magnet:?xt=urn:btih:4040404040404040404040404040404040404040|Pending.Mid.2020.1080p|-1|200|1|e1||-1",
            "e1",
        );
        let mut inspections = HashMap::new();
        inspections.insert(
            "btih:1010101010101010101010101010101010101010".into(),
            ResultInspection::Confirmed(inspection(
                "1010101010101010101010101010101010101010",
                "Movie.Low.2020.1080p",
                &["Movie.Low.2020.1080p.mkv"],
            )),
        );
        inspections.insert(
            "btih:3030303030303030303030303030303030303030".into(),
            ResultInspection::Confirmed(inspection(
                "3030303030303030303030303030303030303030",
                "Movie.Mid.2020.1080p",
                &["Movie.Mid.2020.1080p.mkv"],
            )),
        );
        let seeds_sort = DiscoverFilters {
            sort: SearchSort::Seeds,
            ..Default::default()
        };
        let summary = organize_results(
            &[confirmed_low, pending_high, confirmed_mid, pending_mid],
            &inspections,
            &seeds_sort,
            |_| None,
        );
        let names: Vec<&str> = summary
            .entries
            .iter()
            .map(|entry| entry.result.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "Movie.Mid.2020.1080p",
                "Movie.Low.2020.1080p",
                "Pending.High.2020.1080p",
                "Pending.Mid.2020.1080p"
            ]
        );

        // A newly arrived unchecked result with even more seeds still cannot
        // push confirmed videos down.
        let newcomer = result(
            "magnet:?xt=urn:btih:5050505050505050505050505050505050505050|Newcomer.2020.1080p|-1|900|1|e1||-1",
            "e1",
        );
        let mut results: Vec<SearchResult> = summary
            .entries
            .iter()
            .map(|entry| entry.result.clone())
            .collect();
        results.push(newcomer);
        let summary = organize_results(&results, &inspections, &seeds_sort, |_| None);
        assert_eq!(summary.entries[0].result.name, "Movie.Mid.2020.1080p");
        assert_eq!(summary.entries[1].result.name, "Movie.Low.2020.1080p");
        assert_eq!(summary.entries[2].result.name, "Newcomer.2020.1080p");

        // With show_all, checked non-video/unavailable rows sink below
        // checking results even when they have more seeds.
        inspections.insert(
            "btih:5050505050505050505050505050505050505050".into(),
            ResultInspection::Unavailable("timeout".into()),
        );
        let filters = DiscoverFilters {
            sort: SearchSort::Seeds,
            show_all: true,
            ..Default::default()
        };
        let summary = organize_results(&results, &inspections, &filters, |_| None);
        let names: Vec<&str> = summary
            .entries
            .iter()
            .map(|entry| entry.result.name.as_str())
            .collect();
        assert_eq!(names.len(), 5);
        assert_eq!(names[0], "Movie.Mid.2020.1080p");
        assert_eq!(names[1], "Movie.Low.2020.1080p");
        assert_eq!(names[2], "Pending.High.2020.1080p");
        assert_eq!(names[3], "Pending.Mid.2020.1080p");
        assert_eq!(names[4], "Newcomer.2020.1080p");
    }
    #[test]
    fn recommended_prefers_close_titles_with_healthy_sources() {
        let results = vec![
            result(
                "magnet:?xt=urn:btih:1010101010101010101010101010101010101010|Unrelated.Movie.2019.1080p|-1|900|10|e1||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:2020202020202020202020202020202020202020|Dune.2021.2160p.BluRay.x265|-1|120|30|e1||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:3030303030303030303030303030303030303030|Dune.2021.1080p.WEB-DL|-1|400|100|e1||-1",
                "e1",
            ),
        ];
        let filters = DiscoverFilters {
            sort: SearchSort::Recommended,
            query: "dune 2021".into(),
            ..Default::default()
        };
        let summary = organize_results(&results, &HashMap::new(), &filters, |_| None);
        let first = &summary.entries[0].result;
        assert!(
            first.name.starts_with("Dune.2021"),
            "title match must outrank an unrelated high-seed result: {}",
            first.name
        );
        assert_eq!(
            summary.entries.last().unwrap().result.name,
            "Unrelated.Movie.2019.1080p"
        );
        let dune: Vec<&SearchResult> = summary
            .entries
            .iter()
            .map(|entry| &entry.result)
            .filter(|r| r.name.starts_with("Dune.2021"))
            .collect();
        assert_eq!(
            dune[0].name, "Dune.2021.2160p.BluRay.x265",
            "within the same title, quality and seeders should pick the better release"
        );
    }

    #[test]
    fn recommended_keeps_confirmed_videos_above_unchecked_rows() {
        let pending = result(
            "magnet:?xt=urn:btih:4040404040404040404040404040404040404040|Dune.2021.2160p|-1|5000|100|e1||-1",
            "e1",
        );
        let confirmed = result(
            "magnet:?xt=urn:btih:4141414141414141414141414141414141414141|Dune.2021.1080p|-1|80|20|e1||-1",
            "e1",
        );
        let inspections = HashMap::from([(
            "btih:4141414141414141414141414141414141414141".to_string(),
            ResultInspection::Confirmed(inspection(
                "4141414141414141414141414141414141414141",
                "Dune.2021.1080p",
                &["Dune.2021.1080p.mkv"],
            )),
        )]);
        let filters = DiscoverFilters {
            sort: SearchSort::Recommended,
            query: "dune".into(),
            ..Default::default()
        };
        let summary = organize_results(&[pending, confirmed], &inspections, &filters, |_| None);
        assert_eq!(summary.entries[0].result.name, "Dune.2021.1080p");
    }
    #[test]
    fn cam_and_hall_print_releases_are_penalized_below_clean_rips() {
        let results = vec![
            result(
                "magnet:?xt=urn:btih:6060606060606060606060606060606060606060|Avengers.Doomsday.2026.1080p.CAM.EN-OnlyFlix|-1|4480|1904|e1||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:6161616161616161616161616161616161616161|Movie.2026.HDTS.Hall.Print.1080p|-1|9000|2000|e1||-1",
                "e1",
            ),
            result(
                "magnet:?xt=urn:btih:6262626262626262626262626262626262626262|Clean.Movie.2026.1080p.WEB-DL.x265|-1|50|10|e1||-1",
                "e1",
            ),
        ];
        let filters = DiscoverFilters {
            sort: SearchSort::Recommended,
            query: "movie 2026".into(),
            ..Default::default()
        };
        let summary = organize_results(&results, &HashMap::new(), &filters, |_| None);
        let names: Vec<&str> = summary
            .entries
            .iter()
            .map(|entry| entry.result.name.as_str())
            .collect();
        assert!(
            names[0].starts_with("Clean.Movie.2026"),
            "clean rip outranks CAM/HDTS: {names:?}"
        );
        assert!(names[1].contains("HDTS") || names[1].contains("CAM"));
        assert!(!recommended_score(&summary.entries[0], "movie 2026").is_nan());
    }

    #[test]
    fn hdrip_does_not_get_an_hdr_bonus() {
        let plain = result(
            "magnet:?xt=urn:btih:7070707070707070707070707070707070707070|Movie.2026.1080p.HDRip.HDTS|-1|100|10|e1||-1",
            "e1",
        );
        let summary = organize_results(
            &[plain],
            &HashMap::new(),
            &DiscoverFilters {
                sort: SearchSort::Recommended,
                query: "movie 2026".into(),
                ..Default::default()
            },
            |_| None,
        );
        let entry = &summary.entries[0];
        assert_eq!(
            quality_score(&entry.result.name),
            7.0,
            "1080p only, no HDR bonus"
        );
        assert!(release_quality_penalty(&entry.result.name) > 0.0);
    }
    #[test]
    fn recommended_gives_newer_uploads_a_freshness_bonus() {
        let now = 1_800_000_000;
        let make = |hash: &str, date: Option<i64>| {
            let mut r = result(
                &format!(
                    "magnet:?xt=urn:btih:{hash}|Movie.2026.1080p.WEBRip.x264|-1|100|10|e1||-1"
                ),
                "e1",
            );
            r.pub_date = date;
            DiscoverEntry {
                index: 0,
                result: r,
                inspection: ResultInspection::Pending,
                provider_count: 1,
                poster: None,
                same_content: 1,
            }
        };
        let fresh = make("8080808080808080808080808080808080808080", Some(now - 3600));
        let old = make(
            "8181818181818181818181818181818181818181",
            Some(now - 60 * 86_400),
        );
        let unknown = make("8282828282828282828282828282828282828282", None);
        let fresh_score = recommended_score_at(&fresh, "movie 2026", now);
        let old_score = recommended_score_at(&old, "movie 2026", now);
        let unknown_score = recommended_score_at(&unknown, "movie 2026", now);
        assert!(fresh_score > old_score, "{fresh_score} vs {old_score}");
        assert!(fresh_score > unknown_score);
        assert!((fresh_score - old_score) <= 8.0);
        assert!(age_score(Some(now), now) <= 8.0);
        assert_eq!(age_score(None, now), 0.0);
    }
}
