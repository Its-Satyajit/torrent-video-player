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
    AutoDisabledPlugin, EngineReport, InstalledPlugin, PLUGIN_TEST_ALL_QUERY,
    PLUGIN_TEST_CATEGORIES, PluginTestCategoryResult, PluginTestReport, PluginUpdateOutcome,
    PluginUpdateSummary, SearchPaths, SearchPluginManager, SearchRequest, looks_like_torrent,
    plugin_test_queries,
};
pub use organize::{DiscoverEntry, DiscoverFilters, DiscoverSummary, organize_results};
pub use plugin::{
    CATEGORIES, DISCOVER_CATEGORIES, DiscoverCategory, discover_category, engine_supports_category,
    is_discover_category, is_known_category, unsupported_default_category_message,
    validate_discover_category,
};
pub use reliability::{EngineOutcome, Reliability};
pub use results::{DuplicateSource, SearchResult, is_magnet};
