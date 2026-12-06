//! The library's cards: which of them a selection shows, and the tiles the grid draws for them.
//! The screen itself is composed by `shell`, so there is one drawing of it.

use typr_core::model::{CardMode, CardSummary, Snapshot, ViewSpec};

use super::grid::{Tile, tile_of};
use crate::components::sidebar::{deck_of_key, selection_of_key};

/// The filter a sidebar key stands for, when it is one `ViewSpec` can say: Home and All cards, a tag
/// (its child tags included), a saved view, or Archived. `None` for a deck, a study filter, or a key
/// that names nothing.
pub fn spec_of(snapshot: &Snapshot, key: Option<&str>) -> Option<ViewSpec> {
    let mut spec = ViewSpec::default();
    match key {
        None | Some("home" | "all") => {}
        Some("archived") => spec.mode = CardMode::Archived,
        Some(other) => {
            if let Some(path) = other.strip_prefix("tag:") {
                spec.tags = vec![path.to_owned()];
            } else {
                let id: i64 = other.strip_prefix("view:")?.parse().ok()?;
                return snapshot
                    .views
                    .iter()
                    .find(|v| v.id == id)
                    .map(|v| v.spec.clone());
            }
        }
    }
    Some(spec)
}

/// The spec a view saved from `key` starts as: the scope on screen, or the deck's cards, with the
/// search field's `query`.
pub fn spec_for_new_view(snapshot: &Snapshot, key: Option<&str>, query: &str) -> ViewSpec {
    let mut spec = spec_of(snapshot, key).unwrap_or_else(|| {
        let mut spec = ViewSpec::default();
        spec.deck = key.and_then(deck_of_key);
        spec
    });
    spec.query = query.to_owned();
    spec
}

/// Which cards a sidebar selection shows: a scope `spec_of` knows, else the study filters' cards,
/// the cards of one deck `deck:<id>`, or every live card for any other key.
pub fn cards_in(snapshot: &Snapshot, selection: Option<&str>, now_ms: i64) -> Vec<CardSummary> {
    match spec_of(snapshot, selection) {
        // A saved view that is gone has no scope, which must not read as "every card".
        None if selection.is_some_and(|k| k.starts_with("view:")) => Vec::new(),
        Some(spec) => spec.cards(snapshot).into_iter().cloned().collect(),
        None => typr_core::library::cards_in(snapshot, selection_of_key(selection), now_ms),
    }
}

/// Why the grid is empty, for the selected `key` and the search `query`.
pub fn empty_message(key: Option<&str>, query: &str) -> &'static str {
    if !query.is_empty() {
        return "No cards match your search";
    }
    match key {
        Some("inbox:due") => "Nothing is due. You're done for today",
        Some("inbox:new") => "No new cards to learn",
        Some("inbox") => "No cards are due or new",
        Some("home" | "all") => "No cards yet",
        Some(key) if key.starts_with("tag:") => "No cards have this tag",
        Some(key) if key.starts_with("view:") => "No cards match this view",
        Some("archived") => "Nothing is archived",
        _ => "This deck has no cards yet",
    }
}

/// Whether an empty grid offers New card: not under a search or a study filter, where a new card
/// would not show.
pub fn offers_new_card(key: Option<&str>, query: &str) -> bool {
    query.is_empty()
        && !matches!(key, Some("inbox:due" | "inbox:new" | "archived"))
        && !key.is_some_and(|k| k.starts_with("tag:") || k.starts_with("view:"))
}

/// Tiles for `cards` whose preview contains `query` (case-insensitive), pinned cards first.
pub fn tiles_for(cards: &[CardSummary], query: &str, now_ms: i64) -> Vec<Tile> {
    let needle = query.to_lowercase();
    let mut matching: Vec<&CardSummary> = cards
        .iter()
        .filter(|card| needle.is_empty() || card.preview.to_lowercase().contains(&needle))
        .collect();
    matching.sort_by_key(|card| (!card.pinned, card.position));
    matching
        .into_iter()
        .map(|card| tile_of(card, now_ms))
        .collect()
}
