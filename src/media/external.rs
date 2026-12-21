//! External metadata parsing and matching (TMDB-compatible and OMDb).
//!
//! Pure response parsing and confidence scoring; the HTTP, caching and quota
//! handling lives in [`crate::media::providers`]. Disabled by default: it only
//! runs when the user turns on external metadata in Settings and configures a
//! provider API key; without either, discovery, classification and playback
//! work unchanged. Every match carries a confidence score derived from title
//! and year agreement and mismatched titles/kinds are rejected instead of
//! being forced.

use crate::media::classify::{VideoCategory, VideoFormat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalKind {
    Movie,
    Tv,
}

#[derive(Clone, Debug)]
pub struct ExternalQuery {
    pub title: String,
    pub year: Option<u16>,
    pub category: VideoCategory,
    pub format: VideoFormat,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

impl ExternalQuery {
    /// Series-shaped content is looked up as TV; everything else as a movie.
    pub fn prefers_tv(&self) -> bool {
        matches!(
            self.format,
            VideoFormat::TvEpisode | VideoFormat::SeriesCollection
        ) || matches!(self.category, VideoCategory::TvShow | VideoCategory::Anime)
            && self.season.is_some()
    }
}

/// One title variant returned by a provider (primary title, original title,
/// romaji/English/native title, synonym or AKA).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternateTitle {
    /// Provider field the title came from (`title`, `original`, `english`,
    /// `romaji`, `native`, `synonym`, `name`, `aka`).
    pub field: String,
    pub title: String,
}

impl AlternateTitle {
    pub fn new(field: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            title: title.into(),
        }
    }
}

/// Non-sensitive match evidence kept with a match so false matches can be
/// diagnosed later (query and candidate signals, never credentials).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MatchEvidence {
    pub query_title: String,
    pub query_year: Option<u16>,
    pub query_prefers_tv: bool,
    pub query_season: Option<u32>,
    pub query_episode: Option<u32>,
    pub candidate_title: String,
    pub candidate_year: Option<u16>,
    pub candidate_kind: Option<ExternalKind>,
    pub matched_title: Option<String>,
    pub matched_title_field: Option<String>,
    pub title_similarity: f32,
    /// `exact`, `close`, `mismatch`, `unknown` or `not_applicable`.
    pub year_match: String,
    /// `exact`, `mismatch`, `unknown`, `unknown_after_season_one`,
    /// `query_unknown` or `not_applicable`.
    pub season_match: String,
    pub confidence: f32,
    /// `applied`, `skipped_numbering`, `skipped_unverified_order` or `none`.
    pub episode_metadata: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExternalMatch {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub year: Option<u16>,
    pub kind: ExternalKind,
    pub category: VideoCategory,
    pub genres: Vec<String>,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub season_poster_url: Option<String>,
    pub episode_title: Option<String>,
    pub episode_thumbnail_url: Option<String>,
    pub confidence: f32,
    /// Title variants considered when scoring this candidate.
    pub alternate_titles: Vec<AlternateTitle>,
    /// Explicit season number found in the candidate's titles, if any.
    pub season_hint: Option<u32>,
    /// Note on how episode metadata was resolved (for evidence).
    pub episode_note: Option<String>,
    /// Variant that produced the best title agreement, once scored.
    pub matched_title: Option<String>,
    pub matched_title_field: Option<String>,
    /// Signals that produced the accepted (or rejected) score.
    pub evidence: Option<MatchEvidence>,
    /// Non-sensitive provider identifiers (`anilist`, `mal`, `imdb`, ...).
    pub external_ids: BTreeMap<String, String>,
}

impl ExternalMatch {
    pub fn new(
        provider: impl Into<String>,
        external_id: impl Into<String>,
        title: impl Into<String>,
        year: Option<u16>,
        kind: ExternalKind,
        category: VideoCategory,
    ) -> Self {
        let title = title.into();
        Self {
            provider: provider.into(),
            external_id: external_id.into(),
            title: title.clone(),
            year,
            kind,
            category,
            genres: Vec::new(),
            overview: None,
            poster_url: None,
            season_poster_url: None,
            episode_title: None,
            episode_thumbnail_url: None,
            confidence: 0.0,
            alternate_titles: vec![AlternateTitle::new("title", title)],
            season_hint: None,
            episode_note: None,
            matched_title: None,
            matched_title_field: None,
            evidence: None,
            external_ids: BTreeMap::new(),
        }
    }

    /// Record how episode metadata was resolved, keeping the match evidence in
    /// sync when this happens after candidate scoring.
    pub fn set_episode_note(&mut self, note: &str) {
        self.episode_note = Some(note.to_string());
        if let Some(evidence) = self.evidence.as_mut() {
            evidence.episode_metadata = note.to_string();
        }
    }
}

/// Lowercase alphanumeric words joined by single spaces (cache keys, scoring).
pub fn normalized_title(text: &str) -> String {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Title agreement between the local title and a candidate title.
pub fn title_similarity(local: &str, candidate: &str) -> f32 {
    let a = normalized_title(local);
    let b = normalized_title(candidate);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let a_tokens: std::collections::HashSet<&str> = a.split(' ').collect();
    let b_tokens: std::collections::HashSet<&str> = b.split(' ').collect();
    let intersection = a_tokens.intersection(&b_tokens).count() as f32;
    let union = a_tokens.union(&b_tokens).count() as f32;
    if union == 0.0 {
        0.0
    } else {
        intersection / union
    }
}

/// Confidence of an external candidate against the local evidence.
pub fn score_match(
    local_title: &str,
    local_year: Option<u16>,
    local_prefers_tv: bool,
    candidate_title: &str,
    candidate_year: Option<u16>,
    candidate_kind: ExternalKind,
) -> f32 {
    let kind_matches = match candidate_kind {
        ExternalKind::Tv => local_prefers_tv,
        ExternalKind::Movie => !local_prefers_tv,
    };
    if !kind_matches {
        return 0.0;
    }
    let similarity = title_similarity(local_title, candidate_title);
    let mut score = similarity;
    match (local_year, candidate_year) {
        (Some(local), Some(candidate)) if local == candidate => score += 0.15,
        (Some(local), Some(candidate)) if local.abs_diff(candidate) <= 1 => score += 0.05,
        (Some(_), Some(_)) => score -= 0.5,
        _ => {}
    }
    score.clamp(0.0, 1.0)
}

/// Minimum confidence for accepting an external match.
pub const EXTERNAL_ACCEPT_CONFIDENCE: f32 = 0.6;

fn poster_url(image_base: &str, path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    Some(format!(
        "{}/{}",
        image_base.trim_end_matches('/'),
        path.trim_start_matches('/')
    ))
}

fn parse_year_string(value: &Value) -> Option<u16> {
    let text = value.as_str()?;
    let year: u16 = text.get(0..4)?.parse().ok()?;
    Some(year)
}

/// Parse TMDB `/search/movie` or `/search/tv` JSON into candidates.
pub fn parse_tmdb_search(
    body: &str,
    kind: ExternalKind,
    category: VideoCategory,
    image_base: &str,
) -> Result<Vec<ExternalMatch>, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))?;
    let Some(results) = value.get("results").and_then(|r| r.as_array()) else {
        return Err(ProviderFailure::malformed(
            "the provider response had an unexpected shape",
        ));
    };
    let mut out = Vec::new();
    for item in results {
        let id = item
            .get("id")
            .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()));
        let Some(id) = id else { continue };
        let title = match kind {
            ExternalKind::Movie => item
                .get("title")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("original_title").and_then(|v| v.as_str())),
            ExternalKind::Tv => item
                .get("name")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("original_name").and_then(|v| v.as_str())),
        }
        .unwrap_or("")
        .to_string();
        if title.trim().is_empty() {
            continue;
        }
        let year = match kind {
            ExternalKind::Movie => item.get("release_date").and_then(parse_year_string),
            ExternalKind::Tv => item.get("first_air_date").and_then(parse_year_string),
        };
        let genres = item
            .get("genre_ids")
            .and_then(|v| v.as_array())
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_u64())
                    .filter_map(genre_name)
                    .map(|g| g.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let overview = item
            .get("overview")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let poster = item
            .get("poster_path")
            .and_then(|v| v.as_str())
            .and_then(|p| poster_url(image_base, p));
        let mut matched =
            ExternalMatch::new("tmdb", id.to_string(), title.clone(), year, kind, category);
        matched.genres = genres;
        matched.overview = overview;
        matched.poster_url = poster;
        matched.alternate_titles = vec![AlternateTitle::new("title", title)];
        let original = match kind {
            ExternalKind::Movie => item.get("original_title").and_then(|v| v.as_str()),
            ExternalKind::Tv => item.get("original_name").and_then(|v| v.as_str()),
        }
        .map(str::trim)
        .filter(|t| !t.is_empty());
        if let Some(original) = original
            && normalized_title(original) != normalized_title(&matched.title)
        {
            matched
                .alternate_titles
                .push(AlternateTitle::new("original", original));
        }
        matched.season_hint = matched
            .alternate_titles
            .iter()
            .find_map(|alt| season_number_hint(&alt.title));
        out.push(matched);
    }
    Ok(out)
}

/// Lenient wrapper kept for callers that only need candidates.
pub fn parse_search_response(
    body: &str,
    kind: ExternalKind,
    category: VideoCategory,
    image_base: &str,
) -> Vec<ExternalMatch> {
    parse_tmdb_search(body, kind, category, image_base).unwrap_or_default()
}

/// TMDB's stable genre ids, enough for the common movie/TV genres.
fn genre_name(id: u64) -> Option<&'static str> {
    Some(match id {
        12 => "Adventure",
        14 => "Fantasy",
        16 => "Animation",
        18 => "Drama",
        27 => "Horror",
        28 => "Action",
        35 => "Comedy",
        36 => "History",
        37 => "Western",
        53 => "Thriller",
        80 => "Crime",
        99 => "Documentary",
        878 => "Sci-Fi",
        10749 => "Romance",
        10751 => "Family",
        10752 => "War",
        10759 => "Action & Adventure",
        10762 => "Kids",
        10763 => "News",
        10764 => "Reality",
        10765 => "Sci-Fi & Fantasy",
        10766 => "Soap",
        10767 => "Talk",
        10768 => "War & Politics",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct EpisodeInfo {
    pub title: Option<String>,
    pub thumbnail_url: Option<String>,
}

/// Parse a TMDB `/tv/{id}/season/{n}` response for one episode.
pub fn parse_episode_response(body: &str, episode: u32, image_base: &str) -> Option<EpisodeInfo> {
    let value: Value = serde_json::from_str(body).ok()?;
    let episodes = value.get("episodes")?.as_array()?;
    let entry = episodes.iter().find(|e| {
        e.get("episode_number")
            .and_then(|n| n.as_u64())
            .is_some_and(|n| n == episode as u64)
    })?;
    Some(EpisodeInfo {
        title: entry
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        thumbnail_url: entry
            .get("still_path")
            .and_then(|v| v.as_str())
            .and_then(|p| poster_url(image_base, p)),
    })
}

/// Why a provider request did not yield data, classified so the caller can
/// back off, mark a key rejected or skip the provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFailureKind {
    /// The key was rejected by the provider (HTTP 401/403 or error body).
    InvalidKey,
    /// The provider rate-limited us or the plan quota is exhausted.
    RateLimited,
    /// HTTP 200 with a provider-reported error body (GraphQL errors, OMDb
    /// error responses other than key/quota).
    ProviderError,
    /// Response body could not be parsed or lacked the expected shape.
    MalformedResponse,
    /// Request timed out.
    Timeout,
    /// Network error or HTTP 5xx.
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderFailure {
    pub kind: ProviderFailureKind,
    /// Short message safe to show or log: never contains a key or URL.
    pub message: String,
    /// Seconds the provider asked us to wait (HTTP `Retry-After`), if any.
    pub retry_after_secs: Option<u64>,
}

impl ProviderFailure {
    pub fn invalid_key() -> Self {
        Self {
            kind: ProviderFailureKind::InvalidKey,
            message: "the provider rejected the API key".to_string(),
            retry_after_secs: None,
        }
    }

    pub fn rate_limited() -> Self {
        Self {
            kind: ProviderFailureKind::RateLimited,
            message: "the provider rate limit or quota was reached".to_string(),
            retry_after_secs: None,
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            kind: ProviderFailureKind::Unavailable,
            message: message.into(),
            retry_after_secs: None,
        }
    }

    pub fn provider_error(message: impl Into<String>) -> Self {
        Self {
            kind: ProviderFailureKind::ProviderError,
            message: message.into(),
            retry_after_secs: None,
        }
    }

    pub fn malformed(message: impl Into<String>) -> Self {
        Self {
            kind: ProviderFailureKind::MalformedResponse,
            message: message.into(),
            retry_after_secs: None,
        }
    }

    pub fn timeout() -> Self {
        Self {
            kind: ProviderFailureKind::Timeout,
            message: "the provider request timed out".to_string(),
            retry_after_secs: None,
        }
    }
}

/// Extract a readable title from a candidate title with an explicit season
/// marker removed ("Show Season 2" -> "Show"), used only for title scoring.
pub fn strip_season_marker(title: &str) -> String {
    let raw_tokens: Vec<&str> = title.split_whitespace().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut index = 0;
    while index < raw_tokens.len() {
        let token = raw_tokens[index];
        let normalized: String = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        let next_is_number = raw_tokens
            .get(index + 1)
            .is_some_and(|next| parse_season_token(next).is_some());
        if normalized == "season" && next_is_number {
            index += 2;
            continue;
        }
        if normalized.starts_with('s')
            && normalized.len() > 1
            && normalized[1..].chars().all(|c| c.is_ascii_digit())
            && parse_season_token(&normalized).is_some()
        {
            index += 1;
            continue;
        }
        if next_is_number
            && raw_tokens
                .get(index + 1)
                .is_some_and(|next| next.eq_ignore_ascii_case("season"))
        {
            index += 2;
            continue;
        }
        kept.push(token);
        index += 1;
    }
    kept.join(" ").trim().to_string()
}

/// Parse a bare season number token (`2`, `S2`, `2nd`) if it looks like one.
fn parse_season_token(token: &str) -> Option<u32> {
    let cleaned = token
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        return None;
    }
    let digits = if let Some(rest) = cleaned.strip_prefix('s') {
        rest
    } else {
        cleaned
            .strip_suffix("st")
            .or_else(|| cleaned.strip_suffix("nd"))
            .or_else(|| cleaned.strip_suffix("rd"))
            .or_else(|| cleaned.strip_suffix("th"))
            .unwrap_or(&cleaned)
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number: u32 = digits.parse().ok()?;
    (1..=50).contains(&number).then_some(number)
}

/// Detect an explicit season number in a candidate title. Conservative: only
/// numeric markers ("Season 2", "2nd Season", "S2") are recognised.
pub fn season_number_hint(title: &str) -> Option<u32> {
    let tokens: Vec<&str> = title.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        let cleaned: String = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if cleaned == "season"
            && let Some(number) = tokens.get(index + 1).and_then(|t| parse_season_token(t))
        {
            return Some(number);
        }
        if cleaned == "season"
            && index > 0
            && let Some(number) = tokens.get(index - 1).and_then(|t| parse_season_token(t))
        {
            return Some(number);
        }
        if cleaned.starts_with('s')
            && cleaned.len() > 1
            && cleaned[1..].chars().all(|c| c.is_ascii_digit())
            && let Some(number) = parse_season_token(&cleaned)
        {
            return Some(number);
        }
    }
    None
}

/// Score a candidate against the query using all of its title variants,
/// year agreement, kind agreement and conservative season hints. Populates
/// `confidence`, `matched_title`, `matched_title_field` and `evidence`.
pub fn evaluate_candidate(query: &ExternalQuery, candidate: &mut ExternalMatch) -> bool {
    let query_tv = query.prefers_tv();
    let kind_matches = match candidate.kind {
        ExternalKind::Tv => query_tv,
        ExternalKind::Movie => !query_tv,
    };
    let variants: Vec<AlternateTitle> = if candidate.alternate_titles.is_empty() {
        vec![AlternateTitle::new("title", candidate.title.clone())]
    } else {
        candidate.alternate_titles.clone()
    };
    let stripped_local = strip_season_marker(&query.title);
    let mut best_sim = -1.0f32;
    let mut best_title: Option<String> = None;
    let mut best_field: Option<String> = None;
    for variant in &variants {
        let similarity = if query.season.is_some() {
            let direct = title_similarity(&query.title, &variant.title);
            let stripped_candidate = strip_season_marker(&variant.title);
            let stripped = if stripped_candidate.is_empty() {
                direct
            } else {
                title_similarity(&stripped_local, &stripped_candidate)
            };
            direct.max(stripped)
        } else {
            title_similarity(&query.title, &variant.title)
        };
        if similarity > best_sim {
            best_sim = similarity;
            best_title = Some(variant.title.clone());
            best_field = Some(variant.field.clone());
        }
    }
    let title_similarity_value = best_sim.max(0.0);
    let (mut score, year_match) = if !kind_matches {
        (0.0, "not_applicable")
    } else {
        let mut score = title_similarity_value;
        let year_match = match (query.year, candidate.year) {
            (Some(local), Some(found)) if local == found => {
                score += 0.15;
                "exact"
            }
            (Some(local), Some(found)) if local.abs_diff(found) <= 1 => {
                score += 0.05;
                "close"
            }
            (Some(_), Some(_)) => {
                score -= 0.5;
                "mismatch"
            }
            _ => "unknown",
        };
        (score, year_match)
    };
    let mut season_match = "not_applicable";
    let mut hard_reject = !kind_matches;
    if kind_matches {
        match (query.season, candidate.season_hint) {
            (Some(local), Some(found)) if local == found => {
                score += 0.05;
                season_match = "exact";
            }
            (Some(_), Some(_)) => {
                season_match = "mismatch";
                hard_reject = true;
            }
            (Some(local), None) if local > 1 => {
                score -= 0.25;
                season_match = "unknown_after_season_one";
            }
            (Some(_), None) => {
                season_match = "unknown";
            }
            (None, Some(_)) => {
                season_match = "query_unknown";
            }
            (None, None) => {
                season_match = "not_applicable";
            }
        }
    }
    let confidence = if hard_reject {
        0.0
    } else {
        score.clamp(0.0, 1.0)
    };
    candidate.confidence = confidence;
    candidate.matched_title = best_title.clone();
    candidate.matched_title_field = best_field.clone();
    candidate.evidence = Some(MatchEvidence {
        query_title: query.title.clone(),
        query_year: query.year,
        query_prefers_tv: query_tv,
        query_season: query.season,
        query_episode: query.episode,
        candidate_title: candidate.title.clone(),
        candidate_year: candidate.year,
        candidate_kind: Some(candidate.kind),
        matched_title: best_title,
        matched_title_field: best_field,
        title_similarity: title_similarity_value,
        year_match: year_match.to_string(),
        season_match: season_match.to_string(),
        confidence,
        episode_metadata: candidate
            .episode_note
            .clone()
            .unwrap_or_else(|| "none".to_string()),
    });
    confidence >= EXTERNAL_ACCEPT_CONFIDENCE
}

/// Strip basic HTML tags and common entities from provider summaries.
pub fn plain_text_from_html(input: &str) -> Option<String> {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    let collapsed = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

/// OMDb detail fields used to enrich a matched title.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OmdbDetails {
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub poster_url: Option<String>,
}

fn omdb_value(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(|v| v.as_str())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("N/A"))
}

fn parse_year_loose(value: &str) -> Option<u16> {
    let digits: String = value.chars().take_while(|c| c.is_ascii_digit()).collect();
    (digits.len() == 4).then(|| digits.parse().ok()).flatten()
}

/// Classify an OMDb error body (`{"Response":"False","Error":"..."}`).
/// Returns `None` when the body is a success response.
fn classify_omdb_error(value: &Value) -> Option<Result<(), ProviderFailure>> {
    let ok = value
        .get("Response")
        .and_then(|v| v.as_str())
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    if ok {
        return None;
    }
    let error = value
        .get("Error")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if error.contains("invalid api key") || error.contains("no api key") {
        return Some(Err(ProviderFailure::invalid_key()));
    }
    if error.contains("limit reached") || error.contains("too many requests") {
        return Some(Err(ProviderFailure::rate_limited()));
    }
    if error.contains("not found") || error.contains("too many results") || error.is_empty() {
        // No usable result; not a provider failure.
        return Some(Ok(()));
    }
    Some(Err(ProviderFailure::unavailable(format!(
        "the provider reported an error: {error}"
    ))))
}

/// Classify an OMDb response body that reports an error (invalid key, quota,
/// provider failure). `None` for successful or "not found" responses.
pub fn omdb_error_classify(body: &str) -> Option<ProviderFailure> {
    let value: Value = serde_json::from_str(body).ok()?;
    classify_omdb_error(&value)?.err()
}

/// Parse an OMDb search response (`s=` query) into candidates.
pub fn parse_omdb_search(
    body: &str,
    category: VideoCategory,
) -> Result<Vec<ExternalMatch>, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::unavailable("the provider response was unreadable"))?;
    if let Some(Err(failure)) = classify_omdb_error(&value) {
        return Err(failure);
    }
    if classify_omdb_error(&value).is_some() {
        return Ok(Vec::new());
    }
    let Some(results) = value.get("Search").and_then(|r| r.as_array()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in results {
        let Some(id) = omdb_value(item, "imdbID") else {
            continue;
        };
        let Some(title) = omdb_value(item, "Title") else {
            continue;
        };
        let kind = match omdb_value(item, "Type").as_deref() {
            Some(kind) if kind.eq_ignore_ascii_case("series") => ExternalKind::Tv,
            _ => ExternalKind::Movie,
        };
        let year = omdb_value(item, "Year").and_then(|v| parse_year_loose(&v));
        let poster_url = omdb_value(item, "Poster");
        let mut matched = ExternalMatch::new("omdb", id, title.clone(), year, kind, category);
        matched.poster_url = poster_url;
        matched.alternate_titles = vec![AlternateTitle::new("title", title)];
        out.push(matched);
    }
    Ok(out)
}

/// Parse an OMDb detail response (`i=` or `t=` query).
pub fn parse_omdb_details(body: &str) -> Result<OmdbDetails, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::unavailable("the provider response was unreadable"))?;
    if let Some(Err(failure)) = classify_omdb_error(&value) {
        return Err(failure);
    }
    if classify_omdb_error(&value).is_some() {
        return Ok(OmdbDetails::default());
    }
    let genres = omdb_value(&value, "Genre")
        .map(|g| {
            g.split(',')
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok(OmdbDetails {
        overview: omdb_value(&value, "Plot"),
        genres,
        poster_url: omdb_value(&value, "Poster"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_matches_and_rejects_kind_mismatch() {
        let exact = score_match(
            "Planet Earth",
            Some(2006),
            true,
            "Planet Earth",
            Some(2006),
            ExternalKind::Tv,
        );
        assert!(exact >= 0.95);
        let wrong_kind = score_match(
            "Planet Earth",
            Some(2006),
            true,
            "Planet Earth",
            Some(2006),
            ExternalKind::Movie,
        );
        assert_eq!(wrong_kind, 0.0);
        let wrong_year = score_match(
            "Dune",
            Some(2021),
            false,
            "Dune",
            Some(1984),
            ExternalKind::Movie,
        );
        assert!(wrong_year < EXTERNAL_ACCEPT_CONFIDENCE, "{wrong_year}");
        let partial = score_match(
            "Dune Part Two",
            None,
            false,
            "Dune",
            None,
            ExternalKind::Movie,
        );
        assert!(partial < 0.6, "{partial}");
        // "The Matrix" vs "Matrix" is a near match, but an unrelated title is not.
        assert_eq!(title_similarity("The Matrix", "Completely Different"), 0.0);
    }

    #[test]
    fn omdb_search_and_details_parse_and_classify_errors() {
        let search = r#"{"Search":[
            {"Title":"The Matrix","Year":"1999","imdbID":"tt0133093","Type":"movie","Poster":"https://img.example/m.jpg"},
            {"Title":"The Matrix Reloaded","Year":"2003","imdbID":"tt0234215","Type":"movie","Poster":"N/A"}
        ],"totalResults":"2","Response":"True"}"#;
        let candidates = parse_omdb_search(search, VideoCategory::Movie).unwrap();
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].provider, "omdb");
        assert_eq!(candidates[0].external_id, "tt0133093");
        assert_eq!(candidates[0].year, Some(1999));
        assert_eq!(candidates[0].kind, ExternalKind::Movie);
        assert_eq!(
            candidates[0].poster_url.as_deref(),
            Some("https://img.example/m.jpg")
        );
        assert_eq!(candidates[1].poster_url, None);

        let series = r#"{"Search":[
            {"Title":"Breaking Bad","Year":"2008–2013","imdbID":"tt0903747","Type":"series","Poster":"N/A"}
        ],"Response":"True"}"#;
        let candidates = parse_omdb_search(series, VideoCategory::TvShow).unwrap();
        assert_eq!(candidates[0].kind, ExternalKind::Tv);
        assert_eq!(candidates[0].year, Some(2008));

        // "Movie not found!" is a normal no-match, not a failure.
        let not_found = r#"{"Response":"False","Error":"Movie not found!"}"#;
        assert!(
            parse_omdb_search(not_found, VideoCategory::Movie)
                .unwrap()
                .is_empty()
        );

        let bad_key = r#"{"Response":"False","Error":"Invalid API key!"}"#;
        let failure = parse_omdb_search(bad_key, VideoCategory::Movie).unwrap_err();
        assert_eq!(failure.kind, ProviderFailureKind::InvalidKey);
        assert!(!failure.message.contains("API key!"));

        let limited = r#"{"Response":"False","Error":"Request limit reached!"}"#;
        let failure = parse_omdb_search(limited, VideoCategory::Movie).unwrap_err();
        assert_eq!(failure.kind, ProviderFailureKind::RateLimited);

        let details = r#"{"Title":"The Matrix","Plot":"A hacker learns the truth.","Genre":"Action, Sci-Fi","Poster":"https://img.example/m.jpg","Response":"True"}"#;
        let parsed = parse_omdb_details(details).unwrap();
        assert_eq!(
            parsed.overview.as_deref(),
            Some("A hacker learns the truth.")
        );
        assert_eq!(parsed.genres, vec!["Action", "Sci-Fi"]);
        assert_eq!(
            parsed.poster_url.as_deref(),
            Some("https://img.example/m.jpg")
        );

        assert!(omdb_error_classify(bad_key).is_some());
        assert!(omdb_error_classify(not_found).is_none());
        assert!(omdb_error_classify(details).is_none());
    }

    #[test]
    fn parses_search_and_episode_responses() {
        let body = r#"{"results":[
            {"id": 1396, "name": "Breaking Bad", "first_air_date": "2008-01-20", "genre_ids": [18, 80], "overview": "Chemistry teacher.", "poster_path": "/bb.jpg"},
            {"id": 2, "name": "", "first_air_date": "2010-01-01"}
        ]}"#;
        let parsed = parse_search_response(
            body,
            ExternalKind::Tv,
            VideoCategory::TvShow,
            "https://img.example/w342",
        );
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "Breaking Bad");
        assert_eq!(parsed[0].year, Some(2008));
        assert_eq!(parsed[0].genres, vec!["Drama", "Crime"]);
        assert_eq!(
            parsed[0].poster_url.as_deref(),
            Some("https://img.example/w342/bb.jpg")
        );

        let episode_body = r#"{"episodes":[
            {"episode_number": 1, "name": "Pilot", "still_path": "/ep1.jpg"},
            {"episode_number": 2, "name": "Cat's in the Bag...", "still_path": null}
        ]}"#;
        let info = parse_episode_response(episode_body, 1, "https://img.example/w342").unwrap();
        assert_eq!(info.title.as_deref(), Some("Pilot"));
        assert_eq!(
            info.thumbnail_url.as_deref(),
            Some("https://img.example/w342/ep1.jpg")
        );
        assert!(parse_episode_response(episode_body, 99, "https://img.example/w342").is_none());
        assert!(
            parse_search_response("not json", ExternalKind::Movie, VideoCategory::Movie, "x")
                .is_empty()
        );
    }

    #[test]
    fn evaluates_alternate_titles_seasons_and_cleans_html() {
        let query = ExternalQuery {
            title: "Attack on Titan".to_string(),
            year: Some(2017),
            category: VideoCategory::Anime,
            format: VideoFormat::TvEpisode,
            season: Some(2),
            episode: Some(1),
        };
        let mut season_two = ExternalMatch::new(
            "anilist",
            "1",
            "Attack on Titan Season 2",
            Some(2017),
            ExternalKind::Tv,
            VideoCategory::Anime,
        );
        season_two.alternate_titles = vec![
            AlternateTitle::new("romaji", "Shingeki no Kyojin Season 2"),
            AlternateTitle::new("english", "Attack on Titan Season 2"),
        ];
        season_two.season_hint = season_number_hint("Attack on Titan Season 2");
        assert!(evaluate_candidate(&query, &mut season_two));
        assert_eq!(season_two.matched_title_field.as_deref(), Some("english"));
        assert_eq!(
            season_two
                .evidence
                .as_ref()
                .map(|e| e.season_match.as_str()),
            Some("exact")
        );

        let mut season_one = ExternalMatch::new(
            "anilist",
            "2",
            "Attack on Titan",
            Some(2017),
            ExternalKind::Tv,
            VideoCategory::Anime,
        );
        assert!(evaluate_candidate(&query, &mut season_one));
        // No explicit season marker for season 2: lower confidence than the
        // explicit season 2 match.
        assert!(season_one.confidence < season_two.confidence);
        assert_eq!(
            season_one
                .evidence
                .as_ref()
                .map(|e| e.season_match.as_str()),
            Some("unknown_after_season_one")
        );

        // Explicit wrong season is rejected even with exact title/year.
        let mut wrong = ExternalMatch::new(
            "anilist",
            "3",
            "Attack on Titan Season 3",
            Some(2017),
            ExternalKind::Tv,
            VideoCategory::Anime,
        );
        wrong.season_hint = season_number_hint("Attack on Titan Season 3");
        assert!(!evaluate_candidate(&query, &mut wrong));
        assert_eq!(wrong.confidence, 0.0);
        assert_eq!(
            wrong.evidence.as_ref().map(|e| e.season_match.as_str()),
            Some("mismatch")
        );

        assert_eq!(season_number_hint("Show 2nd Season"), Some(2));
        assert_eq!(season_number_hint("Show S2"), Some(2));
        assert_eq!(
            strip_season_marker("Attack on Titan Season 2"),
            "Attack on Titan"
        );
        assert_eq!(
            plain_text_from_html("<p>Hello &amp; <b>world</b></p>").as_deref(),
            Some("Hello & world")
        );
    }
}
