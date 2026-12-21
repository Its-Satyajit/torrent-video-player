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
    omdb: AtomicUsize,
    poster: AtomicUsize,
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
            omdb: AtomicUsize::new(0),
            poster: AtomicUsize::new(0),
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
                let mut buffer = [0u8; 8192];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let target = request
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

                let (status, content_type, payload): (&str, &str, Vec<u8>) = if path
                    == "/images/poster.png"
                {
                    thread_counters.poster.fetch_add(1, Ordering::Relaxed);
                    ("200 OK", "image/png", poster.clone())
                } else if path.starts_with("/3/") {
                    thread_counters.tmdb.fetch_add(1, Ordering::Relaxed);
                    if api_key == "bad-key" {
                        json_response(
                            "401 Unauthorized",
                            r#"{"status_message":"Invalid API key: bad-key"}"#,
                        )
                    } else if api_key == "rate-limited-key" {
                        (
                            "429 Too Many Requests",
                            "application/json",
                            b"{\"status_message\":\"rate limited\"}".to_vec(),
                        )
                    } else if path == "/3/configuration" {
                        json_response("200 OK", r#"{"images":{"secure_base_url":"x"}}"#)
                    } else if path == "/3/search/movie" {
                        match params.get("query").map(String::as_str) {
                            Some("Fallback Title") | Some("Rate Title") => {
                                json_response("200 OK", r#"{"results":[]}"#)
                            }
                            _ => json_response(
                                "200 OK",
                                r#"{"results":[{"id":4242,"title":"Adventure Movie","release_date":"2023-07-01","genre_ids":[28,12],"overview":"A mock external overview.","poster_path":"/poster.png"}]}"#,
                            ),
                        }
                    } else {
                        json_response("200 OK", r#"{"results":[]}"#)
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

                let mut extra = String::new();
                if api_key == "rate-limited-key" {
                    extra.push_str("Retry-After: 1\r\n");
                }
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
                    payload.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&payload);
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
        }
    }
}

impl Drop for MockProviders {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn json_response(
    status: &'static str,
    body: &'static str,
) -> (&'static str, &'static str, Vec<u8>) {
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
    assert_eq!(statuses.len(), 2);
    for status in &statuses {
        assert_eq!(status.key_state, KeyState::NotConfigured);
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
