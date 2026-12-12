//! Library grid selection, keyboard stepping, trashing, and Escape handling.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Instant;

use nsh_core::keymap::When;
use nsh_core::prelude::*;
use typr_core::library::selection_after_trash;
use typr_core::model::{Id, Snapshot, Sort, ViewMode};
use typr_core::store::Command;
use typr_core::time::{Clock, SystemClock};

use crate::components::selection_bar::BarAction;
use crate::components::sidebar::Sidebar;
use crate::pages::library::{Filter, move_target, view_of, workspace_cards};

use super::screen::Screen;
use super::store_bridge::StoreBridge;

/// Owns the library screen's visible selection and search focus.
#[derive(Clone)]
pub(super) struct LibraryNav {
    snapshot_signal: Signal<Snapshot>,
    state: Sidebar,
    filter: Signal<Filter>,
    scope_view: Signal<ViewMode>,
    selection: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    screen: Signal<Screen>,
    search_handle: ComponentRef<crate::ui::input::Input>,
    title_edit: Signal<bool>,
    bridge: StoreBridge,
    overlay_open: Memo<bool>,
    overlay_dismissed_at: Rc<Cell<Option<Instant>>>,
    escape_suppressed: Rc<Cell<bool>>,
}

impl LibraryNav {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        snapshot_signal: Signal<Snapshot>,
        state: Sidebar,
        filter: Signal<Filter>,
        scope_view: Signal<ViewMode>,
        selection: Signal<Option<Id>>,
        picked: Signal<BTreeSet<Id>>,
        screen: Signal<Screen>,
        search_handle: ComponentRef<crate::ui::input::Input>,
        title_edit: Signal<bool>,
        bridge: StoreBridge,
        overlay_open: Memo<bool>,
        overlay_dismissed_at: Rc<Cell<Option<Instant>>>,
        escape_suppressed: Rc<Cell<bool>>,
    ) -> Self {
        let nav = Self {
            snapshot_signal,
            state,
            filter,
            scope_view,
            selection,
            picked,
            screen,
            search_handle,
            title_edit,
            bridge,
            overlay_open,
            overlay_dismissed_at,
            escape_suppressed,
        };
        nav.install_selection_pruner();
        nav.install_picked_pruner();
        nav.bind_escape();
        nav
    }

    /// The cards the grid shows now, in the order it shows them: the keyboard walks this list.
    pub(super) fn visible(&self) -> Vec<Id> {
        let snapshot = self.snapshot_signal.get_untracked();
        let now = SystemClock.now_ms();
        let key = self.state.selected_key();
        let view = view_of(&snapshot, key.as_deref(), self.scope_view.get_untracked());
        workspace_cards(
            &snapshot,
            key.as_deref(),
            &self.filter.get_untracked(),
            view,
            now,
        )
        .into_iter()
        .map(|card| card.id)
        .collect()
    }

    /// Moves the selection by `delta` steps in the visible list.
    pub(super) fn step(&self, delta: isize) {
        let ids = self.visible();
        let Some(last) = ids.len().checked_sub(1) else {
            self.selection.set(None);
            return;
        };
        let at = self
            .selection
            .get_untracked()
            .and_then(|id| ids.iter().position(|each| *each == id));
        let next = match at {
            Some(at) => (at as isize + delta).clamp(0, last as isize) as usize,
            None if delta > 0 => 0,
            None => last,
        };
        self.selection.set(Some(ids[next]));
    }

    /// Steps `id` one place up or down its deck. Only under Deck order: under any other sort the
    /// drawn order is not the deck's, so there is no place to step to.
    pub(super) fn shift(&self, id: Id, up: bool) {
        if self.filter.with_untracked(|f| f.sort) != Sort::Position {
            return;
        }
        let snapshot = self.snapshot_signal.get_untracked();
        let Some(position) = move_target(&snapshot, &self.visible(), id, up) else {
            return;
        };
        let state = self.state;
        self.bridge.submit(
            Command::MoveCardTo { card: id, position },
            true,
            Some(Box::new(move |result| {
                if let Err(error) = result {
                    state.refuse(crate::logging::describe(&error));
                }
            })),
        );
    }

    /// Moves the selection to the first or last visible card.
    pub(super) fn select_end(&self, first: bool) {
        let ids = self.visible();
        let chosen = if first { ids.first() } else { ids.last() };
        self.selection.set(chosen.copied());
    }

    /// Trashes `id` and, when it was the selected card, moves selection to its surviving neighbor.
    pub(super) fn trash_card(&self, id: Id) {
        tracing::info!(card = id, "trashing card from library");
        let before = self.visible();
        let was_selected = self.selection.get_untracked() == Some(id);
        let nav = self.clone();
        self.bridge.submit(
            Command::TrashCard { id },
            true,
            Some(Box::new(move |result| {
                if result.is_ok() && was_selected {
                    nav.selection
                        .set(selection_after_trash(&before, id, &nav.visible()));
                }
            })),
        );
    }

    /// Trashes the selected card and moves selection to its surviving neighbor.
    pub(super) fn delete_card(&self) {
        let Some(id) = self.selection.get_untracked() else {
            return;
        };
        if !self.visible().contains(&id) {
            return;
        }
        self.trash_card(id);
    }

    /// Focuses the library search input.
    pub(super) fn focus_search(&self) {
        if let Some(api) = self.search_handle.api::<crate::ui::input::InputApi>() {
            api.focus();
        }
    }

    /// The selected card leaves the list when a filter stops matching it: nothing stays highlighted.
    fn install_selection_pruner(&self) {
        let nav = self.clone();
        effect(move || {
            let Some(id) = nav.selection.get() else {
                return;
            };
            nav.snapshot_signal.get();
            nav.filter.get();
            nav.scope_view.get();
            nav.state.selected_key();
            if !nav.visible().contains(&id) {
                nav.selection.set(None);
            }
        });
    }

    /// A card that leaves the list (trashed, or a filter stops matching it) leaves the picked cards,
    /// and a new scope starts with none picked.
    fn install_picked_pruner(&self) {
        let nav = self.clone();
        effect(move || {
            nav.state.selected_key();
            if nav.picked.with_untracked(|p| !p.is_empty()) {
                nav.picked.set(BTreeSet::new());
            }
        });
        let nav = self.clone();
        effect(move || {
            nav.snapshot_signal.get();
            nav.filter.get();
            nav.scope_view.get();
            nav.state.selected_key();
            if nav.picked.with_untracked(BTreeSet::is_empty) {
                return;
            }
            let visible: BTreeSet<Id> = nav.visible().into_iter().collect();
            let kept: BTreeSet<Id> = nav
                .picked
                .with_untracked(|p| p.intersection(&visible).copied().collect());
            if nav.picked.with_untracked(|p| *p != kept) {
                nav.picked.set(kept);
            }
        });
    }

    /// Does what the action bar asked to every picked card, one command each, then picks nothing.
    pub(super) fn apply_bar(&self, action: BarAction) {
        let ids: Vec<Id> = self.picked.get_untracked().into_iter().collect();
        self.picked.set(BTreeSet::new());
        if matches!(action, BarAction::Clear) {
            return;
        }
        let snapshot = self.snapshot_signal.get_untracked();
        let card = |id: Id| snapshot.cards.iter().find(|c| c.id == id);
        for id in ids {
            let command = match &action {
                BarAction::MoveTo(deck) => {
                    if card(id).is_some_and(|c| c.deck == *deck) {
                        continue;
                    }
                    Command::MoveCard { id, deck: *deck }
                }
                BarAction::Tag(tag) => {
                    let mut tags = card(id).map(|c| c.tags.clone()).unwrap_or_default();
                    if tags.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
                        continue;
                    }
                    tags.push(tag.clone());
                    Command::SetTags { card: id, tags }
                }
                BarAction::Pin(pinned) => Command::SetPinned {
                    card: id,
                    pinned: *pinned,
                },
                BarAction::Archive => Command::ArchiveCard { id, archived: true },
                BarAction::Trash => Command::TrashCard { id },
                BarAction::Clear => return,
            };
            let state = self.state;
            self.bridge.submit(
                command,
                true,
                Some(Box::new(move |result| {
                    if let Err(error) = result {
                        state.refuse(crate::logging::describe(&error));
                    }
                })),
            );
        }
    }

    /// Escape returns to the whole library from the grid; while a card is open the editor binds it,
    /// and this one lets the key through so both can hear it.
    fn bind_escape(&self) {
        let screen = self.screen;
        let state = self.state;
        let title_edit = self.title_edit;
        let picked = self.picked;
        let overlay_open = self.overlay_open;
        let overlay_dismissed_at = Rc::clone(&self.overlay_dismissed_at);
        let escape_suppressed = Rc::clone(&self.escape_suppressed);
        on_key_with(
            "escape",
            KeyOptions {
                pass_through: true,
                when: When::Always,
                ..KeyOptions::default()
            },
            move |_| {
                if overlay_open.get_untracked() {
                    escape_suppressed.set(true);
                    return;
                }
                if overlay_dismissed_at
                    .get()
                    .is_some_and(|at| at.elapsed() < crate::pages::editor::ESCAPE_ONCE)
                {
                    overlay_dismissed_at.set(None);
                    return;
                }
                match screen.get() {
                    // Escape cancels a deck being named before it does anything else.
                    Screen::Dashboard | Screen::Library | Screen::Trash if state.is_naming() => {
                        state.stop_naming()
                    }
                    // So does one being renamed in the header.
                    Screen::Library if title_edit.get_untracked() => title_edit.set(false),
                    // Picked cards are let go before the scope is left.
                    Screen::Library if picked.with_untracked(|p| !p.is_empty()) => {
                        picked.set(BTreeSet::new())
                    }
                    // Escape returns to Home (the Dashboard); the editor and the session bind their own Leave.
                    Screen::Library | Screen::Trash => {
                        state.select(&"home".into());
                        screen.set(Screen::Dashboard);
                    }
                    Screen::Dashboard | Screen::Editor(_) | Screen::Study(_) => {}
                }
            },
        );
    }
}
