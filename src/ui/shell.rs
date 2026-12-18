use crate::app::AppView;
use crate::core::state::Screen;
use crate::ui::layout;
use crate::ui::theme;
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgb, svg};

impl AppView {
    pub(crate) fn render_sidebar(
        &self,
        current: Screen,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nav_items = [
            (Screen::Home, "Home", "icons/house.svg", "nav.home"),
            (Screen::Search, "Search", "icons/search.svg", "nav.search"),
            (
                Screen::Library,
                "Library",
                "icons/library.svg",
                "nav.library",
            ),
            (
                Screen::Downloads,
                "Downloads",
                "icons/download.svg",
                "nav.downloads",
            ),
        ];

        let mut sidebar = div()
            .id("sidebar")
            .role(gpui::Role::Navigation)
            .aria_label("Primary navigation")
            .accessibility_id("sidebar")
            .debug_selector(|| "sidebar".to_string())
            .flex()
            .flex_col()
            .w(px(layout::SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(theme::SIDEBAR))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .px_3()
            .py_4()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .pb_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(32.0))
                            .rounded(px(theme::RADIUS_MD))
                            .bg(rgb(theme::ACCENT))
                            .child(
                                svg()
                                    .path("icons/play.svg")
                                    .size_4()
                                    .text_color(rgb(theme::INK)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT))
                                    .child("Torrent Video Player"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child("Stream while downloading"),
                            ),
                    ),
            )
            // Prominent, always-available primary action.
            .child(
                div()
                    .id("shell.add_video")
                    .role(gpui::Role::Button)
                    .aria_label("Add Video")
                    .accessibility_id("shell.add_video")
                    .debug_selector(|| "shell.add_video".to_string())
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .w_full()
                    .mb_3()
                    .py_2()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::ACCENT))
                    .text_color(rgb(theme::INK))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)))
                    .active(|style| style.bg(rgb(theme::ACCENT_ACTIVE)))
                    .child("+  Add Video")
                    .on_click(cx.listener(|view, _, window, cx| view.open_add_video(window, cx))),
            );

        for (screen, label, icon_path, id) in nav_items {
            sidebar = sidebar.child(self.sidebar_item(screen, label, icon_path, id, current, cx));
        }

        // Keep primary navigation grouped and Settings anchored at the bottom.
        sidebar = sidebar
            .child(div().flex_1())
            .child(self.sidebar_item(
                Screen::Settings,
                "Settings",
                "icons/settings.svg",
                "nav.settings",
                current,
                cx,
            ))
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            );

        sidebar.into_any_element()
    }

    fn sidebar_item(
        &self,
        screen: Screen,
        label: &'static str,
        icon_path: &'static str,
        id: &'static str,
        current: Screen,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = current == screen
            || (screen == Screen::Home && current == Screen::History)
            || (screen == Screen::Search && current == Screen::SearchPlugins);
        let fg = if selected {
            theme::ACCENT
        } else {
            theme::TEXT_MUTED
        };
        let mut item = div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .px_3()
            .py_2()
            .rounded(px(theme::RADIUS_MD))
            .cursor_pointer()
            .text_sm()
            .text_color(rgb(fg))
            .hover(|style| style.bg(rgb(theme::SURFACE)).text_color(rgb(theme::TEXT)))
            .child(svg().path(icon_path).size(px(18.0)).text_color(rgb(fg)))
            .child(div().child(label));
        if selected {
            item = item
                .bg(rgb(theme::SELECTED_BG))
                .font_weight(FontWeight::MEDIUM)
                .border_l_2()
                .border_color(rgb(theme::ACCENT));
        }
        item.on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.navigate(screen);
            cx.notify();
        }))
        .into_any_element()
    }
}
