pub mod app;
pub mod assets;
pub mod backup;
pub mod coordinator;
pub mod core;
pub mod debug;
pub mod library;
pub mod logging;
pub mod media;
pub mod perf;
pub mod persistence;
pub mod playback;
pub mod search;
pub mod streaming;
pub mod torrent;
pub mod ui;
pub mod updater;

/// Backwards-compatible re-export of the libmpv wrapper.
pub mod mpv {
    pub use crate::playback::backend::Mpv;
}
