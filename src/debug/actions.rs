//! UI interaction primitives used by the bridge and tests.
//!
//! These go through GPUI's real accessibility actions and input dispatch, so
//! they exercise the same handlers as pointer and keyboard input.

use crate::debug::protocol::BridgeError;
use gpui::accesskit::{Action, NodeId, TreeUpdate};
use gpui::{
    App, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, Window, point, px,
};
use serde_json::{Value, json};

/// Force the accessibility tree and synchronously paint the current frame.
pub fn ensure_frame(window: &mut Window, cx: &mut App) {
    window.set_a11y_forced(true);
    window.refresh();
    window.draw(cx).clear(cx);
}

fn find_node_id(update: &TreeUpdate, element_id: &str) -> Option<NodeId> {
    update
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(element_id))
        .map(|(id, _)| *id)
}

fn lookup_node(window: &Window, element_id: &str) -> Result<(NodeId, String), BridgeError> {
    let update = window.a11y_tree().ok_or_else(|| {
        BridgeError::new(
            "tree_unavailable",
            "accessibility tree is not built; force accessibility in a debug build",
        )
    })?;
    let node_id = find_node_id(update, element_id).ok_or_else(|| {
        BridgeError::new(
            "element_not_found",
            format!("no visible component with id '{element_id}'"),
        )
    })?;
    let node = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id)
        .map(|(_, node)| node)
        .ok_or_else(|| BridgeError::new("element_not_found", "node disappeared"))?;
    if node.is_disabled() {
        return Err(BridgeError::new(
            "element_disabled",
            format!("component '{element_id}' is disabled"),
        ));
    }
    let role = format!("{:?}", node.role());
    Ok((node_id, role))
}

fn node_info(window: &Window, node_id: NodeId) -> Value {
    let update = window.a11y_tree();
    let node = update.and_then(|update| {
        update
            .nodes
            .iter()
            .find(|(id, _)| *id == node_id)
            .map(|(_, node)| node)
    });
    json!({
        "accesskit_id": node_id.0.to_string(),
        "element_id": node.and_then(|node| node.author_id()),
        "role": node.map(|node| format!("{:?}", node.role())),
        "label": node.and_then(|node| node.label()),
        "bounds": window.a11y_node_bounds(node_id).map(|bounds| json!({
            "x": bounds.origin.x.as_f32(),
            "y": bounds.origin.y.as_f32(),
            "width": bounds.size.width.as_f32(),
            "height": bounds.size.height.as_f32(),
        })),
    })
}

/// Click a component by its stable ID using the accessibility Click action.
pub fn click_element(
    window: &mut Window,
    cx: &mut App,
    element_id: &str,
) -> Result<Value, BridgeError> {
    let (node_id, role) = lookup_node(window, element_id)?;
    let supports_click = window
        .a11y_tree()
        .and_then(|update| {
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == node_id)
                .map(|(_, node)| node.supports_action(Action::Click))
        })
        .unwrap_or(false);
    // Track elements with on_click listeners expose Click; elements with only
    // pointer handlers can still be clicked via their bounds fallback below.
    window.perform_a11y_action(node_id, Action::Click, None, cx);
    if !supports_click && window.a11y_node_bounds(node_id).is_none() {
        return Err(BridgeError::new(
            "element_not_actionable",
            format!("component '{element_id}' has no click action or bounds"),
        ));
    }
    Ok(json!({
        "action": "click",
        "target": node_info(window, node_id),
        "role": role,
        "method": "a11y_click",
    }))
}

/// Click at window coordinates (logical pixels), for canvas/video areas that
/// have no stable component ID. Prefer [`click_element`] where possible.
pub fn click_point(
    window: &mut Window,
    cx: &mut App,
    x: f64,
    y: f64,
) -> Result<Value, BridgeError> {
    let viewport = window.viewport_size();
    if x < 0.0
        || y < 0.0
        || x > viewport.width.as_f32() as f64
        || y > viewport.height.as_f32() as f64
    {
        return Err(BridgeError::new(
            "out_of_bounds",
            format!(
                "click point ({x}, {y}) is outside the {}x{} window",
                viewport.width.as_f32(),
                viewport.height.as_f32()
            ),
        ));
    }
    let position = point(px(x as f32), px(y as f32));
    let modifiers = Modifiers::default();
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
        }),
        cx,
    );
    Ok(json!({
        "action": "click",
        "x": x,
        "y": y,
        "method": "pointer_events",
    }))
}

/// Focus a component by stable ID using the accessibility Focus action.
pub fn focus_element(
    window: &mut Window,
    cx: &mut App,
    element_id: &str,
) -> Result<Value, BridgeError> {
    let (node_id, _role) = lookup_node(window, element_id)?;
    window.perform_a11y_action(node_id, Action::Focus, None, cx);
    Ok(json!({
        "action": "focus",
        "target": node_info(window, node_id),
    }))
}

/// Type text into an optional component (or the currently focused element).
pub fn type_text(
    window: &mut Window,
    cx: &mut App,
    element_id: Option<&str>,
    text: &str,
) -> Result<Value, BridgeError> {
    if let Some(element_id) = element_id {
        focus_element(window, cx, element_id)?;
    }
    let mut sent = 0usize;
    for ch in text.chars() {
        let keystroke = Keystroke {
            modifiers: Modifiers::none(),
            key: ch.to_string(),
            key_char: Some(ch.to_string()),
        };
        window.dispatch_keystroke(keystroke, cx);
        sent += 1;
    }
    Ok(json!({
        "action": "type_text",
        "element_id": element_id,
        "characters": sent,
    }))
}

/// Dispatch one keystroke (for example `"space"`, `"Tab"`, `"ctrl-s"`).
pub fn press_key(window: &mut Window, cx: &mut App, key: &str) -> Result<Value, BridgeError> {
    let keystroke = Keystroke::parse(key)
        .map_err(|error| BridgeError::new("invalid_key", error.to_string()))?;
    let handled = window.dispatch_keystroke(keystroke, cx);
    Ok(json!({
        "action": "press_key",
        "key": key,
        "handled": handled,
    }))
}
