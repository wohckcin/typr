//! Small status pieces: a badge for a short state, a tactile keycap, and an empty state that names the next action.

use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;
use crate::ui::typography::TypographyExt;

/// A badge's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct BadgeProps {
    /// The short state or count.
    pub label: Prop<SharedString>,
    /// What the pill's colour says; neutral unless it states an outcome.
    #[prop(default)]
    pub tone: Prop<BadgeTone>,
}

/// The colour a [`Badge`] is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum BadgeTone {
    /// A plain count or state.
    #[default]
    Neutral,
    /// A highlighted count such as due cards.
    Accent,
    /// Something that went well.
    Success,
    /// Something that went wrong.
    Destructive,
}

/// A short state or count, drawn as a borderless pill.
#[component]
pub fn Badge(props: BadgeProps) -> impl IntoElement {
    let tone = props.tone;
    view()
        .px_2()
        .py(px(1.0))
        .rounded_full()
        .bg(move || match tone.get() {
            BadgeTone::Neutral => tokens::tag_surface(),
            BadgeTone::Accent => tokens::accent_badge_surface(),
            BadgeTone::Success => tokens::success_surface(),
            BadgeTone::Destructive => tokens::destructive_surface(),
        })
        .child(
            text(props.label)
                .text_xs()
                .role_numeric()
                .text_color(move || match tone.get() {
                    BadgeTone::Neutral => tokens::tag_foreground(),
                    BadgeTone::Accent => tokens::link(),
                    BadgeTone::Success => tokens::foreground(),
                    BadgeTone::Destructive => tokens::destructive(),
                }),
        )
}

/// Horizontal alignment for an [`Empty`] state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum EmptyAlign {
    /// Centered within its container.
    #[default]
    Center,
    /// Aligned to the container's leading content spine.
    Start,
}

/// An empty state's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct EmptyProps {
    /// What is missing.
    pub message: Prop<SharedString>,
    /// Horizontal alignment within the surrounding layout.
    #[prop(default)]
    pub align: Prop<EmptyAlign>,
    /// The action that fills it.
    pub children: Children,
}

/// What a screen shows when it has nothing: what is missing, and the action that fills it.
#[component]
pub fn Empty(props: EmptyProps) -> impl IntoElement {
    let container = match props.align.get_untracked() {
        EmptyAlign::Center => view().px_6().py_12().gap_3().items_center(),
        EmptyAlign::Start => view().py_12().gap_3().items_start(),
    };
    container
        .child(
            text(props.message)
                .role_body_pretty()
                .text_color(tokens::muted_foreground),
        )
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
        .border_color(border)
        .child(text(chord).text_xs().role_mono().text_color(label))
}
