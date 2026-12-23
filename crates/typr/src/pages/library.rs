//! The library's cards: which of them a selection shows, and the tiles the grid draws for them.
//! The screen itself is composed by `shell`, so there is one drawing of it.

use std::collections::HashSet;

use typr_core::model::{CardSummary, Id, Snapshot, ViewMode, ViewSpec};

use crate::scope::filter::{Filter, spec_of};
use crate::scope::key::{deck_of_key, selection_of_key};

/// The spec a view saved from `key` starts as: the scope on screen (a deck's cards, or the deck a
/// saved view keeps) narrowed and ordered by `filter`.
pub fn spec_for_new_view(snapshot: &Snapshot, key: Option<&str>, filter: &Filter) -> ViewSpec {
    // Notebook, because a saved view does not store `pinned_first`.
    workspace_spec(snapshot, key, filter, ViewMode::Notebook)
}

/// The cards the workspace shows for `key` under `filter`, in the order `view` draws them: pinned
/// cards first in every view but the Notebook. The study filters keep only the cards they queue.
pub fn workspace_cards(
    snapshot: &Snapshot,
    key: Option<&str>,
    filter: &Filter,
    view: ViewMode,
    now_ms: i64,
) -> Vec<CardSummary> {
    // A saved view that is gone has no scope, which must not read as "every card".
    if key.is_some_and(|k| k.starts_with("view:")) && spec_of(snapshot, key).is_none() {
        return Vec::new();
    }
    let spec = workspace_spec(snapshot, key, filter, view);
    let mut cards: Vec<CardSummary> = spec.cards(snapshot).into_iter().cloned().collect();
    if key.is_some_and(|k| k.starts_with("inbox")) {
        let queued: HashSet<Id> =
            typr_core::library::cards_in(snapshot, selection_of_key(key), now_ms)
                .iter()
                .map(|card| card.id)
                .collect();
        cards.retain(|card| queued.contains(&card.id));
    }
    cards
}

/// The spec the workspace reads `key` under `filter` with. The study filters add their queue on top
/// of it (see [`workspace_cards`]), which a spec cannot say.
pub fn workspace_spec(
    snapshot: &Snapshot,
    key: Option<&str>,
    filter: &Filter,
    view: ViewMode,
) -> ViewSpec {
    let mut spec = ViewSpec::default();
    // A saved view keeps the deck it was saved on; Filter carries no deck.
    spec.deck = key
        .and_then(deck_of_key)
        .or_else(|| spec_of(snapshot, key).and_then(|saved| saved.deck));
    spec.query = filter.query.clone();
    spec.tags = filter.tags.clone();
    spec.mode = filter.mode;
    spec.pinned_only = filter.pinned_only;
    spec.pinned_first = view != ViewMode::Notebook;
    spec.sort = filter.sort;
    spec.dir = filter.dir;
    spec
}

/// The card's index among every card of its deck, trashed and archived ones included, in the
/// store's order (`position`, then id): the index `Command::MoveCardTo` expects.
pub fn deck_rank(snapshot: &Snapshot, card: Id) -> Option<u32> {
    let deck = snapshot.cards.iter().find(|c| c.id == card)?.deck;
    let mut order: Vec<(i64, Id)> = snapshot
        .cards
        .iter()
        .filter(|c| c.deck == deck)
        .map(|c| (c.position, c.id))
        .collect();
    order.sort_unstable();
    order
        .iter()
        .position(|(_, id)| *id == card)
        .and_then(|at| u32::try_from(at).ok())
}

/// Where `MoveCardTo` sends `card` to step it one place up or down its deck: the rank of the
/// visible card of the same deck just before or after it in deck order (`position`, then id), not
/// in drawn order, which puts pinned cards first. `None` at either end, or when `card` is not in
/// `visible` (the caller passes it only under Deck order).
pub fn move_target(snapshot: &Snapshot, visible: &[Id], card: Id, up: bool) -> Option<u32> {
    let find = |id: Id| snapshot.cards.iter().find(|c| c.id == id);
    let deck = find(card)?.deck;
    let mut order: Vec<(i64, Id)> = visible
        .iter()
        .filter_map(|id| find(*id))
        .filter(|c| c.deck == deck)
        .map(|c| (c.position, c.id))
        .collect();
    order.sort_unstable();
    let at = order.iter().position(|(_, id)| *id == card)?;
    let (_, neighbour) = *order.get(if up { at.checked_sub(1)? } else { at + 1 })?;
    deck_rank(snapshot, neighbour)
}

/// The layout `key` is read in: a deck's own, else the one `scope_view` holds for every other scope.
pub fn view_of(snapshot: &Snapshot, key: Option<&str>, scope_view: ViewMode) -> ViewMode {
    key.and_then(deck_of_key)
        .and_then(|id| snapshot.decks.iter().find(|deck| deck.id == id))
        .map_or(scope_view, |deck| deck.view)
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
