//! A text field's value: what typing, Escape and a clear press change, and when.

use std::rc::Rc;

use crate::{Change, Controllable, KeyIntent};

/// Why a text field's value changed, matching `InputValueChangeReason` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum InputValueChangeReason {
    /// Typed or pasted by the user.
    #[default]
    InputChange,
    /// Cleared via the inline clear button or Escape key.
    ClearPress,
    /// Restored to the default value.
    Reset,
    /// Changed programmatically.
    Imperative,
}

/// What a key does while a field has focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputIntent {
    Escape,
}

impl KeyIntent for InputIntent {
    fn repeats(self) -> bool {
        false
    }

    fn focus_key(self) -> bool {
        false
    }

    fn while_editing(self) -> bool {
        true
    }
}

const KEYMAP: [(&str, InputIntent); 1] = [("escape", InputIntent::Escape)];

/// Reports whether an input group's clear control should be visible and active.
pub fn can_clear(value: &str, clearable: bool, disabled: bool, read_only: bool) -> bool {
    clearable && !value.is_empty() && !disabled && !read_only
}

/// A text field's value, with the locks that refuse edits.
pub struct InputPrimitive {
    value: Controllable<Rc<str>>,
    clearable: bool,
    disabled: bool,
    read_only: bool,
}

impl InputPrimitive {
    pub fn new(
        value: Option<Rc<str>>,
        default: Rc<str>,
        clearable: bool,
        disabled: bool,
        read_only: bool,
    ) -> Self {
        Self {
            value: Controllable::new(value, default),
            clearable,
            disabled,
            read_only,
        }
    }

    pub fn sync(
        &mut self,
        value: Option<Rc<str>>,
        clearable: bool,
        disabled: bool,
        read_only: bool,
    ) {
        self.value.sync(value);
        self.clearable = clearable;
        self.disabled = disabled;
        self.read_only = read_only;
    }

    pub fn value(&self) -> &Rc<str> {
        self.value.get()
    }

    pub fn keymap(&self) -> &'static [(&'static str, InputIntent)] {
        &KEYMAP
    }

    /// Asks for `next`; nothing is reported when locked or unchanged.
    pub fn request(
        &mut self,
        next: Rc<str>,
        reason: InputValueChangeReason,
    ) -> Option<Change<Rc<str>, InputValueChangeReason>> {
        if self.disabled || self.read_only {
            return None;
        }
        self.value.request(next, reason)
    }

    pub fn type_text(&mut self, v: Rc<str>) -> Option<Change<Rc<str>, InputValueChangeReason>> {
        self.request(v, InputValueChangeReason::InputChange)
    }

    /// Clears the field when there is something to clear; otherwise `None`, so Escape falls
    /// through to the enclosing popup.
    pub fn escape(&mut self) -> Option<Change<Rc<str>, InputValueChangeReason>> {
        if !can_clear(self.value(), self.clearable, self.disabled, self.read_only) {
            return None;
        }
        self.request(Rc::from(""), InputValueChangeReason::ClearPress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(value: &str, clearable: bool, read_only: bool) -> InputPrimitive {
        InputPrimitive::new(None, Rc::from(value), clearable, false, read_only)
    }

    #[test]
    fn escape_with_nothing_to_clear_is_not_claimed() {
        assert_eq!(field("", true, false).escape(), None);
        assert_eq!(field("abc", false, false).escape(), None);
    }

    #[test]
    fn escape_clears_a_filled_clearable_field() {
        let mut input = field("abc", true, false);
        let change = input.escape().expect("cleared");
        assert_eq!(&*change.value, "");
        assert_eq!(change.reason, InputValueChangeReason::ClearPress);
        assert_eq!(&**input.value(), "");
    }

    #[test]
    fn read_only_input_refuses_typing() {
        let mut input = field("abc", true, true);
        assert_eq!(input.type_text(Rc::from("abcd")), None);
        assert_eq!(input.escape(), None);
        assert_eq!(&**input.value(), "abc");
    }

    #[test]
    fn controlled_typing_reports_without_storing() {
        let mut input = InputPrimitive::new(Some(Rc::from("a")), Rc::from(""), false, false, false);
        assert!(input.type_text(Rc::from("ab")).is_some());
        assert_eq!(&**input.value(), "a");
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
