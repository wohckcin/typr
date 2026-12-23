//! The trash screen: trashed cards newest first, Restore, and Empty trash behind a confirmation.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::trash::{format_trashed_at, trash_rows, trash_with_dialog};
use typr_core::model::{CardSummary, Deck, Snapshot};

fn trashed(id: i64, preview: &str, at: i64) -> CardSummary {
    let mut card = CardSummary::default();
    card.id = id;
    card.deck = 1;
    card.preview = preview.into();
    card.trashed_at = Some(at);
    card
}

fn snapshot(cards: Vec<CardSummary>) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Flashcards")];
    snapshot.cards = cards;
    snapshot
}

#[test]
fn rows_are_newest_first_and_name_their_deck() {
    let mut live = CardSummary::default();
    live.id = 3;
    live.deck = 1;
    let rows = trash_rows(&snapshot(vec![
        trashed(1, "A", 10),
        trashed(2, "B", 20),
        live,
    ]));
    let previews: Vec<&str> = rows.iter().map(|r| r.preview.as_str()).collect();
    assert_eq!(previews, ["B", "A"], "a live card is not in the trash");
    assert!(rows.iter().all(|r| r.deck == "Flashcards"));
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let shown = signal(snapshot(vec![trashed(1, "A", 10), trashed(2, "B", 20)]));
    let log = signal(String::new());
    view()
        .flex_1()
        .child(trash_with_dialog(
            shown,
            signal(false),
            || {},
            move |id| {
                log.update(|l| l.push_str(&format!("restored {id};")));
                shown.update(|s| s.cards.retain(|c| c.id != id));
            },
            move || {
                log.update(|l| l.push_str("emptied;"));
                shown.update(|s| s.cards.clear());
            },
        ))
        .child(text(move || format!("log={}", log.get())))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn restore_takes_a_card_out_of_the_list() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:B")?;
    app.press("role:button[Restore] >> nth=0")?;
    app.wait_for("text:/restored 2;/")?;
    app.wait_for_gone("text:B", std::time::Duration::from_secs(2))?;
    assert!(app.screen().shows("A"));
    Ok(())
}

#[test]
fn emptying_asks_first_and_cancel_keeps_the_cards() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:A")?;
    app.press("Empty trash")?;
    app.wait_for("text:/Destroy 2 cards\\?/")?;
    app.press("Cancel")?;
    app.wait_for("Empty trash")?;
    assert_eq!(app.screen().count("text:/emptied;/")?, 0);
    assert!(app.screen().shows("A") && app.screen().shows("B"));
    Ok(())
}

#[test]
fn confirming_empties_the_trash_and_says_so() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:A")?;
    app.press("Empty trash")?;
    app.press("role:button[Destroy]")?;
    app.wait_for("text:/emptied;/")?;
    app.wait_for("Trash is empty")?;
    app.wait_for("Deleted cards stay here until you empty the trash")?;
    assert!(!app.screen().shows("Empty trash"));
    Ok(())
}

#[test]
fn format_trashed_at_prefixes_deleted_or_falls_back() {
    let formatted = format_trashed_at(1_700_000_000_000);
    assert!(
        formatted.starts_with("Deleted 2023-11-1"),
        "expected Deleted YYYY-MM-DD HH:MM, got {formatted}"
    );
    assert_eq!(format_trashed_at(1_000_000_000_000_000_000), "Deleted");
}

#[test]
fn trash_renders_mochi_header_record_rows_deck_badge_and_deleted_timestamp() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<Probe>());
    config.viewport = Size::new(px(1200.0), px(800.0));
    let mut app = Headless::start(config).unwrap();

    app.wait_for("text:Trash")?;
    app.wait_for("id:trash-content")?;
    let content = app
        .screen()
        .layout("id:trash-content")?
        .ok_or("missing id:trash-content")?;
    assert!(
        content.bounds.size.width.0 > 0.0
            && content.bounds.size.width.0 <= typr::ui::tokens::reading_max_width().0,
        "trash-content width {:?} exceeds reading_max_width",
        content.bounds.size.width
    );

    app.wait_for("id:record-row >> nth=0")?;
    app.wait_for("id:record-row >> nth=1")?;
    app.wait_for("text:Flashcards")?;
    app.wait_for("text:/^Deleted /")?;
    app.wait_for("role:button[Empty trash]")?;
    Ok(())
}

#[test]
fn empty_trash_opens_modal_dialog_and_escape_cancels_without_emptying() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:A")?;
    app.press("role:button[Empty trash]")?;
    app.wait_for("id:dialog-backdrop")?;
    app.wait_for("text:Destroy 2 cards? This cannot be undone.")?;
    app.back()?;
    app.wait_for_gone(
        "text:/Destroy 2 cards\\?/",
        std::time::Duration::from_secs(2),
    )?;
    assert_eq!(app.screen().count("text:/emptied;/")?, 0);
    assert!(app.screen().shows("A") && app.screen().shows("B"));
    Ok(())
}

#[component]
fn DialogProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let shown = signal(snapshot(vec![trashed(1, "Solo", 10)]));
    let confirming = signal(false);
    let log = signal(String::new());
    view()
        .flex_1()
        .child(trash_with_dialog(
            shown,
            confirming,
            move || log.update(|l| l.push_str("cancelled;")),
            move |id| shown.update(|s| s.cards.retain(|c| c.id != id)),
            move || shown.update(|s| s.cards.clear()),
        ))
        .child(text(move || format!("log={}", log.get())))
}

#[test]
fn trash_with_dialog_uses_singular_copy_and_invokes_on_cancel_dialog_on_escape()
-> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DialogProbe>())).unwrap();
    app.wait_for("text:Solo")?;
    app.press("role:button[Empty trash]")?;
    app.wait_for("text:Destroy 1 card? This cannot be undone.")?;
    app.back()?;
    app.wait_for("text:/cancelled;/")?;
    assert!(app.screen().shows("Solo"));
    Ok(())
}

#[test]
fn empty_trash_shares_content_spine_with_heading() -> Result<(), String> {
    #[component]
    fn EmptyProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let shown = signal(snapshot(vec![]));
        view().flex_1().child(trash_with_dialog(
            shown,
            signal(false),
            || {},
            |_| {},
            || {},
        ))
    }

    let mut config = EngineConfig::new(Root::of::<EmptyProbe>());
    config.viewport = Size::new(px(1200.0), px(800.0));
    let mut app = Headless::start(config).unwrap();

    app.wait_for("text:Trash")?;
    app.wait_for("text:Trash is empty")?;
    app.wait_for("text:Deleted cards stay here until you empty the trash")?;

    let heading = app
        .screen()
        .layout("text:Trash")?
        .ok_or("missing Trash heading")?;
    let empty_msg = app
        .screen()
        .layout("text:Trash is empty")?
        .ok_or("missing Trash is empty")?;
    let empty_sub = app
        .screen()
        .layout("text:Deleted cards stay here until you empty the trash")?
        .ok_or("missing Trash empty subtitle")?;

    assert!(
        (empty_msg.bounds.origin.x.0 - heading.bounds.origin.x.0).abs() < 1.0,
        "Trash empty message x ({}) must align with Trash heading x ({})",
        empty_msg.bounds.origin.x.0,
        heading.bounds.origin.x.0
    );
    assert!(
        (empty_sub.bounds.origin.x.0 - heading.bounds.origin.x.0).abs() < 1.0,
        "Trash empty subtitle x ({}) must align with Trash heading x ({})",
        empty_sub.bounds.origin.x.0,
        heading.bounds.origin.x.0
    );
    assert!(
        empty_msg.bounds.origin.y.0
            >= heading.bounds.origin.y.0 + heading.bounds.size.height.0 + 32.0,
        "Trash empty message should settle vertically below header: heading={:?}, empty={:?}",
        heading.bounds,
        empty_msg.bounds
    );
    Ok(())
}
