//! Importing the archives Mochi exports, in both of the encodings it writes.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value as Json, json};
use typr_core::error::StoreError;
use typr_core::model::{CardSummary, Grade, ImportReport, Snapshot};
use typr_core::store::{Command, Db, Outcome};
use zip::write::{SimpleFileOptions, ZipWriter};

/// 2026-01-11T13:00:00Z.
const NOW: i64 = 1_768_089_600_000 + 13 * HOUR;
const HOUR: i64 = 60 * 60 * 1000;
const MINUTE: i64 = 60 * 1000;
const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\na tiny picture";

#[derive(Clone, Copy, Debug)]
enum Encoding {
    Edn,
    Transit,
}
use Encoding::{Edn, Transit};

const BOTH: [Encoding; 2] = [Edn, Transit];

/// Write `data` as the file an export holds, and its name.
///
/// `data` is JSON with two conventions: a map key and a string that starts with `:` are keywords,
/// and `{"$date": …}` is an instant, given as a timestamp or as epoch milliseconds.
fn encode(data: &Json, encoding: Encoding) -> (&'static str, String) {
    match encoding {
        Edn => {
            let mut out = String::new();
            edn(data, &mut out);
            ("data.edn", out)
        }
        Transit => ("data.json", transit(data, &mut Vec::new()).to_string()),
    }
}

fn edn(data: &Json, out: &mut String) {
    match data {
        Json::Null => out.push_str("nil"),
        Json::String(text) if text.starts_with(':') => out.push_str(text),
        Json::Array(items) => {
            out.push('[');
            for item in items {
                edn(item, out);
                out.push(' ');
            }
            out.push(']');
        }
        Json::Object(entries) => match entries.get("$date") {
            Some(Json::String(date)) => write!(out, "#inst {date:?}").expect("a string"),
            Some(ms) => write!(out, "{ms}").expect("a string"),
            None => {
                out.push('{');
                for (key, value) in entries {
                    write!(out, ":{key} ").expect("a string");
                    edn(value, out);
                    out.push(' ');
                }
                out.push('}');
            }
        },
        other => write!(out, "{other}").expect("a string"),
    }
}

fn transit(data: &Json, cache: &mut Vec<String>) -> Json {
    match data {
        Json::String(text) if text.starts_with(':') => cached(format!("~{text}"), cache),
        Json::String(text) if text.starts_with(['~', '^', '`']) => json!(format!("~{text}")),
        Json::Array(items) => items.iter().map(|item| transit(item, cache)).collect(),
        Json::Object(entries) => match entries.get("$date") {
            Some(Json::String(date)) => json!(format!("~t{date}")),
            Some(ms) => json!(format!("~m{ms}")),
            None => {
                let mut items = vec![json!("^ ")];
                for (key, value) in entries {
                    items.push(cached(format!("~:{key}"), cache));
                    items.push(transit(value, cache));
                }
                Json::Array(items)
            }
        },
        other => other.clone(),
    }
}

/// A keyword, or the cache code of one written before. The tests hold fewer than 44 keywords.
fn cached(keyword: String, cache: &mut Vec<String>) -> Json {
    if keyword.len() < 4 {
        return json!(keyword);
    }
    if let Some(index) = cache.iter().position(|seen| *seen == keyword) {
        let digit = u8::try_from(index).expect("few keywords") + b'0';
        assert!(digit <= b'[', "a one-digit cache code");
        return json!(format!("^{}", char::from(digit)));
    }
    cache.push(keyword.clone());
    json!(keyword)
}

fn write_archive(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(std::fs::File::create(path).expect("an archive"));
    for (name, body) in entries {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("a zip entry");
        zip.write_all(body).expect("a written entry");
    }
    zip.finish().expect("a finished archive");
}

fn archive(dir: &Path, encoding: Encoding, data: &Json, media: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("export.mochi");
    let (name, body) = encode(data, encoding);
    let mut entries = vec![(name, body.as_bytes())];
    entries.extend_from_slice(media);
    write_archive(&path, &entries);
    path
}

/// Import `archive` into the library of `dir`, whose pictures sit in `dir/attachments`.
fn import(dir: &Path, archive: PathBuf) -> (Db, Result<Outcome, StoreError>) {
    let db = Db::open(&dir.join("typr.sqlite3")).expect("a library");
    let outcome = db.apply(
        &Command::ImportArchive {
            archive,
            attachments: dir.join("attachments"),
        },
        NOW,
    );
    (db, outcome)
}

/// Import `data` and answer the library it makes, with what the import reported.
fn imported(encoding: Encoding, data: &Json, media: &[(&str, &[u8])]) -> Imported {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (db, outcome) = import(dir.path(), archive(dir.path(), encoding, data, media));
    let report = match outcome {
        Ok(Outcome::Imported(report)) => report,
        other => panic!("{encoding:?}: {other:?}"),
    };
    let library = db.snapshot().expect("the library");
    Imported {
        dir,
        db,
        report,
        library,
    }
}

struct Imported {
    dir: tempfile::TempDir,
    db: Db,
    report: ImportReport,
    library: Snapshot,
}

impl Imported {
    /// The cards' texts in the order the archive's cards were written.
    fn texts(&self) -> Vec<&str> {
        let mut cards: Vec<&CardSummary> = self.library.cards.iter().collect();
        cards.sort_by_key(|card| card.id);
        cards.iter().map(|card| card.markdown.as_str()).collect()
    }

    fn pictures(&self) -> Vec<String> {
        files(&self.dir.path().join("attachments"))
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|entry| {
            let name = entry.expect("a file").file_name();
            name.to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

/// Import the archive at `path`, check that it wrote nothing, and answer the refusal.
fn refusal_of(dir: &Path, path: PathBuf) -> String {
    let (db, outcome) = import(dir, path);
    let error = outcome.expect_err("a refusal").to_string();
    let library = db.snapshot().expect("the library");
    assert!(library.decks.is_empty(), "no deck is left: {error}");
    assert!(library.cards.is_empty(), "no card is left: {error}");
    let left = files(&dir.join("attachments"));
    assert!(left.is_empty(), "no picture is left: {left:?}, {error}");
    error
}

fn refused(encoding: Encoding, data: &Json, media: &[(&str, &[u8])]) -> String {
    let dir = tempfile::tempdir().expect("a temporary folder");
    refusal_of(dir.path(), archive(dir.path(), encoding, data, media))
}

/// One deck called Spanish, holding `cards`.
fn deck_of(cards: Json) -> Json {
    json!({"version": 2, "decks": [{"id": ":spanish1", "name": "Spanish", "cards": cards}]})
}

fn review(date: Json, remembered: bool) -> Json {
    json!({"date": {"$date": date}, "remembered?": remembered, "interval": 1})
}

#[test]
fn nested_decks_in_any_order_and_their_cards_import_whole() {
    for encoding in BOTH {
        let inside: Vec<Json> = (0..20)
            .map(|n| json!({"content": format!("front {n}\n---\nback {n}")}))
            .collect();
        let beside: Vec<Json> = (20..40)
            .map(|n| json!({"content": format!("front {n}"), "deck-id": ":verbs001"}))
            .collect();
        let data = json!({
            "version": 2,
            "decks": [
                {"id": ":irregular", "name": "Irregular", "parent-id": "verbs001", "cards": inside},
                {"id": ":verbs001", "name": "Verbs", "parent-id": ":spanish1"},
                {"id": "spanish1", "name": "Spanish"},
                {"name": "Loose"},
            ],
            "cards": beside,
        });
        let got = imported(encoding, &data, &[]);

        let mut report = ImportReport::default();
        report.decks = 4;
        report.cards = 40;
        assert_eq!(got.report, report);
        let named = |name: &str| {
            let mut decks = got.library.decks.iter();
            decks.find(|deck| deck.name == name).expect("the deck")
        };
        assert!(
            named("Spanish").id < named("Loose").id,
            "siblings keep their order"
        );
        assert_eq!(named("Loose").parent, None);
        assert_eq!(named("Spanish").parent, None);
        assert_eq!(named("Verbs").parent, Some(named("Spanish").id));
        assert_eq!(named("Irregular").parent, Some(named("Verbs").id));
        let held = |name: &str| {
            let cards = got.library.cards.iter();
            cards.filter(|card| card.deck == named(name).id).count()
        };
        assert_eq!((held("Irregular"), held("Verbs")), (20, 20));
    }
}

#[test]
fn a_sub_deck_exported_alone_imports_at_the_top_level() {
    for encoding in BOTH {
        let data = json!({"version": 2, "decks": [{
            "id": ":verbs001",
            "name": "Verbs",
            "parent-id": ":spanish1",
            "cards": [{"content": "hablar"}, {"content": "comer"}],
        }]});
        let got = imported(encoding, &data, &[]);
        assert_eq!(got.library.decks.len(), 1);
        assert_eq!(got.library.decks[0].name, "Verbs");
        assert_eq!(got.library.decks[0].parent, None);
        assert_eq!(got.texts(), ["hablar", "comer"]);
    }
}

#[test]
fn cards_follow_their_position_and_then_the_archive() {
    for encoding in BOTH {
        let got = imported(
            encoding,
            &deck_of(json!([
                {"content": "fourth"},
                {"content": "third", "pos": "a"},
                {"content": "first", "pos": "1"},
                {"content": "second", "pos": "Z"},
                {"content": "fifth"},
            ])),
            &[],
        );
        let mut cards: Vec<&CardSummary> = got.library.cards.iter().collect();
        cards.sort_by_key(|card| card.position);
        let texts: Vec<&str> = cards.iter().map(|card| card.markdown.as_str()).collect();
        assert_eq!(texts, ["first", "second", "third", "fourth", "fifth"]);
    }
}

/// A template with a field of each kind that needs care: the primary field, whose usual name typr
/// computes itself, and a checkbox.
fn with_template(content: &str, fields: Json) -> Json {
    json!({
        "version": 2,
        "templates": [{
            "id": ":template1",
            "name": "Vocabulary",
            "content": content,
            "fields": {
                "name": {"id": ":name", "name": "Name", "pos": "a"},
                "meaning1": {"id": ":meaning1", "name": "Meaning", "pos": "b"},
                "common01": {"id": ":common01", "name": "Common", "type": ":boolean"},
                "search01": {"id": ":search01", "name": "Search", "type": ":image"},
            },
        }],
        "decks": [{"id": ":spanish1", "name": "Spanish", "cards": [
            {"content": "ignored {{while}} templated", "template-id": ":template1", "fields": fields},
        ]}],
    })
}

#[test]
fn a_card_renders_through_its_template_and_fields() {
    for encoding in BOTH {
        let content = "# << Name >>\n---\n<<Meaning>><<# Common >> (common)<</Common>>";
        let fields = json!({"name": "gato", "meaning1": "cat", "common01": true});
        let got = imported(encoding, &with_template(content, fields), &[]);
        let card = &got.library.cards[0];
        assert_eq!(card.markdown, "# gato\n---\ncat (common)");
        assert_eq!(
            card.template.as_deref(),
            Some("# <<Name field>>\n---\n<<Meaning>>{{#Common}} (common){{/Common}}"),
        );
        let fields = [
            ("Common", "true"),
            ("Meaning", "cat"),
            ("Name field", "gato"),
        ];
        assert_eq!(
            card.fields,
            fields.map(|(name, value)| (name.to_string(), value.to_string())),
        );
        let prompts = got.db.prompt_keys(card.id).expect("prompts");
        assert_eq!(prompts, ["fwd", "rev"], "the ignored text asks nothing");

        let fields = json!({"name": "gato", "common01": false});
        let got = imported(encoding, &with_template(content, fields), &[]);
        assert_eq!(got.texts(), ["# gato\n---\n"]);
    }
}

#[test]
fn a_field_value_wrapped_in_its_own_map_reads() {
    let fields = json!({"name": {"id": ":name", "value": "gato"}});
    let got = imported(Transit, &with_template("<<Name>>", fields), &[]);
    assert_eq!(got.texts(), ["gato"]);
}

#[test]
fn template_syntax_without_a_counterpart_stays_as_text() {
    let content = "<<^Meaning>>no meaning<</Meaning>> <<#Meaning>>yes<</Meaning>> <</Name>> <<open";
    let fields = json!({"meaning1": "cat"});
    let got = imported(Edn, &with_template(content, fields), &[]);
    assert_eq!(
        got.texts(),
        [r"<\<^Meaning>>no meaning<\</Meaning>> yes <\</Name>> <<open"]
    );
}

#[test]
fn a_template_that_is_missing_refuses_the_import() {
    for encoding in BOTH {
        let data = deck_of(json!([{"id": ":card0001", "content": "", "template-id": ":gone0001"}]));
        let error = refused(encoding, &data, &[]);
        assert!(
            error.contains("card0001") && error.contains("gone0001"),
            "{error}"
        );
    }
}

#[test]
fn a_review_lands_on_every_prompt_its_card_asks() {
    for encoding in BOTH {
        let reviews = || json!([review(json!("2026-01-10T00:00:00Z"), true)]);
        let data = deck_of(json!([
            {"content": "big\n---\nlarge", "reviews": reviews()},
            {"content": "{{1::uno}} {{2::dos}} {{2::tres}}", "reviews": reviews()},
            {"content": "a note asks nothing", "reviews": reviews()},
        ]));
        let got = imported(encoding, &data, &[]);
        assert_eq!(got.report.reviews, 2, "a note has nowhere to keep one");
        let keys = |text: &str| -> Vec<String> {
            let mut cards = got.library.cards.iter();
            let card = cards
                .find(|card| card.markdown.contains(text))
                .expect("the card");
            let rows = got.db.history(card.id).expect("history");
            rows.into_iter().map(|row| row.key).collect()
        };
        assert_eq!(keys("big"), ["fwd"]);
        assert_eq!(keys("uno"), ["cloze:1", "cloze:2"]);
        assert!(keys("note").is_empty());
    }
}

#[test]
fn history_keeps_its_grades_times_and_durations() {
    for encoding in BOTH {
        let start = 1_768_089_600_000 - 10 * 24 * HOUR;
        let data = deck_of(json!([{"content": "big\n---\nlarge", "reviews": [
            review(json!("2026-01-03T00:00:00.000-00:00"), false),
            {"date": {"$date": "2026-01-01T00:00:00Z"}, "remembered?": true, "duration": 1.1},
            {"date": {"$date": "2026-01-02T01:00:00+01:00"}, "remembered?": true, "duration": 2},
        ]}]));
        let got = imported(encoding, &data, &[]);
        let card = &got.library.cards[0];
        let rows = got.db.history(card.id).expect("history");
        let day = 24 * HOUR;
        let read: Vec<_> = rows
            .iter()
            .map(|row| (row.at, row.grade, row.duration_ms))
            .collect();
        assert_eq!(
            read,
            [
                (start, Grade::Remembered, Some(1100)),
                (start + day, Grade::Remembered, Some(2000)),
                (start + 2 * day, Grade::Forgot, None),
            ],
            "oldest first, whatever order the archive has"
        );
        assert_eq!(
            card.due_at,
            Some(start + 2 * day + 10 * MINUTE),
            "the due date follows the last record, not the import"
        );
    }
}

#[test]
fn a_review_dated_after_now_is_recorded_as_now() {
    for encoding in BOTH {
        for date in [
            json!(NOW + HOUR),
            json!(i64::MAX),
            json!("9999-12-31T23:59:59Z"),
        ] {
            let reviews = json!([review(date, true)]);
            let data = deck_of(json!([{"content": "big\n---\nlarge", "reviews": reviews}]));
            let got = imported(encoding, &data, &[]);
            let card = &got.library.cards[0];
            assert_eq!(got.db.history(card.id).expect("history")[0].at, NOW);
            assert_eq!(card.due_at, Some(NOW + 10 * MINUTE));
        }
    }
}

#[test]
fn a_review_that_cannot_be_placed_refuses_the_import() {
    for encoding in BOTH {
        for (reviews, reason) in [
            (json!([review(json!("1969-12-31T23:59:59Z"), true)]), "1970"),
            (json!([review(json!(i64::MIN), true)]), "1970"),
            (json!([{"remembered?": true}]), ":date"),
            (json!([{"date": {"$date": NOW}}]), ":remembered?"),
            (
                json!([{"date": {"$date": NOW}, "remembered?": true, "duration": -1}]),
                ":duration",
            ),
            (
                json!([{"date": {"$date": NOW}, "remembered?": true, "duration": 1e300}]),
                ":duration",
            ),
        ] {
            let card = json!({"id": ":card0001", "content": "a\n---\nb", "reviews": reviews});
            let error = refused(encoding, &deck_of(json!([card])), &[]);
            assert!(
                error.contains("card0001") && error.contains(reason),
                "{error}"
            );
        }
    }
}

#[test]
fn a_picture_a_hundred_cards_use_is_copied_once() {
    for encoding in BOTH {
        let cards: Vec<Json> = (0..100)
            .map(|n| json!({"content": format!("![{n}](@media/cat.png) ![{n}](cat.png)")}))
            .collect();
        let got = imported(encoding, &deck_of(json!(cards)), &[("cat.png", PICTURE)]);
        assert_eq!(got.report.images, 1);
        assert_eq!(got.pictures(), ["cat.png"]);
        assert_eq!(got.texts()[7], "![7](cat.png) ![7](cat.png)");
        let copy = got.dir.path().join("attachments/cat.png");
        assert_eq!(std::fs::read(copy).expect("the picture"), PICTURE);
    }
}

#[test]
fn every_way_a_card_names_a_picture_follows_the_copy() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("attachments")).expect("a folder");
    std::fs::write(dir.path().join("attachments/cat.png"), "mine").expect("an earlier picture");
    let data = deck_of(json!([
        {"content": "![a](cat.png 'one') and ![b|80x60](<@media/my cat (1).png> \"a (title)\")!"},
        {"content": "<img src=\"@media/cat.png\"> [sound](@media/meow.mp3)"},
        {"content": "![c](https://nsh.dev/cat.png) ![[Card]] [d](cat.png) `![e](gone.png)`"},
    ]));
    let media: [(&str, &[u8]); 3] = [
        ("cat.png", PICTURE),
        ("my cat (1).png", PICTURE),
        ("meow.mp3", PICTURE),
    ];
    let (db, outcome) = import(dir.path(), archive(dir.path(), Transit, &data, &media));
    outcome.expect("the import");
    let mut cards = db.snapshot().expect("the library").cards;
    cards.sort_by_key(|card| card.id);
    let texts: Vec<&str> = cards.iter().map(|card| card.markdown.as_str()).collect();
    assert_eq!(
        texts,
        [
            "![a](cat-2.png) and ![b|80x60](<my cat (1).png>)!",
            "<img src=\"cat-2.png\"> [sound](meow.mp3)",
            "![c](https://nsh.dev/cat.png) ![[Card]] [d](cat.png) `![e](gone.png)`",
        ]
    );
    let mine = std::fs::read(dir.path().join("attachments/cat.png")).expect("the first picture");
    assert_eq!(mine, b"mine", "an import never replaces a picture");
}

#[test]
fn a_field_and_a_template_can_name_a_picture() {
    for encoding in BOTH {
        let content = "![logo](@media/logo.png) ![<<Name>>](<<Meaning>>) <<Name>>";
        for value in ["@media/my cat.png", "my cat.png"] {
            let fields = json!({"name": "![](cat.png)", "meaning1": value});
            let media: [(&str, &[u8]); 3] = [
                ("logo.png", PICTURE),
                ("cat.png", PICTURE),
                ("my cat.png", PICTURE),
            ];
            let got = imported(encoding, &with_template(content, fields), &media);
            assert_eq!(
                got.texts(),
                ["![logo](logo.png) ![![](cat.png)](<my cat.png>) ![](cat.png)"]
            );
            assert_eq!(got.pictures(), ["cat.png", "logo.png", "my cat.png"]);
        }
    }
}

#[test]
fn a_missing_picture_refuses_the_import_and_leaves_nothing() {
    for encoding in BOTH {
        for reference in [
            "![b](@media/gone.png)",
            "![b](gone.png)",
            "<img src='@media/gone.png'>",
        ] {
            let data = deck_of(json!([{"content": "![a](cat.png)"}, {"content": reference}]));
            let error = refused(encoding, &data, &[("cat.png", PICTURE)]);
            assert!(error.contains("gone.png"), "{error}");
        }
    }
}

#[test]
fn a_picture_named_by_filling_a_template_follows_the_copy() {
    for encoding in BOTH {
        for (content, value, shown) in [
            ("![](@media/<<Meaning>>)", "cat.png", "![](cat.png)"),
            ("![](@media/<<Meaning>>)", "my cat.png", "![](<my cat.png>)"),
            ("![](@media/<<Meaning>>.png)", "cat", "![](cat.png)"),
            ("![](<<Meaning>>.png)", "cat", "![](cat.png)"),
            (
                "<img src=\"@media/<<Meaning>>\">",
                "my cat.png",
                "<img src=\"my cat.png\">",
            ),
        ] {
            let media: [(&str, &[u8]); 2] = [("cat.png", PICTURE), ("my cat.png", PICTURE)];
            let fields = json!({"meaning1": value});
            let got = imported(encoding, &with_template(content, fields), &media);
            assert_eq!(got.texts(), [shown], "{content}");
            assert_eq!(got.report.images, 1, "{content}");
        }
        for (content, value) in [
            ("![](@media/<<Meaning>>)", "gone.png"),
            ("![](<<Meaning>>)", "gone.png"),
            ("![](@media/<<Meaning>>.png)", "gone"),
        ] {
            let data = with_template(content, json!({"meaning1": value}));
            let error = refused(encoding, &data, &[("cat.png", PICTURE)]);
            assert!(error.contains("gone.png"), "{content}: {error}");
        }
    }
}

#[test]
fn a_card_keeps_its_template_however_it_names_a_picture() {
    let media: [(&str, &[u8]); 3] = [
        ("cat.png", PICTURE),
        ("my cat.png", PICTURE),
        ("pic-cat.png", PICTURE),
    ];
    let mut dropped = Vec::new();
    for (content, value, shown) in [
        ("![](@media/<<Meaning>>)", json!(""), "![]()"),
        ("![](@media/<<Meaning>>)", json!(null), "![]()"),
        (
            "<img src=\"@media/<<Meaning>>\">",
            json!(""),
            "<img src=\"\">",
        ),
        ("see @media/<<Meaning>>", json!(""), "see "),
        ("![](@media/<<Meaning>>.png)", json!(""), "![](.png)"),
        ("![](@media/<<Meaning>> \"a cat\")", json!(""), "![]()"),
        (
            "![](@media/<<Meaning>> \"a cat\")",
            json!("cat.png"),
            "![](cat.png)",
        ),
        (
            "![](<<Meaning>> \"a cat\")",
            json!("cat.png"),
            "![](cat.png)",
        ),
        (
            "![](@media/pic-<<Meaning>>.png)",
            json!("cat"),
            "![](pic-cat.png)",
        ),
        (
            "see @media/pic-<<Meaning>>.png",
            json!("cat"),
            "see pic-cat.png",
        ),
        (
            "![](@media/<<Meaning>>.png)",
            json!("my cat"),
            "![](my cat.png)",
        ),
        (
            "![](<@media/<<Meaning>>>)",
            json!("my cat.png"),
            "![](<my cat.png>)",
        ),
        (
            "<<Meaning>> ![](@media/<<Meaning>>)",
            json!("my cat.png"),
            "my cat.png ![](my cat.png)",
        ),
        (
            "<img src=\"<<Meaning>>\">",
            json!("@media/my cat.png"),
            "<img src=\"my cat.png\">",
        ),
        (
            "![](<<#Meaning>>@media/<<Meaning>><</Meaning>>)",
            json!("cat.png"),
            "![](cat.png)",
        ),
        ("`@media/<<Meaning>>`", json!("cat.png"), "`@media/cat.png`"),
        ("`<<Meaning>>`", json!("@media/cat.png"), "`@media/cat.png`"),
        (
            "```\n<<Meaning>>\n```",
            json!("![](gone.png)"),
            "```\n![](gone.png)\n```",
        ),
        (
            "the @media/ folder: <<Meaning>>",
            json!("cat"),
            "the @media/ folder: cat",
        ),
        (
            "![](<<Meaning>> \"a cat\")",
            json!("https://nsh.dev/a.png"),
            "![](https://nsh.dev/a.png \"a cat\")",
        ),
    ] {
        // A null stands for a field the card does not have.
        let fields = match &value {
            Json::Null => json!({}),
            value => json!({"meaning1": value}),
        };
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = archive(dir.path(), Transit, &with_template(content, fields), &media);
        let (db, outcome) = import(dir.path(), path);
        if let Err(error) = outcome {
            dropped.push(format!("{content} with {value}: {error}"));
            continue;
        }
        let card = db.snapshot().expect("the library").cards.remove(0);
        if card.template.is_none() || card.markdown != shown {
            dropped.push(format!(
                "{content} with {value}: {:?} {:?}",
                card.template, card.markdown
            ));
        }
    }
    assert!(dropped.is_empty(), "{}", dropped.join("\n"));
}

#[test]
fn a_renamed_copy_keeps_the_template_when_a_field_can_name_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("attachments")).expect("a folder");
    std::fs::write(dir.path().join("attachments/cat.png"), "mine").expect("an earlier picture");
    let data = with_template(
        "![](@media/<<Meaning>>) <<Common>>",
        json!({"meaning1": "cat.png", "common01": "cat.png"}),
    );
    let path = archive(dir.path(), Transit, &data, &[("cat.png", PICTURE)]);
    let (db, outcome) = import(dir.path(), path);
    outcome.expect("the import");
    let card = db.snapshot().expect("the library").cards.remove(0);
    assert_eq!(card.markdown, "![](cat-2.png) cat.png");
    assert_eq!(
        card.template.as_deref(),
        Some("![](<<Meaning>>) <<Common>>")
    );
}

#[test]
fn a_templated_picture_whose_copy_was_renamed_still_shows() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("attachments")).expect("a folder");
    std::fs::write(dir.path().join("attachments/cat.png"), "mine").expect("an earlier picture");
    let data = with_template("![](@media/<<Meaning>>.png)", json!({"meaning1": "cat"}));
    let path = archive(dir.path(), Transit, &data, &[("cat.png", PICTURE)]);
    let (db, outcome) = import(dir.path(), path);
    outcome.expect("the import");
    let card = db.snapshot().expect("the library").cards.remove(0);
    assert_eq!(card.markdown, "![](cat-2.png)");
    let fields = [("Meaning".to_string(), "cat".to_string())];
    assert_eq!((card.template, &card.fields[..]), (None, &fields[..]));

    let template = Some("<<Meaning>>".to_string());
    let deck = card.deck;
    db.apply(&Command::SetDeckTemplate { deck, template }, NOW)
        .expect("a deck template");
    let card = db.snapshot().expect("the library").cards.remove(0);
    assert_eq!(card.markdown, "![](cat-2.png)");
}

#[test]
fn a_field_that_only_reads_like_a_file_stays_text() {
    for encoding in BOTH {
        for value in ["cat.png", "my cat.png", "data.json", "data.edn"] {
            let data = with_template("Say <<Meaning>>", json!({"meaning1": value}));
            let media: [(&str, &[u8]); 2] = [("cat.png", PICTURE), ("my cat.png", PICTURE)];
            let got = imported(encoding, &data, &media);
            assert_eq!(got.texts(), [format!("Say {value}")]);
            assert!(got.pictures().is_empty(), "{value}: {:?}", got.pictures());
        }
        // An image field holds what to search for, which Mochi turns into a picture itself.
        let data = with_template("![a cat](<<Search>>)", json!({"search01": "sleepy cat"}));
        assert_eq!(
            imported(encoding, &data, &[]).texts(),
            ["![a cat](sleepy cat)"]
        );
        let (name, _) = encode(&data, encoding);
        let data = deck_of(json!([{"content": format!("![]({name})")}]));
        assert!(
            refused(encoding, &data, &[]).contains(name),
            "the data is no picture"
        );
    }
}

#[test]
fn ordinary_text_around_a_file_name_does_not_refuse_the_archive() {
    let media: [(&str, &[u8]); 4] = [
        ("cat.png", PICTURE),
        ("my cat.png", PICTURE),
        ("100%25.png", PICTURE),
        ("odd.", PICTURE),
    ];
    for (written, stored) in [
        (
            "<img src=\"@media/my cat.png\">",
            "<img src=\"my cat.png\">",
        ),
        ("<img src='@media/my%20cat.png'>", "<img src='my cat.png'>"),
        (
            "she said \"@media/cat.png is new\"",
            "she said \"cat.png is new\"",
        ),
        ("see @media/cat.png.", "see cat.png."),
        ("is it @media/cat.png?!", "is it cat.png?!"),
        ("![](my%20cat.png)", "![](<my cat.png>)"),
        ("![](100%25.png) @media/odd.", "![](100%25.png) odd."),
        ("[a](<@media/my cat.png>)", "[a](<my cat.png>)"),
        ("[a](@media/my%20cat.png \"b\")", "[a](<my cat.png>)"),
        ("![a [b] c](@media/cat.png)", "![a [b] c](cat.png)"),
        (
            "Wow![1] see [docs](notes.txt)",
            "Wow![1] see [docs](notes.txt)",
        ),
        (
            "[docs](notes.txt) and gone.png",
            "[docs](notes.txt) and gone.png",
        ),
        (
            "[a](https://nsh.dev/@media/gone.png)",
            "[a](https://nsh.dev/@media/gone.png)",
        ),
        ("![[Card]] (a) me@media/gone", "![[Card]] (a) me@media/gone"),
    ] {
        let got = imported(Transit, &deck_of(json!([{"content": written}])), &media);
        assert_eq!(got.texts(), [stored]);
    }
}

#[test]
fn a_long_line_is_read_in_time_that_grows_with_its_length() {
    for line in ["![".repeat(500_000), "![](cat.png)".repeat(100_000)] {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let data = deck_of(json!([{"content": line}]));
            let got = imported(Transit, &data, &[("cat.png", PICTURE)]);
            done.send(got.report.cards).expect("the test is waiting");
        });
        // Under a second when the work is linear, and many minutes when it is quadratic.
        let limit = std::time::Duration::from_secs(60);
        assert_eq!(finished.recv_timeout(limit), Ok(1));
    }
}

#[test]
fn a_card_listed_twice_is_imported_once() {
    for encoding in BOTH {
        let listed = |deck: &str, content: &str| {
            json!({
                "version": 2,
                "decks": [
                    {"id": ":spanish1", "name": "Spanish", "cards": [
                        {"id": ":card0001", "content": "hola"}, {"content": "a"}, {"content": "a"},
                    ]},
                    {"id": ":french01", "name": "French"},
                ],
                "cards": [{"id": "card0001", "content": content, "deck-id": deck}],
            })
        };
        let got = imported(encoding, &listed(":spanish1", "hola"), &[]);
        assert_eq!(got.report.cards, 3);
        assert_eq!(
            got.texts(),
            ["hola", "a", "a"],
            "cards without an id are not compared"
        );
        for data in [listed(":spanish1", "adios"), listed(":french01", "hola")] {
            let error = refused(encoding, &data, &[]);
            assert!(error.contains("card0001"), "{error}");
        }
    }
}

#[test]
fn a_damaged_picture_does_not_read_as_a_missing_one() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let data = deck_of(json!([{"content": "![](leak.png)"}]));
    let path = archive(dir.path(), Edn, &data, &[("leak.png", PICTURE)]);
    // Break the picture's local header signature: the entry is listed but cannot be opened.
    let mut bytes = std::fs::read(&path).expect("the archive");
    let name = b"leak.png";
    let mut names = bytes.windows(name.len());
    let at = names.position(|w| w == name).expect("the entry name");
    bytes[at - 30..at - 26].copy_from_slice(b"XXXX");
    std::fs::write(&path, bytes).expect("the damaged archive");
    let error = refusal_of(dir.path(), path);
    assert!(error.contains("could not be read"), "{error}");
}

#[test]
fn an_oversized_entry_is_refused() {
    let huge = vec![0u8; 65 * 1024 * 1024];
    let data = deck_of(json!([{"content": "![](big.png)"}]));
    let error = refused(Transit, &data, &[("big.png", &huge)]);
    assert!(error.contains("larger"), "{error}");
}

#[test]
fn an_import_that_fails_at_commit_leaves_no_picture() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let library = dir.path().join("typr.sqlite3");
    drop(Db::open(&library).expect("a library"));
    // A deferred foreign key is checked only at COMMIT, so every row writes and the commit refuses.
    rusqlite::Connection::open(&library)
        .expect("a second connection")
        .execute_batch(
            "CREATE TABLE commit_gate (deck INTEGER REFERENCES deck(id) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER fail_commit AFTER INSERT ON card BEGIN INSERT INTO commit_gate VALUES (-1); END;",
        )
        .expect("the gate");
    let data = deck_of(json!([{"content": "![](heart.png)"}]));
    let path = archive(dir.path(), Transit, &data, &[("heart.png", PICTURE)]);
    let error = refusal_of(dir.path(), path);
    assert!(
        error.contains("database"),
        "the commit is what failed: {error}"
    );
}

#[test]
fn keys_this_build_does_not_know_are_ignored() {
    for encoding in BOTH {
        let data = json!({
            "version": 2,
            "exported-by": {"app": [":mochi", 1.5, null, {"$date": 0}]},
            "decks": [{
                "id": ":spanish1", "name": "Spanish", "sort": 3, "parent-id": null,
                "cards": [{"content": "hola", "tags": ["a"], "references": [], "name": null}],
            }],
        });
        assert_eq!(imported(encoding, &data, &[]).texts(), ["hola"]);
    }
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("tagged.mochi");
    let body = br#"{:version 2 :decks #mochi/list [{:name "A" :made #time/date "x" :cards #{}}]}"#;
    write_archive(&path, &[("data.edn", body)]);
    import(dir.path(), path)
        .1
        .expect("unknown tags do not refuse a file");
}

#[test]
fn a_card_without_text_still_imports() {
    for encoding in BOTH {
        let got = imported(encoding, &deck_of(json!([{"content": ""}, {}])), &[]);
        assert_eq!(got.report.cards, 2);
    }
}

#[test]
fn another_version_is_refused_by_its_number() {
    for encoding in BOTH {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = archive(
            dir.path(),
            encoding,
            &json!({"version": 3, "decks": []}),
            &[],
        );
        let (_, outcome) = import(dir.path(), path);
        let error = outcome.expect_err("a refusal");
        assert!(
            matches!(
                error,
                StoreError::ArchiveVersion {
                    version: 3,
                    supported: 2,
                    ..
                }
            ),
            "{error:?}"
        );
        for data in [json!({"decks": []}), json!({"version": "2"}), json!([])] {
            let error = refused(encoding, &data, &[]);
            assert!(error.contains(":version"), "{error}");
        }
    }
}

#[test]
fn data_json_wins_when_both_files_are_present() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("both.mochi");
    let (edn_name, edn) = encode(&deck_of(json!([{"content": "from edn"}])), Edn);
    let (json_name, json) = encode(&deck_of(json!([{"content": "from json"}])), Transit);
    write_archive(
        &path,
        &[(edn_name, edn.as_bytes()), (json_name, json.as_bytes())],
    );
    let (db, outcome) = import(dir.path(), path);
    outcome.expect("the import");
    let library = db.snapshot().expect("the library");
    assert_eq!(library.cards[0].markdown, "from json");
}

#[test]
fn an_archive_mochi_did_not_write_says_to_export_from_mochi() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("old.mochi");
    let manifest = br#"{"format":"mochi","version":1,"tables":["decks","cards"],"counts":{}}"#;
    write_archive(
        &path,
        &[
            ("manifest.json", manifest),
            ("decks.json", b"[]"),
            ("cards.json", b"[]"),
        ],
    );
    let error = refusal_of(dir.path(), path);
    assert!(error.contains("data.json"), "{error}");
    assert!(
        error.to_lowercase().contains("export the deck from mochi"),
        "{error}"
    );
}

#[test]
fn malformed_data_is_refused_and_named() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    for (name, body) in [
        ("data.json", &b"[\"^ \",\"~:version\",2"[..]),
        ("data.edn", b"{:version 2"),
        ("data.edn", b"{:version 2 :decks \"\xff\"}"),
    ] {
        let path = dir.path().join("broken.mochi");
        write_archive(&path, &[(name, body)]);
        let error = refusal_of(dir.path(), path);
        assert!(error.contains(name), "{error}");
    }

    let path = archive(
        dir.path(),
        Transit,
        &deck_of(json!([{"content": "hola"}])),
        &[],
    );
    let bytes = std::fs::read(&path).expect("the archive");
    std::fs::write(&path, &bytes[..bytes.len() / 2]).expect("a truncated archive");
    refusal_of(dir.path(), path);
}

#[test]
fn a_record_that_does_not_fit_the_others_refuses_the_import() {
    for encoding in BOTH {
        for (data, reason) in [
            (
                json!({"version": 2, "decks": [{"name": "A"}, {"name": "A"}]}),
                "already exists",
            ),
            (
                json!({"version": 2, "decks": [{"id": ":a", "name": "A"}, {"id": "a", "name": "B"}]}),
                "deck a appears more than once",
            ),
            (
                json!({"version": 2, "decks": [
                    {"id": ":a", "name": "A", "parent-id": ":b"},
                    {"id": ":b", "name": "B", "parent-id": ":a"},
                ]}),
                "loop",
            ),
            (json!({"version": 2, "decks": [{"id": ":a"}]}), ":name"),
            (json!({"version": 2, "decks": 5}), ":decks"),
            (json!({"version": 2, "cards": ["hola"]}), ":cards"),
            (
                json!({"version": 2, "cards": [{"content": "a"}]}),
                ":deck-id",
            ),
            (
                json!({"version": 2, "cards": [{"content": "a", "deck-id": ":gone"}]}),
                "gone",
            ),
            (deck_of(json!([{"content": 5}])), ":content"),
        ] {
            let error = refused(encoding, &data, &[]);
            assert!(error.contains(reason), "{reason}: {error}");
        }
    }
}

/// The archive the app's own tests import, which holds one of everything a card can bring.
fn app_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../typr/tests/data/mochi-import.mochi")
}

#[test]
#[ignore = "writes crates/typr/tests/data/mochi-import.mochi; run it by name to rebuild the file"]
fn rebuild_the_app_fixture() {
    let data = json!({
        "version": 2,
        "decks": [{"id": ":imported", "name": "Imported", "cards": [
            {
                "id": ":greeting",
                "content": "hola\n---\nhello",
                "reviews": [review(json!("2026-01-11T00:00:00Z"), true)],
            },
            {"id": ":picture1", "content": "a pixel\n---\n![a pixel](@media/pixel.png)"},
        ]}],
    });
    let (name, body) = encode(&data, Transit);
    write_archive(
        &app_fixture(),
        &[(name, body.as_bytes()), ("pixel.png", PICTURE)],
    );
}

#[test]
fn the_app_fixture_imports() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (_, outcome) = import(dir.path(), app_fixture());
    let mut report = ImportReport::default();
    report.decks = 1;
    report.cards = 2;
    report.reviews = 1;
    report.images = 1;
    assert_eq!(outcome.expect("the import"), Outcome::Imported(report));
}
