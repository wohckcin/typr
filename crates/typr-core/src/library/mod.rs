//! Library rules: card and deck edit validation, inbox filtering, and due counts.
//!
//! Keeping these rules here as pure functions over [`Snapshot`] ensures every front end gets the
//! same answers without touching a database or a toolkit.

use std::collections::{HashMap, HashSet};

use crate::model::{CardSummary, Deck, Id, Snapshot};

/// Which part of the Inbox a selection reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inbox {
    /// Due now or new.
    All,
    /// A prompt is due now.
    Due,
    /// A prompt was never scheduled.
    New,
}

/// Which slice of the library a caller is viewing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// Every live (non-archived, non-trashed) card across all decks.
    All,
    /// One of the Inbox study queues.
    Inbox(Inbox),
    /// A specific deck.
    Deck(Id),
}

/// Whether the text holds anything once trimmed; an empty card is not saved.
pub fn has_content(markdown: &str) -> bool {
    !markdown.trim().is_empty()
}

/// A deck name without surrounding whitespace, or `None` when nothing is left.
pub fn deck_name(raw: &str) -> Option<&str> {
    Some(raw.trim()).filter(|name| !name.is_empty())
}

/// The deck a new card goes to: `selected_deck` when it exists and is open, otherwise the first
/// deck that is not archived. `None` when every deck is archived.
pub fn deck_for_new_card(snapshot: &Snapshot, selected_deck: Option<Id>) -> Option<Id> {
    let open = |deck: &&Deck| !deck.archived;
    selected_deck
        .and_then(|id| snapshot.decks.iter().find(|deck| deck.id == id))
        .filter(open)
        .or_else(|| snapshot.decks.iter().find(open))
        .map(|deck| deck.id)
}

/// The card to select once `trashed` has left the list: the one that took its place, or the new
/// last card. `before` and `after` are the shown ids around the trash.
pub fn selection_after_trash(before: &[Id], trashed: Id, after: &[Id]) -> Option<Id> {
    let at = before.iter().position(|id| *id == trashed)?;
    after.get(at).or_else(|| after.last()).copied()
}

/// What stops a deck from being deleted: cards, trashed cards, or sub-decks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeckContents {
    pub cards: usize,
    pub trashed_cards: usize,
    pub subdecks: usize,
}

impl DeckContents {
    /// Construct a [`DeckContents`] summary from its counts.
    pub fn new(cards: usize, trashed_cards: usize, subdecks: usize) -> Self {
        Self {
            cards,
            trashed_cards,
            subdecks,
        }
    }

    /// Whether the deck holds nothing and can be deleted safely.
    pub fn is_empty(self) -> bool {
        self.cards == 0 && self.trashed_cards == 0 && self.subdecks == 0
    }

    /// Why the deck cannot be deleted, or `None` when it is empty.
    pub fn blocker_reason(self) -> Option<String> {
        let mut parts = Vec::new();
        if self.subdecks > 0 {
            parts.push(if self.subdecks == 1 {
                "1 sub-deck".to_owned()
            } else {
                format!("{} sub-decks", self.subdecks)
            });
        }
        if self.cards > 0 {
            parts.push(if self.cards == 1 {
                "1 card".to_owned()
            } else {
                format!("{} cards", self.cards)
            });
        }
        if self.trashed_cards > 0 {
            parts.push(if self.trashed_cards == 1 {
                "1 card in Trash".to_owned()
            } else {
                format!("{} cards in Trash", self.trashed_cards)
            });
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// Counts what still references `deck` in `snapshot`: sub-decks, non-trashed cards (including
/// archived ones), and trashed cards.
pub fn deck_contents(snapshot: &Snapshot, deck: Id) -> DeckContents {
    let subdecks = snapshot
        .decks
        .iter()
        .filter(|d| d.parent == Some(deck))
        .count();
    let mut cards = 0;
    let mut trashed_cards = 0;
    for card in snapshot.cards.iter().filter(|c| c.deck == deck) {
        if card.trashed_at.is_some() {
            trashed_cards += 1;
        } else {
            cards += 1;
        }
    }
    DeckContents {
        cards,
        trashed_cards,
        subdecks,
    }
}

/// What to select once `deck` has been deleted: its live parent deck if one exists, otherwise
/// `Selection::Inbox(Inbox::All)`.
pub fn selection_after_deck_delete(snapshot: &Snapshot, deck: Id) -> Selection {
    snapshot
        .decks
        .iter()
        .find(|d| d.id == deck)
        .and_then(|d| d.parent)
        .filter(|parent| {
            snapshot
                .decks
                .iter()
                .any(|d| d.id == *parent && !d.archived)
        })
        .map(Selection::Deck)
        .unwrap_or(Selection::Inbox(Inbox::All))
}

/// The studyable cards `which` names at `now_ms`, each once: not archived, not trashed, in no
/// archived deck (or descendant of one), with at least one prompt (a note never queues).
pub fn inbox_cards(snapshot: &Snapshot, now_ms: i64, which: Inbox) -> Vec<CardSummary> {
    let shut = snapshot.archived_deck_ids();
    snapshot
        .cards
        .iter()
        .filter(|card| {
            !card.archived
                && card.trashed_at.is_none()
                && card.prompts > 0
                && !shut.contains(&card.deck)
        })
        .filter(|card| {
            let due = card.due_at.is_some_and(|at| at <= now_ms);
            let new = card.unscheduled > 0;
            match which {
                Inbox::All => due || new,
                Inbox::Due => due,
                Inbox::New => new,
            }
        })
        .cloned()
        .collect()
}

/// Which cards `selection` shows: the Inbox rows' cards, the cards of one deck, or every live card.
pub fn cards_in(snapshot: &Snapshot, selection: Selection, now_ms: i64) -> Vec<CardSummary> {
    match selection {
        Selection::Inbox(which) => inbox_cards(snapshot, now_ms, which),
        Selection::Deck(deck) => snapshot
            .cards
            .iter()
            .filter(|card| !card.archived && card.trashed_at.is_none() && card.deck == deck)
            .cloned()
            .collect(),
        Selection::All => snapshot
            .cards
            .iter()
            .filter(|card| !card.archived && card.trashed_at.is_none())
            .cloned()
            .collect(),
    }
}

/// How many prompts are due in each deck's subtree at `now_ms`: a due card counts for its own deck
/// and every deck above it. Archived decks (and decks under them), archived cards, trashed cards,
/// and 0-prompt notes count for nothing.
pub fn due_counts(snapshot: &Snapshot, now_ms: i64) -> HashMap<Id, u32> {
    let parents: HashMap<Id, Option<Id>> = snapshot
        .decks
        .iter()
        .map(|deck| (deck.id, deck.parent))
        .collect();
    let shut = snapshot.archived_deck_ids();
    let mut counts: HashMap<Id, u32> = HashMap::new();
    for card in &snapshot.cards {
        let Some(due_at) = card.due_at else {
            continue;
        };
        if due_at > now_ms
            || card.archived
            || card.trashed_at.is_some()
            || card.prompts == 0
            || shut.contains(&card.deck)
        {
            continue;
        }
        let mut current = Some(card.deck);
        let mut seen = HashSet::new();
        while let Some(id) = current {
            if shut.contains(&id) || !seen.insert(id) {
                break;
            }
            let Some(parent) = parents.get(&id).copied() else {
                break;
            };
            *counts.entry(id).or_insert(0) += 1;
            current = parent;
        }
    }
    counts
}

#[cfg(test)]
mod tests;
