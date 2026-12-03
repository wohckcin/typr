//! The ui toggle and toggle_group contract: controlled and uncontrolled pressed state, reason
//! reporting, accessibility pressed state, focusable_when_disabled, ToggleApi, single/deselectable
//! and multi-select ordered ToggleGroup behavior, ToggleGroupApi, and roving arrow navigation.

use nsh_core::Checked;
use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::{
    button::button,
    toggle::{
        Toggle, ToggleApi, ToggleGroup, ToggleGroupApi, ToggleGroupOrientation,
        ToggleGroupValueChange, ToggleGroupValueChangeReason, TogglePressedChange,
        TogglePressedChangeReason, ToggleState, toggle, toggle_group,
    },
};

fn start<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

fn start_windowed<C: Component<Props = ()>>() -> Headless {
    let mut config = EngineConfig {
        viewport: Size::new(px(480.0), px(640.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<C>())
    };
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

fn reason_name(reason: TogglePressedChangeReason) -> &'static str {
    match reason {
        TogglePressedChangeReason::Press => "press",
        TogglePressedChangeReason::Imperative => "imperative",
    }
}

fn group_reason_name(reason: ToggleGroupValueChangeReason) -> &'static str {
    match reason {
        ToggleGroupValueChangeReason::ItemPress => "item-press",
        ToggleGroupValueChangeReason::Imperative => "imperative",
    }
}

#[component]
fn StandaloneProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let controlled = signal(false);
    let controlled_reason = signal(SharedString::from("none"));
    let uncontrolled = signal(true);

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "ctrl={}:{} unctrl={}",
                controlled.get(),
                controlled_reason.get(),
                uncontrolled.get()
            )
        }))
        .child(
            toggle()
                .label("Bold")
                .pressed(move || Some(controlled.get()))
                .on_pressed_change(move |ev: &TogglePressedChange| {
                    controlled.set(ev.pressed);
                    controlled_reason.set(reason_name(ev.reason).into());
                }),
        )
        .child(
            toggle()
                .default_pressed(true)
                .accessibility_label(Some("Starred".into()))
                .icon(Some(Lucide::Book.into()))
                .render(|state: &ToggleState| {
                    text(format!("star:{}:{}", state.pressed, state.disabled))
                })
                .on_pressed_change(move |ev: &TogglePressedChange| {
                    uncontrolled.set(ev.pressed);
                }),
        )
}

#[test]
fn standalone_controlled_default_pressed_and_render_work() -> Result<(), String> {
    let mut app = start::<StandaloneProbe>();
    app.wait_for("ctrl=false:none unctrl=true")?;
    app.wait_for("text:star:true:false")?;

    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::False)
    );
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Starred]")?
            .pressed,
        Some(Checked::True)
    );

    app.press("role:button[Bold]")?;
    app.wait_for("ctrl=true:press unctrl=true")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::True)
    );

    app.press("role:button[Starred]")?;
    app.wait_for("ctrl=true:press unctrl=false")?;
    app.wait_for("text:star:false:false")?;
    Ok(())
}

#[component]
fn DisabledProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let presses = signal(0_u32);
    let last_stop = signal("none");

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!("presses={} stop={}", presses.get(), last_stop.get())
        }))
        .child(
            button()
                .label("Before")
                .on_press(move || last_stop.set("before")),
        )
        .child(
            toggle()
                .label("HardDisabled")
                .disabled(true)
                .on_pressed_change(move |_: &TogglePressedChange| presses.update(|n| *n += 1)),
        )
        .child(
            toggle()
                .label("FocusableDisabled")
                .disabled(true)
                .focusable_when_disabled(true)
                .on_pressed_change(move |_: &TogglePressedChange| presses.update(|n| *n += 1)),
        )
        .child(
            button()
                .label("After")
                .on_press(move || last_stop.set("after")),
        )
}

#[test]
fn disabled_leaves_tab_order_while_focusable_when_disabled_stays_reachable_and_silent()
-> Result<(), String> {
    let mut app = start_windowed::<DisabledProbe>();
    app.wait_for("presses=0 stop=none")?;
    assert!(!app.screen().enabled("role:button[HardDisabled]")?);

    // Tab enters Before -> skips HardDisabled -> lands on FocusableDisabled; Enter there does
    // nothing; next Tab reaches After.
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("presses=0 stop=before")?;

    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("presses=0 stop=before")?;

    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("presses=0 stop=after")?;
    Ok(())
}

#[component]
fn ToggleApiProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let toggle_ref = component_ref::<Toggle>();
    let locked_ref = component_ref::<Toggle>();
    let last = signal(SharedString::from("init"));
    let reason = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!("last={} reason={}", last.get(), reason.get())
        }))
        .child(
            toggle()
                .component_ref(&toggle_ref)
                .label("Pin")
                .on_pressed_change(move |ev: &TogglePressedChange| {
                    reason.set(reason_name(ev.reason).into());
                }),
        )
        .child(
            toggle()
                .component_ref(&locked_ref)
                .label("Locked")
                .disabled(true),
        )
        .child(button().label("SetOn").on_press(move || {
            let ok = toggle_ref
                .api::<ToggleApi>()
                .is_some_and(|a| a.set_pressed(true) && a.is_pressed());
            last.set(if ok { "set:ok" } else { "set:no" }.into());
        }))
        .child(button().label("SetSame").on_press(move || {
            let ok = toggle_ref
                .api::<ToggleApi>()
                .is_some_and(|a| a.set_pressed(true));
            last.set(if ok { "same:ok" } else { "same:no" }.into());
        }))
        .child(button().label("Flip").on_press(move || {
            let ok = toggle_ref
                .api::<ToggleApi>()
                .is_some_and(|a| a.toggle() && !a.is_pressed());
            last.set(if ok { "flip:ok" } else { "flip:no" }.into());
        }))
        .child(button().label("TryLocked").on_press(move || {
            let ok = locked_ref.api::<ToggleApi>().is_some_and(|a| a.toggle());
            last.set(if ok { "locked:ok" } else { "locked:no" }.into());
        }))
}

#[test]
fn toggle_api_reads_writes_and_guards_noop_or_disabled() -> Result<(), String> {
    let mut app = start::<ToggleApiProbe>();
    app.wait_for("last=init reason=none")?;

    app.press("role:button[SetOn]")?;
    app.wait_for("last=set:ok reason=imperative")?;

    app.press("role:button[SetSame]")?;
    app.wait_for("last=same:no reason=imperative")?;

    app.press("role:button[Flip]")?;
    app.wait_for("last=flip:ok reason=imperative")?;

    app.press("role:button[TryLocked]")?;
    app.wait_for("last=locked:no reason=imperative")?;
    Ok(())
}

#[component]
fn SingleGroupProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let deselectable_val = signal(SharedString::from("left"));
    let required_ref = component_ref::<ToggleGroup>();
    let required_val = signal(SharedString::from("day"));
    let req_reason = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "des={} req={} reason={}",
                deselectable_val.get(),
                required_val.get(),
                req_reason.get()
            )
        }))
        .child(
            toggle_group()
                .default_value(vec!["left".into()])
                .on_value_change(move |ev: &ToggleGroupValueChange| {
                    deselectable_val.set(
                        ev.value
                            .first()
                            .cloned()
                            .unwrap_or_else(|| SharedString::from("none")),
                    );
                })
                .child(toggle().value("left").label("Left"))
                .child(toggle().value("right").label("Right")),
        )
        .child(
            toggle_group()
                .component_ref(&required_ref)
                .deselectable(false)
                .default_value(vec!["day".into()])
                .on_value_change(move |ev: &ToggleGroupValueChange| {
                    required_val.set(
                        ev.value
                            .first()
                            .cloned()
                            .unwrap_or_else(|| SharedString::from("none")),
                    );
                    req_reason.set(group_reason_name(ev.reason).into());
                })
                .child(toggle().value("day").label("Day"))
                .child(toggle().value("night").label("Night")),
        )
        .child(button().label("ApiClear").on_press(move || {
            if let Some(api) = required_ref.api::<ToggleGroupApi>() {
                api.set_value(Vec::new());
            }
        }))
}

#[test]
fn single_group_switches_respects_deselectable_and_allows_api_clear() -> Result<(), String> {
    let mut app = start::<SingleGroupProbe>();
    app.wait_for("des=left req=day reason=none")?;

    // Deselectable single group can clear by pressing active toggle, and switches when pressing
    // another.
    app.press("role:button[Left]")?;
    app.wait_for("des=none req=day reason=none")?;
    app.press("role:button[Right]")?;
    app.wait_for("des=right req=day reason=none")?;

    // Non-deselectable single group keeps Day pressed on click, switches to Night on Night click.
    app.press("role:button[Day]")?;
    app.wait_for("des=right req=day reason=none")?;
    app.press("role:button[Night]")?;
    app.wait_for("des=right req=night reason=item-press")?;

    // Api set_value(vec![]) clears even when deselectable=false.
    app.press("role:button[ApiClear]")?;
    app.wait_for("des=right req=none reason=imperative")?;
    Ok(())
}

#[component]
fn MultiAndDisabledGroupProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let multi_ref = component_ref::<ToggleGroup>();
    let multi_val = signal(SharedString::from("none"));
    let locked_changes = signal(0_u32);

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!("multi={} locked={}", multi_val.get(), locked_changes.get())
        }))
        .child(
            toggle_group()
                .component_ref(&multi_ref)
                .multiple(true)
                .on_value_change(move |ev: &ToggleGroupValueChange| {
                    let joined: Vec<&str> = ev.value.iter().map(|s| s.as_str()).collect();
                    multi_val.set(if joined.is_empty() {
                        SharedString::from("none")
                    } else {
                        SharedString::from(joined.join(","))
                    });
                })
                .child(toggle().value("bold").label("Bold"))
                .child(toggle().value("italic").label("Italic"))
                .child(toggle().value("underline").label("Underline")),
        )
        .child(
            toggle_group()
                .disabled(true)
                .on_value_change(move |_: &ToggleGroupValueChange| {
                    locked_changes.update(|n| *n += 1)
                })
                .child(toggle().value("g1").label("GroupDisabled")),
        )
        .child(button().label("ApiToggleItalic").on_press(move || {
            if let Some(api) = multi_ref.api::<ToggleGroupApi>() {
                let before = api.is_pressed("italic".into());
                assert!(!before);
                assert!(api.toggle("italic".into()));
                assert_eq!(api.value(), vec!["bold", "italic", "underline"]);
            }
        }))
}

#[test]
fn multi_group_preserves_strip_order_supports_api_and_disables_children() -> Result<(), String> {
    let mut app = start::<MultiAndDisabledGroupProbe>();
    app.wait_for("multi=none locked=0")?;
    assert!(!app.screen().enabled("role:button[GroupDisabled]")?);

    // Press Underline then Bold -> strip order reports bold,underline.
    app.press("role:button[Underline]")?;
    app.wait_for("multi=underline locked=0")?;
    app.press("role:button[Bold]")?;
    app.wait_for("multi=bold,underline locked=0")?;

    // ToggleGroupApi::toggle("italic") inserts italic in strip order.
    app.press("role:button[ApiToggleItalic]")?;
    app.wait_for("multi=bold,italic,underline locked=0")?;
    Ok(())
}

#[component]
fn KeyboardGroupProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let horiz = signal(SharedString::from("none"));
    let vert = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("h={} v={}", horiz.get(), vert.get())))
        .child(
            toggle_group()
                .on_value_change(move |ev: &ToggleGroupValueChange| {
                    horiz.set(
                        ev.value
                            .first()
                            .cloned()
                            .unwrap_or_else(|| SharedString::from("none")),
                    );
                })
                .child(toggle().value("h1").label("H1"))
                .child(toggle().value("h2").label("H2").disabled(true))
                .child(toggle().value("h3").label("H3")),
        )
        .child(
            toggle_group()
                .orientation(ToggleGroupOrientation::Vertical)
                .on_value_change(move |ev: &ToggleGroupValueChange| {
                    vert.set(
                        ev.value
                            .first()
                            .cloned()
                            .unwrap_or_else(|| SharedString::from("none")),
                    );
                })
                .child(toggle().value("v1").label("V1"))
                .child(toggle().value("v2").label("V2").disabled(true))
                .child(toggle().value("v3").label("V3")),
        )
}

#[test]
fn group_roving_arrows_move_without_pressing_and_return_toggles() -> Result<(), String> {
    let mut app = start_windowed::<KeyboardGroupProbe>();
    app.wait_for("h=none v=none")?;

    // Horizontal group: Tab into H1, Right moves focus past H2 to H3 WITHOUT pressing, Return
    // presses H3; End/Home also move without pressing.
    app.press_key("tab")?;
    app.press_key("right")?;
    app.wait_for("h=none v=none")?;
    app.press_key("enter")?;
    app.wait_for("h=h3 v=none")?;

    app.press_key("home")?;
    app.wait_for("h=h3 v=none")?;
    app.press_key("enter")?;
    app.wait_for("h=h1 v=none")?;

    // Tab moves to Vertical group; Down skips V2 to V3 without pressing; Return presses V3.
    app.press_key("tab")?;
    app.press_key("down")?;
    app.wait_for("h=h1 v=none")?;
    app.press_key("enter")?;
    app.wait_for("h=h1 v=v3")?;
    Ok(())
}
