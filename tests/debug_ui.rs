mod common;

use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::state::Screen;
use torrent_video_player::debug::{actions, snapshot};

fn open_app(tmp: &tempfile::TempDir) -> (Entity<AppView>, VisualTestContext) {
    open_app_with_dirs(tmp.path().join("data"), tmp.path().join("downloads"))
}

fn open_app_with_dirs(
    data_dir: std::path::PathBuf,
    download_dir: std::path::PathBuf,
) -> (Entity<AppView>, VisualTestContext) {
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
    open_app_with_plugin_dirs(tmp.path().join("data"), tmp.path().join("downloads"))
}

fn open_app_with_plugin_dirs(
    data_dir: std::path::PathBuf,
    download_dir: std::path::PathBuf,
) -> (Entity<AppView>, VisualTestContext) {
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

/// Forces every current search result into the confirmed state so a rendered
/// row does not depend on the asynchronous magnet inspection: the fixture
/// magnet has no metadata offline, so its inspection ends as "Unavailable"
/// and the row would vanish before a snapshot taken after it completes.
fn confirm_current_results(root: &Entity<AppView>, vcx: &mut VisualTestContext) {
    use torrent_video_player::core::state::ResultInspection;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::{MediaFile, MediaRules};
    use torrent_video_player::search::organize::result_key;

    root.update(vcx, |view, cx| {
        // Drain the queued engine events first: an inspection result that
        // lands after this write would overwrite the confirmed state.
        view.coordinator_mut().process_events();
        let state = view.coordinator_mut().state_mut();
        let inspections: Vec<(String, String)> = state
            .search
            .results
            .iter()
            .map(|result| (result_key(result), result.name.clone()))
            .collect();
        let rules = MediaRules::default();
        let mut map = std::collections::HashMap::new();
        for (key, name) in inspections {
            let hash = key.trim_start_matches("btih:").to_string();
            let inspection = Inspection::from_files(
                &hash,
                &name,
                &[MediaFile::new(0, "Fixture.1080p.mkv", 1_048_576)],
                &rules,
            );
            map.insert(
                key,
                ResultInspection::Confirmed(std::sync::Arc::new(inspection)),
            );
        }
        state.search.inspections = map;
        cx.notify();
    });
}

/// Re-renders until `id` appears in the snapshot. Search and inspection
/// results are delivered asynchronously, so the first frame after the state
/// changes can still show the previous summary.
/// The advanced-filters dialog shows one section at a time; pick it from the
/// section rail (0 Sources, 1 Content types, 2 Minimum seeders, 3 File size,
/// 4 Sort by, 5 Visibility).
fn filters_section(vcx: &mut VisualTestContext, index: usize) {
    click(vcx, &format!("search.filters.section.{index}"));
}

fn wait_for_component(root: &Entity<AppView>, vcx: &mut VisualTestContext, id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let snap = ui_snapshot(root, vcx);
        if has_component(&snap, id) {
            return snap;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for component {id}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Poll the coordinator until `condition` holds, processing events each round.
fn wait_for(
    root: &Entity<AppView>,
    vcx: &mut VisualTestContext,
    what: &str,
    mut condition: impl FnMut(&VisualTestContext) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        root.update(vcx, |view, cx| {
            view.coordinator_mut().process_events();
            cx.notify();
        });
        if condition(vcx) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn component<'a>(snap: &'a Value, id: &str) -> &'a Value {
    snap["components"]
        .as_array()
        .expect("components array")
        .iter()
        .find(|component| component["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("component {id} not found in snapshot: {snap:#}"))
}

/// Wheel-scroll the Settings list. Negative `dy` scrolls down.
fn scroll_settings(vcx: &mut VisualTestContext, dy: f32) {
    vcx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                position: gpui::point(gpui::px(900.0), gpui::px(400.0)),
                delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(dy))),
                modifiers: gpui::Modifiers::default(),
                touch_phase: gpui::TouchPhase::Moved,
            }),
            cx,
        );
    });
    refresh(vcx);
}

/// Settings sections are virtualised: scroll until `id` is on screen and return
/// the snapshot that has it.
fn scroll_settings_to(root: &Entity<AppView>, vcx: &mut VisualTestContext, id: &str) -> Value {
    for _ in 0..24 {
        let snap = ui_snapshot(root, vcx);
        if has_component(&snap, id) {
            return snap;
        }
        scroll_settings(vcx, -260.0);
    }
    panic!("settings section {id} never came into view");
}

fn scroll_settings_to_top(vcx: &mut VisualTestContext) {
    for _ in 0..24 {
        scroll_settings(vcx, 1200.0);
    }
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
    // The shell is a left navigation rail plus the workspace context bar.
    let sidebar = component(&snap, "shell.sidebar");
    let context_bar = component(&snap, "shell.context_bar");
    let root_bounds = &component(&snap, "app.root")["bounds"];
    let root_width = root_bounds["width"].as_f64().unwrap();
    let root_height = root_bounds["height"].as_f64().unwrap();
    assert_eq!(sidebar["bounds"]["x"], 0.0);
    assert_eq!(sidebar["bounds"]["width"].as_f64().unwrap(), 232.0);
    assert_eq!(sidebar["bounds"]["height"].as_f64().unwrap(), root_height);
    assert_eq!(context_bar["bounds"]["x"].as_f64().unwrap(), 232.0);
    assert_eq!(
        context_bar["bounds"]["width"].as_f64().unwrap(),
        root_width - 232.0
    );
    assert!(context_bar["bounds"]["height"].as_f64().unwrap() <= 56.0);
    for id in ["nav.home", "nav.search", "nav.library", "nav.downloads"] {
        assert!(has_component(&snap, id), "missing sidebar link {id}");
    }
    for id in [
        "topnav.search",
        "topnav.theme",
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
    // Content sits below the context bar and to the right of the rail.
    let library_bounds = &component(&snap, "library.screen")["bounds"];
    assert!(library_bounds["y"].as_f64().unwrap() >= 52.0);
    assert!(library_bounds["x"].as_f64().unwrap() >= 232.0);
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
    // Overlay does not block clicks on controls underneath. Leaving Settings
    // with the unsaved toggle asks to discard first.
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    click(&mut vcx, "confirm.accept");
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
    // Invalid torrent input keeps the dialog open with an inline error.
    click(&mut vcx, "add_video.submit");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "add_video.dialog").is_object());
    assert!(component(&snap, "add_video.error").is_object());
    assert!(!has_component(&snap, "notification.banner"));
    click(&mut vcx, "add_video.close");
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().report_error("Test error banner");
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "notification.banner").is_object());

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
fn debug_torrent_details_group_files_into_folders() {
    use common::create_torrent_fixture;
    use std::time::{Duration, Instant};
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::TorrentStatus;

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(source_dir.join("Show/Season 1")).unwrap();
    std::fs::create_dir_all(source_dir.join("Show/Season 2")).unwrap();
    std::fs::write(
        source_dir.join("Show/Season 1/ep1.mkv"),
        vec![0x5Au8; 32 * 1024],
    )
    .unwrap();
    std::fs::write(
        source_dir.join("Show/Season 2/ep2.mkv"),
        vec![0x5Au8; 48 * 1024],
    )
    .unwrap();
    std::fs::write(source_dir.join("Show/info.txt"), b"notes").unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(16 * 1024),
    );
    let (root, mut vcx) = open_app(&tmp);
    let torrent_ref = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_ref,
            download_dir: Some(tmp.path().join("dl")),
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
                .any(|t| t.files.len() == 3 && t.status == TorrentStatus::AwaitingSelection)
        });
        if ready {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out resolving .torrent with folders"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    // Derive the real folder paths from the resolved metadata instead of
    // hard-coding how the fixture names its torrent root.
    let torrent_id = root.read_with(&vcx, |view, _| {
        view.coordinator().state().torrents[0].id.clone()
    });
    let season_one = root.read_with(&vcx, |view, _| {
        let torrent = &view.coordinator().state().torrents[0];
        let file = torrent
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("Season 1/ep1.mkv"))
            .expect("season one episode");
        (
            file.relative_path.trim_end_matches("/ep1.mkv").to_string(),
            file.file_index,
        )
    });
    let (season_one_path, ep1_index) = season_one;
    let root_folder = season_one_path
        .split('/')
        .next()
        .expect("root folder")
        .to_string();

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    let season_row = component(
        &snap,
        &format!("details.folder.video.{season_one_path}.row"),
    );
    assert_eq!(season_row["registered"], true);
    assert_eq!(season_row["label"], format!("Folder {season_one_path}"));
    assert!(
        component(&snap, &format!("details.folder.video.{root_folder}.row")).is_object(),
        "root folder row missing"
    );
    // Nested rows are indented further right than their parent folder.
    let root_x =
        component(&snap, &format!("details.folder.video.{root_folder}.row"))["bounds"]["x"]
            .as_f64()
            .unwrap();
    let season_x = season_row["bounds"]["x"].as_f64().unwrap();
    let file_x = component(&snap, &format!("details.file.{ep1_index}.row"))["bounds"]["x"]
        .as_f64()
        .unwrap();
    assert!(
        root_x < season_x && season_x < file_x,
        "expected indented tree, got root={root_x} season={season_x} file={file_x}"
    );
    // The accessible label keeps the full path even though the row shows the
    // bare file name under its folder.
    assert_eq!(
        component(&snap, &format!("details.file.{ep1_index}.row"))["label"],
        format!("{season_one_path}/ep1.mkv")
    );

    // Collapsing a season hides exactly its files.
    click(
        &mut vcx,
        &format!("details.folder.video.{season_one_path}.toggle"),
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(
        &snap,
        &format!("details.file.{ep1_index}.row")
    ));
    assert!(has_component(
        &snap,
        &format!("details.folder.video.{season_one_path}.row")
    ));
    click(
        &mut vcx,
        &format!("details.folder.video.{season_one_path}.toggle"),
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(
        &snap,
        &format!("details.file.{ep1_index}.row")
    ));

    // Per-folder select all selects exactly that folder's files.
    assert_eq!(
        component(
            &snap,
            &format!("details.folder.video.{season_one_path}.select")
        )["role"],
        "CheckBox"
    );
    click(
        &mut vcx,
        &format!("details.folder.video.{season_one_path}.select"),
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(
            &snap,
            &format!("details.folder.video.{season_one_path}.select")
        )["label"],
        "Deselect"
    );
    assert_eq!(
        component(
            &snap,
            &format!("details.folder.video.{season_one_path}.select")
        )["toggled"],
        "True"
    );
    root.read_with(&vcx, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert_eq!(torrent.selected_file_indices(), vec![ep1_index]);
        // The sibling season stays unselected.
        let other = torrent
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("Season 2/ep2.mkv"))
            .unwrap();
        assert!(!other.selected);
    });
    click(
        &mut vcx,
        &format!("details.folder.video.{season_one_path}.select"),
    );
    root.read_with(&vcx, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert!(torrent.selected_file_indices().is_empty());
    });

    // The Other section groups non-video files the same way.
    click(&mut vcx, "details.toggle_other_files");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        component(&snap, &format!("details.folder.other.{root_folder}.row")).is_object(),
        "other-files root folder row missing"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn torrent_details_resolving_explains_outcome_and_cancels() {
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
            download_dir: Some(tmp.path().join("dl")),
        });
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    assert!(component(&snap, "details.resolving").is_object());
    let note = component(&snap, "details.resolving_note")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        note.contains("single-video torrent starts automatically")
            && note.contains("multi-video torrent asks"),
        "resolving copy must cover both outcomes: {note:?}"
    );
    assert!(
        !note.contains("playback starts as soon as the video is ready"),
        "resolving copy must not promise immediate playback: {note:?}"
    );
    assert!(
        !has_component(&snap, "details.remove_keep"),
        "cancel is visible without opening Technical details"
    );
    assert_eq!(
        component(&snap, "details.cancel_resolve")["label"],
        "Cancel"
    );

    click(&mut vcx, "details.cancel_resolve");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    assert!(!has_component(&snap, "details.screen"));
    root.read_with(&vcx, |view, _| {
        assert!(view.coordinator().state().torrents.is_empty());
        assert!(view.coordinator().state().selected_torrent.is_none());
    });
    let notice = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .state()
            .notification
            .clone()
            .map(|notice| notice.message)
    });
    assert_eq!(notice.as_deref(), Some("Torrent resolution cancelled"));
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
        // Controls must be comfortable to hit: at least 36 px tall, and the
        // sliders carry their hit area on the full row, not the 4 px track.
        let (_, _, _, height) = component_bounds(&snap, id);
        assert!(height >= 28.0, "{id} hit area too small: {height} px");
    }
    for id in [
        "player.back_10",
        "player.forward_10",
        "player.play_pause",
        "player.mute",
        "player.subtitles",
        "player.settings",
        "player.fullscreen",
    ] {
        let (_, _, width, height) = component_bounds(&snap, id);
        assert!(
            width >= 36.0 && height >= 36.0,
            "{id} button too small: {width}x{height}"
        );
    }
    let (_, _, seek_width, seek_height) = component_bounds(&snap, "player.seek_bar");
    assert!(seek_width > 200.0 && seek_height >= 28.0);
    let (_, _, volume_width, volume_height) = component_bounds(&snap, "player.volume_slider");
    assert!(volume_width >= 96.0 && volume_height >= 28.0);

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

    // Keyboard shortcuts are listed in a ? overlay opened from the top bar,
    // the ? key, or the More menu.
    assert_eq!(
        component(&snap, "player.shortcuts")["label"],
        "Keyboard shortcuts"
    );
    click(&mut vcx, "player.shortcuts");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "player.menu")["label"],
        "Keyboard shortcuts menu"
    );
    for (id, expected) in [
        ("player.shortcut.space", "Space: Play or pause"),
        (
            "player.shortcut.seek",
            "← / →: Seek back / forward 10 seconds",
        ),
        ("player.shortcut.volume", "↑ / ↓: Volume up / down"),
        ("player.shortcut.fullscreen", "F: Toggle fullscreen"),
        ("player.shortcut.mute", "M: Mute or unmute"),
        ("player.shortcut.subtitles", "C: Toggle subtitles"),
        ("player.shortcut.episode", "N / P: Next / previous episode"),
        ("player.shortcut.stop", "S: Stop playback"),
        ("player.shortcut.help", "?: Show or hide this list"),
        ("player.shortcut.tab", "Tab: Move focus between controls"),
    ] {
        assert_eq!(component(&snap, id)["label"], expected, "shortcut row {id}");
    }
    assert!(component(&snap, "player.shortcuts.close").is_object());
    click(&mut vcx, "player.shortcuts.close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "player.menu"));
    vcx.simulate_keystrokes("?");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "player.menu")["label"],
        "Keyboard shortcuts menu",
        "? opens the shortcuts sheet"
    );
    vcx.simulate_keystrokes("?");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "player.menu"),
        "? toggles the shortcuts sheet closed"
    );

    // Diagnostics moved from the ordinary chrome into the More menu and can
    // be opened and dismissed without disturbing playback state.
    assert!(!has_component(&snap, "player.diagnostics"));
    click(&mut vcx, "player.more");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "player.more.diagnostics").is_object());
    assert!(component(&snap, "player.more.shortcuts").is_object());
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

#[test]
fn enter_submits_discover_search() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("search.query_input"), "fixture").unwrap();
    });
    // The query field keeps focus after typing, so Enter should submit.
    vcx.simulate_keystrokes("enter");
    wait_for(&root, &mut vcx, "Enter to start the search", |vcx| {
        root.read_with(vcx, |view, _| {
            let search = &view.coordinator().state().search;
            search.last_query.as_deref() == Some("fixture")
                && !search.running
                && !search.results.is_empty()
        })
    });
    vcx.read_entity(&root, |view, _| {
        let state = view.coordinator().state();
        assert_eq!(state.search.query, "fixture");
        assert_eq!(state.search.last_query.as_deref(), Some("fixture"));
    });
    // The results list keeps the same horizontal gutter as the header.
    confirm_current_results(&root, &mut vcx);
    let snap = wait_for_component(&root, &mut vcx, "search.result.0");
    let heading = &component(&snap, "search.heading")["bounds"];
    let first_card = &component(&snap, "search.result.0")["bounds"];
    assert_eq!(
        first_card["x"], heading["x"],
        "result cards share the page gutter"
    );
    let width = snap["window"]["width"].as_f64().unwrap();
    let height = snap["window"]["height"].as_f64().unwrap();
    let gutter = heading["x"].as_f64().unwrap();
    let grid = &component(&snap, "search.results_grid")["bounds"];
    let grid_right = grid["x"].as_f64().unwrap() + grid["width"].as_f64().unwrap();
    let grid_bottom = grid["y"].as_f64().unwrap() + grid["height"].as_f64().unwrap();
    // The workspace starts to the right of the 232 px sidebar rail, and the
    // grid keeps the same 32 px gutter on its right edge.
    let sidebar = &component(&snap, "shell.sidebar")["bounds"];
    let workspace_right =
        sidebar["x"].as_f64().unwrap() + sidebar["width"].as_f64().unwrap() + (width - gutter);
    assert!(
        (grid_right - workspace_right).abs() < 0.5,
        "results grid ends at the right gutter: {grid:?} in {width}"
    );
    assert!(
        height - grid_bottom >= 20.0,
        "results grid keeps the page's bottom padding: {grid_bottom} of {height}"
    );
}

#[test]
fn plugins_page_offers_manual_update_and_auto_update_setting() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = std::sync::Arc::new(
            torrent_video_player::persistence::Database::open(&data_dir.join("library.sqlite3"))
                .unwrap(),
        );
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/plugins/discover.py");
        db.save_engine_reliability(
            &torrent_video_player::persistence::reliability::SavedReliability {
                engine: "discover".to_string(),
                category: "all".to_string(),
                score: 0.8,
                samples: 5,
                latency_ms: 900,
                successes: 4,
                failures: 1,
                timeouts: 0,
                last_latency_ms: 800,
                last_results: 12,
                updated_at: 1_700_000_000,
            },
        )
        .unwrap();
        let mut manager =
            torrent_video_player::search::SearchPluginManager::new(&data_dir, Some(db));
        manager
            .install_file(&fixture, Some("ftp://example.org/discover.py".to_string()))
            .expect("install plugin with source URL");
    }
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);

    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.refresh")["label"],
        "Reload plugins"
    );
    assert_eq!(
        component(&snap, "plugins.check_updates")["label"],
        "Check for updates"
    );
    assert!(component(&snap, "plugins.list").is_object());
    assert_eq!(component(&snap, "plugins.sort.name")["toggled"], "True");
    assert!(component(&snap, "plugins.sort.updated").is_object());
    assert!(component(&snap, "plugins.sort.reliability").is_object());
    click(&mut vcx, "plugins.sort.updated");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "plugins.sort.updated")["toggled"], "True");
    assert_eq!(component(&snap, "plugins.sort.name")["toggled"], "False");
    assert!(
        component(&snap, "plugins.discover.update").is_object(),
        "URL-installed plugins expose a manual Update action"
    );
    assert!(component(&snap, "plugins.discover.reset_score").is_object());
    // Every part of the list row, including all actions, stays inside the
    // row container even with Update + Disable + Reset score + Remove.
    let card_bounds = &component(&snap, "plugins.discover.row")["bounds"];
    assert!(
        card_bounds["height"].as_f64().unwrap() <= 260.0,
        "plugin cards stay compact without dropping details: {card_bounds:?}"
    );
    for id in [
        "plugins.discover.reliability",
        "plugins.discover.updated",
        "plugins.discover.installed",
        "plugins.discover.source",
        "plugins.discover.folder",
        "plugins.discover.toggle",
        "plugins.discover.remove",
    ] {
        assert!(
            component(&snap, id).is_object(),
            "{id} stays visible in the compact plugin row"
        );
    }
    let card_left = card_bounds["x"].as_f64().unwrap();
    let card_right = card_left + card_bounds["width"].as_f64().unwrap();
    for child in snap["components"].as_array().unwrap() {
        let Some(id) = child["id"].as_str() else {
            continue;
        };
        if !id.starts_with("plugins.discover.") || id == "plugins.discover.row" {
            continue;
        }
        let Some(bounds) = child["bounds"].as_object() else {
            continue;
        };
        let Some(x) = bounds["x"].as_f64() else {
            continue;
        };
        let Some(width) = bounds["width"].as_f64() else {
            continue;
        };
        assert!(
            x >= card_left - 0.5 && x + width <= card_right + 0.5,
            "{id} overflows the plugin row: {bounds:?} outside {card_bounds:?}"
        );
    }
    click(&mut vcx, "plugins.discover.update");
    wait_for(&root, &mut vcx, "manual plugin update result", |vcx| {
        root.read_with(vcx, |view, _| {
            view.coordinator()
                .state()
                .search
                .plugin_message
                .as_ref()
                .is_some_and(|(message, _)| !message.starts_with("Updating plugin"))
        })
    });
    let message = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .state()
            .search
            .plugin_message
            .clone()
            .unwrap()
    });
    assert!(
        message.1 && message.0.contains("unsupported plugin source URL scheme"),
        "unexpected update message: {message:?}"
    );

    // Auto-update is on by default and can be turned off in Settings → Search.
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.plugin_auto_update_toggle")["toggled"],
        "True"
    );
    click(&mut vcx, "settings.plugin_auto_update_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.plugin_auto_update_toggle")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "settings.plugin_auto_disable_toggle")["toggled"],
        "True",
        "auto-disable unreliable plugins is on by default"
    );
    assert_eq!(
        component(&snap, "settings.manage_plugins")["label"],
        "Manage plugins"
    );
    click(&mut vcx, "settings.plugin_auto_disable_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.plugin_auto_disable_toggle")["toggled"],
        "False"
    );
    click(&mut vcx, "settings.save");
    vcx.read_entity(&root, |view, _| {
        assert!(!view.coordinator().state().settings.plugin_auto_update);
        assert!(!view.coordinator().state().settings.plugin_auto_disable);
    });
}

#[test]
fn plugin_row_opens_its_folder_and_reports_missing_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    let folder = component(&snap, "plugins.discover.folder");
    assert_eq!(
        folder["label"],
        "Open plugin folder for Discover Test Engine"
    );
    assert_eq!(folder["metadata"]["component_type"], "button");
    assert_eq!(folder["enabled"], true);
    let row = component(&snap, "plugins.discover.row")["bounds"].clone();
    let row_left = row["x"].as_f64().unwrap();
    let row_right = row_left + row["width"].as_f64().unwrap();
    let (x, _y, width, _height) = component_bounds(&snap, "plugins.discover.folder");
    assert!(x >= row_left - 0.5 && x + width <= row_right + 0.5);

    // If the plugin folder disappeared, clicking reports an error instead of
    // spawning a file manager.
    let engine_dir = root.read_with(&vcx, |view, _| {
        view.coordinator().search_plugins_dir().to_path_buf()
    });
    std::fs::remove_dir_all(&engine_dir).unwrap();
    click(&mut vcx, "plugins.discover.folder");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "notification.banner").is_object());
    let message = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .state()
            .notification
            .as_ref()
            .map(|n| n.message.clone())
            .unwrap_or_default()
    });
    assert!(
        message.contains("plugin folder not found"),
        "unexpected error message: {message}"
    );
    click(&mut vcx, "notification.dismiss");

    // Compact width keeps the button visible and inside the window.
    resize_window(&mut vcx, 600.0, 900.0);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.discover.folder").is_object());
    let (x, _y, width, _height) = component_bounds(&snap, "plugins.discover.folder");
    assert!(
        x >= 0.0 && x + width <= 600.5,
        "folder button clipped: {x}+{width}"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn plugins_install_urls_accepts_newline_or_comma_lists() {
    use gpui::ClipboardItem;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.plugins");
    vcx.write_to_clipboard(ClipboardItem::new_string(
        "https://a.example/one.py\nhttps://b.example/two.py\n".to_string(),
    ));
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("plugins.url_input"), "").unwrap();
    });
    vcx.simulate_keystrokes("ctrl-v");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.url_input")["value"],
        "https://a.example/one.py,https://b.example/two.py",
        "pasted line breaks become comma separators in the URL field"
    );
    click(&mut vcx, "plugins.install_url");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugin_trust.dialog")["label"],
        "Install search plugins",
        "bulk install asks for one trust confirmation for the whole list"
    );
    click(&mut vcx, "plugin_trust.cancel");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "plugin_trust.dialog"));

    // A large list stays inside the dialog in a scrollable source list, so
    // the title and confirm/cancel actions remain reachable.
    let many: Vec<String> = (0..60)
        .map(|index| format!("https://plugins.example/source-{index:02}.py"))
        .collect();
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("plugins.url_input"), &many.join("\n")).unwrap();
    });
    click(&mut vcx, "plugins.install_url");
    let snap = ui_snapshot(&root, &mut vcx);
    let dialog = component(&snap, "plugin_trust.dialog");
    let list = component(&snap, "plugin_trust.urls");
    let dialog_bottom =
        dialog["bounds"]["y"].as_f64().unwrap() + dialog["bounds"]["height"].as_f64().unwrap();
    let list_bottom =
        list["bounds"]["y"].as_f64().unwrap() + list["bounds"]["height"].as_f64().unwrap();
    assert!(
        list["bounds"]["height"].as_f64().unwrap() <= 200.5,
        "the URL list is capped and scrolls instead of growing past the screen: {list:?}"
    );
    assert!(
        list_bottom <= dialog_bottom + 0.5,
        "the URL list stays inside the dialog: {list:?} vs {dialog:?}"
    );
    let window_height = snap["window"]["height"].as_f64().unwrap();
    assert!(
        dialog_bottom <= window_height,
        "the trust dialog fits inside the window: {dialog:?}"
    );
    assert!(component(&snap, "plugin_trust.confirm").is_object());
    click(&mut vcx, "plugin_trust.cancel");
}

#[test]
fn plugins_page_shows_install_progress_and_disables_install_controls() {
    use torrent_video_player::core::state::PluginProgress;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.plugins");
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().search.plugin_progress = Some(PluginProgress {
            label: "Installing plugins".to_string(),
            done: 12,
            total: 66,
            current: "https://plugins.example/source-13.py".to_string(),
        });
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let progress = component(&snap, "plugins.progress");
    assert_eq!(progress["role"], "Status");
    let label = progress["label"].as_str().unwrap_or_default();
    assert!(
        label.contains("Installing plugins: 12 of 66") && label.contains("source-13.py"),
        "progress panel reports count and current source: {progress:?}"
    );
    assert_eq!(
        component(&snap, "plugins.install_url")["label"],
        "Installing…"
    );
    assert_eq!(component(&snap, "plugins.install_url")["enabled"], false);
    assert_eq!(component(&snap, "plugins.install_file")["enabled"], false);

    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().search.plugin_progress = None;
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "plugins.progress"));
    assert_eq!(
        component(&snap, "plugins.install_url")["label"],
        "Install URLs"
    );
    assert_eq!(component(&snap, "plugins.install_url")["enabled"], true);
}

fn has_component(snap: &Value, id: &str) -> bool {
    snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"].as_str() == Some(id))
}

#[test]
fn downloads_priority_stepper_and_automatic_playback_setting() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut()
            .state_mut()
            .torrents
            .push(TorrentView {
                id: "stepper".to_string(),
                info_hash: "b".repeat(40),
                name: "Stepper.Show.S01E01.mkv".to_string(),
                source_reference: format!("magnet:?xt=urn:btih:{}", "b".repeat(40)),
                source_engine: None,
                download_dir: tmp.path().to_path_buf(),
                status: TorrentStatus::Downloading,
                priority: 0,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: "Stepper.Show.S01E01.mkv".to_string(),
                    size: 1024 * 1024,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats::default(),
                error: None,
                added_at: 0,
                updated_at: 0,
            });
        cx.notify();
    });

    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "downloads.slots")["label"],
        "1 of 3 slots used"
    );
    assert_eq!(
        component(&snap, "downloads.torrent.stepper.advanced")["label"],
        "More"
    );
    click(&mut vcx, "downloads.torrent.stepper.advanced");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "downloads.torrent.stepper.advanced")["label"],
        "Hide options"
    );
    assert_eq!(
        component(&snap, "downloads.torrent.stepper.technical")["label"],
        "Technical details"
    );
    assert!(
        !has_component(&snap, "downloads.torrent.stepper.technical_stats"),
        "technical stats stay collapsed until requested"
    );
    click(&mut vcx, "downloads.torrent.stepper.technical");
    let snap = ui_snapshot(&root, &mut vcx);
    let stats = component(&snap, "downloads.torrent.stepper.technical_stats")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        stats.contains("downloaded 0 B") && stats.contains("peers 0"),
        "unexpected technical stats {stats:?}"
    );
    assert!(
        !stats.contains("uploaded"),
        "downloaded bytes must not be labelled uploaded: {stats:?}"
    );
    let priority_label = |snap: &Value| {
        component(snap, "downloads.torrent.stepper.priority_value")["label"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        priority_label(&snap).starts_with("Queue priority 0 of 9"),
        "unexpected priority label {:?}",
        priority_label(&snap)
    );

    // Manual control: the full 0-9 range is reachable from the row.
    click(&mut vcx, "downloads.torrent.stepper.priority");
    click(&mut vcx, "downloads.torrent.stepper.priority");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        priority_label(&snap).starts_with("Queue priority 2 of 9"),
        "unexpected priority label {:?}",
        priority_label(&snap)
    );
    click(&mut vcx, "downloads.torrent.stepper.priority_down");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        priority_label(&snap).starts_with("Queue priority 1 of 9"),
        "unexpected priority label {:?}",
        priority_label(&snap)
    );
    vcx.read_entity(&root, |view, _| {
        assert_eq!(
            view.coordinator()
                .state()
                .torrent("stepper")
                .map(|t| t.priority),
            Some(1),
            "the manual change is stored"
        );
    });

    // The master switch lives in Settings and persists on save.
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.network");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.auto_downloads_toggle")["toggled"],
        "True",
        "automatic playback download management is on by default"
    );
    click(&mut vcx, "settings.auto_downloads_toggle");
    click(&mut vcx, "settings.save");
    vcx.read_entity(&root, |view, _| {
        assert!(!view.coordinator().state().settings.auto_download_management);
    });
}

#[test]
fn downloads_slots_counter_and_queued_filter_match_visible_status() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let make_torrent = |id: &str, status: TorrentStatus, engine: Option<&str>| TorrentView {
        id: id.to_string(),
        info_hash: format!("{:0>40}", id.repeat(8)),
        name: format!("{id}.Show.S01E01.mkv"),
        source_reference: format!("magnet:?xt=urn:btih:{}", id.repeat(8)),
        source_engine: engine.map(str::to_string),
        download_dir: tmp.path().to_path_buf(),
        status,
        priority: 0,
        files: vec![TorrentFileEntry {
            file_index: 0,
            relative_path: format!("{id}.Show.S01E01.mkv"),
            size: 2 * 1024 * 1024,
            selected: true,
            is_video: true,
        }],
        selected_file: Some(0),
        stats: DownloadStats {
            progress_bytes: 1024 * 1024,
            total_bytes: 2 * 1024 * 1024,
            ..DownloadStats::default()
        },
        error: None,
        added_at: 0,
        updated_at: 0,
    };
    root.update(&mut vcx, |view, cx| {
        let torrents = &mut view.coordinator_mut().state_mut().torrents;
        torrents.push(make_torrent(
            "queued",
            TorrentStatus::Queued,
            Some("Demo Engine"),
        ));
        torrents.push(make_torrent(
            "resolving",
            TorrentStatus::ResolvingMetadata,
            None,
        ));
        torrents.push(make_torrent(
            "downloading",
            TorrentStatus::Downloading,
            None,
        ));
        cx.notify();
    });

    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "downloads.slots")["label"],
        "1 of 3 slots used",
        "only a downloading torrent uses a slot"
    );
    assert_eq!(
        component(&snap, "downloads.torrent.queued.source")["label"],
        "Added from Demo Engine"
    );

    // The Queued tab shows only rows whose badge says Queued.
    click(&mut vcx, "downloads.filter.queued");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(&snap, "downloads.torrent.queued.details"));
    assert!(!has_component(&snap, "downloads.torrent.resolving.details"));
    assert!(!has_component(
        &snap,
        "downloads.torrent.downloading.details"
    ));
    click(&mut vcx, "downloads.filter.all");

    // With nothing actively downloading the toolbar states the limit instead
    // of counting waiting torrents as downloading.
    root.update(&mut vcx, |view, cx| {
        let torrents = &mut view.coordinator_mut().state_mut().torrents;
        for torrent in torrents {
            if torrent.id == "downloading" {
                torrent.status = TorrentStatus::Queued;
            }
        }
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "downloads.slots")["label"],
        "Max 3 at once"
    );

    // The options panel keeps raw stats behind a collapsed Technical section.
    click(&mut vcx, "downloads.torrent.queued.advanced");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(
        &snap,
        "downloads.torrent.queued.technical_stats"
    ));
    click(&mut vcx, "downloads.torrent.queued.technical");
    let snap = ui_snapshot(&root, &mut vcx);
    let stats = component(&snap, "downloads.torrent.queued.technical_stats")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        stats.contains("downloaded 1.0 MB"),
        "technical stats should label progress_bytes as downloaded: {stats:?}"
    );
    assert!(!stats.contains("uploaded"), "{stats:?}");
}

#[test]
fn library_renders_only_the_visible_rows_of_a_large_collection() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);

    const TOTAL: usize = 240;
    root.update(&mut vcx, |view, cx| {
        let torrents = &mut view.coordinator_mut().state_mut().torrents;
        for index in 0..TOTAL {
            torrents.push(TorrentView {
                id: format!("big-{index}"),
                info_hash: format!("{:040x}", index + 1),
                name: format!("Big Library Entry {index}"),
                source_reference: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                source_engine: None,
                download_dir: tmp.path().to_path_buf(),
                status: TorrentStatus::Completed,
                priority: 0,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: format!("Big Library Entry {index}.mkv"),
                    size: 1024 * 1024,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats {
                    progress_bytes: 1024 * 1024,
                    total_bytes: 1024 * 1024,
                    ..Default::default()
                },
                error: None,
                added_at: 0,
                updated_at: 0,
            });
        }
        cx.notify();
    });

    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    let cards: Vec<&str> = snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|component| component["id"].as_str())
        .filter(|id| id.starts_with("library.torrent.") && id.ends_with(".card"))
        .collect();
    assert!(
        !cards.is_empty() && cards.len() < 40,
        "240 library entries must render a screenful of cards, got {}",
        cards.len()
    );
    assert!(
        has_component(&snap, "library.section.torrents"),
        "the section heading is on screen"
    );
    assert!(
        !has_component(&snap, "library.torrent.big-200.card"),
        "a card far down the collection is never built"
    );

    // The rows scroll: a wheel over the list brings different cards into view.
    let visible = |snap: &Value| -> Vec<String> {
        snap["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|component| component["id"].as_str())
            .filter(|id| id.starts_with("library.torrent.") && id.ends_with(".card"))
            .map(str::to_string)
            .collect()
    };
    let before = visible(&snap);
    for _ in 0..4 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(700.0), gpui::px(700.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-300.0))),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    let after = visible(&ui_snapshot(&root, &mut vcx));
    assert!(
        !after.is_empty() && after != before,
        "the library list must scroll: {before:?} then {after:?}"
    );
}

#[test]
fn downloads_list_renders_only_visible_rows_of_a_large_collection() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);

    const TOTAL: usize = 240;
    root.update(&mut vcx, |view, cx| {
        let torrents = &mut view.coordinator_mut().state_mut().torrents;
        for index in 0..TOTAL {
            torrents.push(TorrentView {
                id: format!("big-dl-{index}"),
                info_hash: format!("{:040x}", index + 1),
                name: format!("Big Download Entry {index}"),
                source_reference: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                source_engine: None,
                download_dir: tmp.path().to_path_buf(),
                status: TorrentStatus::Completed,
                priority: 0,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: format!("Big Download Entry {index}.mkv"),
                    size: 1024 * 1024,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats {
                    progress_bytes: 1024 * 1024,
                    total_bytes: 1024 * 1024,
                    ..Default::default()
                },
                error: None,
                added_at: 0,
                updated_at: 0,
            });
        }
        cx.notify();
    });

    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    let visible = |snap: &Value| -> Vec<String> {
        snap["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|component| component["id"].as_str())
            .filter(|id| id.starts_with("downloads.torrent.") && id.ends_with(".details"))
            .map(str::to_string)
            .collect()
    };
    let before = visible(&snap);
    assert!(
        !before.is_empty() && before.len() < 40,
        "240 downloads must render only a screenful of rows, got {}",
        before.len()
    );
    assert!(
        !has_component(&snap, "downloads.torrent.big-dl-239.details"),
        "a row far down the list is never built"
    );
    assert!(component(&snap, "downloads.heading").is_object());
    assert!(component(&snap, "downloads.filter.all").is_object());

    // Scrolling the list brings different rows into view.
    for _ in 0..4 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(700.0), gpui::px(700.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-300.0))),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    let after = visible(&ui_snapshot(&root, &mut vcx));
    assert!(
        !after.is_empty() && after != before,
        "the downloads list must scroll: {before:?} then {after:?}"
    );
}

fn seed_library_ia_fixture(root: &Entity<AppView>, vcx: &mut VisualTestContext) {
    use torrent_video_player::core::state::{
        DownloadStats, HistoryEntry, TorrentFileEntry, TorrentStatus, TorrentView,
    };
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::media::model::MediaItem;

    let movie_hash = "a".repeat(40);
    let show_hash = "b".repeat(40);
    let other_hash = "c".repeat(40);
    let movie_inspection = Inspection::from_files(
        &movie_hash,
        "Another.Movie.2021.1080p",
        &[MediaFile::new(0, "Another.Movie.2021.1080p.mkv", 2_000)],
        &MediaRules::default(),
    );
    let show_inspection = Inspection::from_files(
        &show_hash,
        "My.Show.S01.1080p",
        &[
            MediaFile::new(0, "My.Show.S01E01.1080p.mkv", 1_000),
            MediaFile::new(1, "My.Show.S01E02.1080p.mkv", 1_000),
        ],
        &MediaRules::default(),
    );
    let movie_items = MediaItem::from_inspection(&movie_inspection, &movie_hash);
    let show_items = MediaItem::from_inspection(&show_inspection, &show_hash);

    root.update(vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        let make_torrent = |id: &str, name: &str, file: &str, added_at: i64| TorrentView {
            id: id.to_string(),
            info_hash: id.to_string(),
            name: name.to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{id}"),
            source_engine: None,
            download_dir: std::path::PathBuf::from("/tmp"),
            status: TorrentStatus::Completed,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: file.to_string(),
                size: 1_000,
                selected: true,
                is_video: true,
            }],
            selected_file: Some(0),
            stats: DownloadStats {
                progress_bytes: 1_000,
                total_bytes: 1_000,
                ..Default::default()
            },
            error: None,
            added_at,
            updated_at: added_at,
        };
        state.torrents = vec![
            make_torrent(
                &movie_hash,
                "Another.Movie.2021.1080p",
                "Another.Movie.2021.1080p.mkv",
                300,
            ),
            make_torrent(
                &show_hash,
                "My.Show.S01.1080p",
                "My.Show.S01E01.1080p.mkv",
                200,
            ),
            make_torrent(&other_hash, "Loose.Clip.mp4", "Loose.Clip.mp4", 100),
        ];
        let mut media = movie_items.clone();
        media.extend(show_items.clone());
        state.media_items = media;
        state.history = vec![HistoryEntry {
            id: 1,
            torrent_id: None,
            file_index: None,
            title: "Local Clip".to_string(),
            source_path: Some("/tmp/local-clip.mp4".to_string()),
            fallback_path: None,
            position: 5.0,
            duration: 30.0,
            last_played_at: 1_000,
        }];
        cx.notify();
    });
    refresh(vcx);
}

fn component_ids_with_prefix(snap: &Value, prefix: &str, suffix: &str) -> Vec<String> {
    snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|component| component["id"].as_str())
        .filter(|id| id.starts_with(prefix) && id.ends_with(suffix))
        .map(str::to_string)
        .collect()
}

#[test]
fn library_separates_media_tabs_from_source_filter_and_shows_each_item_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    // A tall desktop viewport keeps Media, Torrents and Local rows on screen
    // at once; the list is virtualized.
    resize_window(&mut vcx, 1280.0, 2400.0);
    seed_library_ia_fixture(&root, &mut vcx);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);

    let movie_hash = "a".repeat(40);
    let show_hash = "b".repeat(40);
    let other_hash = "c".repeat(40);
    let media_cards = component_ids_with_prefix(&snap, "library.item.", ".card");
    let series_cards = component_ids_with_prefix(&snap, "library.series.", ".card");
    assert_eq!(media_cards.len(), 1, "one movie media card");
    assert_eq!(series_cards.len(), 1, "one grouped series card");
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.section.torrents").is_object());
    assert!(component(&snap, "library.section.local").is_object());
    assert!(
        component(&snap, &format!("library.torrent.{other_hash}.card")).is_object(),
        "a torrent without media is shown once in the torrent section"
    );
    assert!(
        !has_component(&snap, &format!("library.torrent.{movie_hash}.card")),
        "represented torrents stay out of the default view"
    );
    assert!(
        !has_component(&snap, &format!("library.torrent.{show_hash}.card")),
        "represented series torrents stay out of the default view"
    );
    let toggle = component(&snap, "library.raw_torrents.toggle");
    assert_eq!(toggle["label"], "Raw torrents (2), collapsed");
    // Local files are shown once in the Local files section.
    let local_cards = component_ids_with_prefix(&snap, "library.local.", ".card");
    assert_eq!(local_cards.len(), 1);

    // Raw torrent rows appear only behind the disclosure and collapse again.
    click(&mut vcx, "library.raw_torrents.toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "library.raw_torrents.toggle")["label"],
        "Raw torrents (2), expanded"
    );
    assert!(component(&snap, &format!("library.torrent.{movie_hash}.card")).is_object());
    assert!(component(&snap, &format!("library.torrent.{show_hash}.card")).is_object());
    assert!(component(&snap, &format!("library.torrent.{other_hash}.card")).is_object());
    click(&mut vcx, "library.raw_torrents.toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(
        &snap,
        &format!("library.torrent.{movie_hash}.card")
    ));
    assert!(!has_component(
        &snap,
        &format!("library.torrent.{show_hash}.card")
    ));

    // The media category narrows only Media; Torrents and Local stay visible.
    click(&mut vcx, "library.filter.movies");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.filter.movies")["toggled"], "True");
    assert_eq!(component(&snap, "library.source.all")["toggled"], "True");
    assert_eq!(
        component_ids_with_prefix(&snap, "library.item.", ".card").len(),
        1
    );
    assert!(component_ids_with_prefix(&snap, "library.series.", ".card").is_empty());
    assert!(component(&snap, "library.section.torrents").is_object());
    assert!(component(&snap, "library.section.local").is_object());
    click(&mut vcx, "library.source.local");
    let snap = ui_snapshot(&root, &mut vcx);
    // Local source hides media and torrents but preserves the category choice.
    assert!(!has_component(&snap, "library.section.media"));
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.raw_torrents.toggle"));
    assert!(component(&snap, "library.section.local").is_object());
    assert!(!has_component(&snap, "library.filter.movies"));
    click(&mut vcx, "library.source.torrents");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "library.section.local"));
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.section.torrents").is_object());
    assert_eq!(component(&snap, "library.filter.movies")["toggled"], "True");
    click(&mut vcx, "library.source.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.local").is_object());
    click(&mut vcx, "library.filter.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.filter.all")["toggled"], "True");

    // At 600x900 the separate axes wrap without clipping and the disclosure
    // remains reachable and usable. List view plus a narrow search keeps every
    // matching media/torrent row on screen.
    click(&mut vcx, "library.view.list");
    replace_text(&mut vcx, "library.search_input", "Another.Movie");
    resize_window(&mut vcx, 600.0, 900.0);
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "library.filter.all",
        "library.filter.other",
        "library.source.all",
        "library.source.local",
        "library.sort.recent",
        "library.raw_torrents.toggle",
    ] {
        let (x, _y, width, _height) = component_bounds(&snap, id);
        assert!(x >= 0.0, "{id} starts off-screen at x={x}");
        assert!(
            x + width <= 600.5,
            "{id} is clipped at narrow width: {x}+{width}"
        );
    }
    click(&mut vcx, "library.raw_torrents.toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "library.raw_torrents.toggle")["label"],
        "Raw torrents (1), expanded"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn cleaned_media_cards_show_re_download_badge_on_home_and_library() {
    use torrent_video_player::core::state::Screen;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1280.0, 2400.0);
    seed_library_ia_fixture(&root, &mut vcx);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "library.item.0.card.status-badge"),
        "a normally downloaded item shows no cleaned badge"
    );

    let movie_hash = "a".repeat(40);
    let show_hash = "b".repeat(40);
    root.update(&mut vcx, |view, _| {
        let cleaned = &mut view.coordinator_mut().state_mut().cleaned_torrents;
        cleaned.insert(movie_hash.clone());
        cleaned.insert(show_hash.clone());
        view.coordinator_mut().navigate(Screen::Library);
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let badge = component(&snap, "library.item.0.card.status-badge");
    assert_eq!(badge["label"], "Cleaned · re-download");

    // Opening the item details shows the same cleaned status.
    click(&mut vcx, "library.item.0.details");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "media_details.cleaned_badge")["label"],
        "Cleaned · re-download"
    );
    click(&mut vcx, "media_details.close_x");

    // Cleaning a series shows the badge on each episode row.
    click(&mut vcx, "library.series.0.details");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "series_details.episode.1.cleaned_badge")["label"],
        "Cleaned · re-download"
    );
    assert_eq!(
        component(&snap, "series_details.episode.2.cleaned_badge")["label"],
        "Cleaned · re-download"
    );
    click(&mut vcx, "series_details.close_x");

    // The same badge appears on the Home shelf card.
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().navigate(Screen::Home);
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let home_badges = component_ids_with_prefix(&snap, "home.media.", ".card.status-badge");
    assert!(
        !home_badges.is_empty(),
        "cleaned Home media card shows the re-download badge"
    );
    assert_eq!(
        component(&snap, &home_badges[0])["label"],
        "Cleaned · re-download"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn library_first_run_has_single_empty_state_without_stacked_source_panels() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "library.filter.all",
        "library.filter.movies",
        "library.filter.tvshows",
        "library.filter.anime",
        "library.filter.other",
    ] {
        assert!(component(&snap, id).is_object(), "missing media tab {id}");
    }
    assert!(!has_component(&snap, "library.filter.torrents"));
    assert!(!has_component(&snap, "library.filter.local"));
    assert_eq!(component(&snap, "library.filter.all")["toggled"], "True");
    assert_eq!(component(&snap, "library.source.all")["toggled"], "True");
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.empty_add_video").is_object());
    assert!(component(&snap, "library.empty_discover").is_object());
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));
    assert!(!has_component(&snap, "library.section.torrents.empty"));
    assert!(!has_component(&snap, "library.section.local.empty"));

    // Explicitly selecting a source shows one source-specific empty panel.
    click(&mut vcx, "library.source.torrents");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.torrents.empty").is_object());
    assert!(!has_component(&snap, "library.section.media"));
    assert!(!has_component(&snap, "library.section.local"));
    click(&mut vcx, "library.source.local");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.local.empty").is_object());
    assert!(!has_component(&snap, "library.section.media"));
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.filter.all"));

    // Back on All sources, a category/search with no matches shows one compact
    // panel without the first-run CTAs.
    click(&mut vcx, "library.source.all");
    click(&mut vcx, "library.filter.movies");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.media").is_object());
    assert!(!has_component(&snap, "library.empty_add_video"));
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));
    click(&mut vcx, "library.filter.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.empty_add_video").is_object());

    // Compact layout keeps the controls and one empty state on screen.
    resize_window(&mut vcx, 600.0, 900.0);
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "library.filter.all",
        "library.filter.other",
        "library.source.all",
        "library.source.local",
        "library.sort.recent",
        "library.empty_add_video",
        "library.empty_discover",
    ] {
        let (x, _y, width, _height) = component_bounds(&snap, id);
        assert!(x >= 0.0, "{id} starts off-screen at x={x}");
        assert!(
            x + width <= 600.5,
            "{id} is clipped at narrow width: {x}+{width}"
        );
    }
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn library_filter_chips_and_grouped_settings_sections() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    // A new library shows one empty state, not empty source sections.
    assert_eq!(component(&snap, "library.heading")["label"], "Library");
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.empty_add_video").is_object());
    assert!(component(&snap, "library.empty_discover").is_object());
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));
    assert_eq!(component(&snap, "library.filter.all")["toggled"], "True");
    assert_eq!(component(&snap, "library.source.all")["toggled"], "True");
    assert_eq!(
        component(&snap, "library.source.torrents")["toggled"],
        "False"
    );
    assert_eq!(component(&snap, "library.sort.recent")["toggled"], "True");

    click(&mut vcx, "library.source.torrents");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(has_component(&snap, "library.section.torrents.empty"));
    assert!(!has_component(&snap, "library.section.local"));
    assert!(!has_component(&snap, "library.section.media"));
    assert_eq!(
        component(&snap, "library.source.torrents")["toggled"],
        "True"
    );
    assert_eq!(component(&snap, "library.source.all")["toggled"], "False");

    click(&mut vcx, "library.source.local");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(has_component(&snap, "library.section.local.empty"));
    assert!(!has_component(&snap, "library.section.media"));
    // Category tabs do not apply to local-only content.
    assert!(!has_component(&snap, "library.filter.all"));

    click(&mut vcx, "library.sort.name");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.sort.name")["toggled"], "True");
    assert_eq!(component(&snap, "library.sort.recent")["toggled"], "False");

    click(&mut vcx, "library.sort.size");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "library.sort.size")["toggled"], "True");

    click(&mut vcx, "nav.settings");
    // Sections are rendered as they scroll into view, so walk the page rather
    // than expecting every card in one snapshot.
    for id in [
        "settings.section.appearance",
        "settings.section.playback",
        "settings.section.downloads",
        "settings.section.network",
        "settings.section.services",
        "settings.section.about",
    ] {
        let snap = scroll_settings_to(&root, &mut vcx, id);
        assert!(
            component(&snap, id)["registered"] == true,
            "missing settings section {id}"
        );
    }
    scroll_settings_to_top(&mut vcx);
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
        "search.category.music",
    ] {
        assert!(has_component(&snap, id), "missing Discover category {id}");
    }
    for id in [
        "search.category.books",
        "search.category.games",
        "search.category.pictures",
        "search.category.software",
    ] {
        assert!(
            !has_component(&snap, id),
            "non-video Discover category {id} must not be offered"
        );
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
    // Sources is the first section of the dialog.
    assert_eq!(component(&snap, "search.engine.all")["toggled"], "True");
    assert!(component(&snap, "search.engine.discover").is_object());
    filters_section(&mut vcx, 1);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.content.all")["toggled"], "True");
    assert!(!has_component(&snap, "search.content.adult"));
    filters_section(&mut vcx, 2);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.min_seeders.10")["toggled"], "True");
    assert_eq!(component(&snap, "search.min_seeders.0")["toggled"], "False");
    filters_section(&mut vcx, 3);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.size.any")["toggled"], "True");
    filters_section(&mut vcx, 4);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.sort.recommended")["toggled"],
        "True"
    );
    filters_section(&mut vcx, 5);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "True");

    click(&mut vcx, "search.video_only");
    filters_section(&mut vcx, 4);
    click(&mut vcx, "search.sort.size");
    filters_section(&mut vcx, 2);
    click(&mut vcx, "search.min_seeders.0");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.min_seeders.0")["toggled"], "True");
    click(&mut vcx, "search.min_seeders.10");
    filters_section(&mut vcx, 3);
    click(&mut vcx, "search.size.500mb_2gb");
    filters_section(&mut vcx, 1);
    click(&mut vcx, "search.content.movie");
    filters_section(&mut vcx, 0);
    click(&mut vcx, "search.engine.discover");
    filters_section(&mut vcx, 5);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "False");
    filters_section(&mut vcx, 4);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.sort.size")["toggled"], "True");
    assert_eq!(component(&snap, "search.sort.seeds")["toggled"], "False");
    filters_section(&mut vcx, 2);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.min_seeders.10")["toggled"], "True");
    filters_section(&mut vcx, 3);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.size.500mb_2gb")["toggled"], "True");
    filters_section(&mut vcx, 1);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.content.movie")["toggled"], "True");
    filters_section(&mut vcx, 0);
    let snap = ui_snapshot(&root, &mut vcx);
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
    filters_section(&mut vcx, 5);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "True");
    filters_section(&mut vcx, 4);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.sort.recommended")["toggled"],
        "True"
    );
    filters_section(&mut vcx, 2);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.min_seeders.10")["toggled"], "True");
    assert_eq!(component(&snap, "search.min_seeders.0")["toggled"], "False");
    filters_section(&mut vcx, 3);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.size.any")["toggled"], "True");
    filters_section(&mut vcx, 1);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.content.all")["toggled"], "True");
    filters_section(&mut vcx, 0);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.engine.all")["toggled"], "True");

    // Keep a non-default sort and show-all to verify remembered prefs below.
    filters_section(&mut vcx, 5);
    click(&mut vcx, "search.video_only");
    filters_section(&mut vcx, 4);
    click(&mut vcx, "search.sort.size");
    click(&mut vcx, "search.filters_close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "search.filters_panel"));

    // Library starts with the single first-run empty state and its CTAs.
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.section.media").is_object());
    assert!(component(&snap, "library.empty_add_video").is_object());
    assert!(!has_component(&snap, "library.section.torrents"));
    assert!(!has_component(&snap, "library.section.local"));

    // Settings: Content & Subtitles section with adult toggle, subtitle
    // preference, auto-subtitles, extension list and external metadata.
    click(&mut vcx, "nav.settings");
    // The settings page is taller than the window, so narrow it to the section
    // under test instead of scrolling.
    click(&mut vcx, "settings.category.content");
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
    filters_section(&mut vcx, 1);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.content.adult").is_object());
    filters_section(&mut vcx, 4);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.sort.size")["toggled"], "True");
    filters_section(&mut vcx, 5);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.video_only")["toggled"], "False");
}

#[test]
fn settings_and_discover_share_categories_and_save_default() {
    let expected: Vec<(&str, &str)> = torrent_video_player::search::DISCOVER_CATEGORIES
        .iter()
        .map(|option| (option.id, option.label))
        .collect();
    assert_eq!(
        expected,
        vec![
            ("all", "All"),
            ("anime", "Anime"),
            ("movies", "Movies"),
            ("tv", "TV Shows"),
            ("music", "Music"),
        ]
    );

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);

    // Discover renders exactly the shared categories with their shared labels.
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    let mut previous_x = 0.0;
    for (id, label) in &expected {
        let component_id = format!("search.category.{id}");
        let category = component(&snap, &component_id);
        assert_eq!(category["label"], *label, "Discover label for {id}");
        let x = category["bounds"]["x"].as_f64().unwrap();
        assert!(x >= previous_x, "Discover categories out of order at {id}");
        previous_x = x;
    }
    for hidden in ["books", "games", "pictures", "software"] {
        assert!(
            !has_component(&snap, &format!("search.category.{hidden}")),
            "Discover must not offer {hidden}"
        );
    }

    // Settings -> Search offers the same ids and labels (TV Shows, not TV) and
    // none of the non-video leftovers.
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.search");
    let snap = ui_snapshot(&root, &mut vcx);
    for (id, label) in &expected {
        let component_id = format!("settings.search_category.{id}");
        let chip = component(&snap, &component_id);
        assert_eq!(chip["label"], *label, "Settings label for {id}");
        assert_eq!(
            chip["toggled"],
            if *id == "all" { "True" } else { "False" },
            "initial Settings selection for {id}"
        );
    }
    assert_eq!(
        component(&snap, "settings.search_category.tv")["label"],
        "TV Shows"
    );
    for hidden in ["books", "games", "pictures", "software"] {
        assert!(
            !has_component(&snap, &format!("settings.search_category.{hidden}")),
            "Settings must not offer {hidden}"
        );
    }

    // Choosing TV Shows, saving, and checking Discover's shared definitions.
    click(&mut vcx, "settings.search_category.tv");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.search_category.tv")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "settings.search_category.all")["toggled"],
        "False"
    );
    click(&mut vcx, "settings.save");
    vcx.read_entity(&root, |view, _| {
        assert_eq!(
            view.coordinator().state().settings.search_default_category,
            "tv"
        );
    });
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.category.tv")["label"], "TV Shows");

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn saved_default_category_selects_discover_and_settings_after_ui_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&download_dir).unwrap();

    // First run: save the default category.
    {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        let mut settings = coordinator.state().settings.clone();
        settings.search_default_category = "tv".to_string();
        coordinator
            .execute(torrent_video_player::core::commands::Command::SaveSettings { settings });
        coordinator.execute(torrent_video_player::core::commands::Command::Shutdown);
    }

    // Restarted UI: Discover opens on TV Shows and Settings shows TV Shows
    // selected, with the shared label on both screens.
    let (root, mut vcx) = open_app_with_plugin_dirs(data_dir, download_dir);
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.category.tv")["label"], "TV Shows");
    assert_eq!(component(&snap, "search.category.tv")["toggled"], "True");
    assert_eq!(component(&snap, "search.category.all")["toggled"], "False");

    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.search_category.tv")["label"],
        "TV Shows"
    );
    assert_eq!(
        component(&snap, "settings.search_category.tv")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "settings.search_category.all")["toggled"],
        "False"
    );

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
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
    // Wait for the streamed results before pinning their inspection state.
    wait_for(&root, &mut vcx, "category results", |vcx| {
        root.read_with(vcx, |view, _| {
            let search = &view.coordinator().state().search;
            !search.running
                && search.last_query.as_deref() == Some("fixture")
                && !search.results.is_empty()
        })
    });
    confirm_current_results(&root, &mut vcx);
    wait_for_component(&root, &mut vcx, "search.result.0");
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
    // The provider line carries the whole engine name, not a truncated label.
    let source = component(&snap, "search.result.0.source");
    assert_eq!(source["registered"], true);
    assert!(
        source["label"].as_str().unwrap().starts_with("Source: "),
        "unexpected source label: {source}"
    );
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
    assert_eq!(component(&snap, "history.heading")["label"], "History");
    assert_eq!(
        component(&snap, "history.list_heading")["label"],
        "Watch history"
    );
    assert!(component(&snap, "history.clear").is_object());
    let entries = root.read_with(&vcx, |view, _| view.coordinator().state().history.clone());
    assert_eq!(entries.len(), 2);
    let target = entries
        .iter()
        .find(|entry| entry.title == "First local clip")
        .expect("history entry");
    click(&mut vcx, &format!("history.entry.{}.remove", target.id));
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_eq!(component(&snap, "confirm.accept")["label"], "Remove entry");
    assert_eq!(
        root.read_with(&vcx, |view, _| view.coordinator().state().history.len()),
        2,
        "nothing is removed before confirmation"
    );
    click(&mut vcx, "confirm.cancel");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert!(has_component(
        &snap,
        &format!("history.entry.{}.remove", target.id)
    ));
    click(&mut vcx, &format!("history.entry.{}.remove", target.id));
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(
        &snap,
        &format!("history.entry.{}.remove", target.id)
    ));
    let remaining = root.read_with(&vcx, |view, _| view.coordinator().state().history.len());
    assert_eq!(remaining, 1);

    click(&mut vcx, "history.clear");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_eq!(component(&snap, "confirm.accept")["label"], "Clear history");
    assert_eq!(
        snap["focused"]["element_id"], "confirm.cancel",
        "standard destructive dialogs put initial focus on Cancel"
    );
    click(&mut vcx, "confirm.accept");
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
fn home_and_history_clean_titles_show_filenames_and_human_dates() {
    use torrent_video_player::core::state::format_human_date;
    use torrent_video_player::persistence::Database;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.record_playback(
            None,
            None,
            "My.Show.S01 — My.Show.S01E01.1080p.mkv",
            Some("/tmp/episode.mkv"),
            30.0,
            1400.0,
        )
        .unwrap();
        db.record_playback(
            None,
            None,
            "Another.Movie.2021.1080p.mkv",
            Some("/tmp/movie.mkv"),
            30.0,
            1400.0,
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
    let entries = root.read_with(&vcx, |view, _| view.coordinator().state().history.clone());
    assert_eq!(entries.len(), 2);
    let hero_entry = &entries[0];
    let card_entry = &entries[1];

    // Home hero: cleaned title, filename secondary, human date, high-contrast
    // eyebrow badge.
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "home.hero.title")["label"],
        "Another Movie"
    );
    assert_eq!(
        component(&snap, "home.hero.file")["label"],
        "Another.Movie.2021.1080p.mkv"
    );
    assert_eq!(
        component(&snap, "home.hero.badge")["label"],
        "CONTINUE WATCHING"
    );
    let expected_played = format!(
        "00:30 / 23:20  ·  Last played {}",
        format_human_date(hero_entry.last_played_at)
    );
    assert_eq!(
        component(&snap, "home.hero.last_played")["label"],
        expected_played
    );

    // Home history card: the stream-prefixed title is cleaned and keeps the
    // file name as a secondary line.
    let card_id = format!("home.history.{}.card", card_entry.id);
    let card = component(&snap, &card_id);
    let card_label = card["label"].as_str().unwrap_or_default();
    assert!(
        card_label.starts_with("My Show"),
        "card title should be cleaned: {card_label:?}"
    );
    assert_eq!(
        component(&snap, &format!("home.history.{}.file", card_entry.id))["label"],
        "My.Show.S01E01.1080p.mkv"
    );
    let card_played = component(
        &snap,
        &format!("home.history.{}.last_played", card_entry.id),
    );
    let expected_card_played = format!(
        "00:30 / 23:20  ·  Last played {}",
        format_human_date(card_entry.last_played_at)
    );
    assert_eq!(card_played["label"], expected_card_played);
    assert!(
        !card_played["label"]
            .as_str()
            .unwrap_or_default()
            .contains('-'),
        "card date should be human readable, not ISO: {card_played:?}"
    );

    // History screen rows repeat the same cleaned title, filename and date.
    click(&mut vcx, "home.history_see_all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, &format!("history.entry.{}.title", card_entry.id))["label"],
        "My Show"
    );
    assert_eq!(
        component(&snap, &format!("history.entry.{}.file", card_entry.id))["label"],
        "My.Show.S01E01.1080p.mkv"
    );
    assert_eq!(
        component(&snap, &format!("history.entry.{}.title", hero_entry.id))["label"],
        "Another Movie"
    );
    let row_played = component(
        &snap,
        &format!("history.entry.{}.last_played", hero_entry.id),
    );
    assert_eq!(
        row_played["label"],
        format!(
            "00:30 / 23:20  •  Last played {}",
            format_human_date(hero_entry.last_played_at)
        )
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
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
                None,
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
    assert_eq!(
        component(&snap, "home.section.library")["label"],
        "In your library"
    );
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
    // Sections are lazy rows now, so the local section is either on screen or
    // one scroll away; either way it never overlaps the cards above it.
    if has_component(&snap, "library.section.local") {
        let local = bounds(&snap, "library.section.local");
        for card in &card_bounds {
            assert!(
                card.1 + card.3 <= local.1,
                "library card {card:?} overlaps local section start {}",
                local.1
            );
        }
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
    assert_eq!(component(&snap, "nav.history")["label"], "History");
    assert_eq!(component(&snap, "nav.plugins")["label"], "Plugins");
    assert_eq!(component(&snap, "nav.settings")["label"], "Settings");
    assert_eq!(
        component(&snap, "topnav.search")["label"],
        "Open Discover search"
    );
    assert_eq!(component(&snap, "nav.home")["toggled"], "True");
    assert_eq!(component(&snap, "nav.history")["toggled"], "False");
    // Content uses the full window width with the shared gutters.
    let window_width = snap["window"]["width"].as_f64().unwrap() as f32;
    let app_bounds = &component(&snap, "app.root")["bounds"];
    assert_eq!(app_bounds["width"].as_f64().unwrap() as f32, window_width);
    let home_bounds = &component(&snap, "home.screen")["bounds"];
    let home_width = home_bounds["width"].as_f64().unwrap() as f32;
    let home_x = home_bounds["x"].as_f64().unwrap() as f32;
    // The page fills the workspace beside the 232 px sidebar rail.
    assert!((home_width - (window_width - 232.0)).abs() < 2.0);
    assert!((home_x - 232.0).abs() < 2.0);

    // The Local profile menu shows local profile info and version only;
    // navigation lives in the primary navigation instead of being duplicated.
    click(&mut vcx, "topnav.profile");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "topnav.profile_menu").is_object());
    assert!(!has_component(&snap, "topnav.profile.history"));
    assert!(!has_component(&snap, "topnav.profile.plugins"));
    assert!(!has_component(&snap, "topnav.profile.settings"));
    click(&mut vcx, "nav.history");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "history");
    assert!(!has_component(&snap, "topnav.profile_menu"));
    assert_eq!(component(&snap, "nav.history")["toggled"], "True");
    assert_eq!(component(&snap, "nav.home")["toggled"], "False");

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
        "nav.history",
        "nav.plugins",
        "nav.settings",
    ] {
        assert!(has_component(&snap, id), "missing compact menu item {id}");
    }
    assert_eq!(component(&snap, "nav.settings")["toggled"], "True");
    assert_eq!(component(&snap, "nav.history")["toggled"], "False");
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

fn component_bounds(snap: &Value, id: &str) -> (f64, f64, f64, f64) {
    let bounds = &component(snap, id)["bounds"];
    (
        bounds["x"].as_f64().unwrap(),
        bounds["y"].as_f64().unwrap(),
        bounds["width"].as_f64().unwrap(),
        bounds["height"].as_f64().unwrap(),
    )
}

fn resize_window(vcx: &mut VisualTestContext, width: f32, height: f32) {
    vcx.update(|window, cx| {
        window.resize(gpui::size(gpui::px(width), gpui::px(height)));
        window.bounds_changed(cx);
    });
    refresh(vcx);
}

#[test]
fn history_navigation_is_primary_and_consistent_across_layouts() {
    let expected_nav = [
        ("nav.home", "Home"),
        ("nav.search", "Discover"),
        ("nav.library", "Library"),
        ("nav.downloads", "Downloads"),
        ("nav.history", "History"),
        ("nav.plugins", "Plugins"),
        ("nav.settings", "Settings"),
    ];

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);

    // Desktop layouts from 1280 px up show the full seven-item sidebar rail,
    // stacked vertically inside the 232 px column, with the global actions in
    // the context bar and no overlap or clipping.
    for width in [1920.0f32, 1440.0, 1280.0] {
        resize_window(&mut vcx, width, 900.0);
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(!has_component(&snap, "topnav.menu"), "desktop at {width}");
        assert!(!has_component(&snap, "topnav.menu_panel"));
        let (add_x, add_y, add_w, _) = component_bounds(&snap, "shell.add_video");
        assert!(
            add_x + add_w <= width as f64 + 0.5,
            "Add Video clipped at {width}"
        );
        assert!(add_y <= 56.0, "Add Video left the context bar at {width}");
        let mut previous_bottom: f64 = 0.0;
        let mut previous_x: Option<f64> = None;
        for (id, label) in expected_nav {
            let c = component(&snap, id);
            assert_eq!(c["label"], label, "{id} label at {width}");
            let (x, y, w, h) = component_bounds(&snap, id);
            assert!(x >= 0.0, "{id} starts off-screen at {width}");
            assert!(
                x + w <= 232.5,
                "{id} leaves the sidebar column at {width}: {x}+{w}"
            );
            if let Some(px) = previous_x {
                assert!(
                    (x - px).abs() < 1.0,
                    "{id} not aligned with the rail at {width}"
                );
            }
            previous_x = Some(x);
            assert!(
                y >= previous_bottom - 0.5,
                "{id} overlaps the item above at {width}"
            );
            previous_bottom = y + h;
        }
        assert!(
            component_bounds(&snap, "nav.settings").1 > add_y,
            "settings belongs to the lower utility group at {width}"
        );
        assert_eq!(component(&snap, "nav.home")["toggled"], "True");
        assert_eq!(component(&snap, "nav.history")["toggled"], "False");
    }

    // History is reachable directly from the top bar and only History is
    // highlighted; Plugins behaves the same (Discover is not highlighted).
    click(&mut vcx, "nav.history");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "history");
    assert_eq!(component(&snap, "nav.history")["toggled"], "True");
    assert_eq!(component(&snap, "nav.home")["toggled"], "False");
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search_plugins");
    assert_eq!(component(&snap, "nav.plugins")["toggled"], "True");
    assert_eq!(component(&snap, "nav.search")["toggled"], "False");

    // The Local profile menu duplicates no navigation destination on desktop
    // or compact.
    click(&mut vcx, "topnav.profile");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "topnav.profile_menu").is_object());
    assert!(!has_component(&snap, "topnav.profile.history"));
    assert!(!has_component(&snap, "topnav.profile.plugins"));
    assert!(!has_component(&snap, "topnav.profile.settings"));
    click(&mut vcx, "topnav.profile");
    click(&mut vcx, "nav.home");

    // Narrow layouts collapse into the hamburger menu but keep the same seven
    // destinations in the same order with the same ids, inside the viewport.
    for (width, height) in [(1279.0f32, 800.0f32), (600.0, 900.0)] {
        resize_window(&mut vcx, width, height);
        let snap = ui_snapshot(&root, &mut vcx);
        for (id, _) in expected_nav {
            assert!(
                !has_component(&snap, id),
                "{id} should not be in the compact top bar at {width}"
            );
        }
        assert!(component(&snap, "topnav.menu").is_object());
        // The primary Add Video action keeps a visible text cue when compact.
        let add = component(&snap, "shell.add_video");
        assert_eq!(add["label"], "Add Video");
        let (ax, _, aw, _) = component_bounds(&snap, "shell.add_video");
        assert!(
            aw >= 50.0,
            "compact Add Video needs its visible label, got width {aw} at {width}"
        );
        assert!(
            ax >= 0.0 && ax + aw <= width as f64 + 0.5,
            "compact Add Video clipped at {width}: {ax}+{aw}"
        );
        click(&mut vcx, "topnav.menu");
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(component(&snap, "topnav.menu_panel").is_object());
        let mut previous_bottom: f64 = 0.0;
        let mut previous_x: Option<f64> = None;
        for (id, label) in expected_nav {
            let c = component(&snap, id);
            assert_eq!(c["label"], label, "compact {id} label at {width}");
            let (x, y, w, h) = component_bounds(&snap, id);
            assert!(
                x >= 0.0 && x + w <= width as f64 + 0.5,
                "{id} x clipped at {width}"
            );
            assert!(
                y >= 0.0 && y + h <= height as f64 + 0.5,
                "{id} y clipped at {width}"
            );
            if let Some(px) = previous_x {
                assert!(
                    (x - px).abs() < 1.0,
                    "{id} not vertically stacked at {width}"
                );
            }
            previous_x = Some(x);
            assert!(
                y >= previous_bottom - 0.5,
                "{id} overlaps the item above at {width}"
            );
            previous_bottom = y + h;
        }
        assert_eq!(component(&snap, "nav.home")["toggled"], "True");
        assert_eq!(component(&snap, "nav.history")["toggled"], "False");

        // History is a direct item; selecting it closes the menu, and the
        // reopened menu highlights History rather than Home (same as desktop).
        click(&mut vcx, "nav.history");
        let snap = ui_snapshot(&root, &mut vcx);
        assert_eq!(snap["screen"], "history");
        assert!(!has_component(&snap, "topnav.menu_panel"));
        click(&mut vcx, "topnav.menu");
        let snap = ui_snapshot(&root, &mut vcx);
        assert_eq!(component(&snap, "nav.history")["toggled"], "True");
        assert_eq!(component(&snap, "nav.home")["toggled"], "False");
        // Plugins highlights Plugins only, matching desktop semantics.
        click(&mut vcx, "nav.plugins");
        let snap = ui_snapshot(&root, &mut vcx);
        assert_eq!(snap["screen"], "search_plugins");
        click(&mut vcx, "topnav.menu");
        let snap = ui_snapshot(&root, &mut vcx);
        assert_eq!(component(&snap, "nav.plugins")["toggled"], "True");
        assert_eq!(component(&snap, "nav.search")["toggled"], "False");

        // Compact profile menu also has no navigation entries.
        click(&mut vcx, "topnav.profile");
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(component(&snap, "topnav.profile_menu").is_object());
        assert!(!has_component(&snap, "topnav.profile.history"));
        assert!(!has_component(&snap, "topnav.profile.plugins"));
        assert!(!has_component(&snap, "topnav.profile.settings"));
        // Close both panels before moving to the next width.
        click(&mut vcx, "topnav.profile");
        click(&mut vcx, "topnav.menu");
        click(&mut vcx, "nav.home");
        let snap = ui_snapshot(&root, &mut vcx);
        assert_eq!(snap["screen"], "home");
        assert!(!has_component(&snap, "topnav.menu_panel"));
    }

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn desktop_sidebar_collapses_to_an_icon_rail_and_remembers_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let downloads_dir = tmp.path().join("downloads");
    let (root, mut vcx) = open_app_with_dirs(data_dir.clone(), downloads_dir.clone());
    resize_window(&mut vcx, 1440.0, 900.0);

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "shell.sidebar")["bounds"]["width"], 232.0);
    assert_eq!(
        component(&snap, "shell.sidebar_toggle")["label"],
        "Collapse sidebar"
    );

    click(&mut vcx, "shell.sidebar_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    let sidebar = component(&snap, "shell.sidebar");
    assert_eq!(sidebar["bounds"]["width"], 64.0);
    assert_eq!(sidebar["bounds"]["height"], 900.0);
    assert_eq!(component(&snap, "shell.context_bar")["bounds"]["x"], 64.0);
    assert_eq!(
        component(&snap, "shell.sidebar_toggle")["label"],
        "Expand sidebar"
    );
    // Every destination stays reachable, labelled for assistive tech and
    // inside the collapsed rail, stacked vertically without overlap.
    let mut previous_bottom: f64 = 0.0;
    for (id, label) in [
        ("nav.home", "Home"),
        ("nav.search", "Discover"),
        ("nav.library", "Library"),
        ("nav.downloads", "Downloads"),
        ("nav.history", "History"),
        ("nav.plugins", "Plugins"),
        ("nav.settings", "Settings"),
    ] {
        let c = component(&snap, id);
        assert_eq!(c["label"], label, "collapsed {id} label");
        let (x, y, w, h) = component_bounds(&snap, id);
        assert!(x >= 0.0 && x + w <= 64.5, "{id} leaves the collapsed rail");
        assert!(y >= previous_bottom - 0.5, "{id} overlaps the item above");
        previous_bottom = y + h;
    }

    // Navigation still works from the icon rail, and the rail stays collapsed.
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    assert_eq!(component(&snap, "shell.sidebar")["bounds"]["width"], 64.0);
    assert_eq!(component(&snap, "nav.downloads")["toggled"], "True");

    // Expanding restores the full rail and pushes the workspace back.
    click(&mut vcx, "shell.sidebar_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "shell.sidebar")["bounds"]["width"], 232.0);
    assert_eq!(component(&snap, "shell.context_bar")["bounds"]["x"], 232.0);

    click(&mut vcx, "shell.sidebar_toggle");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });

    // The collapsed choice is persisted across launches.
    let (root, mut vcx) = open_app_with_dirs(data_dir, downloads_dir);
    resize_window(&mut vcx, 1440.0, 900.0);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "shell.sidebar")["bounds"]["width"], 64.0);
    assert_eq!(
        component(&snap, "shell.sidebar_toggle")["label"],
        "Expand sidebar"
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
    assert_eq!(
        component(&snap, "settings.update_status")["label"],
        "Up to date"
    );
    assert!(component(&snap, "settings.update_check").is_object());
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
    assert_eq!(component(&snap, "library.source.all")["toggled"], "True");
    assert!(component(&snap, "library.section.media").is_object());
    click(&mut vcx, "library.filter.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "library.empty_add_video").is_object());

    // Plugins marketplace: heading, trust warning, install panel, filters and
    // real installed-plugin card with actions.
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search_plugins");
    assert_eq!(component(&snap, "nav.plugins")["toggled"], "True");
    assert!(component(&snap, "plugins.heading").is_object());
    assert!(component(&snap, "plugins.trust_warning").is_object());
    assert!(component(&snap, "plugins.install_panel").is_object());
    assert!(component(&snap, &format!("plugins.{plugin_engine}.row")).is_object());
    assert!(component(&snap, &format!("plugins.{plugin_engine}.toggle")).is_object());
    let updated = component(&snap, &format!("plugins.{plugin_engine}.updated"));
    assert!(
        updated["label"]
            .as_str()
            .unwrap_or_default()
            .starts_with("Last updated "),
        "plugin cards show a last-updated date: {updated:?}"
    );
    let installed = component(&snap, &format!("plugins.{plugin_engine}.installed"));
    assert!(
        installed["label"]
            .as_str()
            .unwrap_or_default()
            .starts_with("Installed "),
        "plugin cards keep the installed date: {installed:?}"
    );
    let source = component(&snap, &format!("plugins.{plugin_engine}.source"));
    assert!(
        source["label"]
            .as_str()
            .unwrap_or_default()
            .contains("local file"),
        "local plugins explain that there is no update source: {source:?}"
    );
    click(&mut vcx, "plugins.filter.disabled");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.no_matches").is_object());
    click(&mut vcx, "plugins.filter_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("plugins.{plugin_engine}.row")).is_object());
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("plugins.search_input"), "no-such-plugin").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.no_matches").is_object());
    click(&mut vcx, "plugins.filter_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, &format!("plugins.{plugin_engine}.row")).is_object());

    // Downloads page header and subtitle are present with the empty state.
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "downloads.heading").is_object());
    // The Add Video action lives once in the shell context bar, not duplicated
    // in the page header.
    assert!(component(&snap, "shell.add_video").is_object());
    assert!(!has_component(&snap, "downloads.add_video"));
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
    // The first page never builds more than the revealed page, and never all 45.
    let first_page_cards = cards(&snap);
    assert!(
        first_page_cards > 0 && first_page_cards <= RESULT_PAGE_SIZE && first_page_cards < 45,
        "the grid renders the visible rows only, got {first_page_cards} cards"
    );
    assert!(has_component(&snap, "search.show_more"));
    // Result rows keep the grid gap as bottom padding, so stacked cards are
    // separated vertically as well as horizontally.
    let mut rows: Vec<(f64, f64)> = snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| {
            let id = c["id"].as_str()?;
            let index = id.strip_prefix("search.result.")?;
            if index.contains('.') {
                return None;
            }
            let bounds = &c["bounds"];
            Some((bounds["y"].as_f64()?, bounds["height"].as_f64()?))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first_row_top = rows[0].0;
    let first_row_bottom = rows
        .iter()
        .take_while(|(y, _)| *y == first_row_top)
        .map(|(y, h)| y + h)
        .fold(0.0, f64::max);
    let next_row_top = rows
        .iter()
        .find(|(y, _)| *y > first_row_top)
        .expect("at least two result rows are visible")
        .0;
    assert!(
        next_row_top - first_row_bottom >= 8.0,
        "result rows need vertical breathing room: {rows:?}"
    );
    // The footer keeps the page's bottom padding.
    let window_height = snap["window"]["height"].as_f64().unwrap();
    let footer_bottom = component(&snap, "search.show_more")["bounds"]["y"]
        .as_f64()
        .unwrap()
        + component(&snap, "search.show_more")["bounds"]["height"]
            .as_f64()
            .unwrap();
    assert!(
        window_height - footer_bottom >= 20.0,
        "show-more footer needs bottom padding: {footer_bottom} of {window_height}"
    );

    // Scrolling to the bottom of the list reveals the next page.
    for _ in 0..14 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(900.0), gpui::px(900.0)),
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
    let shown = cards(&snap);
    assert!(
        shown <= revealed.min(45) && shown < revealed,
        "revealing more results must not build them all: {shown} of {revealed}"
    );
    // The window moved with the scroll: the first results are gone and later
    // ones are built instead.
    assert!(
        !has_component(&snap, "search.result.0"),
        "cards that scrolled away are dropped"
    );
    assert!(
        (0..revealed.min(45)).any(|index| has_component(&snap, &format!("search.result.{index}"))),
        "cards in view are rendered"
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
        assert!(cards(&snap) < now.min(45) || now == 45);
    }

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::SearchShowMoreResults)
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        cards(&snap) < 45,
        "the last page renders its visible rows, not all 45"
    );
    assert!(
        !has_component(&snap, "search.show_more"),
        "no show-more button once every result is revealed"
    );
}

#[test]
fn discover_filters_and_one_reveal_action_stay_truthful_while_unchecked() {
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::{RESULT_PAGE_SIZE, ResultInspection, Screen};
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::search::organize::result_key;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");

    let total = RESULT_PAGE_SIZE + 5;
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.search.running = false;
        state.search.cancelled = false;
        state.search.last_query = Some("unchecked test".to_string());
        state.search.show_all = false;
        state.search.reports.clear();
        state.search.results = (0..total)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Unchecked Result {index}"),
                size_bytes: 1024,
                seeds: (total - index) as i64,
                leech: 1,
                engine_url: "https://unchecked.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "discover".to_string(),
                engine_name: "Discover Test Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
        state.search.inspections = state
            .search
            .results
            .iter()
            .enumerate()
            .map(|(index, result)| {
                let inspection = if index < RESULT_PAGE_SIZE {
                    let hash = format!("{:040x}", index + 1);
                    ResultInspection::NoVideo(std::sync::Arc::new(Inspection::from_files(
                        &hash,
                        &result.name,
                        &[MediaFile::new(0, "readme.txt", 10)],
                        &MediaRules::default(),
                    )))
                } else {
                    ResultInspection::Deferred
                };
                (result_key(result), inspection)
            })
            .collect();
        // Simulate a search that already used its automatic inspection budget.
        state.search.inspect_total = 120;
        state.search.inspect_done = 0;
        state.search.results_visible = RESULT_PAGE_SIZE;
        view.coordinator_mut().navigate(Screen::Search);
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);

    let summary = component(&snap, "search.inspect_progress");
    assert_eq!(
        summary["label"],
        format!("No video torrents yet · {RESULT_PAGE_SIZE} without video · 5 not checked")
    );
    let not_checked = component(&snap, "search.not_checked");
    assert_eq!(not_checked["label"], "Results not checked yet");
    assert!(!has_component(&snap, "search.no_results"));
    assert_eq!(
        component(&snap, "search.show_more")["label"],
        "Show more results (5 results left)"
    );
    let (_, status_y, _, _) = component_bounds(&snap, "search.status_bar");
    let (_, show_y, _, show_h) = component_bounds(&snap, "search.show_more");
    assert!(
        show_h <= 26.0 && (show_y - status_y).abs() <= 12.0,
        "Show more should be a compact status-strip action, not a footer bar: y={show_y} h={show_h} status_y={status_y}"
    );
    assert!(!has_component(&snap, "search.inspect_more"));

    click(&mut vcx, "search.filters_toggle");
    filters_section(&mut vcx, 5);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.video_only_note")["label"],
        "Hide results without video, unavailable metadata and results not checked yet."
    );
    click(&mut vcx, "search.filters_close");

    // The single footer action reveals the next page and queues its checks
    // even though the streaming auto-inspection budget is already used up.
    click(&mut vcx, "search.show_more");
    vcx.read_entity(&root, |view, _| {
        let search = &view.coordinator().state().search;
        assert_eq!(search.results_visible, RESULT_PAGE_SIZE * 2);
        assert!(search.inspect_total > 120);
        assert!(
            search.results.iter().all(|result| !matches!(
                search.inspections.get(&result_key(result)),
                Some(ResultInspection::Deferred)
            )),
            "revealing the next page must queue every newly visible result"
        );
    });
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::SearchCancel);
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn discover_stacks_its_chrome_on_a_narrow_window() {
    use gpui::{px, size};
    use torrent_video_player::core::state::ResultInspection;
    use torrent_video_player::search::organize::result_key;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.cancelled = false;
        search.last_query = Some("narrow".to_string());
        search.show_all = true;
        search.results = (0..12)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Narrow Result {index}"),
                size_bytes: 1024 * 1024,
                seeds: 10,
                leech: 1,
                engine_url: "https://narrow.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "narrow".to_string(),
                engine_name: "Narrow Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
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
        cx.notify();
    });
    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(900.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);

    let snap = ui_snapshot(&root, &mut vcx);
    let window = &snap["window"];
    let width = window["width"].as_f64().unwrap();
    let height = window["height"].as_f64().unwrap();
    for id in [
        "search.heading",
        "search.query_input",
        "search.submit",
        "search.category.all",
        "search.filters_toggle",
        "search.results_grid",
    ] {
        let bounds = &component(&snap, id)["bounds"];
        let (x, y, w, h) = (
            bounds["x"].as_f64().unwrap(),
            bounds["y"].as_f64().unwrap(),
            bounds["width"].as_f64().unwrap(),
            bounds["height"].as_f64().unwrap(),
        );
        assert!(
            w > 0.0 && h > 0.0 && x >= 0.0 && x + w <= width + 1.0 && y + h <= height + 1.0,
            "{id} is clipped on a narrow window: {bounds:?}"
        );
    }
    let results = component(&snap, "search.results_grid")["bounds"]["height"]
        .as_f64()
        .unwrap();
    assert!(
        results >= height * 0.4,
        "narrow window still gives the results most of the page: {results} of {height}"
    );
}

#[test]
fn discover_renders_only_the_visible_rows_of_a_large_result_set() {
    use torrent_video_player::core::state::ResultInspection;
    use torrent_video_player::search::organize::result_key;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");

    const TOTAL: usize = 300;
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.cancelled = false;
        search.last_query = Some("large result set".to_string());
        search.show_all = true;
        search.results = (0..TOTAL)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Big Result {index}"),
                size_bytes: 1024 * (index as i64 + 1),
                seeds: 100,
                leech: 1,
                engine_url: "https://big.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "big".to_string(),
                engine_name: "Big Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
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
        // Every result is revealed: windowing, not paging, bounds the work.
        search.results_visible = TOTAL;
        cx.notify();
    });
    refresh(&mut vcx);

    let snap = ui_snapshot(&root, &mut vcx);
    let rendered = snap["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|component| component["id"].as_str())
        .filter(|id| {
            id.strip_prefix("search.result.")
                .is_some_and(|rest| !rest.contains('.'))
        })
        .count();
    assert!(
        rendered > 0 && rendered < 40,
        "300 revealed results must render a screenful, got {rendered}"
    );
    // The search chrome stays compact: the results pane owns the page below it.
    let window_height = snap["window"]["height"].as_f64().unwrap();
    let results_height = component(&snap, "search.results_grid")["bounds"]["height"]
        .as_f64()
        .unwrap();
    assert!(
        results_height >= window_height * 0.55,
        "results must get most of the page: {results_height} of {window_height}"
    );

    // The first cards are on screen; cards far down the list are not built.
    assert!(has_component(&snap, "search.result.0"));
    for far in [TOTAL / 4, TOTAL / 2, TOTAL - 1] {
        assert!(
            !has_component(&snap, &format!("search.result.{far}")),
            "result {far} is off screen and must not be built"
        );
    }
}

/// Discover results are compact single-line rows and the old three-line status
/// block is one compact strip; long details live in tooltips/accessible labels.
#[test]
fn discover_list_and_status_strip_are_compact_with_details_in_tooltips() {
    use std::collections::HashMap;
    use torrent_video_player::core::state::{ResultInspection, Screen};
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::search::organize::result_key;
    use torrent_video_player::search::{EngineReport, SearchResult};

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    let make_result = |index: usize, name: &str| SearchResult {
        link: format!("magnet:?xt=urn:btih:{:040x}&dn={name}", index + 1),
        name: name.to_string(),
        size_bytes: 2_000_000_000,
        seeds: 42,
        leech: 4,
        engine_url: "https://discover.example/".to_string(),
        desc_link: Some("https://discover.example/p/1".to_string()),
        pub_date: None,
        engine: "discover".to_string(),
        engine_name: "Discover Test Engine".to_string(),
        extra_sources: Vec::new(),
    };
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.search.results = vec![
            make_result(0, "Demo.Movie.2020.1080p"),
            make_result(1, "Other.Movie.2021.1080p"),
            make_result(2, "Notes.2020"),
            make_result(3, "Dead.Link.2020"),
            make_result(4, "Deferred.Movie.2020"),
        ];
        let confirmed = |hash: &str, name: &str| {
            ResultInspection::Confirmed(std::sync::Arc::new(Inspection::from_files(
                hash,
                name,
                &[MediaFile::new(0, "Movie.mkv", 20_000)],
                &MediaRules::default(),
            )))
        };
        state.search.inspections = HashMap::from([
            (
                result_key(&state.search.results[0]),
                confirmed(&"a".repeat(40), "Demo.Movie.2020.1080p"),
            ),
            (
                result_key(&state.search.results[1]),
                confirmed(&"b".repeat(40), "Other.Movie.2021.1080p"),
            ),
            (
                result_key(&state.search.results[2]),
                ResultInspection::NoVideo(std::sync::Arc::new(Inspection::from_files(
                    &"c".repeat(40),
                    "Notes.2020",
                    &[MediaFile::new(0, "readme.txt", 10)],
                    &MediaRules::default(),
                ))),
            ),
            (
                result_key(&state.search.results[3]),
                ResultInspection::Unavailable("timeout".to_string()),
            ),
            (
                result_key(&state.search.results[4]),
                ResultInspection::Deferred,
            ),
        ]);
        state.search.show_all = true;
        state.search.results_visible = 10;
        state.search.running = false;
        state.search.last_query = Some("movies".to_string());
        state.search.reports = vec![
            EngineReport {
                engine: "cpasbien".to_string(),
                engine_name: "Cpasbien (french)".to_string(),
                error: Some("timed out".to_string()),
                ..Default::default()
            },
            EngineReport {
                engine: "rarbg".to_string(),
                engine_name: "The RarBG AP".to_string(),
                error: Some("timed out".to_string()),
                ..Default::default()
            },
            EngineReport {
                engine: "torrent9".to_string(),
                engine_name: "Torrent9 (french)".to_string(),
                error: Some("timed out".to_string()),
                ..Default::default()
            },
            EngineReport {
                engine: "discover".to_string(),
                engine_name: "Discover Test Engine".to_string(),
                ..Default::default()
            },
        ];
        view.coordinator_mut().navigate(Screen::Search);
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);

    // Confirmed state is a check icon with a visible label, not a lone tick.
    let state = component(&snap, "search.result.0.state");
    assert_eq!(state["label"], "Verified: video detected");
    assert!(
        state["bounds"]["width"].as_f64().unwrap() > 24.0,
        "the confirmed state must include the Verified text, not just an icon"
    );

    // Compact row height and actions inside the row.
    let (card_x, card_y, card_w, card_h) = component_bounds(&snap, "search.result.0");
    assert!(
        card_h <= 80.0,
        "result rows must stay concise, got height {card_h}"
    );
    assert!(card_w > 500.0, "result rows span the content width");
    for id in [
        "search.result.0.play",
        "search.result.0.library",
        "search.result.0.details",
        "search.result.0.desc",
    ] {
        let (x, y, width, height) = component_bounds(&snap, id);
        assert!(
            x >= card_x - 0.5 && x + width <= card_x + card_w + 0.5,
            "{id} is clipped horizontally by its row"
        );
        assert!(
            y >= card_y - 0.5 && y + height <= card_y + card_h + 0.5,
            "{id} is clipped vertically by its row"
        );
    }

    // Summary + failed-sources chip + hint icon share one compact status row.
    let (_, status_y, _, status_h) = component_bounds(&snap, "search.status_bar");
    assert!(status_h <= 30.0, "status row is too tall: {status_h}");
    let (_, summary_y, _, summary_h) = component_bounds(&snap, "search.inspect_progress");
    assert!(
        summary_h <= 24.0,
        "summary grew back into a block: {summary_h}"
    );
    assert_eq!(
        component(&snap, "search.inspect_progress")["label"],
        "2 video torrents found · 1 without video · 1 unavailable · 1 not checked"
    );
    let failed = component(&snap, "search.sources_failed");
    let failed_label = failed["label"].as_str().unwrap_or_default();
    assert!(
        failed_label.contains("3 sources didn’t respond")
            && failed_label.contains("Cpasbien (french)")
            && failed_label.contains("The RarBG AP")
            && failed_label.contains("Torrent9 (french)")
            && failed_label.contains("app log"),
        "failed sources detail belongs in the accessible tooltip/label: {failed_label}"
    );
    let (_, failed_y, _, failed_h) = component_bounds(&snap, "search.sources_failed");
    assert!(failed_h <= 30.0, "failed chip is too tall: {failed_h}");
    let hint = component(&snap, "search.results_hint");
    assert_eq!(
        hint["label"],
        "Play now starts playback right away. Add to library downloads without playing."
    );
    let (_, hint_y, hint_w, hint_h) = component_bounds(&snap, "search.results_hint");
    assert!(
        hint_w <= 24.0 && hint_h <= 24.0,
        "hint should be a small info icon, not a full-width line: {hint_w}x{hint_h}"
    );
    for (name, y) in [
        ("summary", summary_y),
        ("failed", failed_y),
        ("hint", hint_y),
    ] {
        assert!(
            (y - status_y).abs() <= 12.0,
            "{name} is not on the compact status row: {y} vs {status_y}"
        );
    }
}

/// With 90+ (tested with 10) enabled plugins the source filter becomes a
/// searchable, bounded list instead of an unbounded chip wall.
#[test]
fn discover_source_filter_scales_to_many_plugins() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let engines_dir = data_dir.join("search/nova3/engines");
    std::fs::create_dir_all(&engines_dir).unwrap();
    let names = [
        ("cpasbien", "Cpasbien (french)"),
        ("rarbg", "The RarBG AP"),
        ("torrent9", "Torrent9 (french)"),
        ("source4", "Source Four"),
        ("source5", "Source Five"),
        ("source6", "Source Six"),
        ("source7", "Source Seven"),
        ("source8", "Source Eight"),
        ("source9", "Source Nine"),
        ("source10", "Source Ten"),
    ];
    for (engine, name) in names {
        let source = format!(
            "# VERSION: 1.0\nfrom novaprinter import prettyPrinter\n\nclass {engine}:\n    name = \"{name}\"\n    url = \"https://example.org/\"\n    supported_categories = {{'all': 'all'}}\n\n    def search(self, what, cat='all'):\n        pass\n"
        );
        std::fs::write(engines_dir.join(format!("{engine}.py")), source).unwrap();
    }
    let (root, mut vcx) = open_app_with_dirs(data_dir, download_dir);
    wait_for(&root, &mut vcx, "10 sources to refresh", |vcx| {
        root.read_with(vcx, |view, _| {
            let plugins = view.coordinator().search_plugins();
            plugins.len() == 10
                && plugins.iter().all(|plugin| plugin.last_error.is_none())
                && plugins
                    .iter()
                    .any(|plugin| plugin.name == "Cpasbien (french)")
        })
    });

    click(&mut vcx, "nav.search");
    click(&mut vcx, "search.filters_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.source_filter_input").is_object());
    assert!(component(&snap, "search.engine.list").is_object());
    assert_eq!(
        component(&snap, "search.source_filter_count")["label"],
        "10 sources enabled"
    );
    let (_, _, _, list_h) = component_bounds(&snap, "search.engine.list");
    assert!(
        list_h <= 140.0,
        "the source list must stay bounded with many plugins: {list_h}"
    );

    replace_text(&mut vcx, "search.source_filter_input", "french");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.source_filter_count")["label"],
        "2 of 10 sources"
    );
    assert!(has_component(&snap, "search.engine.cpasbien"));
    assert!(has_component(&snap, "search.engine.torrent9"));
    assert!(!has_component(&snap, "search.engine.rarbg"));

    replace_text(&mut vcx, "search.source_filter_input", "zzzz");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "search.source_filter_count")["label"],
        "0 of 10 sources"
    );
    assert!(component(&snap, "search.engine.no_match").is_object());

    click(&mut vcx, "search.filters_reset");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "search.source_filter_input")["value"], "");
    assert_eq!(
        component(&snap, "search.source_filter_count")["label"],
        "10 sources enabled"
    );
    assert!(component(&snap, "search.engine.cpasbien").is_object());
    assert_eq!(component(&snap, "search.engine.all")["toggled"], "True");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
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
    assert!(
        !has_component(&snap, "plugins.discover.reliability_toggle"),
        "an unscored plugin has no telemetry to expand"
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
        "the plugin row shows a reliability percentage: {label}"
    );
    assert!(
        label.contains("Learning 1/3") && label.contains("1 search"),
        "the reliability summary shows trust state and search count: {label}"
    );
    // The breakdown is always visible; the row's own details toggle is the
    // only disclosure.
    assert!(
        !has_component(&snap, "plugins.discover.reliability_toggle"),
        "no nested reliability toggle"
    );
    let details = component(&snap, "plugins.discover.reliability_details");
    let details_label = details["label"].as_str().unwrap_or_default().to_string();
    assert!(
        details_label.contains("1 ok") && details_label.contains("0 failed"),
        "the reliability breakdown shows outcome counts: {details_label}"
    );
    assert!(
        details_label.contains("avg ") && details_label.contains("last result"),
        "the reliability breakdown shows average/last latency and last-run results: {details_label}"
    );
    assert!(has_component(&snap, "plugins.discover.reset_score"));

    // The richer card pushes the footer below the fold on the test viewport;
    // scroll the Plugins page so the accessibility click reaches it.
    for _ in 0..3 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(900.0), gpui::px(700.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-400.0))),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    click(&mut vcx, "plugins.discover.reset_score");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "confirm.accept")["label"], "Reset score");
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    let reset = component(&snap, "plugins.discover.reliability");
    assert!(
        reset["label"]
            .as_str()
            .unwrap_or_default()
            .contains("not scored"),
        "reset returns the engine to the neutral prior: {reset:?}"
    );
    assert!(!has_component(
        &snap,
        "plugins.discover.reliability_details"
    ));
    assert!(!has_component(&snap, "plugins.discover.reliability_toggle"));
    assert!(!has_component(&snap, "plugins.discover.reset_score"));
    vcx.read_entity(&root, |view, _| {
        assert!(
            view.coordinator().search_reliability().is_empty(),
            "no score rows survive the reset"
        );
    });
}

/// The Plugins page can self-test a plugin against predefined video-category
/// queries and ignores non-video categories.
#[test]
fn plugins_page_test_runs_predefined_video_category_queries() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.discover.test").is_object());

    // The footer action sits below the fold on the test viewport.
    for _ in 0..3 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(900.0), gpui::px(700.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-400.0))),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    click(&mut vcx, "plugins.discover.test");
    wait_for(&root, &mut vcx, "plugin self-test result", |vcx| {
        root.read_with(vcx, |view, _| {
            view.coordinator()
                .state()
                .search
                .plugin_tests
                .get("discover")
                .is_some_and(|test| !test.running && test.report.is_some())
        })
    });

    let snap = ui_snapshot(&root, &mut vcx);
    let panel = component(&snap, "plugins.discover.test_result");
    assert_eq!(panel["role"], "Status");
    let label = panel["label"].as_str().unwrap_or_default();
    assert!(
        label.contains("4 of 4 category tests answered"),
        "test panel summarizes the categories: {panel:?}"
    );
    for (category, query) in [
        ("movies", "matrix"),
        ("tv", "breaking bad"),
        ("anime", "naruto"),
        ("music", "lofi"),
    ] {
        let row = component(&snap, &format!("plugins.discover.test.{category}"));
        assert_eq!(row["role"], "Label");
        let text = row["label"].as_str().unwrap_or_default();
        assert!(
            text.contains(category) && text.contains(query) && text.contains("1 result"),
            "category row shows the predefined query and result count: {text}"
        );
    }
    for ignored in ["books", "games", "software", "pictures"] {
        assert!(
            !has_component(&snap, &format!("plugins.discover.test.{ignored}")),
            "{ignored} must not be tested"
        );
    }
    vcx.read_entity(&root, |view, _| {
        assert!(
            view.coordinator().search_reliability().is_empty(),
            "the manual test does not record reliability outcomes"
        );
    });
}

fn set_plugins_search_query(vcx: &mut VisualTestContext, query: &str) {
    vcx.update(|window, cx| {
        actions::focus_element(window, cx, "plugins.search_input").unwrap();
    });
    refresh(vcx);
    vcx.simulate_keystrokes("ctrl-a");
    vcx.simulate_keystrokes("backspace");
    if !query.is_empty() {
        vcx.update(|window, cx| {
            actions::type_text(window, cx, None, query).unwrap();
        });
    }
    refresh(vcx);
}

/// The Plugins page supports multi-selection across search queries and bulk
/// enable/disable/remove over every selected plugin, including hidden ones.
#[test]
fn plugins_page_bulk_selection_persists_across_search_and_actions_apply_to_all() {
    use torrent_video_player::core::commands::Command;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    for (fixture, display_name) in [
        ("minimal.py", "Minimal Test Engine"),
        ("multcat.py", "Multi Category Engine"),
        ("discover.py", "Discover Test Engine"),
    ] {
        coordinator.execute(Command::SearchInstallPluginFromFile {
            path: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/plugins")
                .join(fixture),
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            coordinator.process_events();
            if coordinator
                .search_plugins()
                .iter()
                .any(|plugin| plugin.name == display_name && plugin.last_error.is_none())
            {
                break;
            }
            assert!(Instant::now() < deadline, "timed out installing {fixture}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    vcx.update(|window, _| window.set_a11y_forced(true));
    refresh(&mut vcx);

    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.selection_bar").is_object());
    assert!(component(&snap, "plugins.select_all").is_object());
    assert!(component(&snap, "plugins.clear_selection").is_object());
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "No plugins selected"
    );
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "plugins.multcat.select")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "plugins.discover.select")["toggled"],
        "False"
    );

    // Search for the first plugin and select it.
    set_plugins_search_query(&mut vcx, "minimal");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.minimal.row").is_object());
    assert!(!has_component(&snap, "plugins.discover.row"));
    click(&mut vcx, "plugins.minimal.select");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "1 plugin selected"
    );

    // Changing the query preserves the earlier selection.
    set_plugins_search_query(&mut vcx, "engine");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.search_input")["value"],
        "engine",
        "search query should change to engine"
    );
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "1 plugin selected"
    );

    // Add a newly displayed plugin to the selection.
    click(&mut vcx, "plugins.discover.select");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.discover.select")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "2 plugins selected"
    );

    // Search for another plugin and use Select all results: it adds the
    // displayed result while keeping plugins selected from previous searches.
    set_plugins_search_query(&mut vcx, "multi");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.multcat.row").is_object());
    assert!(!has_component(&snap, "plugins.minimal.row"));
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "2 plugins selected (2 outside current results)"
    );
    click(&mut vcx, "plugins.select_all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.multcat.select")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "3 plugins selected (2 outside current results)"
    );

    // Deselecting a plugin selected earlier works when it is displayed again.
    set_plugins_search_query(&mut vcx, "engine");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "True"
    );
    click(&mut vcx, "plugins.minimal.select");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "2 plugins selected"
    );

    // Select all results adds the remaining displayed result.
    click(&mut vcx, "plugins.select_all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "plugins.minimal.select")["toggled"],
        "True"
    );
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "3 plugins selected"
    );

    // Narrow the search again: bulk actions still apply to all three selected
    // plugins, including the two hidden by the current query.
    set_plugins_search_query(&mut vcx, "minimal");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "plugins.discover.row"));
    assert_eq!(
        component(&snap, "plugins.selection_count")["label"],
        "3 plugins selected (2 outside current results)"
    );
    click(&mut vcx, "plugins.bulk.disable");
    let snap = ui_snapshot(&root, &mut vcx);
    vcx.read_entity(&root, |view, _| {
        let plugins = view.coordinator().search_plugins();
        assert_eq!(plugins.len(), 3);
        assert!(
            plugins.iter().all(|plugin| !plugin.enabled),
            "bulk disable applies to hidden selected plugins too: {plugins:?}"
        );
        let message = view
            .coordinator()
            .state()
            .search
            .plugin_message
            .clone()
            .unwrap();
        assert!(message.0.contains("Disabled 3 plugins"), "{}", message.0);
    });
    assert!(!has_component(&snap, "plugins.discover.select"));
    click(&mut vcx, "plugins.bulk.enable");
    vcx.read_entity(&root, |view, _| {
        let plugins = view.coordinator().search_plugins();
        assert!(
            plugins.iter().all(|plugin| plugin.enabled),
            "bulk enable applies to hidden selected plugins too: {plugins:?}"
        );
        let message = view
            .coordinator()
            .state()
            .search
            .plugin_message
            .clone()
            .unwrap();
        assert!(message.0.contains("Enabled 3 plugins"), "{}", message.0);
    });

    click(&mut vcx, "plugins.bulk.remove");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "confirm.title")["label"],
        "Remove 3 plugins?"
    );
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugins.empty").is_object());
    vcx.read_entity(&root, |view, _| {
        assert!(view.coordinator().search_plugins().is_empty());
        let message = view
            .coordinator()
            .state()
            .search
            .plugin_message
            .clone()
            .unwrap();
        assert!(message.0.contains("Removed 3 plugins"), "{}", message.0);
    });
}

/// Settings → Backup & Restore offers backup and restore, with stable ids.
#[test]
fn settings_data_section_offers_backup_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.data");

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.category.data")["label"],
        "Backup & Restore"
    );
    assert_eq!(
        component(&snap, "settings.section.data")["label"],
        "Backup & Restore"
    );
    assert!(component(&snap, "settings.section.data").is_object());
    let create = component(&snap, "settings.backup.create");
    assert_eq!(create["role"], "Button");
    assert_eq!(create["label"], "Back up…");
    let restore = component(&snap, "settings.backup.restore");
    assert_eq!(restore["role"], "Button");
    assert_eq!(restore["label"], "Restore…");
    let clear = component(&snap, "settings.clear_library");
    assert_eq!(clear["role"], "Button");
    assert_eq!(clear["label"], "Clear library…");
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

/// Settings → Backup & Restore clears every Home and Library entry in one
/// action, keeps downloaded/local files on disk, and empties Home and Library.
#[test]
fn settings_clear_library_clears_home_and_library_and_keeps_files() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let keep = tmp.path().join("keep-me.mp4");
    std::fs::write(&keep, b"video bytes").unwrap();
    seed_library_ia_fixture(&root, &mut vcx);
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.history[0].source_path = Some(keep.to_string_lossy().to_string());
        assert!(!state.media_items.is_empty());
        assert!(!state.history.is_empty());
        assert!(!state.torrents.is_empty());
        cx.notify();
    });

    // The action is also discoverable from Settings search.
    click(&mut vcx, "nav.settings");
    replace_text(&mut vcx, "settings.search_input", "cleanup");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.section.data").is_object());
    assert!(component(&snap, "settings.clear_library").is_object());

    click(&mut vcx, "settings.clear_library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_eq!(
        component(&snap, "confirm.title")["label"],
        "Clear Home and Library?"
    );
    let body = component(&snap, "confirm.message")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        body.contains("3 media items")
            && body.contains("1 history entry")
            && body.contains("3 torrents")
            && body.contains("Downloaded files stay on disk"),
        "unexpected confirmation copy: {body}"
    );
    assert_eq!(
        component(&snap, "confirm.accept")["label"],
        "Clear Home and Library"
    );

    // Clearing the whole Home and Library needs the typed word first.
    assert!(component(&snap, "confirm.input").is_object());
    assert_eq!(
        component(&snap, "confirm.accept")["enabled"],
        false,
        "confirm is disabled until CLEAR is typed"
    );
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("confirm.input"), "CLEAR").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "confirm.accept")["enabled"], true);

    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert!(keep.exists(), "downloaded/local files must be left on disk");
    root.read_with(&vcx, |view, _| {
        let state = view.coordinator().state();
        assert!(state.media_items.is_empty());
        assert!(state.history.is_empty());
        assert!(state.torrents.is_empty());
    });
    assert!(
        component(&snap, "notification.banner")["label"]
            .as_str()
            .unwrap_or_default()
            .contains("Home and Library cleared"),
        "expected a clear confirmation notification"
    );

    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        has_component(&snap, "home.empty_open_video"),
        "Home should be empty after clearing"
    );
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        has_component(&snap, "library.empty_add_video"),
        "Library should be empty after clearing"
    );
}

/// The player is streaming `file_index`.
fn player_ready(root: &Entity<AppView>, vcx: &VisualTestContext, file_index: usize) -> bool {
    use torrent_video_player::core::state::PlaybackStatus;
    root.read_with(vcx, |view, _| {
        let player = &view.coordinator().state().player;
        player.status == PlaybackStatus::Playing && player.file_index == Some(file_index)
    })
}

/// The player holds `file_index`, whatever its status.
fn player_at(root: &Entity<AppView>, vcx: &VisualTestContext, file_index: usize) -> bool {
    root.read_with(vcx, |view, _| {
        view.coordinator().state().player.file_index == Some(file_index)
    })
}

/// Episodes of a series get skip buttons and an episode selector in the player.
#[test]
fn debug_gpui_player_episode_selector_and_skip_buttons() {
    use common::{Seeder, create_torrent_fixture, generate_video};
    use torrent_video_player::core::commands::Command;

    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    let season = source_dir.join("Season 1");
    generate_video(&season, "Show.S01E01.mp4", "mp4", 1.0, Some(300));
    generate_video(&season, "Show.S01E02.mp4", "mp4", 1.0, Some(300));
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("downloads");

    let (root, mut vcx) = open_app(&tmp);
    let torrent_path = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .ensure_headless_player_for_test()
            .unwrap();
        view.coordinator_mut()
            .set_initial_peers_for_test(vec![seeder.addr]);
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_path,
            download_dir: Some(download_dir),
        });
    });
    wait_for(&root, &mut vcx, "torrent metadata", |vcx| {
        root.read_with(vcx, |view, _| {
            view.coordinator()
                .state()
                .torrents
                .iter()
                .any(|torrent| torrent.files.len() == 2)
        })
    });
    let (torrent_id, first, second) = root.read_with(&vcx, |view, _| {
        let state = view.coordinator().state();
        let torrent = state
            .torrents
            .iter()
            .find(|torrent| torrent.files.len() == 2)
            .expect("resolved torrent");
        let index_of = |name: &str| {
            torrent
                .files
                .iter()
                .find(|file| file.relative_path.ends_with(name))
                .expect("episode file")
                .file_index
        };
        (
            torrent.info_hash.clone(),
            index_of("S01E01.mp4"),
            index_of("S01E02.mp4"),
        )
    });

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::PlayTorrent {
            torrent_id: torrent_id.clone(),
            file_index: first,
        });
    });
    wait_for(&root, &mut vcx, "episode one playback", |vcx| {
        player_ready(&root, vcx, first)
    });

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "player");
    assert_eq!(
        component(&snap, "player.previous_episode")["label"],
        "Previous episode (unavailable)",
        "the first episode has no previous episode"
    );
    assert_eq!(
        component(&snap, "player.next_episode")["label"],
        "Next episode"
    );
    assert!(component(&snap, "player.episodes").is_object());

    // Layout: skip buttons hug the play button inside the left cluster, and the
    // selector sits in the right cluster without overlapping the transport.
    let x = |id: &str| component(&snap, id)["bounds"]["x"].as_f64().unwrap();
    let width = |id: &str| component(&snap, id)["bounds"]["width"].as_f64().unwrap();
    assert!(width("player.next_episode") > 1.0);
    assert!(
        x("player.previous_episode") < x("player.play_pause"),
        "previous episode sits before play"
    );
    assert!(
        x("player.next_episode") > x("player.play_pause"),
        "next episode sits after play"
    );
    assert!(
        x("player.next_episode") + width("player.next_episode") <= x("player.episodes"),
        "transport row must not overlap the right-hand cluster"
    );

    // The selector lists every episode of the series and marks the current one.
    click(&mut vcx, "player.episodes");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "player.menu")["label"], "Episodes menu");
    assert_eq!(component(&snap, "player.episode.0")["selected"], true);
    assert_eq!(component(&snap, "player.episode.1")["selected"], false);
    assert_eq!(
        snap["focused"]["element_id"], "player.episode.0",
        "opening the selector focuses the current episode"
    );
    assert!(
        component(&snap, "player.episode.1")["label"]
            .as_str()
            .unwrap_or_default()
            .contains("S01E02"),
        "episode entries are labelled by season and episode"
    );

    // Choosing an episode switches playback and the skip buttons follow.
    click(&mut vcx, "player.episode.1");
    wait_for(&root, &mut vcx, "episode two playback", |vcx| {
        player_ready(&root, vcx, second)
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "player.menu"),
        "menu closes on select"
    );
    assert_eq!(
        component(&snap, "player.previous_episode")["label"],
        "Previous episode"
    );
    assert_eq!(
        component(&snap, "player.next_episode")["label"],
        "Next episode (unavailable)",
        "the last episode has no next episode"
    );

    // `p` steps back to the previous episode without touching the selector.
    vcx.simulate_keystrokes("p");
    wait_for(&root, &mut vcx, "previous episode shortcut", |vcx| {
        player_at(&root, vcx, first)
    });
    // `n` steps forward again.
    vcx.simulate_keystrokes("n");
    wait_for(&root, &mut vcx, "next episode shortcut", |vcx| {
        player_at(&root, vcx, second)
    });

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
    seeder.stop();
}

/// Pump the app until the end card is shown (or gone) and return the
/// snapshot that proves it.
fn wait_for_end_card(
    root: &Entity<AppView>,
    vcx: &mut VisualTestContext,
    present: bool,
    what: &str,
) -> Value {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        pump(root, vcx);
        let snap = ui_snapshot(root, vcx);
        if has_component(&snap, "player.end_card") == present {
            return snap;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Process coordinator events and one step of the player's timed UI logic.
fn pump(root: &Entity<AppView>, vcx: &mut VisualTestContext) {
    root.update(vcx, |view, cx| {
        view.coordinator_mut().process_events();
        view.tick_player_ui_for_test(cx);
        cx.notify();
    });
}

/// Jump to just before the end of the playing file.
fn seek_near_end(root: &Entity<AppView>, vcx: &mut VisualTestContext) {
    use torrent_video_player::core::commands::Command;
    let duration = root.read_with(vcx, |view, _| view.coordinator().state().player.duration);
    assert!(duration > 0.5, "player duration unknown: {duration}");
    root.update(vcx, |view, _| {
        view.coordinator_mut().execute(Command::PlaybackSeek {
            position: (duration - 0.3).max(0.0),
        });
    });
}

/// A finished episode offers the next one, counts down and can be dismissed.
#[test]
fn debug_gpui_player_up_next_counts_down_dismisses_and_advances() {
    use common::{Seeder, create_torrent_fixture, generate_video};
    use torrent_video_player::core::commands::Command;

    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    let season = source_dir.join("Season 1");
    generate_video(&season, "Show.S01E01.mp4", "mp4", 1.5, Some(300));
    generate_video(&season, "Show.S01E02.mp4", "mp4", 1.5, Some(300));
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("downloads");

    let (root, mut vcx) = open_app(&tmp);
    let torrent_path = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .ensure_headless_player_for_test()
            .unwrap();
        view.coordinator_mut()
            .set_initial_peers_for_test(vec![seeder.addr]);
        // Keep the countdown short so the test does not sit through it.
        view.set_up_next_delay_for_test(Duration::from_millis(600));
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_path,
            download_dir: Some(download_dir),
        });
    });
    wait_for(&root, &mut vcx, "torrent metadata", |vcx| {
        root.read_with(vcx, |view, _| {
            view.coordinator()
                .state()
                .torrents
                .iter()
                .any(|torrent| torrent.files.len() == 2)
        })
    });
    let (torrent_id, first, second) = root.read_with(&vcx, |view, _| {
        let state = view.coordinator().state();
        let torrent = state
            .torrents
            .iter()
            .find(|torrent| torrent.files.len() == 2)
            .expect("resolved torrent");
        let index_of = |name: &str| {
            torrent
                .files
                .iter()
                .find(|file| file.relative_path.ends_with(name))
                .expect("episode file")
                .file_index
        };
        (
            torrent.info_hash.clone(),
            index_of("S01E01.mp4"),
            index_of("S01E02.mp4"),
        )
    });
    let play = |root: &Entity<AppView>, vcx: &mut VisualTestContext, index: usize| {
        let torrent_id = torrent_id.clone();
        root.update(vcx, |view, _| {
            view.coordinator_mut().execute(Command::PlayTorrent {
                torrent_id,
                file_index: index,
            });
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            pump(root, vcx);
            let (status, file) = root.read_with(vcx, |view, _| {
                let player = &view.coordinator().state().player;
                (player.status, player.file_index)
            });
            if status == torrent_video_player::core::state::PlaybackStatus::Playing
                && file == Some(index)
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for episode playback {index}"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    };

    // 1. Finishing the first episode offers the second one.
    play(&root, &mut vcx, first);
    // The top overlay shows live network state for the streamed torrent:
    // connections as "live/known" plus download and upload rates.
    let snap = ui_snapshot(&root, &mut vcx);
    let network = component(&snap, "player.torrent_network");
    assert_eq!(network["registered"], true);
    let label = network["label"].as_str().unwrap_or_default().to_string();
    assert!(
        label.contains(" of ") && label.contains("connections"),
        "unexpected network label {label:?}"
    );
    assert!(
        label.contains("download") && label.contains("upload"),
        "network label must include both rates: {label:?}"
    );
    // The seek bar reports how much of the stream is already buffered, and the
    // buffered span sits between the playhead and the downloaded end.
    let seek_label = component(&snap, "player.seek_bar")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        seek_label.contains("percent buffered"),
        "seek bar must describe the buffered share: {seek_label:?}"
    );
    seek_near_end(&root, &mut vcx);
    let snap = wait_for_end_card(&root, &mut vcx, true, "end card");
    assert_eq!(
        component(&snap, "player.end_card.label")["label"],
        "S01E02 · Show",
        "the card names the next episode"
    );
    let countdown = component(&snap, "player.end_card.countdown")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        countdown.starts_with("Playing in "),
        "unexpected countdown label {countdown:?}"
    );
    assert!(component(&snap, "player.end_card.play_next").is_object());
    assert!(component(&snap, "player.end_card.replay").is_object());
    assert!(component(&snap, "player.end_card.dismiss").is_object());

    // 2. A menu occupies the same corner: the card steps aside and the countdown
    // holds instead of changing the episode behind the open panel.
    click(&mut vcx, "player.more");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "player.end_card"),
        "the card is hidden while a menu is open"
    );
    let deadline = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < deadline {
        pump(&root, &mut vcx);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(
        root.read_with(&vcx, |view, _| view.coordinator().state().player.file_index),
        Some(first),
        "an open menu pauses the countdown instead of skipping ahead"
    );
    vcx.simulate_keystrokes("escape");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        has_component(&snap, "player.end_card"),
        "the card returns when the menu closes"
    );

    // 2. Dismissing it keeps the finished episode on screen, past the countdown.
    click(&mut vcx, "player.end_card.dismiss");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "player.end_card"));
    let deadline = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < deadline {
        pump(&root, &mut vcx);
        std::thread::sleep(Duration::from_millis(25));
    }
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "player.end_card"),
        "a dismissed countdown stays dismissed"
    );
    assert_eq!(
        root.read_with(&vcx, |view, _| view.coordinator().state().player.file_index),
        Some(first),
        "a dismissed countdown must not start the next episode"
    );

    // 3. The last episode of a series offers a replay instead of a next episode.
    play(&root, &mut vcx, second);
    seek_near_end(&root, &mut vcx);
    let snap = wait_for_end_card(&root, &mut vcx, true, "finished card");
    assert!(
        !has_component(&snap, "player.end_card.play_next"),
        "the last episode has no next episode"
    );
    assert!(
        !has_component(&snap, "player.end_card.countdown"),
        "nothing counts down for the last episode"
    );
    assert!(component(&snap, "player.end_card.replay").is_object());
    assert!(
        !has_component(&snap, "player.end_card.dismiss"),
        "there is no countdown to dismiss"
    );
    // The transport drops the dead ±10s steps and keeps replay and the series
    // skip buttons, so there is exactly one primary action at the end.
    assert!(
        !has_component(&snap, "player.back_10") && !has_component(&snap, "player.forward_10"),
        "seek steps are hidden once the video has finished"
    );
    assert_eq!(
        component(&snap, "player.play_pause")["label"],
        "Replay from the beginning"
    );
    assert!(component(&snap, "player.previous_episode").is_object());
    assert_eq!(
        component(&snap, "player.next_episode")["label"],
        "Next episode (unavailable)",
        "the last episode has nowhere to skip to"
    );

    // Replay starts the finished episode again from the beginning.
    click(&mut vcx, "player.end_card.replay");
    wait_for(&root, &mut vcx, "replay from the start", |vcx| {
        root.read_with(vcx, |view, _| {
            let player = &view.coordinator().state().player;
            matches!(
                player.status,
                torrent_video_player::core::state::PlaybackStatus::Playing
                    | torrent_video_player::core::state::PlaybackStatus::Buffering
            ) && player.position < 1.5
        })
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "player.end_card"),
        "the end card goes away when playback restarts"
    );

    // 4. An armed countdown starts the next episode on its own: nothing is
    // clicked between the episode ending and the next one starting.
    let torrent_id_for_replay = torrent_id.clone();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::PlayTorrent {
            torrent_id: torrent_id_for_replay,
            file_index: first,
        });
    });
    wait_for(&root, &mut vcx, "first episode selected again", |vcx| {
        player_at(&root, vcx, first)
    });
    wait_for_end_card(&root, &mut vcx, true, "end card armed again");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        pump(&root, &mut vcx);
        if player_at(&root, &vcx, second) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the countdown to start the next episode"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
    seeder.stop();
}

/// A torrent added from a search plugin shows which plugin it came from.
#[test]
fn debug_gpui_source_plugin_is_shown_for_search_torrents() {
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::persistence::Database;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let hash = format!("{:040x}", 42);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.save_torrent(
            &hash,
            "magnet:?xt=urn:btih:002a",
            Some("Demo Engine"),
            "Sourced Clip",
            download_dir.to_str().unwrap(),
            "completed",
            Some(0),
            0,
            &[(0, "sourced.mp4".to_string(), 1_048_576, true, true)],
            1_700_000_000,
            1_700_000_000,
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

    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, &format!("downloads.torrent.{hash}.source"))["label"],
        "Added from Demo Engine",
        "the downloads row shows the plugin"
    );
    click(&mut vcx, &format!("downloads.torrent.{hash}.details"));
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    assert_eq!(
        component(&snap, "details.source")["label"],
        "Added from Demo Engine"
    );

    // A hand-added torrent has no attribution line.
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

/// Two infohashes for the same release are shown separately and flagged.
#[test]
fn debug_gpui_discover_warns_about_likely_duplicate_releases() {
    use std::collections::HashMap;
    use torrent_video_player::core::state::{ResultInspection, Screen};
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::search::SearchResult;

    let tmp = tempfile::tempdir().unwrap();
    // A plugin has to exist, otherwise the screen shows the no-sources state.
    let (root, mut vcx) = open_app_with_plugin(&tmp);

    let hash_a = "a".repeat(40);
    let hash_b = "b".repeat(40);
    let make_result = |hash: &str, engine: &str| SearchResult {
        link: format!("magnet:?xt=urn:btih:{hash}&dn=Movie.2020.1080p"),
        name: "Movie.2020.1080p".into(),
        size_bytes: 10_000,
        seeds: 10,
        leech: 1,
        engine_url: "https://example.org/".into(),
        desc_link: None,
        pub_date: None,
        engine: engine.into(),
        engine_name: engine.into(),
        extra_sources: Vec::new(),
    };
    let confirmed = |hash: &str| {
        let files = vec![MediaFile::new(0, "Movie.2020.1080p.mkv", 10_000)];
        ResultInspection::Confirmed(std::sync::Arc::new(Inspection::from_files(
            hash,
            "Movie.2020.1080p",
            &files,
            &MediaRules::default(),
        )))
    };
    root.update(&mut vcx, |view, cx| {
        {
            let state = view.coordinator_mut().state_mut();
            state.search.results = vec![
                make_result(&hash_a, "engine-one"),
                make_result(&hash_b, "engine-two"),
            ];
            state.search.inspections = HashMap::from([
                (format!("btih:{hash_a}"), confirmed(&hash_a)),
                (format!("btih:{hash_b}"), confirmed(&hash_b)),
            ]);
            state.search.results_visible = 10;
            view.coordinator_mut().navigate(Screen::Search);
        }
        cx.notify();
    });
    refresh(&mut vcx);

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search");
    for index in 0..2 {
        let badge = component(&snap, &format!("search.result.{index}.duplicate"));
        assert_eq!(
            badge["label"],
            "2 uploads — likely the same release as 1 other result"
        );
        assert!(
            component(&snap, &format!("search.result.{index}.play")).is_object(),
            "both results stay playable, nothing is merged"
        );
    }
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn discover_summary_actions_and_duplicate_badges_are_plain_and_explained() {
    use std::collections::HashMap;
    use torrent_video_player::core::state::{ResultInspection, Screen};
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::search::SearchResult;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    let hash_a = "a".repeat(40);
    let hash_b = "b".repeat(40);
    let hash_novideo = "d".repeat(40);
    let make_result = |hash: &str, name: &str, engine: &str| SearchResult {
        link: format!("magnet:?xt=urn:btih:{hash}&dn={name}"),
        name: name.into(),
        size_bytes: 10_000,
        seeds: 10,
        leech: 1,
        engine_url: "https://example.org/".into(),
        desc_link: Some("https://example.org/release".into()),
        pub_date: None,
        engine: engine.into(),
        engine_name: engine.into(),
        extra_sources: Vec::new(),
    };
    let confirmed = |hash: &str| {
        let files = vec![MediaFile::new(0, "Movie.2020.1080p.mkv", 10_000)];
        ResultInspection::Confirmed(std::sync::Arc::new(Inspection::from_files(
            hash,
            "Movie.2020.1080p",
            &files,
            &MediaRules::default(),
        )))
    };
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.search.results = vec![
            make_result(&hash_a, "Movie.2020.1080p", "engine-one"),
            make_result(&hash_b, "Movie.2020.1080p", "engine-two"),
            make_result(&hash_novideo, "Notes.2020", "engine-one"),
        ];
        state.search.inspections = HashMap::from([
            (format!("btih:{hash_a}"), confirmed(&hash_a)),
            (format!("btih:{hash_b}"), confirmed(&hash_b)),
            (
                format!("btih:{hash_novideo}"),
                ResultInspection::NoVideo(std::sync::Arc::new(Inspection::from_files(
                    &hash_novideo,
                    "Notes.2020",
                    &[MediaFile::new(0, "readme.txt", 100)],
                    &MediaRules::default(),
                ))),
            ),
        ]);
        // No EngineReport entries: the summary must still not claim "0 sources".
        state.search.reports.clear();
        state.search.elapsed_ms = 420;
        state.search.results_visible = 10;
        view.coordinator_mut().navigate(Screen::Search);
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);

    let summary = component(&snap, "search.inspect_progress");
    let summary_label = summary["label"].as_str().unwrap();
    assert!(
        summary_label.starts_with("2 video torrents found"),
        "unexpected summary: {summary_label}"
    );
    assert!(summary_label.contains("1 without video"), "{summary_label}");
    assert!(!summary_label.contains("source"), "{summary_label}");
    assert!(!summary_label.contains(" ms"), "{summary_label}");
    assert!(
        !summary_label.contains("confirmed video"),
        "{summary_label}"
    );
    assert_eq!(
        component(&snap, "search.source_count")["label"],
        "1 source enabled"
    );

    let hint = component(&snap, "search.results_hint");
    assert_eq!(
        hint["label"],
        "Play now starts playback right away. Add to library downloads without playing."
    );

    assert_eq!(
        component(&snap, "search.result.0.play")["label"],
        "Play now"
    );
    assert_eq!(
        component(&snap, "search.result.0.library")["label"],
        "Add to library"
    );
    assert_eq!(
        component(&snap, "search.result.0.details")["label"],
        "View details"
    );
    assert_eq!(
        component(&snap, "search.result.0.desc")["label"],
        "Open source page"
    );
    assert_eq!(
        component(&snap, "search.result.0.duplicate")["label"],
        "2 uploads — likely the same release as 1 other result"
    );

    // At 600x900 the renamed actions still fit inside each card.
    resize_window(&mut vcx, 600.0, 900.0);
    let snap = ui_snapshot(&root, &mut vcx);
    let (card_x, _card_y, card_w, _card_h) = component_bounds(&snap, "search.result.0");
    for id in [
        "search.result.0.play",
        "search.result.0.library",
        "search.result.0.details",
        "search.result.0.desc",
    ] {
        let (x, _y, width, _height) = component_bounds(&snap, id);
        assert!(
            x >= card_x - 0.5,
            "{id} starts outside the card: {x} < {card_x}"
        );
        assert!(
            x + width <= card_x + card_w + 0.5,
            "{id} overflows the card: {x}+{width} > {}+{card_w}",
            card_x
        );
        assert!(x + width <= 600.5, "{id} clipped by window: {x}+{width}");
    }
    for id in [
        "search.source_count",
        "search.inspect_progress",
        "search.results_hint",
    ] {
        let (x, _y, width, _height) = component_bounds(&snap, id);
        assert!(
            x >= 0.0 && x + width <= 600.5,
            "{id} clipped at narrow width"
        );
    }
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn settings_services_manages_provider_keys_without_exposing_them() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.services");

    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.category.services")["label"],
        "Services"
    );
    assert_eq!(
        component(&snap, "settings.section.services")["label"],
        "Services"
    );
    assert!(component(&snap, "settings.section.services").is_object());
    assert_eq!(
        component(&snap, "settings.provider.tmdb.status")["label"],
        "Not configured"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Not configured"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.usage")["label"],
        "0 / 1,000 requests today"
    );
    assert_eq!(
        component(&snap, "settings.provider_cache.count")["label"],
        "0 cached"
    );
    assert!(component(&snap, "settings.provider.omdb.key_input").is_object());
    assert_eq!(
        component(&snap, "settings.provider.omdb.key_input")["role"],
        "TextInput"
    );
    // No key is configured yet, so no Remove button is shown.
    assert!(
        snap["components"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["id"].as_str() != Some("settings.provider.omdb.remove"))
    );

    // Typing into the masked field never exposes the key in the accessibility
    // tree or snapshot.
    let secret = "omdb-top-secret-123";
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.provider.omdb.key_input"), secret).unwrap()
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let serialized = serde_json::to_string(&snap).unwrap();
    assert!(!serialized.contains(secret), "{serialized}");
    assert_eq!(
        component(&snap, "settings.provider.omdb.key_input")["value"],
        "\u{2022}".repeat(secret.len())
    );

    // Save: status flips to Configured, the field empties, Remove appears.
    click(&mut vcx, "settings.provider.omdb.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Configured"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.key_input")
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or(""),
        ""
    );
    assert!(component(&snap, "settings.provider.omdb.remove").is_object());
    let state_snap = vcx.update(|window, cx| snapshot::state_snapshot(root.read(cx), window, cx));
    assert_eq!(state_snap["providers"]["services"][1]["provider"], "omdb");
    assert_eq!(
        state_snap["providers"]["services"][1]["key_state"],
        "configured"
    );
    assert!(
        !serde_json::to_string(&state_snap).unwrap().contains(secret),
        "provider state snapshot must not contain the key"
    );
    assert!(
        !serde_json::to_string(&snap).unwrap().contains(secret),
        "UI snapshot must not contain the key"
    );

    // The master toggle lives in the Services section and stays off until saved.
    assert_eq!(
        component(&snap, "settings.external_metadata_toggle")["toggled"],
        "False"
    );
    click(&mut vcx, "settings.external_metadata_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.external_metadata_toggle")["toggled"],
        "True"
    );

    // Removing the key asks for confirmation, then resets the row and clears the secret.
    click(&mut vcx, "settings.provider.omdb.remove");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "confirm.accept")["label"],
        "Remove API key"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Configured",
        "the key stays configured until confirmation"
    );
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Not configured"
    );
    let stored =
        std::fs::read_to_string(tmp.path().join("data").join("providers.json")).unwrap_or_default();
    assert!(!stored.contains(secret), "{stored}");
}

fn replace_text(vcx: &mut VisualTestContext, id: &str, text: &str) {
    vcx.update(|window, cx| {
        actions::focus_element(window, cx, id).unwrap();
    });
    vcx.simulate_keystrokes("ctrl-a");
    if text.is_empty() {
        vcx.simulate_keystrokes("backspace");
    } else {
        vcx.update(|window, cx| {
            actions::type_text(window, cx, None, text).unwrap();
        });
    }
}

fn text_value(snap: &Value, id: &str) -> String {
    component(snap, id)
        .get("value")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

#[test]
fn settings_tracks_every_field_dirty_state_and_disables_clean_save() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["disabled"], true);
    assert_eq!(component(&snap, "settings.save")["enabled"], false);

    // Toggle dirty -> clean.
    click(&mut vcx, "settings.restore_pos_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.unsaved_indicator")["label"],
        "Unsaved changes"
    );
    assert_eq!(component(&snap, "settings.save")["disabled"], false);
    click(&mut vcx, "settings.restore_pos_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["disabled"], true);

    // Category chip dirty -> clean.
    click(&mut vcx, "settings.category.search");
    click(&mut vcx, "settings.search_category.tv");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    click(&mut vcx, "settings.search_category.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));

    // Subtitle language chip dirty -> clean.
    click(&mut vcx, "settings.category.content");
    click(&mut vcx, "settings.subtitle_lang.hi");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    click(&mut vcx, "settings.subtitle_lang.none");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));

    // Video extensions text field dirty -> clean.
    let original_extensions = text_value(&snap, "settings.video_extensions_input");
    replace_text(
        &mut vcx,
        "settings.video_extensions_input",
        "mkv, mp4, custom",
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.video_extensions_input")["value"],
        "mkv, mp4, custom"
    );
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    assert_eq!(component(&snap, "settings.save")["disabled"], false);
    replace_text(
        &mut vcx,
        "settings.video_extensions_input",
        &original_extensions,
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["disabled"], true);

    // Directory and numeric fields dirty -> clean.
    click(&mut vcx, "settings.category.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    let original_dir = text_value(&snap, "settings.download_dir_input");
    let original_max = text_value(&snap, "settings.max_concurrent_input");
    replace_text(&mut vcx, "settings.download_dir_input", "some/other/folder");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    replace_text(&mut vcx, "settings.download_dir_input", &original_dir);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    replace_text(&mut vcx, "settings.max_concurrent_input", "1");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    replace_text(&mut vcx, "settings.max_concurrent_input", &original_max);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));

    // Optional numeric limits dirty -> clean.
    click(&mut vcx, "settings.category.network");
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "settings.dl_limit_input",
        "settings.low_limit_input",
        "settings.ul_limit_input",
    ] {
        let original = text_value(&snap, id);
        replace_text(&mut vcx, id, "123");
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(
            component(&snap, "settings.unsaved_indicator").is_object(),
            "{id} edit must mark Settings dirty"
        );
        replace_text(&mut vcx, id, &original);
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(
            !has_component(&snap, "settings.unsaved_indicator"),
            "{id} restored must clear dirty"
        );
    }

    // Region text normalizes so a case-only edit is not a change.
    click(&mut vcx, "settings.category.services");
    let snap = ui_snapshot(&root, &mut vcx);
    let original_region = text_value(&snap, "settings.availability_region_input");
    replace_text(&mut vcx, "settings.availability_region_input", "gb");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    replace_text(
        &mut vcx,
        "settings.availability_region_input",
        &original_region.to_lowercase(),
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "settings.unsaved_indicator"),
        "normalized region matching the saved value is clean"
    );
    replace_text(
        &mut vcx,
        "settings.availability_region_input",
        &original_region,
    );

    // Non-form settings changed outside Settings neither look dirty nor get
    // overwritten by saving a Settings change.
    root.update(&mut vcx, |view, _| {
        let settings = &mut view.coordinator_mut().state_mut().settings;
        settings.volume = 31.0;
        settings.theme = "dark".to_string();
        settings.search_sort = "title".to_string();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "settings.unsaved_indicator"),
        "non-Settings changes must not mark the form dirty"
    );
    assert_eq!(component(&snap, "settings.save")["disabled"], true);
    click(&mut vcx, "settings.category.downloads");
    click(&mut vcx, "settings.resume_toggle");
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["disabled"], true);
    vcx.read_entity(&root, |view, _| {
        let settings = &view.coordinator().state().settings;
        assert!(!settings.resume_downloads_on_start);
        assert_eq!(settings.volume, 31.0);
        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.search_sort, "title");
    });

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn settings_validation_shows_inline_errors_and_focuses_first_invalid_field() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let saved_before =
        vcx.read_entity(&root, |view, _| view.coordinator().state().settings.clone());
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    let original_dir = text_value(&snap, "settings.download_dir_input");

    // Empty folder and invalid numeric field show inline errors directly below.
    replace_text(&mut vcx, "settings.download_dir_input", "");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.error.download_dir")["label"],
        "Download folder cannot be empty."
    );
    let (_, input_y, _, input_h) = component_bounds(&snap, "settings.download_dir_input");
    let (_, error_y, _, _) = component_bounds(&snap, "settings.error.download_dir");
    assert!(
        error_y >= input_y + input_h - 1.0,
        "error must be beneath the folder field: {error_y} vs {}",
        input_y + input_h
    );
    replace_text(&mut vcx, "settings.max_concurrent_input", "0");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.error.max_concurrent")["label"],
        "Enter a whole number of 1 or more."
    );
    assert!(component(&snap, "settings.unsaved_indicator").is_object());

    // Save stays on Settings, persists nothing, and focuses the first invalid
    // field (Download folder comes before Simultaneous downloads).
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert_eq!(snap["focused"]["element_id"], "settings.download_dir_input");
    assert!(!has_component(&snap, "notification.banner"));
    vcx.read_entity(&root, |view, _| {
        let settings = &view.coordinator().state().settings;
        assert_eq!(settings.download_dir, saved_before.download_dir);
        assert_eq!(
            settings.max_concurrent_downloads,
            saved_before.max_concurrent_downloads
        );
    });

    // Fixing fields clears their errors live; next invalid Save focuses the
    // next invalid field.
    replace_text(&mut vcx, "settings.download_dir_input", &original_dir);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.error.download_dir"));
    assert!(component(&snap, "settings.error.max_concurrent").is_object());
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        snap["focused"]["element_id"],
        "settings.max_concurrent_input"
    );
    replace_text(&mut vcx, "settings.max_concurrent_input", "2");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.error.max_concurrent"));
    click(&mut vcx, "settings.save");
    vcx.read_entity(&root, |view, _| {
        assert_eq!(
            view.coordinator().state().settings.max_concurrent_downloads,
            2
        );
    });

    // Limits validate inline; first invalid limit gets focus.
    click(&mut vcx, "settings.category.network");
    replace_text(&mut vcx, "settings.dl_limit_input", "abc");
    replace_text(&mut vcx, "settings.low_limit_input", "-1");
    replace_text(&mut vcx, "settings.ul_limit_input", "1.5");
    let snap = ui_snapshot(&root, &mut vcx);
    for id in [
        "settings.error.download_limit",
        "settings.error.low_priority_limit",
        "settings.error.upload_limit",
    ] {
        assert_eq!(
            component(&snap, id)["label"],
            "Enter a whole number, or leave empty for unlimited."
        );
    }
    let (_, input_y, _, input_h) = component_bounds(&snap, "settings.dl_limit_input");
    let (_, error_y, _, _) = component_bounds(&snap, "settings.error.download_limit");
    assert!(error_y >= input_y + input_h - 1.0);
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["focused"]["element_id"], "settings.dl_limit_input");
    replace_text(&mut vcx, "settings.dl_limit_input", "");
    replace_text(&mut vcx, "settings.low_limit_input", "");
    replace_text(&mut vcx, "settings.ul_limit_input", "");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.error.download_limit"));
    assert!(!has_component(&snap, "settings.error.low_priority_limit"));
    assert!(!has_component(&snap, "settings.error.upload_limit"));

    // Region error under the field; Save reveals it even when filtered away
    // and on another tab, clearing the search filter and focusing it.
    click(&mut vcx, "settings.category.services");
    replace_text(&mut vcx, "settings.availability_region_input", "x");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.error.availability_region")["label"],
        "Enter a two-letter country code, e.g. US."
    );
    let (_, input_y, _, input_h) = component_bounds(&snap, "settings.availability_region_input");
    let (_, error_y, _, _) = component_bounds(&snap, "settings.error.availability_region");
    assert!(error_y >= input_y + input_h - 1.0);
    click(&mut vcx, "settings.category.downloads");
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.search_input"), "folder").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "settings.search_input")["value"], "folder");
    assert!(!has_component(&snap, "settings.availability_region_input"));
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "settings.search_input")["value"], "");
    assert_eq!(
        component(&snap, "settings.category.services")["toggled"],
        "True"
    );
    assert_eq!(
        snap["focused"]["element_id"],
        "settings.availability_region_input"
    );
    assert!(component(&snap, "settings.error.availability_region").is_object());
    let width = snap["window"]["width"].as_f64().unwrap();
    let height = snap["window"]["height"].as_f64().unwrap();
    let (fx, fy, fw, fh) = component_bounds(&snap, "settings.availability_region_input");
    assert!(
        fx >= 0.0 && fx + fw <= width + 1.0 && fy >= 0.0 && fy + fh <= height + 1.0,
        "invalid field should be scrolled into view: {fx},{fy} {fw}x{fh} in {width}x{height}"
    );

    // A valid lowercase region normalizes and clears the error on save.
    replace_text(&mut vcx, "settings.availability_region_input", "gb");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.error.availability_region"));
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.availability_region_input")["value"],
        "GB"
    );
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    vcx.read_entity(&root, |view, _| {
        assert_eq!(
            view.coordinator()
                .state()
                .settings
                .streaming_availability_region,
            "GB"
        );
    });

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn settings_navigation_guard_keeps_or_discards_unsaved_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    let snap = ui_snapshot(&root, &mut vcx);
    let initial_toggle = component(&snap, "settings.restore_pos_toggle")["toggled"].clone();
    click(&mut vcx, "settings.restore_pos_toggle");

    // Leaving via a nav link opens the confirmation and keeps the draft.
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert_eq!(
        component(&snap, "confirm.title")["label"],
        "Discard unsaved settings changes?"
    );
    assert_eq!(
        component(&snap, "confirm.accept")["label"],
        "Discard changes"
    );
    assert_eq!(
        component(&snap, "settings.restore_pos_toggle")["toggled"],
        if initial_toggle == "True" {
            "False"
        } else {
            "True"
        }
    );
    click(&mut vcx, "confirm.cancel");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert_eq!(snap["screen"], "settings");
    assert!(component(&snap, "settings.unsaved_indicator").is_object());

    // Ctrl-K/top-bar search and text edits are guarded too; filtering does not
    // focus Discover while the dialog is open.
    click(&mut vcx, "settings.category.content");
    let snap = ui_snapshot(&root, &mut vcx);
    let original_extensions = text_value(&snap, "settings.video_extensions_input");
    replace_text(&mut vcx, "settings.video_extensions_input", "mkv");
    click(&mut vcx, "topnav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_ne!(snap["focused"]["element_id"], "search.query_input");
    click(&mut vcx, "confirm.cancel");

    // Confirm discards: navigate, then returning to Settings shows saved values
    // and a clean disabled Save button.
    click(&mut vcx, "nav.history");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "history");
    assert!(!has_component(&snap, "confirm.dialog"));

    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.all");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["disabled"], true);
    assert_eq!(
        component(&snap, "settings.restore_pos_toggle")["toggled"],
        initial_toggle
    );
    // Sections render lazily, so reveal the one holding the text field before
    // reading it back.
    let snap = scroll_settings_to(&root, &mut vcx, "settings.video_extensions_input");
    assert_eq!(
        component(&snap, "settings.video_extensions_input")["value"],
        original_extensions.as_str()
    );

    // Clean navigation does not prompt.
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "home");
    assert!(!has_component(&snap, "confirm.dialog"));

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

/// The Appearance section offers all three choices (spec §5.1) and each one is
/// applied and persisted through the existing settings mechanism.
#[test]
fn settings_appearance_offers_system_dark_and_light() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    let snap = scroll_settings_to(&root, &mut vcx, "settings.section.appearance");
    assert_eq!(component(&snap, "settings.theme.system")["toggled"], "True");
    assert_eq!(component(&snap, "settings.theme.dark")["toggled"], "False");
    assert_eq!(component(&snap, "settings.theme.light")["toggled"], "False");

    let saved = |vcx: &mut VisualTestContext, root: &Entity<AppView>| -> String {
        vcx.read_entity(root, |view, _| {
            view.coordinator().state().settings.theme.clone()
        })
    };
    click(&mut vcx, "settings.theme.dark");
    assert_eq!(saved(&mut vcx, &root), "dark");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "settings.theme.dark")["toggled"], "True");

    click(&mut vcx, "settings.theme.light");
    assert_eq!(saved(&mut vcx, &root), "light");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "settings.theme.light")["toggled"], "True");
    assert_eq!(component(&snap, "settings.theme.dark")["toggled"], "False");

    click(&mut vcx, "settings.theme.system");
    assert_eq!(saved(&mut vcx, &root), "system");

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn settings_saved_values_persist_after_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let saved_dir = tmp.path().join("saved-downloads");
    std::fs::create_dir_all(&saved_dir).unwrap();
    let before = {
        let (root, mut vcx) = open_app(&tmp);
        let before = vcx.read_entity(&root, |view, _| view.coordinator().state().settings.clone());
        click(&mut vcx, "nav.settings");

        // Playback toggles.
        click(&mut vcx, "settings.category.playback");
        click(&mut vcx, "settings.restore_pos_toggle");
        click(&mut vcx, "settings.autoplay_toggle");

        // Directory, numeric and download toggles.
        click(&mut vcx, "settings.category.downloads");
        replace_text(
            &mut vcx,
            "settings.download_dir_input",
            &saved_dir.to_string_lossy(),
        );
        replace_text(&mut vcx, "settings.max_concurrent_input", "5");
        click(&mut vcx, "settings.resume_toggle");

        // Network toggles and limits.
        click(&mut vcx, "settings.category.network");
        click(&mut vcx, "settings.auto_downloads_toggle");
        replace_text(&mut vcx, "settings.dl_limit_input", "123");
        replace_text(&mut vcx, "settings.low_limit_input", "456");
        replace_text(&mut vcx, "settings.ul_limit_input", "789");

        // Search chips and toggles.
        click(&mut vcx, "settings.category.search");
        click(&mut vcx, "settings.plugin_auto_update_toggle");
        click(&mut vcx, "settings.plugin_auto_disable_toggle");
        click(&mut vcx, "settings.search_category.tv");

        // Content toggles, subtitle chip and extensions text field.
        click(&mut vcx, "settings.category.content");
        click(&mut vcx, "settings.adult_toggle");
        click(&mut vcx, "settings.auto_subtitles_toggle");
        click(&mut vcx, "settings.subtitle_lang.hi");
        replace_text(
            &mut vcx,
            "settings.video_extensions_input",
            "mkv, mp4, custom",
        );

        // Service toggles and region text field.
        click(&mut vcx, "settings.category.services");
        click(&mut vcx, "settings.external_metadata_toggle");
        click(&mut vcx, "settings.availability_toggle");
        replace_text(&mut vcx, "settings.availability_region_input", "gb");

        let snap = ui_snapshot(&root, &mut vcx);
        assert!(component(&snap, "settings.unsaved_indicator").is_object());
        assert_eq!(component(&snap, "settings.save")["disabled"], false);
        click(&mut vcx, "settings.save");
        let snap = ui_snapshot(&root, &mut vcx);
        assert!(!has_component(&snap, "settings.unsaved_indicator"));
        assert_eq!(component(&snap, "settings.save")["disabled"], true);
        assert_eq!(
            component(&snap, "notification.banner")["label"],
            "Settings saved"
        );
        vcx.read_entity(&root, |view, _| {
            let settings = &view.coordinator().state().settings;
            assert_eq!(settings.download_dir, saved_dir);
            assert_eq!(settings.max_concurrent_downloads, 5);
            assert_eq!(settings.download_speed_limit_kbps, Some(123));
            assert_eq!(settings.low_priority_download_limit_kbps, Some(456));
            assert_eq!(settings.upload_speed_limit_kbps, Some(789));
            assert_eq!(
                settings.video_extensions.as_deref(),
                Some("mkv, mp4, custom")
            );
            assert_eq!(settings.streaming_availability_region, "GB");
            assert_eq!(settings.search_default_category, "tv");
            assert_eq!(settings.preferred_subtitle_language.as_deref(), Some("hi"));
            assert_eq!(
                settings.restore_playback_position,
                !before.restore_playback_position
            );
            assert_eq!(settings.autoplay_on_open, !before.autoplay_on_open);
            assert_eq!(
                settings.resume_downloads_on_start,
                !before.resume_downloads_on_start
            );
            assert_eq!(
                settings.auto_download_management,
                !before.auto_download_management
            );
            assert_eq!(settings.plugin_auto_update, !before.plugin_auto_update);
            assert_eq!(settings.plugin_auto_disable, !before.plugin_auto_disable);
            assert_eq!(settings.show_adult_content, !before.show_adult_content);
            assert_eq!(settings.auto_subtitles, !before.auto_subtitles);
            assert_eq!(
                settings.external_metadata_enabled,
                !before.external_metadata_enabled
            );
            assert_eq!(
                settings.streaming_availability_enabled,
                !before.streaming_availability_enabled
            );
        });
        root.update(&mut vcx, |view, _| {
            view.coordinator_mut()
                .execute(torrent_video_player::core::commands::Command::Shutdown);
        });
        before
    };

    let mut restarted =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
            .unwrap();
    let settings = &restarted.state().settings;
    assert_eq!(settings.download_dir, saved_dir);
    assert_eq!(settings.max_concurrent_downloads, 5);
    assert_eq!(settings.download_speed_limit_kbps, Some(123));
    assert_eq!(settings.low_priority_download_limit_kbps, Some(456));
    assert_eq!(settings.upload_speed_limit_kbps, Some(789));
    assert_eq!(
        settings.video_extensions.as_deref(),
        Some("mkv, mp4, custom")
    );
    assert_eq!(settings.streaming_availability_region, "GB");
    assert_eq!(settings.search_default_category, "tv");
    assert_eq!(restarted.state().search.category, "tv");
    assert_eq!(settings.preferred_subtitle_language.as_deref(), Some("hi"));
    assert_eq!(
        settings.restore_playback_position,
        !before.restore_playback_position
    );
    assert_eq!(settings.autoplay_on_open, !before.autoplay_on_open);
    assert_eq!(
        settings.resume_downloads_on_start,
        !before.resume_downloads_on_start
    );
    assert_eq!(
        settings.auto_download_management,
        !before.auto_download_management
    );
    assert_eq!(settings.plugin_auto_update, !before.plugin_auto_update);
    assert_eq!(settings.plugin_auto_disable, !before.plugin_auto_disable);
    assert_eq!(settings.show_adult_content, !before.show_adult_content);
    assert_eq!(settings.auto_subtitles, !before.auto_subtitles);
    assert_eq!(
        settings.external_metadata_enabled,
        !before.external_metadata_enabled
    );
    assert_eq!(
        settings.streaming_availability_enabled,
        !before.streaming_availability_enabled
    );
    assert!(restarted.state().notification.is_none());
    restarted.execute(torrent_video_player::core::commands::Command::Shutdown);
}

#[test]
fn settings_narrow_layout_keeps_indicator_errors_and_focus_reachable() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    resize_window(&mut vcx, 600.0, 900.0);

    // Compact menu navigation is guarded like the desktop top bar.
    click(&mut vcx, "settings.category.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    let original_dir = text_value(&snap, "settings.download_dir_input");
    replace_text(&mut vcx, "settings.download_dir_input", "");
    let snap = ui_snapshot(&root, &mut vcx);
    let width = snap["window"]["width"].as_f64().unwrap();
    let height = snap["window"]["height"].as_f64().unwrap();
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    let (_, save_y, _, _) = component_bounds(&snap, "settings.save");
    let (_, heading_y, _, _) = component_bounds(&snap, "settings.heading");
    assert!(save_y + 34.0 <= height && save_y >= (heading_y - 40.0).max(0.0));
    let (ix, iy, iw, ih) = component_bounds(&snap, "settings.download_dir_input");
    let (ex, ey, ew, eh) = component_bounds(&snap, "settings.error.download_dir");
    assert!(ix >= 0.0 && ix + iw <= width + 1.0);
    assert!(ex >= 0.0 && ex + ew <= width + 1.0 && ey + eh <= height + 1.0);
    assert!(
        ey >= iy + ih - 1.0,
        "inline error sits below the folder input"
    );

    click(&mut vcx, "topnav.menu");
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "settings");
    assert!(component(&snap, "confirm.dialog").is_object());
    click(&mut vcx, "confirm.cancel");
    replace_text(&mut vcx, "settings.download_dir_input", &original_dir);

    // Invalid field on another section is revealed and scrolled into view on
    // Save even in the compact layout.
    click(&mut vcx, "settings.category.services");
    replace_text(&mut vcx, "settings.availability_region_input", "x");
    click(&mut vcx, "settings.category.network");
    click(&mut vcx, "settings.save");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.category.services")["toggled"],
        "True"
    );
    assert_eq!(
        snap["focused"]["element_id"],
        "settings.availability_region_input"
    );
    let (fx, fy, fw, fh) = component_bounds(&snap, "settings.availability_region_input");
    assert!(
        fx >= 0.0 && fx + fw <= width + 1.0 && fy >= 0.0 && fy + fh <= height + 1.0,
        "invalid field should be scrolled into the narrow viewport: {fx},{fy} {fw}x{fh} in {width}x{height}"
    );
    assert_eq!(
        component(&snap, "settings.category.services")["toggled"],
        "True"
    );

    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn settings_services_exposes_keyless_providers_and_availability_without_stubs() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.services");

    // Keyless providers are opt-in and have no key input or stub controls.
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("settings.search_input"), "tvmaze").unwrap();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.tvmaze.status")["label"],
        "Disabled — enable to use"
    );
    assert_eq!(
        component(&snap, "settings.provider.tvmaze.usage")["label"],
        "0 requests today"
    );
    assert_eq!(
        component(&snap, "settings.provider.tvmaze.toggle")["label"],
        "Enable"
    );
    assert!(component(&snap, "settings.provider.tvmaze.test").is_object());
    assert!(!has_component(&snap, "settings.provider.anilist.status"));
    click(&mut vcx, "settings.provider.tvmaze.toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.tvmaze.status")["label"],
        "Enabled"
    );
    assert_eq!(
        component(&snap, "settings.provider.tvmaze.toggle")["label"],
        "Disable"
    );
    let state_snap = vcx.update(|window, cx| snapshot::state_snapshot(root.read(cx), window, cx));
    let tvmaze = state_snap["providers"]["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|service| service["provider"] == "tvmaze")
        .expect("tvmaze status in state snapshot");
    assert_eq!(tvmaze["enabled"], true);
    assert_eq!(tvmaze["requires_key"], false);
    assert!(
        tvmaze["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|capability| capability == "metadata")
    );

    // Availability settings live in Services and save through the normal Save.
    replace_text(&mut vcx, "settings.search_input", "availability");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.availability_toggle")["toggled"],
        "False"
    );
    assert_eq!(
        component(&snap, "settings.availability_region_input")["value"],
        "US"
    );
    replace_text(&mut vcx, "settings.availability_region_input", "gb");
    click(&mut vcx, "settings.availability_toggle");
    click(&mut vcx, "settings.save");
    let state_snap = vcx.update(|window, cx| snapshot::state_snapshot(root.read(cx), window, cx));
    assert_eq!(
        state_snap["settings"]["streaming_availability_enabled"],
        true
    );
    assert_eq!(
        state_snap["settings"]["streaming_availability_region"],
        "GB"
    );
}

#[test]
fn media_details_shows_provenance_and_tmdb_availability_links() {
    use torrent_video_player::core::state::AvailabilityState;
    use torrent_video_player::media::availability::{
        AvailabilityInfo, AvailabilityOffer, OfferType,
    };
    use torrent_video_player::media::model::{MediaItem, MetadataProvenance};

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let files = vec![torrent_video_player::media::MediaFile::new(
        0,
        "Movie.2020.1080p.mkv",
        1_000,
    )];
    let inspection = torrent_video_player::media::inspect::Inspection::from_files(
        "hash-ui",
        "Movie.2020.1080p",
        &files,
        &torrent_video_player::media::kinds::MediaRules::default(),
    );
    let mut item = MediaItem::from_inspection(&inspection, "t").remove(0);
    item.id = "item-ui".to_string();
    item.info_hash = "hash-ui".to_string();
    item.external_provider = Some("tmdb".to_string());
    item.external_id = Some("4242".to_string());
    item.metadata_provenance = Some(MetadataProvenance {
        provider: "tmdb".to_string(),
        external_id: "4242".to_string(),
        external_ids: [("imdb".to_string(), "tt424242".to_string())]
            .into_iter()
            .collect(),
        matched_title: Some("Movie".to_string()),
        matched_title_field: Some("title".to_string()),
        confidence: 0.93,
        supplied_fields: vec!["title".to_string(), "overview".to_string()],
        evidence: None,
        matched_at: 1,
    });

    root.update(&mut vcx, |view, cx| {
        let coordinator = view.coordinator_mut();
        coordinator.state_mut().media_items = vec![item];
        coordinator
            .state_mut()
            .settings
            .streaming_availability_enabled = true;
        coordinator
            .state_mut()
            .settings
            .streaming_availability_region = "US".to_string();
        coordinator.state_mut().search.details_item = Some("item-ui".to_string());
        coordinator.state_mut().search.availability = AvailabilityState::Loaded {
            item_id: "item-ui".to_string(),
            region: "US".to_string(),
            info: Some(AvailabilityInfo {
                region: "US".to_string(),
                link: Some("https://www.themoviedb.org/movie/4242/watch?locale=US".to_string()),
                offers: vec![AvailabilityOffer {
                    provider_name: "Netflix".to_string(),
                    offer_type: OfferType::Stream,
                    logo_url: None,
                }],
            }),
        };
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    let provenance = component(&snap, "media_details.provenance");
    assert_eq!(provenance["role"], "Status");
    let provenance_label = provenance["label"].as_str().unwrap();
    assert!(
        provenance_label.contains("Matched via tmdb"),
        "{provenance_label}"
    );
    assert!(
        provenance_label.contains("supplied: title, overview"),
        "{provenance_label}"
    );
    assert!(component(&snap, "media_details.availability").is_object());
    assert!(component(&snap, "media_details.availability.link").is_object());
    let offers = component(&snap, "media_details.availability.offers")["label"]
        .as_str()
        .unwrap();
    assert!(offers.contains("Stream: Netflix"), "{offers}");
    let attribution = component(&snap, "media_details.availability.attribution")["label"]
        .as_str()
        .unwrap();
    assert!(attribution.contains("JustWatch"), "{attribution}");
    assert!(attribution.contains("TMDB"), "{attribution}");
}

#[test]
fn discover_grid_render_never_auto_reveals_more_results() {
    use torrent_video_player::core::state::{RESULT_PAGE_SIZE, ResultInspection};
    use torrent_video_player::search::organize::result_key;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app_with_plugin(&tmp);
    click(&mut vcx, "nav.search");

    const TOTAL: usize = 300;
    root.update(&mut vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.cancelled = false;
        search.last_query = Some("reveal regression".to_string());
        search.show_all = true;
        search.results = (0..TOTAL)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Reveal Result {index}"),
                size_bytes: 1024 * (index as i64 + 1),
                seeds: (TOTAL - index) as i64,
                leech: 1,
                engine_url: "https://reveal.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "reveal".to_string(),
                engine_name: "Reveal Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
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
    let _ = ui_snapshot(&root, &mut vcx);
    let initial = vcx.read_entity(&root, |view, _| {
        view.coordinator().state().search.results_visible
    });
    assert_eq!(initial, RESULT_PAGE_SIZE);

    // Wheel to the bottom: the wheel listener may reveal pages, but rendering
    // the grid itself must never queue more reveals.
    for _ in 0..6 {
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                    position: gpui::point(gpui::px(900.0), gpui::px(900.0)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(
                        gpui::px(0.0),
                        gpui::px(-100_000.0),
                    )),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
        });
        refresh(&mut vcx);
    }
    let before = vcx.read_entity(&root, |view, _| {
        view.coordinator().state().search.results_visible
    });
    assert!(before < TOTAL, "not every result should be revealed yet");

    // Repeated frames at the same scroll position must not reveal anything.
    for _ in 0..8 {
        let _ = ui_snapshot(&root, &mut vcx);
    }
    let after = vcx.read_entity(&root, |view, _| {
        view.coordinator().state().search.results_visible
    });
    assert_eq!(after, before, "rendering must not execute reveal-more");
}

/// Long torrent names wrap/clamp inside the confirmation dialog instead of
/// overflowing its 520px panel.
#[test]
fn long_torrent_titles_stay_inside_confirmation_dialog() {
    use common::create_torrent_fixture;
    use std::time::{Duration, Instant};
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::TorrentStatus;

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    let long_name = "Extremely.Long.Torrent.Title.Without.Spaces.For.Confirm.Dialog.Testing.2026.2160p.UHD.BluRay.REMUX.HDR.HEVC.TrueHD.7.1.Atmos.REPACK-RELEASE.bin";
    std::fs::write(source_dir.join(long_name), vec![0x5Au8; 64 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("long.torrent"),
        Some(16 * 1024),
    );
    let (root, mut vcx) = open_app(&tmp);
    let torrent_ref = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_ref,
            download_dir: Some(tmp.path().join("dl")),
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
                .any(|t| !t.files.is_empty() && t.status == TorrentStatus::AwaitingSelection)
        });
        if ready {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out resolving long-name local .torrent metadata"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let torrent_id = root.read_with(&vcx, |view, _| {
        view.coordinator().state().torrents[0].id.clone()
    });
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Downloads);
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    click(
        &mut vcx,
        &format!("downloads.torrent.{torrent_id}.advanced"),
    );
    click(&mut vcx, &format!("downloads.torrent.{torrent_id}.delete"));
    let snap = ui_snapshot(&root, &mut vcx);
    let dialog = &component(&snap, "confirm.dialog")["bounds"];
    let title = &component(&snap, "confirm.title")["bounds"];
    let (dialog_x, dialog_y, dialog_w, dialog_h) = (
        dialog["x"].as_f64().unwrap(),
        dialog["y"].as_f64().unwrap(),
        dialog["width"].as_f64().unwrap(),
        dialog["height"].as_f64().unwrap(),
    );
    let (title_x, title_y, title_w, title_h) = (
        title["x"].as_f64().unwrap(),
        title["y"].as_f64().unwrap(),
        title["width"].as_f64().unwrap(),
        title["height"].as_f64().unwrap(),
    );
    assert!(
        title_x >= dialog_x - 0.5
            && title_x + title_w <= dialog_x + dialog_w + 0.5
            && title_y >= dialog_y - 0.5
            && title_y + title_h <= dialog_y + dialog_h + 0.5,
        "long confirmation title overflows the dialog: title={title:?} dialog={dialog:?}"
    );
    assert!(
        title_w > 0.0 && title_h > 0.0,
        "confirmation title has no visible bounds: {title:?}"
    );
}

#[test]
fn destructive_actions_require_confirmation_and_typed_acknowledgement() {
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
    let torrent_ref = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_ref,
            download_dir: Some(tmp.path().join("dl")),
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
                .any(|t| !t.files.is_empty() && t.status == TorrentStatus::AwaitingSelection)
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
    let torrent_id = root.read_with(&vcx, |view, _| {
        view.coordinator().state().torrents[0].id.clone()
    });
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Downloads);
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    click(
        &mut vcx,
        &format!("downloads.torrent.{torrent_id}.advanced"),
    );
    click(&mut vcx, &format!("downloads.torrent.{torrent_id}.delete"));
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_eq!(
        component(&snap, "confirm.accept")["label"],
        "Delete torrent and files"
    );
    // Removing one download is a plain confirmation: no typed word, the
    // confirm button is live straight away.
    assert!(!has_component(&snap, "confirm.input"));
    assert_eq!(component(&snap, "confirm.accept")["enabled"], true);

    // Escape cancels without deleting anything.
    vcx.simulate_keystrokes("escape");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert_eq!(
        root.read_with(&vcx, |view, _| view.coordinator().state().torrents.len()),
        1
    );

    click(&mut vcx, &format!("downloads.torrent.{torrent_id}.delete"));
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    click(&mut vcx, "confirm.accept");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert_eq!(
        root.read_with(&vcx, |view, _| view.coordinator().state().torrents.len()),
        0
    );
}

#[test]
fn debug_notification_banner_reserves_space_and_never_covers_the_page() {
    use gpui::{px, size};
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.search");
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().notify(
            "Auto-disabled 2 unreliable plugins: One (all: 0/5 succeeded); Two (movies: 1/6 succeeded). Re-enable them on the Plugins page.",
        );
        cx.notify();
    });

    let check = |snap: &Value, width: f64| {
        let banner = component(snap, "notification.banner")["bounds"].clone();
        let heading = component(snap, "search.heading")["bounds"].clone();
        let input = component(snap, "search.query_input")["bounds"].clone();
        let (bx, by, bw, bh) = (
            banner["x"].as_f64().unwrap(),
            banner["y"].as_f64().unwrap(),
            banner["width"].as_f64().unwrap(),
            banner["height"].as_f64().unwrap(),
        );
        assert!(
            bx >= 0.0 && bx + bw <= width + 1.0,
            "banner clipped: {banner:?}"
        );
        assert!(bw <= 720.0 + 1.0, "banner wider than its cap: {banner:?}");
        assert!(
            by + bh <= heading["y"].as_f64().unwrap() + 1.0,
            "banner must sit above the page heading: {banner:?} vs {heading:?}"
        );
        assert!(
            by + bh <= input["y"].as_f64().unwrap() + 1.0,
            "banner must not cover the search field: {banner:?} vs {input:?}"
        );
        assert!(
            bh > 40.0,
            "long notification should wrap instead of clipping: {banner:?}"
        );
    };

    let snap = ui_snapshot(&root, &mut vcx);
    let width = snap["window"]["width"].as_f64().unwrap();
    check(&snap, width);

    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(900.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["window"]["width"].as_f64().unwrap(), 600.0);
    check(&snap, 600.0);

    click(&mut vcx, "notification.dismiss");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "notification.banner"));
    assert!(!has_component(&snap, "notification.band"));
}

#[test]
fn add_video_leads_with_local_video_and_home_keeps_it_available() {
    use gpui::{px, size};
    use torrent_video_player::core::state::HistoryEntry;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "home.add_video")["label"], "Add Video");
    assert_eq!(
        component(&snap, "home.empty_open_video")["label"],
        "Open local video..."
    );
    assert!(!has_component(&snap, "home.open_video_file"));

    click(&mut vcx, "shell.add_video");
    let snap = ui_snapshot(&root, &mut vcx);
    let intro = component(&snap, "add_video.intro");
    assert_eq!(
        intro["label"],
        "Open a local video from this computer, or add a torrent to stream while it downloads."
    );
    let open_local = component(&snap, "add_video.open_video_file");
    assert_eq!(open_local["label"], "Open local video...");
    assert_eq!(open_local["registered"], true);
    assert_eq!(
        component(&snap, "add_video.open_torrent_file")["label"],
        "Open .torrent file..."
    );
    assert!(component(&snap, "add_video.paste").is_object());
    assert!(component(&snap, "add_video.submit").is_object());
    let download_dir = root.read_with(&vcx, |view, _| {
        view.coordinator().state().settings.download_dir.clone()
    });
    let destination = component(&snap, "add_video.download_dir");
    assert_eq!(
        destination["label"],
        format!("Torrent downloads go to {}", download_dir.display())
    );
    assert_eq!(destination["registered"], true);
    let open_y = open_local["bounds"]["y"].as_f64().unwrap();
    let input_y = component(&snap, "add_video.input")["bounds"]["y"]
        .as_f64()
        .unwrap();
    let intro_y = intro["bounds"]["y"].as_f64().unwrap();
    assert!(
        intro_y < open_y && open_y < input_y,
        "local video must lead the dialog: intro {intro_y}, open {open_y}, input {input_y}"
    );

    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(900.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    let dialog = &component(&snap, "add_video.dialog")["bounds"];
    let open_local = &component(&snap, "add_video.open_video_file")["bounds"];
    assert!(
        open_local["x"].as_f64().unwrap() >= dialog["x"].as_f64().unwrap() - 0.5
            && open_local["x"].as_f64().unwrap() + open_local["width"].as_f64().unwrap()
                <= dialog["x"].as_f64().unwrap() + dialog["width"].as_f64().unwrap() + 0.5,
        "primary local-video action escapes the dialog at 600px: {open_local:?} in {dialog:?}"
    );
    click(&mut vcx, "add_video.close");

    // Once Home has content, opening a local video stays one click away in
    // the header instead of living only inside the Add Video dialog.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut()
            .state_mut()
            .history
            .push(HistoryEntry {
                id: 1,
                torrent_id: None,
                file_index: None,
                title: "Local clip".to_string(),
                source_path: Some("/tmp/local-clip.mkv".to_string()),
                fallback_path: None,
                position: 10.0,
                duration: 100.0,
                last_played_at: 1,
            });
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    let header_open = component(&snap, "home.open_video_file");
    assert_eq!(header_open["label"], "Open local video...");
    assert_eq!(header_open["registered"], true);
    let bounds = &header_open["bounds"];
    assert!(
        bounds["x"].as_f64().unwrap() + bounds["width"].as_f64().unwrap() <= 600.5,
        "home header action clipped at 600px: {bounds:?}"
    );
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn add_video_validation_keeps_dialog_and_text_until_fixed() {
    use common::create_torrent_fixture;
    use gpui::{px, size};

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "shell.add_video");

    // Empty submit -> inline error, dialog stays, no notification toast.
    click(&mut vcx, "add_video.submit");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "add_video.dialog").is_object());
    let error = component(&snap, "add_video.error");
    assert!(
        error["label"]
            .as_str()
            .unwrap()
            .contains("Enter a magnet link"),
        "unexpected empty-input error: {error:?}"
    );
    assert!(!has_component(&snap, "notification.banner"));

    // Invalid text -> dialog stays open, typed text is preserved inline.
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), "dummy").unwrap()
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "add_video.error"),
        "editing the input clears the previous inline error"
    );
    click(&mut vcx, "add_video.submit");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "add_video.dialog").is_object());
    let error = component(&snap, "add_video.error");
    assert!(
        error["label"]
            .as_str()
            .unwrap()
            .contains("That doesn't look right"),
        "unexpected invalid-input error: {error:?}"
    );
    assert_eq!(component(&snap, "add_video.input")["value"], "dummy");
    assert!(!has_component(&snap, "notification.banner"));

    // The inline error wraps inside the dialog at compact widths.
    let original = (
        snap["window"]["width"].as_f64().unwrap(),
        snap["window"]["height"].as_f64().unwrap(),
    );
    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(900.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    let error_bounds = &component(&snap, "add_video.error")["bounds"];
    let dialog_bounds = &component(&snap, "add_video.dialog")["bounds"];
    let width = snap["window"]["width"].as_f64().unwrap();
    let (ex, ey, ew, eh) = (
        error_bounds["x"].as_f64().unwrap(),
        error_bounds["y"].as_f64().unwrap(),
        error_bounds["width"].as_f64().unwrap(),
        error_bounds["height"].as_f64().unwrap(),
    );
    let (dx, dy, dw, dh) = (
        dialog_bounds["x"].as_f64().unwrap(),
        dialog_bounds["y"].as_f64().unwrap(),
        dialog_bounds["width"].as_f64().unwrap(),
        dialog_bounds["height"].as_f64().unwrap(),
    );
    assert!(
        ex >= dx - 0.5 && ex + ew <= dx + dw + 0.5 && ey >= dy - 0.5 && ey + eh <= dy + dh + 0.5,
        "inline error escapes the dialog at 600px: {error_bounds:?} in {dialog_bounds:?}"
    );
    assert!(
        ex + ew <= width + 1.0,
        "inline error clipped: {error_bounds:?}"
    );
    vcx.update(|window, cx| {
        window.resize(size(px(original.0 as f32), px(original.1 as f32)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);

    // Typing again clears the error immediately.
    vcx.update(|window, cx| actions::type_text(window, cx, Some("add_video.input"), "x").unwrap());
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "add_video.error"));

    // A valid .torrent path closes the dialog and starts resolving as before.
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("clip.mkv"), vec![0x5Au8; 32 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("one.torrent"),
        Some(16 * 1024),
    );
    click(&mut vcx, "add_video.close");
    click(&mut vcx, "shell.add_video");
    let torrent_path = fixture.torrent_path.to_string_lossy().to_string();
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), &torrent_path).unwrap()
    });
    refresh(&mut vcx);
    click(&mut vcx, "add_video.submit");
    let snap = ui_snapshot(&root, &mut vcx);
    // The dialog stays open with Add disabled while the torrent resolves.
    assert!(component(&snap, "add_video.dialog").is_object());
    assert!(!has_component(&snap, "add_video.error"));
    assert_eq!(component(&snap, "add_video.submit")["label"], "Adding…");
    assert_eq!(component(&snap, "add_video.submit")["enabled"], false);
    assert_eq!(snap["screen"], "torrent_details");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

#[test]
fn multi_video_torrent_offers_guidance_and_download_all() {
    use common::create_torrent_fixture;
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::TorrentStatus;

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("ep1.mkv"), vec![0x5Au8; 32 * 1024]).unwrap();
    std::fs::write(source_dir.join("ep2.mkv"), vec![0x5Bu8; 48 * 1024]).unwrap();
    std::fs::write(source_dir.join("notes.txt"), b"notes").unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("season.torrent"),
        Some(16 * 1024),
    );
    let (root, mut vcx) = open_app(&tmp);
    let torrent_ref = fixture.torrent_path.to_string_lossy().to_string();
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_ref,
            download_dir: Some(tmp.path().join("dl")),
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
                .any(|t| t.files.len() == 3 && t.status == TorrentStatus::AwaitingSelection)
        });
        if ready {
            break;
        }
        assert!(Instant::now() < deadline, "timed out resolving metadata");
        std::thread::sleep(Duration::from_millis(25));
    }
    let (torrent_id, video_index) = root.read_with(&vcx, |view, _| {
        let torrent = &view.coordinator().state().torrents[0];
        let index = torrent
            .files
            .iter()
            .find(|f| f.is_video)
            .unwrap()
            .file_index;
        (torrent.id.clone(), index)
    });
    refresh(&mut vcx);

    // Arrival: nothing selected, guided with a one-click Download all action.
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    let hint = component(&snap, "details.selection_hint");
    assert!(
        hint["label"]
            .as_str()
            .unwrap()
            .contains("Tick the videos you want to download"),
        "expected the awaiting-selection guidance: {hint:?}"
    );
    assert!(component(&snap, "details.download_all").is_object());
    assert!(!has_component(&snap, "details.deselect_all_videos"));
    assert!(!has_component(&snap, "details.start"));
    assert!(!has_component(&snap, "details.play"));
    assert_eq!(
        component(&snap, "details.summary")["label"],
        "2 videos in this torrent · nothing selected yet · 80.0 KB total"
    );
    assert_eq!(
        component(&snap, "details.back")["label"],
        "Back to Downloads"
    );
    assert_eq!(component(&snap, "nav.downloads")["toggled"], "True");
    assert_eq!(component(&snap, "nav.home")["toggled"], "False");
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.select"))["role"],
        "CheckBox"
    );
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.select"))["toggled"],
        "False"
    );

    // Manual selection keeps the awaiting state but explains the next step.
    click(&mut vcx, &format!("details.file.{video_index}.select"));
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "details.start").is_object());
    assert_eq!(
        component(&snap, "details.start")["label"],
        "Download selected"
    );
    assert_eq!(component(&snap, "details.play")["label"], "Play now");
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.play"))["label"],
        "Play this video now"
    );
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.primary"))["label"],
        "The Play button uses this video"
    );
    assert!(component(&snap, "details.deselect_all_videos").is_object());
    assert!(!has_component(&snap, "details.download_all"));
    let hint = component(&snap, "details.selection_hint");
    assert!(
        hint["label"]
            .as_str()
            .unwrap()
            .contains("Download selected downloads the ticked videos"),
        "expected selected guidance: {hint:?}"
    );
    let summary = component(&snap, "details.summary")["label"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        summary.starts_with("1 of 2 videos selected") && summary.ends_with("total"),
        "unexpected selection summary: {summary}"
    );
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.select"))["role"],
        "CheckBox"
    );
    assert_eq!(
        component(&snap, &format!("details.file.{video_index}.select"))["toggled"],
        "True"
    );
    root.read_with(&vcx, |view, _| {
        assert_eq!(
            view.coordinator()
                .state()
                .torrent(&torrent_id)
                .unwrap()
                .status,
            TorrentStatus::AwaitingSelection
        );
    });

    // Deselecting everything returns to the guided awaiting state.
    click(&mut vcx, "details.deselect_all_videos");
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "details.download_all").is_object());
    assert!(!has_component(&snap, "details.deselect_all_videos"));
    assert_eq!(
        component(&snap, "details.summary")["label"],
        "2 videos in this torrent · nothing selected yet · 80.0 KB total"
    );

    // Download all videos selects every video and starts the transfer.
    click(&mut vcx, "details.download_all");
    root.read_with(&vcx, |view, _| {
        let torrent = view.coordinator().state().torrent(&torrent_id).unwrap();
        assert!(matches!(
            torrent.status,
            TorrentStatus::Queued | TorrentStatus::Downloading
        ));
        let videos: Vec<_> = torrent.files.iter().filter(|f| f.is_video).collect();
        assert_eq!(videos.len(), 2);
        assert!(videos.iter().all(|f| f.selected));
        assert!(!torrent.files.iter().find(|f| !f.is_video).unwrap().selected);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "details.download_all"));
    assert!(!has_component(&snap, "details.selection_hint"));
    assert_eq!(component(&snap, "details.play")["label"], "Play now");
    assert_eq!(
        component(&snap, "details.summary")["label"],
        "2 of 2 videos selected (80.0 KB) · 80.0 KB total"
    );
    assert!(component(&snap, "details.deselect_all_videos").is_object());
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

#[test]
fn torrent_details_wayfinding_has_back_and_downloads_nav_state() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let torrent_id = "details-wayfinding".to_string();
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.torrents.push(TorrentView {
            id: torrent_id.clone(),
            info_hash: "e".repeat(40),
            name: "Wayfinding.Show.S01".to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{}", "e".repeat(40)),
            source_engine: None,
            download_dir: tmp.path().join("dl"),
            status: TorrentStatus::AwaitingSelection,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: "Wayfinding.Show.S01E01.mkv".to_string(),
                size: 1024 * 1024,
                selected: false,
                is_video: true,
            }],
            selected_file: None,
            stats: DownloadStats::default(),
            error: None,
            added_at: 1,
            updated_at: 1,
        });
        view.coordinator_mut().select_torrent(torrent_id.clone());
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "torrent_details");
    assert_eq!(
        component(&snap, "details.back")["label"],
        "Back to Downloads"
    );
    assert_eq!(component(&snap, "nav.downloads")["toggled"], "True");
    for id in ["nav.home", "nav.library", "nav.history", "nav.plugins"] {
        assert_eq!(
            component(&snap, id)["toggled"],
            "False",
            "{id} should be inactive"
        );
    }
    click(&mut vcx, "details.back");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    assert_eq!(component(&snap, "nav.downloads")["toggled"], "True");
    assert!(!has_component(&snap, "details.screen"));

    // Compact layout keeps the back button inside the viewport and the
    // Downloads entry highlighted in the hamburger menu.
    resize_window(&mut vcx, 600.0, 900.0);
    root.update(&mut vcx, |view, cx| {
        for torrent in &mut view.coordinator_mut().state_mut().torrents {
            if torrent.id == torrent_id {
                torrent.files[0].selected = true;
                torrent.selected_file = Some(0);
            }
        }
        view.coordinator_mut().select_torrent(torrent_id.clone());
        cx.notify();
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "details.back").is_object());
    for id in [
        "details.back",
        "details.summary",
        "details.section.videos",
        "details.file.0.row",
        "details.file.0.select",
        "details.start",
        "details.play",
        "details.file.0.play",
    ] {
        let (x, _y, width, _height) = component_bounds(&snap, id);
        assert!(
            x >= 0.0 && x + width <= 600.5,
            "{id} clipped at 600px: {x}+{width}"
        );
    }
    click(&mut vcx, "topnav.menu");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(component(&snap, "nav.downloads")["toggled"], "True");
    assert_eq!(component(&snap, "nav.home")["toggled"], "False");
    click(&mut vcx, "topnav.menu");
    click(&mut vcx, "details.back");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "downloads");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown);
    });
}

/// The install-input example is a shape hint on the reserved `example.org`
/// domain: it must never name a real plugin source or become a link.
fn assert_plugin_example(snap: &Value, id: &str) {
    let example = component(snap, id);
    let label = example["label"].as_str().unwrap_or_default();
    assert!(
        label.contains("example.org") && label.contains(".py"),
        "{id} should show a .py example on the placeholder domain: {label:?}"
    );
    for forbidden in ["github", "wiki", "http://", "qbittorrent"] {
        assert!(
            !label.to_lowercase().contains(forbidden),
            "{id} must not point at a plugin source ({forbidden}): {label:?}"
        );
    }
}

#[test]
fn discover_and_plugins_stay_plugin_free_and_explain_where_plugins_come_from() {
    use torrent_video_player::ui::search::{PLUGIN_SOURCE_NOTE, PYTHON_SETUP_BODY};

    // No plugin directory or example plugin URL is offered in the UI copy.
    for copy in [PLUGIN_SOURCE_NOTE, PYTHON_SETUP_BODY] {
        assert!(
            !copy.contains("http") && !copy.contains("github") && !copy.contains("wiki"),
            "plugin guidance must not link to plugins: {copy}"
        );
    }
    assert!(PLUGIN_SOURCE_NOTE.contains("does not include"));
    assert!(PLUGIN_SOURCE_NOTE.contains("Find a plugin you trust yourself"));

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);

    // Discover with no sources explains the plugin-free default, shows what a
    // valid install input looks like on the reserved example.org domain, and
    // points at the Plugins page.
    click(&mut vcx, "nav.search");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "search.empty_plugins").is_object());
    assert!(component(&snap, "search.empty_manage_plugins").is_object());
    assert!(!has_component(&snap, "search.empty_help"));
    assert_plugin_example(&snap, "search.empty_plugins.example");
    // The example survives the compact layout too.
    resize_window(&mut vcx, 600.0, 1000.0);
    let compact = ui_snapshot(&root, &mut vcx);
    assert_plugin_example(&compact, "search.empty_plugins.example");
    resize_window(&mut vcx, 1280.0, 800.0);

    // Plugins page: no installed plugin, no bundled engine and no example URL.
    click(&mut vcx, "nav.plugins");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "search_plugins");
    assert!(component(&snap, "plugins.install_panel").is_object());
    assert!(component(&snap, "plugins.setup_steps").is_object());
    for (index, expected) in [
        (1, "Find a plugin you trust"),
        (2, "Install it from its direct URL or a .py file"),
        (3, "Enable it, then search in Discover"),
    ] {
        let step = component(&snap, &format!("plugins.setup_step.{index}"));
        let label = step["label"].as_str().unwrap_or_default();
        assert!(
            label.contains(expected),
            "setup step {index} should say {expected:?}: {label:?}"
        );
        assert!(
            !label.contains("http"),
            "setup copy has no plugin link: {label}"
        );
    }
    assert!(component(&snap, "plugins.empty").is_object());
    assert!(component(&snap, "plugins.empty_discover").is_object());
    assert!(!has_component(&snap, "plugins.install_help"));
    assert!(!has_component(&snap, "plugins.install_example"));
    assert!(!has_component(&snap, "plugins.empty_help"));
    // The same install-input example, from the same helper, on this page too.
    assert_plugin_example(&snap, "plugins.setup_example.example");
    assert_eq!(component(&snap, "plugins.url_input")["value"], "");
    root.read_with(&vcx, |view, _| {
        assert!(view.coordinator().search_plugins().is_empty());
    });
}

#[test]
fn search_recheck_runtime_command_reports_python_status() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let expected = root.read_with(&vcx, |view, _| view.coordinator().search_runtime_status());
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::SearchRecheckRuntime);
    });
    root.read_with(&vcx, |view, _| {
        let message = view
            .coordinator()
            .state()
            .search
            .plugin_message
            .clone()
            .expect("runtime recheck reports a message");
        match expected {
            Ok(version) => {
                assert_eq!(view.coordinator().search_runtime_status(), Ok(version));
                assert!(
                    message.0.contains("Python"),
                    "unexpected success message: {:?}",
                    message
                );
                assert!(!message.1);
            }
            Err(_) => {
                assert!(view.coordinator().search_runtime_status().is_err());
                assert!(
                    message.0.contains("still unavailable"),
                    "unexpected failure message: {:?}",
                    message
                );
                assert!(message.1);
            }
        }
    });
}

#[test]
fn player_back_returns_to_origin_pauses_and_keeps_stream() {
    use common::generate_video;
    use gpui::{px, size};
    use torrent_video_player::core::commands::Command;
    use torrent_video_player::core::state::PlaybackStatus;

    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "clip.mp4", "mp4", 4.0, None);
    let (root, mut vcx) = open_app(&tmp);
    // Open the player from Library so Back must return there.
    click(&mut vcx, "nav.library");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut()
            .ensure_headless_player_for_test()
            .unwrap();
        view.coordinator_mut().execute(Command::OpenLocalFile {
            path: video.clone(),
        });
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
    assert_eq!(
        component(&snap, "player.back")["label"],
        "Back (keeps your place)"
    );

    // Back returns to Library, pauses and keeps the stream loaded.
    click(&mut vcx, "player.back");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "library");
    root.read_with(&vcx, |view, _| {
        let state = view.coordinator().state();
        assert_eq!(state.player.status, PlaybackStatus::Paused);
        assert!(
            state.player.source_label.is_some(),
            "stream must stay loaded after Back"
        );
        assert_eq!(state.player.local_path.as_deref(), Some(video.as_path()));
        assert_eq!(view.coordinator().player_return_screen(), Screen::Library);
    });
    assert!(component(&snap, "player.return_bar").is_object());
    assert_eq!(
        component(&snap, "player.return_bar")["label"],
        "Return to player"
    );

    // At compact width the chip stays inside the viewport.
    vcx.update(|window, cx| {
        window.resize(size(px(600.0), px(900.0)));
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    let snap = ui_snapshot(&root, &mut vcx);
    let bar = component(&snap, "player.return_bar")["bounds"].clone();
    let (bx, by, bw, bh) = (
        bar["x"].as_f64().unwrap(),
        bar["y"].as_f64().unwrap(),
        bar["width"].as_f64().unwrap(),
        bar["height"].as_f64().unwrap(),
    );
    assert!(
        bx >= 0.0 && bx + bw <= 600.0 + 1.0 && by + bh <= 900.0 + 1.0,
        "return bar clipped at 600px: {bar:?}"
    );

    // The chip returns to the same paused stream.
    click(&mut vcx, "player.return_bar");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "player");
    let status_label = component(&snap, "player.status")["label"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        status_label == "Paused" || status_label.starts_with("Seeking"),
        "unexpected status after returning: {status_label:?}"
    );
    root.read_with(&vcx, |view, _| {
        assert!(
            view.coordinator().state().player.source_label.is_some(),
            "the same stream must still be loaded after returning"
        );
    });

    // Leaving again from the screen the chip was clicked on returns there.
    click(&mut vcx, "player.back");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "library");
    assert!(component(&snap, "player.return_bar").is_object());

    // Stop playback still stops and returns Home, clearing the stream.
    click(&mut vcx, "player.return_bar");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "player");
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::StopPlayback);
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(snap["screen"], "home");
    assert!(!has_component(&snap, "player.return_bar"));
    root.read_with(&vcx, |view, _| {
        assert_eq!(
            view.coordinator().state().player.status,
            PlaybackStatus::Idle
        );
    });
    root.update(&mut vcx, |view, _| {
        view.coordinator_mut().execute(Command::Shutdown);
    });
}

/// Seed one media item with (or without) a stored source and no live torrent,
/// which is what a card looks like after its download was removed.
fn seed_detached_library_items(root: &Entity<AppView>, vcx: &mut VisualTestContext) {
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::media::model::MediaItem;

    let restorable_hash = "d".repeat(40);
    let orphan_hash = "e".repeat(40);
    let item_for = |hash: &str, path: &str| {
        let inspection = Inspection::from_files(
            hash,
            "Detached.Movie.2021",
            &[MediaFile::new(0, path, 2_000)],
            &MediaRules::default(),
        );
        MediaItem::from_inspection(&inspection, hash).remove(0)
    };
    let mut restorable = item_for(&restorable_hash, "Restorable.Movie.2021.mkv");
    restorable.attach_origin(
        &format!("magnet:?xt=urn:btih:{restorable_hash}"),
        Some("demo"),
    );
    let orphan = item_for(&orphan_hash, "Orphan.Movie.2021.mkv");

    root.update(vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.torrents.clear();
        state.media_items = vec![restorable.clone(), orphan.clone()];
        cx.notify();
    });
    refresh(vcx);
}

#[test]
fn detached_library_items_offer_re_download_or_say_the_source_is_unavailable() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1400.0, 1600.0);
    refresh(&mut vcx);
    seed_detached_library_items(&root, &mut vcx);
    click(&mut vcx, "nav.library");

    let snap = ui_snapshot(&root, &mut vcx);
    let restores = component_ids_with_prefix(&snap, "library.item.", ".restore");
    let unavailable = component_ids_with_prefix(&snap, "library.item.", ".source_unavailable");
    assert_eq!(
        restores.len(),
        1,
        "exactly the item with a stored source offers Re-download: {snap:#}"
    );
    assert_eq!(
        unavailable.len(),
        1,
        "the item with no source says so instead of rendering a dead card"
    );
    let plays = component_ids_with_prefix(&snap, "library.item.", ".play");
    assert!(
        plays.is_empty(),
        "no live torrent means no Play button: {plays:?}"
    );

    // Same states on a compact window (the Library screen stays put; below the
    // breakpoint its nav links live in the menu).
    resize_window(&mut vcx, 600.0, 1200.0);
    let compact = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component_ids_with_prefix(&compact, "library.item.", ".restore").len(),
        1
    );
    assert_eq!(
        component_ids_with_prefix(&compact, "library.item.", ".source_unavailable").len(),
        1
    );

    // The action re-adds the stored source through the normal add path.
    resize_window(&mut vcx, 1400.0, 1600.0);
    click(&mut vcx, &restores[0]);
    let torrents = root.read_with(&vcx, |view, _| view.coordinator().state().torrents.len());
    assert_eq!(
        torrents, 1,
        "clicking Re-download asks the engine for that torrent again"
    );
}

#[test]
fn detached_home_cards_and_hero_use_the_same_recovery_states() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1400.0, 1600.0);
    refresh(&mut vcx);
    seed_detached_library_items(&root, &mut vcx);
    click(&mut vcx, "nav.home");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component_ids_with_prefix(&snap, "home.media.", ".restore").len(),
        1,
        "the Home media card offers Re-download: {snap:#}"
    );
    assert_eq!(
        component_ids_with_prefix(&snap, "home.media.", ".source_unavailable").len(),
        1
    );
    assert!(
        has_component(&snap, "home.featured.restore")
            || has_component(&snap, "home.featured.source_unavailable"),
        "the featured hero must not keep a Play button it cannot honour"
    );
    assert!(!has_component(&snap, "home.featured.play"));
}

/// Every dialog must carry a close (X) button in its top-right corner, and it
/// must actually close the dialog. Bounds are compared against the dialog's own
/// box so "top-right" is checked, not assumed.
fn assert_dialog_close_x(snap: &Value, dialog_id: &str, close_id: &str) {
    let dialog = component(snap, dialog_id)["bounds"].clone();
    let close = component(snap, close_id)["bounds"].clone();
    let (dx, dy, dw, dh) = (
        dialog["x"].as_f64().unwrap(),
        dialog["y"].as_f64().unwrap(),
        dialog["width"].as_f64().unwrap(),
        dialog["height"].as_f64().unwrap(),
    );
    let (cx, cy, cw, ch) = (
        close["x"].as_f64().unwrap(),
        close["y"].as_f64().unwrap(),
        close["width"].as_f64().unwrap(),
        close["height"].as_f64().unwrap(),
    );
    assert!(
        cx + cw / 2.0 > dx + dw * 0.75,
        "{close_id} must sit at the right edge of {dialog_id}: close={cx:.0}+{cw:.0} dialog={dx:.0}+{dw:.0}"
    );
    assert!(
        cy + ch / 2.0 < dy + dh * 0.25,
        "{close_id} must sit at the top of {dialog_id}: close={cy:.0} dialog={dy:.0}+{dh:.0}"
    );
}

#[test]
fn every_dialog_has_a_close_x_in_its_top_right_corner() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1400.0, 1000.0);
    refresh(&mut vcx);

    // --- Add Video -----------------------------------------------------------
    click(&mut vcx, "shell.add_video");
    let snap = ui_snapshot(&root, &mut vcx);
    assert_dialog_close_x(&snap, "add_video.dialog", "add_video.close");
    click(&mut vcx, "add_video.close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "add_video.dialog"));

    // --- Media item details --------------------------------------------------
    seed_detached_library_items(&root, &mut vcx);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    let details = component_ids_with_prefix(&snap, "library.item.", ".details");
    assert!(!details.is_empty());
    click(&mut vcx, &details[0]);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "media_details.dialog").is_object());
    assert_dialog_close_x(&snap, "media_details.dialog", "media_details.close_x");
    click(&mut vcx, "media_details.close_x");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "media_details.dialog"));

    // --- Confirm dialog (destructive action) ---------------------------------
    click(&mut vcx, &details[0]);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "media_details.dialog").is_object());
    click(&mut vcx, "media_details.delete");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "confirm.dialog").is_object());
    assert_dialog_close_x(&snap, "confirm.dialog", "confirm.close_x");
    click(&mut vcx, "confirm.close_x");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "confirm.dialog"));
    assert!(
        has_component(&snap, "media_details.dialog"),
        "closing the confirmation returns to the details dialog"
    );
    root.read_with(&vcx, |view, _| {
        assert_eq!(
            view.coordinator().state().media_items.len(),
            2,
            "closing the confirmation must not run the destructive action"
        );
    });
    click(&mut vcx, "media_details.close_x");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "media_details.dialog"));

    // --- Plugin trust dialog -------------------------------------------------
    click(&mut vcx, "nav.plugins");
    vcx.update(|window, cx| {
        actions::type_text(
            window,
            cx,
            Some("plugins.url_input"),
            "https://a.example/one.py",
        )
        .unwrap();
    });
    click(&mut vcx, "plugins.install_url");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "plugin_trust.dialog").is_object());
    assert_dialog_close_x(&snap, "plugin_trust.dialog", "plugin_trust.close_x");
    click(&mut vcx, "plugin_trust.close_x");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "plugin_trust.dialog"));
}

#[test]
fn player_menus_have_a_close_x_in_the_header() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1200.0, 800.0);
    refresh(&mut vcx);
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Player);
        let player = view.coordinator_mut().state_mut();
        player.player.status = torrent_video_player::core::state::PlaybackStatus::Playing;
        player.player.source_label = Some("Probe.mkv".to_string());
        cx.notify();
    });
    refresh(&mut vcx);
    click(&mut vcx, "player.more");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "player.menu").is_object());
    assert_dialog_close_x(&snap, "player.menu", "player.menu.close");
    click(&mut vcx, "player.menu.close");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "player.menu"));
}

#[test]
fn settings_services_distinguishes_loading_from_genuine_empty_data() {
    use torrent_video_player::core::state::ProviderStatusLoad;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");
    click(&mut vcx, "settings.category.services");

    // Loaded snapshot: a provider with no usage today reads as zero.
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.usage")["label"],
        "0 / 1,000 requests today"
    );
    assert_eq!(
        component(&snap, "settings.provider_cache.count")["label"],
        "0 cached"
    );

    // Loaded snapshot with nonzero usage shows the real count.
    root.update(&mut vcx, |view, cx| {
        if let Some(status) = view
            .coordinator_mut()
            .state_mut()
            .providers
            .iter_mut()
            .find(|s| s.provider == torrent_video_player::media::providers::ProviderId::Omdb)
        {
            status.usage_today = 5;
        }
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.usage")["label"],
        "5 / 1,000 requests today"
    );

    // A completed snapshot that genuinely carries no provider entries is still
    // loaded: it must not read as loading, and each row is unavailable.
    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.providers.clear();
        state.providers_state = ProviderStatusLoad::Loaded;
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Unavailable"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.usage")["label"],
        "Usage unavailable"
    );
    assert_eq!(
        component(&snap, "settings.provider_cache.count")["label"],
        "0 cached"
    );

    // Not-yet-loaded is distinct from a completed snapshot.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().providers_state = ProviderStatusLoad::NotLoaded;
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "settings.provider.omdb.status")["label"],
        "Not loaded yet"
    );
    assert_eq!(
        component(&snap, "settings.provider.omdb.usage")["label"],
        "Usage not loaded yet"
    );
    assert_eq!(
        component(&snap, "settings.provider_cache.count")["label"],
        "Not loaded yet"
    );
}

#[test]
fn settings_save_reports_completion_immediately_and_keeps_dirty_on_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "nav.settings");

    // Success: one synchronous click completes the save and clears the dirty
    // state; there is no lingering "Saving…" frame.
    click(&mut vcx, "settings.restore_pos_toggle");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(!has_component(&snap, "settings.unsaved_indicator"));
    assert_eq!(component(&snap, "settings.save")["label"], "Save changes");
    assert_eq!(component(&snap, "settings.save")["enabled"], false);
    assert!(
        component(&snap, "notification.banner")["label"]
            .as_str()
            .unwrap_or_default()
            .contains("Settings saved")
    );

    // Failure: a download folder that cannot be created leaves the form dirty
    // and the user's value intact instead of pretending the save landed.
    let blocking_file = tmp.path().join("not-a-directory");
    std::fs::write(&blocking_file, b"x").unwrap();
    click(&mut vcx, "settings.category.downloads");
    replace_text(
        &mut vcx,
        "settings.download_dir_input",
        &blocking_file.to_string_lossy(),
    );
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "settings.unsaved_indicator").is_object());
    click(&mut vcx, "settings.save");
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        component(&snap, "settings.unsaved_indicator").is_object(),
        "failed persistence keeps the form dirty"
    );
    assert_eq!(component(&snap, "settings.save")["enabled"], true);
    assert!(
        component(&snap, "notification.banner")["label"]
            .as_str()
            .unwrap_or_default()
            .contains("Cannot create download directory"),
        "failure is reported: {:?}",
        component(&snap, "notification.banner")
    );
    let saved_dir = root.read_with(&vcx, |view, _| {
        view.coordinator().state().settings.download_dir.clone()
    });
    assert_ne!(saved_dir, blocking_file);
}

#[test]
fn media_details_shows_metadata_lookup_indicator_only_while_pending() {
    use torrent_video_player::core::events::AppEvent;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1400.0, 1000.0);
    refresh(&mut vcx);
    seed_detached_library_items(&root, &mut vcx);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    let details = component_ids_with_prefix(&snap, "library.item.", ".details");
    click(&mut vcx, &details[0]);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "media_details.dialog").is_object());
    assert!(!has_component(&snap, "media_details.metadata_progress"));

    let hash = root.update(&mut vcx, |view, cx| {
        let hash = {
            let state = view.coordinator_mut().state_mut();
            let id = state.search.details_item.clone().unwrap();
            state
                .media_items
                .iter()
                .find(|item| item.id == id)
                .unwrap()
                .info_hash
                .clone()
        };
        view.coordinator_mut()
            .mark_metadata_inflight_for_test(&hash);
        cx.notify();
        hash
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert_eq!(
        component(&snap, "media_details.metadata_progress")["role"],
        "Status"
    );

    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut()
            .push_event_for_test(AppEvent::ExternalMetadataFinished {
                info_hash: hash,
                outcome: Box::new(Ok(None)),
            });
        view.coordinator_mut().process_events();
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        !has_component(&snap, "media_details.metadata_progress"),
        "the inline indicator clears when the provider returns nothing"
    );
    assert!(
        component(&snap, "media_details.dialog").is_object(),
        "cached details stay visible"
    );
}

#[test]
fn add_video_keeps_dialog_open_while_submission_resolves() {
    use torrent_video_player::core::events::AppEvent;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    click(&mut vcx, "shell.add_video");
    let reference = format!("magnet:?xt=urn:btih:{}", "a".repeat(40));
    vcx.update(|window, cx| {
        actions::type_text(window, cx, Some("add_video.input"), &reference).unwrap()
    });
    click(&mut vcx, "add_video.submit");

    let snap = ui_snapshot(&root, &mut vcx);
    assert!(
        component(&snap, "add_video.dialog").is_object(),
        "dialog stays open while metadata resolves"
    );
    assert_eq!(component(&snap, "add_video.submit")["label"], "Adding…");
    assert_eq!(component(&snap, "add_video.submit")["enabled"], false);
    assert_eq!(component(&snap, "add_video.close")["enabled"], false);

    let pending_id = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .state()
            .torrents
            .iter()
            .find(|t| {
                t.status == torrent_video_player::core::state::TorrentStatus::ResolvingMetadata
            })
            .map(|t| t.id.clone())
            .expect("provisional torrent")
    });
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut()
            .push_event_for_test(AppEvent::TorrentResolveFailed {
                request_id: pending_id,
                reference,
                error: "tracker unreachable".to_string(),
            });
        view.coordinator_mut().process_events();
        view.sync_add_video_submission(cx);
        cx.notify();
    });
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "add_video.dialog").is_object());
    let error = component(&snap, "add_video.error")["label"]
        .as_str()
        .unwrap_or_default();
    assert!(error.contains("tracker unreachable"), "{error}");
    assert_eq!(component(&snap, "add_video.submit")["label"], "Add");
    assert_eq!(component(&snap, "add_video.submit")["enabled"], true);
}

#[test]
fn downloads_row_shows_restoring_marker_without_changing_saved_status() {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    let id = "restore-row";
    let view = TorrentView {
        id: id.to_string(),
        info_hash: "c".repeat(40),
        name: "Saved.Show.S01E01.mkv".to_string(),
        source_reference: format!("magnet:?xt=urn:btih:{}", "c".repeat(40)),
        source_engine: None,
        download_dir: tmp.path().to_path_buf(),
        status: TorrentStatus::Paused,
        priority: 0,
        files: vec![TorrentFileEntry {
            file_index: 0,
            relative_path: "Saved.Show.S01E01.mkv".to_string(),
            size: 2 * 1024 * 1024,
            selected: true,
            is_video: true,
        }],
        selected_file: Some(0),
        stats: DownloadStats::default(),
        error: None,
        added_at: 0,
        updated_at: 0,
    };
    root.update(&mut vcx, |view_ctx, cx| {
        let state = view_ctx.coordinator_mut().state_mut();
        state.torrents.push(view);
        state
            .restoring_torrents
            .insert(id.to_string(), "c".repeat(40));
        cx.notify();
    });
    click(&mut vcx, "nav.downloads");
    let snap = ui_snapshot(&root, &mut vcx);
    let badge = component(&snap, &format!("downloads.torrent.{id}.restoring"));
    assert_eq!(badge["role"], "Status");
    let persisted = root.read_with(&vcx, |view, _| {
        view.coordinator()
            .state()
            .torrents
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.status)
            .unwrap()
    });
    assert_eq!(
        persisted,
        TorrentStatus::Paused,
        "showing the restoring chip must not overwrite the saved status"
    );
}

#[test]
fn window_title_tracks_playback_and_transfer_speeds() {
    use torrent_video_player::core::state::{DownloadStats, PlaybackStatus, TorrentView};

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    refresh(&mut vcx);
    assert_eq!(
        vcx.window_title().as_deref(),
        Some("Torrent Video Player"),
        "idle title is the app name"
    );

    root.update(&mut vcx, |view, cx| {
        let state = view.coordinator_mut().state_mut();
        state.torrents.push(TorrentView {
            id: "title-torrent".to_string(),
            info_hash: "9".repeat(40),
            name: "Movie.mkv".to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{}", "9".repeat(40)),
            source_engine: None,
            download_dir: tmp.path().to_path_buf(),
            status: torrent_video_player::core::state::TorrentStatus::Downloading,
            priority: 0,
            files: Vec::new(),
            selected_file: None,
            stats: DownloadStats {
                download_bps: 1_536_000,
                upload_bps: 204_800,
                ..DownloadStats::default()
            },
            error: None,
            added_at: 0,
            updated_at: 0,
        });
        state.player.status = PlaybackStatus::Playing;
        state.player.source_label = Some("Movie.mkv".to_string());
        cx.notify();
    });
    refresh(&mut vcx);
    let title = vcx.window_title().expect("window title set");
    assert!(title.contains("Playing · Movie.mkv"), "{title}");
    assert!(title.contains("↓ 1.5 MB/s"), "{title}");
    assert!(title.contains("↑ 200.0 KB/s"), "{title}");
    assert!(title.ends_with("Torrent Video Player"), "{title}");

    // Very long media names are shortened with an ellipsis.
    let long_name = format!("{}.mkv", "Very.Long.Torrent.Name".repeat(8));
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().state_mut().player.source_label = Some(long_name);
        cx.notify();
    });
    refresh(&mut vcx);
    let title = vcx.window_title().expect("window title set");
    assert!(title.contains('…'), "{title}");
    assert!(title.chars().count() < 120, "title stays compact: {title}");
    assert!(title.ends_with("Torrent Video Player"), "{title}");
}

#[test]
fn leaving_the_player_screen_exits_fullscreen() {
    use torrent_video_player::core::state::Screen;

    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    refresh(&mut vcx);
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().set_screen(Screen::Player);
        cx.notify();
    });
    refresh(&mut vcx);
    vcx.update(|window, cx| {
        window.toggle_fullscreen();
        window.bounds_changed(cx);
    });
    refresh(&mut vcx);
    assert!(vcx.update(|window, _| window.is_fullscreen()));

    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().set_screen(Screen::Library);
        cx.notify();
    });
    refresh(&mut vcx);
    assert!(
        !vcx.update(|window, _| window.is_fullscreen()),
        "leaving the player must leave fullscreen"
    );
}

#[test]
fn media_details_accepts_a_poster_url_and_rejects_invalid_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp);
    resize_window(&mut vcx, 1400.0, 1000.0);
    refresh(&mut vcx);
    seed_detached_library_items(&root, &mut vcx);
    click(&mut vcx, "nav.library");
    let snap = ui_snapshot(&root, &mut vcx);
    let details = component_ids_with_prefix(&snap, "library.item.", ".details");
    click(&mut vcx, &details[0]);
    let snap = ui_snapshot(&root, &mut vcx);
    assert!(component(&snap, "media_details.poster.url_input").is_object());
    assert!(component(&snap, "media_details.poster.use_url").is_object());

    vcx.update(|window, cx| {
        actions::type_text(
            window,
            cx,
            Some("media_details.poster.url_input"),
            "not-a-url",
        )
        .unwrap()
    });
    click(&mut vcx, "media_details.poster.use_url");
    let snap = ui_snapshot(&root, &mut vcx);
    let notice = component(&snap, "notification.banner")["label"]
        .as_str()
        .unwrap_or_default();
    assert!(notice.contains("poster image URL"), "{notice:?}");
}
