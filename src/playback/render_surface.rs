use crate::core::errors::{AppError, Result};
use gpui::{IntoElement, SharedString, Text, div, prelude::*, px, rgb};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Placeholder element occupying the video surface area in GPUI.
pub fn video_surface(active: bool, label: impl Into<SharedString>) -> impl IntoElement {
    div()
        .size_full()
        .bg(rgb(0x000000))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_color(rgb(0x9ca3af))
                .child(Text::new_inaccessible(label.into())),
        )
        .when(!active, |el| el.child(div().h(px(0.0))))
}

/// Window rectangle helpers for fullscreen toggling.
pub fn fullscreen_hint(is_fullscreen: bool) -> &'static str {
    if is_fullscreen {
        "Escape: leave fullscreen"
    } else {
        "F: fullscreen"
    }
}

/// Native child window used as the libmpv video surface.
///
/// On X11, libmpv's `wid` option renders into an existing drawable. Sharing the
/// top-level GPUI window directly causes GPUI's renderer and mpv's renderer to
/// draw over each other, so we create a dedicated child window positioned over
/// the GPUI video surface area instead.
pub struct EmbeddedSurface {
    #[cfg(target_os = "linux")]
    x11: Option<X11Surface>,
    parent: u64,
}

impl EmbeddedSurface {
    pub fn create(window: &dyn HasWindowHandle) -> Result<Self> {
        let handle = window
            .window_handle()
            .map_err(|e| AppError::Player(format!("no window handle: {e}")))?;
        let raw = handle.as_raw();
        match raw {
            #[cfg(target_os = "linux")]
            RawWindowHandle::Xlib(xlib) => {
                let parent = xlib.window;
                let x11 = X11Surface::create(parent)?;
                Ok(Self {
                    x11: Some(x11),
                    parent,
                })
            }
            #[cfg(target_os = "linux")]
            RawWindowHandle::Xcb(xcb) => {
                let parent = xcb.window.get() as u64;
                let x11 = X11Surface::create(parent)?;
                Ok(Self {
                    x11: Some(x11),
                    parent,
                })
            }
            RawWindowHandle::Wayland(_) => {
                // libmpv's `wid` option only supports X11 and Win32 windows
                // (it would create/attach to an X11 window, not a Wayland
                // surface). Report this explicitly instead of rendering a
                // black video surface. X11/XWayland is used whenever DISPLAY
                // is set, which covers normal Wayland desktop sessions too.
                Err(AppError::Player(
                    "native video embedding requires X11/XWayland; libmpv wid does not support Wayland surfaces"
                        .into(),
                ))
            }
            RawWindowHandle::Win32(_) | RawWindowHandle::AppKit(_) => Err(AppError::Player(
                "native video embedding is only implemented for X11/Wayland in this build".into(),
            )),
            _ => Err(AppError::Player("unsupported window handle".into())),
        }
    }

    pub fn wid_string(&self) -> String {
        #[cfg(target_os = "linux")]
        if let Some(x11) = &self.x11 {
            return x11.window.to_string();
        }
        self.parent.to_string()
    }

    pub fn set_bounds(&mut self, x: i32, y: i32, width: u32, height: u32) {
        #[cfg(target_os = "linux")]
        if let Some(x11) = &mut self.x11 {
            x11.set_bounds(x, y, width, height);
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        #[cfg(target_os = "linux")]
        if let Some(x11) = &mut self.x11 {
            x11.set_visible(visible);
        }
    }

    pub fn native_window_id(&self) -> u64 {
        #[cfg(target_os = "linux")]
        if let Some(x11) = &self.x11 {
            return x11.window;
        }
        self.parent
    }

    pub fn is_x11(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.x11.is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
}

#[cfg(target_os = "linux")]
struct X11Surface {
    display: *mut c_void,
    window: u64,
    parent: u64,
    mapped: bool,
}

#[cfg(target_os = "linux")]
unsafe impl Send for X11Surface {}

#[cfg(target_os = "linux")]
use std::ffi::c_void;

#[cfg(target_os = "linux")]
#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const std::ffi::c_char) -> *mut c_void;
    fn XCloseDisplay(display: *mut c_void) -> i32;
    fn XCreateSimpleWindow(
        display: *mut c_void,
        parent: u64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        border: u64,
        background: u64,
    ) -> u64;
    fn XDestroyWindow(display: *mut c_void, window: u64) -> i32;
    fn XMapWindow(display: *mut c_void, window: u64) -> i32;
    fn XUnmapWindow(display: *mut c_void, window: u64) -> i32;
    fn XMoveResizeWindow(
        display: *mut c_void,
        window: u64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> i32;
    fn XFlush(display: *mut c_void) -> i32;
    fn XSync(display: *mut c_void, discard: i32) -> i32;
}

#[cfg(target_os = "linux")]
impl X11Surface {
    fn create(parent: u64) -> Result<Self> {
        let display = unsafe { XOpenDisplay(std::ptr::null()) };
        if display.is_null() {
            return Err(AppError::Player(
                "cannot open X11 display for embedded video surface".into(),
            ));
        }
        // Start with a reasonable rect; the UI updates it on every render.
        let window = unsafe { XCreateSimpleWindow(display, parent, 0, 40, 800, 600, 0, 0, 0) };
        if window == 0 {
            unsafe {
                XCloseDisplay(display);
            }
            return Err(AppError::Player(
                "failed to create embedded X11 video window".into(),
            ));
        }
        unsafe {
            XSync(display, 0);
        }
        Ok(Self {
            display,
            window,
            parent,
            mapped: false,
        })
    }

    fn set_bounds(&mut self, x: i32, y: i32, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        unsafe {
            XMoveResizeWindow(self.display, self.window, x.max(0), y.max(0), width, height);
            XFlush(self.display);
        }
    }

    fn set_visible(&mut self, visible: bool) {
        if visible == self.mapped {
            return;
        }
        unsafe {
            if visible {
                XMapWindow(self.display, self.window);
                // Keep keyboard focus on the GPUI parent window.
                XSync(self.display, 0);
            } else {
                XUnmapWindow(self.display, self.window);
                XFlush(self.display);
            }
        }
        self.mapped = visible;
        let _ = self.parent;
    }
}

#[cfg(target_os = "linux")]
impl Drop for X11Surface {
    fn drop(&mut self) {
        unsafe {
            XDestroyWindow(self.display, self.window);
            XFlush(self.display);
            XCloseDisplay(self.display);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raw_window_handle::{HandleError, RawWindowHandle, WaylandWindowHandle, WindowHandle};
    use std::ptr::NonNull;

    struct FakeWaylandWindow;

    impl HasWindowHandle for FakeWaylandWindow {
        fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
            let raw = RawWindowHandle::Wayland(WaylandWindowHandle::new(
                NonNull::<std::ffi::c_void>::dangling(),
            ));
            Ok(unsafe { WindowHandle::borrow_raw(raw) })
        }
    }

    #[test]
    fn wayland_native_embedding_reports_explicit_error() {
        let err = EmbeddedSurface::create(&FakeWaylandWindow)
            .err()
            .expect("Wayland embedding should be rejected explicitly");
        let message = err.to_string();
        assert!(
            message.contains("X11/XWayland") && message.contains("Wayland"),
            "unexpected error: {message}"
        );
    }
}
