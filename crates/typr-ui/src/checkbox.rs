//! Checkbox: controlled by a signal, drawn in the app's colours and sizes.

use std::cell::RefCell;
use std::rc::Rc;

use nsh_base::checkbox;
use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;

use typr_ui_core::CheckboxPrimitive;

use super::tokens;

/// A checkbox's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct CheckProps {
    /// The words beside it.
    pub label: Prop<SharedString>,
    /// Whether it is ticked.
    #[prop(default)]
    pub checked: Prop<bool>,
}

/// The state a checkbox was toggled to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct CheckChange {
    /// Whether the checkbox is now ticked.
    pub checked: bool,
}

/// What a checkbox reports.
#[derive(Event)]
pub enum CheckEvent {
    /// Ticked or cleared.
    Change(CheckChange),
}

/// A checkbox bound to `checked`; a press writes the new value back.
#[component]
pub fn Check(props: CheckProps, cx: Scope<CheckEvent>) -> impl IntoElement {
    let prim = Rc::new(RefCell::new(CheckboxPrimitive::new(
        props.checked.get_untracked(),
    )));
    checkbox()
        .checked(move || props.checked.get())
        .on_change(move |_: &bool| {
            // Drop the borrow before emitting: a handler may re-enter.
            let change = {
                let mut p = prim.borrow_mut();
                p.sync(props.checked.get_untracked());
                p.press()
            };
            if let Some(change) = change {
                cx.emit(CheckEvent::Change(CheckChange {
                    checked: change.value,
                }));
            }
        })
        .flex_row()
        .items_center()
        .gap_2()
        .focus_visible(tokens::focus_ring)
        .indicator_style(|s| {
            s.size(px(16.0))
                .items_center()
                .justify_center()
                .rounded(tokens::radius)
                .border_1()
                .border_color(tokens::border)
                .checked(|s| s.bg(tokens::selection).border_color(tokens::selection))
        })
        .child(text(props.label).text_sm().text_color(tokens::foreground))
}
