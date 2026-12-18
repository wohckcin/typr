//! Tree: `nsh_base`'s tree, drawn in the app's rows. The base element owns folding, selection,
//! the keys and what a screen reader hears; this draws each row with the app's tokens.

use std::collections::HashMap;

use nsh_base::{TreeEntry, TreeItem as BaseItem, tree as base_tree};
use nsh_core::element::{ImageSrc, JsObject, Prop, Renderer};
use nsh_core::prelude::*;

use crate::ui::{
    glass,
    icons::{self, IconSize, Lucide},
    motion, tokens,
};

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
    /// Optional trailing badge label (such as a due count).
    #[prop(default)]
    pub badge: Option<SharedString>,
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

    /// Sets an optional trailing badge label for this item.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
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
    /// Drawn at the end of every row, after the badge, told the row's id (as `value`).
    #[prop(default)]
    pub trailing: Prop<Option<Renderer<TreeValueChange>>>,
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

#[derive(Clone, Default, PartialEq, Eq)]
struct RowMeta {
    icon: Option<SharedString>,
    badge: Option<SharedString>,
}

fn collect_meta(items: &[TreeItemData], into: &mut HashMap<SharedString, RowMeta>) {
    for item in items {
        let icon = item.icon.clone().filter(|g| !g.is_empty());
        let badge = item.badge.clone().filter(|b| !b.is_empty());
        if icon.is_some() || badge.is_some() {
            into.insert(item.value.clone(), RowMeta { icon, badge });
        }
        collect_meta(&item.children, into);
    }
}

/// A row: indent, chevron on a folder, icon, label, optional trailing badge; filled while selected.
fn row(
    entry: &TreeEntry,
    meta: RowMeta,
    has_folders: bool,
    value: Prop<Option<SharedString>>,
    expanded: Prop<Vec<SharedString>>,
    trailing: Prop<Option<Renderer<TreeValueChange>>>,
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
    let hover_sel = selected.clone();
    let active_sel = selected.clone();
    let text_sel = selected.clone();
    let mut content = view()
        .test_id(&format!("tree-row:{id}"))
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .pl(px(12.0 + 12.0 * entry.depth as f32))
        .pr_2()
        .py_1()
        .min_h(tokens::sidebar_row_height())
        .rounded_full()
        .style_with({
            let selected = selected.clone();
            move |s| {
                if !selected() {
                    return s
                        .glass_effect(nsh_core::GlassEffect::None)
                        .glass_tint_color(None)
                        .backdrop_filter_none()
                        .shadow_none()
                        .bg(AdaptiveColor::TRANSPARENT);
                }
                if glass::is_glass() {
                    s.glass_effect(nsh_core::GlassEffect::Regular.interactive())
                        .backdrop_blur(px(24.0))
                        .backdrop_saturate(1.6)
                        .bg(AdaptiveColor::TRANSPARENT)
                        .shadow_none()
                } else {
                    crate::ui::elevation::selected_pill(
                        s.glass_effect(nsh_core::GlassEffect::None)
                            .glass_tint_color(None)
                            .backdrop_filter_none()
                            .bg(tokens::sidebar_selected()),
                    )
                }
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if disabled {
                    tokens::row_fill(hover_sel())
                } else if hover_sel() {
                    if glass::is_glass() {
                        AdaptiveColor::TRANSPARENT
                    } else {
                        tokens::sidebar_selected()
                    }
                } else if glass::is_glass() {
                    tokens::glass_hover()
                } else {
                    tokens::sidebar_hover()
                }
            })
        })
        .active(move |style| {
            style.bg(move || {
                if disabled {
                    tokens::row_fill(active_sel())
                } else if glass::is_glass() {
                    tokens::glass_pressed()
                } else {
                    tokens::sidebar_selected()
                }
            })
        });
    if entry.folder {
        let open = move || expanded.with(|e| e.contains(&id));
        content = content.child(
            view()
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .text_color(tone)
                .child(dynamic(move || {
                    icons::icon(
                        if open() {
                            Lucide::ChevronDown
                        } else {
                            Lucide::ChevronRight
                        },
                        IconSize::Sm,
                    )
                })),
        );
    } else if has_folders {
        content = content.child(view().w(px(16.0)).h(px(16.0)).flex_shrink_0());
    }
    if let Some(glyph) = meta.icon {
        content = content.child(
            view()
                .flex_shrink_0()
                .text_color(tone)
                .child(icons::icon(ImageSrc::from(glyph), IconSize::Md)),
        );
    }
    content = content.child(
        text(entry.label.clone())
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_sm()
            .style_when(text_sel, |s| s.font_weight(FontWeight::MEDIUM))
            .text_color(tone),
    );
    if let Some(badge) = meta.badge {
        content = content.child(
            text(badge)
                .flex_shrink_0()
                .text_xs()
                .text_color(tokens::muted_foreground),
        );
    }
    if let Some(render) = trailing.get() {
        let change = TreeValueChange {
            value: Some(entry.id.clone()),
        };
        content = content.child(
            // No height of its own: a control drawn only on the selected row must not grow it.
            view()
                .flex_shrink_0()
                .h(px(0.0))
                .justify_center()
                .child(render.render(format!("trailing:{}", entry.id), change)),
        );
    }
    content.into_element()
}

/// Items that hold items, drawn as the app's rows over `nsh_base`'s tree.
#[component]
pub fn Tree(props: TreeProps, cx: Scope<TreeEvent>) -> impl IntoElement {
    let row_meta = computed(move || {
        let mut map = HashMap::default();
        props.items.with(|items| collect_meta(items, &mut map));
        map
    });
    let has_folders = computed(move || {
        props
            .items
            .with(|items| items.iter().any(|i| !i.children.is_empty()))
    });
    base_tree()
        .items(move || props.items.with(|items| base_items(items)))
        .expanded(move || Some(props.expanded.get()))
        .selected(move || props.value.get())
        .accessibility_label(move || props.accessibility_label.get())
        .flex_1()
        .item_class("focus-visible:outline-2 focus-visible:outline-ring rounded")
        .render_item(move |entry: &TreeEntry| {
            let meta = row_meta.with_untracked(|m| m.get(&entry.id).cloned().unwrap_or_default());
            let has_folders = has_folders.get_untracked();
            row(
                entry,
                meta,
                has_folders,
                props.value,
                props.expanded,
                props.trailing,
            )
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
