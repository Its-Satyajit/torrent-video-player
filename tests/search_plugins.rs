//! Compatibility tests for qBittorrent Nova 3 search plugins.
//!
//! Every case runs through the vendored upstream runtime (`assets/nova3/`,
//! qBittorrent release-5.3.1) with a real Python process — nothing here mocks
//! Nova's discovery, import or result format.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use torrent_video_player::core::events::AppEvent;
use torrent_video_player::persistence::Database;
use torrent_video_player::search::{
    EngineReport, PluginUpdateOutcome, SearchPluginManager, SearchRequest,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/plugins")
        .join(name)
}

struct Harness {
    tmp: tempfile::TempDir,
    manager: SearchPluginManager,
}

impl Harness {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tempdir");
        let data_dir = tmp.path().join("data");
        let db = Database::open(&data_dir.join("library.sqlite3"))
            .ok()
            .map(Arc::new);
        let manager = SearchPluginManager::new(&data_dir, db);
        assert!(
            manager.python().is_ok(),
            "compatibility tests need Python 3.13+: {:?}",
            manager.python().err()
        );
        Self { tmp, manager }
    }

    fn data_dir(&self) -> PathBuf {
        self.tmp.path().join("data")
    }

    fn install(&mut self, name: &str) -> String {
        let plugin = self
            .manager
            .install_file(&fixture(name), None)
            .unwrap_or_else(|e| panic!("install {name} failed: {e}"));
        plugin.engine
    }

    fn search(
        &mut self,
        query: &str,
        category: &str,
        engines: &[&str],
    ) -> (
        Vec<torrent_video_player::search::SearchResult>,
        Vec<EngineReport>,
        bool,
    ) {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.manager.search(
            SearchRequest {
                query: query.to_string(),
                category: category.to_string(),
                engines: engines.iter().map(|e| e.to_string()).collect(),
            },
            1,
            cancel,
            tx,
        );
        // Engines stream their own result sets first; the final event carries
        // the merged, deduplicated union.
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(AppEvent::SearchFinished {
                    results,
                    reports,
                    cancelled,
                    ..
                }) => return (results, reports, cancelled),
                Ok(AppEvent::SearchEngineFinished { .. }) => continue,
                Ok(_) => continue,
                Err(error) => panic!("unexpected search event: {error:?}"),
            }
        }
    }

    /// Run a search and return the streamed per-engine events in arrival order.
    fn search_streamed(
        &mut self,
        query: &str,
        engines: &[&str],
    ) -> Vec<(
        String,
        usize,
        usize,
        Vec<torrent_video_player::search::SearchResult>,
    )> {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.manager.search(
            SearchRequest {
                query: query.to_string(),
                category: "all".to_string(),
                engines: engines.iter().map(|e| e.to_string()).collect(),
            },
            1,
            cancel,
            tx,
        );
        let mut streamed = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(AppEvent::SearchEngineFinished {
                    completed,
                    total,
                    results,
                    report,
                    ..
                }) => streamed.push((report.engine, completed, total, results)),
                Ok(AppEvent::SearchFinished { .. }) => return streamed,
                Ok(_) => continue,
                Err(error) => panic!("unexpected search event: {error:?}"),
            }
        }
    }
}

/// Minimal HTTP/1.1 server for plugin-URL installs and `helpers.download_file`.
fn serve(routes: Vec<(&'static str, &'static str, Vec<u8>)>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test server");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0u8; 2048];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]);
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            let found = routes
                .iter()
                .find(|(route, _, _)| *route == path)
                .or_else(|| routes.first());
            match found {
                Some((_, mime, body)) => {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(body);
                }
                None => {
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                }
            }
            let _ = stream.flush();
        }
    });
    addr
}

/// Minimal HTTP/1.1 server whose response body can be changed between requests.
/// `None` switches it to a 404 so update failures can be exercised.
fn serve_mutable(initial: Vec<u8>) -> (SocketAddr, Arc<Mutex<Option<Vec<u8>>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test server");
    let addr = listener.local_addr().unwrap();
    let body = Arc::new(Mutex::new(Some(initial)));
    let shared = body.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0u8; 2048];
            let _ = stream.read(&mut buffer);
            let current = shared.lock().unwrap().clone();
            match current {
                Some(body) => {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/x-python\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(&body);
                }
                None => {
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                }
            }
            let _ = stream.flush();
        }
    });
    (addr, body)
}

fn minimal_with_version(version: &str) -> Vec<u8> {
    let source = std::fs::read_to_string(fixture("minimal.py")).unwrap();
    source
        .replace("# VERSION: 1.0", &format!("# VERSION: {version}"))
        .into_bytes()
}

const TORRENT_BYTES: &[u8] =
    b"d8:announce14:http://t.ex/an4:infod6:lengthi1024e4:name4:mov12:piece lengthi16384eee";

#[test]
fn minimal_plugin_installs_through_nova_and_searches() {
    let mut h = Harness::new();
    let plugin = h
        .manager
        .install_file(&fixture("minimal.py"), None)
        .unwrap();
    assert_eq!(plugin.engine, "minimal");
    assert_eq!(plugin.name, "Minimal Test Engine");
    assert_eq!(plugin.site_url, "https://minimal.example/");
    assert_eq!(plugin.version.as_deref(), Some("1.0"));
    assert_eq!(
        plugin.author.as_deref(),
        Some("Test Suite <tests@example.org>")
    );
    assert!(plugin.enabled);
    assert_eq!(plugin.last_error, None);
    assert_eq!(
        plugin.categories,
        Vec::<String>::new(),
        "only 'all' declared"
    );

    let (results, reports, cancelled) = h.search("anything", "all", &["minimal"]);
    assert!(!cancelled);
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].error, None);
    assert_eq!(results.len(), 1);
    let result = &results[0];
    assert_eq!(result.name, "Minimal Movie 1080p");
    assert_eq!(result.size_bytes, 1_610_612_736, "1.5 GB in bytes");
    assert_eq!(result.seeds, 12);
    assert_eq!(result.leech, 3);
    assert_eq!(
        result.desc_link.as_deref(),
        Some("https://minimal.example/p/1")
    );
    assert_eq!(result.pub_date, Some(1_700_000_000));
    assert_eq!(result.engine, "minimal");
    assert_eq!(result.engine_name, "Minimal Test Engine");
    assert!(torrent_video_player::search::is_magnet(&result.link));
}

#[test]
fn legacy_plugins_importing_headers_helper_still_load_and_search() {
    let mut h = Harness::new();
    h.install("legacyheaders.py");
    let (results, reports, _) = h.search("q", "all", &["legacyheaders"]);
    assert!(
        reports.iter().all(|report| report.error.is_none()),
        "legacy helpers.headers import must load: {reports:?}"
    );
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].name, "Legacy Headers Movie 1080p");
}

#[test]
fn multiple_categories_are_declared_and_filter_searches() {
    let mut h = Harness::new();
    h.install("multcat.py");
    let plugin = &h.manager.plugins()[0];
    assert_eq!(
        plugin.categories,
        vec!["movies".to_string(), "music".to_string(), "tv".to_string()]
    );

    // The plugin runs for the categories it declares ...
    let (results, _, _) = h.search("q", "tv", &["multcat"]);
    assert_eq!(results[0].name, "Multi tv result");
    let (results, _, _) = h.search("q", "all", &[]);
    assert_eq!(results[0].name, "Multi all result");

    // ... and is not asked for categories it does not declare.
    let request = |category: &str| SearchRequest {
        query: "q".into(),
        category: category.into(),
        engines: Vec::new(),
    };
    assert_eq!(h.manager.resolve_engines(&request("movies")).len(), 1);
    assert_eq!(h.manager.resolve_engines(&request("software")).len(), 0);
}

#[test]
fn unicode_and_pipe_titles_round_trip() {
    let mut h = Harness::new();
    h.install("unicode.py");
    h.install("pipe.py");
    let (results, reports, _) = h.search("q", "all", &[]);
    assert!(reports.iter().all(|r| r.error.is_none()), "{reports:?}");
    let unicode = results.iter().find(|r| r.engine == "unicode").unwrap();
    assert_eq!(unicode.name, "Amélie — 日本語 タイトル ✓ 1080p");
    assert_eq!(
        unicode.desc_link.as_deref(),
        Some("https://unicode.example/p/ünicode")
    );
    let pipe = results.iter().find(|r| r.engine == "pipe").unwrap();
    assert_eq!(pipe.name, "Movie | Remastered | 1999");
}

#[test]
fn missing_optional_metadata_becomes_unknown() {
    let mut h = Harness::new();
    h.install("optional.py");
    let (results, _, _) = h.search("q", "all", &["optional"]);
    let result = &results[0];
    assert_eq!(result.name, "Bare Result");
    assert_eq!(result.size_bytes, -1);
    assert_eq!(result.seeds, -1);
    assert_eq!(result.leech, -1);
    assert_eq!(result.desc_link, None);
    assert_eq!(result.pub_date, None);
}

#[test]
fn magnet_and_torrent_url_results_are_distinguished() {
    let mut h = Harness::new();
    h.install("minimal.py");
    h.install("torrenturl.py");
    let (results, _, _) = h.search("q", "all", &[]);
    let magnet = results.iter().find(|r| r.engine == "minimal").unwrap();
    let url = results.iter().find(|r| r.engine == "torrenturl").unwrap();
    assert!(torrent_video_player::search::is_magnet(&magnet.link));
    assert!(
        !torrent_video_player::search::is_magnet(&url.link) && url.link.starts_with("http://"),
        "direct torrent link stays a URL: {}",
        url.link
    );
}

#[test]
fn default_download_file_helper_is_used_for_plain_torrent_links() {
    let mut h = Harness::new();
    h.install("torrenturl.py");
    // Route: the plugin has no download_torrent(), so nova2dl.py falls back
    // to helpers.download_file(url).
    let addr = serve(vec![(
        "/",
        "application/x-bittorrent",
        TORRENT_BYTES.to_vec(),
    )]);
    let link = format!("http://{addr}/anything.torrent");
    let path = h
        .manager
        .download_torrent("torrenturl", &link)
        .expect("download through helpers.download_file");
    assert!(path.starts_with(h.data_dir().join("search").join("torrents")));
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes, TORRENT_BYTES);
}

#[test]
fn plugin_custom_download_torrent_handler_is_used() {
    let mut h = Harness::new();
    h.install("customdl.py");
    // No network is reachable at this URL: only the plugin's own
    // download_torrent() can produce the marker torrent.
    let path = h
        .manager
        .download_torrent("customdl", "https://customdl.example/torrent/42")
        .expect("custom handler");
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        bytes.windows(12).any(|w| w == b"custommarker"),
        "custom download_torrent() output expected, got {:?}",
        String::from_utf8_lossy(&bytes)
    );
    assert!(torrent_video_player::search::looks_like_torrent(&bytes));
}

#[test]
fn non_torrent_download_result_is_rejected() {
    let mut h = Harness::new();
    h.install("torrenturl.py");
    let addr = serve(vec![(
        "/",
        "text/html",
        b"<html>login required</html>".to_vec(),
    )]);
    let error = h
        .manager
        .download_torrent("torrenturl", &format!("http://{addr}/x"))
        .expect_err("HTML must not be accepted as a torrent");
    assert!(error.contains("not a valid .torrent"), "{error}");
}

#[test]
fn plugin_exception_is_reported_per_engine_without_hiding_other_results() {
    let mut h = Harness::new();
    h.install("boom.py");
    h.install("minimal.py");
    let (results, reports, _) = h.search("q", "all", &[]);
    let boom = reports.iter().find(|r| r.engine == "boom").unwrap();
    assert!(
        boom.error
            .as_deref()
            .is_some_and(|e| e.contains("exploded")),
        "plugin traceback should reach the report: {boom:?}"
    );
    let minimal = reports.iter().find(|r| r.engine == "minimal").unwrap();
    assert_eq!(minimal.error, None);
    assert_eq!(minimal.result_count, 1);
    assert_eq!(results.len(), 1, "the healthy engine's result survives");
    assert_eq!(results[0].engine, "minimal");
}

#[test]
fn plugin_with_unsupported_import_is_rejected_at_install() {
    let mut h = Harness::new();
    let error = h
        .manager
        .install_file(&fixture("badimport.py"), None)
        .expect_err("an unimportable plugin must not be installed");
    assert!(
        error.contains("this_module_definitely_does_not_exist_12345"),
        "the import error should name the missing module: {error}"
    );
    assert!(
        !h.data_dir()
            .join("search/nova3/engines/badimport.py")
            .exists(),
        "rejected plugin must not stay in engines/"
    );
    assert!(h.manager.plugins().iter().all(|p| p.engine != "badimport"));
}

#[test]
fn malformed_plugin_file_is_rejected() {
    let mut h = Harness::new();
    let error = h
        .manager
        .install_file(&fixture("malformed.py"), None)
        .expect_err("a syntax error must be rejected");
    assert!(error.contains("failed to load"), "{error}");
    assert!(
        !h.data_dir()
            .join("search/nova3/engines/malformed.py")
            .exists()
    );
}

#[test]
fn packaged_archives_and_non_python_files_are_rejected() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("plugin.zip");
    std::fs::write(&archive, b"PK\x03\x04not really").unwrap();
    let error = h.manager.install_file(&archive, None).unwrap_err();
    assert!(error.contains("archive"), "{error}");

    let text = dir.path().join("readme.txt");
    std::fs::write(&text, b"not a plugin").unwrap();
    let error = h.manager.install_file(&text, None).unwrap_err();
    assert!(error.contains(".py"), "{error}");

    let bad_name = dir.path().join("bad-name.py");
    std::fs::write(&bad_name, b"class x: pass").unwrap();
    let error = h.manager.install_file(&bad_name, None).unwrap_err();
    assert!(error.contains("Python identifier"), "{error}");
}

#[test]
fn install_from_url_fetches_and_verifies_the_plugin() {
    let mut h = Harness::new();
    let source = std::fs::read(fixture("minimal.py")).unwrap();
    let addr = serve(vec![("/minimal.py", "text/x-python", source)]);
    let url = format!("http://{addr}/minimal.py");
    let plugin = h.manager.install_url(&url).expect("install from URL");
    assert_eq!(plugin.engine, "minimal");
    assert_eq!(plugin.source_url.as_deref(), Some(url.as_str()));
    assert_eq!(plugin.last_error, None);
    let (results, _, _) = h.search("q", "all", &["minimal"]);
    assert_eq!(results.len(), 1);

    let error = h
        .manager
        .install_url(&format!("http://{addr}/readme.txt"))
        .expect_err("non-.py URL is rejected");
    assert!(error.contains(".py"), "{error}");
    assert!(h.manager.install_url("ftp://example.org/x.py").is_err());
}

#[test]
fn install_from_url_retries_transient_server_errors() {
    let source = std::fs::read(fixture("minimal.py")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test server");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut attempts = 0;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0u8; 2048];
            let _ = stream.read(&mut buffer);
            attempts += 1;
            if attempts == 1 {
                let _ = stream.write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/x-python\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    source.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&source);
            }
            let _ = stream.flush();
        }
    });
    let mut h = Harness::new();
    let plugin = h
        .manager
        .install_url(&format!("http://{addr}/minimal.py"))
        .expect("transient 503 is retried");
    assert_eq!(plugin.engine, "minimal");
}

#[test]
fn disabled_plugins_do_not_run_and_can_be_removed() {
    let mut h = Harness::new();
    h.install("minimal.py");
    h.manager.set_enabled("minimal", false).unwrap();
    let request = SearchRequest {
        query: "q".into(),
        category: "all".into(),
        engines: Vec::new(),
    };
    assert!(h.manager.resolve_engines(&request).is_empty());
    h.manager.set_enabled("minimal", true).unwrap();
    assert_eq!(h.manager.resolve_engines(&request).len(), 1);

    h.manager.remove("minimal").unwrap();
    assert!(h.manager.plugins().is_empty());
    assert!(
        !h.data_dir()
            .join("search/nova3/engines/minimal.py")
            .exists()
    );
    // The database row is gone too, so a fresh manager does not resurrect it.
    let reloaded = SearchPluginManager::new(&h.data_dir(), None);
    assert!(reloaded.plugins().is_empty());
}

#[test]
fn duplicate_links_from_two_engines_collapse_to_one_result() {
    let mut h = Harness::new();
    h.install("minimal.py");
    // A second engine returning the same magnet link with more seeds.
    let dir = tempfile::tempdir().unwrap();
    let dupe = dir.path().join("dupe.py");
    std::fs::write(
        &dupe,
        r#"from novaprinter import prettyPrinter
class dupe:
    name = "Dupe Engine"
    url = "https://dupe.example/"
    supported_categories = {'all': 'all'}
    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=minimal',
            'name': 'Dupe copy',
            'size': -1,
            'seeds': 999,
            'leech': 0,
            'engine_url': self.url,
        })
"#,
    )
    .unwrap();
    h.manager.install_file(&dupe, None).unwrap();
    let (results, _, _) = h.search("q", "all", &[]);
    assert_eq!(results.len(), 1, "same link, one row");
    assert_eq!(results[0].seeds, 999, "the copy with more seeds wins");
}

#[test]
fn slow_plugin_times_out_without_blocking_the_search() {
    let mut h = Harness::new();
    h.manager.set_timeouts(
        Duration::from_millis(800),
        Duration::from_secs(20),
        Duration::from_secs(20),
    );
    h.install("slow.py");
    let started = Instant::now();
    let (results, reports, cancelled) = h.search("q", "all", &["slow"]);
    assert!(results.is_empty());
    assert!(!cancelled);
    assert!(
        reports[0]
            .error
            .as_deref()
            .is_some_and(|e| e.contains("timed out")),
        "{reports:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "timeout must cut the plugin off: {:?}",
        started.elapsed()
    );
}

#[test]
fn running_search_can_be_cancelled() {
    let mut h = Harness::new();
    h.manager.set_timeouts(
        Duration::from_secs(30),
        Duration::from_secs(20),
        Duration::from_secs(20),
    );
    h.install("slow.py");
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    h.manager.search(
        SearchRequest {
            query: "q".into(),
            category: "all".into(),
            engines: vec!["slow".into()],
        },
        7,
        cancel.clone(),
        tx,
    );
    std::thread::sleep(Duration::from_millis(400));
    cancel.store(true, Ordering::Relaxed);
    let started = Instant::now();
    let event = match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(event) => event,
        Err(RecvTimeoutError::Timeout) => panic!("cancelled search never finished"),
        Err(other) => panic!("channel error: {other:?}"),
    };
    match event {
        AppEvent::SearchFinished {
            request_id,
            results,
            cancelled,
            ..
        } => {
            assert_eq!(request_id, 7);
            assert!(results.is_empty());
            assert!(cancelled, "cancellation is reported to the UI");
        }
        other => panic!("unexpected event: {other:?}"),
    }
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn search_query_and_category_reach_the_plugin() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let echo = dir.path().join("echo.py");
    std::fs::write(
        &echo,
        r#"from novaprinter import prettyPrinter
class echo:
    name = "Echo Engine"
    url = "https://echo.example/"
    supported_categories = {'all': 'all', 'movies': 'movies'}
    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:ffffffffffffffffffffffffffffffffffffffff',
            'name': f'{what}|{cat}',
            'size': -1, 'seeds': 1, 'leech': 0, 'engine_url': self.url,
        })
"#,
    )
    .unwrap();
    h.manager.install_file(&echo, None).unwrap();
    let (results, _, _) = h.search("the matrix", "movies", &["echo"]);
    // Nova percent-encodes the query before calling search(); the name is
    // percent-decoded back by our parser, so the plugin saw an encoded query.
    assert!(
        results[0].name.ends_with("|movies"),
        "category must reach the plugin: {}",
        results[0].name
    );
    assert!(
        results[0].name.contains("the%20matrix"),
        "Nova passes the quoted query: {}",
        results[0].name
    );
}

/// Smoke test against real community plugins from the qBittorrent wiki list.
///
/// Ignored by default: it needs network access and a directory of downloaded
/// plugin `.py` files. Run with:
///
/// ```sh
/// TVP_REAL_PLUGIN_DIR=/path/to/plugins \
/// TVP_REAL_PLUGIN_QUERY="ubuntu" \
///   cargo test --test search_plugins real_community_plugins -- --ignored --nocapture
/// ```
///
/// It never asserts that a third-party site answers; it asserts that every
/// plugin either works or produces a clear, attributed failure.
#[test]
fn multi_threaded_plugin_with_many_workers_runs_under_memory_cap() {
    let mut h = Harness::new();
    let engine = h.install("threads.py");
    let (results, reports, cancelled) = h.search("fixture", "all", &[]);
    assert!(!cancelled);
    assert_eq!(results.len(), 1, "reports: {reports:?}");
    assert_eq!(results[0].name, "Thread Fixture Release");
    let report = reports.iter().find(|r| r.engine == engine).unwrap();
    assert_eq!(report.result_count, 1);
    assert_eq!(report.malformed, 0);
    assert_eq!(
        report.error, None,
        "80 Python threads must fit the plugin address-space cap"
    );
}

#[test]
#[ignore = "needs network and downloaded community plugins"]
fn real_community_plugins_smoke() {
    let dir = std::env::var("TVP_REAL_PLUGIN_DIR")
        .expect("set TVP_REAL_PLUGIN_DIR to a folder of qBittorrent plugin .py files");
    let query = std::env::var("TVP_REAL_PLUGIN_QUERY").unwrap_or_else(|_| "ubuntu".to_string());
    let mut h = Harness::new();
    let mut installed = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("py") {
            continue;
        }
        match h.manager.install_file(&path, None) {
            Ok(plugin) => {
                println!(
                    "INSTALLED engine={} name={:?} version={:?} author={:?} categories={:?}",
                    plugin.engine, plugin.name, plugin.version, plugin.author, plugin.categories
                );
                installed.push(plugin.engine);
            }
            Err(error) => {
                println!(
                    "REJECTED  file={} reason={error}",
                    path.file_name().unwrap().to_string_lossy()
                );
            }
        }
    }
    if installed.is_empty() {
        panic!("no community plugin installed");
    }
    h.manager.set_timeouts(
        Duration::from_secs(25),
        Duration::from_secs(25),
        Duration::from_secs(25),
    );
    let (results, reports, cancelled) = h.search(&query, "all", &[]);
    assert!(!cancelled);
    for report in &reports {
        println!(
            "ENGINE {} ({}): results={} malformed={} elapsed={}ms error={:?}",
            report.engine,
            report.engine_name,
            report.result_count,
            report.malformed,
            report.elapsed_ms,
            report.error
        );
    }
    println!("TOTAL merged results: {}", results.len());
    for result in results.iter().take(5) {
        println!(
            "  [{}] {} | size={} seeds={} leech={} desc={} date={:?}",
            result.engine_name,
            result.name,
            result.size_bytes,
            result.seeds,
            result.leech,
            result.desc_link.is_some(),
            result.pub_date
        );
    }
    // A third-party site answering with no matches is legitimate; what must
    // never happen is a crash, a missing report, or a malformed result count.
    for report in &reports {
        assert!(
            report.malformed == 0 || report.result_count > 0 || report.error.is_some(),
            "engine {} reported malformed records without explanation",
            report.engine
        );
    }
}

/// Write a Nova plugin that sleeps for `delay_ms` and then returns one result
/// with `infohash_char` repeated as its info hash, so several test engines
/// stay distinguishable after deduplication.
fn write_sleeping_plugin(dir: &Path, engine: &str, infohash_char: char, delay_ms: u64) -> PathBuf {
    let path = dir.join(format!("{engine}.py"));
    let source = format!(
        r#"# VERSION: 1.0
# Author: Test Suite
import time
from novaprinter import prettyPrinter


class {engine}:
    name = "{engine} Engine"
    url = "https://{engine}.example/"
    supported_categories = {{'all': 'all'}}

    def search(self, what, cat='all'):
        time.sleep({seconds})
        prettyPrinter({{
            'link': 'magnet:?xt=urn:btih:{hash}',
            'name': '{engine} result',
            'size': 1024,
            'seeds': 1,
            'leech': 0,
            'engine_url': self.url,
        }})
"#,
        seconds = delay_ms as f64 / 1000.0,
        hash = infohash_char.to_string().repeat(40),
    );
    std::fs::write(&path, source).expect("write test plugin");
    path
}

/// Every engine result set reaches the UI the moment that engine finishes, so
/// a fast source is shown while a slow one is still running.
#[test]
fn engines_stream_results_before_the_final_event() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    h.manager
        .install_file(
            &write_sleeping_plugin(dir.path(), "fastengine", 'a', 0),
            None,
        )
        .unwrap();
    h.manager
        .install_file(
            &write_sleeping_plugin(dir.path(), "slowengine", 'b', 900),
            None,
        )
        .unwrap();

    let streamed = h.search_streamed("q", &["fastengine", "slowengine"]);
    assert_eq!(streamed.len(), 2, "one event per engine: {streamed:?}");
    assert_eq!((streamed[0].1, streamed[0].2), (1, 2), "progress counters");
    assert_eq!(
        streamed[0].3.len(),
        1,
        "each streamed event carries that engine's own results"
    );
    assert_eq!(
        streamed[1].3.len(),
        1,
        "the second engine streams its own results"
    );
    assert_eq!(streamed[1].1, 2, "second engine is the last one finished");
}

/// The engine pool never runs more than the configured number of plugin
/// processes at once, so a wide plugin list cannot exhaust the machine.
#[test]
fn engine_concurrency_is_bounded() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    for (engine, hash_char) in [("oneengine", '1'), ("twoengine", '2'), ("threeengine", '3')] {
        h.manager
            .install_file(
                &write_sleeping_plugin(dir.path(), engine, hash_char, 600),
                None,
            )
            .unwrap();
    }
    let engines = ["oneengine", "twoengine", "threeengine"];

    h.manager.set_max_concurrent_engines(1);
    let started = Instant::now();
    let (serial_results, serial_reports, _) = h.search("q", "all", &engines);
    let serial = started.elapsed();
    assert_eq!(serial_results.len(), 3, "{serial_reports:?}");
    assert_eq!(serial_reports.len(), 3);

    h.manager.set_max_concurrent_engines(3);
    let started = Instant::now();
    let (parallel_results, _, _) = h.search("q", "all", &engines);
    let parallel = started.elapsed();
    assert_eq!(parallel_results.len(), 3);

    assert!(
        serial > parallel + Duration::from_millis(600),
        "one-at-a-time search ({serial:?}) must be slower than a pooled one ({parallel:?})"
    );
}

/// Engines queued behind the concurrency limit start in reliability order, so
/// the sources that have proven fast and productive answer first.
#[test]
fn reliability_orders_the_engine_queue() {
    use torrent_video_player::search::Reliability;

    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    for (engine, hash_char) in [("enginea", 'a'), ("engineb", 'b'), ("enginec", 'c')] {
        h.manager
            .install_file(
                &write_sleeping_plugin(dir.path(), engine, hash_char, 0),
                None,
            )
            .unwrap();
    }
    // One slot at a time: the queue order decides the order results arrive in.
    h.manager.set_max_concurrent_engines(1);
    h.manager
        .set_engine_reliability("enginea", "all", Reliability::from_parts(0.2, 5, 900));
    h.manager
        .set_engine_reliability("engineb", "all", Reliability::from_parts(0.9, 5, 900));
    h.manager
        .set_engine_reliability("enginec", "all", Reliability::from_parts(0.5, 5, 900));

    let streamed = h.search_streamed("q", &["enginea", "engineb", "enginec"]);
    let order: Vec<&str> = streamed.iter().map(|event| event.0.as_str()).collect();
    assert_eq!(
        order,
        vec!["engineb", "enginec", "enginea"],
        "highest score runs first, weakest last"
    );
}

#[test]
fn plugin_updates_from_source_url_and_keeps_settings() {
    let mut h = Harness::new();
    let (addr, body) = serve_mutable(minimal_with_version("1.0"));
    let url = format!("http://{addr}/minimal.py");
    let installed = h.manager.install_url(&url).expect("install from URL");
    assert_eq!(installed.version.as_deref(), Some("1.0"));
    let installed_at = installed.installed_at;
    assert_eq!(installed.updated_at, installed_at);
    h.manager.set_enabled("minimal", false).unwrap();

    let outcome = h.manager.update_plugin("minimal").expect("update check");
    assert!(
        matches!(outcome, PluginUpdateOutcome::UpToDate(_)),
        "{outcome:?}"
    );
    assert!(
        outcome.message().contains("up to date"),
        "{}",
        outcome.message()
    );

    *body.lock().unwrap() = Some(minimal_with_version("1.1"));
    // Timestamps have one-second resolution; wait so the update is visible.
    std::thread::sleep(Duration::from_millis(1_100));
    let outcome = h.manager.update_plugin("minimal").expect("update install");
    assert!(outcome.updated(), "{outcome:?}");
    assert_eq!(
        outcome.message(),
        "Updated Minimal Test Engine to v1.1",
        "update message names the new version"
    );
    let plugin = h
        .manager
        .plugins()
        .iter()
        .find(|p| p.engine == "minimal")
        .unwrap();
    assert_eq!(plugin.version.as_deref(), Some("1.1"));
    assert!(
        !plugin.enabled,
        "an update keeps a disabled plugin disabled"
    );
    assert_eq!(plugin.installed_at, installed_at);
    assert!(
        plugin.updated_at > installed_at,
        "an update records a newer last-updated timestamp"
    );
    assert_eq!(plugin.source_url.as_deref(), Some(url.as_str()));
    let reloaded = SearchPluginManager::new(
        &h.data_dir(),
        Some(Arc::new(
            Database::open(&h.data_dir().join("library.sqlite3")).unwrap(),
        )),
    );
    let reloaded = reloaded
        .plugins()
        .iter()
        .find(|p| p.engine == "minimal")
        .unwrap();
    assert_eq!(reloaded.version.as_deref(), Some("1.1"));
    assert!(!reloaded.enabled);
    assert_eq!(reloaded.installed_at, installed_at);
    assert_eq!(reloaded.updated_at, plugin.updated_at);

    // Local-file installs have no source URL to update from.
    let mut local = Harness::new();
    local.install("minimal.py");
    let error = local.manager.update_plugin("minimal").unwrap_err();
    assert!(error.contains("local file"), "{error}");
    assert!(local.manager.update_plugin("missing").is_err());
}

#[test]
fn update_all_from_sources_summarizes_updates_local_skips_and_failures() {
    let mut h = Harness::new();
    let (addr_a, body_a) = serve_mutable(minimal_with_version("1.0"));
    h.manager
        .install_url(&format!("http://{addr_a}/minimal.py"))
        .expect("install minimal");
    let discover = std::fs::read(fixture("discover.py")).unwrap();
    let (addr_b, body_b) = serve_mutable(discover);
    h.manager
        .install_url(&format!("http://{addr_b}/discover.py"))
        .expect("install discover");
    h.install("multcat.py");

    *body_a.lock().unwrap() = Some(minimal_with_version("1.2"));
    *body_b.lock().unwrap() = None;

    let summary = h.manager.update_all_from_sources();
    assert_eq!(summary.updated, vec!["Minimal Test Engine".to_string()]);
    assert_eq!(summary.up_to_date, 0);
    assert_eq!(summary.skipped_local, 1);
    assert_eq!(summary.failed.len(), 1);
    assert_eq!(summary.failed[0].0, "discover");
    assert!(summary.has_failures());
    assert!(
        summary.message().contains("updated Minimal Test Engine"),
        "{}",
        summary.message()
    );
    assert!(
        summary.message().contains("discover:"),
        "{}",
        summary.message()
    );
    assert_eq!(
        h.manager
            .plugins()
            .iter()
            .find(|p| p.engine == "minimal")
            .and_then(|p| p.version.as_deref()),
        Some("1.2")
    );

    let second = h.manager.update_all_from_sources();
    assert!(second.updated.is_empty());
    assert_eq!(second.up_to_date, 1);
    assert_eq!(second.failed.len(), 1);
    assert_eq!(second.skipped_local, 1);
    assert!(second.message().contains("1 up to date"));
}

#[test]
fn coordinator_auto_updates_on_startup_and_manual_command_updates() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let (addr, body) = serve_mutable(minimal_with_version("1.0"));
    let url = format!("http://{addr}/minimal.py");
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let mut manager = SearchPluginManager::new(&data_dir, Some(db));
        manager.install_url(&url).expect("preinstall from URL");
        // A newer source is waiting when the coordinator starts.
        *body.lock().unwrap() = Some(minimal_with_version("1.1"));
    }

    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert!(coordinator.state().settings.plugin_auto_update);
    let plugin_version = |coordinator: &AppCoordinator, engine: &str| {
        coordinator
            .search_plugins()
            .iter()
            .find(|p| p.engine == engine)
            .and_then(|p| p.version.clone())
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if plugin_version(&coordinator, "minimal").as_deref() == Some("1.1") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "startup auto update did not install the changed plugin"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    *body.lock().unwrap() = Some(minimal_with_version("1.2"));
    coordinator.execute(Command::SearchUpdatePlugin {
        engine: "minimal".to_string(),
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if plugin_version(&coordinator, "minimal").as_deref() == Some("1.2") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "manual update command did not install the changed plugin"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let message = coordinator
        .state()
        .search
        .plugin_message
        .clone()
        .expect("update reported a status message");
    assert!(
        message.0.contains("Updated Minimal Test Engine to v1.2"),
        "{}",
        message.0
    );
    assert!(!message.1, "manual update succeeds");
}

#[test]
fn coordinator_installs_multiple_plugin_urls_and_reports_partial_failures() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let (addr_minimal, _) = serve_mutable(std::fs::read(fixture("minimal.py")).unwrap());
    let (addr_discover, _) = serve_mutable(std::fs::read(fixture("discover.py")).unwrap());
    let minimal_url = format!("http://{addr_minimal}/minimal.py");
    let discover_url = format!("http://{addr_discover}/discover.py");

    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.execute(Command::SearchInstallPluginsFromUrls {
        urls: vec![
            minimal_url.clone(),
            discover_url.clone(),
            "ftp://example.org/bad.py".to_string(),
        ],
    });
    let progress = coordinator
        .state()
        .search
        .plugin_progress
        .clone()
        .expect("bulk install reports progress immediately after the command");
    assert_eq!(progress.label, "Installing plugins");
    assert_eq!((progress.done, progress.total), (0, 3));
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        coordinator.process_events();
        let engines: Vec<&str> = coordinator
            .search_plugins()
            .iter()
            .map(|p| p.engine.as_str())
            .collect();
        let message = coordinator.state().search.plugin_message.clone();
        if engines.contains(&"minimal")
            && engines.contains(&"discover")
            && message
                .as_ref()
                .is_some_and(|(text, _)| text.contains("Installed 2 plugins"))
        {
            let (text, is_error) = message.unwrap();
            assert!(is_error, "a failed URL makes the bulk install an error");
            assert!(text.contains("Minimal Test Engine"), "{text}");
            assert!(text.contains("Discover Test Engine"), "{text}");
            assert!(text.contains("ftp://example.org/bad.py"), "{text}");
            assert!(
                coordinator.state().search.plugin_progress.is_none(),
                "progress clears when the bulk install finishes"
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "bulk install did not finish; message={message:?}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    // Repeating the same URLs skips both instead of reinstalling them.
    coordinator.execute(Command::SearchInstallPluginsFromUrls {
        urls: vec![minimal_url.clone(), discover_url, minimal_url.clone()],
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        coordinator.process_events();
        if let Some((text, is_error)) = coordinator.state().search.plugin_message.clone()
            && text.contains("Already installed")
        {
            assert!(!is_error, "{text}");
            assert!(
                text.contains("Minimal Test Engine") && text.contains("Discover Test Engine"),
                "{text}"
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "bulk already-installed check did not finish"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(coordinator.search_plugins().len(), 2);

    // The single-URL path also reports an already-installed URL without
    // re-fetching or reinstalling it.
    coordinator.execute(Command::SearchInstallPluginsFromUrls {
        urls: vec![minimal_url],
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        coordinator.process_events();
        if let Some((text, is_error)) = coordinator.state().search.plugin_message.clone()
            && text.contains("Minimal Test Engine is already installed")
        {
            assert!(!is_error, "{text}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "single already-installed check did not finish"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(coordinator.search_plugins().len(), 2);
}

fn trained_reliability(successes: u32, failures: u32) -> torrent_video_player::search::Reliability {
    use torrent_video_player::search::reliability::{EngineOutcome, Reliability};
    let mut reliability = Reliability::neutral();
    for _ in 0..successes {
        reliability.record(&EngineOutcome {
            ok: true,
            timed_out: false,
            results: 2,
            malformed: 0,
            elapsed_ms: 500,
            reference_ms: None,
        });
    }
    for _ in 0..failures {
        reliability.record(&EngineOutcome {
            ok: false,
            timed_out: false,
            results: 0,
            malformed: 0,
            elapsed_ms: 500,
            reference_ms: None,
        });
    }
    reliability
}

#[test]
fn plugin_returning_the_same_single_result_for_every_query_is_auto_disabled() {
    let mut h = Harness::new();
    h.install("minimal.py");
    for query in ["dune", "matrix", "alien", "heat", "up"] {
        let (_, reports, _) = h.search(query, "all", &["minimal"]);
        // The first run is accepted; every later different query gets the
        // same lone row, which is recorded as a failed run.
        if query != "dune" {
            assert!(
                reports[0]
                    .error
                    .as_deref()
                    .is_some_and(|e| e.contains("same single result")),
                "reports: {reports:?}"
            );
        }
    }
    let disabled = h.manager.auto_disable_unreliable_plugins();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].engine, "minimal");
    assert!(!h.manager.plugins()[0].enabled);
}

#[test]
fn auto_disable_requires_five_failed_samples_and_persists_disable() {
    let mut h = Harness::new();
    h.install("minimal.py");
    h.manager
        .set_engine_reliability("minimal", "all", trained_reliability(0, 4));
    assert!(
        h.manager.auto_disable_unreliable_plugins().is_empty(),
        "four samples are not enough evidence"
    );
    assert!(h.manager.plugins()[0].enabled);

    h.manager
        .set_engine_reliability("minimal", "all", trained_reliability(0, 5));
    let disabled = h.manager.auto_disable_unreliable_plugins();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].engine, "minimal");
    assert_eq!(disabled[0].categories, vec!["all".to_string()]);
    assert_eq!(disabled[0].samples, 5);
    assert_eq!(disabled[0].successes, 0);
    assert_eq!(disabled[0].failures, 5);
    assert_eq!(disabled[0].success_rate, 0.0);
    assert!(
        disabled[0].summary().contains("Minimal Test Engine")
            && disabled[0].summary().contains("all")
            && disabled[0].summary().contains("0/5 succeeded"),
        "{}",
        disabled[0].summary()
    );
    assert!(!h.manager.plugins()[0].enabled);
    assert!(
        h.manager.auto_disable_unreliable_plugins().is_empty(),
        "an already disabled plugin is not reported again"
    );

    let db = Arc::new(Database::open(&h.data_dir().join("library.sqlite3")).unwrap());
    let reloaded = SearchPluginManager::new(&h.data_dir(), Some(db));
    let plugin = reloaded
        .plugins()
        .iter()
        .find(|p| p.engine == "minimal")
        .unwrap();
    assert!(
        !plugin.enabled,
        "auto-disable is persisted like a manual disable"
    );
    // Manual re-enable still works.
    let mut reloaded = reloaded;
    reloaded.set_enabled("minimal", true).unwrap();
    assert!(reloaded.plugins()[0].enabled);
}

#[test]
fn auto_disable_ignores_undeclared_categories_and_legacy_rows() {
    let mut h = Harness::new();
    h.install("multcat.py");
    // multcat only declares movies, tv and music. Failures in undeclared
    // categories are not evidence about the plugin.
    h.manager
        .set_engine_reliability("multcat", "games", trained_reliability(0, 10));
    h.manager
        .set_engine_reliability("multcat", "books", trained_reliability(0, 10));
    h.manager
        .set_engine_reliability("multcat", "software", trained_reliability(0, 10));
    assert!(
        h.manager.auto_disable_unreliable_plugins().is_empty(),
        "only supported categories count"
    );
    assert!(h.manager.plugins()[0].enabled);

    // Legacy rows have samples but no outcome breakdown, so they never
    // trigger auto-disable.
    let legacy = torrent_video_player::search::Reliability::from_parts(0.0, 20, 900);
    h.manager.set_engine_reliability("multcat", "all", legacy);
    h.manager
        .set_engine_reliability("multcat", "movies", legacy);
    h.manager.set_engine_reliability("multcat", "tv", legacy);
    assert!(
        h.manager.auto_disable_unreliable_plugins().is_empty(),
        "legacy rows without outcome breakdown must be ignored"
    );
    assert!(h.manager.plugins()[0].enabled);
}

#[test]
fn auto_disable_protects_plugins_with_a_healthy_supported_category() {
    let mut h = Harness::new();
    h.install("multcat.py");
    h.manager
        .set_engine_reliability("multcat", "tv", trained_reliability(0, 5));
    // Three successes (at least MIN_TRUSTED_SAMPLES) at 100% keep the plugin
    // enabled even though tv failed.
    h.manager
        .set_engine_reliability("multcat", "movies", trained_reliability(3, 0));
    assert!(
        h.manager.auto_disable_unreliable_plugins().is_empty(),
        "a healthy supported category protects the plugin"
    );
    assert!(h.manager.plugins()[0].enabled);

    // Fewer than three samples cannot protect it: aggregate is 2/7 = 28.6%.
    h.manager
        .set_engine_reliability("multcat", "movies", trained_reliability(2, 0));
    let disabled = h.manager.auto_disable_unreliable_plugins();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].samples, 7);
    assert_eq!(disabled[0].successes, 2);
    assert_eq!(disabled[0].failures, 5);
    assert!(disabled[0].success_rate < 0.30);
    let mut categories = disabled[0].categories.clone();
    categories.sort();
    assert_eq!(categories, vec!["movies".to_string(), "tv".to_string()]);
    assert!(!h.manager.plugins()[0].enabled);
}

#[test]
fn coordinator_auto_disables_unreliable_plugin_after_search() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert!(coordinator.state().settings.plugin_auto_disable);

    coordinator.execute(Command::SearchInstallPluginFromFile {
        path: fixture("boom.py"),
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if coordinator
            .state()
            .search
            .plugin_message
            .as_ref()
            .is_some_and(|(text, is_error)| !is_error && text.contains("Installed Broken Engine"))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "plugin install did not finish; message={:?}",
            coordinator.state().search.plugin_message
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    coordinator.execute(Command::SearchSetQuery {
        query: "matrix".to_string(),
    });
    coordinator.execute(Command::SearchSetCategory {
        category: "all".to_string(),
    });
    for attempt in 1..=5 {
        coordinator.execute(Command::SearchRun);
        let request_id = coordinator.state().search.request_id;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            coordinator.process_events();
            let search = &coordinator.state().search;
            if search.request_id == request_id && !search.running {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "search attempt {attempt} did not finish"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
        let plugin = coordinator
            .search_plugins()
            .iter()
            .find(|p| p.engine == "boom")
            .expect("boom plugin is installed");
        if attempt < 5 {
            assert!(plugin.enabled, "no disable before the fifth failed sample");
        }
    }

    let plugin = coordinator
        .search_plugins()
        .iter()
        .find(|p| p.engine == "boom")
        .expect("boom plugin is installed");
    assert!(
        !plugin.enabled,
        "five failed searches auto-disable the plugin"
    );
    let message = coordinator
        .state()
        .search
        .plugin_message
        .clone()
        .expect("auto-disable reports a message");
    assert!(!message.1, "auto-disable is informational, not an error");
    assert!(
        message.0.contains("Auto-disabled 1 unreliable plugin")
            && message.0.contains("Broken Engine")
            && message.0.contains("all")
            && message.0.contains("0/5 succeeded")
            && message.0.contains("Plugins page"),
        "{}",
        message.0
    );
    assert!(
        coordinator
            .state()
            .notification
            .as_ref()
            .is_some_and(|notification| notification.message.contains("Auto-disabled")),
        "the user is notified: {:?}",
        coordinator.state().notification
    );
}

#[test]
fn coordinator_does_not_auto_disable_when_setting_is_off() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.state_mut().settings.plugin_auto_disable = false;

    coordinator.execute(Command::SearchInstallPluginFromFile {
        path: fixture("boom.py"),
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if coordinator
            .state()
            .search
            .plugin_message
            .as_ref()
            .is_some_and(|(text, is_error)| !is_error && text.contains("Installed Broken Engine"))
        {
            break;
        }
        assert!(Instant::now() < deadline, "plugin install did not finish");
        std::thread::sleep(Duration::from_millis(25));
    }

    coordinator.execute(Command::SearchSetQuery {
        query: "matrix".to_string(),
    });
    coordinator.execute(Command::SearchSetCategory {
        category: "all".to_string(),
    });
    for attempt in 1..=5 {
        coordinator.execute(Command::SearchRun);
        let request_id = coordinator.state().search.request_id;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            coordinator.process_events();
            let search = &coordinator.state().search;
            if search.request_id == request_id && !search.running {
                break;
            }
            assert!(Instant::now() < deadline, "search {attempt} did not finish");
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    let plugin = coordinator
        .search_plugins()
        .iter()
        .find(|p| p.engine == "boom")
        .expect("boom plugin is installed");
    assert!(plugin.enabled, "the setting turns auto-disable off");
}

#[test]
fn plugin_test_queries_only_video_categories_with_predefined_terms() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let echo = dir.path().join("testecho.py");
    std::fs::write(
        &echo,
        r#"from novaprinter import prettyPrinter
class testecho:
    name = "Test Echo Engine"
    url = "https://testecho.example/"
    supported_categories = {
        'all': 'all',
        'movies': 'movies',
        'tv': 'tv',
        'anime': 'anime',
        'music': 'music',
        'books': 'books',
        'games': 'games',
        'software': 'software',
        'pictures': 'pictures',
    }
    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:ffffffffffffffffffffffffffffffffffffffff',
            'name': f'{what}|{cat}',
            'size': -1, 'seeds': 1, 'leech': 0, 'engine_url': self.url,
        })
"#,
    )
    .unwrap();
    h.manager.install_file(&echo, None).unwrap();
    let report = h.manager.test_plugin("testecho").expect("test runs");
    let categories: Vec<&str> = report
        .categories
        .iter()
        .map(|result| result.category.as_str())
        .collect();
    assert_eq!(
        categories,
        vec!["movies", "tv", "anime", "music"],
        "books, games, software and pictures are not tested"
    );
    let queries: Vec<&str> = report
        .categories
        .iter()
        .map(|result| result.query.as_str())
        .collect();
    assert_eq!(queries, vec!["matrix", "breaking bad", "naruto", "lofi"]);
    for result in &report.categories {
        assert_eq!(result.error, None, "{result:?}");
        assert_eq!(result.result_count, 1, "{result:?}");
        assert_eq!(result.malformed, 0, "{result:?}");
    }
    assert_eq!(report.passed_count(), 4);
    assert!(report.all_passed());
    assert!(report.summary().contains("4 of 4 category tests answered"));
    assert!(
        h.manager.reliability_snapshot().is_empty(),
        "a manual test must not record reliability outcomes"
    );

    // A plugin that only declares `all` is tested with the all-category query.
    h.install("minimal.py");
    let minimal = h.manager.test_plugin("minimal").expect("minimal test runs");
    assert_eq!(minimal.categories.len(), 1);
    assert_eq!(minimal.categories[0].category, "all");
    assert_eq!(minimal.categories[0].query, "matrix");
    assert_eq!(minimal.categories[0].result_count, 1);

    // A failing plugin reports the failure per category.
    h.install("boom.py");
    let boom = h.manager.test_plugin("boom").expect("boom test runs");
    assert_eq!(boom.categories.len(), 1);
    assert_eq!(boom.categories[0].category, "all");
    assert!(
        boom.categories[0]
            .error
            .as_deref()
            .is_some_and(|error| error.contains("exploded")),
        "{:?}",
        boom.categories[0]
    );
    assert!(!boom.all_passed());
    assert!(h.manager.test_plugin("missing").is_err());
}

#[test]
fn plugin_test_reports_no_video_categories_for_non_video_plugin() {
    let mut h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let plugin = dir.path().join("nonvideo.py");
    std::fs::write(
        &plugin,
        r#"from novaprinter import prettyPrinter
class nonvideo:
    name = "Non Video Engine"
    url = "https://nonvideo.example/"
    supported_categories = {
        'all': 'all',
        'books': 'books',
        'games': 'games',
        'software': 'software',
        'pictures': 'pictures',
    }
    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee',
            'name': 'Non video result',
            'size': -1, 'seeds': 1, 'leech': 0, 'engine_url': self.url,
        })
"#,
    )
    .unwrap();
    h.manager.install_file(&plugin, None).unwrap();
    let report = h.manager.test_plugin("nonvideo").expect("test runs");
    assert!(report.categories.is_empty());
    assert!(
        report
            .summary()
            .contains("No video-related categories declared")
    );
}

#[test]
fn coordinator_plugin_test_reports_video_categories() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.execute(Command::SearchInstallPluginFromFile {
        path: fixture("discover.py"),
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if coordinator.search_plugins().iter().any(|p| {
            p.engine == "discover"
                && p.name == "Discover Test Engine"
                && p.last_error.is_none()
                && !p.categories.is_empty()
        }) {
            break;
        }
        assert!(Instant::now() < deadline, "plugin install did not finish");
        std::thread::sleep(Duration::from_millis(25));
    }
    coordinator.execute(Command::SearchTestPlugin {
        engine: "discover".to_string(),
    });
    let state = coordinator
        .state()
        .search
        .plugin_tests
        .get("discover")
        .cloned()
        .expect("test state is created immediately");
    assert!(state.running, "the test runs in the background");
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        coordinator.process_events();
        if let Some(test) = coordinator.state().search.plugin_tests.get("discover")
            && !test.running
        {
            let report = test.report.as_ref().expect("test report arrived");
            let categories: Vec<&str> = report
                .categories
                .iter()
                .map(|result| result.category.as_str())
                .collect();
            assert_eq!(categories, vec!["movies", "tv", "anime", "music"]);
            break;
        }
        assert!(Instant::now() < deadline, "plugin test did not finish");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn coordinator_skips_auto_disable_for_cancelled_search() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::events::AppEvent;
    use torrent_video_player::persistence::reliability::SavedReliability;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let mut manager = SearchPluginManager::new(&data_dir, Some(db.clone()));
        manager.install_file(&fixture("boom.py"), None).unwrap();
        db.save_engine_reliability(&SavedReliability {
            engine: "boom".into(),
            category: "all".into(),
            score: 0.0,
            samples: 5,
            latency_ms: 500,
            successes: 0,
            failures: 5,
            timeouts: 0,
            last_latency_ms: 500,
            last_results: 0,
            updated_at: 1_700_000_000,
        })
        .unwrap();
    }
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.state_mut().search.request_id = 42;
    coordinator
        .event_sender()
        .send(AppEvent::SearchFinished {
            request_id: 42,
            results: Vec::new(),
            reports: Vec::new(),
            elapsed_ms: 0,
            cancelled: true,
        })
        .unwrap();
    coordinator.process_events();
    let plugin = coordinator
        .search_plugins()
        .iter()
        .find(|p| p.engine == "boom")
        .expect("boom plugin is installed");
    assert!(
        plugin.enabled,
        "a cancelled search must not trigger auto-disable"
    );
}

#[test]
fn coordinator_bulk_plugin_actions_enable_disable_and_remove() {
    use torrent_video_player::coordinator::AppCoordinator;
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir).unwrap();

    for (fixture_name, installed_message) in [
        ("minimal.py", "Installed Minimal Test Engine"),
        ("multcat.py", "Installed Multi Category Engine"),
        ("discover.py", "Installed Discover Test Engine"),
    ] {
        coordinator.execute(Command::SearchInstallPluginFromFile {
            path: fixture(fixture_name),
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            coordinator.process_events();
            if coordinator
                .state()
                .search
                .plugin_message
                .as_ref()
                .is_some_and(|(text, is_error)| !is_error && text.contains(installed_message))
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "install {fixture_name} did not finish; message={:?}",
                coordinator.state().search.plugin_message
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    assert_eq!(coordinator.search_plugins().len(), 3);

    coordinator.execute(Command::SearchSetPluginsEnabled {
        engines: vec!["minimal".into(), "multcat".into()],
        enabled: false,
    });
    let enabled: Vec<(String, bool)> = coordinator
        .search_plugins()
        .iter()
        .map(|plugin| (plugin.engine.clone(), plugin.enabled))
        .collect();
    assert_eq!(
        enabled,
        vec![
            ("discover".to_string(), true),
            ("minimal".to_string(), false),
            ("multcat".to_string(), false),
        ]
    );
    let message = coordinator.state().search.plugin_message.clone().unwrap();
    assert!(!message.1, "{}", message.0);
    assert!(message.0.contains("Disabled 2 plugins"), "{}", message.0);

    coordinator.execute(Command::SearchSetPluginsEnabled {
        engines: vec!["minimal".into(), "multcat".into()],
        enabled: true,
    });
    assert!(
        coordinator
            .search_plugins()
            .iter()
            .all(|plugin| plugin.enabled)
    );
    let message = coordinator.state().search.plugin_message.clone().unwrap();
    assert!(message.0.contains("Enabled 2 plugins"), "{}", message.0);

    coordinator.execute(Command::SearchRemovePlugins {
        engines: vec!["minimal".into(), "multcat".into()],
    });
    let remaining: Vec<&str> = coordinator
        .search_plugins()
        .iter()
        .map(|plugin| plugin.engine.as_str())
        .collect();
    assert_eq!(remaining, vec!["discover"]);
    let message = coordinator.state().search.plugin_message.clone().unwrap();
    assert!(!message.1, "{}", message.0);
    assert!(message.0.contains("Removed 2 plugins"), "{}", message.0);
    let engines_dir = data_dir.join("search/nova3/engines");
    assert!(!engines_dir.join("minimal.py").exists());
    assert!(!engines_dir.join("multcat.py").exists());
    assert!(engines_dir.join("discover.py").exists());
}

#[test]
fn recheck_python_redetects_the_runtime() {
    let mut h = Harness::new();
    let expected = h.manager.python().unwrap().version.clone();
    let rechecked = h.manager.recheck_python().expect("python available");
    assert_eq!(rechecked, format!("Python {expected}"));
    // Detection is idempotent and leaves the manager usable.
    assert_eq!(h.manager.recheck_python().unwrap(), rechecked);
    assert!(h.manager.python().is_ok());
}
