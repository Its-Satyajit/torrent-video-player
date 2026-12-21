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
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
pub fn parse_search_response(
    body: &str,
    kind: ExternalKind,
    category: VideoCategory,
    image_base: &str,
) -> Vec<ExternalMatch> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = value.get("results").and_then(|r| r.as_array()) else {
        return Vec::new();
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
        out.push(ExternalMatch {
            provider: "tmdb".to_string(),
            external_id: id.to_string(),
            title,
            year,
            kind,
            category,
            genres,
            overview,
            poster_url: poster,
            season_poster_url: None,
            episode_title: None,
            episode_thumbnail_url: None,
            confidence: 0.0,
        });
    }
    out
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
    /// Network error, HTTP 5xx or an unreadable response.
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
        out.push(ExternalMatch {
            provider: "omdb".to_string(),
            external_id: id,
            title,
            year,
            kind,
            category,
            genres: Vec::new(),
            overview: None,
            poster_url,
            season_poster_url: None,
            episode_title: None,
            episode_thumbnail_url: None,
            confidence: 0.0,
        });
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
}
