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
    /// The hovered item changed (`None` when the pointer leaves the active row).
    HoverChange(TreeValueChange),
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
    /// The item whose trailing control replaces its badge (for example while hovered or menu-open).
    #[prop(default)]
    pub active_trailing: Prop<Option<SharedString>>,
    /// Renders `trailing` as a right-aligned overlay that swaps in place of `badge` on hover,
    /// focus-within, or when listed in `active_trailing`.
    #[prop(default)]
    pub overlay_trailing: Prop<bool>,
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

/// The group a tree row's hover-revealed controls answer to.
const TREE_ROW: &str = "tree-row";

/// A row: indent, icon, label with hover-revealed chevron on folders, optional trailing badge/menu;
/// filled while selected.
fn row(
    entry: &TreeEntry,
    meta: RowMeta,
    props: &TreeProps,
    on_hover: impl Fn(Option<SharedString>) + Clone + 'static,
) -> AnyElement {
    let value = props.value;
    let expanded = props.expanded;
    let active_trailing = props.active_trailing;
    let overlay_trailing = props.overlay_trailing.get_untracked();
    let trailing = props.trailing;
    let id = entry.id.clone();
    let disabled = entry.disabled;
    let selected = {
        let id = id.clone();
        move || value.with(|v| v.as_ref() == Some(&id))
    };
    let is_active_trailing = {
        let id = id.clone();
        move || active_trailing.with(|a| a.as_ref() == Some(&id))
    };
    let tone = if disabled {
        tokens::muted_foreground
    } else {
        tokens::foreground
    };
    let hover_sel = selected.clone();
    let active_sel = selected.clone();
    let text_sel = selected.clone();
    let enter_id = id.clone();
    let leave_id = id.clone();
    let on_enter = on_hover.clone();
    let on_leave = on_hover;
    let mut content = glass::apply_selected_pill(
        view()
            .test_id(&format!("tree-row:{id}"))
            .group_named(TREE_ROW)
            .relative()
            .flex_row()
            .items_center()
            .gap_2()
            .w_full()
            .pl(px(12.0 + 12.0 * entry.depth as f32))
            .pr_3()
            .py_1()
            .min_h(tokens::sidebar_row_height())
            .rounded_full()
            .on_mouse_enter(move |_: &MouseEvent| on_enter(Some(enter_id.clone())))
            .on_mouse_leave(move |_: &MouseEvent| {
                // Signal leaving this row; `Tree` ignores stale leaves after entering another row.
                let _ = &leave_id;
                on_leave(None);
            }),
        selected.clone(),
    )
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
    if let Some(glyph) = meta.icon {
        content = content.child(
            view()
                .flex_shrink_0()
                .text_color(tone)
                .child(icons::icon(ImageSrc::from(glyph), IconSize::Md)),
        );
    }
    let mut title_slot = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            text(entry.label.clone())
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .truncate()
                .text_sm()
                .style_when(text_sel, |s| s.font_weight(FontWeight::MEDIUM))
                .text_color(tone),
        );
    if entry.folder {
        let open_id = id.clone();
        let open = move || expanded.with(|e| e.contains(&open_id));
        let chevron_id = format!("tree-chevron:{id}");
        let chevron_box = view()
            .test_id(&chevron_id)
            .flex_shrink_0()
            .text_color(tokens::muted_foreground)
            .opacity(0.0)
            .group_hover_named(TREE_ROW, |s| s.opacity(1.0))
            .group_focus_within_named(TREE_ROW, |s| s.opacity(1.0))
            .child(dynamic(move || {
                icons::icon(
                    if open() {
                        Lucide::ChevronDown
                    } else {
                        Lucide::ChevronRight
                    },
                    IconSize::Sm,
                )
            }));
        let chevron_box = if reduce_motion() {
            chevron_box
        } else {
            chevron_box.transition_opacity().duration(motion::INSTANT)
        };
        title_slot = title_slot.child(chevron_box);
    }
    let has_badge = meta.badge.is_some();
    if overlay_trailing && !has_badge {
        let active_pad = is_active_trailing.clone();
        title_slot = title_slot.style_with(move |s| {
            if active_pad() { s.pr(px(24.0)) } else { s }
        });
    }
    content = content.child(title_slot);
    let trailing_renderer = trailing.get();
    if let Some(badge) = meta.badge {
        let active_badge = is_active_trailing.clone();
        content = content.child(
            view()
                .flex_shrink_0()
                .style_with(move |s| {
                    if overlay_trailing && active_badge() {
                        s.opacity(0.0)
                    } else {
                        s.opacity(1.0)
                    }
                })
                .group_focus_within_named(TREE_ROW, move |s| {
                    if overlay_trailing { s.opacity(0.0) } else { s }
                })
                .child(
                    text(badge)
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(tokens::muted_foreground),
                ),
        );
    }
    if let Some(render) = trailing_renderer {
        let entry_id = entry.id.clone();
        let change = TreeValueChange {
            value: Some(entry_id.clone()),
        };
        if overlay_trailing {
            let active_trail = is_active_trailing;
            content = content.child(
                view()
                    .absolute()
                    .right(px(7.0))
                    .top_0()
                    .bottom_0()
                    .items_center()
                    .justify_center()
                    .style_with(move |s| {
                        if active_trail() {
                            s.opacity(1.0)
                        } else {
                            s.opacity(0.0)
                        }
                    })
                    .group_focus_within_named(TREE_ROW, |s| s.opacity(1.0))
                    .child(render.render(format!("trailing:{entry_id}"), change)),
            );
        } else {
            content = content.child(
                view()
                    .flex_shrink_0()
                    .child(render.render(format!("trailing:{entry_id}"), change)),
            );
        }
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
    let hovered = signal(None::<SharedString>);
    let row_props = props.clone();
    base_tree()
        .items(move || props.items.with(|items| base_items(items)))
        .expanded(move || Some(props.expanded.get()))
        .selected(move || props.value.get())
        .accessibility_label(move || props.accessibility_label.get())
        .flex_1()
        .item_class("focus-visible:outline-2 focus-visible:outline-ring rounded-full")
        .render_item(move |entry: &TreeEntry| {
            let meta = row_meta.with_untracked(|m| m.get(&entry.id).cloned().unwrap_or_default());
            let leave_id = entry.id.clone();
            row(
                entry,
                meta,
                &row_props,
                move |next| match next {
                    Some(id) => {
                        hovered.set(Some(id.clone()));
                        cx.emit(TreeEvent::HoverChange(TreeValueChange { value: Some(id) }));
                    }
                    None => {
                        if hovered.with_untracked(|h| h.as_ref() == Some(&leave_id)) {
                            hovered.set(None);
                            cx.emit(TreeEvent::HoverChange(TreeValueChange { value: None }));
                        }
                    }
                },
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
