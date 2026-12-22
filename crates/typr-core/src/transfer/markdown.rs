//! Markdown, one file per deck.
//!
//! A file starts with `# <deck name>` and holds that deck's text cards, each after a
//! `<!-- typr:card -->` line and followed by one newline. A card line that reads as the separator,
//! bare or behind backslashes, is written with one more backslash, so a card holding anything comes
//! back whole, and its own `---` and `{{…}}` are written verbatim. CRLF endings come back as LF.
//!
//! A file with no separator line, written by hand or elsewhere, is split on blank lines.

use std::path::{Path, PathBuf};

use crate::error::StoreError;
use crate::model::{CardKind, Id, ImportReport};
use crate::store::{Command, Outcome};

use super::target::TransferTarget;

const SEPARATOR: &str = "<!-- typr:card -->";

/// Whether a card line has to carry one more backslash in a file than it does in the card.
fn reads_as_separator(line: &str) -> bool {
    line.trim_start_matches('\\') == SEPARATOR
}

/// Write one file per deck under `target`, and answer how many cards were written.
pub(crate) fn export(
    db: &impl TransferTarget,
    deck: Id,
    target: &Path,
) -> Result<usize, StoreError> {
    let snapshot = db.snapshot()?;
    if !snapshot.decks.iter().any(|row| row.id == deck) {
        return Err(StoreError::Missing {
            what: "deck",
            id: deck,
        });
    }
    std::fs::create_dir_all(target).map_err(|source| StoreError::Write {
        path: target.to_path_buf(),
        source,
    })?;
    let under = snapshot.subtree(Some(deck));
    let mut written = 0;
    for row in snapshot.decks.iter().filter(|row| under.contains(&row.id)) {
        let cards: Vec<String> = snapshot
            .cards
            .iter()
            .filter(|card| {
                card.deck == row.id && card.trashed_at.is_none() && card.kind != CardKind::Diagram
            })
            .map(|card| escape(&card.markdown))
            .collect();
        // A line break in a name would put lines of its own into the file.
        let mut body = format!("# {}\n\n", row.name.replace(['\r', '\n'], " "));
        for card in &cards {
            body.push_str(&format!("{SEPARATOR}\n{card}\n"));
        }
        let file = free_name(target, &file_name(&row.name));
        std::fs::write(&file, body).map_err(|source| StoreError::Write {
            path: file.clone(),
            source,
        })?;
        written += cards.len();
    }
    Ok(written)
}

/// Read `source` into `deck`.
///
/// The deck heading is provenance: an import lands in the deck its caller chose, so a file can be
/// moved between decks without editing it.
pub(crate) fn import(
    db: &impl TransferTarget,
    deck: Id,
    source: &Path,
    now_ms: i64,
) -> Result<ImportReport, StoreError> {
    let text = std::fs::read_to_string(source).map_err(|error| StoreError::Read {
        path: source.to_path_buf(),
        source: error,
    })?;
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .replace("\r\n", "\n");
    let cards = if text.split('\n').any(|line| line == SEPARATOR) {
        separated(&text)
    } else {
        blocks(&text)
    };
    let cards: Vec<String> = cards
        .into_iter()
        .filter(|card| !card.trim().is_empty())
        .collect();
    if cards.is_empty() {
        return Err(StoreError::Malformed {
            path: source.to_path_buf(),
            reason: "the file holds no card".to_string(),
        });
    }

    let mut report = ImportReport::default();
    for markdown in cards {
        let outcome = db.staged(&Command::CreateCard { deck, markdown }, now_ms)?;
        if !matches!(outcome, Outcome::Card(_)) {
            return Err(StoreError::Malformed {
                path: source.to_path_buf(),
                reason: "a card command did not return a card".to_string(),
            });
        }
        report.cards += 1;
    }
    Ok(report)
}

fn escape(markdown: &str) -> String {
    // CRLF first: import reads it as LF, which would bare a separator line that ended in one.
    let lines: Vec<String> = markdown
        .replace("\r\n", "\n")
        .split('\n')
        .map(|line| {
            if reads_as_separator(line) {
                format!("\\{line}")
            } else {
                line.to_string()
            }
        })
        .collect();
    lines.join("\n")
}

/// The cards of a file that marks them. Text above the first mark, past the deck heading, was typed
/// by hand and is one card more.
fn separated(text: &str) -> Vec<String> {
    let mut above: Vec<&str> = Vec::new();
    let mut cards: Vec<Vec<&str>> = Vec::new();
    for line in text.strip_suffix('\n').unwrap_or(text).split('\n') {
        if line == SEPARATOR {
            cards.push(Vec::new());
        } else if let Some(card) = cards.last_mut() {
            card.push(if reads_as_separator(line) {
                &line[1..]
            } else {
                line
            });
        } else {
            above.push(line);
        }
    }
    let above = above.join("\n");
    std::iter::once(after_heading(&above).trim_matches('\n').to_string())
        .chain(cards.into_iter().map(|lines| lines.join("\n")))
        .collect()
}

/// `text` without the deck heading: a first `# ` line that ends it or has a blank line after it.
fn after_heading(text: &str) -> &str {
    match text.find('\n') {
        Some(end)
            if text[..end].trim_start().starts_with("# ")
                && (text[end + 1..].is_empty() || text[end + 1..].starts_with('\n')) =>
        {
            &text[end + 1..]
        }
        None if text.trim_start().starts_with("# ") => "",
        _ => text,
    }
}

/// The cards of a file without marks: the blocks between blank lines, after a deck heading.
fn blocks(text: &str) -> Vec<String> {
    after_heading(text)
        .split("\n\n")
        .map(|block| block.trim_matches(['\n', '\r']).to_string())
        .collect()
}

/// A deck name that is safe as a file name on every desktop the app runs on.
fn file_name(deck: &str) -> String {
    let cleaned: String = deck
        .chars()
        .map(|character| {
            if character.is_control() || matches!(character, '/' | '\\' | ':') {
                '-'
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "deck.md".to_string()
    } else {
        format!("{trimmed}.md")
    }
}

/// The same rule the attachments folder uses: never overwrite a file an earlier export wrote.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    };
    let mut candidate = dir.join(name);
    let mut copy = 1;
    while candidate.exists() {
        copy += 1;
        candidate = dir.join(format!("{stem}-{copy}{extension}"));
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deck_name_cannot_open_a_folder() {
        assert_eq!(file_name("A/B: C"), "A-B- C.md");
        assert_eq!(file_name("  ..  "), "deck.md");
    }

    #[test]
    fn an_existing_file_is_not_overwritten() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(dir.path().join("Spanish.md"), "first").expect("a first export");
        let next = free_name(dir.path(), "Spanish.md");
        assert_eq!(
            next.file_name().and_then(|name| name.to_str()),
            Some("Spanish-2.md")
        );
    }
}
