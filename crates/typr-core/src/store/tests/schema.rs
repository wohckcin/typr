//! Opening a file: migrations, refusals and drafts that outlive a restart.

use super::*;
use crate::store::SchemaFacts;

#[test]
fn a_fresh_database_applies_every_migration_exactly_once() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");

    assert_eq!(
        schema_version_at_free(&path),
        0,
        "a file that does not exist yet is version 0"
    );
    {
        Db::open(&path).expect("first open");
    }
    assert_eq!(schema_version_at(&path), CURRENT_VERSION);

    // A second open must not re-apply anything: re-running `CREATE TABLE` would fail.
    {
        Db::open(&path).expect("second open");
    }
    assert_eq!(schema_version_at(&path), CURRENT_VERSION);
}

/// A path with no file behind it reads as schema version 0.
fn schema_version_at_free(path: &Path) -> i64 {
    if path.exists() {
        schema_version_at(path)
    } else {
        0
    }
}

#[test]
fn a_file_that_is_not_a_database_is_reported_and_left_alone() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let contents = b"this file belongs to something else";
    std::fs::write(&path, contents).expect("write");

    let error = Db::open(&path).expect_err("not a database");
    let StoreError::Unreadable {
        path: named,
        source,
    } = &error
    else {
        panic!("a file that is not a library says which file: {error}");
    };
    assert_eq!(*named, path, "the error names the file it could not read");
    assert!(
        source.to_string().contains("not a database"),
        "the reason travels with it: {source}"
    );
    assert_eq!(std::fs::read(&path).expect("read back"), contents);
}

#[test]
fn a_database_from_a_newer_build_is_refused_byte_for_byte() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    Db::open(&path).expect("create");
    {
        let conn = Connection::open(&path).expect("open for bump");
        conn.pragma_update(None, "user_version", CURRENT_VERSION + 1)
            .expect("bump");
    }
    let before = std::fs::read(&path).expect("read before");

    let error = Db::open(&path).expect_err("too new");
    assert!(
        matches!(error, StoreError::TooNew { found, supported } if found == CURRENT_VERSION + 1 && supported == CURRENT_VERSION),
        "{error}"
    );
    assert_eq!(std::fs::read(&path).expect("read after"), before);
}

#[test]
fn a_negative_schema_version_is_refused() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    {
        let conn = rusqlite::Connection::open(&path).expect("a raw connection");
        conn.pragma_update(None, "user_version", -1i64)
            .expect("a nonsense version");
    }

    match Db::open(&path) {
        Err(StoreError::Corrupt { version }) => assert_eq!(version, -1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unsaved_draft_survives_reopening_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite3");
    {
        let db = Db::open(&path).unwrap();
        db.apply(
            &Command::SetDraft {
                card: 0,
                text: Some("half a card".to_string()),
            },
            NOON,
        )
        .unwrap();
    }

    let db = Db::open(&path).unwrap();
    assert_eq!(
        db.draft(0).unwrap().as_deref(),
        Some("half a card"),
        "the draft is still there"
    );

    db.apply(
        &Command::SetDraft {
            card: 0,
            text: None,
        },
        NOON,
    )
    .unwrap();
    assert_eq!(
        db.draft(0).unwrap(),
        None,
        "and it is cleared once the card exists"
    );

    let deck = match db
        .apply(
            &Command::CreateDeck {
                parent: None,
                name: "Deck".into(),
            },
            NOON,
        )
        .unwrap()
    {
        Outcome::Deck(id) => id,
        other => panic!("expected a deck, got {other:?}"),
    };
    db.apply(
        &Command::SetDraft {
            card: 0,
            text: Some("draft of a new card".into()),
        },
        NOON,
    )
    .unwrap();
    let card = match db
        .apply(
            &Command::CreateCard {
                deck,
                markdown: "draft of a new card".into(),
            },
            NOON,
        )
        .unwrap()
    {
        Outcome::Card(id) => id,
        other => panic!("expected a card, got {other:?}"),
    };
    assert_eq!(
        db.draft(0).unwrap(),
        None,
        "creating the card consumes the draft"
    );
    assert_eq!(db.draft(card).unwrap(), None);
}

#[test]
fn a_library_from_before_the_view_gains_it_on_open() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let db = Db::open(&path).expect("open");
    db.apply(
        &Command::CreateDeck {
            parent: None,
            name: "Keep".to_string(),
        },
        0,
    )
    .expect("deck");
    drop(db);

    // Put the file back to the state a v2 build wrote: no view, version two.
    let conn = Connection::open(&path).expect("open raw");
    rewind_for_test(&conn, 2);
    drop(conn);

    let db = Db::open(&path).expect("reopen");
    assert_eq!(schema_version_at(&path), CURRENT_VERSION);
    assert_eq!(
        db.new_prompts(0, 0, 1, None)
            .expect("the view answers")
            .len(),
        0,
        "a deck with no cards has nothing studyable"
    );
}

#[test]
fn every_card_that_existed_gains_a_name() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let db = Db::open(&path).expect("open");
    let deck = match db
        .apply(
            &Command::CreateDeck {
                parent: None,
                name: "Biology".to_string(),
            },
            0,
        )
        .expect("deck")
    {
        Outcome::Deck(id) => id,
        other => panic!("expected a deck: {other:?}"),
    };
    let make = |db: &Db, markdown: &str| match db
        .apply(
            &Command::CreateCard {
                deck,
                markdown: markdown.to_string(),
            },
            0,
        )
        .expect("card")
    {
        Outcome::Card(id) => id,
        other => panic!("expected a card: {other:?}"),
    };
    // Padded, because a name is the first side as a reader sees it, not as it was typed.
    let padded = make(&db, "  Krebs cycle  \n---\nThe second stage");
    let named = make(&db, "Introduction\n---\nThe first");
    let twin = make(&db, "Introduction\n---\nThe second");
    let diagram = match db
        .apply(
            &Command::CreateDiagram {
                deck,
                image: "plate.png".to_string(),
                caption: "The heart".to_string(),
            },
            0,
        )
        .expect("diagram")
    {
        Outcome::Card(id) => id,
        other => panic!("expected a card: {other:?}"),
    };
    drop(db);

    // Put the file back to the state a v8 build wrote: no name column, version eight.
    let conn = Connection::open(&path).expect("open raw");
    rewind_for_test(&conn, 8);
    drop(conn);

    let db = Db::open(&path).expect("reopen");
    assert_eq!(
        name_of(&db, padded),
        "Krebs cycle",
        "the backfill takes the first side, trimmed"
    );
    assert_eq!(name_of(&db, named), "Introduction");
    assert_eq!(
        name_of(&db, twin),
        "Introduction (2)",
        "two cards of one name in one deck are told apart, oldest keeps the plain name"
    );
    assert_eq!(
        name_of(&db, diagram),
        "",
        "a diagram has no text, so it has no name — never its caption"
    );
    assert!(
        db.snapshot()
            .expect("snapshot")
            .cards
            .iter()
            .all(|card| card.kind == CardKind::Diagram || !card.name.is_empty()),
        "every card that has text arrives named"
    );
}

#[test]
fn opening_reports_what_the_schema_did() {
    let dir = TempDir::new().expect("temp dir");
    let db = open_temp(&dir);
    assert_eq!(
        db.schema_facts(),
        SchemaFacts {
            found: 0,
            written: CURRENT_VERSION,
            applied: usize::try_from(CURRENT_VERSION).expect("a version that fits"),
        }
    );
    drop(db);

    let reopened = open_temp(&dir);
    assert_eq!(
        reopened.schema_facts(),
        SchemaFacts {
            found: CURRENT_VERSION,
            written: CURRENT_VERSION,
            applied: 0,
        },
        "a second open migrates nothing and says so"
    );
}

#[test]
fn a_library_from_one_version_back_reports_the_step_it_ran() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    drop(Db::open(&path).expect("create"));
    let raw = Connection::open(&path).expect("raw");
    rewind_for_test(&raw, CURRENT_VERSION - 1);

    let db = Db::open(&path).expect("reopen");
    assert_eq!(
        db.schema_facts(),
        SchemaFacts {
            found: CURRENT_VERSION - 1,
            written: CURRENT_VERSION,
            applied: 1,
        }
    );
}

#[test]
fn a_library_from_before_hidden_text_gains_the_column() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let db = Db::open(&path).expect("open");
    let deck = match db
        .apply(
            &Command::CreateDeck {
                parent: None,
                name: "Biology".to_string(),
            },
            0,
        )
        .expect("deck")
    {
        Outcome::Deck(id) => id,
        other => panic!("expected a deck: {other:?}"),
    };
    let card = match db
        .apply(
            &Command::CreateCard {
                deck,
                // A card a library from before hidden text could actually hold: two sides and
                // nothing that looks like a hidden span.
                markdown: "Which gland makes insulin?\n---\nThe pancreas.".to_string(),
            },
            0,
        )
        .expect("card")
    {
        Outcome::Card(id) => id,
        other => panic!("expected a card: {other:?}"),
    };
    let studyable = |db: &Db| {
        db.new_prompts(0, 0, 1, None)
            .expect("the view answers")
            .len()
    };
    let before = studyable(&db);
    drop(db);

    let conn = Connection::open(&path).expect("open raw");
    rewind_for_test(&conn, 3);
    drop(conn);

    let db = Db::open(&path).expect("reopen");
    let conn = db.connection_for_test();
    let columns: Vec<String> = {
        let mut statement = conn.prepare("PRAGMA table_info(card)").expect("pragma");
        statement
            .query_map([], |row| row.get::<_, String>(1))
            .expect("rows")
            .map(|name| name.expect("a column name"))
            .collect()
    };
    assert!(
        columns.iter().any(|name| name == "has_cloze"),
        "the column arrives: {columns:?}"
    );
    let cloze: i64 = conn
        .query_row("SELECT has_cloze FROM card WHERE id = ?1", [card], |row| {
            row.get(0)
        })
        .expect("the card's flag");
    assert_eq!(
        cloze, 0,
        "the flag starts clear: only a save can mark hidden text, because a plain `{{` search \
         would also match a fence"
    );
    assert_eq!(
        db.prompt_keys(card).expect("keys"),
        vec!["fwd".to_string(), "rev".to_string()],
        "an older library keeps its forward prompt and gains the reverse one the backfill writes"
    );
    assert_eq!(
        studyable(&db),
        before,
        "the view reports the same rows it did before the column arrived"
    );
}

#[test]
fn the_widened_view_still_hides_archived_and_trashed_cards() {
    let dir = TempDir::new().expect("temp dir");
    let db = open_temp(&dir);
    let conn = db.connection_for_test();
    conn.execute_batch(
        r#"
        INSERT INTO deck (id, parent_id, name, archived) VALUES (1, NULL, 'Live', 0);
        INSERT INTO deck (id, parent_id, name, archived) VALUES (2, NULL, 'Gone', 1);
        INSERT INTO deck (id, parent_id, name, archived) VALUES (3, 2, 'Under gone', 0);
        INSERT INTO card (id, deck_id, markdown, sides, archived, trashed_at, search_text, created_at, updated_at, has_cloze)
            VALUES (1, 1, 'The {{hormone}} acts.', 1, 0, NULL, '', 0, 0, 1);
        INSERT INTO card (id, deck_id, markdown, sides, archived, trashed_at, search_text, created_at, updated_at, has_cloze)
            VALUES (2, 1, 'The {{hormone}} acts.', 1, 0, 7, '', 0, 0, 1);
        INSERT INTO card (id, deck_id, markdown, sides, archived, trashed_at, search_text, created_at, updated_at, has_cloze)
            VALUES (3, 1, 'The {{hormone}} acts.', 1, 1, NULL, '', 0, 0, 1);
        INSERT INTO card (id, deck_id, markdown, sides, archived, trashed_at, search_text, created_at, updated_at, has_cloze)
            VALUES (4, 3, 'The {{hormone}} acts.', 1, 0, NULL, '', 0, 0, 1);
        INSERT INTO card (id, deck_id, markdown, sides, archived, trashed_at, search_text, created_at, updated_at, has_cloze)
            VALUES (5, 1, 'front', 1, 0, NULL, '', 0, 0, 0);
        INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
            VALUES (1, 'cloze:0', 'learn', NULL, 0, 0, 0);
        INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
            VALUES (2, 'cloze:0', 'learn', NULL, 0, 0, 0);
        INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
            VALUES (3, 'cloze:0', 'learn', NULL, 0, 0, 0);
        INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
            VALUES (4, 'cloze:0', 'learn', NULL, 0, 0, 0);
        INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
            VALUES (5, 'cloze:0', 'learn', NULL, 0, 0, 0);
        "#,
    )
    .expect("the fixture");

    let studyable: Vec<Id> = db
        .new_prompts(0, 0, 1, None)
        .expect("the view answers")
        .into_iter()
        .map(|prompt| prompt.card)
        .collect();
    assert_eq!(
        studyable,
        [1],
        "only the live one-sided hidden-text card is studyable"
    );
}

#[test]
fn a_stale_prompt_on_a_one_sided_card_is_not_studyable() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    // A card that was two-sided, then edited down to one side whose only `{{` sits inside a
    // fence: the parser reads one side, while the text still matches a plain `{{` search. Its
    // `fwd` prompt survives, because syncing prompts never deletes one.
    {
        let db = Db::open(&path).expect("open");
        db.apply(
            &Command::CreateDeck {
                parent: None,
                name: "Deck".to_string(),
            },
            0,
        )
        .expect("deck");
        db.connection_for_test()
            .execute_batch(
                "INSERT INTO card
                    (id, deck_id, markdown, search_text, sides, has_cloze, created_at, updated_at)
                 VALUES (1, 1, '```\n{{x}}\n```\nand a note line', '', 1, 0, 0, 0);
                 INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
                 VALUES (1, 'fwd', 'learn', NULL, 0, 0, 0);",
            )
            .expect("rows");
        rewind_for_test(db.connection_for_test(), 3);
    }

    let db = Db::open(&path).expect("reopen");
    assert_eq!(
        schema_version_at(&path),
        crate::store::schema::CURRENT_VERSION,
        "every later step ran"
    );

    assert!(
        db.new_prompts(0, 0, 1, None).expect("new").is_empty(),
        "a one-sided card is a note, whatever its text contains"
    );
    assert!(
        db.due_prompts(0, 0, 1, None).expect("due").is_empty(),
        "and it is never due either"
    );
}

#[test]
fn a_library_from_before_reverse_gains_the_columns() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    {
        let db = Db::open(&path).expect("open");
        let deck = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Deck".to_string(),
                },
                0,
            )
            .expect("deck")
        {
            Outcome::Deck(id) => id,
            other => panic!("creating a deck: {other:?}"),
        };
        // Written before V5 existed: a two-sided card and a note, and no `rev` row for either.
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "front\n---\nback".to_string(),
            },
            0,
        )
        .expect("two-sided card");
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "a note".to_string(),
            },
            0,
        )
        .expect("note");
        rewind_for_test(db.connection_for_test(), 4);
    }

    let db = Db::open(&path).expect("reopen");
    let deck_columns = columns(&db, "deck");
    assert!(
        deck_columns.contains(&"reverse".to_string()),
        "{deck_columns:?}"
    );
    let card_columns = columns(&db, "card");
    assert!(
        card_columns.contains(&"reverse".to_string()),
        "{card_columns:?}"
    );

    let default: String = db
        .connection_for_test()
        .query_row(
            "SELECT value FROM settings WHERE key = 'reverse_default'",
            [],
            |row| row.get(0),
        )
        .expect("the library default");
    assert_eq!(default, "0", "reverse is off until asked for");

    // The backfill: a card written before reverse existed already claims its reverse prompt, so
    // turning reverse on queues what is already in the library instead of waiting for a re-save.
    let rev_cards: Vec<Id> = {
        let mut stmt = db
            .connection_for_test()
            .prepare("SELECT card_id FROM prompt WHERE key = 'rev' ORDER BY card_id")
            .expect("statement");
        let rows = stmt.query_map([], |row| row.get(0)).expect("query");
        rows.collect::<Result<Vec<Id>, _>>().expect("rows")
    };
    let two_sided: Id = db
        .connection_for_test()
        .query_row("SELECT id FROM card WHERE sides >= 2", [], |row| row.get(0))
        .expect("the two-sided card");
    assert_eq!(
        rev_cards,
        vec![two_sided],
        "the two-sided card gains a reverse prompt and the note does not"
    );
}

#[test]
fn a_reverse_prompt_queues_only_where_reverse_is_on() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open_temp(&dir);
    let conn = db.connection_for_test();
    // A library default of off, one deck on, one deck off under it, and deck 3 and 4 inheriting.
    conn.execute_batch(
        "INSERT INTO deck (id, parent_id, name, archived, reverse) VALUES
            (1, NULL, 'library', 0, NULL),
            (2, 1,    'on',      0, 1),
            (3, 2,    'inherits on',  0, NULL),
            (4, 2,    'off',     0, 0),
            (5, 1,    'inherits the default', 0, NULL);
         INSERT INTO card
            (id, deck_id, markdown, search_text, sides, has_cloze, created_at, updated_at)
         VALUES
            (1, 2, 'front\n---\nback', '', 2, 0, 0, 0),
            (2, 2, 'front\n---\nback', '', 2, 0, 0, 0),
            (3, 3, 'front\n---\nback', '', 2, 0, 0, 0),
            (4, 4, 'front\n---\nback', '', 2, 0, 0, 0),
            (5, 5, 'front\n---\nback', '', 2, 0, 0, 0);
         UPDATE card SET reverse = 0 WHERE id = 2;
         INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
         SELECT id, 'rev', 'learn', NULL, 0, 0, 0 FROM card;",
    )
    .expect("rows");

    assert_eq!(
        reverse_prompts(&db),
        vec![1, 3],
        "a deck that turns reverse on reaches its inheriting children, not its overridden one"
    );

    conn.execute_batch("UPDATE card SET reverse = 1 WHERE id = 4")
        .expect("the card setting wins");
    assert_eq!(reverse_prompts(&db), vec![1, 3, 4]);

    conn.execute_batch("UPDATE settings SET value = '1' WHERE key = 'reverse_default'")
        .expect("the library default");
    assert_eq!(
        reverse_prompts(&db),
        vec![1, 3, 4, 5],
        "the library default reaches the deck that inherits it, not the card that says off"
    );

    conn.execute_batch("UPDATE settings SET value = '0' WHERE key = 'reverse_default'")
        .expect("the default again");
    assert_eq!(reverse_prompts(&db), vec![1, 3, 4]);
}

#[test]
fn a_hidden_text_card_still_queues_after_the_reverse_migration() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    {
        let db = Db::open(&path).expect("open");
        db.apply(
            &Command::CreateDeck {
                parent: None,
                name: "Deck".to_string(),
            },
            0,
        )
        .expect("deck");
        // A one-sided card holding hidden text: studyable through its group, never through `rev`,
        // which needs two sides whatever the reverse settings say.
        db.apply(
            &Command::CreateCard {
                deck: 1,
                markdown: "The {{1::gland}} is small.".to_string(),
            },
            0,
        )
        .expect("card");
        db.connection_for_test()
            .execute_batch("UPDATE settings SET value = '1' WHERE key = 'reverse_default'")
            .expect("reverse on for the whole library");
        rewind_for_test(db.connection_for_test(), 4);
    }

    let db = Db::open(&path).expect("reopen");
    assert_eq!(
        keys_for(&db, 1),
        vec!["cloze:1".to_string()],
        "the migration keeps the hidden-text clause it copies"
    );
}

/// The `reverse` prompt card ids the view admits, in id order.
fn reverse_prompts(db: &Db) -> Vec<Id> {
    let mut statement = db
        .connection_for_test()
        .prepare("SELECT card_id FROM studyable_prompt WHERE key = 'rev' ORDER BY card_id")
        .expect("prepare");
    statement
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<Vec<Id>, _>>()
        .expect("rows")
}

#[test]
fn a_library_from_before_diagrams_reads_as_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let before = {
        let db = Db::open(&path).expect("open");
        let deck = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Deck".to_string(),
                },
                0,
            )
            .expect("deck")
        {
            Outcome::Deck(id) => id,
            other => panic!("creating a deck: {other:?}"),
        };
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "front\n---\nback".to_string(),
            },
            0,
        )
        .expect("two-sided card");
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "a note".to_string(),
            },
            0,
        )
        .expect("note");
        // Written before V6 existed: no kind, no image, no caption, and no mask table at all.
        rewind_for_test(db.connection_for_test(), 5);
        let mut statement = db
            .connection_for_test()
            .prepare("SELECT card_id, key FROM studyable_prompt ORDER BY card_id, key")
            .expect("prepare");
        statement
            .query_map([], |row| {
                Ok((row.get::<_, Id>(0)?, row.get::<_, String>(1)?))
            })
            .expect("query")
            .collect::<Result<Vec<(Id, String)>, _>>()
            .expect("rows")
    };

    let db = Db::open(&path).expect("reopen");
    let card_columns = columns(&db, "card");
    for column in ["kind", "image", "caption"] {
        assert!(
            card_columns.contains(&column.to_string()),
            "{column} missing from {card_columns:?}"
        );
    }

    let kinds: Vec<String> = {
        let mut statement = db
            .connection_for_test()
            .prepare("SELECT kind FROM card ORDER BY id")
            .expect("prepare");
        statement
            .query_map([], |row| row.get(0))
            .expect("query")
            .collect::<Result<Vec<String>, _>>()
            .expect("rows")
    };
    assert_eq!(kinds, vec!["text".to_string(), "text".to_string()]);

    let pictures: i64 = db
        .connection_for_test()
        .query_row(
            "SELECT COUNT(*) FROM card WHERE image IS NOT NULL OR caption IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(
        pictures, 0,
        "a card from before the split carries no picture"
    );

    let after: Vec<(Id, String)> = {
        let mut statement = db
            .connection_for_test()
            .prepare("SELECT card_id, key FROM studyable_prompt ORDER BY card_id, key")
            .expect("prepare");
        statement
            .query_map([], |row| {
                Ok((row.get::<_, Id>(0)?, row.get::<_, String>(1)?))
            })
            .expect("query")
            .collect::<Result<Vec<(Id, String)>, _>>()
            .expect("rows")
    };
    assert_eq!(after, before, "the queue is the same on both sides of V6");
    assert!(!after.is_empty(), "the two-sided card still queues");
}

#[test]
fn a_one_sided_diagram_card_queues_while_a_one_sided_text_card_does_not() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open_temp(&dir);
    db.connection_for_test()
        .execute_batch(
            "INSERT INTO deck (id, parent_id, name, archived) VALUES (1, NULL, 'library', 0);
             INSERT INTO card
                (id, deck_id, kind, image, caption, markdown, search_text, sides, has_cloze,
                 created_at, updated_at)
             VALUES
                (1, 1, 'diagram', 'plate.png', 'A plate', '', '', 1, 0, 0, 0),
                (2, 1, 'text', NULL, NULL, 'a note', 'a note', 1, 0, 0, 0);
             INSERT INTO mask (card_id, group_no, x, y, w, h)
             VALUES (1, 1, 0.1, 0.1, 0.2, 0.2);
             INSERT INTO prompt (card_id, key, phase, due_at, interval_ms, reps, lapses)
             VALUES (1, 'mask:1', 'learn', NULL, 0, 0, 0),
                    (2, 'fwd', 'learn', NULL, 0, 0, 0);",
        )
        .expect("rows");

    assert_eq!(
        keys_for(&db, 1),
        vec!["mask:1".to_string()],
        "a diagram card is studyable on its image alone"
    );
    assert!(
        keys_for(&db, 2).is_empty(),
        "a one-sided text card is still a note"
    );
}

/// Every key the view admits for one card, in key order.
fn keys_for(db: &Db, card: Id) -> Vec<String> {
    let mut statement = db
        .connection_for_test()
        .prepare("SELECT key FROM studyable_prompt WHERE card_id = ?1 ORDER BY key")
        .expect("prepare");
    statement
        .query_map([card], |row| row.get(0))
        .expect("query")
        .collect::<Result<Vec<String>, _>>()
        .expect("rows")
}

/// An older build wrote every card's text itself; V7 adds the columns and the table that could
/// make a card's text come from a template, and must change nothing for a library that has none.
#[test]
fn a_library_from_before_templates_renders_as_before() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let before = {
        let db = Db::open(&path).expect("open");
        let deck = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Deck".to_string(),
                },
                0,
            )
            .expect("deck")
        {
            Outcome::Deck(id) => id,
            other => panic!("creating a deck: {other:?}"),
        };
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "front\n---\nback".to_string(),
            },
            0,
        )
        .expect("two-sided card");
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "a note".to_string(),
            },
            0,
        )
        .expect("note");
        // Written before V7 existed: no template column anywhere and no field table.
        rewind_for_test(db.connection_for_test(), 6);
        capture(&db)
    };

    let db = Db::open(&path).expect("reopen");
    assert!(
        columns(&db, "card").contains(&"template".to_string()),
        "the card lost its template column"
    );
    assert!(
        columns(&db, "deck").contains(&"template".to_string()),
        "the deck lost its template column"
    );
    assert!(columns(&db, "field").contains(&"value".to_string()));

    let templated: i64 = db
        .connection_for_test()
        .query_row(
            "SELECT (SELECT COUNT(*) FROM card WHERE template IS NOT NULL)
                  + (SELECT COUNT(*) FROM deck WHERE template IS NOT NULL)",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(templated, 0, "no card or deck inherits a template yet");
    let fields: i64 = db
        .connection_for_test()
        .query_row("SELECT COUNT(*) FROM field", [], |row| row.get(0))
        .expect("count");
    assert_eq!(fields, 0, "a card from before the fields has none");

    assert_eq!(
        capture(&db),
        before,
        "text, sides and queue are the same on both sides of V7"
    );
}

#[test]
fn a_library_from_before_views_keeps_its_list() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let before = {
        let db = Db::open(&path).expect("open");
        let deck = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Deck".to_string(),
                },
                0,
            )
            .expect("deck")
        {
            Outcome::Deck(id) => id,
            other => panic!("creating a deck: {other:?}"),
        };
        db.apply(
            &Command::CreateCard {
                deck,
                markdown: "front\n---\nback".to_string(),
            },
            0,
        )
        .expect("two-sided card");
        // Written before V8 existed: no pins anywhere and no view table.
        rewind_for_test(db.connection_for_test(), 7);
        assert_eq!(schema_version_at(&path), 7, "the file is a version-7 one");
        capture(&db)
    };

    let db = Db::open(&path).expect("reopen");
    assert!(
        columns(&db, "card").contains(&"pinned".to_string()),
        "the card lost its pinned column"
    );
    assert!(
        columns(&db, "view").contains(&"sort_key".to_string()),
        "the view table arrived without its order"
    );
    let pinned: i64 = db
        .connection_for_test()
        .query_row("SELECT COUNT(*) FROM card WHERE pinned <> 0", [], |row| {
            row.get(0)
        })
        .expect("count");
    assert_eq!(pinned, 0, "no card from before the pins is pinned");
    assert_eq!(
        capture(&db),
        before,
        "text, sides and queue are the same on both sides of V8"
    );
    let snapshot = db.snapshot().expect("snapshot");
    assert!(
        snapshot.views.is_empty(),
        "a library from before has no views"
    );
    assert!(
        snapshot.cards.iter().all(|card| !card.pinned),
        "and no card of it is pinned"
    );
}

/// What a card's text and its prompts are, for comparing a library across a migration.
fn capture(db: &Db) -> Vec<(Id, String, i64, String)> {
    let mut statement = db
        .connection_for_test()
        .prepare(
            "SELECT c.id, c.markdown, c.sides, COALESCE(p.keys, '')
             FROM card c LEFT JOIN (
                 SELECT card_id, GROUP_CONCAT(key, ',') AS keys
                 FROM studyable_prompt GROUP BY card_id
             ) p ON p.card_id = c.id
             ORDER BY c.id",
        )
        .expect("prepare");
    statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Id>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows")
}

/// The column names of one table, as SQLite reports them.
fn columns(db: &Db, table: &str) -> Vec<String> {
    let mut statement = db
        .connection_for_test()
        .prepare(&format!("PRAGMA table_info({table})"))
        .expect("prepare");
    statement
        .query_map([], |row| row.get(1))
        .expect("query")
        .collect::<Result<Vec<String>, _>>()
        .expect("rows")
}

#[test]
fn a_library_from_before_fsrs_keeps_its_schedules() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let before = {
        let mut db = Db::open(&path).expect("open");
        let deck = deck(&mut db, "Spanish");
        let card = card(&mut db, deck, "gato\n---\ncat");
        // Written before V11 existed: no memory, and the fixed scheduler is the only one.
        db.apply(
            &Command::Grade {
                card,
                key: "fwd".to_string(),
                grade: Grade::Remembered,
                duration_ms: None,
            },
            1_700_000_000_000,
        )
        .expect("grade");
        rewind_for_test(db.connection_for_test(), 10);
        assert_eq!(schema_version_at(&path), 10, "the file is a version-10 one");
        capture(&db)
    };

    let db = Db::open(&path).expect("reopen");
    assert!(
        columns(&db, "prompt").contains(&"stability".to_string()),
        "the prompt lost its stability column"
    );
    assert!(columns(&db, "prompt").contains(&"difficulty".to_string()));
    let settings = db.settings().expect("settings");
    assert_eq!(
        settings.scheduler,
        crate::model::SchedulerKind::Fixed,
        "a library that never chose still schedules as it did"
    );
    assert_eq!(settings.retention, 90);
    assert_eq!(
        settings.weights,
        crate::schedule::fsrs::DEFAULT_WEIGHTS.to_vec()
    );
    assert_eq!(
        before,
        capture(&db),
        "and every schedule it had is untouched"
    );
}

#[test]
fn a_library_rewound_from_v11_gains_both_columns() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let before = {
        let mut db = Db::open(&path).expect("open");
        let deck = deck(&mut db, "Spanish");
        card(&mut db, deck, "gato\n---\ncat");
        rewind_for_test(db.connection_for_test(), 11);
        assert_eq!(schema_version_at(&path), 11, "the file is a version-11 one");
        capture(&db)
    };

    let db = Db::open(&path).expect("reopen");
    assert!(
        columns(&db, "deck").contains(&"view".to_string()),
        "the deck lost its view column"
    );
    assert!(
        columns(&db, "card").contains(&"position".to_string()),
        "the card lost its position column"
    );
    let indexed: i64 = db
        .connection_for_test()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'card_position'",
            [],
            |row| row.get(0),
        )
        .expect("the index lookup");
    assert_eq!(indexed, 1, "the order the column implies has no index");
    assert_eq!(before, capture(&db), "and every card is untouched");
}

#[test]
fn the_scheduler_defaults_to_fixed() {
    let dir = TempDir::new().expect("temp dir");
    let db = open_temp(&dir);
    let settings = db.settings().expect("settings");
    assert_eq!(settings.scheduler, crate::model::SchedulerKind::Fixed);
    assert_eq!(settings.retention, 90, "the model's default target");
    assert_eq!(
        settings.weights.len(),
        crate::schedule::fsrs::WEIGHT_COUNT,
        "with the published weights, not an empty list"
    );
}

#[test]
fn the_default_weights_are_what_the_migration_wrote() {
    let dir = TempDir::new().expect("temp dir");
    let db = open_temp(&dir);
    let written: String = db
        .connection_for_test()
        .query_row(
            "SELECT value FROM settings WHERE key = 'fsrs_weights'",
            [],
            |row| row.get(0),
        )
        .expect("the migrated row");
    assert_eq!(
        written,
        crate::schedule::fsrs::weight_text(&crate::schedule::fsrs::DEFAULT_WEIGHTS),
        "the migration's literal and the algorithm's constant have drifted apart"
    );
}

#[test]
fn an_upgrade_marks_only_a_view_whose_deck_is_gone() {
    // The view's deck before the upgrade, and after it. 999 is a deck that is not there.
    for (before, after) in [("NULL", None), ("999", Some(0)), ("live", Some(1))] {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("typr.sqlite3");
        let mut db = Db::open(&path).expect("open");
        let live = (before == "live").then(|| deck(&mut db, "Spanish"));
        let spec = ViewSpec {
            deck: live,
            ..ViewSpec::default()
        };
        let name = "Saved".to_string();
        db.apply(&Command::CreateView { spec, name }, 0)
            .expect("view");
        if before == "999" {
            db.connection_for_test()
                .execute("UPDATE view SET deck = 999", [])
                .expect("an older build left the id");
        }
        rewind_for_test(db.connection_for_test(), 14);
        drop(db);

        let db = Db::open(&path).expect("upgrade");
        let views = db.snapshot().expect("snapshot").views;
        assert_eq!(views[0].spec.deck, after, "{before}");
    }
}

#[test]
fn an_upgrade_tells_typed_text_from_rendered_text() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("typr.sqlite3");
    let mut db = Db::open(&path).expect("open");
    let set_template = |db: &Db, deck: Id, template: &str| {
        let template = Some(template.to_string());
        db.apply(&Command::SetDeckTemplate { deck, template }, 0)
            .expect("template");
    };
    let fill = |db: &Db, card: Id| {
        let fields = vec![("Word".to_string(), "gato".to_string())];
        db.apply(&Command::SetFields { card, fields }, 0)
            .expect("fields");
    };
    let plain = deck(&mut db, "Plain");
    let templated = deck(&mut db, "Templated");
    set_template(&db, templated, "Word: <<Word>>");
    let parent = Some(templated);
    let name = "Child".to_string();
    let Ok(Outcome::Deck(child)) = db.apply(&Command::CreateDeck { parent, name }, 0) else {
        panic!("no child deck");
    };
    let without_rows = card(&mut db, plain, "by hand");
    let with_rows = card(&mut db, plain, "by hand too");
    fill(&db, with_rows);
    let blank = card(&mut db, child, "");
    let filled = card(&mut db, templated, "");
    fill(&db, filled);
    let own = card(&mut db, plain, "");
    let template = Some("Own: <<Word>>".to_string());
    let command = Command::SetCardTemplate {
        card: own,
        template,
        name: None,
    };
    db.apply(&command, 0).expect("own template");
    rewind_for_test(db.connection_for_test(), 14);
    drop(db);

    let db = Db::open(&path).expect("upgrade");
    fill(&db, own);
    for deck in [plain, templated] {
        set_template(&db, deck, "Say <<Word>>");
    }
    let cards = db.snapshot().expect("snapshot").cards;
    let text = |id| {
        let card = cards.iter().find(|card| card.id == id).expect("card");
        card.markdown.as_str()
    };
    assert_eq!(text(without_rows), "by hand");
    assert_eq!(text(with_rows), "by hand too");
    assert_eq!(text(blank), "Say ");
    assert_eq!(text(filled), "Say gato");
    assert_eq!(text(own), "Own: gato");
}
