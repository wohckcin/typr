//! Library grid selection, keyboard stepping, trashing, and Escape handling.

use std::collections::BTreeSet;
use std::rc::Rc;

use nsh_core::keymap::When;
use nsh_core::prelude::*;
use typr_core::library::selection_after_trash;
use typr_core::model::{Id, Snapshot, Sort, ViewMode};
use typr_core::store::Command;
use typr_core::time::{Clock, SystemClock};

use crate::components::selection_bar::BarAction;
use crate::components::sidebar::Sidebar;
use crate::pages::library::{move_target, view_of, workspace_cards};
use crate::scope::filter::Filter;

use super::navigator::Navigator;
use super::screen::Screen;
use super::store_bridge::StoreBridge;

/// The library's work area: the scope the sidebar has in force, how the user has narrowed and laid it
/// out, and the cards chosen in it. The keys, the menu, the header and the screen all read it.
#[derive(Clone, Copy)]
pub(super) struct Workspace {
    pub(super) snapshot: Signal<Snapshot>,
    pub(super) sidebar: Sidebar,
    /// The narrowing the user has applied to the scope on screen.
    pub(super) filter: Signal<Filter>,
    /// The layout of every scope that is not a deck (a deck's own layout is stored).
    pub(super) scope_view: Signal<ViewMode>,
    /// Whether the deck's title is being renamed in the header.
    pub(super) title_edit: Signal<bool>,
    pub(super) search: ComponentRef<crate::ui::input::Input>,
    pub(super) selection: Signal<Option<Id>>,
    /// The cards ticked for a batch action; the grid, list and table draw them, the bar acts on them.
    pub(super) picked: Signal<BTreeSet<Id>>,
}

impl Workspace {
    pub(super) fn new(snapshot: Signal<Snapshot>, sidebar: Sidebar) -> Self {
        let filter = signal(Filter::for_scope(
            &snapshot.get_untracked(),
            sidebar.selected_key().as_deref(),
        ));
        let scope_view = signal(ViewMode::Grid);
        // A new scope opens with its own default filter, and the search text goes with it.
        // A title being renamed belongs to the scope it was started in.
        let title_edit = signal(false);
        effect(move || {
            let key = sidebar.selected_key();
            title_edit.set(false);
            filter.set(snapshot.with_untracked(|s| Filter::for_scope(s, key.as_deref())));
        });
        Self {
            snapshot,
            sidebar,
            filter,
            scope_view,
            title_edit,
            search: component_ref(),
            selection: signal(None),
            picked: signal(BTreeSet::new()),
        }
    }
}

/// Moves through the workspace's cards and acts on the chosen ones.
#[derive(Clone)]
pub(super) struct LibraryNav {
    workspace: Workspace,
    navigator: Navigator,
    bridge: StoreBridge,
    blocked: Rc<dyn Fn() -> bool>,
}

impl LibraryNav {
    pub(super) fn new(
        workspace: Workspace,
        navigator: Navigator,
        bridge: StoreBridge,
        blocked: Rc<dyn Fn() -> bool>,
    ) -> Self {
        let nav = Self {
            workspace,
            navigator,
            bridge,
            blocked,
        };
        nav.install_selection_pruner();
        nav.install_picked_pruner();
        nav.bind_escape();
        nav
    }

    /// The cards the grid shows now, in the order it shows them: the keyboard walks this list.
    pub(super) fn visible(&self) -> Vec<Id> {
        let snapshot = self.workspace.snapshot.get_untracked();
        let now = SystemClock.now_ms();
        let key = self.workspace.sidebar.selected_key();
        let view = view_of(
            &snapshot,
            key.as_deref(),
            self.workspace.scope_view.get_untracked(),
        );
        workspace_cards(
            &snapshot,
            key.as_deref(),
            &self.workspace.filter.get_untracked(),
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
            self.workspace.selection.set(None);
            return;
        };
        let at = self
            .workspace
            .selection
            .get_untracked()
            .and_then(|id| ids.iter().position(|each| *each == id));
        let next = match at {
            Some(at) => (at as isize + delta).clamp(0, last as isize) as usize,
            None if delta > 0 => 0,
            None => last,
        };
        self.workspace.selection.set(Some(ids[next]));
    }

    /// Steps `id` one place up or down its deck. Only under Deck order: under any other sort the
    /// drawn order is not the deck's, so there is no place to step to.
    pub(super) fn shift(&self, id: Id, up: bool) {
        if self.workspace.filter.with_untracked(|f| f.sort) != Sort::Position {
            return;
        }
        let snapshot = self.workspace.snapshot.get_untracked();
        let Some(position) = move_target(&snapshot, &self.visible(), id, up) else {
            return;
        };
        let state = self.workspace.sidebar;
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
        self.workspace.selection.set(chosen.copied());
    }

    /// Trashes `id` and, when it was the selected card, moves selection to its surviving neighbor.
    pub(super) fn trash_card(&self, id: Id) {
        tracing::info!(card = id, "trashing card from library");
        let before = self.visible();
        let was_selected = self.workspace.selection.get_untracked() == Some(id);
        let nav = self.clone();
        self.bridge.submit(
            Command::TrashCard { id },
            true,
            Some(Box::new(move |result| match result {
                Ok(_) if was_selected => {
                    nav.workspace
                        .selection
                        .set(selection_after_trash(&before, id, &nav.visible()))
                }
                Ok(_) => {}
                Err(error) => nav.bridge.tell("Not deleted", &error),
            })),
        );
    }

    /// Trashes the selected card and moves selection to its surviving neighbor.
    pub(super) fn delete_card(&self) {
        let Some(id) = self.workspace.selection.get_untracked() else {
            return;
        };
        if !self.visible().contains(&id) {
            return;
        }
        self.trash_card(id);
    }

    /// Focuses the library search input.
    pub(super) fn focus_search(&self) {
        if let Some(api) = self.workspace.search.api::<crate::ui::input::InputApi>() {
            api.focus();
        }
    }

    /// The selected card leaves the list when a filter stops matching it: nothing stays highlighted.
    fn install_selection_pruner(&self) {
        let nav = self.clone();
        effect(move || {
            let Some(id) = nav.workspace.selection.get() else {
                return;
            };
            nav.workspace.snapshot.get();
            nav.workspace.filter.get();
            nav.workspace.scope_view.get();
            nav.workspace.sidebar.selected_key();
            if !nav.visible().contains(&id) {
                nav.workspace.selection.set(None);
            }
        });
    }

    /// A card that leaves the list (trashed, or a filter stops matching it) leaves the picked cards,
    /// and a new scope starts with none picked.
    fn install_picked_pruner(&self) {
        let nav = self.clone();
        effect(move || {
            nav.workspace.sidebar.selected_key();
            if nav.workspace.picked.with_untracked(|p| !p.is_empty()) {
                nav.workspace.picked.set(BTreeSet::new());
            }
        });
        let nav = self.clone();
        effect(move || {
            nav.workspace.snapshot.get();
            nav.workspace.filter.get();
            nav.workspace.scope_view.get();
            nav.workspace.sidebar.selected_key();
            if nav.workspace.picked.with_untracked(BTreeSet::is_empty) {
                return;
            }
            let visible: BTreeSet<Id> = nav.visible().into_iter().collect();
            let kept: BTreeSet<Id> = nav
                .workspace
                .picked
                .with_untracked(|p| p.intersection(&visible).copied().collect());
            if nav.workspace.picked.with_untracked(|p| *p != kept) {
                nav.workspace.picked.set(kept);
            }
        });
    }

    /// Does what the action bar asked to every picked card, one command each, then picks nothing.
    pub(super) fn apply_bar(&self, action: BarAction) {
        let ids: Vec<Id> = self.workspace.picked.get_untracked().into_iter().collect();
        self.workspace.picked.set(BTreeSet::new());
        if matches!(action, BarAction::Clear) {
            return;
        }
        let snapshot = self.workspace.snapshot.get_untracked();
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
            let state = self.workspace.sidebar;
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
        let navigator = self.navigator.clone();
        let screen = navigator.screen();
        let state = self.workspace.sidebar;
        let title_edit = self.workspace.title_edit;
        let picked = self.workspace.picked;
        let blocked = Rc::clone(&self.blocked);
        on_key_with(
            "escape",
            KeyOptions {
                pass_through: true,
                when: When::Always,
                ..KeyOptions::default()
            },
            move |_| {
                if blocked() {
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
                    Screen::Library | Screen::Trash => navigator.leave_then(move || {
                        state.select(&"home".into());
                        screen.set(Screen::Dashboard);
                    }),
                    Screen::Dashboard | Screen::Editor(_) | Screen::Study(_) => {}
                }
            },
        );
    }
}
