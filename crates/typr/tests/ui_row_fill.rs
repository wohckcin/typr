//! The fill a sidebar row takes: the selected one has a fill its sibling does not, and it is not
//! transparent. Read on the engine, where the theme exists.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(|| {
        let selected = typr::ui::tokens::row_fill(true);
        let plain = typr::ui::tokens::row_fill(false);
        format!(
            "differs={} selected_opaque={}",
            selected != plain,
            selected.light.a > 0.0 && selected.dark.a > 0.0
        )
    }))
}

#[test]
fn the_selected_row_has_a_fill_its_sibling_does_not() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("text:/differs=true selected_opaque=true/")?;
    Ok(())
}

#[component]
fn ChosenRows() -> impl IntoElement {
    typr::ui::tokens::install();
    let chosen = signal(Some(1));
    let mut card = typr_core::model::CardSummary::default();
    card.id = 1;
    card.markdown = "Front".to_owned();
    let tiles = computed(|| vec![typr::pages::grid::Tile::new(1, "Front")]);
    view()
        .flex_1()
        .child(
            view()
                .test_id("wash")
                .h_2()
                .bg(|| typr::ui::tokens::row_fill(true)),
        )
        .child(view().h(px(120.0)).child(typr::pages::list::list(
            tiles,
            chosen,
            signal(Default::default()),
            |_| {},
            |_| {},
        )))
        .child(view().h(px(240.0)).child(typr::pages::column::column(
            tiles,
            computed(move || vec![card.clone()]),
            chosen,
            |_| view().into_element(),
            |_, _| {},
        )))
}

/// A chosen row in the list and the column wears the neutral wash a tree row does, not the primary.
#[test]
fn the_chosen_list_and_column_rows_wear_the_row_fill() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ChosenRows>())).unwrap();
    app.wait_for("text:Front >> nth=1")?;
    let fill = |app: &Headless, id: &str| {
        app.screen()
            .view_style(&format!("id:{id}"))
            .map(|style| style.and_then(|s| s.background_color))
    };
    let wash = fill(&app, "wash")?;
    assert!(wash.is_some(), "the wash is transparent");
    for _ in 0..100 {
        if fill(&app, "list-row")?.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(fill(&app, "list-row")?, wash);
    assert_eq!(fill(&app, "column-row")?, wash);
    Ok(())
}
