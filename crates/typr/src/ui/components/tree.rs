//! Tree: `nsh_base`'s tree, drawn in the app's rows. The base element owns folding, selection,
//! the keys and what a screen reader hears; this draws each row with the app's tokens.

use std::collections::HashMap;

use nsh_base::{TreeEntry, TreeItem as BaseItem, tree as base_tree};
use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

use crate::ui::{motion, tokens};

/// An item of a [`Tree`], with the items under it.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeItemData {
    /// Unique identifier for this item across the tree.
    pub value: SharedString,
    /// The row's words, and its name to a screen reader.
    pub label: SharedString,
    /// Nested child items: with any, the row folds.
    #[prop(default)]
    pub children: Vec<TreeItemData>,
    /// The row takes no press and reads as muted.
    #[prop(default)]
    pub disabled: bool,
    /// Optional Lucide icon name drawn before the label.
    #[prop(default)]
    pub icon: Option<SharedString>,
}

impl TreeItemData {
    /// A leaf item with `value` and `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Appends `children` under it.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItemData>) -> Self {
        self.children.extend(children);
        self
    }

    /// Sets whether this item is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an icon glyph name for this item.
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// The item the user selected.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeValueChange {
    /// Its value.
    pub value: Option<SharedString>,
}

/// The items open after the user folded or opened one.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeExpandedChange {
    /// Their values.
    pub expanded: Vec<SharedString>,
}

/// What a tree reports.
#[derive(Event)]
pub enum TreeEvent {
    /// Another item was selected.
    ValueChange(TreeValueChange),
    /// An item was folded or opened.
    ExpandedChange(TreeExpandedChange),
}

/// Props for [`Tree`]: the app owns which items are open and which one is selected.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeProps {
    /// The items at the top, each with the items under it.
    #[prop(default)]
    pub items: Prop<Vec<TreeItemData>>,
    /// The values of the open items.
    #[prop(default)]
    pub expanded: Prop<Vec<SharedString>>,
    /// The selected item's value.
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// What a screen reader calls the tree.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

fn base_items(items: &[TreeItemData]) -> Vec<BaseItem> {
    items
        .iter()
        .map(|item| {
            BaseItem::new(item.value.clone(), item.label.clone())
                .disabled(item.disabled)
                .children(base_items(&item.children))
        })
        .collect()
}

fn icons(items: &[TreeItemData], into: &mut HashMap<SharedString, SharedString>) {
    for item in items {
        if let Some(icon) = item.icon.clone().filter(|g| !g.is_empty()) {
            into.insert(item.value.clone(), icon);
        }
        icons(&item.children, into);
    }
}

/// A row: indent, chevron on a folder, icon, label; filled while selected.
fn row(
    entry: &TreeEntry,
    icon: Option<SharedString>,
    value: Prop<Option<SharedString>>,
    expanded: Prop<Vec<SharedString>>,
) -> AnyElement {
    let id = entry.id.clone();
    let disabled = entry.disabled;
    let selected = {
        let id = id.clone();
        move || value.with(|v| v.as_ref() == Some(&id))
    };
    let tone = if disabled {
        tokens::muted_foreground
    } else {
        tokens::foreground
    };
    let mut content = view()
        .test_id(&format!("tree-row:{id}"))
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .pl(px(8.0 + 12.0 * entry.depth as f32))
        .pr_2()
        .py_1()
        .rounded(tokens::radius)
        .bg({
            let selected = selected.clone();
            move || tokens::row_fill(selected())
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if disabled {
                    tokens::row_fill(selected())
                } else {
                    tokens::hover()
                }
            })
        });
    if entry.folder {
        let open = move || expanded.with(|e| e.contains(&id));
        content = content.child(
            view()
                .w(px(16.0))
                .h(px(16.0))
                .items_center()
                .justify_center()
                .text_color(tone)
                .child(dynamic(move || {
                    nsh_icon::icon(if open() {
                        Lucide::ChevronDown
                    } else {
                        Lucide::ChevronRight
                    })
                })),
        );
    }
    if let Some(glyph) = icon {
        content = content.child(view().text_color(tone).child(nsh_icon::icon(glyph)));
    }
    content
        .child(text(entry.label.clone()).text_sm().text_color(tone))
        .into_element()
}

/// Items that hold items, drawn as the app's rows over `nsh_base`'s tree.
#[component]
pub fn Tree(props: TreeProps, cx: Scope<TreeEvent>) -> impl IntoElement {
    let icons = computed(move || {
        let mut map = HashMap::default();
        props.items.with(|items| icons(items, &mut map));
        map
    });
    base_tree()
        .items(move || props.items.with(|items| base_items(items)))
        .expanded(move || Some(props.expanded.get()))
        .selected(move || props.value.get())
        .accessibility_label(move || props.accessibility_label.get())
        .flex_1()
        .item_class("focus-visible:outline-2 focus-visible:outline-ring rounded")
        .render_item(move |entry: &TreeEntry| {
            let icon = icons.with_untracked(|m| m.get(&entry.id).cloned());
            row(entry, icon, props.value, props.expanded)
        })
        .on_selected_change(move |id: &SharedString| {
            cx.emit(TreeEvent::ValueChange(TreeValueChange {
                value: Some(id.clone()),
            }));
        })
        .on_expanded_change(move |ids: &Vec<SharedString>| {
            cx.emit(TreeEvent::ExpandedChange(TreeExpandedChange {
                expanded: ids.clone(),
            }));
        })
}
