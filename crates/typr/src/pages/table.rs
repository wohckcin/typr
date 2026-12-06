//! The table view: one row per card in a data table, ordered from its sortable headers.

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use typr_core::content::embed;
use typr_core::model::{CardSummary, Id, Sort};
use typr_core::time::{Clock, SystemClock};

use crate::pages::grid::{schedule_text, tile_of, toggle_picked};
use crate::pages::library::Filter;
use crate::ui::data_table::{Column, Sorted, data_table};
use crate::ui::tokens;

/// Each column: its key, title, starting width and the order its header sorts by.
const COLUMNS: [(&str, &str, f32, Option<Sort>); 6] = [
    ("card", "Card", 280.0, Some(Sort::FirstSide)),
    ("sides", "Sides", 64.0, None),
    ("tags", "Tags", 160.0, None),
    ("due", "Status / Due", 160.0, Some(Sort::DueDate)),
    ("reviews", "Reviews", 88.0, Some(Sort::Reviews)),
    ("updated", "Updated", 120.0, Some(Sort::LastEdited)),
];

/// The day a time in milliseconds falls on, as `2026-12-06`.
fn day(ms: i64) -> Option<String> {
    time::OffsetDateTime::from_unix_timestamp(ms / 1000)
        .ok()
        .map(|at| at.date().to_string())
}

/// A card's cells, one per column.
fn cells(card: &CardSummary, now_ms: i64) -> Vec<SharedString> {
    let tile = tile_of(card, now_ms, false);
    let status = schedule_text(Some(tile.schedule));
    let status = match card.due_at.and_then(day) {
        Some(due) => format!("{status} · {due}"),
        None => status,
    };
    vec![
        embed::plain(&tile.preview).into(),
        card.sides.to_string().into(),
        card.tags.join(", ").into(),
        status.into(),
        card.reviews.to_string().into(),
        day(card.updated_at).unwrap_or_default().into(),
    ]
}

/// The table over `cards`. A sortable header orders by its column, and again flips the direction; a
/// press chooses a row and a press on the chosen row opens it with `on_open`. A Shift-press toggles the
/// row in `picked`: the base table's cells are text, so a row has no checkbox here.
pub fn table(
    cards: Memo<Vec<CardSummary>>,
    filter: Signal<Filter>,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    on_open: impl Fn(Id) + 'static,
) -> impl IntoElement {
    let columns: Vec<Column> = COLUMNS
        .iter()
        .map(|&(key, title, width, sort)| {
            let column = Column::new(key, title, tokens::points(width));
            if sort.is_some() {
                column.sortable()
            } else {
                column
            }
        })
        .collect();
    let rows = move || {
        let now = SystemClock.now_ms();
        cards.with(|cards| {
            cards
                .iter()
                .map(|card| cells(card, now))
                .collect::<Vec<_>>()
        })
    };
    let row_ids = move || cards.with(|cards| cards.iter().map(|c| c.id).collect::<Vec<_>>());
    let sorted = move || {
        let (sort, dir) = filter.with(|f| (f.sort, f.dir));
        COLUMNS.iter().find(|c| c.3 == Some(sort)).map(|c| Sorted {
            key: c.0.into(),
            descending: dir == typr_core::model::SortDir::Descending,
        })
    };
    view().flex_1().child(
        data_table()
            .accessibility_label(Some("Cards".into()))
            .columns(columns)
            .rows(rows)
            .row_ids(row_ids)
            .sorted(sorted)
            .selected(move || chosen.get())
            .on_row_pressed(move |id: &Id| {
                if chosen.get_untracked() == Some(*id) {
                    on_open(*id);
                } else {
                    chosen.set(Some(*id));
                }
            })
            .on_row_shift_pressed(move |id: &Id| toggle_picked(picked, *id))
            .on_selection_changed(move |id: &Id| chosen.set(Some(*id)))
            .on_header_pressed(move |key: &SharedString| {
                let Some(sort) = COLUMNS
                    .iter()
                    .find(|c| c.0 == key.as_ref())
                    .and_then(|c| c.3)
                else {
                    return;
                };
                filter.update(|f| {
                    if f.sort == sort {
                        f.dir = f.dir.flipped();
                    } else {
                        f.sort = sort;
                        f.dir = sort.natural();
                    }
                });
            }),
    )
}
