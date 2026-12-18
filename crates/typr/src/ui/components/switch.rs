//! Switch: nsh_base's switch drawn in the app's colours and sizes, sliding on the base motion
//! token. The app owns `checked` and follows `Change`.

use nsh_base::switch as base_switch;
use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::{elevation, motion, tokens};

/// A switch's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SwitchProps {
    /// The words beside it.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Whether it is on.
    #[prop(default)]
    pub checked: Prop<bool>,
    /// Refuses presses and renders in disabled tokens.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for screen readers when no visible label is shown.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// What a switch reports.
#[derive(Event)]
pub enum SwitchEvent {
    /// Pressed: the value it asks for.
    #[args(checked)]
    Change(bool),
}

/// A Nex `36 × 20pt` capsule switch bound to `checked`; the `16pt` thumb slides on the base motion token.
#[component]
pub fn Switch(props: SwitchProps, cx: Scope<SwitchEvent>) -> impl IntoElement {
    let disabled = props.disabled;
    let checked = props.checked;

    base_switch()
        .checked(checked)
        .disabled(disabled)
        .accessibility_label(props.accessibility_label)
        .on_change(move |next: &bool| cx.emit(SwitchEvent::Change(*next)))
        .flex_row()
        .items_center()
        .gap_3()
        .focus_visible(tokens::focus_ring)
        .track_style(move |s| {
            s.w(px(36.0))
                .h(px(20.0))
                .p(px(2.0))
                .rounded_full()
                .bg(move || {
                    if disabled.get() {
                        tokens::disabled_surface()
                    } else if checked.get() {
                        tokens::switch_on()
                    } else {
                        tokens::switch_off()
                    }
                })
        })
        .thumb_style(move |s| {
            let s = elevation::knob(
                s.size(px(16.0))
                    .rounded_full()
                    .bg(tokens::selection_foreground),
            );
            // Reduced motion: the thumb jumps to its side; the state change stays.
            let s = if reduce_motion() {
                s
            } else {
                s.transition_transform().duration(motion::BASE)
            };
            s.style_when(checked, |s| s.translate_x(px(16.0)))
        })
        .child(dynamic(move || {
            (!props.label.with(|l| l.is_empty())).then(|| {
                text(props.label).text_sm().text_color(move || {
                    if disabled.get() {
                        tokens::disabled_foreground()
                    } else {
                        tokens::foreground()
                    }
                })
            })
        }))
}
