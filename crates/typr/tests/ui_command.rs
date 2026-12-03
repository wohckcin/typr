//! The ui command component's contract: the list filters as the user types, running a command
//! reports its id, Escape on an empty field cancels, and the header and empty state show.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::command::{CommandAction, CommandItem, command};

fn start<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

#[component]
fn PaletteProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let ran = signal(SharedString::from("none"));
    let cancels = signal(0_u32);
    let items = vec![
        CommandItem::new("open", "Open File").keywords(["browse"]),
        CommandItem::new("save", "Save Card"),
    ];
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!("ran={} cancels={}", ran.get(), cancels.get())
        }))
        .child(
            command()
                .items(items)
                .header(view().child(text("Palette Header")))
                .accessibility_label("Palette")
                .placeholder("Run a command")
                .on_action(move |action: &CommandAction| ran.set(action.value.clone()))
                .on_cancel(move || cancels.update(|n| *n += 1)),
        )
}

#[test]
fn typing_narrows_the_list_by_label_or_keyword_and_shows_the_empty_state() -> Result<(), String> {
    let mut app = start::<PaletteProbe>();
    app.wait_for("Palette Header")?;
    app.wait_for("Open File")?;
    assert!(app.screen().shows("Save Card"));

    app.type_text("label:Palette", "card")?;
    app.wait_for_gone("Open File", Duration::from_secs(1))?;
    assert!(app.screen().shows("Save Card"));

    app.clear("label:Palette")?;
    app.type_text("label:Palette", "browse")?;
    app.wait_for_gone("Save Card", Duration::from_secs(1))?;
    assert!(app.screen().shows("Open File"));

    app.clear("label:Palette")?;
    app.type_text("label:Palette", "zzz")?;
    app.wait_for("No matching command")?;
    Ok(())
}

#[test]
fn return_runs_the_highlighted_command_and_escape_cancels() -> Result<(), String> {
    let mut app = start::<PaletteProbe>();
    app.wait_for("ran=none cancels=0")?;

    app.type_text("label:Palette", "save")?;
    app.press_key("enter")?;
    app.wait_for("ran=save cancels=0")?;

    app.clear("label:Palette")?;
    app.press_key("escape")?;
    app.wait_for("ran=save cancels=1")?;
    Ok(())
}
