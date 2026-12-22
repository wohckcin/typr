use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use tempfile::TempDir;

use crate::error::StoreError;
use crate::model::*;
use crate::time::TestClock;

use super::db::Record;
use super::*;

mod cards;
mod names;
mod protocol;
mod review;
mod schema;
mod settings;
mod views;

/// Noon on a fixed day, so a study day and its bounds are unambiguous in tests.
const NOON: i64 = 1_768_089_600_000 + 13 * 60 * 60 * 1000;
const HOUR: i64 = 60 * 60 * 1000;

fn noop_waker() -> super::Waker {
    Arc::new(|| {})
}

fn open_temp(dir: &TempDir) -> Db {
    Db::open(&dir.path().join("typr.sqlite3")).expect("open")
}

fn spawn_temp(dir: &TempDir) -> Handle {
    Handle::spawn(
        open_temp(dir),
        Box::new(TestClock::new(1_700_000_000_000)),
        noop_waker(),
    )
    .expect("spawn")
}

/// Ids the snapshot's own filter keeps, which is what the library screen shows.
fn matching(db: &Db, query: &str, deck: Option<Id>, mode: CardMode) -> Vec<Id> {
    let snapshot = db.snapshot().expect("snapshot");
    snapshot
        .cards_matching(&ViewSpec {
            query: query.to_string(),
            deck,
            mode,
            ..ViewSpec::default()
        })
        .into_iter()
        .map(|card| card.id)
        .collect()
}

fn schema_version_at(path: &Path) -> i64 {
    Connection::open(path)
        .expect("open for version")
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version")
}

/// Take events until at least `count` have arrived, so a test never sleeps a fixed guess.
fn wait_for(store: &Handle, count: usize) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut events = Vec::new();
    while Instant::now() < deadline {
        events.extend(store.poll());
        if events.len() >= count {
            return events;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("only {} of {count} events arrived", events.len())
}

fn deck(db: &mut Db, name: &str) -> Id {
    match db.apply(
        &Command::CreateDeck {
            parent: None,
            name: name.to_string(),
        },
        0,
    ) {
        Ok(Outcome::Deck(id)) => id,
        other => panic!("creating a deck: {other:?}"),
    }
}

fn card(db: &mut Db, deck: Id, markdown: &str) -> Id {
    match db.apply(
        &Command::CreateCard {
            deck,
            markdown: markdown.to_string(),
        },
        0,
    ) {
        Ok(Outcome::Card(id)) => id,
        other => panic!("creating a card: {other:?}"),
    }
}

/// The name the list shows for a card.
fn name_of(db: &Db, card: Id) -> String {
    db.snapshot()
        .expect("snapshot")
        .cards
        .into_iter()
        .find(|summary| summary.id == card)
        .expect("the card is in the snapshot")
        .name
}

fn schedule(db: &mut Db, card: Id, due_at: i64) {
    db.append_record_for_test(Record {
        card,
        key: "fwd",
        phase: Phase::Review,
        grade: Grade::Remembered,
        at: due_at - 24 * HOUR,
        interval_ms: 24 * HOUR,
        due_at: Some(due_at),
    })
    .expect("record");
    db.rebuild_prompts().expect("rebuild");
}

/// Put a file back to an older schema: the version number alone is not a simulation, because a build
/// of that age had none of the objects later migrations added.
pub(crate) fn rewind_for_test(conn: &Connection, version: i64) {
    if version < 15 {
        // A version-14 file did not say who wrote a card's text.
        conn.execute_batch("ALTER TABLE card DROP COLUMN typed")
            .expect("drop the typed column");
    }
    if version < 14 {
        // A version-13 file folded no names and kept no link that nothing answered.
        conn.execute_batch(
            "DROP TABLE IF EXISTS reference_name;
             DROP INDEX IF EXISTS card_deck_folded_name;
             DROP INDEX IF EXISTS card_folded_name;
             ALTER TABLE card DROP COLUMN folded_name;",
        )
        .expect("drop the folded names");
    }
    if version < 13 {
        // A version-12 file kept no unsaved template fields.
        conn.execute_batch("DROP TABLE IF EXISTS field_draft")
            .expect("drop the field draft table");
    }
    if version < 12 {
        // A version-11 file knew no deck views and no card order.
        conn.execute_batch("DROP INDEX IF EXISTS card_position")
            .expect("drop the position index");
        conn.execute_batch("ALTER TABLE card DROP COLUMN position")
            .expect("drop the position column");
        conn.execute_batch("ALTER TABLE deck DROP COLUMN view")
            .expect("drop the view column");
    }
    if version < 11 {
        // A version-10 file knew no memory and no scheduler settings.
        conn.execute_batch("ALTER TABLE prompt DROP COLUMN stability")
            .expect("drop the stability column");
        conn.execute_batch("ALTER TABLE prompt DROP COLUMN difficulty")
            .expect("drop the difficulty column");
        conn.execute_batch(
            "DELETE FROM settings WHERE key IN ('scheduler', 'retention', 'fsrs_weights')",
        )
        .expect("drop the scheduler settings");
    }
    if version < 10 {
        // A version-9 file knew no references between cards.
        conn.execute_batch("DROP TABLE IF EXISTS reference")
            .expect("drop the reference table");
    }
    if version < 9 {
        // A version-8 file knew no names. The index names the column, so it goes first.
        conn.execute_batch("DROP INDEX IF EXISTS card_name")
            .expect("drop the name index");
        conn.execute_batch("ALTER TABLE card DROP COLUMN name")
            .expect("drop the name column");
        conn.execute_batch("ALTER TABLE card DROP COLUMN name_template")
            .expect("drop the name template");
    }
    if version < 8 {
        // A version-7 file knew no views and no pins.
        conn.execute_batch("DROP TABLE IF EXISTS view")
            .expect("drop the view table");
        conn.execute_batch("ALTER TABLE card DROP COLUMN pinned")
            .expect("drop the pinned column");
    }
    if version < 7 {
        // A version-6 file knew neither the fields nor the templates, and every card's text was
        // its own markdown.
        conn.execute_batch("DROP TABLE IF EXISTS field")
            .expect("drop the field table");
        conn.execute_batch("ALTER TABLE card DROP COLUMN template")
            .expect("drop the card template");
        conn.execute_batch("ALTER TABLE deck DROP COLUMN template")
            .expect("drop the deck template");
    }
    if version < 6 {
        // The view names the mask table and the diagram columns, so it goes before they do, and a
        // version-5 file then carries the view that step installed.
        conn.execute_batch("DROP VIEW IF EXISTS studyable_prompt")
            .expect("drop the view");
        conn.execute_batch("DROP TABLE IF EXISTS mask")
            .expect("drop the mask table");
        conn.execute_batch("ALTER TABLE card DROP COLUMN kind")
            .expect("drop the card kind");
        conn.execute_batch("ALTER TABLE card DROP COLUMN image")
            .expect("drop the card image");
        conn.execute_batch("ALTER TABLE card DROP COLUMN caption")
            .expect("drop the card caption");
        if version == 5 {
            conn.execute_batch(crate::store::schema::v5_view_sql())
                .expect("put the version-5 view back");
        }
    }
    if version < 5 {
        // The view names both reverse columns, so it goes before they do, and a version-4 file then
        // carries the view that step installed.
        conn.execute_batch("DROP VIEW IF EXISTS studyable_prompt")
            .expect("drop the view");
        conn.execute_batch("ALTER TABLE deck DROP COLUMN reverse")
            .expect("drop the deck reverse column");
        conn.execute_batch("ALTER TABLE card DROP COLUMN reverse")
            .expect("drop the card reverse column");
        conn.execute_batch("DELETE FROM settings WHERE key = 'reverse_default'")
            .expect("drop the library default");
        // No version-4 build could have written a reverse prompt or a record for one.
        conn.execute_batch(
            "DELETE FROM prompt WHERE key = 'rev';
             DELETE FROM review_log WHERE key = 'rev';",
        )
        .expect("drop the reverse prompt");
        if version == 4 {
            conn.execute_batch(crate::store::schema::v4_view_sql())
                .expect("put the version-4 view back");
        }
    }
    if version < 4 {
        // The later view names the later column, so it has to go first, and a version-3 file then
        // carries version 3's view again.
        conn.execute_batch("DROP VIEW IF EXISTS studyable_prompt")
            .expect("drop the view");
        conn.execute_batch("ALTER TABLE card DROP COLUMN has_cloze")
            .expect("drop the hidden-text column");
        conn.execute_batch("ALTER TABLE prompt DROP COLUMN retired")
            .expect("drop the retirement column");
        if version == 3 {
            conn.execute_batch(crate::store::schema::V3_SQL)
                .expect("put the version-3 view back");
        }
    }
    conn.pragma_update(None, "user_version", version)
        .expect("rewind the version");
}
