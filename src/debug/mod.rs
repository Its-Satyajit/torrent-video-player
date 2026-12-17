//! Development-only GPUI Debug Bridge and UI inspection.
//!
//! Stable IDs, accessibility metadata and the component registry live in the
//! normal UI modules; this module adds structured snapshots, the local IPC
//! bridge, UI actions and screenshot capture. All bridge modules are gated by
//! `debug_assertions` so release builds compile them out completely.

#[cfg(debug_assertions)]
pub mod protocol;

#[cfg(debug_assertions)]
pub mod actions;
#[cfg(debug_assertions)]
pub mod bridge;
#[cfg(debug_assertions)]
pub mod screenshot;
#[cfg(debug_assertions)]
pub mod snapshot;

/// Whether the local debug bridge should be exposed by this build.
pub fn bridge_enabled() -> bool {
    #[cfg(debug_assertions)]
    {
        bridge::enabled()
    }
    #[cfg(not(debug_assertions))]
    {
        false
    }
}
