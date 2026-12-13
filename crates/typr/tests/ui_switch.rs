//! A checkbox and a switch report the value they ask for; the app writes it back.

use nsh_core::{AccessibilityRole, Checked, prelude::*};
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

#[test]
fn checkbox_shows_checked_indicator_only_when_checked() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/box=false/")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:checkbox[Remember]"))?
        .ok_or("checkbox missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Checkbox));
    assert_eq!(a11y.checked, Some(Checked::False));
    assert!(
        !app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );

    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:checkbox[Remember]")?
            .checked,
        Some(Checked::True)
    );
    assert!(
        app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );
    let indicator = app
        .screen()
        .layout("role:checkbox[Remember] >> id:checkbox-check")?
        .ok_or("checked indicator missing layout")?;
    assert!(!indicator.hidden && !indicator.clipped);

    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=false/")?;
    assert!(
        !app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );
    Ok(())
}

#[test]
fn switch_preserves_role_and_toggles_under_reduced_motion() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<Probe>());
    config.environment.reduce_motion = true;
    let mut app = Headless::start(config).unwrap();

    app.wait_for("text:/switch=false/")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:switch[Sound]"))?
        .ok_or("switch missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Switch));
    assert_eq!(a11y.checked, Some(Checked::False));

    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Sound]")?
            .checked,
        Some(Checked::True)
    );

    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=false/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Sound]")?
            .checked,
        Some(Checked::False)
    );
    Ok(())
}

#[test]
fn disabled_switch_refuses_presses_and_uses_accessibility_label() -> Result<(), String> {
    #[component]
    fn DisabledProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let on = signal(false);
        view()
            .p_4()
            .gap_2()
            .child(
                switch()
                    .checked(move || on.get())
                    .disabled(true)
                    .accessibility_label(Some("Cloud sync".into()))
                    .on_change(move |next: &bool| on.set(*next)),
            )
            .child(text(move || format!("on={}", on.get())))
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<DisabledProbe>())).unwrap();
    app.wait_for("text:on=false")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:switch[Cloud sync]"))?
        .ok_or("disabled switch missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Switch));
    assert_eq!(a11y.checked, Some(Checked::False));
    assert!(
        app.screen()
            .accessibility_state("role:switch[Cloud sync]")?
            .disabled
    );

    assert!(app.press("role:switch[Cloud sync]").is_err());
    app.wait_for("text:on=false")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Cloud sync]")?
            .checked,
        Some(Checked::False)
    );
    Ok(())
}
