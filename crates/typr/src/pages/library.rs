//! The library's cards: which of them a selection shows, and the tiles the grid draws for them.
//! The screen itself is composed by `shell`, so there is one drawing of it.

use std::collections::HashSet;

use nsh_core::prelude::SharedString;
use typr_core::library::Inbox;
use typr_core::model::{CardMode, CardSummary, Id, Snapshot, Sort, SortDir, ViewMode, ViewSpec};

use crate::components::sidebar::{deck_of_key, selection_of_key, view_of_key};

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

/// The spec a view saved from `key` starts as: the scope on screen (a deck's cards, or the deck a
/// saved view keeps) narrowed and ordered by `filter`.
pub fn spec_for_new_view(snapshot: &Snapshot, key: Option<&str>, filter: &Filter) -> ViewSpec {
    // Notebook, because a saved view does not store `pinned_first`.
    workspace_spec(snapshot, key, filter, ViewMode::Notebook)
}

/// What narrows and orders the workspace's cards: the search, tags, mode, pin filter and sort. A
/// scope opens with its own default, and the user's changes live here until the scope changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub query: String,
    pub tags: Vec<String>,
    pub mode: CardMode,
    pub pinned_only: bool,
    pub sort: Sort,
    pub dir: SortDir,
}

impl Filter {
    /// The filter `key` opens with. A saved view copies its spec; a deck, the study filters and
    /// Archived read in deck order; the rest start with the latest edit.
    pub fn for_scope(snapshot: &Snapshot, key: Option<&str>) -> Filter {
        let spec = spec_of(snapshot, key).unwrap_or_default();
        let saved = key.is_some_and(|k| k.starts_with("view:"));
        let by_position = key
            .is_some_and(|k| k == "archived" || k.starts_with("deck:") || k.starts_with("inbox"));
        let (sort, dir) = if by_position && !saved {
            (Sort::Position, Sort::Position.natural())
        } else if saved {
            (spec.sort, spec.dir)
        } else {
            (spec.sort, spec.sort.natural())
        };
        Filter {
            query: spec.query,
            tags: spec.tags,
            mode: spec.mode,
            pinned_only: spec.pinned_only,
            sort,
            dir,
        }
    }

    /// Whether nothing has been changed from what `key` opens with.
    pub fn is_default_for(&self, snapshot: &Snapshot, key: Option<&str>) -> bool {
        *self == Filter::for_scope(snapshot, key)
    }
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

/// One step of the path above the cards: the sidebar key it returns to, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub key: SharedString,
    pub label: String,
}

fn crumb(key: impl Into<SharedString>, label: impl Into<String>) -> Crumb {
    Crumb {
        key: key.into(),
        label: label.into(),
    }
}

/// Home, then the deck's live ancestors top-down and the deck, or the one scope `key` names.
pub fn crumbs(snapshot: &Snapshot, key: Option<&str>) -> Vec<Crumb> {
    let mut path = vec![crumb("home", "Home")];
    let Some(key) = key else { return path };
    if let Some(id) = deck_of_key(key) {
        let mut chain = Vec::new();
        let mut seen = Vec::new();
        let mut current = snapshot.decks.iter().find(|deck| deck.id == id);
        while let Some(deck) = current {
            if seen.contains(&deck.id) {
                break;
            }
            seen.push(deck.id);
            if deck.id == id || !deck.archived {
                chain.push(crumb(format!("deck:{}", deck.id), deck.name.clone()));
            }
            current = deck
                .parent
                .and_then(|parent| snapshot.decks.iter().find(|d| d.id == parent));
        }
        path.extend(chain.into_iter().rev());
        return path;
    }
    let title = match key {
        "all" => "All cards".to_owned(),
        "inbox" => "Inbox".to_owned(),
        "inbox:due" => "Due today".to_owned(),
        "inbox:new" => "New cards".to_owned(),
        "archived" => "Archived".to_owned(),
        other => match (other.strip_prefix("tag:"), view_of_key(other)) {
            (Some(tag), _) => format!("Tag: {tag}"),
            (None, Some(id)) => match snapshot.views.iter().find(|v| v.id == id) {
                Some(view) => format!("View: {}", view.name),
                None => return path,
            },
            _ => return path,
        },
    };
    path.push(crumb(key.to_owned(), title));
    path
}

/// The heading of the workspace: the last crumb.
pub fn title_of(snapshot: &Snapshot, key: Option<&str>) -> String {
    crumbs(snapshot, key)
        .pop()
        .map(|c| c.label)
        .unwrap_or_default()
}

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
