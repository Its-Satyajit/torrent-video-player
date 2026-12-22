//! qBittorrent Nova 3 search plugin compatibility.
//!
//! The vendored upstream runtime lives in `assets/nova3/` (see
//! `assets/nova3/UPSTREAM.md`) and runs as isolated Python worker processes.

pub mod manager;
pub mod nova;
pub mod organize;
pub mod plugin;
pub mod reliability;
pub mod results;

pub use manager::{
    EngineReport, InstalledPlugin, PluginUpdateOutcome, PluginUpdateSummary, SearchPaths,
    SearchPluginManager, SearchRequest, looks_like_torrent,
};
pub use organize::{DiscoverEntry, DiscoverFilters, DiscoverSummary, organize_results};
pub use plugin::{CATEGORIES, engine_supports_category, is_known_category};
pub use reliability::{EngineOutcome, Reliability};
pub use results::{DuplicateSource, SearchResult, is_magnet};
