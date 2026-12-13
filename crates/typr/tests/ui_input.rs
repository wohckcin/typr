//! The ui input component's contract: controlled and default values, submit, and the focus handle.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{
    button::button,
    input::{Input, InputApi, InputSubmit, InputValueChange, input},
};

fn start<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

#[component]
fn ValueProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let controlled = signal(SharedString::from("hello"));
    let own = signal(SharedString::from("init"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!("ctrl={} unctrl={}", controlled.get(), own.get())
        }))
        .child(
            input()
                .accessibility_label("Controlled input")
                .value(move || Some(controlled.get()))
                .on_value_change(move |ev: &InputValueChange| controlled.set(ev.value.clone())),
        )
        .child(
            input()
                .accessibility_label("Uncontrolled input")
                .default_value("init")
                .on_value_change(move |ev: &InputValueChange| own.set(ev.value.clone())),
        )
}

#[test]
fn typing_reports_the_new_text_for_controlled_and_default_values() -> Result<(), String> {
    let mut app = start::<ValueProbe>();
    app.wait_for("ctrl=hello unctrl=init")?;

    app.type_text("label:Controlled input", "!")?;
    app.wait_for("ctrl=hello! unctrl=init")?;

    app.type_text("label:Uncontrolled input", "2")?;
    app.wait_for("ctrl=hello! unctrl=init2")?;
    Ok(())
}

#[component]
fn ApiProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let api_ref = component_ref::<Input>();
    let submitted = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("submitted={}", submitted.get())))
        .child(
            input()
                .component_ref(&api_ref)
                .default_value("start")
                .on_submit(move |ev: &InputSubmit| submitted.set(ev.value.clone())),
        )
        .child(button().label("Focus").on_press(move || {
            if let Some(api) = api_ref.api::<InputApi>() {
                api.focus();
            }
        }))
}

#[test]
fn focus_handle_lets_return_submit_the_text() -> Result<(), String> {
    let mut app = start::<ApiProbe>();
    app.wait_for("submitted=none")?;

    app.press("role:button[Focus]")?;
    app.press_key("enter")?;
    app.wait_for("submitted=start")?;
    Ok(())
}

#[test]
fn invalid_input_sets_accessibility_invalid_state() -> Result<(), String> {
    #[component]
    fn InvalidProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let value = signal(SharedString::from("0"));
        view()
            .flex_1()
            .gap_3()
            .p_4()
            .child(text(move || format!("val={}", value.get())))
            .child(
                input()
                    .invalid(true)
                    .accessibility_label(Some("Cap".into()))
                    .value(move || Some(value.get()))
                    .on_value_change(move |ev: &InputValueChange| value.set(ev.value.clone())),
            )
    }

    let mut app = start::<InvalidProbe>();
    app.wait_for("val=0")?;
    assert!(
        app.screen().accessibility_state("label:Cap")?.invalid,
        "invalid input should expose accessibility invalid state"
    );

    app.type_text("label:Cap", "5")?;
    app.wait_for("val=05")?;
    Ok(())
}

#[test]
fn input_renders_trailing_keycap_when_empty_and_hides_when_typed() -> Result<(), String> {
    #[component]
    fn KeycapProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let controlled = signal(SharedString::default());
        view()
            .flex_1()
            .gap_3()
            .p_4()
            .child(
                input()
                    .accessibility_label("Controlled keycap")
                    .placeholder("Search cards")
                    .trailing_keycap(Some(SharedString::from("/")))
                    .value(move || Some(controlled.get()))
                    .on_value_change(move |ev: &InputValueChange| {
                        controlled.set(ev.value.clone());
                    }),
            )
            .child(
                input()
                    .accessibility_label("Uncontrolled keycap")
                    .placeholder("Filter")
                    .trailing_keycap(Some(SharedString::from("⌘F"))),
            )
            .child(button().label("Clear controlled").on_press(move || {
                controlled.set(SharedString::default());
            }))
    }

    let mut app = start::<KeycapProbe>();
    app.wait_for("text:/")?;
    app.wait_for("text:⌘F")?;

    app.type_text("label:Controlled keycap", "a")?;
    app.wait_for_gone("text:/", std::time::Duration::from_secs(2))?;
    assert!(app.screen().shows("⌘F"));

    app.press("role:button[Clear controlled]")?;
    app.wait_for("text:/")?;

    app.type_text("label:Uncontrolled keycap", "x")?;
    app.wait_for_gone("text:⌘F", std::time::Duration::from_secs(2))?;
    Ok(())
}
