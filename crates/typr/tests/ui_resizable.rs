//! The sidebar split: both panels and an adjustable handle while open, neither the side panel nor
//! its handle once closed.

use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use typr::ui::{
    button::{Variant, button},
    resizable::sidebar_split,
    tokens,
};

#[component]
fn Probe() -> impl IntoElement {
    tokens::install();
    let open = signal(true);
    let width = signal(tokens::sidebar_width());
    view()
        .flex_1()
        .child(
            button()
                .variant(Variant::Default)
                .label("Toggle")
                .on_press(move || open.update(|o| *o = !*o)),
        )
        .child(
            view()
                .flex_1()
                .child(sidebar_split(open, width, text("Side"), text("Main"))),
        )
}

fn start() -> Headless {
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<Probe>());
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app.set_viewport(tokens::window_size()).unwrap();
    app
}

#[test]
fn the_split_shows_both_panels_and_an_adjustable_handle() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:Side")?;
    app.wait_for("text:Main")?;
    app.wait_for("role:adjustable[Resize sidebar]")?;
    Ok(())
}

#[test]
fn closing_hides_the_side_panel_and_its_handle() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:Side")?;
    app.press("role:button[Toggle]")?;
    app.wait_for_gone("text:Side", std::time::Duration::from_secs(2))?;
    app.wait_for_gone(
        "role:adjustable[Resize sidebar]",
        std::time::Duration::from_secs(2),
    )?;
    app.wait_for("text:Main")?;
    app.press("role:button[Toggle]")?;
    app.wait_for("text:Side")?;
    Ok(())
}
