//! End-to-end optional external metadata flow: a local TMDB-compatible mock
//! server drives the coordinator's lookup, match acceptance, title/genre/
//! overview enrichment and external poster download/validation.
//!
//! Kept in its own test binary because it sets TVP_TMDB_* environment
//! variables read by `ExternalConfig::from_env`.

mod common;

use common::{Seeder, create_torrent_fixture, generate_large_video};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::PlaybackStatus;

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

fn write_plugin(dir: &Path, engine: &str, link: &str) {
    std::fs::write(
        dir.join(format!("{engine}.py")),
        format!(
            r#"# VERSION: 1.0
# Author: Media Test
from novaprinter import prettyPrinter


class {engine}:
    name = "Media Test Engine"
    url = "https://media.example/"
    supported_categories = {{'all': 'all'}}

    def search(self, what, cat='all'):
        prettyPrinter({{
            'link': {link:?},
            'name': 'Fixture Release',
            'size': '1 MB',
            'seeds': 7,
            'leech': 1,
            'engine_url': self.url,
            'desc_link': 'https://media.example/p/1',
            'pub_date': 1700000000,
        }})
"#
        ),
    )
    .unwrap();
}

fn poster_png(width: u32, height: u32) -> Vec<u8> {
    let img = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([((x * 3) % 256) as u8, ((y * 2) % 256) as u8, 90u8])
    });
    let dynamic = image::DynamicImage::ImageRgb8(img);
    let mut bytes = std::io::Cursor::new(Vec::new());
    dynamic
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("encode mock poster");
    bytes.into_inner()
}

struct MockTmdb {
    addr: std::net::SocketAddr,
    requests: Arc<AtomicUsize>,
    poster_requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl MockTmdb {
    fn start(poster: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let poster_requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_requests = requests.clone();
        let thread_poster_requests = poster_requests.clone();
        let thread_stop = stop.clone();
        let body = r#"{"results":[
            {"id":99,"title":"Completely Unrelated","release_date":"1999-01-01","genre_ids":[35],"overview":"wrong match","poster_path":"/wrong.png"},
            {"id":4242,"title":"Adventure Movie","release_date":"2023-07-01","genre_ids":[28,12],"overview":"A mock external overview.","poster_path":"/poster.png"}
        ]}"#;
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                // Windows inherits the listener's non-blocking mode on accept.
                let _ = stream.set_nonblocking(false);
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, content_type, payload): (&str, &str, Vec<u8>) =
                    if path.starts_with("/3/search/movie") {
                        thread_requests.fetch_add(1, Ordering::Relaxed);
                        ("200 OK", "application/json", body.as_bytes().to_vec())
                    } else if path.starts_with("/images/poster.png") {
                        thread_poster_requests.fetch_add(1, Ordering::Relaxed);
                        ("200 OK", "image/png", poster.clone())
                    } else {
                        ("404 Not Found", "text/plain", b"not found".to_vec())
                    };
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&payload);
            }
        });
        Self {
            addr,
            requests,
            poster_requests,
            stop,
            handle: Some(handle),
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MockTmdb {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[test]
fn external_metadata_enriches_movie_and_uses_validated_external_poster() {
    let mut server = MockTmdb::start(poster_png(300, 450));
    // SAFETY: this integration test binary is its own process and the test
    // sets these variables before constructing the coordinator.
    unsafe {
        std::env::set_var("TVP_TMDB_API_KEY", "test-key");
        std::env::set_var("TVP_TMDB_BASE_URL", format!("http://{}/3", server.addr));
        std::env::set_var(
            "TVP_TMDB_IMAGE_BASE",
            format!("http://{}/images", server.addr),
        );
    }

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    std::fs::create_dir_all(&source_dir).unwrap();
    generate_large_video(&source_dir, "Adventure.Movie.2023.1080p.mkv", 6.0);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "exttest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();

    // Off by default even when the API key is present in the environment.
    assert!(!coord.state().settings.external_metadata_enabled);

    // Save settings with external metadata enabled (the Settings screen path).
    let mut settings = coord.state().settings.clone();
    settings.external_metadata_enabled = true;
    coord.execute(Command::SaveSettings { settings });
    coord.process_events();
    assert!(coord.state().settings.external_metadata_enabled);

    coord.execute(Command::SearchInstallPluginFromFile {
        path: plugin_dir.join("exttest.py"),
    });
    wait_until(
        || {
            coord.process_events();
            coord
                .search_plugins()
                .iter()
                .any(|plugin| plugin.last_error.is_none() && plugin.enabled)
        },
        Duration::from_secs(40),
        "plugin installed",
    );
    coord.execute(Command::SearchSetQuery {
        query: "fixture".into(),
    });
    coord.execute(Command::SearchRun);
    wait_until(
        || {
            coord.process_events();
            !coord.state().search.running && coord.state().search.last_query.is_some()
        },
        Duration::from_secs(40),
        "search finished",
    );
    let link = coord
        .state()
        .search
        .results
        .first()
        .map(|result| result.link.clone())
        .unwrap_or_else(|| panic!("no results: {:?}", coord.state().search.reports));

    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .search
                .inspections
                .values()
                .any(|state| state.is_confirmed())
        },
        Duration::from_secs(40),
        "magnet inspection confirms video",
    );
    // Inspection alone does not create media items or call the provider.
    assert!(coord.state().media_items.is_empty());
    assert_eq!(server.requests.load(Ordering::Relaxed), 0);

    coord.execute(Command::SearchOpenResult {
        link,
        engine: "exttest".into(),
        autoplay: true,
    });
    wait_until(
        || {
            coord.process_events();
            let player = &coord.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.torrent_id.as_deref() == Some(fixture.info_hash.as_str())
                && player.position > 0.2
        },
        Duration::from_secs(50),
        "search result plays",
    );

    // Wait for the external lookup to be accepted and persisted.
    wait_until(
        || {
            coord.process_events();
            coord
                .media_items()
                .iter()
                .any(|item| item.external_provider.is_some())
        },
        Duration::from_secs(30),
        "external metadata accepted",
    );
    assert_eq!(server.requests.load(Ordering::Relaxed), 1);

    // External poster is downloaded through the configured image base,
    // validated and becomes the automatic poster.
    wait_until(
        || {
            coord.process_events();
            coord.media_items().iter().any(|item| {
                item.poster().is_some_and(|path| {
                    item.artwork.iter().any(|art| {
                        art.external_url.is_some() && art.display_path.as_deref() == Some(path)
                    })
                })
            })
        },
        Duration::from_secs(30),
        "external poster fetched and selected",
    );
    assert_eq!(server.poster_requests.load(Ordering::Relaxed), 1);

    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .expect("media item");
    assert_eq!(item.external_provider.as_deref(), Some("tmdb"));
    assert_eq!(item.external_id.as_deref(), Some("4242"));
    assert_eq!(item.title, "Adventure Movie");
    assert_eq!(item.overview.as_deref(), Some("A mock external overview."));
    assert_eq!(
        item.genres,
        vec!["Action".to_string(), "Adventure".to_string()]
    );
    assert_eq!(item.year, Some(2023));
    let external_art = item
        .artwork
        .iter()
        .find(|art| art.external_url.is_some())
        .expect("external artwork record");
    assert!(external_art.validated);
    assert_eq!(
        (external_art.width, external_art.height),
        (Some(300), Some(450))
    );
    let poster = std::path::PathBuf::from(item.poster().expect("automatic poster"));
    assert!(poster.is_file(), "cached external poster exists");

    // Persisted to the database with external fields.
    let db = coord.library().db().expect("database available").clone();
    let reloaded = db.load_media_items().unwrap();
    let reloaded_item = reloaded
        .iter()
        .find(|i| i.info_hash == fixture.info_hash)
        .expect("persisted media item");
    assert_eq!(reloaded_item.external_id.as_deref(), Some("4242"));
    assert_eq!(
        reloaded_item.overview.as_deref(),
        Some("A mock external overview.")
    );
    assert!(reloaded_item.poster().is_some());

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
    server.stop();
}
