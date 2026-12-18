mod common;

use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::state::Screen;
use torrent_video_player::debug::{actions, snapshot};

fn open_app(tmp: &tempfile::TempDir) -> (Entity<AppView>, VisualTestContext) {
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);
    (root, vcx)
}

fn open_app_with_plugin(tmp: &tempfile::TempDir) -> (Entity<AppView>, VisualTestContext) {
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let plugin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py");
    coordinator.execute(
        torrent_video_player::core::commands::Command::SearchInstallPluginFromFile { path: plugin },
    );
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        coordinator.process_events();
        if coordinator
            .search_plugins()
            .iter()
            .any(|p| p.last_error.is_none() && p.name == "Discover Test Engine")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out installing test plugin"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);
    (root, vcx)
}

fn refresh(vcx: &mut VisualTestContext) {
    vcx.update(actions::ensure_frame);
}

fn ui_snapshot(root: &Entity<AppView>, vcx: &mut VisualTestContext) -> Value {
    refresh(vcx);
    vcx.update(|window, app| {
        snapshot::ui_snapshot(window, root.read(app).coordinator().state().screen.as_str())
    })
}

fn component<'a>(snap: &'a Value, id: &str) -> &'a Value {
    snap["components"]
        .as_array()
        .expect("components array")
        .iter()
        .find(|component| component["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("component {id} not found in snapshot: {snap:#}"))
}

fn click(vcx: &mut VisualTestContext, id: &str) {
    let result = vcx.update(|window, cx| actions::click_element(window, cx, id).unwrap());
    assert_eq!(result["action"], "click");
    refresh(vcx);
}

#[test]
fn debug_snapshot_lists_stable_ids_bounds_focus_and_navigation_works() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["available"], true);
    assert_eq!(snap["screen"], "home");
    assert!(snap["window"]["width"].as_f64().unwrap() >= 800.0);
    assert!(snap["window"]["height"].as_f64().unwrap() >= 600.0);
    let add = component(&snap, "home.add_video");
    assert_eq!(add["role"], "Button");
    assert_eq!(add["label"], "Add Video");
    assert_eq!(add["enabled"], true);
    assert_eq!(add["registered"], true);
    assert!(add["bounds"]["width"].as_f64().unwrap() > 1.0);
    // A new user sees the guided empty state and the global Add Video action.
    assert!(component(&snap, "home.empty").is_object());
    assert_eq!(component(&snap, "shell.add_video")["label"], "Add Video");
    // Sidebar is gone; the horizontal top navigation spans the full window.
    assert!(!has_component(&snap, "sidebar"));
    let topnav = component(&snap, "topnav");
    let root_bounds = &component(&snap, "app.root")["bounds"];
    assert_eq!(topnav["bounds"]["width"], root_bounds["width"]);
    assert_eq!(topnav["bounds"]["x"], 0.0);
    assert!(topnav["bounds"]["height"].as_f64().unwrap() <= 64.0);
    for id in ["nav.home", "nav.search", "nav.library", "nav.downloads"] {
        assert!(has_component(&snap, id), "missing top navigation link {id}");
    }
    for id in [
        "topnav.search",
        "nav.settings",
        "topnav.profile",
        "shell.add_video",
    ] {
        assert!(
            has_component(&snap, id),
            "missing top navigation action {id}"
        );
    }

    // The Add Video dialog hosts the link input and file pickers.
    click(&mut vcx, "shell.add_video");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "add_video.dialog").is_object());
    let input = component(&snap, "add_video.input");
    assert_eq!(input["role"], "TextInput");
    assert!(input["bounds"]["width"].as_f64().unwrap() > 1.0);
    assert_eq!(input["focused"], true);
    assert!(component(&snap, "add_video.open_video_file").is_object());
    assert!(component(&snap, "add_video.open_torrent_file").is_object());
    click(&mut vcx, "add_video.close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "add_video.dialog"));
    assert!(
        component(&snap, "app.root")["bounds"]["width"]
            .as_f64()
            .unwrap()
            >= 800.0
    );
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "library");
    assert!(component(&snap, "library.screen").is_object());
    // Content is centered below the top navigation bar rather than offset by
    // a left sidebar.
    let library_bounds = &component(&snap, "library.screen")["bounds"];
    assert!(library_bounds["y"].as_f64().unwrap() >= 56.0);
    assert!(library_bounds["x"].as_f64().unwrap() >= 0.0);
    vcx.read_entity(&root, |view, _| {
        assert_eq!(view.coordinator().state().screen, Screen::Library)
    });
}

#[test]
fn debug_actions_type_focus_toggle_and_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);

    // Focus + type into the Add Video input using GPUI input dispatch.
    click(&mut vcx, "shell.add_video");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), "abc").unwrap()
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let input = component(&snap, "add_video.input");
    assert_eq!(input["value"], "abc");
    assert_eq!(input["focused"], true);
    assert_eq!(snap["focused"]["element_id"], "add_video.input");
    click(&mut vcx, "add_video.close");

    // Settings toggle updates aria_toggled and label.
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.resume_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    let toggle = component(&snap, "settings.resume_toggle");
    assert_eq!(toggle["label"], "Resume downloads on start: Off");
    assert_eq!(toggle["toggled"], "False");

    // Keyboard toggle for the debug overlay (Ctrl+Shift+D).
    vcx.simulate_keystrokes("ctrl-shift-d");
    vcx.update(actions::ensure_frame);
    vcx.read_entity(&root, |view, _| assert!(view.debug_overlay_visible()));
    // Overlay is hidden from the accessibility tree.
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        snap["components"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["id"].as_str() != Some("debug.overlay"))
    );
    // Overlay does not block clicks on controls underneath.
    click(&mut vcx, "nav.home");
    vcx.read_entity(&root, |view, _| {
        assert_eq!(view.coordinator().state().screen, Screen::Home)
    });
    vcx.simulate_keystrokes("ctrl-shift-d");
    vcx.update(actions::ensure_frame);
    vcx.read_entity(&root, |view, _| assert!(!view.debug_overlay_visible()));
}

#[test]
fn debug_actions_click_by_id_and_coordinates_trigger_handlers() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "shell.add_video");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), "dummy").unwrap()
    });
    refresh(&mut vcx);
    // Invalid torrent input triggers a user-visible error banner.
    click(&mut vcx, "add_video.submit");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "notification.banner").is_object());
    vcx.read_entity(&root, |view, _| {
        assert!(view.coordinator().state().notification.is_some());
        assert!(
            view.coordinator()
                .state()
                .notification
                .as_ref()
                .unwrap()
                .is_error
        );
    });

    // Coordinate click hits the Dismiss button's center.
    let snap = ui_snapshot(&root, &mut vcx);
    let bounds = component(&snap, "notification.dismiss")["bounds"].clone();
    let x = bounds["x"].as_f64().unwrap() + bounds["width"].as_f64().unwrap() / 2.0;
    let y = bounds["y"].as_f64().unwrap() + bounds["height"].as_f64().unwrap() / 2.0;
    let result = vcx.update(|window, cx| actions::click_point(window, cx, x, y).unwrap());
    assert_eq!(result["method"], "pointer_events");
    refresh(&mut vcx);
    vcx.read_entity(&root, |view, _| {
        assert!(view.coordinator().state().notification.is_none())
    });
}

#[test]
fn debug_gpui_download_transitions_and_buttons() {
    use common::create_torrent_fixture;
    use std::time::{Duration, Instant};
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::TorrentStatus;

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("movie.bin"), vec![0x5Au8; 64 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(16 * 1024),
    );
    let (root, mut vcx) = open_app(&tmp);
    let download_dir = tmp.path().join("dl");
    let torrent_ref = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_ref,
            download_dir: Some(download_dir.clone()),
        });
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        let ready = root.read_with(&vcx, |view, _| {
            view.coordinator()
                .state()
                .torrents
                .iter()
                .any(|t| t.files.len() == 1 && t.status == TorrentStatus::AwaitingSelection)
        });
        if ready {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out resolving local .torrent metadata"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let (torrent_id, status) = root.read_with(&vcx, |view, _| {
        let torrent = &view.coordinator().state().torrents[0];
        (torrent.id.clone(), torrent.status)
    });
    assert_eq!(status, TorrentStatus::AwaitingSelection);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    // Non-video files are collapsed behind the "other files" disclosure.
    assert!(!has_component(&snap, "details.file.0.select"));
    click(&mut vcx, "details.toggle_other_files");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "details.file.0.select").is_object());
    assert!(component(&snap, "details.file.0.row")["selected"] == false);

    click(&mut vcx, "details.file.0.select");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "details.file.0.select")["label"],
        "Deselect"
    );
    assert_eq!(component(&snap, "details.file.0.row")["selected"], true);

    click(&mut vcx, "details.start");
    vcx.read_entity(&root, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert!(matches!(
            torrent.status,
            TorrentStatus::Queued | TorrentStatus::Downloading
        ));
    });

    // Pause and resume through the real UI buttons.
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("downloads.torrent.{torrent_id}.pause")).is_object());
    click(&mut vcx, &format!("downloads.torrent.{torrent_id}.pause"));
    vcx.read_entity(&root, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert_eq!(torrent.status, TorrentStatus::Paused);
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("downloads.torrent.{torrent_id}.resume")).is_object());
    click(&mut vcx, &format!("downloads.torrent.{torrent_id}.resume"));
    vcx.read_entity(&root, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert!(matches!(
            torrent.status,
            TorrentStatus::Queued | TorrentStatus::Downloading
        ));
    });
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn debug_gpui_player_controls_shortcut_and_seek_bar() {
    use common::generate_video;
    use std::time::{Duration, Instant};
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::PlaybackStatus;

    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "clip.mp4", "mp4", 2.0, None);
    let (root, mut vcx) = open_app(&tmp);
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .ensure_headless_player_for_test()
            .unwrap();
        view.coordinator_mut()
            .execute(Command::OpenLocalFile { path: video });
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        let status = root.read_with(&vcx, |view, _| view.coordinator().state().player.status);
        if status == PlaybackStatus::Playing {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out starting local playback: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "player");
    let seek = component(&snap, "player.seek_bar");
    assert_eq!(seek["role"], "Slider");
    assert_eq!(seek["registered"], true);
    assert!(seek["numeric_value"].as_f64().unwrap() >= 0.0);
    assert_eq!(component(&snap, "player.play_pause")["label"], "Pause");
    let status_label = component(&snap, "player.status")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        status_label == "Playing" || status_label.starts_with("Buffering"),
        "unexpected status label {status_label:?}"
    );

    // Space shortcut toggles play/pause through the Player key context.
    vcx.simulate_keystrokes("space");
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().process_events();
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "player.play_pause")["label"], "Play");
    let status_label = component(&snap, "player.status")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        status_label == "Paused" || status_label.starts_with("Seeking"),
        "unexpected paused status label {status_label:?}"
    );

    // Clicking the play/pause button resumes playback.
    click(&mut vcx, "player.play_pause");
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().process_events();
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "player.play_pause")["label"], "Pause");
    for id in [
        "player.back_10",
        "player.forward_10",
        "player.mute",
        "player.volume_slider",
        "player.subtitles",
        "player.audio",
        "player.settings",
        "player.fullscreen",
    ] {
        assert!(
            component(&snap, id).is_object(),
            "missing player control {id}"
        );
    }

    // Speed lives in a dedicated menu and updates the active speed on selection.
    assert_eq!(
        component(&snap, "player.speed")["label"],
        "Playback speed 1x"
    );
    click(&mut vcx, "player.speed");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "player.menu").is_object());
    assert!(component(&snap, "player.speed.option.3").is_object());
    click(&mut vcx, "player.speed.option.3");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "player.menu"));
    assert_eq!(
        component(&snap, "player.speed")["label"],
        "Playback speed 1.25x"
    );
    vcx.read_entity(&root, |view, _| {
        assert_eq!(view.coordinator().state().player.speed, 1.25)
    });

    // Diagnostics moved from the ordinary chrome into the More menu and can
    // be opened and dismissed without disturbing playback state.
    assert!(!has_component(&snap, "player.diagnostics"));
    click(&mut vcx, "player.more");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "player.more.diagnostics").is_object());
    assert!(component(&snap, "player.stop").is_object());
    click(&mut vcx, "player.more.diagnostics");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "player.diagnostics").is_object());
    assert!(!has_component(&snap, "player.menu"));
    click(&mut vcx, "player.diagnostics.close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "player.diagnostics"));
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn text_input_editing_navigation_and_clipboard_paste() {
    use gpui::ClipboardItem;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "shell.add_video");

    // Type text, backspace, and verify caret-aware insertion.
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), "abc").unwrap()
    });
    vcx.simulate_keystrokes("backspace");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "ab");

    // Multi-byte backspace removes a whole character, not a byte.
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), "é😀").unwrap()
    });
    vcx.simulate_keystrokes("backspace");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "abé");

    // Left/Home/End and Delete operate at the caret.
    vcx.simulate_keystrokes("left left delete");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "aé");
    vcx.simulate_keystrokes("home");
    vcx.update(|window, cx| actions::type_text(window, cx, None, "X").unwrap());
    vcx.simulate_keystrokes("end delete");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "Xaé");

    // Paste replaces the active selection and strips line breaks/control chars.
    vcx.write_to_clipboard(ClipboardItem::new_string("Paste\nTest\r\n".to_string()));
    vcx.simulate_keystrokes("ctrl-a ctrl-v");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "PasteTest");

    // Shift-selection replaces only the selected range.
    vcx.simulate_keystrokes("end shift-left shift-left shift-left shift-left");
    vcx.write_to_clipboard(ClipboardItem::new_string("XYZ".to_string()));
    vcx.simulate_keystrokes("ctrl-v");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "add_video.input")["value"], "PasteXYZ");
}

fn has_component(snap: &Value, id: &str) -> bool {
    snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"].as_str() == Some(id))
}

#[test]
fn library_filter_chips_and_grouped_settings_sections() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.torrents").is_object());
    assert!(component(&snap, "library.section.local").is_object());
    assert_eq!(component(&snap, "library.filter.all")["toggled"], "True");
    assert_eq!(
        component(&snap, "library.filter.torrents")["toggled"],
        "False"
    );
    assert_eq!(component(&snap, "library.sort.recent")["toggled"], "True");

    click(&mut vcx, "library.filter.torrents");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));
    assert_eq!(
        component(&snap, "library.filter.torrents")["toggled"],
        "True"
    );
    assert_eq!(component(&snap, "library.filter.all")["toggled"], "False");

    click(&mut vcx, "library.filter.local");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(has_component(&snap, "library.section.local"));

    click(&mut vcx, "library.sort.name");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.sort.name")["toggled"], "True");
    assert_eq!(component(&snap, "library.sort.recent")["toggled"], "False");

    click(&mut vcx, "library.sort.size");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.sort.size")["toggled"], "True");

    click(&mut vcx, "nav.settings");
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "settings.section.playback",
        "settings.section.downloads",
        "settings.section.network",
        "settings.section.about",
    ] {
        assert!(
            component(&snap, id)["registered"] == true,
            "missing settings section {id}"
        );
    }
    click(&mut vcx, "settings.resume_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.resume_toggle")["label"],
        "Resume downloads on start: Off"
    );
}

#[test]
fn drag_and_drop_overlay_and_torrent_drop_work() {
    use common::create_torrent_fixture;
    use gpui::{ExternalPaths, FileDropEvent, PlatformInput, point, px};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use torrent_video_player::app::classify_dropped_paths;
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::TorrentStatus;

    let dropped = classify_dropped_paths(&[
        PathBuf::from("/tmp/a.torrent"),
        PathBuf::from("/tmp/movie.MKV"),
        PathBuf::from("/tmp/readme.txt"),
    ]);
    assert_eq!(dropped.torrents, vec![PathBuf::from("/tmp/a.torrent")]);
    assert_eq!(dropped.videos, vec![PathBuf::from("/tmp/movie.MKV")]);
    assert_eq!(dropped.unsupported, vec![PathBuf::from("/tmp/readme.txt")]);

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("clip.mp4"), vec![0x44u8; 64 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("clip.torrent"),
        Some(16 * 1024),
    );
    let (root, mut vcx) = open_app(&tmp);

    // Dragging files over the window shows the overlay.
    let mut dragged = ExternalPaths::default();
    dragged.0.push(fixture.torrent_path.clone());
    vcx.update(|window, cx| {
        window.dispatch_event(
            PlatformInput::FileDrop(FileDropEvent::Entered {
                position: point(px(600.), px(300.)),
                paths: dragged,
            }),
            cx,
        );
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(&snap, "dropped.overlay"));
    vcx.read_entity(&root, |view, _| assert!(view.drag_overlay_visible()));

    // Dropping the .torrent clears the overlay and resolves the torrent.
    vcx.update(|window, cx| {
        window.dispatch_event(
            PlatformInput::FileDrop(FileDropEvent::Submit {
                position: point(px(600.), px(300.)),
            }),
            cx,
        );
    });
    refresh(&mut vcx);
    vcx.read_entity(&root, |view, _| assert!(!view.drag_overlay_visible()));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        let ready = root.read_with(&vcx, |view, _| {
            view.coordinator().state().torrents.iter().any(|t| {
                t.files.len() == 1 && !matches!(t.status, TorrentStatus::ResolvingMetadata)
            })
        });
        if ready {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out resolving dropped .torrent"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    // A single-video torrent is auto-selected and queued for playback.
    vcx.read_entity(&root, |view, _| {
        let torrent = &view.coordinator().state().torrents[0];
        assert_eq!(torrent.selected_file, Some(0));
        assert!(matches!(
            torrent.status,
            TorrentStatus::Queued | TorrentStatus::Downloading
        ));
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        snap["screen"] == "torrent_details" || snap["screen"] == "player",
        "unexpected screen after auto-play drop: {}",
        snap["screen"]
    );
    assert!(!has_component(&snap, "dropped.overlay"));

    // Dropping an unsupported file reports an error notification.
    let unsupported = tmp.path().join("notes.txt");
    std::fs::write(&unsupported, b"not media").unwrap();
    root.update(&mut vcx, |view, cx| {
        view.handle_dropped_paths(std::slice::from_ref(&unsupported), cx);
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "notification.banner").is_object());
    vcx.read_entity(&root, |view, _| {
        assert!(
            view.coordinator()
                .state()
                .notification
                .as_ref()
                .unwrap()
                .is_error
        );
    });
    // Downloads density chips work with a real torrent present.
    if root.read_with(&vcx, |view, _| view.coordinator().state().screen) == Screen::Player {
        root.update(&mut vcx, |view, _| {
            view.coordinator_mut()
                .execute(torrent_video_player::core::commands::Command::StopPlayback);
        });
        refresh(&mut vcx);
    }
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "downloads.filter.all").is_object());
    assert_eq!(component(&snap, "downloads.filter.all")["toggled"], "True");
    click(&mut vcx, "downloads.filter.completed");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "downloads.empty_filter").is_object());
    click(&mut vcx, "downloads.filter_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "downloads.filter.all")["toggled"], "True");
    assert_eq!(
        component(&snap, "downloads.density.comfortable")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "downloads.density.compact")["toggled"],
        "False"
    );
    click(&mut vcx, "downloads.density.compact");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "downloads.density.compact")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "downloads.density.comfortable")["toggled"],
        "False"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn discover_filters_media_library_and_content_settings_ui() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);

    // Discover has the new header, large search field, category tabs and an
    // intentional initial empty state. Advanced filters stay hidden.
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search");
    assert_eq!(component(&snap, "search.heading")["registered"], true);
    assert_eq!(component(&snap, "search.subtitle")["registered"], true);
    assert_eq!(
        component(&snap, "search.query_input")["label"],
        "Search movies, anime, shows, torrents..."
    );
    assert!(component(&snap, "search.empty_initial").is_object());
    assert!(component(&snap, "search.category.all").is_object());
    assert_eq!(component(&snap, "search.category.all")["toggled"], "True");
    for id in [
        "search.category.anime",
        "search.category.movies",
        "search.category.tv",
        "search.category.games",
        "search.category.music",
        "search.category.books",
        "search.category.software",
    ] {
        assert!(has_component(&snap, id), "missing Discover category {id}");
    }
    assert!(!has_component(&snap, "search.filters_panel"));
    assert!(!has_component(&snap, "search.content.all"));
    assert!(!has_component(&snap, "search.sort.seeds"));
    assert!(!has_component(&snap, "search.video_only"));
    assert_eq!(
        component(&snap, "search.filters_toggle")["toggled"],
        "False"
    );

    // Open the advanced filter drawer: all controls are present and working.
    click(&mut vcx, "search.filters_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.filters_panel").is_object());
    assert_eq!(component(&snap, "search.filters_toggle")["toggled"], "True");
    assert_eq!(component(&snap, "search.content.all")["toggled"], "True");
    assert!(!has_component(&snap, "search.content.adult"));
    assert_eq!(component(&snap, "search.sort.seeds")["toggled"], "True");
    assert_eq!(component(&snap, "search.video_only")["toggled"], "True");
    assert_eq!(component(&snap, "search.min_seeders.0")["toggled"], "True");
    assert_eq!(component(&snap, "search.size.any")["toggled"], "True");
    assert_eq!(component(&snap, "search.engine.all")["toggled"], "True");
    assert!(component(&snap, "search.engine.discover").is_object());

    click(&mut vcx, "search.video_only");
    click(&mut vcx, "search.sort.size");
    click(&mut vcx, "search.min_seeders.10");
    click(&mut vcx, "search.size.500mb_2gb");
    click(&mut vcx, "search.content.movie");
    click(&mut vcx, "search.engine.discover");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "False");
    assert_eq!(component(&snap, "search.sort.size")["toggled"], "True");
    assert_eq!(component(&snap, "search.sort.seeds")["toggled"], "False");
    assert_eq!(component(&snap, "search.min_seeders.10")["toggled"], "True");
    assert_eq!(component(&snap, "search.size.500mb_2gb")["toggled"], "True");
    assert_eq!(component(&snap, "search.content.movie")["toggled"], "True");
    assert_eq!(
        component(&snap, "search.engine.discover")["toggled"],
        "True"
    );
    vcx.read_entity(&root, |view, _| {
        let search = &view.coordinator().state().search;
        assert!(search.show_all);
        assert_eq!(
            search.sort,
            torrent_video_player::core::state::SearchSort::Size
        );
        assert_eq!(search.min_seeders, 10);
        assert_eq!(
            search.size_filter,
            torrent_video_player::core::state::DiscoverSizeFilter::From500MbTo2Gb
        );
        assert_eq!(search.content_category, "movie");
        assert_eq!(search.engine.as_deref(), Some("discover"));
    });

    // Reset clears every advanced filter back to defaults.
    click(&mut vcx, "search.filters_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "True");
    assert_eq!(component(&snap, "search.sort.seeds")["toggled"], "True");
    assert_eq!(component(&snap, "search.min_seeders.0")["toggled"], "True");
    assert_eq!(component(&snap, "search.size.any")["toggled"], "True");
    assert_eq!(component(&snap, "search.content.all")["toggled"], "True");
    assert_eq!(component(&snap, "search.engine.all")["toggled"], "True");

    // Keep a non-default sort and show-all to verify remembered prefs below.
    click(&mut vcx, "search.video_only");
    click(&mut vcx, "search.sort.size");
    click(&mut vcx, "search.filters_close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "search.filters_panel"));

    // Library starts with the media section (empty state) above the raw
    // torrent/local file sections.
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.section.torrents").is_object());
    assert!(component(&snap, "library.section.local").is_object());

    // Settings: Content & Subtitles section with adult toggle, subtitle
    // preference, auto-subtitles, extension list and external metadata.
    click(&mut vcx, "nav.settings");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.section.content")["registered"],
        true
    );
    assert_eq!(
        component(&snap, "settings.adult_toggle")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "settings.subtitle_lang.none")["toggled"],
        "True"
    );
    assert!(component(&snap, "settings.video_extensions_input").is_object());
    click(&mut vcx, "settings.adult_toggle");
    click(&mut vcx, "settings.subtitle_lang.hi");
    click(&mut vcx, "settings.auto_subtitles_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "settings.adult_toggle")["toggled"], "True");
    assert_eq!(
        component(&snap, "settings.subtitle_lang.hi")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "settings.auto_subtitles_toggle")["toggled"],
        "False"
    );
    click(&mut vcx, "settings.save");
    vcx.read_entity(&root, |view, _| {
        let settings = &view.coordinator().state().settings;
        assert!(settings.show_adult_content);
        assert_eq!(settings.preferred_subtitle_language.as_deref(), Some("hi"));
        assert!(!settings.auto_subtitles);
    });

    // With adult content enabled, the Adult content type appears in the
    // drawer and the remembered sort/video-only selections are still clear.
    click(&mut vcx, "nav.search");
    click(&mut vcx, "search.filters_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.content.adult").is_object());
    assert_eq!(component(&snap, "search.sort.size")["toggled"], "True");
    assert_eq!(component(&snap, "search.video_only")["toggled"], "False");
}

#[test]
fn discover_categories_results_grid_skeletons_and_empty_states() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.empty_initial").is_object());

    // Clicking a category updates the Nova category and active state.
    click(&mut vcx, "search.category.movies");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.category.movies")["toggled"],
        "True"
    );
    assert_eq!(component(&snap, "search.category.all")["toggled"], "False");
    vcx.read_entity(&root, |view, _| {
        assert_eq!(view.coordinator().state().search.category, "movies");
    });

    // With a query typed, changing category immediately re-runs the search so
    // the tab truly filters the displayed results.
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("search.query_input"), "fixture").unwrap();
    });
    click(&mut vcx, "search.category.tv");
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        let done = root.read_with(&vcx, |view, _| {
            let search = &view.coordinator().state().search;
            // Wait for the streamed results too: `running` clears on the final
            // event, which can land in a slow frame before the rows are pushed.
            !search.running
                && search.last_query.as_deref() == Some("fixture")
                && !search.results.is_empty()
        });
        if done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for category search"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    vcx.read_entity(&root, |view, _| {
        let state = view.coordinator().state();
        assert_eq!(state.search.category, "tv");
        assert_eq!(state.search.query, "fixture");
        assert!(!view.coordinator().discover_summary().entries.is_empty());
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.results_grid").is_object());
    assert!(component(&snap, "search.result.0").is_object());
    assert!(component(&snap, "search.result.0.play").is_object());
    assert!(component(&snap, "search.result.0.library").is_object());
    assert!(component(&snap, "search.result.0.details").is_object());
    assert!(component(&snap, "search.result.0.desc").is_object());
    assert!(component(&snap, "search.result.0.state").is_object());
    assert!(!has_component(&snap, "search.skeleton_grid"));
    assert_eq!(component(&snap, "search.category.tv")["toggled"], "True");

    // Running a search renders loading skeleton cards, not result cards.
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = true;
        search.results.clear();
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.skeleton_grid").is_object());
    assert!(component(&snap, "search.skeleton.0").is_object());
    assert!(!has_component(&snap, "search.results_grid"));
    assert!(!has_component(&snap, "search.result.0"));

    // A finished search without matching results shows the empty state.
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.results.clear();
        search.inspections.clear();
        search.inspect_total = 0;
        search.inspect_done = 0;
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.no_results").is_object());

    // Before any search the intentional Discover guidance state is shown.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().search.last_query = None;
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.empty_initial").is_object());
}

#[test]
fn add_video_paste_history_remove_and_clear() {
    use gpui::ClipboardItem;
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::persistence::Database;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.record_playback(
            None,
            None,
            "First local clip",
            Some("/tmp/first.mp4"),
            5.0,
            30.0,
        )
        .unwrap();
        db.record_playback(
            None,
            None,
            "Second local clip",
            Some("/tmp/second.mp4"),
            10.0,
            60.0,
        )
        .unwrap();
    }
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "home");
    assert!(component(&snap, "home.heading").is_object());
    assert!(component(&snap, "home.continue_hero").is_object());
    assert!(component(&snap, "home.hero.resume").is_object());
    assert!(component(&snap, "home.section.recent").is_object());
    assert!(component(&snap, "home.history_see_all").is_object());

    // Add Video has an explicit clipboard paste button.
    click(&mut vcx, "shell.add_video");
    vcx.write_to_clipboard(ClipboardItem::new_string(
        "  https://example.org/movie.torrent  ".to_string(),
    ));
    click(&mut vcx, "add_video.paste");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "add_video.input")["value"],
        "https://example.org/movie.torrent"
    );
    click(&mut vcx, "add_video.close");

    // Open History from Home's "See all".
    click(&mut vcx, "home.history_see_all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "history");
    assert!(component(&snap, "history.clear").is_object());
    let entries = root.read_with(&vcx, |view, _| view.coordinator().state().history.clone());
    assert_eq!(entries.len(), 2);
    let target = entries
        .iter()
        .find(|entry| entry.title == "First local clip")
        .expect("history entry");
    click(&mut vcx, &format!("history.entry.{}.remove", target.id));
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(
        &snap,
        &format!("history.entry.{}.remove", target.id)
    ));
    let remaining = root.read_with(&vcx, |view, _| view.coordinator().state().history.len());
    assert_eq!(remaining, 1);

    click(&mut vcx, "history.clear");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "history.browse_library").is_object());
    assert!(!has_component(&snap, "history.clear"));
    let remaining = root.read_with(&vcx, |view, _| view.coordinator().state().history.len());
    assert_eq!(remaining, 0);
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn redesigned_home_and_library_shelves_do_not_overlap() {
    use torrent_video_player::persistence::Database;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        for index in 0..4 {
            let hash = format!("{:040x}", index + 1);
            db.save_torrent(
                &hash,
                &format!("magnet:?xt=urn:btih:{hash}"),
                &format!("Torrent Clip {index}"),
                download_dir.to_str().unwrap(),
                "completed",
                Some(0),
                0,
                &[(0, format!("clip-{index}.mp4"), 1_048_576, true, true)],
                1_700_000_000 + index,
                1_700_000_000 + index,
            )
            .unwrap();
            db.record_playback(
                Some(&hash),
                Some(0),
                &format!("History Clip {index}"),
                None,
                5.0,
                30.0,
            )
            .unwrap();
        }
    }
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);

    let bounds = |snap: &Value, id: &str| -> (f64, f64, f64, f64) {
        let bounds = &component(snap, id)["bounds"];
        (
            bounds["x"].as_f64().unwrap(),
            bounds["y"].as_f64().unwrap(),
            bounds["width"].as_f64().unwrap(),
            bounds["height"].as_f64().unwrap(),
        )
    };
    let overlaps = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)| {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    };

    // Home: the Continue watching hero is laid out above the recently watched
    // shelf, and history cards in the wrapped shelf occupy distinct rows.
    let snap = ui_snapshot(&root, &mut vcx);
    let hero = bounds(&snap, "home.continue_hero");
    let recent_heading = bounds(&snap, "home.section.recent");
    assert!(hero.1 + hero.3 <= recent_heading.1);
    let history_ids: Vec<String> = snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .filter(|id| id.starts_with("home.history.") && id.ends_with(".card"))
        .map(str::to_string)
        .collect();
    assert_eq!(history_ids.len(), 3);
    let history_bounds: Vec<_> = history_ids.iter().map(|id| bounds(&snap, id)).collect();
    for (index, a) in history_bounds.iter().enumerate() {
        for b in history_bounds.iter().skip(index + 1) {
            assert!(!overlaps(*a, *b), "history cards overlap: {a:?} vs {b:?}");
        }
    }

    // Library: torrent cards wrap into rows without overlapping each other or
    // later sections.
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.torrents").is_object());
    let card_ids: Vec<String> = snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .filter(|id| id.starts_with("library.torrent.") && id.ends_with(".card"))
        .map(str::to_string)
        .collect();
    assert_eq!(card_ids.len(), 4);
    let card_bounds: Vec<_> = card_ids.iter().map(|id| bounds(&snap, id)).collect();
    for (index, a) in card_bounds.iter().enumerate() {
        assert!(
            a.1 >= component(&snap, "library.section.torrents")["bounds"]["y"]
                .as_f64()
                .unwrap()
        );
        for b in card_bounds.iter().skip(index + 1) {
            assert!(!overlaps(*a, *b), "library cards overlap: {a:?} vs {b:?}");
        }
    }
    let local = bounds(&snap, "library.section.local");
    for card in &card_bounds {
        assert!(
            card.1 + card.3 <= local.1,
            "library card {card:?} overlaps local section start {}",
            local.1
        );
    }

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn top_navigation_profile_and_compact_menus_work() {
    use gpui::{px, size};

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let snap = ui_snapshot(&root, &mut vcx);
    // Desktop top navigation: centered links, brand on the left, actions right.
    assert_eq!(component(&snap, "nav.home")["label"], "Home");
    assert_eq!(component(&snap, "nav.search")["label"], "Discover");
    assert_eq!(component(&snap, "nav.library")["label"], "Library");
    assert_eq!(component(&snap, "nav.downloads")["label"], "Downloads");
    assert_eq!(component(&snap, "nav.home")["toggled"], "True");
    // Content is centered at the max width on a wide window, full width below.
    let window_width = snap["window"]["width"].as_f64().unwrap() as f32;
    let app_bounds = &component(&snap, "app.root")["bounds"];
    assert_eq!(app_bounds["width"].as_f64().unwrap() as f32, window_width);
    let home_bounds = &component(&snap, "home.screen")["bounds"];
    let home_width = home_bounds["width"].as_f64().unwrap() as f32;
    let home_x = home_bounds["x"].as_f64().unwrap() as f32;
    assert!(home_width <= 1400.0);
    assert!((home_width - window_width.min(1400.0)).abs() < 2.0);
    assert!((home_x - (window_width - home_width) / 2.0).abs() < 2.0);

    // Profile menu exposes History, Search plugins and Settings.
    click(&mut vcx, "topnav.profile");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "topnav.profile_menu").is_object());
    assert!(component(&snap, "topnav.profile.history").is_object());
    assert!(component(&snap, "topnav.profile.plugins").is_object());
    assert!(component(&snap, "topnav.profile.settings").is_object());
    click(&mut vcx, "topnav.profile.history");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "history");
    assert!(!has_component(&snap, "topnav.profile_menu"));

    // Right-side search and settings actions navigate without a sidebar.
    click(&mut vcx, "topnav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search");
    assert_eq!(component(&snap, "nav.search")["toggled"], "True");
    click(&mut vcx, "nav.settings");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert_eq!(component(&snap, "nav.settings")["toggled"], "True");

    // Narrow window switches to the compact menu.
    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(720.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert!(!has_component(&snap, "nav.library"));
    assert!(!has_component(&snap, "nav.settings"));
    assert!(component(&snap, "topnav.menu").is_object());
    click(&mut vcx, "topnav.menu");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "topnav.menu_panel").is_object());
    for id in [
        "nav.home",
        "nav.search",
        "nav.library",
        "nav.downloads",
        "topnav.menu.history",
        "topnav.menu.settings",
        "topnav.menu.plugins",
    ] {
        assert!(has_component(&snap, id), "missing compact menu item {id}");
    }
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "home");
    assert!(!has_component(&snap, "topnav.menu_panel"));
    click(&mut vcx, "topnav.menu");
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "library");
    assert!(!has_component(&snap, "topnav.menu_panel"));
    assert_eq!(
        component(&snap, "app.root")["bounds"]["width"]
            .as_f64()
            .unwrap(),
        600.0
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn redesign_pages_have_search_filters_and_keyboard_tab_activation() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    let plugin_engine = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .search_plugins()
            .first()
            .map(|plugin| plugin.engine.clone())
            .expect("test plugin")
    });

    // Home has a clear heading and accessible Add Video action.
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "home.heading").is_object());
    assert!(component(&snap, "home.subtitle").is_object());

    // Global keyboard traversal: Tab reaches navigation items and Enter opens
    // the focused destination. Text inputs keep their own editing context.
    let mut reached_settings = false;
    for _ in 0..24 {
        let snap = ui_snapshot(&root, &mut vcx);
        if snap["focused"]["element_id"].as_str() == Some("nav.settings") {
            reached_settings = true;
            break;
        }
        vcx.simulate_keystrokes("tab");
        refresh(&mut vcx);
    }
    assert!(reached_settings, "Tab traversal never reached nav.settings");
    vcx.simulate_keystrokes("enter");
    vcx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::KeyUp(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse("enter").unwrap(),
            }),
            cx,
        );
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");

    // Settings search and category tabs filter sections without losing controls.
    assert!(component(&snap, "settings.heading").is_object());
    assert!(component(&snap, "settings.search_input").is_object());
    assert!(component(&snap, "settings.category.playback").is_object());
    click(&mut vcx, "settings.category.about");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.about").is_object());
    assert!(!has_component(&snap, "settings.section.playback"));
    click(&mut vcx, "settings.category.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.playback").is_object());
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.search_input"), "subtitle").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.content").is_object());
    assert!(component(&snap, "settings.auto_subtitles_toggle").is_object());
    assert!(!has_component(&snap, "settings.section.playback"));
    assert!(!has_component(&snap, "settings.section.about"));
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.search_input"), "zzzzzz").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.no_matches").is_object());
    click(&mut vcx, "settings.category.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.playback").is_object());

    // Library has search, category tabs, sort and grid/list view controls.
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.heading").is_object());
    assert!(component(&snap, "library.search_input").is_object());
    assert_eq!(component(&snap, "library.view.grid")["toggled"], "True");
    click(&mut vcx, "library.view.list");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.view.list")["toggled"], "True");
    assert_eq!(component(&snap, "library.view.grid")["toggled"], "False");
    click(&mut vcx, "library.filter.movies");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.filter.movies")["toggled"], "True");
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));
    click(&mut vcx, "library.filter.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.torrents").is_object());
    assert!(component(&snap, "library.section.local").is_object());

    // Plugins marketplace: heading, trust warning, install panel, filters and
    // real installed-plugin card with actions.
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search_plugins");
    assert_eq!(component(&snap, "nav.plugins")["toggled"], "True");
    assert!(component(&snap, "plugins.heading").is_object());
    assert!(component(&snap, "plugins.trust_warning").is_object());
    assert!(component(&snap, "plugins.install_panel").is_object());
    assert!(component(&snap, &format!("plugins.{plugin_engine}.card")).is_object());
    assert!(component(&snap, &format!("plugins.{plugin_engine}.toggle")).is_object());
    click(&mut vcx, "plugins.filter.disabled");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.no_matches").is_object());
    click(&mut vcx, "plugins.filter_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("plugins.{plugin_engine}.card")).is_object());
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("plugins.search_input"), "no-such-plugin").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.no_matches").is_object());
    click(&mut vcx, "plugins.filter_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("plugins.{plugin_engine}.card")).is_object());

    // Downloads page header and subtitle are present with the empty state.
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "downloads.heading").is_object());
    assert!(component(&snap, "downloads.add_video").is_object());
    assert!(component(&snap, "downloads.empty").is_object());
}

/// Discover renders one page of results at a time and reveals the next page on
/// demand, so a very large result set never becomes thousands of live cards.
#[test]
fn discover_pages_results_and_reveals_more() {
    use torrent_video_player::core::state::{RESULT_PAGE_SIZE, ResultInspection};
    use torrent_video_player::search::organize::result_key;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");

    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.cancelled = false;
        search.last_query = Some("paging test".to_string());
        search.show_all = true;
        search.results = (0..45)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Paging Result {index}"),
                size_bytes: 1024 * (index as i64 + 1),
                seeds: 100 - index as i64,
                leech: 1,
                engine_url: "https://paging.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "paging".to_string(),
                engine_name: "Paging Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
        // Unavailable rows render in the grid but queue no inspection work.
        search.inspections = search
            .results
            .iter()
            .map(|result| {
                (
                    result_key(result),
                    ResultInspection::Unavailable("test fixture".to_string()),
                )
            })
            .collect();
        search.inspect_total = 0;
        search.inspect_done = 0;
        search.results_visible = RESULT_PAGE_SIZE;
        cx.notify();
    });

    let cards = |snap: &Value| {
        snap["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|component| component["id"].as_str())
            .filter(|id| {
                id.strip_prefix("search.result.")
                    .is_some_and(|rest| !rest.contains('.'))
            })
            .count()
    };

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(cards(&snap), RESULT_PAGE_SIZE, "first page of cards");
    assert!(has_component(&snap, "search.show_more"));

    // Scrolling to the bottom of the list reveals the next page.
    for _ in 0..14 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(600.0), gpui::px(400.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-400.0))),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    let revealed = vcx.read_entity(&root, |view, _| {
        view.coordinator().state().search.results_visible
    });
    assert!(
        revealed > RESULT_PAGE_SIZE,
        "infinite scroll must reveal more than the first page, got {revealed}"
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        cards(&snap),
        revealed.min(45),
        "revealed cards are rendered"
    );

    // The button keeps working for keyboard and scrollbar users.
    if revealed < 45 {
        if has_component(&snap, "search.show_more") {
            click(&mut vcx, "search.show_more");
        }
        root.update(&mut vcx, |view, _| {
            view.coordinator_mut()
                .execute(torrent_video_player::core::commands::Command::SearchShowMoreResults)
        });
        let snap = ui_snapshot(&root, &mut vcx);
        let now = vcx.read_entity(&root, |view, _| {
            view.coordinator().state().search.results_visible
        });
        assert!(now > revealed, "show-more reveals another page");
        assert_eq!(cards(&snap), now.min(45));
    }

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::SearchShowMoreResults)
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(cards(&snap), 45, "last page is partial and stops there");
    assert!(
        !has_component(&snap, "search.show_more"),
        "no show-more button once every result is revealed"
    );
}

/// A failing engine is logged and named in one muted note instead of a full
/// error card per source.
#[test]
fn failing_engine_is_a_muted_note_not_an_error_card() {
    use torrent_video_player::search::EngineReport;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.last_query = Some("failing engine".to_string());
        search.reports = vec![
            EngineReport {
                engine: "boom".to_string(),
                engine_name: "Boom Engine".to_string(),
                error: Some("timed out after 30s".to_string()),
                ..Default::default()
            },
            EngineReport {
                engine: "quiet".to_string(),
                engine_name: "Quiet Engine".to_string(),
                ..Default::default()
            },
        ];
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(&snap, "search.sources_failed"));
    assert!(!has_component(&snap, "search.error.boom"));
    let note = component(&snap, "search.sources_failed");
    assert_eq!(note["role"], "Status");
}

/// The Plugins screen shows each engine's reliability score once it has run,
/// and offers a reset that returns it to the neutral prior.
#[test]
fn plugins_page_shows_and_resets_reliability_scores() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);

    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    let unscored = component(&snap, "plugins.discover.reliability");
    assert_eq!(unscored["role"], "Label");
    assert!(
        unscored["label"]
            .as_str()
            .unwrap_or_default()
            .contains("not scored"),
        "a fresh plugin is unscored: {unscored:?}"
    );
    assert!(!has_component(&snap, "plugins.discover.reset_score"));

    // Run one real search so the engine gets a score.
    click(&mut vcx, "nav.search");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("search.query_input"), "fixture").unwrap();
    });
    click(&mut vcx, "search.submit");
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        let done = root.read_with(&vcx, |view, _| {
            let search = &view.coordinator().state().search;
            !search.running && !search.results.is_empty()
        });
        if done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the search"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    let scored = component(&snap, "plugins.discover.reliability");
    let label = scored["label"].as_str().unwrap_or_default().to_string();
    assert!(
        label.contains('%'),
        "the plugin card shows a reliability percentage: {label}"
    );
    assert!(has_component(&snap, "plugins.discover.reset_score"));

    click(&mut vcx, "plugins.discover.reset_score");
    let snap = ui_snapshot(&root, &mut vcx);
    let reset = component(&snap, "plugins.discover.reliability");
    assert!(
        reset["label"]
            .as_str()
            .unwrap_or_default()
            .contains("not scored"),
        "reset returns the engine to the neutral prior: {reset:?}"
    );
    assert!(!has_component(&snap, "plugins.discover.reset_score"));
    vcx.read_entity(&root, |view, _| {
        assert!(
            view.coordinator().search_reliability().is_empty(),
            "no score rows survive the reset"
        );
    });
}

/// Settings → Data offers backup and restore, with stable ids.
#[test]
fn settings_data_section_offers_backup_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.data");

    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.data").is_object());
    let create = component(&snap, "settings.backup.create");
    assert_eq!(create["role"], "Button");
    assert_eq!(create["label"], "Back up…");
    let restore = component(&snap, "settings.backup.restore");
    assert_eq!(restore["role"], "Button");
    assert_eq!(restore["label"], "Restore…");
    assert_eq!(
        component(&snap, "settings.category.data")["toggled"],
        "True"
    );

    // Searching for "backup" finds the section from any category.
    click(&mut vcx, "settings.category.all");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.search_input"), "backup").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.data").is_object());
}
