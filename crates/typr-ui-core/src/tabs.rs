//! Tabs: which tab is selected, which way selection moved, and what each tab and panel shows.

use crate::{Attrs, Controllable, Key, Role};

/// Which axis the tab strip runs along, determining arrow key navigation and layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TabsOrientation {
    /// Arranged horizontally; Left and Right arrow keys move between tabs.
    #[default]
    Horizontal,
    /// Arranged vertically; Up and Down arrow keys move between tabs.
    Vertical,
}

/// Which direction selection moved along the tab strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TabsValueChangeReason {
    /// User pressed or arrow-navigated to a tab.
    #[default]
    ItemPress,
    /// Caller changed selection through the imperative API.
    Imperative,
}

/// A requested move of the selection, and which way it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabsChange {
    /// The newly selected tab, or `None` when cleared.
    pub value: Option<Key>,
    pub reason: TabsValueChangeReason,
    pub direction: TabsDirection,
}

/// Computes the direction of travel from `previous` to `next` in strip `order`.
pub fn direction_between(
    order: &[Key],
    previous: Option<&Key>,
    next: Option<&Key>,
) -> TabsDirection {
    let (Some(prev), Some(next)) = (previous, next) else {
        return TabsDirection::None;
    };
    let index = |key: &Key| order.iter().position(|k| k == key);
    match (index(prev), index(next)) {
        (Some(a), Some(b)) if b > a => TabsDirection::Forward,
        (Some(a), Some(b)) if b < a => TabsDirection::Backward,
        _ => TabsDirection::None,
    }
}

/// Returns the first tab whose `disabled` flag is `false`.
pub fn first_enabled_value(tabs: &[(Key, bool)]) -> Option<Key> {
    tabs.iter()
        .find(|(_, disabled)| !*disabled)
        .map(|(key, _)| key.clone())
}

/// The selection of a tab strip over its tabs, each `(key, disabled)` in strip order.
pub struct TabsPrimitive {
    value: Controllable<Option<Key>>,
    controlled: bool,
    tabs: Vec<(Key, bool)>,
    user_cleared: bool,
}

impl TabsPrimitive {
    /// `value` is `Some(selection)` when controlled (the selection itself may be `None`).
    pub fn new(value: Option<Option<Key>>, default: Option<Key>, tabs: Vec<(Key, bool)>) -> Self {
        let mut tabs_state = Self {
            controlled: value.is_some(),
            value: Controllable::new(value, default),
            tabs,
            user_cleared: false,
        };
        tabs_state.settle();
        tabs_state
    }

    pub fn sync(&mut self, value: Option<Option<Key>>, tabs: Vec<(Key, bool)>) {
        self.controlled = value.is_some();
        self.value.sync(value);
        self.tabs = tabs;
        self.settle();
    }

    /// An uncontrolled strip nobody has chosen from yet selects its first enabled tab, silently.
    fn settle(&mut self) {
        if self.controlled || self.user_cleared || self.value.get().is_some() {
            return;
        }
        if let Some(first) = first_enabled_value(&self.tabs) {
            let _ = self.value.request(Some(first), ());
        }
    }

    pub fn value(&self) -> Option<&Key> {
        self.value.get().as_ref()
    }

    /// The direction of travel from `from` to `to` in strip order.
    pub fn direction(&self, from: Option<&Key>, to: Option<&Key>) -> TabsDirection {
        let order: Vec<Key> = self.tabs.iter().map(|(k, _)| k.clone()).collect();
        direction_between(&order, from, to)
    }

    /// Selects `next` (or clears with `None`); a disabled tab or the current selection reports
    /// nothing.
    pub fn select(
        &mut self,
        next: Option<Key>,
        reason: TabsValueChangeReason,
    ) -> Option<TabsChange> {
        if let Some(target) = &next
            && self
                .tabs
                .iter()
                .any(|(k, disabled)| k == target && *disabled)
        {
            return None;
        }
        let previous = self.value.get().clone();
        if previous == next {
            return None;
        }
        let direction = self.direction(previous.as_ref(), next.as_ref());
        self.user_cleared = next.is_none();
        self.value.request(next.clone(), ())?;
        Some(TabsChange {
            value: next,
            reason,
            direction,
        })
    }

    pub fn tab_attrs(&self, key: &Key) -> Attrs {
        Attrs {
            role: Some(Role::Tab),
            selected: Some(self.value() == Some(key)),
            disabled: self.tabs.iter().any(|(k, disabled)| k == key && *disabled),
            ..Attrs::default()
        }
    }

    /// A panel's role; whether it shows is [`Self::tab_attrs`]'s `selected` of its tab.
    pub fn panel_attrs(&self, _key: &Key) -> Attrs {
        Attrs {
            role: Some(Role::TabPanel),
            ..Attrs::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(spec: &[(&str, bool)]) -> Vec<(Key, bool)> {
        spec.iter().map(|(k, d)| (Key::from(*k), *d)).collect()
    }

    #[test]
    fn tabs_select_disabled_is_refused() {
        let mut t = TabsPrimitive::new(None, None, tabs(&[("a", false), ("b", true)]));
        assert_eq!(
            t.select(Some("b".into()), TabsValueChangeReason::ItemPress),
            None
        );
        assert_eq!(t.value().map(|k| &**k), Some("a"));
        assert!(t.tab_attrs(&"b".into()).disabled);
    }

    #[test]
    fn tabs_default_is_first_enabled() {
        let t = TabsPrimitive::new(None, None, tabs(&[("x", true), ("y", false), ("z", false)]));
        assert_eq!(t.value().map(|k| &**k), Some("y"));
        let all_off = tabs(&[("one", true), ("two", true)]);
        assert_eq!(first_enabled_value(&all_off), None);
        // A chosen default wins, and a cleared strip stays cleared.
        let mut t = TabsPrimitive::new(None, Some("z".into()), tabs(&[("y", false), ("z", false)]));
        assert_eq!(t.value().map(|k| &**k), Some("z"));
        t.select(None, TabsValueChangeReason::Imperative);
        t.sync(None, tabs(&[("y", false), ("z", false)]));
        assert_eq!(t.value(), None);
    }

    #[test]
    fn direction_between_orders_by_strip() {
        let t = TabsPrimitive::new(
            None,
            None,
            tabs(&[("a", false), ("b", false), ("c", false)]),
        );
        let k = |s: &str| Some(Key::from(s));
        let dir = |a: Option<Key>, b: Option<Key>| t.direction(a.as_ref(), b.as_ref());
        assert_eq!(dir(k("a"), k("c")), TabsDirection::Forward);
        assert_eq!(dir(k("c"), k("b")), TabsDirection::Backward);
        assert_eq!(dir(k("b"), k("b")), TabsDirection::None);
        assert_eq!(dir(None, k("a")), TabsDirection::None);
        assert_eq!(dir(k("a"), k("z")), TabsDirection::None);
    }

    #[test]
    fn select_reports_direction_and_controlled_keeps_value() {
        let strip = tabs(&[("a", false), ("b", false)]);
        let mut t = TabsPrimitive::new(Some(Some("a".into())), None, strip);
        let change = t.select(Some("b".into()), TabsValueChangeReason::ItemPress);
        assert_eq!(change.map(|c| c.direction), Some(TabsDirection::Forward));
        assert_eq!(t.value().map(|k| &**k), Some("a"));
    }
}
