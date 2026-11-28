//! The card grid: tiles show their first side and hidden sides, an empty deck offers a card, and a
//! long deck scrolls to rows that show their own cards, not the ones the cells held before.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::screens::grid::{Tile, grid};

fn tiles(count: i64) -> Vec<Tile> {
    (0..count)
        .map(|id| {
            let mut tile = Tile::new(id, format!("card {id}"));
            if id == 0 {
                tile.hidden_sides = 2;
                tile.tags = vec!["verbs".into(), "a".into(), "b".into(), "c".into()];
            }
            tile
        })
        .collect()
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let data = signal(tiles(200));
    let memo = computed(move || data.get());
    view().flex_1().child(grid(
        memo,
        signal(None),
        || "This deck has no cards yet",
        || true,
        || {},
        |_| {},
        |_| {},
    ))
}

#[component]
fn Empty() -> impl IntoElement {
    typr::ui::tokens::install();
    let data = signal(Vec::<Tile>::new());
    let memo = computed(move || data.get());
    view().flex_1().child(grid(
        memo,
        signal(None),
        || "This deck has no cards yet",
        || true,
        || {},
        |_| {},
        |_| {},
    ))
}

#[test]
fn a_tile_shows_its_first_side_its_hidden_sides_and_its_tags() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("card 0")?;
    app.wait_for("2 hidden sides")?;
    app.wait_for("verbs")?;
    app.wait_for("New")?;
    Ok(())
}

#[test]
fn an_empty_deck_offers_a_new_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Empty>())).unwrap();
    app.wait_for("This deck has no cards yet")?;
    app.wait_for("role:button[New card]")?;
    Ok(())
}

#[component]
fn SoonDue() -> impl IntoElement {
    use typr::screens::grid::Schedule;
    typr::ui::tokens::install();
    let mut soon = tiles(2);
    soon[0].schedule = Schedule::Interval(0);
    soon[1].schedule = Schedule::Interval(1);
    let memo = computed(move || soon.clone());
    view().flex_1().child(grid(
        memo,
        signal(None),
        || "This deck has no cards yet",
        || true,
        || {},
        |_| {},
        |_| {},
    ))
}

#[test]
fn a_card_due_within_a_day_does_not_read_as_zero_days() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SoonDue>())).unwrap();
    app.wait_for("Under a day")?;
    app.wait_for("1 day")?;
    assert!(!app.screen().shows("0 days"));
    Ok(())
}

#[test]
fn a_recycled_cell_shows_the_row_it_is_given() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("card 0")?;
    app.scroll("card 0", px(20000.0))?;
    // Measured tiles can exceed the initial estimate, growing scroll_end as rows are visited.
    if !app.screen().shows("card 199") {
        let anchor = app
            .screen()
            .texts()
            .into_iter()
            .find(|text| text.starts_with("card "))
            .map(str::to_owned)
            .ok_or_else(|| String::from("no card visible after scrolling"))?;
        app.scroll(&anchor, px(20000.0))?;
    }
    app.wait_for("card 199")?;
    assert!(
        !app.screen().shows("card 0"),
        "the first row is still on screen after scrolling away"
    );
    Ok(())
}

#[test]
fn the_column_count_follows_the_window_width_and_never_drops_to_none() {
    use typr::ui::tokens::grid_columns;
    assert_eq!(grid_columns(0.0), 1);
    assert_eq!(grid_columns(260.0), 1);
    assert!(grid_columns(1200.0) > grid_columns(600.0));
    assert!(grid_columns(600.0) >= grid_columns(300.0));
}

#[test]
fn columns_count_a_twelve_point_gap() {
    use typr::ui::tokens::{GRID_GAP, TILE_MIN_WIDTH, grid_columns};
    let two = 32.0 + 2.0 * TILE_MIN_WIDTH + GRID_GAP;
    assert_eq!(GRID_GAP, 12.0);
    assert_eq!(grid_columns(two), 2);
    assert_eq!(grid_columns(two - 1.0), 1);
}

#[test]
fn a_new_card_is_new_and_a_studied_card_states_its_interval() {
    use typr::screens::grid::{Schedule, schedule_of};
    let day = 86_400_000;
    assert_eq!(schedule_of(0, None, 1000), Schedule::New);
    assert_eq!(
        schedule_of(1, Some(1000 + 10 * day), 1000),
        Schedule::Interval(10)
    );
    assert_eq!(schedule_of(1, Some(500), 1000), Schedule::Due);
}

#[test]
fn a_tile_never_shows_a_hidden_answer() {
    use typr::screens::grid::first_side;
    let shown = first_side("The {{hormone}} is made by the {{pancreas}}.");
    assert!(!shown.contains("hormone"), "{shown}");
    assert!(!shown.contains("pancreas"), "{shown}");
    assert!(shown.contains("…"), "{shown}");
}

#[test]
fn the_empty_deck_shows_the_binding_that_starts_a_card() {
    let chord = typr_core::keymap::chord_of(
        typr_core::keymap::Surface::Library,
        typr_core::keymap::Command::NewCard,
    );
    assert!(chord.is_some(), "the library binds no key to a new card");
}

#[test]
fn tags_past_the_tile_width_are_counted_not_drawn() {
    use typr::ui::tokens::tags_that_fit;
    assert_eq!(tags_that_fit(10_000.0, &["a", "b", "c"]), 3);
    assert_eq!(tags_that_fit(40.0, &["verbs", "a"]), 0);
    let long = ["spanish-verbs", "irregular", "x"];
    let fit = tags_that_fit(200.0, &long);
    assert!((1..3).contains(&fit), "{fit}");
}

#[component]
fn DeleteProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let data = signal(tiles(200));
    let memo = computed(move || data.get());
    let opened = signal(String::from("none"));
    let deleted = signal(String::from("none"));
    view()
        .flex_1()
        .child(text(move || {
            format!("opened={} deleted={}", opened.get(), deleted.get())
        }))
        .child(grid(
            memo,
            signal(None),
            || "This deck has no cards yet",
            || true,
            || {},
            move |id| opened.set(id.to_string()),
            move |id| deleted.set(id.to_string()),
        ))
}

#[test]
fn pressing_delete_on_a_tile_reports_only_delete_not_open() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DeleteProbe>())).unwrap();
    app.wait_for("card 0")?;
    app.press("role:button[Delete card 0]")?;
    app.wait_for("text:/opened=none deleted=0/")?;
    app.press("role:button[card 1]")?;
    app.wait_for("text:/opened=1 deleted=0/")?;
    Ok(())
}

#[test]
fn deleting_a_recycled_tile_reports_its_current_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DeleteProbe>())).unwrap();
    app.wait_for("card 0")?;
    app.scroll("card 0", px(20000.0))?;
    if !app.screen().shows("card 199") {
        let anchor = app
            .screen()
            .texts()
            .into_iter()
            .find(|text| text.starts_with("card "))
            .map(str::to_owned)
            .ok_or_else(|| String::from("no card visible after scrolling"))?;
        app.scroll(&anchor, px(20000.0))?;
    }
    app.wait_for("card 199")?;
    app.press("role:button[Delete card 199]")?;
    app.wait_for("text:/deleted=199/")?;
    Ok(())
}
