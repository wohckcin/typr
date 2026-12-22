//! Whole-library copies and the formats a library moves through.

use std::path::Path;

use typr_core::error::StoreError;
use typr_core::model::{Grade, Id};
use typr_core::store::{Command, Db, Outcome};
use typr_core::transfer;

const NOW: i64 = 1_768_089_600_000 + 13 * 60 * 60 * 1000;
const HOUR: i64 = 60 * 60 * 1000;

fn open(path: &Path) -> Db {
    Db::open(path).expect("a fresh library")
}

fn deck(db: &mut Db, parent: Option<Id>, name: &str) -> Id {
    match db.apply(
        &Command::CreateDeck {
            parent,
            name: name.to_string(),
        },
        NOW,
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
        NOW,
    ) {
        Ok(Outcome::Card(id)) => id,
        other => panic!("creating a card: {other:?}"),
    }
}

fn tags(db: &mut Db, card: Id, tags: &[&str]) {
    db.apply(
        &Command::SetTags {
            card,
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
        },
        NOW,
    )
    .expect("tags");
}

/// A library with the parts an export must not lose: nested decks, a template with fields, a
/// hidden-text card and three review records.
fn fixture(db: &mut Db) -> (Id, Id, Id, Id) {
    let spanish = deck(db, None, "Spanish");
    let verbs = deck(db, Some(spanish), "Verbs");
    let two_sided = card(db, verbs, "<<Word>>\n---\n<<Meaning>>");
    db.apply(
        &Command::SetFields {
            card: two_sided,
            fields: vec![
                ("Word".to_string(), "hablar".to_string()),
                ("Meaning".to_string(), "to speak".to_string()),
            ],
        },
        NOW,
    )
    .expect("fields");
    db.apply(
        &Command::SetCardTemplate {
            card: two_sided,
            template: Some("<<Word>>\n---\n<<Meaning>>".to_string()),
            name: None,
        },
        NOW,
    )
    .expect("template");
    tags(db, two_sided, &["verb", "regular"]);

    let note = card(db, spanish, "The accent falls on the second syllable.");
    let cloze = card(db, spanish, "hablo {{1::español}} and {{2::inglés}}");
    tags(db, cloze, &["language"]);

    for (card, key, grade, at) in [
        (two_sided, "fwd", Grade::Remembered, NOW),
        (two_sided, "fwd", Grade::Remembered, NOW + HOUR),
        (two_sided, "rev", Grade::Forgot, NOW + 2 * HOUR),
        (cloze, "cloze:1", Grade::Remembered, NOW + 3 * HOUR),
    ] {
        db.apply(
            &Command::Grade {
                card,
                key: key.to_string(),
                grade,
                duration_ms: Some(1_500),
            },
            at,
        )
        .expect("grade");
    }

    (spanish, verbs, note, cloze)
}

#[test]
fn the_export_reopens_with_every_record() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let source = dir.path().join("typr.sqlite3");
    let mut db = open(&source);
    fixture(&mut db);
    let before = db.snapshot().expect("the library");
    assert_eq!(before.decks.len(), 2);
    assert_eq!(before.cards.len(), 3);

    let target = dir.path().join("library.typr");
    transfer::export_library(&source, &target).expect("the export");
    assert!(target.is_file(), "the export names one file");

    let reopened = open(&target);
    let after = reopened.snapshot().expect("the exported library");

    assert_eq!(before.decks, after.decks, "deck names and nesting survive");
    assert_eq!(before.cards, after.cards, "cards, fields and tags survive");
    assert_eq!(before.views, after.views);
    assert_eq!(before.settings, after.settings);

    for card in &before.cards {
        let id = card.id;
        assert_eq!(
            db.prompt_keys(id).expect("prompts"),
            reopened.prompt_keys(id).expect("prompts"),
            "card {id} keeps the prompts its shape asks for"
        );
        assert_eq!(
            db.history(id).expect("history"),
            reopened.history(id).expect("history"),
            "card {id} keeps every record and its time"
        );
    }
    assert_eq!(
        db.stats(0, i64::MAX).expect("stats"),
        reopened.stats(0, i64::MAX).expect("stats")
    );
}

#[test]
fn exporting_leaves_the_library_untouched() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let source = dir.path().join("typr.sqlite3");
    let mut db = open(&source);
    fixture(&mut db);

    let before = std::fs::metadata(&source)
        .expect("the library file")
        .modified()
        .expect("a modification time");
    let facts = db.schema_facts();

    transfer::export_library(&source, &dir.path().join("copy.typr")).expect("the export");

    let after = std::fs::metadata(&source)
        .expect("the library file")
        .modified()
        .expect("a modification time");
    assert_eq!(before, after, "exporting does not write to the library");
    assert_eq!(facts, db.schema_facts(), "exporting does not migrate it");
}

#[test]
fn an_existing_target_is_refused() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let source = dir.path().join("typr.sqlite3");
    let mut db = open(&source);
    fixture(&mut db);

    let target = dir.path().join("copy.typr");
    std::fs::write(&target, b"an older export").expect("an existing file");
    let error = transfer::export_library(&source, &target).expect_err("the refusal");
    assert!(matches!(error, StoreError::Exists { path } if path == target));
    assert_eq!(
        std::fs::read(&target).expect("the existing file"),
        b"an older export",
        "the refused export left the old file alone"
    );
}

#[test]
fn a_copied_picture_never_overwrites_the_first_copy() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let source = dir.path().join("leak.png");
    let pictures = dir.path().join("attachments");
    std::fs::write(&source, b"first").expect("a source picture");

    let first = typr_core::transfer::attach(&pictures, &source).expect("the first copy");
    std::fs::write(&source, b"second").expect("the same name, new bytes");
    let second = typr_core::transfer::attach(&pictures, &source).expect("the second copy");

    assert_eq!(first, "leak.png");
    assert_eq!(second, "leak-2.png");
    assert_eq!(
        std::fs::read(pictures.join(&first)).expect("the first copy"),
        b"first"
    );
    assert_eq!(
        std::fs::read(pictures.join(&second)).expect("the second copy"),
        b"second"
    );
}

fn new_deck(db: &Db, name: &str) -> Id {
    let Outcome::Deck(id) = db
        .apply(
            &Command::CreateDeck {
                parent: None,
                name: name.to_string(),
            },
            NOW,
        )
        .expect("a deck")
    else {
        panic!("a deck command returned something else");
    };
    id
}

fn one_card(db: &Db, deck: Id, markdown: &str) -> Id {
    let Outcome::Card(id) = db
        .apply(
            &Command::CreateCard {
                deck,
                markdown: markdown.to_string(),
            },
            NOW,
        )
        .expect("a card")
    else {
        panic!("a card command returned something else");
    };
    id
}

#[test]
fn a_csv_round_trip_keeps_sides_tags_and_fields() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let db = open(&dir.path().join("typr.sqlite3"));
    let deck = new_deck(&db, "Biology");
    let original = one_card(&db, deck, "front\n---\nback");
    db.apply(
        &Command::SetTags {
            card: original,
            tags: vec!["verb".to_string(), "irregular".to_string()],
        },
        NOW,
    )
    .expect("tags");
    db.apply(
        &Command::SetFields {
            card: original,
            fields: vec![
                ("Word".to_string(), "front".to_string()),
                ("Meaning".to_string(), "back".to_string()),
            ],
        },
        NOW,
    )
    .expect("fields");

    let csv = dir.path().join("cards.csv");
    db.apply(
        &Command::ExportCsv {
            deck,
            target: csv.clone(),
        },
        NOW,
    )
    .expect("the export");
    let text = std::fs::read_to_string(&csv).expect("the exported file");
    assert_eq!(
        text.lines().next(),
        Some("deck, sides, tags, fields, markdown"),
        "the documented header leads the file"
    );
    assert!(
        text.contains("\"front\n---\nback\""),
        "the markdown cell keeps its newlines and quotes: {text}"
    );

    db.apply(&Command::ImportCsv { deck, source: csv }, NOW)
        .expect("the import");

    let snapshot = db.snapshot().expect("the library");
    let imported = snapshot
        .cards
        .iter()
        .find(|card| card.id != original)
        .expect("the imported card");
    assert_eq!(imported.markdown, "front\n---\nback");
    assert_eq!(imported.sides, 2);
    assert_eq!(imported.tags, ["irregular", "verb"], "tags come back whole");
    assert_eq!(
        imported.fields,
        [
            ("Meaning".to_string(), "back".to_string()),
            ("Word".to_string(), "front".to_string())
        ]
    );
}

#[test]
fn a_csv_without_the_header_is_refused() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let db = open(&dir.path().join("typr.sqlite3"));
    let deck = new_deck(&db, "Biology");
    let path = dir.path().join("not-cards.csv");
    std::fs::write(&path, "front,back\none,two\n").expect("a file without the header");

    let error = db
        .apply(&Command::ImportCsv { deck, source: path }, NOW)
        .expect_err("the header does not name the columns");
    let StoreError::Malformed { reason, .. } = error else {
        panic!("expected the file to be called malformed, got {error:?}");
    };
    assert!(
        reason.contains("missing") && reason.contains("deck") && reason.contains("markdown"),
        "the reason names the missing columns: {reason}"
    );
    assert!(
        db.snapshot().expect("the library").cards.is_empty(),
        "nothing was imported"
    );
}

#[test]
fn markdown_round_trip_reproduces_prompts() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let db = open(&dir.path().join("typr.sqlite3"));
    let deck = new_deck(&db, "Geography");
    let original = one_card(&db, deck, "capital of France?\n---\nIt is {{1::Paris}}");
    let prompts_before = db.prompt_keys(original).expect("the original prompts");
    let sides_before = db
        .snapshot()
        .expect("the library")
        .cards
        .iter()
        .find(|card| card.id == original)
        .expect("the original card")
        .sides;

    let folder = dir.path().join("markdown");
    db.apply(
        &Command::ExportMarkdown {
            deck,
            target: folder.clone(),
        },
        NOW,
    )
    .expect("the export");
    let file = folder.join("Geography.md");
    let text = std::fs::read_to_string(&file).expect("the exported file");
    assert!(
        text.starts_with("# Geography\n\n"),
        "the deck heads the file"
    );
    assert!(text.contains("---"), "the separator survives verbatim");
    assert!(
        text.contains("{{1::Paris}}"),
        "the hidden group survives verbatim"
    );

    let copy = new_deck(&db, "Geography copy");
    db.apply(
        &Command::ImportMarkdown {
            deck: copy,
            source: file,
        },
        NOW,
    )
    .expect("the import");

    let snapshot = db.snapshot().expect("the library");
    let imported = snapshot
        .cards
        .iter()
        .find(|card| card.deck == copy)
        .expect("the imported card");
    assert_eq!(
        imported.markdown,
        "capital of France?\n---\nIt is {{1::Paris}}"
    );
    assert_eq!(imported.sides, sides_before);
    assert_eq!(
        db.prompt_keys(imported.id).expect("the imported prompts"),
        prompts_before
    );
}

#[test]
fn two_exports_to_the_same_new_path_leave_exactly_one_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("library.sqlite3");
    let mut db = open(&path);
    fixture(&mut db);
    let cards = db.snapshot().expect("the library").cards.len();
    let target = dir.path().join("racing.typr");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let runners: Vec<_> = (0..2)
        .map(|_| {
            let (path, target, barrier) = (path.clone(), target.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                transfer::export_library(&path, &target)
            })
        })
        .collect();
    let results: Vec<_> = runners
        .into_iter()
        .map(|runner| runner.join().expect("export thread"))
        .collect();
    let errors: Vec<&StoreError> = results
        .iter()
        .filter_map(|result| result.as_ref().err())
        .collect();
    assert_eq!(
        results.iter().filter(|result| result.is_ok()).count(),
        1,
        "one export takes the name: {results:?}"
    );
    assert_eq!(errors.len(), 1, "the other export fails: {results:?}");
    match errors[0] {
        StoreError::Exists { path } => assert_eq!(path, &target, "the loser names the file"),
        other => panic!("the loser is refused, not truncated: {other:?}"),
    }
    let exported = open(&target);
    assert_eq!(
        exported.snapshot().expect("the export").cards.len(),
        cards,
        "the winner wrote the whole library"
    );
}

#[test]
fn a_csv_with_a_trailing_blank_line_imports() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let db = open(&dir.path().join("typr.sqlite3"));
    let deck = new_deck(&db, "Biology");
    let path = dir.path().join("blank.csv");
    std::fs::write(
        &path,
        "deck, sides, tags, fields, markdown\nD,1,[],{},hello\n\n",
    )
    .expect("a file with a blank line");

    db.apply(&Command::ImportCsv { deck, source: path }, NOW)
        .expect("a blank line is not a row");
    assert_eq!(db.snapshot().expect("the library").cards.len(), 1);
}

#[test]
fn a_headingless_markdown_file_keeps_a_first_card_that_starts_with_a_hash() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let db = open(&dir.path().join("typr.sqlite3"));
    let deck = new_deck(&db, "Notes");
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# not a heading\nbody\n\nsecond card\n").expect("a headingless file");

    db.apply(&Command::ImportMarkdown { deck, source: path }, NOW)
        .expect("the import");
    let mut cards: Vec<String> = db
        .snapshot()
        .expect("the library")
        .cards
        .into_iter()
        .map(|card| card.markdown)
        .collect();
    cards.sort();
    assert_eq!(cards, ["# not a heading\nbody", "second card"]);
}

/// Export a deck holding `cards` to Markdown, pass the file through `edit`, and import it into another.
fn through_markdown(name: &str, cards: &[&str], edit: fn(String) -> String) -> Vec<String> {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let mut db = open(&dir.path().join("typr.sqlite3"));
    let from = deck(&mut db, None, name);
    for markdown in cards {
        card(&mut db, from, markdown);
    }
    let folder = dir.path().join("markdown");
    db.apply(
        &Command::ExportMarkdown {
            deck: from,
            target: folder.clone(),
        },
        NOW,
    )
    .expect("the export");
    let source = std::fs::read_dir(&folder)
        .expect("the export folder")
        .next()
        .expect("one file")
        .expect("a readable entry")
        .path();
    let text = std::fs::read_to_string(&source).expect("the exported file");
    std::fs::write(&source, edit(text)).expect("the edited file");
    let into = deck(&mut db, None, "Copy");
    db.apply(&Command::ImportMarkdown { deck: into, source }, NOW)
        .expect("the import");
    let mut imported: Vec<_> = db.snapshot().expect("the library").cards;
    imported.retain(|card| card.deck == into);
    imported.sort_by_key(|card| card.id);
    imported.into_iter().map(|card| card.markdown).collect()
}

fn round_trips(cards: &[&str]) {
    assert_eq!(through_markdown("Notes", cards, |text| text), cards);
}

#[test]
fn a_card_with_blank_lines_round_trips() {
    round_trips(&["# a heading\n\nfirst paragraph\n\n\nsecond", "another card"]);
}

#[test]
fn one_card_with_a_blank_line_round_trips() {
    round_trips(&["# a heading\n\nbody"]);
}

#[test]
fn a_card_holding_the_separator_round_trips() {
    round_trips(&[
        "<!-- typr:card -->",
        "a\n<!-- typr:card -->\n\\<!-- typr:card -->\n\\\\<!-- typr:card -->\nb",
    ]);
}

#[test]
fn leading_and_trailing_blank_lines_round_trip() {
    round_trips(&["\n\nfront\n\n", "\nback\n"]);
}

#[test]
fn a_markdown_file_with_crlf_endings_round_trips() {
    let cards = ["one\n\ntwo", "<!-- typr:card -->\nthree"];
    let imported = through_markdown("Notes", &cards, |text| text.replace('\n', "\r\n"));
    assert_eq!(imported, cards);
}

#[test]
fn a_card_with_crlf_endings_is_not_cut_at_its_separator_line() {
    let cards = ["one\r\n<!-- typr:card -->\r\ntwo"];
    let imported = through_markdown("Notes", &cards, |text| text);
    assert_eq!(imported, ["one\n<!-- typr:card -->\ntwo"]);
}

#[test]
fn a_deck_name_cannot_add_a_card() {
    let imported = through_markdown("Notes\n<!-- typr:card -->\nstray", &["only"], |text| text);
    assert_eq!(imported, ["only"]);
}

#[test]
fn a_file_without_separators_splits_on_blank_lines() {
    let imported = through_markdown("Notes", &["only"], |_| {
        "# Notes\n\nfirst\nstill first\n\n\nsecond\n".to_string()
    });
    assert_eq!(imported, ["first\nstill first", "second"]);
}

#[test]
fn a_card_typed_above_the_first_separator_is_kept() {
    let imported = through_markdown("Notes", &["exported"], |text| {
        text.replacen("# Notes\n\n", "# Notes\n\ntyped\n\nby hand\n\n", 1)
    });
    assert_eq!(imported, ["typed\n\nby hand", "exported"]);
}

#[test]
fn an_imported_card_keeps_its_text_when_its_deck_gains_a_template() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut db = open(&dir.path().join("typr.sqlite3"));
    let deck = deck(&mut db, None, "Spanish");
    let source = dir.path().join("cards.csv");
    let rows = r#"deck,sides,tags,fields,markdown
Notes,1,[],"{""Word"":""gato""}",by hand
"#;
    std::fs::write(&source, rows).expect("write");
    db.apply(&Command::ImportCsv { deck, source }, NOW)
        .expect("csv");
    let template = Some("Word: <<Word>>".to_string());
    db.apply(&Command::SetDeckTemplate { deck, template }, NOW)
        .expect("template");
    let card = db.snapshot().expect("snapshot").cards.remove(0);
    assert_eq!(card.markdown, "by hand");
    assert_eq!(card.fields, [("Word".to_string(), "gato".to_string())]);
}

#[test]
fn an_import_into_a_templated_deck_keeps_its_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut db = open(&dir.path().join("typr.sqlite3"));
    let deck = deck(&mut db, None, "Spanish");
    let template = Some("<<Word>>\n---\n<<Meaning>>".to_string());
    db.apply(&Command::SetDeckTemplate { deck, template }, NOW)
        .expect("template");
    let markdown = dir.path().join("cards.md");
    std::fs::write(&markdown, "uno\n---\none\n\ndos").expect("write");
    let csv = dir.path().join("cards.csv");
    let rows = r#"deck,sides,tags,fields,markdown
Notes,1,[],{},tres
Notes,1,[],"{""Word"":""""}",cuatro
Notes,1,[],"{""Word"":""gato"",""Meaning"":""cat""}",cinco
Notes,1,[],"{""Other"":""x""}",only copy
Notes,0,[],"{""Word"":""gato"",""Meaning"":""cat""}",
"#;
    std::fs::write(&csv, rows).expect("write");
    let source = markdown;
    db.apply(&Command::ImportMarkdown { deck, source }, NOW)
        .expect("markdown");
    db.apply(&Command::ImportCsv { deck, source: csv }, NOW)
        .expect("csv");

    let before = texts(&db, deck);
    let kept = [
        "uno\n---\none",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "only copy",
    ];
    assert_eq!(before[..6], kept);
    assert_eq!(before[6], "gato\n---\ncat", "a blank text is filled");
    let mut cards = db.snapshot().expect("snapshot").cards;
    cards.sort_by_key(|card| card.id);
    let value = |card: usize, name: &str| {
        let mut fields = cards[card].fields.iter();
        fields.find(|(own, _)| own == name).map(|(_, v)| v.as_str())
    };
    assert_eq!(value(3, "Word"), Some(""), "a blank value is stored");
    assert_eq!(value(4, "Word"), Some("gato"));
    assert_eq!(value(5, "Other"), Some("x"));
    let name = "Español".to_string();
    db.apply(&Command::RenameDeck { id: deck, name }, NOW)
        .expect("rename");
    assert_eq!(texts(&db, deck), before, "and it stays kept");
}

/// The texts of a deck's cards, oldest first.
fn texts(db: &Db, deck: Id) -> Vec<String> {
    let mut cards = db.snapshot().expect("snapshot").cards;
    cards.retain(|card| card.deck == deck);
    cards.sort_by_key(|card| card.id);
    cards.into_iter().map(|card| card.markdown).collect()
}

#[test]
fn a_templated_deck_round_trips_with_its_fields_in_charge() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut db = open(&dir.path().join("typr.sqlite3"));
    let decks = [deck(&mut db, None, "Spanish"), deck(&mut db, None, "Copy")];
    let set_template = |db: &Db, deck: Id, template: &str| {
        let template = Some(template.to_string());
        db.apply(&Command::SetDeckTemplate { deck, template }, NOW)
            .expect("template");
    };
    for deck in decks {
        set_template(&db, deck, "Say <<Word>>\n---\n<<Meaning>>");
    }
    let filled = card(&mut db, decks[0], "");
    let fields = vec![
        ("Word".to_string(), "\"gato\", or\nso".to_string()),
        ("Meaning".to_string(), "cat".to_string()),
    ];
    db.apply(
        &Command::SetFields {
            card: filled,
            fields,
        },
        NOW,
    )
    .expect("fields");
    // Nothing filled: its words are the template's alone.
    card(&mut db, decks[0], "");
    let path = dir.path().join("deck.csv");
    let (deck, target) = (decks[0], path.clone());
    db.apply(&Command::ExportCsv { deck, target }, NOW)
        .expect("export");
    let (deck, source) = (decks[1], path);
    db.apply(&Command::ImportCsv { deck, source }, NOW)
        .expect("import");
    assert_eq!(texts(&db, decks[1]), texts(&db, decks[0]));

    for deck in decks {
        set_template(&db, deck, "<<Meaning>>: <<Word>>");
    }
    assert_eq!(texts(&db, decks[1]), ["cat: \"gato\", or\nso", ": "]);
    assert_eq!(texts(&db, decks[1]), texts(&db, decks[0]));
}
