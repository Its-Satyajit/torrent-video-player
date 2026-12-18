//! Optional external metadata enrichment (TMDB-compatible API).
//!
//! Disabled by default. It only runs when the user turns on external metadata
//! in Settings *and* provides `TVP_TMDB_API_KEY`; without either, discovery,
//! classification and playback work unchanged. Every match carries a
//! confidence score derived from title and year agreement and mismatched
//! titles/kinds are rejected instead of being forced.

use crate::media::classify::{VideoCategory, VideoFormat};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ExternalConfig {
    pub enabled: bool,
    pub api_key: Option<String>,
    pub base_url: String,
    pub image_base: String,
    pub timeout: Duration,
}

impl Default for ExternalConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key: None,
            base_url: "https://api.themoviedb.org/3".to_string(),
            image_base: "https://image.tmdb.org/t/p/w342".to_string(),
            timeout: Duration::from_secs(8),
        }
    }
}

impl ExternalConfig {
    /// Build from the environment. `enabled` comes from the user's setting.
    pub fn from_env(enabled: bool) -> Self {
        let api_key = std::env::var("TVP_TMDB_API_KEY")
            .ok()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        let base_url = std::env::var("TVP_TMDB_BASE_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "https://api.themoviedb.org/3".to_string());
        let image_base = std::env::var("TVP_TMDB_IMAGE_BASE")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "https://image.tmdb.org/t/p/w342".to_string());
        Self {
            enabled,
            api_key,
            base_url,
            image_base,
            timeout: Duration::from_secs(8),
        }
    }

    pub fn active(&self) -> bool {
        self.enabled && self.api_key.is_some()
    }

    /// Human status for the Settings screen (never includes the key).
    pub fn status_line(&self) -> String {
        if !self.enabled {
            "Off".to_string()
        } else if self.api_key.is_some() {
            "On — TVP_TMDB_API_KEY found".to_string()
        } else {
            "On, but TVP_TMDB_API_KEY is not set".to_string()
        }
    }
}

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

fn normalized_title(text: &str) -> String {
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

async fn get_json(
    client: &reqwest::Client,
    config: &ExternalConfig,
    url: &str,
) -> Result<String, String> {
    let response = client
        .get(url)
        .timeout(config.timeout)
        .send()
        .await
        .map_err(|e| format!("metadata request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "metadata provider returned HTTP {}",
            response.status()
        ));
    }
    response
        .text()
        .await
        .map_err(|e| format!("metadata response unreadable: {e}"))
}

fn build_url(base: &str, path: &str, params: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        serializer.append_pair(key, value);
    }
    format!(
        "{}/{}?{}",
        base.trim_end_matches('/'),
        path,
        serializer.finish()
    )
}

/// Look up a title through the configured provider. Returns `Ok(None)` when
/// disabled or no confident match exists; failures are reported as `Err` and
/// never block the rest of the app.
pub async fn lookup(
    client: &reqwest::Client,
    config: &ExternalConfig,
    query: &ExternalQuery,
) -> Result<Option<ExternalMatch>, String> {
    if !config.active() {
        return Ok(None);
    }
    let api_key = config.api_key.as_deref().unwrap_or_default();
    let prefer_tv = query.prefers_tv();
    let year_string = query.year.map(|year| year.to_string());
    let mut params: Vec<(&str, &str)> = vec![("api_key", api_key), ("query", &query.title)];
    let (kind, search_path) = if prefer_tv {
        if let Some(year) = &year_string {
            params.push(("first_air_date_year", year.as_str()));
        }
        (ExternalKind::Tv, "search/tv")
    } else {
        if let Some(year) = &year_string {
            params.push(("year", year.as_str()));
        }
        (ExternalKind::Movie, "search/movie")
    };
    let url = build_url(&config.base_url, search_path, &params);
    let body = get_json(client, config, &url).await?;
    let mut candidates = parse_search_response(&body, kind, query.category, &config.image_base);
    if candidates.is_empty() && query.year.is_some() {
        // A year mismatch in the provider's filter can hide a valid result;
        // retry once without the year filter.
        let retry = build_url(
            &config.base_url,
            search_path,
            &[("api_key", api_key), ("query", &query.title)],
        );
        if let Ok(body) = get_json(client, config, &retry).await {
            candidates = parse_search_response(&body, kind, query.category, &config.image_base);
        }
    }
    let mut best: Option<ExternalMatch> = None;
    for mut candidate in candidates {
        candidate.confidence = score_match(
            &query.title,
            query.year,
            prefer_tv,
            &candidate.title,
            candidate.year,
            candidate.kind,
        );
        if candidate.confidence >= EXTERNAL_ACCEPT_CONFIDENCE
            && best
                .as_ref()
                .is_none_or(|current| candidate.confidence > current.confidence)
        {
            best = Some(candidate);
        }
    }
    let Some(mut matched) = best else {
        return Ok(None);
    };
    if matched.kind == ExternalKind::Tv
        && let (Some(season), Some(episode)) = (query.season, query.episode)
    {
        let path = format!("tv/{}/season/{season}", matched.external_id);
        let url = build_url(&config.base_url, &path, &[("api_key", api_key)]);
        if let Ok(body) = get_json(client, config, &url).await
            && let Some(info) = parse_episode_response(&body, episode, &config.image_base)
        {
            matched.episode_title = info.title;
            matched.episode_thumbnail_url = info.thumbnail_url;
        }
        matched.season_poster_url = matched.poster_url.clone();
    }
    Ok(Some(matched))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_is_inactive_until_enabled_and_keyed() {
        let mut config = ExternalConfig::default();
        assert!(!config.active());
        assert_eq!(config.status_line(), "Off");
        config.enabled = true;
        assert!(!config.active());
        assert!(config.status_line().contains("TVP_TMDB_API_KEY"));
        config.api_key = Some("key".into());
        assert!(config.active());
    }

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

    fn spawn_mock_server(body: &'static str, connections: usize) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..connections {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buffer = [0u8; 4096];
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut request = Vec::new();
                loop {
                    match stream.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&buffer[..n]);
                            if request.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn lookup_accepts_a_confident_match_and_rejects_an_unrelated_title() {
        let body = r#"{"results":[{"id": 603, "title": "The Matrix", "release_date": "1999-03-31", "genre_ids": [28, 878], "overview": "Neo.", "poster_path": "/m.jpg"}]}"#;
        let base = spawn_mock_server(body, 4);
        let config = ExternalConfig {
            enabled: true,
            api_key: Some("test-key".into()),
            base_url: format!("{base}/3"),
            image_base: "https://img.example/w342".into(),
            timeout: Duration::from_secs(5),
        };
        let client = reqwest::Client::new();
        let matched = lookup(
            &client,
            &config,
            &ExternalQuery {
                title: "The Matrix".into(),
                year: Some(1999),
                category: VideoCategory::Movie,
                format: VideoFormat::FeatureFilm,
                season: None,
                episode: None,
            },
        )
        .await
        .unwrap()
        .expect("confident match accepted");
        assert_eq!(matched.external_id, "603");
        assert!(matched.confidence >= EXTERNAL_ACCEPT_CONFIDENCE);
        assert_eq!(matched.genres, vec!["Action", "Sci-Fi"]);
        assert_eq!(
            matched.poster_url.as_deref(),
            Some("https://img.example/w342/m.jpg")
        );

        // The provider returns "The Matrix" for a completely different local
        // title: it must be rejected, not forced.
        let rejected = lookup(
            &client,
            &config,
            &ExternalQuery {
                title: "Completely Different Film".into(),
                year: Some(2020),
                category: VideoCategory::Movie,
                format: VideoFormat::FeatureFilm,
                season: None,
                episode: None,
            },
        )
        .await
        .unwrap();
        assert!(rejected.is_none());

        // Disabled configuration never performs a request.
        let disabled = ExternalConfig {
            enabled: false,
            ..config.clone()
        };
        let unavailable = lookup(
            &client,
            &disabled,
            &ExternalQuery {
                title: "The Matrix".into(),
                year: None,
                category: VideoCategory::Movie,
                format: VideoFormat::FeatureFilm,
                season: None,
                episode: None,
            },
        )
        .await
        .unwrap();
        assert!(unavailable.is_none());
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
