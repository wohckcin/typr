//! A checkbox and a switch report the value they ask for; the app writes it back.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{checkbox::checkbox, switch::switch};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let box_on = signal(false);
    let switch_on = signal(false);
    view()
        .gap_2()
        .child(
            checkbox()
                .label("Remember")
                .checked(move || box_on.get())
                .on_change(move |next: &bool| box_on.set(*next)),
        )
        .child(
            switch()
                .label("Sound")
                .checked(move || switch_on.get())
                .on_change(move |next: &bool| switch_on.set(*next)),
        )
        .child(text(move || {
            format!("box={} switch={}", box_on.get(), switch_on.get())
        }))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn pressing_the_checkbox_checks_it() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/box=false/")?;
    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=true/")?;
    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=false/")?;
    Ok(())
}

#[test]
fn pressing_the_switch_turns_it_on() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/switch=false/")?;
    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=true/")?;
    Ok(())
}
