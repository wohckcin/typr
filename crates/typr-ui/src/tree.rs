//! A hierarchical tree of expandable, selectable, and optionally checkable items, aligned with
//! `ui-sdk`'s `Tree`, `TreeItem`, `TreeGroup`, `TreeItemLabel`, `TreeItemIndicator`,
//! `TreeItemCheckbox`, and `createTreeController` (`TreeApi`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use nsh_core::element::{
    JsHost, JsIn, JsKind, JsObject, JsOwned, Prop, PropError, Renderer, TsTypes, layout_rtl,
};
use nsh_core::keymap::Modifiers;
use nsh_core::prelude::*;
use nsh_core::time::now;
use nsh_icon_lucide::Lucide;

use typr_ui_core::selection::{dedup_preserve, normalize};
use typr_ui_core::tree::Modifiers as PressModifiers;
use typr_ui_core::{Attrs, Outcome, Role, TreeChange, TreeOptions, TreePrimitive};
pub use typr_ui_core::{Key, TreeNode};
pub use typr_ui_core::{
    TreeActivation, TreeCheckStrategy, TreeCheckedChangeReason, TreeCheckedState, TreeCollection,
    TreeCollectionNode, TreeExpandedChangeReason, TreeMode, TreePosition, TreeRow,
    TreeValueChangeReason, create_tree_collection, toggle_tree_checked, tree_checked_states,
    tree_data_nodes, tree_from_paths, visible_tree_rows,
};

use super::adapter::{apply_attrs, bind_keys};
use super::{motion, tokens};

/// Default announcement read by screen readers once an item stays pending past
/// [`PENDING_ANNOUNCE_DELAY`].
pub const DEFAULT_PENDING_ANNOUNCEMENT: &str = "Loading";

/// How long an item must stay pending before screen readers announce [`TreeProps::pending_announcement`].
pub const PENDING_ANNOUNCE_DELAY: Duration = Duration::from_secs(1);

const IN_VIEW: Percentage = Percentage(0.995);

impl From<&TreeItemData> for TreeNode {
    fn from(item: &TreeItemData) -> Self {
        Self {
            key: Key::from(item.value.as_str()),
            label: Rc::from(item.label.as_str()),
            branch: item.branch,
            disabled: item.disabled,
            children: item.children.iter().map(TreeNode::from).collect(),
        }
    }
}

/// Converts a core node into data (without an icon); only paths-built trees come this way.
fn item_from_node(node: &TreeNode) -> TreeItemData {
    TreeItemData {
        value: shared(&node.key),
        label: shared(&node.label),
        children: node.children.iter().map(item_from_node).collect(),
        branch: node.branch,
        disabled: node.disabled,
        icon: None,
    }
}

fn shared(text: &str) -> SharedString {
    SharedString::from(text.to_owned())
}

fn keys_of(values: &[SharedString]) -> Vec<Key> {
    values.iter().map(|v| Key::from(v.as_str())).collect()
}

fn shared_of(keys: &[Key]) -> Vec<SharedString> {
    keys.iter().map(|k| shared(k)).collect()
}

fn press_modifiers(m: Modifiers) -> PressModifiers {
    PressModifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        cmd: m.cmd,
        alt: m.alt,
    }
}

/// Nests composed items under their registered parents the way [`create_tree_collection`] links
/// them: in registration order, the first of a repeated value winning, and an item whose parent is
/// not registered at the top.
fn registry_nodes(entries: &[RegisteredItem]) -> Vec<TreeNode> {
    fn nest(
        collection: &TreeCollection,
        by_key: &HashMap<&str, &RegisteredItem>,
        keys: &[Key],
    ) -> Vec<TreeNode> {
        keys.iter()
            .map(|key| {
                let entry = by_key.get(&**key);
                TreeNode {
                    key: key.clone(),
                    label: entry
                        .and_then(|e| e.label.try_get())
                        .map_or_else(|| key.clone(), |l| Rc::from(l.as_str())),
                    branch: entry.and_then(|e| e.branch.try_get()).unwrap_or(false),
                    disabled: entry.and_then(|e| e.disabled.try_get()).unwrap_or(false),
                    children: nest(collection, by_key, collection.children(Some(key))),
                }
            })
            .collect()
    }
    let mut by_key: HashMap<&str, &RegisteredItem> = HashMap::new();
    for entry in entries {
        by_key.entry(entry.value.as_str()).or_insert(entry);
    }
    let collection = create_tree_collection(entries.iter().map(|entry| {
        TreeCollectionNode::new(
            Key::from(entry.value.as_str()),
            entry.parent.as_ref().map(|p| Key::from(p.as_str())),
            entry.branch.try_get().unwrap_or(false),
        )
    }));
    nest(&collection, &by_key, collection.children(None))
}

/// A row's role and state, from what it shows.
fn row_attrs(s: &TreeItemState, checkable: bool) -> Attrs {
    Attrs {
        role: Some(Role::TreeItem),
        selected: Some(s.selected),
        expanded: s.branch.then_some(s.expanded),
        checked: checkable.then_some(s.checked),
        disabled: s.disabled,
        current: s.current,
        busy: s.loading || s.pending,
        ..Attrs::default()
    }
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
    set_expanded: Rc<dyn Fn(Vec<Key>, TreeExpandedChangeReason) -> bool>,
    set_open: SetOpenFn,
    expand_all: Rc<dyn Fn() -> bool>,
    get_value: Rc<dyn Fn() -> Vec<String>>,
    set_values: Rc<dyn Fn(Vec<Key>, TreeValueChangeReason) -> bool>,
    get_checked: Rc<dyn Fn() -> Vec<String>>,
    set_checked: Rc<dyn Fn(Vec<Key>, TreeCheckedChangeReason) -> bool>,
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
        let next = expanded.into_iter().map(Key::from).collect();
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
        (self.get_value)().into_iter().next()
    }

    /// Returns all selected values.
    pub fn values(&self) -> Vec<String> {
        (self.get_value)()
    }

    /// Sets single selection (or clears with `None`) using [`TreeValueChangeReason::Imperative`].
    pub fn set_value(&self, value: Option<String>) -> bool {
        let next = value.into_iter().map(Key::from).collect();
        (self.set_values)(next, TreeValueChangeReason::Imperative)
    }

    /// Sets selected values using [`TreeValueChangeReason::Imperative`].
    pub fn set_values(&self, values: Vec<String>) -> bool {
        let next = values.into_iter().map(Key::from).collect();
        (self.set_values)(next, TreeValueChangeReason::Imperative)
    }

    /// Returns checked item keys according to `check_strategy`.
    pub fn checked(&self) -> Vec<String> {
        (self.get_checked)()
    }

    /// Sets checked item keys using [`TreeCheckedChangeReason::Imperative`].
    pub fn set_checked(&self, checked: Vec<String>) -> bool {
        let next = checked.into_iter().map(Key::from).collect();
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
    active_expanded: Memo<Vec<Key>>,
    active_value: Memo<Vec<Key>>,
    checked_states: Memo<HashMap<Key, TreeCheckedState>>,
    mode: Prop<TreeMode>,
    checkable: Prop<bool>,
    keep_mounted: Prop<bool>,
    current: Prop<Option<SharedString>>,
    loading: Prop<Vec<SharedString>>,
    failed: Prop<Vec<SharedString>>,
    pending: Prop<Vec<SharedString>>,
    tree_disabled: Prop<bool>,
    focused: Signal<bool>,
    cursor: Signal<Option<Key>>,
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
        let expanded = branch && active_expanded.iter().any(|v| &**v == value);
        let selected =
            self.mode.get() != TreeMode::None && active_value.iter().any(|v| &**v == value);
        let checked = if self.checkable.get() {
            checked_map
                .get(value)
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

    apply_attrs(
        view().test_id(&format!("tree-row:{initial_value}")),
        move || row_attrs(&state.get(), checkable.get()),
    )
    .label(label_text)
    .accessibility_level(level)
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
                let keys = keys_of(&paths);
                tree_from_paths(&keys).iter().map(item_from_node).collect()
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

    // The items as core nodes: the data items, or the composed items registered so far.
    let nodes = {
        let registry = registry.clone();
        computed(move || {
            let items = data_items.get();
            Rc::new(if items.is_empty() {
                version.get();
                registry_nodes(&registry.borrow())
            } else {
                items.iter().map(TreeNode::from).collect::<Vec<_>>()
            })
        })
    };
    let collection = computed(move || nodes.with(|n| create_tree_collection(tree_data_nodes(n))));

    // Initial expanded set includes ancestors of `current` when uncontrolled.
    let initial_expanded = {
        let mut init = keys_of(&props.default_expanded.get_untracked());
        if props.expanded.with_untracked(Option::is_none)
            && let Some(cur) = props.current.get_untracked()
        {
            let col = collection.get_untracked();
            if col.has(cur.as_str()) {
                init.extend(col.ancestors(cur.as_str()));
            }
        }
        dedup_preserve(init)
    };
    let own_expanded = signal(initial_expanded);
    let active_expanded = computed(move || {
        dedup_preserve(
            props
                .expanded
                .get()
                .map_or_else(|| own_expanded.get(), |e| keys_of(&e)),
        )
    });

    let own_value = signal(normalize(
        keys_of(&props.default_value.get_untracked().to_keys()),
        props.mode.get_untracked(),
    ));
    let active_value = computed(move || {
        let mode = props.mode.get();
        let raw = match props.value.get() {
            TreeValue::Uncontrolled => own_value.get(),
            controlled => keys_of(&controlled.to_keys()),
        };
        normalize(raw, mode)
    });

    let own_checked = signal(dedup_preserve(keys_of(
        &props.default_checked.get_untracked(),
    )));
    let active_checked = computed(move || {
        dedup_preserve(
            props
                .checked
                .get()
                .map_or_else(|| own_checked.get(), |c| keys_of(&c)),
        )
    });

    let checked_states = computed(move || {
        if !props.checkable.get() {
            return HashMap::new();
        }
        let col = collection.get();
        let checked = active_checked.get();
        let mut states = tree_checked_states(&col, &checked, props.check_strategy.get());
        for key in checked {
            if !col.has(&key) {
                states.insert(key, TreeCheckedState::Checked);
            }
        }
        states
    });

    let root = element_ref();
    let list_ref = element_ref();
    let desktop = is_desktop();
    let focused = signal(false);
    let cursor: Signal<Option<Key>> = signal(None);
    let viewable_range: Stored<Option<(usize, usize)>> = stored(None);
    let pending_scroll_row: Stored<Option<usize>> = stored(None);
    // A highlight on an item a controlled `expanded` has not shown yet; sent once the owner shows it.
    let pending_highlight: Stored<Option<Key>> = stored(None);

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

    // The behaviour lives in the primitive; it is synced from props just before each use.
    let forward_is_right = Rc::new(Cell::new(true));
    let options = {
        let forward_is_right = forward_is_right.clone();
        Rc::new(move || TreeOptions {
            value: props
                .value
                .with_untracked(|v| *v != TreeValue::Uncontrolled)
                .then(|| active_value.get_untracked()),
            expanded: props
                .expanded
                .with_untracked(Option::is_some)
                .then(|| active_expanded.get_untracked()),
            checked: props
                .checked
                .with_untracked(Option::is_some)
                .then(|| active_checked.get_untracked()),
            mode: props.mode.get_untracked(),
            check_strategy: props.check_strategy.get_untracked(),
            activation: props.activation.get_untracked(),
            disabled: props.disabled.get_untracked(),
            horizontal_forward_key_is_right: forward_is_right.get(),
            checkable: props.checkable.get_untracked(),
            focusable_when_disabled: props.focusable_when_disabled.get_untracked(),
            expand_on_press: props.expand_on_press.get_untracked(),
            pending: props.pending.with_untracked(|p| keys_of(p)),
            ..TreeOptions::default()
        })
    };
    let synced_nodes = Rc::new(RefCell::new(nodes.get_untracked()));
    let prim = Rc::new(RefCell::new(TreePrimitive::new(
        nodes.get_untracked().to_vec(),
        TreeOptions {
            default_value: own_value.get_untracked(),
            default_expanded: own_expanded.get_untracked(),
            default_checked: own_checked.get_untracked(),
            ..options()
        },
    )));
    let sync: Rc<dyn Fn()> = {
        let prim = prim.clone();
        Rc::new(move || {
            let latest = nodes.get_untracked();
            let opts = options();
            let at = cursor.get_untracked();
            let mut p = prim.borrow_mut();
            if !Rc::ptr_eq(&latest, &synced_nodes.borrow()) {
                p.set_nodes(&latest);
                *synced_nodes.borrow_mut() = latest;
            }
            p.sync(opts);
            p.set_cursor(at);
        })
    };

    // Turns an outcome into the cursor move and `TreeEvent`s; `true` when a value changed.
    let apply: Rc<dyn Fn(Outcome<TreeChange>) -> bool> = {
        let prim = prim.clone();
        let sync = sync.clone();
        Rc::new(move |out| {
            if let Some(focus) = out.focus {
                cursor.set(Some(focus));
            }
            let mut changed = false;
            for change in out.events {
                match change {
                    TreeChange::Value(c) => {
                        changed = true;
                        if props
                            .value
                            .with_untracked(|v| *v == TreeValue::Uncontrolled)
                        {
                            own_value.set(c.value.clone());
                        }
                        let values = shared_of(&c.value);
                        cx.emit(TreeEvent::ValueChange(TreeValueChange {
                            value: values.first().cloned(),
                            values,
                            reason: c.reason,
                        }));
                    }
                    TreeChange::Expanded(c) => {
                        changed = true;
                        if props.expanded.with_untracked(Option::is_none) {
                            own_expanded.set(c.value.clone());
                        }
                        cx.emit(TreeEvent::ExpandedChange(TreeExpandedChange {
                            expanded: shared_of(&c.value),
                            reason: c.reason,
                        }));
                    }
                    TreeChange::Checked(c) => {
                        changed = true;
                        if props.checked.with_untracked(Option::is_none) {
                            own_checked.set(c.value.clone());
                        }
                        cx.emit(TreeEvent::CheckedChange(TreeCheckedChange {
                            checked: shared_of(&c.value),
                            reason: c.reason,
                        }));
                    }
                    TreeChange::Action(key) => {
                        cx.emit(TreeEvent::Action(TreeAction {
                            value: shared(&key),
                        }));
                    }
                    TreeChange::Highlight(key) => {
                        // A handler may have just changed controlled props, so re-sync first.
                        sync();
                        let index = prim.borrow().order().iter().position(|k| *k == key);
                        match index {
                            Some(index) => {
                                pending_highlight.replace(None);
                                bring_row(index);
                                cx.emit(TreeEvent::Highlight(TreeHighlight {
                                    value: shared(&key),
                                    index,
                                }));
                            }
                            None => {
                                pending_highlight.replace(Some(key));
                            }
                        }
                    }
                }
            }
            changed
        })
    };

    type Step<'a> = &'a dyn Fn(&mut TreePrimitive) -> Outcome<TreeChange>;
    let drive: Rc<dyn Fn(Step<'_>) -> bool> = {
        let prim = prim.clone();
        let sync = sync.clone();
        let apply = apply.clone();
        Rc::new(move |step| {
            sync();
            let out = step(&mut prim.borrow_mut());
            apply(out)
        })
    };

    // A pointer press focuses the tree (on desktop) unless the item refused it.
    let pressed = {
        let prim = prim.clone();
        let sync = sync.clone();
        let apply = apply.clone();
        Rc::new(move |step: Step<'_>, focus_tree: bool| {
            sync();
            let out = step(&mut prim.borrow_mut());
            if out.focus.is_some() && desktop && focus_tree && !focused.get_untracked() {
                root.focus();
            }
            apply(out);
        })
    };

    let press: Rc<dyn Fn(SharedString, Modifiers, bool)> = {
        let pressed = pressed.clone();
        Rc::new(move |key, modifiers, from_pointer| {
            let key = Key::from(key.as_str());
            pressed(&|p| p.press(&key, press_modifiers(modifiers)), from_pointer);
        })
    };

    let press_indicator: Rc<dyn Fn(SharedString, Modifiers)> = {
        let pressed = pressed.clone();
        Rc::new(move |key, modifiers| {
            let key = Key::from(key.as_str());
            pressed(&|p| p.press_indicator(&key, modifiers.alt), true);
        })
    };

    let press_checkbox: Rc<dyn Fn(SharedString)> = Rc::new(move |key| {
        let key = Key::from(key.as_str());
        pressed(&|p| p.press_checkbox(&key), true);
    });

    // Reactively reveal `current` whenever it changes or its item appears in the collection.
    let last_revealed_current: Stored<Option<Key>> = stored(None);
    {
        let drive = drive.clone();
        effect(move || {
            let cur = props.current.get();
            let col = collection.get();
            untracked(|| {
                let Some(target) = cur.map(|c| Key::from(c.as_str())) else {
                    last_revealed_current.replace(None);
                    return;
                };
                if !col.has(&target) {
                    return;
                }
                drive(&|p| p.expand_to(&target));
                if last_revealed_current.get().as_ref() != Some(&target) {
                    last_revealed_current.replace(Some(target.clone()));
                    cursor.set(Some(target));
                }
            });
        });
    }

    // Cursor initialization & focus recovery when an expanded branch collapses or items change.
    {
        let prim = prim.clone();
        let sync = sync.clone();
        effect(move || {
            nodes.with(|_| ());
            active_expanded.with(|_| ());
            props.disabled.with(|_| ());
            props.focusable_when_disabled.with(|_| ());
            let cur = props.current.get().map(|c| Key::from(c.as_str()));
            untracked(|| {
                sync();
                let next = prim.borrow().resting_cursor(cur.as_ref());
                if next != cursor.get_untracked() {
                    cursor.set(next);
                }
                if let Some(key) = pending_highlight.replace(None) {
                    let index = prim.borrow().order().iter().position(|k| *k == key);
                    if let Some(index) = index {
                        bring_row(index);
                        cx.emit(TreeEvent::Highlight(TreeHighlight {
                            value: shared(&key),
                            index,
                        }));
                    }
                }
            });
        });
    }

    // Keyboard navigation while focused.
    let keyboard_active = computed(move || {
        focused.get() && (!props.disabled.get() || props.focusable_when_disabled.get())
    });
    {
        let prim = prim.clone();
        let sync = sync.clone();
        let drive = drive.clone();
        let epoch = now();
        effect(move || {
            if !keyboard_active.get() {
                return;
            }
            forward_is_right.set(!layout_rtl());
            sync();
            let keymap = prim.borrow().keymap();
            let drive = drive.clone();
            bind_keys(keymap, move |intent| {
                let elapsed = now().saturating_duration_since(epoch).as_millis();
                let now_ms = u64::try_from(elapsed).unwrap_or(u64::MAX);
                drive(&|p| p.key(intent, now_ms));
            });
        });
    }

    // Imperative controller handle (`TreeApi`).
    {
        let reveal_fn: Rc<dyn Fn(&str)> = {
            let drive = drive.clone();
            Rc::new(move |target| {
                if !collection.get_untracked().has(target) {
                    return;
                }
                drive(&|p| p.reveal(&Key::from(target)));
                root.focus();
            })
        };

        let focus_fn: FocusTargetFn = {
            let prim = prim.clone();
            let sync = sync.clone();
            Rc::new(move |target| {
                if let Some(target) = target {
                    sync();
                    let found = prim.borrow().order().into_iter().find(|k| &**k == target);
                    if found.is_some() {
                        cursor.set(found);
                    }
                }
                root.focus();
            })
        };

        let strings = |keys: Vec<Key>| keys.iter().map(ToString::to_string).collect();
        let set_expanded = drive.clone();
        let set_open = drive.clone();
        let expand_all = drive.clone();
        let set_values = drive.clone();
        let set_checked = drive;
        cx.methods(TreeApi {
            get_expanded: Rc::new(move || strings(active_expanded.get_untracked())),
            set_expanded: Rc::new(move |next, reason| {
                set_expanded(&|p| p.set_expanded(next.clone(), reason))
            }),
            set_open: Rc::new(move |key, open, reason| {
                set_open(&|p| p.set_open(&Key::from(key), open, reason))
            }),
            expand_all: Rc::new(move || expand_all(&|p| p.expand_all())),
            get_value: Rc::new(move || strings(active_value.get_untracked())),
            set_values: Rc::new(move |next, reason| {
                set_values(&|p| p.set_value(next.clone(), reason))
            }),
            get_checked: Rc::new(move || strings(active_checked.get_untracked())),
            set_checked: Rc::new(move |next, reason| {
                set_checked(&|p| p.set_checked(next.clone(), reason))
            }),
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

    let root_view = apply_attrs(view().element_ref(&root), move || {
        let disabled = props.disabled.get();
        Attrs {
            role: Some(Role::Tree),
            disabled,
            tab_stop: !disabled || props.focusable_when_disabled.get(),
            ..Attrs::default()
        }
    })
    .optional_label(props.accessibility_label)
    .on_focus(move || focused.set(true))
    .on_blur(move || focused.set(false))
    .flex_1();

    if has_children {
        return root_view.child(props.children).into_element();
    }

    let visible_rows =
        computed(move || nodes.with(|n| visible_tree_rows(n, &active_expanded.get())));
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
                    Some(row) => {
                        let data = data_lookup.with(|map| map.get(&*row.item.key).cloned());
                        ctx.item_state(&row.item.key, data.as_ref())
                    }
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
        visible_rows.with(|rows| rows.iter().map(|r| shared(&r.item.key)).collect::<Vec<_>>())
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
            apply_attrs(
                view().test_id(&format!("tree-row:{initial_value}")),
                move || row_attrs(&state.get(), checkable.get()),
            )
            .label(move || state.get().label)
            .accessibility_level(move || state.get().level)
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

    apply_attrs(view(), || Attrs {
        role: Some(Role::Group),
        ..Attrs::default()
    })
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
