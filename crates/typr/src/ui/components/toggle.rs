//! A two-state button and a strip of them: nsh_base's toggle and toggle group in the app's
//! colours. The app owns `pressed` and follows `Change`.

use nsh_base::{toggle as base_toggle, toggle_group as base_toggle_group};
use nsh_core::element::Prop;
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use crate::ui::{motion, size::Size, tokens};

/// What a [`Toggle`] reports.
#[derive(Event)]
pub enum ToggleEvent {
    /// Pressed: the value it asks for.
    #[args(pressed)]
    Change(bool),
}

/// How a [`Toggle`] shows that it is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum ToggleVariant {
    /// Pressed fills with the selection colour.
    #[default]
    Default,
    /// One choice of several in a [`ToggleGroup`]: the pressed one is lifted off the group's track
    /// by the card fill and border, the others sit on the track in the muted tone.
    Segment,
}

/// Props for [`Toggle`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleProps {
    /// How the pressed state looks.
    #[prop(default)]
    pub variant: Prop<ToggleVariant>,
    /// Size of the button.
    #[prop(default)]
    pub size: Prop<Size>,
    /// Whether it is pressed.
    #[prop(default)]
    pub pressed: Prop<bool>,
    /// Visible label inside the toggle.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon before the label.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Refuses presses.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for icon-only toggles.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// A pressed or unpressed button, alone or inside a [`ToggleGroup`].
#[component]
pub fn Toggle(props: ToggleProps, cx: Scope<ToggleEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let pressed = props.pressed;
    let disabled = props.disabled;
    let segment = props.variant.get_untracked() == ToggleVariant::Segment;
    // What the background is for a pressed state and a resting one, over the pointer states.
    let wash = move |on: f32, off: f32| {
        move || match (disabled.get(), pressed.get()) {
            (_, true) if segment => tokens::card(),
            (_, false) if segment => tokens::hover(),
            (true, true) => tokens::selection(),
            (true, false) => tokens::card(),
            (false, true) => tokens::selection().opacity(on),
            (false, false) => tokens::hover().opacity(off),
        }
    };
    let tone = move || match (segment, pressed.get()) {
        (true, true) => tokens::foreground(),
        (true, false) => tokens::muted_foreground(),
        (false, true) => tokens::selection_foreground(),
        (false, false) => tokens::foreground(),
    };

    base_toggle()
        .pressed(pressed)
        .disabled(disabled)
        .accessibility_label(props.accessibility_label)
        .on_change(move |next: &bool| cx.emit(ToggleEvent::Change(*next)))
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(sized.radius())
        .border_1()
        .border_color(move || {
            if segment && !pressed.get() {
                tokens::hover()
            } else {
                tokens::border()
            }
        })
        .bg(move || match (segment, pressed.get()) {
            (true, true) => tokens::card(),
            (true, false) => tokens::hover(),
            (false, true) => tokens::selection(),
            (false, false) => tokens::card(),
        })
        .transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |s| s.bg(wash(0.85, 1.0)))
        .active(move |s| {
            let s = s.bg(wash(0.75, 0.9));
            if reduce_motion() {
                s
            } else {
                s.scale(move || {
                    if disabled.get() {
                        1.0
                    } else {
                        motion::PRESS_SCALE
                    }
                })
            }
        })
        .focus_visible(tokens::focus_ring)
        .opacity(move || if disabled.get() { 0.5_f32 } else { 1.0_f32 })
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(dynamic(move || {
                    props
                        .icon
                        .get()
                        .map(|glyph| view().text_color(tone).child(nsh_icon::icon(glyph)))
                }))
                .child(sized.text(props.label).text_color(tone)),
        )
}

/// Props for [`ToggleGroup`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleGroupProps {
    /// The direction the toggles run, which picks the arrow keys; none: both pairs, laid out in
    /// a row.
    #[prop(default)]
    pub axis: Prop<Option<Axis>>,
    /// Disables every toggle inside.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// The [`Toggle`]s.
    pub children: Prop<Children>,
}

/// A strip of toggles on one Tab stop with arrow-key movement; the app keeps which are pressed.
#[component]
pub fn ToggleGroup(props: ToggleGroupProps) -> impl IntoElement {
    let axis = props.axis.get_untracked();
    let group = base_toggle_group()
        .axis(axis)
        .disabled(props.disabled)
        .gap_1()
        .p_1()
        .rounded(tokens::radius)
        .bg(tokens::hover);
    let group = match axis {
        Some(Axis::Vertical) => group.flex_col().items_stretch(),
        _ => group.flex_row().items_center(),
    };
    group.child(props.children)
}
