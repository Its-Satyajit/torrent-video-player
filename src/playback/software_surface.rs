//! Software rendering of libmpv frames into GPUI `RenderImage`s.
//!
//! This is the fallback/compatibility path for display servers where mpv's
//! native window embedding (`wid`) cannot attach, most notably native Wayland.
//! Frames are rendered by mpv into an aligned CPU buffer and wrapped in a
//! [`gpui::RenderImage`] for GPUI to paint in the video surface area.

use crate::core::errors::{AppError, Result};
use crate::playback::backend::Mpv;
use gpui::RenderImage;
use image::{Frame, ImageBuffer, Rgba};
use libmpv_sys as sys;
use std::ffi::{CString, c_void};
use std::os::raw::c_int;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// Software renderer parameter ids from libmpv's `<mpv/render.h>`. They are
// stable values in the client API; the bundled libmpv-sys header predates the
// software render API, so define them locally.
const MPV_RENDER_PARAM_SW_SIZE: u32 = 17;
const MPV_RENDER_PARAM_SW_FORMAT: u32 = 18;
const MPV_RENDER_PARAM_SW_STRIDE: u32 = 19;
const MPV_RENDER_PARAM_SW_POINTER: u32 = 20;

/// Largest dimension of a software-rendered frame. Software rendering is
/// CPU-bound, so cap the backing buffer and let GPUI scale it to the surface.
const MAX_SOFTWARE_FRAME_DIMENSION: u32 = 960;

/// A rendered BGRA frame ready to be uploaded to GPUI.
pub struct SoftwareFrame {
    pub width: u32,
    pub height: u32,
    /// Row-major BGRA pixels, four bytes per pixel (what `RenderImage` expects).
    pub bgra: Vec<u8>,
}

impl SoftwareFrame {
    pub fn into_render_image(self) -> Result<Arc<RenderImage>> {
        let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(self.width, self.height, self.bgra)
                .ok_or_else(|| AppError::Player("software frame buffer size mismatch".into()))?;
        Ok(Arc::new(RenderImage::new(vec![Frame::new(buffer)])))
    }
}

/// Target pixel size for a software-rendered frame from a physical surface
/// rectangle. Keeps the aspect ratio and caps the longest side.
pub fn software_render_size(surface_width: u32, surface_height: u32) -> (u32, u32) {
    let width = surface_width.max(2) as f32;
    let height = surface_height.max(2) as f32;
    let scale = (MAX_SOFTWARE_FRAME_DIMENSION as f32 / width.max(height)).min(1.0);
    (
        (width * scale).round().max(2.0) as u32,
        (height * scale).round().max(2.0) as u32,
    )
}

unsafe extern "C" fn on_update(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    // SAFETY: cb_ctx points to the `pending` flag owned by SoftwareRenderSurface,
    // which keeps it alive until after the callback is unset in Drop.
    let pending = unsafe { &*(cb_ctx as *const AtomicBool) };
    pending.store(true, Ordering::Release);
}

/// Owns an mpv software render context and its reusable output buffer.
///
/// Must be created, rendered and dropped on the same thread.
pub struct SoftwareRenderSurface {
    ctx: *mut sys::mpv_render_context,
    pending: Arc<AtomicBool>,
    width: u32,
    height: u32,
    stride: usize,
    // u64 backing gives at least 8-byte alignment (>= the required 4-byte pixel
    // alignment) for the pointer handed to mpv.
    buffer: Vec<u64>,
}

impl SoftwareRenderSurface {
    pub fn new(mpv: &Mpv) -> Result<Self> {
        let mpv = mpv.raw_handle();
        let pending = Arc::new(AtomicBool::new(false));
        let mut api_type = b"sw\0".to_vec();
        let mut params = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_mut_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: 0,
                data: ptr::null_mut(),
            },
        ];
        let mut ctx: *mut sys::mpv_render_context = ptr::null_mut();
        let rc = unsafe { sys::mpv_render_context_create(&mut ctx, mpv, params.as_mut_ptr()) };
        if rc < 0 {
            return Err(AppError::Player(format!(
                "failed to create mpv software renderer: {}",
                error_string(rc)
            )));
        }
        unsafe {
            sys::mpv_render_context_set_update_callback(
                ctx,
                Some(on_update),
                Arc::as_ptr(&pending) as *mut c_void,
            );
        }
        Ok(Self {
            ctx,
            pending,
            width: 0,
            height: 0,
            stride: 0,
            buffer: Vec::new(),
        })
    }

    /// Ask for the current frame to be rendered again (for example after a
    /// resize or when returning to the player screen).
    pub fn request_redraw(&self) {
        self.pending.store(true, Ordering::Release);
    }

    /// Render the current frame if mpv signalled that a new frame is available.
    pub fn render(&mut self, width: u32, height: u32) -> Result<Option<SoftwareFrame>> {
        if !self.pending.swap(false, Ordering::AcqRel) {
            return Ok(None);
        }
        let width = width.max(2);
        let height = height.max(2);
        let stride = ((width as usize * 4).div_ceil(64)) * 64;
        let needed = (stride * height as usize).div_ceil(8);
        if self.width != width || self.height != height || self.buffer.len() != needed {
            self.width = width;
            self.height = height;
            self.stride = stride;
            self.buffer = vec![0u64; needed];
        }

        let mut size = [width as c_int, height as c_int];
        let format = CString::new("bgr0").map_err(|e| AppError::Player(e.to_string()))?;
        let mut stride_value: usize = self.stride;
        let pointer: *mut c_void = self.buffer.as_mut_ptr() as *mut c_void;
        let mut block_for_target_time: c_int = 0;
        let mut params = [
            sys::mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_SIZE,
                data: size.as_mut_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_FORMAT,
                data: format.as_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_STRIDE,
                data: (&mut stride_value as *mut usize) as *mut c_void,
            },
            sys::mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_POINTER,
                data: pointer,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block_for_target_time as *mut c_int) as *mut c_void,
            },
            sys::mpv_render_param {
                type_: 0,
                data: ptr::null_mut(),
            },
        ];
        let rc = unsafe { sys::mpv_render_context_render(self.ctx, params.as_mut_ptr()) };
        if rc < 0 {
            return Err(AppError::Player(format!(
                "mpv software render failed: {}",
                error_string(rc)
            )));
        }

        let bytes = unsafe {
            std::slice::from_raw_parts(
                self.buffer.as_ptr() as *const u8,
                self.stride * self.height as usize,
            )
        };
        let row_len = width as usize * 4;
        // Copy rows into a tightly packed BGRA buffer (mpv's stride is padded)
        // with a block copy, then set alpha once per pixel. Avoids the
        // per-pixel branching that dominated the old conversion loop.
        let mut bgra = vec![0u8; row_len * height as usize];
        for row in 0..height as usize {
            let row_start = row * self.stride;
            let dst_start = row * row_len;
            bgra[dst_start..dst_start + row_len]
                .copy_from_slice(&bytes[row_start..row_start + row_len]);
        }
        // mpv "bgr0": B, G, R, unused -> GPUI BGRA: B, G, R, 255.
        for alpha in bgra.iter_mut().skip(3).step_by(4) {
            *alpha = 0xFF;
        }
        Ok(Some(SoftwareFrame {
            width,
            height,
            bgra,
        }))
    }
}

impl Drop for SoftwareRenderSurface {
    fn drop(&mut self) {
        if self.ctx.is_null() {
            return;
        }
        unsafe {
            sys::mpv_render_context_set_update_callback(self.ctx, None, ptr::null_mut());
            sys::mpv_render_context_free(self.ctx);
        }
        self.ctx = ptr::null_mut();
    }
}

fn error_string(rc: c_int) -> String {
    unsafe {
        let ptr = sys::mpv_error_string(rc);
        if ptr.is_null() {
            format!("mpv error {rc}")
        } else {
            std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}
