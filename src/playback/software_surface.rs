//! Software rendering of libmpv frames into GPUI `RenderImage`s.
//!
//! This is the fallback/compatibility path for display servers where mpv's
//! native window embedding (`wid`) cannot attach, most notably native Wayland.
//! Frames are rendered by mpv into an aligned CPU buffer and wrapped in a
//! [`gpui::RenderImage`] for GPUI to paint in the video surface area.

use crate::core::errors::{AppError, Result};
use crate::playback::backend::Mpv;
use crate::playback::wake::Waker;
use gpui::RenderImage;
use image::{Frame, ImageBuffer, Rgba};
use libmpv_sys as sys;
use std::ffi::{CString, c_void};
use std::os::raw::c_int;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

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

/// 64-byte aligned storage for mpv's software output. `render.h` asks for a
/// pointer and stride that are multiples of 64 so its SIMD paths apply.
#[repr(align(64))]
#[derive(Clone, Copy)]
struct AlignedChunk(#[allow(dead_code)] [u64; 8]);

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

/// State shared with mpv's render update callback.
struct UpdateCallback {
    pending: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

unsafe extern "C" fn on_update(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    // SAFETY: cb_ctx points to the `UpdateCallback` owned by
    // SoftwareRenderSurface, which keeps it alive until after the callback is
    // unset in Drop.
    let callback = unsafe { &*(cb_ctx as *const UpdateCallback) };
    callback.pending.store(true, Ordering::Release);
    if let Ok(waker) = callback.waker.lock()
        && let Some(waker) = waker.as_ref()
    {
        waker.wake();
    }
}

/// Make every pixel opaque: OR `0xFF` into each alpha byte. Works on 8-byte
/// words when the buffer allows it.
fn or_opaque_alpha(buffer: &mut [u8]) {
    // Two BGRA pixels per word; the fourth byte of each is alpha.
    const ALPHA: u64 = 0xFF00_0000_FF00_0000;
    if buffer.len().is_multiple_of(8) && (buffer.as_ptr() as usize).is_multiple_of(8) {
        // SAFETY: length and alignment checked above.
        let words = unsafe {
            std::slice::from_raw_parts_mut(buffer.as_mut_ptr() as *mut u64, buffer.len() / 8)
        };
        for word in words.iter_mut() {
            *word |= ALPHA;
        }
    } else {
        for pixel in buffer.as_chunks_mut::<4>().0 {
            pixel[3] = 0xFF;
        }
    }
}

/// Pack `bgr0` rows (padded `stride`, unknown alpha byte) into a tightly packed
/// BGRA buffer and make them opaque.
fn pack_bgr0_to_bgra(src: &[u8], out: &mut [u8], row_bytes: usize, height: usize, stride: usize) {
    if stride == row_bytes {
        out.copy_from_slice(&src[..row_bytes * height]);
    } else {
        for row in 0..height {
            out[row * row_bytes..(row + 1) * row_bytes]
                .copy_from_slice(&src[row * stride..row * stride + row_bytes]);
        }
    }
    or_opaque_alpha(out);
}

/// Owns an mpv software render context and its reusable output buffer.
///
/// Must be created, rendered and dropped on the same thread.
pub struct SoftwareRenderSurface {
    ctx: *mut sys::mpv_render_context,
    update: Arc<UpdateCallback>,
    width: u32,
    height: u32,
    stride: usize,
    // 64-byte aligned scratch buffer for mpv's output when it cannot write
    // straight into the frame buffer handed to GPUI.
    buffer: Vec<AlignedChunk>,
}

impl SoftwareRenderSurface {
    pub fn new(mpv: &Mpv) -> Result<Self> {
        let mpv = mpv.raw_handle();
        let update = Arc::new(UpdateCallback {
            pending: AtomicBool::new(false),
            waker: Mutex::new(None),
        });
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
                Arc::as_ptr(&update) as *mut c_void,
            );
        }
        Ok(Self {
            ctx,
            update,
            width: 0,
            height: 0,
            stride: 0,
            buffer: Vec::new(),
        })
    }

    /// Install a foreground wakeup called whenever mpv has a new frame.
    pub fn set_waker(&self, waker: Waker) {
        if let Ok(mut guard) = self.update.waker.lock() {
            *guard = Some(waker);
        }
    }

    /// Ask for the current frame to be rendered again (for example after a
    /// resize or when returning to the player screen).
    pub fn request_redraw(&self) {
        self.update.pending.store(true, Ordering::Release);
        if let Ok(waker) = self.update.waker.lock()
            && let Some(waker) = waker.as_ref()
        {
            waker.wake();
        }
    }

    /// Render the current frame if mpv signalled that a new frame is available.
    pub fn render(&mut self, width: u32, height: u32) -> Result<Option<SoftwareFrame>> {
        if !self.update.pending.swap(false, Ordering::AcqRel) {
            return Ok(None);
        }
        let width = width.max(2);
        let height = height.max(2);
        let row_bytes = width as usize * 4;

        // Fast path: rows are 64-byte aligned (width % 16 == 0, which holds for
        // the common 960x540 target), so mpv can write the packed rows straight
        // into the buffer GPUI takes ownership of. `render.h` asks for a
        // 64-byte aligned pointer and stride for mpv's SIMD path.
        if row_bytes.is_multiple_of(64) {
            let needed = row_bytes * height as usize;
            let mut bgra = vec![0u8; needed];
            if (bgra.as_ptr() as usize).is_multiple_of(64) {
                let pointer = bgra.as_mut_ptr();
                self.render_into("bgr0", width, height, row_bytes, pointer)?;
                or_opaque_alpha(&mut bgra);
                return Ok(Some(SoftwareFrame {
                    width,
                    height,
                    bgra,
                }));
            }
        }

        // Fallback: mpv writes into the aligned scratch buffer with a padded
        // stride, then the rows are packed tightly and made opaque.
        let stride = row_bytes.div_ceil(64) * 64;
        let needed_chunks = (stride / 64) * height as usize;
        if self.width != width || self.height != height || self.buffer.len() != needed_chunks {
            self.width = width;
            self.height = height;
            self.stride = stride;
            self.buffer = vec![AlignedChunk([0; 8]); needed_chunks];
        }
        let stride = self.stride;
        let pointer = self.buffer.as_mut_ptr() as *mut u8;
        self.render_into("bgr0", width, height, stride, pointer)?;

        // SAFETY: the buffer was just filled by mpv for `stride * height` bytes.
        let src = unsafe {
            std::slice::from_raw_parts(
                self.buffer.as_ptr() as *const u8,
                self.stride * height as usize,
            )
        };
        let mut bgra = vec![0u8; row_bytes * height as usize];
        pack_bgr0_to_bgra(src, &mut bgra, row_bytes, height as usize, self.stride);
        Ok(Some(SoftwareFrame {
            width,
            height,
            bgra,
        }))
    }

    fn render_into(
        &self,
        format: &str,
        width: u32,
        height: u32,
        stride: usize,
        pointer: *mut u8,
    ) -> Result<()> {
        let mut size = [width as c_int, height as c_int];
        let format = CString::new(format).map_err(|e| AppError::Player(e.to_string()))?;
        let mut stride_value: usize = stride;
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
                data: pointer as *mut c_void,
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
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_fills_alpha_and_packs_rows_tightly() {
        // 5 pixels wide (odd → byte-wise alpha path), 64-byte padded stride.
        let width: usize = 5;
        let height: usize = 2;
        let row_bytes = width * 4;
        let stride = row_bytes.div_ceil(64) * 64;
        let mut src = vec![0u8; stride * height];
        for row in 0..height {
            for x in 0..width {
                let base = row * stride + x * 4;
                src[base] = (row * 10 + x) as u8; // B
                src[base + 1] = 7;
                src[base + 2] = 9;
                src[base + 3] = 0; // bgr0 padding
            }
        }
        let mut out = vec![0u8; row_bytes * height];
        pack_bgr0_to_bgra(&src, &mut out, row_bytes, height, stride);
        for row in 0..height {
            for x in 0..width {
                let base = row * row_bytes + x * 4;
                assert_eq!(out[base], (row * 10 + x) as u8);
                assert_eq!(out[base + 1], 7);
                assert_eq!(out[base + 2], 9);
                assert_eq!(out[base + 3], 0xFF);
            }
        }
    }

    #[test]
    fn pack_handles_even_widths_and_word_sized_rows() {
        // 960 wide: tight rows are 64-byte aligned, so no padding is copied.
        let width: usize = 960;
        let height: usize = 3;
        let row_bytes = width * 4;
        let stride = row_bytes;
        let mut src = vec![0u8; stride * height];
        let mut expected = Vec::new();
        for i in 0..(width * height) {
            let base = i * 4;
            let pixel = [i as u8, (i >> 8) as u8, 0x5A, 0];
            src[base..base + 4].copy_from_slice(&pixel);
            expected.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 0xFF]);
        }
        let mut out = vec![0u8; row_bytes * height];
        pack_bgr0_to_bgra(&src, &mut out, row_bytes, height, stride);
        assert_eq!(out, expected);
    }

    #[test]
    fn opaque_alpha_leaves_colors_alone_for_any_length() {
        let mut buffer: Vec<u8> = (0..64).map(|i| i as u8).collect();
        let colors: Vec<u8> = buffer
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|px| [px[0], px[1], px[2]])
            .collect();
        or_opaque_alpha(&mut buffer);
        let after: Vec<u8> = buffer
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|px| [px[0], px[1], px[2]])
            .collect();
        assert_eq!(after, colors);
        assert!(buffer.as_chunks::<4>().0.iter().all(|px| px[3] == 0xFF));
    }
}
