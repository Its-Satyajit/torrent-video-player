use crate::ui::theme;
use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementInputHandler, EntityInputHandler, FocusHandle,
    FontWeight, IntoElement, ObjectFit, Pixels, Point, Render, Role, SharedString, Stateful,
    Styled, UTF16Selection, Window, canvas, div, img, prelude::*, px, relative, rgb, svg,
    utf8_to_utf16_offset, utf16_to_utf8_offset,
};
use std::ops::Range;
use std::path::PathBuf;

/// Single-line editable text field with IME/paste support.
pub struct TextInput {
    id: &'static str,
    focus_handle: FocusHandle,
    text: String,
    placeholder: &'static str,
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, id: &'static str, placeholder: &'static str) -> Self {
        Self {
            id,
            focus_handle: cx.focus_handle(),
            text: String::new(),
            placeholder,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        cx.notify();
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    fn text_len_utf16(&self) -> usize {
        utf8_to_utf16_offset(&self.text, self.text.len())
    }

    fn replace_utf16_range(&mut self, range: Range<usize>, text: &str) {
        let start = utf16_to_utf8_offset(&self.text, range.start);
        let end = utf16_to_utf8_offset(&self.text, range.end);
        self.text.replace_range(start..end, text);
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = utf16_to_utf8_offset(&self.text, range.start);
        let end = utf16_to_utf8_offset(&self.text, range.end);
        let clamped = start.min(self.text.len())..end.min(self.text.len());
        let result = self.text.get(clamped).unwrap_or("").to_string();
        *adjusted_range = Some(range);
        Some(result)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.text_len_utf16();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.text_len_utf16();
        let range = range.unwrap_or(len..len);
        self.replace_utf16_range(range, text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, new_text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text_len_utf16())
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text_len_utf16())
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let focus_for_paint = focus_handle.clone();
        let is_empty = self.text.is_empty();
        let display_text = if is_empty {
            self.placeholder.to_string()
        } else {
            self.text.clone()
        };
        let text_color = if is_empty {
            rgb(theme::TEXT_MUTED)
        } else {
            rgb(theme::TEXT)
        };
        let id = self.id;

        div()
            .id(id)
            .role(Role::TextInput)
            .aria_label(self.placeholder)
            .aria_placeholder(self.placeholder)
            .aria_value(self.text.clone())
            .accessibility_id(id)
            .debug_selector(|| id.to_string())
            .track_focus(&self.focus_handle)
            .on_click(move |_ev, window, cx| {
                window.focus(&focus_handle, cx);
            })
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(34.))
            .px_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::BG))
            .cursor_text()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &focus_for_paint,
                            ElementInputHandler::new(bounds, view),
                            cx,
                        );
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(
                div()
                    .text_color(text_color)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(display_text),
            )
    }
}

/// Small styled button element.
pub fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(theme::ELEVATED))
        .text_color(rgb(theme::TEXT))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::SURFACE)))
        .active(|s| s.bg(rgb(theme::BORDER)))
        .child(label)
}

pub fn primary_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(theme::ACCENT))
        .text_color(rgb(theme::INK))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::ACCENT_HOVER)))
        .active(|s| s.bg(rgb(theme::ACCENT_ACTIVE)))
        .child(label)
}

pub fn danger_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(theme::DANGER_BG))
        .text_color(rgb(theme::TEXT))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::DANGER_HOVER)))
        .child(label)
}

/// Progress bar exposed as an accessibility node with a stable ID.
pub fn accessible_progress_bar(
    id: &'static str,
    label: &'static str,
    fraction: f32,
    value: f64,
    max: f64,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::ProgressIndicator)
        .aria_label(label)
        .aria_numeric_value(value)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(max.max(0.0))
        .accessibility_id(id)
        .debug_selector(|| id.to_string())
        .w_full()
        .child(progress_bar(fraction))
}

pub fn progress_bar(fraction: f32) -> impl IntoElement {
    div()
        .w_full()
        .h(px(8.))
        .rounded_full()
        .bg(rgb(theme::ELEVATED))
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(rgb(theme::ACCENT))
                .w(relative(fraction.clamp(0.0, 1.0))),
        )
}

pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::ELEVATED))
}

/// Poster-style media card used by the Library grid.
pub fn media_card(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    badge: impl Into<SharedString>,
    thumbnail: Option<PathBuf>,
    progress: Option<f32>,
    actions: AnyElement,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let title = title.into();
    let card_label = title.to_string();
    let preview: AnyElement = match thumbnail {
        Some(path) => img(path)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .child(
                svg()
                    .path("icons/play.svg")
                    .size_6()
                    .text_color(rgb(theme::BORDER)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("No preview"),
            )
            .into_any_element(),
    };

    div()
        .id(id)
        .role(Role::Group)
        .aria_label(card_label)
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .w(px(236.0))
        .flex()
        .flex_col()
        .rounded_lg()
        .overflow_hidden()
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::ELEVATED))
        .hover(|style| style.border_color(rgb(theme::ACCENT)))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(132.0))
                .bg(rgb(theme::BG))
                .child(preview)
                .child(
                    div()
                        .absolute()
                        .top_2()
                        .left_2()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::BG))
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child(badge.into()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .flex_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .truncate()
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::TEXT_MUTED))
                        .truncate()
                        .child(subtitle.into()),
                )
                .when_some(progress, |el, fraction| el.child(progress_bar(fraction)))
                .child(div().flex().flex_wrap().gap_2().mt_1().child(actions)),
        )
}
