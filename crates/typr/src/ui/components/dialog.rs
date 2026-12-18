//! A focused decision: nsh_base's dialog centered over Mochi's modal backdrop.

use nsh_base::dialog as base_dialog;
use nsh_core::element::ModalAnimation;
use nsh_core::prelude::*;

use crate::ui::{glass, status::keycap, tokens};

/// A focused decision: shown while `open`, cancelled by Escape or a backdrop press. Its content
/// sits in a centered modal card with title-bar clearance and [`tokens::modal_max_width`].
pub fn dialog<V: IntoElement + 'static>(
    open: Signal<bool>,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_sized(open, tokens::modal_max_width(), content)
}

/// [`dialog`] whose Escape and backdrop press call `on_dismiss` instead of closing it, so the caller
/// decides what a cancel means.
pub fn dialog_dismissed<V: IntoElement + 'static>(
    open: Signal<bool>,
    on_dismiss: impl Fn() + Clone + 'static,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(
        open,
        tokens::modal_max_width(),
        None,
        true,
        true,
        1.0,
        on_dismiss,
        content,
    )
}

/// A focused decision with an explicit `max_width`: shown while `open`, cancelled by Escape or a
/// backdrop press.
pub fn dialog_sized<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(
        open,
        max_width,
        None,
        true,
        true,
        1.0,
        move || open.set(false),
        content,
    )
}

/// [`dialog_sized`] with a card that has no padding and clips its content, for content that draws
/// its own edge-to-edge sections (a command palette).
pub fn dialog_flush<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(
        open,
        max_width,
        None,
        false,
        true,
        1.0,
        move || open.set(false),
        content,
    )
}

/// [`dialog_flush`] whose Escape and backdrop press call `on_dismiss` instead of closing.
pub fn dialog_flush_dismissed<V: IntoElement + 'static>(
    open: Signal<bool>,
    on_dismiss: impl Fn() + Clone + 'static,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(
        open,
        tokens::modal_max_width(),
        None,
        false,
        true,
        1.0,
        on_dismiss,
        content,
    )
}

/// [`dialog_flush`] whose Escape and backdrop press call `on_dismiss` instead of closing: the
/// dialog stays open and its content stays mounted until the caller sets `open` false.
pub fn dialog_guarded<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    on_dismiss: impl Fn() + Clone + 'static,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    // Tall content scrolls inside 85% of the overlay, which leaves the backdrop to press.
    dialog_card(
        open, max_width, None, false, false, 0.85, on_dismiss, content,
    )
}

/// A two-pane or tall floating modal with an unpadded, clipped surface, `85vh` height cap, and a
/// `min_height` that clamps within the available viewport on short windows.
pub fn dialog_modal<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    min_height: Points,
    on_dismiss: impl Fn() + Clone + 'static,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    dialog_card(
        open,
        max_width,
        Some(min_height),
        false,
        true,
        0.85,
        on_dismiss,
        content,
    )
}

/// Nex's darker confirmation footer bar under a 1pt hairline, holding right-aligned actions.
pub fn dialog_footer(children: impl IntoElement) -> impl IntoElement {
    view()
        .w_full()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(tokens::border)
        .bg(tokens::dialog_footer)
        .flex_row()
        .justify_end()
        .items_center()
        .gap_2()
        .child(children)
}

/// A trailing `Esc` keycap hint for a dialog's Cancel button.
pub fn cancel_keycap() -> impl IntoElement {
    keycap().chord("Esc")
}

/// Confirmation dialog body container with standard padding (`p_4`, `gap_2`) above [`dialog_footer`].
pub fn confirm_body(children: impl IntoElement) -> impl IntoElement {
    view().p_4().gap_2().child(children)
}

#[allow(clippy::too_many_arguments)]
fn dialog_card<V: IntoElement + 'static>(
    open: Signal<bool>,
    max_width: Points,
    min_height: Option<Points>,
    padded: bool,
    close_on_escape: bool,
    max_height: f32,
    dismiss: impl Fn() + Clone + 'static,
    content: impl Fn() -> V + 'static,
) -> impl IntoElement {
    when(
        move || open.get(),
        move || {
            let (cancel, press) = (dismiss.clone(), dismiss.clone());
            base_dialog()
                .close_on_escape(close_on_escape)
                .on_cancel(cancel)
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
                        .on_press(press),
                )
                .child(
                    glass::apply_frosted_panel(
                        view()
                            .test_id("dialog-card")
                            .w_full()
                            .max_w(max_width)
                            .max_h(relative(max_height))
                            .when_some(min_height, |v, min_h| {
                                v.min_h(move || {
                                    px(min_h.0.min((window().height.0 * 0.85 - 64.0).max(0.0)))
                                })
                            })
                            .rounded(tokens::radius_panel)
                            .style_with(
                                move |s| if padded { s.p_4() } else { s.overflow_hidden() },
                            ),
                        true,
                    )
                    .child(content()),
                )
        },
    )
}
