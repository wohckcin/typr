//! Floating tooltip bubble: `nsh_base::tooltip` with Mochi's dark surface and optional keycap.

use nsh_base::tooltip as base_tooltip;
use nsh_core::element::{ElNode, IntoTooltip, Prop, StyleRefinement};
use nsh_core::prelude::*;

use crate::ui::{elevation, motion, status::keycap, tokens};

/// Props for [`Tooltip`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TooltipProps {
    /// Hint text shown inside the tooltip bubble.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional shortcut chord rendered beside the label as a [`Keycap`](crate::ui::status::Keycap).
    #[prop(default)]
    pub chord: Prop<Option<SharedString>>,
    /// Side of the trigger the tooltip sits on.
    #[prop(default = Placement::Top)]
    pub placement: Prop<Placement>,
    /// Milliseconds the pointer rests before showing.
    #[prop(default = 500.0)]
    pub delay: Prop<f64>,
    /// Controlled open state; `None` lets hover/focus manage visibility.
    #[prop(default)]
    pub open: Prop<Option<bool>>,
    /// Suppresses showing the tooltip.
    #[prop(default)]
    pub disabled: Prop<bool>,
}

/// A floating dark tooltip pill with an optional shortcut [`Keycap`](crate::ui::status::Keycap).
#[component]
pub fn Tooltip(props: TooltipProps) -> impl IntoElement {
    let mut tip = elevation::tooltip(
        base_tooltip()
            .open(props.open)
            .placement(props.placement)
            .delay(props.delay)
            .disabled(props.disabled)
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(tokens::radius_kbd)
            .bg(tokens::tooltip_surface),
    );
    if !reduce_motion() {
        tip = tip
            .transition_all()
            .duration(motion::INSTANT)
            .starting_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
            .ending_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE));
    }
    tip.child(
        text(props.label)
            .text_xs()
            .text_color(tokens::tooltip_foreground),
    )
    .child(dynamic(move || {
        props
            .chord
            .get()
            .filter(|c| !c.is_empty())
            .map(|chord| keycap().chord(chord))
    }))
}

impl IntoTooltip for TooltipElement {
    fn apply_tooltip(self, node: &mut ElNode) {
        nsh_core::element::__hint_tooltip(node, self.into_element());
    }
}
