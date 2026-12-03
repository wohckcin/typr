//! Pressable toggles and groups of them: which values are pressed, and what a press changes.

use crate::{Attrs, Change, Controllable, Key, Role};

/// Why a standalone or grouped toggle wants to change its pressed state, matching
/// `TogglePressedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum TogglePressedChangeReason {
    /// Pressed by pointer, keyboard, or assistive technology.
    #[default]
    Press,
    /// Changed programmatically through the imperative API.
    Imperative,
}

/// Why a toggle group's pressed value list changed, matching `ToggleGroupValueChangeReason` in
/// `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum ToggleGroupValueChangeReason {
    /// A toggle inside the group was pressed.
    #[default]
    ItemPress,
    /// Changed programmatically through the imperative API.
    Imperative,
}

/// Axis along which a toggle group arranges its toggles and moves arrow-key focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum ToggleGroupOrientation {
    /// Arranged in a row; Left and Right arrow keys step between toggles.
    #[default]
    Horizontal,
    /// Arranged in a column; Up and Down arrow keys step between toggles.
    Vertical,
}

/// A single two-state toggle.
pub struct TogglePrimitive {
    pressed: Controllable<bool>,
    disabled: bool,
}

impl TogglePrimitive {
    pub fn new(pressed: Option<bool>, default: bool, disabled: bool) -> Self {
        Self {
            pressed: Controllable::new(pressed, default),
            disabled,
        }
    }

    pub fn sync(&mut self, pressed: Option<bool>, disabled: bool) {
        self.pressed.sync(pressed);
        self.disabled = disabled;
    }

    pub fn pressed(&self) -> bool {
        *self.pressed.get()
    }

    /// Asks for `pressed`; nothing is reported when disabled or already so.
    pub fn request(
        &mut self,
        pressed: bool,
        reason: TogglePressedChangeReason,
    ) -> Option<Change<bool, TogglePressedChangeReason>> {
        if self.disabled {
            return None;
        }
        self.pressed.request(pressed, reason)
    }

    /// Flips the state the way a press does.
    pub fn press(&mut self) -> Option<Change<bool, TogglePressedChangeReason>> {
        self.request(!self.pressed(), TogglePressedChangeReason::Press)
    }

    /// Sets the state from code.
    pub fn set(&mut self, pressed: bool) -> Option<Change<bool, TogglePressedChangeReason>> {
        self.request(pressed, TogglePressedChangeReason::Imperative)
    }

    pub fn attrs(&self) -> Attrs {
        Attrs {
            role: Some(Role::Button),
            pressed: Some(self.pressed()),
            disabled: self.disabled,
            ..Attrs::default()
        }
    }
}

/// Deduplicates `value`, limits to one item when `!multiple`, and orders known values by `order`.
pub fn normalize_group_value(value: &[Key], multiple: bool, order: &[Key]) -> Vec<Key> {
    let mut deduped: Vec<Key> = Vec::new();
    for item in value {
        if !deduped.contains(item) {
            deduped.push(item.clone());
        }
    }
    if !multiple {
        deduped.truncate(1);
        return deduped;
    }
    let mut sorted = Vec::with_capacity(deduped.len());
    for ordered in order {
        if deduped.contains(ordered) && !sorted.contains(ordered) {
            sorted.push(ordered.clone());
        }
    }
    for extra in deduped {
        if !sorted.contains(&extra) {
            sorted.push(extra);
        }
    }
    sorted
}

/// Computes the next pressed values when toggling `item` to `pressed`, or `None` when refused or
/// unchanged.
pub fn next_group_value(
    current: &[Key],
    item: &Key,
    pressed: bool,
    multiple: bool,
    deselectable: bool,
    order: &[Key],
) -> Option<Vec<Key>> {
    let others = || current.iter().filter(|existing| *existing != item).cloned();
    let next = if multiple {
        let mut raw: Vec<Key> = others().collect();
        if pressed {
            raw.push(item.clone());
        }
        normalize_group_value(&raw, true, order)
    } else if pressed {
        vec![item.clone()]
    } else if !deselectable && current.contains(item) {
        return None;
    } else {
        others().collect()
    };
    (next != current).then_some(next)
}

/// A group of toggles sharing a list of pressed values, kept in strip order.
pub struct ToggleGroupPrimitive {
    value: Controllable<Vec<Key>>,
    multiple: bool,
    deselectable: bool,
    disabled: bool,
}

impl ToggleGroupPrimitive {
    pub fn new(
        value: Option<Vec<Key>>,
        default: Vec<Key>,
        multiple: bool,
        deselectable: bool,
        disabled: bool,
    ) -> Self {
        Self {
            value: Controllable::new(value, normalize_group_value(&default, multiple, &[])),
            multiple,
            deselectable,
            disabled,
        }
    }

    pub fn sync(
        &mut self,
        value: Option<Vec<Key>>,
        multiple: bool,
        deselectable: bool,
        disabled: bool,
    ) {
        self.value.sync(value);
        self.multiple = multiple;
        self.deselectable = deselectable;
        self.disabled = disabled;
    }

    pub fn value(&self) -> &[Key] {
        self.value.get()
    }

    pub fn is_pressed(&self, item: &Key) -> bool {
        self.value.get().contains(item)
    }

    /// Asks for `item` to be `pressed`; `order` is the strip order the value is kept in. Nothing
    /// is reported when the group is disabled, the move is refused, or nothing changes.
    pub fn request(
        &mut self,
        item: &Key,
        pressed: bool,
        order: &[Key],
        reason: ToggleGroupValueChangeReason,
    ) -> Option<Change<Vec<Key>, ToggleGroupValueChangeReason>> {
        if self.disabled {
            return None;
        }
        let next = next_group_value(
            self.value.get(),
            item,
            pressed,
            self.multiple,
            self.deselectable,
            order,
        )?;
        self.value.request(next, reason)
    }

    /// Flips `item` the way a press does.
    pub fn press(
        &mut self,
        item: &Key,
        order: &[Key],
    ) -> Option<Change<Vec<Key>, ToggleGroupValueChangeReason>> {
        let pressed = !self.is_pressed(item);
        self.request(
            item,
            pressed,
            order,
            ToggleGroupValueChangeReason::ItemPress,
        )
    }

    /// Replaces the value from code; it may clear to empty even when not deselectable.
    pub fn set(
        &mut self,
        value: Vec<Key>,
        order: &[Key],
    ) -> Option<Change<Vec<Key>, ToggleGroupValueChangeReason>> {
        if self.disabled {
            return None;
        }
        let next = normalize_group_value(&value, self.multiple, order);
        self.value
            .request(next, ToggleGroupValueChangeReason::Imperative)
    }

    pub fn item_attrs(&self, item: &Key, item_disabled: bool) -> Attrs {
        Attrs {
            role: Some(Role::Button),
            pressed: Some(self.is_pressed(item)),
            disabled: self.disabled || item_disabled,
            ..Attrs::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<Key> {
        names.iter().map(|n| Key::from(*n)).collect()
    }

    fn group(multiple: bool, deselectable: bool, disabled: bool) -> ToggleGroupPrimitive {
        ToggleGroupPrimitive::new(None, Vec::new(), multiple, deselectable, disabled)
    }

    #[test]
    fn single_group_not_deselectable_keeps_one() {
        let order = keys(&["a", "b"]);
        let mut g = group(false, false, false);
        g.press(&order[0], &order);
        assert_eq!(g.value(), &order[..1]);
        assert_eq!(g.press(&order[0], &order), None);
        assert_eq!(g.value(), &order[..1]);
        g.press(&order[1], &order);
        assert_eq!(g.value(), &order[1..]);
        assert_eq!(g.set(Vec::new(), &order).map(|c| c.value), Some(Vec::new()));
    }

    #[test]
    fn single_group_deselectable_clears() {
        let order = keys(&["a"]);
        let mut g = group(false, true, false);
        g.press(&order[0], &order);
        assert_eq!(
            g.press(&order[0], &order).map(|c| c.value),
            Some(Vec::new())
        );
    }

    #[test]
    fn multi_group_keeps_strip_order() {
        let order = keys(&["bold", "italic", "underline"]);
        let mut g = group(true, true, false);
        g.press(&order[2], &order);
        g.press(&order[0], &order);
        assert_eq!(g.value(), &[order[0].clone(), order[2].clone()]);
        let raw = keys(&["underline", "bold", "underline", "extra"]);
        assert_eq!(
            normalize_group_value(&raw, true, &order),
            keys(&["bold", "underline", "extra"])
        );
        assert_eq!(
            normalize_group_value(&raw, false, &order),
            keys(&["underline"])
        );
    }

    #[test]
    fn disabled_group_refuses_press() {
        let order = keys(&["a"]);
        let mut g = group(true, true, true);
        assert_eq!(g.press(&order[0], &order), None);
        assert_eq!(g.set(order.clone(), &order), None);
        assert!(g.value().is_empty());
        assert!(g.item_attrs(&order[0], false).disabled);
    }

    #[test]
    fn controlled_group_reports_without_storing() {
        let order = keys(&["a"]);
        let mut g = ToggleGroupPrimitive::new(Some(Vec::new()), Vec::new(), true, true, false);
        assert!(g.press(&order[0], &order).is_some());
        assert!(g.value().is_empty());
    }

    #[test]
    fn toggle_press_flips_unless_disabled() {
        let mut t = TogglePrimitive::new(None, false, false);
        assert_eq!(t.press().map(|c| c.value), Some(true));
        assert_eq!(t.attrs().pressed, Some(true));
        assert_eq!(t.set(true), None);
        t.sync(None, true);
        assert_eq!(t.press(), None);
    }
}
