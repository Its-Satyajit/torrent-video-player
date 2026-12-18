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

/// Physical-pixel rectangle for the embedded video child window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Compute the embedded video surface rectangle from GPUI logical layout
/// inputs. X11 child-window coordinates and sizes are physical pixels, so
/// logical measurements are multiplied by the window scale factor.
pub fn compute_surface_bounds(
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    sidebar_visible: bool,
    notification_visible: bool,
    controls_height_logical: f32,
) -> SurfaceBounds {
    use crate::ui::layout::{NOTIFICATION_HEIGHT, SIDEBAR_WIDTH};

    let scale = scale_factor.max(0.01);
    let full_width = (viewport_width.max(0.0) * scale).round().max(1.0) as u32;
    let full_height = (viewport_height.max(0.0) * scale).round().max(1.0) as u32;
    let sidebar_width = if sidebar_visible {
        (SIDEBAR_WIDTH * scale).round() as u32
    } else {
        0
    };
    let top = if notification_visible {
        (NOTIFICATION_HEIGHT * scale).round() as u32
    } else {
        0
    };
    let controls_height = (controls_height_logical.max(0.0) * scale).round() as u32;
    let width = full_width.saturating_sub(sidebar_width).max(1);
    let height = full_height.saturating_sub(top + controls_height).max(1);
    let x = sidebar_width.min(full_width.saturating_sub(width));
    SurfaceBounds {
        x: x as i32,
        y: top.min(full_height.saturating_sub(height)) as i32,
        width,
        height,
    }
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

    /// True when the pointer moved inside the embedded X11 child window since
    /// the previous poll. Always false on non-X11/Wayland surfaces.
    pub fn poll_pointer_moved(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(x11) = &mut self.x11 {
            return x11.poll_pointer_moved();
        }
        false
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
    bounds: (i32, i32, u32, u32),
    last_pointer: Option<(i32, i32)>,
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
    fn XQueryPointer(
        display: *mut c_void,
        window: u64,
        root_return: *mut u64,
        child_return: *mut u64,
        root_x_return: *mut i32,
        root_y_return: *mut i32,
        win_x_return: *mut i32,
        win_y_return: *mut i32,
        mask_return: *mut u32,
    ) -> i32;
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
            bounds: (0, 40, 800, 600),
            last_pointer: None,
        })
    }

    fn set_bounds(&mut self, x: i32, y: i32, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let x = x.max(0);
        let y = y.max(0);
        self.bounds = (x, y, width, height);
        unsafe {
            XMoveResizeWindow(self.display, self.window, x, y, width, height);
            XFlush(self.display);
        }
    }

    fn poll_pointer_moved(&mut self) -> bool {
        let mut root = 0u64;
        let mut child = 0u64;
        let mut root_x = 0i32;
        let mut root_y = 0i32;
        let mut win_x = 0i32;
        let mut win_y = 0i32;
        let mut mask = 0u32;
        let ok = unsafe {
            XQueryPointer(
                self.display,
                self.window,
                &mut root,
                &mut child,
                &mut root_x,
                &mut root_y,
                &mut win_x,
                &mut win_y,
                &mut mask,
            )
        };
        if ok == 0 {
            self.last_pointer = None;
            return false;
        }
        let (_, _, width, height) = self.bounds;
        let inside = win_x >= 0 && win_y >= 0 && (win_x as u32) < width && (win_y as u32) < height;
        if !inside {
            self.last_pointer = None;
            return false;
        }
        let position = (root_x, root_y);
        if self.last_pointer == Some(position) {
            false
        } else {
            self.last_pointer = Some(position);
            true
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
                self.last_pointer = None;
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

    use crate::ui::layout::{PLAYER_CONTROLS_HEIGHT, PLAYER_INFO_HEIGHT};

    #[test]
    fn windowed_surface_respects_sidebar_and_controls() {
        let bounds =
            compute_surface_bounds(1100.0, 760.0, 1.0, true, false, PLAYER_CONTROLS_HEIGHT);
        assert_eq!(
            bounds,
            SurfaceBounds {
                x: 216,
                y: 0,
                width: 884,
                height: 644,
            }
        );
    }

    #[test]
    fn fullscreen_surface_leaves_controls_visible() {
        let bounds =
            compute_surface_bounds(1920.0, 1080.0, 1.0, false, false, PLAYER_CONTROLS_HEIGHT);
        assert_eq!(
            bounds,
            SurfaceBounds {
                x: 0,
                y: 0,
                width: 1920,
                height: 964,
            }
        );
    }

    #[test]
    fn info_panel_height_shrinks_surface() {
        let bounds = compute_surface_bounds(
            1920.0,
            1080.0,
            1.0,
            false,
            false,
            PLAYER_CONTROLS_HEIGHT + PLAYER_INFO_HEIGHT,
        );
        assert_eq!(bounds.height, 768);
    }

    #[test]
    fn notification_offsets_surface_below_banner() {
        let bounds = compute_surface_bounds(1100.0, 760.0, 1.0, true, true, PLAYER_CONTROLS_HEIGHT);
        assert_eq!(bounds.x, 216);
        assert_eq!(bounds.y, 44);
        assert_eq!(bounds.width, 884);
        assert_eq!(bounds.height, 600);
    }

    #[test]
    fn surface_bounds_scale_with_window_scale_factor() {
        let bounds =
            compute_surface_bounds(900.0, 650.0, 1.25, true, false, PLAYER_CONTROLS_HEIGHT);
        assert_eq!(
            bounds,
            SurfaceBounds {
                x: 270,
                y: 0,
                width: 855,
                height: 668,
            }
        );
    }

    #[test]
    fn tiny_viewport_never_produces_zero_sized_surface() {
        let bounds = compute_surface_bounds(100.0, 50.0, 1.0, true, true, PLAYER_CONTROLS_HEIGHT);
        assert!(bounds.width >= 1);
        assert!(bounds.height >= 1);
        assert!(bounds.x >= 0 && bounds.x < 100);
        assert!(bounds.y >= 0 && bounds.y < 50);
    }
}
