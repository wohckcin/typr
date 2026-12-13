//! The sidebar column: navigation, decks and utilities, drawn as one list of rows.
//!
//! The data comes in as [`Item`]s and is replaced whole on a refresh; what the user did to the
//! column (the row in force, which rows are folded away, a deck being named) lives in [`Sidebar`], so a
//! refresh keeps it.

use std::collections::{HashMap, HashSet};

use crate::keymap::{Command, Surface, chord_of};
use nsh_core::prelude::*;
use typr_core::library::{Inbox, Selection, deck_name, inbox_cards};
use typr_core::model::{Id, Snapshot, TagBranch};

use nsh_icon::Icon;
use nsh_icon_lucide::Lucide;

use crate::ui::{
    button::{Variant, icon_button, tile},
    icons::{self, IconSize},
    input::{InputSubmit, InputValueChange, input},
    menu::{Commands, menu},
    rows::list_row,
    separator::separator,
    size,
    status::{badge, keycap},
    tokens,
};

/// What the column asks of its owner: a row chosen, a dialog opened, or a deck or view changed.
/// Names arrive trimmed and only when they are fit to keep.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A row was chosen; the key is the row's.
    Select(SharedString),
    /// The search trigger was pressed.
    OpenJumpTo,
    /// The hide control was pressed.
    Collapse,
    /// A new deck was named, under `parent` or at the top.
    CreateDeck { parent: Option<Id>, name: String },
    /// A deck was renamed.
    RenameDeck { id: Id, name: String },
    /// A deck was archived.
    ArchiveDeck(Id),
    /// A deck was deleted.
    DeleteDeck(Id),
    /// A new view was named.
    CreateView(String),
    /// A view was renamed.
    RenameView { id: Id, name: String },
    /// A view was deleted.
    DeleteView(Id),
}

/// What the name field in the column is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// A new deck, under `parent` when there is one.
    Deck { parent: Option<Id> },
    /// A new name for a deck.
    RenameDeck(Id),
    /// A new view.
    View,
    /// A new name for a view.
    RenameView(Id),
}

/// The groups of rows, drawn in this order. A group with no visible row draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    /// The way in: Home, the cards due today and every card.
    #[default]
    Navigation,
    /// The decks, each with the prompts due in its subtree.
    Decks,
    /// The tags, nested by path, each with the cards under it.
    Tags,
    /// The saved views.
    Views,
    /// Archived, Settings and the trash.
    Utilities,
}

impl Group {
    /// Every group, in drawing order.
    pub const ALL: [Group; 5] = [
        Group::Navigation,
        Group::Decks,
        Group::Tags,
        Group::Views,
        Group::Utilities,
    ];

    /// The heading the group draws above its rows; empty for a group that has none.
    pub fn label(self) -> &'static str {
        match self {
            Group::Navigation | Group::Utilities => "",
            Group::Decks => "Decks",
            Group::Tags => "Tags",
            Group::Views => "Views",
        }
    }
}

/// One row of the column.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Item {
    /// Identifies the row; a press reports it and collapsing refers to it.
    pub key: SharedString,
    /// The words on the row.
    pub label: SharedString,
    /// The group the row sits in.
    pub group: Group,
    /// The row this one is nested under, if any.
    pub parent: Option<SharedString>,
    /// The count the row states; zero draws no count.
    pub due: usize,
    /// Whether any row is nested under this one, so it offers a fold control.
    pub has_children: bool,
    /// The glyph before the label.
    pub icon: Option<Icon>,
    /// Whether the row is shown but cannot be used yet.
    pub disabled: bool,
}

impl Item {
    /// A row of `group` with `key` and `label`, nested under nothing and holding no work.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>, group: Group) -> Item {
        Item {
            key: key.into(),
            label: label.into(),
            group,
            parent: None,
            due: 0,
            has_children: false,
            icon: None,
            disabled: false,
        }
    }

    fn with_icon(mut self, icon: Icon) -> Item {
        self.icon = Some(icon);
        self
    }
}

/// The sidebar's state: the data it shows, and what the user has done to it.
#[derive(Clone, Copy)]
pub struct Sidebar {
    items: Signal<Vec<Item>>,
    selected: Signal<Option<SharedString>>,
    collapsed: Signal<Vec<SharedString>>,
    library_open: Signal<bool>,
    notice: Signal<Option<SharedString>>,
    refusal: Signal<Option<SharedString>>,
    naming: Signal<Option<Naming>>,
    /// The text in the name field. Held here, not in the field, so a refresh that rebuilds the
    /// column does not empty it.
    draft: Signal<SharedString>,
    /// The sections the user folded away; all are open at start and none is kept between runs.
    folded_sections: Signal<Vec<Group>>,
}

impl Sidebar {
    /// A sidebar over `items`, with the library open or closed.
    pub fn new(items: Vec<Item>, library_open: bool) -> Self {
        // Home is in force until another row is chosen, so the grid and the sidebar agree about
        // what is shown; a column with no Home starts on its first row.
        let first = items
            .iter()
            .find(|item| item.key == "home")
            .or_else(|| items.first())
            .map(|item| item.key.clone());
        Self {
            items: signal(items),
            selected: signal(first),
            collapsed: signal(Vec::new()),
            library_open: signal(library_open),
            notice: signal(None),
            refusal: signal(None),
            naming: signal(None),
            draft: signal(SharedString::default()),
            folded_sections: signal(Vec::new()),
        }
    }

    /// States why the library could not be opened, beside "Library closed".
    pub fn note(&self, why: impl Into<SharedString>) {
        self.notice.set(Some(why.into()));
    }

    /// States why a command the person gave was refused, until they choose another row.
    pub fn refuse(&self, why: impl Into<SharedString>) {
        self.refusal.set(Some(why.into()));
    }

    /// Replaces the rows with a fresh snapshot. The row in force and the folds the user made stay.
    pub fn refresh(&self, items: Vec<Item>) {
        self.items.set(items);
    }

    /// Makes `key` the row in force.
    pub fn select(&self, key: &SharedString) {
        self.selected.set(Some(key.clone()));
        self.refusal.set(None);
    }

    /// Opens the name field for `naming`, holding the current name when it renames one.
    pub fn start_naming(&self, naming: Naming) {
        if !self.library_open.get_untracked() {
            return;
        }
        let key = match naming {
            Naming::RenameDeck(id) => Some(format!("deck:{id}")),
            Naming::RenameView(id) => Some(format!("view:{id}")),
            Naming::Deck { .. } | Naming::View => None,
        };
        let current = key
            .and_then(|key| {
                self.items.with(|items| {
                    items
                        .iter()
                        .find(|item| item.key.as_str() == key)
                        .map(|item| item.label.clone())
                })
            })
            .unwrap_or_default();
        self.draft.set(current);
        self.naming.set(Some(naming));
    }

    /// Closes the name field.
    pub fn stop_naming(&self) {
        if self.naming.get_untracked().is_some() {
            self.naming.set(None);
            self.draft.set(SharedString::default());
        }
    }

    /// Whether a name is being entered.
    pub fn is_naming(&self) -> bool {
        self.naming.get().is_some()
    }

    /// What the name field is for, if it is open.
    pub fn naming(&self) -> Option<Naming> {
        self.naming.get()
    }

    /// Folds `group`'s section away, or opens it again.
    pub fn toggle_section(&self, group: Group) {
        self.folded_sections
            .update(|folded| match folded.iter().position(|g| *g == group) {
                Some(at) => {
                    folded.remove(at);
                }
                None => folded.push(group),
            });
    }

    /// Whether `group`'s section shows its rows.
    pub fn section_open(&self, group: Group) -> bool {
        self.folded_sections.with(|folded| !folded.contains(&group))
    }

    /// Folds `key`'s subtree away, or opens it again.
    pub fn toggle_collapsed(&self, key: &SharedString) {
        self.collapsed
            .update(|folded| match folded.iter().position(|k| k == key) {
                Some(at) => {
                    folded.remove(at);
                }
                None => folded.push(key.clone()),
            });
    }

    /// The rows of `group` as a tree, each nested under its parent. A count is the row's badge, and
    /// a disabled row says so in words.
    pub fn tree_items(&self, group: Group) -> Vec<crate::ui::tree::TreeItemData> {
        fn nest(
            items: &[Item],
            group: Group,
            parent: Option<&SharedString>,
            into: &mut Vec<crate::ui::tree::TreeItemData>,
        ) {
            for item in items {
                if item.group != group || item.parent.as_ref() != parent {
                    continue;
                }
                let words = if item.disabled {
                    SharedString::from(format!("{} (coming soon)", item.label))
                } else {
                    item.label.clone()
                };
                let mut node = crate::ui::tree::TreeItemData::new(item.key.clone(), words)
                    .disabled(item.disabled);
                if item.due > 0 {
                    node = node.badge(item.due.to_string());
                }
                if let Some(glyph) = item.icon {
                    node = node.icon(glyph);
                }
                let mut children = Vec::new();
                nest(items, group, Some(&item.key), &mut children);
                if !children.is_empty() {
                    node = node.children(children);
                }
                into.push(node);
            }
        }
        let mut top = Vec::new();
        self.items.with(|items| nest(items, group, None, &mut top));
        top
    }

    fn folders(&self, group: Group) -> Vec<SharedString> {
        self.items.with(|items| {
            items
                .iter()
                .filter(|item| item.group == group && item.has_children)
                .map(|item| item.key.clone())
                .collect()
        })
    }

    /// The ids `group`'s tree shows open: every row that has children, less the ones folded.
    pub fn expanded(&self, group: Group) -> Vec<SharedString> {
        self.folders(group)
            .into_iter()
            .filter(|key| !self.is_collapsed(key))
            .collect()
    }

    /// Folds every row of `group` with children that `expanded` does not name. Another group's folds
    /// stay as they are.
    pub fn set_expanded(&self, group: Group, expanded: &[SharedString]) {
        let folders = self.folders(group);
        self.collapsed.update(|folded| {
            folded.retain(|key| !folders.contains(key));
            folded.extend(
                folders
                    .iter()
                    .filter(|key| !expanded.contains(key))
                    .cloned(),
            );
        });
    }

    /// The key of the row in force, if any.
    pub fn selected_key(&self) -> Option<SharedString> {
        self.selected.with(|s| s.clone())
    }

    /// The key of the row in force, or `none`.
    pub fn selected_text(&self) -> String {
        self.selected.with(|s| {
            s.as_ref()
                .map(|k| k.to_string())
                .unwrap_or_else(|| "none".into())
        })
    }

    fn is_collapsed(&self, key: &SharedString) -> bool {
        self.collapsed.with(|folded| folded.contains(key))
    }

    /// The rows the column draws now: those whose ancestors are all open.
    pub fn visible(&self) -> Vec<Item> {
        self.items.with(|items| {
            items
                .iter()
                .filter(|item| {
                    let mut parent = item.parent.clone();
                    while let Some(key) = parent {
                        if self.is_collapsed(&key) {
                            return false;
                        }
                        parent = items
                            .iter()
                            .find(|i| i.key == key)
                            .and_then(|i| i.parent.clone());
                    }
                    true
                })
                .cloned()
                .collect()
        })
    }
}

/// The column: the search and hide controls, the scrolling sections, and the footer. `act` hears
/// every press, so the caller owns what a row opens and what a name becomes.
pub fn sidebar(state: Sidebar, act: impl Fn(&Action) + Clone + 'static) -> impl IntoElement {
    let bar = move || nsh_core::element::desktop::title_bar().top;
    view()
        .test_id("sidebar-column")
        .relative()
        .w_full()
        .h_full()
        .px_3()
        .pb_3()
        .pt(move || tokens::sidebar_top_inset(bar()))
        .gap_3()
        .bg(tokens::sidebar_bg)
        .border_r_1()
        .border_color(tokens::sidebar_border)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(bar)
                .window_drag(true),
        )
        .child(top_row(act.clone()))
        // One dynamic for every section: one owner for the rows, so a row's controls and the name
        // field are not rebuilt under a nested owner that the next render disposes.
        .child(scroll().flex_1().child(sections_view(state, act.clone())))
        .child(footer(state, act))
}

/// The search trigger, which opens Jump to, and the control that hides the column.
fn top_row(act: impl Fn(&Action) + Clone + 'static) -> impl IntoElement {
    let jump = act.clone();
    let chord = chord_of(Surface::Library, Command::ShowPalette)
        .map(|chord| chord.to_string())
        .unwrap_or_default();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            view().flex_1().child(
                tile()
                    .label("Jump to…")
                    .on_press(move || jump(&Action::OpenJumpTo))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .w_full()
                            .px_2()
                            .py_1()
                            .rounded(tokens::radius)
                            .bg(tokens::input)
                            .border_1()
                            .border_color(tokens::border)
                            .child(
                                view()
                                    .text_color(tokens::muted_foreground)
                                    .child(icons::icon(Lucide::Search, IconSize::Sm)),
                            )
                            .child(
                                text("Jump to…")
                                    .flex_1()
                                    .text_sm()
                                    .text_color(tokens::muted_foreground),
                            )
                            .children((!chord.is_empty()).then(|| keycap().chord(chord))),
                    ),
            ),
        )
        .child(
            icon_button()
                .icon(Lucide::PanelLeftClose)
                .accessible("Hide sidebar")
                .variant(Variant::Ghost)
                .size(size::Size::Sm)
                .on_press(move || act(&Action::Collapse)),
        )
}

/// A tree of `group`'s rows: the base element folds them, moves the selection with the arrow keys
/// and tells a screen reader how deep each row sits. A selected deck or view carries its menu.
fn group_tree(
    state: Sidebar,
    group: Group,
    act: impl Fn(&Action) + Clone + 'static,
) -> impl IntoElement {
    let chosen = state;
    let pick = act.clone();
    let mut rows = crate::ui::tree::tree()
        .items(move || state.tree_items(group))
        .expanded(move || state.expanded(group))
        .value(move || state.selected_key())
        .accessibility_label(Some(SharedString::from(match group {
            Group::Navigation | Group::Utilities => "Navigation",
            other => other.label(),
        })))
        .on_value_change(move |ev: &crate::ui::tree::TreeValueChange| {
            if let Some(id) = ev.value.as_ref() {
                chosen.select(id);
                pick(&Action::Select(id.clone()));
            }
        })
        .on_expanded_change(move |ev: &crate::ui::tree::TreeExpandedChange| {
            state.set_expanded(group, &ev.expanded);
        });
    if matches!(group, Group::Decks | Group::Views) {
        rows = rows.trailing(move |ev: &crate::ui::tree::TreeValueChange| {
            let id = ev.value.clone().unwrap_or_default();
            let act = act.clone();
            dynamic(move || {
                // Only the row in force carries its menu.
                if state.selected.with(|s| s.as_ref() != Some(&id)) {
                    return view().into_element();
                }
                match group {
                    Group::Decks => deck_menu(state, id.clone(), act.clone()).into_element(),
                    _ => view_menu(state, id.clone(), act.clone()).into_element(),
                }
            })
        });
    }
    rows
}

/// The "more" button of a row, opening `commands`.
fn row_menu(label: &'static str, commands: Commands) -> impl IntoElement {
    menu(
        icon_button()
            .icon(Lucide::Ellipsis)
            .accessible(label)
            .variant(Variant::Ghost)
            .size(size::Size::Sm)
            .on_press(|| {}),
        commands,
    )
}

fn deck_menu(
    state: Sidebar,
    key: SharedString,
    act: impl Fn(&Action) + Clone + 'static,
) -> AnyElement {
    let Some(id) = deck_of_key(&key) else {
        return view().into_element();
    };
    let (archive, delete) = (act.clone(), act);
    row_menu(
        "Deck actions",
        vec![
            (
                "Rename",
                Box::new(move || state.start_naming(Naming::RenameDeck(id))),
            ),
            (
                "New sub-deck",
                Box::new(move || state.start_naming(Naming::Deck { parent: Some(id) })),
            ),
            (
                "Archive",
                Box::new(move || archive(&Action::ArchiveDeck(id))),
            ),
            ("Delete", Box::new(move || delete(&Action::DeleteDeck(id)))),
        ],
    )
    .into_element()
}

fn view_menu(
    state: Sidebar,
    key: SharedString,
    act: impl Fn(&Action) + Clone + 'static,
) -> AnyElement {
    let Some(id) = view_of_key(&key) else {
        return view().into_element();
    };
    row_menu(
        "View actions",
        vec![
            (
                "Rename",
                Box::new(move || state.start_naming(Naming::RenameView(id))),
            ),
            ("Delete", Box::new(move || act(&Action::DeleteView(id)))),
        ],
    )
    .into_element()
}

/// A section's heading: one press target that folds the section, with its count when it has one,
/// and a `+` that starts naming a new member.
fn section_header(
    state: Sidebar,
    group: Group,
    count: Option<usize>,
    add: Option<(&'static str, Naming)>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            view().flex_1().child(
                tile()
                    .label(group.label())
                    .on_press(move || state.toggle_section(group))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .text_color(tokens::muted_foreground)
                            .child(dynamic(move || {
                                icons::icon(
                                    if state.section_open(group) {
                                        Lucide::ChevronDown
                                    } else {
                                        Lucide::ChevronRight
                                    },
                                    IconSize::Sm,
                                )
                            }))
                            .child(
                                text(group.label())
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM),
                            )
                            .children(count.map(|n| text(n.to_string()).text_xs())),
                    ),
            ),
        )
        .children(add.map(|(label, naming)| {
            icon_button()
                .icon(Lucide::Plus)
                .accessible(label)
                .variant(Variant::Ghost)
                .size(size::Size::Sm)
                .disabled(move || !state.library_open.get())
                .on_press(move || state.start_naming(naming))
        }))
}

/// Navigation, then the Decks, Tags and Views sections. Tags draws only when there are tags.
fn sections_view(state: Sidebar, act: impl Fn(&Action) + Clone + 'static) -> impl IntoElement {
    dynamic(move || {
        let mut column = view().gap_3();
        for group in [Group::Navigation, Group::Decks, Group::Tags, Group::Views] {
            let rows = state
                .items
                .with(|items| items.iter().filter(|i| i.group == group).count());
            if rows == 0 && matches!(group, Group::Navigation | Group::Tags) {
                continue;
            }
            if group == Group::Navigation {
                column = column.child(group_tree(state, group, act.clone()));
                continue;
            }
            let (count, add) = match group {
                Group::Decks => (None, Some(("New deck", Naming::Deck { parent: None }))),
                Group::Views => (Some(rows), Some(("New view", Naming::View))),
                _ => (None, None),
            };
            let mut section = view()
                .gap_1()
                .child(section_header(state, group, count, add));
            if state.section_open(group) {
                if rows > 0 {
                    section = section.child(group_tree(state, group, act.clone()));
                }
                section = match group {
                    Group::Decks => section.child(new_deck_row(state, act.clone())),
                    Group::Views => section.child(new_view_row(state, act.clone(), rows)),
                    _ => section,
                };
            }
            column = column.child(section);
        }
        column.into_element()
    })
}

/// The field that names something, with what it is for.
///
/// Its text lives in the sidebar state, so rebuilding the rows keeps what was typed.
fn naming_field(
    state: Sidebar,
    naming: Naming,
    act: impl Fn(&Action) + Clone + 'static,
) -> AnyElement {
    let placeholder = match naming {
        Naming::Deck { parent: None } => "Deck name",
        Naming::Deck { parent: Some(_) } => "Sub-deck name",
        Naming::RenameDeck(_) | Naming::RenameView(_) => "New name",
        Naming::View => "View name",
    };
    input()
        .size(size::Size::Sm)
        .placeholder(placeholder)
        .auto_focus(true)
        .value(move || Some(state.draft.get()))
        .on_value_change(move |ev: &InputValueChange| state.draft.set(ev.value.clone()))
        .on_submit(move |ev: &InputSubmit| {
            state.stop_naming();
            let Some(name) = deck_name(ev.value.as_str()).map(str::to_owned) else {
                return;
            };
            act(&match naming {
                Naming::Deck { parent } => Action::CreateDeck { parent, name },
                Naming::RenameDeck(id) => Action::RenameDeck { id, name },
                Naming::View => Action::CreateView(name),
                Naming::RenameView(id) => Action::RenameView { id, name },
            });
        })
        .into_element()
}

/// `New Deck`, or the field that names a deck.
///
/// Not a `dynamic` of its own: it is read inside the sections' one, so toggling the field rebuilds
/// the rows under that owner instead of a nested one the next render disposes.
fn new_deck_row(state: Sidebar, act: impl Fn(&Action) + Clone + 'static) -> AnyElement {
    match state.naming() {
        Some(naming @ (Naming::Deck { .. } | Naming::RenameDeck(_))) => {
            naming_field(state, naming, act)
        }
        _ => list_row()
            .title("New Deck")
            .icon(Lucide::Plus)
            .selected(|| false)
            .outlined(false)
            .trailing(|| None::<SharedString>)
            .disabled(move || !state.library_open.get())
            .on_press(move || state.start_naming(Naming::Deck { parent: None }))
            .into_element(),
    }
}

/// The field that names a view, or `New view` when there is none to show.
fn new_view_row(
    state: Sidebar,
    act: impl Fn(&Action) + Clone + 'static,
    rows: usize,
) -> AnyElement {
    match state.naming() {
        Some(naming @ (Naming::View | Naming::RenameView(_))) => naming_field(state, naming, act),
        _ if rows == 0 => list_row()
            .title("New view")
            .icon(Lucide::Plus)
            .selected(|| false)
            .outlined(false)
            .trailing(|| None::<SharedString>)
            .disabled(move || !state.library_open.get())
            .on_press(move || state.start_naming(Naming::View))
            .into_element(),
        _ => view().into_element(),
    }
}

/// The foot of the column, which does not scroll: the account, Archived, Settings and Trash, why a
/// command was refused, and, when the library is closed, the state saying so.
fn footer(state: Sidebar, act: impl Fn(&Action) + Clone + 'static) -> impl IntoElement {
    let account = act.clone();
    let column = view().gap_1().child(separator()).child(
        view().pt_2().gap_1().child(
            tile()
                .label("Local Library")
                .on_press(move || account(&Action::Select("settings".into())))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .px_2()
                        .py_1()
                        .child(
                            view()
                                .p_1()
                                .rounded_full()
                                .bg(tokens::muted)
                                .text_color(tokens::muted_foreground)
                                .child(icons::icon(Lucide::User, IconSize::Sm)),
                        )
                        .child(
                            text("Local Library")
                                .flex_1()
                                .text_sm()
                                .text_color(tokens::foreground),
                        )
                        .child(badge().label("Local")),
                ),
        ),
    );
    let rows = dynamic(move || {
        let mut rows = view().gap_1();
        for item in state.items.with(|items| {
            items
                .iter()
                .filter(|item| item.group == Group::Utilities)
                .cloned()
                .collect::<Vec<_>>()
        }) {
            rows = rows.child(row_view(state, item, act.clone()));
        }
        if let Some(why) = state.refusal.get() {
            rows = rows.child(text(why).text_sm().text_color(tokens::destructive));
        }
        rows.into_element()
    });
    let column = column.child(rows);
    // An open library is the normal case and says nothing; only a closed one needs the state row.
    if state.library_open.get_untracked() {
        column
    } else {
        column.child(state_row(state))
    }
}

/// The foot of a closed library's column: a dot and the words, and why when it is known. The dot is
/// a second cue beside the tone; it has no name of its own, so a screen reader hears the state once.
fn state_row(state: Sidebar) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .pt_3()
        .border_t_1()
        .border_color(tokens::border)
        .child(
            view()
                .test_id("library-dot")
                .w(size::dot())
                .h(size::dot())
                .rounded_full()
                .bg(tokens::destructive),
        )
        .child(library_state(state))
}

fn library_state(state: Sidebar) -> impl IntoElement {
    text(move || match state.notice.get() {
        Some(why) => SharedString::from(format!("Library closed: {why}")),
        None => SharedString::from("Library closed"),
    })
    .text_sm()
    .text_color(tokens::destructive)
}

/// A footer row: a glyph and a label, one press target, with its count when it has one.
fn row_view(
    state: Sidebar,
    item: Item,
    act: impl Fn(&Action) + Clone + 'static,
) -> impl IntoElement {
    let in_force = item.key.clone();
    let press = item.key.clone();
    let mut row = view().flex_row().items_center().gap_1().child(
        view().flex_1().child(
            list_row()
                .title(item.label.clone())
                .icon(item.icon.map(SharedString::from).unwrap_or_default())
                .outlined(false)
                .trailing(|| None::<SharedString>)
                .disabled(item.disabled)
                .selected(move || state.selected.with(|s| s.as_ref() == Some(&in_force)))
                .on_press(move || act(&Action::Select(press.clone()))),
        ),
    );
    if item.due > 0 {
        row = row.child(badge().label(item.due.to_string()));
    }
    row
}

/// The rows the column shows for a library at `now_ms`: Home, Due today and All cards, every live
/// deck with its due count (`due` comes from [`typr_core`]'s subtree counts, so a parent counts its
/// children), the tags nested by path, the saved views, and Archived, Settings and Trash.
pub fn items_from(snapshot: &Snapshot, due: &HashMap<Id, u32>, now_ms: i64) -> Vec<Item> {
    let live: Vec<_> = snapshot
        .decks
        .iter()
        .filter(|deck| !deck.archived)
        .collect();
    let live_ids: HashSet<Id> = live.iter().map(|deck| deck.id).collect();
    let parents: HashSet<Id> = live
        .iter()
        .filter_map(|deck| deck.parent)
        .filter(|p| live_ids.contains(p))
        .collect();
    let mut due_today =
        Item::new("inbox:due", "Due today", Group::Navigation).with_icon(Lucide::Clock);
    due_today.due = inbox_cards(snapshot, now_ms, Inbox::Due).len();
    let mut items = vec![
        Item::new("home", "Home", Group::Navigation).with_icon(Lucide::House),
        due_today,
        Item::new("all", "All cards", Group::Navigation).with_icon(Lucide::Layers),
    ];
    for deck in &live {
        let mut item = Item::new(format!("deck:{}", deck.id), deck.name.clone(), Group::Decks)
            .with_icon(if deck.name == "Notes" {
                Lucide::Archive
            } else {
                Lucide::Book
            });
        item.parent = deck
            .parent
            .filter(|p| live_ids.contains(p))
            .map(|p| format!("deck:{p}").into());
        item.due = due.get(&deck.id).copied().unwrap_or(0) as usize;
        item.has_children = parents.contains(&deck.id);
        items.push(item);
    }
    fn tags(branches: &[TagBranch], parent: Option<&str>, into: &mut Vec<Item>) {
        for branch in branches {
            let label = branch.path.rsplit('/').next().unwrap_or(&branch.path);
            let mut item = Item::new(
                format!("tag:{}", branch.path),
                label.to_owned(),
                Group::Tags,
            )
            .with_icon(Lucide::Tag);
            item.parent = parent.map(|p| SharedString::from(format!("tag:{p}")));
            item.due = branch.cards as usize;
            item.has_children = !branch.children.is_empty();
            into.push(item);
            tags(&branch.children, Some(&branch.path), into);
        }
    }
    tags(&snapshot.tag_tree(), None, &mut items);
    for view in &snapshot.views {
        items.push(
            Item::new(format!("view:{}", view.id), view.name.clone(), Group::Views)
                .with_icon(Lucide::Bookmark),
        );
    }
    items.push(Item::new("archived", "Archived", Group::Utilities).with_icon(Lucide::Archive));
    items.push(Item::new("settings", "Settings", Group::Utilities).with_icon(Lucide::Settings));
    let mut trash = Item::new("trash", "Trash", Group::Utilities).with_icon(Lucide::Trash);
    trash.due = snapshot
        .cards
        .iter()
        .filter(|card| card.trashed_at.is_some())
        .count();
    items.push(trash);
    items
}

/// The chord that focuses search, read from the keymap table rather than written here; empty when
/// the library surface binds none.
pub fn search_chord() -> String {
    chord_of(Surface::Library, Command::FocusSearch)
        .map(|chord| chord.to_string())
        .unwrap_or_default()
}

/// The view a sidebar key `view:<id>` names, if it names one.
pub fn view_of_key(key: &str) -> Option<Id> {
    key.strip_prefix("view:")?.parse().ok()
}

/// The deck a sidebar key `deck:<id>` names, if it names one.
pub fn deck_of_key(key: &str) -> Option<Id> {
    key.strip_prefix("deck:")?.parse().ok()
}

/// Map a sidebar row key onto the backend's typed [`Selection`].
pub fn selection_of_key(key: Option<&str>) -> Selection {
    match key {
        Some("inbox") => Selection::Inbox(Inbox::All),
        Some("inbox:due") => Selection::Inbox(Inbox::Due),
        Some("inbox:new") => Selection::Inbox(Inbox::New),
        Some(other) => deck_of_key(other).map_or(Selection::All, Selection::Deck),
        None => Selection::All,
    }
}

/// Format a backend [`Selection`] back into a sidebar row key.
pub fn key_of_selection(selection: Selection) -> String {
    match selection {
        Selection::Inbox(Inbox::All) | Selection::All => "all".to_owned(),
        Selection::Inbox(Inbox::Due) => "inbox:due".to_owned(),
        Selection::Inbox(Inbox::New) => "inbox:new".to_owned(),
        Selection::Deck(id) => format!("deck:{id}"),
    }
}

pub use typr_core::library::due_counts;
