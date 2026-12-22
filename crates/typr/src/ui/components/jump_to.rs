//! The Jump-to modal's list: `nsh_base::command` with a borderless search bar, group headers, a
//! second line for a card, and a footer that names the keys.

use std::rc::Rc;

use nsh_base::CommandGroup;
use nsh_base::command as base_command;
use nsh_core::element::{Prop, StyleRefinement};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use typr_core::content::{embed, hidden};
use typr_core::model::folded;

use crate::ui::command::{CommandAction, CommandEntry, CommandEvent, CommandItem};
use crate::ui::icons::{self, IconSize};
use crate::ui::{status::keycap, tokens};

/// A Jump-to list's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct JumpToProps {
    /// The items, in order: grouped as `Decks`, `Commands` and `Cards`.
    #[prop(default)]
    pub items: Prop<Vec<CommandItem>>,
    /// Placeholder text in the search field.
    #[prop(default)]
    pub placeholder: Prop<Option<SharedString>>,
}

fn row(entry: &CommandEntry) -> AnyElement {
    let mut label = view()
        .flex_1()
        .child(text(entry.label.clone()).text_sm().truncate());
    // A card's first keyword is its second side; a deck's is its path, which the label owns.
    if entry.group.as_deref() == Some("Cards")
        && let Some(rest) = entry.keywords.first().filter(|rest| !rest.is_empty())
    {
        // Muted, except on the highlighted row, whose fill it cannot be read on.
        label = label.child(
            text(rest.clone())
                .text_xs()
                .app_class("text-muted-foreground group-focus:text-primary-foreground group-hover:text-primary-foreground")
                .truncate(),
        );
    }
    let mut row = view().flex_row().items_center().gap_3().child(label);
    if let Some(chord) = entry.shortcut_label.clone() {
        row = row.child(keycap().chord(chord));
    }
    row.into_element()
}

fn hint(key: &'static str, what: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(keycap().chord(key))
        .child(text(what).text_xs().text_color(tokens::muted_foreground))
}

fn footer() -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .bg(tokens::dialog_footer)
        .border_t_1()
        .border_color(tokens::border)
        .child(hint("↑↓", "Navigate"))
        .child(hint("↵", "Open"))
        .child(hint("Esc", "Close"))
}

/// What a query can match of `item`: its words folded as search folds them, and, where they hold
/// markdown, again as they are read.
fn haystack(item: &CommandItem) -> String {
    let mut out = String::new();
    for word in std::iter::once(&item.label).chain(&item.keywords) {
        let word = folded(word);
        out.push_str(&word);
        out.push('\n');
        if word.contains(['*', '`', '#']) || word.contains("{{") || word.contains("[[") {
            let shown = hidden::shown(&word, &hidden::shape(&word));
            out.push_str(&embed::plain(&shown).replace("[[", "").replace("]]", ""));
            out.push('\n');
        }
    }
    out
}

/// A searchable list of decks, cards and commands over `nsh_base::command`, for a flush dialog.
#[component]
pub fn JumpTo(props: JumpToProps, cx: Scope<CommandEvent>) -> impl IntoElement {
    // The list lower-cases a query and nothing more, so the filtering is done here.
    let query = signal(String::new());
    // Built once, at the first character typed, so opening does not pay for it.
    let searching = signal(false);
    let haystacks = computed(move || {
        searching.get().then(|| {
            props
                .items
                .with(|items| Rc::new(items.iter().map(haystack).collect::<Vec<_>>()))
        })
    });
    let found = computed(move || {
        let needle = folded(query.get().trim());
        let haystacks = haystacks.get();
        props.items.with(|items| {
            let mut listed = items
                .iter()
                .enumerate()
                .filter(|(at, _)| haystacks.as_ref().is_none_or(|h| h[*at].contains(&needle)))
                .map(|(_, item)| {
                    // A row draws the first keyword alone; the rest only feed the search.
                    let mut item = item.clone();
                    item.keywords.truncate(1);
                    item
                })
                .collect::<Vec<_>>();
            // Return takes the first row: "new card" means New card, not Review new cards.
            for group in listed.chunk_by_mut(|a, b| a.group == b.group) {
                if group[0].group.as_deref() == Some("Commands") {
                    group.sort_by_key(|item| !folded(&item.label).starts_with(&needle));
                }
            }
            listed
        })
    });
    base_command()
        .items(move || found.get())
        .filterable(false)
        .query(move || Some(query.get().into()))
        .on_query_change(move |typed: &SharedString| {
            if !typed.trim().is_empty() {
                searching.set(true);
            }
            query.set(typed.to_string());
        })
        .placeholder(move || props.placeholder.get())
        .auto_focus(true)
        .accessibility_label("Jump to")
        .search_style(|s| s.flex_1().text_color(tokens::foreground()))
        .search_prefix(
            view()
                .text_color(tokens::muted_foreground)
                .child(icons::icon(Lucide::Search, IconSize::Md)),
        )
        .search_bar_style(|s: StyleRefinement| {
            s.flex_row()
                .items_center()
                .h(tokens::jump_to_input_height())
                .px_3()
                .gap_2()
                .border_b_1()
                .border_color(tokens::border())
        })
        .list_style(|s: StyleRefinement| s.max_h(tokens::jump_to_list_max_height()).p_2())
        .item_class("group text-foreground focus:bg-primary focus:text-primary-foreground hover:bg-primary hover:text-primary-foreground disabled:text-disabled-foreground")
        .item_style(|s: StyleRefinement| {
            s.px_2()
                .py_1()
                .rounded(tokens::radius())
                .text_color(tokens::foreground())
        })
        .render_group(|group: &CommandGroup| {
            view()
                .px_2()
                .py_1()
                .child(
                    text(group.heading.clone())
                        .text_xs()
                        .text_color(tokens::muted_foreground),
                )
                .into_element()
        })
        .render_item(|entry: &CommandEntry| row(entry))
        .footer(footer())
        .empty(
            view().p_4().child(
                text("No matches")
                    .text_sm()
                    .text_color(tokens::muted_foreground),
            ),
        )
        .on_select(move |id: &SharedString| {
            cx.emit(CommandEvent::Action(CommandAction { value: id.clone() }));
        })
        .on_cancel(move || cx.emit(CommandEvent::Cancel))
        .flex_1()
}
