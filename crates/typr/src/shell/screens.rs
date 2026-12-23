//! The work area's screens: the library, the dashboard, a study session, the editor and the trash,
//! each built from its page over the shell's controllers.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::model::{CardMode, CardSummary, Id, Snapshot, ViewMode};
use typr_core::session::{Queue, Session};
use typr_core::store::Command;

use crate::components::child_decks::child_decks_strip;
use crate::components::deck_header::deck_header;
use crate::components::selection_bar::selection_bar;
use crate::components::sidebar::{Action, Sidebar};
use crate::pages::dashboard::DashboardAction;
use crate::pages::editor::EditorPresentation;
use crate::pages::grid::{Tile, both_ways, grid, tile_of};
use crate::pages::library::{empty_message, view_of, workspace_cards};
use crate::pages::notebook::notebook;
use crate::pages::study::ReviewAction;
use crate::pages::table::table;
use crate::pages::trash::trash_with_dialog;
use crate::scope::counts::{ChildDeck, child_decks, review_counts};
use crate::scope::filter::{Filter, offers_new_card};
use crate::ui::{
    button::{Variant, action, button},
    dialog,
    status::{self, EmptyAlign},
    tokens,
};

use super::navigation::Workspace;
use super::screen::Screen;
use super::{Shell, can_cram, header_actions, sidebar_actions, submit_then};

/// What the workspace lists, computed from the snapshot, the scope and its filter. The screens, the
/// menu and the dialogs read the same values.
#[derive(Clone, Copy)]
pub(super) struct Listing {
    pub(super) now: Memo<i64>,
    /// The new cards the store can still serve today; `None` until it first answers.
    pub(super) new_available: Signal<Option<usize>>,
    /// Whether the library is closed or its worker has stopped.
    closed: Memo<bool>,
    key: Memo<Option<SharedString>>,
    view: Memo<ViewMode>,
    cards: Memo<Vec<CardSummary>>,
    tiles: Memo<Vec<Tile>>,
    pub(super) tiles_empty: Memo<bool>,
    children: Memo<Vec<ChildDeck>>,
    has_children: Memo<bool>,
    archived_decks: Memo<Vec<(Id, String)>>,
    archived_cards: Memo<Vec<Tile>>,
    nothing_archived: Memo<bool>,
    archived_scope: Memo<bool>,
    picked_count: Memo<usize>,
    all_pinned: Memo<bool>,
    pub(super) live_decks: Memo<Vec<(Id, String)>>,
    new_count: Memo<usize>,
    filtered: Memo<bool>,
}

impl Listing {
    pub(super) fn new(
        workspace: Workspace,
        now: Memo<i64>,
        new_available: Signal<Option<usize>>,
        stopped: Signal<bool>,
    ) -> Self {
        let Workspace {
            snapshot,
            sidebar,
            filter,
            scope_view,
            picked,
            ..
        } = workspace;
        let cards = computed(move || {
            let snapshot = snapshot.get();
            let now = now.get();
            let key = sidebar.selected_key();
            let view = view_of(&snapshot, key.as_deref(), scope_view.get());
            workspace_cards(&snapshot, key.as_deref(), &filter.get(), view, now)
        });
        let tiles = computed(move || {
            let snapshot = snapshot.get();
            let now = now.get();
            cards.with(|cards| {
                cards
                    .iter()
                    .map(|card| tile_of(card, now, both_ways(&snapshot, card)))
                    .collect::<Vec<_>>()
            })
        });

        let key = computed(move || sidebar.selected_key());
        let view = computed(move || {
            let snapshot = snapshot.get();
            view_of(&snapshot, key.get().as_deref(), scope_view.get())
        });
        let closed = computed(move || stopped.get());
        let children = computed(move || {
            let snapshot = snapshot.get();
            child_decks(&snapshot, key.get().as_deref(), now.get())
        });
        let has_children = computed(move || children.with(|c| !c.is_empty()));
        let archived_decks = computed(move || {
            snapshot.with(|s| {
                s.decks
                    .iter()
                    .filter(|d| d.archived)
                    .map(|d| (d.id, d.name.clone()))
                    .collect::<Vec<_>>()
            })
        });
        // A card in an archived deck shows under Archived too, but only the deck restores it.
        let archived_cards = computed(move || {
            snapshot.with(|s| {
                let own: HashSet<Id> = s
                    .cards
                    .iter()
                    .filter(|c| c.archived)
                    .map(|c| c.id)
                    .collect();
                tiles.with(|t| {
                    t.iter()
                        .filter(|t| own.contains(&t.id))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        let picked_count = computed(move || picked.with(BTreeSet::len));
        let all_pinned = computed(move || {
            snapshot.with(|s| {
                picked.with(|p| {
                    !p.is_empty()
                        && p.iter()
                            .all(|id| s.cards.iter().any(|c| c.id == *id && c.pinned))
                })
            })
        });
        let live_decks = computed(move || {
            snapshot.with(|s| {
                s.decks
                    .iter()
                    .filter(|d| !d.archived)
                    .map(|d| (d.id, d.name.clone()))
                    .collect::<Vec<_>>()
            })
        });
        let nothing_archived = computed(move || archived_decks.with(Vec::is_empty));
        let archived_scope = computed(move || {
            key.get().as_deref() == Some("archived")
                || filter.with(|f| f.mode == CardMode::Archived)
        });
        let tiles_empty = computed(move || tiles.with(Vec::is_empty));
        let new_count = computed(move || {
            let (now, allowance) = (now.get(), new_available.get());
            let key = sidebar.selected_key();
            snapshot.with(|s| review_counts(s, key.as_deref(), now, allowance).1)
        });
        let filtered = computed(move || {
            snapshot.with(|s| key.with(|k| filter.with(|f| !f.is_default_for(s, k.as_deref()))))
        });

        Self {
            now,
            new_available,
            closed,
            key,
            view,
            cards,
            tiles,
            tiles_empty,
            children,
            has_children,
            archived_decks,
            archived_cards,
            nothing_archived,
            archived_scope,
            picked_count,
            all_pinned,
            live_decks,
            new_count,
            filtered,
        }
    }
}

/// The screen in force, made again when it changes.
pub(super) fn screens(shell: Rc<Shell>) -> AnyElement {
    dynamic(move || match shell.screen.get() {
        Screen::Dashboard => untracked(|| dashboard(&shell)),
        Screen::Study(session) => study(&shell, session),
        Screen::Trash => trash(&shell),
        Screen::Editor(id) => editor(&shell, id),
        // Untracked: a read while building the library must not rebuild it, which would
        // drop its buttons before they first render and panic on a disposed prop.
        Screen::Library => untracked(|| library(&shell)),
    })
}

fn library(shell: &Rc<Shell>) -> AnyElement {
    let Workspace {
        snapshot,
        filter,
        search,
        title_edit,
        ..
    } = shell.workspace;
    let listing = shell.listing;
    let act = sidebar_actions(shell);
    let on_save = {
        let act = act.clone();
        move |name: String| act(&Action::CreateView(name))
    };
    let body = {
        let shell = Rc::clone(shell);
        dynamic(move || library_body(&shell))
    };
    let nav = shell.nav.clone();
    view()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .relative()
                .p_4()
                .gap_3()
                .child(deck_header(
                    snapshot,
                    listing.now,
                    listing.new_available,
                    listing.key,
                    filter,
                    listing.view,
                    listing.closed,
                    search,
                    title_edit,
                    on_save,
                    header_actions(Rc::clone(shell), act),
                ))
                .child(body)
                .child(selection_bar(
                    listing.picked_count,
                    listing.all_pinned,
                    listing.live_decks,
                    move |action| nav.apply_bar(action),
                )),
        )
        .into_element()
}

/// The library under its header: the child decks, then the cards in the scope's layout.
fn library_body(shell: &Rc<Shell>) -> AnyElement {
    let Workspace {
        snapshot,
        sidebar,
        filter,
        ..
    } = shell.workspace;
    let listing = shell.listing;
    let reset_filter = move || {
        filter.set(
            snapshot.with_untracked(|s| Filter::for_scope(s, sidebar.selected_key().as_deref())),
        )
    };
    let mut column = view().flex_1().min_w_0().min_h_0().gap_3();
    if listing.has_children.get() {
        column = column.child(child_decks_strip(listing.children, move |id: Id| {
            sidebar.select(&format!("deck:{id}").into())
        }));
    }
    let decks_shown = listing.archived_scope.get() && !listing.nothing_archived.get();
    if listing.tiles_empty.get() && !decks_shown {
        let (new_card, review) = (Rc::clone(shell), Rc::clone(shell));
        return column
            .child(workspace_empty(
                snapshot,
                sidebar,
                filter,
                listing.new_count.get(),
                reset_filter,
                move || new_card.editor.new_card(sidebar),
                move || review.study.start(Queue::New, None),
            ))
            .into_element();
    }
    if listing.archived_scope.get() {
        let (decks, cards) = (Rc::clone(shell), Rc::clone(shell));
        return column
            .child(archived_view(
                listing.archived_decks,
                listing.archived_cards,
                listing.closed,
                move |id: Id| {
                    let command = Command::ArchiveDeck {
                        id,
                        archived: false,
                    };
                    submit_then(&decks.bridge, sidebar, command, |_| {});
                },
                move |id: Id| {
                    let command = Command::ArchiveCard {
                        id,
                        archived: false,
                    };
                    submit_then(&cards.bridge, sidebar, command, |_| {});
                },
                listing.filtered,
                reset_filter,
            ))
            .into_element();
    }
    let (as_grid, as_notebook, as_table) = (Rc::clone(shell), Rc::clone(shell), Rc::clone(shell));
    column
        .child(view_switch(
            listing.view,
            move || card_grid(&as_grid),
            move || card_notebook(&as_notebook),
            move || card_table(&as_table),
        ))
        .into_element()
}

fn card_grid(shell: &Rc<Shell>) -> AnyElement {
    let Workspace {
        sidebar,
        filter,
        selection,
        picked,
        ..
    } = shell.workspace;
    let listing = shell.listing;
    let (sidebar_open, sidebar_width) = (shell.sidebar_open, shell.sidebar_width);
    let (new_card, open) = (Rc::clone(shell), Rc::clone(shell));
    let (delete, pin, turn) = (Rc::clone(shell), Rc::clone(shell), Rc::clone(shell));
    grid(
        listing.tiles,
        selection,
        picked,
        // The window less the sidebar as it is now (none once hidden) and the
        // page's padding.
        move || {
            let sidebar = if sidebar_open.get() {
                sidebar_width.get().0
            } else {
                tokens::pane_inset().0
            };
            (window().width.0 - sidebar - tokens::pane_inset().0 - 32.0).max(0.0)
        },
        move || new_card.editor.new_card(sidebar),
        move || {
            listing
                .key
                .with(|k| filter.with(|f| offers_new_card(k.as_deref(), &f.query)))
        },
        move |id: Id| open.editor.open(id),
        move |id: Id| delete.nav.trash_card(id),
        move |card: Id, pinned: bool| {
            let command = Command::SetPinned { card, pinned };
            submit_then(&pin.bridge, sidebar, command, |_| {});
        },
        move |card: Id, reverse: Option<bool>| {
            let command = Command::SetCardReverse { card, reverse };
            submit_then(&turn.bridge, sidebar, command, |_| {});
        },
    )
    .into_element()
}

fn card_notebook(shell: &Rc<Shell>) -> AnyElement {
    let (open, insert, shift) = (Rc::clone(shell), Rc::clone(shell), Rc::clone(shell));
    notebook(
        shell.listing.cards,
        shell.workspace.selection,
        shell.library.attachments.clone(),
        move |id: Id| open.editor.render_inline(id),
        move |anchor: Id, below: bool| insert.insert_card(anchor, below),
        move |id: Id, up: bool| shift.nav.shift(id, up),
    )
    .into_element()
}

fn card_table(shell: &Rc<Shell>) -> AnyElement {
    let Workspace {
        filter,
        selection,
        picked,
        ..
    } = shell.workspace;
    let open = Rc::clone(shell);
    table(
        shell.listing.cards,
        filter,
        selection,
        picked,
        move |id: Id| open.editor.open(id),
    )
    .into_element()
}

fn dashboard(shell: &Rc<Shell>) -> AnyElement {
    let sidebar = shell.workspace.sidebar;
    let on_action = {
        let shell = Rc::clone(shell);
        move |action| match action {
            DashboardAction::ReviewDue => shell.study.start(Queue::Due, None),
            DashboardAction::StudyNew => shell.study.start(Queue::New, None),
            DashboardAction::NewCard => shell.editor.new_card(sidebar),
            DashboardAction::ReviewDeck { id, queue } => shell.study.start(queue, Some(id)),
            DashboardAction::OpenDeck(id) => {
                sidebar.select(&format!("deck:{id}").into());
                shell.screen.set(Screen::Library);
            }
            DashboardAction::SelectYear(y) => shell.dashboard.select_year(y),
        }
    };
    view()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(shell.dashboard.render(shell.listing.closed, on_action))
        .into_element()
}

fn study(shell: &Rc<Shell>, session: Rc<RefCell<Session>>) -> AnyElement {
    let cramming = shell.study.session_deck().is_some()
        || can_cram(shell.workspace.sidebar.selected_key().as_deref());
    let on_action = {
        let shell = Rc::clone(shell);
        Rc::new(move |action| review_action(&shell, action))
    };
    shell
        .study
        .render(session, on_action, cramming)
        .into_element()
}

/// What the study screen's requests do.
fn review_action(shell: &Shell, action: ReviewAction) {
    let results = shell.results;
    match action {
        ReviewAction::Edit(card) => {
            shell.editor.open(card);
        }
        ReviewAction::ResetHistory(card, key) => {
            shell.overlays.reset_prompt.set(Some((card, key)));
            shell.overlays.reset.set(true);
        }
        ReviewAction::Cram => shell.cram(),
        ReviewAction::SaveView(name) => {
            let Some(spec) = shell.study.last_cram() else {
                return;
            };
            let command = Command::CreateView {
                spec,
                name: name.clone(),
            };
            // The sidebar may be hidden during a session, so a refusal is a toast.
            let marker = shell.study.clone();
            shell.bridge.submit(
                command,
                true,
                Some(Box::new(move |result| match result {
                    Ok(_) => {
                        marker.mark_saved(&name);
                        results.push(format!("Saved view {name}").into());
                    }
                    Err(error) => results.push(
                        format!(
                            "The view was not saved: {}",
                            crate::logging::describe(&error)
                        )
                        .into(),
                    ),
                })),
            );
        }
    }
}

fn trash(shell: &Shell) -> AnyElement {
    let (restore, empty) = (shell.bridge.clone(), shell.bridge.clone());
    let overlays = shell.overlays;
    view()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(trash_with_dialog(
            shell.workspace.snapshot,
            overlays.empty_trash,
            move || overlays.record_dismissal(),
            move |id: Id| restore.apply(Command::RestoreCard { id }),
            move || empty.apply(Command::EmptyTrash),
        ))
        .into_element()
}

fn editor(shell: &Rc<Shell>, id: Id) -> AnyElement {
    let presentation = shell.editor.presentation().get();
    let selected = untracked(|| shell.workspace.sidebar.selected_key());
    // The dashboard or library the card was opened from.
    let under = {
        let shell = Rc::clone(shell);
        let from_dashboard = selected.as_deref() == Some("home");
        move || {
            untracked(|| {
                if from_dashboard {
                    dashboard(&shell)
                } else {
                    library(&shell)
                }
            })
        }
    };
    match presentation {
        // The dashboard or library stays drawn under the dialog. The editor inside it is
        // its own dynamic, so what builds the editor again leaves the dialog's frame alone.
        EditorPresentation::Modal => {
            let editor = shell.editor.clone();
            let dismiss = shell.editor.clone();
            view()
                .flex_1()
                .child(under())
                .child(dialog::dialog_guarded(
                    signal(true),
                    tokens::editor_modal_width(),
                    move || dismiss.dismiss(),
                    move || {
                        let editor = editor.clone();
                        dynamic(move || editor.render(id, || view().into_element()))
                    },
                ))
                .into_element()
        }
        // The editor takes the work area, top-anchored at reading width.
        _ => view()
            .flex_1()
            .items_center()
            .child(
                view()
                    .flex_1()
                    .w_full()
                    .max_w(tokens::reading_max_width)
                    .child(shell.editor.render(id, under)),
            )
            .into_element(),
    }
}

/// The workspace body for the deck's view.
fn view_switch(
    view: Memo<ViewMode>,
    grid: impl Fn() -> AnyElement + 'static,
    notebook: impl Fn() -> AnyElement + 'static,
    table: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    dynamic(move || match view.get() {
        ViewMode::Notebook => notebook(),
        ViewMode::Table => table(),
        ViewMode::Grid => grid(),
    })
}

/// What fills the workspace when no card is drawn: a filter that hides everything offers its reset,
/// an empty deck or empty library offers its first card, an empty Due today offers new cards when
/// available, and any other scope says why.
fn workspace_empty(
    snapshot: Signal<Snapshot>,
    state: Sidebar,
    filter: Signal<Filter>,
    new_count: usize,
    reset: impl Fn() + 'static,
    new_card: impl Fn() + 'static,
    review_new: impl Fn() + 'static,
) -> impl IntoElement {
    let key = state.selected_key();
    let (changed, query) = filter.with(|f| {
        (
            snapshot.with(|s| !f.is_default_for(s, key.as_deref())),
            f.query.clone(),
        )
    });
    let has_active_cards = snapshot.with(|s| {
        s.cards
            .iter()
            .any(|c| !c.archived && c.trashed_at.is_none())
    });
    let deck = key.as_deref().is_some_and(|k| k.starts_with("deck:"));
    if changed {
        status::empty()
            .align(EmptyAlign::Start)
            .message("No cards match this filter")
            .child(action(Variant::Default, "Reset filter", reset))
            .into_element()
    } else if deck {
        let empty = status::empty()
            .align(EmptyAlign::Start)
            .message("This deck is empty");
        if offers_new_card(key.as_deref(), &query) {
            empty
                .child(action(Variant::Default, "New card", new_card))
                .into_element()
        } else {
            empty.into_element()
        }
    } else if key.as_deref() == Some("inbox:due") {
        let empty = status::empty()
            .align(EmptyAlign::Start)
            .message(empty_message(key.as_deref(), &query));
        if new_count > 0 {
            empty
                .child(
                    button()
                        .variant(Variant::Inverted)
                        .label(format!("Review new {new_count}"))
                        .on_press(review_new),
                )
                .into_element()
        } else {
            empty.into_element()
        }
    } else if key.as_deref() == Some("all") && !has_active_cards {
        let empty = status::empty()
            .align(EmptyAlign::Start)
            .message(empty_message(key.as_deref(), &query));
        if offers_new_card(key.as_deref(), &query) {
            empty
                .child(action(Variant::Default, "New card", new_card))
                .into_element()
        } else {
            empty.into_element()
        }
    } else {
        status::empty()
            .align(EmptyAlign::Start)
            .message(empty_message(key.as_deref(), &query))
            .into_element()
    }
}

fn restore_button(closed: Memo<bool>, on_press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .variant(Variant::Ghost)
        .label("Restore")
        .disabled(move || closed.get())
        .on_press(on_press)
}

/// The Archived view's body: the archived decks, then the archived cards, each with Restore.
fn archived_view(
    decks: Memo<Vec<(Id, String)>>,
    cards: Memo<Vec<Tile>>,
    closed: Memo<bool>,
    restore_deck: impl Fn(Id) + Clone + 'static,
    restore_card: impl Fn(Id) + Clone + 'static,
    filtered: Memo<bool>,
    reset: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let deck_rows = dynamic(move || {
        let mut list = view().gap_2();
        for (id, name) in decks.get() {
            let restore_deck = restore_deck.clone();
            list = list.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_h(tokens::list_row_min_height())
                    .child(text(name))
                    .child(restore_button(closed, move || restore_deck(id))),
            );
        }
        list.into_element()
    });
    let card_rows = nsh_core::prelude::list(
        move || cards.with(Vec::len),
        move |at| {
            let tile = computed(move || cards.with(|t| t.get(at.index()).cloned()));
            let restore_card = restore_card.clone();
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(tokens::list_row_min_height())
                .child(
                    view().flex_1().child(
                        text(move || {
                            tile.with(|t| t.as_ref().map(|t| t.preview.clone()).unwrap_or_default())
                        })
                        .truncate(),
                    ),
                )
                .child(restore_button(closed, move || {
                    if let Some(id) = tile.with(|t| t.as_ref().map(|t| t.id)) {
                        restore_card(id);
                    }
                }))
        },
    )
    .keys(move || cards.with(|t| t.iter().map(|t| t.id).collect::<Vec<_>>()))
    .estimated_item_size(tokens::list_row_min_height())
    // The decks still show, so a filter that hides every card says so under them.
    .empty(dynamic(move || {
        filtered.get().then(|| {
            status::empty()
                .message("No cards match this filter")
                .child(action(Variant::Default, "Reset filter", reset.clone()))
        })
    }))
    .flex_1();
    view().flex_1().gap_3().child(deck_rows).child(card_rows)
}
