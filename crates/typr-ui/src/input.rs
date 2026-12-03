//! Single-line or multiline text field aligned with `ui-sdk`'s `Input`, `InputGroup`,
//! `InputClear`, and `InputController` APIs.

use std::rc::Rc;

use nsh_base::{button as base_button, input as base_input};
use std::cell::RefCell;

use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use typr_ui_core::{Change, InputPrimitive, can_clear as core_can_clear};

pub use typr_ui_core::InputValueChangeReason;

use super::adapter::bind_keys;
use super::{motion, size::Size, tokens};

/// Snapshot of an input's state, matching `InputState` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct InputState {
    /// Whether the field holds any text.
    pub filled: bool,
    /// Whether the field is disabled.
    pub disabled: bool,
    /// Whether the field is read-only.
    pub read_only: bool,
    /// Whether the field is required.
    pub required: bool,
}

/// Payload for [`InputEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct InputValueChange {
    /// The updated text value.
    pub value: SharedString,
    /// Why the value changed.
    pub reason: InputValueChangeReason,
}

/// Payload for [`InputEvent::Submit`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct InputSubmit {
    /// The submitted text value.
    pub value: SharedString,
}

/// What [`Input`] reports.
#[derive(Event)]
pub enum InputEvent {
    /// The text value changed.
    ValueChange(InputValueChange),
    /// The user submitted the field (e.g. pressing Return on a single-line input).
    Submit(InputSubmit),
    /// The input gained keyboard focus.
    Focus,
    /// The input lost keyboard focus.
    Blur,
}

/// Imperative handle for an [`Input`] component, matching `createInputController()` in `ui-sdk`.
pub struct InputApi {
    get_value: Rc<dyn Fn() -> String>,
    set_value: Rc<dyn Fn(String, InputValueChangeReason) -> bool>,
    get_default: Rc<dyn Fn() -> SharedString>,
    focus: Rc<dyn Fn()>,
}

#[methods]
impl InputApi {
    /// Returns the current text value.
    pub fn value(&self) -> String {
        (self.get_value)()
    }

    /// Sets the value as an imperative change (`InputValueChangeReason::Imperative`). Returns
    /// `false` when disabled, read-only, or unchanged.
    pub fn set_value(&self, value: String) -> bool {
        (self.set_value)(value, InputValueChangeReason::Imperative)
    }

    /// Clears the value as an imperative change (`InputValueChangeReason::Imperative`). Returns
    /// `false` when disabled, read-only, or already empty.
    pub fn clear(&self) -> bool {
        (self.set_value)(String::new(), InputValueChangeReason::Imperative)
    }

    /// Restores the field to `default_value` (`InputValueChangeReason::Reset`). Returns `false`
    /// when disabled, read-only, or already equal to `default_value`.
    pub fn reset(&self) -> bool {
        let default = (self.get_default)().to_string();
        (self.set_value)(default, InputValueChangeReason::Reset)
    }

    /// Moves keyboard focus into the input unless disabled.
    pub fn focus(&self) {
        (self.focus)();
    }
}

/// Props for [`Input`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct InputProps {
    /// How large the input is: height, padding, text, and radius together.
    #[prop(default)]
    pub size: Prop<Size>,
    /// Controlled text value (`Some` for controlled, `None` for uncontrolled).
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// Initial value when [`Self::value`] is `None`, and the value restored by [`InputApi::reset`].
    #[prop(default)]
    pub default_value: Prop<SharedString>,
    /// Text shown while the field is empty.
    #[prop(default)]
    pub placeholder: Prop<SharedString>,
    /// Optional visible label rendered above the field.
    #[prop(default)]
    pub label: Prop<Option<SharedString>>,
    /// Disables the field: leaves Tab order, dims visually, and refuses edits.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Makes the field read-only: stays focusable while refusing edits and hiding the clear button.
    #[prop(default)]
    pub read_only: Prop<bool>,
    /// Marks the field as required.
    #[prop(default)]
    pub required: Prop<bool>,
    /// Marks the field invalid for assistive technology and draws the destructive border tone.
    #[prop(default)]
    pub invalid: Prop<bool>,
    /// Shows an inline clear button while non-empty, enabled, and editable, and lets Escape clear
    /// non-empty text first.
    #[prop(default)]
    pub clearable: Prop<bool>,
    /// Accessible name of the inline clear button.
    #[prop(default)]
    pub clear_accessibility_label: Prop<Option<SharedString>>,
    /// Focuses the field automatically when mounted.
    #[prop(default)]
    pub auto_focus: Prop<bool>,
    /// Masks typed text for sensitive fields such as passwords.
    #[prop(default)]
    pub masked: Prop<bool>,
    /// Allows multiple lines of text.
    #[prop(default)]
    pub multiline: Prop<bool>,
    /// Maximum number of Unicode scalar values accepted.
    #[prop(default)]
    pub max_length: Prop<Option<u32>>,
    /// Accessible name for screen readers (defaults to [`Self::label`] when unset).
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Element describing the field (such as help or error text).
    #[prop(default)]
    pub accessibility_described_by: Prop<Option<nsh_core::element::ElementTarget>>,
    /// Optional leading adornment inside the field frame.
    pub leading: Prop<Option<Slot>>,
    /// Optional trailing adornment inside the field frame (after the clear button).
    pub trailing: Prop<Option<Slot>>,
}

/// Runs a step on the primitive and reports whether it changed the value.
type Drive = Rc<
    dyn Fn(&dyn Fn(&mut InputPrimitive) -> Option<Change<Rc<str>, InputValueChangeReason>>) -> bool,
>;

/// Computes an [`InputState`] snapshot from the current value and lock flags.
pub fn input_state(value: &str, disabled: bool, read_only: bool, required: bool) -> InputState {
    InputState {
        filled: !value.is_empty(),
        disabled,
        read_only,
        required,
    }
}

/// Reports whether an input group's clear control should be visible and active.
pub fn can_clear(value: &str, clearable: bool, disabled: bool, read_only: bool) -> bool {
    core_can_clear(value, clearable, disabled, read_only)
}

/// A text field with `ui-sdk` controlled/uncontrolled value, clearable/Escape behavior, group
/// adornments, states, and imperative [`InputApi`].
#[component(methods = InputApi)]
pub fn Input(props: InputProps, cx: Scope<InputEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let own_value = signal(props.default_value.get_untracked());
    let active_value = computed(move || props.value.get().unwrap_or_else(|| own_value.get()));
    let focused = signal(false);
    let field_ref = element_ref();

    let show_clear = computed(move || {
        active_value.with(|v| {
            can_clear(
                v.as_str(),
                props.clearable.get(),
                props.disabled.get(),
                props.read_only.get(),
            )
        })
    });

    let prim = Rc::new(RefCell::new(InputPrimitive::new(
        props.value.get_untracked().map(|v| Rc::from(v.as_str())),
        Rc::from(props.default_value.get_untracked().as_str()),
        props.clearable.get_untracked(),
        props.disabled.get_untracked(),
        props.read_only.get_untracked(),
    )));

    // Runs `step` on the primitive synced to the props, stores an accepted change when
    // uncontrolled, and reports it. The borrow is dropped before anything is emitted.
    let drive: Drive = {
        let prim = prim.clone();
        Rc::new(move |step| {
            let change = {
                let mut p = prim.borrow_mut();
                p.sync(
                    props.value.get_untracked().map(|v| Rc::from(v.as_str())),
                    props.clearable.get_untracked(),
                    props.disabled.get_untracked(),
                    props.read_only.get_untracked(),
                );
                step(&mut p)
            };
            let Some(change) = change else {
                return false;
            };
            let next = SharedString::from(change.value.to_string());
            if props.value.get_untracked().is_none() {
                own_value.set(next.clone());
            }
            cx.emit(InputEvent::ValueChange(InputValueChange {
                value: next,
                reason: change.reason,
            }));
            true
        })
    };
    let apply_value: Rc<dyn Fn(SharedString, InputValueChangeReason) -> bool> = {
        let drive = drive.clone();
        Rc::new(move |next, reason| {
            let next: Rc<str> = Rc::from(next.as_str());
            drive(&|p| p.request(next.clone(), reason))
        })
    };

    // Escape empties a filled clearable field while focused so enclosing dialogs stay open until
    // the field is empty, matching `inputGroup`'s `escapeKey` in `ui-sdk`.
    {
        let drive = drive.clone();
        effect(move || {
            if !(focused.get() && show_clear.get()) {
                return;
            }
            let drive = drive.clone();
            let keymap = prim.borrow().keymap();
            bind_keys(keymap, move |_| {
                drive(&|p| p.escape());
            });
        });
    }

    let focus_if_enabled = move || {
        if !props.disabled.get_untracked() {
            field_ref.focus();
        }
    };

    cx.methods(InputApi {
        get_value: Rc::new(move || active_value.get_untracked().to_string()),
        set_value: {
            let apply_value = apply_value.clone();
            Rc::new(move |value, reason| apply_value(SharedString::from(value), reason))
        },
        get_default: Rc::new(move || props.default_value.get_untracked()),
        focus: Rc::new(focus_if_enabled),
    });

    let mut field = base_input()
        .element_ref(&field_ref)
        .flex_1()
        .min_w(px(0.0))
        .text_color(move || color(tokens::foreground()))
        .placeholder_color(move || color(tokens::muted_foreground()))
        .caret_color(move || color(tokens::foreground()))
        .selection_color(move || color(tokens::selection()))
        .value(move || active_value.get().to_string())
        .placeholder(move || props.placeholder.get().to_string())
        .disabled(move || props.disabled.get())
        .readonly(move || props.read_only.get())
        .auto_focus(move || props.auto_focus.get())
        .masked(move || props.masked.get())
        .multiline(move || props.multiline.get())
        .optional_label(move || {
            props
                .accessibility_label
                .get()
                .or_else(|| props.label.get())
        })
        .accessibility_described_by_target(props.accessibility_described_by)
        .accessibility_state(move || AccessibilityState {
            invalid: props.invalid.get(),
            disabled: props.disabled.get(),
            ..AccessibilityState::default()
        })
        .focus_visible(tokens::focus_ring)
        .on_focus(move || {
            focused.set(true);
            cx.emit(InputEvent::Focus);
        })
        .on_blur(move || {
            focused.set(false);
            cx.emit(InputEvent::Blur);
        })
        .on_change({
            let apply_value = apply_value.clone();
            move |text: &str| {
                apply_value(
                    SharedString::from(text.to_owned()),
                    InputValueChangeReason::InputChange,
                );
            }
        })
        .on_submit(move |text: &str| {
            if !props.disabled.get_untracked() {
                cx.emit(InputEvent::Submit(InputSubmit {
                    value: SharedString::from(text.to_owned()),
                }));
            }
        });

    field = match sized {
        Size::Sm => field.text_xs(),
        Size::Md => field.text_sm(),
        Size::Lg => field.text_base(),
    };
    if let Some(len) = props.max_length.get_untracked() {
        field = field.max_length(len);
    }

    let has_leading = props.leading.with_untracked(Option::is_some);
    let has_trailing = props.trailing.with_untracked(Option::is_some);

    let mut group = view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .rounded(sized.radius())
        .bg(tokens::card)
        .border_1()
        .border_color(move || {
            if props.invalid.get() {
                tokens::destructive()
            } else if focused.get() {
                tokens::ring()
            } else {
                tokens::border()
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .opacity(move || {
            if props.disabled.get() {
                0.5_f32
            } else {
                1.0_f32
            }
        });

    if has_leading {
        group = group.child(
            view()
                .flex_shrink_0()
                .on_press(focus_if_enabled)
                .child(props.leading.place(|e| e)),
        );
    }

    group = group.child(field).child(when(show_clear, move || {
        let apply_value = apply_value.clone();
        base_button()
            .focusable(false)
            .accessibility_label(move || {
                props
                    .clear_accessibility_label
                    .get()
                    .or_else(|| Some("Clear input".into()))
            })
            .on_press(move || {
                apply_value(SharedString::default(), InputValueChangeReason::ClearPress);
                field_ref.focus();
            })
            .p_1()
            .rounded(sized.radius())
            .hover(|s| s.bg(tokens::hover))
            .text_color(tokens::muted_foreground)
            .child(nsh_icon::icon(Lucide::X))
    }));

    if has_trailing {
        group = group.child(
            view()
                .flex_shrink_0()
                .on_press(focus_if_enabled)
                .child(props.trailing.place(|e| e)),
        );
    }

    view()
        .gap_1()
        .child(when(
            move || props.label.with(Option::is_some),
            move || {
                view().on_press(focus_if_enabled).child(
                    sized
                        .text(move || props.label.get().unwrap_or_default())
                        .text_color(tokens::muted_foreground),
                )
            },
        ))
        .child(group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_state_tracks_filled_and_flags() {
        assert_eq!(
            input_state("", false, false, false),
            InputState {
                filled: false,
                disabled: false,
                read_only: false,
                required: false,
            }
        );
        assert_eq!(
            input_state("hello", true, true, true),
            InputState {
                filled: true,
                disabled: true,
                read_only: true,
                required: true,
            }
        );
    }

    #[test]
    fn can_clear_requires_non_empty_clearable_and_unlocked() {
        assert!(can_clear("abc", true, false, false));
        assert!(!can_clear("", true, false, false));
        assert!(!can_clear("abc", false, false, false));
        assert!(!can_clear("abc", true, true, false));
        assert!(!can_clear("abc", true, false, true));
    }
}
