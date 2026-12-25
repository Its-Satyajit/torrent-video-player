use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::media::providers::{KeyState, ProviderId, ProviderStatus};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    TextInput, button, button_with_icon, chip, danger_button_with_icon, primary_button_with_icon,
};
use gpui::{
    AnyElement, Context, FontWeight, PathPromptOptions, Role, ScrollAnchor, Toggled, Window, div,
    list, prelude::*, px, rgb, rgba,
};
use gpui_icons::LucideIcon;

/// Width of the desktop Settings category rail.
const CATEGORY_RAIL_WIDTH: f32 = 232.0;

/// Settings category navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    All,
    Appearance,
    Playback,
    Downloads,
    Network,
    Search,
    Content,
    Services,
    Data,
    About,
}

impl SettingsCategory {
    pub fn tabs() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "settings.category.all", "All"),
            (
                Self::Appearance,
                "settings.category.appearance",
                "Appearance",
            ),
            (Self::Playback, "settings.category.playback", "Playback"),
            (Self::Downloads, "settings.category.downloads", "Downloads"),
            (Self::Network, "settings.category.network", "Network"),
            (Self::Search, "settings.category.search", "Search"),
            (
                Self::Content,
                "settings.category.content",
                "Content & Subtitles",
            ),
            (Self::Services, "settings.category.services", "Services"),
            (Self::Data, "settings.category.data", "Backup & Restore"),
            (Self::About, "settings.category.about", "About"),
        ]
    }
}

/// Editable Settings inputs that can carry an inline validation error, in
/// document order (used to pick and reveal the first invalid field).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SettingsField {
    DownloadDir,
    MaxConcurrent,
    DownloadLimit,
    LowPriorityLimit,
    UploadLimit,
    AvailabilityRegion,
}

impl SettingsField {
    pub(crate) const ALL: [Self; 6] = [
        Self::DownloadDir,
        Self::MaxConcurrent,
        Self::DownloadLimit,
        Self::LowPriorityLimit,
        Self::UploadLimit,
        Self::AvailabilityRegion,
    ];

    pub(crate) fn error_id(self) -> &'static str {
        match self {
            Self::DownloadDir => "settings.error.download_dir",
            Self::MaxConcurrent => "settings.error.max_concurrent",
            Self::DownloadLimit => "settings.error.download_limit",
            Self::LowPriorityLimit => "settings.error.low_priority_limit",
            Self::UploadLimit => "settings.error.upload_limit",
            Self::AvailabilityRegion => "settings.error.availability_region",
        }
    }

    pub(crate) fn field_id(self) -> &'static str {
        match self {
            Self::DownloadDir => "settings.field.download_dir",
            Self::MaxConcurrent => "settings.field.max_concurrent",
            Self::DownloadLimit => "settings.field.download_limit",
            Self::LowPriorityLimit => "settings.field.low_priority_limit",
            Self::UploadLimit => "settings.field.upload_limit",
            Self::AvailabilityRegion => "settings.field.availability_region",
        }
    }

    pub(crate) fn category(self) -> SettingsCategory {
        match self {
            Self::DownloadDir | Self::MaxConcurrent => SettingsCategory::Downloads,
            Self::DownloadLimit | Self::LowPriorityLimit | Self::UploadLimit => {
                SettingsCategory::Network
            }
            Self::AvailabilityRegion => SettingsCategory::Services,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SettingsValidation {
    errors: Vec<(SettingsField, String)>,
}

impl SettingsValidation {
    fn push(&mut self, field: SettingsField, message: impl Into<String>) {
        if self.error(field).is_none() {
            self.errors.push((field, message.into()));
        }
    }

    pub(crate) fn error(&self, field: SettingsField) -> Option<&str> {
        self.errors
            .iter()
            .find(|(candidate, _)| *candidate == field)
            .map(|(_, message)| message.as_str())
    }

    pub(crate) fn first(&self) -> Option<SettingsField> {
        self.errors.first().map(|(field, _)| *field)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SettingsFormState {
    pub(crate) settings: crate::core::state::AppSettings,
    pub(crate) validation: SettingsValidation,
    pub(crate) dirty: bool,
}

fn parse_optional_limit(text: &str) -> Result<Option<u32>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u32>().map(Some).map_err(|_| ())
}

fn matches_query(query: &str, values: &[&str]) -> bool {
    query.is_empty()
        || values
            .iter()
            .any(|value| value.to_lowercase().contains(query))
}

/// A setting row: label and one-line explanation on the left, control on the right.
fn setting_row(label: &'static str, description: &'static str, control: AnyElement) -> AnyElement {
    setting_row_with_error(label, description, control, None)
}

fn setting_row_with_error(
    label: &'static str,
    description: &'static str,
    control: AnyElement,
    error: Option<(&'static str, String)>,
) -> AnyElement {
    let mut control_column = div()
        .flex()
        .flex_col()
        .items_end()
        .gap_1()
        .flex_shrink_0()
        .child(control);
    if let Some((error_id, message)) = error {
        let aria = message.clone();
        control_column = control_column.child(
            div()
                .id(error_id)
                .role(gpui::Role::Status)
                .aria_label(aria)
                .accessibility_id(error_id)
                .debug_selector(move || error_id.to_string())
                .max_w(px(280.0))
                .text_right()
                .whitespace_normal()
                .text_xs()
                .text_color(rgb(theme::danger_text()))
                .child(message),
        );
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_6()
        .py(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(description),
                ),
        )
        .child(control_column)
        .into_any_element()
}

fn settings_field_row(
    field: SettingsField,
    label: &'static str,
    description: &'static str,
    control: AnyElement,
    error: Option<&str>,
    anchor: Option<ScrollAnchor>,
) -> AnyElement {
    let error_id = field.error_id();
    let row = setting_row_with_error(
        label,
        description,
        control,
        error.map(|message| (error_id, message.to_string())),
    );
    div()
        .id(field.field_id())
        .anchor_scroll(anchor)
        .w_full()
        .child(row)
        .into_any_element()
}

fn section_panel(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    rows: Vec<AnyElement>,
) -> AnyElement {
    div()
        .id(id)
        .role(gpui::Role::Group)
        .aria_label(title)
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(px(theme::TYPE_SECTION_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(theme::TYPE_BODY_SMALL))
                        .text_color(rgb(theme::text_muted()))
                        .child(description),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .px(px(16.0))
                .py(px(1.0))
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    div()
                        .when(index > 0, |el| {
                            el.border_t_1().border_color(rgba(theme::subtle_border()))
                        })
                        .child(row)
                })),
        )
        .into_any_element()
}

fn format_thousands(count: u32) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn provider_status_text(provider: ProviderId, status: &ProviderStatus) -> String {
    match status.key_state {
        KeyState::NotConfigured => "Not configured".to_string(),
        KeyState::Configured => {
            if provider.requires_key() {
                "Configured".to_string()
            } else {
                "Enabled".to_string()
            }
        }
        KeyState::ConfiguredFromEnvironment => {
            format!("Configured from environment ({})", provider.env_key_name())
        }
        KeyState::Disabled => "Disabled — enable to use".to_string(),
        KeyState::KeyRejected => "Key rejected — enter a new key".to_string(),
        KeyState::CoolingDown => "Cooling down after a provider error or rate limit".to_string(),
        KeyState::DailyLimitReached => "Daily limit reached — resets tomorrow (UTC)".to_string(),
    }
}

fn provider_status_color(state: KeyState) -> u32 {
    match state {
        KeyState::NotConfigured | KeyState::Disabled => theme::text_muted(),
        KeyState::Configured | KeyState::ConfiguredFromEnvironment => theme::success(),
        KeyState::KeyRejected | KeyState::CoolingDown | KeyState::DailyLimitReached => {
            theme::warning()
        }
    }
}

fn provider_usage_text(status: &ProviderStatus) -> String {
    match status.daily_limit {
        Some(limit) => format!(
            "{} / {} requests today",
            format_thousands(status.usage_today),
            format_thousands(limit)
        ),
        None => format!("{} requests today", format_thousands(status.usage_today)),
    }
}

/// Status ids for a provider row, shared by the loaded and unloaded shapes.
fn provider_row_ids(
    provider: ProviderId,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    match provider {
        ProviderId::Tmdb => (
            "settings.provider.tmdb.status",
            "settings.provider.tmdb.usage",
            "settings.provider.tmdb.last_test",
            "settings.provider.tmdb.toggle",
            "settings.provider.tmdb.save",
            "settings.provider.tmdb.test",
            "settings.provider.tmdb.remove",
        ),
        ProviderId::Omdb => (
            "settings.provider.omdb.status",
            "settings.provider.omdb.usage",
            "settings.provider.omdb.last_test",
            "settings.provider.omdb.toggle",
            "settings.provider.omdb.save",
            "settings.provider.omdb.test",
            "settings.provider.omdb.remove",
        ),
        ProviderId::Tvmaze => (
            "settings.provider.tvmaze.status",
            "settings.provider.tvmaze.usage",
            "settings.provider.tvmaze.last_test",
            "settings.provider.tvmaze.toggle",
            "settings.provider.tvmaze.save",
            "settings.provider.tvmaze.test",
            "settings.provider.tvmaze.remove",
        ),
        ProviderId::Anilist => (
            "settings.provider.anilist.status",
            "settings.provider.anilist.usage",
            "settings.provider.anilist.last_test",
            "settings.provider.anilist.toggle",
            "settings.provider.anilist.save",
            "settings.provider.anilist.test",
            "settings.provider.anilist.remove",
        ),
    }
}

/// Row shown before the provider status snapshot exists: same layout as a
/// loaded row, but the status and usage are contextual placeholders instead of
/// a misleading `0 requests today`.
fn provider_unloaded_row(
    provider: ProviderId,
    status_label: &str,
    usage_label: &str,
) -> AnyElement {
    let (status_id, usage_id, _, _, _, _, _) = provider_row_ids(provider);
    div()
        .id(format!("settings.provider.{}.row", provider.as_str()))
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py(px(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::text()))
                                .child(provider.display_name()),
                        )
                        .child(status_text(
                            status_id,
                            status_label.to_string(),
                            theme::text_muted(),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(provider.description()),
                )
                .child(status_text(
                    usage_id,
                    usage_label.to_string(),
                    theme::text_muted(),
                )),
        )
        .into_any_element()
}

/// Stable, queryable status text (value exposed through accessibility label).
fn status_text(id: &'static str, text: String, color: u32) -> AnyElement {
    div()
        .id(id)
        .role(gpui::Role::Status)
        .aria_label(text.clone())
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .text_xs()
        .text_color(rgb(color))
        .child(text)
        .into_any_element()
}

fn provider_row(
    provider: ProviderId,
    status: &ProviderStatus,
    input: Option<gpui::Entity<TextInput>>,
    testing: bool,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let (status_id, usage_id, last_test_id, toggle_id, save_id, test_id, remove_id) =
        provider_row_ids(provider);
    let test_label = if testing { "Testing…" } else { "Test" };
    let mut controls = div().flex().items_center().justify_end().gap_2();
    if provider.requires_key() {
        if let Some(input) = input {
            controls = controls.child(div().w(px(180.0)).child(input));
        }
        controls = controls
            .child(
                button_with_icon(save_id, "Save", LucideIcon::Save).on_click(
                    cx.listener(move |view, _, _, cx| view.save_provider_key(provider, cx)),
                ),
            )
            .child(
                button_with_icon(test_id, test_label, LucideIcon::Activity).on_click(
                    cx.listener(move |view, _, _, cx| view.test_provider_key(provider, cx)),
                ),
            );
        if status.key_state.is_configured() {
            controls = controls.child(
                button_with_icon(remove_id, "Remove", LucideIcon::Trash).on_click(cx.listener(
                    move |view, _, _, cx| {
                        view.request_confirmation(
                            DestructiveAction::RemoveProviderKey { provider },
                            cx,
                        );
                    },
                )),
            );
        }
    } else {
        controls = controls
            .child(
                button(toggle_id, if status.enabled { "Disable" } else { "Enable" }).on_click(
                    cx.listener(move |view, _, _, cx| view.toggle_provider(provider, cx)),
                ),
            )
            .child(
                button_with_icon(test_id, test_label, LucideIcon::Activity).on_click(
                    cx.listener(move |view, _, _, cx| view.test_provider_key(provider, cx)),
                ),
            );
    }
    let capabilities = status
        .capabilities
        .iter()
        .map(|capability| capability.label())
        .collect::<Vec<_>>()
        .join(" · ");
    let mut details = div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child(provider.display_name()),
                )
                .child(status_text(
                    status_id,
                    provider_status_text(provider, status),
                    provider_status_color(status.key_state),
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::text_muted()))
                .child(provider.description()),
        )
        .child(status_text(
            usage_id,
            provider_usage_text(status),
            theme::text_muted(),
        ));
    if let Some(result) = &status.last_test {
        details = details.child(status_text(
            last_test_id,
            format!("Last test: {}", result.message),
            if result.ok {
                theme::success()
            } else {
                theme::warning()
            },
        ));
    }
    details = details.child(
        div()
            .text_xs()
            .text_color(rgb(theme::text_muted()))
            .child(format!("Capabilities: {capabilities}")),
    );
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py(px(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .flex_1()
                .min_w_0()
                .child(details),
        )
        .child(div().flex_shrink_0().child(controls))
        .into_any_element()
}

/// Data every Settings section builder needs, rebuilt once per Settings render.
#[derive(Clone, Default)]
pub(crate) struct SettingsShared {
    compact: bool,
    query: String,
    draft: crate::core::state::AppSettings,
    validation: SettingsValidation,
    anchors: std::collections::HashMap<SettingsField, ScrollAnchor>,
}

/// One Settings section, built on demand so only what is on screen is laid out.
#[derive(Clone)]
pub(crate) struct SettingsSection {
    id: &'static str,
    category: SettingsCategory,
    title: &'static str,
    description: &'static str,
    rows: fn(&mut AppView, &SettingsShared, &mut Context<AppView>) -> Vec<AnyElement>,
}

const APPEARANCE_DESC: &str = "Pick the light or dark theme, or follow the desktop's appearance.";
const PLAYBACK_DESC: &str = "Control how playback starts, resumes and restores your position.";
const DOWNLOADS_DESC: &str = "Choose where downloads are saved and how many run at once.";
const NETWORK_DESC: &str = "Limit transfer bandwidth. Leave a field empty for unlimited.";
const SEARCH_DESC: &str = "Defaults for Discover and management of search plugins.";
const CONTENT_DESC: &str =
    "Control adult visibility, subtitle selection, video extensions and metadata.";
const SERVICES_DESC: &str = "Optional metadata providers. Keys are stored locally and never logged or backed up; quotas are treated as scarce.";
const DATA_DESC: &str = "Back up, restore or clear your library, plugins and torrent state.";
const ABOUT_DESC: &str = "Application version, license and privacy facts.";

const SETTINGS_SECTIONS: [SettingsSection; 9] = [
    SettingsSection {
        id: "settings.section.appearance",
        category: SettingsCategory::Appearance,
        title: "Appearance",
        description: APPEARANCE_DESC,
        rows: AppView::settings_appearance_rows,
    },
    SettingsSection {
        id: "settings.section.playback",
        category: SettingsCategory::Playback,
        title: "Playback",
        description: PLAYBACK_DESC,
        rows: AppView::settings_playback_rows,
    },
    SettingsSection {
        id: "settings.section.downloads",
        category: SettingsCategory::Downloads,
        title: "Downloads",
        description: DOWNLOADS_DESC,
        rows: AppView::settings_downloads_rows,
    },
    SettingsSection {
        id: "settings.section.network",
        category: SettingsCategory::Network,
        title: "Network",
        description: NETWORK_DESC,
        rows: AppView::settings_network_rows,
    },
    SettingsSection {
        id: "settings.section.search",
        category: SettingsCategory::Search,
        title: "Search",
        description: SEARCH_DESC,
        rows: AppView::settings_search_rows,
    },
    SettingsSection {
        id: "settings.section.content",
        category: SettingsCategory::Content,
        title: "Content & Subtitles",
        description: CONTENT_DESC,
        rows: AppView::settings_content_rows,
    },
    SettingsSection {
        id: "settings.section.services",
        category: SettingsCategory::Services,
        title: "Services",
        description: SERVICES_DESC,
        rows: AppView::settings_services_rows,
    },
    SettingsSection {
        id: "settings.section.data",
        category: SettingsCategory::Data,
        title: "Backup & Restore",
        description: DATA_DESC,
        rows: AppView::settings_data_rows,
    },
    SettingsSection {
        id: "settings.section.about",
        category: SettingsCategory::About,
        title: "About",
        description: ABOUT_DESC,
        rows: AppView::settings_about_rows,
    },
];

impl AppView {
    /// Parse every editable Settings field from the live inputs and compare
    /// against the saved settings. Non-form fields are taken from the saved
    /// settings so external changes (volume, theme, Discover filters) neither
    /// mark Settings dirty nor get overwritten by a later save.
    pub(crate) fn settings_form_state(&self, cx: &Context<Self>) -> SettingsFormState {
        let saved = &self.coordinator.state().settings;
        let mut settings = self.settings_draft.clone();
        settings.volume = saved.volume;
        settings.search_content_category = saved.search_content_category.clone();
        settings.search_sort = saved.search_sort.clone();
        settings.theme = saved.theme.clone();

        let mut validation = SettingsValidation::default();

        let download_dir = self
            .settings_download_dir
            .read(cx)
            .text()
            .trim()
            .to_string();
        if download_dir.is_empty() {
            validation.push(
                SettingsField::DownloadDir,
                "Download folder cannot be empty.",
            );
        } else {
            settings.download_dir = std::path::PathBuf::from(download_dir);
        }

        let max_concurrent = self
            .settings_max_concurrent
            .read(cx)
            .text()
            .trim()
            .to_string();
        match max_concurrent.parse::<u32>() {
            Ok(value) if value >= 1 => settings.max_concurrent_downloads = value,
            _ => validation.push(
                SettingsField::MaxConcurrent,
                "Enter a whole number of 1 or more.",
            ),
        }

        match parse_optional_limit(self.settings_dl_limit.read(cx).text()) {
            Ok(value) => settings.download_speed_limit_kbps = value,
            Err(()) => validation.push(
                SettingsField::DownloadLimit,
                "Enter a whole number, or leave empty for unlimited.",
            ),
        }
        match parse_optional_limit(self.settings_low_limit.read(cx).text()) {
            Ok(value) => settings.low_priority_download_limit_kbps = value,
            Err(()) => validation.push(
                SettingsField::LowPriorityLimit,
                "Enter a whole number, or leave empty for unlimited.",
            ),
        }
        match parse_optional_limit(self.settings_ul_limit.read(cx).text()) {
            Ok(value) => settings.upload_speed_limit_kbps = value,
            Err(()) => validation.push(
                SettingsField::UploadLimit,
                "Enter a whole number, or leave empty for unlimited.",
            ),
        }

        let extensions = self
            .settings_video_extensions
            .read(cx)
            .text()
            .trim()
            .to_string();
        settings.video_extensions = if extensions.is_empty() {
            None
        } else {
            Some(extensions)
        };

        let region_text = self
            .settings_availability_region
            .read(cx)
            .text()
            .to_string();
        match crate::media::availability::normalize_region(&region_text) {
            Some(region) => settings.streaming_availability_region = region,
            None => validation.push(
                SettingsField::AvailabilityRegion,
                "Enter a two-letter country code, e.g. US.",
            ),
        }

        let dirty = !validation.is_empty() || settings != *saved;
        SettingsFormState {
            settings,
            validation,
            dirty,
        }
    }

    /// Write canonical persisted values back into the Settings text inputs.
    pub(crate) fn write_settings_inputs(
        &mut self,
        settings: &crate::core::state::AppSettings,
        cx: &mut Context<Self>,
    ) {
        self.settings_download_dir.update(cx, |input, cx| {
            input.set_text(settings.download_dir.to_string_lossy().to_string(), cx)
        });
        self.settings_max_concurrent.update(cx, |input, cx| {
            input.set_text(settings.max_concurrent_downloads.to_string(), cx)
        });
        self.settings_dl_limit.update(cx, |input, cx| {
            input.set_text(
                settings
                    .download_speed_limit_kbps
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        self.settings_low_limit.update(cx, |input, cx| {
            input.set_text(
                settings
                    .low_priority_download_limit_kbps
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        self.settings_ul_limit.update(cx, |input, cx| {
            input.set_text(
                settings
                    .upload_speed_limit_kbps
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        self.settings_video_extensions.update(cx, |input, cx| {
            input.set_text(settings.video_extensions.clone().unwrap_or_default(), cx)
        });
        self.settings_availability_region.update(cx, |input, cx| {
            input.set_text(settings.streaming_availability_region.clone(), cx)
        });
    }

    /// Discard the Settings draft and restore the saved values in the form.
    pub(crate) fn reset_settings_form(&mut self, cx: &mut Context<Self>) {
        let saved = self.coordinator.state().settings.clone();
        self.settings_draft = saved.clone();
        self.write_settings_inputs(&saved, cx);
        self.settings_pending_focus = None;
        cx.notify();
    }

    fn focus_settings_field(
        &mut self,
        field: SettingsField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = match field {
            SettingsField::DownloadDir => self.settings_download_dir.clone(),
            SettingsField::MaxConcurrent => self.settings_max_concurrent.clone(),
            SettingsField::DownloadLimit => self.settings_dl_limit.clone(),
            SettingsField::LowPriorityLimit => self.settings_low_limit.clone(),
            SettingsField::UploadLimit => self.settings_ul_limit.clone(),
            SettingsField::AvailabilityRegion => self.settings_availability_region.clone(),
        };
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// List item index (0 is the page header) of the section holding `field`.
    fn settings_section_item_for_field(&self, field: SettingsField) -> usize {
        let section_id = match field {
            SettingsField::AvailabilityRegion => "settings.section.search",
            _ => "settings.section.downloads",
        };
        self.settings_sections
            .iter()
            .position(|section| section.id == section_id)
            .unwrap_or(0)
    }

    pub(crate) fn render_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(field) = self.settings_pending_focus {
            let target = self.settings_section_item_for_field(field);
            self.settings_list_state.scroll_to_reveal_item(target);
            if self.settings_list_state.bounds_for_item(target).is_some() {
                self.settings_pending_focus = None;
                self.focus_settings_field(field, window, cx);
            }
        }
        let compact = window.viewport_size().width.as_f32() < 720.0;
        let form = self.settings_form_state(cx);
        let query = self
            .settings_search_input
            .read(cx)
            .text()
            .trim()
            .to_lowercase();
        let shared = SettingsShared {
            compact,
            query: query.clone(),
            draft: self.settings_draft.clone(),
            validation: form.validation.clone(),
            anchors: self.settings_anchors.clone(),
        };
        let mut sections: Vec<SettingsSection> = Vec::new();
        for section in SETTINGS_SECTIONS {
            if query.is_empty()
                && self.settings_category != SettingsCategory::All
                && self.settings_category != section.category
            {
                continue;
            }
            let rows = (section.rows)(self, &shared, cx);
            if !rows.is_empty() {
                sections.push(section);
            }
        }
        let shape = (
            sections.len(),
            query.clone(),
            self.settings_category,
            form.dirty,
        );
        self.settings_shared = shared;
        self.settings_sections = sections;
        self.settings_no_matches = self.settings_sections.is_empty() && !query.is_empty();
        let item_count = self.settings_sections.len() + usize::from(self.settings_no_matches);
        if self.settings_list_state.item_count() != item_count {
            self.settings_list_state.reset(item_count);
        } else if shape != self.settings_sections_shape {
            self.settings_list_state.remeasure_items(0..item_count);
        }
        self.settings_sections_shape = shape;
        let handle = cx.entity().downgrade();
        let list = list(
            self.settings_list_state.clone(),
            move |index, window, cx| {
                handle
                    .update(cx, |view, cx| view.render_settings_item(index, window, cx))
                    .unwrap_or_else(|_| div().into_any_element())
            },
        )
        .flex_1()
        .min_h_0()
        .w_full();
        // Two-column workspace: the category rail stays beside the settings
        // form; narrow windows swap the rail for a compact tab strip.
        div()
            .id("settings.screen")
            .role(gpui::Role::Group)
            .aria_label("Settings")
            .accessibility_id("settings.screen")
            .debug_selector(|| "settings.screen".to_string())
            .size_full()
            .w_full()
            .flex()
            .flex_col()
            .child(self.render_settings_header(compact, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(!compact, |row| row.child(self.render_settings_rail(cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .when(compact, |col| {
                                col.child(self.render_settings_compact_tabs(cx))
                            })
                            .child(self.render_settings_search(compact, cx))
                            .child(list),
                    ),
            )
            .into_any_element()
    }

    /// Left category rail (desktop): one item per existing Settings category
    /// with the selected one carried by shape and weight as well as colour.
    fn render_settings_rail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let query_empty = self.settings_search_input.read(cx).text().trim().is_empty();
        div()
            .id("settings.categories")
            .role(gpui::Role::Navigation)
            .aria_label("Settings categories")
            .accessibility_id("settings.categories")
            .debug_selector(|| "settings.categories".to_string())
            .flex()
            .flex_col()
            .gap(px(2.0))
            .w(px(CATEGORY_RAIL_WIDTH))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .px(px(12.0))
            .py(px(8.0))
            .child(div().w_full().flex().flex_col().gap(px(2.0)).children(
                SettingsCategory::tabs().iter().map(|(option, id, label)| {
                    let selected = self.settings_category == *option && query_empty;
                    let el = div()
                        .id(*id)
                        .role(Role::Button)
                        .aria_label(*label)
                        .aria_selected(selected)
                        .aria_toggled(Toggled::from(selected))
                        .accessibility_id(*id)
                        .debug_selector(move || id.to_string())
                        .relative()
                        .flex()
                        .items_center()
                        .w_full()
                        .h(px(38.0))
                        .pl(px(13.0))
                        .pr(px(10.0))
                        .rounded(px(theme::RADIUS_MD))
                        .text_size(px(theme::TYPE_BODY))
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
                        .child(label.to_string())
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.settings_category = *option;
                            view.settings_search_input.update(cx, |input, cx| {
                                input.set_text("", cx);
                            });
                            cx.notify();
                        }));
                    components::focusable(el)
                }),
            ))
            .into_any_element()
    }

    /// Compact navigation: the same categories as a wrapping row of tabs.
    fn render_settings_compact_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let query_empty = self.settings_search_input.read(cx).text().trim().is_empty();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.0))
            .gap_y(px(4.0))
            .w_full()
            .px(px(layout::CONTENT_PADDING_COMPACT))
            .pt(px(8.0))
            .children(SettingsCategory::tabs().iter().map(|(option, id, label)| {
                components::underline_tab(
                    *id,
                    *label,
                    self.settings_category == *option && query_empty,
                    None,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.settings_category = *option;
                    view.settings_search_input.update(cx, |input, cx| {
                        input.set_text("", cx);
                    });
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    /// Compact search row above the settings form. On desktop the search field
    /// is part of the page header instead.
    fn render_settings_search(&mut self, compact: bool, _cx: &mut Context<Self>) -> AnyElement {
        if !compact {
            return div().into_any_element();
        }
        div()
            .flex()
            .items_center()
            .w_full()
            .px(px(layout::CONTENT_PADDING_COMPACT))
            .pt(px(8.0))
            .pb(px(4.0))
            .child(div().w_full().child(self.settings_search_input.clone()))
            .into_any_element()
    }

    /// One virtualised Settings list item: item 0 is the page header, the rest
    /// are sections built on demand.
    pub(crate) fn render_settings_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = window.viewport_size().width.as_f32() < 720.0;
        if index >= self.settings_sections.len() {
            let query = self.settings_shared.query.clone();
            return div()
                .when(compact, |el| el.px(px(layout::CONTENT_PADDING_COMPACT)))
                .when(!compact, |el| el.px(px(layout::CONTENT_PADDING_X)))
                .pb(px(12.0))
                .w_full()
                .child(
                    div()
                        .id("settings.no_matches")
                        .role(gpui::Role::Group)
                        .aria_label("No matching settings")
                        .accessibility_id("settings.no_matches")
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .py(px(36.0))
                        .rounded(px(theme::RADIUS_LG))
                        .bg(rgb(theme::surface()))
                        .border_1()
                        .border_color(rgba(theme::subtle_border()))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::text()))
                                .child(format!("No settings match \"{}\"", query)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child("Try a different search or clear the search field."),
                        ),
                )
                .into_any_element();
        }
        let Some(section) = self.settings_sections.get(index).cloned() else {
            return div().into_any_element();
        };
        let shared = self.settings_shared.clone();
        let rows = (section.rows)(self, &shared, cx);
        if rows.is_empty() {
            return div().into_any_element();
        }
        let panel = section_panel(section.id, section.title, section.description, rows);
        div()
            .when(compact, |el| el.px(px(layout::CONTENT_PADDING_COMPACT)))
            .when(!compact, |el| el.px(px(layout::CONTENT_PADDING_X)))
            .pb(px(24.0))
            .w_full()
            .child(panel)
            .into_any_element()
    }

    /// The Settings title, save area, search field and category tabs.
    fn render_settings_header(&mut self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let form = self.settings_form_state(cx);
        let dirty = form.dirty;
        let save_disabled = !dirty;
        // --- Build page -------------------------------------------------------------
        let save_button =
            primary_button_with_icon("settings.save", "Save changes", LucideIcon::Save)
                .aria_disabled(save_disabled)
                .when(save_disabled, |el| el.opacity(0.5))
                .when(!save_disabled, |el| {
                    el.on_click(cx.listener(|view, _, _, cx| view.apply_settings_from_inputs(cx)))
                });
        let save_area = div()
            .flex()
            .items_center()
            .gap_3()
            .when(dirty, |el| {
                el.child(
                    div()
                        .id("settings.unsaved_indicator")
                        .role(gpui::Role::Status)
                        .aria_label("Unsaved changes")
                        .accessibility_id("settings.unsaved_indicator")
                        .debug_selector(|| "settings.unsaved_indicator".to_string())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::warning()))
                        .child("Unsaved changes"),
                )
            })
            .child(save_button);
        // The search field sits in the page header beside Save changes rather
        // than floating in its own row above the form.
        let header_actions = div()
            .flex()
            .items_center()
            .gap_3()
            .when(!compact, |el| {
                el.child(div().w(px(240.0)).child(self.settings_search_input.clone()))
            })
            .child(save_area)
            .into_any_element();

        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .w_full()
            .when(compact, |el| {
                el.px(px(layout::CONTENT_PADDING_COMPACT))
                    .pt(px(layout::CONTENT_PADDING_COMPACT))
            })
            .when(!compact, |el| {
                el.px(px(layout::CONTENT_PADDING_X))
                    .py(px(layout::CONTENT_PADDING_Y))
            })
            .pb(px(12.0))
            .child(components::page_header(
                "settings.heading",
                "Settings",
                "Customize your application and playback experience.",
                Some(header_actions),
            ));

        body.into_any_element()
    }

    /// Appearance section: System / Dark / Light. The choice applies at once,
    /// shows its own result on this page and is persisted through the existing
    /// settings mechanism (spec §5.1, §8.9).
    fn settings_appearance_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let query = s.query.clone();
        let current = self.coordinator.state().settings.theme.clone();
        let mut rows: Vec<AnyElement> = Vec::new();
        let section_match =
            !query.is_empty() && matches_query(&query, &["Appearance", APPEARANCE_DESC]);
        let label = "Theme";
        let desc = "System follows the desktop appearance; Dark and Light stay fixed.";
        if section_match || matches_query(&query, &[label, desc]) {
            let mut options = div().flex().items_center().gap_1();
            for (preference, id, text) in [
                ("system", "settings.theme.system", "System"),
                ("dark", "settings.theme.dark", "Dark"),
                ("light", "settings.theme.light", "Light"),
            ] {
                let active = current == preference;
                options = options.child(
                    chip(id, text, active)
                        .aria_label(format!("Use the {text} theme"))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.set_theme_preference(preference, cx);
                        })),
                );
            }
            rows.push(setting_row(label, desc, options.into_any_element()));
        }
        rows
    }

    #[allow(unused_variables)]
    fn settings_playback_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Playback ---------------------------------------------------------------
        let playback_desc = PLAYBACK_DESC;
        let playback_section_match = include_section_all("Playback", playback_desc);
        let mut playback_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Restore playback position";
            let desc = "Resume a video from where you left off when you open it again.";
            if playback_section_match || matches_query(&query, &[label, desc]) {
                playback_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.restore_pos_toggle",
                            label,
                            draft.restore_playback_position,
                            |s| &mut s.restore_playback_position,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Autoplay";
            let desc = "Start playing as soon as a video opens.";
            if playback_section_match || matches_query(&query, &[label, desc]) {
                playback_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.autoplay_toggle",
                            "Autoplay on open",
                            draft.autoplay_on_open,
                            |s| &mut s.autoplay_on_open,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
        }

        playback_rows
    }

    #[allow(unused_variables)]
    fn settings_downloads_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Downloads --------------------------------------------------------------
        let downloads_desc = DOWNLOADS_DESC;
        let downloads_section_match = include_section_all("Downloads", downloads_desc);
        let mut downloads_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Download folder";
            let desc = "Where downloaded videos are saved.";
            if downloads_section_match || matches_query(&query, &[label, desc]) {
                downloads_rows.push(settings_field_row(
                    SettingsField::DownloadDir,
                    label,
                    desc,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(if compact { 160.0 } else { 260.0 }))
                                .child(self.settings_download_dir.clone()),
                        )
                        .child(
                            button_with_icon(
                                "settings.choose_dir",
                                "Choose...",
                                LucideIcon::FolderOpen,
                            )
                            .on_click(cx.listener(|view, _, _, cx| view.prompt_download_dir(cx))),
                        )
                        .into_any_element(),
                    validation.error(SettingsField::DownloadDir),
                    settings_anchors.get(&SettingsField::DownloadDir).cloned(),
                ));
            }
            let label = "Simultaneous downloads";
            let desc = "How many torrents download at the same time.";
            if downloads_section_match || matches_query(&query, &[label, desc]) {
                downloads_rows.push(settings_field_row(
                    SettingsField::MaxConcurrent,
                    label,
                    desc,
                    div()
                        .w(px(96.0))
                        .child(self.settings_max_concurrent.clone())
                        .into_any_element(),
                    validation.error(SettingsField::MaxConcurrent),
                    settings_anchors.get(&SettingsField::MaxConcurrent).cloned(),
                ));
            }
            let label = "Resume unfinished downloads";
            let desc = "Continue unfinished downloads when the app opens.";
            if downloads_section_match || matches_query(&query, &[label, desc]) {
                downloads_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.resume_toggle",
                            "Resume downloads on start",
                            draft.resume_downloads_on_start,
                            |s| &mut s.resume_downloads_on_start,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Keep downloaded files";
            let desc = "When enabled, downloaded torrent files are kept on your device. When disabled, the app automatically cleans up eligible downloaded files while preserving their library entries.";
            if downloads_section_match || matches_query(&query, &[label, desc]) {
                downloads_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.keep_downloaded_toggle",
                            "Keep downloaded files",
                            draft.keep_downloaded_files,
                            |s| &mut s.keep_downloaded_files,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
        }

        downloads_rows
    }

    #[allow(unused_variables)]
    fn settings_network_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Network ----------------------------------------------------------------
        let network_desc = NETWORK_DESC;
        let network_section_match = include_section_all("Network", network_desc);
        let mut network_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Download speed limit (KB/s)";
            let desc = "Leave empty for unlimited. Applied when a torrent is added.";
            if network_section_match || matches_query(&query, &[label, desc]) {
                network_rows.push(settings_field_row(
                    SettingsField::DownloadLimit,
                    label,
                    desc,
                    div()
                        .w(px(140.0))
                        .child(self.settings_dl_limit.clone())
                        .into_any_element(),
                    validation.error(SettingsField::DownloadLimit),
                    settings_anchors.get(&SettingsField::DownloadLimit).cloned(),
                ));
            }
            let label = "Playback download priority";
            let desc = "While a video plays: lift the speed cap, give it the highest queue priority and pause unrelated downloads, so the next episode can download in the background. The limit on the right applies while nothing is playing.";
            if network_section_match
                || matches_query(&query, &[label, desc, "low-priority download limit"])
            {
                network_rows.push(settings_field_row(
                    SettingsField::LowPriorityLimit,
                    label,
                    desc,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(toggle(
                            "settings.auto_downloads_toggle",
                            "Automatic playback download priority",
                            draft.auto_download_management,
                            |s| &mut s.auto_download_management,
                            cx,
                        ))
                        .child(div().w(px(120.0)).child(self.settings_low_limit.clone()))
                        .into_any_element(),
                    validation.error(SettingsField::LowPriorityLimit),
                    settings_anchors
                        .get(&SettingsField::LowPriorityLimit)
                        .cloned(),
                ));
            }
            let label = "Upload speed limit (KB/s)";
            let desc = "Leave empty for unlimited. Applied when a torrent is added.";
            if network_section_match || matches_query(&query, &[label, desc]) {
                network_rows.push(settings_field_row(
                    SettingsField::UploadLimit,
                    label,
                    desc,
                    div()
                        .w(px(140.0))
                        .child(self.settings_ul_limit.clone())
                        .into_any_element(),
                    validation.error(SettingsField::UploadLimit),
                    settings_anchors.get(&SettingsField::UploadLimit).cloned(),
                ));
            }
        }

        network_rows
    }

    #[allow(unused_variables)]
    fn settings_search_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Search -----------------------------------------------------------------
        let search_desc = SEARCH_DESC;
        let search_section_match = include_section_all("Search", search_desc);
        let mut search_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Default search category";
            let desc = "The category Discover starts on when the app restarts.";
            if search_section_match || matches_query(&query, &[label, desc]) {
                let mut category_chips = div().flex().flex_wrap().items_center().gap_2();
                for option in crate::search::DISCOVER_CATEGORIES {
                    let id = option.id;
                    let active = draft.search_default_category == id;
                    category_chips = category_chips.child(
                        chip(
                            format!("settings.search_category.{id}"),
                            option.label,
                            active,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.settings_draft.search_default_category = id.to_string();
                            cx.notify();
                        })),
                    );
                }
                search_rows.push(setting_row(label, desc, category_chips.into_any_element()));
            }
            let label = "Auto-update plugins";
            let desc = "Check plugins installed from a URL when the app starts and every 24 hours, and install changed source files automatically. Plugins installed from a local file are never updated.";
            if search_section_match || matches_query(&query, &[label, desc, "plugin update"]) {
                search_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.plugin_auto_update_toggle",
                            "Auto-update plugins",
                            draft.plugin_auto_update,
                            |s| &mut s.plugin_auto_update,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Auto-disable unreliable plugins";
            let desc = "Disable enabled plugins automatically after at least 5 completed searches with under 30% success. Only the categories a plugin supports are considered, so a category-specific plugin stays enabled when its category works. Disabled plugins remain listed and can be re-enabled.";
            if search_section_match
                || matches_query(&query, &[label, desc, "plugin reliability auto disable"])
            {
                search_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.plugin_auto_disable_toggle",
                            "Auto-disable unreliable plugins",
                            draft.plugin_auto_disable,
                            |s| &mut s.plugin_auto_disable,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Plugins";
            let desc = "Install, enable, update and remove search plugins that supply results for Discover.";
            if search_section_match || matches_query(&query, &[label, desc]) {
                search_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(
                            button_with_icon(
                                "settings.manage_plugins",
                                "Manage plugins",
                                LucideIcon::Plug,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.navigate(crate::core::state::Screen::SearchPlugins, cx);
                            })),
                        )
                        .into_any_element(),
                ));
            }
        }

        search_rows
    }

    #[allow(unused_variables)]
    fn settings_content_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Content & Subtitles ----------------------------------------------------
        let content_desc = CONTENT_DESC;
        let content_section_match = include_section_all("Content & Subtitles", content_desc);
        let mut content_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Show adult content";
            let desc = "Include Adult / NSFW classified results in Discover. Hidden by default.";
            if content_section_match || matches_query(&query, &[label, desc]) {
                content_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.adult_toggle",
                            "Show adult content",
                            draft.show_adult_content,
                            |s| &mut s.show_adult_content,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Auto-select subtitles";
            let desc = "Pick the preferred subtitle language automatically when a video plays.";
            if content_section_match || matches_query(&query, &[label, desc]) {
                content_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.auto_subtitles_toggle",
                            "Auto-select subtitles",
                            draft.auto_subtitles,
                            |s| &mut s.auto_subtitles,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let label = "Preferred subtitle language";
            let desc = "Used for embedded and external subtitle tracks when subtitles are selected automatically.";
            if content_section_match || matches_query(&query, &[label, desc]) {
                let mut language_chips = div().flex().flex_wrap().items_center().gap_2().child(
                    chip(
                        "settings.subtitle_lang.none",
                        "No preference",
                        draft.preferred_subtitle_language.is_none(),
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings_draft.preferred_subtitle_language = None;
                        cx.notify();
                    })),
                );
                for (code, name) in [
                    ("en", "English"),
                    ("hi", "Hindi"),
                    ("ja", "Japanese"),
                    ("es", "Spanish"),
                    ("fr", "French"),
                    ("de", "German"),
                    ("ko", "Korean"),
                    ("zh", "Chinese"),
                    ("bn", "Bengali"),
                ] {
                    let active = draft.preferred_subtitle_language.as_deref() == Some(code);
                    language_chips = language_chips.child(
                        chip(format!("settings.subtitle_lang.{code}"), name, active).on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.settings_draft.preferred_subtitle_language =
                                    Some(code.to_string());
                                cx.notify();
                            }),
                        ),
                    );
                }
                content_rows.push(setting_row(label, desc, language_chips.into_any_element()));
            }
            let label = "Video extensions";
            let desc = "Comma-separated list of extensions treated as video files. Leave empty for the defaults.";
            if content_section_match || matches_query(&query, &[label, desc]) {
                content_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .w(px(if compact { 220.0 } else { 360.0 }))
                        .child(self.settings_video_extensions.clone())
                        .into_any_element(),
                ));
            }
        }

        content_rows
    }

    #[allow(unused_variables)]
    fn settings_services_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Services --------------------------------------------------------------
        let services_desc = SERVICES_DESC;
        let services_section_match = include_section_all("Services", services_desc);
        let mut services_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "External metadata";
            let desc = "Look up titles, descriptions, genres and posters with your own provider keys. Disabled by default and never blocks searching; the app works normally without any provider.";
            if services_section_match
                || matches_query(
                    &query,
                    &[label, desc, "tmdb", "omdb", "metadata", "api key"],
                )
            {
                services_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(toggle(
                            "settings.external_metadata_toggle",
                            "External metadata",
                            draft.external_metadata_enabled,
                            |s| &mut s.external_metadata_enabled,
                            cx,
                        ))
                        .into_any_element(),
                ));
            }
            let statuses = self.coordinator.provider_statuses();
            let testing = self.coordinator.state().provider_testing;
            let providers_load = self.coordinator.state().providers_state;
            let (missing_status, missing_usage) = match providers_load {
                crate::core::state::ProviderStatusLoad::NotLoaded => {
                    ("Not loaded yet", "Usage not loaded yet")
                }
                crate::core::state::ProviderStatusLoad::Loaded => {
                    ("Unavailable", "Usage unavailable")
                }
            };
            for provider in ProviderId::ALL {
                let Some(status) = statuses.iter().find(|s| s.provider == provider) else {
                    let mut search_values: Vec<&str> = vec![
                        provider.display_name(),
                        provider.description(),
                        "api key",
                        "provider",
                        "availability",
                    ];
                    search_values.extend(
                        provider
                            .capabilities()
                            .iter()
                            .map(|capability| capability.label()),
                    );
                    if services_section_match || matches_query(&query, &search_values) {
                        services_rows.push(provider_unloaded_row(
                            provider,
                            missing_status,
                            missing_usage,
                        ));
                    }
                    continue;
                };
                let capability_labels: Vec<&str> = status
                    .capabilities
                    .iter()
                    .map(|capability| capability.label())
                    .collect();
                let mut search_values: Vec<&str> = vec![
                    provider.display_name(),
                    provider.description(),
                    "api key",
                    "provider",
                    "availability",
                ];
                search_values.extend(capability_labels);
                if services_section_match || matches_query(&query, &search_values) {
                    let input = self.provider_key_inputs.get(&provider).cloned();
                    if provider.requires_key() && input.is_none() {
                        continue;
                    }
                    services_rows.push(provider_row(
                        provider,
                        status,
                        input,
                        testing == Some(provider),
                        cx,
                    ));
                }
            }
            let label = "Streaming availability";
            let desc = "Show legal streaming offers from JustWatch (via TMDB) for matched titles. Requires External metadata and a TMDB API key. Offers are links only and never a video source; availability data is attributed to JustWatch and TMDB.";
            if services_section_match
                || matches_query(
                    &query,
                    &[
                        label,
                        desc,
                        "justwatch",
                        "watch providers",
                        "region",
                        "where to watch",
                    ],
                )
            {
                services_rows.push(settings_field_row(
                    SettingsField::AvailabilityRegion,
                    label,
                    desc,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child("Region"),
                        )
                        .child(
                            div()
                                .w(px(70.0))
                                .child(self.settings_availability_region.clone()),
                        )
                        .child(toggle(
                            "settings.availability_toggle",
                            "Streaming availability",
                            draft.streaming_availability_enabled,
                            |s| &mut s.streaming_availability_enabled,
                            cx,
                        ))
                        .into_any_element(),
                    validation.error(SettingsField::AvailabilityRegion),
                    settings_anchors
                        .get(&SettingsField::AvailabilityRegion)
                        .cloned(),
                ));
            }
            let label = "Cached provider responses";
            let desc = "Lookup results are reused until they expire (7 days for searches, 30 days for season details, 24 hours for streaming availability) so repeated titles do not spend provider quota. Removing a key or disabling a provider clears its cache.";
            if services_section_match || matches_query(&query, &[label, desc, "cache"]) {
                let cached_text = match providers_load {
                    crate::core::state::ProviderStatusLoad::NotLoaded => {
                        "Not loaded yet".to_string()
                    }
                    crate::core::state::ProviderStatusLoad::Loaded => {
                        let cached: usize = statuses.iter().map(|s| s.cached_responses).sum();
                        format!("{cached} cached")
                    }
                };
                let cached: usize = statuses.iter().map(|s| s.cached_responses).sum();
                services_rows.push(
                    div()
                        .id("settings.provider_cache")
                        .role(gpui::Role::Group)
                        .aria_label("Cached provider responses")
                        .accessibility_id("settings.provider_cache")
                        .debug_selector(|| "settings.provider_cache".to_string())
                        .child(setting_row(
                            label,
                            desc,
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(status_text(
                                    "settings.provider_cache.count",
                                    cached_text,
                                    theme::text_muted(),
                                ))
                                .child(
                                    button_with_icon(
                                        "settings.provider_cache.clear",
                                        "Clear cache",
                                        LucideIcon::Eraser,
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.request_confirmation(
                                                DestructiveAction::ClearProviderCache { cached },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                                .into_any_element(),
                        ))
                        .into_any_element(),
                );
            }
        }

        services_rows
    }

    #[allow(unused_variables)]
    fn settings_data_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let compact = s.compact;
        let query = s.query.clone();
        let draft = s.draft.clone();
        let validation = s.validation.clone();
        let settings_anchors = s.anchors.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let toggle = |id: &'static str,
                      label: &'static str,
                      value: bool,
                      field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                      cx: &mut Context<Self>| {
            components::switch(id, label, value).on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        let show_category = |cat: SettingsCategory| -> bool {
            if query.is_empty() {
                section_selected(cat)
            } else {
                true
            }
        };
        let include_section_all = |title: &str, description: &str| {
            !query.is_empty() && matches_query(&query, &[title, description])
        };
        // --- Backup & Restore ------------------------------------------------------
        let data_desc = DATA_DESC;
        let data_section_match = include_section_all("Backup & Restore", data_desc);
        let mut data_rows: Vec<AnyElement> = Vec::new();
        {
            let label = "Clear Home and Library";
            let desc = "Removes every media item and series from Home and Library, clears playback history, and removes torrents from the app. Downloaded files on disk are not deleted.";
            if data_section_match
                || matches_query(
                    &query,
                    &[
                        label,
                        desc,
                        "cleanup",
                        "clean up",
                        "clear",
                        "reset",
                        "delete all",
                        "remove all",
                        "episodes",
                        "library",
                        "history",
                    ],
                )
            {
                data_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(
                            danger_button_with_icon(
                                "settings.clear_library",
                                "Clear library…",
                                LucideIcon::Trash,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                let state = view.coordinator.state();
                                let action = DestructiveAction::ClearLibrary {
                                    media_items: state.media_items.len(),
                                    history_entries: state.history.len(),
                                    torrents: state.torrents.len(),
                                };
                                view.request_confirmation(action, cx);
                            })),
                        )
                        .into_any_element(),
                ));
            }
        }
        {
            let backup_creating = self.coordinator.state().backup_creating;
            let backup_restoring = self.coordinator.state().backup_restoring;
            let label = "Back up library and plugins";
            let desc = "Saves library metadata, playback history, plugins, posters and torrent state to one .tvpbackup file. Downloaded videos are not included — they can be downloaded again.";
            if data_section_match || matches_query(&query, &[label, desc, "backup", "export"]) {
                data_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(
                            button_with_icon(
                                "settings.backup.create",
                                if backup_creating {
                                    "Backing up…"
                                } else {
                                    "Back up…"
                                },
                                if backup_creating {
                                    LucideIcon::LoaderCircle
                                } else {
                                    LucideIcon::DatabaseBackup
                                },
                            )
                            .aria_disabled(backup_creating)
                            .when(backup_creating, |el| el.opacity(0.6))
                            .on_click(cx.listener(|view, _, _, cx| {
                                if view.coordinator.state().backup_creating {
                                    return;
                                }
                                let directory = dirs::home_dir()
                                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                                let suggested = crate::backup::suggested_file_name();
                                let receiver = cx.prompt_for_new_path(&directory, Some(&suggested));
                                cx.spawn(async move |view, cx| match receiver.await {
                                    Ok(Ok(Some(path))) => {
                                        let _ = view.update(cx, |view, cx| {
                                            view.coordinator.execute(Command::BackupCreate {
                                                path: path.to_string_lossy().to_string(),
                                            });
                                            cx.notify();
                                        });
                                    }
                                    Ok(Ok(None)) => {}
                                    Ok(Err(error)) => {
                                        let _ = view.update(cx, |view, cx| {
                                            view.coordinator.report_error(format!(
                                                "Save dialog unavailable: {error}"
                                            ));
                                            cx.notify();
                                        });
                                    }
                                    Err(_) => {}
                                })
                                .detach();
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                ));
            }
            let label = "Restore from backup";
            let desc = "Replaces the library and installed plugins with the backup (plugins are code, so only restore files you trust), keeps a pre-restore snapshot next to it, then asks you to restart.";
            if data_section_match || matches_query(&query, &[label, desc, "restore", "import"]) {
                data_rows.push(setting_row(
                    label,
                    desc,
                    div()
                        .child(
                            button_with_icon(
                                "settings.backup.restore",
                                if backup_restoring {
                                    "Restoring…"
                                } else {
                                    "Restore…"
                                },
                                if backup_restoring {
                                    LucideIcon::LoaderCircle
                                } else {
                                    LucideIcon::Undo2
                                },
                            )
                            .aria_disabled(backup_restoring)
                            .when(backup_restoring, |el| el.opacity(0.6))
                            .on_click(cx.listener(|view, _, _, cx| {
                                if view.coordinator.state().backup_restoring {
                                    return;
                                }
                                let receiver = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some(gpui::SharedString::from(
                                        "Open a .tvpbackup file",
                                    )),
                                });
                                cx.spawn(async move |view, cx| match receiver.await {
                                    Ok(Ok(Some(paths))) => {
                                        if let Some(path) = paths.into_iter().next() {
                                            let _ = view.update(cx, |view, cx| {
                                                view.request_confirmation(
                                                    DestructiveAction::RestoreBackup {
                                                        path: path.to_string_lossy().to_string(),
                                                    },
                                                    cx,
                                                );
                                            });
                                        }
                                    }
                                    Ok(Ok(None)) => {}
                                    Ok(Err(error)) => {
                                        let _ = view.update(cx, |view, cx| {
                                            view.coordinator.report_error(format!(
                                                "File dialog unavailable: {error}"
                                            ));
                                            cx.notify();
                                        });
                                    }
                                    Err(_) => {}
                                })
                                .detach();
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                ));
            }
        }

        data_rows
    }

    #[allow(unused_variables)]
    fn settings_about_rows(
        &mut self,
        s: &SettingsShared,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let query = s.query.clone();
        let category = self.settings_category;
        let effective_category = if query.is_empty() {
            category
        } else {
            SettingsCategory::All
        };
        let section_selected = |cat: SettingsCategory| {
            effective_category == SettingsCategory::All || effective_category == cat
        };
        // --- About ------------------------------------------------------------------
        let about_desc = ABOUT_DESC;
        let about_row_match = matches_query(
            &query,
            &[
                "version",
                "license",
                "privacy",
                "torrent video player",
                "update",
                "upgrade",
            ],
        );
        let about_visible = if !query.is_empty() {
            matches_query(&query, &["About", about_desc]) || about_row_match
        } else {
            section_selected(SettingsCategory::About)
        };
        if !about_visible {
            return Vec::new();
        }
        let update = self.coordinator.state().update.clone();
        let status_text = if update.checking {
            "Checking for updates…".to_string()
        } else if update.downloading {
            format!(
                "Downloading update v{}…",
                update.available_version.as_deref().unwrap_or("?")
            )
        } else if let Some(version) = &update.staged_version {
            format!("Update v{version} ready — restart the app to install")
        } else if let Some(error) = &update.error {
            format!("Update check failed: {error}")
        } else if let Some(version) = &update.available_version {
            format!("Update v{version} found")
        } else {
            "Up to date".to_string()
        };
        let mut update_controls = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("settings.update_status")
                    .role(Role::Status)
                    .aria_label(status_text.clone())
                    .accessibility_id("settings.update_status")
                    .debug_selector(|| "settings.update_status".to_string())
                    .max_w(px(280.0))
                    .text_xs()
                    .text_color(rgb(if update.error.is_some() {
                        theme::danger_text()
                    } else if update.staged_version.is_some() {
                        theme::accent()
                    } else {
                        theme::text_muted()
                    }))
                    .child(status_text),
            )
            .child(
                button_with_icon(
                    "settings.update_check",
                    "Check for updates",
                    LucideIcon::RefreshCw,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.coordinator.execute(Command::CheckForUpdates);
                    cx.notify();
                })),
            );
        if update.staged_version.is_some() {
            update_controls = update_controls.child(
                primary_button_with_icon(
                    "settings.update_restart",
                    "Restart to install",
                    LucideIcon::RotateCcw,
                )
                .on_click(cx.listener(|view, _, window, cx| {
                    view.coordinator.execute(Command::Shutdown);
                    window.remove_window();
                    cx.notify();
                })),
            );
        }
        vec![
            setting_row(
                "Updates",
                "Checks GitHub Releases automatically on startup and every 24 hours, downloads the matching package, and installs it on the next launch.",
                update_controls.into_any_element(),
            ),
            setting_row(
                "Version & license",
                "Torrent Video Player · GPL-2.0-or-later",
                div()
                    .text_sm()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::text()))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .into_any_element(),
            ),
            setting_row(
                "Playback & privacy",
                "Uses system libmpv; no separate player process. Peer connections are direct, so your IP address is visible to peers.",
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Local-first")
                    .into_any_element(),
            ),
            setting_row(
                "Data attribution",
                "This product uses the TMDB API but is not endorsed or certified by TMDB. Streaming availability data is provided by JustWatch via TMDB. TV metadata from TVmaze is used under CC BY-SA 4.0 with attribution. Anime metadata is provided by AniList. Metadata from OMDb.",
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Third-party")
                    .into_any_element(),
            ),
        ]
    }
}
