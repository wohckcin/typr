//! Settings rows: the label comes first and the control sits at the card's trailing edge.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nsh_core::MountItem;
use nsh_core::canvas::{CanvasOp, Paint};
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::menu::{Mark, menu_row};
use typr::ui::rows::{list_row, rows, setting_row};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    rows()
        .test_id("card")
        .child(setting_row(
            "Name",
            view().test_id("control").child(text("value")),
        ))
        .child(setting_row("Other", view().child(text("more"))))
}

#[test]
fn a_row_has_its_label_before_its_control() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("Name")?;
    let nodes = app.screen().layout_nodes();
    let by_id = |id: &str| {
        nodes
            .iter()
            .find(|node| node.test_id.as_deref() == Some(id))
            .unwrap_or_else(|| panic!("no node with id {id}"))
            .bounds
    };
    let (card, control) = (by_id("card"), by_id("control"));
    let card_right = card.origin.x.0 + card.size.width.0;
    let control_right = control.origin.x.0 + control.size.width.0;
    assert!(
        control.origin.x.0 > card.origin.x.0 + card.size.width.0 / 2.0,
        "the control is in the leading half of the card"
    );
    assert!(
        card_right - control_right < 32.0,
        "the control does not reach the trailing edge: {card_right} vs {control_right}"
    );
    Ok(())
}

#[component]
fn FilterRowProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .w(px(220.0))
        .child(menu_row(Lucide::Pin, "Pinned only", Mark::Box))
        .child(
            view()
                .test_id("ref-selection-row")
                .size(px(8.0))
                .bg(typr::ui::tokens::selection_row),
        )
}

#[test]
fn a_focused_filter_row_is_marked() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<FilterRowProbe>());
    config.environment.os = Os::Web;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Pinned only")?;
    let fill = |app: &Headless, selector: &str| -> Result<_, String> {
        Ok(app
            .screen()
            .view_style(selector)?
            .and_then(|s| s.background_color))
    };
    let borders = Arc::new(Mutex::new(HashMap::new()));
    let recorded = borders.clone();
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::ViewStyle { id, style } = item {
                recorded.lock().unwrap().insert(*id, style.borders);
            }
        }
    });
    let box_edge = move || {
        borders
            .lock()
            .unwrap()
            .values()
            .find(|b| b.is_visible())
            .map(|b| b.colors[0])
    };
    let marked = fill(&app, "id:ref-selection-row")?;
    assert_ne!(fill(&app, "role:button[Pinned only]")?, marked);
    app.first_render()?;
    let resting = box_edge();
    app.press_key("tab")?;
    app.first_render()?;
    assert_eq!(fill(&app, "role:button[Pinned only]")?, marked);
    // The unticked box would vanish into the fill if it kept its resting edge.
    assert_ne!(box_edge(), resting);
    Ok(())
}

#[component]
fn TickedRowProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .w(px(220.0))
        .child(menu_row(Lucide::Pin, "Pinned only", Mark::Box).selected(|| true))
        .child(
            view()
                .test_id("ref-selection-row")
                .size(px(8.0))
                .bg(typr::ui::tokens::selection_row),
        )
        .child(
            view()
                .test_id("ref-on-selection-row")
                .size(px(8.0))
                .bg(typr::ui::tokens::selection_row_foreground),
        )
}

#[test]
fn a_focused_rows_glyph_and_tick_follow_its_fill() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<TickedRowProbe>());
    config.environment.os = Os::Web;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    let fills = Arc::new(Mutex::new(HashMap::new()));
    let strokes = Arc::new(Mutex::new(HashMap::new()));
    let (filled, stroked) = (fills.clone(), strokes.clone());
    app.observe(move |_, batch| {
        for item in &batch.items {
            match item {
                MountItem::ViewStyle { id, style } => {
                    filled.lock().unwrap().insert(*id, style.background_color);
                }
                MountItem::Canvas { id, drawing } => {
                    for op in &drawing.ops {
                        if let CanvasOp::StrokeStyle(Paint::Color(color)) = op {
                            stroked.lock().unwrap().insert(*id, *color);
                        }
                    }
                }
                _ => {}
            }
        }
    });
    app.wait_for("Pinned only")?;
    app.press_key("tab")?;
    app.first_render()?;

    let reference = |selector: &str| -> Result<_, String> {
        app.screen()
            .view_style(selector)?
            .and_then(|s| s.background_color)
            .ok_or_else(|| format!("{selector} has no fill"))
    };
    let fill = reference("id:ref-selection-row")?;
    let on_fill = reference("id:ref-on-selection-row")?;
    let strokes: Vec<_> = strokes.lock().unwrap().values().copied().collect();
    assert_eq!(strokes.len(), 2, "the glyph and the tick: {strokes:?}");
    assert!(
        strokes.iter().any(|c| c.0 == on_fill),
        "the glyph kept its resting colour: {strokes:?}"
    );
    assert!(
        strokes.iter().any(|c| c.0 == fill),
        "the tick kept its resting colour: {strokes:?}"
    );
    // The ticked box inverts too: the row and its box would otherwise be one colour.
    let fills = fills.lock().unwrap();
    // One is the reference view below the row.
    assert!(
        fills.values().filter(|c| c.0 == on_fill).count() >= 2,
        "the ticked box kept its resting fill: {fills:?}"
    );
    Ok(())
}

#[component]
fn ListRowBadgeProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let pressed = signal(String::from("none"));
    view()
        .w(px(260.0))
        .p_2()
        .gap_1()
        .child(
            list_row()
                .title("Settings")
                .icon(Lucide::Settings)
                .on_press(move || pressed.set("settings".into())),
        )
        .child(
            list_row()
                .title("Trash")
                .icon(Lucide::Trash)
                .trailing_badge(|| Some(SharedString::from("2")))
                .on_press(move || pressed.set("trash".into())),
        )
        .child(text(move || format!("pressed={}", pressed.get())))
}

#[test]
fn list_row_renders_trailing_badge_inside_press_target() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<ListRowBadgeProbe>());
    config.viewport = size(px(400.0), px(300.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Trash")?;
    app.wait_for("2")?;

    let settings_label = app
        .screen()
        .layout("text:Settings")?
        .ok_or("missing layout for text:Settings")?;
    let trash_label = app
        .screen()
        .layout("text:Trash")?
        .ok_or("missing layout for text:Trash")?;
    assert!(
        (settings_label.bounds.origin.x.0 - trash_label.bounds.origin.x.0).abs() < 0.5,
        "Settings label x {} != Trash label x {}",
        settings_label.bounds.origin.x.0,
        trash_label.bounds.origin.x.0
    );

    let settings_row = app
        .screen()
        .layout("role:button[Settings]")?
        .ok_or("missing layout for role:button[Settings]")?;
    let trash_row = app
        .screen()
        .layout("role:button[Trash]")?
        .ok_or("missing layout for role:button[Trash]")?;
    assert!(
        (settings_row.bounds.size.height.0 - trash_row.bounds.size.height.0).abs() < 0.5,
        "Settings row height {} != Trash row height {}",
        settings_row.bounds.size.height.0,
        trash_row.bounds.size.height.0
    );

    let badge = app
        .screen()
        .layout("text:2")?
        .ok_or("missing layout for text:2")?;
    assert!(
        badge.bounds.origin.x.0 >= trash_row.bounds.origin.x.0
            && badge.bounds.origin.x.0 + badge.bounds.size.width.0
                <= trash_row.bounds.origin.x.0 + trash_row.bounds.size.width.0 + 0.5,
        "badge {:?} must stay inside row {:?}",
        badge.bounds,
        trash_row.bounds
    );

    app.press("text:2")?;
    app.wait_for("text:pressed=trash")?;
    Ok(())
}
