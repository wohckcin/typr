//! Controls shown beside their trigger: nsh_base's popover in the app's popup surface.

use nsh_base::popover as base_popover;
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::ui::{elevation, motion, tokens};

/// Applies Mochi's floating popup surface shared across anchored overlays.
pub(crate) fn popup_surface(style: StyleRefinement) -> StyleRefinement {
    elevation::popup(
        style
            .rounded(tokens::radius())
            .border_1()
            .border_color(tokens::card_border())
            .bg(tokens::popover()),
    )
}

/// Controls shown beside their trigger without interrupting the task.
pub fn popover(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    aligned(Align::Center, trigger, content)
}

/// [`popover`] lined up with its trigger's leading edge, for a trigger much narrower than what it
/// opens, which centring would push over its neighbours.
pub fn popover_start(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    aligned(Align::Start, trigger, content)
}

fn aligned(align: Align, trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    let base = base_popover()
        .align(align)
        .offset(px(6.0))
        .popup_style(|s: StyleRefinement| {
            let s = popup_surface(s.p_3());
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
