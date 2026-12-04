//! A focused decision: nsh_base's dialog on the app's background.

use nsh_base::dialog as base_dialog;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A focused decision: shown while `open`, cancelled by Escape or a backdrop press. Its content
/// starts below the window's title bar, which the app draws under.
pub fn dialog<V: IntoElement + 'static>(
    open: Signal<bool>,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    when(
        move || open.get(),
        move || {
            base_dialog()
                .on_cancel(move || open.set(false))
                .flex_1()
                .bg(tokens::background)
                .p_4()
                .pt_12()
                .child(content())
        },
    )
}
