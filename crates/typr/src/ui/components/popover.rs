//! Controls shown beside their trigger: nsh_base's popover in the app's popup surface.

use nsh_base::popover as base_popover;
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::ui::{glass, motion, tokens};

/// Applies Nex's floating popup surface shared across anchored overlays (frosted Glass or crisp Classic).
pub(crate) fn popup_surface(style: StyleRefinement) -> StyleRefinement {
    glass::apply_frosted_panel(style.rounded(tokens::radius_panel()), false)
}

/// Controls shown beside their trigger without interrupting the task.
pub fn popover(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    aligned(Align::Center, px(12.0), trigger, content)
}

/// [`popover`] lined up with its trigger's trailing edge and padded as a menu (`5pt`, as Rex's), for
/// a narrow trigger at the end of a bar opening a list of rows.
pub fn popover_menu(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    aligned(Align::End, px(5.0), trigger, content)
}

fn aligned(
    align: Align,
    pad: Points,
    trigger: impl IntoElement,
    content: impl IntoElement,
) -> impl IntoElement {
    let base =
        base_popover()
            .align(align)
            .offset(px(6.0))
            .popup_style(move |s: StyleRefinement| {
                let s = popup_surface(s.p(pad));
                if reduce_motion() {
                    s
                } else {
                    s.transition_all().duration(motion::INSTANT)
                }
            });
    let base = if reduce_motion() {
        base
    } else {
        base.popup_starting_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
            .popup_ending_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
    };
    base.trigger(trigger).child(content)
}
