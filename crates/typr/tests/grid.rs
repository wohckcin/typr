//! The card grid: tiles show their first side and hidden sides, an empty deck offers a card, and a
//! long deck scrolls to rows that show their own cards, not the ones the cells held before.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::grid::{Tile, grid};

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
        signal(Default::default()),
        || 300.0,
        || {},
        || true,
        |_| {},
        |_| {},
        |_, _| {},
        |_, _| {},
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

#[component]
fn SoonDue() -> impl IntoElement {
    use typr::pages::grid::Schedule;
    typr::ui::tokens::install();
    let mut soon = tiles(2);
    soon[0].schedule = Schedule::Interval(0);
    soon[1].schedule = Schedule::Interval(1);
    let memo = computed(move || soon.clone());
    view().flex_1().child(grid(
        memo,
        signal(None),
        signal(Default::default()),
        || 300.0,
        || {},
        || true,
        |_| {},
        |_| {},
        |_, _| {},
        |_, _| {},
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
    scroll_to_the_last_card(&mut app)?;
    // A cell kept off screen is clipped; only a row that is drawn counts as still showing.
    let still_drawn = app
        .screen()
        .layout("text:card 0")?
        .is_some_and(|layout| !layout.clipped);
    assert!(
        !still_drawn,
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
    use typr::pages::grid::{Schedule, schedule_of};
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
    use typr::pages::grid::first_side;
    let shown = first_side("The {{hormone}} is made by the {{pancreas}}.");
    assert!(!shown.contains("hormone"), "{shown}");
    assert!(!shown.contains("pancreas"), "{shown}");
    assert!(shown.contains("…"), "{shown}");
}

#[test]
fn the_empty_deck_shows_the_binding_that_starts_a_card() {
    let chord = typr::keymap::chord_of(
        typr::keymap::Surface::Library,
        typr::keymap::Command::NewCard,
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
            signal(Default::default()),
            || 300.0,
            || {},
            || true,
            move |id| opened.set(id.to_string()),
            move |id| deleted.set(id.to_string()),
            |_, _| {},
            |_, _| {},
        ))
}

#[test]
fn pressing_delete_on_a_tile_reports_only_delete_not_open() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DeleteProbe>())).unwrap();
    app.wait_for("card 0")?;
    app.press("role:button[Trash card 0]")?;
    app.wait_for("text:/opened=none deleted=0/")?;
    app.press("role:button[card 1]")?;
    app.wait_for("text:/opened=1 deleted=0/")?;
    Ok(())
}

#[test]
fn deleting_a_recycled_tile_reports_its_current_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DeleteProbe>())).unwrap();
    app.wait_for("card 0")?;
    scroll_to_the_last_card(&mut app)?;
    app.press("role:button[Trash card 199]")?;
    app.wait_for("text:/deleted=199/")?;
    Ok(())
}
#[component]
fn Actions() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut two_way = Tile::new(0, "both");
    two_way.both_ways = true;
    let data = signal(vec![two_way, Tile::new(1, "one way")]);
    let memo = computed(move || data.get());
    let news = signal(0_u32);
    let said = signal(String::from("none"));
    view()
        .flex_1()
        .child(text(move || {
            format!("news={} said={}", news.get(), said.get())
        }))
        .child(grid(
            memo,
            signal(None),
            signal(Default::default()),
            || 300.0,
            move || news.update(|n| *n += 1),
            || true,
            |_| {},
            |_| {},
            move |id, pinned| said.set(format!("pin {id} {pinned}")),
            move |id, reverse| said.set(format!("reverse {id} {reverse:?}")),
        ))
}

#[test]
fn the_dashed_tile_creates_a_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Actions>())).unwrap();
    app.wait_for("text:/news=0/")?;
    app.press("role:button[New card]")?;
    app.wait_for("text:/news=1/")?;
    Ok(())
}

#[test]
fn a_two_way_card_says_so_and_toggles() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Actions>())).unwrap();
    app.wait_for("both")?;
    app.wait_for("id:tile-both-ways")?;
    // Only the card that asks both ways carries the indicator.
    assert_eq!(app.screen().count("id:tile-both-ways")?, 1);
    app.press("Ask both ways >> nth=0")?;
    app.wait_for("text:/reverse 0 Some\\(false\\)/")?;
    Ok(())
}

#[component]
fn PinnedTileProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut tile = Tile::new(1, "Pinned card");
    tile.pinned = true;
    let memo = computed(move || vec![tile.clone()]);
    view().w(px(320.0)).flex_1().child(grid(
        memo,
        signal(None),
        signal(Default::default()),
        || 320.0,
        || {},
        || false,
        |_| {},
        |_| {},
        |_, _| {},
        |_, _| {},
    ))
}

#[test]
fn pinned_badge_hugs_its_label_instead_of_stretching_across_tile() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<PinnedTileProbe>());
    config.viewport = size(px(360.0), px(400.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("text:Pinned")?;
    let card_w = app
        .screen()
        .layout("role:button[Pinned card]")?
        .ok_or("missing Pinned card button")?
        .bounds
        .size
        .width
        .0;
    let badge_w = app
        .screen()
        .layout("text:Pinned")?
        .ok_or("missing Pinned badge")?
        .bounds
        .size
        .width
        .0;
    assert!(
        badge_w < card_w * 0.5,
        "Pinned badge width {badge_w}pt stretched across card width {card_w}pt"
    );
    Ok(())
}

#[test]
fn a_tile_pins_and_unpins_itself() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Actions>())).unwrap();
    app.wait_for("one way")?;
    app.press("role:button[Pin one way]")?;
    app.wait_for("text:/pin 1 true/")?;
    Ok(())
}
/// Measured tiles are taller than the estimate, so each scroll reveals more of the list than the
/// last: keep scrolling from the lowest card on screen until the last card shows.
fn scroll_to_the_last_card(app: &mut Headless) -> Result<(), String> {
    app.scroll("card 0", px(20000.0))?;
    for _ in 0..8 {
        if app.screen().shows("card 199") {
            break;
        }
        let anchor = app
            .screen()
            .texts()
            .into_iter()
            .rfind(|text| text.starts_with("card "))
            .map(str::to_owned)
            .ok_or_else(|| String::from("no card visible after scrolling"))?;
        app.scroll(&anchor, px(20000.0))?;
    }
    app.wait_for("card 199")
}

#[test]
fn hovering_the_tile_body_reveals_its_quick_actions() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<Actions>());
    config.environment.os = nsh_core::platform::Os::Web;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("one way")?;
    let opacity = |app: &Headless| -> Result<f32, String> {
        let style = app.screen().view_style("role:button[Pin one way]")?;
        Ok(style.map_or(1.0, |s| s.effective_opacity))
    };
    assert_eq!(opacity(&app)?, 0.0, "the actions are hidden at rest");
    // The preview text is the tile's body, not the actions row.
    app.hover("text:one way")?;
    for _ in 0..40 {
        if opacity(&app)? > 0.9 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("hovering the tile body did not reveal its actions".into())
}
