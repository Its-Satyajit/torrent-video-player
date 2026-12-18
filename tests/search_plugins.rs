//! Compatibility tests for qBittorrent Nova 3 search plugins.
//!
//! Every case runs through the vendored upstream runtime (`assets/nova3/`,
//! qBittorrent release-5.3.1) with a real Python process — nothing here mocks
//! Nova's discovery, import or result format.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};
use torrent_video_player::core::events::AppEvent;
use torrent_video_player::persistence::Database;
use torrent_video_player::search::{EngineReport, SearchPluginManager, SearchRequest};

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
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(AppEvent::SearchFinished {
                results,
                reports,
                cancelled,
                ..
            }) => (results, reports, cancelled),
            other => panic!("unexpected search event: {other:?}"),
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
