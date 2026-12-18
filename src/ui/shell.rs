use crate::app::AppView;
use crate::core::state::Screen;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::icon;
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgb, rgba};
use gpui_icons::LucideIcon;

const COMPACT_NAV_BREAKPOINT: f32 = 720.0;

impl AppView {
    pub(crate) fn render_top_nav(
        &self,
        current: Screen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = window.viewport_size().width.as_f32() < COMPACT_NAV_BREAKPOINT;
        let nav_items = [
            (Screen::Home, "Home", "nav.home", LucideIcon::House),
            (
                Screen::Search,
                "Discover",
                "nav.search",
                LucideIcon::Compass,
            ),
            (
                Screen::Library,
                "Library",
                "nav.library",
                LucideIcon::Library,
            ),
            (
                Screen::Downloads,
                "Downloads",
                "nav.downloads",
                LucideIcon::Download,
            ),
        ];

        let brand = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::ACCENT))
                    .child(
                        icon(LucideIcon::Clapperboard)
                            .size(px(16.0))
                            .text_color(rgb(theme::INK)),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(if compact {
                        "TVP"
                    } else {
                        "Torrent Video Player"
                    }),
            );

        let center = if compact {
            div().flex_1()
        } else {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_1()
                .children(nav_items.into_iter().map(|(screen, label, id, icon_kind)| {
                    self.top_nav_link(screen, label, id, icon_kind, current, cx)
                }))
        };

        let add_video = div()
            .id("shell.add_video")
            .role(gpui::Role::Button)
            .aria_label("Add Video")
            .accessibility_id("shell.add_video")
            .debug_selector(|| "shell.add_video".to_string())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(34.0))
            .when(compact, |el| el.w(px(34.0)))
            .when(!compact, |el| el.px(px(12.0)))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgb(theme::ACCENT))
            .text_color(rgb(theme::INK))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)))
            .active(|style| style.bg(rgb(theme::ACCENT_ACTIVE)))
            .child(
                icon(LucideIcon::Plus)
                    .size(px(15.0))
                    .text_color(rgb(theme::INK)),
            )
            .when(!compact, |el| el.child("Add Video"))
            .on_click(cx.listener(|view, _, window, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.open_add_video(window, cx);
            }));

        let search_action = self
            .top_nav_icon_button(
                "topnav.search",
                "Search",
                LucideIcon::Search,
                current == Screen::Search || current == Screen::SearchPlugins,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.coordinator.navigate(Screen::Search);
                cx.notify();
            }));
        let settings_action = self
            .top_nav_icon_button(
                "nav.settings",
                "Settings",
                LucideIcon::Settings,
                current == Screen::Settings,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.coordinator.navigate(Screen::Settings);
                cx.notify();
            }));
        let profile_action = self
            .top_nav_icon_button(
                "topnav.profile",
                "Local profile",
                LucideIcon::User,
                self.profile_menu_open,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.profile_menu_open = !view.profile_menu_open;
                view.topnav_menu_open = false;
                cx.notify();
            }));

        let mut right = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(add_video)
            .child(search_action);
        if !compact {
            right = right.child(settings_action);
        }
        right = right.child(profile_action);
        if compact {
            let menu_button = self
                .top_nav_icon_button(
                    "topnav.menu",
                    "Menu",
                    LucideIcon::Menu,
                    self.topnav_menu_open,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.topnav_menu_open = !view.topnav_menu_open;
                    view.profile_menu_open = false;
                    cx.notify();
                }));
            right = right.child(menu_button);
        }

        div()
            .id("topnav")
            .role(gpui::Role::Navigation)
            .aria_label("Primary navigation")
            .accessibility_id("topnav")
            .debug_selector(|| "topnav".to_string())
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .h(px(layout::TOP_NAV_HEIGHT))
            .flex_shrink_0()
            .px_5()
            .bg(gpui::rgba(0x0B0B0FF2))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(brand)
            .child(center)
            .child(right)
            .into_any_element()
    }

    fn top_nav_link(
        &self,
        screen: Screen,
        label: &'static str,
        id: &'static str,
        icon_kind: LucideIcon,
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
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .aria_toggled(gpui::Toggled::from(selected))
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .items_center()
            .gap(px(7.0))
            .px(px(13.0))
            .py(px(7.0))
            .rounded(px(theme::RADIUS_MD))
            .text_sm()
            .font_weight(if selected {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(fg))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::SURFACE)).text_color(rgb(theme::TEXT)))
            .when(selected, |el| {
                el.bg(rgb(theme::SELECTED_BG))
                    .border_1()
                    .border_color(rgba(0x8B5CF666))
            })
            .child(icon(icon_kind).size(px(15.0)).text_color(rgb(fg)))
            .child(label)
            .on_click(cx.listener(move |view, _, _, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.coordinator.navigate(screen);
                cx.notify();
            }))
            .into_any_element()
    }

    fn top_nav_icon_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon_kind: LucideIcon,
        selected: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let fg = if selected {
            theme::ACCENT
        } else {
            theme::TEXT_MUTED
        };
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .aria_toggled(gpui::Toggled::from(selected))
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .items_center()
            .justify_center()
            .size(px(34.0))
            .rounded(px(theme::RADIUS_MD))
            .cursor_pointer()
            .text_color(rgb(fg))
            .hover(|style| style.bg(rgb(theme::SURFACE)).text_color(rgb(theme::TEXT)))
            .when(selected, |el| el.bg(rgb(theme::SELECTED_BG)))
            .child(icon(icon_kind).size(px(17.0)).text_color(rgb(fg)))
    }

    pub(crate) fn render_profile_menu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let item = |label: &'static str, id: &'static str, icon_kind: LucideIcon| {
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(label)
                .accessibility_id(id)
                .debug_selector(move || id.to_string())
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(theme::RADIUS_MD))
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::ELEVATED)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            icon(icon_kind)
                                .size(px(15.0))
                                .text_color(rgb(theme::TEXT_MUTED)),
                        )
                        .child(label),
                )
        };
        let mut panel = div()
            .id("topnav.profile_menu")
            .role(gpui::Role::Group)
            .aria_label("Local profile")
            .accessibility_id("topnav.profile_menu")
            .debug_selector(|| "topnav.profile_menu".to_string())
            .absolute()
            .top(px(layout::TOP_NAV_HEIGHT + 8.0))
            .right(px(20.0))
            .w(px(230.0))
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgba(theme::SUBTLE_BORDER))
            .occlude()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px_2()
                    .pb_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(32.0))
                            .rounded_full()
                            .bg(rgba(0x8B5CF624))
                            .border_1()
                            .border_color(rgba(0x8B5CF659))
                            .child(
                                icon(LucideIcon::User)
                                    .size(px(15.0))
                                    .text_color(rgb(theme::ACCENT)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT))
                                    .child("Local profile"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child("No account needed"),
                            ),
                    ),
            );
        for (label, id, screen, menu_icon) in [
            (
                "History",
                "topnav.profile.history",
                Screen::History,
                LucideIcon::RotateCcwClock,
            ),
            (
                "Search plugins",
                "topnav.profile.plugins",
                Screen::SearchPlugins,
                LucideIcon::Plug,
            ),
            (
                "Settings",
                "topnav.profile.settings",
                Screen::Settings,
                LucideIcon::Settings,
            ),
        ] {
            panel = panel.child(item(label, id, menu_icon).on_click(cx.listener(
                move |view, _, _, cx| {
                    view.profile_menu_open = false;
                    view.topnav_menu_open = false;
                    view.coordinator.navigate(screen);
                    cx.notify();
                },
            )));
        }
        panel
            .child(
                div()
                    .px_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "Torrent Video Player v{}",
                        env!("CARGO_PKG_VERSION")
                    )),
            )
            .into_any_element()
    }

    pub(crate) fn render_compact_nav_menu(
        &mut self,
        current: Screen,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nav_items = [
            (Screen::Home, "Home", "nav.home", LucideIcon::House),
            (
                Screen::Search,
                "Discover",
                "nav.search",
                LucideIcon::Compass,
            ),
            (
                Screen::Library,
                "Library",
                "nav.library",
                LucideIcon::Library,
            ),
            (
                Screen::Downloads,
                "Downloads",
                "nav.downloads",
                LucideIcon::Download,
            ),
            (
                Screen::History,
                "History",
                "topnav.menu.history",
                LucideIcon::RotateCcwClock,
            ),
            (
                Screen::Settings,
                "Settings",
                "topnav.menu.settings",
                LucideIcon::Settings,
            ),
            (
                Screen::SearchPlugins,
                "Search plugins",
                "topnav.menu.plugins",
                LucideIcon::Plug,
            ),
        ];
        div()
            .id("topnav.menu_panel")
            .role(gpui::Role::Group)
            .aria_label("Navigation menu")
            .accessibility_id("topnav.menu_panel")
            .debug_selector(|| "topnav.menu_panel".to_string())
            .absolute()
            .top(px(layout::TOP_NAV_HEIGHT))
            .left_0()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_4()
            .bg(rgb(theme::SURFACE))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .occlude()
            .children(nav_items.into_iter().map(|(screen, label, id, icon_kind)| {
                let selected = current == screen
                    || (screen == Screen::Home && current == Screen::History)
                    || (screen == Screen::Search && current == Screen::SearchPlugins);
                div()
                    .id(id)
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .aria_selected(selected)
                    .accessibility_id(id)
                    .debug_selector(move || id.to_string())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(theme::RADIUS_MD))
                    .text_sm()
                    .text_color(rgb(theme::TEXT))
                    .when(selected, |el| {
                        el.bg(rgba(0x8B5CF624))
                            .border_1()
                            .border_color(rgba(0x8B5CF666))
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::ELEVATED)))
                    .child(icon(icon_kind).size(px(16.0)).text_color(rgb(if selected {
                        theme::ACCENT
                    } else {
                        theme::TEXT_MUTED
                    })))
                    .child(label)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.topnav_menu_open = false;
                        view.profile_menu_open = false;
                        view.coordinator.navigate(screen);
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }
}
