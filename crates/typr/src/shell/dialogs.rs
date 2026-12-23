//! The dialogs over the shell: which are open, and what they hold.

use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::model::Id;

use crate::pages::editor::{escape_suppressed_ms, monotonic_ms};

/// The shell's overlays: which are open, and when one was last dismissed.
#[derive(Clone, Copy)]
pub(super) struct Overlays {
    pub(super) settings: Signal<bool>,
    pub(super) palette: Signal<bool>,
    pub(super) shortcuts: Signal<bool>,
    pub(super) reset: Signal<bool>,
    pub(super) empty_trash: Signal<bool>,
    /// The editor's own dialog.
    pub(super) editor: Signal<bool>,
    /// When an overlay was last dismissed by Escape or backdrop, on the monotonic clock.
    pub(super) dismissed_ms: Signal<Option<i64>>,
    /// Whether a shell-owned overlay is open; it also suppresses the editor's own Escape and history
    /// handlers.
    pub(super) outer_open: Memo<bool>,
    /// Whether any overlay is open, the editor's own included.
    pub(super) open: Memo<bool>,
    /// The card and prompt whose history `Reset` is asking about.
    pub(super) reset_prompt: Signal<Option<(Id, String)>>,
}

impl Overlays {
    pub(super) fn new() -> Self {
        let settings = signal(false);
        let palette = signal(false);
        let shortcuts = signal(false);
        let reset = signal(false);
        let empty_trash = signal(false);
        let editor = signal(false);
        let dismissed_ms = signal(None);
        let outer_open = computed(move || {
            settings.get() || palette.get() || shortcuts.get() || reset.get() || empty_trash.get()
        });
        let open = computed(move || outer_open.get() || editor.get());
        Self {
            settings,
            palette,
            shortcuts,
            reset,
            empty_trash,
            editor,
            dismissed_ms,
            outer_open,
            open,
            reset_prompt: signal(None),
        }
    }

    /// Whether the keys belong to an overlay: one is open, or the Escape that closed it is still
    /// being heard.
    pub(super) fn is_active(&self) -> bool {
        self.open.get_untracked()
            || escape_suppressed_ms(self.dismissed_ms.get_untracked(), monotonic_ms())
    }

    /// [`Self::is_active`], as the controllers ask it.
    pub(super) fn blocker(self) -> Rc<dyn Fn() -> bool> {
        Rc::new(move || self.is_active())
    }

    pub(super) fn record_dismissal(&self) {
        self.dismissed_ms.set(Some(monotonic_ms()));
    }

    /// Closes `target` for an Escape or a backdrop press.
    pub(super) fn dismiss(self, target: Signal<bool>) -> impl Fn() + Copy + 'static {
        move || {
            target.set(false);
            self.record_dismissal();
        }
    }

    /// Closes `target` once it has done what it was opened for.
    pub(super) fn close(self, target: Signal<bool>) -> impl Fn() + Copy + 'static {
        move || {
            target.set(false);
            self.dismissed_ms.set(None);
        }
    }
}
