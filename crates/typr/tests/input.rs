//! The ui input component's contract: controlled and uncontrolled values, change reasons,
//! clearable inline button and Escape-to-clear behavior, disabled/read_only/invalid/label states,
//! imperative `InputApi` via `component_ref`, submit, adornments, max_length, and focus/blur.

use std::time::Duration;

use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{
    button::button,
    input::{Input, InputApi, InputSubmit, InputValueChange, InputValueChangeReason, input},
};

fn start<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

fn reason_name(reason: InputValueChangeReason) -> &'static str {
    match reason {
        InputValueChangeReason::InputChange => "input",
        InputValueChangeReason::ClearPress => "clear",
        InputValueChangeReason::Reset => "reset",
        InputValueChangeReason::Imperative => "imperative",
    }
}

#[component]
fn ControlledAndDefaultProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let controlled = signal(SharedString::from("hello"));
    let controlled_reason = signal(SharedString::from("none"));
    let uncontrolled_val = signal(SharedString::from("init"));
    let uncontrolled_reason = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "ctrl={}:{} unctrl={}:{}",
                controlled.get(),
                controlled_reason.get(),
                uncontrolled_val.get(),
                uncontrolled_reason.get(),
            )
        }))
        .child(
            input()
                .placeholder("Controlled")
                .accessibility_label("Controlled input")
                .value(move || Some(controlled.get()))
                .on_value_change(move |ev: &InputValueChange| {
                    controlled.set(ev.value.clone());
                    controlled_reason.set(reason_name(ev.reason).into());
                }),
        )
        .child(
            input()
                .placeholder("Uncontrolled")
                .accessibility_label("Uncontrolled input")
                .default_value("init")
                .on_value_change(move |ev: &InputValueChange| {
                    uncontrolled_val.set(ev.value.clone());
                    uncontrolled_reason.set(reason_name(ev.reason).into());
                }),
        )
}

#[test]
fn controlled_and_default_value_typing_report_input_change_reason() -> Result<(), String> {
    let mut app = start::<ControlledAndDefaultProbe>();
    app.wait_for("ctrl=hello:none unctrl=init:none")?;

    app.type_text("label:Controlled input", "!")?;
    app.wait_for("ctrl=hello!:input unctrl=init:none")?;

    app.type_text("label:Uncontrolled input", "2")?;
    app.wait_for("ctrl=hello!:input unctrl=init2:input")?;
    Ok(())
}

#[component]
fn ClearableProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let val = signal(SharedString::default());
    let reason = signal(SharedString::from("none"));
    let outer_escapes = signal(0_u32);
    let focus_events = signal(0_u32);
    let blur_events = signal(0_u32);

    on_key_with(
        "escape",
        KeyOptions {
            when: When::Always,
            repeat: false,
            ..Default::default()
        },
        move |_| outer_escapes.update(|n| *n += 1),
    );

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "val={} reason={} escapes={} focus={} blur={}",
                val.get(),
                reason.get(),
                outer_escapes.get(),
                focus_events.get(),
                blur_events.get()
            )
        }))
        .child(
            input()
                .placeholder("Filter")
                .accessibility_label("Clearable input")
                .clearable(true)
                .clear_accessibility_label("Clear filter")
                .on_value_change(move |ev: &InputValueChange| {
                    val.set(ev.value.clone());
                    reason.set(reason_name(ev.reason).into());
                })
                .on_focus(move || focus_events.update(|n| *n += 1))
                .on_blur(move || blur_events.update(|n| *n += 1)),
        )
        .child(
            input()
                .placeholder("Second")
                .accessibility_label("Second input"),
        )
}

#[test]
fn clearable_button_and_escape_clear_with_clear_press_reason() -> Result<(), String> {
    let mut app = start::<ClearableProbe>();
    app.wait_for("val= reason=none escapes=0 focus=0 blur=0")?;
    assert!(!app.screen().shows("role:button[Clear filter]"));

    // Typing shows clear button and keeps focus events accurate.
    app.type_text("label:Clearable input", "abc")?;
    app.wait_for("val=abc reason=input escapes=0 focus=1 blur=0")?;
    app.wait_for("role:button[Clear filter]")?;

    // Clicking Clear filter empties the field with ClearPress and hides the button while keeping
    // focus in the field.
    app.press("role:button[Clear filter]")?;
    app.wait_for("val= reason=clear escapes=0 focus=1 blur=0")?;
    app.wait_for_gone("role:button[Clear filter]", Duration::from_secs(2))?;

    // Refill, press Escape once -> clears input without triggering outer Escape; press Escape a
    // second time -> outer handler receives Escape.
    app.type_text("label:Clearable input", "xyz")?;
    app.wait_for("text:/val=xyz reason=input/")?;
    app.press_key("escape")?;
    app.wait_for("text:/val= reason=clear escapes=0/")?;
    app.wait_for_gone("role:button[Clear filter]", Duration::from_secs(2))?;

    app.press_key("escape")?;
    app.wait_for("text:/escapes=1/")?;

    // Focusing another input fires blur.
    app.type_text("label:Second input", "a")?;
    app.wait_for("text:/blur=[1-9]/")?;
    Ok(())
}

#[component]
fn LockInvalidAndLabelProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let api_ref = component_ref::<Input>();
    let ro_ref = component_ref::<Input>();
    let dis_ref = component_ref::<Input>();
    let ro_changes = signal(0_u32);
    let dis_changes = signal(0_u32);
    let last_api_ok = signal(true);
    let email_focused = signal(false);

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "ro={} dis={} api_ok={} email_focused={}",
                ro_changes.get(),
                dis_changes.get(),
                last_api_ok.get(),
                email_focused.get()
            )
        }))
        .child(
            input()
                .component_ref(&api_ref)
                .label(Some("Email".into()))
                .placeholder("you@example.com")
                .invalid(true)
                .on_focus(move || email_focused.set(true))
                .on_blur(move || email_focused.set(false)),
        )
        .child(
            input()
                .component_ref(&ro_ref)
                .default_value("locked")
                .clearable(true)
                .read_only(true)
                .accessibility_label("Readonly field")
                .clear_accessibility_label("Clear readonly")
                .on_value_change(move |_: &InputValueChange| ro_changes.update(|n| *n += 1)),
        )
        .child(
            input()
                .component_ref(&dis_ref)
                .default_value("off")
                .disabled(true)
                .accessibility_label("Disabled field")
                .on_value_change(move |_: &InputValueChange| dis_changes.update(|n| *n += 1)),
        )
        .child(button().label("TryWriteLocked").on_press(move || {
            let ro_wrote = ro_ref
                .api::<InputApi>()
                .is_some_and(|a| a.set_value("next".into()));
            let dis_wrote = dis_ref
                .api::<InputApi>()
                .is_some_and(|a| a.set_value("next".into()));
            last_api_ok.set(ro_wrote || dis_wrote);
        }))
}

#[test]
fn disabled_readonly_invalid_and_label_press_behave_correctly() -> Result<(), String> {
    let mut app = start::<LockInvalidAndLabelProbe>();
    app.wait_for("ro=0 dis=0 api_ok=true email_focused=false")?;

    // Disabled field is not enabled and reports disabled state; read-only is not editable yet
    // stays non-disabled and hides the clear button.
    assert!(!app.screen().enabled("label:Disabled field")?);
    assert!(
        app.screen()
            .accessibility_state("label:Disabled field")?
            .disabled
    );
    assert!(!app.screen().enabled("label:Readonly field")?);
    assert!(
        !app.screen()
            .accessibility_state("label:Readonly field")?
            .disabled
    );
    assert!(!app.screen().shows("role:button[Clear readonly]"));

    // Invalid sets accessibility state on Email input, and clicking the label focuses it.
    assert!(app.screen().accessibility_state("label:Email")?.invalid);
    app.press("text:Email")?;
    app.wait_for("ro=0 dis=0 api_ok=true email_focused=true")?;

    // API writes to read-only or disabled inputs return false and emit no changes.
    app.press("role:button[TryWriteLocked]")?;
    app.wait_for("text:/ro=0 dis=0 api_ok=false/")?;
    Ok(())
}

#[component]
fn ApiProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let api_ref = component_ref::<Input>();
    let observed = signal(SharedString::from("start"));
    let reason = signal(SharedString::from("none"));
    let changed_flag = signal(false);
    let api_focused = signal(false);

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "obs={} reason={} changed={} focused={}",
                observed.get(),
                reason.get(),
                changed_flag.get(),
                api_focused.get()
            )
        }))
        .child(
            input()
                .component_ref(&api_ref)
                .default_value("start")
                .accessibility_label("API input")
                .on_focus(move || api_focused.set(true))
                .on_blur(move || api_focused.set(false))
                .on_value_change(move |ev: &InputValueChange| {
                    observed.set(ev.value.clone());
                    reason.set(reason_name(ev.reason).into());
                }),
        )
        .child(button().label("Set").on_press(move || {
            let ok = api_ref
                .api::<InputApi>()
                .is_some_and(|a| a.set_value("updated".into()) && a.value() == "updated");
            changed_flag.set(ok);
        }))
        .child(button().label("SetSame").on_press(move || {
            let ok = api_ref
                .api::<InputApi>()
                .is_some_and(|a| a.set_value("updated".into()));
            changed_flag.set(ok);
        }))
        .child(button().label("Reset").on_press(move || {
            let ok = api_ref.api::<InputApi>().is_some_and(|a| a.reset());
            changed_flag.set(ok);
        }))
        .child(button().label("Clear").on_press(move || {
            let ok = api_ref.api::<InputApi>().is_some_and(|a| a.clear());
            changed_flag.set(ok);
        }))
        .child(button().label("Focus").on_press(move || {
            if let Some(api) = api_ref.api::<InputApi>() {
                api.focus();
            }
        }))
}

#[test]
fn input_api_handles_set_value_clear_reset_focus_and_noop_guards() -> Result<(), String> {
    let mut app = start::<ApiProbe>();
    app.wait_for("obs=start reason=none changed=false focused=false")?;

    app.press("role:button[Set]")?;
    app.wait_for("obs=updated reason=imperative changed=true focused=false")?;

    // Calling set_value with identical text returns false.
    app.press("role:button[SetSame]")?;
    app.wait_for("obs=updated reason=imperative changed=false focused=false")?;

    // Reset restores default_value ("start") with Reset reason.
    app.press("role:button[Reset]")?;
    app.wait_for("obs=start reason=reset changed=true focused=false")?;

    // Clear empties with Imperative reason.
    app.press("role:button[Clear]")?;
    app.wait_for("obs= reason=imperative changed=true focused=false")?;

    // Focus moves keyboard focus into the input.
    app.press("role:button[Focus]")?;
    app.wait_for("obs= reason=imperative changed=true focused=true")?;
    Ok(())
}

#[component]
fn SubmitAdornmentsMaxLenProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let submitted = signal(SharedString::from("none"));
    let typed = signal(SharedString::default());

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!("val={} submitted={}", typed.get(), submitted.get())
        }))
        .child(
            input()
                .placeholder("Code")
                .accessibility_label("Code input")
                .max_length(Some(4))
                .leading(text("PRE"))
                .trailing(text("SUF"))
                .on_value_change(move |ev: &InputValueChange| typed.set(ev.value.clone()))
                .on_submit(move |ev: &InputSubmit| submitted.set(ev.value.clone())),
        )
}

#[test]
fn submit_adornments_and_max_length_work() -> Result<(), String> {
    let mut app = start::<SubmitAdornmentsMaxLenProbe>();
    app.wait_for("PRE")?;
    app.wait_for("SUF")?;

    app.type_text("label:Code input", "abcdef")?;
    app.wait_for("val=abcd submitted=none")?;

    app.press_key("enter")?;
    app.wait_for("val=abcd submitted=abcd")?;
    Ok(())
}
