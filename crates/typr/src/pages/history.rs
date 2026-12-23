//! A card's review history, drawn in the editor's drawer, newest first. The records are passed in;
//! the view reads no database.

use nsh_core::prelude::*;

use crate::ui::{
    status::{BadgeTone, badge},
    tokens,
};

/// One review record as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct Record {
    /// `learn` or `review`.
    pub phase: SharedString,
    /// The grade the user gave.
    pub grade: SharedString,
    /// When the review happened, already formatted.
    pub at: SharedString,
    /// When the card is next due, already formatted.
    pub due: SharedString,
    /// The prompt it was for, when the record knows (the drawer shows it).
    pub key: SharedString,
    /// Whether the grade was Remembered rather than Forgot.
    pub remembered: bool,
}

impl Record {
    /// A formatted history row built from its four display columns.
    pub fn new(
        phase: impl Into<SharedString>,
        grade: impl Into<SharedString>,
        at: impl Into<SharedString>,
        due: impl Into<SharedString>,
    ) -> Self {
        Self {
            phase: phase.into(),
            grade: grade.into(),
            at: at.into(),
            due: due.into(),
            key: SharedString::default(),
            remembered: false,
        }
    }

    /// The same record for the prompt `key`, graded Remembered or Forgot.
    pub fn keyed(self, key: impl Into<SharedString>, remembered: bool) -> Self {
        Self {
            key: key.into(),
            remembered,
            ..self
        }
    }
}

/// The history in the card drawer: one compact row per record, newest first, each with when it
/// happened, the prompt it was for, how it was graded and when the card is next due.
pub fn compact_history(records: Vec<Record>) -> impl IntoElement {
    if records.is_empty() {
        return view()
            .child(
                text("No reviews yet")
                    .text_sm()
                    .text_color(tokens::muted_foreground),
            )
            .into_element();
    }
    let mut column = view().gap_2();
    for record in records.into_iter().rev() {
        let (tone, grade) = if record.remembered {
            (BadgeTone::Success, "Remembered")
        } else {
            (BadgeTone::Destructive, "Forgot")
        };
        column = column.child(
            view()
                .gap_1()
                .child(
                    text(record.at)
                        .text_xs()
                        .text_color(tokens::muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(badge().label(record.key))
                        .child(badge().label(grade).tone(tone))
                        .child(
                            text(format!("due {}", record.due))
                                .text_xs()
                                .text_color(tokens::muted_foreground),
                        ),
                ),
        );
    }
    column.into_element()
}

/// When a review happened, as the local `2026-12-06 10:00`.
pub(crate) fn when(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(
        (ms + crate::day_offset::local_offset_ms()).div_euclid(1000),
    )
    .map(|at| format!("{} {:02}:{:02}", at.date(), at.hour(), at.minute()))
    .unwrap_or_default()
}
