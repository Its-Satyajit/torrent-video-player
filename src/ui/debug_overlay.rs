//! Ctrl+Shift+D developer overlay: component boxes, IDs, labels, focus,
//! dimensions and overflow warnings. Pointer-transparent and hidden from the
//! accessibility tree.

use crate::debug::snapshot;
use crate::ui::theme;
use gpui::{AnyElement, Window, div, prelude::*, px, rgb};
use serde_json::Value;

fn number(value: Option<&Value>, key: &str) -> f32 {
    value
        .and_then(|v| v.get(key))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
        shortened.push('…');
        shortened
    }
}

pub fn render_debug_overlay(window: &mut Window, screen: &str) -> AnyElement {
    let snapshot = snapshot::ui_snapshot(window, screen);
    let viewport = window.viewport_size();
    let width = viewport.width.as_f32();
    let height = viewport.height.as_f32();
    let mut children: Vec<AnyElement> = Vec::new();
    let components = snapshot
        .get("components")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let overflows = snapshot
        .get("overflow_warnings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    children.push(
        div()
            .absolute()
            .top(px(8.0))
            .right(px(8.0))
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::bg()))
            .border_1()
            .border_color(rgb(theme::accent()))
            .text_xs()
            .text_color(rgb(theme::text()))
            .font_family(theme::FONT_MONO)
            .child(format!(
                "DEBUG {:.0}x{:.0} screen={} components={} overflow={}",
                width,
                height,
                screen,
                components.len(),
                overflows.len()
            ))
            .into_any_element(),
    );

    for component in &components {
        let bounds = component.get("bounds");
        if bounds.is_none_or(Value::is_null) {
            continue;
        }
        let x = number(bounds, "x");
        let y = number(bounds, "y");
        let w = number(bounds, "width");
        let h = number(bounds, "height");
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let focused = component
            .get("focused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let overflow = component
            .get("overflow")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let border = if overflow {
            rgb(theme::danger_text())
        } else if focused {
            rgb(theme::warning())
        } else {
            rgb(theme::accent())
        };
        let id = component
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("unstable");
        let label = component.get("label").and_then(Value::as_str).unwrap_or("");
        let role = component.get("role").and_then(Value::as_str).unwrap_or("");
        let chip = if label.is_empty() {
            format!("{}  {:.0}x{:.0}", truncate(id, 34), w, h)
        } else {
            format!(
                "{} · {}  {:.0}x{:.0}",
                truncate(id, 30),
                truncate(label, 28),
                w,
                h
            )
        };
        let chip_color = if overflow {
            rgb(theme::danger_text())
        } else if focused {
            rgb(theme::warning())
        } else {
            rgb(theme::text())
        };
        let mut box_el = div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .border_1()
            .border_color(border)
            .child(
                div()
                    .absolute()
                    .top(px(-1.0))
                    .left(px(-1.0))
                    .px_1()
                    .bg(rgb(theme::bg()))
                    .text_color(chip_color)
                    .font_family(theme::FONT_MONO)
                    .text_xs()
                    .child(format!("{chip} {role}")),
            );
        if focused {
            box_el = box_el.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .border_2()
                    .border_color(rgb(theme::warning())),
            );
        }
        children.push(box_el.into_any_element());
    }

    if !overflows.is_empty() {
        let summary = overflows
            .iter()
            .take(4)
            .map(|warning| {
                let id = warning
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("<unstable>");
                let role = warning.get("role").and_then(Value::as_str).unwrap_or("");
                format!("OVERFLOW {id} {role}")
            })
            .collect::<Vec<_>>()
            .join(" | ");
        children.push(
            div()
                .absolute()
                .bottom(px(8.0))
                .left(px(8.0))
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(theme::danger_bg()))
                .text_xs()
                .text_color(rgb(theme::danger_text()))
                .font_family(theme::FONT_MONO)
                .child(summary)
                .into_any_element(),
        );
    }

    div()
        .id("debug.overlay")
        .aria_hidden()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .children(children)
        .into_any_element()
}
