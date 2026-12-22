//! The one way to change the screen when an editor may be open: unsaved work is asked about first.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_core::prelude::*;

use super::screen::Screen;

type Go = Box<dyn FnOnce()>;

/// Owns the screen and the place the user asked to go while the open editor had unsaved work. The
/// editor asks the question; its answer comes back as [`Navigator::left`] or [`Navigator::stayed`].
#[derive(Clone)]
pub(super) struct Navigator {
    screen: Signal<Screen>,
    /// Whether the editor on screen holds unsaved work.
    dirty: Rc<dyn Fn() -> bool>,
    pending: Rc<RefCell<Option<Go>>>,
    /// Counts the requests to leave, which the editor answers through its leave guard.
    leave_request: Signal<u32>,
    /// Counts the places the user has asked for, so an answer can tell that it is late.
    asked: Rc<Cell<u64>>,
}

/// Taken when the store is asked for something to show: [`Navigator::is_current`] says whether the
/// user still waits for it when the answer comes.
pub(super) struct Ticket {
    asked: u64,
    screen: Screen,
}

impl Navigator {
    pub(super) fn new(screen: Signal<Screen>, dirty: impl Fn() -> bool + 'static) -> Self {
        Self {
            screen,
            dirty: Rc::new(dirty),
            pending: Rc::new(RefCell::new(None)),
            leave_request: signal(0),
            asked: Rc::new(Cell::new(0)),
        }
    }

    /// A ticket for the place now asked for. It makes every earlier one stale.
    pub(super) fn ticket(&self) -> Ticket {
        self.asked.set(self.asked.get() + 1);
        Ticket {
            asked: self.asked.get(),
            screen: self.screen.get_untracked(),
        }
    }

    /// Whether the user has asked for nothing else, and the screen is the one it was asked from.
    pub(super) fn is_current(&self, ticket: &Ticket) -> bool {
        self.asked.get() == ticket.asked && self.screen.get_untracked() == ticket.screen
    }

    pub(super) fn screen(&self) -> Signal<Screen> {
        self.screen
    }

    pub(super) fn leave_request(&self) -> Signal<u32> {
        self.leave_request
    }

    /// Asks the open editor to leave: it asks the user first when it is dirty.
    pub(super) fn request_leave(&self) {
        self.leave_request.update(|asked| *asked += 1);
    }

    /// Runs `go` now when nothing is unsaved. Otherwise keeps it, in place of any earlier one, until
    /// the user has answered the leave question.
    pub(super) fn leave_then(&self, go: impl FnOnce() + 'static) {
        self.asked.set(self.asked.get() + 1);
        if (self.dirty)() {
            *self.pending.borrow_mut() = Some(Box::new(go));
            self.request_leave();
        } else {
            self.stayed();
            go();
        }
    }

    /// The editor may be left: goes where the user asked to, and says whether that was anywhere.
    pub(super) fn left(&self) -> bool {
        // Taken first: `go` may ask to leave again.
        let go = self.pending.borrow_mut().take();
        go.map(|go| go()).is_some()
    }

    /// Whether the user has asked for a place and not yet answered.
    pub(super) fn is_waiting(&self) -> bool {
        self.pending.borrow().is_some()
    }

    /// The user stays in the editor: the place they asked for is forgotten.
    pub(super) fn stayed(&self) {
        self.pending.borrow_mut().take();
    }
}

#[cfg(test)]
mod tests {
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    use super::*;

    /// Signals need a running engine, so the jumps are made in a component that draws the outcome.
    #[component]
    fn Jumps() -> impl IntoElement {
        let (clean, at) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
        let navigator = Navigator::new(signal(Screen::Library), {
            let clean = Rc::clone(&clean);
            move || !clean.get()
        });
        let go = |to: u32| {
            let at = Rc::clone(&at);
            move || at.set(to)
        };
        navigator.leave_then(go(1));
        navigator.leave_then(go(2));
        let asked = at.get();
        let answered = (navigator.left(), at.get(), navigator.left());
        navigator.leave_then(go(3));
        clean.set(true);
        navigator.leave_then(go(4));
        let cleaned = (at.get(), navigator.left());
        view().child(text(format!("{asked} {answered:?} {cleaned:?}")))
    }

    #[test]
    fn the_last_jump_wins_and_runs_once() -> Result<(), String> {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Jumps>())).unwrap();
        app.wait_for("0 (true, 2, false) (4, false)")
    }

    #[component]
    fn Tickets() -> impl IntoElement {
        let screen = signal(Screen::Library);
        let navigator = Navigator::new(screen, || false);
        let first = navigator.ticket();
        let second = navigator.ticket();
        let newer = (navigator.is_current(&first), navigator.is_current(&second));
        screen.set(Screen::Trash);
        let moved = navigator.is_current(&second);
        let third = navigator.ticket();
        // There and back again: the screen is the same, and the user has still moved on.
        navigator.leave_then(move || screen.set(Screen::Library));
        navigator.leave_then(move || screen.set(Screen::Trash));
        let back = navigator.is_current(&third);
        view().child(text(format!("{newer:?} {moved} {back}")))
    }

    #[test]
    fn a_newer_request_or_another_screen_makes_a_ticket_stale() -> Result<(), String> {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Tickets>())).unwrap();
        app.wait_for("(false, true) false false")
    }
}
