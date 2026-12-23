//! The command list: `nsh_base::command` (filtering, highlight, keys) with the app's row look.

use nsh_base::command as base_command;
pub use nsh_base::{CommandEntry, CommandItem};
use nsh_core::element::{JsObject, Prop, StyleRefinement};
use nsh_core::prelude::*;

use crate::ui::{status::keycap, tokens};

/// Payload for [`CommandEvent::Action`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct CommandAction {
    /// The `id` of the chosen command.
    pub value: SharedString,
}

/// What [`Command`] reports.
#[derive(Event)]
pub enum CommandEvent {
    /// The user ran a command (pressed it, or pressed Return while highlighted).
    Action(CommandAction),
    /// The search field's text changed.
    Query(SharedString),
    /// Escape was pressed with an empty search field.
    Cancel,
}

/// A command list's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct CommandProps {
    /// The commands, in order.
    #[prop(default)]
    pub items: Prop<Vec<CommandItem>>,
    /// Placeholder text in the search field.
    #[prop(default)]
    pub placeholder: Prop<Option<SharedString>>,
    /// Whether the search field takes focus when mounted.
    #[prop(default)]
    pub auto_focus: Prop<bool>,
    /// Accessible name of the list and search field.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Content shown above the search bar.
    pub header: Prop<Option<Slot>>,
}

fn item_row(entry: &CommandEntry) -> AnyElement {
    let mut row = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(text(entry.label.clone()).text_sm());
    if let Some(label) = entry.shortcut_label.clone() {
        row = row.child(keycap().chord(label));
    }
    row.into_element()
}

/// A searchable command list over `nsh_base::command`, which owns filtering and keys.
#[component]
pub fn Command(props: CommandProps, cx: Scope<CommandEvent>) -> impl IntoElement {
    base_command()
        .items(move || props.items.get())
        .auto_focus(move || props.auto_focus.get())
        .placeholder(move || props.placeholder.get())
        .accessibility_label(move || props.accessibility_label.get())
        // The base element's field has no colours of its own; without these the placeholder is
        // the window's, which is invisible on the app's dark surface.
        .search_style(|s| s.text_color(tokens::foreground()))
        // The field's own surface: without it the query line is the dialog's background and the
        // placeholder reads as empty space.
        .search_bar_style(|s: StyleRefinement| {
            s.px_3()
                .py_2()
                .mb_2()
                .rounded(tokens::radius())
                .border_1()
                .border_color(tokens::control_border())
                .bg(tokens::input())
        })
        .item_class("text-foreground focus:bg-primary focus:text-primary-foreground hover:bg-primary hover:text-primary-foreground disabled:text-disabled-foreground")
        .item_style(|s: StyleRefinement| {
            s.px_2()
                .py_1()
                .rounded(tokens::radius())
                .text_color(tokens::foreground())
        })
        .header(props.header.place(|e| e))
        .empty(
            view().child(
                text("No matching command")
                    .text_sm()
                    .text_color(tokens::muted_foreground),
            ),
        )
        .render_item(|entry: &CommandEntry| item_row(entry))
        .on_select(move |id: &SharedString| {
            cx.emit(CommandEvent::Action(CommandAction { value: id.clone() }));
        })
        .on_query_change(move |query: &SharedString| cx.emit(CommandEvent::Query(query.clone())))
        .on_cancel(move || cx.emit(CommandEvent::Cancel))
        .flex_1()
}
