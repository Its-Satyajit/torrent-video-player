//! End-to-end: a search result produced by a qBittorrent plugin flows into the
//! existing torrent engine, metadata resolution, video selection and playback.

mod common;

use common::{Seeder, create_torrent_fixture, generate_large_video};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, Screen, TorrentStatus};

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

/// Write a plugin whose single result is the given link.
fn write_plugin(dir: &std::path::Path, engine: &str, link: &str) -> std::path::PathBuf {
    let path = dir.join(format!("{engine}.py"));
    std::fs::write(
        &path,
        format!(
            r#"# VERSION: 1.0
# Author: Handoff Test
from novaprinter import prettyPrinter


class {engine}:
    name = "Handoff Test Engine"
    url = "https://handoff.example/"
    supported_categories = {{'all': 'all'}}

    def search(self, what, cat='all'):
        prettyPrinter({{
            'link': {link:?},
            'name': 'Handoff Fixture Video',
            'size': '1 MB',
            'seeds': 7,
            'leech': 1,
            'engine_url': self.url,
            'desc_link': 'https://handoff.example/p/1',
            'pub_date': 1700000000,
        }})
"#
        ),
    )
    .unwrap();
    path
}

fn install_and_search(
    coord: &mut AppCoordinator,
    plugin_path: &std::path::Path,
) -> (String, String) {
    coord.execute(Command::SearchInstallPluginFromFile {
        path: plugin_path.to_path_buf(),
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
        "search plugin installed",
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
    let result = coord
        .state()
        .search
        .results
        .first()
        .cloned()
        .unwrap_or_else(|| panic!("no search results: {:?}", coord.state().search.reports));
    (result.link, result.engine)
}

#[test]
fn magnet_search_result_plays_through_the_existing_pipeline() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "searchme.mp4", 6.0);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("searchme.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    let plugin = write_plugin(&plugin_dir, "handoffmagnet", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();

    let (link, engine) = install_and_search(&mut coord, &plugin);
    assert!(!link.is_empty() && !engine.is_empty());

    coord.execute(Command::SearchOpenResult {
        link,
        engine,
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
                && player.duration > 0.0
                && player.position > 0.2
        },
        Duration::from_secs(45),
        "magnet search result resolves and plays",
    );
    assert_eq!(coord.state().screen, Screen::Player);
    let torrent = coord
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == fixture.info_hash)
        .expect("the torrent lives in the normal downloads list")
        .clone();
    assert_eq!(
        torrent.source_engine.as_deref(),
        Some("Handoff Test Engine"),
        "the torrent remembers which plugin it came from"
    );

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn add_to_library_ingests_without_starting_playback() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "libraryme.mp4", 6.0);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("libraryme.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    let plugin = write_plugin(&plugin_dir, "handofflibrary", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();

    let (link, engine) = install_and_search(&mut coord, &plugin);
    coord.execute(Command::SearchOpenResult {
        link,
        engine,
        autoplay: false,
    });

    // Torrent resolves and is selected/downloading ...
    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .torrents
                .iter()
                .any(|t| t.info_hash == fixture.info_hash && !t.files.is_empty())
        },
        Duration::from_secs(45),
        "torrent resolves from the search result",
    );
    let view = coord
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == fixture.info_hash)
        .unwrap();
    assert!(
        matches!(
            view.status,
            TorrentStatus::Queued | TorrentStatus::Downloading | TorrentStatus::Completed
        ),
        "Add to Library starts the download: {:?}",
        view.status
    );
    assert!(view.selected_file.is_some(), "main video is selected");

    // ... but playback never starts and the player screen is not opened.
    std::thread::sleep(Duration::from_millis(500));
    coord.process_events();
    assert_ne!(coord.state().screen, Screen::Player);
    assert_eq!(coord.state().player.status, PlaybackStatus::Idle);
    assert_eq!(coord.state().player.torrent_id, None);

    coord.execute(Command::Shutdown);
    seeder.stop();
}
