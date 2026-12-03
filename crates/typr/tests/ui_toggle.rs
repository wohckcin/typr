//! A toggle reports the value it asks for and shows what the app passes back; a group disables
//! its toggles.

use nsh_core::{Checked, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::toggle::{toggle, toggle_group};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let bold = signal(false);
    let left = signal(true);
    let presses = signal(0_u32);
    view()
        .gap_2()
        .child(
            toggle()
                .label("Bold")
                .pressed(move || bold.get())
                .on_change(move |next: &bool| bold.set(*next)),
        )
        .child(
            toggle_group().disabled(|| true).child(
                toggle()
                    .label("Left")
                    .pressed(move || left.get())
                    .on_change(move |_: &bool| presses.update(|n| *n += 1)),
            ),
        )
        .child(text(move || {
            format!("bold={} presses={}", bold.get(), presses.get())
        }))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn pressing_a_toggle_flips_the_value_the_app_passes_back() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/bold=false/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::False)
    );
    app.press("role:button[Bold]")?;
    app.wait_for("text:/bold=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::True)
    );
    Ok(())
}

#[test]
fn a_toggle_in_a_disabled_group_cannot_be_pressed() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Left]")?;
    assert!(!app.screen().enabled("role:button[Left]")?);
    app.press("role:button[Bold]")?;
    app.wait_for("text:/bold=true presses=0/")?;
    Ok(())
}
