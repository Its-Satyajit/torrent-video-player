//! End-to-end media pipeline: video-only Discover inspection, classification,
//! media items, subtitle retrieval and artwork fetching through the real
//! torrent engine and the existing playback pipeline.

mod common;

use common::{Seeder, create_torrent_fixture, generate_large_video};
use std::path::Path;
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, ResultInspection, Screen};
use torrent_video_player::media::VideoCategory;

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
            'seeds': 12,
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

fn install_and_search(coord: &mut AppCoordinator, plugin: &Path) -> String {
    coord.execute(Command::SearchInstallPluginFromFile {
        path: plugin.to_path_buf(),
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
    coord
        .state()
        .search
        .results
        .first()
        .map(|r| r.link.clone())
        .unwrap_or_else(|| panic!("no results: {:?}", coord.state().search.reports))
}

fn write_png(path: &Path, width: u32, height: u32) {
    let img = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([((x * 7) % 256) as u8, ((y * 5) % 256) as u8, 120u8])
    });
    image::DynamicImage::ImageRgb8(img)
        .save(path)
        .expect("save fixture png");
}

#[test]
fn mixed_torrent_is_confirmed_plays_and_gets_subtitles_and_poster() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    std::fs::create_dir_all(source_dir.join("Season 01")).unwrap();
    generate_large_video(
        &source_dir.join("Season 01"),
        "My.Show.S01E01.1080p.mkv",
        6.0,
    );
    std::fs::write(
        source_dir.join("Season 01/My.Show.S01E01.en.srt"),
        "1\n00:00:00,500 --> 00:00:02,000\nHello from the subtitle fixture.\n",
    )
    .unwrap();
    write_png(&source_dir.join("Season 01/poster.jpg"), 300, 450);
    std::fs::write(source_dir.join("release.nfo"), "fixture").unwrap();
    std::fs::write(source_dir.join("installer.exe"), "not a video").unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "mediatest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();

    let link = install_and_search(&mut coord, &plugin_dir.join("mediatest.py"));

    // Inspection resolves the magnet metadata through the existing engine and
    // confirms actual video content without downloading the video.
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
    {
        let state = coord.state();
        let inspection_state = state.search.inspections.values().next().unwrap();
        let ResultInspection::Confirmed(inspection) = inspection_state else {
            panic!("expected confirmed inspection, got {inspection_state:?}");
        };
        assert_eq!(inspection.info_hash, fixture.info_hash);
        assert_eq!(inspection.videos.len(), 1);
        assert_eq!(
            inspection.classification.primary_category,
            VideoCategory::TvShow
        );
        assert_eq!(inspection.classification.season, Some(1));
        assert_eq!(inspection.classification.episode, Some(1));
        assert_eq!(inspection.subtitles.len(), 1);
        assert_eq!(inspection.subtitles[0].language.as_deref(), Some("en"));
        assert_eq!(
            inspection
                .poster_candidate()
                .map(|p| p.relative_path.as_str()),
            Some("Season 01/poster.jpg")
        );
    }
    // Video-only Discover view shows the confirmed result.
    let summary = coord.discover_summary();
    assert_eq!(summary.entries.len(), 1);
    assert_eq!(summary.confirmed, 1);
    // Nothing was added to the downloads or library by inspection.
    assert!(coord.state().torrents.is_empty());
    assert!(coord.state().media_items.is_empty());

    // Play / Stream hands the confirmed torrent to the engine and plays it.
    coord.execute(Command::SearchOpenResult {
        link: link.clone(),
        engine: "mediatest".into(),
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
    assert_eq!(coord.state().screen, Screen::Player);

    // A media item exists with the episode's subtitle associated.
    let item = coord
        .state()
        .media_items
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .expect("media item created for resolved torrent");
    assert_eq!(item.episode, Some(1));
    assert_eq!(item.subtitles.len(), 1);
    assert_eq!(item.subtitles[0].language.as_deref(), Some("en"));
    assert_eq!(
        item.subtitles[0].associated_video_index,
        Some(item.video.torrent_file_index)
    );

    // The poster is fetched, validated and cached (only that image, not the
    // unrelated files), and becomes the item's poster.
    wait_until(
        || {
            coord.process_events();
            coord
                .media_items()
                .iter()
                .any(|item| item.info_hash == fixture.info_hash && item.poster().is_some())
        },
        Duration::from_secs(40),
        "poster artwork fetched",
    );
    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .unwrap();
    let poster_path = std::path::PathBuf::from(item.poster().unwrap());
    assert!(poster_path.is_file(), "cached poster file exists");
    let poster_art = item
        .artwork
        .iter()
        .find(|art| art.relative_path == "Season 01/poster.jpg")
        .unwrap();
    assert!(poster_art.validated);
    let (width, height) = (poster_art.width.unwrap(), poster_art.height.unwrap());
    assert_eq!((width, height), (300, 450));
    // Discover shows the cached poster on the confirmed result card.
    let entry = coord
        .discover_summary()
        .entries
        .into_iter()
        .find(|entry| entry.inspection.is_confirmed())
        .expect("confirmed Discover entry");
    assert!(
        entry.poster.is_some(),
        "confirmed Discover result shows the cached poster artwork"
    );

    // Unrelated files were never selected for download by inspection.
    let view = coord
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == fixture.info_hash)
        .unwrap();
    let exe_index = view
        .files
        .iter()
        .find(|f| f.relative_path == "installer.exe")
        .unwrap()
        .file_index;
    assert!(
        !view
            .files
            .iter()
            .find(|f| f.file_index == exe_index)
            .unwrap()
            .selected
    );

    // Requesting the external subtitle fetches only that file and hands it to
    // the player as an external subtitle track.
    let subtitle_id = item.subtitles[0].id.clone();
    coord.execute(Command::PlaySubtitleAsset {
        torrent_id: fixture.info_hash.clone(),
        subtitle_id: subtitle_id.clone(),
    });
    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .player
                .subtitle_tracks
                .iter()
                .any(|track| track.external && track.title == "English")
        },
        Duration::from_secs(45),
        "external subtitle track selected in player",
    );
    let track = coord
        .state()
        .player
        .subtitle_tracks
        .iter()
        .find(|t| t.external && t.title == "English")
        .cloned()
        .unwrap();
    assert!(track.selected, "requested subtitle is selected");
    // Local copy persisted on the item and the original path preserved.
    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .unwrap();
    let local = item.subtitles[0]
        .local_path
        .clone()
        .expect("subtitle local path");
    assert!(std::path::Path::new(&local).is_file());

    // Subtitle delay and font size are applied through the player.
    coord.execute(Command::SetSubtitleDelay { seconds: 0.5 });
    coord.execute(Command::AdjustSubtitleDelay { delta: -0.25 });
    coord.execute(Command::SetSubtitleFontSize { size: 64.0 });
    coord.process_events();
    assert!((coord.state().player.subtitle_delay - 0.25).abs() < 1e-6);
    assert!((coord.state().player.subtitle_font_size - 64.0).abs() < 1e-6);

    // Selecting "off" disables subtitles.
    coord.execute(Command::SelectSubtitleTrack { track_id: None });
    coord.process_events();
    assert!(
        coord
            .state()
            .player
            .subtitle_tracks
            .iter()
            .all(|t| !t.selected)
    );

    // Artwork and subtitle associations are persisted.
    let db = coord.library().db().expect("database available").clone();
    let reloaded = db.load_media_items().unwrap();
    let reloaded_item = reloaded
        .iter()
        .find(|i| i.info_hash == fixture.info_hash)
        .unwrap();
    assert!(reloaded_item.poster().is_some());
    assert!(reloaded_item.subtitles[0].local_path.is_some());

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn non_video_torrents_are_excluded_and_cannot_be_played_from_discover() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("setup.exe"), vec![1u8; 2048]).unwrap();
    std::fs::write(source_dir.join("readme.txt"), "software release").unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("software.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "softtest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    let link = install_and_search(&mut coord, &plugin_dir.join("softtest.py"));

    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .search
                .inspections
                .values()
                .any(|state| matches!(state, ResultInspection::NoVideo(_)))
        },
        Duration::from_secs(40),
        "software-only torrent marked as no video",
    );
    let summary = coord.discover_summary();
    assert!(summary.entries.is_empty(), "video-only Discover hides it");
    assert_eq!(summary.no_video, 1);
    assert_eq!(summary.confirmed, 0);

    // Trying to play it is refused with an explanation.
    coord.execute(Command::SearchOpenResult {
        link,
        engine: "softtest".into(),
        autoplay: true,
    });
    coord.process_events();
    let notification = coord
        .state()
        .notification
        .clone()
        .expect("error notification shown");
    assert!(notification.is_error);
    assert!(notification.message.contains("No supported video found"));
    assert!(coord.state().torrents.is_empty());
    assert!(coord.state().media_items.is_empty());

    coord.execute(Command::Shutdown);
    seeder.stop();
}

/// Generate a small MKV with an embedded English subtitle track.
fn generate_video_with_embedded_subtitle(dir: &Path, name: &str) -> std::path::PathBuf {
    assert!(common::ffmpeg_available(), "ffmpeg required");
    std::fs::create_dir_all(dir).unwrap();
    let srt = dir.join("embedded.srt");
    std::fs::write(
        &srt,
        "1\n00:00:00,200 --> 00:00:02,000\nEmbedded subtitle line.\n",
    )
    .unwrap();
    let out = dir.join(name);
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=24",
            "-i",
            srt.to_str().unwrap(),
            "-t",
            "5",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:s",
            "srt",
            "-metadata:s:s:0",
            "language=eng",
            out.to_str().unwrap(),
        ])
        .status()
        .expect("run ffmpeg");
    assert!(status.success(), "ffmpeg embedded subtitle fixture failed");
    out
}

#[test]
fn subtitle_autoselect_handles_preferred_language_and_disabled_setting() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "Movie.2020.1080p.mkv", 6.0);
    std::fs::write(
        source_dir.join("Movie.2020.1080p.hi.srt"),
        "1\n00:00:00,300 --> 00:00:02,000\nNamaste.\n",
    )
    .unwrap();
    std::fs::write(
        source_dir.join("Movie.2020.1080p.en.srt"),
        "1\n00:00:00,300 --> 00:00:02,000\nHello.\n",
    )
    .unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "subtest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    let link = install_and_search(&mut coord, &plugin_dir.join("subtest.py"));
    wait_until(
        || {
            coord.process_events();
            coord.discover_summary().confirmed >= 1
        },
        Duration::from_secs(40),
        "inspection confirms video",
    );

    // Subtitles disabled by the user: nothing is fetched or selected even
    // though a preferred language is set.
    coord.state_mut().settings.auto_subtitles = false;
    coord.state_mut().settings.preferred_subtitle_language = Some("hi".into());
    coord.execute(Command::SearchOpenResult {
        link: link.clone(),
        engine: "subtest".into(),
        autoplay: true,
    });
    wait_until(
        || {
            coord.process_events();
            let player = &coord.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.position > 0.2
        },
        Duration::from_secs(50),
        "video plays with subtitles disabled",
    );
    std::thread::sleep(Duration::from_millis(400));
    coord.process_events();
    assert!(
        coord
            .state()
            .player
            .subtitle_tracks
            .iter()
            .all(|t| !t.external),
        "no external subtitle is added when auto subtitles are disabled"
    );
    // Available external subtitles are listed for manual selection.
    let labels: Vec<String> = coord
        .state()
        .player
        .available_subtitles
        .iter()
        .map(|s| s.label.clone())
        .collect();
    assert!(labels.iter().any(|l| l == "Hindi"), "labels: {labels:?}");
    assert!(labels.iter().any(|l| l == "English"), "labels: {labels:?}");

    // Enable auto selection with Hindi preferred and replay: the Hindi file is
    // retrieved and selected automatically.
    coord.execute(Command::StopPlayback);
    coord.process_events();
    coord.state_mut().settings.auto_subtitles = true;
    coord.state_mut().settings.preferred_subtitle_language = Some("hi".into());
    coord.execute(Command::SearchOpenResult {
        link,
        engine: "subtest".into(),
        autoplay: true,
    });
    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .player
                .subtitle_tracks
                .iter()
                .any(|track| track.external && track.selected && track.title == "Hindi")
        },
        Duration::from_secs(45),
        "preferred Hindi subtitle auto-selected",
    );

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn embedded_subtitle_track_is_auto_selected_by_preferred_language() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video_with_embedded_subtitle(&source_dir, "Embedded.2021.1080p.mkv");
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("embedded.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "embedtest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    coord.state_mut().settings.preferred_subtitle_language = Some("en".into());
    let link = install_and_search(&mut coord, &plugin_dir.join("embedtest.py"));
    wait_until(
        || {
            coord.process_events();
            coord.discover_summary().confirmed >= 1
        },
        Duration::from_secs(40),
        "embedded-subtitle fixture confirmed",
    );
    coord.execute(Command::SearchOpenResult {
        link,
        engine: "embedtest".into(),
        autoplay: true,
    });
    wait_until(
        || {
            coord.process_events();
            let player = &coord.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player
                .subtitle_tracks
                .iter()
                .any(|track| !track.external && track.selected)
        },
        Duration::from_secs(50),
        "embedded subtitle track auto-selected",
    );
    let selected = coord
        .state()
        .player
        .subtitle_tracks
        .iter()
        .find(|t| t.selected)
        .cloned()
        .unwrap();
    assert!(!selected.external, "embedded track is not an external file");
    assert!(
        selected
            .lang
            .as_deref()
            .is_some_and(|l| l == "eng" || l == "en"),
        "matched English embedded track, got {:?}",
        selected.lang
    );

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn corrections_artwork_and_media_items_survive_restart_and_torrent_removal() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "Movie.2020.1080p.mkv", 4.0);
    write_png(&source_dir.join("poster.jpg"), 300, 450);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "corrtest", &fixture.magnet);
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");

    let mut coord = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    let link = install_and_search(&mut coord, &plugin_dir.join("corrtest.py"));
    wait_until(
        || {
            coord.process_events();
            coord.discover_summary().confirmed >= 1
        },
        Duration::from_secs(40),
        "inspection confirms video",
    );
    coord.execute(Command::SearchOpenResult {
        link,
        engine: "corrtest".into(),
        autoplay: true,
    });
    wait_until(
        || {
            coord.process_events();
            coord
                .media_items()
                .iter()
                .any(|item| item.info_hash == fixture.info_hash)
        },
        Duration::from_secs(50),
        "media item created",
    );
    wait_until(
        || {
            coord.process_events();
            coord
                .media_items()
                .iter()
                .any(|item| item.info_hash == fixture.info_hash && item.poster().is_some())
        },
        Duration::from_secs(40),
        "poster fetched",
    );
    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .unwrap();

    // User corrections: category + explicit poster selection.
    coord.execute(Command::MediaSetCategory {
        item_id: item.id.clone(),
        category: "documentary".into(),
    });
    let artwork_id = item
        .artwork
        .iter()
        .find(|art| art.validated && art.role.is_poster())
        .or_else(|| item.artwork.iter().find(|art| art.validated))
        .expect("validated artwork")
        .id
        .clone();
    coord.execute(Command::MediaSetPoster {
        item_id: item.id.clone(),
        artwork_id: artwork_id.clone(),
    });
    coord.process_events();
    let corrected = coord.media_item(&item.id).cloned().unwrap();
    assert_eq!(corrected.category, VideoCategory::Documentary);
    assert!(corrected.user_corrected);
    assert!(corrected.user_poster_path.is_some());
    let poster_path = corrected.poster().unwrap().to_string();
    assert!(std::path::Path::new(&poster_path).is_file());

    // Removing the torrent from the download queue keeps the media item and
    // its cached artwork (artwork lives independently of torrent sessions).
    coord.execute(Command::RemoveTorrent {
        torrent_id: fixture.info_hash.clone(),
        delete_files: false,
    });
    coord.process_events();
    assert!(coord.state().torrents.is_empty());
    let after_remove = coord.media_item(&item.id).cloned().expect("item retained");
    assert_eq!(after_remove.poster(), Some(poster_path.as_str()));
    assert!(
        coord
            .media_library_view()
            .movies
            .iter()
            .any(|movie| movie.id == item.id),
        "library still shows the media item after torrent removal"
    );

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);

    // Restart: the media item, correction and user poster come back from SQLite.
    let mut restarted =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let reloaded = restarted
        .media_item(&item.id)
        .cloned()
        .expect("media item restored after restart");
    assert_eq!(reloaded.category, VideoCategory::Documentary);
    assert!(reloaded.user_corrected);
    assert_eq!(
        reloaded.user_poster_path.as_deref(),
        Some(poster_path.as_str())
    );
    assert_eq!(reloaded.poster(), Some(poster_path.as_str()));
    assert!(
        restarted
            .media_library_view()
            .movies
            .iter()
            .any(|m| m.id == item.id)
    );
    // Reset to automatic keeps a poster (the validated automatic artwork).
    restarted.execute(Command::MediaResetPoster {
        item_id: item.id.clone(),
    });
    restarted.process_events();
    let reset = restarted.media_item(&item.id).cloned().unwrap();
    assert!(reset.user_poster_path.is_none());
    assert!(reset.poster().is_some());

    restarted.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn media_settings_round_trip_through_the_database() {
    use std::sync::Arc;
    use torrent_video_player::core::state::AppSettings;
    use torrent_video_player::library::LibraryManager;
    use torrent_video_player::persistence::Database;

    let db = Arc::new(Database::open_in_memory().unwrap());
    let library = LibraryManager::new(Some(db));
    let settings = AppSettings {
        show_adult_content: true,
        auto_subtitles: false,
        plugin_auto_update: false,
        plugin_auto_disable: false,
        preferred_subtitle_language: Some("hi".into()),
        external_metadata_enabled: true,
        video_extensions: Some("mkv, mp4, rmvb".into()),
        search_content_category: "anime".into(),
        search_sort: "size".into(),
        ..Default::default()
    };
    library.save_settings(&settings).unwrap();
    let loaded = library.load_settings();
    assert!(loaded.show_adult_content);
    assert!(!loaded.auto_subtitles);
    assert!(!loaded.plugin_auto_update);
    assert!(!loaded.plugin_auto_disable);
    assert_eq!(loaded.preferred_subtitle_language.as_deref(), Some("hi"));
    assert!(loaded.external_metadata_enabled);
    assert_eq!(loaded.video_extensions.as_deref(), Some("mkv, mp4, rmvb"));
    assert_eq!(loaded.search_content_category, "anime");
    assert_eq!(loaded.search_sort, "size");
    let rules =
        torrent_video_player::media::MediaRules::from_settings(loaded.video_extensions.as_deref());
    assert!(rules.is_video_path("clip.rmvb"));
}

/// Real VobSub (`.idx` + `.sub`) smoke test. Requires a real VobSub sample:
/// set `TVP_VOBSUB_SAMPLE_IDX` to a `.idx` file whose sibling `.sub` exists,
/// then run `cargo test --test media_pipeline real_vobsub -- --ignored`.
/// The sample files are never committed (they may be copyrighted).
#[test]
#[ignore = "requires TVP_VOBSUB_SAMPLE_IDX pointing at a real VobSub .idx/.sub pair"]
fn real_vobsub_pair_is_detected_fetched_with_companion_and_selected() {
    let idx_path = std::env::var("TVP_VOBSUB_SAMPLE_IDX")
        .expect("TVP_VOBSUB_SAMPLE_IDX must point to a VobSub .idx file");
    let idx_path = std::path::PathBuf::from(idx_path);
    let sub_path = idx_path.with_extension("sub");
    let idx_bytes = std::fs::read(&idx_path).expect("read VobSub sample .idx");
    let sub_bytes = std::fs::read(&sub_path).expect("read VobSub sample .sub");
    assert!(!idx_bytes.is_empty() && !sub_bytes.is_empty());

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    std::fs::create_dir_all(&source_dir).unwrap();
    generate_large_video(&source_dir, "Adventure.Movie.2023.1080p.mkv", 6.0);
    std::fs::write(
        source_dir.join("Adventure.Movie.2023.1080p.en.idx"),
        &idx_bytes,
    )
    .unwrap();
    std::fs::write(
        source_dir.join("Adventure.Movie.2023.1080p.en.sub"),
        &sub_bytes,
    )
    .unwrap();

    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("vobsub.torrent"),
        Some(64 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let plugin_dir = tmp.path().join("plugins");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    write_plugin(&plugin_dir, "vobsubtest", &fixture.magnet);

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();

    let link = install_and_search(&mut coord, &plugin_dir.join("vobsubtest.py"));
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
        "VobSub fixture inspection confirms video",
    );
    let inspection = match coord.state().search.inspections.values().next().unwrap() {
        ResultInspection::Confirmed(inspection) => inspection.clone(),
        other => panic!("expected confirmed inspection, got {other:?}"),
    };
    assert_eq!(
        inspection.subtitles.len(),
        1,
        "VobSub pair folds into one asset"
    );
    let asset = &inspection.subtitles[0];
    assert_eq!(
        asset.format,
        torrent_video_player::media::SubtitleFormat::Idx
    );
    assert_eq!(asset.language.as_deref(), Some("en"));
    assert!(asset.companion_file_index.is_some());
    assert!(asset.flags.iter().any(|flag| flag == "vobsub"));

    coord.execute(Command::SearchOpenResult {
        link,
        engine: "vobsubtest".into(),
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
        },
        Duration::from_secs(50),
        "VobSub fixture plays",
    );
    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .expect("media item");
    let subtitle_id = item.subtitles[0].id.clone();
    coord.execute(Command::PlaySubtitleAsset {
        torrent_id: fixture.info_hash.clone(),
        subtitle_id,
    });
    wait_until(
        || {
            coord.process_events();
            coord
                .state()
                .player
                .subtitle_tracks
                .iter()
                .any(|track| track.external && track.selected)
        },
        Duration::from_secs(45),
        "VobSub external subtitle track selected in player",
    );
    let item = coord
        .media_items()
        .iter()
        .find(|item| item.info_hash == fixture.info_hash)
        .cloned()
        .unwrap();
    let local = std::path::PathBuf::from(item.subtitles[0].local_path.clone().expect("local idx"));
    let companion = local.with_extension("sub");
    assert!(local.is_file(), "local .idx exists");
    assert!(companion.is_file(), "companion .sub exists beside the .idx");
    assert_eq!(std::fs::read(&local).unwrap(), idx_bytes);
    assert_eq!(std::fs::read(&companion).unwrap(), sub_bytes);

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}
