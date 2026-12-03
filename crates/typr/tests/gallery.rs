//! The ui gallery: every component the app's screens are built from, in one place, pressed by
//! the user's steps. A component that breaks here breaks every screen that uses it.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{
    button::{ButtonState, Variant, button},
    checkbox::{CheckChange, check},
    input::{InputValueChange, input},
    overlay::{Toasts, anchored, command_menu, decision, toasts},
    rows::list_row,
    select::{SelectItem, SelectValueChange, select},
    switch::{SwitchChange, switch},
    tabs::{TabsValueChange, tabs, tabs_list, tabs_tab},
};

#[component]
fn Gallery() -> impl IntoElement {
    typr::ui::tokens::install();
    let tab = signal(SharedString::from("notes"));
    let row = signal(0_usize);
    let open = signal(false);
    let results = Toasts::new();
    let renamed = signal(false);
    let chosen = signal(None::<SharedString>);
    let draft = signal(String::new());
    let ticked = signal(false);
    let sound = signal(false);
    let saving = signal(false);
    let save_runs = signal(0_u32);
    let commands: typr::ui::overlay::Commands =
        vec![("Rename", Box::new(move || renamed.set(true)))];
    view()
        .gap_3()
        .p_4()
        .child(
            input()
                .placeholder("Search")
                .value(move || Some(SharedString::from(draft.get())))
                .on_value_change(move |input: &InputValueChange| {
                    draft.set(input.value.to_string())
                }),
        )
        .child(
            check()
                .label("Remember")
                .checked(move || ticked.get())
                .on_change(move |next: &CheckChange| ticked.set(next.checked)),
        )
        .child(
            switch()
                .label("Sound")
                .on(move || sound.get())
                .on_change(move |next: &SwitchChange| sound.set(next.on)),
        )
        .child(text(move || {
            format!(
                "typed={} ticked={} sound={}",
                draft.with(|d| d.len()),
                ticked.get(),
                sound.get()
            )
        }))
        .child(
            tabs()
                .value(move || Some(tab.get()))
                .on_value_change(move |ev: &TabsValueChange| {
                    if let Some(next) = ev.value.clone() {
                        tab.set(next);
                    }
                })
                .child(
                    tabs_list()
                        .child(tabs_tab().value("notes").label("Notes"))
                        .child(tabs_tab().value("history").label("History")),
                ),
        )
        .child(text(move || format!("tab={}", tab.get())))
        .child(
            list_row()
                .title("First row")
                .selected(move || row.get() == 0)
                .on_press(move || row.set(0)),
        )
        .child(
            list_row()
                .title("Second row")
                .selected(move || row.get() == 1)
                .on_press(move || row.set(1)),
        )
        .child(text(move || format!("row={}", row.get())))
        .child(
            button()
                .variant(Variant::Primary)
                .label("Open")
                .on_press(move || open.set(true)),
        )
        .child(decision(open, move || {
            view().gap_2().child(text("Confirm the change?")).child(
                button()
                    .variant(Variant::Default)
                    .label("Close")
                    .on_press(move || open.set(false)),
            )
        }))
        .child(
            button()
                .variant(Variant::Destructive)
                .label("Notify")
                .on_press(move || results.push("Saved".into())),
        )
        .child(toasts(&results))
        .child(command_menu(
            button()
                .variant(Variant::Ghost)
                .label("More")
                .on_press(|| {}),
            commands,
        ))
        .child(anchored(
            button()
                .variant(Variant::Ghost)
                .label("Details")
                .on_press(|| {}),
            text("Shipped"),
        ))
        .child(
            select()
                .items(vec![
                    SelectItem::new("apple", "Apple"),
                    SelectItem::new("kiwi", "Kiwi"),
                ])
                .value(move || chosen.get())
                .placeholder("Choose")
                .accessibility_label("Choose")
                .on_value_change(move |next: &SelectValueChange| chosen.set(next.value.clone())),
        )
        .child(text(move || format!("renamed={}", renamed.get())))
        .child(
            button()
                .variant(Variant::Default)
                .label("Locked")
                .disabled(|| true)
                .on_press(|| {}),
        )
        .child(
            button()
                .variant(Variant::Primary)
                .pending(saving)
                .on_press(move || {
                    saving.set(true);
                    save_runs.update(|n| *n += 1);
                    spawn(async move {
                        timer(std::time::Duration::from_millis(250)).await;
                        saving.try_set(false);
                    });
                })
                .render(|state: &ButtonState| {
                    text(if state.pending { "Working…" } else { "Save" })
                }),
        )
        .child(text(move || format!("save_runs={}", save_runs.get())))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Gallery>())).unwrap()
}

#[test]
fn choosing_a_tab_selects_its_section() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/tab=notes/")?;
    app.press("role:tab[History]")?;
    app.wait_for("text:/tab=history/")?;
    Ok(())
}

#[test]
fn pressing_a_row_selects_it() -> Result<(), String> {
    let mut app = start();
    app.wait_for("First row")?;
    app.press("First row")?;
    app.press("Second row")?;
    app.wait_for("text:/row=1/")?;
    Ok(())
}

#[test]
fn a_decision_opens_and_closes() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Open]")?;
    app.press("role:button[Open]")?;
    app.wait_for("Confirm the change?")?;
    app.press("role:button[Close]")?;
    app.wait_for_gone("Confirm the change?", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn a_notification_shows_its_message() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Notify]")?;
    app.press("role:button[Notify]")?;
    app.wait_for("Saved")?;
    Ok(())
}

#[test]
fn a_menu_runs_its_command() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[More]")?;
    app.press("role:button[More]")?;
    app.wait_for("Rename")?;
    app.press("Rename")?;
    app.wait_for("text:/renamed=true/")?;
    Ok(())
}

#[test]
fn a_popover_shows_its_content_when_its_trigger_is_pressed() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Details]")?;
    app.press("role:button[Details]")?;
    app.wait_for("Shipped")?;
    Ok(())
}

#[test]
fn a_select_shows_its_placeholder_until_a_value_is_chosen() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Choose")?;
    Ok(())
}

#[test]
fn a_disabled_button_is_not_enabled() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Locked]")?;
    assert!(!app.screen().enabled("role:button[Locked]")?);
    Ok(())
}

#[test]
fn a_busy_button_says_it_is_working_and_cannot_be_pressed() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Save]")?;
    app.press("role:button[Save]")?;
    app.wait_for("role:button[Working…]")?;
    assert!(
        app.screen()
            .accessibility_state("role:button[Working…]")?
            .busy
    );
    app.press("role:button[Working…]")?;
    app.wait_for("text:/save_runs=1/")?;
    app.wait_for("role:button[Save]")?;
    assert!(!app.screen().accessibility_state("role:button[Save]")?.busy);
    app.wait_for("text:/save_runs=1/")?;
    Ok(())
}
