//! Card names at rest: how they survive an upgrade, how links find them, and how long that takes.

use super::*;
use crate::store::db::{CARDS_NAMING, COLLIDING_NAMES, NAMED_ANYWHERE, NAMED_IN_DECK};

fn save(db: &Db, id: Id, markdown: &str) {
    db.apply(
        &Command::SaveCard {
            id,
            markdown: markdown.to_string(),
        },
        0,
    )
    .expect("save");
}

fn rename_deck(db: &Db, id: Id, name: &str, now_ms: i64) {
    db.apply(
        &Command::RenameDeck {
            id,
            name: name.to_string(),
        },
        now_ms,
    )
    .expect("rename the deck");
}

fn backlinks_of(db: &Db, card: Id) -> Vec<Id> {
    db.backlinks(card)
        .expect("backlinks")
        .into_iter()
        .map(|link| link.id)
        .collect()
}

#[test]
fn renaming_a_deck_leaves_untemplated_cards_untouched() {
    let dir = TempDir::new().expect("temp dir");
    let mut db = open_temp(&dir);
    let deck = deck(&mut db, "Spanish");
    let first = card(&mut db, deck, "gato\n---\ncat");
    let twin = card(&mut db, deck, "gato\n---\ntomcat");
    // The plain name is free again, so any pass over the twin would take the suffix off.
    save(&db, first, "perro\n---\ndog");
    assert_eq!(name_of(&db, twin), "gato (2)");

    rename_deck(&db, deck, "Español", NOON);

    assert_eq!(
        name_of(&db, twin),
        "gato (2)",
        "a card with no template says nothing about its deck, so the rename passes it by"
    );
    let cards = db.snapshot().expect("snapshot").cards;
    assert!(cards.iter().all(|card| card.updated_at == 0));
}

#[test]
fn a_deck_name_reaches_templated_cards() {
    let dir = TempDir::new().expect("temp dir");
    let mut db = open_temp(&dir);
    let deck = deck(&mut db, "Spanish");
    let inherits = card(&mut db, deck, "gato");
    let own = card(&mut db, deck, "perro");
    for card in [inherits, own] {
        // Text typed by hand is kept, and saving a field hands it to the template.
        let fields = vec![("Word".to_string(), String::new())];
        db.apply(&Command::SetFields { card, fields }, 0)
            .expect("fields");
    }
    for (command, what) in [
        (
            Command::SetCardTemplate {
                card: own,
                template: Some("own <<Deck>>".to_string()),
                name: None,
            },
            "card template",
        ),
        (
            Command::SetDeckTemplate {
                deck,
                template: Some("from <<Deck>>".to_string()),
            },
            "deck template",
        ),
    ] {
        db.apply(&command, 0).expect(what);
    }

    rename_deck(&db, deck, "Español", NOON);

    assert_eq!(name_of(&db, inherits), "from Español");
    assert_eq!(name_of(&db, own), "own Español");
}

#[test]
fn an_upgraded_library_keeps_every_name() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let mut db = Db::open(&path).expect("open");
    let deck = deck(&mut db, "Mixed");
    let accented = card(&mut db, deck, "Éclair\n---\npastry");
    for text in ["eclair\n---\nagain", "ÉCLAIR", "Привет\n---\nhello", "猫"] {
        card(&mut db, deck, text);
    }
    let referrer = card(
        &mut db,
        deck,
        "Notes\n---\n[[ECLAIR]], [[ПРИВЕТ]] and [[Später]]",
    );
    let read = |db: &Db| {
        let mut cards = db.snapshot().expect("snapshot").cards;
        cards.sort_by_key(|card| card.id);
        cards
            .into_iter()
            .map(|card| (card.name, card.references, card.backlinks))
            .collect::<Vec<_>>()
    };
    let before = read(&db);
    assert_eq!(
        before.iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
        [
            "Éclair",
            "eclair (2)",
            "ÉCLAIR (3)",
            "Привет",
            "猫",
            "Notes"
        ]
    );
    assert_eq!(backlinks_of(&db, accented), [referrer]);
    rewind_for_test(db.connection_for_test(), 12);
    drop(db);

    let mut db = Db::open(&path).expect("upgrade");
    assert_eq!(read(&db), before, "every name and every link is as it was");
    let folded_names = db
        .connection_for_test()
        .prepare("SELECT folded_name FROM card ORDER BY id")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<Vec<String>, _>>()
        .expect("rows");
    assert_eq!(
        folded_names,
        before.iter().map(|row| folded(&row.0)).collect::<Vec<_>>()
    );

    let taken = card(&mut db, deck, "éclair");
    assert_eq!(
        name_of(&db, taken),
        "éclair (4)",
        "old names are still taken"
    );
    let late = card(&mut db, deck, "spater\n---\nlater");
    assert_eq!(
        backlinks_of(&db, late),
        [referrer],
        "a link nothing answered before the upgrade is found after it"
    );
}

#[test]
fn a_link_written_before_its_card_resolves_when_it_arrives() {
    let dir = TempDir::new().expect("temp dir");
    let mut db = open_temp(&dir);
    let deck = deck(&mut db, "Biology");
    let referrer = card(&mut db, deck, "Notes\n---\nSee [[KREBS cycle]]");
    let target = card(&mut db, deck, "Krebs cycle\n---\nThe second stage");
    assert_eq!(backlinks_of(&db, target), [referrer]);

    save(&db, referrer, "Notes\n---\nNothing to see");
    save(&db, target, "Glycolysis\n---\nThe first stage");
    save(&db, target, "Krebs cycle\n---\nThe second stage");
    assert!(
        backlinks_of(&db, target).is_empty(),
        "a link taken out of the text is forgotten with it"
    );
}

#[test]
fn a_trashed_card_holds_its_name_without_answering_to_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut db = open_temp(&dir);
    let deck = deck(&mut db, "Biology");
    let trashed = card(&mut db, deck, "Krebs cycle\n---\nThe second stage");
    db.apply(&Command::TrashCard { id: trashed }, NOON)
        .expect("trash");

    let twin = card(&mut db, deck, "Krebs cycle\n---\nAgain");
    assert_eq!(name_of(&db, twin), "Krebs cycle (2)");
    let referrer = card(&mut db, deck, "Notes\n---\nSee [[Krebs cycle]]");
    assert!(summary_references(&db, referrer).is_empty());
}

#[test]
fn every_name_lookup_uses_an_index() {
    let dir = TempDir::new().expect("temp dir");
    let db = open_temp(&dir);
    for (sql, index) in [
        (
            NAMED_IN_DECK,
            "card_deck_folded_name (deck_id=? AND folded_name=?)",
        ),
        (NAMED_ANYWHERE, "card_folded_name (folded_name=?)"),
        (
            COLLIDING_NAMES,
            "card_deck_folded_name (deck_id=? AND folded_name>? AND folded_name<?)",
        ),
        (CARDS_NAMING, "reference_name_folded (folded_name=?)"),
    ] {
        let mut plan = db
            .connection_for_test()
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .expect("prepare");
        let mut rows = plan.raw_query();
        let mut steps = Vec::new();
        while let Some(row) = rows.next().expect("a plan row") {
            steps.push(row.get::<_, String>(3).expect("the detail"));
        }
        assert!(
            steps.len() == 1 && steps[0].starts_with("SEARCH") && steps[0].ends_with(index),
            "{sql}: {steps:?}"
        );
    }
}

fn summary_references(db: &Db, id: Id) -> Vec<CardRef> {
    let cards = db.snapshot().expect("snapshot").cards;
    let card = cards.into_iter().find(|card| card.id == id);
    card.expect("the card is in the snapshot").references
}

/// Run with `cargo test --release -p typr-core --lib naming_speed -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, read by a person"]
fn naming_speed() {
    let import = |label: &str, cards: usize, text: &dyn Fn(usize) -> String| {
        let dir = TempDir::new().expect("temp dir");
        let mut db = open_temp(&dir);
        let deck = deck(&mut db, "Big");
        let source = dir.path().join("cards.csv");
        let rows = (0..cards).map(|n| format!("x,2,,,\"{}\n---\nanswer\"\n", text(n)));
        let csv = format!(
            "deck,sides,tags,fields,markdown\n{}",
            rows.collect::<String>()
        );
        std::fs::write(&source, csv).expect("write the source");
        let started = Instant::now();
        db.apply(&Command::ImportCsv { deck, source }, 0)
            .expect("import");
        println!("import {cards} {label}: {:?}", started.elapsed());
        let started = Instant::now();
        rename_deck(&db, deck, "Bigger", 1);
        println!(
            "rename the deck of {cards} {label}: {:?}",
            started.elapsed()
        );
    };
    import("distinct cards", 10_000, &|n| format!("Fresh {n}"));
    for cards in [1_000, 10_000] {
        import("cards with one first line", cards, &|n| {
            format!("Translate:\nw{n}")
        });
    }
}
