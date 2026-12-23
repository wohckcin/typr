//! The NSH app's root and its shell: the sidebar beside the work area.
//!
//! Home opens the Dashboard (`Screen::Dashboard`); Trash opens its own screen, Settings opens as
//! a floating modal overlay, other sidebar selections open the library, and Escape returns to Home.

mod dashboard;
mod editor;
pub mod menu;
mod navigation;
mod navigator;
mod screen;
mod store_bridge;
mod study;

use std::cell::Cell;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use crate::keymap::{Command as Key, Surface, bindings_of};
use nsh_core::prelude::*;
use typr_core::library::{deck_contents, selection_after_deck_delete};
use typr_core::model::{
    CardMode, Grade, Id, InterfaceStyle, SettingKey, SettingValue, Snapshot, Sort, Theme, ViewMode,
};
use typr_core::session::Queue;
use typr_core::store::{Command, Handle, Outcome, Store};
use typr_core::time::{Clock, SystemClock, study_day};

use crate::components::child_decks::child_decks_strip;
use crate::components::deck_header::{HeaderAction, deck_header};
use crate::components::selection_bar::selection_bar;
use crate::components::sidebar::{Action, Group, Naming, Sidebar, due_counts, items_from, sidebar};
use crate::pages::dashboard::DashboardAction;
use crate::pages::diagnostics::SlowCommand;
use crate::pages::editor::EditorPresentation;
use crate::pages::grid::{Tile, both_ways, grid, tile_of};
use crate::pages::library::{
    empty_message, spec_for_new_view, view_of, workspace_cards, workspace_spec,
};
use crate::pages::notebook::notebook;
use crate::pages::settings::{LibraryInfo, SettingsContext, TransferAction, Values, settings};
use crate::pages::study::ReviewAction;
use crate::pages::table::table;
use crate::scope::counts::{child_decks, review_counts};
use crate::scope::filter::{Filter, offers_new_card};
use crate::scope::key::{deck_of_key, key_of_selection, view_of_key};
use crate::scope::title_of;
use crate::ui::{
    button::{Variant, action, button},
    dialog, elevation, glass,
    input::Input,
    resizable::sidebar_split,
    status::{self, EmptyAlign},
    toast::Toasts,
    tokens, window_controls,
};

pub use store_bridge::{WakeSignal, export_to, import_from};
pub use study::wake_session;

use self::dashboard::DashboardController;
use self::editor::EditorController;
use self::navigation::LibraryNav;
use self::navigator::Navigator;
use self::screen::{Screen, screen_for, screen_for_key};
use self::store_bridge::StoreBridge;
use self::study::StudyController;

/// The shell over `snapshot`: `library_open` says whether the store opened, which the sidebar
/// states. Tests drive this with a fixture; the app drives the same function with its store worker.
pub fn shell(snapshot: Snapshot, library_open: bool) -> impl IntoElement {
    shell_over(None, snapshot, library_open, LibraryInfo::default(), None)
}

/// The one shell: the library when it opens and when it does not. `store` is the background worker
/// handle the screens write through, absent when the library could not be opened — `notice` then
/// says why, and the sidebar states it instead of a bare "Library closed".
pub fn shell_over(
    store: Option<(Rc<Handle>, Arc<WakeSignal>)>,
    snapshot: Snapshot,
    library_open: bool,
    library: LibraryInfo,
    notice: Option<SharedString>,
) -> impl IntoElement {
    let snapshot_signal = signal(snapshot);
    let stopped = signal(!library_open);
    let slow = signal(Vec::<SlowCommand>::new());
    let results = Toasts::new();

    // Keep ownership of the worker handle and wake guard inside the reactive owner so unmounting
    // the shell closes the wake loop and joins the store worker thread.
    let (bridge, owner) = StoreBridge::new(store, snapshot_signal, stopped, slow, results);
    let _owner = stored(owner);

    // The time every due and new count reads: read again on a snapshot publish, each minute and when
    // the window gains the focus. A memo, so a count reading it and the snapshot runs once per
    // publish. The timer ends with the shell.
    let ticks = signal(0_u64);
    let now = computed(move || {
        ticks.get();
        snapshot_signal.with(|_| ());
        SystemClock.now_ms()
    });
    let tick = move || ticks.update(|count| *count += 1);
    set_interval(std::time::Duration::from_secs(60), tick);
    nsh_core::element::desktop::current_window().on_focus_change(move |focused| {
        if focused {
            tick();
        }
    });
    let offset_ms = crate::day_offset::local_offset_ms();
    let today = computed(move || study_day(now.get(), offset_ms));
    let new_available = dashboard::new_available(bridge.clone(), snapshot_signal, today);

    let items = computed(move || {
        let now = now.get();
        snapshot_signal.with(|s| items_from(s, &due_counts(s, now), now))
    });
    let state = Sidebar::new(items.get_untracked(), library_open);
    let screen = signal(screen_for_key(state.selected_key().as_ref()));
    effect(move || state.refresh(items.get()));
    if let Some(notice) = notice {
        state.note(notice);
    }

    // The narrowing the user has applied to the scope on screen, and the layout of every scope that
    // is not a deck (a deck's own layout is stored).
    let filter = signal(Filter::for_scope(
        &snapshot_signal.get_untracked(),
        state.selected_key().as_deref(),
    ));
    let scope_view = signal(ViewMode::Grid);
    // A new scope opens with its own default filter, and the search text goes with it.
    // A title being renamed belongs to the scope it was started in.
    let title_edit = signal(false);
    effect(move || {
        let key = state.selected_key();
        title_edit.set(false);
        filter.set(snapshot_signal.with_untracked(|s| Filter::for_scope(s, key.as_deref())));
    });
    let search_handle = component_ref::<Input>();
    let selection = signal(None::<Id>);
    // The cards ticked for a batch action; the grid, list and table draw them, the bar acts on them.
    let picked = signal(BTreeSet::<Id>::new());

    let settings_open = signal(false);
    let palette_open = signal(false);
    let panel_open = signal(false);
    let reset_open = signal(false);
    let trash_confirm_open = signal(false);
    let editor_modal_open = signal(false);
    let overlay_dismissed_ms: Signal<Option<i64>> = signal(None);
    // Shell-owned overlays (outside Editor) also suppress Editor's own Escape/history handlers.
    let outer_overlay_open = computed(move || {
        settings_open.get()
            || palette_open.get()
            || panel_open.get()
            || reset_open.get()
            || trash_confirm_open.get()
    });
    let overlay_open = computed(move || outer_overlay_open.get() || editor_modal_open.get());
    let is_overlay_active: Rc<dyn Fn() -> bool> = Rc::new(move || {
        overlay_open.get_untracked()
            || crate::pages::editor::escape_suppressed_ms(
                overlay_dismissed_ms.get_untracked(),
                crate::pages::editor::monotonic_ms(),
            )
    });
    let record_dismissal = move || {
        overlay_dismissed_ms.set(Some(crate::pages::editor::monotonic_ms()));
    };
    let dismiss_overlay = |target: Signal<bool>| {
        move || {
            target.set(false);
            record_dismissal();
        }
    };
    let close_overlay = |target: Signal<bool>| {
        move || {
            target.set(false);
            overlay_dismissed_ms.set(None);
        }
    };

    let editor_ctl = EditorController::new(
        bridge.clone(),
        snapshot_signal,
        screen,
        state,
        library.attachments.clone(),
        outer_overlay_open,
        editor_modal_open,
        overlay_dismissed_ms,
    );
    let navigator = editor_ctl.navigator();
    let nav = LibraryNav::new(
        snapshot_signal,
        state,
        filter,
        scope_view,
        selection,
        picked,
        navigator.clone(),
        search_handle,
        title_edit,
        bridge.clone(),
        Rc::clone(&is_overlay_active),
    );
    let dashboard_ctl = DashboardController::new(
        bridge.clone(),
        snapshot_signal,
        screen,
        now,
        today,
        new_available,
    );
    let sidebar_open = signal(true);
    let attachments_dir = library.attachments.clone();
    let study_ctl = StudyController::new(
        bridge.clone(),
        snapshot_signal,
        navigator.clone(),
        state,
        library.attachments.clone(),
        sidebar_open,
        settings_open,
        Rc::clone(&is_overlay_active),
        now,
        results,
    );

    // Every way out of a session (Esc, Edit card, Settings, a jump) restores the sidebar; Study to
    // Study (a cram from the summary) keeps the stored state.
    effect({
        let study = study_ctl.clone();
        move || {
            if !matches!(screen.get(), Screen::Study(_)) {
                study.restore_sidebar();
            }
        }
    });

    let cards = computed(move || {
        let snapshot = snapshot_signal.get();
        let now = now.get();
        let key = state.selected_key();
        let view = view_of(&snapshot, key.as_deref(), scope_view.get());
        workspace_cards(&snapshot, key.as_deref(), &filter.get(), view, now)
    });
    let tiles = computed(move || {
        let snapshot = snapshot_signal.get();
        let now = now.get();
        cards.with(|cards| {
            cards
                .iter()
                .map(|card| tile_of(card, now, both_ways(&snapshot, card)))
                .collect::<Vec<_>>()
        })
    });

    // The appearance the window follows is the library's `theme`, not `nsh.json`'s. One effect
    // stores a change and then applies it, so the setting is in the library before the frame that
    // draws it; at mount it only applies, which puts the stored theme on the first frame.
    let theme = signal(snapshot_signal.with(|s| s.settings.theme));
    bind_theme(theme, bridge.clone());
    let interface_style = signal(snapshot_signal.with(|s| s.settings.interface_style));
    glass::provide_interface_style(interface_style);
    bind_interface_style(interface_style, bridge.clone());
    // The window chrome shows while the pointer is on it, and otherwise only beside the open
    // sidebar with auto-hide off; the system's traffic lights follow it.
    let auto_hide_chrome = signal(snapshot_signal.with(|s| s.settings.auto_hide_window_controls));
    let chrome_hovered = signal(false);
    let chrome_shown =
        computed(move || chrome_hovered.get() || (sidebar_open.get() && !auto_hide_chrome.get()));
    provide_context(window_controls::ChromeShown(chrome_shown));
    effect(move || {
        let mut attrs = nsh_core::desktop::WindowAttributes::default();
        attrs.title_bar = Some(window_controls::title_bar(chrome_shown.get()));
        nsh_core::element::desktop::current_window().set(attrs);
    });

    let sidebar_width = signal(tokens::sidebar_width());

    // Cramming the cards the filter shows: the study filters queue cards a spec cannot name, so
    // they have no cram. A study session launched from a Dashboard deck card keeps that deck's
    // scope while the sidebar remains on Home.
    let cram: Rc<dyn Fn()> = {
        let study = study_ctl.clone();
        Rc::new(move || {
            let selected = state.selected_key();
            let deck_override = matches!(screen.get_untracked(), Screen::Study(_))
                .then(|| study.session_deck())
                .flatten();
            let scope_buf = deck_override.map(|id| format!("deck:{id}"));
            let key = scope_buf.as_deref().or(selected.as_deref());
            if !can_cram(key) {
                return;
            }
            let snapshot = snapshot_signal.get_untracked();
            let active_filter = if scope_buf.is_some() && selected.as_deref() != key {
                Filter::for_scope(&snapshot, key)
            } else {
                filter.get_untracked()
            };
            let view = view_of(&snapshot, key, scope_view.get_untracked());
            let spec = workspace_spec(&snapshot, key, &active_filter, view);
            study.cram(spec, deck_override);
        })
    };
    // Adding a card beside another is a place in the deck's order, so only under Deck order.
    let insert_card: Rc<dyn Fn(Id, bool)> = {
        let editor = editor_ctl.clone();
        Rc::new(move |anchor: Id, below: bool| {
            if filter.with_untracked(|f| f.sort) == Sort::Position {
                editor.new_card_at(state, anchor, below);
            }
        })
    };
    let run = command_runner(
        nav.clone(),
        editor_ctl.clone(),
        study_ctl.clone(),
        state,
        screen,
        stopped,
        Rc::clone(&is_overlay_active),
        selection,
        settings_open,
        palette_open,
        panel_open,
        sidebar_open,
        cram.clone(),
        insert_card.clone(),
    );
    bind_library_keys(screen, run.clone(), Rc::clone(&is_overlay_active));

    let act = sidebar_actions(
        bridge.clone(),
        state,
        navigator.clone(),
        snapshot_signal,
        filter,
        settings_open,
        palette_open,
    );

    let key_memo = computed(move || state.selected_key());
    let view_memo = computed(move || {
        let snapshot = snapshot_signal.get();
        view_of(&snapshot, key_memo.get().as_deref(), scope_view.get())
    });
    let closed = computed(move || stopped.get());
    let children = computed(move || {
        let snapshot = snapshot_signal.get();
        child_decks(&snapshot, key_memo.get().as_deref(), now.get())
    });
    let has_children = computed(move || children.with(|c| !c.is_empty()));
    let archived_decks = computed(move || {
        snapshot_signal.with(|s| {
            s.decks
                .iter()
                .filter(|d| d.archived)
                .map(|d| (d.id, d.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    // A card in an archived deck shows under Archived too, but only the deck restores it.
    let archived_cards = computed(move || {
        snapshot_signal.with(|s| {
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
        snapshot_signal.with(|s| {
            picked.with(|p| {
                !p.is_empty()
                    && p.iter()
                        .all(|id| s.cards.iter().any(|c| c.id == *id && c.pinned))
            })
        })
    });
    let live_decks = computed(move || {
        snapshot_signal.with(|s| {
            s.decks
                .iter()
                .filter(|d| !d.archived)
                .map(|d| (d.id, d.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    let nothing_archived = computed(move || archived_decks.with(Vec::is_empty));
    let archived_scope = computed(move || {
        key_memo.get().as_deref() == Some("archived")
            || filter.with(|f| f.mode == CardMode::Archived)
    });
    let tiles_empty = computed(move || tiles.with(Vec::is_empty));
    let new_count = computed(move || {
        let (now, allowance) = (now.get(), new_available.get());
        let key = state.selected_key();
        snapshot_signal.with(|s| review_counts(s, key.as_deref(), now, allowance).1)
    });
    {
        let menu_editor = editor_ctl.clone();
        let menu_study = study_ctl.clone();
        let menu_state = computed(move || {
            let current_screen = screen.get();
            let selected_key = state.selected_key();
            let (now, allowance) = (now.get(), new_available.get());
            let (due, new, editor_can_save) = snapshot_signal.with(|snapshot| {
                let (due, new) = review_counts(snapshot, selected_key.as_deref(), now, allowance);
                (due, new, menu_editor.can_save(snapshot))
            });
            let screen_is_library = matches!(current_screen, Screen::Library);
            let screen_is_dashboard = matches!(current_screen, Screen::Dashboard);
            let screen_is_study = matches!(current_screen, Screen::Study(_));
            let (study_in_session, study_can_reveal, study_can_grade) = menu_study.menu_phase();
            let screen_is_editor = matches!(current_screen, Screen::Editor(_));
            self::menu::MenuState {
                overlay_open: overlay_open.get(),
                screen_is_library,
                screen_is_dashboard,
                screen_is_study,
                study_in_session,
                study_can_reveal,
                study_can_grade,
                screen_is_editor,
                editor_can_save,
                has_selection: screen_is_library && selection.get().is_some(),
                has_due: (screen_is_library || screen_is_dashboard) && due > 0,
                has_new: (screen_is_library || screen_is_dashboard) && new > 0,
                can_cram: screen_is_library
                    && can_cram(selected_key.as_deref())
                    && !tiles_empty.get(),
                library_open: !stopped.get(),
                sidebar_open: sidebar_open.get(),
            }
        });
        let menu_run = run.clone();
        effect(move || {
            let current = menu_state.get();
            nsh_core::element::desktop::set_application_menu(self::menu::build_application_menu(
                &current,
                menu_run.clone(),
            ));
        });
    }
    let filtered = computed(move || {
        snapshot_signal
            .with(|s| key_memo.with(|k| filter.with(|f| !f.is_default_for(s, k.as_deref()))))
    });
    let on_header = header_actions(
        bridge.clone(),
        state,
        snapshot_signal,
        scope_view,
        results,
        act.clone(),
        study_ctl.clone(),
        editor_ctl.clone(),
        cram.clone(),
    );
    let on_save = {
        let act = act.clone();
        move |name: String| act(&Action::CreateView(name))
    };
    // The system title bar is hidden (`App`'s window): sidebar and work_area extend to y = 0, while
    // each screen's content clears the window controls and top drag strip.
    let bar = move || nsh_core::element::desktop::title_bar().top;
    let library_view = {
        let insert_card = insert_card.clone();
        let editor_new = editor_ctl.clone();
        let editor_open = editor_ctl.clone();
        let nav_delete = nav.clone();
        let archive_bridge = bridge.clone();
        let bar_nav = nav.clone();
        let library_study = study_ctl.clone();
        move || {
            let bar_nav = bar_nav.clone();
            let insert_card = insert_card.clone();
            let editor_open = editor_open.clone();
            let editor_new = editor_new.clone();
            let nav_delete = nav_delete.clone();
            let archive_bridge = archive_bridge.clone();
            let review_study = library_study.clone();
            let attachments_dir = attachments_dir.clone();
            let open_deck = move |id: Id| state.select(&format!("deck:{id}").into());
            let restore_deck = {
                let bridge = archive_bridge.clone();
                move |id: Id| {
                    let command = Command::ArchiveDeck {
                        id,
                        archived: false,
                    };
                    submit_then(&bridge, state, command, |_| {});
                }
            };
            let restore_card = {
                let bridge = archive_bridge.clone();
                move |id: Id| {
                    let command = Command::ArchiveCard {
                        id,
                        archived: false,
                    };
                    submit_then(&bridge, state, command, |_| {});
                }
            };
            let reset_filter = move || {
                filter.set(
                    snapshot_signal
                        .with_untracked(|s| Filter::for_scope(s, state.selected_key().as_deref())),
                )
            };
            let body = dynamic(move || {
                let mut column = view().flex_1().min_w_0().min_h_0().gap_3();
                if has_children.get() {
                    column = column.child(child_decks_strip(children, open_deck));
                }
                let decks_shown = archived_scope.get() && !nothing_archived.get();
                if tiles_empty.get() && !decks_shown {
                    let new_card = editor_new.clone();
                    let review_study = review_study.clone();
                    return column
                        .child(workspace_empty(
                            snapshot_signal,
                            state,
                            filter,
                            new_count.get(),
                            reset_filter,
                            move || new_card.new_card(state),
                            move || review_study.start(Queue::New, None),
                        ))
                        .into_element();
                }
                if archived_scope.get() {
                    return column
                        .child(archived_view(
                            archived_decks,
                            archived_cards,
                            closed,
                            restore_deck.clone(),
                            restore_card.clone(),
                            filtered,
                            reset_filter,
                        ))
                        .into_element();
                }
                let new_card = editor_new.clone();
                let open = editor_open.clone();
                let delete = nav_delete.clone();
                let pin_bridge = archive_bridge.clone();
                let reverse_bridge = archive_bridge.clone();
                let notebook_open = editor_open.clone();
                let table_open = editor_open.clone();
                let notebook_nav = nav_delete.clone();
                let notebook_insert = insert_card.clone();
                let notebook_root = attachments_dir.clone();
                let grid_view = move || {
                    let (new_card, open, delete) = (new_card.clone(), open.clone(), delete.clone());
                    let (pin_bridge, reverse_bridge) = (pin_bridge.clone(), reverse_bridge.clone());
                    grid(
                        tiles,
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
                        move || new_card.new_card(state),
                        move || {
                            key_memo
                                .with(|k| filter.with(|f| offers_new_card(k.as_deref(), &f.query)))
                        },
                        move |id: Id| open.open(id),
                        move |id: Id| delete.trash_card(id),
                        move |card: Id, pinned: bool| {
                            let command = Command::SetPinned { card, pinned };
                            submit_then(&pin_bridge, state, command, |_| {});
                        },
                        move |card: Id, reverse: Option<bool>| {
                            let command = Command::SetCardReverse { card, reverse };
                            submit_then(&reverse_bridge, state, command, |_| {});
                        },
                    )
                    .into_element()
                };
                let notebook_view = move || {
                    let (open, nav, insert) = (
                        notebook_open.clone(),
                        notebook_nav.clone(),
                        notebook_insert.clone(),
                    );
                    notebook(
                        cards,
                        selection,
                        notebook_root.clone(),
                        move |id: Id| open.render_inline(id),
                        move |anchor: Id, below: bool| insert(anchor, below),
                        move |id: Id, up: bool| nav.shift(id, up),
                    )
                    .into_element()
                };
                let table_view = move || {
                    let open = table_open.clone();
                    table(cards, filter, selection, picked, move |id: Id| {
                        open.open(id)
                    })
                    .into_element()
                };
                column
                    .child(view_switch(view_memo, grid_view, notebook_view, table_view))
                    .into_element()
            });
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
                            snapshot_signal,
                            now,
                            new_available,
                            key_memo,
                            filter,
                            view_memo,
                            closed,
                            search_handle,
                            title_edit,
                            on_save.clone(),
                            on_header.clone(),
                        ))
                        .child(body)
                        .child(selection_bar(
                            picked_count,
                            all_pinned,
                            live_decks,
                            move |action| bar_nav.apply_bar(action),
                        )),
                )
                .into_element()
        }
    };

    let dashboard_view = {
        let dashboard_ctl = dashboard_ctl.clone();
        let study_ctl = study_ctl.clone();
        let editor_ctl = editor_ctl.clone();
        move || {
            let select_year = dashboard_ctl.clone();
            let study_ctl = study_ctl.clone();
            let editor_ctl = editor_ctl.clone();
            view()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(dashboard_ctl.render(closed, move |action| match action {
                    DashboardAction::ReviewDue => study_ctl.start(Queue::Due, None),
                    DashboardAction::StudyNew => study_ctl.start(Queue::New, None),
                    DashboardAction::NewCard => editor_ctl.new_card(state),
                    DashboardAction::ReviewDeck { id, queue } => study_ctl.start(queue, Some(id)),
                    DashboardAction::OpenDeck(id) => {
                        state.select(&format!("deck:{id}").into());
                        screen.set(Screen::Library);
                    }
                    DashboardAction::SelectYear(y) => select_year.select_year(y),
                }))
                .into_element()
        }
    };
    let editor_jump = editor_ctl.clone();
    // The card whose history `Reset history` is asking about.
    let reset_pending: Signal<Option<(Id, String)>> = signal(None);
    let reset_bridge = bridge.clone();
    let trash_cancel = record_dismissal;
    let screens_bridge = bridge.clone();
    let title_study = study_ctl.clone();
    let screens = dynamic(move || {
        match screen.get() {
            Screen::Dashboard => untracked(&dashboard_view),
            Screen::Study(session) => {
                let (cram, saved, bridge) =
                    (cram.clone(), study_ctl.clone(), screens_bridge.clone());
                let cramming =
                    study_ctl.session_deck().is_some() || can_cram(state.selected_key().as_deref());
                let editor = editor_ctl.clone();
                let on_action: Rc<dyn Fn(ReviewAction)> = Rc::new(move |action| match action {
                    ReviewAction::Edit(card) => {
                        editor.open(card);
                    }
                    ReviewAction::ResetHistory(card, key) => {
                        reset_pending.set(Some((card, key)));
                        reset_open.set(true);
                    }
                    ReviewAction::Cram => cram(),
                    ReviewAction::SaveView(name) => {
                        let Some(spec) = saved.last_cram() else {
                            return;
                        };
                        let command = Command::CreateView {
                            spec,
                            name: name.clone(),
                        };
                        // The sidebar may be hidden during a session, so a refusal is a toast.
                        let marker = saved.clone();
                        bridge.submit(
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
                });
                study_ctl
                    .render(session, on_action, cramming)
                    .into_element()
            }
            Screen::Trash => {
                let restore = screens_bridge.clone();
                let empty = screens_bridge.clone();
                let on_cancel_dialog = trash_cancel;
                view()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(crate::pages::trash::trash_with_dialog(
                        snapshot_signal,
                        trash_confirm_open,
                        on_cancel_dialog,
                        move |id: Id| restore.apply(Command::RestoreCard { id }),
                        move || empty.apply(Command::EmptyTrash),
                    ))
                    .into_element()
            }
            Screen::Editor(id) => match editor_ctl.presentation().get() {
                // The dashboard or library stays drawn under the dialog. The editor inside it is
                // its own dynamic, so what builds the editor again leaves the dialog's frame alone.
                EditorPresentation::Modal => {
                    let editor = editor_ctl.clone();
                    let dismiss = editor_ctl.clone();
                    let under = if untracked(|| state.selected_key()).as_deref() == Some("home") {
                        untracked(&dashboard_view)
                    } else {
                        untracked(&library_view)
                    };
                    view()
                        .flex_1()
                        .child(under)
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
                _ => {
                    let under_dashboard =
                        untracked(|| state.selected_key()).as_deref() == Some("home");
                    let dashboard_view = dashboard_view.clone();
                    let library_view = library_view.clone();
                    view()
                        .flex_1()
                        .items_center()
                        .child(
                            view()
                                .flex_1()
                                .w_full()
                                .max_w(tokens::reading_max_width)
                                .child(editor_ctl.render(id, move || {
                                    if under_dashboard {
                                        untracked(&dashboard_view)
                                    } else {
                                        untracked(&library_view)
                                    }
                                })),
                        )
                        .into_element()
                }
            },
            // Untracked: a read while building the library must not rebuild it, which would
            // drop its buttons before they first render and panic on a disposed prop.
            Screen::Library => untracked(&library_view),
        }
    });
    let work_pane = elevation::pane_edge(
        view()
            .test_id("work-pane")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .rounded(tokens::radius)
            .overflow_hidden()
            .bg(tokens::pane)
            .border_1()
            .border_color(tokens::pane_border)
            .child(screens),
    );
    let work_area = view()
        .test_id("work-area")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .relative()
        .pt(move || tokens::work_area_top_inset(sidebar_open.get(), bar()))
        .pl(move || tokens::work_area_left_inset(sidebar_open.get()))
        .pr(tokens::pane_inset)
        .pb(tokens::pane_inset)
        .child(work_pane)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(tokens::pane_inset)
                .window_drag(true),
        );

    {
        let study_ctl = title_study;
        let last_title: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        effect(move || {
            let current_screen = screen.get();
            let selected = state.selected_key();
            let session_deck = study_ctl.session_deck();
            let next = snapshot_signal.with(|snapshot| {
                window_title_for(&current_screen, snapshot, selected.as_deref(), session_deck)
            });
            let mut prev = last_title.borrow_mut();
            if prev.as_deref() == Some(next.as_str()) {
                return;
            }
            *prev = Some(next.clone());
            let mut attrs = nsh_core::desktop::WindowAttributes::default();
            attrs.title = Some(next);
            nsh_core::element::desktop::current_window().set(attrs);
        });
    }

    glass::apply_window_chrome(view().flex_1().flex_row())
        .child(sidebar_split(
            sidebar_open,
            sidebar_width,
            sidebar(state, act),
            work_area,
        ))
        .child(window_controls::window_chrome(
            sidebar_open,
            chrome_shown,
            chrome_hovered,
        ))
        .child(dialog::dialog_modal(
            settings_open,
            tokens::settings_modal_width(),
            tokens::settings_modal_min_height(),
            dismiss_overlay(settings_open),
            {
                let bridge = bridge.clone();
                let library = library.clone();
                let on_close = close_overlay(settings_open);
                let on_cancel: Rc<dyn Fn()> = Rc::new(dismiss_overlay(settings_open));
                move || {
                    let current_settings = snapshot_signal.with_untracked(|s| s.settings.clone());
                    let mut values = Values::from_settings(&current_settings);
                    values.theme = theme;
                    values.interface_style = interface_style;
                    values.auto_hide_window_controls = auto_hide_chrome;
                    let mut ctx = SettingsContext::new(library.clone());
                    ctx.decks.set(live_decks.get_untracked());
                    let ctx_decks = ctx.decks;
                    effect(move || {
                        let next = live_decks.get();
                        if ctx_decks.with_untracked(|current| *current != next) {
                            ctx_decks.set(next);
                        }
                    });
                    ctx.stopped = stopped;
                    ctx.slow = slow;
                    ctx.on_cancel = Some(Rc::clone(&on_cancel));
                    let bridge_setting = bridge.clone();
                    let bridge_transfer = bridge.clone();
                    let attachments = library.attachments.clone();
                    settings(
                        values,
                        ctx,
                        move |key, value| {
                            // `bind_theme` and `bind_interface_style` persist and apply those keys.
                            if !matches!(key, SettingKey::Theme | SettingKey::InterfaceStyle) {
                                bridge_setting.apply(Command::SetSetting { key, value });
                            }
                        },
                        move |action| match action {
                            TransferAction::ImportArchive => {
                                bridge_transfer.spawn_import(attachments.clone(), results)
                            }
                            TransferAction::ExportLibrary => bridge_transfer.spawn_export(results),
                            TransferAction::ImportCsv(deck) => {
                                bridge_transfer.spawn_deck_import(deck, false, results)
                            }
                            TransferAction::ExportCsv(deck) => {
                                let name = deck_name(&snapshot_signal, deck);
                                bridge_transfer.spawn_deck_export(deck, name, false, results);
                            }
                            TransferAction::ImportMarkdown(deck) => {
                                bridge_transfer.spawn_deck_import(deck, true, results)
                            }
                            TransferAction::ExportMarkdown(deck) => {
                                let name = deck_name(&snapshot_signal, deck);
                                bridge_transfer.spawn_deck_export(deck, name, true, results);
                            }
                        },
                        on_close,
                    )
                }
            },
        ))
        .child(dialog::dialog_guarded(
            palette_open,
            tokens::jump_to_max_width(),
            dismiss_overlay(palette_open),
            {
                let run = run.clone();
                let close_palette = close_overlay(palette_open);
                let cancel_palette = dismiss_overlay(palette_open);
                move || {
                    use crate::pages::keymap::{Jump, jump_items, jump_of, jump_to_page};
                    let run = run.clone();
                    let navigator = navigator.clone();
                    let editor_ctl = editor_jump.clone();
                    let dismiss = close_palette;
                    let cancel = cancel_palette;
                    let items = jump_items(&snapshot_signal.get_untracked(), Surface::Library);
                    jump_to_page(
                        items,
                        move |id: &SharedString| {
                            // Close first: a command may open a dialog of its own.
                            dismiss();
                            match jump_of(id) {
                                // Grid-only commands act on the library, so open it first
                                // without leaving Home or utility rows selected in the sidebar.
                                Some(Jump::Command(command))
                                    if !runs_on_dashboard(command)
                                        && !matches!(screen.get_untracked(), Screen::Library) =>
                                {
                                    let run = run.clone();
                                    navigator.leave_then(move || {
                                        if matches!(
                                            state.selected_key().as_deref(),
                                            None | Some("home" | "trash")
                                        ) {
                                            state.select(&"all".into());
                                        }
                                        screen.set(Screen::Library);
                                        run(command);
                                    });
                                }
                                Some(Jump::Command(command)) => run(command),
                                Some(Jump::Deck(deck)) => navigator.leave_then(move || {
                                    state.select(&format!("deck:{deck}").into());
                                    screen.set(Screen::Library);
                                }),
                                Some(Jump::Card(card)) => {
                                    let editor = editor_ctl.clone();
                                    navigator.leave_then(move || editor.open(card));
                                }
                                None => {}
                            }
                        },
                        cancel,
                    )
                }
            },
        ))
        .child(dialog::dialog_flush_dismissed(
            reset_open,
            dismiss_overlay(reset_open),
            {
                let close_reset = close_overlay(reset_open);
                move || {
                    let bridge = reset_bridge.clone();
                    let confirm_close = close_reset;
                    let cancel_close = close_reset;
                    view()
                        .child(dialog::confirm_body(
                            text("Reset this card's history?")
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(tokens::foreground),
                        ))
                        .child(dialog::dialog_footer(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(action(Variant::Default, "Cancel", cancel_close))
                                        .child(dialog::cancel_keycap()),
                                )
                                .child(action(Variant::Danger, "Reset", move || {
                                    confirm_close();
                                    let Some((card, key)) = reset_pending.get_untracked() else {
                                        return;
                                    };
                                    let command = Command::ResetHistory { card, key };
                                    bridge.submit(
                                        command,
                                        true,
                                        Some(Box::new(move |result| {
                                            if result.is_err() {
                                                results.push("The history was not reset.".into());
                                            }
                                        })),
                                    );
                                })),
                        ))
                }
            },
        ))
        .child(dialog::dialog_dismissed(
            panel_open,
            dismiss_overlay(panel_open),
            {
                let close_panel = close_overlay(panel_open);
                let cancel_panel = dismiss_overlay(panel_open);
                move || {
                    let dismiss = close_panel;
                    let cancel = cancel_panel;
                    crate::pages::keymap::panel(
                        Surface::Library,
                        crate::pages::keymap::Mode::Panel,
                        move |_: &SharedString| dismiss(),
                        cancel,
                    )
                }
            },
        ))
        .child(crate::ui::toast::toast_stack(&results))
}

fn deck_name(snapshot_signal: &Signal<Snapshot>, id: Id) -> String {
    snapshot_signal
        .with_untracked(|s| s.decks.iter().find(|d| d.id == id).map(|d| d.name.clone()))
        .unwrap_or_default()
}

/// The deck the sidebar has selected, if it is a deck.
fn deck_on_screen(state: Sidebar) -> Option<Id> {
    state.selected_key().as_deref().and_then(deck_of_key)
}

/// What the header's requests do: the sidebar's own handlers for what it shares, and the store for
/// the rest.
#[allow(clippy::too_many_arguments)]
fn header_actions(
    bridge: StoreBridge,
    state: Sidebar,
    snapshot_signal: Signal<Snapshot>,
    scope_view: Signal<ViewMode>,
    results: Toasts,
    act: impl Fn(&Action) + Clone + 'static,
    study: StudyController,
    editor: EditorController,
    cram: Rc<dyn Fn()>,
) -> impl Fn(HeaderAction) + Clone + 'static {
    move |action: HeaderAction| match action {
        HeaderAction::Navigate(key) => act(&Action::Select(key)),
        HeaderAction::Rename { id, name } if name.is_empty() => {
            tracing::debug!(deck = id, "empty deck title refused");
            state.refuse("A deck needs a name");
        }
        HeaderAction::Rename { id, name } => act(&Action::RenameDeck { id, name }),
        HeaderAction::Review(queue) => study.start(queue, deck_on_screen(state)),
        HeaderAction::Cram => cram(),
        HeaderAction::NewCard => editor.new_card(state),
        HeaderAction::SetView(view) => match deck_on_screen(state) {
            Some(deck) => {
                let command = Command::SetDeckView { deck, view };
                submit_then(&bridge, state, command, |_| {});
            }
            None => scope_view.set(view),
        },
        HeaderAction::NewSubDeck(id) => state.start_naming(Naming::Deck { parent: Some(id) }),
        HeaderAction::SetReverse { id, reverse } => {
            let command = Command::SetDeckReverse { deck: id, reverse };
            submit_then(&bridge, state, command, |_| {});
        }
        HeaderAction::Export { id, markdown } => {
            let name = deck_name(&snapshot_signal, id);
            bridge.spawn_deck_export(id, name, markdown, results);
        }
        HeaderAction::Archive(id) => act(&Action::ArchiveDeck(id)),
        HeaderAction::Delete(id) => act(&Action::DeleteDeck(id)),
    }
}

fn bind_theme(theme: Signal<Theme>, bridge: StoreBridge) {
    let stored_theme = Cell::new(theme.get_untracked());
    effect(move || {
        let chosen = theme.get();
        if chosen != stored_theme.get() {
            tracing::info!(?chosen, "theme changed");
            stored_theme.set(chosen);
            bridge.apply(Command::SetSetting {
                key: SettingKey::Theme,
                value: SettingValue::Theme(chosen),
            });
        }
        set_color_scheme(match chosen {
            Theme::System => Appearance::System,
            Theme::Light => Appearance::Light,
            Theme::Dark => Appearance::Dark,
        });
    });
}

fn bind_interface_style(style: Signal<InterfaceStyle>, bridge: StoreBridge) {
    let stored_style = Cell::new(style.get_untracked());
    effect(move || {
        let chosen = style.get();
        if chosen != stored_style.get() {
            tracing::info!(?chosen, "interface style changed");
            stored_style.set(chosen);
            bridge.apply(Command::SetSetting {
                key: SettingKey::InterfaceStyle,
                value: SettingValue::InterfaceStyle(chosen),
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn command_runner(
    nav: LibraryNav,
    editor: EditorController,
    study: StudyController,
    state: Sidebar,
    screen: Signal<Screen>,
    stopped: Signal<bool>,
    is_overlay_active: Rc<dyn Fn() -> bool>,
    selection: Signal<Option<Id>>,
    settings_open: Signal<bool>,
    palette_open: Signal<bool>,
    panel_open: Signal<bool>,
    sidebar_open: Signal<bool>,
    cram: Rc<dyn Fn()>,
    insert_card: Rc<dyn Fn(Id, bool)>,
) -> Rc<dyn Fn(Key)> {
    Rc::new(move |command: Key| {
        if is_overlay_active() {
            return;
        }
        let current = screen.get_untracked();
        let library_open = !stopped.get_untracked();
        let in_library = matches!(current, Screen::Library);
        let in_dashboard = matches!(current, Screen::Dashboard);
        let in_study = matches!(current, Screen::Study(_));
        let in_editor = matches!(current, Screen::Editor(_));
        tracing::debug!(command = command.name(), "keymap command");
        match command {
            Key::Settings => settings_open.set(true),
            Key::ShowPalette => palette_open.update(|open| *open = !*open),
            Key::ShowShortcuts => panel_open.update(|open| *open = !*open),
            Key::ToggleSidebar => sidebar_open.update(|open| *open = !*open),
            Key::StartDueSession if library_open && (in_library || in_dashboard) => {
                study.start(Queue::Due, deck_on_screen(state));
            }
            Key::StartNewSession if library_open && (in_library || in_dashboard) => {
                study.start(Queue::New, deck_on_screen(state));
            }
            Key::NewCard if library_open && (in_library || in_dashboard) => {
                editor.new_card(state);
            }
            Key::CramSession if library_open && in_library => cram(),
            Key::DeleteCard if library_open && in_library => nav.delete_card(),
            Key::EditCard if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    editor.open(id);
                }
            }
            Key::AddCardBelow | Key::AddCardAbove if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    insert_card(id, command == Key::AddCardBelow);
                }
            }
            Key::MoveCardUp | Key::MoveCardDown if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    nav.shift(id, command == Key::MoveCardUp);
                }
            }
            Key::FocusSearch if library_open && in_library => nav.focus_search(),
            Key::SelectionNext if library_open && in_library => nav.step(1),
            Key::SelectionPrevious if library_open && in_library => nav.step(-1),
            Key::SelectionFirst if library_open && in_library => nav.select_end(true),
            Key::SelectionLast if library_open && in_library => nav.select_end(false),
            Key::Save if library_open => editor.save_active(),
            Key::ToggleHistory if in_editor => editor.toggle_info(),
            Key::Reveal if in_study => study.reveal(),
            Key::GradeRemembered if in_study => study.grade_active(Grade::Remembered),
            Key::GradeForgot if in_study => study.grade_active(Grade::Forgot),
            Key::Forward if in_study => study.forward(),
            Key::Back if in_study => study.backward(),
            Key::Shuffle if in_study => study.shuffle(),
            Key::Leave if in_study => study.leave(),
            Key::Leave if in_editor => editor.dismiss(),
            _ => {}
        }
    })
}

fn runs_on_dashboard(command: Key) -> bool {
    matches!(
        command,
        Key::ShowPalette
            | Key::ShowShortcuts
            | Key::Settings
            | Key::ToggleSidebar
            | Key::StartDueSession
            | Key::StartNewSession
            | Key::NewCard
    )
}

fn bind_library_keys(screen: Signal<Screen>, run: Rc<dyn Fn(Key)>, blocked: Rc<dyn Fn() -> bool>) {
    for binding in bindings_of(Surface::Library) {
        let stroke = crate::pages::keymap::keystroke_of_chord(binding.chord);
        let run = run.clone();
        let blocked = Rc::clone(&blocked);
        let command = binding.command;
        let is_global_mod_settings = command == Key::Settings && binding.chord.mods_of().cmd;
        on_key(&stroke, move |_| {
            if blocked() {
                return;
            }
            let current = screen.get();
            let allowed = matches!(command, Key::ToggleSidebar | Key::ShowPalette)
                || is_global_mod_settings
                || matches!(current, Screen::Library)
                || (matches!(current, Screen::Dashboard) && runs_on_dashboard(command));
            if allowed {
                run(command);
            }
        });
    }
}

/// Deletes `id` when it is empty, then selects what `selection_after_deck_delete` names; says why
/// when it is not empty.
fn delete_deck(
    bridge: &StoreBridge,
    state: Sidebar,
    navigator: Navigator,
    snapshot: &Snapshot,
    id: Id,
) {
    if let Some(reason) = deck_contents(snapshot, id).blocker_reason() {
        state.refuse(format!("Has {reason}"));
        return;
    }
    let next = key_of_selection(selection_after_deck_delete(snapshot, id));
    let ticket = navigator.ticket();
    submit_then(bridge, state, Command::DeleteDeck { id }, move |_| {
        tracing::info!(deck = id, "deck deleted");
        let next = SharedString::from(next);
        // The deleted deck cannot stay the row in force, whatever the answer to the question.
        if deck_on_screen(state) == Some(id) {
            state.select(&next);
        }
        if !navigator.is_current(&ticket) {
            return;
        }
        let screen = navigator.screen();
        navigator.leave_then(move || {
            state.select(&next);
            screen.set(Screen::Library);
        });
    });
}

/// The workspace body for the deck's view.
pub(crate) fn view_switch(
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

/// Submits `command`; `done` hears its outcome, and a refusal is stated in the sidebar.
fn submit_then(
    bridge: &StoreBridge,
    state: Sidebar,
    command: Command,
    done: impl FnOnce(Outcome) + 'static,
) {
    bridge.submit(
        command,
        true,
        Some(Box::new(move |result| match result {
            Ok(outcome) => done(outcome),
            Err(error) => state.refuse(crate::logging::describe(&error)),
        })),
    );
}

/// Whether `deck` is `ancestor` or sits anywhere under it.
fn within(snapshot: &Snapshot, mut deck: Id, ancestor: Id) -> bool {
    loop {
        if deck == ancestor {
            return true;
        }
        match snapshot
            .decks
            .iter()
            .find(|d| d.id == deck)
            .and_then(|d| d.parent)
        {
            Some(parent) => deck = parent,
            None => return false,
        }
    }
}

/// What the sidebar's actions do: rows choose a screen, the rest write through the store.
#[allow(clippy::too_many_arguments)]
fn sidebar_actions(
    bridge: StoreBridge,
    state: Sidebar,
    navigator: Navigator,
    snapshot_signal: Signal<Snapshot>,
    filter: Signal<Filter>,
    settings_open: Signal<bool>,
    palette_open: Signal<bool>,
) -> impl Fn(&Action) + Clone + 'static {
    let screen = navigator.screen();
    move |action: &Action| {
        let snapshot = snapshot_signal.get_untracked();
        let navigator = navigator.clone();
        match action {
            Action::Select(key) if key.as_ref() == "settings" => {
                tracing::debug!("opening settings modal");
                settings_open.set(true);
            }
            Action::Select(key) => {
                tracing::debug!(key = %key, "sidebar selected");
                let key = key.clone();
                navigator.leave_then(move || {
                    state.select(&key);
                    screen.set(screen_for(&key));
                });
            }
            Action::OpenJumpTo => palette_open.set(true),
            Action::CreateDeck { parent, name } => {
                tracing::info!(name, "creating deck");
                let parent = *parent;
                let command = Command::CreateDeck {
                    parent,
                    name: name.to_owned(),
                };
                let ticket = navigator.ticket();
                submit_then(&bridge, state, command, move |outcome| {
                    let Outcome::Deck(id) = outcome else { return };
                    // The new row sits under an open parent, not a folded one.
                    if let Some(parent) = parent {
                        let mut open = state.expanded(Group::Decks);
                        open.push(format!("deck:{parent}").into());
                        state.set_expanded(Group::Decks, &open);
                    }
                    if !navigator.is_current(&ticket) {
                        return;
                    }
                    navigator.leave_then(move || {
                        state.select(&format!("deck:{id}").into());
                        screen.set(Screen::Library);
                    });
                });
            }
            Action::RenameDeck { id, name } => {
                let command = Command::RenameDeck {
                    id: *id,
                    name: name.to_owned(),
                };
                submit_then(&bridge, state, command, |_| {});
            }
            Action::ArchiveDeck(id) => {
                let id = *id;
                let selected = state.selected_key().as_deref().and_then(deck_of_key);
                let leaving = selected.is_some_and(|deck| within(&snapshot, deck, id));
                let next = key_of_selection(selection_after_deck_delete(&snapshot, id));
                let command = Command::ArchiveDeck { id, archived: true };
                submit_then(&bridge, state, command, move |_| {
                    if leaving {
                        state.select(&next.into());
                    }
                });
            }
            Action::DeleteDeck(id) => delete_deck(&bridge, state, navigator, &snapshot, *id),
            Action::CreateView(name) => {
                let key = state.selected_key();
                let spec =
                    filter.with_untracked(|f| spec_for_new_view(&snapshot, key.as_deref(), f));
                let command = Command::CreateView {
                    spec,
                    name: name.to_owned(),
                };
                let ticket = navigator.ticket();
                submit_then(&bridge, state, command, move |outcome| {
                    if let Outcome::View(id) = outcome
                        && navigator.is_current(&ticket)
                    {
                        navigator.leave_then(move || {
                            state.select(&format!("view:{id}").into());
                            screen.set(Screen::Library);
                        });
                    }
                });
            }
            Action::RenameView { id, name } => {
                let command = Command::RenameView {
                    id: *id,
                    name: name.to_owned(),
                };
                submit_then(&bridge, state, command, |_| {});
            }
            Action::DeleteView(id) => {
                let id = *id;
                let selected = state.selected_key().as_deref().and_then(view_of_key) == Some(id);
                submit_then(&bridge, state, Command::DeleteView { id }, move |_| {
                    if selected {
                        state.select(&"all".into());
                    }
                });
            }
        }
    }
}

/// The app's root: its one window. Since nsh 0.7 the host window never shows, so the app declares
/// the window it lives in; the hidden title bar it had in `nsh.json` is set here.
#[component]
pub fn App() -> impl IntoElement {
    crate::ui::tokens::install();
    // Resolve the local study-day offset on the main thread before spawning the store worker.
    let _ = crate::day_offset::local_offset_ms();
    // The data folder is the engine's, so it is read here, inside the mount, and the log lands in
    // it before anything else can fail.
    if let Ok(root) = crate::paths::data_root() {
        match crate::logging::install(
            &crate::paths::logs_root(&root),
            crate::logging::filter_from_env(),
        ) {
            Ok(path) => tracing::info!(path = %path.display(), "typr starts"),
            Err(error) => tracing::error!(%error, "the log could not be installed"),
        }
    }
    // Fields are set one by one: both structs are `#[non_exhaustive]`.
    let mut attributes = nsh_core::desktop::WindowAttributes::default();
    attributes.title_bar = Some(window_controls::title_bar(true));
    attributes.min_size = Some(Some(tokens::min_window_size()));
    #[cfg(target_os = "macos")]
    {
        attributes.transparent = Some(true);
    }
    nsh_core::element::desktop::window()
        .id("main")
        .title("typr")
        .default_size(tokens::window_size())
        .restore_bounds(true)
        .attributes(attributes)
        .content(library_shell)
}

/// The real library when it opens, and an empty, closed one when it does not, so the sidebar says
/// so rather than hiding it.
fn library_shell() -> AnyElement {
    match crate::paths::open_from_environment() {
        Ok(db) => {
            let library = LibraryInfo::of(&db);
            let wake = Arc::new(WakeSignal::new());
            match Handle::spawn(db, Box::new(SystemClock), wake.waker()) {
                Ok(handle) => {
                    let snapshot = (*handle.snapshot()).clone();
                    shell_over(Some((Rc::new(handle), wake)), snapshot, true, library, None)
                        .into_element()
                }
                Err(error) => {
                    let why = crate::logging::describe(&error);
                    tracing::error!(error = %why, "store worker failed to start");
                    shell_over(None, Snapshot::default(), false, library, Some(why.into()))
                        .into_element()
                }
            }
        }
        Err(error) => {
            let why = crate::logging::describe(&error);
            tracing::error!(error = %why, "library did not open");
            shell_over(
                None,
                Snapshot::default(),
                false,
                LibraryInfo::default(),
                Some(why.into()),
            )
            .into_element()
        }
    }
}

/// Whether the scope under sidebar `key` can be crammed: an inbox has no view spec to run.
fn can_cram(key: Option<&str>) -> bool {
    !key.is_some_and(|k| k.starts_with("inbox"))
}

/// Computes the OS window title matching the active screen and scope.
fn window_title_for(
    screen: &Screen,
    snapshot: &Snapshot,
    selected_key: Option<&str>,
    session_deck: Option<Id>,
) -> String {
    match screen {
        Screen::Dashboard => "Home".to_owned(),
        Screen::Trash => "Trash".to_owned(),
        Screen::Study(session) => {
            if session
                .try_borrow()
                .is_ok_and(|s| s.mode() == typr_core::session::Mode::Cram)
            {
                return "Cram".to_owned();
            }
            let deck_key = session_deck.map(|id| format!("deck:{id}"));
            let key = deck_key
                .as_deref()
                .or_else(|| selected_key.filter(|k| *k != "home"));
            let title = title_of(snapshot, key);
            match key {
                Some(k) if deck_of_key(k).is_some() && !title.is_empty() => {
                    format!("Reviewing {title}")
                }
                Some(_) if !title.is_empty() => title,
                _ => "Review".to_owned(),
            }
        }
        Screen::Editor(id) => snapshot
            .cards
            .iter()
            .find(|card| card.id == *id)
            .map(|card| card.preview.trim().to_owned())
            .filter(|preview| !preview.is_empty())
            .unwrap_or_else(|| "Edit card".to_owned()),
        Screen::Library => {
            let title = title_of(snapshot, selected_key);
            if title.is_empty() {
                "typr".to_owned()
            } else {
                title
            }
        }
    }
}
