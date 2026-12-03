//! Pressable on/off toggle buttons and exclusive/multi-select toggle groups aligned with
//! `ui-sdk`'s `Toggle`, `ToggleGroup`, `createToggleController` (`ToggleApi`), and
//! `createToggleGroupController` (`ToggleGroupApi`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_base::{toggle as base_toggle, toggle_group as base_toggle_group};
use nsh_core::element::{JsObject, Prop, PropEnum, Renderer};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use super::{motion, size::Size, tokens};

/// Why a standalone or grouped [`Toggle`] wants to change its pressed state, matching
/// `TogglePressedChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum TogglePressedChangeReason {
    /// Pressed by pointer, keyboard, or assistive technology.
    #[default]
    Press,
    /// Changed programmatically via [`ToggleApi::set_pressed`] or [`ToggleApi::toggle`].
    Imperative,
}

/// Why a [`ToggleGroup`]'s pressed value list changed, matching `ToggleGroupValueChangeReason` in
/// `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum ToggleGroupValueChangeReason {
    /// A toggle inside the group was pressed.
    #[default]
    ItemPress,
    /// Changed programmatically via [`ToggleGroupApi::set_value`] or [`ToggleGroupApi::toggle`].
    Imperative,
}

/// Axis along which a [`ToggleGroup`] arranges its toggles and moves arrow-key focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum ToggleGroupOrientation {
    /// Arranged in a row; Left and Right arrow keys step between toggles.
    #[default]
    Horizontal,
    /// Arranged in a column; Up and Down arrow keys step between toggles.
    Vertical,
}

impl ToggleGroupOrientation {
    fn axis(self) -> Axis {
        match self {
            ToggleGroupOrientation::Horizontal => Axis::Horizontal,
            ToggleGroupOrientation::Vertical => Axis::Vertical,
        }
    }
}

/// State passed to [`ToggleProps::render`], matching `ToggleState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct ToggleState {
    /// Whether the toggle is currently pressed.
    pub pressed: bool,
    /// Whether the toggle is disabled (by itself or its enclosing [`ToggleGroup`]).
    pub disabled: bool,
}

/// Payload for [`ToggleEvent::PressedChange`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct TogglePressedChange {
    /// Requested pressed state.
    pub pressed: bool,
    /// Why the change occurred.
    pub reason: TogglePressedChangeReason,
}

/// Payload for [`ToggleGroupEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct ToggleGroupValueChange {
    /// Updated pressed toggle values in strip order.
    pub value: Vec<SharedString>,
    /// Why the change occurred.
    pub reason: ToggleGroupValueChangeReason,
}

/// What [`Toggle`] reports.
#[derive(Event)]
pub enum ToggleEvent {
    /// The toggle's pressed state changed.
    PressedChange(TogglePressedChange),
}

/// What [`ToggleGroup`] reports.
#[derive(Event)]
pub enum ToggleGroupEvent {
    /// The group's list of pressed toggle values changed.
    ValueChange(ToggleGroupValueChange),
}

/// Imperative controller handle for [`Toggle`], matching `createToggleController()` in `ui-sdk`.
pub struct ToggleApi {
    is_pressed: Rc<dyn Fn() -> bool>,
    set_pressed: Rc<dyn Fn(bool, TogglePressedChangeReason) -> bool>,
}

#[methods]
impl ToggleApi {
    /// Returns whether the toggle is currently pressed.
    pub fn is_pressed(&self) -> bool {
        (self.is_pressed)()
    }

    /// Sets the pressed state with [`TogglePressedChangeReason::Imperative`]. Returns `false` if
    /// disabled, refused by an enclosing [`ToggleGroup`], or already matching `pressed`.
    pub fn set_pressed(&self, pressed: bool) -> bool {
        (self.set_pressed)(pressed, TogglePressedChangeReason::Imperative)
    }

    /// Toggles the pressed state with [`TogglePressedChangeReason::Imperative`]. Returns `false` if
    /// disabled or refused by an enclosing [`ToggleGroup`].
    pub fn toggle(&self) -> bool {
        let next = !(self.is_pressed)();
        (self.set_pressed)(next, TogglePressedChangeReason::Imperative)
    }
}

type GroupToggleKeyFn = Rc<dyn Fn(&SharedString, ToggleGroupValueChangeReason) -> bool>;
type GroupKeyPressFn = Rc<dyn Fn(&SharedString, bool, TogglePressedChangeReason) -> bool>;
type GroupKeyApplyFn = Rc<dyn Fn(&SharedString, bool, ToggleGroupValueChangeReason) -> bool>;

/// Imperative controller handle for [`ToggleGroup`], matching `createToggleGroupController()` in
/// `ui-sdk`.
pub struct ToggleGroupApi {
    get_value: Rc<dyn Fn() -> Vec<SharedString>>,
    set_value: Rc<dyn Fn(Vec<SharedString>, ToggleGroupValueChangeReason) -> bool>,
    toggle_key: GroupToggleKeyFn,
}

#[methods]
impl ToggleGroupApi {
    /// Returns the pressed toggle values in strip order.
    pub fn value(&self) -> Vec<String> {
        (self.get_value)()
            .into_iter()
            .map(|v| v.to_string())
            .collect()
    }

    /// Sets the pressed toggle values with [`ToggleGroupValueChangeReason::Imperative`]. Allows
    /// clearing to `[]` even when `deselectable` is `false`. Returns `false` when disabled or
    /// unchanged.
    pub fn set_value(&self, value: Vec<String>) -> bool {
        let next: Vec<SharedString> = value.into_iter().map(SharedString::from).collect();
        (self.set_value)(next, ToggleGroupValueChangeReason::Imperative)
    }

    /// Returns whether `value` is currently pressed in the group.
    pub fn is_pressed(&self, value: String) -> bool {
        let needle = SharedString::from(value);
        (self.get_value)().contains(&needle)
    }

    /// Toggles `value` with [`ToggleGroupValueChangeReason::Imperative`]. Honors `disabled` and
    /// `deselectable`.
    pub fn toggle(&self, value: String) -> bool {
        let key = SharedString::from(value);
        (self.toggle_key)(&key, ToggleGroupValueChangeReason::Imperative)
    }
}

struct RegisteredToggle {
    id: u64,
    value: SharedString,
    disabled: Memo<bool>,
}

#[derive(Clone)]
struct ToggleGroupContext {
    active_value: Memo<Vec<SharedString>>,
    disabled: Memo<bool>,
    registry: Rc<RefCell<Vec<RegisteredToggle>>>,
    next_id: Rc<Cell<u64>>,
    press: GroupKeyPressFn,
}

impl ToggleGroupContext {
    fn register(&self, value: SharedString, disabled: Memo<bool>) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.registry.borrow_mut().push(RegisteredToggle {
            id,
            value,
            disabled,
        });
        id
    }

    fn unregister(&self, id: u64) {
        self.registry.borrow_mut().retain(|item| item.id != id);
    }
}

/// Deduplicates `value`, limits to one item when `!multiple`, and orders known values by `order`.
pub fn normalize_group_value(
    value: &[SharedString],
    multiple: bool,
    order: &[SharedString],
) -> Vec<SharedString> {
    let mut deduped: Vec<SharedString> = Vec::new();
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

/// Computes the next pressed values when toggling `key` to `pressed`, or `None` when refused or
/// unchanged.
pub fn next_group_value(
    current: &[SharedString],
    key: &SharedString,
    pressed: bool,
    multiple: bool,
    deselectable: bool,
    order: &[SharedString],
) -> Option<Vec<SharedString>> {
    let next = if multiple {
        let mut raw: Vec<SharedString> = current
            .iter()
            .filter(|existing| *existing != key)
            .cloned()
            .collect();
        if pressed {
            raw.push(key.clone());
        }
        normalize_group_value(&raw, true, order)
    } else if pressed {
        vec![key.clone()]
    } else if !deselectable && current.contains(key) {
        return None;
    } else {
        current
            .iter()
            .filter(|existing| *existing != key)
            .cloned()
            .collect()
    };

    if next == current { None } else { Some(next) }
}

/// Props for [`Toggle`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleProps {
    /// Size of the button (`Sm`, `Md`, or `Lg`).
    #[prop(default)]
    pub size: Prop<Size>,
    /// Controlled pressed state (`None` for uncontrolled standalone mode). Ignored inside a
    /// [`ToggleGroup`].
    #[prop(default)]
    pub pressed: Prop<Option<bool>>,
    /// Initial pressed state when standalone and uncontrolled.
    #[prop(default)]
    pub default_pressed: Prop<bool>,
    /// Key identifying this toggle inside a [`ToggleGroup`]. Falls back to [`Self::label`].
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// Visible label inside the toggle.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon before [`Self::label`].
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Disables presses on this toggle.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Keeps a disabled standalone toggle in the Tab order while still refusing presses.
    #[prop(default)]
    pub focusable_when_disabled: Prop<bool>,
    /// Accessible name for icon-only toggles.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Custom content renderer receiving [`ToggleState`].
    pub render: Prop<Option<Renderer<ToggleState>>>,
}

/// A two-state button (`aria-pressed`), usable standalone or grouped inside [`ToggleGroup`].
#[component(methods = ToggleApi)]
pub fn Toggle(props: ToggleProps, cx: Scope<ToggleEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let group = use_context::<ToggleGroupContext>();
    let in_group = group.is_some();

    let key = computed(move || {
        props
            .value
            .get()
            .unwrap_or_else(|| props.label.get().clone())
    });

    let effective_disabled = {
        let group = group.clone();
        computed(move || {
            props.disabled.get()
                || group
                    .as_ref()
                    .is_some_and(|g| g.disabled.try_get().unwrap_or(true))
        })
    };

    if let Some(group) = group.clone() {
        let id = group.register(key.get_untracked(), effective_disabled);
        cleanup(move || group.unregister(id));
    }

    let own_pressed = signal(props.default_pressed.get_untracked());
    let active_pressed = {
        let group = group.clone();
        computed(move || {
            if let Some(group) = &group {
                let my_key = key.get();
                group
                    .active_value
                    .try_get()
                    .is_some_and(|vals| vals.contains(&my_key))
            } else {
                props.pressed.get().unwrap_or_else(|| own_pressed.get())
            }
        })
    };

    let apply_pressed: Rc<dyn Fn(bool, TogglePressedChangeReason) -> bool> = {
        let group = group.clone();
        Rc::new(move |next, reason| {
            if effective_disabled.get_untracked() {
                return false;
            }
            if let Some(group) = &group {
                let my_key = key.get_untracked();
                if !(group.press)(&my_key, next, reason) {
                    return false;
                }
                cx.emit(ToggleEvent::PressedChange(TogglePressedChange {
                    pressed: next,
                    reason,
                }));
                return true;
            }
            if active_pressed.get_untracked() == next {
                return false;
            }
            if props.pressed.get_untracked().is_none() {
                own_pressed.set(next);
            }
            cx.emit(ToggleEvent::PressedChange(TogglePressedChange {
                pressed: next,
                reason,
            }));
            true
        })
    };

    cx.methods(ToggleApi {
        is_pressed: Rc::new(move || active_pressed.get_untracked()),
        set_pressed: apply_pressed.clone(),
    });

    let has_render = computed(move || props.render.with(Option::is_some));
    let natively_disabled = move || {
        if !in_group && props.focusable_when_disabled.get() {
            false
        } else {
            effective_disabled.get()
        }
    };

    base_toggle()
        .pressed(move || active_pressed.get())
        .disabled(natively_disabled)
        .accessibility_label(move || props.accessibility_label.get())
        .on_change({
            let apply_pressed = apply_pressed.clone();
            move |next: &bool| {
                apply_pressed(*next, TogglePressedChangeReason::Press);
            }
        })
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(sized.radius())
        .border_1()
        .border_color(tokens::border)
        .bg(move || {
            if active_pressed.get() {
                tokens::selection()
            } else {
                tokens::card()
            }
        })
        .transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if effective_disabled.get() {
                    if active_pressed.get() {
                        tokens::selection()
                    } else {
                        tokens::card()
                    }
                } else if active_pressed.get() {
                    tokens::selection().opacity(0.85)
                } else {
                    tokens::hover()
                }
            })
        })
        .active(move |style| {
            let style = style.bg(move || {
                if effective_disabled.get() {
                    if active_pressed.get() {
                        tokens::selection()
                    } else {
                        tokens::card()
                    }
                } else if active_pressed.get() {
                    tokens::selection().opacity(0.75)
                } else {
                    tokens::hover().opacity(0.9)
                }
            });
            if reduce_motion() {
                style
            } else {
                style.scale(move || {
                    if effective_disabled.get() {
                        1.0
                    } else {
                        motion::PRESS_SCALE
                    }
                })
            }
        })
        .focus_visible(tokens::focus_ring)
        .opacity(move || {
            if effective_disabled.get() {
                0.5_f32
            } else {
                1.0_f32
            }
        })
        .child(dynamic(move || {
            if has_render.get() {
                let render = props.render.get()?;
                Some(
                    render
                        .render(
                            "content",
                            ToggleState {
                                pressed: active_pressed.get(),
                                disabled: effective_disabled.get(),
                            },
                        )
                        .into_element(),
                )
            } else {
                let tone = move || {
                    if active_pressed.get() {
                        tokens::selection_foreground()
                    } else {
                        tokens::foreground()
                    }
                };
                let glyph = props.icon.get();
                let mut row = view().flex_row().items_center().gap_2();
                if let Some(glyph) = glyph {
                    row = row.child(view().text_color(tone).child(nsh_icon::icon(glyph)));
                }
                row = row.child(sized.text(props.label).text_color(tone));
                Some(row.into_element())
            }
        }))
}

/// Props for [`ToggleGroup`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleGroupProps {
    /// Controlled pressed toggle values (`None` for uncontrolled).
    #[prop(default)]
    pub value: Prop<Option<Vec<SharedString>>>,
    /// Initial pressed toggle values when uncontrolled.
    #[prop(default)]
    pub default_value: Prop<Vec<SharedString>>,
    /// Allows pressing several toggles at once; otherwise pressing one unpresses the others.
    #[prop(default)]
    pub multiple: Prop<bool>,
    /// Allows unpressing the currently pressed toggle in single mode (pressing another always
    /// switches, and [`ToggleGroupApi::set_value`] can still pass `[]`).
    #[prop(default = true)]
    pub deselectable: Prop<bool>,
    /// Disables every toggle inside the group.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Axis along which toggles are laid out and arrow keys step.
    #[prop(default)]
    pub orientation: Prop<ToggleGroupOrientation>,
    /// [`Toggle`] children inside the group.
    pub children: Prop<Children>,
}

/// Coordinated group of [`Toggle`] buttons sharing a value list, one Tab stop, and arrow-key
/// navigation.
#[component(methods = ToggleGroupApi)]
pub fn ToggleGroup(props: ToggleGroupProps, cx: Scope<ToggleGroupEvent>) -> impl IntoElement {
    let orientation = props.orientation.get_untracked();
    let registry: Rc<RefCell<Vec<RegisteredToggle>>> = Rc::new(RefCell::new(Vec::new()));
    let group_disabled = computed(move || props.disabled.get());
    let own_value = signal(normalize_group_value(
        &props.default_value.get_untracked(),
        props.multiple.get_untracked(),
        &[],
    ));

    let active_value = computed(move || {
        props
            .value
            .get()
            .unwrap_or_else(|| own_value.get())
            .into_iter()
            .collect::<Vec<_>>()
    });

    let apply_value: Rc<dyn Fn(Vec<SharedString>, ToggleGroupValueChangeReason) -> bool> = {
        let registry = registry.clone();
        Rc::new(move |raw, reason| {
            if props.disabled.get_untracked() {
                return false;
            }
            let order: Vec<SharedString> =
                registry.borrow().iter().map(|t| t.value.clone()).collect();
            let normalized = normalize_group_value(&raw, props.multiple.get_untracked(), &order);
            if active_value.get_untracked() == normalized {
                return false;
            }
            if props.value.get_untracked().is_none() {
                own_value.set(normalized.clone());
            }
            cx.emit(ToggleGroupEvent::ValueChange(ToggleGroupValueChange {
                value: normalized,
                reason,
            }));
            true
        })
    };

    let apply_key_change: GroupKeyApplyFn = {
        let registry = registry.clone();
        let apply_value = apply_value.clone();
        Rc::new(move |key, pressed, reason| {
            if props.disabled.get_untracked() {
                return false;
            }
            let item_disabled = registry
                .borrow()
                .iter()
                .find(|t| t.value == *key)
                .is_some_and(|t| t.disabled.try_get().unwrap_or(false));
            if item_disabled {
                return false;
            }
            let order: Vec<SharedString> =
                registry.borrow().iter().map(|t| t.value.clone()).collect();
            let current = active_value.get_untracked();
            let Some(next) = next_group_value(
                &current,
                key,
                pressed,
                props.multiple.get_untracked(),
                props.deselectable.get_untracked(),
                &order,
            ) else {
                return false;
            };
            apply_value(next, reason)
        })
    };

    let toggle_key: GroupToggleKeyFn = {
        let apply_key_change = apply_key_change.clone();
        Rc::new(move |key, reason| {
            let currently_pressed = active_value.get_untracked().contains(key);
            apply_key_change(key, !currently_pressed, reason)
        })
    };

    cx.methods(ToggleGroupApi {
        get_value: Rc::new(move || active_value.get_untracked()),
        set_value: apply_value,
        toggle_key,
    });

    provide_context(ToggleGroupContext {
        active_value,
        disabled: group_disabled,
        registry,
        next_id: Rc::new(Cell::new(1)),
        press: Rc::new(move |key, pressed, reason| {
            let group_reason = match reason {
                TogglePressedChangeReason::Press => ToggleGroupValueChangeReason::ItemPress,
                TogglePressedChangeReason::Imperative => ToggleGroupValueChangeReason::Imperative,
            };
            apply_key_change(key, pressed, group_reason)
        }),
    });

    let group = base_toggle_group()
        .axis(Some(orientation.axis()))
        .disabled(move || props.disabled.get())
        .gap_1()
        .p_1()
        .rounded(tokens::radius)
        .bg(tokens::hover);

    let group = match orientation {
        ToggleGroupOrientation::Horizontal => group.flex_row().items_center(),
        ToggleGroupOrientation::Vertical => group.flex_col().items_stretch(),
    };

    group.child(props.children)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_group_value_deduplicates_orders_and_truncates_single_mode() {
        let order: Vec<SharedString> = vec!["bold".into(), "italic".into(), "underline".into()];
        let raw: Vec<SharedString> = vec![
            "underline".into(),
            "bold".into(),
            "underline".into(),
            "extra".into(),
        ];

        assert_eq!(
            normalize_group_value(&raw, true, &order),
            vec![
                SharedString::from("bold"),
                "underline".into(),
                "extra".into()
            ]
        );
        assert_eq!(
            normalize_group_value(&raw, false, &order),
            vec![SharedString::from("underline")]
        );
    }

    #[test]
    fn next_group_value_respects_single_deselectable_and_multiple_modes() {
        let order: Vec<SharedString> = vec!["a".into(), "b".into(), "c".into()];
        let a: SharedString = "a".into();
        let b: SharedString = "b".into();
        let c: SharedString = "c".into();

        // Single mode switches directly to b.
        assert_eq!(
            next_group_value(std::slice::from_ref(&a), &b, true, false, false, &order),
            Some(vec![b.clone()])
        );
        // Single mode with deselectable=false refuses unpressing active toggle.
        assert_eq!(
            next_group_value(std::slice::from_ref(&a), &a, false, false, false, &order),
            None
        );
        // Single mode with deselectable=true clears active toggle.
        assert_eq!(
            next_group_value(std::slice::from_ref(&a), &a, false, false, true, &order),
            Some(Vec::new())
        );
        // No-op when pressing already pressed toggle.
        assert_eq!(
            next_group_value(std::slice::from_ref(&a), &a, true, false, true, &order),
            None
        );
        // Multiple mode keeps document strip order.
        assert_eq!(
            next_group_value(std::slice::from_ref(&c), &a, true, true, true, &order),
            Some(vec![a, c])
        );
    }
}
