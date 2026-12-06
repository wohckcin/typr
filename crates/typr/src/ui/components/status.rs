//! Small status pieces: a badge for a short state, a tactile keycap, and an empty state that names the next action.

use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A badge's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct BadgeProps {
    /// The short state or count.
    pub label: Prop<SharedString>,
}

/// A short state or count, drawn as a borderless pill.
#[component]
pub fn Badge(props: BadgeProps) -> impl IntoElement {
    view()
        .px_2()
        .py(px(1.0))
        .rounded_full()
        .bg(tokens::tag_surface)
        .child(
            text(props.label)
                .text_xs()
                .text_color(tokens::tag_foreground),
        )
}

/// An empty state's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct EmptyProps {
    /// What is missing.
    pub message: Prop<SharedString>,
    /// The action that fills it.
    pub children: Children,
}

/// What a screen shows when it has nothing: what is missing, and the action that fills it.
#[component]
pub fn Empty(props: EmptyProps) -> impl IntoElement {
    view()
        .p_6()
        .gap_3()
        .items_center()
        .child(text(props.message).text_color(tokens::muted_foreground))
        .child(props.children)
}

/// A keycap's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct KeycapProps {
    /// The chord it names.
    pub chord: Prop<SharedString>,
}

/// A key's name, drawn as a tactile keycap with a bottom lip.
#[component]
pub fn Keycap(props: KeycapProps) -> impl IntoElement {
    keycap_box(
        props.chord,
        tokens::kbd_surface,
        tokens::kbd_border,
        tokens::kbd_foreground,
    )
}

/// A keycap on the tooltip's dark bubble, where the light keycap's dark label would not read.
pub(crate) fn tooltip_keycap(chord: SharedString) -> impl IntoElement {
    keycap_box(
        chord.into(),
        tokens::tooltip_kbd_surface,
        tokens::tooltip_kbd_border,
        tokens::tooltip_kbd_foreground,
    )
}

fn keycap_box(
    chord: Prop<SharedString>,
    surface: fn() -> AdaptiveColor,
    border: fn() -> AdaptiveColor,
    label: fn() -> AdaptiveColor,
) -> impl IntoElement {
    view()
        .px_2()
        .py(px(1.0))
        .items_center()
        .justify_center()
        .rounded(tokens::radius_kbd)
        .bg(surface)
        .border_1()
        .border_b(px(2.0))
        .border_color(border)
        .child(text(chord).text_xs().text_color(label))
}
