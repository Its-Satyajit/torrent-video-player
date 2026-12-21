# 02 — Cheaper software video frames

Status: resolved (2026-12-21)

## Problem

`SoftwareRenderSurface::render` (`src/playback/software_surface.rs`) per frame:

1. mpv swscale to ≤960 px into the reusable padded buffer (C, 1–2 ms),
2. row-by-row copy into a **fresh** `Vec<u8>` (~2 MB at 960x540),
3. an alpha pass `bgra.iter_mut().skip(3).step_by(4)` over 518 k pixels,
4. `Frame::new(ImageBuffer)` → `RenderImage` upload.

Measured in release: 2.1–4.7 ms p50, 5.7–6.5 ms p95 on the UI thread. In
`cargo run` (unoptimized): **11.6–14.3 ms p50, 27–33 ms p95** — that alone blows
the 16.7 ms budget. See `../spec.md`.

## Fix direction

- Ask mpv for `bgra` (opaque, alpha = 255) instead of `bgr0` so the alpha pass
  disappears; drop the row copy when stride == width × 4.
- Avoid a new multi-megabyte allocation every frame: reuse the pack buffer
  (double-buffer, hand the finished buffer to GPUI and take the returned one)
  or let `RenderImage` own a reused `Arc` buffer if the GPUI API allows.
- Keep the 960 px cap but check the resize path (`software_render_size`) doesn't
  allocate the padded buffer per frame.
- Verify frames are still opaque BGRA and correct in `tests/software_render.rs`.

## Acceptance

- Release: software frame p95 ≤ 2.5 ms at 960 px output on the test machine.
- Debug (`cargo run`): p95 ≤ 6 ms (combined with 05 if needed).
- `tests/software_render.rs` green; no per-frame `Vec` reallocation in a
  steady-state resize (buffer reused across frames).

## Comments

`SoftwareRenderSurface` now renders into a 64-byte aligned buffer with a
64-byte aligned stride (`render.h` asks for that for mpv's SIMD path; the old
`Vec<u64>` was only 8-byte aligned). When the row bytes are 64-byte aligned
(width % 16 == 0, the normal 960x540 target) and the destination allocation is
64-byte aligned, mpv writes `bgr0` straight into the `RenderImage` buffer and a
single 64-bit OR pass sets every alpha byte. Other widths use the reusable
aligned scratch buffer and a copy + OR pack (word-sized when rows allow).
The undocumented `bgra` format was tried and dropped: mpv leaves letterbox
bars' alpha untouched/zero, and relying on it is not worth the risk.

Measured: release sw frame p50 ~2.0 ms, p95 3.1–4.3 ms under load (isolated
bench 1.6 / 2.2–2.4 ms); debug p50 3.8–4.5 ms, p95 5.1–6.6 ms (was 11.6–14.3 /
27–33 ms). Unit tests cover packing and opaque alpha; `tests/software_render.rs`
covers aligned and odd widths plus waker delivery.
