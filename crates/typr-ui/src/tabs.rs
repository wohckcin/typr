//! Composable section tabs aligned with `ui-sdk`'s `Tabs`, `TabsList`, `TabsTab`, `TabsPanel`,
//! and `createTabsController` (`TabsApi`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_base::{tab as base_tab, tabs as base_tabs};
use nsh_core::element::{
    JsHost, JsIn, JsKind, JsObject, JsOwned, Prop, PropError, Renderer, StyleRefinement, TsTypes,
};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use typr_ui_core::{Key, TabsPrimitive};

use super::adapter::apply_attrs;
use super::{motion, tokens};

fn key_of(value: &SharedString) -> Key {
    Key::from(value.as_str())
}

fn shared(key: &Key) -> SharedString {
    SharedString::from(key.to_string())
}

pub use typr_ui_core::{TabsDirection, TabsOrientation, TabsValueChangeReason};

fn axis(orientation: TabsOrientation) -> Axis {
    match orientation {
        TabsOrientation::Horizontal => Axis::Horizontal,
        TabsOrientation::Vertical => Axis::Vertical,
    }
}

/// Controlled or uncontrolled value prop for [`Tabs`] (JS: `string | null`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TabsValue {
    /// Uncontrolled: [`Tabs`] manages its own selected value starting from `default_value`.
    #[default]
    Uncontrolled,
    /// Controlled: caller owns the selected value (`None` selects no tab).
    Controlled(Option<SharedString>),
}

impl From<Option<SharedString>> for TabsValue {
    fn from(value: Option<SharedString>) -> Self {
        Self::Controlled(value)
    }
}

impl From<SharedString> for TabsValue {
    fn from(value: SharedString) -> Self {
        Self::Controlled(Some(value))
    }
}

impl From<&'static str> for TabsValue {
    fn from(value: &'static str) -> Self {
        Self::Controlled(Some(value.into()))
    }
}

impl From<String> for TabsValue {
    fn from(value: String) -> Self {
        Self::Controlled(Some(value.into()))
    }
}

impl JsValue for TabsValue {
    fn ts_type(_types: &mut TsTypes) -> String {
        "string | null".into()
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        match value.kind() {
            JsKind::Undefined => Ok(Self::Uncontrolled),
            JsKind::Null => Ok(Self::Controlled(None)),
            _ => value
                .as_string()
                .map(|s| Self::Controlled(Some(s.into())))
                .ok_or_else(|| value.expected("a string or null")),
        }
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        match self {
            Self::Uncontrolled => Ok(JsOwned::new(host, host.undefined())),
            Self::Controlled(value) => value.to_js(host),
        }
    }
}

/// Payload for [`TabsEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TabsValueChange {
    /// Newly requested tab value, or `None` when cleared.
    pub value: Option<SharedString>,
    /// Why the change occurred.
    pub reason: TabsValueChangeReason,
    /// Direction of travel from the previous tab in strip order.
    pub direction: TabsDirection,
}

/// State passed to [`TabsTabProps::render`], matching `TabsTabState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TabsTabState {
    /// Whether this tab is currently selected.
    pub selected: bool,
    /// Whether this tab is disabled.
    pub disabled: bool,
}

/// State representing a [`TabsPanel`]'s visibility, matching `TabsPanelState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TabsPanelState {
    /// Whether this panel's tab is currently selected.
    pub selected: bool,
}

/// What [`Tabs`] reports.
#[derive(Event)]
pub enum TabsEvent {
    /// Selected tab value changed.
    ValueChange(TabsValueChange),
}

/// Imperative controller handle for [`Tabs`], matching `createTabsController()` in `ui-sdk`.
pub struct TabsApi {
    get_value: Rc<dyn Fn() -> Option<String>>,
    set_value: Rc<dyn Fn(Option<SharedString>, TabsValueChangeReason) -> bool>,
}

#[methods]
impl TabsApi {
    /// Returns the currently selected tab value, or `None` when nothing is selected.
    pub fn value(&self) -> Option<String> {
        (self.get_value)()
    }

    /// Selects `value` (or clears selection with `None`) using [`TabsValueChangeReason::Imperative`].
    /// Returns `false` if the target tab is disabled or the value is unchanged.
    pub fn set_value(&self, value: Option<String>) -> bool {
        (self.set_value)(
            value.map(SharedString::from),
            TabsValueChangeReason::Imperative,
        )
    }

    /// Selects the tab identified by `value`. Equivalent to `set_value(Some(value))`.
    pub fn select(&self, value: String) -> bool {
        self.set_value(Some(value))
    }
}

struct RegisteredTab {
    id: u64,
    value: SharedString,
    disabled: Memo<bool>,
}

#[derive(Clone)]
struct TabsContext {
    orientation: TabsOrientation,
    active_value: Memo<Option<SharedString>>,
    #[allow(dead_code)]
    direction: Signal<TabsDirection>,
    registry: Rc<RefCell<Vec<RegisteredTab>>>,
    next_id: Rc<Cell<u64>>,
    version: Signal<u64>,
    select: Rc<dyn Fn(Option<SharedString>, TabsValueChangeReason) -> bool>,
    prim: Rc<RefCell<TabsPrimitive>>,
}

impl TabsContext {
    /// Whether the tab `value` is the selected one; tracks the selection.
    fn is_selected(&self, value: &SharedString) -> bool {
        self.active_value.get();
        self.prim.borrow().tab_attrs(&key_of(value)).selected == Some(true)
    }

    fn register(&self, value: SharedString, disabled: Memo<bool>) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.registry.borrow_mut().push(RegisteredTab {
            id,
            value,
            disabled,
        });
        self.version.update(|v| *v += 1);
        id
    }

    fn unregister(&self, id: u64) {
        self.registry.borrow_mut().retain(|t| t.id != id);
        if let Some(v) = self.version.try_get() {
            self.version.try_set(v + 1);
        }
    }
}

/// Computes the direction of travel from `previous` to `next` in strip `order`.
pub fn direction_between(
    order: &[SharedString],
    previous: Option<&SharedString>,
    next: Option<&SharedString>,
) -> TabsDirection {
    let (previous, next) = (previous.map(key_of), next.map(key_of));
    typr_ui_core::direction_between(
        &order.iter().map(key_of).collect::<Vec<_>>(),
        previous.as_ref(),
        next.as_ref(),
    )
}

/// Returns the first tab value whose `disabled` flag is `false`.
pub fn first_enabled_value(tabs: &[(SharedString, bool)]) -> Option<SharedString> {
    let keyed: Vec<(Key, bool)> = tabs.iter().map(|(v, d)| (key_of(v), *d)).collect();
    typr_ui_core::first_enabled_value(&keyed).map(|k| shared(&k))
}

/// Props for [`Tabs`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabsProps {
    /// Controlled selected tab value.
    #[prop(default)]
    pub value: Prop<TabsValue>,
    /// Initial selected tab value when uncontrolled; defaults to the first enabled tab when unset.
    #[prop(default)]
    pub default_value: Prop<Option<SharedString>>,
    /// Layout orientation and arrow key axis.
    #[prop(default)]
    pub orientation: Prop<TabsOrientation>,
    /// Tab list and tab panels.
    pub children: Prop<Children>,
}

/// Root container coordinating active tab selection across [`TabsList`], [`TabsTab`], and
/// [`TabsPanel`].
#[component(methods = TabsApi)]
pub fn Tabs(props: TabsProps, cx: Scope<TabsEvent>) -> impl IntoElement {
    let orientation = props.orientation.get_untracked();
    let direction = signal(TabsDirection::None);
    let registry: Rc<RefCell<Vec<RegisteredTab>>> = Rc::new(RefCell::new(Vec::new()));
    let version = signal(0_u64);
    let prim = Rc::new(RefCell::new(TabsPrimitive::new(
        None,
        props.default_value.get_untracked().as_ref().map(key_of),
        Vec::new(),
    )));

    // Syncs the primitive from props and the registered tabs; `controlled` is the props' value.
    let sync = {
        let registry = registry.clone();
        let prim = prim.clone();
        move |controlled: TabsValue| {
            let tabs = registry
                .borrow()
                .iter()
                .map(|t| (key_of(&t.value), t.disabled.try_get().unwrap_or(true)))
                .collect();
            let value = match controlled {
                TabsValue::Uncontrolled => None,
                TabsValue::Controlled(v) => Some(v.as_ref().map(key_of)),
            };
            prim.borrow_mut().sync(value, tabs);
        }
    };

    // The primitive owns the selection (including the silent first-enabled default once tabs
    // register); this recomputes whenever props, the registry or a selection changes.
    let active_value = {
        let prim = prim.clone();
        let sync = sync.clone();
        computed(move || {
            version.get();
            sync(props.value.get());
            prim.borrow().value().map(shared)
        })
    };

    let select: Rc<dyn Fn(Option<SharedString>, TabsValueChangeReason) -> bool> = {
        let prim = prim.clone();
        Rc::new(move |next, reason| {
            sync(props.value.get_untracked());
            let change = prim.borrow_mut().select(next.as_ref().map(key_of), reason);
            let Some(change) = change else {
                return false;
            };
            direction.set(change.direction);
            version.update(|v| *v += 1);
            cx.emit(TabsEvent::ValueChange(TabsValueChange {
                value: next,
                reason: change.reason,
                direction: change.direction,
            }));
            true
        })
    };

    cx.methods(TabsApi {
        get_value: Rc::new(move || active_value.get_untracked().map(|v| v.to_string())),
        set_value: select.clone(),
    });

    provide_context(TabsContext {
        orientation,
        active_value,
        direction,
        registry,
        next_id: Rc::new(Cell::new(1)),
        version,
        select,
        prim,
    });

    let root = view().gap_2();
    match orientation {
        TabsOrientation::Horizontal => root.child(props.children),
        TabsOrientation::Vertical => root.flex_row().items_start().child(props.children),
    }
}

/// Props for [`TabsList`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabsListProps {
    /// Accessible name read by screen readers for the tablist.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// [`TabsTab`] triggers inside the strip.
    pub children: Prop<Children>,
}

/// Tab strip wrapping `nsh_base::tabs` with arrow-key roving focus and a sliding pill indicator.
#[component]
pub fn TabsList(props: TabsListProps) -> impl IntoElement {
    let orientation = use_context::<TabsContext>()
        .map(|ctx| ctx.orientation)
        .unwrap_or(TabsOrientation::Horizontal);

    let list = base_tabs()
        .orientation(Some(axis(orientation)))
        .accessibility_label(move || props.accessibility_label.get())
        .gap_1()
        .p_1()
        .rounded(tokens::radius)
        .bg(tokens::hover);

    let list = match orientation {
        TabsOrientation::Horizontal => {
            list.flex_row()
                .items_center()
                .indicator_style(|s: StyleRefinement| {
                    s.top(px(4.0))
                        .bottom(px(4.0))
                        .rounded(tokens::radius())
                        .bg(tokens::card())
                })
        }
        TabsOrientation::Vertical => {
            list.flex_col()
                .items_stretch()
                .indicator_style(|s: StyleRefinement| {
                    s.left(px(4.0))
                        .right(px(4.0))
                        .rounded(tokens::radius())
                        .bg(tokens::card())
                })
        }
    };

    list.child(props.children)
}

/// Props for [`TabsTab`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabsTabProps {
    /// Value identifying this tab and pairing it with [`TabsPanel`].
    pub value: Prop<SharedString>,
    /// Visible label inside the tab.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon before the label.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Disables selection and keyboard activation for this tab.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for icon-only tabs.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Secondary accessible description announced after a pause.
    #[prop(default)]
    pub accessibility_description: Prop<Option<SharedString>>,
    /// Custom content renderer receiving [`TabsTabState`].
    pub render: Prop<Option<Renderer<TabsTabState>>>,
}

/// Individual tab trigger inside [`TabsList`].
#[component]
pub fn TabsTab(props: TabsTabProps) -> impl IntoElement {
    let ctx = use_context::<TabsContext>();
    let value = props.value.get_untracked();
    let disabled = computed(move || props.disabled.get());

    if let Some(ctx) = ctx.clone() {
        let id = ctx.register(value.clone(), disabled);
        let cleanup_ctx = ctx;
        cleanup(move || cleanup_ctx.unregister(id));
    }

    let selected = {
        let value = value.clone();
        let ctx = ctx.clone();
        computed(move || ctx.as_ref().is_some_and(|c| c.is_selected(&value)))
    };
    let select = ctx.map(|c| c.select);
    let press_value = props.value.get_untracked();
    let has_render = computed(move || props.render.with(Option::is_some));

    base_tab()
        .selected(move || selected.get())
        .disabled(move || disabled.get())
        .accessibility_label(move || props.accessibility_label.get())
        .accessibility_description(move || props.accessibility_description.get())
        .on_press(move |_: &()| {
            if let Some(select) = &select {
                select(Some(press_value.clone()), TabsValueChangeReason::ItemPress);
            }
        })
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .rounded(tokens::radius)
        .focus_visible(tokens::focus_ring)
        .transition_colors()
        .duration(motion::INSTANT)
        .opacity(move || if disabled.get() { 0.5_f32 } else { 1.0_f32 })
        .child(dynamic(move || {
            if has_render.get() {
                let render = props.render.get()?;
                Some(
                    render
                        .render(
                            "tab",
                            TabsTabState {
                                selected: selected.get(),
                                disabled: disabled.get(),
                            },
                        )
                        .into_element(),
                )
            } else {
                let tone = move || {
                    if selected.get() && !disabled.get() {
                        tokens::foreground()
                    } else {
                        tokens::muted_foreground()
                    }
                };
                let glyph = props.icon.get();
                let mut row = view().flex_row().items_center().gap_2();
                if let Some(glyph) = glyph {
                    row = row.child(view().text_color(tone).child(nsh_icon::icon(glyph)));
                }
                row = row.child(text(props.label).text_sm().text_color(tone));
                Some(row.into_element())
            }
        }))
}

/// Props for [`TabsPanel`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabsPanelProps {
    /// Tab value this panel belongs to.
    pub value: Prop<SharedString>,
    /// Keeps the panel children mounted in the tree while inactive so local state is preserved.
    #[prop(default)]
    pub keep_mounted: Prop<bool>,
    /// Accessible name of the `tabpanel` region.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Content displayed when this tab is selected.
    pub children: Prop<Children>,
}

/// Content panel associated with a [`TabsTab`] of matching `value`.
#[component]
pub fn TabsPanel(props: TabsPanelProps) -> impl IntoElement {
    let ctx = use_context::<TabsContext>();
    let selected = {
        let ctx = ctx.clone();
        computed(move || {
            ctx.as_ref()
                .is_some_and(|c| c.is_selected(&props.value.get()))
        })
    };
    let attrs = move || {
        ctx.as_ref()
            .map(|c| c.prim.borrow().panel_attrs(&key_of(&props.value.get())))
            .unwrap_or_default()
    };

    apply_attrs(view(), attrs)
        .optional_label(props.accessibility_label)
        .accessibility_elements_hidden(move || !selected.get())
        .style_when(move || !selected.get(), |s| s.hidden())
        .child(when(
            move || selected.get() || props.keep_mounted.get(),
            move || props.children,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_between_tracks_forward_backward_and_missing() {
        let order: Vec<SharedString> = vec!["a".into(), "b".into(), "c".into()];
        let a: SharedString = "a".into();
        let b: SharedString = "b".into();
        let c: SharedString = "c".into();
        let z: SharedString = "z".into();

        assert_eq!(
            direction_between(&order, Some(&a), Some(&c)),
            TabsDirection::Forward
        );
        assert_eq!(
            direction_between(&order, Some(&c), Some(&b)),
            TabsDirection::Backward
        );
        assert_eq!(
            direction_between(&order, Some(&b), Some(&b)),
            TabsDirection::None
        );
        assert_eq!(
            direction_between(&order, None, Some(&a)),
            TabsDirection::None
        );
        assert_eq!(
            direction_between(&order, Some(&a), None),
            TabsDirection::None
        );
        assert_eq!(
            direction_between(&order, Some(&a), Some(&z)),
            TabsDirection::None
        );
    }

    #[test]
    fn first_enabled_value_skips_disabled_tabs() {
        let tabs = vec![
            ("first".into(), true),
            ("second".into(), false),
            ("third".into(), false),
        ];
        assert_eq!(first_enabled_value(&tabs), Some("second".into()));

        let all_disabled = vec![("one".into(), true), ("two".into(), true)];
        assert_eq!(first_enabled_value(&all_disabled), None);
    }
}
