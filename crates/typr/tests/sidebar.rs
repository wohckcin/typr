//! The NSH sidebar: sections in order, the rows the user can press, counts, folds, row menus,
//! naming and the library state, driven through the screen.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::components::sidebar::{Action, Group, Item, Sidebar, sidebar};

fn item(key: &'static str, label: &'static str, group: Group) -> Item {
    Item::new(key, label, group)
}

fn fixture() -> Vec<Item> {
    let mut spanish = item("deck:1", "Spanish", Group::Decks);
    spanish.due = 1;
    spanish.has_children = true;
    let mut verbs = item("deck:2", "Verbs", Group::Decks);
    verbs.parent = Some("deck:1".into());
    let biology = item("deck:3", "Biology", Group::Decks);
    vec![
        item("home", "Home", Group::Navigation),
        item("inbox:due", "Due today", Group::Navigation),
        item("all", "All cards", Group::Navigation),
        spanish,
        verbs,
        biology,
        item("tag:lang", "lang", Group::Tags),
        item("archived", "Archived", Group::Utilities),
        item("settings", "Settings", Group::Utilities),
        item("trash", "Trash", Group::Utilities),
    ]
}

fn with_a_view() -> Vec<Item> {
    let mut items = fixture();
    items.insert(7, item("view:7", "Weekly", Group::Views));
    items
}

/// The column over `fixture()`, the last action it reported and the row in force as text.
fn selected_text(state: Sidebar) -> String {
    state
        .selected_key()
        .map_or_else(|| "none".to_owned(), |key| key.to_string())
}

fn probe(open: bool) -> impl IntoElement {
    typr::ui::tokens::install();
    let state = Sidebar::new(fixture(), open);
    let last = signal(String::from("none"));
    view()
        .flex_row()
        .h_full()
        .child(
            view()
                .w(typr::ui::tokens::sidebar_width())
                .h_full()
                .child(sidebar(state, move |action: &Action| {
                    last.set(format!("{action:?}"));
                    if let Action::Select(key) = action {
                        state.select(key);
                    }
                })),
        )
        .child(text(move || format!("selected={}", selected_text(state))))
        .child(text(move || format!("last={}", last.get())))
        .child(
            typr::ui::button::button()
                .variant(typr::ui::button::Variant::Ghost)
                .label("Refresh")
                .on_press(move || state.refresh(fixture())),
        )
        .child(
            typr::ui::button::button()
                .variant(typr::ui::button::Variant::Ghost)
                .label("Forget")
                .on_press(move || last.set(String::from("none"))),
        )
}

#[component]
fn Closed() -> impl IntoElement {
    probe(false)
}

#[component]
fn OpenColumn() -> impl IntoElement {
    probe(true)
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Closed>())).unwrap()
}

fn open() -> Headless {
    let mut app = Headless::start(EngineConfig::new(Root::of::<OpenColumn>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size()).unwrap();
    app
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().iter().map(|t| t.to_string()).collect()
}

fn last(app: &Headless) -> String {
    texts(app)
        .into_iter()
        .find(|t| t.starts_with("last="))
        .unwrap_or_default()
}

const GONE: Duration = Duration::from_secs(2);

#[test]
fn the_column_reads_top_to_bottom() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:button[Trash]")?;
    let texts = texts(&app);
    let order = [
        "Jump to…",
        "Home",
        "Due today",
        "All cards",
        "Decks",
        "Tags",
        "Views",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|label| texts.iter().position(|t| t == label).unwrap_or(usize::MAX))
        .collect();
    assert!(at.iter().all(|i| *i != usize::MAX), "{texts:?}");
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{texts:?}");
    let views_y = app
        .screen()
        .layout("text:Views")?
        .ok_or("missing layout for text:Views")?
        .bounds
        .origin
        .y
        .0;
    let settings = app
        .screen()
        .layout("role:button[Settings]")?
        .ok_or("missing layout for role:button[Settings]")?
        .bounds;
    let archived = app
        .screen()
        .layout("role:button[Archived]")?
        .ok_or("missing layout for role:button[Archived]")?
        .bounds;
    let trash = app
        .screen()
        .layout("role:button[Trash]")?
        .ok_or("missing layout for role:button[Trash]")?
        .bounds;
    assert!(settings.origin.y.0 > views_y, "footer must sit below Views");
    assert!((settings.origin.y.0 - archived.origin.y.0).abs() < 0.5);
    assert!((settings.origin.y.0 - trash.origin.y.0).abs() < 0.5);
    Ok(())
}

#[test]
fn a_column_without_tags_draws_no_tags_heading() -> Result<(), String> {
    #[component]
    fn NoTags() -> impl IntoElement {
        typr::ui::tokens::install();
        let items = fixture()
            .into_iter()
            .filter(|i| i.group != Group::Tags)
            .collect();
        sidebar(Sidebar::new(items, true), |_: &Action| {})
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<NoTags>())).unwrap();
    app.wait_for("Views")?;
    assert!(app.screen().shows("Decks") && !app.screen().shows("Tags"));
    Ok(())
}

#[test]
fn empty_views_section_shows_heading_and_action_without_zero() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:button[New view]")?;
    assert!(app.screen().shows("Views") && !app.screen().shows("0"));
    assert!(app.screen().shows("No saved views"));
    app.press("role:button[New view]")?;
    app.wait_for_gone("No saved views", GONE)?;
    Ok(())
}

#[test]
fn the_trigger_shows_the_palette_chord_and_opens_jump_to() -> Result<(), String> {
    let mut app = open();
    app.wait_for("⌘K")?;
    app.press("Jump to…")?;
    app.wait_for("text:last=OpenJumpTo")?;
    Ok(())
}

#[test]
fn pressing_a_row_selects_it() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Biology")?;
    app.press("Biology")?;
    app.wait_for("text:selected=deck:3")?;
    app.wait_for("text:last=Select(\"deck:3\")")?;
    Ok(())
}

#[test]
fn pressing_home_selects_it() -> Result<(), String> {
    let mut app = open();
    app.wait_for("text:selected=home")?;
    app.press("Biology")?;
    app.wait_for("text:selected=deck:3")?;
    app.press("role:treeitem[Home]")?;
    app.wait_for("text:selected=home")?;
    // Nothing folds or hides: Home is a row among the navigation rows.
    assert!(app.screen().shows("Due today") && app.screen().shows("All cards"));
    Ok(())
}

#[test]
fn a_deck_count_is_a_badge_not_part_of_its_name() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:treeitem[Spanish]")?;
    app.wait_for("1")?;
    Ok(())
}

#[test]
fn folding_a_deck_hides_its_children_and_keeps_its_count() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Verbs")?;
    app.press("role:treeitem[Spanish]")?;
    app.press_key("left")?;
    app.wait_for_gone("Verbs", GONE)?;
    assert!(app.screen().shows("Spanish") && app.screen().shows("1"));
    Ok(())
}

#[test]
fn a_fold_survives_a_refresh() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Verbs")?;
    app.press("role:treeitem[Spanish]")?;
    app.press_key("left")?;
    app.wait_for_gone("Verbs", GONE)?;
    app.press("Refresh")?;
    app.wait_for("Spanish")?;
    assert!(!app.screen().shows("Verbs"));
    Ok(())
}

#[test]
fn a_deck_folds_on_its_own_press_and_selects_itself() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Verbs")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for_gone("Verbs", GONE)?;
    app.wait_for("text:selected=deck:1")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("Verbs")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("text:selected=deck:3")?;
    Ok(())
}

#[test]
fn the_deck_rows_are_a_tree() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:treeitem[Spanish]")?;
    app.wait_for("role:treeitem[Biology]")?;
    let texts = texts(&app);
    let at = |label: &str| texts.iter().position(|t| t == label).unwrap_or(usize::MAX);
    assert!(at("Spanish") < at("Verbs"), "{texts:?}");
    assert!(at("Verbs") < at("Biology"), "{texts:?}");
    Ok(())
}

#[test]
fn folding_the_decks_section_hides_its_rows_and_survives_a_refresh() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Biology")?;
    let decks_open = app
        .screen()
        .view_style("id:section-chevron:Decks")?
        .ok_or("missing Decks chevron style")?;
    assert_eq!(decks_open.effective_opacity, 0.0);
    app.press("role:button[Decks]")?;
    app.wait_for_gone("Biology", GONE)?;
    assert!(app.screen().shows("Decks") && app.screen().shows("Tags"));
    let decks_closed = app
        .screen()
        .view_style("id:section-chevron:Decks")?
        .ok_or("missing collapsed Decks chevron style")?;
    assert_eq!(decks_closed.effective_opacity, 1.0);
    let tags_open = app
        .screen()
        .view_style("id:section-chevron:Tags")?
        .ok_or("missing Tags chevron style")?;
    assert_eq!(tags_open.effective_opacity, 0.0);
    app.press("Refresh")?;
    app.wait_for("role:button[Archived]")?;
    assert!(!app.screen().shows("Biology"));
    app.press("role:button[Decks]")?;
    app.wait_for("Biology")?;
    Ok(())
}

#[test]
fn a_closed_library_is_stated_below_the_trash_row() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Library closed")?;
    let trash_y = app
        .screen()
        .layout("role:button[Trash]")?
        .ok_or("missing Trash button")?
        .bounds
        .origin
        .y
        .0;
    let bio_y = app
        .screen()
        .layout("text:Biology")?
        .ok_or("missing Biology row")?
        .bounds
        .origin
        .y
        .0;
    let closed_y = app
        .screen()
        .layout("text:Library closed")?
        .ok_or("missing Library closed row")?
        .bounds
        .origin
        .y
        .0;
    assert!(trash_y < closed_y, "trash_y={trash_y} closed_y={closed_y}");
    assert!(bio_y < closed_y, "bio_y={bio_y} closed_y={closed_y}");
    Ok(())
}

#[test]
fn only_a_closed_library_draws_the_state_row() -> Result<(), String> {
    let mut open = open();
    open.wait_for("Settings")?;
    assert!(!open.screen().shows("Library closed"));
    assert_eq!(open.screen().count("id:library-dot")?, 0);
    let mut closed = start();
    closed.wait_for("Library closed")?;
    let dot = closed
        .screen()
        .view_style("id:library-dot")?
        .expect("the dot is drawn");
    assert!(dot.background_color.is_some(), "the closed dot has no fill");
    Ok(())
}

#[test]
fn the_footer_utilities_report_selections() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:button[Settings]")?;
    app.press("role:button[Settings]")?;
    app.wait_for("text:last=Select(\"settings\")")?;
    app.press("role:button[Archived]")?;
    app.wait_for("text:last=Select(\"archived\")")?;
    app.press("role:button[Trash]")?;
    app.wait_for("text:last=Select(\"trash\")")?;
    Ok(())
}

/// Empties the field a rename starts with, which holds the old name, by backspacing over it.
fn clear(app: &mut Headless, selector: &str, old: &str) -> Result<(), String> {
    app.type_text(selector, "")?;
    for _ in old.chars() {
        app.press_key("backspace")?;
    }
    Ok(())
}

fn select_spanish(app: &mut Headless) -> Result<(), String> {
    app.wait_for("role:treeitem[Spanish]")?;
    // A folder folds on its own press, so a second press opens it again, still selected.
    app.press("role:treeitem[Spanish]")?;
    app.wait_for_gone("Verbs", GONE)?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("Verbs")?;
    app.wait_for("text:selected=deck:1")?;
    app.wait_for("Deck actions")?;
    Ok(())
}

#[test]
fn only_the_selected_deck_offers_actions() -> Result<(), String> {
    let mut app = open();
    app.wait_for("Biology")?;
    assert_eq!(app.screen().count("role:button[Deck actions]")?, 0);
    select_spanish(&mut app)?;
    assert_eq!(app.screen().count("role:button[Deck actions]")?, 1);
    Ok(())
}

#[test]
fn the_selected_deck_offers_rename_sub_deck_archive_and_delete() -> Result<(), String> {
    let mut app = open();
    select_spanish(&mut app)?;
    app.press("Deck actions")?;
    app.press("Rename")?;
    assert_eq!(app.screen().input_text("text:Spanish")?, Some("Spanish"));
    clear(&mut app, "text:Spanish", "Spanish")?;
    app.type_text("text:New name", "Español")?;
    app.press_key("enter")?;
    app.wait_for("text:/^last=RenameDeck/")?;
    assert_eq!(last(&app), "last=RenameDeck { id: 1, name: \"Español\" }");
    Ok(())
}

#[test]
fn a_sub_deck_is_named_under_the_selected_deck() -> Result<(), String> {
    let mut app = open();
    select_spanish(&mut app)?;
    app.press("Deck actions")?;
    app.press("New sub-deck")?;
    app.wait_for("text:Sub-deck name")?;
    app.type_text("text:Sub-deck name", " Verbs2 ")?;
    app.press_key("enter")?;
    app.wait_for("text:/^last=CreateDeck/")?;
    assert_eq!(
        last(&app),
        "last=CreateDeck { parent: Some(1), name: \"Verbs2\" }"
    );
    app.wait_for_gone("text:Sub-deck name", GONE)?;
    Ok(())
}

#[test]
fn archive_and_delete_report_the_selected_deck() -> Result<(), String> {
    let mut app = open();
    select_spanish(&mut app)?;
    app.press("Deck actions")?;
    app.press("Archive")?;
    app.wait_for("text:last=ArchiveDeck(1)")?;
    app.press("Deck actions")?;
    app.press("Delete")?;
    app.wait_for("text:last=DeleteDeck(1)")?;
    Ok(())
}

#[test]
fn a_new_deck_is_named_in_a_field_below_the_decks() -> Result<(), String> {
    let mut app = open();
    app.wait_for("role:button[New deck]")?;
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", " Maths ")?;
    app.press_key("enter")?;
    app.wait_for("text:last=CreateDeck { parent: None, name: \"Maths\" }")?;
    app.wait_for_gone("text:Deck name", GONE)?;
    // A blank name reports nothing and closes the field.
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", "  ")?;
    app.press_key("enter")?;
    app.wait_for_gone("text:Deck name", GONE)?;
    assert_eq!(
        last(&app),
        "last=CreateDeck { parent: None, name: \"Maths\" }"
    );
    Ok(())
}

#[test]
fn opening_deck_actions_does_not_fold_or_reselect() -> Result<(), String> {
    let mut app = open();
    select_spanish(&mut app)?;
    app.wait_for("Verbs")?;
    // Forget the Select that choosing the deck reported, so a second one would show.
    app.press("Forget")?;
    app.wait_for("text:last=none")?;
    app.press("Deck actions")?;
    app.wait_for("Rename")?;
    assert!(
        app.screen().shows("Verbs"),
        "pressing the menu folded the deck"
    );
    assert!(app.screen().shows("selected=deck:1"));
    assert_eq!(
        last(&app),
        "last=none",
        "pressing the menu reported an action"
    );
    Ok(())
}

#[test]
fn a_refresh_keeps_the_rename_field() -> Result<(), String> {
    let mut app = open();
    select_spanish(&mut app)?;
    app.press("Deck actions")?;
    app.press("Rename")?;
    clear(&mut app, "text:Spanish", "Spanish")?;
    app.type_text("text:New name", "Esp")?;
    app.press("Refresh")?;
    app.wait_for("Refresh")?;
    assert_eq!(app.screen().input_text("text:Esp")?, Some("Esp"));
    assert_eq!(
        app.screen().count("text:Spanish")?,
        1,
        "only the row, no second field"
    );
    Ok(())
}

#[component]
fn Views() -> impl IntoElement {
    typr::ui::tokens::install();
    let state = Sidebar::new(with_a_view(), true);
    let last = signal(String::from("none"));
    view()
        .flex_row()
        .h_full()
        .child(
            view()
                .w(typr::ui::tokens::sidebar_width())
                .h_full()
                .child(sidebar(state, move |action: &Action| {
                    last.set(format!("{action:?}"));
                    if let Action::Select(key) = action {
                        state.select(key);
                    }
                })),
        )
        .child(text(move || format!("last={}", last.get())))
}

#[test]
fn a_view_is_named_created_renamed_and_deleted() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Views>())).unwrap();
    app.set_viewport(typr::ui::tokens::window_size()).unwrap();
    app.wait_for("role:treeitem[Weekly]")?;
    assert!(
        !app.screen().shows("New view"),
        "a row for a non-empty list"
    );
    app.press("role:button[New view]")?;
    app.type_text("text:View name", "Daily")?;
    app.press_key("enter")?;
    app.wait_for("text:last=CreateView(\"Daily\")")?;
    app.press("role:treeitem[Weekly]")?;
    app.press("View actions")?;
    app.press("Rename")?;
    clear(&mut app, "text:Weekly", "Weekly")?;
    app.type_text("text:New name", "Weekly!")?;
    app.press_key("enter")?;
    app.wait_for("text:last=RenameView { id: 7, name: \"Weekly!\" }")?;
    app.press("View actions")?;
    app.press("Delete")?;
    app.wait_for("text:last=DeleteView(7)")?;
    Ok(())
}

// ---- the reference layout, driven from a real snapshot ----

use typr_core::model::{CardSummary, Deck, Snapshot};

const NOW: i64 = 1_000_000;

fn deck(id: i64, name: &str) -> Deck {
    Deck::new(id, name)
}

fn snapshot_with(cards: Vec<CardSummary>) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, "Flashcards"), deck(2, "Notes")];
    snapshot.cards = cards;
    snapshot
}

fn labels(items: &[Item]) -> Vec<String> {
    items.iter().map(|item| item.label.to_string()).collect()
}

#[test]
fn a_new_library_reads_as_the_reference_layout() {
    let snapshot = snapshot_with(Vec::new());
    let due = typr::components::sidebar::due_counts(&snapshot, NOW);
    let items = typr::components::sidebar::items_from(&snapshot, &due, NOW);
    assert_eq!(
        labels(&items),
        [
            "Home",
            "Due today",
            "All cards",
            "Flashcards",
            "Notes",
            "Archived",
            "Settings",
            "Trash"
        ]
    );
    assert!(
        items.iter().all(|item| item.icon.is_some()),
        "every row has a glyph"
    );
    assert!(
        items
            .iter()
            .all(|item| item.parent.is_none() && !item.disabled),
        "every row is a top-level row that works"
    );
}

#[test]
fn the_due_today_row_counts_due_cards() {
    let card = |id, due_at, unscheduled| {
        let mut card = CardSummary::default();
        card.id = id;
        card.deck = 1;
        card.prompts = 1;
        card.unscheduled = unscheduled;
        card.due_at = due_at;
        card
    };
    // Two due, three new, none both.
    let snapshot = snapshot_with(vec![
        card(1, Some(NOW - 1), 0),
        card(2, Some(NOW - 1), 0),
        card(3, None, 1),
        card(4, None, 1),
        card(5, None, 1),
    ]);
    let due = typr::components::sidebar::due_counts(&snapshot, NOW);
    let items = typr::components::sidebar::items_from(&snapshot, &due, NOW);
    let count = |label: &str| items.iter().find(|i| i.label == label).unwrap().due;
    assert_eq!(count("Due today"), 2);
    assert!(
        !items
            .iter()
            .any(|i| i.key == "inbox" || i.key == "inbox:new")
    );

    let quiet =
        typr::components::sidebar::items_from(&snapshot_with(Vec::new()), &Default::default(), NOW);
    assert!(
        quiet
            .iter()
            .filter(|i| i.group == Group::Navigation)
            .all(|i| i.due == 0)
    );
}

fn tagged(id: i64, tag: &str) -> CardSummary {
    let mut card = CardSummary::default();
    card.id = id;
    card.deck = 1;
    card.tags = vec![tag.to_owned()];
    card
}

fn rows_of(snapshot: &Snapshot) -> Vec<Item> {
    let due = typr::components::sidebar::due_counts(snapshot, NOW);
    typr::components::sidebar::items_from(snapshot, &due, NOW)
}

#[test]
fn tags_nest_by_path_and_count_their_cards() {
    let snapshot = snapshot_with(vec![
        tagged(1, "lang/es"),
        tagged(2, "lang/es"),
        tagged(3, "lang/fr"),
    ]);
    let items = rows_of(&snapshot);
    let row = |key: &str| items.iter().find(|i| i.key == key).unwrap();
    let lang = row("tag:lang");
    assert_eq!(
        (lang.due, lang.has_children, lang.group),
        (3, true, Group::Tags)
    );
    let es = row("tag:lang/es");
    assert_eq!((es.label.as_str(), es.due), ("es", 2));
    assert_eq!(es.parent.as_deref(), Some("tag:lang"));
    assert_eq!(row("tag:lang/fr").due, 1);
}

#[test]
fn saved_views_are_rows() {
    let mut view = typr_core::model::SavedView::default();
    view.id = 7;
    view.name = "Verbs".to_owned();
    let mut snapshot = snapshot_with(Vec::new());
    snapshot.views = vec![view];
    let items = rows_of(&snapshot);
    let row = items.iter().find(|i| i.key == "view:7").unwrap();
    assert_eq!((row.label.as_str(), row.group), ("Verbs", Group::Views));
}

#[component]
fn Layout() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut card = CardSummary::default();
    card.id = 1;
    card.deck = 1;
    card.prompts = 1;
    card.unscheduled = 1;
    let snapshot = snapshot_with(vec![card]);
    let due = typr::components::sidebar::due_counts(&snapshot, NOW);
    let items = typr::components::sidebar::items_from(&snapshot, &due, NOW);
    let state = Sidebar::new(items, true);
    view()
        .flex_row()
        .child(view().w(typr::ui::tokens::sidebar_width()).child(sidebar(
            state,
            move |action: &Action| {
                if let Action::Select(key) = action {
                    state.select(key);
                }
            },
        )))
        .child(text(move || format!("selected={}", selected_text(state))))
}

fn open_layout() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Layout>())).unwrap()
}

#[test]
fn a_real_library_opens_on_home_and_a_deck_press_selects_it() -> Result<(), String> {
    let mut app = open_layout();
    app.wait_for("text:selected=home")?;
    app.press("Notes")?;
    app.wait_for("text:selected=deck:2")?;
    Ok(())
}

#[test]
fn the_selected_tree_row_wears_the_row_fill_and_its_sibling_does_not() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Biology")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("text:selected=deck:3")?;
    let fill = |app: &Headless, id: &str| {
        app.screen()
            .view_style(&format!("id:tree-row:{id}"))
            .map(|style| style.and_then(|s| s.background_color))
    };
    let chosen = fill(&app, "deck:3")?;
    assert!(chosen.is_some(), "the selected tree row has no fill");
    assert_ne!(
        chosen,
        fill(&app, "deck:2")?,
        "the unselected row wears the same fill"
    );
    Ok(())
}

#[component]
fn TrashedFooterProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut c1 = CardSummary::default();
    c1.id = 1;
    c1.deck = 1;
    c1.trashed_at = Some(1);
    let mut c2 = CardSummary::default();
    c2.id = 2;
    c2.deck = 1;
    c2.trashed_at = Some(2);
    let snapshot = snapshot_with(vec![c1, c2]);
    let due = typr::components::sidebar::due_counts(&snapshot, NOW);
    let items = typr::components::sidebar::items_from(&snapshot, &due, NOW);
    let state = Sidebar::new(items, true);
    let last = signal(String::from("none"));
    view()
        .flex_row()
        .h_full()
        .child(
            view()
                .w(typr::ui::tokens::sidebar_width())
                .h_full()
                .child(sidebar(state, move |action: &Action| {
                    last.set(format!("{action:?}"));
                    if let Action::Select(key) = action {
                        state.select(key);
                    }
                })),
        )
        .child(text(move || format!("last={}", last.get())))
}

#[test]
fn compact_footer_bar_aligns_on_one_row_and_keeps_trash_count_inside_target() -> Result<(), String>
{
    let mut config = EngineConfig::new(Root::of::<TrashedFooterProbe>());
    config.viewport = size(px(960.0), px(640.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:button[Settings]")?;
    app.wait_for("role:button[Trash]")?;
    app.wait_for("2")?;

    let settings_btn = app
        .screen()
        .layout("role:button[Settings]")?
        .ok_or("missing layout for role:button[Settings]")?;
    let archived_btn = app
        .screen()
        .layout("role:button[Archived]")?
        .ok_or("missing layout for role:button[Archived]")?;
    let trash_btn = app
        .screen()
        .layout("role:button[Trash]")?
        .ok_or("missing layout for role:button[Trash]")?;

    let row_y = settings_btn.bounds.origin.y.0;
    let row_h = settings_btn.bounds.size.height.0;
    assert!((row_h - 32.0).abs() < 0.5, "footer height {row_h} != 32pt");
    for (name, btn) in [("Archived", &archived_btn), ("Trash", &trash_btn)] {
        assert!(
            (btn.bounds.origin.y.0 - row_y).abs() < 0.5,
            "{name} y {} differs from Settings y {row_y}",
            btn.bounds.origin.y.0
        );
        assert!(
            (btn.bounds.size.height.0 - row_h).abs() < 0.5,
            "{name} height {} differs from {row_h}",
            btn.bounds.size.height.0
        );
    }
    assert!(
        settings_btn.bounds.origin.x.0 < archived_btn.bounds.origin.x.0
            && archived_btn.bounds.origin.x.0 < trash_btn.bounds.origin.x.0,
        "footer must order Settings on the left, Archived and Trash on the right"
    );

    let trash_count = app
        .screen()
        .layout("text:2")?
        .ok_or("missing layout for text:2")?;
    assert!(
        trash_count.bounds.origin.x.0 >= trash_btn.bounds.origin.x.0
            && trash_count.bounds.origin.x.0 + trash_count.bounds.size.width.0
                <= trash_btn.bounds.origin.x.0 + trash_btn.bounds.size.width.0 + 0.5,
        "trash count {:?} must lie inside Trash button {:?}",
        trash_count.bounds,
        trash_btn.bounds
    );

    app.press("text:2")?;
    app.wait_for("text:last=Select(\"trash\")")?;
    Ok(())
}

#[component]
fn AlignmentSpinesProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut due_today = item("inbox:due", "Due today", Group::Navigation);
    due_today.due = 5;
    due_today.icon = Some(nsh_icon_lucide::Lucide::Clock);
    let mut home = item("home", "Home", Group::Navigation);
    home.icon = Some(nsh_icon_lucide::Lucide::House);
    let mut languages = item("deck:1", "Languages", Group::Decks);
    languages.due = 4;
    languages.has_children = true;
    languages.icon = Some(nsh_icon_lucide::Lucide::Book);
    let mut spanish = item("deck:2", "Spanish", Group::Decks);
    spanish.parent = Some("deck:1".into());
    spanish.due = 4;
    spanish.icon = Some(nsh_icon_lucide::Lucide::Book);
    let mut biology = item("deck:3", "Biology", Group::Decks);
    biology.due = 3;
    biology.icon = Some(nsh_icon_lucide::Lucide::Book);
    let mut tag = item("tag:lang", "lang", Group::Tags);
    tag.due = 6;
    tag.icon = Some(nsh_icon_lucide::Lucide::Tag);
    let mut archived = item("archived", "Archived", Group::Utilities);
    archived.icon = Some(nsh_icon_lucide::Lucide::Archive);
    let mut settings = item("settings", "Settings", Group::Utilities);
    settings.icon = Some(nsh_icon_lucide::Lucide::Settings);
    let mut trash = item("trash", "Trash", Group::Utilities);
    trash.due = 2;
    trash.icon = Some(nsh_icon_lucide::Lucide::Trash);

    let state = Sidebar::new(
        vec![
            home, due_today, languages, spanish, biology, tag, archived, settings, trash,
        ],
        true,
    );
    view().flex_row().child(
        view()
            .w(typr::ui::tokens::sidebar_width())
            .child(sidebar(state, |_: &Action| {})),
    )
}

#[test]
fn sidebar_elements_share_one_left_and_one_right_spine() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<AlignmentSpinesProbe>());
    config.viewport = size(px(960.0), px(640.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:button[Trash]")?;

    let label_x = |app: &Headless, selector: &str| -> Result<f32, String> {
        Ok(app
            .screen()
            .layout(selector)?
            .ok_or_else(|| format!("missing layout for {selector}"))?
            .bounds
            .origin
            .x
            .0)
    };
    let right_x = |app: &Headless, selector: &str| -> Result<f32, String> {
        let b = app
            .screen()
            .layout(selector)?
            .ok_or_else(|| format!("missing layout for {selector}"))?
            .bounds;
        Ok(b.origin.x.0 + b.size.width.0)
    };

    let spine = label_x(&app, "text:Home")?;
    for selector in [
        "text:Jump to…",
        "text:Due today",
        "text:Languages",
        "text:Biology",
        "text:lang",
    ] {
        let x = label_x(&app, selector)?;
        assert!(
            (x - spine).abs() < 0.5,
            "{selector} label x {x} diverges from Home spine {spine}"
        );
    }

    // Section headers share the leading icon spine (12pt inside 8pt sidebar inset = 20pt).
    let decks_header_x = label_x(&app, "text:Decks")?;
    assert!(
        (decks_header_x - 20.0).abs() < 0.5,
        "Decks header x {decks_header_x} must align with the 20pt icon spine"
    );

    // Every unselected count aligns on the same right spine (~220pt).
    let count_right = right_x(&app, "text:5")?;
    for selector in ["text:3", "text:6"] {
        let r = right_x(&app, selector)?;
        assert!(
            (r - count_right).abs() < 1.0,
            "{selector} right edge {r} diverges from Due today count right edge {count_right}"
        );
    }
    Ok(())
}
