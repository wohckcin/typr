//! The command list: every binding of a surface is one item, the palette runs the row it is on,
//! and the shortcut panel lists the same bindings without running any.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::keymap::{Command, Surface, bindings_of};
use typr::pages::keymap::{
    Jump, Mode, items, jump_items, jump_of, jump_to_page, keystroke_of, keystroke_of_chord, panel,
};
use typr_core::model::{CardSummary, Deck, Snapshot};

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
fn PaletteProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let open = signal(false);
    let ran = signal(String::from("nothing run"));
    on_key("mod+k", move |_| open.update(|shown| *shown = !*shown));
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let panel_open = signal(false);
    on_key(&shortcut, move |_| {
        panel_open.update(|shown| *shown = !*shown)
    });
    view()
        // The indicator comes first: a row list of cards after it is drawn into its own subtree.
        .child(text(move || format!("ran={}", ran.get())))
        .child(typr::ui::dialog::dialog(open, {
            move || {
                panel(
                    Surface::Library,
                    Mode::Palette,
                    move |id: &SharedString| {
                        ran.set(id.to_string());
                        open.set(false);
                    },
                    move || open.set(false),
                )
            }
        }))
        .child(typr::ui::dialog::dialog(panel_open, move || {
            panel(
                Surface::Library,
                Mode::Panel,
                |_: &SharedString| {},
                move || panel_open.set(false),
            )
        }))
}

fn start() -> Result<Headless, String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PaletteProbe>())).unwrap();
    app.first_render()?;
    Ok(app)
}

#[test]
fn the_palette_runs_the_row_that_is_pressed() -> Result<(), String> {
    // A headless run gives the search field no keyboard focus, so the field's own key handling
    // (Down, Return) cannot be driven here; the host test `tests/command.test.tsx` drives the keys. What
    // this proves is the run path: the row the user presses is the command that runs.
    let third = items(Surface::Library)[2].id.clone();
    let mut app = start()?;
    app.press_key("mod+k")?;
    let label = items(Surface::Library)[2].label.clone();
    app.wait_for(&label)?;
    app.press(&label)?;
    app.wait_for(&format!("ran={third}"))?;
    assert!(!app.screen().shows(&label), "the palette closes");
    Ok(())
}

#[test]
fn the_panel_lists_the_bindings_and_runs_nothing() -> Result<(), String> {
    let shortcut = keystroke_of(Surface::Library, Command::ShowShortcuts).expect("the panel");
    let mut app = start()?;
    app.press_key(&shortcut)?;
    app.wait_for("Keyboard shortcuts")?;
    let first = items(Surface::Library)[0].label.clone();
    assert!(app.screen().shows(&first), "the panel lists the first row");
    app.press(&first)?;
    assert!(
        app.screen().shows("ran=nothing run"),
        "the panel runs nothing"
    );
    Ok(())
}

#[test]
fn typing_narrows_the_list_and_case_does_not_matter() -> Result<(), String> {
    let mut app = start()?;
    app.press_key("mod+k")?;
    app.wait_for("Edit the selected card")?;
    app.type_text("Run a command", "SETT")?;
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
        card.preview = preview.to_owned();
        card
    };
    let mut gone = card(11, "Gone");
    gone.trashed_at = Some(1);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Biology"), spanish, verbs, old];
    snapshot.cards = vec![card(10, "Mitosis\nCell division"), gone, card(12, "")];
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
    assert_eq!(mitosis.keywords, vec![SharedString::from("Cell division")]);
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
    assert!(first("Decks") < first("Cards") && first("Cards") < first("Commands"));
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
