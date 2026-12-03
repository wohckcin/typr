//! The ui select component's contract: controlled/uncontrolled value & open states,
//! clearable/disabled/read_only/invalid/busy semantics, searchable filtering, empty_items,
//! query reset on close, status states, and custom slots/renderers.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr_ui::{
    button::button,
    select::{
        OpenChangeReason, SelectEntry, SelectFilter, SelectGroup, SelectItem, SelectOpenChange,
        SelectQueryChange, SelectStatus, SelectValueChange, SelectValueState, select,
    },
};

fn start<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

#[component]
fn ValueProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let controlled = signal(None::<SharedString>);
    let uncontrolled_last = signal(SharedString::from("none"));
    let items = vec![
        SelectItem::new("apple", "Apple"),
        SelectItem::new("kiwi", "Kiwi"),
        SelectItem::new("mango", "Mango"),
    ];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "controlled={} uncontrolled_last={}",
                controlled.get().as_deref().unwrap_or("none"),
                uncontrolled_last.get()
            )
        }))
        .child(
            select()
                .items(items.clone())
                .value(move || controlled.get())
                .placeholder("Pick fruit")
                .accessibility_label("Controlled fruit")
                .on_value_change(move |ev: &SelectValueChange| controlled.set(ev.value.clone())),
        )
        .child(
            select()
                .items(items)
                .default_value(Some("kiwi".into()))
                .placeholder("Pick default fruit")
                .accessibility_label("Uncontrolled fruit")
                .on_value_change(move |ev: &SelectValueChange| {
                    uncontrolled_last.set(ev.value.clone().unwrap_or_else(|| "none".into()))
                }),
        )
}

#[test]
fn controlled_and_default_value_render_titles_and_report_changes() -> Result<(), String> {
    let mut app = start::<ValueProbe>();
    app.wait_for("Pick fruit")?;
    app.wait_for("Kiwi")?;
    app.wait_for("controlled=none uncontrolled_last=none")?;

    // Opening controlled select and picking Apple renders its title "Apple" on the trigger.
    app.press("role:combobox[Controlled fruit]")?;
    app.wait_for("role:option[Apple]")?;
    app.press("role:option[Apple]")?;
    app.wait_for("controlled=apple uncontrolled_last=none")?;
    assert!(app.screen().shows("Apple"));

    // Uncontrolled select initialized to "kiwi" updates to Mango and reports on_value_change.
    app.press("role:combobox[Uncontrolled fruit]")?;
    app.wait_for("role:option[Mango]")?;
    app.press("role:option[Mango]")?;
    app.wait_for("controlled=apple uncontrolled_last=mango")?;
    assert!(app.screen().shows("Mango"));
    Ok(())
}

#[component]
fn OpenAndCancelProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let open = signal(false);
    let last_reason = signal(SharedString::from("none"));
    let cancelled = signal(0_u32);
    let items = vec![SelectItem::new("one", "One"), SelectItem::new("two", "Two")];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "open={} reason={} cancelled={}",
                open.get(),
                last_reason.get(),
                cancelled.get()
            )
        }))
        .child(
            select()
                .items(items.clone())
                .open(move || Some(open.get()))
                .accessibility_label("Controlled open")
                .placeholder("Controlled open")
                .on_open_change(move |ev: &SelectOpenChange| {
                    open.set(ev.open);
                    let label = match ev.reason {
                        OpenChangeReason::TriggerPress => "trigger",
                        OpenChangeReason::Cancel => "cancel",
                        OpenChangeReason::Select => "select",
                        _ => "other",
                    };
                    last_reason.set(label.into());
                })
                .on_cancel(move || cancelled.update(|n| *n += 1)),
        )
        .child(
            select()
                .items(items)
                .default_open(true)
                .accessibility_label("Default open")
                .placeholder("Default open"),
        )
}

#[test]
fn open_state_reasons_and_escape_cancel_work() -> Result<(), String> {
    let mut app = start::<OpenAndCancelProbe>();
    // Uncontrolled default_open shows options right away.
    app.wait_for("role:option[One]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:option[One]", Duration::from_secs(2))?;

    // Controlled open opens via trigger press and records reason.
    app.press("role:combobox[Controlled open]")?;
    app.wait_for("open=true reason=trigger cancelled=0")?;
    app.wait_for("role:option[Two]")?;

    // Escape emits on_cancel and on_open_change(false, Cancel).
    app.press_key("escape")?;
    app.wait_for("open=false reason=cancel cancelled=1")?;
    app.wait_for_gone("role:option[Two]", Duration::from_secs(2))?;
    Ok(())
}

#[component]
fn ClearableAndLockProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let value = signal(Some(SharedString::from("apple")));
    let ro_value = signal(Some(SharedString::from("apple")));
    let ro_changes = signal(0_u32);
    let items = vec![
        SelectItem::new("apple", "Apple"),
        SelectItem::new("pear", "Pear"),
    ];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || {
            format!(
                "val={} ro_changes={}",
                value.get().as_deref().unwrap_or("none"),
                ro_changes.get()
            )
        }))
        .child(
            select()
                .items(items.clone())
                .value(move || value.get())
                .clearable(true)
                .clear_accessibility_label("Clear fruit")
                .placeholder("Empty")
                .accessibility_label("Clearable select")
                .on_value_change(move |ev: &SelectValueChange| value.set(ev.value.clone())),
        )
        .child(
            select()
                .items(items.clone())
                .value(move || ro_value.get())
                .clearable(true)
                .clear_accessibility_label("Clear readonly")
                .read_only(true)
                .accessibility_label("Readonly select")
                .on_value_change(move |_: &SelectValueChange| ro_changes.update(|n| *n += 1)),
        )
        .child(
            select()
                .items(items)
                .disabled(true)
                .placeholder("Locked")
                .accessibility_label("Disabled select"),
        )
}

#[test]
fn clearable_disabled_and_read_only_behave_per_ui_sdk() -> Result<(), String> {
    let mut app = start::<ClearableAndLockProbe>();
    app.wait_for("val=apple ro_changes=0")?;

    // Disabled select is not enabled; read-only select stays focusable/enabled.
    assert!(!app.screen().enabled("role:combobox[Disabled select]")?);
    assert!(app.screen().enabled("role:combobox[Readonly select]")?);

    // Clear button is shown for Clearable select, hidden for Readonly select.
    app.wait_for("role:button[Clear fruit]")?;
    assert!(!app.screen().shows("role:button[Clear readonly]"));

    // Read-only refuses to open.
    app.press("role:combobox[Readonly select]")?;
    assert!(!app.screen().shows("role:option[Pear]"));

    // Pressing clear button clears value to None and hides the clear button.
    app.press("role:button[Clear fruit]")?;
    app.wait_for("val=none ro_changes=0")?;
    app.wait_for("Empty")?;
    app.wait_for_gone("role:button[Clear fruit]", Duration::from_secs(2))?;
    Ok(())
}

#[component]
fn SearchProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let filter = signal(SelectFilter::Contains);
    let last_query = signal(SharedString::from("init"));
    let items = vec![
        SelectItem::new("apple", "Apple"),
        SelectItem::new("apricot", "Apricot"),
        SelectItem::new("pineapple", "Pineapple"),
    ];
    let empty_items = vec![SelectItem::new("recent", "Recent Apple")];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("query={}", last_query.get())))
        .child(
            button()
                .label("UseStartsWith")
                .on_press(move || filter.set(SelectFilter::StartsWith)),
        )
        .child(
            select()
                .items(items)
                .empty_items(empty_items)
                .searchable(true)
                .filter(filter)
                .default_query(None)
                .search_accessibility_label("Filter fruits")
                .placeholder("Find fruit")
                .accessibility_label("Searchable fruit")
                .on_query_change(move |ev: &SelectQueryChange| last_query.set(ev.query.clone())),
        )
}

#[test]
fn searchable_filters_shows_empty_items_and_resets_query_on_close() -> Result<(), String> {
    let mut app = start::<SearchProbe>();
    app.wait_for("Find fruit")?;

    // Open searchable select: empty query shows empty_items ("Recent Apple").
    app.press("role:combobox[Searchable fruit]")?;
    app.wait_for("role:option[Recent Apple]")?;
    assert!(!app.screen().shows("role:option[Pineapple]"));

    // Typing "apple" with Contains matches both Apple and Pineapple.
    app.type_text("label:Filter fruits", "apple")?;
    app.wait_for("role:option[Apple]")?;
    app.wait_for("role:option[Pineapple]")?;
    app.wait_for("query=apple")?;

    // Picking an item closes the popup and resets the transient search query to empty.
    app.press("role:option[Apple]")?;
    app.wait_for("query=")?;
    app.wait_for_gone("role:option[Pineapple]", Duration::from_secs(2))?;

    // Switch filter mode to StartsWith and reopen with prefix "ap".
    app.press("role:button[UseStartsWith]")?;
    app.press("role:combobox[Searchable fruit]")?;
    app.wait_for("role:option[Recent Apple]")?;
    app.type_text("label:Filter fruits", "ap")?;
    app.wait_for("role:option[Apricot]")?;
    assert!(!app.screen().shows("role:option[Pineapple]"));
    Ok(())
}

#[component]
fn StatusAndInvalidProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let status = signal(SelectStatus::Loading);
    let invalid = signal(true);
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(
            button()
                .label("SetIdle")
                .on_press(move || status.set(SelectStatus::Idle)),
        )
        .child(
            button()
                .label("SetError")
                .on_press(move || status.set(SelectStatus::Error)),
        )
        .child(
            button()
                .label("ClearInvalid")
                .on_press(move || invalid.set(false)),
        )
        .child(
            select()
                .items(Vec::<SelectItem>::new())
                .status(status)
                .invalid(invalid)
                .placeholder("Status select")
                .accessibility_label("Status select")
                .empty(text("Custom empty")),
        )
        .child(
            select()
                .items(Vec::<SelectItem>::new())
                .status(status)
                .placeholder("Default empty")
                .accessibility_label("Default empty"),
        )
}

#[test]
fn status_and_invalid_update_trigger_and_empty_state() -> Result<(), String> {
    let mut app = start::<StatusAndInvalidProbe>();
    app.wait_for("role:combobox[Status select]")?;
    let state = app
        .screen()
        .accessibility_state("role:combobox[Status select]")?;
    assert!(state.busy);
    assert!(state.invalid);

    // Loading empty state shows Loading… rather than custom empty.
    app.press("role:combobox[Status select]")?;
    app.wait_for("Loading…")?;
    assert!(!app.screen().shows("Custom empty"));

    // Switching to Idle shows custom empty and clears busy.
    app.press("role:button[SetIdle]")?;
    app.wait_for("Custom empty")?;
    assert!(
        !app.screen()
            .accessibility_state("role:combobox[Status select]")?
            .busy
    );

    // Clearing invalid updates trigger state.
    app.press("role:button[ClearInvalid]")?;
    app.wait_for("Status select")?;
    assert!(
        !app.screen()
            .accessibility_state("role:combobox[Status select]")?
            .invalid
    );

    // Switching to Error on default empty select shows the error fallback message.
    app.press("role:button[SetError]")?;
    app.press("role:combobox[Default empty]")?;
    app.wait_for("Could not load options")?;
    Ok(())
}

#[component]
fn CustomRenderersProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let items = vec![SelectItem::new("alpha", "Alpha").group("Letters")];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(
            select()
                .items(items.clone())
                .default_value(Some("alpha".into()))
                .accessibility_label("Custom render")
                .render_value(|state: &SelectValueState| text(format!("val:{}", state.label)))
                .render_item(|entry: &SelectEntry| text(format!("item:{}", entry.title)))
                .render_group(|group: &SelectGroup| text(format!("grp:{}", group.title))),
        )
        .child(
            select()
                .items(items)
                .accessibility_label("Custom trigger")
                .trigger(view().child(text("TriggerSlot"))),
        )
}

#[test]
fn custom_renderers_and_trigger_slot_render() -> Result<(), String> {
    let mut app = start::<CustomRenderersProbe>();
    app.wait_for("text:val:Alpha")?;
    app.wait_for("TriggerSlot")?;

    app.press("role:combobox[Custom render]")?;
    app.wait_for("text:grp:Letters")?;
    app.wait_for("text:item:Alpha")?;
    Ok(())
}

#[component]
fn RepickProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let changes = signal(0_u32);
    let items = vec![
        SelectItem::new("kiwi", "Kiwi"),
        SelectItem::new("mango", "Mango"),
    ];
    view()
        .flex_1()
        .gap_3()
        .p_4()
        .child(text(move || format!("changes={}", changes.get())))
        .child(
            select()
                .items(items)
                .default_value(Some("kiwi".into()))
                .accessibility_label("Repick")
                .on_value_change(move |_: &SelectValueChange| changes.update(|n| *n += 1)),
        )
}

#[test]
fn picking_the_selected_option_emits_no_value_change() -> Result<(), String> {
    let mut app = start::<RepickProbe>();
    app.wait_for("changes=0")?;

    app.press("role:combobox[Repick]")?;
    app.press("role:option[Kiwi]")?;
    app.wait_for("changes=0")?;

    // A real change still counts, so the zero above is not a dead counter.
    app.press("role:combobox[Repick]")?;
    app.press("role:option[Mango]")?;
    app.wait_for("changes=1")?;
    Ok(())
}
