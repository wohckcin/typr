//! A two-state checkbox: ticked or not, flipped by a press.

use crate::{Attrs, Change, Controllable, Role, TreeCheckedState};

/// A checkbox whose state its parent supplies; a press reports the flipped state.
pub struct CheckboxPrimitive {
    checked: Controllable<bool>,
}

impl CheckboxPrimitive {
    pub fn new(checked: bool) -> Self {
        Self {
            checked: Controllable::new(Some(checked), checked),
        }
    }

    pub fn sync(&mut self, checked: bool) {
        self.checked.sync(Some(checked));
    }

    pub fn checked(&self) -> bool {
        *self.checked.get()
    }

    /// Asks for the opposite state.
    pub fn press(&mut self) -> Option<Change<bool, ()>> {
        self.checked.request(!self.checked(), ())
    }

    pub fn attrs(&self) -> Attrs {
        Attrs {
            role: Some(Role::Checkbox),
            checked: Some(if self.checked() {
                TreeCheckedState::Checked
            } else {
                TreeCheckedState::Unchecked
            }),
            tab_stop: true,
            ..Attrs::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_reports_the_flip_and_waits_for_the_parent() {
        let mut checkbox = CheckboxPrimitive::new(false);
        assert_eq!(checkbox.press().map(|c| c.value), Some(true));
        assert!(!checkbox.checked());
        checkbox.sync(true);
        assert_eq!(checkbox.press().map(|c| c.value), Some(false));
    }

    #[test]
    fn attrs_name_the_checkbox_role() {
        assert_eq!(
            CheckboxPrimitive::new(true).attrs().checked,
            Some(TreeCheckedState::Checked)
        );
    }
}
