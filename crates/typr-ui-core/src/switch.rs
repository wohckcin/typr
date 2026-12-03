//! A two-state switch: on or off, flipped by a press.

use crate::{Attrs, Change, Controllable, Role};

/// A switch whose state its parent supplies; a press reports the flipped state.
pub struct SwitchPrimitive {
    on: Controllable<bool>,
}

impl SwitchPrimitive {
    pub fn new(on: bool) -> Self {
        Self {
            on: Controllable::new(Some(on), on),
        }
    }

    pub fn sync(&mut self, on: bool) {
        self.on.sync(Some(on));
    }

    pub fn on(&self) -> bool {
        *self.on.get()
    }

    /// Asks for the opposite state.
    pub fn press(&mut self) -> Option<Change<bool, ()>> {
        self.on.request(!self.on(), ())
    }

    pub fn attrs(&self) -> Attrs {
        Attrs {
            role: Some(Role::Switch),
            pressed: Some(self.on()),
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
        let mut switch = SwitchPrimitive::new(false);
        assert_eq!(switch.press().map(|c| c.value), Some(true));
        assert!(!switch.on());
        switch.sync(true);
        assert_eq!(switch.press().map(|c| c.value), Some(false));
    }

    #[test]
    fn attrs_name_the_switch_role() {
        assert_eq!(SwitchPrimitive::new(true).attrs().role, Some(Role::Switch));
    }
}
