#![expect(
    clippy::let_underscore_must_use,
    reason = "tests clean up temp dirs and drive the UI best-effort"
)]
//! The settings modal: two-pane navigation across all six sections, validation of every editable
//! `SettingKey` against `typr-core`, embedded shortcuts, deck-scoped import/export, and untruncated
//! library paths and diagnostics.

use std::path::PathBuf;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::diagnostics::SlowCommand;
use typr::pages::settings::{
    LibraryInfo, SettingsContext, SettingsSection, TransferAction, Values, check_new_card_cap,
    check_setting, human_size, settings,
};
use typr_core::model::{
    DEFAULT_WEIGHTS, Id, SchedulerKind, SettingKey, SettingValue, Settings, Theme,
};

/// `TYPR_DATA_DIR` is process-wide, so the tests that point the app at a library take turns.
static DATA_DIR: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn library() -> LibraryInfo {
    let mut info = LibraryInfo::default();
    info.database = PathBuf::from("/tmp/typr/typr.sqlite3");
    info.schema = 12;
    info.bytes = 131_072;
    info.attachments = PathBuf::from("/tmp/typr/attachments");
    info.logs = PathBuf::from("/tmp/typr/logs");
    info
}

fn render_probe(values: Values, ctx: SettingsContext) -> impl IntoElement {
    typr::ui::tokens::install();
    let settings_log = signal(Vec::<String>::new());
    let transfer_log = signal(Vec::<String>::new());
    let closed = signal(false);

    view()
        .flex_1()
        .child(view().flex_1().child(settings(
            values,
            ctx,
            move |key, value| {
                settings_log.update(|log| log.push(format!("{key:?}={}", value.text())));
            },
            move |action| {
                transfer_log.update(|log| log.push(format!("{action:?}")));
            },
            move || closed.set(true),
        )))
        .child(
            text(move || {
                format!(
                    "cap={} font={} step={} max_iv={} rev={} ret={} sched={} closed={} events=[{}] transfers=[{}]",
                    values.cap.get(),
                    values.preview_font_size.get(),
                    values.learning_step.get(),
                    values.max_interval.get(),
                    values.reverse_default.get(),
                    values.retention.get(),
                    values.scheduler.get().as_str(),
                    closed.get(),
                    settings_log.get().join(";"),
                    transfer_log.get().join(";"),
                )
            })
            .text_xs(),
        )
}

fn start_probe<C: nsh_core::element::Component>() -> Result<Headless, String>
where
    C::Props: Default,
{
    let mut app = Headless::start(EngineConfig::new(Root::of::<C>())).unwrap();
    app.first_render()?;
    app.set_viewport(size(px(960.0), px(640.0)))?;
    Ok(app)
}

#[component]
fn DefaultProbe() -> impl IntoElement {
    let values = Values::new(20);
    let mut ctx = SettingsContext::new(library());
    ctx.decks = signal(vec![(2, "Biology".to_owned()), (1, "Spanish".to_owned())]);
    ctx.slow = signal(vec![SlowCommand::new("SaveCard", 240)]);
    render_probe(values, ctx)
}

#[component]
fn EmptyDecksProbe() -> impl IntoElement {
    let values = Values::new(20);
    let ctx = SettingsContext::new(library());
    render_probe(values, ctx)
}

#[component]
fn LongPathProbe() -> impl IntoElement {
    let values = Values::new(20);
    let mut info = library();
    info.database = PathBuf::from(
        "/Users/example/Library/Application Support/typr/profiles/long-study-profile-name-for-wrapping-verification/typr-library.sqlite3",
    );
    assert!(info.database.display().to_string().len() >= 120);
    let mut ctx = SettingsContext::new(info);
    ctx.stopped = signal(false);
    ctx.slow = signal(vec![SlowCommand::new("SaveCard", 240)]);
    render_probe(values, ctx)
}

#[test]
fn check_setting_matches_store_validation_for_every_editable_key() {
    let valid_weights = DEFAULT_WEIGHTS
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let spaced_weights = DEFAULT_WEIGHTS
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let eighteen_weights = DEFAULT_WEIGHTS[..18]
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut negative_weights = DEFAULT_WEIGHTS.to_vec();
    negative_weights[0] = -0.1;
    let negative_weights = negative_weights
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut nan_weights = DEFAULT_WEIGHTS
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>();
    nan_weights[3] = "NaN".to_owned();
    let nan_weights = nan_weights.join(",");

    let cases: &[(SettingKey, &[&str])] = &[
        (
            SettingKey::PreviewFontSize,
            &["9", "10", " 14 ", "28", "29", "abc", "-1"],
        ),
        (
            SettingKey::NewPerDay,
            &["0", " 25 ", "1000", "1001", "-1", "abc"],
        ),
        (
            SettingKey::LearningStepMinutes,
            &["0", "1", " 10 ", "1440", "1441", "abc"],
        ),
        (
            SettingKey::MaxIntervalDays,
            &["0", "1", " 365 ", "3650", "3651", "abc"],
        ),
        (
            SettingKey::Retention,
            &["69", "70", " 90 ", "97", "98", "abc"],
        ),
    ];

    for (key, inputs) in cases {
        for raw in *inputs {
            assert_eq!(
                check_setting(*key, raw).is_ok(),
                key.parse_value(raw.trim()).is_ok(),
                "mismatch for {key:?} with {raw:?}"
            );
        }
    }

    for raw in [
        valid_weights.as_str(),
        spaced_weights.as_str(),
        eighteen_weights.as_str(),
        negative_weights.as_str(),
        nan_weights.as_str(),
        "",
    ] {
        assert_eq!(
            check_setting(SettingKey::Weights, raw).is_ok(),
            SettingKey::Weights.parse_value(raw.trim()).is_ok(),
            "mismatch for Weights with {raw:?}"
        );
    }

    let font_err = check_setting(SettingKey::PreviewFontSize, "50").unwrap_err();
    assert!(
        font_err.contains("10") && font_err.contains("28"),
        "{font_err}"
    );

    let step_err = check_setting(SettingKey::LearningStepMinutes, "0").unwrap_err();
    assert!(
        step_err.contains('1') && step_err.contains("1440"),
        "{step_err}"
    );

    let max_iv_err = check_setting(SettingKey::MaxIntervalDays, "3651").unwrap_err();
    assert!(
        max_iv_err.contains('1') && max_iv_err.contains("3650"),
        "{max_iv_err}"
    );

    let ret_err = check_setting(SettingKey::Retention, "99").unwrap_err();
    assert!(
        ret_err.contains("70") && ret_err.contains("97"),
        "{ret_err}"
    );

    let weight_err = check_setting(SettingKey::Weights, &eighteen_weights).unwrap_err();
    assert!(weight_err.contains("19"), "{weight_err}");

    assert_eq!(
        check_setting(SettingKey::PreviewFontSize, "20"),
        Ok(SettingValue::Number(20))
    );
    assert_eq!(
        check_setting(SettingKey::Theme, "dark"),
        Ok(SettingValue::Theme(Theme::Dark))
    );
    assert_eq!(
        check_setting(SettingKey::InterfaceStyle, "glass"),
        Ok(SettingValue::InterfaceStyle(
            typr_core::model::InterfaceStyle::Glass
        ))
    );
    assert_eq!(
        check_setting(SettingKey::InterfaceStyle, "classic"),
        Ok(SettingValue::InterfaceStyle(
            typr_core::model::InterfaceStyle::Classic
        ))
    );
    assert!(check_setting(SettingKey::InterfaceStyle, "metal").is_err());
    assert_eq!(
        check_setting(SettingKey::Scheduler, "fsrs"),
        Ok(SettingValue::Scheduler(SchedulerKind::Fsrs))
    );
    assert_eq!(
        check_setting(SettingKey::ReverseDefault, "1"),
        Ok(SettingValue::Flag(true))
    );

    assert_eq!(SettingsSection::default(), SettingsSection::General);
    let _actions: [TransferAction; 6] = [
        TransferAction::ImportArchive,
        TransferAction::ExportLibrary,
        TransferAction::ImportCsv(1 as Id),
        TransferAction::ExportCsv(1 as Id),
        TransferAction::ImportMarkdown(1 as Id),
        TransferAction::ExportMarkdown(1 as Id),
    ];
}

#[component]
fn FromSettingsProbe() -> impl IntoElement {
    let mut custom = Settings::default();
    custom.theme = Theme::Dark;
    custom.preview_font_size = 20;
    custom.new_per_day = 45;
    custom.scheduler = SchedulerKind::Fsrs;
    custom.learning_step_minutes = 15;
    custom.max_interval_days = 730;
    custom.reverse_default = true;
    custom.retention = 85;
    custom.weights[0] = 0.55;

    let values = Values::from_settings(&custom);
    let mut ctx = SettingsContext::new(library());
    ctx.initial_section = SettingsSection::Review;
    render_probe(values, ctx)
}

#[test]
fn values_from_settings_hydrates_every_setting_key() -> Result<(), String> {
    let mut app = start_probe::<FromSettingsProbe>()?;
    // initial_section = Review opens directly on Review & FSRS with FSRS-5 fields visible.
    app.wait_for("Target retention (%)")?;
    app.wait_for("text:/cap=45 font=20 step=15 max_iv=730 rev=true ret=85 sched=fsrs/")?;
    assert_eq!(
        app.screen()
            .input_field_text("label:FSRS weights")?
            .unwrap_or_default()
            .split(',')
            .next(),
        Some("0.55")
    );
    Ok(())
}

#[test]
fn left_rail_switches_all_six_sections_and_close_button_fires() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;

    for rail_item in [
        "Account",
        "General",
        "Review & FSRS",
        "Shortcuts",
        "Import & Export",
        "Library & Diagnostics",
    ] {
        app.wait_for(&format!("role:button[{rail_item}]"))?;
    }

    // Default section is General.
    app.wait_for("Theme")?;
    app.wait_for("Preview font size")?;
    app.wait_for("id:font-size-preview")?;

    let rail = app
        .screen()
        .layout("id:settings-rail")?
        .ok_or("missing settings-rail")?;
    assert!(
        (rail.bounds.size.width.0 - 214.0).abs() < 1.0,
        "expected 214pt rail, got {:?}",
        rail.bounds
    );
    let modal = app
        .screen()
        .layout("id:settings-modal")?
        .ok_or("missing settings-modal")?;
    let content = app
        .screen()
        .layout("id:settings-content")?
        .ok_or("missing settings-content")?;
    assert!(
        content.bounds.size.width.0 <= 560.0 + 1.0,
        "content width exceeded 560pt: {:?}",
        content.bounds
    );
    let rail_right = rail.bounds.origin.x.0 + rail.bounds.size.width.0;
    let modal_right = modal.bounds.origin.x.0 + modal.bounds.size.width.0;
    let left_margin = content.bounds.origin.x.0 - rail_right;
    let right_margin = modal_right - (content.bounds.origin.x.0 + content.bounds.size.width.0);
    assert!(
        (left_margin - right_margin).abs() < 1.5,
        "settings body margins should be symmetric: left={left_margin}, right={right_margin}"
    );

    app.press("role:button[Account]")?;
    app.wait_for("Local library")?;

    app.press("role:button[Review & FSRS]")?;
    app.wait_for("New cards a day")?;

    app.press("role:button[Shortcuts]")?;
    app.wait_for("Review cards that are due")?;

    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Import archive]")?;

    app.press("role:button[Library & Diagnostics]")?;
    app.wait_for("Schema 12")?;

    app.press("role:button[General]")?;
    app.wait_for("Theme")?;

    app.press("role:button[Close settings]")?;
    app.wait_for("text:/closed=true/")?;
    Ok(())
}

#[test]
fn account_section_shows_local_storage_and_no_sync_row() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Account]")?;
    app.wait_for("Local library")?;
    assert_eq!(app.screen().count("role:switch[Cloud sync]")?, 0);
    assert!(!app.screen().shows("Sync"));
    Ok(())
}

#[test]
fn general_section_updates_theme_and_preview_font_size_with_live_preview() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.wait_for("Theme")?;

    app.press("role:button[Dark]")?;
    app.wait_for("text:/Theme=dark/")?;

    app.clear("label:Preview font size")?;
    app.type_text("label:Preview font size", "20")?;
    app.press("role:button[Apply preview font size]")?;
    app.wait_for("text:/PreviewFontSize=20/")?;
    app.wait_for("text:/font=20/")?;
    app.wait_for("id:font-size-preview >> text:/20 pt/")?;

    app.clear("label:Preview font size")?;
    app.type_text("label:Preview font size", "50")?;
    app.press("role:button[Apply preview font size]")?;
    app.wait_for("text:/10.*28/")?;
    assert!(
        app.screen()
            .accessibility_state("label:Preview font size")?
            .invalid,
        "invalid preview font size should mark input invalid"
    );
    app.wait_for("text:/font=20/")?;
    Ok(())
}

#[test]
fn every_validated_setting_refuses_out_of_range_values_without_mutating_state() -> Result<(), String>
{
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("New cards a day")?;

    // New cards a day: valid + invalid.
    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "35")?;
    app.press("role:button[Apply new cards a day]")?;
    app.wait_for("text:/NewPerDay=35/")?;
    app.wait_for("text:/cap=35/")?;

    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "1001")?;
    app.press("role:button[Apply new cards a day]")?;
    app.wait_for("text:/1000 or less/")?;
    assert!(
        app.screen()
            .accessibility_state("label:New cards a day")?
            .invalid
    );
    app.wait_for("text:/cap=35/")?;

    // Learning step (minutes): valid + invalid.
    app.clear("label:Learning step (minutes)")?;
    app.type_text("label:Learning step (minutes)", "15")?;
    app.press("role:button[Apply learning step]")?;
    app.wait_for("text:/LearningStepMinutes=15/")?;
    app.wait_for("text:/step=15/")?;

    app.clear("label:Learning step (minutes)")?;
    app.type_text("label:Learning step (minutes)", "0")?;
    app.press("role:button[Apply learning step]")?;
    app.wait_for("text:/1.*1440/")?;
    assert!(
        app.screen()
            .accessibility_state("label:Learning step (minutes)")?
            .invalid
    );
    app.wait_for("text:/step=15/")?;

    // Max interval (days): valid + invalid.
    app.clear("label:Max interval (days)")?;
    app.type_text("label:Max interval (days)", "730")?;
    app.press("role:button[Apply max interval]")?;
    app.wait_for("text:/MaxIntervalDays=730/")?;
    app.wait_for("text:/max_iv=730/")?;

    app.clear("label:Max interval (days)")?;
    app.type_text("label:Max interval (days)", "3651")?;
    app.press("role:button[Apply max interval]")?;
    app.wait_for("text:/1.*3650/")?;
    assert!(
        app.screen()
            .accessibility_state("label:Max interval (days)")?
            .invalid
    );
    app.wait_for("text:/max_iv=730/")?;

    // Reverse cards by default switch.
    app.press("role:switch[Reverse cards by default]")?;
    app.wait_for("text:/ReverseDefault=1/")?;
    app.wait_for("text:/rev=true/")?;

    // FSRS-5 fields are hidden while Fixed scheduler is active.
    assert!(!app.screen().shows("Target retention (%)"));
    assert!(!app.screen().shows("FSRS weights"));

    // Switch Scheduler from Fixed to FSRS-5.
    app.press("role:button[FSRS-5]")?;
    app.wait_for("text:/Scheduler=fsrs/")?;
    app.wait_for("text:/sched=fsrs/")?;
    app.wait_for("Target retention (%)")?;
    app.wait_for("FSRS weights")?;

    // Target retention (%): valid + invalid.
    app.clear("label:Target retention (%)")?;
    app.type_text("label:Target retention (%)", "85")?;
    app.press("role:button[Apply target retention]")?;
    app.wait_for("text:/Retention=85/")?;
    app.wait_for("text:/ret=85/")?;

    app.clear("label:Target retention (%)")?;
    app.type_text("label:Target retention (%)", "99")?;
    app.press("role:button[Apply target retention]")?;
    app.wait_for("text:/70.*97/")?;
    assert!(
        app.screen()
            .accessibility_state("label:Target retention (%)")?
            .invalid
    );
    app.wait_for("text:/ret=85/")?;

    // FSRS weights: valid + invalid + Reset to defaults.
    let mut custom = DEFAULT_WEIGHTS.to_vec();
    custom[0] = 0.5;
    let custom_text = custom
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    app.clear("label:FSRS weights")?;
    app.type_text("label:FSRS weights", &custom_text)?;
    app.press("role:button[Apply FSRS weights]")?;
    app.wait_for(&format!("text:/Weights={custom_text}/"))?;

    app.clear("label:FSRS weights")?;
    app.type_text("label:FSRS weights", "0.4,1.2")?;
    app.press("role:button[Apply FSRS weights]")?;
    app.wait_for("text:/19/")?;
    assert!(
        app.screen()
            .accessibility_state("label:FSRS weights")?
            .invalid
    );

    let default_text = DEFAULT_WEIGHTS
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    app.press("role:button[Reset to defaults]")?;
    app.wait_for(&format!("text:/Weights={default_text}/"))?;
    Ok(())
}

#[test]
fn shortcuts_section_embeds_filterable_keymap_with_keycaps() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Shortcuts]")?;
    app.wait_for("Review cards that are due")?;
    app.wait_for("Filter shortcuts")?;

    app.type_text("Filter shortcuts", "sett")?;
    app.wait_for("Settings")?;
    assert!(
        !app.screen().shows("Review cards that are due"),
        "typing should filter shortcut rows"
    );

    app.press("Settings")?;
    app.settle();
    app.wait_for("text:/events=\\[\\]/")?;
    app.wait_for("text:/closed=false/")?;
    Ok(())
}

#[test]
fn import_export_section_picks_deck_and_dispatches_all_six_transfer_actions() -> Result<(), String>
{
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("label:Target deck")?;

    app.press("label:Target deck")?;
    app.wait_for("Spanish")?;
    app.press("Spanish")?;

    for control in [
        "Import archive",
        "Export library",
        "Import CSV",
        "Export CSV",
        "Import Markdown",
        "Export Markdown",
    ] {
        app.press(&format!("role:button[{control}]"))?;
    }

    app.wait_for(
        "text:/ImportArchive;ExportLibrary;ImportCsv\\(1\\);ExportCsv\\(1\\);ImportMarkdown\\(1\\);ExportMarkdown\\(1\\)/",
    )?;
    Ok(())
}

#[test]
fn import_export_disables_deck_transfers_when_no_live_decks_exist() -> Result<(), String> {
    let mut app = start_probe::<EmptyDecksProbe>()?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Import archive]")?;

    for disabled_btn in [
        "Import CSV",
        "Export CSV",
        "Import Markdown",
        "Export Markdown",
    ] {
        assert!(
            !app.screen()
                .enabled(&format!("role:button[{disabled_btn}]"))?,
            "{disabled_btn} should be disabled with no live decks"
        );
    }

    assert!(app.screen().enabled("role:button[Import archive]")?);
    assert!(app.screen().enabled("role:button[Export library]")?);

    app.press("role:button[Import archive]")?;
    app.press("role:button[Export library]")?;
    app.wait_for("text:/ImportArchive;ExportLibrary/")?;
    Ok(())
}

#[test]
fn validation_error_renders_full_width_below_row_without_shifting_label() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("New cards a day")?;

    let label_before = app
        .screen()
        .layout("text:New cards a day")?
        .ok_or("missing label before error")?;
    let apply_before = app
        .screen()
        .layout("role:button[Apply new cards a day]")?
        .ok_or("missing apply button before error")?;

    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "1001")?;
    app.press("role:button[Apply new cards a day]")?;
    app.wait_for("text:/1000 or less/")?;

    let label_after = app
        .screen()
        .layout("text:New cards a day")?
        .ok_or("missing label after error")?;
    let apply_after = app
        .screen()
        .layout("role:button[Apply new cards a day]")?
        .ok_or("missing apply button after error")?;
    let error_layout = app
        .screen()
        .layout("text:/1000 or less/")?
        .ok_or("missing error layout")?;

    assert!(
        (label_after.bounds.origin.x.0 - label_before.bounds.origin.x.0).abs() < 0.5
            && (label_after.bounds.origin.y.0 - label_before.bounds.origin.y.0).abs() < 0.5
            && (label_after.bounds.size.width.0 - label_before.bounds.size.width.0).abs() < 0.5,
        "label column shifted when error appeared: before={:?}, after={:?}",
        label_before.bounds,
        label_after.bounds
    );
    assert!(
        (apply_after.bounds.origin.x.0 - apply_before.bounds.origin.x.0).abs() < 0.5
            && (apply_after.bounds.origin.y.0 - apply_before.bounds.origin.y.0).abs() < 0.5,
        "apply button shifted when error appeared: before={:?}, after={:?}",
        apply_before.bounds,
        apply_after.bounds
    );
    assert!(
        (error_layout.bounds.origin.x.0 - label_before.bounds.origin.x.0).abs() < 1.0,
        "error should align at leading edge of row, not under right control: error={:?}, label={:?}",
        error_layout.bounds,
        label_before.bounds
    );
    assert!(
        error_layout.bounds.origin.y.0
            >= apply_before.bounds.origin.y.0 + apply_before.bounds.size.height.0 - 0.5,
        "error should sit below the title/control line: error={:?}, apply={:?}",
        error_layout.bounds,
        apply_before.bounds
    );
    Ok(())
}

#[test]
fn importing_archive_while_settings_is_open_refreshes_target_deck_live() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library_with_theme("live-decks", None);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.on_open_dialog(vec![
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mochi-import.mochi"),
    ])?;

    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("label:Target deck")?;
    assert!(!app.screen().shows("Imported"));

    app.press("role:button[Import archive]")?;
    app.wait_for("role:treeitem[Imported]")?;

    app.press("label:Target deck")?;
    app.wait_for("Imported")?;
    Ok(())
}

#[test]
fn long_library_paths_remain_complete_and_untruncated() -> Result<(), String> {
    let mut app = start_probe::<LongPathProbe>()?;
    app.press("role:button[Library & Diagnostics]")?;

    let expected_path = "/Users/example/Library/Application Support/typr/profiles/long-study-profile-name-for-wrapping-verification/typr-library.sqlite3";
    app.wait_for("role:button[Show Database in Finder]")?;
    app.wait_for("text:/long-study-profile-name-for-wrapping-verification/")?;
    assert!(
        app.screen().texts().contains(&expected_path),
        "full 120+ char database path missing: {:?}",
        app.screen().texts()
    );
    assert!(
        app.screen().texts().iter().all(|t| !t.contains('…')),
        "storage paths must not be truncated with an ellipsis: {:?}",
        app.screen().texts()
    );

    app.wait_for("role:button[Show Database in Finder]")?;
    app.wait_for("role:button[Show Attachments in Finder]")?;
    app.wait_for("role:button[Show Logs in Finder]")?;
    app.wait_for("Schema 12")?;
    app.wait_for("text:128 KB")?;
    app.wait_for("Healthy")?;
    app.wait_for("Slow commands")?;
    app.wait_for("text:/SaveCard · 240 ms/")?;
    Ok(())
}

#[test]
fn an_out_of_range_cap_is_refused_and_the_old_value_stays() {
    assert_eq!(
        check_new_card_cap("100000"),
        Err("New cards a day must be 1000 or less".to_string())
    );
    assert!(check_new_card_cap("abc").is_err());
    assert_eq!(check_new_card_cap(" 25 "), Ok(25));
}

#[test]
fn a_refused_cap_names_its_limit_on_screen() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("text:/cap=20/")?;
    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "100000")?;
    app.press("role:button[Apply new cards a day]")?;
    app.wait_for("text:/1000 or less/")?;
    app.wait_for("text:/cap=20/")?;
    Ok(())
}

#[test]
fn an_accepted_cap_takes_effect_at_once() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("text:/cap=20/")?;
    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "35")?;
    app.press("role:button[Apply new cards a day]")?;
    app.wait_for("text:/cap=35/")?;
    Ok(())
}

#[test]
fn an_accepted_cap_persists_across_a_restart() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let db = typr_core::store::Db::open(&path).expect("open");
    db.apply(
        &typr_core::store::Command::SetSetting {
            key: typr_core::model::SettingKey::NewPerDay,
            value: typr_core::model::SettingValue::Number(35),
        },
        0,
    )
    .expect("store cap");
    drop(db);

    let reopened = typr_core::store::Db::open(&path).expect("reopen");
    assert_eq!(reopened.settings().expect("settings").new_per_day, 35);
}

/// An empty library on disk, with `theme` stored when given.
fn library_with_theme(name: &str, theme: Option<typr_core::model::Theme>) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    if let Some(theme) = theme {
        db.apply(
            &typr_core::store::Command::SetSetting {
                key: typr_core::model::SettingKey::Theme,
                value: typr_core::model::SettingValue::Theme(theme),
            },
            0,
        )
        .unwrap();
    }
    root
}

#[test]
fn the_theme_control_writes_the_stored_theme() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library_with_theme("control", None);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("role:button[Light]")?;
    app.press("role:button[Light]")?;
    app.settle();
    // Dropping the app joins the store worker so the queued write has landed before reopening.
    drop(app);
    let stored = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .settings()
        .unwrap()
        .theme;
    assert_eq!(stored, typr_core::model::Theme::Light);
    Ok(())
}

#[test]
fn the_interface_style_defaults_to_classic_and_persists_glass_toggle() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library_with_theme("interface-style", None);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("role:button[Glass]")?;
    app.press("role:button[Glass]")?;
    app.settle();
    drop(app);

    let stored = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .settings()
        .unwrap()
        .interface_style;
    assert_eq!(stored, typr_core::model::InterfaceStyle::Glass);

    let mut reopened = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    reopened.set_viewport(typr::ui::tokens::window_size())?;
    reopened.wait_for("Settings")?;
    reopened.press("Settings")?;
    reopened.wait_for("role:button[Classic]")?;
    reopened.press("role:button[Classic]")?;
    reopened.settle();
    drop(reopened);

    let restored = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .settings()
        .unwrap()
        .interface_style;
    assert_eq!(restored, typr_core::model::InterfaceStyle::Classic);
    Ok(())
}

#[test]
fn the_screen_accepts_exactly_the_caps_the_store_keeps() {
    use typr_core::model::{SettingKey, SettingValue};
    for cap in [0_u32, 1, 999, 1_000, 1_001, 10_000] {
        assert_eq!(
            check_new_card_cap(&cap.to_string()).is_ok(),
            SettingKey::NewPerDay
                .validate(&SettingValue::Number(cap))
                .is_ok(),
            "a cap of {cap}"
        );
    }
}

#[test]
fn the_screen_offers_no_review_counts_switch_that_nothing_reads() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.wait_for("Theme")?;
    assert!(!app.screen().shows("Show review counts"));
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("New cards a day")?;
    assert!(!app.screen().shows("Show review counts"));
    Ok(())
}

#[test]
fn a_library_size_reads_in_units() {
    assert_eq!(human_size(512), "512 bytes");
    assert_eq!(human_size(131_072), "128 KB");
    assert_eq!(human_size(5_242_880), "5.0 MB");
}

#[test]
fn the_screen_has_no_breadcrumb_or_setting_search() -> Result<(), String> {
    let mut app = start_probe::<DefaultProbe>()?;
    app.wait_for("Theme")?;
    assert!(!app.screen().shows("Settings / General"));
    assert_eq!(app.screen().count("text:Find a setting")?, 0);
    Ok(())
}
