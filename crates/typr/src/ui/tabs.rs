//! Composable section tabs aligned with `ui-sdk`'s `Tabs`, `TabsList`, `TabsTab`, `TabsPanel`,
//! and `createTabsController` (`TabsApi`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_base::{tab as base_tab, tabs as base_tabs};
use nsh_core::element::{
    JsHost, JsIn, JsKind, JsObject, JsOwned, Prop, PropEnum, PropError, Renderer, StyleRefinement,
    TsTypes,
};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use super::{motion, tokens};

/// Which axis the tab strip runs along, determining arrow key navigation and layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TabsOrientation {
    /// Arranged horizontally; Left and Right arrow keys move between tabs.
    #[default]
    Horizontal,
    /// Arranged vertically; Up and Down arrow keys move between tabs.
    Vertical,
}

impl TabsOrientation {
    fn axis(self) -> Axis {
        match self {
            TabsOrientation::Horizontal => Axis::Horizontal,
            TabsOrientation::Vertical => Axis::Vertical,
        }
    }
}

/// Which direction selection moved along the tab strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TabsDirection {
    /// Initial selection, cleared selection, or unchanged position.
    #[default]
    None,
    /// Moved to a later tab in strip order.
    Forward,
    /// Moved to an earlier tab in strip order.
    Backward,
}

/// Why the active tab value changed, matching `TabsValueChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TabsValueChangeReason {
    /// User pressed or arrow-navigated to a tab.
    #[default]
    ItemPress,
    /// Caller changed selection via [`TabsApi::set_value`] or [`TabsApi::select`].
    Imperative,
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
}

impl TabsContext {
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
    let (Some(prev), Some(next)) = (previous, next) else {
        return TabsDirection::None;
    };
    let Some(prev_idx) = order.iter().position(|v| v == prev) else {
        return TabsDirection::None;
    };
    let Some(next_idx) = order.iter().position(|v| v == next) else {
        return TabsDirection::None;
    };
    if next_idx > prev_idx {
        TabsDirection::Forward
    } else if next_idx < prev_idx {
        TabsDirection::Backward
    } else {
        TabsDirection::None
    }
}

/// Returns the first tab value whose `disabled` flag is `false`.
pub fn first_enabled_value(tabs: &[(SharedString, bool)]) -> Option<SharedString> {
    tabs.iter()
        .find(|(_, disabled)| !*disabled)
        .map(|(value, _)| value.clone())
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
    let own_value = signal(props.default_value.get_untracked());
    let user_cleared = stored(false);
    let direction = signal(TabsDirection::None);
    let registry: Rc<RefCell<Vec<RegisteredTab>>> = Rc::new(RefCell::new(Vec::new()));
    let version = signal(0_u64);

    let active_value = computed(move || match props.value.get() {
        TabsValue::Uncontrolled => own_value.get(),
        TabsValue::Controlled(v) => v,
    });

    // Auto-select the first enabled registered tab when uncontrolled and no initial value was set,
    // without emitting `ValueChange` (matching `ui-sdk` initial selection behavior).
    {
        let registry = registry.clone();
        effect(move || {
            version.get();
            let is_uncontrolled = props.value.get() == TabsValue::Uncontrolled;
            let tabs_snapshot: Vec<(SharedString, bool)> = registry
                .borrow()
                .iter()
                .map(|entry| {
                    (
                        entry.value.clone(),
                        entry.disabled.try_get().unwrap_or(true),
                    )
                })
                .collect();
            untracked(|| {
                if !is_uncontrolled || own_value.get_untracked().is_some() || user_cleared.get() {
                    return;
                }
                if let Some(first) = first_enabled_value(&tabs_snapshot) {
                    own_value.set(Some(first));
                }
            });
        });
    }

    let select: Rc<dyn Fn(Option<SharedString>, TabsValueChangeReason) -> bool> = {
        let registry = registry.clone();
        Rc::new(move |next, reason| {
            if let Some(target) = next.as_ref()
                && registry
                    .borrow()
                    .iter()
                    .any(|t| t.value == *target && t.disabled.try_get().unwrap_or(false))
            {
                return false;
            }
            let prev = active_value.get_untracked();
            if prev == next {
                return false;
            }
            let order: Vec<SharedString> =
                registry.borrow().iter().map(|t| t.value.clone()).collect();
            let travel = direction_between(&order, prev.as_ref(), next.as_ref());
            user_cleared.replace(next.is_none());
            if props.value.get_untracked() == TabsValue::Uncontrolled {
                own_value.set(next.clone());
            }
            direction.set(travel);
            cx.emit(TabsEvent::ValueChange(TabsValueChange {
                value: next,
                reason,
                direction: travel,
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
        .orientation(Some(orientation.axis()))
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
        let active_value = ctx.as_ref().map(|c| c.active_value);
        computed(move || {
            active_value
                .and_then(|v| v.get())
                .is_some_and(|v| v == value)
        })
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
    let active_value = use_context::<TabsContext>().map(|c| c.active_value);
    let selected = computed(move || {
        active_value
            .and_then(|v| v.get())
            .is_some_and(|v| v == props.value.get())
    });

    view()
        .role(AccessibilityRole::TabPanel)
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
