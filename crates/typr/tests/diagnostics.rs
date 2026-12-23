//! Library health and results: a stoppage shows one message, slow commands are listed or stated
//! absent, and a result line shows as a toast that leaves.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::diagnostics::{SlowCommand, stoppage_message};
use typr::pages::settings::{LibraryInfo, SettingsContext, SettingsSection, Values, settings};
use typr::ui::button::{Variant, action};
use typr::ui::toast::{Toasts, toast_stack};

fn health(stopped: bool, slow: Vec<SlowCommand>) -> impl IntoElement {
    typr::ui::tokens::install();
    let mut context = SettingsContext::new(LibraryInfo::default());
    context.initial_section = SettingsSection::Library;
    context.stopped = signal(stopped);
    context.slow = signal(slow);
    settings(Values::new(20), context, |_, _| {}, |_| {}, || {})
}

#[component]
fn Probe() -> impl IntoElement {
    health(true, vec![SlowCommand::new("load deck", 740)])
}

#[component]
fn Quiet() -> impl IntoElement {
    health(false, Vec::new())
}

#[component]
fn Results() -> impl IntoElement {
    typr::ui::tokens::install();
    let results = Toasts::new();
    view()
        .child(action(Variant::Default, "Import", move || {
            results.push("Imported 3 cards".into())
        }))
        .child(toast_stack(&results))
}

#[test]
fn a_stoppage_is_stated_once_and_absent_otherwise() {
    assert!(stoppage_message(true).is_some());
    assert!(stoppage_message(false).is_none());
}

#[test]
fn slow_commands_are_listed_and_a_stoppage_shows() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("text:/load deck · 740 ms/")?;
    app.wait_for("text:/library work stopped/")?;
    assert_eq!(app.screen().count("text:/library work stopped/")?, 1);
    Ok(())
}

#[test]
fn a_quiet_library_states_there_are_no_slow_commands() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Quiet>())).unwrap();
    app.wait_for("No slow commands recorded")?;
    assert_eq!(app.screen().count("text:/library work stopped/")?, 0);
    Ok(())
}

fn on_a_still_clock() -> Result<Headless, String> {
    let mut config = EngineConfig::new(Root::of::<Results>());
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:button[Import]")?;
    app.press("role:button[Import]")?;
    app.wait_for("Imported 3 cards")?;
    Ok(app)
}

#[test]
fn a_result_appears_then_leaves() -> Result<(), String> {
    let mut app = on_a_still_clock()?;
    app.fast_forward(Duration::from_secs(10))?;
    app.wait_for_gone("Imported 3 cards", Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn escape_dismisses_a_result_before_its_timeout() -> Result<(), String> {
    let mut app = on_a_still_clock()?;
    // Escape reaches the toast stack's cancel. The wait advances the manual clock, so it stays
    // well inside the timeout.
    app.press_key("escape")?;
    app.wait_for_gone("Imported 3 cards", Duration::from_secs(1))?;
    Ok(())
}
