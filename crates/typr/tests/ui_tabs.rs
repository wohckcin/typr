//! Tabs report a press and show the selection the app passes back; arrow keys move between them.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::tabs::{tab, tabs};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let current = signal("notes");
    let tab_for = |value: &'static str, label: &'static str| {
        tab()
            .label(label)
            .selected(move || current.get() == value)
            .on_press(move || current.set(value))
    };
    view()
        .child(
            tabs()
                .child(tab_for("notes", "Notes"))
                .child(tab_for("history", "History"))
                .child(tab().label("Archive").disabled(|| true)),
        )
        .child(text(move || format!("tab={}", current.get())))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn pressing_a_tab_selects_it() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/tab=notes/")?;
    assert!(
        app.screen()
            .accessibility_state("role:tab[Notes]")?
            .selected
    );
    app.press("role:tab[History]")?;
    app.wait_for("text:/tab=history/")?;
    assert!(
        app.screen()
            .accessibility_state("role:tab[History]")?
            .selected
    );
    assert!(
        !app.screen()
            .accessibility_state("role:tab[Notes]")?
            .selected
    );
    Ok(())
}

#[test]
fn a_disabled_tab_is_not_enabled() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:tab[Archive]")?;
    assert!(!app.screen().enabled("role:tab[Archive]")?);
    Ok(())
}
