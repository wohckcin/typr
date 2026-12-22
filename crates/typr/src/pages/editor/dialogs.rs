//! The two questions the editor asks: whether to save before leaving, and whether to clear a
//! diagram.

use nsh_core::prelude::*;

use crate::ui::{
    button::{Variant, action},
    dialog::{cancel_keycap, confirm_body, dialog_flush, dialog_flush_dismissed, dialog_footer},
    tokens,
};

/// How long after the ask's own cancel an Escape still counts as the same key press.
pub const ESCAPE_ONCE: std::time::Duration = std::time::Duration::from_millis(100);

/// Monotonic millisecond timestamp relative to the first call in this process.
pub fn monotonic_ms() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// Whether an overlay dismissed at `dismissed_at_ms` is still within [`ESCAPE_ONCE`] at `now_ms`.
pub fn escape_suppressed_ms(dismissed_at_ms: Option<i64>, now_ms: i64) -> bool {
    let limit = i64::try_from(ESCAPE_ONCE.as_millis()).unwrap_or(i64::MAX);
    dismissed_at_ms.is_some_and(|at| now_ms.saturating_sub(at) < limit)
}

/// What the editor's Escape key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Escape {
    /// An ask is open: Escape answers it with Stay.
    CloseAsk,
    /// The ask's own cancel already took this key press.
    Ignore,
    /// Nothing is open: leave, asking first when dirty.
    Leave,
}

/// The outcome of one Escape, whichever of the ask's cancel and the editor's key handler ran
/// first: `since_cancel` is the time since the ask last closed by its own cancel.
pub fn escape_outcome(asking: bool, since_cancel: Option<std::time::Duration>) -> Escape {
    if asking {
        Escape::CloseAsk
    } else if since_cancel.is_some_and(|since| since < ESCAPE_ONCE) {
        Escape::Ignore
    } else {
        Escape::Leave
    }
}

/// What leaving a card with unsaved edits does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// Nothing to lose: leave.
    Leave,
    /// Ask first.
    Ask,
}

/// The user's answer when asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Save,
    Discard,
}

/// Whether leaving needs the user's answer first.
pub fn leaving_choice(dirty: bool) -> Leaving {
    if dirty { Leaving::Ask } else { Leaving::Leave }
}

/// The question before a diagram is cleared: every rectangle is thrown away and the card becomes
/// empty text.
pub fn clear_question(
    open: Signal<bool>,
    on_clear: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let keep = open;
    let clear = on_clear;
    let asked = keep;
    let confirmed = clear;
    dialog_flush(open, tokens::modal_max_width(), move || {
        let asked = asked;
        let confirmed = confirmed.clone();
        view()
            .child(confirm_body(
                view()
                    .gap_2()
                    .child(
                        text("Clear this diagram?")
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens::foreground),
                    )
                    .child(
                        text(
                            "Its picture and every rectangle go; it is edited as text afterwards.",
                        )
                        .text_xs()
                        .text_color(tokens::muted_foreground),
                    ),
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
                            .child(action(Variant::Default, "Stay", move || asked.set(false)))
                            .child(cancel_keycap()),
                    )
                    .child(action(Variant::Danger, "Clear", move || {
                        asked.set(false);
                        confirmed.clone()();
                    })),
            ))
    })
}

/// The question a dirty editor asks: save, discard, or stay. `open` false hides it; Stay closes it.
pub fn leave_decision(
    open: Signal<bool>,
    on_answer: impl Fn(Answer) + Clone + 'static,
) -> impl IntoElement {
    leave_decision_with_cancel(open, on_answer, move || open.set(false))
}

/// [`leave_decision`] whose Stay, Escape and backdrop press all go to `on_cancel`, which closes it.
pub fn leave_decision_with_cancel(
    open: Signal<bool>,
    on_answer: impl Fn(Answer) + Clone + 'static,
    on_cancel: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let save = on_answer.clone();
    let discard = on_answer;
    let on_stay = on_cancel.clone();
    dialog_flush_dismissed(open, on_cancel, move || {
        let stay = open;
        let on_stay = on_stay.clone();
        let save = save.clone();
        let discard = discard.clone();
        view()
            .child(confirm_body(
                text("Save this card before leaving?")
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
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
                            .child(action(Variant::Ghost, "Stay", on_stay))
                            .child(cancel_keycap()),
                    )
                    .child(action(Variant::Default, "Discard", move || {
                        discard(Answer::Discard);
                        stay.set(false);
                    }))
                    .child(action(Variant::Inverted, "Save and leave", move || {
                        save(Answer::Save);
                        stay.set(false);
                    })),
            ))
    })
}

#[cfg(test)]
mod tests {
    use super::{ESCAPE_ONCE, Escape, escape_outcome, escape_suppressed_ms};
    use std::time::Duration;

    #[test]
    fn an_open_ask_is_closed_whichever_handler_ran_first() {
        // Key handler first: the ask is still open.
        assert_eq!(escape_outcome(true, None), Escape::CloseAsk);
        // The ask's own cancel first: it is closed, and its cancel is fresh, so the key is spent.
        assert_eq!(escape_outcome(false, Some(Duration::ZERO)), Escape::Ignore);
    }

    #[test]
    fn a_later_escape_leaves() {
        assert_eq!(escape_outcome(false, None), Escape::Leave);
        assert_eq!(escape_outcome(false, Some(ESCAPE_ONCE)), Escape::Leave);
    }

    #[test]
    fn overlay_escape_suppression_tracks_escape_once_window() {
        let limit = i64::try_from(ESCAPE_ONCE.as_millis()).unwrap();
        assert!(!escape_suppressed_ms(None, 500));
        assert!(escape_suppressed_ms(Some(100), 100));
        assert!(escape_suppressed_ms(Some(100), 100 + limit - 1));
        assert!(!escape_suppressed_ms(Some(100), 100 + limit));
    }
}
