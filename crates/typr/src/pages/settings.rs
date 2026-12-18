//! The two-pane Mochi settings modal: left section rail (`Account`, `General`, `Review & FSRS`,
//! `Shortcuts`, `Import & Export`, `Library & Diagnostics`) and right `550pt` scrollable content
//! pane exposing all nine `typr-core` [`SettingKey`]s, embedded keymap shortcuts, deck-scoped
//! import/export, and untruncated library paths with diagnostics.
//!
//! Persistence to the library database is not part of this screen: accepted values are reported
//! through `on_setting`, transfer requests through `on_transfer`, and dismissal through `on_close`.

use std::path::PathBuf;

use nsh_core::prelude::*;
use typr_core::model::{
    DEFAULT_WEIGHTS, Id, InterfaceStyle, MAX_LEARNING_STEP_MINUTES, MAX_MAX_INTERVAL_DAYS,
    MAX_NEW_PER_DAY, MAX_PREVIEW_FONT_SIZE, MAX_RETENTION, MIN_LEARNING_STEP_MINUTES,
    MIN_MAX_INTERVAL_DAYS, MIN_NEW_PER_DAY, MIN_PREVIEW_FONT_SIZE, MIN_RETENTION, SchedulerKind,
    SettingKey, SettingValue, Settings, Theme, WEIGHT_COUNT,
};
use typr_core::store::Db;

use crate::keymap::Surface;
use crate::pages::diagnostics::{SlowCommand, stoppage_message};
use crate::pages::keymap::shortcuts_panel;
use crate::ui::{
    button::{Variant, button, icon_button},
    icons::{self, Lucide},
    input::{InputSubmit, InputValueChange, input},
    rows::{
        SettingsIconTone, settings_card, settings_inset_row, settings_inset_stacked_row,
        settings_rail_row, settings_section,
    },
    select::{SelectItem, select},
    size::Size,
    status::{BadgeTone, badge},
    surface::surface,
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
};

/// Which section of the two-pane Settings modal is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    Account,
    #[default]
    General,
    Review,
    Shortcuts,
    ImportExport,
    Library,
}

impl SettingsSection {
    fn label(self) -> &'static str {
        match self {
            Self::Account => "Account",
            Self::General => "General",
            Self::Review => "Review & FSRS",
            Self::Shortcuts => "Shortcuts",
            Self::ImportExport => "Import & Export",
            Self::Library => "Library & Diagnostics",
        }
    }

    fn icon(self) -> icons::Icon {
        match self {
            Self::Account => Lucide::User,
            Self::General => Lucide::SlidersHorizontal,
            Self::Review => Lucide::Clock,
            Self::Shortcuts => Lucide::Keyboard,
            Self::ImportExport => Lucide::ArrowLeftRight,
            Self::Library => Lucide::Database,
        }
    }

    fn tone(self) -> SettingsIconTone {
        match self {
            Self::Account => SettingsIconTone::Account,
            Self::General => SettingsIconTone::General,
            Self::Review => SettingsIconTone::Review,
            Self::Shortcuts => SettingsIconTone::Shortcuts,
            Self::ImportExport => SettingsIconTone::Transfer,
            Self::Library => SettingsIconTone::Library,
        }
    }
}

/// Transfer actions initiated from the Import & Export section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferAction {
    ImportArchive,
    ExportLibrary,
    ImportCsv(Id),
    ExportCsv(Id),
    ImportMarkdown(Id),
    ExportMarkdown(Id),
}

/// Live shell and library context passed into [`settings`].
#[derive(Clone)]
pub struct SettingsContext {
    pub library: LibraryInfo,
    pub decks: Signal<Vec<(Id, String)>>,
    pub stopped: Signal<bool>,
    pub slow: Signal<Vec<SlowCommand>>,
    pub initial_section: SettingsSection,
    /// Escape-cancel callback for inner searchable views (such as `Shortcuts`); defaults to `on_close`.
    pub on_cancel: Option<std::rc::Rc<dyn Fn()>>,
}

impl SettingsContext {
    /// Context for `library` with empty decks/slow commands, healthy worker state, and [`SettingsSection::General`].
    pub fn new(library: LibraryInfo) -> Self {
        Self {
            library,
            decks: signal(Vec::new()),
            stopped: signal(false),
            slow: signal(Vec::new()),
            initial_section: SettingsSection::default(),
            on_cancel: None,
        }
    }
}

/// The values the settings screen edits. Each field is a signal owned by the caller.
///
/// Built by [`Values::new`] or [`Values::from_settings`].
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Values {
    pub theme: Signal<Theme>,
    pub interface_style: Signal<InterfaceStyle>,
    pub auto_hide_window_controls: Signal<bool>,
    pub preview_font_size: Signal<u32>,
    pub preview_font_size_text: Signal<String>,
    pub preview_font_size_error: Signal<Option<SharedString>>,
    pub cap: Signal<u32>,
    pub cap_text: Signal<String>,
    pub refusal: Signal<Option<SharedString>>,
    pub scheduler: Signal<SchedulerKind>,
    pub learning_step: Signal<u32>,
    pub learning_step_text: Signal<String>,
    pub learning_step_error: Signal<Option<SharedString>>,
    pub max_interval: Signal<u32>,
    pub max_interval_text: Signal<String>,
    pub max_interval_error: Signal<Option<SharedString>>,
    pub reverse_default: Signal<bool>,
    pub retention: Signal<u32>,
    pub retention_text: Signal<String>,
    pub retention_error: Signal<Option<SharedString>>,
    pub weights: Signal<Vec<f64>>,
    pub weights_text: Signal<String>,
    pub weights_error: Signal<Option<SharedString>>,
}

impl Values {
    /// Default values starting with `cap` as the daily new-card limit.
    pub fn new(cap: u32) -> Self {
        let mut settings = Settings::default();
        settings.new_per_day = cap;
        Self::from_settings(&settings)
    }

    /// Initializes editable signals from `settings`.
    pub fn from_settings(settings: &Settings) -> Self {
        let weights_text = SettingValue::Weights(settings.weights.clone()).text();
        Self {
            theme: signal(settings.theme),
            interface_style: signal(settings.interface_style),
            auto_hide_window_controls: signal(settings.auto_hide_window_controls),
            preview_font_size: signal(settings.preview_font_size),
            preview_font_size_text: signal(settings.preview_font_size.to_string()),
            preview_font_size_error: signal(None),
            cap: signal(settings.new_per_day),
            cap_text: signal(settings.new_per_day.to_string()),
            refusal: signal(None),
            scheduler: signal(settings.scheduler),
            learning_step: signal(settings.learning_step_minutes),
            learning_step_text: signal(settings.learning_step_minutes.to_string()),
            learning_step_error: signal(None),
            max_interval: signal(settings.max_interval_days),
            max_interval_text: signal(settings.max_interval_days.to_string()),
            max_interval_error: signal(None),
            reverse_default: signal(settings.reverse_default),
            retention: signal(settings.retention),
            retention_text: signal(settings.retention.to_string()),
            retention_error: signal(None),
            weights: signal(settings.weights.clone()),
            weights_text: signal(weights_text),
            weights_error: signal(None),
        }
    }

    /// Validates and commits the draft text for `key`; on refusal, preserves the previous accepted
    /// value, resets the draft text to it, and records the refusal message.
    pub fn accept(&self, key: SettingKey) -> Option<SettingValue> {
        match key {
            SettingKey::PreviewFontSize => self.accept_u32(
                key,
                self.preview_font_size,
                self.preview_font_size_text,
                self.preview_font_size_error,
            ),
            SettingKey::NewPerDay => self.accept_u32(key, self.cap, self.cap_text, self.refusal),
            SettingKey::LearningStepMinutes => self.accept_u32(
                key,
                self.learning_step,
                self.learning_step_text,
                self.learning_step_error,
            ),
            SettingKey::MaxIntervalDays => self.accept_u32(
                key,
                self.max_interval,
                self.max_interval_text,
                self.max_interval_error,
            ),
            SettingKey::Retention => self.accept_u32(
                key,
                self.retention,
                self.retention_text,
                self.retention_error,
            ),
            SettingKey::Weights => {
                let typed = self.weights_text.get_untracked();
                match check_setting(SettingKey::Weights, &typed) {
                    Ok(SettingValue::Weights(parsed)) => {
                        let canonical = SettingValue::Weights(parsed.clone());
                        self.weights.set(parsed);
                        self.weights_text.set(canonical.text());
                        self.weights_error.set(None);
                        Some(canonical)
                    }
                    Ok(_) => None,
                    Err(reason) => {
                        let fallback = SettingValue::Weights(self.weights.get_untracked()).text();
                        self.weights_text.set(fallback);
                        self.weights_error.set(Some(reason.into()));
                        None
                    }
                }
            }
            SettingKey::Theme => Some(SettingValue::Theme(self.theme.get_untracked())),
            SettingKey::InterfaceStyle => Some(SettingValue::InterfaceStyle(
                self.interface_style.get_untracked(),
            )),
            SettingKey::Scheduler => Some(SettingValue::Scheduler(self.scheduler.get_untracked())),
            SettingKey::ReverseDefault => {
                Some(SettingValue::Flag(self.reverse_default.get_untracked()))
            }
            SettingKey::AutoHideWindowControls => Some(SettingValue::Flag(
                self.auto_hide_window_controls.get_untracked(),
            )),
        }
    }

    fn accept_u32(
        &self,
        key: SettingKey,
        value_sig: Signal<u32>,
        text_sig: Signal<String>,
        error_sig: Signal<Option<SharedString>>,
    ) -> Option<SettingValue> {
        let typed = text_sig.get_untracked();
        match check_setting(key, &typed) {
            Ok(SettingValue::Number(value)) => {
                value_sig.set(value);
                text_sig.set(value.to_string());
                error_sig.set(None);
                Some(SettingValue::Number(value))
            }
            Ok(_) => None,
            Err(reason) => {
                text_sig.set(value_sig.get_untracked().to_string());
                error_sig.set(Some(reason.into()));
                None
            }
        }
    }

    /// Takes the typed cap if it passes; otherwise keeps the previous one and states why.
    pub fn accept_cap(&self) {
        let _ = self.accept(SettingKey::NewPerDay);
    }

    /// Resets FSRS weights to [`DEFAULT_WEIGHTS`], clearing any draft error and returning the value.
    pub fn reset_weights(&self) -> SettingValue {
        let defaults = DEFAULT_WEIGHTS.to_vec();
        let value = SettingValue::Weights(defaults.clone());
        self.weights.set(defaults);
        self.weights_text.set(value.text());
        self.weights_error.set(None);
        value
    }
}

/// Where the library keeps its files, and what the file records about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct LibraryInfo {
    /// The SQLite file the library lives in.
    pub database: PathBuf,
    /// The schema version the file is at after this open.
    pub schema: i64,
    /// The file's size in bytes.
    pub bytes: u64,
    /// Where a card's pictures are copied.
    pub attachments: PathBuf,
    /// Where the app writes its log.
    pub logs: PathBuf,
}

impl LibraryInfo {
    /// What `db` reports about its own file. A folder or file that cannot be measured is left out of
    /// the numbers rather than failing the screen.
    pub fn of(db: &Db) -> Self {
        let database = db.path().to_path_buf();
        let bytes = std::fs::metadata(&database)
            .map(|meta| meta.len())
            .unwrap_or(0);
        Self {
            schema: db.schema_facts().written,
            attachments: database
                .parent()
                .map(|dir| dir.join("attachments"))
                .unwrap_or_default(),
            logs: database
                .parent()
                .map(|dir| dir.join("logs"))
                .unwrap_or_default(),
            database,
            bytes,
        }
    }
}

/// A byte count as a reader takes it in: bytes, whole kilobytes, or megabytes to one place.
pub fn human_size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// Checks a new-card cap typed by the user against the limit the store keeps. The error names the
/// limit so the user knows what is allowed.
#[expect(clippy::map_err_ignore, reason = "this is UI copy for the cap field")]
pub fn check_new_card_cap(text: &str) -> Result<u32, String> {
    let value: u32 = text
        .trim()
        .parse()
        .map_err(|_| format!("New cards a day must be a whole number up to {MAX_NEW_PER_DAY}"))?;
    if value > MAX_NEW_PER_DAY {
        return Err(format!("New cards a day must be {MAX_NEW_PER_DAY} or less"));
    }
    Ok(value)
}

#[expect(
    clippy::map_err_ignore,
    reason = "UI validation messages replace parse errors"
)]
fn check_u32_range(label: &str, text: &str, min: u32, max: u32, unit: &str) -> Result<u32, String> {
    let suffix = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    let value: u32 = text
        .trim()
        .parse()
        .map_err(|_| format!("{label} must be a whole number between {min} and {max}{suffix}"))?;
    if !(min..=max).contains(&value) {
        return Err(format!("{label} must be between {min} and {max}{suffix}"));
    }
    Ok(value)
}

/// Validates user-entered text for `key` using `typr-core` bounds and [`SettingKey::validate`].
pub fn check_setting(key: SettingKey, text: &str) -> Result<SettingValue, String> {
    let value = match key {
        SettingKey::NewPerDay => SettingValue::Number(check_new_card_cap(text)?),
        SettingKey::PreviewFontSize => SettingValue::Number(check_u32_range(
            "Preview font size",
            text,
            MIN_PREVIEW_FONT_SIZE,
            MAX_PREVIEW_FONT_SIZE,
            "pt",
        )?),
        SettingKey::LearningStepMinutes => SettingValue::Number(check_u32_range(
            "Learning step (minutes)",
            text,
            MIN_LEARNING_STEP_MINUTES,
            MAX_LEARNING_STEP_MINUTES,
            "",
        )?),
        SettingKey::MaxIntervalDays => SettingValue::Number(check_u32_range(
            "Max interval (days)",
            text,
            MIN_MAX_INTERVAL_DAYS,
            MAX_MAX_INTERVAL_DAYS,
            "",
        )?),
        SettingKey::Retention => SettingValue::Number(check_u32_range(
            "Target retention (%)",
            text,
            MIN_RETENTION,
            MAX_RETENTION,
            "",
        )?),
        SettingKey::Weights => {
            #[expect(clippy::map_err_ignore, reason = "UI validation message explains expected weight list")]
            let parsed = text
                .trim()
                .split(',')
                .map(|part| part.trim().parse::<f64>())
                .collect::<Result<Vec<f64>, _>>()
                .map_err(|_| {
                    format!(
                        "FSRS weights must be {WEIGHT_COUNT} positive finite numbers separated by commas"
                    )
                })?;
            let value = SettingValue::Weights(parsed);
            if key.validate(&value).is_err() {
                return Err(format!(
                    "FSRS weights must be {WEIGHT_COUNT} positive finite numbers separated by commas"
                ));
            }
            value
        }
        SettingKey::Scheduler
        | SettingKey::ReverseDefault
        | SettingKey::AutoHideWindowControls
        | SettingKey::Theme
        | SettingKey::InterfaceStyle => key
            .parse_value(text.trim())
            .map_err(|err| err.to_string())?,
    };
    key.validate(&value).map_err(|err| err.to_string())?;
    Ok(value)
}

/// Renders the two-pane Mochi settings modal content over `values` and `ctx`.
pub fn settings(
    values: Values,
    ctx: SettingsContext,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
    on_transfer: impl Fn(TransferAction) + Clone + 'static,
    on_close: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let active_section = signal(ctx.initial_section);
    let selected_deck = signal(ctx.decks.with_untracked(|d| d.first().map(|(id, _)| *id)));
    let effective_deck = computed(move || {
        let current = selected_deck.get();
        ctx.decks.with(|decks| {
            current
                .filter(|id| decks.iter().any(|(d, _)| d == id))
                .or_else(|| decks.first().map(|(id, _)| *id))
        })
    });

    let rail_group = |sections: &[SettingsSection]| {
        let mut group = view().w_full().gap_1();
        for &section in sections {
            group = group.child(settings_rail_row(
                section.label(),
                section.icon(),
                section.tone(),
                move || active_section.get() == section,
                move || active_section.set(section),
            ));
        }
        group
    };

    let rail = view()
        .w(tokens::settings_rail_width())
        .flex_shrink_0()
        .bg(tokens::sidebar_bg)
        .border_r_1()
        .border_color(tokens::sidebar_border)
        .p_3()
        .gap_3()
        .test_id("settings-rail")
        .child(
            view().px_2().pt_1().child(
                text("Settings")
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens::muted_foreground),
            ),
        )
        .child(rail_group(&[SettingsSection::Account]))
        .child(rail_group(&[
            SettingsSection::General,
            SettingsSection::Review,
            SettingsSection::Shortcuts,
        ]))
        .child(rail_group(&[
            SettingsSection::ImportExport,
            SettingsSection::Library,
        ]));

    let header = view()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(tokens::border)
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text(move || active_section.get().label())
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(tokens::foreground),
        )
        .child(
            icon_button()
                .icon(Lucide::X)
                .accessible("Close settings")
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .on_press(on_close.clone()),
        );

    let on_cancel: std::rc::Rc<dyn Fn()> = ctx
        .on_cancel
        .clone()
        .unwrap_or_else(|| std::rc::Rc::new(on_close));

    let body = scroll().flex_1().min_w_0().child(
        view()
            .w_full()
            .max_w(tokens::settings_content_max_width())
            .p_6()
            .gap_6()
            .test_id("settings-content")
            .child(dynamic(move || match active_section.get() {
                SettingsSection::Account => account_section().into_element(),
                SettingsSection::General => {
                    general_section(values, on_setting.clone()).into_element()
                }
                SettingsSection::Review => {
                    review_section(values, on_setting.clone()).into_element()
                }
                SettingsSection::Shortcuts => {
                    let cancel = on_cancel.clone();
                    shortcuts_section(move || cancel()).into_element()
                }
                SettingsSection::ImportExport => import_export_section(
                    ctx.decks,
                    selected_deck,
                    effective_deck,
                    on_transfer.clone(),
                )
                .into_element(),
                SettingsSection::Library => library_section(&ctx).into_element(),
            })),
    );

    let right_pane = view()
        .flex_1()
        .min_w_0()
        .bg(tokens::settings_detail)
        .child(header)
        .child(body);

    view()
        .flex_1()
        .w_full()
        .flex_row()
        .bg(tokens::settings_detail)
        .test_id("settings-modal")
        .child(rail)
        .child(right_pane)
}

fn desc(copy: impl IntoReactive<SharedString>) -> Text {
    text(copy).text_xs().text_color(tokens::muted_foreground)
}

fn inline_error(error: Signal<Option<SharedString>>) -> impl IntoElement {
    dynamic(move || match error.get() {
        Some(reason) => view()
            .w_full()
            .pt_2()
            .child(
                text(reason)
                    .w_full()
                    .text_xs()
                    .text_color(tokens::destructive),
            )
            .into_element(),
        None => view().into_element(),
    })
}

fn validated_input(
    key: SettingKey,
    label: &'static str,
    placeholder: &'static str,
    text_sig: Signal<String>,
    error_sig: Signal<Option<SharedString>>,
    values: Values,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
) -> impl IntoElement {
    input()
        .size(Size::Sm)
        .placeholder(placeholder)
        .accessibility_label(label)
        .invalid(move || error_sig.with(Option::is_some))
        .value(move || Some(SharedString::from(text_sig.get())))
        .on_value_change(move |ev: &InputValueChange| {
            text_sig.set(ev.value.to_string());
            error_sig.set(None);
        })
        .on_submit(move |_: &InputSubmit| {
            if let Some(value) = values.accept(key) {
                on_setting(key, value);
            }
        })
}

fn apply_button(
    key: SettingKey,
    accessible: &'static str,
    values: Values,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
) -> impl IntoElement {
    button()
        .variant(Variant::Default)
        .size(Size::Sm)
        .label("Apply")
        .accessible(accessible)
        .on_press(move || {
            if let Some(value) = values.accept(key) {
                on_setting(key, value);
            }
        })
}

#[allow(clippy::too_many_arguments)]
fn validated_u32_control(
    key: SettingKey,
    label: &'static str,
    placeholder: &'static str,
    apply_accessible: &'static str,
    text_sig: Signal<String>,
    error_sig: Signal<Option<SharedString>>,
    values: Values,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(view().w_24().child(validated_input(
            key,
            label,
            placeholder,
            text_sig,
            error_sig,
            values,
            on_setting.clone(),
        )))
        .child(apply_button(key, apply_accessible, values, on_setting))
}

fn account_section() -> impl IntoElement {
    view()
        .w_full()
        .gap_5()
        .child(settings_section(
            Some("Storage"),
            None,
            settings_card(settings_inset_row(
                true,
                "Local library",
                desc("Offline SQLite storage on this device"),
                badge().label("Local"),
                None,
            )),
            None,
        ))
        .child(settings_section(
            Some("Sync"),
            None,
            settings_card(settings_inset_row(
                true,
                "Cloud sync",
                desc("Local SQLite library — cloud sync not enabled yet"),
                crate::ui::switch::switch()
                    .checked(false)
                    .disabled(true)
                    .accessibility_label(Some(SharedString::from("Cloud sync"))),
                None,
            )),
            None,
        ))
}

fn general_section(
    values: Values,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
) -> impl IntoElement {
    let on_theme = on_setting.clone();
    let mut theme_group = toggle_group();
    for chosen in Theme::ALL {
        let on_theme = on_theme.clone();
        theme_group = theme_group.child(
            toggle()
                .variant(ToggleVariant::Segment)
                .size(Size::Sm)
                .label(chosen.label())
                .pressed(move || values.theme.get() == chosen)
                .on_change(move |_: &bool| {
                    if values.theme.get_untracked() != chosen {
                        values.theme.set(chosen);
                        on_theme(SettingKey::Theme, SettingValue::Theme(chosen));
                    }
                }),
        );
    }

    let on_style = on_setting.clone();
    let mut style_group = toggle_group();
    for chosen in InterfaceStyle::ALL {
        let on_style = on_style.clone();
        style_group = style_group.child(
            toggle()
                .variant(ToggleVariant::Segment)
                .size(Size::Sm)
                .label(chosen.label())
                .pressed(move || values.interface_style.get() == chosen)
                .on_change(move |_: &bool| {
                    if values.interface_style.get_untracked() != chosen {
                        values.interface_style.set(chosen);
                        on_style(
                            SettingKey::InterfaceStyle,
                            SettingValue::InterfaceStyle(chosen),
                        );
                    }
                }),
        );
    }

    let on_auto_hide = on_setting.clone();
    let auto_hide_switch = crate::ui::switch::switch()
        .test_id("auto-hide-window-controls")
        .checked(move || values.auto_hide_window_controls.get())
        .accessibility_label(Some(SharedString::from("Auto-hide window controls")))
        .on_change(move |next: &bool| {
            values.auto_hide_window_controls.set(*next);
            on_auto_hide(
                SettingKey::AutoHideWindowControls,
                SettingValue::Flag(*next),
            );
        });

    let font_control = validated_u32_control(
        SettingKey::PreviewFontSize,
        "Preview font size",
        "14",
        "Apply preview font size",
        values.preview_font_size_text,
        values.preview_font_size_error,
        values,
        on_setting,
    );

    let live_preview = surface().test_id("font-size-preview").child(
        view()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(desc("Live preview"))
                    .child(badge().label(move || format!("{} pt", values.preview_font_size.get()))),
            )
            .child(
                text("The quick brown fox jumps over a flashcard prompt.")
                    .text_size(move || tokens::points(values.preview_font_size.get() as f32))
                    .text_color(tokens::foreground),
            ),
    );

    view()
        .w_full()
        .gap_5()
        .child(settings_section(
            Some("Appearance"),
            None,
            settings_card(
                view()
                    .w_full()
                    .child(settings_inset_row(
                        true,
                        "Theme",
                        desc("Choose light, dark, or match your system appearance."),
                        theme_group,
                        None,
                    ))
                    .child(settings_inset_row(
                        false,
                        "Interface style",
                        desc("Classic uses opaque chrome; Glass uses translucent Liquid Glass."),
                        style_group,
                        None,
                    ))
                    .child(settings_inset_row(
                        false,
                        "Auto-hide window controls",
                        desc("Hide the window buttons and toolbar until the pointer reaches the top edge."),
                        auto_hide_switch,
                        None,
                    )),
            ),
            None,
        ))
        .child(settings_section(
            Some("Typography"),
            None,
            settings_card(settings_inset_stacked_row(
                true,
                "Preview font size",
                "Body text size in points for card previews and study sessions (10–28 pt).",
                view()
                    .w_full()
                    .gap_3()
                    .child(
                        view()
                            .w_full()
                            .child(font_control)
                            .child(inline_error(values.preview_font_size_error)),
                    )
                    .child(live_preview),
            )),
            None,
        ))
}

fn review_section(
    values: Values,
    on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
) -> impl IntoElement {
    let mut scheduler_group = toggle_group();
    for (kind, label) in [
        (SchedulerKind::Fixed, "Fixed"),
        (SchedulerKind::Fsrs, "FSRS-5"),
    ] {
        let on_sched = on_setting.clone();
        scheduler_group = scheduler_group.child(
            toggle()
                .variant(ToggleVariant::Segment)
                .size(Size::Sm)
                .label(label)
                .pressed(move || values.scheduler.get() == kind)
                .on_change(move |_: &bool| {
                    if values.scheduler.get_untracked() != kind {
                        values.scheduler.set(kind);
                        on_sched(SettingKey::Scheduler, SettingValue::Scheduler(kind));
                    }
                }),
        );
    }

    let on_reverse = on_setting.clone();
    let reverse_switch = crate::ui::switch::switch()
        .checked(move || values.reverse_default.get())
        .accessibility_label(Some(SharedString::from("Reverse cards by default")))
        .on_change(move |next: &bool| {
            values.reverse_default.set(*next);
            on_reverse(SettingKey::ReverseDefault, SettingValue::Flag(*next));
        });

    let fsrs_section = dynamic({
        let on_setting = on_setting.clone();
        move || {
            if values.scheduler.get() != SchedulerKind::Fsrs {
                return view().into_element();
            }
            let on_ret = on_setting.clone();
            let on_weights = on_setting.clone();
            let on_apply_weights = on_setting.clone();
            let on_reset_weights = on_setting.clone();
            let retention_control = validated_u32_control(
                SettingKey::Retention,
                "Target retention (%)",
                "90",
                "Apply target retention",
                values.retention_text,
                values.retention_error,
                values,
                on_ret,
            );
            let weights_control = view()
                .w_full()
                .child(
                    view()
                        .w_full()
                        .gap_2()
                        .child(validated_input(
                            SettingKey::Weights,
                            "FSRS weights",
                            "0.40255,...",
                            values.weights_text,
                            values.weights_error,
                            values,
                            on_weights,
                        ))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(apply_button(
                                    SettingKey::Weights,
                                    "Apply FSRS weights",
                                    values,
                                    on_apply_weights,
                                ))
                                .child(
                                    button()
                                        .variant(Variant::Ghost)
                                        .size(Size::Sm)
                                        .label("Reset to defaults")
                                        .on_press(move || {
                                            let value = values.reset_weights();
                                            on_reset_weights(SettingKey::Weights, value);
                                        }),
                                ),
                        ),
                )
                .child(inline_error(values.weights_error));

            settings_section(
                Some("FSRS-5"),
                None,
                settings_card(
                    view()
                        .w_full()
                        .child(settings_inset_row(
                            true,
                            "Target retention (%)",
                            desc(format!(
                                "Desired recall probability when a card comes due ({MIN_RETENTION}–{MAX_RETENTION}%)."
                            )),
                            retention_control,
                            Some(values.retention_error),
                        ))
                        .child(settings_inset_stacked_row(
                            false,
                            "FSRS weights",
                            "19 comma-separated positive weights used by the FSRS-5 scheduler.",
                            weights_control,
                        )),
                ),
                None,
            )
            .into_element()
        }
    });

    view()
        .w_full()
        .gap_5()
        .child(settings_section(
            Some("Scheduling"),
            None,
            settings_card(
                view()
                    .w_full()
                    .child(settings_inset_row(
                        true,
                        "New cards a day",
                        desc(format!(
                            "Daily limit on new cards introduced across the library ({MIN_NEW_PER_DAY}–{MAX_NEW_PER_DAY})."
                        )),
                        validated_u32_control(
                            SettingKey::NewPerDay,
                            "New cards a day",
                            "20",
                            "Apply new cards a day",
                            values.cap_text,
                            values.refusal,
                            values,
                            on_setting.clone(),
                        ),
                        Some(values.refusal),
                    ))
                    .child(settings_inset_row(
                        false,
                        "Scheduler",
                        desc("Choose Fixed interval steps or adaptive FSRS-5 scheduling."),
                        scheduler_group,
                        None,
                    ))
                    .child(settings_inset_row(
                        false,
                        "Learning step (minutes)",
                        desc(format!(
                            "Initial wait after revealing a new or forgotten card ({MIN_LEARNING_STEP_MINUTES}–{MAX_LEARNING_STEP_MINUTES})."
                        )),
                        validated_u32_control(
                            SettingKey::LearningStepMinutes,
                            "Learning step (minutes)",
                            "10",
                            "Apply learning step",
                            values.learning_step_text,
                            values.learning_step_error,
                            values,
                            on_setting.clone(),
                        ),
                        Some(values.learning_step_error),
                    ))
                    .child(settings_inset_row(
                        false,
                        "Max interval (days)",
                        desc(format!(
                            "Longest interval allowed between scheduled reviews ({MIN_MAX_INTERVAL_DAYS}–{MAX_MAX_INTERVAL_DAYS})."
                        )),
                        validated_u32_control(
                            SettingKey::MaxIntervalDays,
                            "Max interval (days)",
                            "365",
                            "Apply max interval",
                            values.max_interval_text,
                            values.max_interval_error,
                            values,
                            on_setting,
                        ),
                        Some(values.max_interval_error),
                    ))
                    .child(settings_inset_row(
                        false,
                        "Reverse cards by default",
                        desc("Create both forward and reverse prompts unless a deck or card overrides it."),
                        reverse_switch,
                        None,
                    )),
            ),
            None,
        ))
        .child(fsrs_section)
}

fn shortcuts_section(on_close: impl Fn() + Clone + 'static) -> impl IntoElement {
    view()
        .w_full()
        .flex_1()
        .min_h(tokens::review_card_min_height())
        .child(shortcuts_panel(Surface::Library, on_close))
}

fn import_export_section(
    decks: Signal<Vec<(Id, String)>>,
    selected_deck: Signal<Option<Id>>,
    effective_deck: Memo<Option<Id>>,
    on_transfer: impl Fn(TransferAction) + Clone + 'static,
) -> impl IntoElement {
    let no_decks = move || effective_deck.get().is_none();

    let deck_select = select()
        .size(Size::Sm)
        .items(move || {
            decks.with(|list| {
                list.iter()
                    .map(|(id, name)| SelectItem::new(id.to_string(), name.clone()))
                    .collect::<Vec<_>>()
            })
        })
        .value(move || {
            effective_deck
                .get()
                .map(|id| SharedString::from(id.to_string()))
        })
        .disabled(move || decks.with(Vec::is_empty))
        .placeholder(Some(SharedString::from("No live decks")))
        .accessibility_label(Some(SharedString::from("Target deck")))
        .on_change(move |value: &Option<SharedString>| {
            if let Some(id) = value.as_deref().and_then(|v| v.parse::<Id>().ok()) {
                selected_deck.set(Some(id));
            }
        });

    let deck_action = |label: &'static str, build: fn(Id) -> TransferAction| {
        let on_transfer = on_transfer.clone();
        button()
            .variant(Variant::Default)
            .size(Size::Sm)
            .label(label)
            .disabled(no_decks)
            .on_press(move || {
                if let Some(deck) = effective_deck.get_untracked() {
                    on_transfer(build(deck));
                }
            })
    };

    let archive_controls = view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .child(
            button()
                .variant(Variant::Default)
                .size(Size::Sm)
                .label("Import archive")
                .on_press({
                    let on_transfer = on_transfer.clone();
                    move || on_transfer(TransferAction::ImportArchive)
                }),
        )
        .child(
            button()
                .variant(Variant::Default)
                .size(Size::Sm)
                .label("Export library")
                .on_press({
                    let on_transfer = on_transfer.clone();
                    move || on_transfer(TransferAction::ExportLibrary)
                }),
        );

    view()
        .w_full()
        .gap_5()
        .child(settings_section(
            Some("Archive"),
            None,
            settings_card(settings_inset_row(
                true,
                "Library archive",
                desc("Import a .mochi archive or export the whole SQLite library."),
                archive_controls,
                None,
            )),
            None,
        ))
        .child(settings_section(
            Some("Deck Transfers"),
            None,
            settings_card(
                view()
                    .w_full()
                    .child(settings_inset_row(
                        true,
                        "Target deck",
                        desc("Deck used for CSV and Markdown transfers."),
                        deck_select,
                        None,
                    ))
                    .child(settings_inset_row(
                        false,
                        "CSV",
                        desc("Import or export the target deck as comma-separated values."),
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(deck_action("Import CSV", TransferAction::ImportCsv))
                            .child(deck_action("Export CSV", TransferAction::ExportCsv)),
                        None,
                    ))
                    .child(settings_inset_row(
                        false,
                        "Markdown",
                        desc("Import or export the target deck as Markdown files."),
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(deck_action(
                                "Import Markdown",
                                TransferAction::ImportMarkdown,
                            ))
                            .child(deck_action(
                                "Export Markdown",
                                TransferAction::ExportMarkdown,
                            )),
                        None,
                    )),
            ),
            None,
        ))
}

fn path_row(
    first: bool,
    title: &'static str,
    accessible_button: &'static str,
    path: PathBuf,
) -> impl IntoElement {
    let shown = path.display().to_string();
    settings_inset_stacked_row(
        first,
        title,
        "",
        view()
            .w_full()
            .gap_2()
            .child(
                text(shown)
                    .w_full()
                    .text_sm()
                    .text_color(tokens::muted_foreground),
            )
            .child(
                view().flex_row().justify_end().child(
                    button()
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .label("Show in Finder")
                        .accessible(accessible_button)
                        .on_press(move || {
                            let target = path.clone();
                            spawn(async move {
                                if let Err(error) = reveal_path(target).await {
                                    tracing::warn!(%error, "the file manager did not open");
                                }
                            });
                        }),
                ),
            ),
    )
}

fn library_section(ctx: &SettingsContext) -> impl IntoElement {
    let schema = ctx.library.schema;
    let bytes = ctx.library.bytes;
    let stopped = ctx.stopped;
    let slow = ctx.slow;

    let slow_list = dynamic(move || {
        let items = slow.get();
        if items.is_empty() {
            return text("No slow commands recorded")
                .text_sm()
                .text_color(tokens::muted_foreground)
                .into_element();
        }
        let mut column = view().w_full().gap_2();
        for cmd in items {
            column = column.child(
                surface().child(
                    text(format!("{} · {} ms", cmd.name, cmd.millis))
                        .text_sm()
                        .text_color(tokens::foreground),
                ),
            );
        }
        column.into_element()
    });

    view()
        .w_full()
        .gap_5()
        .child(settings_section(
            Some("Files"),
            None,
            settings_card(
                view()
                    .w_full()
                    .child(settings_inset_row(
                        true,
                        "Library file",
                        desc("SQLite schema version and size on disk."),
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(badge().label(format!("Schema {schema}")))
                            .child(badge().label(human_size(bytes))),
                        None,
                    ))
                    .child(path_row(
                        false,
                        "Database",
                        "Show Database in Finder",
                        ctx.library.database.clone(),
                    ))
                    .child(path_row(
                        false,
                        "Attachments",
                        "Show Attachments in Finder",
                        ctx.library.attachments.clone(),
                    ))
                    .child(path_row(
                        false,
                        "Logs",
                        "Show Logs in Finder",
                        ctx.library.logs.clone(),
                    )),
            ),
            None,
        ))
        .child(settings_section(
            Some("Diagnostics"),
            None,
            settings_card(
                view()
                    .w_full()
                    .child(settings_inset_row(
                        true,
                        "Store health",
                        dynamic(move || match stoppage_message(stopped.get()) {
                            Some(message) => text(message)
                                .text_xs()
                                .text_color(tokens::destructive)
                                .into_element(),
                            None => {
                                desc("Background store worker is running normally.").into_element()
                            }
                        }),
                        dynamic(move || {
                            if stopped.get() {
                                badge()
                                    .label("Stopped")
                                    .tone(BadgeTone::Destructive)
                                    .into_element()
                            } else {
                                badge()
                                    .label("Healthy")
                                    .tone(BadgeTone::Success)
                                    .into_element()
                            }
                        }),
                        None,
                    ))
                    .child(settings_inset_stacked_row(
                        false,
                        "Slow commands",
                        "Commands taking 100 ms or longer",
                        slow_list,
                    )),
            ),
            None,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_whole_numbers_within_limit_and_refuses_others() {
        assert_eq!(check_new_card_cap("0"), Ok(0));
        assert_eq!(check_new_card_cap(" 25 "), Ok(25));
        assert_eq!(check_new_card_cap("1000"), Ok(1000));
        assert!(check_new_card_cap("1001").unwrap_err().contains("1000"));
        assert!(check_new_card_cap("-1").is_err());
        assert!(check_new_card_cap("abc").is_err());
    }
}
