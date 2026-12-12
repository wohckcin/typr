#![expect(
    clippy::let_underscore_must_use,
    reason = "tests clean up temp dirs and drive the UI best-effort"
)]
//! What the shell writes to the library on disk when a screen reports a change.

use std::sync::Mutex;

use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr_core::store::Db;

/// `TYPR_DATA_DIR` is process-wide, so the tests that point the app at a library take turns.
static DATA_DIR: Mutex<()> = Mutex::new(());

fn library(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-persist-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Db::open(&root.join("typr.sqlite3")).unwrap();
    root
}

fn start(root: &std::path::Path) -> Headless {
    unsafe { std::env::set_var("TYPR_DATA_DIR", root) };
    Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap()
}

fn open_all_cards(app: &mut Headless) -> Result<(), String> {
    app.wait_for("role:treeitem[All cards]")?;
    app.press("role:treeitem[All cards]")
}

#[test]
fn an_applied_new_card_cap_is_stored() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library("cap");
    let mut app = start(&root);
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("label:New cards a day")?;
    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "35")?;
    app.press("role:button[Apply new cards a day]")?;
    app.settle();
    // Dropping the app joins the store worker so the queued write has landed before reopening.
    drop(app);
    let stored = Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .settings()
        .unwrap()
        .new_per_day;
    assert_eq!(stored, 35);
    Ok(())
}

#[test]
fn an_imported_archive_shows_in_the_sidebar_without_a_restart() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library("import");
    let mut app = start(&root);
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.on_pick_paths(vec![
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mochi-import.mochi"),
    ])?;
    // Import lives in Settings -> Import & Export.
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Import archive]")?;
    app.press("role:button[Import archive]")?;
    app.wait_for("role:treeitem[Imported]")?;
    Ok(())
}

/// A library with one card, "gato", in a deck of its own.
fn library_with_card(name: &str) -> (std::path::PathBuf, i64) {
    use typr_core::store::{Command, Outcome};
    let root = library(name);
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = match db
        .apply(
            &Command::CreateDeck {
                parent: None,
                name: "Spanish".to_owned(),
            },
            0,
        )
        .unwrap()
    {
        Outcome::Deck(id) => id,
        other => panic!("deck: {other:?}"),
    };
    let card = match db
        .apply(
            &Command::CreateCard {
                deck,
                markdown: "gato\n---\ncat".to_owned(),
            },
            0,
        )
        .unwrap()
    {
        Outcome::Card(id) => id,
        other => panic!("card: {other:?}"),
    };
    (root, card)
}

#[test]
fn a_refused_save_leaves_the_card_unsaved_and_says_why() -> Result<(), String> {
    use typr_core::store::Command;
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let (root, card) = library_with_card("refused");
    let mut app = start(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Card source")?;
    // The card is emptied from the trash behind the open editor, so the store refuses the save.
    let other = Db::open(&root.join("typr.sqlite3")).unwrap();
    other.apply(&Command::TrashCard { id: card }, 0).unwrap();
    other.apply(&Command::EmptyTrash, 0).unwrap();
    app.type_text("label:Card source", "!")?;
    app.press("role:button[Save]")?;
    app.settle();
    assert!(app.screen().shows("Unsaved"), "a refused save is not Saved");
    assert!(!app.screen().shows("Saved"));
    app.wait_for("text:/not saved/i")?;
    Ok(())
}

#[test]
fn an_accepted_save_reads_saved_and_is_stored() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let (root, card) = library_with_card("accepted");
    let mut app = start(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Card source")?;
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("Saved")?;
    let stored = Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap();
    let markdown = &stored.cards.iter().find(|c| c.id == card).unwrap().markdown;
    assert!(markdown.starts_with('!'), "{markdown}");
    Ok(())
}

#[test]
fn an_edited_template_field_is_stored_with_the_card() -> Result<(), String> {
    use typr_core::store::Command;
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let (root, card) = library_with_card("fields");
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    db.apply(
        &Command::SetDeckTemplate {
            deck,
            template: Some("<<Word>>\n---\n<<Meaning>>".to_owned()),
        },
        0,
    )
    .unwrap();
    let fields = |meaning: &str| Command::SetFields {
        card,
        fields: vec![
            ("Word".to_owned(), "gato".to_owned()),
            ("Meaning".to_owned(), meaning.to_owned()),
        ],
    };
    db.apply(&fields("cat"), 0).unwrap();
    drop(db);

    let mut app = start(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Fields")?;
    app.clear("text:cat >> nth=0")?;
    app.type_text("text:Value", "feline")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("Saved")?;
    let stored = Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap();
    let stored = stored.cards.iter().find(|c| c.id == card).unwrap();
    assert!(
        stored.markdown.contains("feline"),
        "the card text is rendered from the edited field: {}",
        stored.markdown
    );
    Ok(())
}
#[test]
fn moving_up_persists_and_keeps_the_due_date() -> Result<(), String> {
    use typr_core::store::Command;
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let (root, first) = library_with_card("move-up");
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    db.apply(
        &Command::CreateCard {
            deck,
            markdown: "hola\n---\nhello".to_owned(),
        },
        0,
    )
    .unwrap();
    let second = db
        .snapshot()
        .unwrap()
        .cards
        .iter()
        .find(|c| c.id != first)
        .unwrap()
        .id;
    db.apply(
        &Command::Grade {
            card: second,
            key: "fwd".to_owned(),
            grade: typr_core::model::Grade::Remembered,
            duration_ms: None,
        },
        86_400_000,
    )
    .unwrap();
    let due = |db: &Db| {
        let snapshot = db.snapshot().unwrap();
        snapshot
            .cards
            .iter()
            .find(|c| c.id == second)
            .unwrap()
            .due_at
    };
    let before = due(&db);
    assert!(before.is_some(), "the review scheduled the card");
    drop(db);

    let mut app = start(&root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[hola]")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("alt+up")?;
    for _ in 0..100 {
        let db = Db::open(&root.join("typr.sqlite3")).unwrap();
        let snapshot = db.snapshot().unwrap();
        let mut order: Vec<_> = snapshot.cards.iter().map(|c| (c.position, c.id)).collect();
        order.sort();
        if order.first().map(|c| c.1) == Some(second) {
            assert_eq!(due(&db), before, "reordering is not a review");
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("the card never moved up in the library".to_owned())
}

#[test]
fn newly_exposed_settings_persist_across_restart() -> Result<(), String> {
    use typr_core::model::{DEFAULT_WEIGHTS, SchedulerKind};

    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let root = library("all-settings");
    let mut app = start(&root);
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;

    // General: Preview font size -> 18.
    app.clear("label:Preview font size")?;
    app.type_text("label:Preview font size", "18")?;
    app.press("role:button[Apply preview font size]")?;
    app.wait_for("id:font-size-preview >> text:/18 pt/")?;

    // Review & FSRS: Scheduler, Learning step, Max interval, Reverse default, Retention, Weights.
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("New cards a day")?;
    app.press("role:button[FSRS-5]")?;
    app.wait_for("Target retention (%)")?;

    app.clear("label:Learning step (minutes)")?;
    app.type_text("label:Learning step (minutes)", "15")?;
    app.press("role:button[Apply learning step]")?;

    app.clear("label:Max interval (days)")?;
    app.type_text("label:Max interval (days)", "730")?;
    app.press("role:button[Apply max interval]")?;

    app.press("role:switch[Reverse cards by default]")?;

    app.clear("label:Target retention (%)")?;
    app.type_text("label:Target retention (%)", "85")?;
    app.press("role:button[Apply target retention]")?;

    let mut custom = DEFAULT_WEIGHTS.to_vec();
    custom[0] = 0.55;
    let custom_text = custom
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    app.clear("label:FSRS weights")?;
    app.type_text("label:FSRS weights", &custom_text)?;
    app.press("role:button[Apply FSRS weights]")?;

    app.settle();
    drop(app);

    let stored = Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .settings()
        .unwrap();
    assert_eq!(stored.preview_font_size, 18);
    assert_eq!(stored.scheduler, SchedulerKind::Fsrs);
    assert_eq!(stored.learning_step_minutes, 15);
    assert_eq!(stored.max_interval_days, 730);
    assert!(stored.reverse_default);
    assert_eq!(stored.retention, 85);
    assert_eq!(stored.weights, custom);
    Ok(())
}

#[test]
fn csv_import_and_export_work_from_settings_import_export() -> Result<(), String> {
    let _turn = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = library_with_card("csv-transfer");
    let export_path = root.join("spanish-export.csv");
    let import_path = root.join("spanish-import.csv");
    std::fs::write(
        &import_path,
        "deck, sides, tags, fields, markdown\nSpanish,2,[],{},\"perro\n---\ndog\"\n",
    )
    .unwrap();

    let mut app = start(&root);
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Export CSV]")?;

    app.on_pick_save_path(Some(export_path.clone()))?;
    app.press("role:button[Export CSV]")?;
    app.wait_for("text:/Exported to/")?;
    let exported = std::fs::read_to_string(&export_path).map_err(|e| format!("{e}"))?;
    assert!(exported.contains("gato"), "{exported}");

    app.on_pick_paths(vec![import_path])?;
    app.press("role:button[Import CSV]")?;
    app.wait_for("text:/Imported 0 decks, 1 cards/")?;

    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", std::time::Duration::from_secs(5))?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[gato]")?;
    app.wait_for("role:button[perro]")?;

    drop(app);
    let cards = Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap()
        .cards;
    assert_eq!(cards.len(), 2, "{cards:?}");
    assert!(cards.iter().any(|c| c.markdown == "perro\n---\ndog"));
    Ok(())
}
