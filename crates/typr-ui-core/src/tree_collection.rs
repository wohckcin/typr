//! The tree's collection and checked-state logic: a structural lookup table over keyed nodes, the
//! visible-row walk, and tri-state checking under each strategy.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::Key;

/// How many items can be selected at once, matching `TreeMode` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TreeActivation {
    /// Arrow keys only move highlight/focus; Enter, Space, or pressing selects.
    #[default]
    Manual,
    /// Arrow keys and typeahead immediately select the focused item when `mode == Single`.
    Automatic,
}

/// Which items the tree's `checked` value and its checked-change event report when `checkable`,
/// matching `TreeCheckStrategy` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TreeCheckedState {
    /// Not checked.
    #[default]
    Unchecked,
    /// Fully checked.
    Checked,
    /// Partially checked (some, not all, descendant leaves are checked).
    Indeterminate,
}

#[cfg(feature = "nsh")]
impl TreeCheckedState {
    /// Converts to [`nsh_core::Checked`] for platform accessibility state.
    pub fn to_checked(self) -> nsh_core::Checked {
        match self {
            Self::Unchecked => nsh_core::Checked::False,
            Self::Checked => nsh_core::Checked::True,
            Self::Indeterminate => nsh_core::Checked::Mixed,
        }
    }
}

/// Why expanded branches changed, matching `TreeExpandedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TreeExpandedChangeReason {
    /// A branch row was pressed or activated with Enter.
    #[default]
    ItemPress,
    /// A branch's disclosure indicator was pressed.
    TriggerPress,
    /// Keyboard arrow keys or `*` (`shift+8`) expanded/collapsed.
    ListNavigation,
    /// Changed via `TreeApi` or `current` auto-reveal.
    Imperative,
}

/// Why the tree's selection changed, matching `TreeValueChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TreeValueChangeReason {
    /// An item was pressed, or selected with Enter/Space.
    #[default]
    ItemPress,
    /// Keyboard navigation or typeahead updated selection (or `Automatic` activation).
    ListNavigation,
    /// Changed via `TreeApi`.
    Imperative,
}

/// Why checked items changed, matching `TreeCheckedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TreeCheckedChangeReason {
    /// A checkbox or Space key toggled a checked state.
    #[default]
    ItemPress,
    /// Changed via `TreeApi`.
    Imperative,
}

/// One node of a [`TreeCollection`], matching `TreeCollectionNode` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeCollectionNode {
    /// Unique node key.
    pub key: Key,
    /// Parent node key, or `None` at the top level.
    pub parent: Option<Key>,
    /// Whether this node is a branch even if no child nodes are currently listed.
    pub branch: bool,
}

impl TreeCollectionNode {
    /// Constructs a [`TreeCollectionNode`].
    pub fn new(key: impl Into<Key>, parent: Option<Key>, branch: bool) -> Self {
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
    parent: Option<Key>,
    children: Vec<Key>,
    branch: bool,
    index: usize,
}

/// Pure structural lookup table for a tree, matching `createTreeCollection` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeCollection {
    roots: Vec<Key>,
    entries: HashMap<Key, CollectionEntry>,
}

/// Builds a [`TreeCollection`] from nodes in parent-before-child order.
pub fn create_tree_collection(
    nodes: impl IntoIterator<Item = TreeCollectionNode>,
) -> TreeCollection {
    let mut order: Vec<Key> = Vec::new();
    let mut entries: HashMap<Key, CollectionEntry> = HashMap::new();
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

    let mut roots: Vec<Key> = Vec::new();
    for key in &order {
        let raw_parent = entries.get(key).and_then(|e| e.parent.clone());
        let resolved_parent = raw_parent.filter(|p| p != key && entries.contains_key(p.as_ref()));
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
    pub fn parent(&self, key: &str) -> Option<&Key> {
        self.entries
            .get(key)
            .and_then(|entry| entry.parent.as_ref())
    }

    /// Returns the direct child keys of `key`, or top-level keys when `key` is `None`.
    pub fn children(&self, key: Option<&str>) -> &[Key] {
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
    pub fn ancestors(&self, key: &str) -> Vec<Key> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(key);
        let mut cursor = self.parent(key);
        while let Some(up) = cursor {
            if !seen.insert(up.as_ref()) {
                break;
            }
            found.push(up.clone());
            cursor = self.parent(up.as_ref());
        }
        found.reverse();
        found
    }

    fn walk<'a>(
        &'a self,
        parent: Option<&str>,
        enter: &impl Fn(&str) -> bool,
        seen: &mut HashSet<&'a str>,
        into: &mut Vec<Key>,
    ) {
        for child in self.children(parent) {
            if !seen.insert(child.as_ref()) {
                continue;
            }
            into.push(child.clone());
            if enter(child.as_ref()) {
                self.walk(Some(child.as_ref()), enter, seen, into);
            }
        }
    }

    /// Returns all descendant keys under `key` in depth-first pre-order.
    pub fn descendants(&self, key: &str) -> Vec<Key> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(key);
        self.walk(Some(key), &|_| true, &mut seen, &mut out);
        out
    }

    /// Returns all keys in depth-first pre-order.
    pub fn keys(&self) -> Vec<Key> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(None, &|_| true, &mut seen, &mut out);
        out
    }

    /// Returns visible keys in display order when branches in `expanded` are open.
    pub fn visible(&self, expanded: &[Key]) -> Vec<Key> {
        let open: HashSet<&str> = expanded.iter().map(AsRef::<str>::as_ref).collect();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(None, &|k| open.contains(k), &mut seen, &mut out);
        out
    }
}

/// A node of a data-driven tree: the input to [`tree_data_nodes`] and [`visible_tree_rows`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeNode {
    /// Unique identifier for this node across the tree.
    pub key: Key,
    /// Text displayed in the row.
    pub label: Rc<str>,
    /// Marks the node as a branch even when `children` is empty (e.g. lazy loading).
    pub branch: bool,
    /// Prevents selection, checking, expansion, and action activation.
    pub disabled: bool,
    /// Nested child nodes.
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// Creates a leaf node.
    pub fn new(key: impl Into<Key>, label: impl Into<Rc<str>>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Returns `true` if this node has children or was marked as a branch.
    pub fn is_branch(&self) -> bool {
        self.branch || !self.children.is_empty()
    }
}

/// Converts nested [`TreeNode`]s into flat [`TreeCollectionNode`] records, parents before children.
pub fn tree_data_nodes(items: &[TreeNode]) -> Vec<TreeCollectionNode> {
    fn push(items: &[TreeNode], parent: Option<&Key>, into: &mut Vec<TreeCollectionNode>) {
        for item in items {
            into.push(TreeCollectionNode::new(
                item.key.clone(),
                parent.cloned(),
                item.is_branch(),
            ));
            if !item.children.is_empty() {
                push(&item.children, Some(&item.key), into);
            }
        }
    }
    let mut nodes = Vec::new();
    push(items, None, &mut nodes);
    nodes
}

/// Builds hierarchical [`TreeNode`]s from slash-separated paths, folders before files.
///
/// A trailing `/` marks an empty folder (`branch: true`).
pub fn tree_from_paths(paths: &[Key]) -> Vec<TreeNode> {
    fn ensure_folder<'a>(
        into: &'a mut Vec<TreeNode>,
        prefix: &str,
        segment: &str,
    ) -> &'a mut Vec<TreeNode> {
        let idx = if let Some(pos) = into.iter().position(|item| &*item.key == prefix) {
            into[pos].branch = true;
            pos
        } else {
            into.push(TreeNode {
                branch: true,
                ..TreeNode::new(prefix, segment)
            });
            into.len() - 1
        };
        &mut into[idx].children
    }

    fn folders_first(items: Vec<TreeNode>) -> Vec<TreeNode> {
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

    let mut top: Vec<TreeNode> = Vec::new();
    for path in paths {
        let raw: &str = path;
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
            } else if !into.iter().any(|item| *item.key == *prefix) {
                into.push(TreeNode::new(prefix.as_str(), *segment));
            }
        }
    }

    folders_first(top)
}

/// One visible row produced by [`visible_tree_rows`], matching `TreeRow` in `ui-sdk`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeRow {
    /// Original node.
    pub item: TreeNode,
    /// Parent key, or `None` for top-level rows.
    pub parent: Option<Key>,
    /// 1-based nesting depth.
    pub level: usize,
    /// 0-based visible row index.
    pub index: usize,
}

/// Returns the flat list of visible rows in display order when `expanded` branches are open.
pub fn visible_tree_rows(items: &[TreeNode], expanded: &[Key]) -> Vec<TreeRow> {
    fn walk(
        list: &[TreeNode],
        parent: Option<&Key>,
        level: usize,
        open: &HashSet<&str>,
        into: &mut Vec<TreeRow>,
    ) {
        for item in list {
            let index = into.len();
            let expanded_here = item.is_branch() && open.contains(&*item.key);
            into.push(TreeRow {
                item: item.clone(),
                parent: parent.cloned(),
                level,
                index,
            });
            if expanded_here && !item.children.is_empty() {
                walk(&item.children, Some(&item.key), level + 1, open, into);
            }
        }
    }

    let open: HashSet<&str> = expanded.iter().map(|key| &**key).collect();
    let mut rows = Vec::new();
    walk(items, None, 1, &open, &mut rows);
    rows
}

fn is_collection_leaf(tree: &TreeCollection, key: &str) -> bool {
    tree.children(Some(key)).is_empty()
}

fn checked_leaves(tree: &TreeCollection, value: &[Key]) -> HashSet<Key> {
    let mut leaves = HashSet::new();
    for key in value {
        if !tree.has(key.as_ref()) {
            continue;
        }
        if is_collection_leaf(tree, key.as_ref()) {
            leaves.insert(key.clone());
        } else {
            for below in tree.descendants(key.as_ref()) {
                if is_collection_leaf(tree, below.as_ref()) {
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
    checked: &[Key],
    strategy: TreeCheckStrategy,
) -> HashMap<Key, TreeCheckedState> {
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
        key: &Key,
        leaves: &HashSet<Key>,
        states: &mut HashMap<Key, TreeCheckedState>,
    ) -> (usize, usize) {
        if is_collection_leaf(tree, key.as_ref()) {
            let is_checked = leaves.contains(key);
            if is_checked {
                states.insert(key.clone(), TreeCheckedState::Checked);
            }
            return (1, usize::from(is_checked));
        }
        let mut total = 0;
        let mut checked_count = 0;
        for child in tree.children(Some(key.as_ref())) {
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
    checked: &[Key],
    key: &str,
    strategy: TreeCheckStrategy,
    checkable: impl Fn(&str) -> bool,
) -> Vec<Key> {
    if !checkable(key) {
        return checked.to_vec();
    }
    if strategy == TreeCheckStrategy::Independent {
        if checked.iter().any(|existing| existing.as_ref() == key) {
            return checked
                .iter()
                .filter(|existing| existing.as_ref() != key)
                .cloned()
                .collect();
        }
        let mut next = checked.to_vec();
        next.push(Key::from(key));
        return next;
    }

    let mut leaves = checked_leaves(tree, checked);
    let below: Vec<Key> = if is_collection_leaf(tree, key) {
        vec![Key::from(key)]
    } else {
        tree.descendants(key)
            .into_iter()
            .filter(|node| is_collection_leaf(tree, node.as_ref()))
            .collect()
    };
    let depth = tree.ancestors(key).len() + 1;
    let affected: Vec<Key> = below
        .into_iter()
        .filter(|leaf| {
            checkable(leaf.as_ref())
                && tree
                    .ancestors(leaf.as_ref())
                    .into_iter()
                    .skip(depth)
                    .all(|ancestor| checkable(ancestor.as_ref()))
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

    let leaf_vec: Vec<Key> = leaves.iter().cloned().collect();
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
                tree.parent(k.as_ref())
                    .is_none_or(|p| states.get(p) != Some(&TreeCheckedState::Checked))
            })
            .collect(),
        TreeCheckStrategy::Independent => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(value: &str) -> Key {
        Key::from(value)
    }

    fn node(key: &str, label: &str) -> TreeNode {
        TreeNode::new(key, label)
    }

    trait Build {
        fn child(self, child: TreeNode) -> TreeNode;
        fn disabled(self, disabled: bool) -> TreeNode;
    }

    impl Build for TreeNode {
        fn child(mut self, child: TreeNode) -> TreeNode {
            self.children.push(child);
            self
        }
        fn disabled(mut self, disabled: bool) -> TreeNode {
            self.disabled = disabled;
            self
        }
    }

    fn sample_items() -> Vec<TreeNode> {
        vec![
            node("src", "src")
                .child(node("src/lib.rs", "lib.rs"))
                .child(
                    node("src/ui", "ui")
                        .child(node("src/ui/tree.rs", "tree.rs"))
                        .child(node("src/ui/button.rs", "button.rs")),
                ),
            node("docs", "docs")
                .child(node("docs/guide.md", "guide.md"))
                .child(node("docs/old.md", "old.md").disabled(true)),
            node("README.md", "README.md"),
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
        assert_eq!(&*items[0].key, "src");
        assert!(items[0].is_branch());
        assert_eq!(&*items[1].key, "empty");
        assert!(items[1].is_branch());
        assert!(items[1].children.is_empty());
        assert_eq!(&*items[2].key, "README.md");
        assert!(!items[2].is_branch());

        assert_eq!(items[0].children.len(), 2);
        assert_eq!(&*items[0].children[0].key, "src/ui");
        assert_eq!(&*items[0].children[1].key, "src/lib.rs");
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
        assert_eq!(&*rows[0].item.key, "src");
        assert_eq!((rows[0].level, rows[0].index), (1, 0));
        assert_eq!(&*rows[1].item.key, "src/lib.rs");
        assert_eq!(rows[1].parent, Some(s("src")));
        assert_eq!((rows[1].level, rows[1].index), (2, 1));
        assert_eq!(&*rows[4].item.key, "README.md");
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
