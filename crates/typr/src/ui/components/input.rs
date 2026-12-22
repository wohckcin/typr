//! A single-line text field: the host input with the app's frame, sizes and focus ring.

use std::rc::Rc;

use nsh_base::input as base_input;
use nsh_core::element::{JsObject, Prop};
use nsh_core::prelude::*;

use crate::ui::{motion, size::Size, status::keycap, tokens};

/// Payload for [`InputEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct InputValueChange {
    /// The updated text value.
    pub value: SharedString,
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
    /// The user changed the text.
    ValueChange(InputValueChange),
    /// The user pressed Return.
    Submit(InputSubmit),
    /// Focus left the field.
    Blur,
}

/// Imperative handle for an [`Input`] component.
pub struct InputApi {
    focus: Rc<dyn Fn()>,
}

#[methods]
impl InputApi {
    /// Moves keyboard focus into the input.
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
    /// Controlled text (`Some`); `None` leaves the text to the field.
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// The first text while [`Self::value`] is `None`.
    #[prop(default)]
    pub default_value: Prop<SharedString>,
    /// Text shown while the field is empty.
    #[prop(default)]
    pub placeholder: Prop<SharedString>,
    /// Accessible name for screen readers.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Focuses the field automatically when mounted.
    #[prop(default)]
    pub auto_focus: Prop<bool>,
    /// Marks the field invalid and draws the destructive border.
    #[prop(default)]
    pub invalid: Prop<bool>,
    /// Optional shortcut keycap shown at the trailing edge while the input is empty.
    #[prop(default)]
    pub trailing_keycap: Prop<Option<SharedString>>,
    /// Renders the input as a capsule search pill (`rounded_full`).
    #[prop(default)]
    pub pill: Prop<bool>,
}

/// A text field in the app's frame.
#[component(methods = InputApi)]
pub fn Input(props: InputProps, cx: Scope<InputEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let focused = signal(false);
    let has_text = signal(props.default_value.with_untracked(|v| !v.is_empty()));
    let field_ref = element_ref();

    cx.methods(InputApi {
        focus: Rc::new(move || field_ref.focus()),
    });

    let mut field = base_input()
        .element_ref(&field_ref)
        .flex_1()
        .min_w(px(0.0))
        .text_color(move || color(tokens::foreground()))
        .placeholder_color(move || color(tokens::input_placeholder()))
        .caret_color(move || color(tokens::foreground()))
        .selection_color(move || color(tokens::selection()))
        .default_value(move || props.default_value.get().to_string())
        .placeholder(move || props.placeholder.get().to_string())
        .auto_focus(move || props.auto_focus.get())
        .optional_label(move || props.accessibility_label.get())
        .accessibility_state(move || AccessibilityState {
            invalid: props.invalid.get(),
            ..AccessibilityState::default()
        })
        .focus_visible(tokens::focus_ring)
        .on_focus(move || focused.set(true))
        .on_blur(move || {
            focused.set(false);
            cx.emit(InputEvent::Blur);
        })
        .on_change(move |text: &str| {
            has_text.set(!text.is_empty());
            cx.emit(InputEvent::ValueChange(InputValueChange {
                value: SharedString::from(text.to_owned()),
            }));
        })
        .on_submit(move |text: &str| {
            cx.emit(InputEvent::Submit(InputSubmit {
                value: SharedString::from(text.to_owned()),
            }));
        });

    field = match sized {
        Size::Sm => field.text_xs(),
        Size::Md => field.text_sm(),
        Size::Lg => field.text_base(),
    };
    // Controlled only when the caller passes a value: the host keeps its own text otherwise.
    if props.value.with_untracked(Option::is_some) {
        field = field.value(move || props.value.get().unwrap_or_default().to_string());
    }

    let keycap_slot = dynamic(move || {
        let chord = props.trailing_keycap.get().filter(|c| !c.is_empty())?;
        let is_empty = match props.value.get() {
            Some(value) => value.is_empty(),
            None => !has_text.get(),
        };
        is_empty.then(|| view().pl_2().flex_shrink_0().child(keycap().chord(chord)))
    });

    view()
        .flex_row()
        .items_center()
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .rounded(move || {
            if props.pill.get() {
                tokens::radius_full()
            } else {
                tokens::radius_field()
            }
        })
        .bg(tokens::input)
        .border_1()
        .border_color(move || {
            if props.invalid.get() {
                tokens::destructive()
            } else if focused.get() {
                tokens::input_border_active()
            } else {
                tokens::control_border()
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .child(field)
        .child(keycap_slot)
}
