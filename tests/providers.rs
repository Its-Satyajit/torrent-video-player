//! Third-party metadata provider service: key storage, quota ledger, response
//! cache, fallback order, secret redaction and coordinator wiring.
//!
//! One local mock HTTP server stands in for both TMDB and OMDb so the tests
//! never touch the network. No `TVP_*` environment variables are set here
//! (the env fallback is covered by `tests/external_metadata.rs`).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::media::classify::{VideoCategory, VideoFormat};
use torrent_video_player::media::external::ExternalQuery;
use torrent_video_player::media::providers::{Endpoints, KeyState, ProviderId, ProviderService};
use torrent_video_player::persistence::Database;

struct Counters {
    tmdb: AtomicUsize,
    tmdb_watch: AtomicUsize,
    omdb: AtomicUsize,
    tvmaze: AtomicUsize,
    anilist: AtomicUsize,
    poster: AtomicUsize,
    flaky_tmdb: AtomicUsize,
    flaky_tvmaze: AtomicUsize,
}

struct MockProviders {
    addr: SocketAddr,
    counters: Arc<Counters>,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl MockProviders {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let counters = Arc::new(Counters {
            tmdb: AtomicUsize::new(0),
            tmdb_watch: AtomicUsize::new(0),
            omdb: AtomicUsize::new(0),
            tvmaze: AtomicUsize::new(0),
            anilist: AtomicUsize::new(0),
            poster: AtomicUsize::new(0),
            flaky_tmdb: AtomicUsize::new(0),
            flaky_tvmaze: AtomicUsize::new(0),
        });
        let thread_counters = counters.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let poster: Vec<u8> = {
            let img = image::RgbImage::from_fn(120, 180, |x, y| {
                image::Rgb([((x * 3) % 256) as u8, ((y * 2) % 256) as u8, 90u8])
            });
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(img)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            bytes.into_inner()
        };
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                // Windows inherits the listener's non-blocking mode on accept;
                // without this the read can race the client's request bytes.
                let _ = stream.set_nonblocking(false);
                let request = read_http_request(&mut stream);
                let (head, body) = request
                    .split_once("\r\n\r\n")
                    .unwrap_or((request.as_str(), ""));
                let target = head
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let params = query_params(query);
                let api_key = params
                    .get("api_key")
                    .or_else(|| params.get("apikey"))
                    .cloned()
                    .unwrap_or_default();
                let mut extra_headers = String::new();

                let response: (&'static str, &'static str, Vec<u8>) = if path
                    == "/images/poster.png"
                {
                    thread_counters.poster.fetch_add(1, Ordering::Relaxed);
                    ("200 OK", "image/png", poster.clone())
                } else if path.starts_with("/3/") {
                    thread_counters.tmdb.fetch_add(1, Ordering::Relaxed);
                    if path.ends_with("/watch/providers") {
                        thread_counters.tmdb_watch.fetch_add(1, Ordering::Relaxed);
                        let watch = serde_json::json!({
                            "id": 4242,
                            "results": {
                                "US": {
                                    "link": "https://www.themoviedb.org/movie/4242/watch?locale=US",
                                    "flatrate": [{"provider_name": "Netflix", "logo_path": "/n.jpg", "provider_id": 8}],
                                    "rent": [{"provider_name": "Apple TV", "logo_path": "/a.jpg"}, {"provider_name": "Netflix", "logo_path": "/n.jpg"}],
                                    "buy": [{"provider_name": "Google Play", "logo_path": "/g.jpg"}]
                                },
                                "DE": {
                                    "flatrate": [{"provider_name": "Prime Video", "logo_path": "/p.jpg"}]
                                }
                            }
                        });
                        json_response("200 OK", &watch.to_string())
                    } else if api_key == "bad-key" {
                        json_response(
                            "401 Unauthorized",
                            r#"{"status_message":"Invalid API key: bad-key"}"#,
                        )
                    } else if api_key == "rate-limited-key" {
                        extra_headers.push_str("Retry-After: 1\r\n");
                        (
                            "429 Too Many Requests",
                            "application/json",
                            b"{\"status_message\":\"rate limited\"}".to_vec(),
                        )
                    } else if path == "/3/configuration" {
                        json_response("200 OK", r#"{"images":{"secure_base_url":"x"}}"#)
                    } else if path == "/3/search/movie" {
                        match params.get("query").map(String::as_str) {
                            Some(query) if query.contains("Malformed") => {
                                ("200 OK", "application/json", b"not json".to_vec())
                            }
                            Some(query) if query.contains("Flaky") => {
                                if thread_counters.flaky_tmdb.fetch_add(1, Ordering::Relaxed) == 0 {
                                    (
                                        "500 Internal Server Error",
                                        "application/json",
                                        b"{\"status_message\":\"temporary\"}".to_vec(),
                                    )
                                } else {
                                    json_response(
                                        "200 OK",
                                        r#"{"results":[{"id":555,"title":"Flaky Movie","release_date":"2022-01-01","genre_ids":[18],"overview":"After retry.","poster_path":null}]}"#,
                                    )
                                }
                            }
                            Some("Fallback Title") | Some("Rate Title") => {
                                json_response("200 OK", r#"{"results":[]}"#)
                            }
                            _ => json_response(
                                "200 OK",
                                r#"{"results":[{"id":4242,"title":"Adventure Movie","release_date":"2023-07-01","genre_ids":[28,12],"overview":"A mock external overview.","poster_path":"/poster.png"}]}"#,
                            ),
                        }
                    } else if path.starts_with("/3/tv/") && path.contains("/season/") {
                        json_response(
                            "200 OK",
                            r#"{"episodes":[{"episode_number":1,"name":"TMDB Episode","still_path":"/still.jpg"}]}"#,
                        )
                    } else {
                        json_response("200 OK", r#"{"results":[]}"#)
                    }
                } else if path.starts_with("/tvmaze/search/shows") {
                    thread_counters.tvmaze.fetch_add(1, Ordering::Relaxed);
                    let q = params.get("q").cloned().unwrap_or_default();
                    let lower = q.to_ascii_lowercase();
                    if lower.contains("malformed") {
                        ("200 OK", "application/json", b"not json".to_vec())
                    } else if lower.contains("ratelimit") {
                        extra_headers.push_str("Retry-After: 1\r\n");
                        (
                            "429 Too Many Requests",
                            "application/json",
                            b"{\"error\":\"rate limited\"}".to_vec(),
                        )
                    } else if lower.contains("flakytv")
                        && thread_counters.flaky_tvmaze.fetch_add(1, Ordering::Relaxed) == 0
                    {
                        (
                            "500 Internal Server Error",
                            "application/json",
                            b"{\"error\":\"temporary\"}".to_vec(),
                        )
                    } else if lower.contains("flakytv") {
                        let body = serde_json::json!([{
                            "score": 1.0,
                            "show": {
                                "id": 78,
                                "name": "FlakyTV",
                                "premiered": "2021-05-01",
                                "genres": ["Drama"],
                                "summary": "<p>Flaky TV.</p>",
                                "image": {"medium": "https://img.example/flaky.jpg"}
                            }
                        }]);
                        json_response("200 OK", &body.to_string())
                    } else if lower.contains("fallback tv") {
                        let body = serde_json::json!([{
                            "score": 0.9,
                            "show": {
                                "id": 77,
                                "name": "Fallback TV",
                                "premiered": "2021-05-01",
                                "genres": ["Drama"],
                                "summary": "<p>Fallback TV plot &amp; more.</p>",
                                "image": {"medium": "https://img.example/tv.jpg"},
                                "externals": {"imdb": "tt7777777"}
                            }
                        }]);
                        json_response("200 OK", &body.to_string())
                    } else if lower.contains("episode show") {
                        let body = serde_json::json!([{
                            "score": 1.0,
                            "show": {
                                "id": 88,
                                "name": "Episode Show",
                                "premiered": "2020-05-01",
                                "genres": ["Drama"],
                                "summary": "<p>Episode show.</p>",
                                "image": {"medium": "https://img.example/show.jpg"}
                            }
                        }]);
                        json_response("200 OK", &body.to_string())
                    } else {
                        json_response("200 OK", "[]")
                    }
                } else if path == "/tvmaze/shows/88/episodes" {
                    thread_counters.tvmaze.fetch_add(1, Ordering::Relaxed);
                    let body = serde_json::json!([
                        {"season": 1, "number": 1, "name": "First Episode"},
                        {"season": 2, "number": 3, "name": "The Third Episode", "image": {"medium": format!("http://{addr}/images/ep.jpg")}}
                    ]);
                    json_response("200 OK", &body.to_string())
                } else if path.starts_with("/tvmaze/shows/") && path.ends_with("/episodes") {
                    thread_counters.tvmaze.fetch_add(1, Ordering::Relaxed);
                    json_response("200 OK", "[]")
                } else if path == "/graphql" {
                    thread_counters.anilist.fetch_add(1, Ordering::Relaxed);
                    let parsed: serde_json::Value =
                        serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
                    let search = parsed
                        .pointer("/variables/search")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if search.is_empty() && parsed.get("query").is_some() {
                        // Connectivity test query (inline search "test").
                        json_response("200 OK", r#"{"data":{"Page":{"media":[{"id":1}]}}}"#)
                    } else if search.contains("malformed") {
                        ("200 OK", "application/json", b"not json".to_vec())
                    } else if search.contains("aniratebody") {
                        json_response(
                            "200 OK",
                            r#"{"data":null,"errors":[{"message":"Too Many Requests.","status":429}]}"#,
                        )
                    } else if search.contains("anigraphqlerror") {
                        json_response(
                            "400 Bad Request",
                            r#"{"errors":[{"message":"Validation error","status":400}]}"#,
                        )
                    } else if search.contains("aniratehttp") {
                        extra_headers.push_str("Retry-After: 1\r\n");
                        (
                            "429 Too Many Requests",
                            "application/json",
                            b"{\"data\":null,\"errors\":[{\"message\":\"Too Many Requests.\",\"status\":429}]}".to_vec(),
                        )
                    } else if search.contains("attack on titan") {
                        let mut s2_episodes: Vec<serde_json::Value> = (1..=12)
                            .map(|n| serde_json::json!({"title": format!("S2 Ep{n}"), "thumbnail": format!("http://{addr}/images/s2e{n}.jpg"), "url": "https://example.invalid", "site": "Test"}))
                            .collect();
                        s2_episodes.truncate(12);
                        let mut s1_episodes: Vec<serde_json::Value> = (1..=25)
                            .map(|n| serde_json::json!({"title": format!("S1 Ep{n}"), "thumbnail": null, "url": "https://example.invalid", "site": "Test"}))
                            .collect();
                        s1_episodes.truncate(25);
                        let body = serde_json::json!({
                            "data": {"Page": {"media": [
                                {
                                    "id": 1,
                                    "idMal": 16498,
                                    "title": {"romaji": "Shingeki no Kyojin Season 2", "english": "Attack on Titan Season 2", "native": "進撃の巨人 Season 2"},
                                    "synonyms": ["AoT S2"],
                                    "description": "**Season two** <br> plot.",
                                    "startDate": {"year": 2017},
                                    "seasonYear": 2017,
                                    "episodes": 12,
                                    "format": "TV",
                                    "genres": ["Action", "Drama"],
                                    "coverImage": {"extraLarge": "https://img.example/aot2.jpg", "large": "https://img.example/aot2-l.jpg"},
                                    "bannerImage": "https://img.example/aot2-banner.jpg",
                                    "siteUrl": "https://anilist.co/anime/1",
                                    "streamingEpisodes": s2_episodes
                                },
                                {
                                    "id": 2,
                                    "idMal": 16498,
                                    "title": {"romaji": "Shingeki no Kyojin", "english": "Attack on Titan", "native": "進撃の巨人"},
                                    "synonyms": [],
                                    "description": "Season one plot.",
                                    "startDate": {"year": 2013},
                                    "seasonYear": 2013,
                                    "episodes": 25,
                                    "format": "TV",
                                    "genres": ["Action"],
                                    "coverImage": {"large": "https://img.example/aot1.jpg"},
                                    "streamingEpisodes": s1_episodes
                                }
                            ]}}
                        });
                        json_response("200 OK", &body.to_string())
                    } else if search.contains("shingeki no kyojin") {
                        let body = serde_json::json!({
                            "data": {"Page": {"media": [{
                                "id": 10,
                                "idMal": 16498,
                                "title": {"romaji": "Shingeki no Kyojin", "english": "Attack on Titan", "native": "進撃の巨人"},
                                "synonyms": ["SNK"],
                                "description": "Romaji match plot.",
                                "startDate": {"year": 2013},
                                "seasonYear": 2013,
                                "episodes": 25,
                                "format": "TV",
                                "genres": ["Action"],
                                "coverImage": {"large": "https://img.example/snk.jpg"},
                                "streamingEpisodes": []
                            }]}}
                        });
                        json_response("200 OK", &body.to_string())
                    } else if search.contains("absolute numbering") {
                        let episodes: Vec<serde_json::Value> = (1..=12)
                            .map(|n| serde_json::json!({"title": format!("Ep {n}"), "thumbnail": format!("http://{addr}/images/ep{n}.jpg"), "url": "https://example.invalid", "site": "Test"}))
                            .collect();
                        let body = serde_json::json!({
                            "data": {"Page": {"media": [{
                                "id": 5,
                                "idMal": 500,
                                "title": {"english": "Absolute Numbering", "romaji": "Absolute Numbering"},
                                "synonyms": [],
                                "description": "Long series.",
                                "seasonYear": 2020,
                                "episodes": 12,
                                "format": "TV",
                                "genres": ["Action"],
                                "coverImage": {"large": "https://img.example/abs.jpg"},
                                "streamingEpisodes": episodes
                            }]}}
                        });
                        json_response("200 OK", &body.to_string())
                    } else if search.contains("anime movie") {
                        let body = serde_json::json!({
                            "data": {"Page": {"media": [{
                                "id": 6,
                                "idMal": 66,
                                "title": {"english": "Anime Movie", "romaji": "Anime Movie"},
                                "synonyms": [],
                                "description": "<b>Movie</b> plot",
                                "seasonYear": 2019,
                                "episodes": 1,
                                "format": "MOVIE",
                                "genres": ["Action"],
                                "coverImage": {"extraLarge": "https://img.example/movie.jpg"},
                                "streamingEpisodes": [{"title": "Movie Stream", "thumbnail": "https://img.example/stream.jpg", "url": "https://example.invalid", "site": "Test"}]
                            }]}}
                        });
                        json_response("200 OK", &body.to_string())
                    } else if search.contains("year filter trap") {
                        let filtered = parsed.pointer("/variables/seasonYear").is_some();
                        if filtered {
                            json_response("200 OK", r#"{"data":{"Page":{"media":[]}}}"#)
                        } else {
                            let body = serde_json::json!({
                                "data": {"Page": {"media": [{
                                    "id": 7,
                                    "title": {"english": "Year Filter Trap"},
                                    "synonyms": [],
                                    "seasonYear": 2017,
                                    "episodes": 12,
                                    "format": "TV",
                                    "genres": [],
                                    "streamingEpisodes": []
                                }]}}
                            });
                            json_response("200 OK", &body.to_string())
                        }
                    } else {
                        json_response("200 OK", r#"{"data":{"Page":{"media":[]}}}"#)
                    }
                } else if path == "/" {
                    thread_counters.omdb.fetch_add(1, Ordering::Relaxed);
                    if api_key == "omdb-bad-key" {
                        json_response(
                            "200 OK",
                            r#"{"Response":"False","Error":"Invalid API key!"}"#,
                        )
                    } else if params.get("i").map(String::as_str) == Some("tt0000001") {
                        json_response(
                            "200 OK",
                            r#"{"Title":"Fallback Title","Plot":"Plot from OMDb.","Genre":"Adventure, Drama","Poster":"N/A","Response":"True"}"#,
                        )
                    } else if let Some(term) = params.get("s") {
                        if term.contains("Fallback") {
                            json_response(
                                "200 OK",
                                r#"{"Search":[{"Title":"Fallback Title","Year":"2022","imdbID":"tt0000001","Type":"movie","Poster":"N/A"}],"Response":"True"}"#,
                            )
                        } else {
                            json_response(
                                "200 OK",
                                r#"{"Response":"False","Error":"Movie not found!"}"#,
                            )
                        }
                    } else {
                        json_response(
                            "200 OK",
                            r#"{"Response":"False","Error":"Movie not found!"}"#,
                        )
                    }
                } else {
                    ("404 Not Found", "text/plain", b"not found".to_vec())
                };

                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n",
                    response.2.len(),
                    status = response.0,
                    content_type = response.1,
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&response.2);
            }
        });
        Self {
            addr,
            counters,
            stop,
            handle: Some(handle),
        }
    }

    fn endpoints(&self) -> Endpoints {
        Endpoints {
            tmdb_base: format!("http://{}/3", self.addr),
            tmdb_image_base: format!("http://{}/images", self.addr),
            omdb_base: format!("http://{}", self.addr),
            tvmaze_base: format!("http://{}/tvmaze", self.addr),
            anilist_base: format!("http://{}/graphql", self.addr),
        }
    }
}

fn read_http_request(stream: &mut std::net::TcpStream) -> String {
    let mut data: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                data.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&data);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let content_length = head
                        .lines()
                        .find_map(|line| {
                            let lower = line.to_ascii_lowercase();
                            lower
                                .strip_prefix("content-length:")
                                .and_then(|value| value.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= content_length {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&data).to_string()
}

impl Drop for MockProviders {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn json_response(status: &'static str, body: &str) -> (&'static str, &'static str, Vec<u8>) {
    (status, "application/json", body.as_bytes().to_vec())
}

fn query_params(query: &str) -> std::collections::HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_string(), value.replace('+', " ").replace("%20", " ")))
        .collect()
}

fn movie_query(title: &str, year: Option<u16>) -> ExternalQuery {
    ExternalQuery {
        title: title.to_string(),
        year,
        category: VideoCategory::Movie,
        format: VideoFormat::FeatureFilm,
        season: None,
        episode: None,
    }
}

#[test]
fn provider_service_caches_falls_back_and_respects_quota_and_rate_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    let log_path = data_dir.join("app.log");
    torrent_video_player::logging::init(&log_path).unwrap();

    let server = MockProviders::start();
    let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
    let service = ProviderService::new(&data_dir, Some(db), true);
    service.set_endpoints(server.endpoints());

    // Nothing configured yet.
    let statuses = service.statuses();
    assert_eq!(statuses.len(), 4);
    for status in &statuses {
        if status.requires_key {
            assert_eq!(status.key_state, KeyState::NotConfigured);
        } else {
            assert_eq!(status.key_state, KeyState::Disabled);
            assert!(!status.enabled);
        }
        assert_eq!(status.usage_today, 0);
    }
    let omdb = statuses
        .iter()
        .find(|s| s.provider == ProviderId::Omdb)
        .unwrap();
    assert_eq!(omdb.daily_limit, Some(1_000));

    // Lookups without keys never touch the network.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    assert_eq!(
        runtime
            .block_on(service.lookup(&movie_query("Adventure Movie", Some(2023))))
            .unwrap(),
        None
    );
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), 0);
    assert_eq!(server.counters.omdb.load(Ordering::Relaxed), 0);

    // Invalid keys are rejected without echoing the key.
    let error = service.set_key(ProviderId::Tmdb, "   ").unwrap_err();
    assert!(error.to_lowercase().contains("enter an api key"));
    let error = service.set_key(ProviderId::Tmdb, "has spaces").unwrap_err();
    assert!(!error.contains("has spaces"), "{error}");

    // Stored key: Configured, file written with mode 0600, cache reused.
    let status = service.set_key(ProviderId::Tmdb, "good-key").unwrap();
    assert_eq!(status.key_state, KeyState::Configured);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(data_dir.join("providers.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
    let matched = runtime
        .block_on(service.lookup(&movie_query("Adventure Movie", Some(2023))))
        .unwrap()
        .expect("TMDB match");
    assert_eq!(matched.provider, "tmdb");
    assert_eq!(matched.external_id, "4242");
    assert_eq!(matched.genres, vec!["Action", "Adventure"]);
    assert_eq!(
        matched.poster_url.as_deref(),
        Some(format!("http://{}/images/poster.png", server.addr).as_str())
    );
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), 1);
    assert_eq!(server.counters.omdb.load(Ordering::Relaxed), 0);
    assert_eq!(
        service.status(ProviderId::Tmdb).usage_today,
        1,
        "one request counted for today"
    );

    // Same title again: served from the cache, no new request or quota spend.
    let cached = runtime
        .block_on(service.lookup(&movie_query("Adventure Movie", Some(2023))))
        .unwrap()
        .expect("cached match");
    assert_eq!(cached.external_id, "4242");
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), 1);
    assert_eq!(server.counters.omdb.load(Ordering::Relaxed), 0);
    assert_eq!(service.status(ProviderId::Tmdb).usage_today, 1);
    assert!(service.status(ProviderId::Tmdb).cached_responses >= 1);

    // TMDB has no match; OMDb answers with search + details (2 requests).
    service.set_key(ProviderId::Omdb, "omdb-good-key").unwrap();
    let fallback = runtime
        .block_on(service.lookup(&movie_query("Fallback Title", Some(2022))))
        .unwrap()
        .expect("OMDb fallback match");
    assert_eq!(fallback.provider, "omdb");
    assert_eq!(fallback.external_id, "tt0000001");
    assert_eq!(fallback.overview.as_deref(), Some("Plot from OMDb."));
    assert_eq!(fallback.genres, vec!["Adventure", "Drama"]);
    let tmdb_after_fallback = server.counters.tmdb.load(Ordering::Relaxed);
    let omdb_after_fallback = server.counters.omdb.load(Ordering::Relaxed);
    assert_eq!(omdb_after_fallback, 2);

    // Cached fallback: neither provider is called again.
    let again = runtime
        .block_on(service.lookup(&movie_query("Fallback Title", Some(2022))))
        .unwrap()
        .expect("cached fallback");
    assert_eq!(again.provider, "omdb");
    assert_eq!(
        server.counters.tmdb.load(Ordering::Relaxed),
        tmdb_after_fallback
    );
    assert_eq!(
        server.counters.omdb.load(Ordering::Relaxed),
        omdb_after_fallback
    );

    // OMDb daily budget exhausted: skipped, no request sent.
    service.set_usage_for_test(ProviderId::Omdb, 1_000);
    assert_eq!(
        service.status(ProviderId::Omdb).key_state,
        KeyState::DailyLimitReached
    );
    service.remove_key(ProviderId::Tmdb);
    let skipped = runtime
        .block_on(service.lookup(&movie_query("Fresh Title", Some(2024))))
        .unwrap();
    assert_eq!(skipped, None);
    assert_eq!(
        server.counters.omdb.load(Ordering::Relaxed),
        omdb_after_fallback,
        "exhausted provider must not be called"
    );
    let failed_test = runtime.block_on(service.test_key(ProviderId::Omdb, None));
    assert!(!failed_test.ok);
    assert!(failed_test.message.contains("Daily request limit"));
    service.set_usage_for_test(ProviderId::Omdb, 0);

    // Rejected key (HTTP 401): marked rejected, skipped afterwards, key never
    // appears in statuses, errors or logs.
    service.set_key(ProviderId::Tmdb, "bad-key").unwrap();
    let outcome = runtime.block_on(service.lookup(&movie_query("Fallback Title", None)));
    // OMDb already cached the fallback response, so the lookup succeeds via it.
    assert_eq!(
        outcome.unwrap().map(|m| m.provider),
        Some("omdb".to_string())
    );
    assert_eq!(
        service.status(ProviderId::Tmdb).key_state,
        KeyState::KeyRejected
    );
    let tmdb_after_reject = server.counters.tmdb.load(Ordering::Relaxed);
    let _ = runtime.block_on(service.lookup(&movie_query("Another Title", None)));
    assert_eq!(
        server.counters.tmdb.load(Ordering::Relaxed),
        tmdb_after_reject,
        "rejected key is not retried"
    );
    assert!(!format!("{:?}", service.statuses()).contains("bad-key"));
    assert!(!format!("{:?}", service).contains("bad-key"));

    // Replacing the key clears the rejected state; a 429 cools down.
    service
        .set_key(ProviderId::Tmdb, "rate-limited-key")
        .unwrap();
    let error = runtime
        .block_on(service.lookup(&movie_query("Rate Title", None)))
        .unwrap_err();
    assert!(!error.contains("rate-limited-key"), "{error}");
    assert_eq!(
        service.status(ProviderId::Tmdb).key_state,
        KeyState::CoolingDown
    );
    let tmdb_after_limit = server.counters.tmdb.load(Ordering::Relaxed);
    let _ = runtime.block_on(service.lookup(&movie_query("Rate Title 2", None)));
    assert_eq!(
        server.counters.tmdb.load(Ordering::Relaxed),
        tmdb_after_limit,
        "cooling-down provider is not called"
    );

    // OMDb reports invalid keys as HTTP 200 bodies; classify without caching.
    service.remove_key(ProviderId::Tmdb);
    service.set_key(ProviderId::Omdb, "omdb-bad-key").unwrap();
    let error = runtime
        .block_on(service.lookup(&movie_query("Uncached Title", None)))
        .unwrap_err();
    assert!(!error.contains("omdb-bad-key"), "{error}");
    assert_eq!(
        service.status(ProviderId::Omdb).key_state,
        KeyState::KeyRejected
    );

    // Explicit key test: a good typed key succeeds without storing it, and
    // resets the failure state for that provider.
    let ok = runtime.block_on(service.test_key(ProviderId::Tmdb, Some("good-key")));
    assert!(ok.ok, "{ok:?}");
    assert_eq!(ok.message, "Connection OK");
    assert_eq!(
        service.status(ProviderId::Tmdb).key_state,
        KeyState::NotConfigured,
        "testing a typed key must not store it"
    );
    assert!(service.status(ProviderId::Tmdb).last_test.is_some());
    let invalid = runtime.block_on(service.test_key(ProviderId::Tmdb, Some("bad-key")));
    assert!(!invalid.ok);
    assert!(!invalid.message.contains("bad-key"), "{invalid:?}");

    // Cache clear empties entries; removing a key clears its provider's rows.
    assert!(service.cache_count() > 0);
    assert!(service.clear_cache() > 0);
    assert_eq!(service.cache_count(), 0);

    // Log file never contains any secret key material.
    let log = std::fs::read_to_string(&log_path).unwrap();
    for secret in [
        "good-key",
        "bad-key",
        "omdb-bad-key",
        "omdb-good-key",
        "rate-limited-key",
    ] {
        assert!(!log.contains(secret), "log leaked {secret}:\n{log}");
    }
}

fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration, what: &str) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("timed out waiting for {what}");
}

#[test]
fn coordinator_manages_provider_keys_and_excludes_them_from_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let server = MockProviders::start();
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), tmp.path().join("dl")).unwrap();
    coordinator.set_provider_endpoints(server.endpoints());

    // Defaults: unconfigured, external metadata off.
    assert!(!coordinator.state().settings.external_metadata_enabled);
    let tmdb = coordinator
        .provider_statuses()
        .into_iter()
        .find(|s| s.provider == ProviderId::Tmdb)
        .unwrap();
    assert_eq!(tmdb.key_state, KeyState::NotConfigured);

    // Empty key is refused with a notice, not a panic.
    assert!(!coordinator.set_provider_key(ProviderId::Tmdb, ""));
    assert_eq!(
        coordinator
            .provider_statuses()
            .into_iter()
            .find(|s| s.provider == ProviderId::Tmdb)
            .unwrap()
            .key_state,
        KeyState::NotConfigured
    );

    // Save a key from the Settings path; status mirrors into app state.
    assert!(coordinator.set_provider_key(ProviderId::Tmdb, "coord-secret-key"));
    let state = coordinator.state();
    assert_eq!(
        state
            .providers
            .iter()
            .find(|s| s.provider == ProviderId::Tmdb)
            .unwrap()
            .key_state,
        KeyState::Configured
    );
    assert!(!format!("{:?}", state.providers).contains("coord-secret-key"));
    assert!(data_dir.join("providers.json").is_file());

    // Test the key: asynchronous, reports through the event loop, counts usage.
    coordinator.test_provider_key(ProviderId::Tmdb, Some("coord-secret-key".into()));
    assert_eq!(coordinator.state().provider_testing, Some(ProviderId::Tmdb));
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().provider_testing.is_none()
        },
        Duration::from_secs(10),
        "provider key test",
    );
    let status = coordinator
        .provider_statuses()
        .into_iter()
        .find(|s| s.provider == ProviderId::Tmdb)
        .unwrap();
    let result = status.last_test.clone().expect("test result recorded");
    assert!(result.ok, "{result:?}");
    assert_eq!(result.message, "Connection OK");
    assert_eq!(status.usage_today, 1);
    assert!(
        !coordinator
            .state()
            .notification
            .as_ref()
            .map(|n| n.message.contains("coord-secret-key"))
            .unwrap_or(false)
    );

    // Backups never include provider keys.
    let backup_path = tmp.path().join("with-keys.tvpbackup");
    coordinator.execute(Command::BackupCreate {
        path: backup_path.to_string_lossy().to_string(),
    });
    wait_until(
        || {
            coordinator.process_events();
            !coordinator.state().backup_creating
        },
        Duration::from_secs(15),
        "backup finished",
    );
    let manifest = torrent_video_player::backup::inspect_backup(&backup_path).unwrap();
    assert!(
        !manifest
            .entries
            .iter()
            .any(|entry| entry.contains("providers.json")),
        "providers.json must not be backed up: {:?}",
        manifest.entries
    );

    // Removing the key clears configuration and cache.
    coordinator.set_provider_key(ProviderId::Tmdb, "coord-secret-key");
    coordinator.remove_provider_key(ProviderId::Tmdb);
    let status = coordinator
        .provider_statuses()
        .into_iter()
        .find(|s| s.provider == ProviderId::Tmdb)
        .unwrap();
    assert_eq!(status.key_state, KeyState::NotConfigured);
    assert_eq!(status.cached_responses, 0);

    // The stored file no longer contains the removed secret.
    let stored = std::fs::read_to_string(data_dir.join("providers.json")).unwrap();
    assert!(!stored.contains("coord-secret-key"), "{stored}");
}

fn tv_query(
    title: &str,
    year: Option<u16>,
    season: Option<u32>,
    episode: Option<u32>,
) -> ExternalQuery {
    ExternalQuery {
        title: title.to_string(),
        year,
        category: VideoCategory::TvShow,
        format: VideoFormat::TvEpisode,
        season,
        episode,
    }
}

fn anime_query(
    title: &str,
    year: Option<u16>,
    season: Option<u32>,
    episode: Option<u32>,
    format: VideoFormat,
) -> ExternalQuery {
    ExternalQuery {
        title: title.to_string(),
        year,
        category: VideoCategory::Anime,
        format,
        season,
        episode,
    }
}

fn test_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn test_service(data_dir: &std::path::Path) -> ProviderService {
    std::fs::create_dir_all(data_dir).unwrap();
    let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
    ProviderService::new(data_dir, Some(db), true)
}

#[test]
fn tvmaze_fallback_enriches_tv_episode_and_caches() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let service = test_service(&tmp.path().join("data"));
    service.set_endpoints(server.endpoints());
    let runtime = test_runtime();

    // Keyless providers are opt-in; disabled by default.
    let status = service.status(ProviderId::Tvmaze);
    assert_eq!(status.key_state, KeyState::Disabled);
    assert!(status.capabilities.iter().any(|c| c.as_str() == "metadata"));
    assert!(status.capabilities.iter().any(|c| c.as_str() == "artwork"));
    assert_eq!(
        runtime
            .block_on(service.lookup(&tv_query("Fallback TV", Some(2021), None, None)))
            .unwrap(),
        None
    );
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), 0);

    let status = service
        .set_provider_enabled(ProviderId::Tvmaze, true)
        .unwrap();
    assert_eq!(status.key_state, KeyState::Configured);
    assert!(status.enabled);

    let matched = runtime
        .block_on(service.lookup(&tv_query("Fallback TV", Some(2021), None, None)))
        .unwrap()
        .expect("TVmaze fallback match");
    assert_eq!(matched.provider, "tvmaze");
    assert_eq!(matched.external_id, "77");
    assert_eq!(matched.title, "Fallback TV");
    assert_eq!(matched.year, Some(2021));
    assert_eq!(matched.genres, vec!["Drama"]);
    assert_eq!(
        matched.overview.as_deref(),
        Some("Fallback TV plot & more.")
    );
    assert_eq!(
        matched.poster_url.as_deref(),
        Some("https://img.example/tv.jpg")
    );
    assert_eq!(
        matched.external_ids.get("imdb").map(String::as_str),
        Some("tt7777777")
    );
    assert!(matched.confidence >= 0.6);
    assert_eq!(matched.matched_title.as_deref(), Some("Fallback TV"));
    let evidence = matched.evidence.as_ref().expect("match evidence");
    assert_eq!(evidence.year_match, "exact");
    assert_eq!(evidence.season_match, "not_applicable");
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), 1);

    // Cached: second lookup does not spend quota or hit the network.
    let cached = runtime
        .block_on(service.lookup(&tv_query("Fallback TV", Some(2021), None, None)))
        .unwrap()
        .expect("cached TVmaze match");
    assert_eq!(cached.external_id, "77");
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), 1);
    assert_eq!(service.status(ProviderId::Tvmaze).usage_today, 1);

    // Episode metadata: search + episodes endpoint, then cached together.
    let episode = runtime
        .block_on(service.lookup(&tv_query("Episode Show", Some(2020), Some(2), Some(3))))
        .unwrap()
        .expect("TVmaze episode match");
    assert_eq!(episode.external_id, "88");
    assert_eq!(episode.episode_title.as_deref(), Some("The Third Episode"));
    assert_eq!(
        episode.episode_thumbnail_url.as_deref(),
        Some(format!("http://{}/images/ep.jpg", server.addr).as_str())
    );
    assert_eq!(
        episode
            .evidence
            .as_ref()
            .map(|evidence| evidence.episode_metadata.as_str()),
        Some("applied")
    );
    let requests_after_episode = server.counters.tvmaze.load(Ordering::Relaxed);
    assert_eq!(requests_after_episode, 3);
    let _ = runtime
        .block_on(service.lookup(&tv_query("Episode Show", Some(2020), Some(2), Some(3))))
        .unwrap();
    assert_eq!(
        server.counters.tvmaze.load(Ordering::Relaxed),
        requests_after_episode,
        "episode + show responses are cached"
    );

    // Explicit test endpoint works without a key and does not enable/disable.
    let tested = runtime.block_on(service.test_provider(ProviderId::Tvmaze, None));
    assert!(tested.ok, "{tested:?}");
    assert!(service.status(ProviderId::Tvmaze).last_test.is_some());

    // Disabling clears the provider's cached responses and stops requests.
    let cache_before = service.status(ProviderId::Tvmaze).cached_responses;
    assert!(cache_before > 0);
    let status = service
        .set_provider_enabled(ProviderId::Tvmaze, false)
        .unwrap();
    assert_eq!(status.key_state, KeyState::Disabled);
    assert_eq!(status.cached_responses, 0);
    let requests_before = server.counters.tvmaze.load(Ordering::Relaxed);
    assert_eq!(
        runtime
            .block_on(service.lookup(&tv_query("Fallback TV", Some(2021), None, None)))
            .unwrap(),
        None
    );
    assert_eq!(
        server.counters.tvmaze.load(Ordering::Relaxed),
        requests_before
    );
    // Keys are rejected for keyless providers.
    assert!(service.set_key(ProviderId::Tvmaze, "abc").is_err());
}

#[test]
fn tvmaze_classifies_malformed_rate_limit_and_retries_transient_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let runtime = test_runtime();

    // Transient 500 is retried once; both attempts count toward quota.
    let flaky_dir = tmp.path().join("flaky");
    let flaky = test_service(&flaky_dir);
    flaky.set_endpoints(server.endpoints());
    flaky
        .set_provider_enabled(ProviderId::Tvmaze, true)
        .unwrap();
    let matched = runtime
        .block_on(flaky.lookup(&tv_query("FlakyTV", Some(2021), None, None)))
        .unwrap()
        .expect("retry succeeds");
    assert_eq!(matched.external_id, "78");
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), 2);
    assert_eq!(flaky.status(ProviderId::Tvmaze).usage_today, 2);
    assert!(flaky.status(ProviderId::Tvmaze).enabled);

    // Malformed body is a distinct failure, is not cached, and cools down.
    let malformed_dir = tmp.path().join("malformed");
    let malformed = test_service(&malformed_dir);
    malformed.set_endpoints(server.endpoints());
    malformed
        .set_provider_enabled(ProviderId::Tvmaze, true)
        .unwrap();
    let error = runtime
        .block_on(malformed.lookup(&tv_query("Malformed TV", None, None, None)))
        .unwrap_err();
    assert!(error.contains("TVmaze"), "{error}");
    assert!(error.contains("unreadable"), "{error}");
    assert!(!error.contains("http://"), "{error}");
    assert_eq!(malformed.status(ProviderId::Tvmaze).cached_responses, 0);
    assert_eq!(
        malformed.status(ProviderId::Tvmaze).key_state,
        KeyState::CoolingDown
    );
    let before = server.counters.tvmaze.load(Ordering::Relaxed);
    assert_eq!(
        runtime
            .block_on(malformed.lookup(&tv_query("Fallback TV", None, None, None)))
            .unwrap(),
        None
    );
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), before);

    // 429 honours Retry-After (1 s clamped to a 30 s cooldown) and skips later.
    let limited_dir = tmp.path().join("limited");
    let limited = test_service(&limited_dir);
    limited.set_endpoints(server.endpoints());
    limited
        .set_provider_enabled(ProviderId::Tvmaze, true)
        .unwrap();
    let error = runtime
        .block_on(limited.lookup(&tv_query("Ratelimit TV", None, None, None)))
        .unwrap_err();
    assert!(error.to_lowercase().contains("rate limit"), "{error}");
    assert_eq!(
        limited.status(ProviderId::Tvmaze).key_state,
        KeyState::CoolingDown
    );
    let before = server.counters.tvmaze.load(Ordering::Relaxed);
    let _ = runtime
        .block_on(limited.lookup(&tv_query("Fallback TV", None, None, None)))
        .unwrap();
    assert_eq!(server.counters.tvmaze.load(Ordering::Relaxed), before);
}

#[test]
fn anilist_matches_alternate_titles_seasons_and_absolute_numbering() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let service = test_service(&tmp.path().join("data"));
    service.set_endpoints(server.endpoints());
    let runtime = test_runtime();

    // AniList is anime-only and disabled by default.
    assert_eq!(
        runtime
            .block_on(service.lookup(&anime_query(
                "Attack on Titan",
                Some(2017),
                Some(2),
                Some(1),
                VideoFormat::TvEpisode
            )))
            .unwrap(),
        None
    );
    assert_eq!(server.counters.anilist.load(Ordering::Relaxed), 0);

    service
        .set_provider_enabled(ProviderId::Anilist, true)
        .unwrap();

    // Season-aware match: the explicit "Season 2" entry wins over season one.
    let matched = runtime
        .block_on(service.lookup(&anime_query(
            "Attack on Titan",
            Some(2017),
            Some(2),
            Some(1),
            VideoFormat::TvEpisode,
        )))
        .unwrap()
        .expect("season 2 match");
    assert_eq!(matched.provider, "anilist");
    assert_eq!(matched.external_id, "1");
    assert_eq!(matched.title, "Attack on Titan Season 2");
    assert_eq!(matched.overview.as_deref(), Some("Season two plot."));
    assert_eq!(
        matched.poster_url.as_deref(),
        Some("https://img.example/aot2.jpg")
    );
    assert_eq!(
        matched.external_ids.get("anilist").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        matched.external_ids.get("mal").map(String::as_str),
        Some("16498")
    );
    assert_eq!(matched.episode_title.as_deref(), Some("S2 Ep1"));
    assert_eq!(matched.matched_title_field.as_deref(), Some("english"));
    let evidence = matched.evidence.as_ref().expect("evidence");
    assert_eq!(evidence.season_match, "exact");
    assert_eq!(evidence.year_match, "exact");
    assert_eq!(evidence.episode_metadata, "applied");
    assert_eq!(server.counters.anilist.load(Ordering::Relaxed), 1);

    // Cached search: no extra request or quota.
    let _ = runtime
        .block_on(service.lookup(&anime_query(
            "Attack on Titan",
            Some(2017),
            Some(2),
            Some(1),
            VideoFormat::TvEpisode,
        )))
        .unwrap();
    assert_eq!(server.counters.anilist.load(Ordering::Relaxed), 1);
    assert_eq!(service.status(ProviderId::Anilist).usage_today, 1);

    // Romaji local title matches the romaji alternate title.
    let romaji = runtime
        .block_on(service.lookup(&anime_query(
            "Shingeki no Kyojin",
            Some(2013),
            None,
            None,
            VideoFormat::TvEpisode,
        )))
        .unwrap()
        .expect("romaji match");
    assert_eq!(romaji.title, "Attack on Titan");
    assert_eq!(romaji.matched_title.as_deref(), Some("Shingeki no Kyojin"));
    assert_eq!(romaji.matched_title_field.as_deref(), Some("romaji"));

    // Absolute season numbering beyond this entry: keep the series match but
    // never invent episode metadata.
    let absolute = runtime
        .block_on(service.lookup(&anime_query(
            "Absolute Numbering",
            Some(2020),
            None,
            Some(25),
            VideoFormat::TvEpisode,
        )))
        .unwrap()
        .expect("series match despite absolute numbering");
    assert_eq!(absolute.external_id, "5");
    assert_eq!(absolute.episode_title, None);
    assert_eq!(
        absolute
            .evidence
            .as_ref()
            .map(|evidence| evidence.episode_metadata.as_str()),
        Some("skipped_numbering")
    );

    // Anime film: format MOVIE matches a movie-shaped local query.
    let movie = runtime
        .block_on(service.lookup(&anime_query(
            "Anime Movie",
            Some(2019),
            None,
            None,
            VideoFormat::FeatureFilm,
        )))
        .unwrap()
        .expect("anime movie");
    assert_eq!(movie.external_id, "6");
    assert_eq!(movie.overview.as_deref(), Some("Movie plot"));
    assert_eq!(
        movie.poster_url.as_deref(),
        Some("https://img.example/movie.jpg")
    );

    // Connectivity test uses the POST GraphQL endpoint.
    let tested = runtime.block_on(service.test_provider(ProviderId::Anilist, None));
    assert!(tested.ok, "{tested:?}");
}

#[test]
fn anilist_year_filter_retry_is_cached_and_counted() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let service = test_service(&tmp.path().join("data"));
    service.set_endpoints(server.endpoints());
    service
        .set_provider_enabled(ProviderId::Anilist, true)
        .unwrap();
    let runtime = test_runtime();
    let matched = runtime
        .block_on(service.lookup(&anime_query(
            "Year Filter Trap",
            Some(2017),
            None,
            None,
            VideoFormat::TvEpisode,
        )))
        .unwrap()
        .expect("retry without year finds a match");
    assert_eq!(matched.external_id, "7");
    // Year-filtered request (empty) + unfiltered retry: both count.
    assert_eq!(server.counters.anilist.load(Ordering::Relaxed), 2);
    assert_eq!(service.status(ProviderId::Anilist).usage_today, 2);
    let _ = runtime
        .block_on(service.lookup(&anime_query(
            "Year Filter Trap",
            Some(2017),
            None,
            None,
            VideoFormat::TvEpisode,
        )))
        .unwrap();
    assert_eq!(server.counters.anilist.load(Ordering::Relaxed), 2);
}

#[test]
fn anilist_classifies_graphql_errors_rate_limits_and_malformed_bodies() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let runtime = test_runtime();

    let cases = [
        (
            "AniGraphQLError",
            "reported an error",
            KeyState::CoolingDown,
        ),
        ("AniRateBody", "rate limit", KeyState::CoolingDown),
        ("AniRateHttp", "rate limit", KeyState::CoolingDown),
        ("Malformed AniList", "unreadable", KeyState::CoolingDown),
    ];
    for (index, (title, expected_message, expected_state)) in cases.into_iter().enumerate() {
        let dir = tmp.path().join(format!("case-{index}"));
        let service = test_service(&dir);
        service.set_endpoints(server.endpoints());
        service
            .set_provider_enabled(ProviderId::Anilist, true)
            .unwrap();
        let error = runtime
            .block_on(service.lookup(&anime_query(
                title,
                None,
                None,
                None,
                VideoFormat::TvEpisode,
            )))
            .unwrap_err();
        assert!(error.contains("AniList"), "{title}: {error}");
        assert!(
            error.to_lowercase().contains(expected_message),
            "{title}: {error}"
        );
        assert!(!error.contains("http://"), "{title}: {error}");
        assert!(!error.contains("Too Many Requests"), "{title}: {error}");
        assert_eq!(
            service.status(ProviderId::Anilist).key_state,
            expected_state
        );
        assert_eq!(service.status(ProviderId::Anilist).cached_responses, 0);
    }
}

#[test]
fn tmdb_retries_transient_failures_and_counts_every_attempt() {
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let service = test_service(&tmp.path().join("data"));
    service.set_endpoints(server.endpoints());
    service.set_key(ProviderId::Tmdb, "good-key").unwrap();
    let runtime = test_runtime();

    let matched = runtime
        .block_on(service.lookup(&movie_query("Flaky Movie", Some(2022))))
        .unwrap()
        .expect("retry succeeds");
    assert_eq!(matched.external_id, "555");
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), 2);
    assert_eq!(service.status(ProviderId::Tmdb).usage_today, 2);
    assert!(service.status(ProviderId::Tmdb).enabled);

    // Cached result: no further requests.
    let _ = runtime
        .block_on(service.lookup(&movie_query("Flaky Movie", Some(2022))))
        .unwrap();
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), 2);

    // Malformed body: distinct failure, not cached, cools down.
    let error = runtime
        .block_on(service.lookup(&movie_query("Malformed Movie", None)))
        .unwrap_err();
    assert!(error.contains("TMDB"), "{error}");
    assert!(error.contains("unreadable"), "{error}");
    assert!(!error.contains("http://"), "{error}");
    assert_eq!(service.status(ProviderId::Tmdb).cached_responses, 1);
    assert_eq!(service.status(ProviderId::Tmdb).usage_today, 3);
    assert_eq!(
        service.status(ProviderId::Tmdb).key_state,
        KeyState::CoolingDown
    );
    let before = server.counters.tmdb.load(Ordering::Relaxed);
    assert_eq!(
        runtime
            .block_on(service.lookup(&movie_query("Another Movie", None)))
            .unwrap(),
        None
    );
    assert_eq!(server.counters.tmdb.load(Ordering::Relaxed), before);
}

#[test]
fn availability_uses_tmdb_cache_and_requires_only_a_tmdb_key() {
    use torrent_video_player::media::availability::{self, OfferType};
    use torrent_video_player::media::external::ExternalKind;
    let tmp = tempfile::tempdir().unwrap();
    let server = MockProviders::start();
    let service = test_service(&tmp.path().join("data"));
    service.set_endpoints(server.endpoints());
    let runtime = test_runtime();

    // No key: availability is unavailable, no request.
    let error = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "US"))
        .unwrap_err();
    assert!(error.contains("not configured"), "{error}");
    assert_eq!(server.counters.tmdb_watch.load(Ordering::Relaxed), 0);

    service.set_key(ProviderId::Tmdb, "good-key").unwrap();
    let info = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "us"))
        .unwrap()
        .expect("US availability");
    assert_eq!(info.region, "US");
    assert_eq!(
        info.link.as_deref(),
        Some("https://www.themoviedb.org/movie/4242/watch?locale=US")
    );
    assert_eq!(info.offers.len(), 4);
    assert!(
        info.offers
            .iter()
            .any(|offer| offer.provider_name == "Netflix" && offer.offer_type == OfferType::Stream)
    );
    assert!(info
        .offers
        .iter()
        .any(|offer| offer.provider_name == "Google Play" && offer.offer_type == OfferType::Buy));
    assert_eq!(server.counters.tmdb_watch.load(Ordering::Relaxed), 1);
    assert_eq!(service.status(ProviderId::Tmdb).usage_today, 1);

    // Region switch and a region without data reuse the same cached response.
    let germany = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "DE"))
        .unwrap()
        .expect("DE availability");
    assert_eq!(germany.offers.len(), 1);
    assert_eq!(germany.offers[0].provider_name, "Prime Video");
    let france = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "FR"))
        .unwrap();
    assert!(france.is_none());
    assert_eq!(server.counters.tmdb_watch.load(Ordering::Relaxed), 1);
    assert_eq!(service.status(ProviderId::Tmdb).usage_today, 1);

    // Invalid region and invalid id are rejected before any request.
    let error = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "USA"))
        .unwrap_err();
    assert!(error.contains("two-letter"), "{error}");
    let error = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "abc", "US"))
        .unwrap_err();
    assert!(error.contains("invalid TMDB id"), "{error}");
    assert_eq!(server.counters.tmdb_watch.load(Ordering::Relaxed), 1);

    // Removing the key clears the provider cache (including availability).
    service.remove_key(ProviderId::Tmdb);
    assert_eq!(service.status(ProviderId::Tmdb).cached_responses, 0);
    let error = runtime
        .block_on(service.fetch_availability(ExternalKind::Movie, "4242", "US"))
        .unwrap_err();
    assert!(error.contains("not configured"), "{error}");

    // Required attribution is documented in the module constants.
    assert!(availability::ATTRIBUTION.contains("JustWatch"));
    assert!(availability::TMDB_ATTRIBUTION.contains("not endorsed or certified by TMDB"));
}

#[test]
fn legacy_providers_json_loads_and_keeps_keys_and_keyless_flags() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    // Old file shape: only keys and usage, no "enabled" map.
    std::fs::write(
        data_dir.join("providers.json"),
        r#"{"keys":{"tmdb":"legacy-secret-key"},"usage":{"omdb":{"day":20000,"count":5}}}"#,
    )
    .unwrap();
    let service = ProviderService::new(&data_dir, None, true);
    let tmdb = service.status(ProviderId::Tmdb);
    assert_eq!(tmdb.key_state, KeyState::Configured);
    assert!(tmdb.enabled);
    for provider in [ProviderId::Tvmaze, ProviderId::Anilist] {
        assert_eq!(service.status(provider).key_state, KeyState::Disabled);
    }
    assert!(!format!("{service:?}").contains("legacy-secret-key"));
    assert!(!format!("{:?}", service.statuses()).contains("legacy-secret-key"));

    // Enabling a keyless provider writes the new field and keeps the key.
    service
        .set_provider_enabled(ProviderId::Tvmaze, true)
        .unwrap();
    let stored = std::fs::read_to_string(data_dir.join("providers.json")).unwrap();
    assert!(stored.contains("legacy-secret-key"));
    let reloaded = ProviderService::new(&data_dir, None, true);
    assert_eq!(
        reloaded.status(ProviderId::Tmdb).key_state,
        KeyState::Configured
    );
    assert_eq!(
        reloaded.status(ProviderId::Tvmaze).key_state,
        KeyState::Configured
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(data_dir.join("providers.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
