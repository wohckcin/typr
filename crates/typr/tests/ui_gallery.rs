//! The ui gallery: every component the app's screens are built from, in one place, pressed by
//! the user's steps. A component that breaks here breaks every screen that uses it.

use std::sync::{Arc, Mutex};

use nsh_core::{AccessibilityValue, MountItem, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{
    button::{ButtonState, Variant, button},
    checkbox::checkbox,
    dialog::{dialog, dialog_sized},
    input::{InputValueChange, input},
    menu::menu,
    popover::popover,
    progress::{ProgressTone, progress},
    rows::list_row,
    select::{SelectItem, select},
    switch::switch,
    tabs::{tab, tabs},
    toast::{Toasts, toast_stack},
    tokens,
    tooltip::tooltip,
};

#[component]
fn Gallery() -> impl IntoElement {
    typr::ui::tokens::install();
    let section = signal(SharedString::from("notes"));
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
    let commands: typr::ui::menu::Commands = vec![("Rename", Box::new(move || renamed.set(true)))];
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
            checkbox()
                .label("Remember")
                .checked(move || ticked.get())
                .on_change(move |next: &bool| ticked.set(*next)),
        )
        .child(
            switch()
                .label("Sound")
                .checked(move || sound.get())
                .on_change(move |next: &bool| sound.set(*next)),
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
                .child(
                    tab()
                        .label("Notes")
                        .selected(move || section.get() == "notes")
                        .on_press(move || section.set("notes".into())),
                )
                .child(
                    tab()
                        .label("History")
                        .selected(move || section.get() == "history")
                        .on_press(move || section.set("history".into())),
                ),
        )
        .child(text(move || format!("tab={}", section.get())))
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
        .child(dialog(open, move || {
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
        .child(toast_stack(&results))
        .child(menu(
            button()
                .variant(Variant::Ghost)
                .label("More")
                .on_press(|| {}),
            commands,
        ))
        .child(popover(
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
                .on_change(move |next: &Option<SharedString>| chosen.set(next.clone())),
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
        .child(
            progress()
                .value(25.0)
                .tone(ProgressTone::Muted)
                .accessibility_label("Muted progress"),
        )
        .child(
            progress()
                .value(65.0)
                .tone(ProgressTone::Strong)
                .accessibility_label("Strong progress"),
        )
        .child(
            progress()
                .value(90.0)
                .tone(ProgressTone::Danger)
                .accessibility_label("Danger progress"),
        )
        .child(
            button()
                .variant(Variant::Default)
                .label("Tip target")
                .on_press(|| {})
                .tooltip(tooltip().label("Hint").chord("⌘K")),
        )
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

#[test]
fn progress_clamps_values_and_renders_all_tones() -> Result<(), String> {
    #[component]
    fn ProgressProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let shown = signal(false);
        let value = signal(10.0_f32);
        view()
            .gap_2()
            .p_4()
            .child(when(
                move || shown.get(),
                move || {
                    view()
                        .gap_2()
                        .child(
                            progress()
                                .value(move || value.get())
                                .tone(ProgressTone::Muted)
                                .accessibility_label("Clamped progress"),
                        )
                        .child(
                            progress()
                                .value(50.0)
                                .tone(ProgressTone::Strong)
                                .accessibility_label("Strong bar"),
                        )
                        .child(
                            progress()
                                .value(80.0)
                                .tone(ProgressTone::Danger)
                                .accessibility_label("Danger bar"),
                        )
                },
            ))
            .child(
                button()
                    .variant(Variant::Default)
                    .label("ShowBars")
                    .on_press(move || shown.set(true)),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("SetNaN")
                    .on_press(move || value.set(f32::NAN)),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("SetNeg")
                    .on_press(move || value.set(-5.0)),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("SetOver")
                    .on_press(move || value.set(150.0)),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("SetMid")
                    .on_press(move || value.set(42.5)),
            )
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<ProgressProbe>())).unwrap();
    let bar_id: Arc<Mutex<Option<nsh_core::NodeId>>> = Arc::new(Mutex::new(None));
    let values: Arc<Mutex<Vec<Option<AccessibilityValue>>>> = Arc::new(Mutex::new(Vec::new()));
    let tracked_id = bar_id.clone();
    let recorded = values.clone();
    app.observe(move |_, batch| {
        let mut tracked_id = tracked_id.lock().unwrap();
        let mut recorded = recorded.lock().unwrap();
        for item in &batch.items {
            if let MountItem::ViewProps { id, props } = item {
                if props.accessibility.label.as_deref() == Some("Clamped progress") {
                    *tracked_id = Some(*id);
                }
                if *tracked_id == Some(*id) {
                    recorded.push(props.accessibility.value.clone());
                }
            }
        }
    });

    app.wait_for("role:button[ShowBars]")?;
    app.press("role:button[ShowBars]")?;
    app.wait_for("role:progressbar[Clamped progress]")?;
    assert_eq!(app.screen().count("role:progressbar")?, 3);

    app.press("role:button[SetNaN]")?;
    app.press("role:button[SetOver]")?;
    app.press("role:button[SetNeg]")?;
    app.press("role:button[SetMid]")?;
    app.first_render()?;

    let seen: Vec<(Option<f32>, Option<f32>, Option<f32>)> = values
        .lock()
        .unwrap()
        .iter()
        .flatten()
        .map(|a| (a.min, a.max, a.now))
        .collect();
    assert_eq!(
        seen,
        vec![
            (Some(0.0), Some(100.0), Some(10.0)),
            (Some(0.0), Some(100.0), Some(0.0)),
            (Some(0.0), Some(100.0), Some(100.0)),
            (Some(0.0), Some(100.0), Some(0.0)),
            (Some(0.0), Some(100.0), Some(42.5)),
        ]
    );
    Ok(())
}

#[test]
fn tooltip_renders_label_and_keycap_when_open() -> Result<(), String> {
    #[component]
    fn TooltipProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let shown = signal(false);
        view()
            .p_6()
            .child(
                button()
                    .variant(Variant::Default)
                    .label("Inspect")
                    .on_press(move || shown.set(true))
                    .tooltip(
                        tooltip()
                            .open(move || Some(shown.get()))
                            .label("Hint")
                            .chord("⌘K"),
                    ),
            )
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<TooltipProbe>())).unwrap();
    app.wait_for("role:button[Inspect]")?;
    assert!(!app.screen().shows("Hint"));
    app.press("role:button[Inspect]")?;
    app.wait_for("Hint")?;
    assert!(app.screen().shows("⌘K"));
    Ok(())
}

#[test]
fn centered_dialog_closes_via_escape_and_backdrop() -> Result<(), String> {
    #[component]
    fn DialogProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let open = signal(false);
        let sized_open = signal(false);
        view()
            .p_4()
            .gap_2()
            .child(
                button()
                    .variant(Variant::Primary)
                    .label("OpenStandard")
                    .on_press(move || open.set(true)),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("OpenSized")
                    .on_press(move || sized_open.set(true)),
            )
            .child(dialog(open, move || {
                view().child(text("Standard modal")).child(
                    button()
                        .variant(Variant::Default)
                        .label("Dismiss")
                        .on_press(move || open.set(false)),
                )
            }))
            .child(dialog_sized(sized_open, tokens::reading_max_width(), move || {
                text("Wide modal")
            }))
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<DialogProbe>())).unwrap();
    app.wait_for("role:button[OpenStandard]")?;

    // Open and close via Escape.
    app.press("role:button[OpenStandard]")?;
    app.wait_for("Standard modal")?;
    app.press_key("escape")?;
    app.wait_for_gone("Standard modal", std::time::Duration::from_secs(2))?;

    // Open sized dialog and close via backdrop press.
    app.press("role:button[OpenSized]")?;
    app.wait_for("Wide modal")?;
    app.press_at("id:dialog-backdrop", point(px(4.0), px(4.0)))?;
    app.wait_for_gone("Wide modal", std::time::Duration::from_secs(2))?;
    Ok(())
}
