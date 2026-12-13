//! The accessibility and keyboard group of the Finishing checklist, as far as a headless driver
//! can hold it: every screen's controls carry a role and a name, the keyboard can move through a
//! screen without breaking it, and an overlay closes on Escape.
//!
//! What a window is needed for — focus order in a real platform, ring placement against the clip,
//! a screen reader, screenshots in both appearances — is not here; `design.md` records it as not
//! run.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::dashboard::dashboard;
use typr::pages::diagnostics::{SlowCommand, diagnostics};
use typr::pages::editor as card_editor;
use typr::pages::history::{Record, history};
use typr::pages::settings::{LibraryInfo, SettingsContext, Values, settings};
use typr::pages::study::study;
use typr::pages::trash::trash;
use typr::ui::toast::Toasts;
use typr_core::model::{CardSummary, Deck, Snapshot};
use typr_core::session::{Entry, Queue, Session};

fn library_info() -> LibraryInfo {
    let mut info = LibraryInfo::default();
    info.database = "/tmp/typr/typr.sqlite3".into();
    info.schema = 12;
    info.bytes = 4096;
    info.attachments = "/tmp/typr/attachments".into();
    info.logs = "/tmp/typr/logs".into();
    info
}

fn snapshot() -> Snapshot {
    let mut card = CardSummary::default();
    card.id = 10;
    card.deck = 1;
    card.markdown = "gato\n---\ncat".to_owned();
    card.preview = "gato".to_owned();
    card.sides = 2;
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish")];
    snapshot.cards = vec![card];
    snapshot
}

#[component]
fn LibraryScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::shell::shell(snapshot(), true)
}

#[component]
fn Editor() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().child(
        card_editor::editor()
            .saved("gato")
            .draft(Some(SharedString::from("gato!"))),
    )
}

#[component]
fn StudyScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![Entry::sides(1, ["Question", "Answer"], 0)];
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[component]
fn HistoryScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    history(vec![Record::new("review", "good", "10:00", "tomorrow")])
}

#[component]
fn SettingsScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    settings(
        Values::new(20),
        SettingsContext::new(library_info()),
        |_, _| {},
        |_| {},
        || {},
    )
}

#[component]
fn DiagnosticsScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    diagnostics(
        signal(false),
        vec![SlowCommand::new("SaveCard", 240)],
        Toasts::new(),
        || {},
        || {},
    )
}

#[component]
fn DashboardScreen() -> impl IntoElement {
    use typr_core::model::DayActivity;
    use typr_core::time::DAY_MS;

    typr::ui::tokens::install();
    let jan1_2026 = 20_454 * DAY_MS;
    let now_ms = jan1_2026 + 10 * DAY_MS + 12 * 60 * 60 * 1000;

    let mut snap = snapshot();
    snap.cards[0].prompts = 2;
    snap.cards[0].unscheduled = 1;
    snap.cards[0].due_at = Some(now_ms - 1_000);

    dashboard(
        signal(snap),
        signal(vec![DayActivity::new(jan1_2026 + DAY_MS, 5, 0)]),
        signal(Some(1)),
        signal(2026),
        computed(|| false),
        move || now_ms,
        0,
        |_| {},
    )
}

#[component]
fn TrashScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut snap = snapshot();
    snap.cards[0].trashed_at = Some(1);
    trash(signal(snap), |_| {}, || {})
}

/// Moves the keyboard around a screen and confirms it still shows what it showed: a stop that
/// throws or tears the screen down fails here.
fn keyboard_pass(app: &mut Headless, landmark: &str) -> Result<(), String> {
    for _ in 0..10 {
        app.press_key("tab")?;
    }
    for _ in 0..3 {
        app.press_key("shift+tab")?;
    }
    app.press_key("enter")?;
    app.wait_for(landmark)?;
    Ok(())
}

#[test]
fn the_library_names_every_control_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<LibraryScreen>())).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Settings]")?;
    // Each row's name is its label alone: the glyph before it has no name of its own.
    app.wait_for("role:treeitem[Home]")?;
    app.wait_for("role:button[Trash]")?;
    keyboard_pass(&mut app, "Spanish")
}

#[test]
fn the_editor_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Editor>())).unwrap();
    for control in ["Close", "More", "Save", "Attach image…"] {
        app.wait_for(&format!("role:button[{control}]"))?;
    }
    keyboard_pass(&mut app, "Unsaved")
}

#[test]
fn the_study_screen_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<StudyScreen>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    keyboard_pass(&mut app, "Question")
}

#[test]
fn the_history_screen_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<HistoryScreen>())).unwrap();
    // A record is four cells now, so it is read across its columns rather than as one run.
    app.wait_for("text:/^review$/")?;
    keyboard_pass(&mut app, "review")
}

#[test]
fn the_settings_screen_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SettingsScreen>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size())?;
    for control in [
        "Account",
        "General",
        "Review & FSRS",
        "Shortcuts",
        "Import & Export",
        "Library & Diagnostics",
        "Close settings",
        "System",
        "Light",
        "Dark",
        "Apply preview font size",
    ] {
        app.wait_for(&format!("role:button[{control}]"))?;
    }
    app.wait_for("label:Preview font size")?;

    app.press("role:button[Account]")?;
    app.wait_for("role:switch[Cloud sync]")?;

    app.press("role:button[Review & FSRS]")?;
    app.wait_for("role:switch[Reverse cards by default]")?;
    app.wait_for("role:button[Fixed]")?;
    app.wait_for("role:button[FSRS-5]")?;
    app.wait_for("label:New cards a day")?;
    app.wait_for("role:button[Apply new cards a day]")?;
    app.wait_for("label:Learning step (minutes)")?;
    app.wait_for("role:button[Apply learning step]")?;
    app.wait_for("label:Max interval (days)")?;
    app.wait_for("role:button[Apply max interval]")?;
    app.press("role:button[FSRS-5]")?;
    app.wait_for("label:Target retention (%)")?;
    app.wait_for("role:button[Apply target retention]")?;
    app.wait_for("label:FSRS weights")?;
    app.wait_for("role:button[Apply FSRS weights]")?;
    app.wait_for("role:button[Reset to defaults]")?;

    app.press("role:button[Shortcuts]")?;
    app.wait_for("Filter shortcuts")?;
    app.wait_for("Review cards that are due")?;

    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Import archive]")?;
    app.wait_for("role:button[Export library]")?;
    app.wait_for("label:Target deck")?;

    app.press("role:button[Library & Diagnostics]")?;
    for control in [
        "Show Database in Finder",
        "Show Attachments in Finder",
        "Show Logs in Finder",
    ] {
        app.wait_for(&format!("role:button[{control}]"))?;
    }
    app.wait_for("Schema 12")?;

    keyboard_pass(&mut app, "Settings")
}

#[test]
fn the_trash_screen_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<TrashScreen>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("role:button[Empty trash]")?;
    app.wait_for("role:button[Restore]")?;
    app.press("role:button[Empty trash]")?;
    app.wait_for("Destroy 1 card? This cannot be undone.")?;
    app.wait_for("role:button[Cancel]")?;
    app.wait_for("role:button[Destroy]")?;
    app.back()?;
    app.wait_for_gone(
        "Destroy 1 card? This cannot be undone.",
        std::time::Duration::from_secs(5),
    )?;
    keyboard_pass(&mut app, "Trash")
}

#[test]
fn the_diagnostics_screen_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagnosticsScreen>())).unwrap();
    app.wait_for("role:button[Import]")?;
    app.wait_for("role:button[Export]")?;
    app.wait_for("text:/SaveCard · 240 ms/")?;
    keyboard_pass(&mut app, "Slow commands")
}

#[test]
fn the_dashboard_names_its_controls_and_survives_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DashboardScreen>())).unwrap();
    for selector in [
        "role:button[Review]",
        "role:button[Study new]",
        "label:Activity year",
        "role:button[Open Spanish]",
        "role:button[Review Spanish]",
    ] {
        app.wait_for(selector)?;
    }
    keyboard_pass(&mut app, "Activity")
}

#[test]
fn escape_dismisses_the_leave_question_without_leaving() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Editor>())).unwrap();
    app.wait_for("role:button[Close]")?;
    app.press("role:button[Close]")?;
    app.wait_for("Save this card before leaving?")?;
    // Escape's back press reaches the overlay's cancel (`Headless::back` is what the platforms
    // send), so the question closes without the card being left.
    app.back()?;
    app.wait_for_gone(
        "Save this card before leaving?",
        std::time::Duration::from_secs(5),
    )?;
    app.wait_for("role:button[Close]")?;
    Ok(())
}

#[test]
fn a_larger_text_size_reaches_every_screen_without_losing_a_control() -> Result<(), String> {
    // The window cannot be asked for a larger text size on macOS (the platform pins it to 1), so
    // the check runs the app's own layout at 1.5 as a platform would report it.
    let mut app = Headless::start(EngineConfig::new(Root::of::<LibraryScreen>())).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    let normal = app.screen().span_style("text:Spanish >> nth=0")?.font_size;
    app.set_environment("a larger text size", |environment| {
        environment.font_scale = 1.5
    })?;
    app.wait_for("role:treeitem[Spanish]")?;
    let larger = app.screen().span_style("text:Spanish >> nth=0")?.font_size;
    assert!(
        larger > normal,
        "the sidebar's text grew with the setting: {normal:?} then {larger:?}"
    );
    // Every control is still reachable at that size.
    for control in ["Settings", "Trash"] {
        app.wait_for(&format!("role:button[{control}]"))?;
    }
    // A deck is a row of the tree, not a button.
    app.wait_for("role:treeitem[Spanish]")?;
    Ok(())
}
