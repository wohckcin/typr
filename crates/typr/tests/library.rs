//! The library screen: the selected deck's cards, the search over them, and pinned cards first.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::library::{
    deck_rank, empty_message, move_target, spec_for_new_view, view_of, workspace_cards,
};
use typr::scope::counts::{child_decks, review_counts};
use typr::scope::filter::{Filter, offers_new_card, spec_of};
use typr::scope::key::key_of_selection;
use typr::scope::{crumbs, title_of};
use typr_core::library::{Inbox, Selection};
use typr_core::model::{CardSummary, Deck, Snapshot, Sort, SortDir, ViewMode};

/// The cards `key` opens with in a grid: its scope's default filter, nothing narrowed.
fn cards_in(snapshot: &Snapshot, key: Option<&str>, now: i64) -> Vec<CardSummary> {
    let filter = Filter::for_scope(snapshot, key);
    workspace_cards(snapshot, key, &filter, ViewMode::Grid, now)
}

fn card(id: i64, deck: i64, preview: &str, pinned: bool, position: i64) -> CardSummary {
    let mut card = CardSummary::default();
    card.id = id;
    card.deck = deck;
    card.preview = preview.to_owned();
    card.markdown = preview.to_owned();
    card.search_text = preview.to_lowercase();
    card.pinned = pinned;
    card.position = position;
    // A new prompt, so the Inbox the app opens on holds the card.
    card.prompts = 1;
    card.unscheduled = 1;
    card
}

fn fixture() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish"), Deck::new(2, "Biology")];
    snapshot.cards = vec![
        card(10, 1, "hola", false, 0),
        card(11, 2, "cells", false, 0),
        card(12, 1, "adios", true, 1),
    ];
    snapshot
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::shell::shell(fixture(), true)
}

fn start() -> Headless {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:treeitem[All cards]").unwrap();
    app.press("role:treeitem[All cards]").unwrap();
    app
}

#[test]
fn every_live_card_is_shown_by_default() -> Result<(), String> {
    let mut app = start();
    app.wait_for("hola")?;
    assert!(app.screen().shows("cells"));
    Ok(())
}

#[test]
fn choosing_a_deck_shows_only_its_cards() -> Result<(), String> {
    let mut app = start();
    app.wait_for("cells")?;
    app.press("Biology")?;
    app.wait_for_gone("hola", std::time::Duration::from_secs(2))?;
    assert!(app.screen().shows("cells"));
    Ok(())
}

#[test]
fn search_narrows_the_grid_to_matching_cards() -> Result<(), String> {
    let mut app = start();
    app.wait_for("hola")?;
    app.type_text("text:/^Search cards/", "cells")?;
    app.wait_for_gone("hola", std::time::Duration::from_secs(2))?;
    assert!(app.screen().shows("cells"));
    Ok(())
}

#[test]
fn pinned_cards_come_first_and_archived_cards_are_not_listed() {
    let mut archived = card(13, 1, "hidden", false, 0);
    archived.archived = true;
    let mut cards = fixture().cards;
    cards.push(archived);
    let mut snapshot = Snapshot::default();
    snapshot.decks = fixture().decks;
    snapshot.cards = cards.clone();
    let order: Vec<String> = cards_in(&snapshot, Some("deck:1"), 0)
        .into_iter()
        .map(|c| c.preview)
        .collect();
    assert_eq!(order, vec!["adios", "hola"]);
}

const NOW: i64 = 1_000_000;

fn studyable(id: i64, deck: i64, due_at: Option<i64>, unscheduled: u32) -> CardSummary {
    let mut card = CardSummary::default();
    card.id = id;
    card.deck = deck;
    card.prompts = 1;
    card.unscheduled = unscheduled;
    card.due_at = due_at;
    card
}

fn deck_of(id: i64, parent: Option<i64>, archived: bool) -> Deck {
    let mut deck = Deck::new(id, format!("d{id}"));
    deck.parent = parent;
    deck.archived = archived;
    deck
}

fn ids(cards: Vec<CardSummary>) -> Vec<i64> {
    cards.into_iter().map(|card| card.id).collect()
}

fn inbox_fixture() -> Snapshot {
    let mut trashed = studyable(5, 1, Some(0), 0);
    trashed.trashed_at = Some(1);
    let mut note = studyable(6, 1, Some(0), 1);
    note.prompts = 0;
    let mut archived_card = studyable(7, 1, Some(0), 0);
    archived_card.archived = true;
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![
        deck_of(1, None, false),
        deck_of(2, None, true),
        deck_of(3, Some(2), false),
    ];
    snapshot.cards = vec![
        studyable(1, 1, Some(NOW - 1), 0), // due
        studyable(2, 1, None, 1),          // new
        studyable(3, 1, Some(NOW + 7), 0), // due next week
        studyable(4, 1, Some(NOW - 1), 1), // due and new
        trashed,
        note,
        archived_card,
        studyable(8, 2, Some(0), 0), // in an archived deck
        studyable(9, 3, Some(0), 1), // under an archived deck
    ];
    snapshot
}

#[test]
fn the_inbox_holds_due_and_new_cards_once_each() {
    let snapshot = inbox_fixture();
    assert_eq!(ids(cards_in(&snapshot, Some("inbox"), NOW)), vec![1, 2, 4]);
    assert_eq!(ids(cards_in(&snapshot, Some("inbox:due"), NOW)), vec![1, 4]);
    assert_eq!(ids(cards_in(&snapshot, Some("inbox:new"), NOW)), vec![2, 4]);
}

#[test]
fn the_inbox_leaves_out_what_is_not_studyable() {
    let snapshot = inbox_fixture();
    let shown = ids(cards_in(&snapshot, Some("inbox"), NOW));
    for gone in [5, 6, 7, 8, 9] {
        assert!(!shown.contains(&gone), "card {gone} is not studyable");
    }
}

#[test]
fn each_filter_says_why_it_is_empty() {
    assert_eq!(
        empty_message(Some("inbox:due"), ""),
        "Nothing is due. You're done for today"
    );
    assert_eq!(
        empty_message(Some("inbox:new"), ""),
        "No new cards to learn"
    );
    assert_eq!(empty_message(Some("inbox"), ""), "No cards are due or new");
    assert_eq!(
        empty_message(Some("deck:3"), ""),
        "This deck has no cards yet"
    );
    assert_eq!(empty_message(None, ""), "This deck has no cards yet");
}

#[test]
fn a_query_takes_precedence_in_the_empty_message() {
    assert_eq!(
        empty_message(Some("inbox:due"), "verb"),
        "No cards match your search"
    );
    assert!(!offers_new_card(Some("deck:3"), "verb"));
}

#[test]
fn only_the_filters_hide_the_new_card_button() {
    assert!(!offers_new_card(Some("inbox:due"), ""));
    assert!(!offers_new_card(Some("inbox:new"), ""));
    // The Inbox is where a new library opens, so it keeps the way to a first card.
    assert!(offers_new_card(Some("inbox"), ""));
    assert!(offers_new_card(Some("deck:3"), ""));
}

#[test]
fn due_today_excludes_future_cards_and_all_cards_holds_both() {
    let snapshot = inbox_fixture();
    assert_eq!(ids(cards_in(&snapshot, Some("inbox:due"), NOW)), vec![1, 4]);
    let all = ids(cards_in(&snapshot, Some("all"), NOW));
    for held in [1, 2, 3, 4] {
        assert!(all.contains(&held), "card {held} missing from {all:?}");
    }
}

#[test]
fn trashed_and_archived_deck_cards_stay_out() {
    let snapshot = inbox_fixture();
    let all = ids(cards_in(&snapshot, Some("all"), NOW));
    let due = ids(cards_in(&snapshot, Some("inbox:due"), NOW));
    for gone in [5, 8, 9] {
        assert!(!all.contains(&gone) && !due.contains(&gone), "card {gone}");
    }
    // A note has no prompts: it is in All cards only.
    assert!(all.contains(&6) && !due.contains(&6));
}

#[test]
fn a_tag_scope_includes_child_tags() {
    let mut es = studyable(1, 1, None, 0);
    es.tags = vec!["lang/es".to_owned()];
    let mut other = studyable(2, 1, None, 0);
    other.tags = vec!["math".to_owned()];
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck_of(1, None, false)];
    snapshot.cards = vec![es, other];
    assert_eq!(ids(cards_in(&snapshot, Some("tag:lang"), NOW)), vec![1]);
    assert_eq!(spec_of(&snapshot, Some("tag:lang")).unwrap().tags, ["lang"]);
}

#[test]
fn a_view_scope_uses_its_saved_spec() {
    let mut view = typr_core::model::SavedView::default();
    view.id = 7;
    view.spec.deck = Some(2);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck_of(1, None, false), deck_of(2, None, false)];
    snapshot.cards = vec![studyable(1, 1, None, 0), studyable(2, 2, None, 0)];
    snapshot.views = vec![view];
    assert_eq!(ids(cards_in(&snapshot, Some("view:7"), NOW)), vec![2]);
    assert!(spec_of(&snapshot, Some("view:8")).is_none());
    // A view that is gone lists nothing, not every card.
    assert!(cards_in(&snapshot, Some("view:8"), NOW).is_empty());
    let scoped = |key: &str, query: &str| {
        let mut filter = Filter::for_scope(&snapshot, Some(key));
        filter.query = query.to_owned();
        spec_for_new_view(&snapshot, Some(key), &filter)
    };
    assert_eq!(scoped("deck:2", "q").deck, Some(2));
    assert_eq!(scoped("view:7", "q").query, "q");
}

#[test]
fn archived_lists_archived_cards() {
    let snapshot = inbox_fixture();
    let archived = ids(cards_in(&snapshot, Some("archived"), NOW));
    assert!(archived.contains(&7), "{archived:?}");
    assert!(!archived.contains(&1));
    assert_eq!(empty_message(Some("archived"), ""), "Nothing is archived");
    assert!(!offers_new_card(Some("archived"), ""));
}

#[test]
fn a_deleted_decks_fallback_is_all_cards() {
    assert_eq!(key_of_selection(Selection::Inbox(Inbox::All)), "all");
    assert_eq!(key_of_selection(Selection::All), "all");
}

fn tree() -> Snapshot {
    let mut snapshot = Snapshot::default();
    let mut verbs = Deck::new(2, "Verbs");
    verbs.parent = Some(1);
    let mut nouns = Deck::new(3, "Nouns");
    nouns.parent = Some(1);
    let mut old = Deck::new(4, "Old");
    old.parent = Some(1);
    old.archived = true;
    snapshot.decks = vec![Deck::new(1, "Spanish"), verbs, nouns, old];
    snapshot.cards = vec![
        studyable(1, 2, Some(0), 0),
        studyable(2, 2, None, 1),
        studyable(3, 3, Some(0), 0),
        studyable(4, 4, Some(0), 0),
        studyable(5, 1, None, 0),
    ];
    snapshot
}

#[test]
fn a_new_scope_starts_unfiltered() {
    let snapshot = tree();
    let deck = Filter::for_scope(&snapshot, Some("deck:1"));
    assert_eq!(deck.query, "");
    assert_eq!((deck.sort, deck.dir), (Sort::Position, SortDir::Ascending));
    let all = Filter::for_scope(&snapshot, Some("all"));
    assert_eq!((all.sort, all.dir), (Sort::LastEdited, SortDir::Descending));
    assert!(!deck.is_default_for(&snapshot, Some("all")));
    let mut typed = deck.clone();
    typed.query = "x".into();
    assert!(!typed.is_default_for(&snapshot, Some("deck:1")));
    assert!(deck.is_default_for(&snapshot, Some("deck:1")));
}

#[test]
fn deck_search_folds_accents_and_reads_tags() {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish")];
    let mut song = card(1, 1, "Canción", false, 0);
    song.search_text = "cancion".into();
    let mut tagged = card(2, 1, "other", false, 1);
    tagged.tags = vec!["grammar".into()];
    snapshot.cards = vec![song, tagged];
    let found = |query: &str| {
        let mut filter = Filter::for_scope(&snapshot, Some("deck:1"));
        filter.query = query.into();
        ids(workspace_cards(
            &snapshot,
            Some("deck:1"),
            &filter,
            ViewMode::Grid,
            0,
        ))
    };
    assert_eq!(found("cancion"), vec![1]);
    assert_eq!(found("gram"), vec![2]);
}

fn drawn(snapshot: &Snapshot, view: ViewMode) -> Vec<i64> {
    let filter = Filter::for_scope(snapshot, Some("deck:1"));
    ids(workspace_cards(snapshot, Some("deck:1"), &filter, view, 0))
}

#[test]
fn keyboard_order_is_drawn_order() -> Result<(), String> {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish")];
    snapshot.cards = vec![
        card(1, 1, "one", false, 0),
        card(2, 1, "two", false, 1),
        card(3, 1, "three", true, 2),
    ];
    assert_eq!(drawn(&snapshot, ViewMode::Grid), vec![3, 1, 2]);
    assert_eq!(drawn(&snapshot, ViewMode::Notebook), vec![1, 2, 3]);

    // The keyboard walks the same list: Down from nothing lands on the first drawn card.
    #[component]
    fn Ordered() -> impl IntoElement {
        typr::ui::tokens::install();
        let mut snapshot = Snapshot::default();
        snapshot.decks = vec![Deck::new(1, "Spanish")];
        snapshot.cards = vec![
            card(1, 1, "one", false, 0),
            card(2, 1, "two", false, 1),
            card(3, 1, "three", true, 2),
        ];
        typr::shell::shell(snapshot, true)
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<Ordered>())).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("label:Card source")?;
    assert_eq!(app.screen().input_text("label:Card source")?, Some("three"));
    Ok(())
}

#[test]
fn crumbs_walk_the_deck_path() {
    let snapshot = tree();
    let labels = |key: &str| -> Vec<String> {
        crumbs(&snapshot, Some(key))
            .into_iter()
            .map(|c| c.label)
            .collect()
    };
    assert_eq!(labels("deck:2"), vec!["Home", "Spanish", "Verbs"]);
    assert_eq!(labels("tag:exam"), vec!["Home", "Tag: exam"]);
    assert_eq!(labels("inbox:due"), vec!["Home", "Due today"]);
    assert_eq!(labels("archived"), vec!["Home", "Archived"]);
    assert_eq!(title_of(&snapshot, Some("all")), "All cards");
    assert_eq!(crumbs(&snapshot, Some("deck:2"))[1].key.as_ref(), "deck:1");
}

#[test]
fn child_decks_list_live_children_with_counts() {
    let snapshot = tree();
    let children = child_decks(&snapshot, Some("deck:1"), NOW);
    let summary: Vec<_> = children
        .iter()
        .map(|c| (c.name.as_str(), c.cards, c.due))
        .collect();
    // Old is archived; Nouns sorts before Verbs.
    assert_eq!(summary, vec![("Nouns", 1, 1), ("Verbs", 2, 1)]);
    assert!(child_decks(&snapshot, Some("all"), NOW).is_empty());
}

#[test]
fn review_counts_follow_the_deck() {
    let snapshot = tree();
    assert_eq!(review_counts(&snapshot, Some("deck:2"), NOW, None), (1, 1));
    // The whole library: archived Old's card is in no queue.
    assert_eq!(review_counts(&snapshot, Some("all"), NOW, None), (2, 1));
}

#[test]
fn view_of_reads_the_deck_then_the_scope() {
    let mut snapshot = tree();
    snapshot.decks[0].view = ViewMode::Table;
    assert_eq!(
        view_of(&snapshot, Some("deck:1"), ViewMode::Notebook),
        ViewMode::Table
    );
    assert_eq!(
        view_of(&snapshot, Some("all"), ViewMode::Notebook),
        ViewMode::Notebook
    );
    assert_eq!(
        view_of(&snapshot, Some("deck:9"), ViewMode::Grid),
        ViewMode::Grid
    );
}
#[test]
fn deck_rank_counts_trashed_cards() {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish"), Deck::new(2, "Biology")];
    snapshot.cards = vec![
        card(1, 1, "one", false, 0),
        card(2, 1, "two", false, 1),
        card(3, 1, "three", false, 2),
        card(4, 2, "other", false, 0),
    ];
    snapshot.cards[1].trashed_at = Some(5);
    assert_eq!(
        deck_rank(&snapshot, 3),
        Some(2),
        "the trashed card still holds its place"
    );
    assert_eq!(
        deck_rank(&snapshot, 4),
        Some(0),
        "another deck counts from its own start"
    );
    assert_eq!(deck_rank(&snapshot, 99), None);
}

#[test]
fn move_target_stays_in_the_deck() {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish"), Deck::new(2, "Verbs")];
    snapshot.cards = vec![
        card(1, 1, "one", false, 0),
        card(2, 1, "two", false, 1),
        card(3, 2, "child", false, 0),
    ];
    let visible = [1, 2, 3];
    assert_eq!(move_target(&snapshot, &visible, 2, true), Some(0));
    assert_eq!(move_target(&snapshot, &visible, 1, false), Some(1));
    assert_eq!(
        move_target(&snapshot, &visible, 1, true),
        None,
        "the first card has nowhere up"
    );
    assert_eq!(
        move_target(&snapshot, &visible, 2, false),
        None,
        "a neighbour in a child deck is not this deck's place"
    );
    assert_eq!(
        move_target(&snapshot, &[], 2, true),
        None,
        "not under Deck order"
    );
    // Drawn order puts the pinned card first; the neighbour is still the one in deck order.
    snapshot.cards = vec![
        card(1, 1, "a", false, 0),
        card(2, 1, "b", false, 1),
        card(3, 1, "c", false, 2),
        card(4, 1, "d", true, 3),
    ];
    let drawn = [4, 1, 2, 3];
    assert_eq!(move_target(&snapshot, &drawn, 2, true), Some(0));
    assert_eq!(move_target(&snapshot, &drawn, 1, false), Some(1));
    assert_eq!(
        move_target(&snapshot, &drawn, 1, true),
        None,
        "a pinned card drawn above is not a neighbour"
    );
}

#[test]
fn notebook_reads_in_deck_order_pins_included() -> Result<(), String> {
    #[component]
    fn Book() -> impl IntoElement {
        typr::ui::tokens::install();
        let mut snapshot = Snapshot::default();
        let mut deck = Deck::new(1, "Spanish");
        deck.view = ViewMode::Notebook;
        snapshot.decks = vec![deck];
        snapshot.cards = vec![card(1, 1, "one", false, 0), card(2, 1, "two", true, 1)];
        typr::shell::shell(snapshot, true)
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<Book>())).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Edit] >> nth=1")?;
    assert_eq!(app.screen().count("role:button[Edit]")?, 2);
    // The pinned card does not jump ahead of the first one: the keyboard walks the drawn order.
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:one")?;
    Ok(())
}

#[test]
fn library_narrow_720x520_keeps_search_placeholder_readable() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<Probe>());
    cfg.viewport = size(px(720.0), px(520.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("text:/^Search cards/")?;
    app.wait_for("role:button[Filter & Sort]")?;

    let placeholder = app
        .screen()
        .layout("text:/^Search cards/")?
        .ok_or("missing Search cards placeholder")?;
    assert!(
        !placeholder.clipped,
        "Search cards placeholder clipped at 720x520: {:?}",
        placeholder
    );
    if let Some(keycap) = app.screen().layout("text:/^\\/$/")? {
        assert!(
            !keycap.clipped
                && keycap.bounds.origin.x.0 >= 0.0
                && keycap.bounds.origin.x.0 + keycap.bounds.size.width.0 <= 720.0,
            "Search keycap clipped at 720x520: {:?}",
            keycap
        );
    }
    let nodes = app.screen().layout_nodes();
    let placeholder_node = nodes
        .iter()
        .find(|n| n.bounds == placeholder.bounds)
        .ok_or("missing Search cards placeholder node")?;
    let search_box = nodes
        .iter()
        .find(|n| n.id == placeholder_node.parent)
        .ok_or("missing Search cards input container")?;
    let search_input = nodes
        .iter()
        .find(|n| n.id == search_box.parent)
        .ok_or("missing Search cards input root")?;
    assert!(
        search_box.bounds.size.width.0 >= 140.0 || search_input.bounds.size.width.0 >= 140.0,
        "Search cards too narrow at 720x520: box={:?}, input={:?}, text={:?}",
        search_box.bounds,
        search_input.bounds,
        placeholder.bounds
    );
    for selector in [
        "role:button[New card] >> nth=0",
        "role:button[Filter & Sort]",
        "role:button[Deck menu]",
    ] {
        let layout = app
            .screen()
            .layout(selector)?
            .ok_or_else(|| format!("missing {selector} at 720x520"))?;
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 720.0
                && layout.bounds.origin.y.0 >= 0.0
                && layout.bounds.origin.y.0 + layout.bounds.size.height.0 <= 520.0,
            "{selector} overflowed 720x520: {:?}",
            layout.bounds
        );
    }
    Ok(())
}
