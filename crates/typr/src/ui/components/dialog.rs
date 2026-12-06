//! A focused decision: nsh_base's dialog centered over Mochi's modal backdrop.

use nsh_base::dialog as base_dialog;
use nsh_core::element::ModalAnimation;
use nsh_core::prelude::*;

use crate::ui::{elevation, tokens};

/// A focused decision: shown while `open`, cancelled by Escape or a backdrop press. Its content
/// sits in a centered modal card with title-bar clearance and [`tokens::modal_max_width`].
pub fn dialog<V: IntoElement + 'static>(
    open: Signal<bool>,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_sized(open, tokens::modal_max_width(), content)
}

/// A focused decision with an explicit `max_width`: shown while `open`, cancelled by Escape or a
/// backdrop press.
pub fn dialog_sized<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(open, max_width, true, content)
}

/// [`dialog_sized`] with a card that has no padding and clips its content, for content that draws
/// its own edge-to-edge sections (a command palette).
pub fn dialog_flush<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(open, max_width, false, content)
}

fn dialog_card<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    padded: bool,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    when(
        move || open.get(),
        move || {
            base_dialog()
                .on_cancel(move || open.set(false))
                .animation(move || {
                    if reduce_motion() {
                        ModalAnimation::None
                    } else {
                        ModalAnimation::Fade
                    }
                })
                .flex_1()
                .items_center()
                .justify_center()
                .p_4()
                .pt_12()
                .child(
                    view()
                        .test_id("dialog-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(tokens::modal_backdrop)
                        .focusable(false)
                        .on_press(move || open.set(false)),
                )
                .child(
                    elevation::popup(
                        view()
                            .w_full()
                            .max_w(max_width)
                            .max_h(relative(1.0))
                            .bg(tokens::modal)
                            .rounded(tokens::radius_card)
                            .border_1()
                            .border_color(tokens::card_border)
                            .style_with(
                                move |s| if padded { s.p_4() } else { s.overflow_hidden() },
                            ),
                    )
                    .child(content()),
                )
        },
    )
}
