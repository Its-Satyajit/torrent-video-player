use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, TorrentView, format_bytes};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, chip, danger_button_with_icon, empty_state, ghost_button_with_icon, icon,
    icon_only_button, primary_button_with_icon, tooltip_text,
};
use gpui::{AnyElement, Context, FontWeight, Window, div, list, prelude::*, px, rgb, rgba};
use gpui_icons::LucideIcon;

/// Fixed desktop column widths for the download list. The identity column
/// takes whatever is left of the row, so the numeric columns keep the same
/// position as speeds and sizes change.
const PROGRESS_COLUMN: f32 = 208.0;
const SPEED_COLUMN: f32 = 104.0;
const STATUS_COLUMN: f32 = 152.0;
const ACTIONS_COLUMN: f32 = 248.0;
const COLUMN_GAP: f32 = 12.0;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Status filter for the Downloads page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DownloadsFilter {
    #[default]
    All,
    Downloading,
    Queued,
    Completed,
    Paused,
    Failed,
}

impl DownloadsFilter {
    pub fn matches(self, status: TorrentStatus) -> bool {
        match self {
            Self::All => true,
            Self::Downloading => status == TorrentStatus::Downloading,
            Self::Queued => status == TorrentStatus::Queued,
            Self::Completed => status == TorrentStatus::Completed,
            Self::Paused => status == TorrentStatus::Paused,
            Self::Failed => status == TorrentStatus::Failed,
        }
    }

    pub fn tabs() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "downloads.filter.all", "All"),
            (
                Self::Downloading,
                "downloads.filter.downloading",
                "Downloading",
            ),
            (Self::Queued, "downloads.filter.queued", "Queued"),
            (Self::Completed, "downloads.filter.completed", "Completed"),
            (Self::Paused, "downloads.filter.paused", "Paused"),
            (Self::Failed, "downloads.filter.failed", "Failed"),
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Downloading => "downloading",
            Self::Queued => "queued",
            Self::Completed => "completed",
            Self::Paused => "paused",
            Self::Failed => "failed",
        }
    }
}

fn status_priority(status: TorrentStatus) -> u8 {
    match status {
        TorrentStatus::Downloading => 0,
        TorrentStatus::Queued => 1,
        TorrentStatus::ResolvingMetadata => 2,
        TorrentStatus::AwaitingSelection => 3,
        TorrentStatus::Paused => 4,
        TorrentStatus::Failed => 5,
        TorrentStatus::Completed => 6,
    }
}

/// Download slot status shown above the list. Only torrents that are actually
/// downloading use a slot; queued torrents are waiting for one.
fn slots_label(active_downloads: usize, max_concurrent: u32) -> String {
    if active_downloads == 0 {
        format!("Max {max_concurrent} at once")
    } else {
        format!("{active_downloads} of {max_concurrent} slots used")
    }
}

fn format_eta(remaining_bytes: u64, bytes_per_sec: u64) -> Option<String> {
    if bytes_per_sec == 0 || remaining_bytes == 0 {
        return None;
    }
    let seconds = remaining_bytes / bytes_per_sec;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        Some(format!("{hours}h {minutes}m"))
    } else if minutes > 0 {
        Some(format!("{minutes}m {secs}s"))
    } else {
        Some(format!("{secs}s"))
    }
}

/// One-to-one presentation of the engine's download states (spec §8.6): no two
/// states share a badge, and every badge carries its wording plus its own icon,
/// so the mapping survives colour blindness and a greyscale screenshot.
fn status_badge_style(status: TorrentStatus) -> (u32, u32, u32, LucideIcon) {
    // Every value is packed `0xRRGGBBAA`: the chip paints them through
    // `rgba()`, and a six-digit token would be read as a colour with an alpha
    // byte taken from its last two digits.
    let solid = |color: u32| theme::with_alpha(color, 0xFF);
    let clear = theme::with_alpha(theme::surface(), 0x00);
    match status {
        TorrentStatus::Downloading => (
            theme::accent_tint(),
            theme::accent_alpha(0x4D),
            // `accent_soft` is the accent tuned for text on a tinted fill: the
            // plain accent falls just under AA once composited (4.42:1 dark).
            theme::accent_soft(),
            LucideIcon::ArrowDown,
        ),
        TorrentStatus::ResolvingMetadata => (
            clear,
            theme::accent_alpha(0x66),
            theme::accent(),
            LucideIcon::RefreshCw,
        ),
        TorrentStatus::Queued => (
            clear,
            theme::subtle_border(),
            theme::text_muted(),
            LucideIcon::Clock,
        ),
        TorrentStatus::AwaitingSelection => (
            solid(theme::warning_bg()),
            theme::warning_alpha(0x4D),
            theme::warning(),
            LucideIcon::ListChecks,
        ),
        // Paused is neither waiting (Queued) nor in progress: it takes the
        // `status.info` family of the palette so it never reads as the same
        // neutral chip as Queued in either theme.
        TorrentStatus::Paused => (
            theme::with_alpha(theme::info(), 0x26),
            theme::with_alpha(theme::info(), 0x66),
            theme::info(),
            LucideIcon::Pause,
        ),
        TorrentStatus::Failed => (
            solid(theme::danger_bg()),
            theme::danger_alpha(0x4D),
            theme::danger_text(),
            LucideIcon::CircleAlert,
        ),
        TorrentStatus::Completed => (
            solid(theme::success_bg()),
            theme::with_alpha(theme::success(), 0x4D),
            theme::success(),
            LucideIcon::CircleCheck,
        ),
    }
}

/// The chip itself: fill, boundary, text colour and icon from
/// [`status_badge_style`], always with the state's own wording.
fn status_badge(status: TorrentStatus, text: &str) -> AnyElement {
    let (bg, border, fg, icon_kind) = status_badge_style(status);
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(theme::RADIUS_SM))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(border))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .child(
            icon(icon_kind)
                .size(px(11.0))
                .flex_none()
                .text_color(rgb(fg)),
        )
        .child(text.to_string())
        .into_any_element()
}

/// Transient chip shown while a persisted torrent is being re-attached to the
/// engine after a restart. It does not change the persisted `TorrentStatus`.
fn restoring_badge(torrent_id: &str) -> AnyElement {
    let (_, border, fg, _) = status_badge_style(TorrentStatus::ResolvingMetadata);
    let debug_id = torrent_id.to_string();
    div()
        .id(format!("downloads.torrent.{torrent_id}.restoring"))
        .role(gpui::Role::Status)
        .aria_label("Restoring torrent")
        .accessibility_id(format!("downloads.torrent.{torrent_id}.restoring"))
        .debug_selector(move || format!("downloads.torrent.{debug_id}.restoring"))
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(theme::RADIUS_SM))
        .bg(rgba(theme::with_alpha(theme::surface(), 0x00)))
        .border_1()
        .border_color(rgba(border))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .child(crate::ui::animation::spinner::spinner(
            format!("downloads.torrent.{torrent_id}.restoring.spinner"),
            11.0,
            rgb(fg),
        ))
        .child("Restoring…")
        .into_any_element()
}

fn downloads_scroll(content: impl IntoElement) -> AnyElement {
    div()
        .id("downloads.screen")
        .role(gpui::Role::Group)
        .aria_label("Downloads")
        .accessibility_id("downloads.screen")
        .debug_selector(|| "downloads.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(content)
        .into_any_element()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DownloadsSection {
    Active,
    Completed,
}

/// One row of the virtualized Downloads list: a section heading or a torrent.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DownloadsRow {
    Heading {
        section: DownloadsSection,
        count: usize,
    },
    Torrent {
        section: DownloadsSection,
        index: usize,
        first: bool,
        last: bool,
    },
}

/// Filtered and sorted Downloads data, rebuilt only when the torrent state or
/// the status filter changes instead of cloning every torrent each frame.
pub(crate) struct DownloadsData {
    active: Vec<TorrentView>,
    completed: Vec<TorrentView>,
}

/// Column names rendered directly under each section heading so the labels
/// sit above the rows they describe. Measures match the row columns exactly.
fn downloads_column_header() -> AnyElement {
    let head = |label: &'static str, width: Option<f32>, end: bool| {
        let mut el = div()
            .flex()
            .flex_none()
            .items_center()
            .text_size(px(theme::TYPE_CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme::text_muted()))
            .child(label);
        if let Some(width) = width {
            el = el.w(px(width));
        }
        if end {
            el = el.justify_end();
        }
        el
    };
    div()
        .id("downloads.columns")
        .debug_selector(|| "downloads.columns".to_string())
        .flex()
        .items_center()
        .gap(px(COLUMN_GAP))
        .w_full()
        .px(px(16.0))
        .pb(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .text_size(px(theme::TYPE_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text_muted()))
                .child("Title"),
        )
        .child(head("Progress", Some(PROGRESS_COLUMN), false))
        .child(head("Speed", Some(SPEED_COLUMN), false))
        .child(head("Status", Some(STATUS_COLUMN), false))
        .child(head("Actions", Some(ACTIONS_COLUMN), true))
        .into_any_element()
}

fn downloads_rows(active_count: usize, completed_count: usize) -> Vec<DownloadsRow> {
    let mut rows = Vec::with_capacity(
        active_count
            + completed_count
            + usize::from(active_count > 0)
            + usize::from(completed_count > 0),
    );
    let mut push_section = |section: DownloadsSection, count: usize| {
        if count == 0 {
            return;
        }
        rows.push(DownloadsRow::Heading { section, count });
        for index in 0..count {
            rows.push(DownloadsRow::Torrent {
                section,
                index,
                first: index == 0,
                last: index + 1 == count,
            });
        }
    };
    push_section(DownloadsSection::Active, active_count);
    push_section(DownloadsSection::Completed, completed_count);
    rows
}

/// Hash of what can change a download row's height (expanded options and error
/// lines) so the virtualized list is remeasured only then, not on every stats
/// tick.
fn downloads_rows_height_hash(
    active: &[TorrentView],
    completed: &[TorrentView],
    expanded: &HashSet<String>,
    technical: &HashSet<String>,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut expanded_ids: Vec<&String> = expanded.iter().collect();
    expanded_ids.sort_unstable();
    expanded_ids.hash(&mut hasher);
    let mut technical_ids: Vec<&String> = technical.iter().collect();
    technical_ids.sort_unstable();
    technical_ids.hash(&mut hasher);
    for torrent in active.iter().chain(completed.iter()) {
        torrent.id.hash(&mut hasher);
        torrent.error.hash(&mut hasher);
    }
    hasher.finish()
}

struct DownloadsRowData {
    data: Rc<DownloadsData>,
    compact: bool,
}

impl DownloadsRowData {
    fn render_row(
        &self,
        view: &mut AppView,
        row: &DownloadsRow,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        match row {
            DownloadsRow::Heading { section, count } => {
                let (title, subtitle) = match section {
                    DownloadsSection::Active => (
                        "Active",
                        format!("{} transfer{}", count, if *count == 1 { "" } else { "s" }),
                    ),
                    DownloadsSection::Completed => (
                        "Completed",
                        format!(
                            "{} finished transfer{}",
                            count,
                            if *count == 1 { "" } else { "s" }
                        ),
                    ),
                };
                let mut heading = div()
                    .w_full()
                    .flex_shrink_0()
                    .pt(px(24.0))
                    .pb(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(theme::TYPE_SECTION_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::text_muted()))
                                    .child(subtitle),
                            ),
                    );
                if !self.compact {
                    heading = heading.child(downloads_column_header());
                }
                heading.into_any_element()
            }
            DownloadsRow::Torrent {
                section,
                index,
                first,
                last,
            } => {
                let torrent = match section {
                    DownloadsSection::Active => self.data.active.get(*index),
                    DownloadsSection::Completed => self.data.completed.get(*index),
                };
                let Some(torrent) = torrent else {
                    return div().into_any_element();
                };
                let content = view.render_download_row(
                    torrent,
                    *section == DownloadsSection::Completed,
                    self.compact,
                    cx,
                );
                let radius = px(theme::RADIUS_LG);
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .bg(rgb(theme::surface()))
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .when(*last, |el| el.border_b_1())
                    .border_color(rgba(theme::subtle_border()))
                    .when(*first, |el| el.rounded_tl(radius).rounded_tr(radius))
                    .when(*last, |el| el.rounded_bl(radius).rounded_br(radius))
                    .child(content)
                    .into_any_element()
            }
        }
    }
}

impl AppView {
    /// Filter, sort and partition Downloads once per change of the torrent
    /// state or the status tab. The lazy row list shares this `Rc` instead of
    /// cloning every torrent on each frame.
    pub(crate) fn downloads_data_cached(&mut self, filter: DownloadsFilter) -> Rc<DownloadsData> {
        let fingerprint = self.coordinator.downloads_fingerprint();
        if let Some((cached_fingerprint, cached_filter, data)) = &self.downloads_view_cache
            && *cached_fingerprint == fingerprint
            && *cached_filter == filter
        {
            return data.clone();
        }
        let mut visible: Vec<TorrentView> = self
            .coordinator
            .state()
            .torrents
            .iter()
            .filter(|t| filter.matches(t.status))
            .cloned()
            .collect();
        visible.sort_by_cached_key(|t| (status_priority(t.status), t.name.to_lowercase()));
        let (completed, active): (Vec<TorrentView>, Vec<TorrentView>) = visible
            .into_iter()
            .partition(|t| t.status == TorrentStatus::Completed);
        let data = Rc::new(DownloadsData { active, completed });
        self.downloads_view_cache = Some((fingerprint, filter, data.clone()));
        data
    }

    pub(crate) fn render_downloads(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport_width = window.viewport_size().width.as_f32();
        let compact = viewport_width < 720.0;
        let filter = self.downloads_filter;
        // Status counts come from the state directly; only the rows that are
        // actually drawn get cloned.
        let (statuses, max_concurrent): (Vec<TorrentStatus>, u32) = {
            let state = self.coordinator.state();
            (
                state.torrents.iter().map(|t| t.status).collect(),
                state.settings.max_concurrent_downloads,
            )
        };
        let status_count = |predicate: &dyn Fn(TorrentStatus) -> bool| {
            statuses.iter().filter(|s| predicate(**s)).count()
        };
        let data = self.downloads_data_cached(filter);

        let mut content = div()
            .when(compact, |el| {
                el.px(px(layout::CONTENT_PADDING_COMPACT))
                    .pt(px(layout::CONTENT_PADDING_COMPACT))
                    .gap(px(20.0))
            })
            .when(!compact, |el| {
                el.px(px(layout::CONTENT_PADDING_X))
                    .pt(px(layout::CONTENT_PADDING_Y))
                    .gap(px(layout::SECTION_GAP))
            })
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .child(components::page_header(
                "downloads.heading",
                "Downloads",
                "Manage your active and completed transfers.",
                None,
            ));

        if statuses.is_empty() {
            content = content.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py(px(24.0))
                    .child(empty_state(
                        "downloads.empty",
                        "Nothing downloading",
                        "Add a video and it will appear here while it downloads or prepares for playback.",
                        Some(
                            primary_button_with_icon(
                                "downloads.empty_add_video",
                                "Add Video",
                                LucideIcon::Plus,
                            )
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.open_add_video(window, cx);
                                }))
                                .into_any_element(),
                        ),
                    )),
            );
            return downloads_scroll(content);
        }

        // Status tabs + density view control
        let slots_text = slots_label(
            status_count(&|status| status == TorrentStatus::Downloading),
            max_concurrent,
        );
        let toolbar_right = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("downloads.slots")
                    .role(gpui::Role::Status)
                    .aria_label(slots_text.clone())
                    .accessibility_id("downloads.slots")
                    .debug_selector(|| "downloads.slots".to_string())
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(slots_text),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(2.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        components::segmented_option(
                            "downloads.density.comfortable",
                            "Comfortable",
                            !self.downloads_compact,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.downloads_compact = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        components::segmented_option(
                            "downloads.density.compact",
                            "Compact",
                            self.downloads_compact,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.downloads_compact = true;
                            cx.notify();
                        })),
                    ),
            );

        content = content.child(
            div()
                .flex()
                .when(compact, |el| el.flex_col().items_start().gap_3())
                .when(!compact, |el| el.items_center().justify_between())
                .gap_4()
                .w_full()
                .child(div().flex().flex_wrap().items_center().gap_3().children(
                    DownloadsFilter::tabs().iter().map(|(option, id, label)| {
                        let count = if *option == DownloadsFilter::All {
                            statuses.len()
                        } else {
                            status_count(&|status| option.matches(status))
                        };
                        components::underline_tab(*id, *label, filter == *option, None)
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .bg(rgba(theme::control_glass_strong()))
                                    .backdrop_blur(px(10.0))
                                    .border_1()
                                    .border_color(rgba(theme::text_alpha(0x24)))
                                    .text_xs()
                                    .font_family(theme::FONT_MONO)
                                    .font_features(theme::tabular_numbers())
                                    .text_color(rgb(theme::text()))
                                    .child(count.to_string()),
                            )
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.downloads_filter = *option;
                                cx.notify();
                            }))
                    }),
                ))
                .child(toolbar_right),
        );

        let visible_total = data.active.len() + data.completed.len();
        if visible_total == 0 {
            content = content.child(
                div()
                    .id("downloads.empty_filter")
                    .role(gpui::Role::Group)
                    .aria_label("No matching downloads")
                    .accessibility_id("downloads.empty_filter")
                    .debug_selector(|| "downloads.empty_filter".to_string())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .py(px(44.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(42.0))
                            .rounded_full()
                            .bg(rgba(theme::accent_alpha(0x26)))
                            .child(
                                icon(LucideIcon::Download)
                                    .size(px(19.0))
                                    .text_color(rgb(theme::accent_soft())),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text()))
                            .child(format!("No {} downloads", filter.label())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("No transfers match this status right now."),
                    )
                    .child(
                        ghost_button_with_icon(
                            "downloads.filter_reset",
                            "Show all downloads",
                            LucideIcon::RotateCcw,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.downloads_filter = DownloadsFilter::All;
                            cx.notify();
                        })),
                    )
                    .into_any_element(),
            );
            return downloads_scroll(content);
        }

        let compact_mode = self.downloads_compact;
        let rows = Rc::new(downloads_rows(data.active.len(), data.completed.len()));
        let shape = (
            filter,
            compact,
            compact_mode,
            rows.len(),
            downloads_rows_height_hash(
                &data.active,
                &data.completed,
                &self.downloads_advanced,
                &self.downloads_technical,
            ),
        );
        if shape != self.downloads_rows_shape {
            if self.downloads_list_state.item_count() != rows.len() {
                self.downloads_list_state.reset(rows.len());
            } else if !rows.is_empty() {
                self.downloads_list_state.remeasure_items(0..rows.len());
            }
            self.downloads_rows_shape = shape;
        }
        let row_data = Rc::new(DownloadsRowData {
            data: data.clone(),
            compact,
        });
        let row_rows = rows.clone();
        let view_handle = cx.entity().downgrade();
        let list = list(
            self.downloads_list_state.clone(),
            move |index, _window, cx| {
                row_rows
                    .get(index)
                    .map(|row| {
                        view_handle
                            .update(cx, |view, cx| row_data.render_row(view, row, cx))
                            .unwrap_or_else(|_| div().into_any_element())
                    })
                    .unwrap_or_else(|| div().into_any_element())
            },
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let list_wrap = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(compact, |el| {
                el.px(px(layout::CONTENT_PADDING_COMPACT))
                    .pb(px(layout::CONTENT_PADDING_COMPACT))
            })
            .when(!compact, |el| {
                el.px(px(layout::CONTENT_PADDING_X))
                    .pb(px(layout::CONTENT_PADDING_Y))
            })
            .child(list);
        let page = div()
            .flex()
            .flex_col()
            .size_full()
            .w_full()
            .child(content)
            .child(list_wrap);
        div()
            .id("downloads.screen")
            .role(gpui::Role::Group)
            .aria_label("Downloads")
            .accessibility_id("downloads.screen")
            .debug_selector(|| "downloads.screen".to_string())
            .size_full()
            .overflow_hidden()
            .child(page)
            .into_any_element()
    }

    /// Queue priority 0-9: the order queued downloads start in, never a
    /// bandwidth control. `automatic` marks a torrent playback mode is driving.
    fn priority_stepper(
        id: &str,
        priority: i64,
        automatic: bool,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        let down_id = id.to_string();
        let up_id = id.to_string();
        let value_id = format!("downloads.torrent.{id}.priority_value");
        let aria = format!(
            "Queue priority {priority} of 9{}. Affects the order queued downloads start in, not bandwidth.",
            if automatic { ", set automatically" } else { "" }
        );
        let mut group = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Priority"),
            )
            .child(
                icon_only_button(
                    format!("downloads.torrent.{id}.priority_down"),
                    format!("Lower queue priority (currently {priority} of 9)"),
                    LucideIcon::Minus,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::SetTorrentPriority {
                            torrent_id: down_id.clone(),
                            priority: priority.saturating_sub(1).clamp(0, 9),
                        },
                        cx,
                    );
                })),
            )
            .child(
                div()
                    .id(value_id.clone())
                    .role(gpui::Role::Status)
                    .aria_label(aria)
                    .accessibility_id(value_id.clone())
                    .debug_selector({
                        let value_id = value_id.clone();
                        move || value_id.clone()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(22.0))
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::text()))
                    .child(priority.to_string()),
            )
            .child(
                icon_only_button(
                    format!("downloads.torrent.{id}.priority"),
                    format!("Raise queue priority (currently {priority} of 9)"),
                    LucideIcon::Plus,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::SetTorrentPriority {
                            torrent_id: up_id.clone(),
                            priority: (priority + 1).min(9),
                        },
                        cx,
                    );
                })),
            );
        if automatic {
            group = group.child(
                chip(format!("downloads.torrent.{id}.auto"), "playback", true)
                    .aria_label("Priority set automatically while this video plays"),
            );
        }
        group.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_download_row(
        &self,
        t: &TorrentView,
        completed: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id_details = t.id.clone();
        let id_pause = t.id.clone();
        let id_resume = t.id.clone();
        let id_remove = t.id.clone();
        let id_delete = t.id.clone();
        let name_remove = t.name.clone();
        let name_delete = t.name.clone();
        let dir_remove = t.download_dir.clone();
        let dir_delete = t.download_dir.clone();
        let id_play = t.id.clone();
        let id_advanced = t.id.clone();
        let id_technical = t.id.clone();
        let priority = t.priority;
        let automatic = self.coordinator.playback_downloads_active()
            && self
                .coordinator
                .playback_download_targets()
                .iter()
                .any(|id| id == &t.id);
        let play_file = t.selected_file;
        let selected_indices = t.selected_file_indices();
        let selected_count = selected_indices.len();
        let can_pause = matches!(t.status, TorrentStatus::Downloading | TorrentStatus::Queued);
        let can_resume = matches!(
            t.status,
            TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
        ) && selected_count > 0;
        let can_play = t.selected_file.is_some()
            && !matches!(
                t.status,
                TorrentStatus::ResolvingMetadata | TorrentStatus::Failed
            );
        let selected_name = if selected_count > 1 {
            format!("{selected_count} files selected")
        } else {
            t.selected_file_entry()
                .map(|f| f.relative_path.clone())
                .unwrap_or_else(|| "No file selected".to_string())
        };
        let advanced = self.downloads_advanced.contains(&t.id);
        let technical = self.downloads_technical.contains(&t.id);
        let compact_mode = self.downloads_compact;
        let total = t.stats.total_bytes.max(t.stats.progress_bytes);
        let remaining = total.saturating_sub(t.stats.progress_bytes);
        // A finished transfer is 100% by definition. The engine reports its
        // byte counters late, and a "Completed" row with an empty bar reads as
        // broken, so do not depend on the counters for the finished state.
        let fraction = if completed {
            1.0
        } else {
            t.stats.progress_fraction()
        };
        let percent = format!("{:.0}%", fraction * 100.0);
        // A single selected file usually repeats the torrent name, so showing
        // both reads as duplicated text.
        let show_file_name = selected_count > 1
            || t.selected_file_entry()
                .map(|file| !file.relative_path.eq_ignore_ascii_case(&t.name))
                .unwrap_or(true);
        let amount_label = if total == 0 {
            format_bytes(t.stats.progress_bytes)
        } else if completed {
            format_bytes(total)
        } else {
            format!(
                "{} / {}",
                format_bytes(t.stats.progress_bytes),
                format_bytes(total)
            )
        };
        let eta = if completed {
            None
        } else {
            format_eta(remaining, t.stats.download_bps)
        };
        let cleaned = self
            .coordinator
            .state()
            .cleaned_torrents
            .contains(&t.info_hash);
        let status_text = if t.status == TorrentStatus::ResolvingMetadata {
            "Resolving metadata".to_string()
        } else if cleaned {
            "Cleaned · stream again".to_string()
        } else {
            t.status.label().to_string()
        };
        let restoring = self
            .coordinator
            .state()
            .restoring_torrents
            .get(&t.id)
            .is_some_and(|hash| hash == &t.info_hash || hash == &t.id)
            || self
                .coordinator
                .state()
                .restoring_torrents
                .values()
                .any(|hash| hash == &t.info_hash);

        // Secondary identity line: the selected file name when it differs from
        // the title, then the live transfer facts that have no column of their
        // own (peers, ETA).
        let mut facts: Vec<String> = Vec::new();
        if show_file_name {
            facts.push(selected_name.clone());
        }
        if !completed && t.stats.peers > 0 {
            facts.push(format!("{} peers", t.stats.peers));
        }
        if let Some(eta) = eta.clone() {
            facts.push(format!("{eta} left"));
        }
        let facts_text = facts.join(" · ");

        let identity = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(theme::TYPE_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .truncate()
                    .child(t.name.clone()),
            )
            .when(!facts_text.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(theme::TYPE_LABEL))
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(facts_text.clone()),
                )
            })
            .when_some(t.source_engine.clone(), |el, engine| {
                let source_id = format!("downloads.torrent.{}.source", t.id);
                let tooltip = format!("Added from the {engine} search plugin");
                el.child(
                    div()
                        .id(source_id.clone())
                        .role(gpui::Role::Group)
                        .aria_label(format!("Added from {engine}"))
                        .accessibility_id(source_id.clone())
                        .debug_selector(move || source_id.clone())
                        .flex_shrink_0()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(rgb(theme::elevated()))
                        .text_size(px(theme::TYPE_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text_muted()))
                        .tooltip(tooltip_text(tooltip))
                        .child(engine),
                )
            });

        // Progress column: the bar plus the exact byte pair and percentage.
        let progress_column = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .flex_none()
            .when(!compact, |el| el.w(px(PROGRESS_COLUMN)))
            .when(compact, |el| el.w_full())
            .child(crate::ui::animation::progress::animated_progress_bar(
                format!("downloads.progress.{}", t.id),
                fraction,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_family(theme::FONT_MONO)
                            .font_features(theme::tabular_numbers())
                            .text_color(rgb(theme::text_muted()))
                            .child(amount_label),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_family(theme::FONT_MONO)
                            .font_features(theme::tabular_numbers())
                            .text_color(rgb(theme::text()))
                            .child(percent),
                    ),
            );

        let speed_value = if completed || t.stats.download_bps == 0 {
            "-".to_string()
        } else {
            format!("{}/s", format_bytes(t.stats.download_bps))
        };
        let upload_value = if completed || t.stats.upload_bps == 0 {
            "-".to_string()
        } else {
            format!("{}/s", format_bytes(t.stats.upload_bps))
        };
        let speed_column = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .flex_none()
            .when(!compact, |el| el.w(px(SPEED_COLUMN)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(theme::TYPE_LABEL))
                    .font_family(theme::FONT_MONO)
                    .font_features(theme::tabular_numbers())
                    .text_color(rgb(if speed_value == "-" {
                        theme::text_muted()
                    } else {
                        theme::text()
                    }))
                    .child(
                        icon(LucideIcon::ArrowDown)
                            .size(px(12.0))
                            .text_color(rgb(theme::text_muted())),
                    )
                    .child(speed_value),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(theme::TYPE_CAPTION))
                    .font_family(theme::FONT_MONO)
                    .font_features(theme::tabular_numbers())
                    .text_color(rgb(theme::text_muted()))
                    .child(
                        icon(LucideIcon::ArrowUp)
                            .size(px(11.0))
                            .text_color(rgb(theme::text_muted())),
                    )
                    .child(upload_value),
            );

        let status_column = div()
            .flex()
            .items_center()
            .flex_none()
            .when(!compact, |el| el.w(px(STATUS_COLUMN)))
            .child(if restoring {
                restoring_badge(&t.id)
            } else {
                status_badge(t.status, &status_text)
            });

        let actions = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when(compact, |el| el.w_full().flex_wrap())
            .when(!compact, |el| el.w(px(ACTIONS_COLUMN)).justify_end())
            .when(can_play, |el| {
                el.child(
                    primary_button_with_icon(
                        format!("downloads.torrent.{}.play", t.id),
                        if completed { "Play" } else { "Stream" },
                        LucideIcon::Play,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(fi) = play_file {
                            view.handle_command(
                                Command::PlayTorrent {
                                    torrent_id: id_play.clone(),
                                    file_index: fi,
                                },
                                cx,
                            );
                        }
                    })),
                )
            })
            .when(can_pause, |el| {
                el.child(
                    button_with_icon(
                        format!("downloads.torrent.{}.pause", t.id),
                        "Pause",
                        LucideIcon::Pause,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.handle_command(
                            Command::PauseDownload {
                                torrent_id: id_pause.clone(),
                            },
                            cx,
                        );
                    })),
                )
            })
            .when(can_resume, |el| {
                el.child(
                    button_with_icon(
                        format!("downloads.torrent.{}.resume", t.id),
                        "Resume",
                        LucideIcon::Play,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.handle_command(
                            Command::ResumeDownload {
                                torrent_id: id_resume.clone(),
                            },
                            cx,
                        );
                    })),
                )
            })
            .child(
                components::card_icon_action(
                    format!("downloads.torrent.{}.details", t.id),
                    "Details",
                    LucideIcon::Info,
                    false,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.select_torrent(id_details.clone());
                    cx.notify();
                })),
            )
            .child(
                components::card_icon_action(
                    format!("downloads.torrent.{}.advanced", t.id),
                    if advanced { "Hide options" } else { "More" },
                    if advanced {
                        LucideIcon::ChevronUp
                    } else {
                        LucideIcon::ChevronDown
                    },
                    false,
                )
                .when(advanced, |el| el.bg(rgb(theme::selected_bg())))
                .on_click(cx.listener(move |view, _, _, cx| {
                    if !view.downloads_advanced.remove(&id_advanced) {
                        view.downloads_advanced.insert(id_advanced.clone());
                    }
                    cx.notify();
                })),
            );

        let row = if compact {
            // Narrow window: the same information stacks instead of squeezing
            // the desktop columns.
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .w_full()
                .px(px(14.0))
                .py(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(identity)
                        .child(if restoring {
                            restoring_badge(&t.id)
                        } else {
                            status_badge(t.status, &status_text)
                        }),
                )
                .child(progress_column)
                .when(!completed, |el| el.child(speed_column))
                .child(actions)
        } else {
            // min-height + padding instead of a fixed height: the two density
            // settings keep even vertical rhythm and a three-line identity
            // never clips against the row edge.
            div()
                .flex()
                .items_center()
                .gap(px(COLUMN_GAP))
                .w_full()
                .px(px(16.0))
                .py(px(if compact_mode { 8.0 } else { 12.0 }))
                .min_h(px(if compact_mode { 56.0 } else { 72.0 }))
                .child(identity)
                .child(progress_column)
                .when(!compact_mode, |el| el.child(speed_column))
                .child(status_column)
                .child(actions)
        };

        let has_footer = advanced || t.error.is_some();
        let mut wrapper = div()
            .flex()
            .flex_col()
            .gap(px(if compact_mode && !compact { 6.0 } else { 10.0 }))
            .w_full()
            .pb(px(if has_footer { 12.0 } else { 0.0 }))
            .child(row);

        if advanced {
            let technical_toggle_id = format!("downloads.torrent.{}.technical", t.id);
            let technical_panel_id = format!("downloads.torrent.{}.technical_stats", t.id);
            let stats_text = format!(
                "state {} · downloaded {} · peers {} · priority {priority}/9",
                t.stats.engine_state,
                format_bytes(t.stats.progress_bytes),
                t.stats.peers
            );
            let technical_panel = div()
                .id(technical_panel_id.clone())
                .role(gpui::Role::Group)
                .aria_label(stats_text.clone())
                .accessibility_id(technical_panel_id.clone())
                .debug_selector(move || technical_panel_id.clone())
                .p_3()
                .rounded(px(theme::RADIUS_MD))
                .bg(rgb(theme::elevated()))
                .text_size(px(theme::TYPE_CAPTION))
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::text_muted()))
                .child(stats_text);
            wrapper = wrapper.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .px(px(if compact { 14.0 } else { 16.0 }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(Self::priority_stepper(&t.id, priority, automatic, cx))
                            .child(
                                button_with_icon(
                                    format!("downloads.torrent.{}.remove", t.id),
                                    "Remove",
                                    LucideIcon::Trash,
                                )
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::RemoveTorrent {
                                            torrent_id: id_remove.clone(),
                                            name: name_remove.clone(),
                                            download_dir: dir_remove.clone(),
                                            delete_files: false,
                                        },
                                        cx,
                                    );
                                })),
                            )
                            .child(
                                danger_button_with_icon(
                                    format!("downloads.torrent.{}.delete", t.id),
                                    "Remove + delete files",
                                    LucideIcon::Trash,
                                )
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::RemoveTorrent {
                                            torrent_id: id_delete.clone(),
                                            name: name_delete.clone(),
                                            download_dir: dir_delete.clone(),
                                            delete_files: true,
                                        },
                                        cx,
                                    );
                                })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .child(
                                "Queue priority decides which waiting download starts first; it does not change bandwidth.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .child(
                                ghost_button_with_icon(
                                    technical_toggle_id,
                                    if technical {
                                        "Hide technical details"
                                    } else {
                                        "Technical details"
                                    },
                                    if technical {
                                        LucideIcon::ChevronUp
                                    } else {
                                        LucideIcon::ChevronDown
                                    },
                                )
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if !view.downloads_technical.remove(&id_technical) {
                                        view.downloads_technical.insert(id_technical.clone());
                                    }
                                    cx.notify();
                                })),
                            )
                            .when(technical, |el| el.child(technical_panel)),
                    ),
            );
        }
        if let Some(err) = &t.error {
            wrapper = wrapper.child(
                div()
                    .px(px(if compact { 14.0 } else { 16.0 }))
                    .text_size(px(theme::TYPE_LABEL))
                    .text_color(rgb(theme::danger_text()))
                    .child(err.clone()),
            );
        }
        wrapper.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_model_puts_section_headings_around_torrent_rows() {
        let rows = downloads_rows(2, 1);
        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows[0],
            DownloadsRow::Heading {
                section: DownloadsSection::Active,
                count: 2
            }
        );
        assert_eq!(
            rows[1],
            DownloadsRow::Torrent {
                section: DownloadsSection::Active,
                index: 0,
                first: true,
                last: false
            }
        );
        assert_eq!(
            rows[2],
            DownloadsRow::Torrent {
                section: DownloadsSection::Active,
                index: 1,
                first: false,
                last: true
            }
        );
        assert_eq!(
            rows[3],
            DownloadsRow::Heading {
                section: DownloadsSection::Completed,
                count: 1
            }
        );
        assert_eq!(
            rows[4],
            DownloadsRow::Torrent {
                section: DownloadsSection::Completed,
                index: 0,
                first: true,
                last: true
            }
        );
        assert!(downloads_rows(0, 0).is_empty());
        assert_eq!(downloads_rows(0, 1).len(), 2);
    }

    #[test]
    fn every_download_state_has_its_own_badge() {
        let all = [
            TorrentStatus::Downloading,
            TorrentStatus::ResolvingMetadata,
            TorrentStatus::Queued,
            TorrentStatus::AwaitingSelection,
            TorrentStatus::Paused,
            TorrentStatus::Failed,
            TorrentStatus::Completed,
        ];
        let styles: Vec<(u32, u32, u32, &str)> = all
            .iter()
            .map(|status| {
                let (bg, border, fg, icon_kind) = status_badge_style(*status);
                (bg, border, fg, icon_kind.asset_path())
            })
            .collect();
        for (index, style) in styles.iter().enumerate() {
            assert!(
                !styles[..index].contains(style),
                "{:?} shares a badge with an earlier download state",
                all[index]
            );
        }
        let mut labels: Vec<&str> = all.iter().map(|status| status.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), all.len(), "state labels stay distinct");
    }

    #[test]
    fn queued_filter_matches_only_queued_rows_and_slots_count_downloads() {
        assert!(DownloadsFilter::Queued.matches(TorrentStatus::Queued));
        assert!(!DownloadsFilter::Queued.matches(TorrentStatus::ResolvingMetadata));
        assert!(!DownloadsFilter::Queued.matches(TorrentStatus::AwaitingSelection));
        assert!(!DownloadsFilter::Queued.matches(TorrentStatus::Downloading));
        assert_eq!(slots_label(0, 3), "Max 3 at once");
        assert_eq!(slots_label(1, 3), "1 of 3 slots used");
        assert_eq!(slots_label(3, 3), "3 of 3 slots used");
    }
}
