//! What a template does to the text of the cards under it: a card typed by hand keeps its text until
//! its fields are filled, and a card made under a template follows it.

use typr_core::model::{CardSummary, Id};
use typr_core::store::{Command, Db, Outcome};

const TEMPLATE: &str = "<<Word>>\n---\n<<Meaning>>";
const TYPED: &str = "perro\n---\ndog";

fn open(dir: &tempfile::TempDir) -> Db {
    Db::open(&dir.path().join("typr.sqlite3")).expect("open")
}

fn apply(db: &Db, command: Command) -> Outcome {
    db.apply(&command, 0).expect("applied")
}

fn deck(db: &Db, name: &str, template: Option<&str>) -> Id {
    let name = name.to_string();
    let Outcome::Deck(id) = apply(db, Command::CreateDeck { parent: None, name }) else {
        panic!("no deck");
    };
    if template.is_some() {
        set_template(db, id, template);
    }
    id
}

fn set_template(db: &Db, deck: Id, template: Option<&str>) {
    let template = template.map(str::to_string);
    apply(db, Command::SetDeckTemplate { deck, template });
}

fn card(db: &Db, deck: Id, markdown: &str) -> Id {
    let markdown = markdown.to_string();
    let Outcome::Card(id) = apply(db, Command::CreateCard { deck, markdown }) else {
        panic!("no card");
    };
    id
}

fn fill(db: &Db, card: Id, fields: &[(&str, &str)]) {
    let fields = pairs(fields);
    apply(db, Command::SetFields { card, fields });
}

fn pairs(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn read(db: &Db, id: Id) -> CardSummary {
    let cards = db.snapshot().expect("snapshot").cards;
    cards.into_iter().find(|card| card.id == id).expect("card")
}

#[test]
fn moving_a_plain_card_into_a_templated_deck_keeps_its_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let plain = deck(&db, "Unsorted", None);
    let spanish = deck(&db, "Spanish", Some(TEMPLATE));
    let id = card(&db, plain, TYPED);

    apply(&db, Command::MoveCard { id, deck: spanish });
    let moved = read(&db, id);
    assert_eq!(moved.markdown, TYPED);
    assert_eq!((moved.sides, moved.prompts), (2, 1), "it is still asked");
    assert_eq!(moved.name, "perro");

    fill(&db, id, &[("Word", "gato"), ("Meaning", "cat")]);
    assert_eq!(
        read(&db, id).markdown,
        "gato\n---\ncat",
        "until it is filled"
    );
}

#[test]
fn moving_a_deck_under_a_template_keeps_plain_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let verbs = deck(&db, "Verbs", None);
    let spanish = deck(&db, "Spanish", Some(TEMPLATE));
    let id = card(&db, verbs, TYPED);
    let parent = Some(spanish);
    apply(&db, Command::MoveDeck { id: verbs, parent });
    assert_eq!(read(&db, id).markdown, TYPED);
}

#[test]
fn setting_a_deck_template_keeps_plain_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let deck = deck(&db, "Spanish", None);
    let id = card(&db, deck, TYPED);
    for template in [TEMPLATE, "from <<Deck>>"] {
        set_template(&db, deck, Some(template));
        assert_eq!(read(&db, id).markdown, TYPED, "{template}");
    }
}

#[test]
fn renaming_a_templated_deck_keeps_plain_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let plain = deck(&db, "Unsorted", None);
    let spanish = deck(&db, "Spanish", Some("<<Word>> in <<Deck>>"));
    let id = card(&db, plain, TYPED);
    apply(&db, Command::MoveCard { id, deck: spanish });
    let name = "Español".to_string();
    apply(&db, Command::RenameDeck { id: spanish, name });
    assert_eq!(read(&db, id).markdown, TYPED);
}

#[test]
fn a_card_made_under_a_template_follows_a_template_change() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let deck = deck(&db, "Spanish", Some("Word: <<Word>>\n---\n<<Meaning>>"));
    let blank = card(&db, deck, "");
    let typed = card(&db, deck, TYPED);
    for id in [blank, typed] {
        let made = read(&db, id);
        assert_eq!(made.markdown, "Word: \n---\n");
        assert_eq!(made.fields, [], "no value until one is filled");
    }
    set_template(&db, deck, Some("Say <<Word>>"));
    for id in [blank, typed] {
        assert_eq!(read(&db, id).markdown, "Say ");
    }
}

#[test]
fn a_blank_card_follows_the_template_it_comes_under() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let plain = deck(&db, "Unsorted", None);
    let spanish = deck(&db, "Spanish", Some("Word: <<Word>>"));
    let id = card(&db, plain, "");
    apply(&db, Command::MoveCard { id, deck: spanish });
    assert_eq!(read(&db, id).markdown, "Word: ");
    set_template(&db, spanish, Some("Say <<Word>>"));
    assert_eq!(read(&db, id).markdown, "Say ");
}

fn save(db: &Db, id: Id, markdown: &str) {
    let markdown = markdown.to_string();
    apply(db, Command::SaveCard { id, markdown });
}

const FILLED: &[(&str, &str)] = &[("Meaning", "cat"), ("Word", "gato")];

#[test]
fn text_saved_away_from_a_template_is_kept_when_it_returns() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let plain = deck(&db, "Unsorted", None);
    let spanish = deck(&db, "Spanish", Some(TEMPLATE));
    let verbs = deck(&db, "Verbs", None);
    let under = |parent| apply(&db, Command::MoveDeck { id: verbs, parent });
    under(Some(spanish));
    type Path<'a> = (&'a str, Id, &'a dyn Fn(Id, bool));
    let paths: [Path<'_>; 3] = [
        ("a moved card", spanish, &|id, away| {
            let deck = if away { plain } else { spanish };
            apply(&db, Command::MoveCard { id, deck });
        }),
        ("a cleared template", spanish, &|_, away| {
            set_template(&db, spanish, (!away).then_some(TEMPLATE));
        }),
        ("a moved deck", verbs, &|_, away| {
            under((!away).then_some(spanish));
        }),
    ];
    for (path, home, go) in paths {
        for fields in [&[][..], &[("Word", "")], FILLED] {
            let id = card(&db, home, "");
            if !fields.is_empty() {
                fill(&db, id, fields);
            }
            go(id, true);
            save(&db, id, TYPED);
            go(id, false);
            let back = read(&db, id);
            assert_eq!(back.markdown, TYPED, "{path}, {fields:?}");
            assert_eq!(back.fields, pairs(fields), "{path}: its fields survive");
            fill(&db, id, FILLED);
            assert_eq!(read(&db, id).markdown, "gato\n---\ncat", "{path}");
        }
    }
}

#[test]
fn a_card_not_edited_away_from_its_template_renders_again() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let plain = deck(&db, "Unsorted", None);
    let spanish = deck(&db, "Spanish", Some(TEMPLATE));
    let id = card(&db, spanish, "");
    fill(&db, id, FILLED);
    apply(&db, Command::MoveCard { id, deck: plain });
    assert_eq!(read(&db, id).markdown, "gato\n---\ncat");
    set_template(&db, spanish, Some("<<Meaning>>: <<Word>>"));
    apply(&db, Command::MoveCard { id, deck: spanish });
    assert_eq!(read(&db, id).markdown, "cat: gato");
}

#[test]
fn a_template_with_no_fields_of_its_own_is_followed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let id = deck(&db, "Spanish", Some("from <<Deck>>"));
    let made = card(&db, id, "");
    let name = "Español".to_string();
    apply(&db, Command::RenameDeck { id, name });
    assert_eq!(read(&db, made).markdown, "from Español");
}

#[test]
fn a_trashed_card_comes_back_as_its_template_has_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = open(&dir);
    let deck = deck(&db, "Spanish", None);
    let typed = card(&db, deck, TYPED);
    let filled = card(&db, deck, "");
    fill(&db, filled, FILLED);
    for id in [typed, filled] {
        apply(&db, Command::TrashCard { id });
    }
    set_template(&db, deck, Some(TEMPLATE));
    for id in [typed, filled] {
        apply(&db, Command::RestoreCard { id });
    }
    assert_eq!(read(&db, typed).markdown, TYPED);
    assert_eq!(read(&db, filled).markdown, "gato\n---\ncat");
}
