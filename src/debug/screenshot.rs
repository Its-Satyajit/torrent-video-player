//! Real-window screenshot capture for the debug bridge.
//!
//! On Linux/BSD, X11 windows (including the app's preferred X11/XWayland
//! backend) are captured through `XGetImage` via `x11rb`. GPUI-CE 0.3.0 has no
//! real Linux `PlatformWindow::render_to_image` implementation, and native
//! Wayland offers no direct window-capture protocol without a portal, so
//! Wayland-native windows return a structured unsupported error.

use crate::debug::protocol::BridgeError;
use crate::debug::snapshot;
use crate::logging;
use gpui::Window;
// Window handles are only read on the X11 capture path.
#[cfg(target_os = "linux")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn png_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        out.push(TABLE[(a >> 2) as usize] as char);
        out.push(TABLE[(((a & 0x03) << 4) | (b >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b & 0x0f) << 2) | (c >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(c & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn screenshot_error(message: impl Into<String>) -> BridgeError {
    BridgeError::new("screenshot_failed", message)
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
fn capture_x11(_window: &Window, xid: u32) -> Result<image::RgbaImage, BridgeError> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, Screen};

    let (conn, screen_num) = x11rb::connect(None)
        .map_err(|e| screenshot_error(format!("failed to connect to the X11 display: {e}")))?;
    let screen: &Screen = &conn.setup().roots[screen_num];
    let geometry = conn
        .get_geometry(xid)
        .map_err(|e| screenshot_error(format!("X11 GetGeometry failed: {e}")))?
        .reply()
        .map_err(|e| screenshot_error(format!("X11 GetGeometry reply failed: {e}")))?;
    let width = geometry.width;
    let height = geometry.height;
    if width == 0 || height == 0 {
        return Err(screenshot_error(format!(
            "window has empty size {width}x{height}"
        )));
    }
    let bits_per_pixel = conn
        .setup()
        .pixmap_formats
        .iter()
        .find(|format| format.depth == geometry.depth)
        .map(|format| format.bits_per_pixel)
        .unwrap_or(32);
    // Prefer the window drawable; fall back to capturing the root at the
    // window's translated position on servers that refuse GetImage on windows.
    let image_result = match conn.get_image(ImageFormat::Z_PIXMAP, xid, 0, 0, width, height, !0) {
        Ok(cookie) => cookie
            .reply()
            .map(|reply| reply.data)
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let data = match image_result {
        Ok(data) => data,
        Err(window_error) => {
            let translated = conn
                .translate_coordinates(xid, screen.root, 0, 0)
                .map_err(|e| screenshot_error(format!("X11 TranslateCoordinates failed: {e}")))?
                .reply()
                .map_err(|e| {
                    screenshot_error(format!("X11 TranslateCoordinates reply failed: {e}"))
                })?;
            conn.get_image(
                ImageFormat::Z_PIXMAP,
                screen.root,
                translated.dst_x,
                translated.dst_y,
                width,
                height,
                !0,
            )
            .map_err(|e| {
                screenshot_error(format!(
                    "X11 GetImage failed on window ({window_error}) and root ({e})"
                ))
            })?
            .reply()
            .map_err(|e| screenshot_error(format!("X11 GetImage reply failed: {e}")))?
            .data
        }
    };
    convert_pixels(&data, width, height, bits_per_pixel)
}

#[cfg(target_os = "linux")]
fn convert_pixels(
    data: &[u8],
    width: u16,
    height: u16,
    bits_per_pixel: u8,
) -> Result<image::RgbaImage, BridgeError> {
    let pixel_count = width as usize * height as usize;
    let bytes_per_pixel = (bits_per_pixel as usize).div_ceil(8);
    if data.len() < pixel_count * bytes_per_pixel {
        return Err(screenshot_error(format!(
            "X11 image data too short: {} bytes for {width}x{height} at {bits_per_pixel} bpp",
            data.len()
        )));
    }
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    match bits_per_pixel {
        32 | 24 => {
            for chunk in data.chunks_exact(bytes_per_pixel).take(pixel_count) {
                // X11 TrueColor ZPixmap on little-endian is B, G, R, [unused].
                rgba.push(chunk[2]);
                rgba.push(chunk[1]);
                rgba.push(chunk[0]);
                rgba.push(255);
            }
        }
        16 => {
            let (pixels, _) = data.as_chunks::<2>();
            for chunk in pixels.iter().take(pixel_count) {
                let value = u16::from_le_bytes(*chunk);
                let r = ((value >> 11) & 0x1f) as u8;
                let g = ((value >> 5) & 0x3f) as u8;
                let b = (value & 0x1f) as u8;
                rgba.push(r * 255 / 31);
                rgba.push(g * 255 / 63);
                rgba.push(b * 255 / 31);
                rgba.push(255);
            }
        }
        other => {
            return Err(screenshot_error(format!(
                "unsupported X11 bits-per-pixel value {other}"
            )));
        }
    }
    image::RgbaImage::from_raw(width as u32, height as u32, rgba)
        .ok_or_else(|| screenshot_error("failed to build screenshot image buffer"))
}

/// Capture the window pixels through the platform backend.
///
/// Only X11/XWayland windows can be captured today; every other platform gets
/// a structured `unsupported` error without touching the window handle.
#[cfg(target_os = "linux")]
fn capture_backend(
    window: &Window,
) -> Result<(image::RgbaImage, &'static str, Option<u32>), BridgeError> {
    let handle = <Window as HasWindowHandle>::window_handle(window).map_err(|e| {
        BridgeError::new(
            "unsupported",
            format!("window does not expose a raw window handle: {e}"),
        )
    })?;
    match handle.as_raw() {
        RawWindowHandle::Xlib(handle) => {
            let xid = handle.window as u32;
            Ok((capture_x11(window, xid)?, "x11", Some(xid)))
        }
        RawWindowHandle::Xcb(handle) => {
            let xid = handle.window.get();
            Ok((capture_x11(window, xid)?, "x11", Some(xid)))
        }
        RawWindowHandle::Wayland(_) => Err(BridgeError::new(
            "unsupported",
            "window screenshot capture is only supported on X11/XWayland; native Wayland capture is not implemented",
        )),
        _ => Err(BridgeError::new(
            "unsupported",
            "window screenshot capture is not supported for this windowing backend",
        )),
    }
}

#[cfg(not(target_os = "linux"))]
fn capture_backend(
    _window: &Window,
) -> Result<(image::RgbaImage, &'static str, Option<u32>), BridgeError> {
    Err(BridgeError::new(
        "unsupported",
        "window screenshot capture is only implemented on Linux X11 in this build",
    ))
}

/// Capture the current window to a PNG under `data_dir/debug/screenshots/`.
#[allow(clippy::too_many_arguments)]
pub fn capture_window(
    window: &Window,
    data_dir: &Path,
    screen: &str,
    name: Option<&str>,
    inline: bool,
    include_ui: bool,
) -> Result<Value, BridgeError> {
    let window_bounds = window.bounds();
    let viewport = window.viewport_size();
    let (image, backend, x11_window) = capture_backend(window)?;
    let directory: PathBuf = data_dir.join("debug").join("screenshots");
    std::fs::create_dir_all(&directory)
        .map_err(|e| screenshot_error(format!("failed to create {}: {e}", directory.display())))?;
    let file_name = match name {
        Some(name) if name.ends_with(".png") => name.to_string(),
        Some(name) => format!("{name}.png"),
        None => format!("screenshot-{}.png", now_millis()),
    };
    let path = directory.join(&file_name);
    image
        .save(&path)
        .map_err(|e| screenshot_error(format!("failed to save {}: {e}", path.display())))?;
    let png = std::fs::read(&path)
        .map_err(|e| screenshot_error(format!("failed to read back {}: {e}", path.display())))?;
    let width = image.width();
    let height = image.height();
    logging::log(
        "debug",
        format!(
            "screenshot captured path={} size={}x{} bytes={} backend={backend} x11_window={x11_window:?}",
            path.display(),
            width,
            height,
            png.len()
        ),
    );
    let mut result = json!({
        "path": path.display().to_string(),
        "format": "png",
        "width": width,
        "height": height,
        "bytes": png.len(),
        "backend": backend,
        "x11_window": x11_window,
        "screen": screen,
        "window": {
            "viewport_width": viewport.width.as_f32(),
            "viewport_height": viewport.height.as_f32(),
            "scale_factor": window.scale_factor(),
            "screen_bounds": {
                "x": window_bounds.origin.x.as_f32(),
                "y": window_bounds.origin.y.as_f32(),
                "width": window_bounds.size.width.as_f32(),
                "height": window_bounds.size.height.as_f32(),
            }
        },
    });
    if inline {
        result["png_base64"] = json!(png_base64(&png));
    }
    if include_ui {
        result["ui"] = snapshot::ui_snapshot(window, screen);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::png_base64;

    #[test]
    fn base64_encodes_png_bytes() {
        assert_eq!(png_base64(b"abc"), "YWJj");
        assert_eq!(png_base64(b"ab"), "YWI=");
        assert_eq!(png_base64(b"a"), "YQ==");
        assert_eq!(png_base64(b""), "");
    }
}
