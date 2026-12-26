//! Application shell: the persistent left navigation rail and the workspace
//! context bar that carries the global actions.
//!
//! Layout contract (spec section 22.3): a full-height 232 px sidebar holds the
//! application identity, the primary destinations and a quieter utility group;
//! the workspace to its right starts with a 52 px context bar whose trailing
//! edge holds the four global actions in a fixed order (Add Video, Discover
//! search, theme toggle, profile menu). Page titles and page-specific actions
//! live in the page headers, never here.

use crate::app::AppView;
use crate::core::state::Screen;
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{icon, tooltip_text};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, FontWeight, Role, Stateful, Toggled, Window, div,
    prelude::*, px, rgb, rgba,
};
use gpui_icons::LucideIcon;

/// Below this width the sidebar collapses into an overlay drawer opened from
/// the context bar. Measured: the 232 px rail plus a usable content column
/// fits from 1280 px up.
pub(crate) const COMPACT_NAV_BREAKPOINT: f32 = 1280.0;

/// Primary destinations in the rail, in display order:
/// `(screen, label, component id, icon)`.
type NavItem = (Screen, &'static str, &'static str, LucideIcon);

const PRIMARY_NAV: [NavItem; 5] = [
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
        "nav.history",
        LucideIcon::RotateCcwClock,
    ),
];

/// Utility destinations, pinned to the bottom of the rail and kept visually
/// quieter than the primary group.
const UTILITY_NAV: [NavItem; 2] = [
    (
        Screen::SearchPlugins,
        "Plugins",
        "nav.plugins",
        LucideIcon::Plug,
    ),
    (
        Screen::Settings,
        "Settings",
        "nav.settings",
        LucideIcon::Settings,
    ),
];

/// Details screens live under a primary navigation destination. Torrent
/// details is reached from Downloads, so Downloads stays highlighted there.
fn nav_screen_selected(current: Screen, screen: Screen) -> bool {
    current == screen || (current == Screen::TorrentDetails && screen == Screen::Downloads)
}

/// Whether the shell is below its compact width.
pub(crate) fn is_compact(window: &Window) -> bool {
    window.viewport_size().width.as_f32() < COMPACT_NAV_BREAKPOINT
}

/// Width the persistent rail occupies beside the workspace: zero while the
/// compact overlay drawer replaces it, `SIDEBAR_COLLAPSED_WIDTH` when the
/// user collapsed it to the icon rail.
pub(crate) fn visible_sidebar_width(window: &Window, collapsed: bool) -> f32 {
    if is_compact(window) {
        0.0
    } else if collapsed {
        layout::SIDEBAR_COLLAPSED_WIDTH
    } else {
        layout::SIDEBAR_WIDTH
    }
}

impl AppView {
    /// The persistent navigation rail: seven destinations on a 232 px column,
    /// or the 64 px icon-only rail when the user collapsed it.
    pub(crate) fn render_sidebar(&self, current: Screen, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.sidebar_collapsed;
        let target_width = if collapsed {
            layout::SIDEBAR_COLLAPSED_WIDTH
        } else {
            layout::SIDEBAR_WIDTH
        };
        let start_width = if collapsed {
            layout::SIDEBAR_WIDTH
        } else {
            layout::SIDEBAR_COLLAPSED_WIDTH
        };
        let sidebar = div()
            .id("shell.sidebar")
            .role(Role::Navigation)
            .aria_label("Primary navigation")
            .accessibility_id("shell.sidebar")
            .debug_selector(|| "shell.sidebar".to_string())
            .flex()
            .flex_col()
            .w(px(target_width))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .bg(rgba(theme::glass()))
            .backdrop_blur(px(18.0))
            .border_r_1()
            .border_color(rgba(theme::subtle_border()))
            .child(if collapsed {
                self.render_sidebar_collapsed_identity(cx)
            } else {
                self.render_sidebar_identity(false, cx)
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(2.0))
                    .px(px(if collapsed { 8.0 } else { 12.0 }))
                    .py(px(12.0))
                    .children(
                        PRIMARY_NAV
                            .into_iter()
                            .map(|item| self.sidebar_nav_item(item, current, collapsed, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(if collapsed { 8.0 } else { 12.0 }))
                    .py(px(12.0))
                    .border_t_1()
                    .border_color(rgba(theme::subtle_border()))
                    .children(
                        UTILITY_NAV
                            .into_iter()
                            .map(|item| self.sidebar_nav_item(item, current, collapsed, cx)),
                    ),
            );
        if self.sidebar_animate {
            sidebar
                .with_animation(
                    format!("shell.sidebar.width.{collapsed}"),
                    Animation::new(std::time::Duration::from_millis(300))
                        .with_easing(gpui::ease_in_out),
                    move |el, delta| {
                        let width =
                            start_width + (target_width - start_width) * delta.clamp(0.0, 1.0);
                        el.w(px(width))
                    },
                )
                .into_any_element()
        } else {
            sidebar.into_any_element()
        }
    }

    /// Header of the collapsed rail: the expand button, centred so it stays
    /// reachable at the same place the brand mark and collapse button sit.
    fn render_sidebar_collapsed_identity(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("shell.identity")
            .role(Role::Group)
            .aria_label("Primary navigation")
            .accessibility_id("shell.identity")
            .debug_selector(|| "shell.identity".to_string())
            .flex()
            .items_center()
            .justify_center()
            .h(px(layout::CONTEXT_BAR_HEIGHT))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgba(theme::subtle_border()))
            .child(self.sidebar_toggle_button(true, cx))
            .into_any_element()
    }

    /// The rail's collapse/expand toggle. The icon and label mirror the current
    /// state: an open rail offers collapse, a collapsed rail offers expand.
    fn sidebar_toggle_button(&self, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        let label = if collapsed {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        };
        let icon_kind = if collapsed {
            LucideIcon::PanelLeftOpen
        } else {
            LucideIcon::PanelLeftClose
        };
        components::icon_button("shell.sidebar_toggle", label, icon_kind, false)
            .flex_shrink_0()
            .debug_selector(|| "shell.sidebar_toggle".to_string())
            .on_click(cx.listener(|view, _, _, cx| {
                view.toggle_sidebar_collapsed(cx);
            }))
            .into_any_element()
    }

    /// Application identity: brand mark plus product name. Shares the context
    /// bar's height so the two top edges line up across the shell.
    fn render_sidebar_identity(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let brand = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .flex_shrink_0()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::accent()))
                    .child(
                        gpui::svg()
                            .path("icons/app-mark.svg")
                            .size(px(17.0))
                            .text_color(rgb(theme::ink())),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .truncate()
                    .child("Swarmio"),
            );
        let header = div()
            .id("shell.identity")
            .role(Role::Group)
            .aria_label("Swarmio")
            .accessibility_id("shell.identity")
            .debug_selector(|| "shell.identity".to_string())
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(layout::CONTEXT_BAR_HEIGHT))
            .flex_shrink_0()
            .when(compact, |el| el.px(px(14.0)))
            .when(!compact, |el| el.px(px(16.0)))
            .when(!compact, |el| {
                el.border_b_1().border_color(rgba(theme::subtle_border()))
            });
        if compact {
            header.child(brand).into_any_element()
        } else {
            header
                .justify_between()
                .child(brand)
                .child(self.sidebar_toggle_button(false, cx))
                .into_any_element()
        }
    }

    /// One navigation row. The selected state is carried by shape and weight as
    /// well as colour: accent-tinted fill, a 3 px leading indicator and a
    /// medium weight label.
    fn sidebar_nav_item(
        &self,
        item: NavItem,
        current: Screen,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (screen, label, id, icon_kind) = item;
        let selected = nav_screen_selected(current, screen);
        let el = div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .aria_toggled(Toggled::from(selected))
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .relative()
            .flex()
            .items_center()
            .gap(px(if collapsed { 0.0 } else { 10.0 }))
            .when(collapsed, |el| el.justify_center())
            .w_full()
            .h(px(38.0))
            .when(!collapsed, |el| el.pl(px(13.0)).pr(px(10.0)))
            .rounded(px(theme::RADIUS_MD))
            .text_sm()
            .font_weight(if selected {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(if selected {
                theme::text()
            } else {
                theme::text_muted()
            }))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(theme::surface_elevated()))
                    .text_color(rgb(theme::text()))
            })
            .when(selected, |el| el.bg(rgb(theme::selected_bg())))
            .when(selected, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(10.0))
                        .w(px(3.0))
                        .h(px(18.0))
                        .rounded(px(2.0))
                        .bg(rgb(theme::accent())),
                )
            })
            .child(icon(icon_kind).size(px(16.0)).text_color(rgb(if selected {
                theme::accent_soft()
            } else {
                theme::text_muted()
            })))
            .when(!collapsed, |el| el.child(label))
            .when(collapsed, |el| el.tooltip(tooltip_text(label)))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.navigate(screen, cx);
            }));
        components::focusable(el).into_any_element()
    }

    /// The 52 px workspace context bar. Global actions only, in fixed order:
    /// Add Video, Discover search, theme toggle, profile menu.
    pub(crate) fn render_context_bar(
        &mut self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut left = div().flex().items_center().gap(px(8.0)).min_w_0();
        if compact {
            let menu_button = self
                .top_nav_icon_button(
                    "topnav.menu",
                    "Navigation menu",
                    LucideIcon::Menu,
                    self.topnav_menu_open,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.topnav_menu_open = !view.topnav_menu_open;
                    view.profile_menu_open = false;
                    cx.notify();
                }));
            left = left.child(menu_button).child(
                div()
                    .min_w_0()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .truncate()
                    .child("Swarmio"),
            );
        }

        let add_video = div()
            .id("shell.add_video")
            .role(Role::Button)
            .aria_label("Add Video")
            .accessibility_id("shell.add_video")
            .debug_selector(|| "shell.add_video".to_string())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(34.0))
            .when(compact, |el| el.px(px(10.0)))
            .when(!compact, |el| el.px(px(12.0)))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgb(theme::accent()))
            .border_1()
            .border_color(rgb(theme::accent()))
            .text_color(rgb(theme::ink()))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::accent_hover())))
            .active(|style| style.bg(rgb(theme::accent_active())))
            .child(
                icon(LucideIcon::Plus)
                    .size(px(15.0))
                    .text_color(rgb(theme::ink())),
            )
            .when(compact, |el| el.child("Add"))
            .when(!compact, |el| el.child("Add Video"))
            .tooltip(tooltip_text("Add Video"))
            .on_click(cx.listener(|view, _, window, cx| {
                view.profile_menu_open = false;
                view.topnav_menu_open = false;
                view.open_add_video(window, cx);
            }));
        let add_video = components::focusable(add_video);

        // The search action is a shortcut, not a location: it opens Discover
        // with the query field focused (the same thing `Ctrl K` does), so it
        // never shows a selected state next to the Discover nav link.
        let search_action = self
            .top_nav_icon_button(
                "topnav.search",
                "Open Discover search",
                LucideIcon::Search,
                false,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.focus_discover_search(window, cx);
            }));
        let dark = theme::is_dark();
        let theme_action = self
            .top_nav_icon_button(
                "topnav.theme",
                if dark {
                    "Switch to light theme"
                } else {
                    "Switch to dark theme"
                },
                if dark {
                    LucideIcon::Sun
                } else {
                    LucideIcon::Moon
                },
                false,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.toggle_theme(cx);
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

        let right = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(add_video)
            .child(search_action)
            .child(theme_action)
            .child(profile_action);

        div()
            .id("shell.context_bar")
            .role(Role::Group)
            .aria_label("Global actions")
            .accessibility_id("shell.context_bar")
            .debug_selector(|| "shell.context_bar".to_string())
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .h(px(layout::CONTEXT_BAR_HEIGHT))
            .flex_shrink_0()
            .px(px(if compact { 12.0 } else { 20.0 }))
            .bg(rgba(theme::glass()))
            .backdrop_blur(px(18.0))
            .border_b_1()
            .border_color(rgba(theme::subtle_border()))
            .child(left)
            .child(right)
            .into_any_element()
    }

    fn top_nav_icon_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon_kind: LucideIcon,
        selected: bool,
    ) -> Stateful<gpui::Div> {
        components::icon_button(id, label, icon_kind, selected)
            .debug_selector(move || id.to_string())
    }

    pub(crate) fn render_profile_menu(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let panel = div()
            .id("topnav.profile_menu")
            .role(Role::Menu)
            .aria_label("Local profile")
            .accessibility_id("topnav.profile_menu")
            .debug_selector(|| "topnav.profile_menu".to_string())
            .absolute()
            .top(px(layout::CONTEXT_BAR_HEIGHT + 8.0))
            .right(px(20.0))
            .w(px(236.0))
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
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
                            .bg(rgba(theme::accent_alpha(0x24)))
                            .border_1()
                            .border_color(rgba(theme::accent_alpha(0x59)))
                            .child(
                                icon(LucideIcon::User)
                                    .size(px(15.0))
                                    .text_color(rgb(theme::accent_soft())),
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
                                    .text_color(rgb(theme::text()))
                                    .child("Local profile"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::text_muted()))
                                    .child("Local · no account needed"),
                            ),
                    ),
            );
        panel
            .child(
                div()
                    .mt_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgba(theme::subtle_border()))
                    .px_2()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(format!("Swarmio v{}", env!("CARGO_PKG_VERSION"))),
            )
            .with_animation(
                "topnav.profile_menu.enter",
                Animation::new(std::time::Duration::from_millis(180))
                    .with_easing(gpui::ease_out_quint()),
                |el, delta| el.opacity(delta.clamp(0.0, 1.0)),
            )
            .into_any_element()
    }

    /// Compact navigation: the sidebar as an overlay drawer over a scrim. The
    /// rail is never hidden without a way back in.
    pub(crate) fn render_compact_nav_menu(
        &mut self,
        current: Screen,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rail = div()
            .id("topnav.menu_panel")
            .role(Role::Menu)
            .aria_label("Navigation menu")
            .accessibility_id("topnav.menu_panel")
            .debug_selector(|| "topnav.menu_panel".to_string())
            .occlude()
            .flex()
            .flex_col()
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .w(px(layout::SIDEBAR_WIDTH + 32.0))
            .bg(rgb(theme::surface()))
            .border_r_1()
            .border_color(rgba(theme::subtle_border()))
            .child(self.render_sidebar_identity(true, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(2.0))
                    .px(px(12.0))
                    .py(px(12.0))
                    .children(
                        PRIMARY_NAV
                            .into_iter()
                            .map(|item| self.sidebar_nav_item(item, current, false, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(12.0))
                    .py(px(12.0))
                    .border_t_1()
                    .border_color(rgba(theme::subtle_border()))
                    .children(
                        UTILITY_NAV
                            .into_iter()
                            .map(|item| self.sidebar_nav_item(item, current, false, cx)),
                    ),
            );

        // The scrim starts below the context bar so the hamburger that opened
        // the drawer stays clickable to close it again.
        div()
            .id("topnav.menu_scrim")
            .debug_selector(|| "topnav.menu_scrim".to_string())
            .absolute()
            .top(px(layout::CONTEXT_BAR_HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .bg(rgba(theme::scrim()))
            .occlude()
            .on_click(cx.listener(|view, _, _, cx| {
                view.topnav_menu_open = false;
                cx.notify();
            }))
            .child(rail)
            .with_animation(
                "topnav.menu_panel.enter",
                Animation::new(std::time::Duration::from_millis(180))
                    .with_easing(gpui::ease_out_quint()),
                |el, delta| el.opacity(delta.clamp(0.0, 1.0)),
            )
            .into_any_element()
    }
}
