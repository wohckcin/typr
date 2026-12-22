//! Study session startup, relearning wakeup timer, and async grading wiring.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::library::{Inbox, inbox_cards};
use typr_core::model::{Grade, Id, Snapshot, ViewSpec};
use typr_core::session::{Entry, Queue, Session, cram_entries};
use typr_core::store::{Command, Outcome};
use typr_core::time::{Clock, SystemClock, overdue_days};

use crate::components::sidebar::{Sidebar, deck_of_key};
use crate::pages::library::title_of;
use crate::pages::study::{Review, ReviewAction, entries_for, study_async};
use crate::ui::components::toast::Toasts;

use super::navigator::Navigator;
use super::screen::{Screen, screen_for_key};
use super::store_bridge::StoreBridge;

/// Brings the relearning cards of `session` whose wait is over back into its queue. True when any
/// came back, so the screen shows them.
pub fn wake_session(session: &RefCell<Session>, now_ms: i64) -> bool {
    session.borrow_mut().advance_clock(now_ms) > 0
}

/// Coordinates starting study sessions, relearning wakeups, and async grading acknowledgements.
#[derive(Clone)]
pub(super) struct StudyController {
    bridge: StoreBridge,
    snapshot_signal: Signal<Snapshot>,
    screen: Signal<Screen>,
    navigator: Navigator,
    version: Signal<u32>,
    refused: Signal<bool>,
    sidebar: Sidebar,
    /// The spec of the cram on screen (or the last one run), which `Save as view…` stores.
    last_cram: Signal<Option<ViewSpec>>,
    /// The name the cram on screen was saved under; cleared when a cram starts.
    saved_view: Signal<Option<SharedString>>,
    /// The header title of the session on screen, fixed when the session starts.
    title: Rc<RefCell<SharedString>>,
    /// The deck the active study or cram session is scoped to, if any (for example, when launched
    /// from a Dashboard deck card while the sidebar remains on Home).
    session_deck: Rc<Cell<Option<Id>>>,
    /// The directory a card's attached pictures live in: the one the editor draws them from.
    attachments: std::path::PathBuf,
    /// The shell's sidebar, which a session hides.
    sidebar_open: Signal<bool>,
    /// Whether the sidebar was open when the session began; `None` outside a session.
    sidebar_before: Signal<Option<bool>>,
    /// The shell's Settings modal visibility.
    settings_open: Signal<bool>,
    /// Whether an overlay above the session suppresses study keybindings.
    blocked: Rc<dyn Fn() -> bool>,
    /// The shell's clock, which the summary's due count follows.
    now: Memo<i64>,
    results: Toasts,
}

impl StudyController {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        bridge: StoreBridge,
        snapshot_signal: Signal<Snapshot>,
        navigator: Navigator,
        sidebar: Sidebar,
        attachments: std::path::PathBuf,
        sidebar_open: Signal<bool>,
        settings_open: Signal<bool>,
        blocked: Rc<dyn Fn() -> bool>,
        now: Memo<i64>,
        results: Toasts,
    ) -> Self {
        let screen = navigator.screen();
        let version = signal(0_u32);
        let refused = signal(false);
        // A forgotten card waits out its relearning step inside the session; this tick lets it
        // back in and rebuilds the session screen to show it.
        set_interval(std::time::Duration::from_secs(1), move || {
            if let Screen::Study(session) = screen.get_untracked()
                && wake_session(&session, SystemClock.now_ms())
            {
                version.update(|count| *count += 1);
            }
        });
        Self {
            bridge,
            snapshot_signal,
            screen,
            navigator,
            version,
            refused,
            sidebar,
            last_cram: signal(None),
            saved_view: signal(None),
            title: Rc::new(RefCell::new("Review".into())),
            session_deck: Rc::new(Cell::new(None)),
            attachments,
            sidebar_open,
            sidebar_before: signal(None),
            settings_open,
            blocked,
            now,
            results,
        }
    }

    /// Hides the sidebar for a session, remembering how it stood. A session started from a session's
    /// summary (cram) keeps the value stored by the first.
    fn enter(&self) {
        enter_session(self.sidebar_open, self.sidebar_before);
    }

    /// Puts the sidebar back as it was before the session; a no-op outside one. The shell calls it
    /// whenever the screen is no longer the study screen, whichever way the session ended.
    pub(super) fn restore_sidebar(&self) {
        if self.sidebar_before.get_untracked().is_some() {
            leave_session(self.sidebar_open, self.sidebar_before);
            self.session_deck.set(None);
            self.bridge.reopen_if_stale();
        }
    }

    /// The deck the active study or cram session is scoped to, if any.
    pub(super) fn session_deck(&self) -> Option<Id> {
        self.session_deck.get()
    }

    /// The header title for a session started from the sidebar's `key`: a deck by name, any other
    /// scope by its own title. `"home"` represents the whole library from Dashboard, so it falls
    /// back to `"Review"`.
    pub(super) fn title_of(&self, key: Option<&str>) -> SharedString {
        let key = key.filter(|k| *k != "home");
        let snapshot = self.snapshot_signal.get_untracked();
        match (key, title_of(&snapshot, key)) {
            (Some(k), name) if deck_of_key(k).is_some() => format!("Reviewing {name}").into(),
            (Some(_), title) if !title.is_empty() => title.into(),
            _ => "Review".into(),
        }
    }

    /// Returns `(in_session, can_reveal, can_grade)` for the active study screen, reading
    /// `version` so the application menu reacts to reveals, grades, and reaching the summary.
    pub(super) fn menu_phase(&self) -> (bool, bool, bool) {
        self.version.get();
        let Screen::Study(session) = self.screen.get() else {
            return (false, false, false);
        };
        let Ok(session) = session.try_borrow() else {
            return (false, false, false);
        };
        let finished = session.finished();
        (
            !finished,
            crate::pages::study::can_reveal(&session),
            !finished && session.gradeable(),
        )
    }
    /// Requests the due or new queue of `deck` and its sub-decks (the whole library for `None`) from
    /// the store worker and opens the study screen when non-empty.
    pub(super) fn start(&self, queue: Queue, deck: Option<Id>) {
        let now = SystemClock.now_ms();
        let offset = crate::day_offset::local_offset_ms();
        let seed = now as u64;
        let command = match queue {
            Queue::Due => Command::DuePrompts {
                now_ms: now,
                offset_ms: offset,
                seed,
                deck,
            },
            Queue::New => Command::NewPrompts {
                now_ms: now,
                offset_ms: offset,
                seed,
                deck,
            },
        };
        let snapshot_signal = self.snapshot_signal;
        let screen = self.screen;
        let version = self.version;
        let refused = self.refused;
        let sidebar = self.sidebar;
        let this = self.clone();
        let title = Rc::clone(&self.title);
        let session_deck = Rc::clone(&self.session_deck);
        let ticket = self.navigator.ticket();
        let scope_key = deck.map(|id| format!("deck:{id}"));
        let selected = self.sidebar.selected_key();
        let scope_title = self.title_of(
            scope_key
                .as_deref()
                .or_else(|| selected.as_deref().filter(|k| *k != "home")),
        );
        self.bridge.submit(
            command,
            false,
            Some(Box::new(move |result| {
                let pairs: Vec<(Id, String, i64)> = match result {
                    Ok(Outcome::Due(prompts)) => prompts
                        .into_iter()
                        .map(|p| (p.card, p.key, overdue_days(now, p.due_at, offset)))
                        .collect(),
                    Ok(Outcome::New(prompts)) => {
                        prompts.into_iter().map(|p| (p.card, p.key, 0)).collect()
                    }
                    Ok(_) => Vec::new(),
                    Err(error) => {
                        let why = crate::logging::describe(&error);
                        tracing::error!(?queue, error = %why, "study queue refused");
                        // The study screen is not open yet, so the sidebar is where the person looks.
                        sidebar.refuse(format!("The study queue could not be loaded: {why}"));
                        return;
                    }
                };
                let snapshot = snapshot_signal.get_untracked();
                let entries: Vec<Entry> = entries_for(&snapshot.cards, &pairs);
                if !this.navigator.is_current(&ticket) {
                    return;
                }
                if entries.is_empty() {
                    let nothing = match queue {
                        Queue::Due => "Nothing is due right now.",
                        Queue::New => "No new cards left today.",
                    };
                    this.results.push(nothing.into());
                    return;
                }
                tracing::info!(?queue, cards = entries.len(), "study session started");
                let step = snapshot.settings.learning_step_ms();
                refused.set(false);
                version.update(|v| *v += 1);
                *title.borrow_mut() = scope_title;
                session_deck.set(deck);
                this.enter();
                screen.set(Screen::Study(Rc::new(RefCell::new(
                    Session::new(queue, entries).with_learning_step(step),
                ))));
            })),
        );
    }

    /// Crams the cards `spec` selects: one entry per prompt, whatever the schedule says. Says so when
    /// no card qualifies. `deck` records whether the cram stays scoped to a Dashboard-launched
    /// deck rather than the sidebar's active selection.
    pub(super) fn cram(&self, spec: ViewSpec, deck: Option<Id>) {
        let last_cram = self.last_cram;
        let saved_view = self.saved_view;
        let new_spec = spec.clone();
        let screen = self.screen;
        let version = self.version;
        let refused = self.refused;
        let sidebar = self.sidebar;
        let this = self.clone();
        let title = Rc::clone(&self.title);
        let session_deck = Rc::clone(&self.session_deck);
        let ticket = self.navigator.ticket();
        self.bridge.submit(
            Command::CardsForView { spec },
            false,
            Some(Box::new(move |result| {
                let cards = match result {
                    Ok(Outcome::Cards(cards)) => cards,
                    Ok(_) => return,
                    Err(error) => {
                        let why = crate::logging::describe(&error);
                        tracing::error!(error = %why, "cram cards refused");
                        sidebar.refuse(format!("The cards could not be loaded: {why}"));
                        return;
                    }
                };
                let entries = cram_entries(&cards);
                if !this.navigator.is_current(&ticket) {
                    return;
                }
                if entries.is_empty() {
                    this.results.push("There are no cards to cram here.".into());
                    return;
                }
                tracing::info!(cards = entries.len(), "cram session started");
                last_cram.set(Some(new_spec.clone()));
                saved_view.set(None);
                refused.set(false);
                version.update(|v| *v += 1);
                *title.borrow_mut() = "Cram".into();
                session_deck.set(deck);
                this.enter();
                screen.set(Screen::Study(Rc::new(RefCell::new(Session::cram(entries)))));
            })),
        );
    }

    /// Records that the cram on screen was saved as a view called `name`.
    pub(super) fn mark_saved(&self, name: &str) {
        self.saved_view.set(Some(name.to_owned().into()));
    }

    /// The spec of the cram last started, if any.
    pub(super) fn last_cram(&self) -> Option<ViewSpec> {
        self.last_cram.get_untracked()
    }

    /// Reveals the active prompt in the open study session.
    pub(super) fn reveal(&self) {
        if let Screen::Study(session) = self.screen.get_untracked() {
            session.borrow_mut().reveal();
            self.version.update(|v| *v += 1);
        }
    }

    /// Grades the active prompt in the open study session (cram locally, or through the store).
    pub(super) fn grade_active(&self, grade: Grade) {
        let Screen::Study(session) = self.screen.get_untracked() else {
            return;
        };
        let sent = session.borrow_mut().grade(grade);
        if let Some((id, key, grade)) = sent {
            if session.borrow().mode() == typr_core::session::Mode::Cram {
                session.borrow_mut().answer_here();
            } else {
                match self.grade_entry(&session, id, key, grade) {
                    Some(command_id) => {
                        self.refused.set(false);
                        session.borrow_mut().sent(command_id);
                    }
                    None => {
                        self.refused.set(true);
                        session.borrow_mut().refuse(0);
                    }
                }
            }
            self.version.update(|v| *v += 1);
        }
    }

    /// Steps forward in the active study session.
    pub(super) fn forward(&self) {
        if let Screen::Study(session) = self.screen.get_untracked() {
            session.borrow_mut().forward();
            self.version.update(|v| *v += 1);
        }
    }

    /// Steps backward in the active study session.
    pub(super) fn backward(&self) {
        if let Screen::Study(session) = self.screen.get_untracked() {
            session.borrow_mut().backward();
            self.version.update(|v| *v += 1);
        }
    }

    /// Reshuffles the remaining queue of the active study session.
    pub(super) fn shuffle(&self) {
        if let Screen::Study(session) = self.screen.get_untracked() {
            session.borrow_mut().reshuffle(SystemClock.now_ms() as u64);
            self.version.update(|v| *v += 1);
        }
    }

    /// Exits the active study session back to the selected sidebar scope.
    pub(super) fn leave(&self) {
        if matches!(self.screen.get_untracked(), Screen::Study(_)) {
            self.screen
                .set(screen_for_key(self.sidebar.selected_key().as_ref()));
            self.bridge.reopen_if_stale();
        }
    }

    fn grade_entry(
        &self,
        session: &Rc<RefCell<Session>>,
        card: Id,
        key: String,
        grade: Grade,
    ) -> Option<u64> {
        tracing::debug!(card, key = %key, ?grade, "study card graded");
        let command = Command::Grade {
            card,
            key,
            grade,
            duration_ms: None,
        };
        let session_done = Rc::clone(session);
        let bridge_ack = self.bridge.clone();
        let refused = self.refused;
        let version = self.version;
        let screen = self.screen;
        let id_cell = Rc::new(Cell::new(0_u64));
        let id_for_done = Rc::clone(&id_cell);
        let sent = self.bridge.submit(
            command,
            false,
            Some(Box::new(move |result| {
                let cmd_id = id_for_done.get();
                match result {
                    Ok(_) => {
                        refused.set(false);
                        session_done
                            .borrow_mut()
                            .acknowledge(cmd_id, SystemClock.now_ms());
                    }
                    Err(_) => {
                        refused.set(true);
                        session_done.borrow_mut().refuse(cmd_id);
                    }
                }
                version.update(|v| *v += 1);
                // Grades do not republish, so the summary's due count (or Dashboard if
                // left mid-grade) is stale until this.
                if session_done.borrow().finished()
                    || !matches!(screen.get_untracked(), Screen::Study(_))
                {
                    bridge_ack.reopen();
                }
            })),
        );
        if let Some(cmd_id) = sent {
            id_cell.set(cmd_id);
        }
        sent
    }

    /// Renders an active study session wired to async grading through the store worker.
    pub(super) fn render(
        &self,
        session: Rc<RefCell<Session>>,
        on_action: Rc<dyn Fn(ReviewAction)>,
        can_cram: bool,
    ) -> impl IntoElement {
        let review = Review {
            title: self.title.borrow().clone(),
            on_action,
            can_cram,
            saved_view: self.saved_view,
            due_now: {
                let snapshot = self.snapshot_signal;
                let now = self.now;
                // Tracked read: the last grade's ack republishes the snapshot, which redraws this line.
                let due = computed(move || {
                    let now = now.get();
                    snapshot.with(|s| inbox_cards(s, now, Inbox::Due).len())
                });
                Rc::new(move || due.get())
            },
            attachments: self.attachments.clone(),
            preview_font_size: {
                let snapshot = self.snapshot_signal;
                Rc::new(move || snapshot.with(|s| s.settings.preview_font_size))
            },
            blocked: Rc::clone(&self.blocked),
        };
        let this = self.clone();
        let leave_this = self.clone();
        let session_for_grade = Rc::clone(&session);
        let settings_open = self.settings_open;
        study_async(
            session,
            self.version,
            self.refused,
            review,
            move |card: Id, key: String, grade: Grade| {
                this.grade_entry(&session_for_grade, card, key, grade)
            },
            move || {
                tracing::debug!("leaving study session");
                leave_this.leave();
            },
            move || settings_open.set(true),
        )
    }
}

fn enter_session(open: Signal<bool>, before: Signal<Option<bool>>) {
    if before.get_untracked().is_none() {
        before.set(Some(open.get_untracked()));
    }
    open.set(false);
}

fn leave_session(open: Signal<bool>, before: Signal<Option<bool>>) {
    if let Some(was) = before.get_untracked() {
        before.set(None);
        open.set(was);
    }
}
