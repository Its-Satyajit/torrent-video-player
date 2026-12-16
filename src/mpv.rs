use libmpv_sys;
use raw_window_handle::{HasRawWindowHandle as _, HasWindowHandle, RawWindowHandle};
use std::ffi::CString;

/// Minimal mpv client that renders video into an existing window via `wid`.
///
/// [`Mpv::new`] takes anything implementing [`HasWindowHandle`] (e.g.
/// gpui's [`Window`]) and extracts the native window id to pass as mpv's
/// `wid` option. mpv then renders video directly into that window.
pub struct Mpv {
    ctx: *mut libmpv_sys::mpv_handle,
}

impl Mpv {
    /// Create a new mpv instance rendering into `window`.
    ///
    /// `options` are additional mpv options (e.g. `("vo", "gpu")`).
    /// A `wid` option is automatically derived from `window`'s handle.
    pub fn new(window: &dyn HasWindowHandle, options: &[(&str, &str)]) -> Result<Self, String> {
        let wid = window_handle_to_wid(window)?;

        let mut all_options: Vec<(&str, &str)> = vec![("wid", wid.as_str())];
        all_options.extend_from_slice(options);

        unsafe {
            let ctx = libmpv_sys::mpv_create();
            if ctx.is_null() {
                return Err("mpv_create returned null".into());
            }

            for (name, value) in &all_options {
                let c_name =
                    CString::new(*name).map_err(|e| format!("bad option name: {e}"))?;
                let c_value =
                    CString::new(*value).map_err(|e| format!("bad option value: {e}"))?;
                let rc = libmpv_sys::mpv_set_option_string(
                    ctx,
                    c_name.as_ptr(),
                    c_value.as_ptr(),
                );
                if rc < 0 {
                    let err =
                        libmpv_sys::mpv_error_str(rc as libmpv_sys::mpv_error);
                    libmpv_sys::mpv_terminate_destroy(ctx);
                    return Err(format!("failed to set option {name}: {err}"));
                }
            }

            let rc = libmpv_sys::mpv_initialize(ctx);
            if rc < 0 {
                let err =
                    libmpv_sys::mpv_error_str(rc as libmpv_sys::mpv_error);
                libmpv_sys::mpv_terminate_destroy(ctx);
                return Err(format!("mpv_initialize failed: {err}"));
            }

            Ok(Mpv { ctx })
        }
    }

    /// Load a file for playback.
    pub fn loadfile(&self, path: &str) -> Result<(), String> {
        unsafe {
            let c_path = CString::new(path).map_err(|e| format!("bad path: {e}"))?;
            let command =
                format!("loadfile {}", c_path.into_string().map_err(|_| "path contains NUL")?);
            let c_command =
                CString::new(command).map_err(|e| format!("bad command: {e}"))?;
            let rc = libmpv_sys::mpv_command_string(self.ctx, c_command.as_ptr());
            if rc < 0 {
                let err = libmpv_sys::mpv_error_str(rc as libmpv_sys::mpv_error);
                return Err(format!("loadfile failed: {err}"));
            }
            Ok(())
        }
    }

    /// Return the mpv client API version reported by the library.
    pub fn client_api_version() -> u64 {
        unsafe { libmpv_sys::mpv_client_api_version() }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe {
            if !self.ctx.is_null() {
                libmpv_sys::mpv_terminate_destroy(self.ctx);
            }
        }
    }
}

// mpv_handle is Send/Sync safe to hold across gpui frames.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

/// Extract an mpv-compatible `wid` string from a window handle.
///
/// Currently supports X11 (decimal window id) and Wayland (surface pointer
/// address). Other platforms return a clear error — add those as needed.
#[allow(deprecated)]
fn window_handle_to_wid(window: &dyn HasWindowHandle) -> Result<String, String> {
    let handle = window
        .window_handle()
        .map_err(|e| format!("no window handle: {e}"))?;
    let raw = handle.raw_window_handle().map_err(|e| format!("{e}"))?;
    match raw {
        RawWindowHandle::Xlib(xlib) => Ok(xlib.window.to_string()),
        RawWindowHandle::Xcb(xcb) => Ok(xcb.window.to_string()),
        RawWindowHandle::Wayland(wayland) => {
            // mpv's Wayland backend expects wid = wl_surface pointer address.
            Ok(wayland.surface.as_ptr() as usize).map(|n| n.to_string())
        }
        RawWindowHandle::Win32(_) => Err("Windows window embedding not yet implemented".into()),
        RawWindowHandle::WinRt(_) => Err("WinRT not supported".into()),
        RawWindowHandle::AppKit(_) => Err("macOS window embedding not yet implemented".into()),
        RawWindowHandle::UiKit(_) => Err("UiKit not supported".into()),
        RawWindowHandle::Orbital(_) => Err("Orbital not supported".into()),
        RawWindowHandle::Drm(_) => Err("DRM not supported".into()),
        RawWindowHandle::Gbm(_) => Err("GBM not supported".into()),
        RawWindowHandle::Web(_) => Err("Web not supported".into()),
        RawWindowHandle::AndroidNdk(_) => Err("Android NDK not supported".into()),
        RawWindowHandle::Haiku(_) => Err("Haiku not supported".into()),
        _ => Err("unsupported window handle".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_client_api_version() {
        let api = Mpv::client_api_version();
        assert!(api > 0);
    }
}
