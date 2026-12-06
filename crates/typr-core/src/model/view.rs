//! Deck layouts, saved filters, and list ordering.
//!
//! [`ViewMode`] records how a deck is read (`grid`, `list`, `notebook`, `column`). [`ViewSpec`]
//! describes a filtered and sorted slice of a [`Snapshot`].

use super::{CardSummary, Id, Snapshot, folded};
use crate::shuffle::Shuffle;

/// The layout a deck is shown in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    /// Cards as tiles, as many across as the window holds.
    #[default]
    Grid,
    /// One line per card, which is the only layout a version-11 library had.
    List,
    /// Every card's contents in full, stacked.
    Notebook,
    /// One card's contents at reading width.
    Column,
    /// One row per card, with sortable columns.
    Table,
}

impl ViewMode {
    /// Every view, in the order the switcher shows them.
    pub const ALL: [ViewMode; 5] = [
        ViewMode::Grid,
        ViewMode::List,
        ViewMode::Column,
        ViewMode::Notebook,
        ViewMode::Table,
    ];

    /// The name the store writes, and the name a settings file would show.
    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::Grid => "grid",
            ViewMode::List => "list",
            ViewMode::Notebook => "notebook",
            ViewMode::Column => "column",
            ViewMode::Table => "table",
        }
    }

    /// An unknown name reads as the grid, so a hand-edited file cannot leave a deck unreadable.
    pub fn parse(value: &str) -> ViewMode {
        match value {
            "list" => ViewMode::List,
            "notebook" => ViewMode::Notebook,
            "column" => ViewMode::Column,
            "table" => ViewMode::Table,
            _ => ViewMode::Grid,
        }
    }

    /// What the switcher's button says.
    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Grid => "Grid",
            ViewMode::List => "List",
            ViewMode::Notebook => "Notebook",
            ViewMode::Column => "Column",
            ViewMode::Table => "Table",
        }
    }
}

/// Which slice of the library a list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardMode {
    #[default]
    Active,
    Archived,
    Trash,
}

/// How a list is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// The order cards sit in their deck.
    Position,
    #[default]
    LastEdited,
    Created,
    FirstSide,
    DueDate,
    Reviews,
}

impl Sort {
    /// Every order the control offers, in the order it offers them.
    pub const ALL: [Sort; 6] = [
        Sort::Position,
        Sort::LastEdited,
        Sort::Created,
        Sort::FirstSide,
        Sort::DueDate,
        Sort::Reviews,
    ];

    /// The direction this order runs in when it is chosen.
    pub fn natural(self) -> SortDir {
        match self {
            Sort::LastEdited | Sort::Created | Sort::Reviews => SortDir::Descending,
            Sort::Position | Sort::FirstSide | Sort::DueDate => SortDir::Ascending,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Sort::Position => "position",
            Sort::LastEdited => "edited",
            Sort::Created => "created",
            Sort::FirstSide => "first-side",
            Sort::DueDate => "due",
            Sort::Reviews => "reviews",
        }
    }

    /// The label the sort control shows.
    pub fn label(self) -> &'static str {
        match self {
            Sort::Position => "Deck order",
            Sort::LastEdited => "Last edited",
            Sort::Created => "Created",
            Sort::FirstSide => "First side",
            Sort::DueDate => "Due date",
            Sort::Reviews => "Reviews",
        }
    }

    /// `None` for a key no build of typr writes.
    pub fn parse(text: &str) -> Option<Sort> {
        Sort::ALL.into_iter().find(|sort| sort.as_str() == text)
    }

    /// The cards in this order.
    pub fn order<'a>(&self, cards: Vec<&'a CardSummary>, dir: SortDir) -> Vec<&'a CardSummary> {
        let mut undated = Vec::new();
        let mut keyed: Vec<(Key, &'a CardSummary)> = Vec::with_capacity(cards.len());
        for card in cards {
            match self.key(card) {
                Some(key) => keyed.push((key, card)),
                None => undated.push(card),
            }
        }
        keyed.sort_by(|(left_key, left), (right_key, right)| {
            let order = left_key.cmp(right_key);
            let order = if dir == SortDir::Descending {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| left.id.cmp(&right.id))
        });
        let mut ordered: Vec<&'a CardSummary> = keyed.into_iter().map(|(_, card)| card).collect();
        ordered.extend(undated);
        ordered
    }

    fn key(&self, card: &CardSummary) -> Option<Key> {
        match self {
            Sort::Position => Some(Key::Pair(card.deck, card.position)),
            Sort::LastEdited => Some(Key::Int(card.updated_at)),
            Sort::Created => Some(Key::Int(card.created_at)),
            Sort::FirstSide => Some(Key::Text(folded(&card.preview))),
            Sort::Reviews => Some(Key::Count(card.reviews)),
            Sort::DueDate => card.due_at.map(Key::Int),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Pair(i64, i64),
    Int(i64),
    Count(u32),
    Text(String),
}

/// Which way an order runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortDir {
    #[default]
    Ascending,
    Descending,
}

impl SortDir {
    pub fn as_str(self) -> &'static str {
        match self {
            SortDir::Ascending => "asc",
            SortDir::Descending => "desc",
        }
    }

    pub fn parse(text: &str) -> Option<SortDir> {
        match text {
            "asc" => Some(SortDir::Ascending),
            "desc" => Some(SortDir::Descending),
            _ => None,
        }
    }

    pub fn flipped(self) -> SortDir {
        match self {
            SortDir::Ascending => SortDir::Descending,
            SortDir::Descending => SortDir::Ascending,
        }
    }
}

/// Everything a list is filtered and ordered by.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ViewSpec {
    pub deck: Option<Id>,
    pub query: String,
    pub tags: Vec<String>,
    pub mode: CardMode,
    pub pinned_only: bool,
    /// Lifts pinned cards above the rest, keeping each group's order. Not saved with a view.
    pub pinned_first: bool,
    pub sort: Sort,
    pub dir: SortDir,
}

impl ViewSpec {
    /// The list as this spec selects it: filtered, then ordered.
    pub fn cards<'a>(&self, snapshot: &'a Snapshot) -> Vec<&'a CardSummary> {
        let needle = folded(&self.query);
        let wanted: Vec<String> = self.tags.iter().map(|tag| folded(tag)).collect();
        let scope = self
            .deck
            .filter(|deck| snapshot.decks.iter().any(|own| own.id == *deck));
        let subtree = snapshot.subtree(scope);
        let visible = snapshot.studyable_decks();
        let cards: Vec<&CardSummary> = snapshot
            .cards
            .iter()
            .filter(|card| card.mode_matches(self.mode, &visible))
            .filter(|card| scope.is_none() || subtree.contains(&card.deck))
            .filter(|card| !self.pinned_only || card.pinned)
            .filter(|card| {
                wanted.iter().all(|tag| {
                    card.tags.iter().any(|own| {
                        let own = folded(own);
                        own.as_str() == tag.as_str() || own.starts_with(&format!("{tag}/"))
                    })
                })
            })
            .filter(|card| {
                needle.is_empty()
                    || card.search_text.contains(&needle)
                    || card.tags.iter().any(|own| folded(own).contains(&needle))
            })
            .collect();
        let mut ordered = self.sort.order(cards, self.dir);
        if self.pinned_first {
            ordered.sort_by_key(|card| !card.pinned); // stable
        }
        ordered
    }
}

/// A view as the store holds it.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct SavedView {
    pub id: Id,
    pub name: String,
    pub spec: ViewSpec,
}

impl SavedView {
    /// Whether the deck this view was saved on is gone.
    pub fn scope_missing(&self, snapshot: &Snapshot) -> bool {
        self.spec
            .deck
            .is_some_and(|deck| !snapshot.decks.iter().any(|own| own.id == deck))
    }
}

impl Snapshot {
    /// The cards a library list shows for a filter: those `spec` keeps, in its order.
    pub fn cards_matching(&self, spec: &ViewSpec) -> Vec<&CardSummary> {
        spec.cards(self)
    }
}

/// A shuffle: an order for a moment, never one a view keeps.
pub fn shuffled(mut cards: Vec<&CardSummary>, seed: u64) -> Vec<&CardSummary> {
    Shuffle::new(seed).reorder(&mut cards);
    cards
}

#[cfg(test)]
mod tests {
    use super::ViewMode::*;
    use super::*;
    use crate::model::Deck;

    fn library(count: i64) -> Snapshot {
        let deck = Deck {
            id: 1,
            parent: None,
            name: "Biology".to_string(),
            archived: false,
            reverse: None,
            template: None,
            view: ViewMode::Grid,
        };
        Snapshot {
            decks: vec![deck],
            cards: (1..=count)
                .map(|id| CardSummary {
                    id,
                    deck: 1,
                    preview: format!("Card {id}"),
                    updated_at: id,
                    ..CardSummary::default()
                })
                .collect(),
            ..Snapshot::default()
        }
    }

    fn ids(cards: &[&CardSummary]) -> Vec<Id> {
        cards.iter().map(|card| card.id).collect()
    }

    #[test]
    fn every_view_round_trips_through_its_name() {
        for view in ViewMode::ALL {
            assert_eq!(
                ViewMode::parse(view.as_str()),
                view,
                "{view:?} lost its name"
            );
        }
    }

    #[test]
    fn an_unknown_name_reads_as_the_grid() {
        assert_eq!(
            ViewMode::parse("masonry"),
            Grid,
            "a deck must read as something"
        );
        assert_eq!(ViewMode::parse(""), Grid);
    }

    #[test]
    fn the_grid_is_the_default() {
        assert_eq!(ViewMode::default(), Grid, "a deck with no view is a grid");
    }

    #[test]
    fn the_switcher_lists_five_views_each_once() {
        assert_eq!(ViewMode::ALL.len(), 5);
        assert_eq!(ViewMode::ALL[4], Table);
        assert_eq!(ViewMode::parse("table"), Table);
        for (index, view) in ViewMode::ALL.iter().enumerate() {
            assert_eq!(
                ViewMode::ALL.iter().position(|other| other == view),
                Some(index),
                "{view:?} is listed twice"
            );
            assert!(!view.label().is_empty(), "{view:?} has no label");
        }
    }

    #[test]
    fn each_order_runs_both_ways() {
        let mut snapshot = library(3);
        snapshot.cards[0].created_at = 30;
        snapshot.cards[1].created_at = 10;
        snapshot.cards[2].created_at = 20;
        snapshot.cards[0].reviews = 5;
        snapshot.cards[1].reviews = 1;
        snapshot.cards[2].reviews = 9;
        snapshot.cards[0].preview = "Zebra".to_string();
        snapshot.cards[1].preview = "apple".to_string();
        snapshot.cards[2].preview = "Mango".to_string();

        let all = |sort: Sort, dir: SortDir| ids(&sort.order(snapshot.cards.iter().collect(), dir));

        assert_eq!(all(Sort::LastEdited, SortDir::Ascending), vec![1, 2, 3]);
        assert_eq!(all(Sort::LastEdited, SortDir::Descending), vec![3, 2, 1]);
        assert_eq!(all(Sort::Created, SortDir::Ascending), vec![2, 3, 1]);
        assert_eq!(all(Sort::Created, SortDir::Descending), vec![1, 3, 2]);
        assert_eq!(all(Sort::Reviews, SortDir::Ascending), vec![2, 1, 3]);
        assert_eq!(all(Sort::Reviews, SortDir::Descending), vec![3, 1, 2]);
        assert_eq!(all(Sort::FirstSide, SortDir::Ascending), vec![2, 3, 1]);
        assert_eq!(all(Sort::FirstSide, SortDir::Descending), vec![1, 3, 2]);
    }

    #[test]
    fn a_card_with_nothing_scheduled_comes_last_either_way() {
        let mut snapshot = library(4);
        snapshot.cards[0].due_at = None;
        snapshot.cards[1].due_at = Some(300);
        snapshot.cards[2].due_at = None;
        snapshot.cards[3].due_at = Some(100);

        let soonest =
            ids(&Sort::DueDate.order(snapshot.cards.iter().collect(), SortDir::Ascending));
        assert_eq!(soonest, vec![4, 2, 1, 3], "earliest first, undated last");

        let latest =
            ids(&Sort::DueDate.order(snapshot.cards.iter().collect(), SortDir::Descending));
        assert_eq!(latest, vec![2, 4, 1, 3], "latest first, undated still last");
    }

    #[test]
    fn a_shuffle_only_reorders() {
        let snapshot = library(20);
        let cards: Vec<&CardSummary> = snapshot.cards.iter().collect();
        let mixed = shuffled(cards.clone(), 42);
        let mut before: Vec<Id> = ids(&cards);
        let mut after: Vec<Id> = ids(&mixed);
        assert_ne!(
            before, after,
            "a seed that leaves the list alone proves nothing"
        );
        before.sort_unstable();
        after.sort_unstable();
        assert_eq!(before, after, "a shuffle moves cards, it does not drop any");
        assert_eq!(
            ids(&super::shuffled(cards.clone(), 42)),
            ids(&super::shuffled(cards.clone(), 42)),
            "the same seed gives the same order, so a redraw does not jump"
        );
    }

    #[test]
    fn a_spec_keeps_the_cards_it_asks_for() {
        let mut snapshot = library(4);
        snapshot.cards[0].tags = vec!["exam".to_string(), "biology".to_string()];
        snapshot.cards[1].tags = vec!["exam".to_string()];
        snapshot.cards[2].pinned = true;
        snapshot.cards[3].archived = true;

        let spec = ViewSpec {
            tags: vec!["exam".to_string(), "biology".to_string()],
            ..ViewSpec::default()
        };
        assert_eq!(
            ids(&snapshot.cards_matching(&spec)),
            vec![1],
            "every tag must match"
        );

        let pinned = ViewSpec {
            pinned_only: true,
            ..ViewSpec::default()
        };
        assert_eq!(ids(&snapshot.cards_matching(&pinned)), vec![3]);

        let archived = ViewSpec {
            mode: CardMode::Archived,
            ..ViewSpec::default()
        };
        assert_eq!(ids(&snapshot.cards_matching(&archived)), vec![4]);
    }

    #[test]
    fn a_scope_no_deck_carries_falls_back_to_every_card() {
        let snapshot = library(2);
        let missing = ViewSpec {
            deck: Some(99),
            ..ViewSpec::default()
        };
        assert_eq!(
            ids(&snapshot.cards_matching(&missing)),
            vec![1, 2],
            "a view whose deck was deleted shows the library, not an empty list"
        );
        let view = SavedView {
            id: 1,
            name: "Gone".to_string(),
            spec: missing,
        };
        assert!(view.scope_missing(&snapshot));
        assert!(
            !SavedView {
                spec: ViewSpec::default(),
                ..view
            }
            .scope_missing(&snapshot)
        );
    }

    #[test]
    fn deck_order_reads_position_within_each_deck() {
        let mut snapshot = library(3);
        for (card, position) in snapshot.cards.iter_mut().zip([2, 0, 1]) {
            card.position = position;
        }
        let all = |dir| ids(&Sort::Position.order(snapshot.cards.iter().collect(), dir));
        assert_eq!(all(SortDir::Ascending), vec![2, 3, 1]);
        assert_eq!(all(SortDir::Descending), vec![1, 3, 2]);
        assert_eq!(Sort::Position.natural(), SortDir::Ascending);
    }

    #[test]
    fn pinned_first_lifts_pins_without_reordering_the_rest() {
        let mut snapshot = library(4);
        for (card, position) in snapshot.cards.iter_mut().zip(1..) {
            card.position = position;
        }
        snapshot.cards[2].pinned = true;
        let mut spec = ViewSpec {
            sort: Sort::Position,
            ..ViewSpec::default()
        };
        assert_eq!(ids(&spec.cards(&snapshot)), vec![1, 2, 3, 4]);
        spec.pinned_first = true;
        assert_eq!(ids(&spec.cards(&snapshot)), vec![3, 1, 2, 4]);
    }

    #[test]
    fn every_order_survives_a_round_trip() {
        for sort in Sort::ALL {
            assert_eq!(Sort::parse(sort.as_str()), Some(sort));
        }
        assert_eq!(
            Sort::parse("shuffled"),
            None,
            "a shuffle is not a saved sort"
        );
        for dir in [SortDir::Ascending, SortDir::Descending] {
            assert_eq!(SortDir::parse(dir.as_str()), Some(dir));
        }
        assert_eq!(SortDir::Ascending.flipped(), SortDir::Descending);
    }
}
