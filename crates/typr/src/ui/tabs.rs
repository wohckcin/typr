//! Section tabs: a horizontal strip of tabs showing which section is selected.

use nsh_base::{tab, tabs};
use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;

use super::tokens;

/// A tab row's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabRowProps {
    /// The sections, in drawing order.
    pub labels: Prop<Vec<SharedString>>,
    /// Which one is selected.
    #[prop(default)]
    pub selected: Prop<usize>,
}

/// Which section the user selected in a tab row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TabSelect {
    /// Zero-based index of the selected tab.
    pub index: usize,
}

/// What a tab row reports.
#[derive(Event)]
pub enum TabRowEvent {
    /// The section chosen.
    Select(TabSelect),
}

/// A row of tabs showing which section is selected; the caller shows the panel.
#[component]
pub fn TabRow(props: TabRowProps, cx: Scope<TabRowEvent>) -> impl IntoElement {
    let labels = props.labels.get_untracked();
    let mut row = tabs()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(tokens::radius)
        .bg(tokens::hover);
    for (index, label) in labels.into_iter().enumerate() {
        row = row.child(
            tab()
                .selected(move || props.selected.get() == index)
                .on_press(move |_: &()| cx.emit(TabRowEvent::Select(TabSelect { index })))
                .px_3()
                .py_1()
                .rounded(tokens::radius)
                .selected_style(|s| s.bg(tokens::card))
                .focus_visible(tokens::focus_ring)
                .child(text(label).text_sm().text_color(tokens::foreground)),
        );
    }
    row
}
