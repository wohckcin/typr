//! A card: one bordered surface with a radius, holding everything it shows.

use nsh_core::prelude::*;

use crate::ui::tokens;

/// A surface's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SurfaceProps {
    /// What it holds.
    pub children: Children,
}

/// A surface holding its children, padded from the scale and filled with the card colour.
#[component]
pub fn Surface(props: SurfaceProps) -> impl IntoElement {
    view()
        .p_4()
        .gap_2()
        .rounded(tokens::radius)
        .bg(tokens::card)
        .border_1()
        .border_color(tokens::border)
        .child(props.children)
}
