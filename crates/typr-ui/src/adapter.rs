//! Where typr-ui-core's toolkit-free descriptions meet NSH: a primitive's keymap becomes key
//! bindings, and its [`Attrs`] become a role, accessibility state and focusability.

use std::rc::Rc;

use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::{AccessibilityCurrent, AccessibilityState, Checked};
use typr_ui_core::{Attrs, KeyIntent, Role};

/// Binds every keystroke of `keymap` for as long as the calling owner lives (call it from the
/// effect that decides when the keys apply); each one calls `on` with its intent.
pub fn bind_keys<I: KeyIntent + 'static>(
    keymap: &'static [(&'static str, I)],
    on: impl Fn(I) + Clone + 'static,
) {
    for &(keystroke, intent) in keymap {
        let on = on.clone();
        let options = KeyOptions {
            when: if intent.while_editing() {
                When::Always
            } else {
                When::NotEditing
            },
            repeat: intent.repeats(),
            for_focus: intent.focus_key(),
            ..Default::default()
        };
        on_key_with(keystroke, options, move |_| on(intent));
    }
}

/// Gives `el` the role, accessibility state and focusability `attrs` describes, kept up to date
/// with whatever `attrs` reads.
pub fn apply_attrs(el: View, attrs: impl Fn() -> Attrs + 'static) -> View {
    let attrs = Rc::new(attrs);
    let role_attrs = attrs.clone();
    let focus_attrs = attrs.clone();
    el.role(move || role(role_attrs().role))
        .focusable(move || focus_attrs().tab_stop)
        .accessibility_state(move || state(&attrs()))
}

fn role(role: Option<Role>) -> AccessibilityRole {
    match role {
        None => AccessibilityRole::None,
        Some(Role::Tree) => AccessibilityRole::Tree,
        Some(Role::TreeItem) => AccessibilityRole::TreeItem,
        Some(Role::Group) => AccessibilityRole::Group,
        Some(Role::TabPanel) => AccessibilityRole::TabPanel,
        Some(Role::Tab) => AccessibilityRole::Tab,
        Some(Role::TabList) => AccessibilityRole::Tablist,
        Some(Role::Switch) => AccessibilityRole::Switch,
        Some(Role::Checkbox) => AccessibilityRole::Checkbox,
        Some(Role::Button) => AccessibilityRole::Button,
        Some(Role::TextField) => AccessibilityRole::Textbox,
    }
}

fn state(attrs: &Attrs) -> AccessibilityState {
    AccessibilityState {
        disabled: attrs.disabled,
        selected: attrs.selected.unwrap_or(false),
        checked: attrs.checked.map(|c| c.to_checked()),
        busy: attrs.busy,
        expanded: attrs.expanded,
        pressed: attrs
            .pressed
            .map(|p| if p { Checked::True } else { Checked::False }),
        current: attrs.current.then_some(AccessibilityCurrent::Page),
        ..AccessibilityState::default()
    }
}
