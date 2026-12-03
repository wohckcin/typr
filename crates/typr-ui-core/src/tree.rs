//! The tree's behaviour without a toolkit: keystrokes (as intents), presses and imperative calls
//! become value, expanded and checked changes plus where keyboard focus goes. The `Tree` component
//! in typr-ui binds the keymap, syncs props in, and turns each [`Outcome`] into its events.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::attrs::{Attrs, KeyIntent, Role};
use crate::change::{Change, Controllable, Key, Outcome};
use crate::roving_focus::{Move, step};
use crate::selection::{self, dedup_preserve, normalize};
use crate::tree_collection::{
    TreeActivation, TreeCheckStrategy, TreeCheckedChangeReason, TreeCheckedState, TreeCollection,
    TreeExpandedChangeReason, TreeMode, TreeNode, TreeValueChangeReason, create_tree_collection,
    toggle_tree_checked, tree_checked_states, tree_data_nodes,
};
use crate::typeahead::Typeahead;

/// How long typed characters keep building one typeahead query.
pub const TYPEAHEAD_RESET_MS: u64 = 1000;

/// What the tree's owner decides: controlled values (`Some`) or their defaults, and behaviour flags.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeOptions {
    pub value: Option<Vec<Key>>,
    pub default_value: Vec<Key>,
    pub expanded: Option<Vec<Key>>,
    pub default_expanded: Vec<Key>,
    pub checked: Option<Vec<Key>>,
    pub default_checked: Vec<Key>,
    pub mode: TreeMode,
    pub check_strategy: TreeCheckStrategy,
    pub activation: TreeActivation,
    /// Disables every item.
    pub disabled: bool,
    /// Right is "into" (left-to-right layouts); right-to-left layouts flip the horizontal keys.
    pub horizontal_forward_key_is_right: bool,
    /// Items carry tri-state checkboxes, and Space checks rather than selects.
    pub checkable: bool,
    /// Disabled items still take keyboard focus.
    pub focusable_when_disabled: bool,
    /// Pressing a branch row toggles it.
    pub expand_on_press: bool,
    /// Items whose action is still running; pressing them again does nothing.
    pub pending: Vec<Key>,
}

impl Default for TreeOptions {
    fn default() -> Self {
        Self {
            value: None,
            default_value: Vec::new(),
            expanded: None,
            default_expanded: Vec::new(),
            checked: None,
            default_checked: Vec::new(),
            mode: TreeMode::default(),
            check_strategy: TreeCheckStrategy::default(),
            activation: TreeActivation::default(),
            disabled: false,
            horizontal_forward_key_is_right: true,
            checkable: false,
            focusable_when_disabled: true,
            expand_on_press: true,
            pending: Vec::new(),
        }
    }
}

/// One keystroke of the tree's keymap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeIntent {
    Down,
    Up,
    ExtendDown,
    ExtendUp,
    Home,
    End,
    ExtendHome,
    ExtendEnd,
    /// Expands a collapsed branch, or steps into an open one.
    Forward,
    /// Collapses an open branch, or steps out to the parent.
    Backward,
    /// Expands the branch and every branch below it.
    DeepForward,
    /// Collapses the branch and every branch below it.
    DeepBackward,
    ExpandSiblings,
    SelectAll,
    Activate,
    Toggle,
    ExtendToggle,
    Char(char),
}

impl KeyIntent for TreeIntent {
    fn repeats(self) -> bool {
        matches!(
            self,
            Self::Down
                | Self::Up
                | Self::ExtendDown
                | Self::ExtendUp
                | Self::Forward
                | Self::Backward
        )
    }

    fn focus_key(self) -> bool {
        !matches!(self, Self::Char(_))
    }
}

/// Modifier keys held during a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub cmd: bool,
    pub alt: bool,
}

/// What the tree reports.
#[derive(Clone, Debug, PartialEq)]
pub enum TreeChange {
    Value(Change<Vec<Key>, TreeValueChangeReason>),
    Expanded(Change<Vec<Key>, TreeExpandedChangeReason>),
    Checked(Change<Vec<Key>, TreeCheckedChangeReason>),
    /// An enabled, idle item was pressed or activated with Enter.
    Action(Key),
    /// Keyboard focus or a reveal landed on an item.
    Highlight(Key),
}

macro_rules! tree_keymap {
    ($forward:literal, $backward:literal, $deep_forward:literal, $deep_backward:literal) => {
        &[
            ("down", TreeIntent::Down),
            ("up", TreeIntent::Up),
            ("shift+down", TreeIntent::ExtendDown),
            ("shift+up", TreeIntent::ExtendUp),
            ("home", TreeIntent::Home),
            ("end", TreeIntent::End),
            ("mod+shift+home", TreeIntent::ExtendHome),
            ("mod+shift+end", TreeIntent::ExtendEnd),
            ($forward, TreeIntent::Forward),
            ($backward, TreeIntent::Backward),
            ($deep_forward, TreeIntent::DeepForward),
            ($deep_backward, TreeIntent::DeepBackward),
            // `*`
            ("shift+8", TreeIntent::ExpandSiblings),
            ("mod+a", TreeIntent::SelectAll),
            ("enter", TreeIntent::Activate),
            ("space", TreeIntent::Toggle),
            ("shift+space", TreeIntent::ExtendToggle),
            ("a", TreeIntent::Char('a')),
            ("b", TreeIntent::Char('b')),
            ("c", TreeIntent::Char('c')),
            ("d", TreeIntent::Char('d')),
            ("e", TreeIntent::Char('e')),
            ("f", TreeIntent::Char('f')),
            ("g", TreeIntent::Char('g')),
            ("h", TreeIntent::Char('h')),
            ("i", TreeIntent::Char('i')),
            ("j", TreeIntent::Char('j')),
            ("k", TreeIntent::Char('k')),
            ("l", TreeIntent::Char('l')),
            ("m", TreeIntent::Char('m')),
            ("n", TreeIntent::Char('n')),
            ("o", TreeIntent::Char('o')),
            ("p", TreeIntent::Char('p')),
            ("q", TreeIntent::Char('q')),
            ("r", TreeIntent::Char('r')),
            ("s", TreeIntent::Char('s')),
            ("t", TreeIntent::Char('t')),
            ("u", TreeIntent::Char('u')),
            ("v", TreeIntent::Char('v')),
            ("w", TreeIntent::Char('w')),
            ("x", TreeIntent::Char('x')),
            ("y", TreeIntent::Char('y')),
            ("z", TreeIntent::Char('z')),
            ("0", TreeIntent::Char('0')),
            ("1", TreeIntent::Char('1')),
            ("2", TreeIntent::Char('2')),
            ("3", TreeIntent::Char('3')),
            ("4", TreeIntent::Char('4')),
            ("5", TreeIntent::Char('5')),
            ("6", TreeIntent::Char('6')),
            ("7", TreeIntent::Char('7')),
            ("8", TreeIntent::Char('8')),
            ("9", TreeIntent::Char('9')),
        ]
    };
}

static LTR_KEYMAP: &[(&str, TreeIntent)] = tree_keymap!("right", "left", "alt+right", "alt+left");
static RTL_KEYMAP: &[(&str, TreeIntent)] = tree_keymap!("left", "right", "alt+left", "alt+right");

struct Item {
    label: Rc<str>,
    disabled: bool,
}

/// A tree's selection, expansion, checks, keyboard cursor and typeahead.
pub struct TreePrimitive {
    opts: TreeOptions,
    collection: TreeCollection,
    items: HashMap<Key, Item>,
    value: Controllable<Vec<Key>>,
    expanded: Controllable<Vec<Key>>,
    checked: Controllable<Vec<Key>>,
    cursor: Option<Key>,
    anchor: Option<Key>,
    typeahead: Typeahead,
}

impl TreePrimitive {
    pub fn new(nodes: Vec<TreeNode>, opts: TreeOptions) -> Self {
        let mode = opts.mode;
        let mut tree = Self {
            value: Controllable::new(
                opts.value.clone().map(|v| normalize(v, mode)),
                normalize(opts.default_value.clone(), mode),
            ),
            expanded: Controllable::new(
                opts.expanded.clone().map(dedup_preserve),
                dedup_preserve(opts.default_expanded.clone()),
            ),
            checked: Controllable::new(
                opts.checked.clone().map(dedup_preserve),
                dedup_preserve(opts.default_checked.clone()),
            ),
            opts,
            collection: TreeCollection::default(),
            items: HashMap::new(),
            cursor: None,
            anchor: None,
            typeahead: Typeahead::new(TYPEAHEAD_RESET_MS),
        };
        tree.set_nodes(&nodes);
        tree
    }

    /// Replaces the items, keeping selection, expansion, checks and the cursor by key.
    pub fn set_nodes(&mut self, nodes: &[TreeNode]) {
        fn index(nodes: &[TreeNode], items: &mut HashMap<Key, Item>) {
            for node in nodes {
                items.entry(node.key.clone()).or_insert_with(|| Item {
                    label: node.label.clone(),
                    disabled: node.disabled,
                });
                index(&node.children, items);
            }
        }
        self.collection = create_tree_collection(tree_data_nodes(nodes));
        self.items.clear();
        index(nodes, &mut self.items);
    }

    /// Follows the owner's latest options; a controlled value replaces the held one.
    pub fn sync(&mut self, mut opts: TreeOptions) {
        let mode = opts.mode;
        self.value
            .sync(opts.value.take().map(|v| normalize(v, mode)));
        self.expanded.sync(opts.expanded.take().map(dedup_preserve));
        self.checked.sync(opts.checked.take().map(dedup_preserve));
        self.opts = opts;
    }

    /// Moves the keyboard cursor without reporting anything (the owner placed it).
    pub fn set_cursor(&mut self, key: Option<Key>) {
        self.cursor = key;
    }

    pub fn cursor(&self) -> Option<&Key> {
        self.cursor.as_ref()
    }

    pub fn value(&self) -> &[Key] {
        self.value.get()
    }

    pub fn expanded(&self) -> &[Key] {
        self.expanded.get()
    }

    pub fn checked(&self) -> &[Key] {
        self.checked.get()
    }

    pub fn keymap(&self) -> &'static [(&'static str, TreeIntent)] {
        if self.opts.horizontal_forward_key_is_right {
            LTR_KEYMAP
        } else {
            RTL_KEYMAP
        }
    }

    /// The shown items keyboard focus can land on, in display order.
    pub fn order(&self) -> Vec<Key> {
        self.collection
            .visible(self.expanded.get())
            .into_iter()
            .filter(|k| self.focusable(k))
            .collect()
    }

    /// Where the cursor belongs now: where it is if still shown, else the nearest shown ancestor
    /// (a collapsed one first), else `current`, the first shown selected item, or the first item.
    pub fn resting_cursor(&self, current: Option<&Key>) -> Option<Key> {
        let order = self.order();
        if let Some(cursor) = &self.cursor {
            if order.contains(cursor) {
                return Some(cursor.clone());
            }
            let ancestors = self.collection.ancestors(cursor);
            if let Some(up) = ancestors
                .iter()
                .find(|a| !self.is_expanded(a) && order.contains(a))
                .or_else(|| ancestors.iter().rev().find(|a| order.contains(a)))
            {
                return Some(up.clone());
            }
        }
        current
            .filter(|c| order.contains(c))
            .or_else(|| self.value.get().iter().find(|v| order.contains(v)))
            .or(order.first())
            .cloned()
    }

    pub fn key(&mut self, intent: TreeIntent, now_ms: u64) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        let multiple = self.opts.mode == TreeMode::Multiple;
        match intent {
            TreeIntent::Down | TreeIntent::Up => {
                let m = if intent == TreeIntent::Down {
                    Move::Next
                } else {
                    Move::Prev
                };
                if let Some(target) = self.adjacent(m) {
                    self.go(target, &mut out);
                }
            }
            TreeIntent::ExtendDown | TreeIntent::ExtendUp => {
                let m = if intent == TreeIntent::ExtendDown {
                    Move::Next
                } else {
                    Move::Prev
                };
                let from = self.cursor.clone();
                if let Some(target) = self.adjacent(m) {
                    self.highlight(target.clone(), &mut out);
                    if multiple {
                        self.extend_to(
                            &target,
                            from,
                            TreeValueChangeReason::ListNavigation,
                            &mut out,
                        );
                    }
                }
            }
            TreeIntent::Home | TreeIntent::End => {
                let order = self.order();
                let edge = if intent == TreeIntent::Home {
                    order.first()
                } else {
                    order.last()
                };
                if let Some(target) = edge.cloned() {
                    self.go(target, &mut out);
                }
            }
            TreeIntent::ExtendHome | TreeIntent::ExtendEnd => {
                let order = self.order();
                let edge = if intent == TreeIntent::ExtendHome {
                    order.first()
                } else {
                    order.last()
                };
                if let Some(target) = edge.cloned() {
                    let from = self.cursor.clone();
                    self.highlight(target.clone(), &mut out);
                    if multiple {
                        self.extend_to(
                            &target,
                            from,
                            TreeValueChangeReason::ListNavigation,
                            &mut out,
                        );
                    }
                }
            }
            TreeIntent::Forward => self.forward(&mut out),
            TreeIntent::Backward => self.backward(&mut out),
            TreeIntent::DeepForward => self.deep(true, &mut out),
            TreeIntent::DeepBackward => self.deep(false, &mut out),
            TreeIntent::ExpandSiblings => self.expand_siblings(&mut out),
            TreeIntent::SelectAll => {
                if multiple {
                    let enabled = selection::all(&self.order(), |k| !self.is_disabled(k));
                    let all_selected =
                        !enabled.is_empty() && enabled.iter().all(|k| self.value.get().contains(k));
                    let next = if all_selected { Vec::new() } else { enabled };
                    self.request_value(next, TreeValueChangeReason::ListNavigation, &mut out);
                }
            }
            TreeIntent::Activate => {
                if let Some(key) = self.cursor_or_first() {
                    return self.press(&key, Modifiers::default());
                }
            }
            TreeIntent::Toggle => self.toggle(now_ms, &mut out),
            TreeIntent::ExtendToggle => {
                if !self.opts.checkable
                    && multiple
                    && let Some(key) = self.cursor_or_first()
                {
                    self.extend_to(
                        &key,
                        Some(key.clone()),
                        TreeValueChangeReason::ItemPress,
                        &mut out,
                    );
                }
            }
            TreeIntent::Char(ch) => {
                let labels: Vec<(Key, Rc<str>, bool)> = self
                    .order()
                    .into_iter()
                    .map(|k| {
                        let label = self
                            .items
                            .get(&k)
                            .map_or_else(|| k.clone(), |i| i.label.clone());
                        let disabled = self.is_disabled(&k);
                        (k, label, disabled)
                    })
                    .collect();
                let from = self.cursor.clone();
                if let Some(target) = self.typeahead.push(ch, now_ms, &labels, from.as_ref()) {
                    self.go(target, &mut out);
                }
            }
        }
        out
    }

    /// A press on an item's row (pointer, or Enter).
    pub fn press(&mut self, key: &Key, modifiers: Modifiers) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        if !self.focusable(key) {
            return out;
        }
        self.set_focus(key.clone(), &mut out);
        if self.is_disabled(key) || self.opts.pending.contains(key) {
            return out;
        }
        let mode = self.opts.mode;
        let reason = TreeValueChangeReason::ItemPress;
        if mode == TreeMode::Multiple && modifiers.shift {
            self.extend_to(key, None, reason, &mut out);
        } else if mode == TreeMode::Multiple
            || (mode == TreeMode::Single && (modifiers.ctrl || modifiers.cmd))
        {
            // Single mode keeps the first of the toggled list, so a modified press on another item
            // leaves the selection alone, as the tree always has.
            let mut next = self.value.get().to_vec();
            match next.iter().position(|v| v == key) {
                Some(pos) => {
                    next.remove(pos);
                }
                None => next.push(key.clone()),
            }
            self.anchor = Some(key.clone());
            self.request_value(next, reason, &mut out);
        } else if mode == TreeMode::Single {
            self.anchor = Some(key.clone());
            self.request_value(vec![key.clone()], reason, &mut out);
        }
        if self.collection.is_branch(key) && self.opts.expand_on_press {
            let open = self.is_expanded(key);
            self.set_open_into(key, !open, TreeExpandedChangeReason::ItemPress, &mut out);
        }
        out.events.push(TreeChange::Action(key.clone()));
        out
    }

    /// A press on a branch's disclosure indicator; with `alt` it opens or closes the whole subtree.
    pub fn press_indicator(&mut self, key: &Key, alt: bool) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        if !self.focusable(key) {
            return out;
        }
        self.set_focus(key.clone(), &mut out);
        if self.is_disabled(key) || !self.collection.is_branch(key) {
            return out;
        }
        let open = self.is_expanded(key);
        let reason = TreeExpandedChangeReason::TriggerPress;
        if alt {
            let subtree: Vec<Key> = std::iter::once(key.clone())
                .chain(
                    self.collection
                        .descendants(key)
                        .into_iter()
                        .filter(|d| self.collection.is_branch(d) && !self.is_disabled(d)),
                )
                .collect();
            let current = self.expanded.get();
            let next = if open {
                current
                    .iter()
                    .filter(|k| !subtree.contains(k))
                    .cloned()
                    .collect()
            } else {
                current.iter().cloned().chain(subtree).collect()
            };
            self.request_expanded(next, reason, &mut out);
        } else {
            self.set_open_into(key, !open, reason, &mut out);
        }
        out
    }

    /// A press on an item's checkbox.
    pub fn press_checkbox(&mut self, key: &Key) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        if !self.focusable(key) {
            return out;
        }
        self.set_focus(key.clone(), &mut out);
        self.toggle_checked(key, TreeCheckedChangeReason::ItemPress, &mut out);
        out
    }

    pub fn set_value(
        &mut self,
        next: Vec<Key>,
        reason: TreeValueChangeReason,
    ) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        self.request_value(next, reason, &mut out);
        out
    }

    pub fn set_expanded(
        &mut self,
        next: Vec<Key>,
        reason: TreeExpandedChangeReason,
    ) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        self.request_expanded(next, reason, &mut out);
        out
    }

    /// Opens or closes one branch; opening a known leaf does nothing.
    pub fn set_open(
        &mut self,
        key: &Key,
        open: bool,
        reason: TreeExpandedChangeReason,
    ) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        self.set_open_into(key, open, reason, &mut out);
        out
    }

    pub fn expand_all(&mut self) -> Outcome<TreeChange> {
        let branches = self
            .collection
            .keys()
            .into_iter()
            .filter(|k| self.collection.is_branch(k));
        let next = self
            .expanded
            .get()
            .iter()
            .cloned()
            .chain(branches)
            .collect();
        self.set_expanded(next, TreeExpandedChangeReason::Imperative)
    }

    pub fn set_checked(
        &mut self,
        next: Vec<Key>,
        reason: TreeCheckedChangeReason,
    ) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        self.request_checked(next, reason, &mut out);
        out
    }

    /// Opens `key`'s collapsed ancestors so it shows.
    pub fn expand_to(&mut self, key: &Key) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        self.expand_to_into(key, &mut out);
        out
    }

    /// Opens `key`'s collapsed ancestors and puts the cursor on it.
    pub fn reveal(&mut self, key: &Key) -> Outcome<TreeChange> {
        let mut out = Outcome::none();
        if !self.collection.has(key) {
            return out;
        }
        self.expand_to_into(key, &mut out);
        // Highlight even while the key is still hidden: a controlled `expanded` shows it only once
        // the owner applies the change, and the owner drops a highlight it cannot show.
        if self.focusable(key) {
            self.highlight(key.clone(), &mut out);
        }
        out
    }

    pub fn root_attrs(&self) -> Attrs {
        Attrs {
            role: Some(Role::Tree),
            disabled: self.opts.disabled,
            tab_stop: !self.opts.disabled || self.opts.focusable_when_disabled,
            ..Attrs::default()
        }
    }

    pub fn item_attrs(&self, key: &Key) -> Attrs {
        let checked = self.opts.checkable.then(|| {
            tree_checked_states(
                &self.collection,
                self.checked.get(),
                self.opts.check_strategy,
            )
            .get(key)
            .copied()
            .unwrap_or(if self.checked.get().contains(key) {
                TreeCheckedState::Checked
            } else {
                TreeCheckedState::Unchecked
            })
        });
        Attrs {
            role: Some(Role::TreeItem),
            selected: Some(self.opts.mode != TreeMode::None && self.value.get().contains(key)),
            expanded: self
                .collection
                .is_branch(key)
                .then(|| self.is_expanded(key)),
            checked,
            disabled: self.is_disabled(key),
            busy: self.opts.pending.contains(key),
            ..Attrs::default()
        }
    }

    pub fn group_attrs(&self) -> Attrs {
        Attrs {
            role: Some(Role::Group),
            ..Attrs::default()
        }
    }

    fn is_disabled(&self, key: &str) -> bool {
        self.opts.disabled || self.items.get(key).is_some_and(|i| i.disabled)
    }

    fn focusable(&self, key: &str) -> bool {
        self.opts.focusable_when_disabled || !self.is_disabled(key)
    }

    fn is_expanded(&self, key: &str) -> bool {
        self.expanded.get().iter().any(|k| &**k == key)
    }

    fn cursor_or_first(&self) -> Option<Key> {
        let order = self.order();
        self.cursor
            .clone()
            .filter(|c| order.contains(c))
            .or_else(|| order.into_iter().next())
    }

    /// The next or previous shown item, or `None` at an edge (no wrapping).
    fn adjacent(&self, m: Move) -> Option<Key> {
        let order = self.order();
        let flags: Vec<(Key, bool)> = order.iter().map(|k| (k.clone(), false)).collect();
        let from = self.cursor.as_ref().filter(|c| order.contains(c));
        step(&flags, from, m, false).filter(|t| Some(t) != from)
    }

    fn set_focus(&mut self, key: Key, out: &mut Outcome<TreeChange>) {
        self.cursor = Some(key.clone());
        out.focus = Some(key);
    }

    fn highlight(&mut self, key: Key, out: &mut Outcome<TreeChange>) {
        self.set_focus(key.clone(), out);
        out.events.push(TreeChange::Highlight(key));
    }

    /// Moves the cursor and the range anchor to `key`; automatic activation selects it too.
    fn go(&mut self, key: Key, out: &mut Outcome<TreeChange>) {
        self.anchor = Some(key.clone());
        self.highlight(key.clone(), out);
        if self.opts.mode == TreeMode::Single
            && self.opts.activation == TreeActivation::Automatic
            && !self.is_disabled(&key)
        {
            self.request_value(vec![key], TreeValueChangeReason::ListNavigation, out);
        }
    }

    /// Selects the enabled items from the anchor (or `from`) to `to`, replacing the selection.
    fn extend_to(
        &mut self,
        to: &Key,
        from: Option<Key>,
        reason: TreeValueChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        let order = self.order();
        let Some(anchor) = self.anchor.clone().or(from).filter(|a| order.contains(a)) else {
            self.anchor = Some(to.clone());
            self.request_value(vec![to.clone()], reason, out);
            return;
        };
        if !order.contains(to) {
            return;
        }
        // An empty base: a range replaces the selection rather than adding to it.
        let range = selection::extend(&order, &anchor, to, &[], |k| !self.is_disabled(k));
        self.request_value(range, reason, out);
    }

    fn expand_to_into(&mut self, key: &Key, out: &mut Outcome<TreeChange>) {
        let missing: Vec<Key> = self
            .collection
            .ancestors(key)
            .into_iter()
            .filter(|a| !self.is_expanded(a))
            .collect();
        if !missing.is_empty() {
            let next = self.expanded.get().iter().cloned().chain(missing).collect();
            self.request_expanded(next, TreeExpandedChangeReason::Imperative, out);
        }
    }

    fn forward(&mut self, out: &mut Outcome<TreeChange>) {
        let Some(key) = self.cursor_or_first() else {
            return;
        };
        if !self.collection.is_branch(&key) {
            return;
        }
        if !self.is_expanded(&key) {
            if !self.is_disabled(&key) {
                self.set_open_into(&key, true, TreeExpandedChangeReason::ListNavigation, out);
            }
        } else if let Some(child) = self
            .collection
            .children(Some(&key))
            .iter()
            .find(|c| self.focusable(c))
            .cloned()
        {
            self.go(child, out);
        }
    }

    fn backward(&mut self, out: &mut Outcome<TreeChange>) {
        let Some(key) = self.cursor_or_first() else {
            return;
        };
        let open = self.collection.is_branch(&key) && self.is_expanded(&key);
        if open && !self.is_disabled(&key) {
            self.set_open_into(&key, false, TreeExpandedChangeReason::ListNavigation, out);
        } else if let Some(parent) = self.collection.parent(&key).cloned()
            && self.focusable(&parent)
        {
            self.go(parent, out);
        }
    }

    fn deep(&mut self, open: bool, out: &mut Outcome<TreeChange>) {
        let Some(key) = self.cursor_or_first() else {
            return;
        };
        if !self.collection.is_branch(&key) || self.is_disabled(&key) {
            return;
        }
        let current = self.expanded.get();
        let next = if open {
            let below = self
                .collection
                .descendants(&key)
                .into_iter()
                .filter(|d| self.collection.is_branch(d) && !self.is_disabled(d));
            current
                .iter()
                .cloned()
                .chain(std::iter::once(key))
                .chain(below)
                .collect()
        } else {
            let mut below: HashSet<Key> = self.collection.descendants(&key).into_iter().collect();
            below.insert(key);
            current
                .iter()
                .filter(|k| !below.contains(*k))
                .cloned()
                .collect()
        };
        self.request_expanded(next, TreeExpandedChangeReason::ListNavigation, out);
    }

    fn expand_siblings(&mut self, out: &mut Outcome<TreeChange>) {
        let Some(key) = self.cursor_or_first() else {
            return;
        };
        let parent = self.collection.parent(&key).cloned();
        let siblings: Vec<Key> = self
            .collection
            .children(parent.as_deref())
            .iter()
            .filter(|s| self.collection.is_branch(s) && !self.is_disabled(s))
            .cloned()
            .collect();
        if siblings.is_empty() {
            return;
        }
        let next = self
            .expanded
            .get()
            .iter()
            .cloned()
            .chain(siblings)
            .collect();
        self.request_expanded(next, TreeExpandedChangeReason::ListNavigation, out);
    }

    /// Space: checks when checkable, else flips the cursor item's selection. While a typeahead
    /// query is being typed, the space belongs to it.
    fn toggle(&mut self, now_ms: u64, out: &mut Outcome<TreeChange>) {
        if self.typeahead.active(now_ms) {
            return;
        }
        let Some(key) = self.cursor_or_first() else {
            return;
        };
        if self.opts.checkable {
            self.toggle_checked(&key, TreeCheckedChangeReason::ItemPress, out);
            return;
        }
        let mode = self.opts.mode;
        if mode == TreeMode::None || self.is_disabled(&key) {
            return;
        }
        let next = selection::toggle(mode, self.value.get(), &key);
        self.anchor = Some(key);
        self.request_value(next, TreeValueChangeReason::ItemPress, out);
    }

    fn toggle_checked(
        &mut self,
        key: &Key,
        reason: TreeCheckedChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        if !self.opts.checkable || self.is_disabled(key) {
            return;
        }
        let next = toggle_tree_checked(
            &self.collection,
            self.checked.get(),
            key,
            self.opts.check_strategy,
            |k| !self.is_disabled(k),
        );
        self.request_checked(next, reason, out);
    }

    fn set_open_into(
        &mut self,
        key: &Key,
        open: bool,
        reason: TreeExpandedChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        if open && self.collection.has(key) && !self.collection.is_branch(key) {
            return;
        }
        if self.is_expanded(key) == open {
            return;
        }
        let current = self.expanded.get();
        let next = if open {
            current
                .iter()
                .cloned()
                .chain(std::iter::once(key.clone()))
                .collect()
        } else {
            current.iter().filter(|k| *k != key).cloned().collect()
        };
        self.request_expanded(next, reason, out);
    }

    fn request_value(
        &mut self,
        next: Vec<Key>,
        reason: TreeValueChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        let mode = self.opts.mode;
        if mode == TreeMode::None {
            return;
        }
        if let Some(change) = self.value.request(normalize(next, mode), reason) {
            out.events.push(TreeChange::Value(change));
        }
    }

    fn request_expanded(
        &mut self,
        next: Vec<Key>,
        reason: TreeExpandedChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        let Some(change) = self.expanded.request(dedup_preserve(next), reason) else {
            return;
        };
        out.events.push(TreeChange::Expanded(change));
        // A collapse that hid the cursor hands it to the nearest shown ancestor.
        if let Some(cursor) = self.cursor.clone()
            && !self.order().contains(&cursor)
            && let Some(to) = self.resting_cursor(None)
        {
            self.set_focus(to, out);
        }
    }

    fn request_checked(
        &mut self,
        next: Vec<Key>,
        reason: TreeCheckedChangeReason,
        out: &mut Outcome<TreeChange>,
    ) {
        if let Some(change) = self.checked.request(dedup_preserve(next), reason) {
            out.events.push(TreeChange::Checked(change));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    fn keys(s: &[&str]) -> Vec<Key> {
        s.iter().map(|k| key(k)).collect()
    }

    fn node(k: &str, label: &str, children: Vec<TreeNode>) -> TreeNode {
        TreeNode {
            children,
            ..TreeNode::new(k, label)
        }
    }

    /// The keyboard probe's tree in `crates/typr-ui/tests/tree.rs`.
    fn nodes() -> Vec<TreeNode> {
        vec![
            node(
                "src",
                "src",
                vec![
                    node("src/a.rs", "alpha.rs", vec![]),
                    node(
                        "src/ui",
                        "ui",
                        vec![node("src/ui/leaf.rs", "leaf.rs", vec![])],
                    ),
                ],
            ),
            node("docs", "docs", vec![node("docs/g.md", "guide.md", vec![])]),
            TreeNode {
                disabled: true,
                ..TreeNode::new("disabled-item", "Blocked")
            },
            node("zebra", "Zebra", vec![]),
        ]
    }

    fn tree(opts: TreeOptions) -> TreePrimitive {
        TreePrimitive::new(nodes(), opts)
    }

    fn highlights(out: &Outcome<TreeChange>) -> Vec<Key> {
        out.events
            .iter()
            .filter_map(|e| match e {
                TreeChange::Highlight(k) => Some(k.clone()),
                _ => None,
            })
            .collect()
    }

    fn expanded_change(out: &Outcome<TreeChange>) -> Option<Vec<Key>> {
        out.events.iter().find_map(|e| match e {
            TreeChange::Expanded(c) => Some(c.value.clone()),
            _ => None,
        })
    }

    fn value_change(out: &Outcome<TreeChange>) -> Option<Change<Vec<Key>, TreeValueChangeReason>> {
        out.events.iter().find_map(|e| match e {
            TreeChange::Value(c) => Some(c.clone()),
            _ => None,
        })
    }

    #[test]
    fn arrows_move_the_highlight_without_wrapping() {
        let mut t = tree(TreeOptions::default());
        let out = t.key(TreeIntent::Down, 0);
        assert_eq!(highlights(&out), keys(&["src"]));
        assert_eq!(out.focus, Some(key("src")));
        assert_eq!(highlights(&t.key(TreeIntent::Down, 0)), keys(&["docs"]));
        assert_eq!(highlights(&t.key(TreeIntent::Up, 0)), keys(&["src"]));
        assert_eq!(t.key(TreeIntent::Up, 0), Outcome::none());
        t.key(TreeIntent::End, 0);
        assert_eq!(t.cursor(), Some(&key("zebra")));
        assert_eq!(t.key(TreeIntent::Down, 0), Outcome::none());
    }

    #[test]
    fn automatic_activation_selects_on_move_but_not_disabled_items() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Single,
            activation: TreeActivation::Automatic,
            ..TreeOptions::default()
        });
        t.key(TreeIntent::End, 0);
        assert_eq!(t.value(), keys(&["zebra"]));
        let out = t.key(TreeIntent::Up, 0);
        assert_eq!(highlights(&out), keys(&["disabled-item"]));
        assert_eq!(value_change(&out), None);
    }

    #[test]
    fn right_expands_and_then_enters() {
        let mut t = tree(TreeOptions::default());
        t.set_cursor(Some(key("src")));
        let out = t.key(TreeIntent::Forward, 0);
        assert_eq!(expanded_change(&out), Some(keys(&["src"])));
        assert!(highlights(&out).is_empty());
        let out = t.key(TreeIntent::Forward, 0);
        assert_eq!(highlights(&out), keys(&["src/a.rs"]));
        assert_eq!(expanded_change(&out), None);
    }

    #[test]
    fn left_collapses_and_then_goes_to_the_parent() {
        let mut t = tree(TreeOptions {
            default_expanded: keys(&["src", "src/ui"]),
            ..TreeOptions::default()
        });
        t.set_cursor(Some(key("src/ui/leaf.rs")));
        assert_eq!(
            highlights(&t.key(TreeIntent::Backward, 0)),
            keys(&["src/ui"])
        );
        let out = t.key(TreeIntent::Backward, 0);
        assert_eq!(expanded_change(&out), Some(keys(&["src"])));
        assert_eq!(highlights(&t.key(TreeIntent::Backward, 0)), keys(&["src"]));
    }

    #[test]
    fn right_to_left_layouts_flip_the_horizontal_keys() {
        let ltr = tree(TreeOptions::default());
        let rtl = tree(TreeOptions {
            horizontal_forward_key_is_right: false,
            ..TreeOptions::default()
        });
        let find =
            |t: &TreePrimitive, k: &str| t.keymap().iter().find(|(s, _)| *s == k).map(|(_, i)| *i);
        assert_eq!(find(&ltr, "right"), Some(TreeIntent::Forward));
        assert_eq!(find(&ltr, "left"), Some(TreeIntent::Backward));
        assert_eq!(find(&rtl, "left"), Some(TreeIntent::Forward));
        assert_eq!(find(&rtl, "alt+right"), Some(TreeIntent::DeepBackward));
        assert_eq!(find(&ltr, "shift+8"), Some(TreeIntent::ExpandSiblings));
        assert_eq!(find(&ltr, "mod+a"), Some(TreeIntent::SelectAll));
        assert_eq!(find(&ltr, "z"), Some(TreeIntent::Char('z')));
        assert_eq!(ltr.keymap().len(), 17 + 36);
    }

    #[test]
    fn shift_arrows_extend_from_the_anchor_in_multiple_mode() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Multiple,
            expand_on_press: false,
            ..TreeOptions::default()
        });
        t.press(&key("src"), Modifiers::default());
        let out = t.key(TreeIntent::ExtendDown, 0);
        assert_eq!(highlights(&out), keys(&["docs"]));
        assert_eq!(t.value(), keys(&["src", "docs"]));
        // The disabled item is passed over, and the range replaces what was selected.
        t.key(TreeIntent::ExtendDown, 0);
        t.key(TreeIntent::ExtendDown, 0);
        assert_eq!(t.value(), keys(&["src", "docs", "zebra"]));
        t.key(TreeIntent::ExtendUp, 0);
        t.key(TreeIntent::ExtendUp, 0);
        assert_eq!(t.value(), keys(&["src", "docs"]));
    }

    #[test]
    fn shift_arrows_only_move_outside_multiple_mode() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Single,
            ..TreeOptions::default()
        });
        let out = t.key(TreeIntent::ExtendDown, 0);
        assert_eq!(highlights(&out), keys(&["src"]));
        assert_eq!(value_change(&out), None);
    }

    #[test]
    fn mod_a_selects_every_enabled_item_then_clears() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Multiple,
            ..TreeOptions::default()
        });
        t.key(TreeIntent::SelectAll, 0);
        assert_eq!(t.value(), keys(&["src", "docs", "zebra"]));
        t.key(TreeIntent::SelectAll, 0);
        assert!(t.value().is_empty());
    }

    #[test]
    fn star_expands_sibling_branches() {
        let mut t = tree(TreeOptions::default());
        t.set_cursor(Some(key("zebra")));
        let out = t.key(TreeIntent::ExpandSiblings, 0);
        assert_eq!(expanded_change(&out), Some(keys(&["src", "docs"])));
    }

    #[test]
    fn alt_arrows_open_and_close_a_whole_subtree() {
        let mut t = tree(TreeOptions::default());
        t.set_cursor(Some(key("src")));
        t.key(TreeIntent::DeepForward, 0);
        assert_eq!(t.expanded(), keys(&["src", "src/ui"]));
        t.key(TreeIntent::DeepBackward, 0);
        assert!(t.expanded().is_empty());
    }

    #[test]
    fn typeahead_jumps_and_space_continues_the_query() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Single,
            ..TreeOptions::default()
        });
        assert_eq!(
            highlights(&t.key(TreeIntent::Char('z'), 0)),
            keys(&["zebra"])
        );
        assert_eq!(t.key(TreeIntent::Toggle, 500), Outcome::none());
        t.key(TreeIntent::Toggle, 2000);
        assert_eq!(t.value(), keys(&["zebra"]));
    }

    #[test]
    fn collapsing_parent_moves_focus_to_it() {
        let mut t = tree(TreeOptions {
            default_expanded: keys(&["src", "src/ui"]),
            ..TreeOptions::default()
        });
        t.set_cursor(Some(key("src/ui/leaf.rs")));
        let out = t.set_open(&key("src"), false, TreeExpandedChangeReason::Imperative);
        assert_eq!(expanded_change(&out), Some(keys(&["src/ui"])));
        assert_eq!(out.focus, Some(key("src")));
        assert_eq!(t.cursor(), Some(&key("src")));
    }

    #[test]
    fn reveal_with_controlled_expanded_emits_expanded_then_highlight() {
        let mut t = tree(TreeOptions {
            expanded: Some(Vec::new()),
            ..TreeOptions::default()
        });
        let out = t.reveal(&key("src/ui/leaf.rs"));
        assert_eq!(
            out.events,
            vec![
                TreeChange::Expanded(Change {
                    value: keys(&["src", "src/ui"]),
                    reason: TreeExpandedChangeReason::Imperative
                }),
                TreeChange::Highlight(key("src/ui/leaf.rs")),
            ]
        );
        assert!(t.expanded().is_empty());
        assert_eq!(out.focus, Some(key("src/ui/leaf.rs")));
    }

    #[test]
    fn controlled_value_emits_without_storing() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Single,
            value: Some(Vec::new()),
            ..TreeOptions::default()
        });
        let out = t.press(&key("zebra"), Modifiers::default());
        assert_eq!(
            value_change(&out),
            Some(Change {
                value: keys(&["zebra"]),
                reason: TreeValueChangeReason::ItemPress
            })
        );
        assert!(t.value().is_empty());
        t.sync(TreeOptions {
            mode: TreeMode::Single,
            value: Some(keys(&["zebra"])),
            ..TreeOptions::default()
        });
        assert_eq!(t.value(), keys(&["zebra"]));
    }

    #[test]
    fn press_selects_toggles_the_branch_and_acts() {
        let mut t = tree(TreeOptions {
            mode: TreeMode::Single,
            ..TreeOptions::default()
        });
        let out = t.press(&key("src"), Modifiers::default());
        assert_eq!(t.value(), keys(&["src"]));
        assert_eq!(t.expanded(), keys(&["src"]));
        assert_eq!(out.events.last(), Some(&TreeChange::Action(key("src"))));
        // A disabled item takes focus but does nothing else.
        let out = t.press(&key("disabled-item"), Modifiers::default());
        assert_eq!(out.focus, Some(key("disabled-item")));
        assert!(out.events.is_empty());
    }

    #[test]
    fn attrs_report_role_and_state() {
        let t = tree(TreeOptions {
            mode: TreeMode::Single,
            default_value: keys(&["docs"]),
            default_expanded: keys(&["docs"]),
            ..TreeOptions::default()
        });
        assert_eq!(t.root_attrs().role, Some(Role::Tree));
        assert!(t.root_attrs().tab_stop);
        let docs = t.item_attrs(&key("docs"));
        assert_eq!(docs.role, Some(Role::TreeItem));
        assert_eq!(docs.selected, Some(true));
        assert_eq!(docs.expanded, Some(true));
        assert_eq!(t.item_attrs(&key("zebra")).expanded, None);
        assert!(t.item_attrs(&key("disabled-item")).disabled);
        assert_eq!(t.group_attrs().role, Some(Role::Group));
    }
}
