//! The ui tabs component's contract: uncontrolled auto-selection & default_value, direction &
//! reason reporting, controlled rejection, panel mounting vs `keep_mounted`, horizontal/vertical
//! roving keyboard navigation, imperative `TabsApi` via `component_ref`, and custom `render`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_core::MountItem;
use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::{
    button::button,
    input::{InputValueChange, input},
    tabs::{
        Tabs, TabsApi, TabsDirection, TabsOrientation, TabsTabState, TabsValueChange,
        TabsValueChangeReason, tabs, tabs_list, tabs_panel, tabs_tab,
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

fn dir_name(dir: TabsDirection) -> &'static str {
    match dir {
        TabsDirection::None => "none",
        TabsDirection::Forward => "forward",
        TabsDirection::Backward => "backward",
    }
}

fn reason_name(reason: TabsValueChangeReason) -> &'static str {
    match reason {
        TabsValueChangeReason::ItemPress => "item-press",
        TabsValueChangeReason::Imperative => "imperative",
    }
}

#[component]
fn UncontrolledAndDirectionProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let auto_changes = signal(0_u32);
    let last_dir = signal(SharedString::from("none"));
    let last_reason = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "changes={} dir={} reason={}",
                auto_changes.get(),
                last_dir.get(),
                last_reason.get()
            )
        }))
        .child(
            tabs()
                .on_value_change(move |ev: &TabsValueChange| {
                    auto_changes.update(|n| *n += 1);
                    last_dir.set(dir_name(ev.direction).into());
                    last_reason.set(reason_name(ev.reason).into());
                })
                .child(
                    tabs_list()
                        .accessibility_label("Sections")
                        .child(
                            tabs_tab()
                                .value("disabled-first")
                                .label("Disabled First")
                                .disabled(true),
                        )
                        .child(tabs_tab().value("overview").label("Overview"))
                        .child(tabs_tab().value("details").label("Details")),
                )
                .child(
                    tabs_panel()
                        .value("disabled-first")
                        .child(text("Disabled Panel")),
                )
                .child(tabs_panel().value("overview").child(text("Overview Panel")))
                .child(tabs_panel().value("details").child(text("Details Panel"))),
        )
        .child(
            tabs()
                .default_value(Some("second".into()))
                .child(
                    tabs_list()
                        .child(tabs_tab().value("first").label("First"))
                        .child(tabs_tab().value("second").label("Second")),
                )
                .child(tabs_panel().value("first").child(text("First Body")))
                .child(tabs_panel().value("second").child(text("Second Body"))),
        )
}

#[test]
fn uncontrolled_auto_selects_first_enabled_and_reports_direction() -> Result<(), String> {
    let mut app = start::<UncontrolledAndDirectionProbe>();
    // Auto-selects Overview (skipping leading disabled tab) with 0 emitted change events.
    app.wait_for("changes=0 dir=none reason=none")?;
    app.wait_for("Overview Panel")?;
    app.wait_for("Second Body")?;
    assert!(!app.screen().shows("Details Panel"));
    assert!(!app.screen().shows("First Body"));

    // Forward selection emits Forward + ItemPress and swaps panel.
    app.press("role:tab[Details]")?;
    app.wait_for("changes=1 dir=forward reason=item-press")?;
    app.wait_for("Details Panel")?;
    app.wait_for_gone("Overview Panel", Duration::from_secs(2))?;

    // Backward selection emits Backward + ItemPress.
    app.press("role:tab[Overview]")?;
    app.wait_for("changes=2 dir=backward reason=item-press")?;
    app.wait_for("Overview Panel")?;
    Ok(())
}

#[component]
fn ControlledProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let current = signal(SharedString::from("a"));
    let accept_b = signal(false);

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(
            button()
                .label("AllowB")
                .on_press(move || accept_b.set(true)),
        )
        .child(
            tabs()
                .value(move || Some(current.get()))
                .on_value_change(move |ev: &TabsValueChange| {
                    if let Some(next) = ev.value.clone()
                        && (next != "b" || accept_b.get_untracked())
                    {
                        current.set(next);
                    }
                })
                .child(
                    tabs_list()
                        .child(tabs_tab().value("a").label("TabA"))
                        .child(tabs_tab().value("b").label("TabB")),
                )
                .child(tabs_panel().value("a").child(text("PanelA")))
                .child(tabs_panel().value("b").child(text("PanelB"))),
        )
}

#[test]
fn controlled_value_follows_when_updated_and_stays_when_rejected() -> Result<(), String> {
    let mut app = start::<ControlledProbe>();
    app.wait_for("PanelA")?;

    // Controlled handler rejects TabB initially.
    app.press("role:tab[TabB]")?;
    app.wait_for("PanelA")?;
    assert!(!app.screen().shows("PanelB"));

    // Once caller permits it, TabB selects and PanelB shows.
    app.press("role:button[AllowB]")?;
    app.press("role:tab[TabB]")?;
    app.wait_for("PanelB")?;
    assert!(!app.screen().shows("PanelA"));
    Ok(())
}

#[component]
fn PanelKeepMountedProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let kept_draft = signal(SharedString::new_static(""));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("kept={}", kept_draft.get())))
        .child(
            tabs()
                .default_value(Some("kept".into()))
                .child(
                    tabs_list()
                        .child(tabs_tab().value("kept").label("Kept"))
                        .child(tabs_tab().value("ephemeral").label("Ephemeral"))
                        .child(tabs_tab().value("other").label("Other")),
                )
                .child(
                    tabs_panel().value("kept").keep_mounted(true).child(
                        input()
                            .placeholder("Kept input")
                            .accessibility_label("Kept input")
                            .default_value("")
                            .on_value_change(move |ev: &InputValueChange| {
                                kept_draft.set(ev.value.clone())
                            }),
                    ),
                )
                .child(
                    tabs_panel()
                        .value("ephemeral")
                        .child(text("Ephemeral content")),
                )
                .child(
                    tabs_panel()
                        .value("other")
                        .keep_mounted(true)
                        .child(text("Other content")),
                ),
        )
}

#[test]
fn panels_unmount_by_default_while_keep_mounted_preserves_state() -> Result<(), String> {
    let mut app = start::<PanelKeepMountedProbe>();
    let seen: Arc<Mutex<Vec<MountItem>>> = Arc::default();
    let into = seen.clone();
    app.observe(move |_, batch| into.lock().unwrap().extend(batch.items.iter().cloned()));

    app.wait_for("label:Kept input")?;
    app.type_text("label:Kept input", "saved draft")?;
    seen.lock().unwrap().clear();

    // Switching between two keep_mounted(true) panels hides Kept without creating/removing host
    // views and preserves its inner state.
    app.press("role:tab[Other]")?;
    app.wait_for("Other content")?;
    assert!(!app.screen().shows("label:Kept input"));
    {
        let batch = seen.lock().unwrap();
        assert!(!batch.iter().any(|i| matches!(
            i,
            MountItem::Create { .. } | MountItem::Remove { .. } | MountItem::Delete { .. }
        )));
    }

    app.press("role:tab[Kept]")?;
    app.wait_for("label:Kept input")?;
    app.wait_for("text:saved draft")?;
    app.wait_for("kept=saved draft")?;
    seen.lock().unwrap().clear();

    // Switching to non-keep_mounted Ephemeral panel creates its content nodes on open and removes
    // them when switching away.
    app.press("role:tab[Ephemeral]")?;
    app.wait_for("Ephemeral content")?;
    {
        let mut batch = seen.lock().unwrap();
        assert!(batch.iter().any(|i| matches!(i, MountItem::Create { .. })));
        batch.clear();
    }

    app.press("role:tab[Other]")?;
    app.wait_for("Other content")?;
    assert!(!app.screen().shows("Ephemeral content"));
    {
        let batch = seen.lock().unwrap();
        assert!(
            batch
                .iter()
                .any(|i| matches!(i, MountItem::Remove { .. } | MountItem::Delete { .. }))
        );
    }
    Ok(())
}

#[component]
fn KeyboardNavigationProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let h_val = signal(SharedString::from("h1"));
    let v_val = signal(SharedString::from("v1"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("h={} v={}", h_val.get(), v_val.get())))
        .child(
            tabs()
                .value(move || Some(h_val.get()))
                .on_value_change(move |ev: &TabsValueChange| {
                    if let Some(next) = ev.value.clone() {
                        h_val.set(next);
                    }
                })
                .child(
                    tabs_list()
                        .accessibility_label("Horizontal")
                        .child(tabs_tab().value("h1").label("H1"))
                        .child(tabs_tab().value("h2").label("H2").disabled(true))
                        .child(tabs_tab().value("h3").label("H3")),
                ),
        )
        .child(
            tabs()
                .orientation(TabsOrientation::Vertical)
                .value(move || Some(v_val.get()))
                .on_value_change(move |ev: &TabsValueChange| {
                    if let Some(next) = ev.value.clone() {
                        v_val.set(next);
                    }
                })
                .child(
                    tabs_list()
                        .accessibility_label("Vertical")
                        .child(tabs_tab().value("v1").label("V1"))
                        .child(tabs_tab().value("v2").label("V2").disabled(true))
                        .child(tabs_tab().value("v3").label("V3")),
                ),
        )
}

#[test]
fn horizontal_and_vertical_keyboard_navigation_skips_disabled_and_wraps() -> Result<(), String> {
    let mut app = start_windowed::<KeyboardNavigationProbe>();
    app.wait_for("h=h1 v=v1")?;

    // Enter Horizontal tablist on H1: Right skips disabled H2 to H3; Right wraps to H1; End jumps
    // to H3; Home returns to H1.
    app.press_key("tab")?;
    app.press_key("right")?;
    app.wait_for("h=h3 v=v1")?;
    app.press_key("right")?;
    app.wait_for("h=h1 v=v1")?;
    app.press_key("end")?;
    app.wait_for("h=h3 v=v1")?;
    app.press_key("home")?;
    app.wait_for("h=h1 v=v1")?;

    // Tab moves to Vertical tablist: Down skips disabled V2 to V3; Up wraps back to V1.
    app.press_key("tab")?;
    app.press_key("down")?;
    app.wait_for("h=h1 v=v3")?;
    app.press_key("down")?;
    app.wait_for("h=h1 v=v1")?;
    Ok(())
}

#[component]
fn ApiProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let api_ref = component_ref::<Tabs>();
    let last_op = signal(SharedString::from("none"));
    let last_reason = signal(SharedString::from("none"));
    let current = signal(SharedString::from("init"));

    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "op={} reason={} current={}",
                last_op.get(),
                last_reason.get(),
                current.get()
            )
        }))
        .child(
            tabs()
                .component_ref(&api_ref)
                .default_value(Some("alpha".into()))
                .on_value_change(move |ev: &TabsValueChange| {
                    last_reason.set(reason_name(ev.reason).into());
                    current.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                })
                .child(
                    tabs_list()
                        .child(tabs_tab().value("alpha").label("Alpha"))
                        .child(tabs_tab().value("beta").label("Beta"))
                        .child(tabs_tab().value("locked").label("Locked").disabled(true)),
                ),
        )
        .child(button().label("SelectBeta").on_press(move || {
            let ok = api_ref
                .api::<TabsApi>()
                .is_some_and(|a| a.select("beta".into()) && a.value() == Some("beta".into()));
            last_op.set(if ok { "beta:ok" } else { "beta:no" }.into());
        }))
        .child(button().label("SelectSame").on_press(move || {
            let ok = api_ref
                .api::<TabsApi>()
                .is_some_and(|a| a.select("beta".into()));
            last_op.set(if ok { "same:ok" } else { "same:no" }.into());
        }))
        .child(button().label("SelectDisabled").on_press(move || {
            let ok = api_ref
                .api::<TabsApi>()
                .is_some_and(|a| a.select("locked".into()));
            last_op.set(if ok { "dis:ok" } else { "dis:no" }.into());
        }))
        .child(button().label("ClearSelection").on_press(move || {
            let ok = api_ref
                .api::<TabsApi>()
                .is_some_and(|a| a.set_value(None) && a.value().is_none());
            last_op.set(if ok { "clear:ok" } else { "clear:no" }.into());
        }))
}

#[test]
fn tabs_api_selects_clears_without_snapback_and_rejects_disabled_or_noop() -> Result<(), String> {
    let mut app = start::<ApiProbe>();
    app.wait_for("op=none reason=none current=init")?;

    app.press("role:button[SelectBeta]")?;
    app.wait_for("op=beta:ok reason=imperative current=beta")?;

    app.press("role:button[SelectSame]")?;
    app.wait_for("op=same:no reason=imperative current=beta")?;

    app.press("role:button[SelectDisabled]")?;
    app.wait_for("op=dis:no reason=imperative current=beta")?;

    app.press("role:button[ClearSelection]")?;
    app.wait_for("op=clear:ok reason=imperative current=none")?;
    Ok(())
}

#[component]
fn CustomRenderProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().gap_3().p_4().child(
        tabs().default_value(Some("custom".into())).child(
            tabs_list()
                .child(tabs_tab().value("custom").render(|state: &TabsTabState| {
                    text(format!("custom:{}:{}", state.selected, state.disabled))
                }))
                .child(
                    tabs_tab()
                        .value("icon-only")
                        .icon(Some(Lucide::Book.into()))
                        .accessibility_label(Some("Library Book".into())),
                ),
        ),
    )
}

#[test]
fn custom_tab_renderer_icon_and_accessibility_label_render() -> Result<(), String> {
    let mut app = start::<CustomRenderProbe>();
    app.wait_for("text:custom:true:false")?;
    app.wait_for("role:tab[Library Book]")?;

    app.press("role:tab[Library Book]")?;
    app.wait_for("text:custom:false:false")?;
    Ok(())
}
