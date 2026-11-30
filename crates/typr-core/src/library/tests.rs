use super::*;
use crate::model::{CardSummary, Deck, Snapshot, ViewMode};

fn deck(id: Id, parent: Option<Id>, archived: bool) -> Deck {
    let mut deck = Deck::new(id, format!("deck-{id}"));
    deck.parent = parent;
    deck.archived = archived;
    deck.view = ViewMode::Grid;
    deck
}

fn library(decks: &[(Id, bool)]) -> Snapshot {
    Snapshot {
        decks: decks
            .iter()
            .map(|(id, shut)| deck(*id, None, *shut))
            .collect(),
        ..Snapshot::default()
    }
}

fn card(id: Id, deck: Id, prompts: u32, due_at: Option<i64>, unscheduled: u32) -> CardSummary {
    CardSummary {
        id,
        deck,
        prompts,
        due_at,
        unscheduled,
        ..CardSummary::default()
    }
}

#[test]
fn the_selected_open_deck_takes_the_card() {
    let snapshot = library(&[(1, false), (2, false)]);
    assert_eq!(deck_for_new_card(&snapshot, Some(2)), Some(2));
}

#[test]
fn a_selected_archived_deck_falls_back() {
    let snapshot = library(&[(1, false), (2, true)]);
    assert_eq!(deck_for_new_card(&snapshot, Some(2)), Some(1));
}

#[test]
fn an_archived_first_deck_is_skipped() {
    let snapshot = library(&[(1, true), (2, false)]);
    assert_eq!(deck_for_new_card(&snapshot, None), Some(2));
}

#[test]
fn no_open_deck_gives_none() {
    let snapshot = library(&[(1, true), (2, true)]);
    assert_eq!(deck_for_new_card(&snapshot, None), None);
    assert_eq!(deck_for_new_card(&library(&[]), Some(1)), None);
}

#[test]
fn a_trash_selects_the_neighbour_then_the_last_then_nothing() {
    assert_eq!(selection_after_trash(&[1, 2, 3], 2, &[1, 3]), Some(3));
    assert_eq!(selection_after_trash(&[1, 2, 3], 3, &[1, 2]), Some(2));
    assert_eq!(selection_after_trash(&[1], 1, &[]), None);
    assert_eq!(selection_after_trash(&[1, 2], 9, &[1, 2]), None);
}

#[test]
fn a_name_is_trimmed_and_a_blank_one_is_refused() {
    assert_eq!(deck_name("  Spanish "), Some("Spanish"));
    assert_eq!(deck_name("  \t"), None);
}

#[test]
fn a_whitespace_card_has_no_content() {
    assert!(has_content("Question"));
    assert!(!has_content("  \n\t "));
}

#[test]
fn deck_contents_and_blocker_reason_cover_cards_subdecks_and_trash() {
    let empty = DeckContents::default();
    assert!(empty.is_empty());
    assert_eq!(empty.blocker_reason(), None);

    let singular = DeckContents::new(1, 1, 1);
    assert!(!singular.is_empty());
    assert_eq!(
        singular.blocker_reason().as_deref(),
        Some("1 sub-deck, 1 card, 1 card in Trash")
    );

    let plural = DeckContents::new(2, 3, 4);
    assert_eq!(
        plural.blocker_reason().as_deref(),
        Some("4 sub-decks, 2 cards, 3 cards in Trash")
    );

    let top = deck(1, None, false);
    let child = deck(2, Some(1), false);
    let archived_card = CardSummary {
        id: 10,
        deck: 1,
        archived: true,
        ..CardSummary::default()
    };
    let trashed_card = CardSummary {
        id: 11,
        deck: 1,
        trashed_at: Some(5),
        ..CardSummary::default()
    };

    let snapshot = Snapshot {
        decks: vec![top, child],
        cards: vec![archived_card, trashed_card],
        ..Snapshot::default()
    };
    assert_eq!(deck_contents(&snapshot, 1), DeckContents::new(1, 1, 1));
    assert_eq!(deck_contents(&snapshot, 2), DeckContents::default());
}

#[test]
fn selection_after_deck_delete_picks_live_parent_or_inbox() {
    let top = deck(1, None, false);
    let child = deck(2, Some(1), false);
    let archived_parent = deck(3, None, true);
    let child_of_archived = deck(4, Some(3), false);
    let snapshot = Snapshot {
        decks: vec![top, child, archived_parent, child_of_archived],
        ..Snapshot::default()
    };
    assert_eq!(
        selection_after_deck_delete(&snapshot, 2),
        Selection::Deck(1)
    );
    assert_eq!(
        selection_after_deck_delete(&snapshot, 1),
        Selection::Inbox(Inbox::All)
    );
    assert_eq!(
        selection_after_deck_delete(&snapshot, 4),
        Selection::Inbox(Inbox::All)
    );
    assert_eq!(
        selection_after_deck_delete(&snapshot, 99),
        Selection::Inbox(Inbox::All)
    );
}

#[test]
fn splits_due_new_and_all_while_filtering_unstudyable_cards() {
    let now = 1_000;
    let mut archived_card = card(4, 1, 1, Some(500), 0);
    archived_card.archived = true;
    let mut trashed_card = card(5, 1, 1, Some(500), 0);
    trashed_card.trashed_at = Some(900);

    let snapshot = Snapshot {
        decks: vec![deck(1, None, false)],
        cards: vec![
            card(1, 1, 1, Some(900), 0),  // due
            card(2, 1, 1, None, 1),       // new
            card(3, 1, 1, Some(2000), 0), // future
            archived_card,
            trashed_card,
            card(6, 1, 0, Some(500), 1), // note (0 prompts)
        ],
        ..Snapshot::default()
    };

    let ids = |which| {
        inbox_cards(&snapshot, now, which)
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(Inbox::All), vec![1, 2]);
    assert_eq!(ids(Inbox::Due), vec![1]);
    assert_eq!(ids(Inbox::New), vec![2]);
}

#[test]
fn excludes_cards_in_archived_decks_and_descendants() {
    let snapshot = Snapshot {
        decks: vec![
            deck(1, None, true),
            deck(2, Some(1), false),
            deck(3, None, false),
        ],
        cards: vec![
            card(10, 1, 1, Some(10), 0),
            card(20, 2, 1, Some(10), 0),
            card(30, 3, 1, Some(10), 0),
        ],
        ..Snapshot::default()
    };

    let ids: Vec<Id> = inbox_cards(&snapshot, 100, Inbox::All)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, vec![30]);
}

#[test]
fn parent_cycle_in_decks_terminates_for_inbox_and_due_counts() {
    let snapshot = Snapshot {
        decks: vec![deck(1, Some(2), false), deck(2, Some(1), false)],
        cards: vec![card(10, 1, 1, Some(10), 0)],
        ..Snapshot::default()
    };

    let ids: Vec<Id> = inbox_cards(&snapshot, 100, Inbox::All)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, vec![10]);

    let counts = due_counts(&snapshot, 100);
    assert_eq!(counts.get(&1).copied(), Some(1));
    assert_eq!(counts.get(&2).copied(), Some(1));
}

#[test]
fn due_counts_excludes_archived_ancestors_and_notes() {
    let snapshot = Snapshot {
        decks: vec![
            deck(1, None, false),
            deck(2, Some(1), false),
            deck(3, None, true),
            deck(4, Some(3), false),
        ],
        cards: vec![
            card(10, 2, 1, Some(50), 0),  // due in child of 1
            card(11, 1, 1, Some(100), 0), // due in 1
            card(12, 2, 1, Some(200), 0), // future
            card(13, 4, 1, Some(50), 0),  // child of archived 3: excluded
            card(14, 1, 0, Some(50), 0),  // note (0 prompts): excluded
        ],
        ..Snapshot::default()
    };
    let counts = due_counts(&snapshot, 100);
    assert_eq!(counts.get(&2).copied(), Some(1));
    assert_eq!(counts.get(&1).copied(), Some(2));
    assert_eq!(counts.get(&3).copied(), None);
    assert_eq!(counts.get(&4).copied(), None);
}

#[test]
fn cards_in_selects_inbox_deck_or_all_live_cards() {
    let snapshot = Snapshot {
        decks: vec![deck(1, None, false), deck(2, None, false)],
        cards: vec![card(10, 1, 1, Some(50), 0), card(20, 2, 0, None, 0)],
        ..Snapshot::default()
    };
    assert_eq!(
        cards_in(&snapshot, Selection::Inbox(Inbox::Due), 100).len(),
        1
    );
    assert_eq!(cards_in(&snapshot, Selection::Deck(2), 100)[0].id, 20);
    assert_eq!(cards_in(&snapshot, Selection::All, 100).len(), 2);
}
