//! What a scope holds: the decks directly under it, and its due and new cards.

use typr_core::library::Inbox;
use typr_core::model::{Id, Snapshot};

use super::key::deck_of_key;

/// A deck directly under the deck on screen, as its tile says it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChildDeck {
    pub id: Id,
    pub name: String,
    pub cards: usize,
    pub due: u32,
}

/// The live decks directly under the `deck:` key, by name; any other key has none.
pub fn child_decks(snapshot: &Snapshot, key: Option<&str>, now_ms: i64) -> Vec<ChildDeck> {
    let Some(parent) = key.and_then(deck_of_key) else {
        return Vec::new();
    };
    let due = typr_core::library::due_counts(snapshot, now_ms);
    let mut children: Vec<ChildDeck> = snapshot
        .decks
        .iter()
        .filter(|deck| deck.parent == Some(parent) && !deck.archived)
        .map(|deck| {
            let subtree = snapshot.subtree(Some(deck.id));
            ChildDeck {
                id: deck.id,
                name: deck.name.clone(),
                cards: snapshot
                    .cards
                    .iter()
                    .filter(|c| !c.archived && c.trashed_at.is_none() && subtree.contains(&c.deck))
                    .count(),
                due: due.get(&deck.id).copied().unwrap_or(0),
            }
        })
        .collect();
    children.sort_by(|a, b| a.name.cmp(&b.name));
    children
}

/// The due and new cards of the deck's subtree, or of the whole library for any other key. New cards
/// are capped by `allowance`, what the store can still serve today, or by the daily cap before it
/// has answered.
pub fn review_counts(
    snapshot: &Snapshot,
    key: Option<&str>,
    now_ms: i64,
    allowance: Option<usize>,
) -> (usize, usize) {
    let scope = snapshot.subtree(key.and_then(deck_of_key));
    let count = |which| {
        typr_core::library::inbox_cards(snapshot, now_ms, which)
            .iter()
            .filter(|card| scope.contains(&card.deck))
            .count()
    };
    let allowance = allowance.unwrap_or(snapshot.settings.new_per_day as usize);
    (count(Inbox::Due), count(Inbox::New).min(allowance))
}
