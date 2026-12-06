//! Results that need no reply: nsh_base's toast manager and toast stack in the app's popup surface.

use std::time::Duration;

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, ToastTransitionStatus, toast,
    toast_stack as base_toast_stack,
};
use nsh_core::{prelude::*, time::now};

use crate::ui::{elevation, motion, tokens};

/// How long a result stays on screen before it leaves by itself.
pub const TOAST_TIMEOUT: Duration = Duration::from_secs(4);

type Shown = Vec<(u64, SharedString, ToastTransitionStatus)>;

/// The results a screen shows as toasts, oldest first. Their clock runs while `toast_stack(..)` is
/// mounted; a toast pushed meanwhile catches up when it next is.
#[derive(Clone, Copy)]
pub struct Toasts {
    manager: Stored<ToastManager<u64, SharedString>>,
    shown: Signal<Shown>,
    state: ToastStackState,
    next: Signal<u64>,
}

impl Default for Toasts {
    fn default() -> Self {
        Self::new()
    }
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            manager: stored(ToastManager::new(ToastMotion::sonner())),
            shown: signal(Vec::new()),
            state: ToastStackState::new(),
            next: signal(0),
        }
    }

    /// Shows `text` as a new toast, which leaves after `TOAST_TIMEOUT`.
    pub fn push(&self, text: SharedString) {
        let id = self.next.get();
        self.next.set(id + 1);
        self.manager
            .with(|m| m.push(id, text, ToastOptions::timeout(Some(TOAST_TIMEOUT)), now()));
        self.sync();
    }

    /// Starts the exit of toast `id`, or of the newest one still showing.
    fn dismiss(&self, id: Option<u64>) {
        let now = now();
        let started = self.manager.with(|m| {
            let id = id.or_else(|| {
                m.iter()
                    .rev()
                    .find(|(_, _, s)| *s != ToastTransitionStatus::Ending)
                    .map(|(id, _, _)| *id)
            });
            id.is_some_and(|id| m.dismiss(&id, now))
        });
        if started {
            self.sync();
        }
    }

    fn sync(&self) {
        self.shown.set(
            self.manager
                .with(|m| m.visible(3).map(|(id, t, s)| (*id, t.clone(), s)).collect()),
        );
    }
}

/// The toasts of `toasts`, each a popup-style line of text, floating at the bottom centre of the
/// window: the stack takes no room where it is drawn, so the screen's own layout is untouched, and
/// the overlay takes no press, which leaves what it floats over usable.
pub fn toast_stack(toasts: &Toasts) -> impl IntoElement {
    let toasts = *toasts;
    // The lifecycle clock, owned by this element so it stops when the screen leaves; paused while
    // the stack is expanded.
    set_interval(Duration::from_millis(50), move || {
        if toasts
            .manager
            .with(|m| m.advance(now(), toasts.state.is_expanded()).changed)
        {
            toasts.sync();
        }
    });
    overlay()
        .absolute()
        .inset_0()
        .items_center()
        .justify_end()
        .p_6()
        .pointer_events(PointerEvents::None)
        .child(
            base_toast_stack()
                .placement(Anchor::BottomCenter)
                .state(toasts.state)
                .on_cancel(move || toasts.dismiss(None))
                .w(px(340.0))
                .child(each(
                    toasts.shown,
                    |(id, _, _)| *id,
                    move |item, _| {
                        let card = elevation::popup(
                            toast()
                                .transition_status(move || item.get().2)
                                .accessibility_label(move || Some(item.get().1))
                                .on_dismiss_request(move || toasts.dismiss(Some(item.get().0)))
                                .p_3()
                                .rounded(tokens::radius())
                                .border_1()
                                .border_color(tokens::card_border())
                                .bg(tokens::popover()),
                        );
                        let card = if reduce_motion() {
                            card
                        } else {
                            // One beat inside the manager's 200 ms exit, so the fade ends before removal.
                            card.transition_all()
                                .duration(motion::FAST)
                                .starting_class("opacity-0 translate-y-2")
                                .ending_class("opacity-0 scale-95")
                        };
                        card.child(
                            text(move || item.get().1)
                                .text_sm()
                                .text_color(tokens::foreground),
                        )
                    },
                )),
        )
}
