//! A menu of commands: nsh_base's menu in the app's popup surface.

use nsh_base::{menu as base_menu, menu_item};
use nsh_core::{element::StyleRefinement, prelude::*};

use crate::ui::tokens;

/// The popup surface every anchored overlay shares.
fn popup() -> nsh_core::element::StyleRefinement {
    StyleRefinement::default()
        .min_w(px(192.0))
        .p_1()
        .rounded(tokens::radius)
        .border_1()
        .border_color(tokens::border)
        .bg(tokens::popover())
}

/// A menu opened from `trigger`, with commands as its items.
pub fn menu(trigger: impl IntoElement, commands: Commands) -> impl IntoElement {
    let mut m = base_menu()
        .offset(px(4.0))
        .popup_style(|_| popup())
        .trigger(trigger);
    for (label, action) in commands {
        m = m.child(
            menu_item()
                .on_select(action)
                .px_3()
                .py_2()
                .rounded(tokens::radius)
                .hover(|s| s.bg(tokens::hover))
                .child(text(label).text_sm().text_color(tokens::foreground)),
        );
    }
    m
}

/// The rows a menu shows: a label and what it does.
pub type Commands = Vec<(&'static str, Box<dyn Fn()>)>;
