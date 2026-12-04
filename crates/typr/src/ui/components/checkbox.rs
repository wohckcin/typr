//! Checkbox: nsh_base's checkbox drawn in the app's colours and sizes. The app owns `checked` and
//! follows `Change`.

use nsh_base::checkbox as base_checkbox;
use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;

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

/// What a checkbox reports.
#[derive(Event)]
pub enum CheckEvent {
    /// Pressed: the value it asks for.
    #[args(checked)]
    Change(bool),
}

/// A checkbox bound to `checked`.
#[component]
pub fn Checkbox(props: CheckProps, cx: Scope<CheckEvent>) -> impl IntoElement {
    base_checkbox()
        .checked(props.checked)
        .on_change(move |next: &bool| cx.emit(CheckEvent::Change(*next)))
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
