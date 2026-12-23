//! The command list: every binding of a surface is one item, the shortcut panel lists them without
//! running any, and Jump to lists them with decks and cards.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::keymap::{Command, Surface, bindings_of};
use typr::pages::keymap::{
    Jump, items, jump_items, jump_of, jump_to_page, keystroke_of, keystroke_of_chord, panel,
};
use typr_core::model::{CardKind, CardSummary, Deck, Snapshot, folded};

#[test]
fn every_binding_is_a_keystroke_nsh_parses() {
    for binding in typr::keymap::bindings() {
        let stroke = keystroke_of_chord(binding.chord);
        nsh_core::keymap::Keystroke::parse_with(&stroke, true)
            .unwrap_or_else(|e| panic!("{} -> {stroke:?}: {e}", binding.chord));
    }
}

#[test]
fn every_command_is_one_item_and_nothing_else() {
    let listed = items(Surface::Library);
    let mut names: Vec<&str> = bindings_of(Surface::Library)
        .map(|binding| binding.command.name())
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(listed.len(), names.len(), "one row per command");
    // A command with more than one chord is one row, and every one of its chords finds it.
    for binding in bindings_of(Surface::Library) {
        let rows: Vec<_> = listed
            .iter()
            .filter(|item| item.id == binding.command.name())
            .collect();
        assert_eq!(rows.len(), 1, "{} is one row", binding.command.name());
        let row = rows[0];
        assert_eq!(row.label, binding.command.label());
        assert_eq!(row.disabled, !binding.command.runnable());
        assert_eq!(Command::from_name(&row.id), Some(binding.command));
        let chord: SharedString = binding.chord.to_string().into();
        assert!(row.keywords.contains(&chord), "{} holds {chord}", row.label);
    }
    // A command the palette cannot reach is dimmed rather than dropped: the key is bound and does
    // nothing, which is the fact the row states.
    assert!(listed.iter().any(|item| item.disabled));
    assert!(listed.iter().any(|item| !item.disabled));
}

#[component]
fn PanelProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let panel_open = signal(false);
    on_key(&shortcut, move |_| {
        panel_open.update(|shown| *shown = !*shown)
    });
    view().child(typr::ui::dialog::dialog_dismissed(
        panel_open,
        move || panel_open.set(false),
        move || panel(Surface::Library, move || panel_open.set(false)),
    ))
}

fn start() -> Result<Headless, String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PanelProbe>())).unwrap();
    app.first_render()?;
    Ok(app)
}

#[test]
fn the_panel_lists_the_bindings() -> Result<(), String> {
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let mut app = start()?;
    app.press_key(&shortcut)?;
    app.wait_for("Keyboard shortcuts")?;
    let first = items(Surface::Library)[0].label.clone();
    assert!(app.screen().shows(&first), "the panel lists the first row");
    app.press(&first)?;
    // Nothing runs from here: the press leaves the panel as it was.
    assert!(app.screen().shows(&first));
    Ok(())
}

/// The filter field, by its name: its placeholder goes once something is typed.
const FILTER: &str = "label:Keyboard shortcuts";

/// The panel up, with `typed` in its filter.
fn panel_filtered(typed: &str) -> Result<Headless, String> {
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let mut app = start()?;
    app.press_key(&shortcut)?;
    app.wait_for("Keyboard shortcuts")?;
    app.type_text(FILTER, typed)?;
    Ok(app)
}

#[test]
fn a_question_mark_typed_into_an_empty_filter_shuts_the_panel() -> Result<(), String> {
    let mut app = panel_filtered("?")?;
    app.wait_for_gone("Keyboard shortcuts", std::time::Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn a_filter_that_only_shrinks_to_a_question_mark_keeps_the_panel() -> Result<(), String> {
    // Pasted, because a typed `?` would shut the panel before anything could follow it.
    let mut app = panel_filtered("")?;
    let mut pasted = nsh_core::PasteEvent::default();
    pasted.text = "?a".into();
    app.paste(FILTER, &pasted)?;
    app.press_key("backspace")?;
    app.settle();
    assert_eq!(app.screen().input_text(FILTER)?, Some("?"));
    Ok(())
}

#[test]
fn a_question_mark_over_selected_text_keeps_the_panel() -> Result<(), String> {
    let mut app = panel_filtered("sett")?;
    app.press_key("mod+a")?;
    app.type_text(FILTER, "?")?;
    app.settle();
    assert_eq!(app.screen().input_text(FILTER)?, Some("?"));
    assert!(app.screen().shows("Keyboard shortcuts"), "the panel shut");
    Ok(())
}

#[test]
fn typing_narrows_the_list_and_case_does_not_matter() -> Result<(), String> {
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let mut app = start()?;
    app.press_key(&shortcut)?;
    app.wait_for("Edit the selected card")?;
    app.type_text("Find a shortcut", "SETT")?;
    app.wait_for("Settings")?;
    assert!(
        !app.screen().shows("New card"),
        "the query filters the list"
    );
    Ok(())
}
fn library() -> Snapshot {
    let mut spanish = Deck::new(2, "Spanish");
    spanish.parent = None;
    let mut verbs = Deck::new(3, "Verbs");
    verbs.parent = Some(2);
    let mut old = Deck::new(4, "Old");
    old.archived = true;
    let card = |id: i64, preview: &str| {
        let mut card = CardSummary::default();
        card.id = id;
        card.deck = 1;
        // As the store loads it: the preview is the first line alone.
        card.preview = preview.lines().next().unwrap_or_default().to_owned();
        card.markdown = preview.to_owned();
        card.search_text = folded(preview);
        card
    };
    let mut gone = card(11, "Gone");
    gone.trashed_at = Some(1);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Biology"), spanish, verbs, old];
    snapshot.cards = vec![
        card(10, "Mitosis\n---\nCell division"),
        gone,
        card(12, ""),
        card(13, "Meiosis\n---\nTwo divisions\nhalf the chromosomes"),
    ];
    snapshot
}

#[test]
fn jump_items_list_decks_cards_and_commands() {
    let listed = jump_items(&library(), Surface::Library);
    let find = |id: &str| listed.iter().find(|item| item.id == id);
    let verbs = find("deck:3").expect("a live sub-deck is listed");
    assert_eq!(verbs.label, "Verbs");
    assert_eq!(verbs.keywords, vec![SharedString::from("Spanish / Verbs")]);
    let mitosis = find("card:10").expect("a live card is listed");
    assert_eq!(mitosis.label, "Mitosis");
    // The second line, then the whole card for the search.
    assert_eq!(
        mitosis.keywords,
        ["Cell division", "mitosis\n---\ncell division"].map(SharedString::from)
    );
    assert_eq!(
        find("card:12").expect("an empty card").label,
        "Untitled card"
    );
    assert!(find("cmd:new-card").is_some());
    assert!(find("deck:4").is_none(), "an archived deck is not listed");
    assert!(find("card:11").is_none(), "a trashed card is not listed");
    assert!(
        find("cmd:show-palette").is_none(),
        "Jump to does not list itself"
    );
    for item in listed.iter().filter(|item| item.id.starts_with("cmd:")) {
        let command = Command::from_name(item.id.trim_start_matches("cmd:")).expect("a command");
        assert!(
            command.runnable(),
            "{} cannot run, so it is not listed",
            item.label
        );
    }
    let groups: Vec<_> = listed
        .iter()
        .filter_map(|item| item.group.clone())
        .collect();
    let first = |name: &str| groups.iter().position(|group| group == name).unwrap();
    // Commands come before cards: a command's name is not buried under the cards that hold its words.
    assert!(first("Decks") < first("Commands") && first("Commands") < first("Cards"));
}

/// The label and second line Jump to gives a card holding `markdown`.
fn lines_of(markdown: &str) -> (String, String) {
    let mut card = CardSummary::default();
    card.id = 1;
    card.markdown = markdown.to_owned();
    card.preview = markdown.lines().next().unwrap_or_default().to_owned();
    lines_for(card)
}

fn lines_for(card: CardSummary) -> (String, String) {
    let mut card = card;
    card.deck = 1;
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Biology")];
    snapshot.cards = vec![card];
    let item = jump_items(&snapshot, Surface::Library)
        .into_iter()
        .find(|item| item.id == "card:1")
        .expect("the card is listed");
    let second = item.keywords.first().map(ToString::to_string);
    (item.label.to_string(), second.unwrap_or_default())
}

#[test]
fn jump_to_shows_plain_text() {
    assert_eq!(lines_of("\n# Title\nbody").0, "Title");
    assert_eq!(lines_of("```rust\nlet a = 1;\n```").0, "let a = 1;");
    assert_eq!(
        lines_of("the {{1::cell}} makes {{ATP}}").0,
        "the cell makes ATP"
    );
    assert_eq!(lines_of("![a cat](cat.png)").0, "a cat");
    assert_eq!(lines_of("![](media/cat%20(1).png)").0, "cat%20(1).png");
    assert_eq!(lines_of("![](<media/my cat (1).png>)").0, "my cat (1).png");
    assert_eq!(
        lines_of("![](cat.png)\nName the animal").0,
        "Name the animal"
    );
    assert_eq!(lines_of("").0, "Untitled card");

    let mut diagram = CardSummary::default();
    diagram.id = 1;
    diagram.kind = CardKind::Diagram;
    diagram.image = Some("media/heart.png".to_owned());
    diagram.caption = Some("The heart".to_owned());
    assert_eq!(lines_for(diagram.clone()).0, "The heart");
    diagram.caption = Some(String::new());
    assert_eq!(lines_for(diagram).0, "heart.png");
}

#[test]
fn jump_to_shows_the_back_as_the_second_line() {
    assert_eq!(
        lines_of("Q\nmore front\n---\n\n## **Answer**\nmore back"),
        ("Q".to_owned(), "Answer".to_owned())
    );
    assert_eq!(lines_of("front\n---\n![](back.png)").1, "back.png");
    assert_eq!(lines_of("one side\nsecond line").1, "");
}

#[test]
fn jump_to_lists_two_cards_that_read_the_same() {
    let mut snapshot = Snapshot::default();
    snapshot.cards = [1, 2]
        .map(|id| {
            let mut card = CardSummary::default();
            card.id = id;
            card.deck = 1;
            card.markdown = "same\n---\nsame".to_owned();
            card
        })
        .to_vec();
    snapshot.decks = vec![Deck::new(1, "Biology")];
    let opened: Vec<_> = jump_items(&snapshot, Surface::Library)
        .iter()
        .filter_map(|item| jump_of(&item.id))
        .filter(|jump| matches!(jump, Jump::Card(_)))
        .collect();
    assert_eq!(opened, [Jump::Card(1), Jump::Card(2)]);
}

#[test]
fn jump_of_reads_each_kind() {
    assert_eq!(
        jump_of("cmd:new-card"),
        Some(Jump::Command(Command::NewCard))
    );
    assert_eq!(jump_of("deck:3"), Some(Jump::Deck(3)));
    assert_eq!(jump_of("card:9"), Some(Jump::Card(9)));
    assert_eq!(jump_of("deck:x"), None);
    assert_eq!(jump_of("zzz"), None);
}

#[component]
fn JumpProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::ui::dialog::dialog_flush(signal(true), typr::ui::tokens::jump_to_max_width(), || {
        jump_to_page(jump_items(&library(), Surface::Library), |_| {}, || {})
    })
}

#[test]
fn jump_to_filters_across_groups() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<JumpProbe>())).unwrap();
    app.first_render()?;
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Jump to a deck, card, or command…")?;
    for shown in ["Decks", "Cards", "Commands", "Navigate", "Open", "Close"] {
        app.wait_for(shown)?;
    }
    app.type_text("Jump to a deck, card, or command…", "spa")?;
    app.wait_for("Spanish")?;
    assert!(
        !app.screen().shows("Biology"),
        "the query filters the decks"
    );
    app.clear("label:Jump to")?;
    app.type_text("label:Jump to", "division")?;
    app.wait_for("Mitosis")?;
    Ok(())
}

#[test]
fn jump_to_finds_a_card_by_its_back() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<JumpProbe>())).unwrap();
    app.first_render()?;
    app.set_viewport(typr::ui::tokens::window_size())?;
    // A word past the second line: the row does not show it, the search still reaches it.
    app.type_text("Jump to a deck, card, or command…", "chromosomes")?;
    app.wait_for("Meiosis")?;
    assert!(!app.screen().shows("Mitosis"), "only the match is listed");
    Ok(())
}

#[component]
fn ScriptsProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::ui::dialog::dialog_flush(signal(true), typr::ui::tokens::jump_to_max_width(), || {
        let mut card = CardSummary::default();
        card.id = 1;
        card.deck = 1;
        card.markdown =
            "Songs\n---\nsecond line\nla canción\n한국어\nがっこう\nthe **cell** {{wall}}s"
                .to_owned();
        card.search_text = folded(&card.markdown);
        let mut diagram = CardSummary::default();
        diagram.id = 2;
        diagram.deck = 1;
        diagram.kind = CardKind::Diagram;
        diagram.caption = Some("Plan\nthe señal".to_owned());
        let mut snapshot = Snapshot::default();
        snapshot.decks = vec![Deck::new(1, "Café")];
        snapshot.cards = vec![card, diagram];
        jump_to_page(jump_items(&snapshot, Surface::Library), |_| {}, || {})
    })
}

#[test]
fn jump_to_finds_what_is_read_however_it_is_typed() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ScriptsProbe>())).unwrap();
    app.first_render()?;
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Songs")?;
    // Each query with the row only it lists; "Commands" rows never hold these words.
    for (query, found) in [
        ("canción", "Songs"),
        ("CANCION", "Songs"),
        ("한국어", "Songs"),
        ("がっこう", "Songs"),
        ("the cell walls", "Songs"),
        ("señal", "Plan"),
        ("senal", "Plan"),
        ("café", "Café"),
        ("cafe", "Café"),
    ] {
        app.type_text("label:Jump to", query)?;
        app.wait_for(found).map_err(|e| format!("{query}: {e}"))?;
        assert!(!app.screen().shows("Settings"), "{query} filters");
        app.clear("label:Jump to")?;
        app.wait_for("Settings")?;
    }
    app.type_text("label:Jump to", "nothing holds this")?;
    app.wait_for("No matches")?;
    Ok(())
}

#[component]
fn NewCardsProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let ran = signal(String::from("nothing run"));
    view()
        .flex_1()
        .child(text(move || format!("ran={}", ran.get())))
        .child(typr::ui::dialog::dialog_flush(
            signal(true),
            typr::ui::tokens::jump_to_max_width(),
            move || {
                let mut card = CardSummary::default();
                card.id = 1;
                card.deck = 1;
                card.markdown = "a new card to learn".to_owned();
                card.search_text = folded(&card.markdown);
                let mut snapshot = Snapshot::default();
                snapshot.decks = vec![Deck::new(1, "Biology")];
                snapshot.cards = vec![card];
                jump_to_page(
                    jump_items(&snapshot, Surface::Library),
                    move |id| ran.set(id.to_string()),
                    || {},
                )
            },
        ))
}

#[test]
fn return_on_a_command_name_runs_the_command_not_a_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<NewCardsProbe>())).unwrap();
    app.first_render()?;
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.type_text("label:Jump to", "new card")?;
    app.wait_for("a new card to learn")?;
    app.press_key("enter")?;
    app.wait_for("ran=cmd:new-card")?;
    Ok(())
}

// The table is a const, so a rebinding is a table edit; what a test can pin is that the hint is
// the table's chord and not a literal written on the page.
#[test]
fn the_reveal_hint_is_the_tables_chord() -> Result<(), String> {
    let chord = typr::keymap::chord_of(Surface::Session, Command::Reveal)
        .ok_or("Reveal is unbound")?
        .to_string();
    let hint = typr::pages::study::hint_label(Surface::Session, Command::Reveal);
    assert_eq!(hint.as_deref(), Some(chord.as_str()));
    assert_eq!(
        typr::pages::study::hint_label(Surface::Library, Command::Save),
        None
    );
    Ok(())
}

#[test]
fn command_i_toggles_history_in_the_editor() {
    use typr::keymap::{Chord, Key};
    let chords: Vec<Chord> = bindings_of(Surface::Editor)
        .filter(|binding| binding.command == Command::ToggleHistory)
        .map(|binding| binding.chord)
        .collect();
    assert!(
        chords.contains(&Chord::command(Key::Char('i'))),
        "{chords:?}"
    );
    assert!(chords.contains(&Chord::key(Key::Char('h'))), "{chords:?}");
}

/// The editor is mostly text fields, so a key there that types a character needs a reason.
#[test]
fn no_editor_key_takes_a_character_from_the_text() {
    use typr::keymap::{Chord, Key};
    // `h` shows the card's history and `?` the shortcut help. A focused text view gets the letter
    // first: the menu only sees it when nothing takes it.
    const ALLOWED: &[(Command, Chord)] = &[
        (Command::ToggleHistory, Chord::key(Key::Char('h'))),
        (Command::ShowShortcuts, Chord::key(Key::Char('?'))),
    ];
    let bare: Vec<(Command, Chord)> = bindings_of(Surface::Editor)
        .filter(|binding| binding.chord.mods_of().is_none())
        .filter(|binding| matches!(binding.chord.key_of(), Key::Char(_) | Key::Space))
        .map(|binding| (binding.command, binding.chord))
        .collect();
    assert_eq!(bare, ALLOWED);
}

#[test]
fn settings_binds_command_comma_as_primary_chord_with_comma_fallback() {
    use typr::keymap::{Chord, Key, chord_of, dispatch};
    for surface in [Surface::Library, Surface::Session] {
        assert_eq!(
            chord_of(surface, Command::Settings),
            Some(Chord::command(Key::Char(','))),
            "expected primary mod+, chord for Settings on {surface:?}"
        );
        assert_eq!(
            dispatch(surface, Chord::command(Key::Char(','))),
            Some(Command::Settings)
        );
        assert_eq!(
            dispatch(surface, Chord::key(Key::Char(','))),
            Some(Command::Settings)
        );
    }
}
