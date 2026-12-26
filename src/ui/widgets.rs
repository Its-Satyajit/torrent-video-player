use crate::ui::theme;
use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementInputHandler, EntityInputHandler, FocusHandle,
    FontWeight, IntoElement, ObjectFit, Pixels, Point, Render, Role, SharedString, Stateful,
    Styled, Task, UTF16Selection, Window, actions, canvas, div, img, prelude::*, px, relative, rgb,
    rgba, svg, utf8_to_utf16_offset, utf16_to_utf8_offset,
};
use std::time::Duration;

/// Caret blink half-period, in milliseconds.
const CARET_BLINK_MS: u64 = 530;
use gpui_icons::LucideIcon;
use std::ops::Range;
use std::path::PathBuf;

actions!(
    swarmio_text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Home,
        End,
        SelectAll,
        SelectLeft,
        SelectRight,
        Paste
    ]
);

/// Single-line editable text field with caret, selection, IME and clipboard paste support.
pub struct TextInput {
    id: &'static str,
    focus_handle: FocusHandle,
    text: String,
    placeholder: &'static str,
    /// UTF-8 byte offset into `text`, always on a char boundary.
    cursor: usize,
    /// Selection anchor (UTF-8 byte offset); `None` when there is no selection.
    selection_anchor: Option<usize>,
    leading_icon: Option<LucideIcon>,
    large: bool,
    trailing_hint: Option<&'static str>,
    /// Masked inputs show bullets and never expose their value to
    /// accessibility or IME; used for API keys.
    masked: bool,
    /// When set, pasted line breaks become this separator instead of being
    /// stripped, so a single-line field can accept one-per-line lists.
    newline_separator: Option<char>,
    /// Whether the field was focused on the last render.
    focused: bool,
    /// Current caret blink phase while focused.
    caret_on: bool,
    /// Focused-only blink loop; dropped on blur to stop ticking.
    blink_task: Option<Task<()>>,
}

/// Render one Lucide icon through the embedded gpui-icons asset source.
pub fn icon(icon: LucideIcon) -> gpui::Svg {
    svg().path(icon.asset_path())
}

struct TooltipBubble {
    label: SharedString,
}

impl Render for TooltipBubble {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(rgb(theme::surface_elevated()))
            .border_1()
            .border_color(rgb(theme::border()))
            .text_xs()
            .text_color(rgb(theme::text()))
            .child(self.label.clone())
    }
}

/// Hover tooltip builder for icon-only controls and compact buttons.
pub fn tooltip_text(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let label = label.into();
    move |_window, cx| {
        cx.new(|_| TooltipBubble {
            label: label.clone(),
        })
        .into()
    }
}

fn sanitize_single_line(text: &str, newline_separator: Option<char>) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if let Some(separator) = newline_separator
                && !out.is_empty()
                && !out.ends_with(separator)
            {
                out.push(separator);
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        out.push(ch);
    }
    if let Some(separator) = newline_separator {
        while out.ends_with(separator) {
            out.pop();
        }
    }
    out
}

/// Displayed text before and after the caret at a UTF-8 byte offset.
fn split_display_at_caret(text: &str, cursor: usize, masked: bool) -> (String, String) {
    let cursor = cursor.min(text.len());
    let cursor_chars = text[..cursor].chars().count();
    let total_chars = text.chars().count();
    if masked {
        (
            "\u{2022}".repeat(cursor_chars),
            "\u{2022}".repeat(total_chars.saturating_sub(cursor_chars)),
        )
    } else {
        (text[..cursor].to_string(), text[cursor..].to_string())
    }
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, id: &'static str, placeholder: &'static str) -> Self {
        Self {
            id,
            focus_handle: cx.focus_handle(),
            text: String::new(),
            placeholder,
            cursor: 0,
            selection_anchor: None,
            leading_icon: None,
            large: false,
            trailing_hint: None,
            masked: false,
            newline_separator: None,
            focused: false,
            caret_on: true,
            blink_task: None,
        }
    }

    /// Mask the value: render bullets instead of the typed text and never
    /// expose the value through accessibility or IME APIs.
    pub fn with_masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// Turn pasted line breaks into `separator` instead of dropping them, so
    /// a comma-or-newline separated list can be pasted into one line.
    pub fn with_newline_separator(mut self, separator: char) -> Self {
        self.newline_separator = Some(separator);
        self
    }

    fn sanitize_input(&self, text: &str) -> String {
        sanitize_single_line(text, self.newline_separator)
    }

    /// Value displayed on screen (bullets when masked).
    fn displayed_text(&self) -> String {
        if self.masked {
            "\u{2022}".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    /// Render a leading icon inside the field and use the large Discover style.
    pub fn with_leading_icon(mut self, icon: LucideIcon) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    /// Use the taller, roomier field style used by Discover search.
    pub fn with_large_style(mut self) -> Self {
        self.large = true;
        self
    }

    /// Show a subtle keyboard hint at the trailing edge of the field.
    pub fn with_trailing_hint(mut self, hint: &'static str) -> Self {
        self.trailing_hint = Some(hint);
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = self.sanitize_input(&text.into());
        self.cursor = self.text.len();
        self.selection_anchor = None;
        self.caret_on = true;
        cx.notify();
    }

    /// Split the displayed value at the caret so the render can place the
    /// caret between the two halves. Masked values split as bullets.
    fn caret_segments(&self) -> (String, String) {
        split_display_at_caret(&self.text, self.cursor, self.masked)
    }

    /// Restart the caret blink loop while the field is focused.
    fn start_blink_task(&mut self, cx: &mut Context<Self>) {
        if self.blink_task.is_some() {
            return;
        }
        self.blink_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(CARET_BLINK_MS))
                    .await;
                let keep_going = this.update(cx, |input, cx| {
                    if !input.focused {
                        return false;
                    }
                    input.caret_on = !input.caret_on;
                    cx.notify();
                    true
                });
                if !matches!(keep_going, Ok(true)) {
                    break;
                }
            }
        }));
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

    fn selection_range(&self) -> Option<Range<usize>> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            None
        } else {
            Some(anchor.min(self.cursor)..anchor.max(self.cursor))
        }
    }

    fn selected_range_utf16(&self) -> Range<usize> {
        let range = self.selection_range().unwrap_or(self.cursor..self.cursor);
        utf8_to_utf16_offset(&self.text, range.start)..utf8_to_utf16_offset(&self.text, range.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.text[..offset]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.text[offset..]
            .char_indices()
            .nth(1)
            .map(|(index, _)| offset + index)
            .unwrap_or(self.text.len())
    }

    fn replace_utf8_range(&mut self, range: Range<usize>, text: &str) {
        let text = self.sanitize_input(text);
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len()).max(start);
        self.text.replace_range(start..end, &text);
        self.cursor = start + text.len();
        self.selection_anchor = None;
        self.caret_on = true;
    }

    fn replace_utf16_range(&mut self, range: Range<usize>, text: &str) {
        let start = utf16_to_utf8_offset(&self.text, range.start);
        let end = utf16_to_utf8_offset(&self.text, range.end);
        let start = start.min(self.text.len());
        let end = end.min(self.text.len()).max(start);
        self.replace_utf8_range(start..end, text);
    }

    fn insert_text(&mut self, text: &str) -> bool {
        let text = self.sanitize_input(text);
        if text.is_empty() {
            return false;
        }
        let range = self.selection_range().unwrap_or(self.cursor..self.cursor);
        self.replace_utf8_range(range, &text);
        true
    }

    fn delete_selection(&mut self) -> bool {
        let Some(range) = self.selection_range() else {
            return false;
        };
        self.replace_utf8_range(range, "");
        true
    }

    fn collapse_selection_to(&mut self, offset: usize) {
        self.cursor = offset;
        self.selection_anchor = None;
        self.caret_on = true;
    }

    fn move_cursor(&mut self, target: usize, extend_selection: bool) {
        self.caret_on = true;
        if extend_selection {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.cursor);
            }
            self.cursor = target;
            if self.selection_anchor == Some(self.cursor) {
                self.selection_anchor = None;
            }
        } else {
            self.collapse_selection_to(target);
        }
    }

    fn handle_backspace(&mut self, _: &Backspace, _window: &mut Window, cx: &mut Context<Self>) {
        let changed = if self.delete_selection() {
            true
        } else if self.cursor > 0 {
            let previous = self.previous_boundary(self.cursor);
            self.replace_utf8_range(previous..self.cursor, "");
            true
        } else {
            false
        };
        if changed {
            cx.notify();
        }
    }

    fn handle_delete(&mut self, _: &Delete, _window: &mut Window, cx: &mut Context<Self>) {
        let changed = if self.delete_selection() {
            true
        } else if self.cursor < self.text.len() {
            let next = self.next_boundary(self.cursor);
            self.replace_utf8_range(self.cursor..next, "");
            true
        } else {
            false
        };
        if changed {
            cx.notify();
        }
    }

    fn handle_left(&mut self, _: &Left, _window: &mut Window, cx: &mut Context<Self>) {
        let target = if let Some(range) = self.selection_range() {
            range.start
        } else if self.cursor > 0 {
            self.previous_boundary(self.cursor)
        } else {
            0
        };
        self.collapse_selection_to(target);
        cx.notify();
    }

    fn handle_right(&mut self, _: &Right, _window: &mut Window, cx: &mut Context<Self>) {
        let target = if let Some(range) = self.selection_range() {
            range.end
        } else if self.cursor < self.text.len() {
            self.next_boundary(self.cursor)
        } else {
            self.text.len()
        };
        self.collapse_selection_to(target);
        cx.notify();
    }

    fn handle_home(&mut self, _: &Home, _window: &mut Window, cx: &mut Context<Self>) {
        self.collapse_selection_to(0);
        cx.notify();
    }

    fn handle_end(&mut self, _: &End, _window: &mut Window, cx: &mut Context<Self>) {
        self.collapse_selection_to(self.text.len());
        cx.notify();
    }

    fn handle_select_all(&mut self, _: &SelectAll, _window: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = Some(0);
        self.cursor = self.text.len();
        self.caret_on = true;
        cx.notify();
    }

    fn handle_select_left(&mut self, _: &SelectLeft, _window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.cursor > 0 {
            self.previous_boundary(self.cursor)
        } else {
            0
        };
        self.move_cursor(target, true);
        cx.notify();
    }

    fn handle_select_right(
        &mut self,
        _: &SelectRight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = if self.cursor < self.text.len() {
            self.next_boundary(self.cursor)
        } else {
            self.text.len()
        };
        self.move_cursor(target, true);
        cx.notify();
    }

    fn handle_paste(&mut self, _: &Paste, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if self.insert_text(&text) {
            cx.notify();
        }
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
        let start = utf16_to_utf8_offset(&self.text, range.start).min(self.text.len());
        let end = utf16_to_utf8_offset(&self.text, range.end)
            .min(self.text.len())
            .max(start);
        *adjusted_range = Some(range);
        if self.masked {
            // IME and coarse accessibility must not read the secret.
            let count = self.text[start..end].chars().count();
            return Some("\u{2022}".repeat(count));
        }
        Some(self.text[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.selected_range_utf16(),
            reversed: self
                .selection_anchor
                .is_some_and(|anchor| anchor > self.cursor),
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
        let range = range.unwrap_or_else(|| self.selected_range_utf16());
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let focus_for_paint = focus_handle.clone();
        let focused = focus_handle.is_focused(window);
        if focused != self.focused {
            self.focused = focused;
            self.caret_on = true;
            if !focused {
                self.blink_task = None;
            }
        }
        if focused {
            self.start_blink_task(cx);
        }
        let show_caret = focused && self.caret_on;
        let is_empty = self.text.is_empty();
        let display_text = if is_empty {
            self.placeholder.to_string()
        } else {
            self.displayed_text()
        };
        let aria_value = if self.masked {
            if is_empty {
                String::new()
            } else {
                display_text.clone()
            }
        } else {
            self.text.clone()
        };
        let text_color = if is_empty {
            rgb(theme::text_muted())
        } else {
            rgb(theme::text())
        };
        let id = self.id;
        let large = self.large;
        let leading_icon = self.leading_icon;
        let trailing_hint = self.trailing_hint;

        let mut field = div()
            .id(id)
            .role(Role::TextInput)
            .aria_label(self.placeholder)
            .aria_placeholder(self.placeholder)
            .aria_value(aria_value)
            .accessibility_id(id)
            .debug_selector(|| id.to_string())
            .key_context("TextInput")
            .track_focus(&self.focus_handle)
            .on_click(move |_ev, window, cx| {
                window.focus(&focus_handle, cx);
            })
            .on_action(cx.listener(Self::handle_backspace))
            .on_action(cx.listener(Self::handle_delete))
            .on_action(cx.listener(Self::handle_left))
            .on_action(cx.listener(Self::handle_right))
            .on_action(cx.listener(Self::handle_home))
            .on_action(cx.listener(Self::handle_end))
            .on_action(cx.listener(Self::handle_select_all))
            .on_action(cx.listener(Self::handle_select_left))
            .on_action(cx.listener(Self::handle_select_right))
            .on_action(cx.listener(Self::handle_paste))
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .h(px(34.))
            .px_3()
            .rounded(px(theme::RADIUS_MD))
            .border_1()
            .border_color(rgba(theme::text_alpha(0x1F)))
            // Inputs share the glass material of the rest of the controls.
            .bg(rgba(theme::control_glass()))
            .backdrop_blur(px(12.0))
            .focus(|style| style.border_color(rgb(theme::focus())))
            .cursor_text();
        if large {
            field = field
                .h(px(52.0))
                .px_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgba(theme::control_glass_strong()))
                .backdrop_blur(px(16.0))
                .border_color(rgba(theme::text_alpha(0x24)));
        }
        field = field.child(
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
        );
        if let Some(leading_icon) = leading_icon {
            field = field.child(
                svg()
                    .path(leading_icon.asset_path())
                    .size(px(20.0))
                    .flex_none()
                    .text_color(rgb(theme::text_muted())),
            );
        }
        let caret_height = if large { 24.0 } else { 18.0 };
        let caret = || {
            div()
                .flex_none()
                .w(px(2.0))
                .h(px(caret_height))
                .rounded_full()
                .bg(rgb(theme::text()))
        };
        let mut text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .text_color(text_color)
            .whitespace_nowrap()
            .overflow_hidden();
        if is_empty {
            if show_caret {
                text = text.child(caret());
            }
            text = text.child(self.placeholder);
        } else if show_caret {
            let (before, after) = self.caret_segments();
            if !before.is_empty() {
                text = text.child(div().flex_none().whitespace_nowrap().child(before));
            }
            text = text.child(caret());
            if !after.is_empty() {
                text = text.child(div().flex_none().whitespace_nowrap().child(after));
            }
        } else {
            text = text.child(display_text);
        }
        if large {
            text = text.text_base();
        }
        field = field.child(text);
        if let Some(hint) = trailing_hint {
            field = field.child(
                div()
                    .flex_none()
                    .px_2()
                    .py_0p5()
                    .rounded(px(theme::RADIUS_SM))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(hint),
            );
        }
        field
    }
}

#[derive(Clone, Copy)]
enum ButtonVariant {
    Default,
    Primary,
    Danger,
    Ghost,
}

fn button_fg(variant: ButtonVariant) -> u32 {
    match variant {
        ButtonVariant::Primary => theme::ink(),
        ButtonVariant::Ghost => theme::text_muted(),
        ButtonVariant::Default | ButtonVariant::Danger => theme::text(),
    }
}

fn build_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: Option<LucideIcon>,
    variant: ButtonVariant,
) -> Stateful<Div> {
    let leading = icon_kind.map(|icon_kind| {
        icon(icon_kind)
            .size(px(15.0))
            .text_color(rgb(button_fg(variant)))
            .into_any_element()
    });
    build_button_with_leading(id, label, leading, variant)
}

fn build_button_with_leading(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    leading: Option<AnyElement>,
    variant: ButtonVariant,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(crate::ui::layout::CONTROL_HEIGHT));
    el = match variant {
        ButtonVariant::Default => el
            .px(px(13.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgba(theme::control_glass()))
            .backdrop_blur(px(12.0))
            .text_color(rgb(theme::text()))
            .border_1()
            .border_color(rgba(theme::text_alpha(0x1F)))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgba(theme::control_glass_strong()))
                    .border_color(rgba(theme::text_alpha(0x33)))
            })
            .active(|s| s.bg(rgb(theme::surface_hover()))),
        ButtonVariant::Primary => el
            .px(px(14.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgba(theme::with_alpha(theme::accent(), 0xE0)))
            .backdrop_blur(px(12.0))
            .text_color(rgb(theme::ink()))
            .border_1()
            .border_color(rgb(theme::accent()))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgb(theme::accent_hover()))
                    .border_color(rgb(theme::accent_hover()))
            })
            .active(|s| s.bg(rgb(theme::accent_active()))),
        ButtonVariant::Danger => el
            .px(px(13.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgb(theme::danger_bg()))
            .text_color(rgb(theme::text()))
            .border_1()
            .border_color(rgba(theme::danger_alpha(0x33)))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| s.bg(rgb(theme::danger_hover()))),
        ButtonVariant::Ghost => el
            .px(px(10.0))
            .rounded(px(theme::RADIUS_MD))
            .border_1()
            .border_color(rgba(0x00000000))
            .text_sm()
            .text_color(rgb(theme::text_muted()))
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgb(theme::surface_elevated()))
                    .text_color(rgb(theme::text()))
            }),
    };
    if let Some(leading) = leading {
        el = el.child(leading).child(label);
    } else {
        el = el.child(label);
    }
    crate::ui::animation::interactions::press_feedback(crate::ui::components::focusable(el))
}

fn button_with_loading_variant(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    loading: bool,
    icon_kind: LucideIcon,
    variant: ButtonVariant,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let leading = if loading {
        crate::ui::animation::spinner::spinner(
            format!("{id_string}.spinner"),
            15.0,
            rgb(button_fg(variant)),
        )
    } else {
        icon(icon_kind)
            .size(px(15.0))
            .text_color(rgb(button_fg(variant)))
            .into_any_element()
    };
    build_button_with_leading(id, label, Some(leading), variant)
}

/// Button whose leading icon switches to an animated spinner while loading.
pub fn button_with_loading_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    loading: bool,
    icon_kind: LucideIcon,
    primary: bool,
) -> Stateful<Div> {
    button_with_loading_variant(
        id,
        label,
        loading,
        icon_kind,
        if primary {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Default
        },
    )
}

/// Destructive button whose leading icon becomes a spinner while running.
pub fn danger_button_with_loading_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    loading: bool,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    button_with_loading_variant(id, label, loading, icon_kind, ButtonVariant::Danger)
}

/// Small styled button element.
pub fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    build_button(id, label, None, ButtonVariant::Default)
}

/// Default button with a leading icon.
pub fn button_with_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    build_button(id, label, Some(icon_kind), ButtonVariant::Default)
}

pub fn primary_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    build_button(id, label, None, ButtonVariant::Primary)
}

/// Primary button with a leading icon.
pub fn primary_button_with_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    build_button(id, label, Some(icon_kind), ButtonVariant::Primary)
}

pub fn danger_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    build_button(id, label, None, ButtonVariant::Danger)
}

/// Destructive button with a leading icon.
pub fn danger_button_with_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    build_button(id, label, Some(icon_kind), ButtonVariant::Danger)
}

/// Ghost button with a leading icon.
pub fn ghost_button_with_icon(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    build_button(id, label, Some(icon_kind), ButtonVariant::Ghost)
}

/// Square icon-only button for familiar actions. Always carries an accessible
/// name and hover tooltip; use a text button when the action could be unclear.
pub fn icon_only_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label: SharedString = label.into();
    let debug_id = id_string.clone();
    let el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(crate::ui::layout::CONTROL_HEIGHT))
        .rounded(px(theme::RADIUS_MD))
        .bg(rgb(theme::surface_elevated()))
        .border_1()
        .border_color(rgb(theme::border()))
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgb(theme::surface_hover()))
                .border_color(rgba(theme::text_alpha(0x24)))
        })
        .active(|s| s.bg(rgb(theme::surface_hover())))
        .tooltip(tooltip_text(label))
        .child(
            icon(icon_kind)
                .size(px(16.0))
                .text_color(rgb(theme::text())),
        );
    crate::ui::animation::interactions::press_feedback(crate::ui::components::focusable(el))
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
    progress_bar_with_colors(
        fraction,
        rgb(theme::accent_soft()),
        rgb(theme::surface_elevated()),
    )
}

/// Progress bar drawn on top of artwork or video, where it keeps the fixed
/// light media colors in both app appearances.
pub fn progress_bar_on_media(fraction: f32) -> impl IntoElement {
    progress_bar_with_colors(
        fraction,
        rgb(theme::MEDIA_ACCENT),
        rgba(theme::media_alpha(0x40)),
    )
}

fn progress_bar_with_colors(
    fraction: f32,
    fill_color: gpui::Rgba,
    track_color: gpui::Rgba,
) -> impl IntoElement {
    let fraction = fraction.clamp(0.0, 1.0);
    let fill = div()
        .h_full()
        .rounded_full()
        .bg(fill_color)
        .w(relative(fraction));
    // A video that has only just started would otherwise render a sub-pixel
    // sliver that looks identical to no progress at all.
    let fill = if fraction > 0.0 {
        fill.min_w(px(4.0))
    } else {
        fill
    };
    div()
        .w_full()
        .h(px(6.0))
        .rounded_full()
        .border_1()
        .border_color(rgb(theme::border()))
        .bg(track_color)
        .child(fill)
}

/// Glass surface for floating chrome (menus, popovers, dialogs, top bar): the
/// translucent fill from the theme plus a hairline border. Kept as a helper so
/// the treatment stays identical everywhere and stays reversible.
pub fn glass_surface() -> Div {
    div()
        .bg(rgba(theme::glass_strong()))
        .backdrop_blur(px(20.0))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
}

pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(theme::RADIUS_LG))
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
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
                icon(LucideIcon::Image)
                    .size(px(22.0))
                    .text_color(rgb(theme::text_muted())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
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
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgb(theme::elevated()))
        .hover(|style| style.border_color(rgb(theme::accent())))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(132.0))
                .bg(rgb(theme::bg()))
                .child(preview)
                .child(
                    div()
                        .absolute()
                        .top_2()
                        .left_2()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::bg()))
                        .text_xs()
                        .text_color(rgb(theme::text()))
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
                        .text_color(rgb(theme::text()))
                        .truncate()
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(subtitle.into()),
                )
                .when_some(progress, |el, fraction| el.child(progress_bar(fraction)))
                .child(div().flex().flex_wrap().gap_2().mt_1().child(actions)),
        )
}

/// Portrait poster card used by the media-library sections.
#[allow(clippy::too_many_arguments)]
pub fn poster_card(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    extra: Option<String>,
    badge: impl Into<SharedString>,
    poster: Option<PathBuf>,
    progress: Option<f32>,
    actions: AnyElement,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let title = title.into();
    let card_label = title.to_string();
    let preview: AnyElement = match poster {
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
                icon(LucideIcon::Image)
                    .size(px(22.0))
                    .text_color(rgb(theme::text_muted())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("No poster"),
            )
            .into_any_element(),
    };
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(card_label)
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .w(px(176.0))
        .flex()
        .flex_col()
        .rounded_lg()
        .overflow_hidden()
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgb(theme::elevated()))
        .hover(|style| style.border_color(rgb(theme::accent())))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(252.0))
                .bg(rgb(theme::bg()))
                .child(preview)
                .child(
                    div()
                        .absolute()
                        .top_2()
                        .left_2()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::bg()))
                        .text_xs()
                        .text_color(rgb(theme::text()))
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
                        .text_color(rgb(theme::text()))
                        .truncate()
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(subtitle.into()),
                )
                .when_some(extra, |el, extra| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(extra),
                    )
                })
                .when_some(progress, |el, fraction| el.child(progress_bar(fraction)))
                .child(div().flex().flex_wrap().gap_2().mt_1().child(actions)),
        )
}

/// Quiet secondary action with no fill until hovered.
pub fn ghost_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    build_button(id, label, None, ButtonVariant::Ghost)
}

/// Section heading row used on Home, Library and Downloads.
pub fn section_header(
    id: &'static str,
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> Stateful<Div> {
    let title = title.into();
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id)
        .debug_selector(|| id.to_string())
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::text()))
                .child(title),
        )
        .when_some(action, |el, action| el.child(action))
}

/// Guided empty state with an optional primary action.
pub fn empty_state(
    id: &'static str,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> Stateful<Div> {
    let title = title.into();
    let body = body.into();
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id)
        .debug_selector(|| id.to_string())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_8()
        .rounded(px(theme::RADIUS_XL))
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(48.0))
                .rounded_full()
                .bg(rgba(theme::accent_alpha(0x1A)))
                .border_1()
                .border_color(rgba(theme::accent_alpha(0x4D)))
                .child(
                    icon(LucideIcon::Clapperboard)
                        .size(px(21.0))
                        .text_color(rgb(theme::accent())),
                ),
        )
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::text()))
                .child(title),
        )
        .child(
            div()
                .max_w(px(460.0))
                .text_center()
                .text_sm()
                .text_color(rgb(theme::text_muted()))
                .child(body),
        )
        .when_some(action, |el, action| el.child(action))
}

/// Selectable filter/sort chip with toggled accessibility state.
/// Muted, non-interactive label for a library item whose source is gone: it
/// says why there is no Play button instead of leaving an inert card.
pub fn source_unavailable_label(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    div()
        .id(id)
        .role(Role::Label)
        .aria_label("Source unavailable: this item has no saved magnet link or torrent address")
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .h(px(30.0))
        .px(px(2.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::text_muted()))
        .tooltip(tooltip_text(
            "Source unavailable: the torrent and its saved magnet or torrent link are both gone. Details and Remove still work.",
        ))
        .child("Source unavailable")
}

pub fn chip(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
) -> Stateful<Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(active)
        .aria_toggled(gpui::Toggled::from(active))
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(theme::RADIUS_MD))
        .text_sm()
        .cursor_pointer()
        .child(label);
    if active {
        el = el
            .bg(rgb(theme::selected_bg()))
            .text_color(rgb(theme::text()))
            .border_1()
            .border_color(rgb(theme::accent()));
    } else {
        el = el
            .bg(rgb(theme::surface_elevated()))
            .text_color(rgb(theme::text_muted()))
            .border_1()
            .border_color(rgb(theme::border()))
            .hover(|s| {
                s.bg(rgb(theme::surface_hover()))
                    .text_color(rgb(theme::text()))
            });
    }
    crate::ui::animation::interactions::press_feedback(crate::ui::components::focusable(el))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caret_segments_split_at_utf8_offsets() {
        // Cursor before, inside and after a multi-byte string.
        assert_eq!(
            split_display_at_caret("aé😀z", 0, false),
            (String::new(), "aé😀z".to_string())
        );
        assert_eq!(
            split_display_at_caret("aé😀z", 1, false),
            ("a".to_string(), "é😀z".to_string())
        );
        // "é" is 2 bytes and "😀" is 4 bytes.
        assert_eq!(
            split_display_at_caret("aé😀z", 3, false),
            ("aé".to_string(), "😀z".to_string())
        );
        assert_eq!(
            split_display_at_caret("aé😀z", "aé😀z".len(), false),
            ("aé😀z".to_string(), String::new())
        );
    }

    #[test]
    fn pasted_line_breaks_become_the_configured_separator() {
        assert_eq!(
            sanitize_single_line("http://a/x.py\r\nhttp://b/y.py\n\nhttp://c/z.py", Some(',')),
            "http://a/x.py,http://b/y.py,http://c/z.py"
        );
        assert_eq!(sanitize_single_line("a\nb\n", Some(',')), "a,b");
        assert_eq!(sanitize_single_line("a\nb", None), "ab");
    }

    #[test]
    fn masked_caret_segments_keep_one_bullet_per_character() {
        let text = "aé😀";
        let (before, after) = split_display_at_caret(text, 3, true);
        assert_eq!(before, "\u{2022}\u{2022}");
        assert_eq!(after, "\u{2022}");
        assert!(!before.contains('a') && !after.contains('é'));
        assert_eq!(
            split_display_at_caret("", 0, true),
            (String::new(), String::new())
        );
    }
}
