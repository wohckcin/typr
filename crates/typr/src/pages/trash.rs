//! The trash screen: the cards that were deleted and can still come back, newest first, each with
//! Restore, and Empty trash behind a modal confirmation dialog.

use nsh_core::prelude::*;
use typr_core::model::{Id, Snapshot};

use crate::pages::history::when as format_when;
use crate::ui::{
    button::{Variant, action, button},
    dialog::{cancel_keycap, confirm_body, dialog_flush_dismissed, dialog_footer},
    size::Size,
    status::{EmptyAlign, badge, empty},
    tokens,
};

/// One trashed card as the screen lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TrashRow {
    /// The card.
    pub id: Id,
    /// What the card said, cut short.
    pub preview: String,
    /// The name of the deck it will return to.
    pub deck: String,
    /// When it was trashed, in milliseconds.
    pub trashed_at: i64,
}

/// The trashed cards of `snapshot`, most recently trashed first.
pub fn trash_rows(snapshot: &Snapshot) -> Vec<TrashRow> {
    let mut rows: Vec<TrashRow> = snapshot
        .cards
        .iter()
        .filter_map(|card| {
            let trashed_at = card.trashed_at?;
            Some(TrashRow {
                id: card.id,
                preview: card.preview.clone(),
                deck: snapshot
                    .decks
                    .iter()
                    .find(|deck| deck.id == card.deck)
                    .map(|deck| deck.name.clone())
                    .unwrap_or_default(),
                trashed_at,
            })
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.trashed_at));
    rows
}

/// Formats `trashed_at` (epoch ms) as `"Deleted YYYY-MM-DD HH:MM"` in local time, or `"Deleted"`
/// when the timestamp cannot be formatted.
pub fn format_trashed_at(trashed_at: i64) -> String {
    let formatted = format_when(trashed_at);
    if formatted.is_empty() {
        "Deleted".to_owned()
    } else {
        format!("Deleted {formatted}")
    }
}

/// The trash over `snapshot` with an externally controlled confirmation dialog signal.
/// `on_cancel_dialog` runs when Escape or a backdrop press dismisses the dialog; `on_restore`
/// brings one card back; `on_empty` destroys every trashed card after confirming.
pub fn trash_with_dialog(
    snapshot: Signal<Snapshot>,
    confirming: Signal<bool>,
    on_cancel_dialog: impl Fn() + Clone + 'static,
    on_restore: impl Fn(Id) + Clone + 'static,
    on_empty: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let body = scroll().flex_1().child(
        view().w_full().items_center().child(
            view()
                .w_full()
                .max_w(tokens::reading_max_width())
                .p_6()
                .gap_4()
                .test_id("trash-content")
                .child(dynamic(move || {
                    let rows = snapshot.with(trash_rows);
                    let mut header = view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            text("Trash")
                                .text_size(tokens::deck_title_size())
                                .font_weight(FontWeight::BOLD)
                                .text_color(tokens::foreground),
                        );
                    if !rows.is_empty() {
                        header = header.child(
                            button()
                                .variant(Variant::Destructive)
                                .size(Size::Sm)
                                .label("Empty trash")
                                .on_press(move || confirming.set(true)),
                        );
                    }

                    if rows.is_empty() {
                        confirming.set(false);
                        return view()
                            .w_full()
                            .gap_4()
                            .child(header)
                            .child(
                                empty()
                                    .align(EmptyAlign::Start)
                                    .message("Trash is empty")
                                    .child(
                                        text("Deleted cards stay here until you empty the trash")
                                            .text_xs()
                                            .text_color(tokens::muted_foreground),
                                    ),
                            )
                            .into_element();
                    }

                    let mut list = view().w_full();
                    for row in rows {
                        let restore = on_restore.clone();
                        let id = row.id;
                        let preview = if row.preview.is_empty() {
                            "(no text)".to_owned()
                        } else {
                            row.preview
                        };
                        let mut meta = view().flex_row().flex_wrap().items_center().gap_2();
                        if !row.deck.is_empty() {
                            meta = meta.child(badge().label(row.deck));
                        }
                        meta = meta.child(
                            text(format_trashed_at(row.trashed_at))
                                .text_xs()
                                .text_color(tokens::muted_foreground),
                        );

                        list = list.child(
                            view()
                                .test_id("record-row")
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .min_h(tokens::list_row_min_height())
                                .py_3()
                                .border_b_1()
                                .border_color(tokens::border)
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            text(preview)
                                                .text_sm()
                                                .text_color(tokens::foreground)
                                                .truncate(),
                                        )
                                        .child(meta),
                                )
                                .child(
                                    button()
                                        .variant(Variant::Ghost)
                                        .size(Size::Sm)
                                        .label("Restore")
                                        .on_press(move || restore(id)),
                                ),
                        );
                    }

                    view()
                        .w_full()
                        .gap_4()
                        .child(header)
                        .child(list)
                        .into_element()
                })),
        ),
    );

    let confirm_dialog = dialog_flush_dismissed(
        confirming,
        move || {
            confirming.set(false);
            on_cancel_dialog();
        },
        move || {
            let count = snapshot.with(|s| {
                s.cards
                    .iter()
                    .filter(|card| card.trashed_at.is_some())
                    .count()
            });
            let empty_action = on_empty.clone();
            view()
                .child(confirm_body(
                    text(format!(
                        "Destroy {count} {}? This cannot be undone.",
                        if count == 1 { "card" } else { "cards" }
                    ))
                    .text_sm()
                    .text_color(tokens::foreground),
                ))
                .child(dialog_footer(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(action(Variant::Default, "Cancel", move || {
                                    confirming.set(false);
                                }))
                                .child(cancel_keycap()),
                        )
                        .child(action(Variant::Danger, "Destroy", move || {
                            confirming.set(false);
                            empty_action();
                        })),
                ))
        },
    );

    view()
        .flex_1()
        .bg(tokens::background)
        .child(body)
        .child(confirm_dialog)
}

/// The trash over `snapshot`. `on_restore` brings one card back; `on_empty` destroys every trashed
/// card, and runs only after the confirming press.
pub fn trash(
    snapshot: Signal<Snapshot>,
    on_restore: impl Fn(Id) + Clone + 'static,
    on_empty: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    trash_with_dialog(snapshot, signal(false), || {}, on_restore, on_empty)
}
