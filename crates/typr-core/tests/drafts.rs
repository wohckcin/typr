//! Template field values typed and not saved: kept in the library until the card is saved, the draft
//! is dropped, or the card is deleted for good.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use typr_core::model::Id;
use typr_core::store::{Command, Db, Handle, Outcome, Store};
use typr_core::time::TestClock;

fn open(dir: &Path) -> Db {
    Db::open(&dir.join("typr.sqlite3")).expect("open")
}

fn card(db: &Db) -> Id {
    let deck = Command::CreateDeck {
        parent: None,
        name: "Spanish".into(),
    };
    let Ok(Outcome::Deck(deck)) = db.apply(&deck, 0) else {
        panic!("no deck");
    };
    let card = Command::CreateCard {
        deck,
        markdown: "gato".into(),
    };
    let Ok(Outcome::Card(card)) = db.apply(&card, 0) else {
        panic!("no card");
    };
    card
}

/// Not in name order, so a read that sorts by name is caught.
fn typed() -> Vec<(String, String)> {
    vec![
        ("Word".into(), "gato".into()),
        ("Meaning".into(), "feline".into()),
    ]
}

fn set(db: &Db, card: Id, fields: Option<Vec<(String, String)>>) {
    db.apply(&Command::SetFieldDraft { card, fields }, 0)
        .expect("set the field draft");
}

fn field_draft(db: &Db, card: Id) -> Vec<(String, String)> {
    match db.apply(&Command::FieldDraft { card }, 0) {
        Ok(Outcome::FieldDraft(fields)) => fields,
        other => panic!("reading a field draft: {other:?}"),
    }
}

#[test]
fn a_field_draft_survives_reopening_the_library() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    set(&db, card, Some(typed()));
    drop(db);
    assert_eq!(field_draft(&open(dir.path()), card), typed());
}

#[test]
fn a_field_draft_replaces_the_one_before_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    set(&db, card, Some(typed()));
    let next = vec![("Word".to_owned(), "perro".to_owned())];
    set(&db, card, Some(next.clone()));
    assert_eq!(field_draft(&db, card), next);
}

#[test]
fn clearing_a_field_draft_leaves_none() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    set(&db, card, Some(typed()));
    set(&db, card, None);
    assert_eq!(field_draft(&db, card), []);
}

#[test]
fn saving_the_fields_drops_both_drafts() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    set(&db, card, Some(typed()));
    let text = Command::SetDraft {
        card,
        text: Some("typing".into()),
    };
    db.apply(&text, 0).expect("draft");
    let save = Command::SetFields {
        card,
        fields: typed(),
    };
    db.apply(&save, 0).expect("save");
    assert_eq!(field_draft(&db, card), []);
    assert_eq!(db.draft(card).expect("draft"), None);
}

#[test]
fn deleting_a_card_for_good_drops_its_field_draft() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    set(&db, card, Some(typed()));
    db.apply(&Command::TrashCard { id: card }, 1)
        .expect("trash");
    assert_eq!(field_draft(&db, card), typed(), "Trash keeps it");
    db.apply(&Command::EmptyTrash, 2).expect("empty");
    assert_eq!(field_draft(&db, card), []);
}

#[test]
fn a_draft_write_publishes_no_snapshot() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(dir.path());
    let card = card(&db);
    let store =
        Handle::spawn(db, Box::new(TestClock::new(0)), Arc::new(|| {})).expect("spawn the worker");
    let answer = |command: Command| {
        store.submit(command).expect("sent");
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Some(event) = store.poll().pop() {
                return event.result.expect("applied");
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no answer");
    };
    let before = store.snapshot().revision;
    for command in [
        Command::SetDraft {
            card,
            text: Some("typing".into()),
        },
        Command::SetFieldDraft {
            card,
            fields: Some(typed()),
        },
        Command::SetFieldDraft { card, fields: None },
        Command::SetDraft { card, text: None },
    ] {
        let name = command.name();
        answer(command);
        assert_eq!(store.snapshot().revision, before, "{name} read the library");
    }

    // The worker still publishes what the library shows.
    answer(Command::SetPinned { card, pinned: true });
    assert!(store.snapshot().revision > before);
}
