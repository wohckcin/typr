//! The ui command component's contract: fuzzy/contains/starts-with/none filtering, empty_items,
//! controlled and default queries, pending action blocking and announcements, status loading/empty,
//! and custom slots/renderers.

use std::time::{Duration, SystemTime};

use nsh_core::Command as CoreCommand;
use nsh_core::prelude::*;
use nsh_core::time::Clock;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr_ui::command::{
    CommandAction, CommandEntry, CommandFilter, CommandItem, CommandQueryChange, CommandStatus,
    CommandValueChange, DEFAULT_PENDING_ANNOUNCEMENT, PENDING_ANNOUNCE_DELAY, command,
};

fn manual_app<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<C>())
    })
    .unwrap()
}

fn announcements(app: &Headless) -> Vec<String> {
    app.screen()
        .commands()
        .iter()
        .filter_map(|(_, command)| match command {
            CoreCommand::Announce(message) => Some(message.clone()),
            _ => None,
        })
        .collect()
}

#[component]
fn FilterModesProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let filter = signal(CommandFilter::Fuzzy);
    let items = vec![
        CommandItem::new("open", "Open File").keywords(["browse"]),
        CommandItem::new("save", "Save Card"),
        CommandItem::new("settings", "Settings"),
    ];
    view()
        .flex_1()
        .gap_2()
        .child(
            typr_ui::button::button()
                .label("UseContains")
                .on_press(move || filter.set(CommandFilter::Contains)),
        )
        .child(
            typr_ui::button::button()
                .label("UseStartsWith")
                .on_press(move || filter.set(CommandFilter::StartsWith)),
        )
        .child(
            typr_ui::button::button()
                .label("UseNone")
                .on_press(move || filter.set(CommandFilter::None)),
        )
        .child(
            command()
                .items(items)
                .filter(filter)
                .accessibility_label("Filter commands")
                .placeholder("Filter commands"),
        )
}

#[test]
fn filter_modes_narrow_or_preserve_items_as_configured() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<FilterModesProbe>())).unwrap();
    app.wait_for("Open File")?;

    // Default Fuzzy matches subsequence "opfl" -> Open File.
    app.type_text("label:Filter commands", "opfl")?;
    app.wait_for_gone("Save Card", Duration::from_secs(1))?;
    assert!(app.screen().shows("Open File"));

    // Contains does not match "opfl", only substrings like "card".
    app.press("role:button[UseContains]")?;
    app.wait_for("No matching command")?;
    app.clear("label:Filter commands")?;
    app.type_text("label:Filter commands", "card")?;
    app.wait_for("Save Card")?;
    assert!(!app.screen().shows("Open File"));

    // StartsWith does not match "card" inside "Save Card", only prefixes like "set".
    app.press("role:button[UseStartsWith]")?;
    app.wait_for("No matching command")?;
    app.clear("label:Filter commands")?;
    app.type_text("label:Filter commands", "set")?;
    app.wait_for("Settings")?;
    assert!(!app.screen().shows("Save Card"));

    // None disables client filtering and shows every item even with a non-matching query.
    app.press("role:button[UseNone]")?;
    app.wait_for("Open File")?;
    assert!(app.screen().shows("Save Card"));
    assert!(app.screen().shows("Settings"));
    Ok(())
}

#[component]
fn EmptyItemsProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let empty_items = vec![CommandItem::new("recent", "Recent Card")];
    let items = vec![
        CommandItem::new("new", "New Card"),
        CommandItem::new("export", "Export Deck"),
    ];
    view().flex_1().child(
        command()
            .empty_items(empty_items)
            .items(items)
            .accessibility_label("Search or pick recent")
            .placeholder("Search or pick recent"),
    )
}

#[test]
fn empty_items_show_until_a_query_is_typed() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<EmptyItemsProbe>())).unwrap();
    app.wait_for("Recent Card")?;
    assert!(!app.screen().shows("Export Deck"));

    app.type_text("label:Search or pick recent", "exp")?;
    app.wait_for("Export Deck")?;
    assert!(!app.screen().shows("Recent Card"));

    app.clear("label:Search or pick recent")?;
    app.wait_for("Recent Card")?;
    Ok(())
}

#[component]
fn QueryProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let controlled = signal(SharedString::from("save"));
    let observed = signal(SharedString::default());
    let items = vec![
        CommandItem::new("open", "Open File"),
        CommandItem::new("save", "Save Card"),
    ];
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!(
                "controlled={} observed={}",
                controlled.get(),
                observed.get()
            )
        }))
        .child(
            typr_ui::button::button()
                .label("SetOpen")
                .on_press(move || controlled.set("open".into())),
        )
        .child(
            command()
                .items(items.clone())
                .query(move || Some(controlled.get()))
                .on_query_change(move |q: &CommandQueryChange| observed.set(q.query.clone()))
                .accessibility_label("Controlled")
                .placeholder("Controlled"),
        )
        .child(
            command()
                .items(items)
                .default_query(Some("open".into()))
                .placeholder("Defaulted"),
        )
}

#[test]
fn controlled_and_default_queries_drive_displayed_items() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<QueryProbe>())).unwrap();
    app.wait_for("controlled=save observed=")?;
    app.wait_for("Save Card")?;
    app.wait_for("Open File")?;

    // Controlled query switches to Open File when updated externally.
    app.press("role:button[SetOpen]")?;
    app.wait_for("controlled=open observed=")?;

    // Typing into the controlled field emits on_query_change.
    app.type_text("label:Controlled", "x")?;
    app.wait_for("text:/observed=openx/")?;
    Ok(())
}

#[component]
fn PendingActionProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let pending = signal(None::<SharedString>);
    let runs = signal(0_u32);
    let last = signal(SharedString::from("none"));
    let items = vec![
        CommandItem::new("sync", "Sync Library"),
        CommandItem::new("close", "Close Palette"),
    ];
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!(
                "runs={} last={} pending={}",
                runs.get(),
                last.get(),
                pending.get().as_deref().unwrap_or("none")
            )
        }))
        .child(
            typr_ui::button::button()
                .label("Finish")
                .on_press(move || pending.set(None)),
        )
        .child(
            command()
                .items(items)
                .pending(pending)
                .on_action(move |action: &CommandAction| {
                    runs.update(|n| *n += 1);
                    last.set(action.value.clone());
                    if action.value == "sync" {
                        pending.set(Some(action.value.clone()));
                    }
                }),
        )
}

#[test]
fn pending_command_ignores_duplicate_actions_until_cleared() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PendingActionProbe>())).unwrap();
    app.wait_for("runs=0 last=none pending=none")?;

    app.press("Sync Library")?;
    app.wait_for("runs=1 last=sync pending=sync")?;

    // Pressing the pending command again does nothing.
    app.press("Sync Library")?;
    app.wait_for("runs=1 last=sync pending=sync")?;

    // Another command still runs while sync is pending.
    app.press("Close Palette")?;
    app.wait_for("runs=2 last=close pending=sync")?;

    // Clearing pending allows Sync Library to run again.
    app.press("role:button[Finish]")?;
    app.press("Sync Library")?;
    app.wait_for("runs=3 last=sync pending=sync")?;
    Ok(())
}

#[component]
fn StatusEmptyProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let status = signal(CommandStatus::Loading);
    let items = signal(vec![CommandItem::new("cached", "Cached item")]);
    view()
        .flex_1()
        .gap_2()
        .child(
            typr_ui::button::button()
                .label("DoneLoading")
                .on_press(move || status.set(CommandStatus::Idle)),
        )
        .child(
            typr_ui::button::button()
                .label("ClearItems")
                .on_press(move || items.set(Vec::new())),
        )
        .child(
            typr_ui::button::button()
                .label("RestoreItems")
                .on_press(move || items.set(vec![CommandItem::new("cached", "Cached item")])),
        )
        .child(
            command()
                .items(items)
                .status(status)
                .accessibility_label("Remote commands")
                .empty(view().child(text("Custom empty state"))),
        )
}

#[test]
fn loading_status_sets_listbox_busy_and_hides_empty_slot_until_idle() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<StatusEmptyProbe>())).unwrap();
    app.wait_for("role:listbox[Remote commands]")?;
    assert!(
        app.screen()
            .accessibility_state("role:listbox[Remote commands]")?
            .busy
    );

    // Clearing items while still loading keeps the empty slot hidden.
    app.press("role:button[ClearItems]")?;
    app.wait_for_gone("Cached item", Duration::from_secs(1))?;
    assert!(!app.screen().shows("Custom empty state"));

    // Switching to idle reveals the custom empty slot and clears busy.
    app.press("role:button[DoneLoading]")?;
    app.wait_for("Custom empty state")?;
    app.press("role:button[RestoreItems]")?;
    app.wait_for("Cached item")?;
    assert!(
        !app.screen()
            .accessibility_state("role:listbox[Remote commands]")?
            .busy
    );
    Ok(())
}

#[component]
fn AnnounceProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let show = signal(true);
    let pending_default = signal(None::<SharedString>);
    let pending_custom = signal(None::<SharedString>);
    let pending_silent = signal(None::<SharedString>);
    let items = vec![CommandItem::new("run", "Run")];
    view()
        .flex_1()
        .gap_2()
        .child(when(show, move || {
            command()
                .items(items.clone())
                .pending(pending_default)
                .on_action(move |a: &CommandAction| pending_default.set(Some(a.value.clone())))
        }))
        .child(
            typr_ui::button::button()
                .label("StartDefault")
                .on_press(move || pending_default.set(Some("run".into()))),
        )
        .child(
            typr_ui::button::button()
                .label("StopDefault")
                .on_press(move || pending_default.set(None)),
        )
        .child(
            typr_ui::button::button()
                .label("Hide")
                .on_press(move || show.set(false)),
        )
        .child(
            command()
                .items(vec![CommandItem::new("c", "Custom")])
                .pending(pending_custom)
                .pending_announcement("Running command"),
        )
        .child(
            typr_ui::button::button()
                .label("StartCustom")
                .on_press(move || pending_custom.set(Some("c".into()))),
        )
        .child(
            command()
                .items(vec![CommandItem::new("s", "Silent")])
                .pending(pending_silent)
                .pending_announcement(""),
        )
        .child(
            typr_ui::button::button()
                .label("StartSilent")
                .on_press(move || pending_silent.set(Some("s".into()))),
        )
}

#[test]
fn pending_announcements_fire_at_one_second_and_cancel_when_settled_or_unmounted()
-> Result<(), String> {
    let mut app = manual_app::<AnnounceProbe>();
    app.wait_for("role:button[StartDefault]")?;

    // Fires default announcement at 1s and nothing on settle.
    app.press("role:button[StartDefault]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY - Duration::from_millis(1))?;
    assert!(announcements(&app).is_empty());
    app.fast_forward(Duration::from_millis(1))?;
    assert_eq!(announcements(&app), vec![DEFAULT_PENDING_ANNOUNCEMENT]);

    app.clear_commands();
    app.press("role:button[StopDefault]")?;
    app.fast_forward(Duration::from_secs(1))?;
    assert!(announcements(&app).is_empty());

    // Early settle before 1s cancels announcement.
    app.press("role:button[StartDefault]")?;
    app.fast_forward(Duration::from_millis(400))?;
    app.press("role:button[StopDefault]")?;
    app.fast_forward(Duration::from_secs(1))?;
    assert!(announcements(&app).is_empty());

    // Custom announcement.
    app.press("role:button[StartCustom]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert_eq!(announcements(&app), vec!["Running command"]);

    // Empty announcement speaks nothing.
    app.clear_commands();
    app.press("role:button[StartSilent]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert!(announcements(&app).is_empty());

    // Unmounting before 1s cancels timer.
    let mut unmounted = manual_app::<AnnounceProbe>();
    unmounted.wait_for("role:button[StartDefault]")?;
    unmounted.press("role:button[StartDefault]")?;
    unmounted.fast_forward(Duration::from_millis(400))?;
    unmounted.press("role:button[Hide]")?;
    unmounted.wait_for_gone("Run", Duration::from_secs(1))?;
    unmounted.fast_forward(Duration::from_secs(2))?;
    assert!(announcements(&unmounted).is_empty());
    Ok(())
}

#[component]
fn SlotsAndRendererProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let items = vec![CommandItem::new("alpha", "Alpha")];
    view().flex_1().child(
        command()
            .items(items)
            .header(view().child(text("Palette Header")))
            .footer(view().child(text("Palette Footer")))
            .render_item(|entry: &CommandEntry| text(format!("custom:{}", entry.label))),
    )
}

#[test]
fn header_footer_and_render_item_customize_command_chrome() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SlotsAndRendererProbe>())).unwrap();
    app.wait_for("Palette Header")?;
    app.wait_for("Palette Footer")?;
    app.wait_for("text:custom:Alpha")?;
    Ok(())
}

#[component]
fn ControlledHighlightProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let changes = signal(0_u32);
    let items = vec![
        CommandItem::new("open", "Open File"),
        CommandItem::new("save", "Save Card"),
    ];
    view()
        .flex_1()
        .gap_2()
        .child(text(move || format!("changes={}", changes.get())))
        .child(
            command()
                .items(items)
                .value(|| Some(SharedString::from("open")))
                .auto_focus(true)
                .on_value_change(move |_: &CommandValueChange| changes.update(|n| *n += 1)),
        )
}

#[test]
fn returning_the_highlight_to_the_controlled_value_emits_no_change() -> Result<(), String> {
    let mut app =
        Headless::start(EngineConfig::new(Root::of::<ControlledHighlightProbe>())).unwrap();
    app.wait_for("changes=0")?;

    // Away from the controlled value is a change; back to it is not.
    app.press_key("tab")?;
    app.press_key("down")?;
    app.wait_for("changes=1")?;
    app.press_key("up")?;
    // Away again counts once more: had the return emitted, this would read 3.
    app.press_key("down")?;
    app.wait_for("changes=2")?;
    Ok(())
}
