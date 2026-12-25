//! Development-only local debug bridge over a Unix domain socket.
//!
//! Socket I/O runs on background threads; validated requests are forwarded to
//! a GPUI foreground task so snapshots, actions and screenshots always touch
//! the UI on its own thread. The whole module is compiled only in debug
//! builds (`debug_assertions`).

// Imports used only by the Unix-socket transport live inside the `#[cfg(unix)]`
// functions below, so the top-level block is identical on every target and
// `cargo fmt --check` cannot disagree between Windows and Linux.
use crate::app::AppView;
use crate::core::errors::redact_sensitive;
use crate::debug::protocol::{BridgeCommand, BridgeError};
use crate::debug::{actions, screenshot, snapshot};
use crate::logging;
use gpui::{App, Context, Task, WeakEntity, Window};
use serde_json::{Value, json};
use std::path::PathBuf;

#[cfg(unix)]
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Whether the debug bridge should start in this debug build.
pub fn enabled() -> bool {
    std::env::var("TVP_DEBUG_BRIDGE")
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "off" | "no"
            )
        })
        .unwrap_or(true)
}

/// Resolve the socket path. Override with `TVP_DEBUG_SOCKET`.
pub fn socket_path() -> PathBuf {
    if let Ok(value) = std::env::var("TVP_DEBUG_SOCKET")
        && !value.trim().is_empty()
    {
        return PathBuf::from(value);
    }
    if let Some(runtime) = dirs::runtime_dir() {
        return runtime.join("torrent-video-player").join("debug.sock");
    }
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("torrent-video-player")
        .join("debug")
        .join("debug.sock")
}

#[cfg(unix)]
fn prepare_socket_path(path: &std::path::Path) -> Result<(), std::io::Error> {
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            let mut builder = std::fs::DirBuilder::new();
            builder.recursive(true).mode(0o700).create(parent)?;
        }
        // The socket directory must stay private to the current user.
        let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
    }
    if let Ok(metadata) = std::fs::symlink_metadata(path) {
        if metadata.file_type().is_socket() {
            let _ = std::fs::remove_file(path);
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("refusing to replace non-socket path {}", path.display()),
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn start_server() -> Result<
    (
        PathBuf,
        tokio::sync::mpsc::UnboundedReceiver<crate::debug::protocol::BridgeJob>,
    ),
    std::io::Error,
> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    use tokio::sync::mpsc::unbounded_channel;
    let path = socket_path();
    prepare_socket_path(&path)?;
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    let (tx, rx) = unbounded_channel::<crate::debug::protocol::BridgeJob>();
    std::thread::Builder::new()
        .name("tvp-debug-bridge".into())
        .spawn(move || accept_loop(listener, tx))?;
    Ok((path, rx))
}

#[cfg(unix)]
fn accept_loop(
    listener: std::os::unix::net::UnixListener,
    tx: tokio::sync::mpsc::UnboundedSender<crate::debug::protocol::BridgeJob>,
) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let tx = tx.clone();
                let _ = std::thread::Builder::new()
                    .name("tvp-debug-client".into())
                    .spawn(move || {
                        if let Err(error) = handle_connection(stream, tx) {
                            logging::log("debug", format!("bridge client ended: {error}"));
                        }
                    });
            }
            Err(error) => {
                logging::log("debug", format!("bridge accept failed: {error}"));
                break;
            }
        }
    }
}

#[cfg(unix)]
fn write_response(
    mut stream: &std::os::unix::net::UnixStream,
    response: &crate::debug::protocol::BridgeResponse,
) {
    use std::io::Write;
    if let Ok(line) = serde_json::to_string(response) {
        let _ = stream.write_all(line.as_bytes());
        let _ = stream.write_all(b"\n");
        let _ = stream.flush();
    }
}

#[cfg(unix)]
fn handle_connection(
    stream: std::os::unix::net::UnixStream,
    tx: tokio::sync::mpsc::UnboundedSender<crate::debug::protocol::BridgeJob>,
) -> std::io::Result<()> {
    use crate::debug::protocol::{BridgeJob, BridgeResponse, MAX_REQUEST_BYTES, parse_request};
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc::RecvTimeoutError;
    let reader_stream = stream.try_clone()?;
    let mut reader = BufReader::new(reader_stream);
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.len() > MAX_REQUEST_BYTES {
            write_response(
                &stream,
                &BridgeResponse::err(
                    Value::Null,
                    BridgeError::new(
                        "request_too_large",
                        format!("request exceeds {MAX_REQUEST_BYTES} bytes"),
                    ),
                ),
            );
            continue;
        }
        let (request_id, command) = match parse_request(trimmed) {
            Ok(parsed) => parsed,
            Err(error) => {
                write_response(&stream, &BridgeResponse::err(Value::Null, error));
                continue;
            }
        };
        let (responder, response_rx) = std::sync::mpsc::channel();
        if tx
            .send(BridgeJob {
                request_id,
                command,
                responder,
            })
            .is_err()
        {
            write_response(
                &stream,
                &BridgeResponse::err(
                    Value::Null,
                    BridgeError::new("bridge_unavailable", "UI event loop is not running"),
                ),
            );
            break;
        }
        match response_rx.recv_timeout(REQUEST_TIMEOUT) {
            Ok(response) => write_response(&stream, &response),
            Err(RecvTimeoutError::Timeout) => write_response(
                &stream,
                &BridgeResponse::err(
                    Value::Null,
                    BridgeError::new("timeout", "UI did not answer the request in time"),
                ),
            ),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

/// Start the bridge and return the GPUI task that services requests.
///
/// Returns `None` when disabled or when binding the socket fails; startup
/// failures are logged and never prevent the app from running.
pub fn start_bridge(window: &Window, cx: &Context<AppView>) -> Option<Task<()>> {
    if !enabled() {
        logging::log("debug", "debug bridge disabled by TVP_DEBUG_BRIDGE");
        return None;
    }
    #[cfg(not(unix))]
    {
        let _ = (window, cx);
        logging::log(
            "debug",
            "debug bridge transport is Unix-socket only in this build; skipping",
        );
        None
    }
    #[cfg(unix)]
    match start_server() {
        Ok((path, mut rx)) => {
            use crate::debug::protocol::{BridgeJob, BridgeResponse};
            logging::log(
                "debug",
                format!("debug bridge listening socket={}", path.display()),
            );
            Some(cx.spawn_in(window, async move |view, cx| {
                while let Some(job) = rx.recv().await {
                    let BridgeJob {
                        request_id,
                        command,
                        responder,
                    } = job;
                    let view = view.clone();
                    let response = match cx
                        .update(move |window, app| handle_request(view, window, app, command))
                    {
                        Ok(Ok(result)) => BridgeResponse::ok(request_id, result),
                        Ok(Err(error)) => BridgeResponse::err(request_id, error),
                        Err(error) => BridgeResponse::err(
                            request_id,
                            BridgeError::new("internal_error", error.to_string()),
                        ),
                    };
                    let _ = responder.send(response);
                }
            }))
        }
        Err(error) => {
            logging::log("debug", format!("debug bridge failed to start: {error}"));
            None
        }
    }
}

#[cfg_attr(not(unix), allow(dead_code))]
fn screen_id(view: &WeakEntity<AppView>, app: &App) -> Result<String, BridgeError> {
    let entity = view
        .upgrade()
        .ok_or_else(|| BridgeError::new("internal_error", "application view is unavailable"))?;
    Ok(entity
        .read(app)
        .coordinator
        .state()
        .screen
        .as_str()
        .to_string())
}

#[cfg_attr(not(unix), allow(dead_code))]
fn finish_action(
    window: &mut Window,
    app: &mut App,
    view: &WeakEntity<AppView>,
    result: Result<Value, BridgeError>,
) -> Result<Value, BridgeError> {
    let result = result?;
    actions::ensure_frame(window, app);
    let screen = screen_id(view, app)?;
    let focused = snapshot::focus_snapshot(window);
    let mut value = result;
    value["screen"] = json!(screen);
    value["focused"] = focused;
    Ok(value)
}

#[cfg_attr(not(unix), allow(dead_code))]
fn handle_request(
    view: WeakEntity<AppView>,
    window: &mut Window,
    app: &mut App,
    command: BridgeCommand,
) -> Result<Value, BridgeError> {
    let screen = screen_id(&view, app)?;
    match command {
        BridgeCommand::GetUiTree => {
            actions::ensure_frame(window, app);
            Ok(snapshot::ui_snapshot(window, &screen))
        }
        BridgeCommand::GetUiState => {
            actions::ensure_frame(window, app);
            let entity = view.upgrade().ok_or_else(|| {
                BridgeError::new("internal_error", "application view is unavailable")
            })?;
            let app_view = entity.read(app);
            Ok(snapshot::state_snapshot(app_view, window, app))
        }
        BridgeCommand::GetElement { element_id } => {
            actions::ensure_frame(window, app);
            snapshot::element_snapshot(window, &screen, &element_id)
        }
        BridgeCommand::GetFocus => {
            actions::ensure_frame(window, app);
            Ok(json!({
                "screen": screen,
                "focused": snapshot::focus_snapshot(window),
            }))
        }
        BridgeCommand::GetBounds { element_id } => {
            actions::ensure_frame(window, app);
            snapshot::bounds_snapshot(window, &screen, &element_id)
        }
        BridgeCommand::GetLogs {
            limit,
            severity,
            component,
        } => {
            let mut entries: Vec<_> = logging::read_entries()
                .into_iter()
                .filter(|entry| {
                    severity
                        .as_deref()
                        .map(|s| entry.severity.eq_ignore_ascii_case(s))
                        .unwrap_or(true)
                        && component
                            .as_deref()
                            .map(|c| entry.component == c)
                            .unwrap_or(true)
                })
                .collect();
            let total = entries.len();
            if entries.len() > limit {
                entries = entries.split_off(total - limit);
            }
            Ok(json!({
                "count": entries.len(),
                "total": total,
                "entries": entries,
            }))
        }
        BridgeCommand::GetErrors { limit } => {
            let mut entries: Vec<_> = logging::read_entries()
                .into_iter()
                .filter(|entry| {
                    entry.severity == "ERROR"
                        || matches!(entry.component.as_str(), "error" | "panic")
                })
                .collect();
            let total = entries.len();
            if entries.len() > limit {
                entries = entries.split_off(total - limit);
            }
            let entity = view.upgrade().ok_or_else(|| {
                BridgeError::new("internal_error", "application view is unavailable")
            })?;
            let app_view = entity.read(app);
            let state = app_view.coordinator.state();
            let failed_torrents: Vec<Value> = state
                .torrents
                .iter()
                .filter(|torrent| torrent.status == crate::core::state::TorrentStatus::Failed)
                .map(|torrent| {
                    json!({
                        "id": torrent.id,
                        "name": redact_sensitive(&torrent.name),
                        "error": torrent.error.as_deref().map(redact_sensitive),
                    })
                })
                .collect();
            let current = json!({
                "notification": state.notification.as_ref().filter(|n| n.is_error).map(|n| json!({
                    "message": redact_sensitive(&n.message),
                    "is_error": n.is_error,
                })),
                "backend_error": app_view.backend_error.as_deref().map(redact_sensitive),
                "player_error": state.player.error.as_deref().map(redact_sensitive),
                "failed_torrents": failed_torrents,
            });
            Ok(json!({
                "count": entries.len(),
                "total": total,
                "entries": entries,
                "current": current,
            }))
        }
        BridgeCommand::GetScreenshot {
            name,
            inline,
            include_ui,
        } => {
            let data_dir = {
                let entity = view.upgrade().ok_or_else(|| {
                    BridgeError::new("internal_error", "application view is unavailable")
                })?;
                entity.read(app).coordinator.data_dir().to_path_buf()
            };
            actions::ensure_frame(window, app);
            screenshot::capture_window(
                window,
                &data_dir,
                &screen,
                name.as_deref(),
                inline,
                include_ui,
            )
        }
        BridgeCommand::Click { element_id, x, y } => logging::with_scope("ui", || {
            actions::ensure_frame(window, app);
            let result = if let Some(element_id) = element_id.as_deref() {
                logging::log("action", format!("click element_id={element_id}"));
                actions::click_element(window, app, element_id)
            } else {
                let x = x.unwrap_or(0.0);
                let y = y.unwrap_or(0.0);
                logging::log("action", format!("click x={x:.1} y={y:.1}"));
                actions::click_point(window, app, x, y)
            };
            let result = finish_action(window, app, &view, result)?;
            Ok(result)
        }),
        BridgeCommand::TypeText { text, element_id } => logging::with_scope("ui", || {
            logging::log(
                "action",
                format!(
                    "type_text element_id={:?} characters={}",
                    element_id,
                    text.chars().count()
                ),
            );
            actions::ensure_frame(window, app);
            let result = actions::type_text(window, app, element_id.as_deref(), &text);
            finish_action(window, app, &view, result)
        }),
        BridgeCommand::PressKey { key } => logging::with_scope("ui", || {
            logging::log("action", format!("press_key key={key}"));
            actions::ensure_frame(window, app);
            let result = actions::press_key(window, app, &key);
            finish_action(window, app, &view, result)
        }),
    }
}
