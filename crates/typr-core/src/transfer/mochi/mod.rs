//! Reading a Mochi export.
//!
//! A `.mochi` file is a zip holding `data.json` (Transit) or `data.edn`, and the media its cards
//! name. Both encodings decode to one [`Value`], which [`Library::read`] checks whole before a deck
//! is written: an archive this build cannot read is refused by name and changes nothing.
//!
//! The format: <https://mochi.cards/docs/import-and-export/mochi-format-reference/>

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::Read;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use zip::ZipArchive;

use crate::content::{destination, hidden, scan, template};
use crate::error::StoreError;
use crate::model::{Grade, Id, ImportReport};
use crate::store::{Command, Outcome};

use super::target::{TransferTarget, attach_bytes};

use self::value::Value;

mod edn;
mod transit;
mod value;

/// The format version this build reads.
const VERSION: u64 = 2;

/// How a card names a file the archive carries.
const MEDIA: &str = "@media/";

/// The most one archive entry may inflate to. A zip header's size is the archive's own claim, so
/// the read is bounded here instead. 64 MiB is far above any real data file or picture, and small
/// enough that a zip bomb cannot exhaust memory.
const ENTRY_LIMIT: u64 = 64 * 1024 * 1024;

/// The most one archive's pictures may take on disk together.
const PICTURES_LIMIT: u64 = 2 * 1024 * 1024 * 1024;

/// Write every deck and card in `archive` through `db`'s command bodies, inside the transaction
/// `Db::apply` already holds, and report how many of each were written.
///
/// A record that names something the archive does not hold fails the whole import: the transaction
/// rolls back and no deck, card or picture is left behind. `commit` runs last, so a refused commit
/// removes the pictures too.
pub(crate) fn import(
    db: &impl TransferTarget,
    archive: &Path,
    attachments: &Path,
    now_ms: i64,
    commit: impl FnOnce() -> Result<(), StoreError>,
) -> Result<ImportReport, StoreError> {
    let mut source = Source::open(archive, attachments)?;
    let result = import_into(db, &mut source, now_ms).and_then(|report| commit().map(|()| report));
    if result.is_err() {
        // The transaction is about to roll back its rows, so the pictures copied out of the
        // archive must not outlive the cards that would have named them.
        for name in source.copies.values() {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "best-effort cleanup of a partial file; the import error is what the caller needs"
            )]
            let _ = std::fs::remove_file(attachments.join(name));
        }
    }
    result
}

fn import_into(
    db: &impl TransferTarget,
    source: &mut Source<'_>,
    now_ms: i64,
) -> Result<ImportReport, StoreError> {
    let data = source.data()?;
    let version = match data.get("version") {
        Some(Value::Int(version)) => u64::try_from(*version).ok(),
        _ => None,
    };
    match version {
        Some(VERSION) => {}
        Some(version) => {
            return Err(StoreError::ArchiveVersion {
                path: source.archive.to_path_buf(),
                version,
                supported: VERSION,
            });
        }
        None => return Err(source.refuse("its data names no :version")),
    }
    let library = Library::read(&data, now_ms).map_err(|reason| source.refuse(reason))?;

    let mut report = ImportReport::default();
    let decks = create_decks(db, &library.decks, source, now_ms)?;
    report.decks = decks.len();
    let mut graded = Vec::new();
    for card in &library.cards {
        let id = create_card(db, source, card, decks[&card.deck], now_ms)?;
        if !card.reviews.is_empty() {
            graded.push((id, card.reviews.as_slice()));
        }
    }
    report.cards = library.cards.len();
    report.images = source.copies.len();
    report.reviews = replay(db, &graded)?;
    Ok(report)
}

/// Create the decks parent-first, so nesting survives whatever order the archive lists them in, and
/// answer the id each index got.
fn create_decks(
    db: &impl TransferTarget,
    decks: &[Deck<'_>],
    source: &Source<'_>,
    now_ms: i64,
) -> Result<HashMap<usize, Id>, StoreError> {
    let mut children: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    for (index, deck) in decks.iter().enumerate() {
        children.entry(deck.parent).or_default().push(index);
    }
    let mut ids = HashMap::new();
    let mut ready = VecDeque::from(children.remove(&None).unwrap_or_default());
    while let Some(index) = ready.pop_front() {
        let deck = &decks[index];
        let created = db.staged(
            &Command::CreateDeck {
                parent: deck.parent.map(|parent| ids[&parent]),
                name: deck.name.to_string(),
            },
            now_ms,
        )?;
        let Outcome::Deck(id) = created else {
            return Err(source.refuse("a deck command did not return a deck"));
        };
        ids.insert(index, id);
        ready.extend(children.remove(&Some(index)).unwrap_or_default());
    }
    if ids.len() < decks.len() {
        return Err(source.refuse("its decks loop: one is nested inside itself"));
    }
    Ok(ids)
}

fn create_card(
    db: &impl TransferTarget,
    source: &mut Source<'_>,
    card: &Card<'_>,
    deck: Id,
    now_ms: i64,
) -> Result<Id, StoreError> {
    // Mochi ignores a templated card's own text, and writing it first would leave the card holding
    // the prompts that text asks for.
    let markdown = match card.template {
        Some(_) => String::new(),
        None => source.rewrite(card.content)?,
    };
    let Outcome::Card(id) = db.staged(&Command::CreateCard { deck, markdown }, now_ms)? else {
        return Err(source.refuse("a card command did not return a card"));
    };
    if !card.fields.is_empty() {
        let mut fields = Vec::with_capacity(card.fields.len());
        for (name, value) in &card.fields {
            fields.push((name.clone(), source.rewrite_field(value)?));
        }
        db.staged(&Command::SetFields { card: id, fields }, now_ms)?;
    }
    if let Some(template) = &card.template {
        let command = Command::SetCardTemplate {
            card: id,
            template: Some(source.rewrite(template)?),
            // The imported card takes the name its text and this template imply.
            name: None,
        };
        db.staged(&command, now_ms)?;
    }
    Ok(id)
}

/// Record each card's reviews on the prompts its stored text asks, and answer how many landed.
///
/// Mochi grades a card whole, so one review is a grade of `fwd` or of every hidden-text group. A
/// note asks nothing here and has nowhere to keep one.
fn replay(db: &impl TransferTarget, graded: &[(Id, &[Review])]) -> Result<usize, StoreError> {
    if graded.is_empty() {
        return Ok(0);
    }
    let library = db.snapshot()?;
    let texts: HashMap<Id, &str> = library
        .cards
        .iter()
        .map(|card| (card.id, card.markdown.as_str()))
        .collect();
    let mut landed = 0;
    for (card, reviews) in graded {
        let keys = hidden::shape(texts.get(card).copied().unwrap_or_default()).prompt_keys();
        if keys.is_empty() {
            continue;
        }
        for review in *reviews {
            for key in &keys {
                db.record_review(*card, key, review.grade, review.duration_ms, review.at)?;
            }
        }
        landed += reviews.len();
    }
    Ok(landed)
}

/// What an archive's data says, checked and put in the order it is written in.
struct Library<'v> {
    decks: Vec<Deck<'v>>,
    cards: Vec<Card<'v>>,
}

struct Deck<'v> {
    name: &'v str,
    /// The parent's index among the decks.
    parent: Option<usize>,
}

struct Card<'v> {
    /// The deck's index among the decks.
    deck: usize,
    content: &'v str,
    pos: Option<&'v str>,
    /// The template's text in typr's syntax, shared by every card that uses it.
    template: Option<Rc<str>>,
    /// Field names and values, named as the template names them.
    fields: Vec<(String, String)>,
    /// Oldest first.
    reviews: Vec<Review>,
}

struct Review {
    at: i64,
    grade: Grade,
    duration_ms: Option<i64>,
}

struct Template<'v> {
    /// `None` when the template has no text, which leaves a card its own.
    text: Option<Rc<str>>,
    /// The name each field id goes by in typr.
    names: HashMap<&'v str, String>,
}

impl<'v> Library<'v> {
    /// Check `data` and lay it out. A key this build does not know is ignored; one it knows and
    /// cannot read refuses the archive.
    fn read(data: &'v Value, now_ms: i64) -> Result<Self, String> {
        let mut templates = HashMap::new();
        for record in records(data, "templates", "the data")? {
            let id = text(record, "id", "a template")?.ok_or("a template has no :id")?;
            templates.insert(id, Template::read(record)?);
        }

        let mut decks = Vec::new();
        let mut parents = Vec::new();
        let mut by_id = HashMap::new();
        let mut cards = Vec::new();
        for record in records(data, "decks", "the data")? {
            let index = decks.len();
            let name = text(record, "name", "a deck")?.ok_or("a deck has no :name")?;
            if let Some(id) = text(record, "id", "a deck")?
                && by_id.insert(id, index).is_some()
            {
                return Err(format!("deck {id} appears more than once"));
            }
            parents.push(text(record, "parent-id", "a deck")?);
            decks.push(Deck { name, parent: None });
            for card in records(record, "cards", "a deck")? {
                cards.push(Card::read(card, index, &templates, now_ms)?);
            }
        }
        for (deck, parent) in decks.iter_mut().zip(parents) {
            if let Some(parent) = parent {
                let index = by_id.get(parent).ok_or_else(|| {
                    let name = deck.name;
                    format!("deck {name:?} sits in deck {parent}, which the archive does not hold")
                })?;
                deck.parent = Some(*index);
            }
        }
        for record in records(data, "cards", "the data")? {
            let what = card_name(record);
            let id = text(record, "deck-id", &what)?
                .ok_or_else(|| format!("{what} is in no deck and has no :deck-id"))?;
            let deck = by_id.get(id).ok_or_else(|| {
                format!("{what} names deck {id}, which the archive does not hold")
            })?;
            cards.push(Card::read(record, *deck, &templates, now_ms)?);
        }
        // Stable, so cards without a position keep the archive's order after those with one.
        cards.sort_by_key(|card| (card.pos.is_none(), card.pos));
        Ok(Self { decks, cards })
    }
}

impl<'v> Card<'v> {
    fn read(
        record: &'v Value,
        deck: usize,
        templates: &HashMap<&str, Template<'_>>,
        now_ms: i64,
    ) -> Result<Self, String> {
        let what = card_name(record);
        let mut fields = Vec::new();
        let mut shared = None;
        if let Some(id) = text(record, "template-id", &what)? {
            let template = templates.get(id).ok_or_else(|| {
                format!("{what} uses template {id}, which the archive does not hold")
            })?;
            shared = template.text.clone();
            for (key, value) in entries(record, "fields", &what)? {
                let id = key
                    .text()
                    .ok_or_else(|| format!("{what} has a field without an id"))?;
                // A value whose field the template lost is kept under its id: the store searches it.
                let name = template.names.get(id).map_or(id, String::as_str);
                let value = field_text(value)
                    .ok_or_else(|| format!("{what} has a value this build cannot read in {id}"))?;
                fields.push((name.to_string(), value));
            }
        }
        let mut reviews = Vec::new();
        for review in records(record, "reviews", &what)? {
            reviews.push(Review::read(review, now_ms).map_err(|why| format!("{what} {why}"))?);
        }
        reviews.sort_by_key(|review| review.at);
        Ok(Self {
            deck,
            content: text(record, "content", &what)?.unwrap_or_default(),
            pos: text(record, "pos", &what)?,
            template: shared,
            fields,
            reviews,
        })
    }
}

impl Review {
    fn read(record: &Value, now_ms: i64) -> Result<Self, String> {
        let at = match record.get("date") {
            Some(Value::Instant(at) | Value::Int(at)) => *at,
            _ => return Err("has a review without a :date".to_string()),
        };
        if at < 0 {
            return Err("has a review dated before 1970".to_string());
        }
        let grade = match record.get("remembered?") {
            Some(Value::Bool(true)) => Grade::Remembered,
            Some(Value::Bool(false)) => Grade::Forgot,
            _ => return Err("has a review without :remembered?".to_string()),
        };
        let seconds = match record.get("duration") {
            None => None,
            Some(Value::Int(seconds)) => Some(*seconds as f64),
            Some(Value::Float(seconds)) => Some(*seconds),
            Some(_) => Some(f64::NAN),
        };
        let duration_ms = seconds
            .map(|seconds| {
                Duration::try_from_secs_f64(seconds)
                    .ok()
                    .and_then(|length| i64::try_from(length.as_millis()).ok())
                    .ok_or("has a review whose :duration is not a length of time")
            })
            .transpose()?;
        Ok(Self {
            // A clock that ran ahead would otherwise schedule the card from a day not reached yet.
            at: at.min(now_ms),
            grade,
            duration_ms,
        })
    }
}

impl<'v> Template<'v> {
    fn read(record: &'v Value) -> Result<Self, String> {
        let mut names = HashMap::new();
        // What a placeholder writes, to what the field goes by here.
        let mut renamed = HashMap::new();
        let mut taken = HashSet::new();
        for (key, field) in entries(record, "fields", "a template")? {
            let id = key.text().ok_or("a template has a field without an id")?;
            let written = text(field, "name", "a template field")?
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(id);
            // typr computes a card's name and deck itself and ignores a field called either, and
            // `Name` is what Mochi calls every template's first field.
            let mut name = if template::is_dynamic(written) {
                format!("{written} field")
            } else {
                written.to_string()
            };
            while !taken.insert(name.clone()) {
                name.push_str(" 2");
            }
            renamed.entry(written).or_insert_with(|| name.clone());
            names.insert(id, name);
        }
        let text = text(record, "content", "a template")?
            .filter(|content| !content.trim().is_empty())
            .map(|content| convert_template(content, &renamed).into());
        Ok(Self { text, names })
    }
}

/// A Mochi template in typr's syntax, with its fields `renamed`.
///
/// `<<#Field>>…<</Field>>` becomes `{{#Field}}…{{/Field}}`. A block shown while a field is empty,
/// `<<^Field>>…<</Field>>`, has no counterpart: its markers are escaped, so they stay readable text
/// instead of being taken for fields.
fn convert_template(content: &str, renamed: &HashMap<&str, String>) -> String {
    let own = |name: &str| {
        let name = name.trim();
        renamed.get(name).map_or(name, String::as_str).to_string()
    };
    let mut out = String::with_capacity(content.len());
    let mut open: Vec<(String, bool)> = Vec::new();
    let mut rest = content;
    while let Some((before, after)) = rest.split_once("<<") {
        let Some((marker, tail)) = after.split_once(">>") else {
            break;
        };
        out.push_str(before);
        rest = tail;
        let marker = marker.trim();
        if let Some(name) = marker.strip_prefix('#') {
            let name = own(name);
            out.push_str(&format!("{{{{#{name}}}}}"));
            open.push((name, true));
            continue;
        }
        let converted = if let Some(name) = marker.strip_prefix('/') {
            let name = own(name);
            let opened = open.iter().rposition(|(own, _)| *own == name);
            opened
                .is_some_and(|at| open.remove(at).1)
                .then(|| format!("{{{{/{name}}}}}"))
        } else if let Some(name) = marker.strip_prefix('^') {
            open.push((own(name), false));
            None
        } else {
            Some(format!("<<{}>>", own(marker)))
        };
        out.push_str(&converted.unwrap_or_else(|| format!("<\\<{marker}>>")));
    }
    out.push_str(rest);
    out
}

/// The maps in the list under `key`, or none when `record` has no such key.
fn records<'v>(record: &'v Value, key: &str, what: &str) -> Result<&'v [Value], String> {
    match record.get(key) {
        None => Ok(&[]),
        Some(Value::List(items)) if items.iter().all(|item| matches!(item, Value::Map(_))) => {
            Ok(items)
        }
        Some(_) => Err(format!("{what} has :{key} that are not a list of maps")),
    }
}

/// The pairs of the map under `key`, or none when `record` has no such key.
fn entries<'v>(record: &'v Value, key: &str, what: &str) -> Result<&'v [(Value, Value)], String> {
    match record.get(key) {
        None => Ok(&[]),
        Some(Value::Map(pairs)) => Ok(pairs),
        Some(_) => Err(format!("{what} has :{key} that are not a map")),
    }
}

fn text<'v>(record: &'v Value, key: &str, what: &str) -> Result<Option<&'v str>, String> {
    record
        .get(key)
        .map(|value| {
            value
                .text()
                .ok_or_else(|| format!("{what} has a :{key} that is not text"))
        })
        .transpose()
}

fn card_name(record: &Value) -> String {
    match record.get("id").and_then(Value::text) {
        Some(id) => format!("card {id}"),
        None => "a card without an :id".to_string(),
    }
}

/// A field's value as text. An unticked checkbox is empty, which is what hides its block.
fn field_text(value: &Value) -> Option<String> {
    match value {
        Value::Nil | Value::Bool(false) => Some(String::new()),
        Value::Bool(true) => Some("true".to_string()),
        Value::Int(number) => Some(number.to_string()),
        Value::Float(number) => Some(number.to_string()),
        Value::Str(text) | Value::Keyword(text) => Some(text.clone()),
        // The format page gives a bare value; a field may also carry its id beside it.
        Value::Map(_) => value.get("value").map_or(Some(String::new()), field_text),
        Value::List(_) | Value::Instant(_) => None,
    }
}

/// The archive, and the pictures copied out of it so far.
struct Source<'a> {
    zip: ZipArchive<File>,
    archive: &'a Path,
    attachments: &'a Path,
    /// The name each copied entry got in the attachments folder.
    copies: HashMap<String, String>,
    /// The bytes the pictures may still take.
    room: u64,
}

impl<'a> Source<'a> {
    /// Open an archive, naming the file when it is not a zip at all.
    fn open(archive: &'a Path, attachments: &'a Path) -> Result<Self, StoreError> {
        let file = File::open(archive).map_err(|source| StoreError::Read {
            path: archive.to_path_buf(),
            source,
        })?;
        let zip = ZipArchive::new(file).map_err(|error| StoreError::Archive {
            path: archive.to_path_buf(),
            reason: error.to_string(),
        })?;
        Ok(Self {
            zip,
            archive,
            attachments,
            copies: HashMap::new(),
            room: PICTURES_LIMIT,
        })
    }

    fn refuse(&self, reason: impl Into<String>) -> StoreError {
        StoreError::Archive {
            path: self.archive.to_path_buf(),
            reason: reason.into(),
        }
    }

    fn holds(&self, entry: &str) -> bool {
        self.zip.index_for_name(entry).is_some()
    }

    fn data(&mut self) -> Result<Value, StoreError> {
        let (name, parsed) = if self.holds("data.json") {
            ("data.json", transit::parse(&self.read("data.json")?))
        } else if self.holds("data.edn") {
            let bytes = self.read("data.edn")?;
            let parsed = std::str::from_utf8(&bytes)
                .map_err(|error| error.to_string())
                .and_then(edn::parse);
            ("data.edn", parsed)
        } else {
            return Err(self.refuse(
                "it holds no data.json or data.edn. Export the deck from Mochi and import that file",
            ));
        };
        parsed.map_err(|reason| self.refuse(format!("{name} is malformed: {reason}")))
    }

    fn read(&mut self, name: &str) -> Result<Vec<u8>, StoreError> {
        let mut bytes = Vec::new();
        let read = match self.zip.by_name(name) {
            Ok(entry) => entry
                .take(ENTRY_LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = read {
            return Err(self.refuse(format!("{name:?} could not be read: {error}")));
        }
        if bytes.len() as u64 > ENTRY_LIMIT {
            return Err(self.refuse(format!(
                "{name:?} is larger than the {} MiB limit",
                ENTRY_LIMIT >> 20
            )));
        }
        Ok(bytes)
    }

    /// The name in the attachments folder of the file `reference` names, copying it out the first
    /// time it is asked for.
    fn copy(&mut self, reference: &str) -> Result<String, StoreError> {
        let entry = reference.strip_prefix(MEDIA).unwrap_or(reference);
        if let Some(name) = self.copies.get(entry) {
            return Ok(name.clone());
        }
        if !self.holds(entry) {
            return Err(self.refuse(format!(
                "a card names {entry:?}, which the archive does not hold"
            )));
        }
        let bytes = self.read(entry)?;
        self.room = self
            .room
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| self.refuse("its pictures take more than 2 GiB together"))?;
        let name =
            attach_bytes(self.attachments, entry, &bytes).map_err(|source| StoreError::Write {
                path: self.attachments.join(entry),
                source,
            })?;
        self.copies.insert(entry.to_string(), name.clone());
        Ok(name)
    }

    /// `text` with every file it names copied out and named as the copy is. Code is left as written.
    fn rewrite(&mut self, text: &str) -> Result<String, StoreError> {
        let code = scan::code_ranges(text);
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let mut from = 0;
            while let Some((span, reference)) = next_reference(line, from) {
                from = span.end;
                if !scan::inside(&code, start + span.start) {
                    out.push_str(&text[copied..start + span.start]);
                    out.push_str(&destination::write(&self.copy(reference)?));
                    copied = start + span.end;
                }
            }
            start += line.len();
        }
        out.push_str(&text[copied..]);
        Ok(out)
    }

    /// A field's value with its files rewritten. A value that is nothing but a file's name is one
    /// too: a template puts it inside `![](…)`.
    fn rewrite_field(&mut self, value: &str) -> Result<String, StoreError> {
        let whole = value.trim();
        if self.holds(whole.strip_prefix(MEDIA).unwrap_or(whole)) {
            return Ok(destination::write(&self.copy(whole)?));
        }
        self.rewrite(value)
    }
}

/// The next file `line` names at or after `from`, and the span its name is written in: an image's
/// destination, or `@media/…` anywhere.
fn next_reference(line: &str, from: usize) -> Option<(Range<usize>, &str)> {
    let mut at = from;
    loop {
        let image = line[at..].find("![").map(|found| at + found);
        let media = line[at..].find(MEDIA).map(|found| at + found);
        let start = match (image, media) {
            (Some(image), media) if media.is_none_or(|media| image < media) => {
                at = image + 2;
                // `![[…]]` embeds a card.
                if line[at..].starts_with('[') {
                    continue;
                }
                let Some(close) = line[at..].find("](") else {
                    continue;
                };
                at + close + 2
            }
            (_, Some(media)) => {
                let before = &line[..media];
                if before.ends_with("](<") {
                    media - 1
                } else if before.ends_with("](") {
                    media
                } else {
                    let end = line[media..]
                        .find(|c: char| c.is_whitespace() || "\"'()<>[]".contains(c))
                        .map_or(line.len(), |end| media + end);
                    at = end;
                    let name = &line[media..end];
                    if name.len() > MEDIA.len() && !line[end..].starts_with("<<") {
                        return Some((media..end, name));
                    }
                    continue;
                }
            }
            _ => return None,
        };
        let Some((written, length)) = image_destination(&line[start..]) else {
            at = start.max(at + 1);
            continue;
        };
        at = start + length - 1;
        // A title is dropped with the rewrite: typr draws no image that carries one.
        let name = written
            .split_once(" \"")
            .or_else(|| written.split_once(" '"))
            .map_or(written, |(name, _)| name)
            .trim();
        // Anything with a scheme or a root is outside the archive, and a placeholder is filled later.
        let outside =
            !name.starts_with(MEDIA) && (name.contains(':') || name.starts_with(['/', '#']));
        if !name.is_empty() && !outside && !name.contains("<<") {
            return Some((start..at, name));
        }
    }
}

/// [`destination::read`], and past a title that follows a destination in `<…>`.
fn image_destination(text: &str) -> Option<(&str, usize)> {
    destination::read(text).or_else(|| {
        let (name, title) = text.strip_prefix('<')?.split_once('>')?;
        let end = match title.strip_prefix(" \"") {
            Some(title) => title.find("\")")?,
            None => title.strip_prefix(" '")?.find("')")?,
        };
        // Past the name and the title, with `<`, `>`, a space, two quotes and the closing `)`.
        Some((name, name.len() + end + 6))
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_reference_that_is_not_finished_is_no_reference() {
        for line in [
            "![a](<b.png> é",
            "![a](<b.png> é)",
            "![a](<b.png",
            "![a](b.png",
            "![a](<@media/",
            "[a](@media/b.png",
            "[a](<@media/b.png",
            "![a]() ![](<>) ![[b]](",
            "![![![",
            "@media/",
            "@media/<<File>> @media/a<<File>> ![](<<File>>) ![](@media/<<File>>)",
        ] {
            assert_eq!(next_reference(line, 0), None, "{line}");
        }
    }

    #[test]
    fn pictures_past_the_archive_limit_are_refused() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let archive = dir.path().join("export.mochi");
        let mut zip = zip::ZipWriter::new(File::create(&archive).expect("an archive"));
        for name in ["a.png", "b.png"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .expect("a zip entry");
            zip.write_all(&[0; 600]).expect("a written entry");
        }
        zip.finish().expect("a finished archive");

        let attachments = dir.path().join("attachments");
        let mut source = Source::open(&archive, &attachments).expect("the archive");
        source.room = 1000;
        source.copy("a.png").expect("there is room for one");
        source.copy("a.png").expect("which is copied once");
        let error = source.copy("b.png").expect_err("and not for another");
        assert!(error.to_string().contains("2 GiB"), "{error}");
        assert!(!attachments.join("b.png").exists());
    }
}
