//! The ui gallery: every component the app's screens are built from, in one place, pressed by
//! the user's steps. A component that breaks here breaks every screen that uses it.

use std::sync::{Arc, Mutex};

use nsh_core::platform::{ColorScheme, Idiom, Os};
use nsh_core::{AccessibilityValue, MountItem, ViewKind, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{
    button::{ButtonState, Variant, button, icon_button},
    checkbox::checkbox,
    dialog::{dialog, dialog_flush, dialog_guarded, dialog_sized},
    icons::Lucide,
    input::{InputValueChange, input},
    menu::menu,
    popover::popover,
    progress::{ProgressTone, progress},
    rows::list_row,
    select::{SelectItem, select},
    separator::{Orientation, separator},
    size::Size,
    status::{badge, keycap},
    surface::{dashed_card, surface},
    switch::switch,
    table::table,
    tabs::{tab, tabs},
    toast::{Toasts, toast_stack},
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
    tooltip::tooltip,
    tree::{TreeExpandedChange, TreeItemData, TreeValueChange, tree},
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
    let inverted_clicks = signal(0_u32);
    let on_inverted_clicks = signal(0_u32);
    let view_mode = signal("grid");
    let icon_clicks = signal(0_u32);
    let dashed_clicks = signal(0_u32);
    let tree_selected = signal(None::<SharedString>);
    let tree_expanded = signal(vec![SharedString::from("inbox")]);
    let commands: typr::ui::menu::Commands = vec![("Rename", Box::new(move || renamed.set(true)))];
    view()
        .gap_2()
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
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_3()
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
                .child(toggle().label("Disabled toggle").disabled(|| true))
                .child(switch().label("Disabled switch").disabled(|| true))
                .child(
                    toggle_group()
                        .test_id("gallery-segments")
                        .child(
                            toggle()
                                .variant(ToggleVariant::Segment)
                                .size(Size::Sm)
                                .icon(Some(Lucide::LayoutGrid.into()))
                                .accessibility_label(Some("Grid view".into()))
                                .pressed(move || view_mode.get() == "grid")
                                .on_change(move |_: &bool| view_mode.set("grid")),
                        )
                        .child(
                            toggle()
                                .variant(ToggleVariant::Segment)
                                .size(Size::Sm)
                                .icon(Some(Lucide::List.into()))
                                .accessibility_label(Some("List view".into()))
                                .pressed(move || view_mode.get() == "list")
                                .on_change(move |_: &bool| view_mode.set("list")),
                        ),
                ),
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
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    button()
                        .variant(Variant::Primary)
                        .label("Open")
                        .on_press(move || open.set(true)),
                )
                .child(
                    button()
                        .variant(Variant::Inverted)
                        .label("Continue")
                        .on_press(move || inverted_clicks.update(|n| *n += 1)),
                )
                .child(
                    view().bg(tokens::inverted).p_1().rounded(tokens::radius).child(
                        button()
                            .variant(Variant::OnInverted)
                            .label("Clear selection")
                            .on_press(move || on_inverted_clicks.update(|n| *n += 1)),
                    ),
                )
                .child(
                    button()
                        .variant(Variant::Destructive)
                        .label("Notify")
                        .on_press(move || results.push("Saved".into())),
                )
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
                .child(
                    icon_button()
                        .icon(Lucide::Plus)
                        .accessible("Add item")
                        .variant(Variant::Default)
                        .on_press(move || icon_clicks.update(|n| *n += 1)),
                )
                .child(
                    button()
                        .variant(Variant::Default)
                        .label("Tip target")
                        .on_press(|| {})
                        .tooltip(tooltip().label("Hint").chord("⌘K")),
                ),
        )
        .child(dialog(open, move || {
            view().gap_2().child(text("Confirm the change?")).child(
                button()
                    .variant(Variant::Default)
                    .label("Close")
                    .on_press(move || open.set(false)),
            )
        }))
        .child(toast_stack(&results))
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
        .child(text(move || {
            let ready = if nsh_base::theme().color("disabled-foreground").is_some() {
                "ready"
            } else {
                "waiting"
            };
            format!(
                "tokens={ready} renamed={} save_runs={} inverted={} on_inverted={} mode={} icon={} dashed={} tree={}",
                renamed.get(),
                save_runs.get(),
                inverted_clicks.get(),
                on_inverted_clicks.get(),
                view_mode.get(),
                icon_clicks.get(),
                dashed_clicks.get(),
                tree_selected.get().as_deref().unwrap_or("none"),
            )
        }))
        .child(
            surface().child(
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(badge().label("New"))
                            .child(
                                view().h(px(14.0)).test_id("gallery-sep-vertical").child(
                                    separator().orientation(Orientation::Vertical).subtle(true),
                                ),
                            )
                            .child(keycap().chord("⌘⇧P")),
                    )
                    .child(
                        view()
                            .w_full()
                            .test_id("gallery-sep-horizontal")
                            .child(separator()),
                    )
                    .child(
                        dashed_card()
                            .label("New card")
                            .icon(Some(Lucide::Plus.into()))
                            .on_press(move || dashed_clicks.update(|n| *n += 1)),
                    ),
            ),
        )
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
            tree()
                .accessibility_label(Some("Decks".into()))
                .items(vec![
                    TreeItemData::new("inbox", "Inbox")
                        .icon(Lucide::Inbox)
                        .badge("4")
                        .children([TreeItemData::new("today", "Due today").badge("2")]),
                    TreeItemData::new("notes", "Notes"),
                ])
                .expanded(move || tree_expanded.get())
                .value(move || tree_selected.get())
                .on_value_change(move |ev: &TreeValueChange| tree_selected.set(ev.value.clone()))
                .on_expanded_change(move |ev: &TreeExpandedChange| {
                    tree_expanded.set(ev.expanded.clone())
                }),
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
fn an_inverted_button_and_icon_button_respond_to_presses() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Continue]")?;
    app.press("role:button[Continue]")?;
    app.wait_for("text:/inverted=1/")?;
    app.press("role:button[Add item]")?;
    app.wait_for("text:/icon=1/")?;
    Ok(())
}

#[test]
fn surface_dashed_card_badge_keycap_and_separator_render() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[New card]")?;
    assert!(app.screen().shows("New"));
    assert!(app.screen().shows("⌘⇧P"));
    assert!(
        app.screen()
            .view_style("id:gallery-sep-horizontal")?
            .is_some()
    );
    assert!(
        app.screen()
            .view_style("id:gallery-sep-vertical")?
            .is_some()
    );
    app.press("role:button[New card]")?;
    app.wait_for("text:/dashed=1/")?;
    Ok(())
}

#[test]
fn gallery_progress_bars_and_tree_with_badge_render_and_select() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:progressbar[Muted progress]")?;
    app.wait_for("role:progressbar[Strong progress]")?;
    app.wait_for("role:progressbar[Danger progress]")?;
    assert!(app.screen().count("role:progressbar")? >= 3);
    app.wait_for("role:tree[Decks]")?;
    app.wait_for("role:treeitem[Due today]")?;
    assert!(app.screen().shows("4"));
    assert!(app.screen().shows("2"));
    app.press("role:treeitem[Due today]")?;
    app.wait_for("text:/tree=today/")?;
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
        view().p_6().child(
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
            .child(dialog_sized(
                sized_open,
                tokens::reading_max_width(),
                move || text("Wide modal"),
            ))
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

#[test]
fn a_flush_dialog_closes_on_escape() -> Result<(), String> {
    #[component]
    fn FlushProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let open = signal(false);
        view()
            .p_4()
            .child(
                button()
                    .variant(Variant::Primary)
                    .label("OpenFlush")
                    .on_press(move || open.set(true)),
            )
            .child(dialog_flush(open, tokens::reading_max_width(), move || {
                text("Flush body")
            }))
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<FlushProbe>())).unwrap();
    app.wait_for("role:button[OpenFlush]")?;
    app.press("role:button[OpenFlush]")?;
    app.wait_for("Flush body")?;
    app.press_key("escape")?;
    app.wait_for_gone("Flush body", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn a_guarded_dialog_reports_a_backdrop_press_and_stays_mounted() -> Result<(), String> {
    #[component]
    fn GuardedProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let dismissed = signal(0u32);
        view()
            .child(text(move || format!("dismissed={}", dismissed.get())))
            .child(dialog_guarded(
                signal(true),
                tokens::reading_max_width(),
                move || dismissed.update(|n| *n += 1),
                move || text("Guarded body"),
            ))
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<GuardedProbe>())).unwrap();
    app.wait_for("Guarded body")?;
    app.press_at("id:dialog-backdrop", point(px(4.0), px(4.0)))?;
    app.wait_for("dismissed=1")?;
    assert!(app.screen().shows("Guarded body"), "the dialog stayed open");
    Ok(())
}

#[test]
fn indeterminate_progress_renders_visible_segment_with_none_value() -> Result<(), String> {
    #[component]
    fn IndeterminateProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let indeterminate = signal(true);
        view()
            .w(px(200.0))
            .gap_2()
            .child(
                progress()
                    .test_id("indeterminate-bar")
                    .value(75.0)
                    .indeterminate(indeterminate)
                    .tone(ProgressTone::Strong)
                    .accessibility_label("Syncing library"),
            )
            .child(
                button()
                    .variant(Variant::Default)
                    .label("MakeDeterminate")
                    .on_press(move || indeterminate.set(false)),
            )
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<IndeterminateProbe>())).unwrap();
    let bar_id: Arc<Mutex<Option<nsh_core::NodeId>>> = Arc::new(Mutex::new(None));
    let values: Arc<Mutex<Vec<Option<AccessibilityValue>>>> = Arc::new(Mutex::new(Vec::new()));
    let tracked_id = bar_id.clone();
    let recorded = values.clone();
    app.observe(move |_, batch| {
        let mut tracked_id = tracked_id.lock().unwrap();
        let mut recorded = recorded.lock().unwrap();
        for item in &batch.items {
            if let MountItem::ViewProps { id, props } = item {
                if props.accessibility.label.as_deref() == Some("Syncing library") {
                    *tracked_id = Some(*id);
                }
                if *tracked_id == Some(*id) {
                    recorded.push(props.accessibility.value.clone());
                }
            }
        }
    });

    app.wait_for("role:progressbar[Syncing library]")?;
    app.first_render()?;

    let indicator_width = |app: &Headless| -> (f32, f32) {
        let nodes = app.screen().layout_nodes();
        let root = nodes
            .iter()
            .find(|n| n.test_id.as_deref() == Some("indeterminate-bar"))
            .expect("indeterminate-bar root layout node");
        let track = nodes
            .iter()
            .find(|n| n.parent == root.id)
            .expect("progress track layout node");
        let indicator = nodes
            .iter()
            .find(|n| n.parent == track.id)
            .expect("progress indicator layout node");
        (track.bounds.size.width.0, indicator.bounds.size.width.0)
    };

    let (track_w, indet_w) = indicator_width(&app);
    assert!(track_w > 0.0, "track width should be positive: {track_w}");
    assert!(
        indet_w > 0.0 && (indet_w - track_w * 0.4).abs() < 1.0,
        "indeterminate indicator should render 40% segment of {track_w}, got {indet_w}"
    );

    app.press("role:button[MakeDeterminate]")?;
    app.first_render()?;
    let (track_w, det_w) = indicator_width(&app);
    assert!(
        (det_w - track_w * 0.75).abs() < 1.0,
        "determinate indicator should render 75% of {track_w}, got {det_w}"
    );

    let seen: Vec<(Option<f32>, Option<f32>, Option<f32>)> = values
        .lock()
        .unwrap()
        .iter()
        .flatten()
        .map(|a| (a.min, a.max, a.now))
        .collect();
    assert_eq!(seen.first().copied(), Some((Some(0.0), Some(100.0), None)));
    assert_eq!(
        seen.last().copied(),
        Some((Some(0.0), Some(100.0), Some(75.0)))
    );
    Ok(())
}

#[test]
fn menu_highlights_focused_item_on_keyboard_navigation() -> Result<(), String> {
    #[component]
    fn MenuKeyProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let chosen = signal(SharedString::from("none"));
        let commands: typr::ui::menu::Commands = vec![
            ("Rename", Box::new(move || chosen.set("rename".into()))),
            ("Delete", Box::new(move || chosen.set("delete".into()))),
        ];
        view()
            .p_4()
            .gap_2()
            .child(menu(
                button()
                    .variant(Variant::Default)
                    .label("Actions")
                    .on_press(|| {}),
                commands,
            ))
            .child(text(move || format!("chosen={}", chosen.get())))
    }

    let mut config = EngineConfig::new(Root::of::<MenuKeyProbe>());
    config.environment.os = Os::Web;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:button[Actions]")?;
    app.press("role:button[Actions]")?;
    app.wait_for("role:menuitem[Rename]")?;

    let unfocused = app
        .screen()
        .view_style("role:menuitem[Delete]")?
        .and_then(|s| s.background_color);
    app.press_key("down")?;
    app.press_key("down")?;
    let focused = app
        .screen()
        .view_style("role:menuitem[Delete]")?
        .and_then(|s| s.background_color);
    assert!(
        focused.is_some() && focused != unfocused,
        "keyboard-focused menu item should receive hover/focus highlight: unfocused={unfocused:?} focused={focused:?}"
    );
    app.press_key("enter")?;
    app.wait_for("chosen=delete")?;
    Ok(())
}

#[test]
fn toast_under_reduced_motion_and_table_mochi_card_render_cleanly() -> Result<(), String> {
    #[component]
    fn ToastAndTableProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let toasts = Toasts::new();
        view()
            .p_4()
            .gap_3()
            .child(
                button()
                    .variant(Variant::Default)
                    .label("ShowToast")
                    .on_press(move || toasts.push("Card saved".into())),
            )
            .child(
                table()
                    .test_id("mochi-table")
                    .headers(["Phase".into(), "Due".into()].to_vec())
                    .rows(vec![
                        vec!["learn".into(), "10m".into()],
                        vec!["review".into(), "4d".into()],
                    ])
                    .accessibility_label("Review table"),
            )
            .child(toast_stack(&toasts))
    }

    let mut config = EngineConfig::new(Root::of::<ToastAndTableProbe>());
    config.environment.reduce_motion = true;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:table[Review table]")?;
    assert!(
        app.screen()
            .view_style("id:mochi-table")?
            .and_then(|s| s.background_color)
            .is_some(),
        "table card wrapper should carry tokens::card background"
    );
    assert!(app.screen().shows("Phase"));
    assert!(app.screen().shows("learn"));
    assert!(app.screen().shows("4d"));
    app.press("role:button[ShowToast]")?;
    app.wait_for("Card saved")?;
    Ok(())
}

#[test]
fn gallery_inverted_on_inverted_disabled_controls_and_segments_match_contract() -> Result<(), String>
{
    #[component]
    fn TokenRef() -> impl IntoElement {
        tokens::install();
        view()
            .child(text("ref-inverted-fg").text_color(tokens::inverted_foreground))
            .child(text("ref-disabled-fg").text_color(tokens::disabled_foreground))
            .child(
                view()
                    .test_id("ref-segment-track")
                    .size(tokens::points(12.0))
                    .bg(tokens::segment_track),
            )
            .child(text(move || {
                if nsh_base::theme().color("disabled-foreground").is_some() {
                    "tokens-ready"
                } else {
                    "tokens-waiting"
                }
            }))
    }

    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut ref_cfg = EngineConfig::new(Root::of::<TokenRef>());
        ref_cfg.environment.color_scheme = scheme;
        let mut ref_app = Headless::start(ref_cfg).unwrap();
        ref_app.wait_for("tokens-ready")?;
        let inverted_fg = ref_app.screen().span_style("text:ref-inverted-fg")?.color.0;
        let disabled_fg = ref_app.screen().span_style("text:ref-disabled-fg")?.color.0;
        let segment_track_bg = ref_app
            .screen()
            .view_style("id:ref-segment-track")?
            .and_then(|s| s.background_color);

        let mut cfg = EngineConfig::new(Root::of::<Gallery>());
        cfg.environment.color_scheme = scheme;
        let mut app = Headless::start(cfg).unwrap();
        app.wait_for("text:/tokens=ready/")?;
        app.wait_for("role:button[Continue]")?;

        assert_eq!(
            app.screen().span_style("text:Continue")?.color.0,
            inverted_fg
        );
        assert_eq!(
            app.screen().span_style("text:Clear selection")?.color.0,
            inverted_fg
        );
        app.press("role:button[Continue]")?;
        app.press("role:button[Clear selection]")?;
        app.wait_for("text:/inverted=1 on_inverted=1/")?;

        for (selector, text_selector) in [
            ("role:button[Locked]", "text:Locked"),
            ("role:button[Disabled toggle]", "text:Disabled toggle"),
            ("role:switch[Disabled switch]", "text:Disabled switch"),
        ] {
            let style = app
                .screen()
                .view_style(selector)?
                .ok_or_else(|| format!("{selector} missing view_style"))?;
            assert_eq!(style.effective_opacity, 1.0);
            assert_eq!(app.screen().span_style(text_selector)?.color.0, disabled_fg);
            assert!(!app.screen().enabled(selector)?);
        }

        let track_bg = app
            .screen()
            .view_style("id:gallery-segments")?
            .and_then(|s| s.background_color);
        assert_eq!(track_bg, segment_track_bg);

        let grid_id = app
            .screen()
            .press_target("role:button[Grid view]")?
            .ok_or("Grid view missing")?;
        let has_text_child = app
            .screen()
            .layout_nodes()
            .iter()
            .any(|n| n.parent == grid_id && (n.kind == ViewKind::Text || n.text.is_some()));
        assert!(!has_text_child, "icon-only segment should not render text");

        app.press("role:button[List view]")?;
        app.wait_for("text:/mode=list/")?;
    }
    Ok(())
}
