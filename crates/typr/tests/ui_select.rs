//! A select shows the placeholder or the chosen title, reports the choice, and the app writes the
//! value back.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::select::{SelectItem, select};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let chosen = signal(None::<SharedString>);
    view()
        .gap_3()
        .child(text(move || {
            format!("chosen={}", chosen.get().as_deref().unwrap_or("none"))
        }))
        .child(
            select()
                .items(vec![
                    SelectItem::new("apple", "Apple"),
                    SelectItem::new("kiwi", "Kiwi"),
                ])
                .value(move || chosen.get())
                .placeholder("Pick fruit")
                .accessibility_label("Fruit")
                .on_change(move |next: &Option<SharedString>| chosen.set(next.clone())),
        )
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn choosing_an_option_reports_it_and_shows_its_title() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Pick fruit")?;
    app.press("role:combobox[Fruit]")?;
    app.wait_for("role:option[Kiwi]")?;
    app.press("role:option[Kiwi]")?;
    app.wait_for("chosen=kiwi")?;
    assert!(app.screen().shows("Kiwi"));
    assert!(!app.screen().shows("Pick fruit"));
    Ok(())
}
