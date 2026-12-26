//! Structured UI and application-state snapshots for the debug bridge.
//!
//! UI snapshots are built from GPUI's real `accesskit::TreeUpdate` plus
//! `Window::a11y_node_bounds`, so they describe actual laid-out controls rather
//! than a parallel model. Only elements annotated with a role and stable ID
//! appear in the tree; everything else is reported as uninspectable.

use crate::app::AppView;
use crate::core::errors::redact_sensitive;
use crate::core::state::{PlaybackStatus, TorrentStatus};
use crate::debug::protocol::BridgeError;
use crate::ui::component_registry;
use gpui::accesskit::{Action, Node, NodeId, TreeUpdate};
use gpui::{Bounds, Pixels, Window};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

fn bounds_json(bounds: Option<Bounds<Pixels>>) -> Value {
    match bounds {
        Some(bounds) => json!({
            "x": bounds.origin.x.as_f32(),
            "y": bounds.origin.y.as_f32(),
            "width": bounds.size.width.as_f32(),
            "height": bounds.size.height.as_f32(),
        }),
        None => Value::Null,
    }
}

fn is_overflowing(bounds: Option<Bounds<Pixels>>, viewport: (f32, f32)) -> bool {
    let Some(bounds) = bounds else {
        return false;
    };
    let x = bounds.origin.x.as_f32();
    let y = bounds.origin.y.as_f32();
    let right = x + bounds.size.width.as_f32();
    let bottom = y + bounds.size.height.as_f32();
    x < -0.5 || y < -0.5 || right > viewport.0 + 0.5 || bottom > viewport.1 + 0.5
}

fn action_names(node: &Node) -> Vec<String> {
    let mut actions = Vec::new();
    let mut index = 0u8;
    while let Some(action) = Action::n(index) {
        if node.supports_action(action) {
            actions.push(format!("{action:?}"));
        }
        if index == u8::MAX {
            break;
        }
        index += 1;
    }
    actions
}

fn node_provenance(node: &Node) -> (Option<String>, Value, bool, String) {
    let id = node.author_id().map(str::to_string);
    let role = format!("{:?}", node.role());
    match id.as_deref().and_then(component_registry::lookup) {
        Some(meta) => {
            let metadata = json!({
                "registered": true,
                "component_type": meta.component_type,
                "screen": meta.screen,
                "description": meta.description,
                "shortcut": meta.shortcut,
            });
            (id, metadata, true, meta.component_type)
        }
        None => {
            let metadata = json!({
                "registered": false,
                "component_type": "unregistered",
                "role": role,
            });
            (id, metadata, false, "unregistered".to_string())
        }
    }
}

fn node_bounds(window: &Window, id: NodeId) -> Option<Bounds<Pixels>> {
    window.a11y_node_bounds(id)
}

fn build_node(
    id: NodeId,
    nodes: &HashMap<NodeId, Node>,
    focus_id: NodeId,
    window: &Window,
    viewport: (f32, f32),
    visited: &mut HashMap<NodeId, bool>,
) -> Option<Value> {
    if visited.contains_key(&id) {
        return None;
    }
    visited.insert(id, true);
    let node = nodes.get(&id)?;
    let (stable_id, metadata, registered, component_type) = node_provenance(node);
    let bounds = node_bounds(window, id);
    let overflow = is_overflowing(bounds, viewport);
    let children: Vec<Value> = node
        .children()
        .iter()
        .filter_map(|child| build_node(*child, nodes, focus_id, window, viewport, visited))
        .collect();
    let mut map = Map::new();
    map.insert("accesskit_id".into(), json!(id.0.to_string()));
    map.insert("id".into(), json!(stable_id));
    map.insert("stable_id".into(), json!(stable_id.is_some()));
    map.insert("registered".into(), json!(registered));
    map.insert("component_type".into(), json!(component_type));
    map.insert("role".into(), json!(format!("{:?}", node.role())));
    map.insert("label".into(), json!(node.label().map(redact_sensitive)));
    if let Some(value) = node.value() {
        map.insert("value".into(), json!(redact_sensitive(value)));
    }
    if let Some(description) = node.description() {
        map.insert("description".into(), json!(redact_sensitive(description)));
    }
    if let Some(placeholder) = node.placeholder() {
        map.insert("placeholder".into(), json!(redact_sensitive(placeholder)));
    }
    if let Some(shortcut) = node.keyboard_shortcut() {
        map.insert("keyboard_shortcut".into(), json!(shortcut));
    }
    let disabled = node.is_disabled();
    map.insert("enabled".into(), json!(!disabled));
    map.insert("disabled".into(), json!(disabled));
    map.insert("focused".into(), json!(id == focus_id));
    map.insert("selected".into(), json!(node.is_selected()));
    map.insert("expanded".into(), json!(node.is_expanded()));
    map.insert(
        "toggled".into(),
        json!(node.toggled().map(|t| format!("{t:?}"))),
    );
    map.insert("numeric_value".into(), json!(node.numeric_value()));
    map.insert("bounds".into(), bounds_json(bounds));
    map.insert("overflow".into(), json!(overflow));
    map.insert("actions".into(), json!(action_names(node)));
    map.insert("metadata".into(), metadata);
    map.insert("children".into(), Value::Array(children));
    Some(Value::Object(map))
}

fn stable_children(node: &Value) -> Vec<String> {
    node.get("children")
        .and_then(Value::as_array)
        .map(|children| {
            children
                .iter()
                .filter_map(|child| child.get("id").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn flatten_components(node: &Value, parent_id: Option<&str>, out: &mut Vec<Value>) {
    let current_id = node.get("id").and_then(Value::as_str);
    if let Some(id) = current_id {
        let mut component = Map::new();
        component.insert("id".into(), json!(id));
        component.insert("parent_id".into(), json!(parent_id));
        component.insert("child_ids".into(), json!(stable_children(node)));
        for key in [
            "accesskit_id",
            "component_type",
            "registered",
            "role",
            "label",
            "value",
            "description",
            "placeholder",
            "enabled",
            "disabled",
            "focused",
            "selected",
            "toggled",
            "numeric_value",
            "bounds",
            "overflow",
            "actions",
            "metadata",
        ] {
            if let Some(value) = node.get(key) {
                component.insert(key.into(), value.clone());
            }
        }
        out.push(Value::Object(component));
    }
    let next_parent = current_id.or(parent_id);
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            flatten_components(child, next_parent, out);
        }
    }
}

fn collect_overflows(node: &Value, out: &mut Vec<Value>) {
    if node.get("overflow").and_then(Value::as_bool) == Some(true) {
        out.push(json!({
            "id": node.get("id").cloned().unwrap_or(Value::Null),
            "accesskit_id": node.get("accesskit_id").cloned().unwrap_or(Value::Null),
            "role": node.get("role").cloned().unwrap_or(Value::Null),
            "label": node.get("label").cloned().unwrap_or(Value::Null),
            "bounds": node.get("bounds").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            collect_overflows(child, out);
        }
    }
}

fn tree_node(update: &TreeUpdate, node_id: NodeId) -> Option<&Node> {
    update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id)
        .map(|(_, node)| node)
}

/// Focus summary from the last built accessibility tree.
pub fn focus_snapshot(window: &Window) -> Value {
    let Some(update) = window.a11y_tree() else {
        return json!({
            "available": false,
            "error": "accessibility tree not built; run a debug build with forced accessibility",
        });
    };
    let focus_id = update.focus;
    match tree_node(update, focus_id) {
        Some(node) => json!({
            "available": true,
            "accesskit_id": focus_id.0.to_string(),
            "element_id": node.author_id(),
            "role": format!("{:?}", node.role()),
            "label": node.label().map(redact_sensitive),
            "bounds": bounds_json(window.a11y_node_bounds(focus_id)),
        }),
        None => json!({
            "available": true,
            "accesskit_id": focus_id.0.to_string(),
            "element_id": Value::Null,
            "role": Value::Null,
            "label": Value::Null,
            "bounds": Value::Null,
        }),
    }
}

/// Build the structured UI tree snapshot from GPUI's accessibility tree.
pub fn ui_snapshot(window: &Window, screen: &str) -> Value {
    let viewport_size = window.viewport_size();
    let viewport = (viewport_size.width.as_f32(), viewport_size.height.as_f32());
    let window_bounds = window.bounds();
    let window_info = json!({
        "width": viewport.0,
        "height": viewport.1,
        "scale_factor": window.scale_factor(),
        "fullscreen": window.is_fullscreen(),
        "screen_bounds": {
            "x": window_bounds.origin.x.as_f32(),
            "y": window_bounds.origin.y.as_f32(),
            "width": window_bounds.size.width.as_f32(),
            "height": window_bounds.size.height.as_f32(),
        },
    });
    let Some(update) = window.a11y_tree() else {
        return json!({
            "available": false,
            "screen": screen,
            "window": window_info,
            "error": "accessibility tree is not built; window accessibility must be forced",
        });
    };
    let nodes: HashMap<NodeId, Node> = update
        .nodes
        .iter()
        .map(|(id, node)| (*id, node.clone()))
        .collect();
    let root_id = update
        .tree
        .as_ref()
        .map(|tree| tree.root)
        .or_else(|| update.nodes.first().map(|(id, _)| *id));
    let mut visited = HashMap::new();
    let tree = root_id
        .and_then(|root| build_node(root, &nodes, update.focus, window, viewport, &mut visited));
    let mut components = Vec::new();
    let mut overflows = Vec::new();
    if let Some(tree) = &tree {
        flatten_components(tree, None, &mut components);
        collect_overflows(tree, &mut overflows);
    }
    json!({
        "available": true,
        "screen": screen,
        "window": window_info,
        "frame_number": window.a11y_frame_number(),
        "accesskit_node_count": update.nodes.len(),
        "focused": focus_snapshot(window),
        "overflow_warnings": overflows,
        "components": components,
        "tree": tree,
    })
}

/// Find a stable component node in the last built tree.
pub fn element_snapshot(
    window: &Window,
    screen: &str,
    element_id: &str,
) -> Result<Value, BridgeError> {
    let snapshot = ui_snapshot(window, screen);
    if snapshot.get("available").and_then(Value::as_bool) != Some(true) {
        return Err(BridgeError::new(
            "tree_unavailable",
            "accessibility tree is not available",
        ));
    }
    let component = snapshot
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| {
            components
                .iter()
                .find(|component| component.get("id").and_then(Value::as_str) == Some(element_id))
        })
        .cloned()
        .ok_or_else(|| {
            BridgeError::new(
                "element_not_found",
                format!("no visible component with id '{element_id}'"),
            )
        })?;
    Ok(json!({
        "screen": screen,
        "element": component,
    }))
}

/// Bounds + visibility for a stable component ID.
pub fn bounds_snapshot(
    window: &Window,
    screen: &str,
    element_id: &str,
) -> Result<Value, BridgeError> {
    let element = element_snapshot(window, screen, element_id)?;
    let component = element.get("element").cloned().unwrap_or(Value::Null);
    Ok(json!({
        "id": element_id,
        "bounds": component.get("bounds").cloned().unwrap_or(Value::Null),
        "visible": component.get("bounds").map(|b| !b.is_null()).unwrap_or(false),
        "overflow": component.get("overflow").cloned().unwrap_or(json!(false)),
        "window": {
            "width": window.viewport_size().width.as_f32(),
            "height": window.viewport_size().height.as_f32(),
            "scale_factor": window.scale_factor(),
        },
    }))
}

fn redact(value: &str) -> String {
    redact_sensitive(value)
}

fn status_label(status: TorrentStatus) -> &'static str {
    status.label()
}

fn torrent_snapshot(torrent: &crate::core::state::TorrentView) -> Value {
    let files: Vec<Value> = torrent
        .files
        .iter()
        .map(|file| {
            json!({
                "file_index": file.file_index,
                "relative_path": redact(&file.relative_path),
                "size": file.size,
                "selected": file.selected,
                "is_video": file.is_video,
            })
        })
        .collect();
    json!({
        "id": torrent.id,
        "info_hash": torrent.info_hash,
        "name": redact(&torrent.name),
        "status": torrent.status.as_str(),
        "status_label": status_label(torrent.status),
        "priority": torrent.priority,
        "download_dir": torrent.download_dir.display().to_string(),
        "source_reference": redact(&torrent.source_reference),
        "source_engine": torrent.source_engine.as_deref().map(redact),
        "selected_file": torrent.selected_file,
        "selected_files": torrent.selected_file_indices(),
        "files": files,
        "stats": {
            "progress_bytes": torrent.stats.progress_bytes,
            "total_bytes": torrent.stats.total_bytes,
            "progress_fraction": torrent.stats.progress_fraction(),
            "download_bps": torrent.stats.download_bps,
            "upload_bps": torrent.stats.upload_bps,
            "peers": torrent.stats.peers,
            "finished": torrent.stats.finished,
            "engine_state": torrent.stats.engine_state,
            "error": torrent.stats.error.as_deref().map(redact),
        },
        "error": torrent.error.as_deref().map(redact),
        "added_at": torrent.added_at,
        "updated_at": torrent.updated_at,
    })
}

fn library_entry_snapshot(entry: &crate::library::models::LibraryEntry) -> Value {
    json!({
        "id": entry.id,
        "name": redact(&entry.name),
        "is_local": entry.is_local,
        "status": entry.status.as_str(),
        "status_label": status_label(entry.status),
        "selected_filename": entry.selected_filename.as_deref().map(redact),
        "selected_count": entry.selected_count,
        "progress_fraction": entry.progress_fraction,
        "progress_bytes": entry.progress_bytes,
        "total_bytes": entry.total_bytes,
        "download_bps": entry.download_bps,
        "upload_bps": entry.upload_bps,
        "download_dir": entry.download_dir.display().to_string(),
        "file_index": entry.file_index,
        "local_path": entry.local_path.as_ref().map(|p| redact(&p.display().to_string())),
        "can_play": entry.can_play,
    })
}

fn settings_snapshot(settings: &crate::core::state::AppSettings) -> Value {
    json!({
        "download_dir": settings.download_dir.display().to_string(),
        "max_concurrent_downloads": settings.max_concurrent_downloads,
        "download_speed_limit_kbps": settings.download_speed_limit_kbps,
        "upload_speed_limit_kbps": settings.upload_speed_limit_kbps,
        "resume_downloads_on_start": settings.resume_downloads_on_start,
        "restore_playback_position": settings.restore_playback_position,
        "autoplay_on_open": settings.autoplay_on_open,
        "volume": settings.volume,
        "plugin_auto_update": settings.plugin_auto_update,
        "plugin_auto_disable": settings.plugin_auto_disable,
        "show_adult_content": settings.show_adult_content,
        "auto_subtitles": settings.auto_subtitles,
        "preferred_subtitle_language": settings.preferred_subtitle_language,
        "external_metadata_enabled": settings.external_metadata_enabled,
        "streaming_availability_enabled": settings.streaming_availability_enabled,
        "streaming_availability_region": settings.streaming_availability_region,
        "video_extensions": settings.video_extensions,
        "search_content_category": settings.search_content_category,
        "search_sort": settings.search_sort,
    })
}

fn provenance_snapshot(provenance: &crate::media::model::MetadataProvenance) -> Value {
    json!({
        "provider": provenance.provider,
        "external_id": provenance.external_id,
        "external_ids": provenance.external_ids,
        "matched_title": provenance.matched_title.as_deref().map(redact),
        "matched_title_field": provenance.matched_title_field,
        "confidence": provenance.confidence,
        "supplied_fields": provenance.supplied_fields,
        "evidence": provenance.evidence.as_ref().map(|evidence| json!({
            "query_title": redact(&evidence.query_title),
            "query_year": evidence.query_year,
            "query_prefers_tv": evidence.query_prefers_tv,
            "query_season": evidence.query_season,
            "query_episode": evidence.query_episode,
            "candidate_title": redact(&evidence.candidate_title),
            "candidate_year": evidence.candidate_year,
            "candidate_kind": evidence.candidate_kind,
            "matched_title": evidence.matched_title.as_deref().map(redact),
            "matched_title_field": evidence.matched_title_field,
            "title_similarity": evidence.title_similarity,
            "year_match": evidence.year_match,
            "season_match": evidence.season_match,
            "confidence": evidence.confidence,
            "episode_metadata": evidence.episode_metadata,
        })),
        "matched_at": provenance.matched_at,
    })
}

/// Read-only application state snapshot with secrets redacted.
pub fn state_snapshot(view: &AppView, window: &Window, _cx: &gpui::App) -> Value {
    let state = view.coordinator.state();
    let player = &state.player;
    let status = player.status;
    let torrents: Vec<Value> = state.torrents.iter().map(torrent_snapshot).collect();
    let library_entries: Vec<Value> = view
        .coordinator
        .library_entries()
        .iter()
        .map(library_entry_snapshot)
        .collect();
    let discover_snapshot = {
        let summary = view.coordinator.discover_summary();
        json!({
            "entries": summary.entries.iter().map(|entry| json!({
                "index": entry.index,
                "title": redact(entry.result.name.as_str()),
                "engine": entry.result.engine,
                "provider_count": entry.provider_count,
                "poster": entry.poster.is_some(),
                "phase": match &entry.inspection {
                    crate::core::state::ResultInspection::Confirmed(inspection) => Some(json!({
                        "state": "confirmed",
                        "category": inspection.classification.primary_category.as_str(),
                        "format": inspection.classification.format.as_str(),
                        "confidence": inspection.classification.confidence,
                        "year": inspection.classification.year,
                        "resolution": inspection.classification.resolution,
                        "subtitles": inspection.subtitles.len(),
                        "subtitle_languages": inspection.subtitle_languages(),
                    })),
                    crate::core::state::ResultInspection::NoVideo(_) => Some(json!({"state": "no_video"})),
                    crate::core::state::ResultInspection::Pending => Some(json!({"state": "pending"})),
                    crate::core::state::ResultInspection::Resolving => Some(json!({"state": "resolving"})),
                    crate::core::state::ResultInspection::Deferred => Some(json!({"state": "deferred"})),
                    crate::core::state::ResultInspection::Unavailable(message) => Some(json!({"state": "unavailable", "message": redact(message)})),
                },
            })).collect::<Vec<_>>(),
            "confirmed": summary.confirmed,
            "checking": summary.checking,
            "no_video": summary.no_video,
            "unavailable": summary.unavailable,
            "hidden_adult": summary.hidden_adult,
            "deferred": summary.deferred,
        })
    };
    let media_snapshot = {
        let library_view = view.coordinator.media_library_view();
        json!({
            "item_count": state.media_items.len(),
            "items": state.media_items.iter().take(50).map(|item| json!({
                "id": item.id,
                "info_hash": item.info_hash,
                "torrent_id": item.torrent_id,
                "title": redact(&item.title),
                "series_title": item.series_title.as_deref().map(redact),
                "category": item.category.as_str(),
                "format": item.format.as_str(),
                "confidence": item.confidence,
                "source": item.source.as_str(),
                "user_corrected": item.user_corrected,
                "year": item.year,
                "resolution": item.resolution,
                "season": item.season,
                "episode": item.episode,
                "video": {
                    "file_index": item.video.torrent_file_index,
                    "path": redact(&item.video.relative_path),
                    "size": item.video.size,
                    "sample": item.video.sample,
                },
                "subtitles": item.subtitles.iter().map(|subtitle| json!({
                    "id": subtitle.id,
                    "language": subtitle.language,
                    "format": subtitle.format.as_str(),
                    "attached": subtitle.associated_video_index.is_some(),
                    "local": subtitle.local_path.is_some(),
                    "user_assigned": subtitle.user_assigned,
                })).collect::<Vec<_>>(),
                "preferred_subtitle": item.preferred_subtitle_id,
                "poster": item.poster().is_some(),
                "user_poster": item.user_poster_path.is_some(),
                "metadata_provenance": item.metadata_provenance.as_ref().map(provenance_snapshot),
                "artwork": item.artwork.iter().map(|art| json!({
                    "role": art.role.as_str(),
                    "path": redact(&art.relative_path),
                    "validated": art.validated,
                    "user_selected": art.user_selected,
                    "width": art.width,
                    "height": art.height,
                    "external": art.external_url.is_some(),
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "details_item": state.search.details_item.as_deref().map(redact),
            "availability": match &state.search.availability {
                crate::core::state::AvailabilityState::Idle => json!({"state": "idle"}),
                crate::core::state::AvailabilityState::Loading { item_id, region } => json!({
                    "state": "loading",
                    "item_id": redact(item_id),
                    "region": region,
                }),
                crate::core::state::AvailabilityState::Loaded { item_id, region, info } => json!({
                    "state": "loaded",
                    "item_id": redact(item_id),
                    "region": region,
                    "has_data": info.is_some(),
                    "offers": info.as_ref().map(|info| info.offers.iter().map(|offer| json!({
                        "provider_name": redact(&offer.provider_name),
                        "offer_type": offer.offer_type,
                    })).collect::<Vec<_>>()).unwrap_or_default(),
                    "has_link": info.as_ref().and_then(|info| info.link.as_ref()).is_some(),
                }),
                crate::core::state::AvailabilityState::Failed { item_id, region, message } => json!({
                    "state": "failed",
                    "item_id": redact(item_id),
                    "region": region,
                    "message": redact(message),
                }),
            },
            "library": {
                "movies": library_view.movies.len(),
                "series": library_view.series.iter().map(|series| json!({
                    "key": series.key,
                    "title": redact(&series.title),
                    "category": series.category.as_str(),
                    "seasons": series.seasons.iter().map(|season| json!({
                        "season": season.season,
                        "episodes": season.episodes.len(),
                    })).collect::<Vec<_>>(),
                    "episode_count": series.episode_count,
                })).collect::<Vec<_>>(),
                "other": library_view.other.len(),
            },
        })
    };
    let local_entries: Vec<Value> = view
        .coordinator
        .local_entries()
        .iter()
        .map(library_entry_snapshot)
        .collect();
    let history: Vec<Value> = state
        .history
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "torrent_id": entry.torrent_id,
                "file_index": entry.file_index,
                "title": redact(&entry.title),
                "source_path": entry.source_path.as_deref().map(redact),
                "fallback_path": entry.fallback_path.as_deref().map(redact),
                "position": entry.position,
                "duration": entry.duration,
                "last_played_at": entry.last_played_at,
            })
        })
        .collect();
    let count_status = |status: TorrentStatus| {
        state
            .torrents
            .iter()
            .filter(|torrent| torrent.status == status)
            .count()
    };
    let active_count = state
        .torrents
        .iter()
        .filter(|torrent| {
            matches!(
                torrent.status,
                TorrentStatus::ResolvingMetadata
                    | TorrentStatus::AwaitingSelection
                    | TorrentStatus::Queued
                    | TorrentStatus::Downloading
            )
        })
        .count();
    let viewport_size = window.viewport_size();
    let search_snapshot = {
        json!({
                "query": redact(&state.search.query),
                "category": state.search.category,
                "engine": state.search.engine,
                "running": state.search.running,
                "cancelled": state.search.cancelled,
                "elapsed_ms": state.search.elapsed_ms,
                "last_query": state.search.last_query.as_deref().map(redact),
                "handoff_pending": state.search.handoff_pending,
                "plugin_message": state.search.plugin_message.as_ref().map(|(message, is_error)| json!({
                    "message": redact(message),
                    "is_error": is_error,
                })),
                "plugin_progress": state.search.plugin_progress.as_ref().map(|progress| json!({
                    "label": redact(&progress.label),
                    "done": progress.done,
                    "total": progress.total,
                    "current": redact(&progress.current),
                })),
                "content_category": state.search.content_category,
                "sort": state.search.sort.as_str(),
                "show_all": state.search.show_all,
                "audio_language": state.search.audio_language.as_str(),
        "engines_total": state.search.engines_total,
        "engines_done": state.search.engines_done,
        "results_visible": state.search.results_visible,
                "inspect_total": state.search.inspect_total,
                "inspect_done": state.search.inspect_done,
                "inspections": state.search.inspections.iter().map(|(key, inspection)| {
                    let (phase, info_hash, category, videos, subtitle_languages) = match inspection {
                        crate::core::state::ResultInspection::Confirmed(inspection) => (
                            "confirmed",
                            Some(inspection.info_hash.clone()),
                            Some(inspection.classification.primary_category.as_str()),
                            inspection.videos.len(),
                            inspection.subtitle_languages(),
                        ),
                        crate::core::state::ResultInspection::NoVideo(inspection) => (
                            "no_video",
                            Some(inspection.info_hash.clone()),
                            Some(inspection.classification.primary_category.as_str()),
                            inspection.videos.len(),
                            inspection.subtitle_languages(),
                        ),
                        crate::core::state::ResultInspection::Pending => ("pending", None, None, 0, Vec::new()),
                        crate::core::state::ResultInspection::Resolving => ("resolving", None, None, 0, Vec::new()),
                        crate::core::state::ResultInspection::Deferred => ("deferred", None, None, 0, Vec::new()),
                        crate::core::state::ResultInspection::Unavailable(_) => ("unavailable", None, None, 0, Vec::new()),
                    };
                    json!({
                        "key": redact(key),
                        "phase": phase,
                        "info_hash": info_hash,
                        "category": category,
                        "videos": videos,
                        "subtitle_languages": subtitle_languages,
                        "state_label": redact(&inspection.state_label()),
                    })
                }).collect::<Vec<_>>(),
                "discover": discover_snapshot,
                "result_count": state.search.results.len(),
                "results": state.search.results.iter().take(50).map(|result| json!({
                    "engine": result.engine,
                    "engine_name": redact(&result.engine_name),
                    "name": redact(&result.name),
                    "magnet": crate::search::is_magnet(&result.link),
                    "link": redact(&result.link),
                    "size_bytes": result.size_bytes,
                    "seeds": result.seeds,
                    "leech": result.leech,
                    "has_desc_link": result.desc_link.is_some(),
                    "pub_date": result.pub_date,
                })).collect::<Vec<_>>(),
                "reports": state.search.reports.iter().map(|report| json!({
                    "engine": report.engine,
                    "engine_name": redact(&report.engine_name),
                    "error": report.error.as_deref().map(redact),
                    "result_count": report.result_count,
                    "malformed": report.malformed,
                    "elapsed_ms": report.elapsed_ms,
                })).collect::<Vec<_>>(),
                "plugins": view.coordinator.search_plugins().iter().map(|plugin| json!({
                    "engine": plugin.engine,
                    "name": redact(&plugin.name),
                    "url": redact(&plugin.site_url),
                    "version": plugin.version.as_deref().map(redact),
                    "author": plugin.author.as_deref().map(redact),
                    "source_url": plugin.source_url.as_deref().map(redact),
                    "categories": plugin.categories,
                    "enabled": plugin.enabled,
                    "installed_at": plugin.installed_at,
                    "updated_at": plugin.updated_at,
                    "last_error": plugin.last_error.as_deref().map(redact),
                })).collect::<Vec<_>>(),
                "runtime": view.coordinator.search_runtime_status().ok(),
            "reliability": view.coordinator.search_reliability().into_iter().map(|(engine, category, score)| json!({
                "engine": engine,
                "category": category,
                "score": score.score,
                "ordering_key": score.ordering_key(),
                "samples": score.samples,
                "latency_ms": score.latency_ms,
                "successes": score.successes,
                "failures": score.failures,
                "timeouts": score.timeouts,
                "last_latency_ms": score.last_latency_ms,
                "last_results": score.last_results,
                "trusted": score.trusted(),
            })).collect::<Vec<_>>(),
            })
    };
    json!({
        "screen": {
            "id": state.screen.as_str(),
            "label": format!("{:?}", state.screen),
        },
        "window": {
            "width": viewport_size.width.as_f32(),
            "height": viewport_size.height.as_f32(),
            "scale_factor": window.scale_factor(),
            "fullscreen": window.is_fullscreen(),
        },
        "focused": focus_snapshot(window),
        "torrents": torrents,
        "downloads": {
            "active_count": active_count,
            "downloading_count": count_status(TorrentStatus::Downloading),
            "queued_count": count_status(TorrentStatus::Queued),
            "paused_count": count_status(TorrentStatus::Paused),
            "completed_count": count_status(TorrentStatus::Completed),
            "failed_count": count_status(TorrentStatus::Failed),
            "awaiting_selection_count": count_status(TorrentStatus::AwaitingSelection),
            "resolving_count": count_status(TorrentStatus::ResolvingMetadata),
        },
        "selected_torrent": state.selected_torrent,
        "player": {
            "status": status.label(),
            "playing": status == PlaybackStatus::Playing,
            "buffering": status == PlaybackStatus::Buffering,
            "seeking": status == PlaybackStatus::Seeking,
            "paused": status == PlaybackStatus::Paused,
            "opening": status == PlaybackStatus::Opening,
            "ended": status == PlaybackStatus::Ended,
            "failed": status == PlaybackStatus::Failed,
            "source_label": player.source_label.as_deref().map(redact),
            "position": player.position,
            "duration": player.duration,
            "volume": player.volume,
            "muted": player.muted,
            "error": player.error.as_deref().map(redact),
            "torrent_id": player.torrent_id,
            "file_index": player.file_index,
            "local_path": player.local_path.as_ref().map(|p| redact(&p.display().to_string())),
            "has_backend": view.coordinator.player().has_backend(),
            "has_software_renderer": view.coordinator.player().has_software_renderer(),
            "subtitle_delay": player.subtitle_delay,
            "subtitle_font_size": player.subtitle_font_size,
            "subtitle_tracks": player.subtitle_tracks.iter().map(|track| json!({
                "id": track.id,
                "title": redact(&track.title),
                "lang": track.lang,
                "selected": track.selected,
                "external": track.external,
            })).collect::<Vec<_>>(),
            "available_subtitles": player.available_subtitles.iter().map(|subtitle| json!({
                "id": subtitle.id,
                "label": redact(&subtitle.label),
                "language": subtitle.language,
                "format": subtitle.format,
                "status": match subtitle.status {
                    crate::core::state::SubtitleFetchStatus::Available => "available",
                    crate::core::state::SubtitleFetchStatus::Fetching => "fetching",
                    crate::core::state::SubtitleFetchStatus::Ready => "ready",
                },
                "preferred": subtitle.preferred,
            })).collect::<Vec<_>>(),
        },
        "library": {
            "torrent_entries": library_entries,
            "local_entries": local_entries,
        },
        "history": history,
        "dialogs": {
            "notification": state.notification.as_ref().map(|notification| json!({
                "message": redact(&notification.message),
                "is_error": notification.is_error,
            })),
            "backend_error": view.backend_error.as_deref().map(redact),
            "pending_auto_open": view.pending_auto_open.is_some(),
        },
        "search": search_snapshot,
        "media": media_snapshot,
        "providers": {
            "enabled": state.settings.external_metadata_enabled,
            "testing": state.provider_testing.map(|provider| provider.as_str()),
            "cache_entries": view.coordinator.provider_statuses().iter().map(|status| status.cached_responses).sum::<usize>(),
            "services": state.providers.iter().map(|status| json!({
                "provider": status.provider.as_str(),
                "key_state": status.key_state.as_str(),
                "requires_key": status.requires_key,
                "enabled": status.enabled,
                "capabilities": status.capabilities.iter().map(|capability| capability.as_str()).collect::<Vec<_>>(),
                "usage_today": status.usage_today,
                "daily_limit": status.daily_limit,
                "cached_responses": status.cached_responses,
                "last_test": status.last_test.as_ref().map(|result| json!({
                    "ok": result.ok,
                    "message": redact(&result.message),
                })),
            })).collect::<Vec<_>>(),
        },
        "settings": settings_snapshot(&state.settings),
        "settings_draft": settings_snapshot(&view.settings_draft),
        "debug_overlay_visible": view.debug_overlay,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_detection_flags_partial_and_out_of_window_bounds() {
        let bounds = |x: f32, y: f32, w: f32, h: f32| {
            Some(Bounds {
                origin: gpui::point(gpui::px(x), gpui::px(y)),
                size: gpui::size(gpui::px(w), gpui::px(h)),
            })
        };
        assert!(!is_overflowing(
            bounds(10.0, 10.0, 100.0, 50.0),
            (1100.0, 760.0)
        ));
        assert!(is_overflowing(
            bounds(1050.0, 10.0, 100.0, 50.0),
            (1100.0, 760.0)
        ));
        assert!(is_overflowing(
            bounds(-1.0, 0.0, 10.0, 10.0),
            (1100.0, 760.0)
        ));
        assert!(!is_overflowing(None, (1100.0, 760.0)));
    }
}
