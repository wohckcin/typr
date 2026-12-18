//! A menu of commands: nsh_base's menu in the app's popup surface.

use nsh_base::{menu as base_menu, menu_item};
use nsh_core::{element::StyleRefinement, prelude::*};

use crate::ui::{popover::popup_surface, tokens};

/// The popup surface every anchored overlay shares.
fn popup() -> StyleRefinement {
    popup_surface(StyleRefinement::default().min_w(px(192.0)).p_1())
}

/// A menu opened from `trigger`, with commands as its items.
pub fn menu(trigger: impl IntoElement, commands: Commands) -> impl IntoElement {
    menu_of(
        trigger,
        commands
            .into_iter()
            .map(|(label, action)| Entry::new(label, action))
            .collect(),
    )
}

/// The rows a menu shows: a label and what it does.
pub type Commands = Vec<(&'static str, Box<dyn Fn()>)>;

/// One row of a menu: a label that may be built at run time, what it does, and optionally a check
/// mark or a refusal.
pub struct Entry {
    label: SharedString,
    action: Box<dyn Fn()>,
    checked: Option<bool>,
    disabled: bool,
}

impl Entry {
    /// A plain row.
    pub fn new(label: impl Into<SharedString>, action: Box<dyn Fn()>) -> Self {
        Self {
            label: label.into(),
            action,
            checked: None,
            disabled: false,
        }
    }

    /// Makes the row a choice, marked when `on`.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Refuses presses.
    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }
}

/// A menu opened from `trigger` over [`Entry`] rows.
pub fn menu_of(trigger: impl IntoElement, entries: Vec<Entry>) -> impl IntoElement {
    let mut m = base_menu()
        .offset(px(4.0))
        .popup_style(|_| popup())
        .trigger(trigger);
    for Entry {
        label,
        action,
        checked,
        disabled,
    } in entries
    {
        m = m.child(
            menu_item()
                .on_select(action)
                .checked(checked)
                .disabled(disabled)
                .px_3()
                .py_1()
                .rounded(tokens::radius)
                .text_color(tokens::foreground)
                .hover(|s| {
                    s.bg(tokens::selection_row)
                        .text_color(tokens::selection_row_foreground)
                })
                .focus(|s| {
                    s.bg(tokens::selection_row)
                        .text_color(tokens::selection_row_foreground)
                })
                .child(text(label).text_sm()),
        );
    }
    m
}
