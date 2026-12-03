//! A hierarchical tree of expandable, selectable, and optionally checkable items, aligned with
//! `ui-sdk`'s `Tree`, `TreeItem`, `TreeGroup`, `TreeItemLabel`, `TreeItemIndicator`,
//! `TreeItemCheckbox`, and `createTreeController` (`TreeApi`).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use nsh_core::element::{
    JsHost, JsIn, JsKind, JsObject, JsOwned, Prop, PropEnum, PropError, Renderer, TsTypes,
    layout_rtl,
};
use nsh_core::keymap::{Modifiers, When};
use nsh_core::prelude::*;
use nsh_core::time::{Instant, now};
use nsh_core::{AccessibilityCurrent, AccessibilityState, Checked};
use nsh_icon_lucide::Lucide;

use super::{motion, tokens};

/// Default announcement read by screen readers once an item stays pending past
/// [`PENDING_ANNOUNCE_DELAY`].
pub const DEFAULT_PENDING_ANNOUNCEMENT: &str = "Loading";

/// How long an item must stay pending before screen readers announce [`TreeProps::pending_announcement`].
pub const PENDING_ANNOUNCE_DELAY: Duration = Duration::from_secs(1);

const TYPEAHEAD_RESET: Duration = Duration::from_millis(1000);
const IN_VIEW: Percentage = Percentage(0.995);

/// How many items can be selected at once, matching `TreeMode` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeMode {
    /// Items cannot be selected (e.g. a navigation or action tree). Checkboxes may still be used.
    None,
    /// At most one item is selected at a time.
    #[default]
    Single,
    /// Multiple items can be selected at a time.
    Multiple,
}

/// Whether moving keyboard focus automatically changes selection in [`TreeMode::Single`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeActivation {
    /// Arrow keys only move highlight/focus; Enter, Space, or pressing selects.
    #[default]
    Manual,
    /// Arrow keys and typeahead immediately select the focused item when `mode == Single`.
    Automatic,
}

/// Which items [`TreeProps::checked`] and [`TreeCheckedChange::checked`] report when `checkable`,
/// matching `TreeCheckStrategy` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeCheckStrategy {
    /// Reports only checked leaf keys. A branch reads checked when all its leaves are checked.
    #[default]
    Leaf,
    /// Reports the outermost fully checked keys so a checked branch stands for its whole subtree.
    Trunk,
    /// Reports every fully checked key, both branches and leaves.
    Branch,
    /// Treats each item independently with no parent/child cascading and no indeterminate state.
    Independent,
}

/// Tri-state checkbox status for an item, matching `TreeCheckedState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeCheckedState {
    /// Not checked.
    #[default]
    Unchecked,
    /// Fully checked.
    Checked,
    /// Partially checked (some, not all, descendant leaves are checked).
    Indeterminate,
}

impl TreeCheckedState {
    /// Converts to [`Checked`] for platform accessibility state.
    pub fn to_checked(self) -> Checked {
        match self {
            Self::Unchecked => Checked::False,
            Self::Checked => Checked::True,
            Self::Indeterminate => Checked::Mixed,
        }
    }
}

/// Why expanded branches changed, matching `TreeExpandedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeExpandedChangeReason {
    /// A branch row was pressed or activated with Enter.
    #[default]
    ItemPress,
    /// A branch's disclosure indicator was pressed.
    TriggerPress,
    /// Keyboard arrow keys or `*` (`shift+8`) expanded/collapsed.
    ListNavigation,
    /// Changed via [`TreeApi`] or `current` auto-reveal.
    Imperative,
}

/// Why the tree's selection changed, matching `TreeValueChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeValueChangeReason {
    /// An item was pressed, or selected with Enter/Space.
    #[default]
    ItemPress,
    /// Keyboard navigation or typeahead updated selection (or `Automatic` activation).
    ListNavigation,
    /// Changed via [`TreeApi`].
    Imperative,
}

/// Why checked items changed, matching `TreeCheckedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TreeCheckedChangeReason {
    /// A checkbox or Space key toggled a checked state.
    #[default]
    ItemPress,
    /// Changed via [`TreeApi`].
    Imperative,
}

/// Controlled or uncontrolled selection value for [`Tree`] (JS: `string | string[] | null`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TreeValue {
    /// Uncontrolled: [`Tree`] manages its own selection starting from `default_value`.
    #[default]
    Uncontrolled,
    /// Controlled single selection (`None` clears selection).
    Single(Option<SharedString>),
    /// Controlled multiple selection.
    Multiple(Vec<SharedString>),
}

impl TreeValue {
    fn to_keys(&self) -> Vec<SharedString> {
        match self {
            Self::Uncontrolled => Vec::new(),
            Self::Single(None) => Vec::new(),
            Self::Single(Some(value)) => vec![value.clone()],
            Self::Multiple(values) => values.clone(),
        }
    }
}

impl From<Option<SharedString>> for TreeValue {
    fn from(value: Option<SharedString>) -> Self {
        Self::Single(value)
    }
}

impl From<SharedString> for TreeValue {
    fn from(value: SharedString) -> Self {
        Self::Single(Some(value))
    }
}

impl From<&'static str> for TreeValue {
    fn from(value: &'static str) -> Self {
        Self::Single(Some(value.into()))
    }
}

impl From<String> for TreeValue {
    fn from(value: String) -> Self {
        Self::Single(Some(value.into()))
    }
}

impl From<Vec<SharedString>> for TreeValue {
    fn from(values: Vec<SharedString>) -> Self {
        Self::Multiple(values)
    }
}

impl JsValue for TreeValue {
    fn ts_type(_types: &mut TsTypes) -> String {
        "string | string[] | null".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        match value.kind() {
            JsKind::Undefined => Ok(Self::Uncontrolled),
            JsKind::Null => Ok(Self::Single(None)),
            _ if value.array_len()?.is_some() => {
                Vec::<SharedString>::from_js(value).map(Self::Multiple)
            }
            _ => value
                .as_string()
                .map(|s| Self::Single(Some(s.into())))
                .ok_or_else(|| value.expected("a string, array of strings, or null")),
        }
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        match self {
            Self::Uncontrolled => Ok(JsOwned::new(host, host.undefined())),
            Self::Single(value) => value.to_js(host),
            Self::Multiple(values) => values.to_js(host),
        }
    }
}

/// Data item for a data-driven [`Tree`], matching `TreeItemData` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeItemData {
    /// Unique identifier for this item across the tree.
    pub value: SharedString,
    /// Text displayed in the default row and matched by typeahead.
    pub label: SharedString,
    /// Nested child items.
    #[prop(default)]
    pub children: Vec<TreeItemData>,
    /// Marks the item as a branch even when `children` is currently empty (e.g. lazy loading).
    #[prop(default)]
    pub branch: bool,
    /// Prevents selection, checking, expansion, and action activation.
    #[prop(default)]
    pub disabled: bool,
    /// Optional Lucide icon name rendered before the label in default rows.
    #[prop(default)]
    pub icon: Option<SharedString>,
}

impl TreeItemData {
    /// Creates a leaf item with `value` and `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Appends a child item and marks this item as a branch.
    pub fn child(mut self, child: TreeItemData) -> Self {
        self.children.push(child);
        self.branch = true;
        self
    }

    /// Appends multiple child items and marks this item as a branch when non-empty.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItemData>) -> Self {
        self.children.extend(children);
        if !self.children.is_empty() {
            self.branch = true;
        }
        self
    }

    /// Explicitly sets whether this item is a branch.
    pub fn branch(mut self, branch: bool) -> Self {
        self.branch = branch;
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

    /// Returns `true` if this item has children or was marked as a branch.
    pub fn is_branch(&self) -> bool {
        self.branch || !self.children.is_empty()
    }
}

/// One node of a [`TreeCollection`], matching `TreeCollectionNode` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeCollectionNode {
    /// Unique node key.
    pub key: SharedString,
    /// Parent node key, or `None` at the top level.
    pub parent: Option<SharedString>,
    /// Whether this node is a branch even if no child nodes are currently listed.
    pub branch: bool,
}

impl TreeCollectionNode {
    /// Constructs a [`TreeCollectionNode`].
    pub fn new(key: impl Into<SharedString>, parent: Option<SharedString>, branch: bool) -> Self {
        Self {
            key: key.into(),
            parent,
            branch,
        }
    }
}

/// 1-based sibling position matching `TreeCollection::position` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreePosition {
    /// 1-based index among siblings (`0` when absent).
    pub index: usize,
    /// Total number of siblings (`0` when absent).
    pub size: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CollectionEntry {
    parent: Option<SharedString>,
    children: Vec<SharedString>,
    branch: bool,
    index: usize,
}

/// Pure structural lookup table for a tree, matching `createTreeCollection` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeCollection {
    roots: Vec<SharedString>,
    entries: HashMap<SharedString, CollectionEntry>,
}

/// Builds a [`TreeCollection`] from nodes in parent-before-child order.
pub fn create_tree_collection(
    nodes: impl IntoIterator<Item = TreeCollectionNode>,
) -> TreeCollection {
    let mut order: Vec<SharedString> = Vec::new();
    let mut entries: HashMap<SharedString, CollectionEntry> = HashMap::new();
    for node in nodes {
        if entries.contains_key(&node.key) {
            continue;
        }
        order.push(node.key.clone());
        entries.insert(
            node.key,
            CollectionEntry {
                parent: node.parent,
                children: Vec::new(),
                branch: node.branch,
                index: 0,
            },
        );
    }

    let mut roots: Vec<SharedString> = Vec::new();
    for key in &order {
        let raw_parent = entries.get(key).and_then(|e| e.parent.clone());
        let resolved_parent = raw_parent.filter(|p| p != key && entries.contains_key(p.as_str()));
        if let Some(entry) = entries.get_mut(key) {
            entry.parent = resolved_parent.clone();
        }
        let pos = if let Some(parent_key) = resolved_parent {
            let parent_entry = entries.get_mut(&parent_key).expect("checked parent exists");
            parent_entry.children.push(key.clone());
            parent_entry.children.len()
        } else {
            roots.push(key.clone());
            roots.len()
        };
        if let Some(entry) = entries.get_mut(key) {
            entry.index = pos;
        }
    }

    TreeCollection { roots, entries }
}

impl TreeCollection {
    /// Number of nodes in the collection.
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if `key` exists in the collection.
    pub fn has(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Returns the parent key of `key`, or `None` for top-level or missing keys.
    pub fn parent(&self, key: &str) -> Option<&SharedString> {
        self.entries
            .get(key)
            .and_then(|entry| entry.parent.as_ref())
    }

    /// Returns the direct child keys of `key`, or top-level keys when `key` is `None`.
    pub fn children(&self, key: Option<&str>) -> &[SharedString] {
        match key {
            None => &self.roots,
            Some(k) => self
                .entries
                .get(k)
                .map_or(&[], |entry| entry.children.as_slice()),
        }
    }

    /// Returns `true` if `key` has children or was marked as a branch.
    pub fn is_branch(&self, key: &str) -> bool {
        self.entries
            .get(key)
            .is_some_and(|entry| entry.branch || !entry.children.is_empty())
    }

    /// Returns the 1-based depth of `key` (`1` for top-level items).
    pub fn level(&self, key: &str) -> usize {
        self.ancestors(key).len() + 1
    }

    /// Returns the 1-based position of `key` among its siblings (`{ index: 0, size: 0 }` if absent).
    pub fn position(&self, key: &str) -> TreePosition {
        let Some(entry) = self.entries.get(key) else {
            return TreePosition::default();
        };
        let size = self.children(entry.parent.as_deref()).len();
        TreePosition {
            index: entry.index,
            size,
        }
    }

    /// Returns ancestor keys from outermost root down to immediate parent.
    pub fn ancestors(&self, key: &str) -> Vec<SharedString> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(key);
        let mut cursor = self.parent(key);
        while let Some(up) = cursor {
            if !seen.insert(up.as_str()) {
                break;
            }
            found.push(up.clone());
            cursor = self.parent(up.as_str());
        }
        found.reverse();
        found
    }

    fn walk<'a>(
        &'a self,
        parent: Option<&str>,
        enter: &impl Fn(&str) -> bool,
        seen: &mut HashSet<&'a str>,
        into: &mut Vec<SharedString>,
    ) {
        for child in self.children(parent) {
            if !seen.insert(child.as_str()) {
                continue;
            }
            into.push(child.clone());
            if enter(child.as_str()) {
                self.walk(Some(child.as_str()), enter, seen, into);
            }
        }
    }

    /// Returns all descendant keys under `key` in depth-first pre-order.
    pub fn descendants(&self, key: &str) -> Vec<SharedString> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(key);
        self.walk(Some(key), &|_| true, &mut seen, &mut out);
        out
    }

    /// Returns all keys in depth-first pre-order.
    pub fn keys(&self) -> Vec<SharedString> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(None, &|_| true, &mut seen, &mut out);
        out
    }

    /// Returns visible keys in display order when branches in `expanded` are open.
    pub fn visible(&self, expanded: &[SharedString]) -> Vec<SharedString> {
        let open: HashSet<&str> = expanded.iter().map(SharedString::as_str).collect();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(None, &|k| open.contains(k), &mut seen, &mut out);
        out
    }
}

/// Converts nested [`TreeItemData`] into flat [`TreeCollectionNode`] records, parents before children.
pub fn tree_data_nodes(items: &[TreeItemData]) -> Vec<TreeCollectionNode> {
    fn push(
        items: &[TreeItemData],
        parent: Option<&SharedString>,
        into: &mut Vec<TreeCollectionNode>,
    ) {
        for item in items {
            into.push(TreeCollectionNode::new(
                item.value.clone(),
                parent.cloned(),
                item.is_branch(),
            ));
            if !item.children.is_empty() {
                push(&item.children, Some(&item.value), into);
            }
        }
    }
    let mut nodes = Vec::new();
    push(items, None, &mut nodes);
    nodes
}

/// Builds hierarchical [`TreeItemData`] from slash-separated paths, folders before files.
///
/// A trailing `/` marks an empty folder (`branch: true`).
pub fn tree_from_paths(paths: &[SharedString]) -> Vec<TreeItemData> {
    fn ensure_folder<'a>(
        into: &'a mut Vec<TreeItemData>,
        prefix: &str,
        segment: &str,
    ) -> &'a mut Vec<TreeItemData> {
        let idx = if let Some(pos) = into.iter().position(|item| item.value.as_str() == prefix) {
            into[pos].branch = true;
            pos
        } else {
            into.push(TreeItemData::new(prefix.to_owned(), segment.to_owned()).branch(true));
            into.len() - 1
        };
        &mut into[idx].children
    }

    fn folders_first(items: Vec<TreeItemData>) -> Vec<TreeItemData> {
        let mut folders = Vec::new();
        let mut files = Vec::new();
        for mut item in items {
            if item.is_branch() {
                item.children = folders_first(item.children);
                folders.push(item);
            } else {
                files.push(item);
            }
        }
        folders.extend(files);
        folders
    }

    let mut top: Vec<TreeItemData> = Vec::new();
    for path in paths {
        let raw = path.as_str();
        if raw.is_empty() {
            continue;
        }
        let is_folder = raw.ends_with('/');
        let segments: Vec<&str> = raw.split('/').filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            continue;
        }
        let mut into = &mut top;
        let mut prefix = String::new();
        for (idx, segment) in segments.iter().enumerate() {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            if idx + 1 < segments.len() || is_folder {
                into = ensure_folder(into, &prefix, segment);
            } else if !into.iter().any(|item| item.value.as_str() == prefix) {
                into.push(TreeItemData::new(prefix.clone(), (*segment).to_owned()));
            }
        }
    }

    folders_first(top)
}

/// One visible row produced by [`visible_tree_rows`], matching `TreeRow` in `ui-sdk`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeRow {
    /// Original item data.
    pub item: TreeItemData,
    /// Parent value, or `None` for top-level rows.
    pub parent: Option<SharedString>,
    /// 1-based nesting depth.
    pub level: usize,
    /// 0-based visible row index.
    pub index: usize,
}

/// Returns the flat list of visible rows in display order when `expanded` branches are open.
pub fn visible_tree_rows(items: &[TreeItemData], expanded: &[SharedString]) -> Vec<TreeRow> {
    fn walk(
        list: &[TreeItemData],
        parent: Option<&SharedString>,
        level: usize,
        open: &HashSet<&str>,
        into: &mut Vec<TreeRow>,
    ) {
        for item in list {
            let index = into.len();
            let expanded_here = item.is_branch() && open.contains(item.value.as_str());
            into.push(TreeRow {
                item: item.clone(),
                parent: parent.cloned(),
                level,
                index,
            });
            if expanded_here && !item.children.is_empty() {
                walk(&item.children, Some(&item.value), level + 1, open, into);
            }
        }
    }

    let open: HashSet<&str> = expanded.iter().map(SharedString::as_str).collect();
    let mut rows = Vec::new();
    walk(items, None, 1, &open, &mut rows);
    rows
}

fn is_collection_leaf(tree: &TreeCollection, key: &str) -> bool {
    tree.children(Some(key)).is_empty()
}

fn checked_leaves(tree: &TreeCollection, value: &[SharedString]) -> HashSet<SharedString> {
    let mut leaves = HashSet::new();
    for key in value {
        if !tree.has(key.as_str()) {
            continue;
        }
        if is_collection_leaf(tree, key.as_str()) {
            leaves.insert(key.clone());
        } else {
            for below in tree.descendants(key.as_str()) {
                if is_collection_leaf(tree, below.as_str()) {
                    leaves.insert(below);
                }
            }
        }
    }
    leaves
}

/// Computes every item's tri-state [`TreeCheckedState`] from `checked` and `strategy`, matching
/// `treeCheckedStates` in `ui-sdk`.
pub fn tree_checked_states(
    tree: &TreeCollection,
    checked: &[SharedString],
    strategy: TreeCheckStrategy,
) -> HashMap<SharedString, TreeCheckedState> {
    let mut states = HashMap::new();
    if strategy == TreeCheckStrategy::Independent {
        for key in checked {
            states.insert(key.clone(), TreeCheckedState::Checked);
        }
        return states;
    }

    let leaves = checked_leaves(tree, checked);
    fn count(
        tree: &TreeCollection,
        key: &SharedString,
        leaves: &HashSet<SharedString>,
        states: &mut HashMap<SharedString, TreeCheckedState>,
    ) -> (usize, usize) {
        if is_collection_leaf(tree, key.as_str()) {
            let is_checked = leaves.contains(key);
            if is_checked {
                states.insert(key.clone(), TreeCheckedState::Checked);
            }
            return (1, usize::from(is_checked));
        }
        let mut total = 0;
        let mut checked_count = 0;
        for child in tree.children(Some(key.as_str())) {
            let (child_total, child_checked) = count(tree, child, leaves, states);
            total += child_total;
            checked_count += child_checked;
        }
        if checked_count > 0 {
            let state = if checked_count == total {
                TreeCheckedState::Checked
            } else {
                TreeCheckedState::Indeterminate
            };
            states.insert(key.clone(), state);
        }
        (total, checked_count)
    }

    for root in tree.children(None) {
        count(tree, root, &leaves, &mut states);
    }
    states
}

/// Returns the updated `checked` list after toggling `key` according to `strategy`, matching
/// `toggleTreeChecked` in `ui-sdk`.
pub fn toggle_tree_checked(
    tree: &TreeCollection,
    checked: &[SharedString],
    key: &str,
    strategy: TreeCheckStrategy,
    checkable: impl Fn(&str) -> bool,
) -> Vec<SharedString> {
    if !checkable(key) {
        return checked.to_vec();
    }
    if strategy == TreeCheckStrategy::Independent {
        if checked.iter().any(|existing| existing.as_str() == key) {
            return checked
                .iter()
                .filter(|existing| existing.as_str() != key)
                .cloned()
                .collect();
        }
        let mut next = checked.to_vec();
        next.push(SharedString::from(key.to_owned()));
        return next;
    }

    let mut leaves = checked_leaves(tree, checked);
    let below: Vec<SharedString> = if is_collection_leaf(tree, key) {
        vec![SharedString::from(key.to_owned())]
    } else {
        tree.descendants(key)
            .into_iter()
            .filter(|node| is_collection_leaf(tree, node.as_str()))
            .collect()
    };
    let depth = tree.ancestors(key).len() + 1;
    let affected: Vec<SharedString> = below
        .into_iter()
        .filter(|leaf| {
            checkable(leaf.as_str())
                && tree
                    .ancestors(leaf.as_str())
                    .into_iter()
                    .skip(depth)
                    .all(|ancestor| checkable(ancestor.as_str()))
        })
        .collect();

    let should_check = !affected.iter().all(|leaf| leaves.contains(leaf));
    for leaf in affected {
        if should_check {
            leaves.insert(leaf);
        } else {
            leaves.remove(&leaf);
        }
    }

    let leaf_vec: Vec<SharedString> = leaves.iter().cloned().collect();
    let states = tree_checked_states(tree, &leaf_vec, TreeCheckStrategy::Leaf);
    let keys = tree.keys();
    match strategy {
        TreeCheckStrategy::Leaf => keys.into_iter().filter(|k| leaves.contains(k)).collect(),
        TreeCheckStrategy::Branch => keys
            .into_iter()
            .filter(|k| states.get(k) == Some(&TreeCheckedState::Checked))
            .collect(),
        TreeCheckStrategy::Trunk => keys
            .into_iter()
            .filter(|k| {
                if states.get(k) != Some(&TreeCheckedState::Checked) {
                    return false;
                }
                tree.parent(k.as_str())
                    .is_none_or(|p| states.get(p) != Some(&TreeCheckedState::Checked))
            })
            .collect(),
        TreeCheckStrategy::Independent => unreachable!(),
    }
}

/// A row's label with its due count appended when non-zero.
pub fn label_with_due(name: &str, due: usize) -> SharedString {
    match due {
        0 => SharedString::from(name.to_owned()),
        count => SharedString::from(format!("{name} {count}")),
    }
}

/// Root tree state matching `TreeState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeState {
    /// Selection mode.
    pub mode: TreeMode,
    /// Whether tri-state checkboxes are enabled.
    pub checkable: bool,
    /// Whether the entire tree is disabled.
    pub disabled: bool,
}

/// Item state passed to [`TreeProps::render_item`] and [`TreeItemProps::render`], matching
/// `TreeItemState` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeItemState {
    /// Unique item value.
    pub value: SharedString,
    /// Display label.
    pub label: SharedString,
    /// Whether this branch is currently expanded.
    pub expanded: bool,
    /// Whether this item is selected.
    pub selected: bool,
    /// Checkbox state (`Unchecked` when not `checkable`).
    pub checked: TreeCheckedState,
    /// Whether this item is disabled.
    pub disabled: bool,
    /// Whether this item is a branch.
    pub branch: bool,
    /// 1-based depth (`1` at top level).
    pub level: u32,
    /// Whether this item matches [`TreeProps::current`].
    pub current: bool,
    /// Whether this branch's children are currently loading.
    pub loading: bool,
    /// Whether loading this branch's children failed.
    pub failed: bool,
    /// Whether an async action on this item is still running.
    pub pending: bool,
    /// Whether the keyboard cursor is currently on this item while the tree holds focus.
    pub focused: bool,
    /// Optional icon glyph name for this item.
    pub icon: Option<SharedString>,
}

/// Group state matching `TreeGroupState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeGroupState {
    /// Whether its enclosing branch is expanded.
    pub expanded: bool,
    /// 1-based depth of the items inside this group.
    pub level: u32,
}

/// Payload for [`TreeEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeValueChange {
    /// Primary selected value (`values.first().cloned()`), or `None` when empty.
    pub value: Option<SharedString>,
    /// All selected values in selection order.
    pub values: Vec<SharedString>,
    /// Why selection changed.
    pub reason: TreeValueChangeReason,
}

/// Payload for [`TreeEvent::ExpandedChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeExpandedChange {
    /// Updated expanded branch values.
    pub expanded: Vec<SharedString>,
    /// Why expanded branches changed.
    pub reason: TreeExpandedChangeReason,
}

/// Payload for [`TreeEvent::CheckedChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeCheckedChange {
    /// Updated checked values according to [`TreeProps::check_strategy`].
    pub checked: Vec<SharedString>,
    /// Why checked items changed.
    pub reason: TreeCheckedChangeReason,
}

/// Payload for [`TreeEvent::Action`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeAction {
    /// The item activated by a press or Enter key.
    pub value: SharedString,
}

/// Payload for [`TreeEvent::Highlight`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TreeHighlight {
    /// The item that received keyboard/reveal focus.
    pub value: SharedString,
    /// 0-based index among currently visible focusable items.
    pub index: usize,
}

/// What [`Tree`] reports.
#[derive(Event)]
pub enum TreeEvent {
    /// Selected item(s) changed.
    ValueChange(TreeValueChange),
    /// Expanded branch set changed.
    ExpandedChange(TreeExpandedChange),
    /// Checked item list changed.
    CheckedChange(TreeCheckedChange),
    /// An enabled non-pending item was activated (pressed or Enter).
    Action(TreeAction),
    /// Keyboard navigation or [`TreeApi::reveal`] highlighted an item.
    Highlight(TreeHighlight),
}

type SetOpenFn = Rc<dyn Fn(&str, bool, TreeExpandedChangeReason) -> bool>;
type FocusTargetFn = Rc<dyn Fn(Option<&str>)>;

/// Imperative controller handle for [`Tree`], matching `createTreeController()` in `ui-sdk`.
pub struct TreeApi {
    get_expanded: Rc<dyn Fn() -> Vec<String>>,
    set_expanded: Rc<dyn Fn(Vec<SharedString>, TreeExpandedChangeReason) -> bool>,
    set_open: SetOpenFn,
    expand_all: Rc<dyn Fn() -> bool>,
    get_value: Rc<dyn Fn() -> Vec<SharedString>>,
    set_values: Rc<dyn Fn(Vec<SharedString>, TreeValueChangeReason) -> bool>,
    get_checked: Rc<dyn Fn() -> Vec<SharedString>>,
    set_checked: Rc<dyn Fn(Vec<SharedString>, TreeCheckedChangeReason) -> bool>,
    checked_state: Rc<dyn Fn(&str) -> TreeCheckedState>,
    reveal: Rc<dyn Fn(&str)>,
    focus: FocusTargetFn,
}

#[methods]
impl TreeApi {
    /// Returns the values of all currently expanded branches.
    pub fn expanded(&self) -> Vec<String> {
        (self.get_expanded)()
    }

    /// Replaces the expanded branch set using [`TreeExpandedChangeReason::Imperative`].
    pub fn set_expanded(&self, expanded: Vec<String>) -> bool {
        let next = expanded.into_iter().map(SharedString::from).collect();
        (self.set_expanded)(next, TreeExpandedChangeReason::Imperative)
    }

    /// Returns `true` if `value` is currently expanded.
    pub fn is_expanded(&self, value: String) -> bool {
        (self.get_expanded)().iter().any(|v| v == &value)
    }

    /// Expands `value` using [`TreeExpandedChangeReason::Imperative`].
    pub fn expand(&self, value: String) -> bool {
        (self.set_open)(&value, true, TreeExpandedChangeReason::Imperative)
    }

    /// Collapses `value` using [`TreeExpandedChangeReason::Imperative`].
    pub fn collapse(&self, value: String) -> bool {
        (self.set_open)(&value, false, TreeExpandedChangeReason::Imperative)
    }

    /// Toggles `value` between expanded and collapsed using [`TreeExpandedChangeReason::Imperative`].
    pub fn toggle(&self, value: String) -> bool {
        let next = !self.is_expanded(value.clone());
        (self.set_open)(&value, next, TreeExpandedChangeReason::Imperative)
    }

    /// Expands every known branch using [`TreeExpandedChangeReason::Imperative`].
    pub fn expand_all(&self) -> bool {
        (self.expand_all)()
    }

    /// Collapses every branch using [`TreeExpandedChangeReason::Imperative`].
    pub fn collapse_all(&self) -> bool {
        (self.set_expanded)(Vec::new(), TreeExpandedChangeReason::Imperative)
    }

    /// Returns the primary selected value, or `None` if nothing is selected.
    pub fn value(&self) -> Option<String> {
        (self.get_value)().into_iter().next().map(|v| v.to_string())
    }

    /// Returns all selected values.
    pub fn values(&self) -> Vec<String> {
        (self.get_value)()
            .into_iter()
            .map(|v| v.to_string())
            .collect()
    }

    /// Sets single selection (or clears with `None`) using [`TreeValueChangeReason::Imperative`].
    pub fn set_value(&self, value: Option<String>) -> bool {
        let next = value.into_iter().map(SharedString::from).collect();
        (self.set_values)(next, TreeValueChangeReason::Imperative)
    }

    /// Sets selected values using [`TreeValueChangeReason::Imperative`].
    pub fn set_values(&self, values: Vec<String>) -> bool {
        let next = values.into_iter().map(SharedString::from).collect();
        (self.set_values)(next, TreeValueChangeReason::Imperative)
    }

    /// Returns checked item keys according to `check_strategy`.
    pub fn checked(&self) -> Vec<String> {
        (self.get_checked)()
            .into_iter()
            .map(|v| v.to_string())
            .collect()
    }

    /// Sets checked item keys using [`TreeCheckedChangeReason::Imperative`].
    pub fn set_checked(&self, checked: Vec<String>) -> bool {
        let next = checked.into_iter().map(SharedString::from).collect();
        (self.set_checked)(next, TreeCheckedChangeReason::Imperative)
    }

    /// Returns the resolved tri-state [`TreeCheckedState`] for `value`.
    pub fn checked_state(&self, value: String) -> TreeCheckedState {
        (self.checked_state)(&value)
    }

    /// Expands any collapsed ancestors of `value`, scrolls it into view when virtualized, highlights
    /// it, and focuses the tree.
    pub fn reveal(&self, value: String) {
        (self.reveal)(&value);
    }

    /// Focuses the tree and optionally moves the keyboard cursor to `value`.
    pub fn focus(&self, value: Option<String>) {
        (self.focus)(value.as_deref());
    }
}

struct RegisteredItem {
    id: u64,
    value: SharedString,
    parent: Option<SharedString>,
    label: Memo<SharedString>,
    branch: Memo<bool>,
    disabled: Memo<bool>,
    icon: Memo<Option<SharedString>>,
}

#[derive(Clone)]
struct TreeContext {
    collection: Memo<TreeCollection>,
    active_expanded: Memo<Vec<SharedString>>,
    active_value: Memo<Vec<SharedString>>,
    checked_states: Memo<HashMap<SharedString, TreeCheckedState>>,
    mode: Prop<TreeMode>,
    checkable: Prop<bool>,
    keep_mounted: Prop<bool>,
    current: Prop<Option<SharedString>>,
    loading: Prop<Vec<SharedString>>,
    failed: Prop<Vec<SharedString>>,
    pending: Prop<Vec<SharedString>>,
    tree_disabled: Prop<bool>,
    focused: Signal<bool>,
    cursor: Signal<Option<SharedString>>,
    registry: Rc<RefCell<Vec<RegisteredItem>>>,
    next_id: Rc<Cell<u64>>,
    version: Signal<u64>,
    press: Rc<dyn Fn(SharedString, Modifiers, bool)>,
    press_indicator: Rc<dyn Fn(SharedString, Modifiers)>,
    press_checkbox: Rc<dyn Fn(SharedString)>,
}

impl TreeContext {
    fn register(&self, item: OmitIdRegisteredItem) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.registry.borrow_mut().push(RegisteredItem {
            id,
            value: item.value,
            parent: item.parent,
            label: item.label,
            branch: item.branch,
            disabled: item.disabled,
            icon: item.icon,
        });
        untracked(|| {
            if let Some(v) = self.version.try_get() {
                self.version.try_set(v + 1);
            }
        });
        id
    }

    fn unregister(&self, id: u64) {
        self.registry.borrow_mut().retain(|entry| entry.id != id);
        untracked(|| {
            if let Some(v) = self.version.try_get() {
                self.version.try_set(v + 1);
            }
        });
    }

    fn item_state(&self, value: &str, data_item: Option<&TreeItemData>) -> TreeItemState {
        let tree = self.collection.get();
        let active_expanded = self.active_expanded.get();
        let active_value = self.active_value.get();
        let checked_map = self.checked_states.get();
        let key = SharedString::from(value.to_owned());

        let (label, composed_disabled, icon) = if let Some(item) = data_item {
            (item.label.clone(), item.disabled, item.icon.clone())
        } else {
            let borrowed = self.registry.borrow();
            if let Some(entry) = borrowed.iter().find(|entry| entry.value.as_str() == value) {
                (
                    entry.label.try_get().unwrap_or_else(|| entry.value.clone()),
                    entry.disabled.try_get().unwrap_or(false),
                    entry.icon.try_get().flatten(),
                )
            } else {
                (key.clone(), false, None)
            }
        };

        let branch = data_item
            .map(TreeItemData::is_branch)
            .unwrap_or_else(|| tree.is_branch(value));
        let disabled = self.tree_disabled.get() || composed_disabled;
        let expanded = branch && active_expanded.iter().any(|v| v.as_str() == value);
        let selected =
            self.mode.get() != TreeMode::None && active_value.iter().any(|v| v.as_str() == value);
        let checked = if self.checkable.get() {
            checked_map
                .get(&key)
                .copied()
                .unwrap_or(TreeCheckedState::Unchecked)
        } else {
            TreeCheckedState::Unchecked
        };
        let level = u32::try_from(tree.level(value).max(1)).unwrap_or(u32::MAX);
        let current = self.current.get().as_deref() == Some(value);
        let loading = self.loading.get().iter().any(|v| v.as_str() == value);
        let failed = self.failed.get().iter().any(|v| v.as_str() == value);
        let pending = self.pending.get().iter().any(|v| v.as_str() == value);
        let focused = self.focused.get() && self.cursor.get().as_deref() == Some(value);

        TreeItemState {
            value: key,
            label,
            expanded,
            selected,
            checked,
            disabled,
            branch,
            level,
            current,
            loading,
            failed,
            pending,
            focused,
            icon,
        }
    }
}

struct OmitIdRegisteredItem {
    value: SharedString,
    parent: Option<SharedString>,
    label: Memo<SharedString>,
    branch: Memo<bool>,
    disabled: Memo<bool>,
    icon: Memo<Option<SharedString>>,
}

#[derive(Clone)]
struct TreeParentContext {
    value: SharedString,
}

#[derive(Clone)]
struct TreeItemContext {
    value: SharedString,
    label: Memo<SharedString>,
    state: Memo<TreeItemState>,
    has_group: Signal<bool>,
}

#[derive(Default)]
struct TypeaheadState {
    last_at: Option<Instant>,
    buffer: String,
}

impl TypeaheadState {
    fn is_active(&self, now_instant: Instant) -> bool {
        self.last_at.is_some_and(|at| {
            now_instant.saturating_duration_since(at) < TYPEAHEAD_RESET && !self.buffer.is_empty()
        })
    }

    fn push(&mut self, ch: char, now_instant: Instant) -> &str {
        if self
            .last_at
            .is_none_or(|at| now_instant.saturating_duration_since(at) >= TYPEAHEAD_RESET)
        {
            self.buffer.clear();
        }
        self.last_at = Some(now_instant);
        self.buffer.push(ch);
        &self.buffer
    }
}

fn dedup_preserve(values: Vec<SharedString>) -> Vec<SharedString> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

fn normalize_selection(values: Vec<SharedString>, mode: TreeMode) -> Vec<SharedString> {
    match mode {
        TreeMode::None => Vec::new(),
        TreeMode::Single => values.into_iter().take(1).collect(),
        TreeMode::Multiple => dedup_preserve(values),
    }
}

fn starts_folded(label: &str, prefix: &str) -> bool {
    let mut label_chars = label.chars().flat_map(char::to_lowercase);
    prefix
        .chars()
        .flat_map(char::to_lowercase)
        .all(|c| label_chars.next() == Some(c))
}

fn find_typeahead(
    candidates: &[(SharedString, SharedString, bool)],
    from: Option<&str>,
    typed: &str,
) -> Option<SharedString> {
    let mut chars = typed.chars();
    let first = chars.next()?;
    let repeated = chars.all(|c| c == first);
    let prefix_buf: String;
    let prefix = if repeated {
        prefix_buf = first.to_string();
        prefix_buf.as_str()
    } else {
        typed
    };
    let count = candidates.len();
    if count == 0 {
        return None;
    }
    let start = match from.and_then(|f| candidates.iter().position(|(k, _, _)| k.as_str() == f)) {
        Some(idx) if repeated => idx + 1,
        Some(idx) => idx,
        None => 0,
    };
    (0..count)
        .map(|offset| &candidates[(start + offset) % count])
        .find(|(_, label, disabled)| !disabled && starts_folded(label.as_str(), prefix))
        .map(|(k, _, _)| k.clone())
}

fn announce_pending(pending: Prop<Vec<SharedString>>, announcement: Prop<SharedString>) {
    let alive = Rc::new(Cell::new(true));
    let timer: Rc<RefCell<Option<Spawned<()>>>> = Rc::new(RefCell::new(None));
    {
        let alive = alive.clone();
        let timer = timer.clone();
        effect(move || {
            let is_pending = pending.with(|p| !p.is_empty());
            let prev = timer.borrow_mut().take();
            if let Some(handle) = prev {
                handle.cancel();
            }
            if is_pending {
                let alive = alive.clone();
                let timer_done = timer.clone();
                let handle = set_timeout(PENDING_ANNOUNCE_DELAY, move || {
                    *timer_done.borrow_mut() = None;
                    if !alive.get() || pending.with_untracked(Vec::is_empty) {
                        return;
                    }
                    let msg = announcement.get_untracked();
                    if !msg.is_empty() {
                        announce_for_accessibility(msg.as_str());
                    }
                });
                *timer.borrow_mut() = Some(handle);
            }
        });
    }
    cleanup(move || {
        alive.set(false);
        let prev = timer.borrow_mut().take();
        if let Some(handle) = prev {
            handle.cancel();
        }
    });
}

fn render_indicator_glyph(expanded: bool, tone: fn() -> AdaptiveColor) -> AnyElement {
    let icon_kind = if expanded {
        Lucide::ChevronDown
    } else {
        Lucide::ChevronRight
    };
    view()
        .text_color(tone)
        .child(nsh_icon::icon(icon_kind))
        .into_element()
}

fn render_checkbox_box(checked: TreeCheckedState, disabled: bool) -> AnyElement {
    let active = checked != TreeCheckedState::Unchecked;
    let mut box_view = view()
        .w(px(14.0))
        .h(px(14.0))
        .items_center()
        .justify_center()
        .rounded(tokens::radius)
        .border_1()
        .border_color(move || {
            if active && !disabled {
                tokens::selection()
            } else {
                tokens::border()
            }
        })
        .bg(move || {
            if active && !disabled {
                tokens::selection()
            } else if active {
                tokens::hover()
            } else {
                tokens::card()
            }
        });
    if let Some(glyph) = match checked {
        TreeCheckedState::Checked => Some(Lucide::Check),
        TreeCheckedState::Indeterminate => Some(Lucide::Minus),
        TreeCheckedState::Unchecked => None,
    } {
        let tone = if disabled {
            tokens::muted_foreground
        } else {
            tokens::selection_foreground
        };
        box_view = box_view.child(view().text_color(tone).child(nsh_icon::icon(glyph)));
    }
    box_view.into_element()
}

fn row_shell<R: IntoElement>(
    state: Memo<TreeItemState>,
    checkable: Prop<bool>,
    press: Rc<dyn Fn(SharedString, Modifiers, bool)>,
    body: impl Fn() -> R + 'static,
) -> AnyElement {
    let initial_value = state.get_untracked().value;
    let indent = move || px(8.0 + 12.0 * state.get().level.saturating_sub(1) as f32);
    let label_text = move || state.get().label;
    let level = move || state.get().level;

    view()
        .test_id(&format!("tree-row:{initial_value}"))
        .role(AccessibilityRole::TreeItem)
        .focusable(false)
        .label(label_text)
        .accessibility_level(level)
        .accessibility_state(move || {
            let s = state.get();
            AccessibilityState {
                selected: s.selected,
                disabled: s.disabled,
                expanded: s.branch.then_some(s.expanded),
                checked: checkable.get().then_some(s.checked.to_checked()),
                current: s.current.then_some(AccessibilityCurrent::Page),
                busy: s.loading || s.pending,
                ..AccessibilityState::default()
            }
        })
        .project_focused(move || state.get().focused)
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .pl(indent)
        .pr_2()
        .py_1()
        .rounded(tokens::radius)
        .bg(move || tokens::row_fill(state.get().selected))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                let s = state.get();
                if s.disabled {
                    tokens::row_fill(s.selected)
                } else {
                    tokens::hover()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .on_press(move |ev: &PressEvent| {
            let key = state.get_untracked().value;
            press(key, ev.modifiers, ev.clicks > 0);
        })
        .child(body())
        .into_element()
}

fn default_row_content(ctx: &TreeContext, state: Memo<TreeItemState>) -> AnyElement {
    let initial = state.get_untracked();
    let indicator_value = initial.value.clone();
    let checkbox_value = initial.value;
    let checkable = ctx.checkable;
    let press_indicator = ctx.press_indicator.clone();
    let press_checkbox = ctx.press_checkbox.clone();

    let tone_fn = move || {
        if state.get().disabled {
            tokens::muted_foreground
        } else {
            tokens::foreground
        }
    };
    let text_tone = move || {
        if state.get().disabled {
            tokens::muted_foreground()
        } else {
            tokens::foreground()
        }
    };

    view()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_1()
        .child(when(
            move || state.get().branch,
            move || {
                let press_indicator = press_indicator.clone();
                let key = indicator_value.clone();
                view()
                    .test_id(&format!("tree-indicator:{indicator_value}"))
                    .w(px(16.0))
                    .h(px(16.0))
                    .items_center()
                    .justify_center()
                    .on_press(move |ev: &PressEvent| {
                        let current_key = state.try_get().map_or_else(|| key.clone(), |s| s.value);
                        press_indicator(current_key, ev.modifiers);
                    })
                    .child(dynamic(move || {
                        let s = state.get();
                        render_indicator_glyph(s.expanded, tone_fn())
                    }))
            },
        ))
        .child(when(
            move || checkable.get(),
            move || {
                let press_checkbox = press_checkbox.clone();
                let key = checkbox_value.clone();
                view()
                    .test_id(&format!("tree-checkbox:{checkbox_value}"))
                    .items_center()
                    .justify_center()
                    .on_press(move |_: &PressEvent| {
                        let current_key = state.try_get().map_or_else(|| key.clone(), |s| s.value);
                        press_checkbox(current_key);
                    })
                    .child(dynamic(move || {
                        let s = state.get();
                        render_checkbox_box(s.checked, s.disabled)
                    }))
            },
        ))
        .child(dynamic(move || {
            state
                .get()
                .icon
                .filter(|g| !g.is_empty())
                .map(|glyph| view().text_color(text_tone).child(nsh_icon::icon(glyph)))
        }))
        .child(
            text(move || state.get().label)
                .text_sm()
                .text_color(text_tone),
        )
        .into_element()
}

/// Props for [`Tree`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeProps {
    /// Data items for a virtualized data-driven tree.
    #[prop(default)]
    pub items: Prop<Vec<TreeItemData>>,
    /// Slash-separated paths turned into folder/file items via [`tree_from_paths`].
    #[prop(default)]
    pub paths: Prop<Vec<SharedString>>,
    /// Selection mode (`None`, `Single`, or `Multiple`).
    #[prop(default)]
    pub mode: Prop<TreeMode>,
    /// Controlled selection value.
    #[prop(default)]
    pub value: Prop<TreeValue>,
    /// Initial selection value when [`Self::value`] is uncontrolled.
    #[prop(default)]
    pub default_value: Prop<TreeValue>,
    /// Whether arrow/typeahead focus changes selection automatically in [`TreeMode::Single`].
    #[prop(default)]
    pub activation: Prop<TreeActivation>,
    /// Controlled list of expanded branch values (`None` for uncontrolled).
    #[prop(default)]
    pub expanded: Prop<Option<Vec<SharedString>>>,
    /// Initial expanded branch values when [`Self::expanded`] is uncontrolled.
    #[prop(default)]
    pub default_expanded: Prop<Vec<SharedString>>,
    /// Whether pressing a branch row toggles expansion (`true` by default). Indicators always do.
    #[prop(default = true)]
    pub expand_on_press: Prop<bool>,
    /// Displays tri-state checkboxes next to each item.
    #[prop(default)]
    pub checkable: Prop<bool>,
    /// Controlled checked keys when [`Self::checkable`] is enabled (`None` for uncontrolled).
    #[prop(default)]
    pub checked: Prop<Option<Vec<SharedString>>>,
    /// Initial checked keys when [`Self::checked`] is uncontrolled.
    #[prop(default)]
    pub default_checked: Prop<Vec<SharedString>>,
    /// Which keys [`Self::checked`] and [`TreeCheckedChange::checked`] represent.
    #[prop(default)]
    pub check_strategy: Prop<TreeCheckStrategy>,
    /// Marks the current-page item, places `aria-current="page"`, prefers initial focus, and
    /// reveals its ancestors when changed.
    #[prop(default)]
    pub current: Prop<Option<SharedString>>,
    /// Item values currently executing an async action (`aria-busy="true"`, duplicate presses ignored).
    #[prop(default)]
    pub pending: Prop<Vec<SharedString>>,
    /// Accessibility announcement spoken once an item stays pending past [`PENDING_ANNOUNCE_DELAY`].
    #[prop(default = DEFAULT_PENDING_ANNOUNCEMENT.into())]
    pub pending_announcement: Prop<SharedString>,
    /// Branch values whose children are currently loading (`aria-busy="true"`).
    #[prop(default)]
    pub loading: Prop<Vec<SharedString>>,
    /// Branch values whose child loading failed.
    #[prop(default)]
    pub failed: Prop<Vec<SharedString>>,
    /// Disables the entire tree.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Keeps disabled items reachable by keyboard focus and reveal (`true` by default).
    #[prop(default = true)]
    pub focusable_when_disabled: Prop<bool>,
    /// Keeps collapsed [`TreeGroup`] children mounted while hidden (`false` by default).
    #[prop(default)]
    pub keep_mounted: Prop<bool>,
    /// Accessible name announced for the tree root.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Custom renderer for data-driven rows receiving [`TreeItemState`].
    pub render_item: Prop<Option<Renderer<TreeItemState>>>,
    /// Content displayed above the virtualized rows.
    pub header: Prop<Option<Slot>>,
    /// Content displayed when the data tree has no visible rows.
    pub empty: Prop<Option<Slot>>,
    /// Composable children (`TreeItem`, `TreeGroup`, ...) used instead of `items`/`paths`.
    pub children: Prop<Children>,
}

/// A hierarchical tree supporting data-driven virtualization (`items` / `paths`) or composable
/// parts (`TreeItem` / `TreeGroup`), WAI-ARIA keyboard navigation, tri-state checkboxes, and an
/// imperative [`TreeApi`].
#[component(methods = TreeApi)]
pub fn Tree(props: TreeProps, cx: Scope<TreeEvent>) -> impl IntoElement {
    announce_pending(props.pending, props.pending_announcement);

    let has_children = !props.children.with_untracked(Children::is_empty);
    let registry: Rc<RefCell<Vec<RegisteredItem>>> = Rc::new(RefCell::new(Vec::new()));
    let next_id = Rc::new(Cell::new(1));
    let version = signal(0_u64);

    let data_items = computed(move || {
        let items = props.items.get();
        if !items.is_empty() {
            items
        } else {
            let paths = props.paths.get();
            if paths.is_empty() {
                Vec::new()
            } else {
                tree_from_paths(&paths)
            }
        }
    });

    let data_lookup = computed(move || {
        fn index_items(items: &[TreeItemData], out: &mut HashMap<SharedString, TreeItemData>) {
            for item in items {
                out.entry(item.value.clone())
                    .or_insert_with(|| item.clone());
                if !item.children.is_empty() {
                    index_items(&item.children, out);
                }
            }
        }
        let items = data_items.get();
        let mut map = HashMap::new();
        index_items(&items, &mut map);
        map
    });

    let collection = {
        let registry = registry.clone();
        computed(move || {
            let items = data_items.get();
            if !items.is_empty() {
                create_tree_collection(tree_data_nodes(&items))
            } else {
                version.get();
                let nodes: Vec<TreeCollectionNode> = registry
                    .borrow()
                    .iter()
                    .map(|entry| {
                        TreeCollectionNode::new(
                            entry.value.clone(),
                            entry.parent.clone(),
                            entry.branch.try_get().unwrap_or(false),
                        )
                    })
                    .collect();
                create_tree_collection(nodes)
            }
        })
    };

    // Initial expanded set includes ancestors of `current` when uncontrolled.
    let initial_expanded = {
        let mut init = dedup_preserve(props.default_expanded.get_untracked());
        if props.expanded.get_untracked().is_none()
            && let Some(cur) = props.current.get_untracked()
        {
            let col = collection.get_untracked();
            if col.has(cur.as_str()) {
                for ancestor in col.ancestors(cur.as_str()) {
                    if !init.contains(&ancestor) {
                        init.push(ancestor);
                    }
                }
            }
        }
        init
    };
    let own_expanded = signal(initial_expanded);
    let active_expanded = computed(move || {
        dedup_preserve(props.expanded.get().unwrap_or_else(|| own_expanded.get()))
    });

    let own_value = signal(normalize_selection(
        props.default_value.get_untracked().to_keys(),
        props.mode.get_untracked(),
    ));
    let active_value = computed(move || {
        let mode = props.mode.get();
        let raw = match props.value.get() {
            TreeValue::Uncontrolled => own_value.get(),
            controlled => controlled.to_keys(),
        };
        normalize_selection(raw, mode)
    });

    let own_checked = signal(dedup_preserve(props.default_checked.get_untracked()));
    let active_checked =
        computed(move || dedup_preserve(props.checked.get().unwrap_or_else(|| own_checked.get())));

    let checked_states = computed(move || {
        if !props.checkable.get() {
            return HashMap::new();
        }
        let col = collection.get();
        let checked = active_checked.get();
        let strategy = props.check_strategy.get();
        let mut states = tree_checked_states(&col, &checked, strategy);
        for key in checked {
            if !col.has(key.as_str()) {
                states.insert(key, TreeCheckedState::Checked);
            }
        }
        states
    });

    let item_disabled = {
        let registry = registry.clone();
        Rc::new(move |key: &str| -> bool {
            if props.disabled.get_untracked() {
                return true;
            }
            if let Some(disabled) =
                data_lookup.with_untracked(|map| map.get(key).map(|i| i.disabled))
            {
                return disabled;
            }
            registry
                .borrow()
                .iter()
                .find(|entry| entry.value.as_str() == key)
                .map(|entry| entry.disabled.get_untracked())
                .unwrap_or(false)
        })
    };

    let item_label = {
        let registry = registry.clone();
        Rc::new(move |key: &str| -> SharedString {
            if let Some(label) =
                data_lookup.with_untracked(|map| map.get(key).map(|i| i.label.clone()))
            {
                return label;
            }
            registry
                .borrow()
                .iter()
                .find(|entry| entry.value.as_str() == key)
                .map(|entry| entry.label.get_untracked())
                .unwrap_or_else(|| SharedString::from(key.to_owned()))
        })
    };

    let visible_focusable_keys = {
        let item_disabled = item_disabled.clone();
        Rc::new(move || -> Vec<SharedString> {
            let col = collection.get_untracked();
            let expanded = active_expanded.get_untracked();
            let focusable_disabled = props.focusable_when_disabled.get_untracked();
            col.visible(&expanded)
                .into_iter()
                .filter(|k| focusable_disabled || !item_disabled(k.as_str()))
                .collect()
        })
    };

    let visible_focusable_tracked = {
        let registry = registry.clone();
        computed(move || {
            let col = collection.get();
            let expanded = active_expanded.get();
            let tree_disabled = props.disabled.get();
            let focusable_disabled = props.focusable_when_disabled.get();
            let lookup = data_lookup.get();
            col.visible(&expanded)
                .into_iter()
                .filter(|key| {
                    if focusable_disabled {
                        return true;
                    }
                    if tree_disabled {
                        return false;
                    }
                    if let Some(item) = lookup.get(key) {
                        return !item.disabled;
                    }
                    let borrowed = registry.borrow();
                    !borrowed
                        .iter()
                        .find(|e| e.value == *key)
                        .and_then(|e| e.disabled.try_get())
                        .unwrap_or(false)
                })
                .collect::<Vec<_>>()
        })
    };

    let root = element_ref();
    let list_ref = element_ref();
    let desktop = is_desktop();
    let focused = signal(false);
    let cursor: Signal<Option<SharedString>> = signal(None);
    let anchor: Signal<Option<SharedString>> = signal(None);
    let viewable_range: Stored<Option<(usize, usize)>> = stored(None);
    let pending_scroll_row: Stored<Option<usize>> = stored(None);
    let typeahead = stored(TypeaheadState::default());

    let scroll_to = move |row: usize, (first, last): (usize, usize)| {
        if (first..=last).contains(&row) {
            return;
        }
        let align = if row < first { 0.0 } else { 1.0 };
        list_ref.scroll_to_index(
            u32::try_from(row).unwrap_or(u32::MAX),
            Percentage(align),
            px(0.0),
            false,
        );
    };

    let bring_row = move |row: usize| {
        if has_children {
            return;
        }
        match viewable_range.get() {
            Some(range) => scroll_to(row, range),
            None => {
                pending_scroll_row.replace(Some(row));
            }
        }
    };

    let apply_expanded: Rc<dyn Fn(Vec<SharedString>, TreeExpandedChangeReason) -> bool> =
        Rc::new(move |next, reason| {
            let normalized = dedup_preserve(next);
            if active_expanded.get_untracked() == normalized {
                return false;
            }
            if props.expanded.get_untracked().is_none() {
                own_expanded.set(normalized.clone());
            }
            cx.emit(TreeEvent::ExpandedChange(TreeExpandedChange {
                expanded: normalized,
                reason,
            }));
            true
        });

    let apply_open: SetOpenFn = {
        let apply_expanded = apply_expanded.clone();
        Rc::new(move |key, opening, reason| {
            let col = collection.get_untracked();
            if opening && col.has(key) && !col.is_branch(key) {
                return false;
            }
            let current = active_expanded.get_untracked();
            let already_open = current.iter().any(|v| v.as_str() == key);
            if already_open == opening {
                return false;
            }
            let next = if opening {
                let mut next = current;
                next.push(SharedString::from(key.to_owned()));
                next
            } else {
                current.into_iter().filter(|v| v.as_str() != key).collect()
            };
            apply_expanded(next, reason)
        })
    };

    let apply_values: Rc<dyn Fn(Vec<SharedString>, TreeValueChangeReason) -> bool> =
        Rc::new(move |raw_next, reason| {
            let mode = props.mode.get_untracked();
            if mode == TreeMode::None {
                return false;
            }
            let next = normalize_selection(raw_next, mode);
            if active_value.get_untracked() == next {
                return false;
            }
            if props.value.get_untracked() == TreeValue::Uncontrolled {
                own_value.set(next.clone());
            }
            let primary = next.first().cloned();
            cx.emit(TreeEvent::ValueChange(TreeValueChange {
                value: primary,
                values: next,
                reason,
            }));
            true
        });

    let apply_checked: Rc<dyn Fn(Vec<SharedString>, TreeCheckedChangeReason) -> bool> =
        Rc::new(move |next_raw, reason| {
            let next = dedup_preserve(next_raw);
            if active_checked.get_untracked() == next {
                return false;
            }
            if props.checked.get_untracked().is_none() {
                own_checked.set(next.clone());
            }
            cx.emit(TreeEvent::CheckedChange(TreeCheckedChange {
                checked: next,
                reason,
            }));
            true
        });

    let extend_selection = {
        let visible_focusable_keys = visible_focusable_keys.clone();
        let item_disabled = item_disabled.clone();
        let apply_values = apply_values.clone();
        Rc::new(
            move |to: &str, from: Option<&str>, reason: TreeValueChangeReason| -> bool {
                let order = visible_focusable_keys();
                let anchor_key = anchor
                    .get_untracked()
                    .or_else(|| from.map(|s| SharedString::from(s.to_owned())));
                let Some(from_idx) = anchor_key
                    .as_ref()
                    .and_then(|a| order.iter().position(|k| k == a))
                else {
                    anchor.set(Some(SharedString::from(to.to_owned())));
                    return apply_values(vec![SharedString::from(to.to_owned())], reason);
                };
                let Some(to_idx) = order.iter().position(|k| k.as_str() == to) else {
                    return false;
                };
                let (lo, hi) = if from_idx <= to_idx {
                    (from_idx, to_idx)
                } else {
                    (to_idx, from_idx)
                };
                let selected_range: Vec<SharedString> = order[lo..=hi]
                    .iter()
                    .filter(|k| !item_disabled(k.as_str()))
                    .cloned()
                    .collect();
                apply_values(selected_range, reason)
            },
        )
    };

    let move_cursor = {
        let visible_focusable_keys = visible_focusable_keys.clone();
        let item_disabled = item_disabled.clone();
        let apply_values = apply_values.clone();
        Rc::new(move |target: SharedString| {
            cursor.set(Some(target.clone()));
            let order = visible_focusable_keys();
            let index = order.iter().position(|k| k == &target).unwrap_or(0);
            bring_row(index);
            cx.emit(TreeEvent::Highlight(TreeHighlight {
                value: target.clone(),
                index,
            }));
            if props.mode.get_untracked() == TreeMode::Single
                && props.activation.get_untracked() == TreeActivation::Automatic
                && !item_disabled(target.as_str())
            {
                anchor.set(Some(target.clone()));
                apply_values(vec![target], TreeValueChangeReason::ListNavigation);
            }
        })
    };

    // Reactively reveal `current` whenever it changes or its item appears in the collection.
    let last_revealed_current: Stored<Option<SharedString>> = stored(None);
    {
        let apply_expanded = apply_expanded.clone();
        effect(move || {
            let cur = props.current.get();
            let col = collection.get();
            untracked(|| {
                let Some(target) = cur else {
                    last_revealed_current.replace(None);
                    return;
                };
                if !col.has(target.as_str()) {
                    return;
                }
                let ancestors = col.ancestors(target.as_str());
                let open = active_expanded.get_untracked();
                let missing: Vec<SharedString> = ancestors
                    .into_iter()
                    .filter(|anc| !open.contains(anc))
                    .collect();
                if !missing.is_empty() {
                    let mut next = open;
                    next.extend(missing);
                    apply_expanded(next, TreeExpandedChangeReason::Imperative);
                }
                if last_revealed_current.get().as_ref() != Some(&target) {
                    last_revealed_current.replace(Some(target.clone()));
                    cursor.set(Some(target));
                }
            });
        });
    }

    // Cursor initialization & focus recovery when an expanded branch collapses or items change.
    effect(move || {
        let visible = visible_focusable_tracked.get();
        let col = collection.get();
        let expanded = active_expanded.get();
        let cur_prop = props.current.get();
        untracked(|| {
            let existing = cursor.get_untracked();
            if let Some(existing_key) = existing.as_ref()
                && visible.contains(existing_key)
            {
                return;
            }
            if let Some(existing_key) = existing
                && col.has(existing_key.as_str())
            {
                let ancestors = col.ancestors(existing_key.as_str());
                if let Some(collapsed_ancestor) = ancestors
                    .iter()
                    .find(|anc| !expanded.contains(anc) && visible.contains(anc))
                    .or_else(|| ancestors.iter().rev().find(|anc| visible.contains(anc)))
                {
                    cursor.set(Some(collapsed_ancestor.clone()));
                    return;
                }
            }
            let preferred = cur_prop
                .filter(|c| visible.contains(c))
                .or_else(|| {
                    active_value
                        .get_untracked()
                        .into_iter()
                        .find(|v| visible.contains(v))
                })
                .or_else(|| visible.into_iter().next());
            cursor.set(preferred);
        });
    });

    let press: Rc<dyn Fn(SharedString, Modifiers, bool)> = {
        let item_disabled = item_disabled.clone();
        let apply_values = apply_values.clone();
        let apply_open = apply_open.clone();
        let extend_selection = extend_selection.clone();
        Rc::new(move |key, modifiers, from_pointer| {
            if !props.focusable_when_disabled.get_untracked() && item_disabled(key.as_str()) {
                return;
            }
            if desktop && from_pointer && !focused.get_untracked() {
                root.focus();
            }
            cursor.set(Some(key.clone()));
            let is_pending = props.pending.get_untracked().contains(&key);
            if item_disabled(key.as_str()) || is_pending {
                return;
            }

            let mode = props.mode.get_untracked();
            let current_selected = active_value.get_untracked();
            if mode == TreeMode::Multiple && modifiers.shift {
                extend_selection(key.as_str(), None, TreeValueChangeReason::ItemPress);
            } else if mode == TreeMode::Multiple
                || (mode == TreeMode::Single && (modifiers.ctrl || modifiers.cmd))
            {
                let mut next = current_selected;
                if let Some(pos) = next.iter().position(|v| v == &key) {
                    next.remove(pos);
                } else {
                    next.push(key.clone());
                }
                anchor.set(Some(key.clone()));
                apply_values(next, TreeValueChangeReason::ItemPress);
            } else if mode == TreeMode::Single {
                anchor.set(Some(key.clone()));
                apply_values(vec![key.clone()], TreeValueChangeReason::ItemPress);
            }

            let col = collection.get_untracked();
            if col.is_branch(key.as_str()) && props.expand_on_press.get_untracked() {
                let is_open = active_expanded.get_untracked().contains(&key);
                apply_open(key.as_str(), !is_open, TreeExpandedChangeReason::ItemPress);
            }

            cx.emit(TreeEvent::Action(TreeAction { value: key }));
        })
    };

    let press_indicator: Rc<dyn Fn(SharedString, Modifiers)> = {
        let item_disabled = item_disabled.clone();
        let apply_expanded = apply_expanded.clone();
        let apply_open = apply_open.clone();
        Rc::new(move |key, modifiers| {
            if !props.focusable_when_disabled.get_untracked() && item_disabled(key.as_str()) {
                return;
            }
            if desktop && !focused.get_untracked() {
                root.focus();
            }
            cursor.set(Some(key.clone()));
            let col = collection.get_untracked();
            if item_disabled(key.as_str()) || !col.is_branch(key.as_str()) {
                return;
            }
            let open = active_expanded.get_untracked();
            let is_open = open.contains(&key);
            if modifiers.alt {
                let subtree: Vec<SharedString> = std::iter::once(key.clone())
                    .chain(
                        col.descendants(key.as_str())
                            .into_iter()
                            .filter(|d| col.is_branch(d.as_str()) && !item_disabled(d.as_str())),
                    )
                    .collect();
                let next = if is_open {
                    open.into_iter().filter(|k| !subtree.contains(k)).collect()
                } else {
                    let mut next = open;
                    next.extend(subtree);
                    next
                };
                apply_expanded(next, TreeExpandedChangeReason::TriggerPress);
            } else {
                apply_open(
                    key.as_str(),
                    !is_open,
                    TreeExpandedChangeReason::TriggerPress,
                );
            }
        })
    };

    let toggle_checked_key = {
        let item_disabled = item_disabled.clone();
        let apply_checked = apply_checked.clone();
        Rc::new(move |key: &str, reason: TreeCheckedChangeReason| -> bool {
            if !props.checkable.get_untracked() || item_disabled(key) {
                return false;
            }
            let col = collection.get_untracked();
            let current = active_checked.get_untracked();
            let strategy = props.check_strategy.get_untracked();
            let next = toggle_tree_checked(&col, &current, key, strategy, |k| !item_disabled(k));
            apply_checked(next, reason)
        })
    };

    let press_checkbox: Rc<dyn Fn(SharedString)> = {
        let item_disabled = item_disabled.clone();
        let toggle_checked_key = toggle_checked_key.clone();
        Rc::new(move |key| {
            if !props.focusable_when_disabled.get_untracked() && item_disabled(key.as_str()) {
                return;
            }
            if desktop && !focused.get_untracked() {
                root.focus();
            }
            cursor.set(Some(key.clone()));
            toggle_checked_key(key.as_str(), TreeCheckedChangeReason::ItemPress);
        })
    };

    // Keyboard navigation while focused.
    let keyboard_active = computed(move || {
        focused.get() && (!props.disabled.get() || props.focusable_when_disabled.get())
    });
    {
        let visible_focusable_keys = visible_focusable_keys.clone();
        let item_disabled = item_disabled.clone();
        let item_label = item_label.clone();
        let move_cursor = move_cursor.clone();
        let extend_selection = extend_selection.clone();
        let apply_values = apply_values.clone();
        let apply_expanded = apply_expanded.clone();
        let apply_open = apply_open.clone();
        let press = press.clone();
        let toggle_checked_key = toggle_checked_key.clone();

        effect(move || {
            if !keyboard_active.get() {
                return;
            }
            let rtl = layout_rtl();
            let key_opts = |repeat: bool| KeyOptions {
                when: When::NotEditing,
                repeat,
                for_focus: true,
                ..Default::default()
            };

            let current_cursor_or_first = {
                let visible_focusable_keys = visible_focusable_keys.clone();
                Rc::new(move || -> Option<SharedString> {
                    let order = visible_focusable_keys();
                    cursor
                        .get_untracked()
                        .filter(|c| order.contains(c))
                        .or_else(|| order.into_iter().next())
                })
            };

            // Down / Up (without wrapping).
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let move_cursor = move_cursor.clone();
                on_key_with("down", key_opts(true), move |_| {
                    let order = visible_focusable_keys();
                    if order.is_empty() {
                        return;
                    }
                    let next = match cursor
                        .get_untracked()
                        .and_then(|c| order.iter().position(|k| k == &c))
                    {
                        Some(idx) if idx + 1 < order.len() => Some(order[idx + 1].clone()),
                        Some(_) => None,
                        None => Some(order[0].clone()),
                    };
                    if let Some(target) = next {
                        anchor.set(Some(target.clone()));
                        move_cursor(target);
                    }
                });
            }
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let move_cursor = move_cursor.clone();
                on_key_with("up", key_opts(true), move |_| {
                    let order = visible_focusable_keys();
                    if order.is_empty() {
                        return;
                    }
                    let next = match cursor
                        .get_untracked()
                        .and_then(|c| order.iter().position(|k| k == &c))
                    {
                        Some(idx) if idx > 0 => Some(order[idx - 1].clone()),
                        Some(_) => None,
                        None => order.last().cloned(),
                    };
                    if let Some(target) = next {
                        anchor.set(Some(target.clone()));
                        move_cursor(target);
                    }
                });
            }

            // Shift+Down / Shift+Up (Multiple range extension).
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let extend_selection = extend_selection.clone();
                on_key_with("shift+down", key_opts(true), move |_| {
                    let order = visible_focusable_keys();
                    if order.is_empty() {
                        return;
                    }
                    let from = cursor.get_untracked();
                    let next = match from
                        .as_ref()
                        .and_then(|c| order.iter().position(|k| k == c))
                    {
                        Some(idx) if idx + 1 < order.len() => Some(order[idx + 1].clone()),
                        Some(_) => None,
                        None => Some(order[0].clone()),
                    };
                    if let Some(target) = next {
                        cursor.set(Some(target.clone()));
                        let idx = order.iter().position(|k| k == &target).unwrap_or(0);
                        bring_row(idx);
                        cx.emit(TreeEvent::Highlight(TreeHighlight {
                            value: target.clone(),
                            index: idx,
                        }));
                        if props.mode.get_untracked() == TreeMode::Multiple {
                            extend_selection(
                                target.as_str(),
                                from.as_deref(),
                                TreeValueChangeReason::ListNavigation,
                            );
                        }
                    }
                });
            }
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let extend_selection = extend_selection.clone();
                on_key_with("shift+up", key_opts(true), move |_| {
                    let order = visible_focusable_keys();
                    if order.is_empty() {
                        return;
                    }
                    let from = cursor.get_untracked();
                    let next = match from
                        .as_ref()
                        .and_then(|c| order.iter().position(|k| k == c))
                    {
                        Some(idx) if idx > 0 => Some(order[idx - 1].clone()),
                        Some(_) => None,
                        None => order.last().cloned(),
                    };
                    if let Some(target) = next {
                        cursor.set(Some(target.clone()));
                        let idx = order.iter().position(|k| k == &target).unwrap_or(0);
                        bring_row(idx);
                        cx.emit(TreeEvent::Highlight(TreeHighlight {
                            value: target.clone(),
                            index: idx,
                        }));
                        if props.mode.get_untracked() == TreeMode::Multiple {
                            extend_selection(
                                target.as_str(),
                                from.as_deref(),
                                TreeValueChangeReason::ListNavigation,
                            );
                        }
                    }
                });
            }

            // Home / End and Mod+Shift+Home / Mod+Shift+End.
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let move_cursor = move_cursor.clone();
                on_key_with("home", key_opts(false), move |_| {
                    if let Some(first) = visible_focusable_keys().into_iter().next() {
                        anchor.set(Some(first.clone()));
                        move_cursor(first);
                    }
                });
            }
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let move_cursor = move_cursor.clone();
                on_key_with("end", key_opts(false), move |_| {
                    if let Some(last) = visible_focusable_keys().into_iter().last() {
                        anchor.set(Some(last.clone()));
                        move_cursor(last);
                    }
                });
            }
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let extend_selection = extend_selection.clone();
                on_key_with("mod+shift+home", key_opts(false), move |_| {
                    let order = visible_focusable_keys();
                    let Some(first) = order.first().cloned() else {
                        return;
                    };
                    let from = cursor.get_untracked();
                    cursor.set(Some(first.clone()));
                    bring_row(0);
                    cx.emit(TreeEvent::Highlight(TreeHighlight {
                        value: first.clone(),
                        index: 0,
                    }));
                    if props.mode.get_untracked() == TreeMode::Multiple {
                        extend_selection(
                            first.as_str(),
                            from.as_deref(),
                            TreeValueChangeReason::ListNavigation,
                        );
                    }
                });
            }
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let extend_selection = extend_selection.clone();
                on_key_with("mod+shift+end", key_opts(false), move |_| {
                    let order = visible_focusable_keys();
                    let Some(last) = order.last().cloned() else {
                        return;
                    };
                    let idx = order.len().saturating_sub(1);
                    let from = cursor.get_untracked();
                    cursor.set(Some(last.clone()));
                    bring_row(idx);
                    cx.emit(TreeEvent::Highlight(TreeHighlight {
                        value: last.clone(),
                        index: idx,
                    }));
                    if props.mode.get_untracked() == TreeMode::Multiple {
                        extend_selection(
                            last.as_str(),
                            from.as_deref(),
                            TreeValueChangeReason::ListNavigation,
                        );
                    }
                });
            }

            // Forward / Backward (RTL-aware) & Alt+Forward / Alt+Backward deep expand/collapse.
            let forward_key = if rtl { "left" } else { "right" };
            let backward_key = if rtl { "right" } else { "left" };
            let deep_forward_key = if rtl { "alt+left" } else { "alt+right" };
            let deep_backward_key = if rtl { "alt+right" } else { "alt+left" };

            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_open = apply_open.clone();
                let move_cursor = move_cursor.clone();
                on_key_with(forward_key, key_opts(true), move |_| {
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    let col = collection.get_untracked();
                    if !col.is_branch(key.as_str()) {
                        return;
                    }
                    let expanded = active_expanded.get_untracked().contains(&key);
                    if !expanded {
                        if !item_disabled(key.as_str()) {
                            apply_open(
                                key.as_str(),
                                true,
                                TreeExpandedChangeReason::ListNavigation,
                            );
                        }
                    } else {
                        let focusable_disabled = props.focusable_when_disabled.get_untracked();
                        if let Some(first_child) = col
                            .children(Some(key.as_str()))
                            .iter()
                            .find(|c| focusable_disabled || !item_disabled(c.as_str()))
                            .cloned()
                        {
                            anchor.set(Some(first_child.clone()));
                            move_cursor(first_child);
                        }
                    }
                });
            }
            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_open = apply_open.clone();
                let move_cursor = move_cursor.clone();
                on_key_with(backward_key, key_opts(true), move |_| {
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    let col = collection.get_untracked();
                    let expanded = col.is_branch(key.as_str())
                        && active_expanded.get_untracked().contains(&key);
                    if expanded && !item_disabled(key.as_str()) {
                        apply_open(
                            key.as_str(),
                            false,
                            TreeExpandedChangeReason::ListNavigation,
                        );
                    } else if let Some(parent) = col.parent(key.as_str()).cloned() {
                        let focusable_disabled = props.focusable_when_disabled.get_untracked();
                        if focusable_disabled || !item_disabled(parent.as_str()) {
                            anchor.set(Some(parent.clone()));
                            move_cursor(parent);
                        }
                    }
                });
            }
            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_expanded = apply_expanded.clone();
                on_key_with(deep_forward_key, key_opts(false), move |_| {
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    let col = collection.get_untracked();
                    if !col.is_branch(key.as_str()) || item_disabled(key.as_str()) {
                        return;
                    }
                    let mut next = active_expanded.get_untracked();
                    next.push(key.clone());
                    for desc in col.descendants(key.as_str()) {
                        if col.is_branch(desc.as_str()) && !item_disabled(desc.as_str()) {
                            next.push(desc);
                        }
                    }
                    apply_expanded(next, TreeExpandedChangeReason::ListNavigation);
                });
            }
            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_expanded = apply_expanded.clone();
                on_key_with(deep_backward_key, key_opts(false), move |_| {
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    let col = collection.get_untracked();
                    if !col.is_branch(key.as_str()) || item_disabled(key.as_str()) {
                        return;
                    }
                    let mut below: HashSet<SharedString> =
                        col.descendants(key.as_str()).into_iter().collect();
                    below.insert(key);
                    let next: Vec<SharedString> = active_expanded
                        .get_untracked()
                        .into_iter()
                        .filter(|k| !below.contains(k))
                        .collect();
                    apply_expanded(next, TreeExpandedChangeReason::ListNavigation);
                });
            }

            // `*` (`shift+8`) expands all sibling branches at cursor's level.
            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_expanded = apply_expanded.clone();
                on_key_with("shift+8", key_opts(false), move |_| {
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    let col = collection.get_untracked();
                    let parent = col.parent(key.as_str()).map(SharedString::as_str);
                    let siblings: Vec<SharedString> = col
                        .children(parent)
                        .iter()
                        .filter(|s| col.is_branch(s.as_str()) && !item_disabled(s.as_str()))
                        .cloned()
                        .collect();
                    if siblings.is_empty() {
                        return;
                    }
                    let mut next = active_expanded.get_untracked();
                    next.extend(siblings);
                    apply_expanded(next, TreeExpandedChangeReason::ListNavigation);
                });
            }

            // Mod+A toggles all enabled visible items in Multiple mode.
            {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let item_disabled = item_disabled.clone();
                let apply_values = apply_values.clone();
                on_key_with("mod+a", key_opts(false), move |_| {
                    if props.mode.get_untracked() != TreeMode::Multiple {
                        return;
                    }
                    let enabled: Vec<SharedString> = visible_focusable_keys()
                        .into_iter()
                        .filter(|k| !item_disabled(k.as_str()))
                        .collect();
                    let current = active_value.get_untracked();
                    let all_selected =
                        !enabled.is_empty() && enabled.iter().all(|k| current.contains(k));
                    let next = if all_selected { Vec::new() } else { enabled };
                    apply_values(next, TreeValueChangeReason::ListNavigation);
                });
            }

            // Enter activates / presses cursor row.
            {
                let current_cursor = current_cursor_or_first.clone();
                let press = press.clone();
                on_key_with("enter", key_opts(false), move |_| {
                    if let Some(key) = current_cursor() {
                        press(key, Modifiers::default(), false);
                    }
                });
            }

            // Space checks (when checkable) or toggles selection; Shift+Space extends in Multiple.
            {
                let current_cursor = current_cursor_or_first.clone();
                let item_disabled = item_disabled.clone();
                let apply_values = apply_values.clone();
                let toggle_checked_key = toggle_checked_key.clone();
                on_key_with("space", key_opts(false), move |_| {
                    if typeahead.with(|t| t.is_active(now())) {
                        return;
                    }
                    let Some(key) = current_cursor() else {
                        return;
                    };
                    if props.checkable.get_untracked() {
                        toggle_checked_key(key.as_str(), TreeCheckedChangeReason::ItemPress);
                        return;
                    }
                    let mode = props.mode.get_untracked();
                    if mode == TreeMode::None || item_disabled(key.as_str()) {
                        return;
                    }
                    let mut next = active_value.get_untracked();
                    if let Some(pos) = next.iter().position(|v| v == &key) {
                        next.remove(pos);
                    } else if mode == TreeMode::Single {
                        next = vec![key.clone()];
                    } else {
                        next.push(key.clone());
                    }
                    anchor.set(Some(key));
                    apply_values(next, TreeValueChangeReason::ItemPress);
                });
            }
            {
                let current_cursor = current_cursor_or_first.clone();
                let extend_selection = extend_selection.clone();
                on_key_with("shift+space", key_opts(false), move |_| {
                    if props.checkable.get_untracked()
                        || props.mode.get_untracked() != TreeMode::Multiple
                    {
                        return;
                    }
                    if let Some(key) = current_cursor() {
                        extend_selection(
                            key.as_str(),
                            Some(key.as_str()),
                            TreeValueChangeReason::ItemPress,
                        );
                    }
                });
            }

            // Typeahead across a..z and 0..9.
            const TYPEAHEAD_KEYS: [&str; 36] = [
                "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p",
                "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5",
                "6", "7", "8", "9",
            ];
            for key_name in TYPEAHEAD_KEYS {
                let visible_focusable_keys = visible_focusable_keys.clone();
                let item_disabled = item_disabled.clone();
                let item_label = item_label.clone();
                let move_cursor = move_cursor.clone();
                on_key_with(
                    key_name,
                    KeyOptions {
                        when: When::NotEditing,
                        repeat: false,
                        ..Default::default()
                    },
                    move |pressed| {
                        let Some(ch) = pressed.chars().next() else {
                            return;
                        };
                        let at = now();
                        let candidates: Vec<(SharedString, SharedString, bool)> =
                            visible_focusable_keys()
                                .into_iter()
                                .map(|k| {
                                    let label = item_label(k.as_str());
                                    let disabled = item_disabled(k.as_str());
                                    (k, label, disabled)
                                })
                                .collect();
                        let from = cursor.get_untracked();
                        let found = typeahead.with(|t| {
                            let prefix = t.push(ch, at);
                            find_typeahead(&candidates, from.as_deref(), prefix)
                        });
                        if let Some(target) = found {
                            anchor.set(Some(target.clone()));
                            move_cursor(target);
                        }
                    },
                );
            }
        });
    }

    // Imperative controller handle (`TreeApi`).
    {
        let apply_expanded = apply_expanded.clone();
        let apply_open = apply_open.clone();
        let apply_values = apply_values.clone();
        let apply_checked = apply_checked.clone();
        let item_disabled = item_disabled.clone();
        let visible_focusable_keys = visible_focusable_keys.clone();

        let expand_all_fn: Rc<dyn Fn() -> bool> = {
            let apply_expanded = apply_expanded.clone();
            Rc::new(move || {
                let col = collection.get_untracked();
                let mut next = active_expanded.get_untracked();
                for k in col.keys() {
                    if col.is_branch(k.as_str()) {
                        next.push(k);
                    }
                }
                apply_expanded(next, TreeExpandedChangeReason::Imperative)
            })
        };

        let reveal_fn: Rc<dyn Fn(&str)> = {
            let apply_expanded = apply_expanded.clone();
            let visible_focusable_keys = visible_focusable_keys.clone();
            let item_disabled = item_disabled.clone();
            Rc::new(move |target| {
                let col = collection.get_untracked();
                if !col.has(target) {
                    return;
                }
                let open = active_expanded.get_untracked();
                let missing: Vec<SharedString> = col
                    .ancestors(target)
                    .into_iter()
                    .filter(|anc| !open.contains(anc))
                    .collect();
                if !missing.is_empty() {
                    let mut next = open;
                    next.extend(missing);
                    apply_expanded(next, TreeExpandedChangeReason::Imperative);
                }
                let target_key = SharedString::from(target.to_owned());
                if props.focusable_when_disabled.get_untracked() || !item_disabled(target) {
                    cursor.set(Some(target_key.clone()));
                }
                let order = visible_focusable_keys();
                if let Some(idx) = order.iter().position(|k| k.as_str() == target) {
                    bring_row(idx);
                    cx.emit(TreeEvent::Highlight(TreeHighlight {
                        value: target_key,
                        index: idx,
                    }));
                }
                root.focus();
            })
        };

        let focus_fn: FocusTargetFn = {
            let visible_focusable_keys = visible_focusable_keys.clone();
            Rc::new(move |target| {
                if let Some(key) = target {
                    let order = visible_focusable_keys();
                    if let Some(found) = order.into_iter().find(|k| k.as_str() == key) {
                        cursor.set(Some(found));
                    }
                }
                root.focus();
            })
        };

        cx.methods(TreeApi {
            get_expanded: Rc::new(move || {
                active_expanded
                    .get_untracked()
                    .into_iter()
                    .map(|v| v.to_string())
                    .collect()
            }),
            set_expanded: apply_expanded,
            set_open: apply_open,
            expand_all: expand_all_fn,
            get_value: Rc::new(move || active_value.get_untracked()),
            set_values: apply_values,
            get_checked: Rc::new(move || active_checked.get_untracked()),
            set_checked: apply_checked,
            checked_state: Rc::new(move |key| {
                if !props.checkable.get_untracked() {
                    return TreeCheckedState::Unchecked;
                }
                checked_states
                    .get_untracked()
                    .get(key)
                    .copied()
                    .unwrap_or(TreeCheckedState::Unchecked)
            }),
            reveal: reveal_fn,
            focus: focus_fn,
        });
    }

    let ctx = TreeContext {
        collection,
        active_expanded,
        active_value,
        checked_states,
        mode: props.mode,
        checkable: props.checkable,
        keep_mounted: props.keep_mounted,
        current: props.current,
        loading: props.loading,
        failed: props.failed,
        pending: props.pending,
        tree_disabled: props.disabled,
        focused,
        cursor,
        registry,
        next_id,
        version,
        press,
        press_indicator,
        press_checkbox,
    };

    provide_context(ctx.clone());

    let root_view = view()
        .element_ref(&root)
        .role(AccessibilityRole::Tree)
        .optional_label(props.accessibility_label)
        .focusable(move || !props.disabled.get() || props.focusable_when_disabled.get())
        .accessibility_state(move || AccessibilityState {
            disabled: props.disabled.get(),
            ..AccessibilityState::default()
        })
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .flex_1();

    if has_children {
        return root_view.child(props.children).into_element();
    }

    let visible_rows =
        computed(move || visible_tree_rows(&data_items.get(), &active_expanded.get()));
    let render_item = props.render_item;

    let rows = virtual_list(
        move || visible_rows.with(Vec::len),
        move |at| {
            let ctx = ctx.clone();
            let row_data =
                computed(move || visible_rows.with(|rows| rows.get(at.index()).cloned()));
            let item_state = {
                let ctx = ctx.clone();
                computed(move || match row_data.get() {
                    Some(row) => ctx.item_state(row.item.value.as_str(), Some(&row.item)),
                    None => TreeItemState::default(),
                })
            };
            let checkable = ctx.checkable;
            let press = ctx.press.clone();
            row_shell(item_state, checkable, press, move || {
                if render_item.with_untracked(Option::is_some) {
                    dynamic(move || {
                        let s = item_state.get();
                        render_item
                            .get()
                            .map(|custom| custom.render(s.value.clone(), s).into_element())
                            .unwrap_or_else(|| view().into_element())
                    })
                    .into_element()
                } else {
                    default_row_content(&ctx, item_state)
                }
            })
        },
    )
    .keys(move || {
        visible_rows.with(|rows| {
            rows.iter()
                .map(|r| r.item.value.clone())
                .collect::<Vec<_>>()
        })
    })
    .viewport(ListViewport::Parent)
    .viewability(Viewability {
        item_visible_threshold: Some(IN_VIEW),
        ..Viewability::default()
    })
    .on_viewable_items_change(move |v: &ViewableItems| {
        viewable_range.replace(v.viewable);
        if let Some(range) = v.viewable
            && let Some(row) = pending_scroll_row.replace(None)
        {
            scroll_to(row, range);
        }
    })
    .element_ref(&list_ref)
    .header(props.header.place(|h| h))
    .empty(props.empty.place(|e| e));

    root_view
        .child(
            scroll()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .child(rows),
        )
        .into_element()
}

/// Props for [`TreeItem`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeItemProps {
    /// Unique value identifying this item inside the enclosing [`Tree`].
    pub value: Prop<SharedString>,
    /// Display and typeahead label used when no [`TreeItemLabel`] child provides text.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Marks this item as a branch even when no [`TreeGroup`] child is currently rendered.
    #[prop(default)]
    pub branch: Prop<bool>,
    /// Disables selection, checking, expansion, and action activation on this item.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Optional icon glyph name stored on this item's state.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Custom row renderer receiving [`TreeItemState`].
    pub render: Prop<Option<Renderer<TreeItemState>>>,
    /// Composable row parts (`TreeItemLabel`, `TreeItemIndicator`, `TreeItemCheckbox`) and optional
    /// nested [`TreeGroup`].
    pub children: Prop<Children>,
}

/// Composable item inside [`Tree`] or [`TreeGroup`].
#[component]
pub fn TreeItem(props: TreeItemProps) -> impl IntoElement {
    let ctx = use_context::<TreeContext>();
    let parent_ctx = use_context::<TreeParentContext>();
    let value = props.value.get_untracked();
    let has_group = signal(false);
    let label = computed(move || {
        let explicit = props.label.get();
        if explicit.is_empty() {
            props.value.get()
        } else {
            explicit
        }
    });
    let branch = computed(move || props.branch.get() || has_group.get());
    let disabled = computed(move || props.disabled.get());
    let icon = computed(move || props.icon.get());

    if let Some(ctx) = ctx.clone() {
        let reg_id = ctx.register(OmitIdRegisteredItem {
            value: value.clone(),
            parent: parent_ctx.map(|p| p.value),
            label,
            branch,
            disabled,
            icon,
        });
        let cleanup_ctx = ctx.clone();
        cleanup(move || cleanup_ctx.unregister(reg_id));
    }

    let state = {
        let ctx = ctx.clone();
        let value = value.clone();
        computed(move || match &ctx {
            Some(ctx) => ctx.item_state(value.as_str(), None),
            None => TreeItemState::default(),
        })
    };

    provide_context(TreeItemContext {
        value: value.clone(),
        label,
        state,
        has_group,
    });
    provide_context(TreeParentContext { value });

    let Some(ctx) = ctx else {
        return view().w_full().child(props.children).into_element();
    };

    let render_prop = props.render;
    let has_child_elements = !props.children.with_untracked(Children::is_empty);

    if !has_child_elements && render_prop.with_untracked(Option::is_none) {
        let checkable = ctx.checkable;
        let press = ctx.press.clone();
        return row_shell(state, checkable, press, move || {
            default_row_content(&ctx, state)
        });
    }

    if render_prop.with_untracked(Option::is_some) {
        let checkable = ctx.checkable;
        let press = ctx.press.clone();
        return view()
            .w_full()
            .child(row_shell(state, checkable, press, move || {
                dynamic(move || {
                    let s = state.get();
                    render_prop
                        .get()
                        .map(|r| r.render(s.value.clone(), s).into_element())
                        .unwrap_or_else(|| view().into_element())
                })
            }))
            .child(props.children)
            .into_element();
    }

    // Standard composed usage places inline row parts (`TreeItemIndicator`, `TreeItemCheckbox`,
    // `TreeItemLabel`) alongside a nested `TreeGroup`. Note: in NSH `Children` renders as a single
    // slot, so `TreeGroup` uses `role:group` inside a vertical wrapper when mixed with custom rows,
    // or a caller may put `TreeGroup` directly after a `TreeItem` body. Because `props.children`
    // can contain both inline parts and a `TreeGroup`, stacking `props.children` inside a column
    // inside `row_shell` vs outside matters: we render `props.children` inside the vertical
    // wrapper below a default header row OR inside the row itself? Let's keep inline parts in the
    // row and let `TreeGroup` carry its own indentation, OR render a row with `props.children` in
    // flex_col — wait: in `TreeItem`, `TreeItemLabel` / `Indicator` / `Checkbox` are direct
    // children of `TreeItem` AND `TreeGroup` is also a child of `TreeItem`. Since NSH `Children`
    // cannot filter child element types at runtime, giving `TreeItem` a `flex_row().flex_wrap()`
    // container vs separating header/group would put `TreeGroup` in the same `Children` container.
    // Making `TreeGroup` `w_full()` and `TreeItem` a `flex_col()` container whose row header wraps
    // non-group parts OR putting inline parts in a `TreeItem`'s row via `flex_row().flex_wrap()`
    // with `TreeGroup` having `w_full()` puts the inline parts on one line and `TreeGroup` on a
    // full-width line directly below!
    let checkable = ctx.checkable;
    let press = ctx.press.clone();
    let initial_value = state.get_untracked().value;
    let indent = move || px(8.0 + 12.0 * state.get().level.saturating_sub(1) as f32);

    view()
        .w_full()
        .child(
            view()
                .test_id(&format!("tree-row:{initial_value}"))
                .role(AccessibilityRole::TreeItem)
                .focusable(false)
                .label(move || state.get().label)
                .accessibility_level(move || state.get().level)
                .accessibility_state(move || {
                    let s = state.get();
                    AccessibilityState {
                        selected: s.selected,
                        disabled: s.disabled,
                        expanded: s.branch.then_some(s.expanded),
                        checked: checkable.get().then_some(s.checked.to_checked()),
                        current: s.current.then_some(AccessibilityCurrent::Page),
                        busy: s.loading || s.pending,
                        ..AccessibilityState::default()
                    }
                })
                .project_focused(move || state.get().focused)
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .w_full()
                .pl(indent)
                .pr_2()
                .py_1()
                .rounded(tokens::radius)
                .bg(move || tokens::row_fill(state.get().selected))
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(move |style| {
                    style.bg(move || {
                        let s = state.get();
                        if s.disabled {
                            tokens::row_fill(s.selected)
                        } else {
                            tokens::hover()
                        }
                    })
                })
                .focus_visible(tokens::focus_ring)
                .on_press(move |ev: &PressEvent| {
                    let key = state.get_untracked().value;
                    press(key, ev.modifiers, ev.clicks > 0);
                })
                .child(props.children),
        )
        .into_element()
}

/// Props for [`TreeGroup`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeGroupProps {
    /// Overrides [`TreeProps::keep_mounted`] for this branch's children.
    #[prop(default)]
    pub keep_mounted: Prop<Option<bool>>,
    /// Nested [`TreeItem`] children.
    pub children: Prop<Children>,
}

/// Nested group of child items belonging to the enclosing [`TreeItem`].
#[component]
pub fn TreeGroup(props: TreeGroupProps) -> impl IntoElement {
    let item_ctx = use_context::<TreeItemContext>();
    let tree_ctx = use_context::<TreeContext>();

    if let Some(item_ctx) = item_ctx.clone() {
        item_ctx.has_group.try_set(true);
        let reset_flag = item_ctx.has_group;
        cleanup(move || {
            reset_flag.try_set(false);
        });
    }

    let expanded = {
        let item_ctx = item_ctx.clone();
        computed(move || {
            item_ctx
                .as_ref()
                .is_some_and(|ctx| ctx.state.try_get().is_some_and(|s| s.expanded))
        })
    };

    let keep_mounted = computed(move || {
        props
            .keep_mounted
            .get()
            .unwrap_or_else(|| tree_ctx.as_ref().is_some_and(|ctx| ctx.keep_mounted.get()))
    });

    view()
        .role(AccessibilityRole::Group)
        .w_full()
        .accessibility_elements_hidden(move || !expanded.get())
        .style_when(move || !expanded.get(), |s| s.hidden())
        .child(when(
            move || expanded.get() || keep_mounted.get(),
            move || props.children,
        ))
}

/// Props for [`TreeItemLabel`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeItemLabelProps {
    /// Explicit label text overriding the enclosing [`TreeItem`]'s label.
    #[prop(default)]
    pub label: Prop<Option<SharedString>>,
    /// Custom content inside the label slot.
    pub children: Prop<Children>,
}

/// Label element inside a composable [`TreeItem`].
#[component]
pub fn TreeItemLabel(props: TreeItemLabelProps) -> impl IntoElement {
    let item_ctx = use_context::<TreeItemContext>();
    let has_children = !props.children.with_untracked(Children::is_empty);
    let tone_ctx = item_ctx.clone();
    let tone = move || {
        if tone_ctx
            .as_ref()
            .is_some_and(|c| c.state.try_get().is_some_and(|s| s.disabled))
        {
            tokens::muted_foreground()
        } else {
            tokens::foreground()
        }
    };

    if has_children {
        return view()
            .flex_row()
            .items_center()
            .text_color(tone)
            .child(props.children)
            .into_element();
    }

    let resolved = move || {
        props.label.get().unwrap_or_else(|| {
            item_ctx
                .as_ref()
                .and_then(|c| c.label.try_get())
                .unwrap_or_default()
        })
    };

    text(resolved).text_sm().text_color(tone).into_element()
}

/// Props for [`TreeItemIndicator`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeItemIndicatorProps {
    /// Optional custom indicator content replacing the default chevron icon.
    pub children: Prop<Children>,
}

/// Expand/collapse indicator inside a composable [`TreeItem`].
#[component]
pub fn TreeItemIndicator(props: TreeItemIndicatorProps) -> impl IntoElement {
    let tree_ctx = use_context::<TreeContext>();
    let item_ctx = use_context::<TreeItemContext>();
    let has_children = !props.children.with_untracked(Children::is_empty);

    let key = item_ctx
        .as_ref()
        .map(|c| c.value.clone())
        .unwrap_or_default();
    let press_key = key.clone();

    view()
        .test_id(&format!("tree-indicator:{key}"))
        .w(px(16.0))
        .h(px(16.0))
        .items_center()
        .justify_center()
        .on_press(move |ev: &PressEvent| {
            if let Some(tree_ctx) = &tree_ctx {
                (tree_ctx.press_indicator)(press_key.clone(), ev.modifiers);
            }
        })
        .child(if has_children {
            props.children.into_element()
        } else {
            dynamic(move || {
                let s = item_ctx
                    .as_ref()
                    .and_then(|c| c.state.try_get())
                    .unwrap_or_default();
                let tone = if s.disabled {
                    tokens::muted_foreground
                } else {
                    tokens::foreground
                };
                render_indicator_glyph(s.expanded, tone)
            })
            .into_element()
        })
}

/// Props for [`TreeItemCheckbox`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TreeItemCheckboxProps {
    /// Optional custom checkbox content replacing the default tri-state box.
    pub children: Prop<Children>,
}

/// Tri-state checkbox inside a composable [`TreeItem`].
#[component]
pub fn TreeItemCheckbox(props: TreeItemCheckboxProps) -> impl IntoElement {
    let tree_ctx = use_context::<TreeContext>();
    let item_ctx = use_context::<TreeItemContext>();
    let has_children = !props.children.with_untracked(Children::is_empty);

    let key = item_ctx
        .as_ref()
        .map(|c| c.value.clone())
        .unwrap_or_default();
    let press_key = key.clone();

    view()
        .test_id(&format!("tree-checkbox:{key}"))
        .items_center()
        .justify_center()
        .on_press(move |_: &PressEvent| {
            if let Some(tree_ctx) = &tree_ctx {
                (tree_ctx.press_checkbox)(press_key.clone());
            }
        })
        .child(if has_children {
            props.children.into_element()
        } else {
            dynamic(move || {
                let s = item_ctx
                    .as_ref()
                    .and_then(|c| c.state.try_get())
                    .unwrap_or_default();
                render_checkbox_box(s.checked, s.disabled)
            })
            .into_element()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(value: &str) -> SharedString {
        SharedString::from(value.to_owned())
    }

    fn sample_items() -> Vec<TreeItemData> {
        vec![
            TreeItemData::new("src", "src")
                .child(TreeItemData::new("src/lib.rs", "lib.rs"))
                .child(
                    TreeItemData::new("src/ui", "ui")
                        .child(TreeItemData::new("src/ui/tree.rs", "tree.rs"))
                        .child(TreeItemData::new("src/ui/button.rs", "button.rs")),
                ),
            TreeItemData::new("docs", "docs")
                .child(TreeItemData::new("docs/guide.md", "guide.md"))
                .child(TreeItemData::new("docs/old.md", "old.md").disabled(true)),
            TreeItemData::new("README.md", "README.md"),
        ]
    }

    #[test]
    fn tree_from_paths_groups_folders_before_files_and_supports_empty_folders() {
        let items = tree_from_paths(&[
            s("README.md"),
            s("src/ui/tree.rs"),
            s("src/lib.rs"),
            s("empty/"),
            s("src/ui/tree.rs"),
        ]);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].value, "src");
        assert!(items[0].is_branch());
        assert_eq!(items[1].value, "empty");
        assert!(items[1].is_branch());
        assert!(items[1].children.is_empty());
        assert_eq!(items[2].value, "README.md");
        assert!(!items[2].is_branch());

        assert_eq!(items[0].children.len(), 2);
        assert_eq!(items[0].children[0].value, "src/ui");
        assert_eq!(items[0].children[1].value, "src/lib.rs");
        assert_eq!(items[0].children[0].children.len(), 1);
    }

    #[test]
    fn collection_computes_levels_positions_ancestors_descendants_and_visible() {
        let mut nodes = tree_data_nodes(&sample_items());
        nodes.push(TreeCollectionNode::new("orphan", Some(s("missing")), false));
        nodes.push(TreeCollectionNode::new("src", Some(s("other")), false));
        let col = create_tree_collection(nodes);

        assert_eq!(col.size(), 10);
        assert_eq!(col.level("src"), 1);
        assert_eq!(col.level("src/ui/tree.rs"), 3);
        assert_eq!(col.parent("orphan"), None);
        assert_eq!(col.position("docs"), TreePosition { index: 2, size: 4 });
        assert_eq!(col.ancestors("src/ui/tree.rs"), vec![s("src"), s("src/ui")]);
        assert_eq!(
            col.descendants("src"),
            vec![
                s("src/lib.rs"),
                s("src/ui"),
                s("src/ui/tree.rs"),
                s("src/ui/button.rs")
            ]
        );
        assert!(col.is_branch("src/ui"));
        assert!(!col.is_branch("README.md"));

        assert_eq!(
            col.visible(&[]),
            vec![s("src"), s("docs"), s("README.md"), s("orphan")]
        );
        assert_eq!(
            col.visible(&[s("src")]),
            vec![
                s("src"),
                s("src/lib.rs"),
                s("src/ui"),
                s("docs"),
                s("README.md"),
                s("orphan")
            ]
        );
        // Collapsed ancestor hides expanded child branch.
        assert_eq!(
            col.visible(&[s("src/ui")]),
            vec![s("src"), s("docs"), s("README.md"), s("orphan")]
        );
    }

    #[test]
    fn visible_tree_rows_tracks_level_parent_and_index() {
        let rows = visible_tree_rows(&sample_items(), &[s("src")]);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].item.value, "src");
        assert_eq!((rows[0].level, rows[0].index), (1, 0));
        assert_eq!(rows[1].item.value, "src/lib.rs");
        assert_eq!(rows[1].parent, Some(s("src")));
        assert_eq!((rows[1].level, rows[1].index), (2, 1));
        assert_eq!(rows[4].item.value, "README.md");
        assert_eq!((rows[4].level, rows[4].index), (1, 4));
    }

    #[test]
    fn checked_states_and_toggling_honor_all_strategies_and_shielded_leaves() {
        let col = create_tree_collection(tree_data_nodes(&sample_items()));

        // Leaf strategy with partial check makes ancestors indeterminate.
        let checked = vec![s("src/ui/tree.rs")];
        let states = tree_checked_states(&col, &checked, TreeCheckStrategy::Leaf);
        assert_eq!(
            states.get("src/ui/tree.rs"),
            Some(&TreeCheckedState::Checked)
        );
        assert_eq!(states.get("src/ui"), Some(&TreeCheckedState::Indeterminate));
        assert_eq!(states.get("src"), Some(&TreeCheckedState::Indeterminate));

        // Toggling `src/ui` checks both of its leaves; checking `src/lib.rs` then completes `src`.
        let next = toggle_tree_checked(&col, &checked, "src/ui", TreeCheckStrategy::Leaf, |_| true);
        assert_eq!(next, vec![s("src/ui/tree.rs"), s("src/ui/button.rs")]);

        let full_src =
            toggle_tree_checked(&col, &next, "src/lib.rs", TreeCheckStrategy::Trunk, |_| {
                true
            });
        assert_eq!(full_src, vec![s("src")]);

        let as_branches = toggle_tree_checked(
            &col,
            &[s("src")],
            "README.md",
            TreeCheckStrategy::Branch,
            |_| true,
        );
        assert_eq!(
            as_branches,
            vec![
                s("src"),
                s("src/lib.rs"),
                s("src/ui"),
                s("src/ui/tree.rs"),
                s("src/ui/button.rs"),
                s("README.md")
            ]
        );

        // Shielded disabled leaf inside `docs` stays untouched when toggling `docs`.
        let docs_checked = toggle_tree_checked(&col, &[], "docs", TreeCheckStrategy::Leaf, |k| {
            k != "docs/old.md"
        });
        assert_eq!(docs_checked, vec![s("docs/guide.md")]);
        // Pressing `docs` again unchecks `docs/guide.md` because every checkable leaf is checked.
        let docs_unchecked =
            toggle_tree_checked(&col, &docs_checked, "docs", TreeCheckStrategy::Leaf, |k| {
                k != "docs/old.md"
            });
        assert!(docs_unchecked.is_empty());

        // Independent strategy does not cascade.
        let indep = toggle_tree_checked(
            &col,
            &[s("src")],
            "src/ui",
            TreeCheckStrategy::Independent,
            |_| true,
        );
        assert_eq!(indep, vec![s("src"), s("src/ui")]);
        let indep_states = tree_checked_states(&col, &indep, TreeCheckStrategy::Independent);
        assert_eq!(indep_states.get("src/lib.rs"), None);
    }
}
