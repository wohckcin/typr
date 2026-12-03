//! Switch: controlled by a signal, drawn in the app's colours and sizes, sliding on the base
//! motion token.

use std::cell::RefCell;
use std::rc::Rc;

use nsh_base::switch as base_switch;
use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;

use typr_ui_core::SwitchPrimitive;

use super::{motion, tokens};

/// A switch's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SwitchProps {
    /// The words beside it.
    pub label: Prop<SharedString>,
    /// Whether it is on.
    #[prop(default)]
    pub on: Prop<bool>,
}

/// The state a switch was toggled to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SwitchChange {
    /// Whether the switch is now on.
    pub on: bool,
}

/// What a switch reports.
#[derive(Event)]
pub enum SwitchEvent {
    /// Turned on or off.
    Change(SwitchChange),
}

/// A switch bound to `on`; the thumb slides on the base motion token.
#[component]
pub fn Switch(props: SwitchProps, cx: Scope<SwitchEvent>) -> impl IntoElement {
    let prim = Rc::new(RefCell::new(SwitchPrimitive::new(props.on.get_untracked())));
    base_switch()
        .checked(move || props.on.get())
        .on_change(move |_: &bool| {
            // Drop the borrow before emitting: a handler may re-enter.
            let change = {
                let mut p = prim.borrow_mut();
                p.sync(props.on.get_untracked());
                p.press()
            };
            if let Some(change) = change {
                cx.emit(SwitchEvent::Change(SwitchChange { on: change.value }));
            }
        })
        .flex_row()
        .items_center()
        .gap_3()
        .focus_visible(tokens::focus_ring)
        .track_style(|s| {
            s.w(px(36.0))
                .h(px(20.0))
                .p(px(2.0))
                .rounded_full()
                .bg(tokens::hover)
                .checked(|s| s.bg(tokens::selection))
        })
        .thumb_style(|s| {
            let s = s.size(px(16.0)).rounded_full().bg(tokens::card);
            // Reduced motion: the thumb jumps to its side; the state change stays.
            let s = if reduce_motion() {
                s
            } else {
                s.transition_transform().duration(motion::BASE)
            };
            s.checked(|s| s.translate_x(px(16.0)))
        })
        .child(text(props.label).text_sm().text_color(tokens::foreground))
}
