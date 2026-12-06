//! A `1pt` horizontal or vertical hairline rule.

use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// Direction of a [`Separator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum Orientation {
    /// A full-width `1pt` horizontal hairline.
    #[default]
    Horizontal,
    /// A full-height `1pt` vertical hairline.
    Vertical,
}

/// Props for [`Separator`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SeparatorProps {
    /// Whether the hairline runs horizontally or vertically.
    #[prop(default)]
    pub orientation: Prop<Orientation>,
    /// Uses [`tokens::sidebar_border`] instead of [`tokens::border`] when true.
    #[prop(default)]
    pub subtle: Prop<bool>,
}

/// A `1pt` hairline divider drawn in [`tokens::border`] (or [`tokens::sidebar_border`] when `subtle`).
#[component]
pub fn Separator(props: SeparatorProps) -> impl IntoElement {
    let color = move || {
        if props.subtle.get() {
            tokens::sidebar_border()
        } else {
            tokens::border()
        }
    };
    let rule = view().bg(color).flex_shrink_0();
    match props.orientation.get_untracked() {
        Orientation::Horizontal => rule.w_full().h(px(1.0)),
        Orientation::Vertical => rule.h_full().w(px(1.0)),
    }
}
