//! The Jump-to palette: what choosing one of its rows does.

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::keymap::{Command as Key, Surface};
use crate::pages::keymap::{Jump, jump_items, jump_of, jump_to_page};
use crate::ui::{dialog, tokens};

use super::screen::Screen;
use super::{Shell, runs_on_dashboard};

/// The palette's dialog. `run` runs a command chosen from it.
pub(super) fn palette(shell: &Rc<Shell>, run: Rc<dyn Fn(Key)>) -> impl IntoElement + use<> {
    let shell = Rc::clone(shell);
    let overlays = shell.overlays;
    let close = overlays.close(overlays.palette);
    let cancel = overlays.dismiss(overlays.palette);
    dialog::dialog_guarded(
        overlays.palette,
        tokens::jump_to_max_width(),
        cancel,
        move || {
            let (shell, run) = (Rc::clone(&shell), Rc::clone(&run));
            let items = jump_items(&shell.workspace.snapshot.get_untracked(), Surface::Library);
            jump_to_page(
                items,
                move |id: &SharedString| {
                    // Close first: a command may open a dialog of its own.
                    close();
                    if let Some(jump) = jump_of(id) {
                        go(&shell, &run, jump);
                    }
                },
                cancel,
            )
        },
    )
}

fn go(shell: &Shell, run: &Rc<dyn Fn(Key)>, jump: Jump) {
    let screen = shell.screen;
    let sidebar = shell.workspace.sidebar;
    let navigator = shell.editor.navigator();
    match jump {
        // Grid-only commands act on the library, so open it first
        // without leaving Home or utility rows selected in the sidebar.
        Jump::Command(command)
            if !runs_on_dashboard(command)
                && !matches!(screen.get_untracked(), Screen::Library) =>
        {
            let run = Rc::clone(run);
            navigator.leave_then(move || {
                if matches!(
                    sidebar.selected_key().as_deref(),
                    None | Some("home" | "trash")
                ) {
                    sidebar.select(&"all".into());
                }
                screen.set(Screen::Library);
                run(command);
            });
        }
        Jump::Command(command) => run(command),
        Jump::Deck(deck) => navigator.leave_then(move || {
            sidebar.select(&format!("deck:{deck}").into());
            screen.set(Screen::Library);
        }),
        Jump::Card(card) => {
            let editor = shell.editor.clone();
            navigator.leave_then(move || editor.open(card));
        }
    }
}
