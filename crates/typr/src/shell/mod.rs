//! The NSH app's root and its shell: the sidebar beside the work area. Pages and screens join the
//! shell as they are ported.
//!
//! The sidebar's Settings row opens the settings screen in the work area; Escape returns to the
//! library. Anything else keeps the work area empty until its screen is wired.

mod editor;
mod navigation;
mod screen;
mod store_bridge;
mod study;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use crate::keymap::{Command as Key, Surface, bindings_of};
use nsh_core::prelude::*;
use typr_core::library::{Inbox, Selection as LibrarySelection};
use typr_core::library::{deck_contents, selection_after_deck_delete};
use typr_core::model::{Id, SettingKey, SettingValue, Snapshot, Theme, ViewMode};
use typr_core::session::Queue;
use typr_core::store::{Command, Handle, Outcome, Store};
use typr_core::time::{Clock, SystemClock};

use crate::components::sidebar::{
    Action, Group, Sidebar, deck_of_key, due_counts, items_from, key_of_selection, search_chord,
    selection_of_key, sidebar, view_of_key,
};
use crate::pages::diagnostics::{SlowCommand, diagnostics};
use crate::pages::grid::{grid, tile_of};
use crate::pages::library::{
    Filter, empty_message, offers_new_card, spec_for_new_view, view_of, workspace_cards,
};
use crate::pages::settings::{LibraryInfo, Values, settings};
use crate::ui::{
    button::{Variant, icon_button},
    dialog,
    input::{Input, InputValueChange, input},
    resizable::sidebar_split,
    toast::Toasts,
    tokens,
};
use nsh_icon_lucide::Lucide;

pub use store_bridge::{WakeSignal, export_to, import_from};
pub use study::wake_session;

use self::editor::EditorController;
use self::navigation::LibraryNav;
use self::screen::{Screen, screen_for};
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
    let screen = signal(Screen::Library);
    let stopped = signal(!library_open);
    let slow = signal(Vec::<SlowCommand>::new());
    let results = Toasts::new();

    // Keep ownership of the worker handle and wake guard inside the reactive owner so unmounting
    // the shell closes the wake loop and joins the store worker thread.
    let (bridge, owner) = StoreBridge::new(store, snapshot_signal, stopped, slow, results);
    let _owner = stored(owner);

    let now = SystemClock.now_ms();
    let due = due_counts(&snapshot_signal.get_untracked(), now);
    let state = Sidebar::new(
        items_from(&snapshot_signal.get_untracked(), &due, now),
        library_open,
    );
    effect(move || {
        let snapshot = snapshot_signal.get();
        let now = SystemClock.now_ms();
        state.refresh(items_from(&snapshot, &due_counts(&snapshot, now), now));
    });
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
    effect(move || {
        let key = state.selected_key();
        filter.set(snapshot_signal.with_untracked(|s| Filter::for_scope(s, key.as_deref())));
    });
    let search_handle = component_ref::<Input>();
    let selection = signal(None::<Id>);

    let nav = LibraryNav::new(
        snapshot_signal,
        state,
        filter,
        scope_view,
        selection,
        screen,
        search_handle,
        bridge.clone(),
    );
    let editor_ctl = EditorController::new(
        bridge.clone(),
        snapshot_signal,
        screen,
        library.attachments.clone(),
    );
    let study_ctl = StudyController::new(bridge.clone(), snapshot_signal, screen, state);

    let tiles = computed(move || {
        let snapshot = snapshot_signal.get();
        let now = SystemClock.now_ms();
        let key = state.selected_key();
        let view = view_of(&snapshot, key.as_deref(), scope_view.get());
        workspace_cards(&snapshot, key.as_deref(), &filter.get(), view, now)
            .iter()
            .map(|card| tile_of(card, now))
            .collect::<Vec<_>>()
    });

    // The appearance the window follows is the library's `theme`, not `nsh.json`'s. One effect
    // stores a change and then applies it, so the setting is in the library before the frame that
    // draws it; at mount it only applies, which puts the stored theme on the first frame.
    let theme = signal(snapshot_signal.with(|s| s.settings.theme));
    bind_theme(theme, bridge.clone());

    let export = {
        let bridge = bridge.clone();
        move || bridge.spawn_export(results)
    };
    let import = {
        let bridge = bridge.clone();
        let attachments = library.attachments.clone();
        move || bridge.spawn_import(attachments.clone(), results)
    };

    // The command list: one element for the palette and the shortcut panel. Each opens on its
    // chord and closes on the same chord or Escape.
    let palette_open = signal(false);
    let panel_open = signal(false);
    let close = Rc::new(move || {
        palette_open.set(false);
        panel_open.set(false);
    });

    let sidebar_open = signal(true);
    let sidebar_width = signal(tokens::sidebar_width());

    let run = command_runner(
        nav.clone(),
        editor_ctl.clone(),
        study_ctl.clone(),
        state,
        selection,
        screen,
        palette_open,
        panel_open,
        sidebar_open,
    );
    bind_library_keys(screen, run.clone());

    let act = sidebar_actions(
        bridge.clone(),
        state,
        screen,
        snapshot_signal,
        filter,
        palette_open,
        sidebar_open,
    );

    // The field names its chord: no sidebar row carries it any more.
    let search_placeholder = match search_chord() {
        chord if chord.is_empty() => "Search cards".to_owned(),
        chord => format!("Search cards  {chord}"),
    };
    // Memos, so a snapshot that leaves a count alone does not rebuild its button.
    let queued_in = move |key: &'static str| {
        computed(move || {
            snapshot_signal.with(|s| {
                typr_core::library::cards_in(s, selection_of_key(Some(key)), SystemClock.now_ms())
                    .len()
            })
        })
    };
    let due_n = queued_in("inbox:due");
    // The new queue admits no more cards than the daily cap.
    // shortcut: cards already learned today are not subtracted (the snapshot has no such count),
    // so a spent cap above zero still enables the button; move a learned-today count into Snapshot.
    let new_n = computed(move || {
        snapshot_signal.with(|s| {
            typr_core::library::cards_in(
                s,
                LibrarySelection::Inbox(Inbox::New),
                SystemClock.now_ms(),
            )
            .len()
            .min(s.settings.new_per_day as usize)
        })
    });
    let library_view = {
        let editor_new = editor_ctl.clone();
        let editor_open = editor_ctl.clone();
        let study_ctl = study_ctl.clone();
        let nav_delete = nav.clone();
        let deck_bridge = bridge.clone();
        let archive_bridge = bridge.clone();
        move || {
            let editor_new = editor_new.clone();
            let editor_open = editor_open.clone();
            let nav_delete = nav_delete.clone();
            let deck_bridge = deck_bridge.clone();
            let archive_bridge = archive_bridge.clone();
            let review = |label: &'static str, count: Memo<usize>, queue: Queue| {
                let study = study_ctl.clone();
                dynamic(move || {
                    let study = study.clone();
                    let n = count.get();
                    crate::ui::button::button()
                        .label(format!("{label} {n}"))
                        .disabled(n == 0)
                        .on_press(move || study.start(queue))
                        .into_element()
                })
            };
            let deck_delete = dynamic(move || {
                let selected = state.selected_key();
                let snapshot = snapshot_signal.get();
                let Some(deck_id) = selected
                    .as_deref()
                    .and_then(crate::components::sidebar::deck_of_key)
                else {
                    return view().into_element();
                };
                if !snapshot.decks.iter().any(|deck| deck.id == deck_id) {
                    return view().into_element();
                }
                let reason = deck_contents(&snapshot, deck_id).blocker_reason();
                let closed = stopped.get();
                if let Some(reason) = reason {
                    return view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(format!("Has {reason}"))
                                .text_xs()
                                .text_color(tokens::muted_foreground),
                        )
                        .child(
                            crate::ui::button::button()
                                .variant(crate::ui::button::Variant::Ghost)
                                .label("Delete deck")
                                .disabled(|| true)
                                .on_press(|| {}),
                        )
                        .into_element();
                }
                let bridge = deck_bridge.clone();
                crate::ui::button::button()
                    .variant(crate::ui::button::Variant::Ghost)
                    .label("Delete deck")
                    .disabled(move || closed)
                    .on_press(move || {
                        delete_deck(
                            &bridge,
                            state,
                            screen,
                            &snapshot_signal.get_untracked(),
                            deck_id,
                        )
                    })
                    .into_element()
            });
            let archived = dynamic(move || {
                if state.selected_key().as_deref() != Some("archived") {
                    return view().into_element();
                }
                let closed = stopped.get();
                let decks: Vec<(Id, String)> = snapshot_signal.with(|s| {
                    s.decks
                        .iter()
                        .filter(|d| d.archived)
                        .map(|d| (d.id, d.name.clone()))
                        .collect()
                });
                let mut list = view().gap_2();
                for (id, name) in decks {
                    let bridge = archive_bridge.clone();
                    list = list.child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(text(name))
                            .child(
                                crate::ui::button::button()
                                    .variant(crate::ui::button::Variant::Ghost)
                                    .label("Restore")
                                    .disabled(move || closed)
                                    .on_press(move || {
                                        let command = Command::ArchiveDeck {
                                            id,
                                            archived: false,
                                        };
                                        submit_then(&bridge, state, command, |_| {});
                                    }),
                            ),
                    );
                }
                list.into_element()
            });
            let key = move || state.selected_key();
            view()
                .flex_1()
                .p_4()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .gap_2()
                                .child(review("Review due", due_n, Queue::Due))
                                .child(review("Review new", new_n, Queue::New)),
                        )
                        .child(deck_delete),
                )
                .child(archived)
                .child(
                    input()
                        .component_ref(&search_handle)
                        .placeholder(search_placeholder.clone())
                        .value(move || Some(SharedString::from(filter.with(|f| f.query.clone()))))
                        .on_value_change(move |ev: &InputValueChange| {
                            filter.update(|f| f.query = ev.value.to_string())
                        }),
                )
                .child(grid(
                    tiles,
                    selection,
                    move || filter.with(|f| empty_message(key().as_deref(), &f.query)),
                    move || filter.with(|f| offers_new_card(key().as_deref(), &f.query)),
                    move || editor_new.new_card(state),
                    move |id: Id| editor_open.open(id),
                    move |id: Id| nav_delete.trash_card(id),
                ))
                .into_element()
        }
    };

    let editor_jump = editor_ctl.clone();
    let screens = dynamic(move || {
        match screen.get() {
            Screen::Study(session) => study_ctl.render(session).into_element(),
            Screen::Settings => {
                let cap = snapshot_signal.get_untracked().settings.new_per_day;
                let mut values = Values::new(cap);
                values.theme = theme;
                let bridge = bridge.clone();
                settings(
                    values,
                    library.clone(),
                    move |cap| {
                        bridge.apply(Command::SetSetting {
                            key: SettingKey::NewPerDay,
                            value: SettingValue::Number(cap),
                        });
                    },
                    import.clone(),
                    export.clone(),
                    move || screen.set(Screen::Diagnostics),
                )
                .into_element()
            }
            Screen::Trash => {
                let restore = bridge.clone();
                let empty = bridge.clone();
                crate::pages::trash::trash(
                    snapshot_signal,
                    move |id: Id| restore.apply(Command::RestoreCard { id }),
                    move || empty.apply(Command::EmptyTrash),
                )
                .into_element()
            }
            Screen::Diagnostics => {
                diagnostics(stopped, slow.get(), results, import.clone(), export.clone())
                    .into_element()
            }
            Screen::Editor(id) => {
                let library_view = library_view.clone();
                editor_ctl.render(id, move || untracked(&library_view))
            }
            // Untracked: a read while building the library must not rebuild it, which would
            // drop its buttons before they first render and panic on a disposed prop.
            Screen::Library => untracked(&library_view),
        }
    });
    let work_area = view().flex_1().child(screens);

    // The system title bar is hidden (`App`'s window): the shell starts below the window buttons, and a
    // strip over that space moves the window.
    let bar = move || nsh_core::element::desktop::title_bar().top;
    view()
        .flex_1()
        .flex_row()
        .pt(bar)
        .bg(tokens::background)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(bar)
                .window_drag(true),
        )
        .child(sidebar_split(
            sidebar_open,
            sidebar_width,
            sidebar(state, act),
            work_area,
        ))
        .child(dynamic(move || {
            // Hidden, the column leaves one way back: in the title bar, right of the window buttons
            // and after the drag strip, so it paints above it and stays pressable.
            (!sidebar_open.get()).then(|| {
                view()
                    .absolute()
                    .top_0()
                    .left(tokens::traffic_light_inset())
                    .h(bar)
                    .flex_row()
                    .items_center()
                    .child(
                        icon_button()
                            .icon(Lucide::PanelLeftOpen)
                            .accessible("Show sidebar")
                            .test_id("faux-unhide-sidebar")
                            .variant(Variant::Ghost)
                            .on_press(move || sidebar_open.set(true)),
                    )
            })
        }))
        .child(dialog::dialog_flush(
            palette_open,
            tokens::jump_to_max_width(),
            {
                let run = run.clone();
                let close = close.clone();
                move || {
                    use crate::pages::keymap::{Jump, jump_items, jump_of, jump_to_page};
                    let run = run.clone();
                    let editor_ctl = editor_jump.clone();
                    let dismiss = close.clone();
                    let cancel = close.clone();
                    let items = jump_items(&snapshot_signal.get_untracked(), Surface::Library);
                    jump_to_page(
                        items,
                        move |id: &SharedString| {
                            // Close first: a command may open a dialog of its own.
                            dismiss();
                            match jump_of(id) {
                                Some(Jump::Command(command)) => {
                                    // Library commands act on the library, so show it first.
                                    if !matches!(screen.get_untracked(), Screen::Library) {
                                        screen.set(Screen::Library);
                                    }
                                    run(command)
                                }
                                Some(Jump::Deck(deck)) => {
                                    state.select(&format!("deck:{deck}").into());
                                    screen.set(Screen::Library);
                                }
                                Some(Jump::Card(card)) => editor_ctl.open(card),
                                None => {}
                            }
                        },
                        move || cancel(),
                    )
                }
            },
        ))
        .child(dialog::dialog(panel_open, {
            let close = close.clone();
            move || {
                let dismiss = close.clone();
                let cancel = close.clone();
                crate::pages::keymap::panel(
                    Surface::Library,
                    crate::pages::keymap::Mode::Panel,
                    move |_: &SharedString| dismiss(),
                    move || cancel(),
                )
            }
        }))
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

#[allow(clippy::too_many_arguments)]
fn command_runner(
    nav: LibraryNav,
    editor: EditorController,
    study: StudyController,
    state: Sidebar,
    selection: Signal<Option<Id>>,
    screen: Signal<Screen>,
    palette_open: Signal<bool>,
    panel_open: Signal<bool>,
    sidebar_open: Signal<bool>,
) -> Rc<dyn Fn(Key)> {
    Rc::new(move |command: Key| {
        tracing::debug!(command = command.name(), "keymap command");
        match command {
            Key::StartDueSession => study.start(Queue::Due),
            Key::StartNewSession => study.start(Queue::New),
            Key::NewCard => editor.new_card(state),
            Key::DeleteCard => nav.delete_card(),
            Key::EditCard => {
                if let Some(id) = selection.get_untracked() {
                    editor.open(id);
                }
            }
            Key::FocusSearch => nav.focus_search(),
            Key::SelectionNext => nav.step(1),
            Key::SelectionPrevious => nav.step(-1),
            Key::SelectionFirst => nav.select_end(true),
            Key::SelectionLast => nav.select_end(false),
            Key::Settings => {
                state.select(&"settings".into());
                screen.set(Screen::Settings);
            }
            Key::ShowPalette => palette_open.update(|open| *open = !*open),
            Key::ShowShortcuts => panel_open.update(|open| *open = !*open),
            Key::ToggleSidebar => sidebar_open.update(|open| *open = !*open),
            _ => {}
        }
    })
}

fn bind_library_keys(screen: Signal<Screen>, run: Rc<dyn Fn(Key)>) {
    for binding in bindings_of(Surface::Library) {
        let stroke = crate::pages::keymap::keystroke_of_chord(binding.chord);
        let run = run.clone();
        let command = binding.command;
        on_key(&stroke, move |_| {
            // The sidebar's toggle is the shell's, so it answers on every screen.
            if command == Key::ToggleSidebar || matches!(screen.get(), Screen::Library) {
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
    screen: Signal<Screen>,
    snapshot: &Snapshot,
    id: Id,
) {
    if let Some(reason) = deck_contents(snapshot, id).blocker_reason() {
        state.refuse(format!("Has {reason}"));
        return;
    }
    let next = key_of_selection(selection_after_deck_delete(snapshot, id));
    submit_then(bridge, state, Command::DeleteDeck { id }, move |_| {
        tracing::info!(deck = id, "deck deleted");
        state.select(&next.into());
        screen.set(Screen::Library);
    });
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
fn sidebar_actions(
    bridge: StoreBridge,
    state: Sidebar,
    screen: Signal<Screen>,
    snapshot_signal: Signal<Snapshot>,
    filter: Signal<Filter>,
    palette_open: Signal<bool>,
    sidebar_open: Signal<bool>,
) -> impl Fn(&Action) + Clone + 'static {
    move |action: &Action| {
        let snapshot = snapshot_signal.get_untracked();
        match action {
            Action::Select(key) => {
                tracing::debug!(key = %key, "sidebar selected");
                state.select(key);
                screen.set(screen_for(key));
            }
            Action::OpenJumpTo => palette_open.set(true),
            Action::Collapse => sidebar_open.set(false),
            Action::CreateDeck { parent, name } => {
                tracing::info!(name, "creating deck");
                let parent = *parent;
                let command = Command::CreateDeck {
                    parent,
                    name: name.to_owned(),
                };
                submit_then(&bridge, state, command, move |outcome| {
                    let Outcome::Deck(id) = outcome else { return };
                    // The new row sits under an open parent, not a folded one.
                    if let Some(parent) = parent {
                        let mut open = state.expanded(Group::Decks);
                        open.push(format!("deck:{parent}").into());
                        state.set_expanded(Group::Decks, &open);
                    }
                    state.select(&format!("deck:{id}").into());
                    screen.set(Screen::Library);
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
            Action::DeleteDeck(id) => delete_deck(&bridge, state, screen, &snapshot, *id),
            Action::CreateView(name) => {
                let key = state.selected_key();
                let spec = spec_for_new_view(
                    &snapshot,
                    key.as_deref(),
                    &filter.with_untracked(|f| f.query.clone()),
                );
                let command = Command::CreateView {
                    spec,
                    name: name.to_owned(),
                };
                submit_then(&bridge, state, command, move |outcome| {
                    if let Outcome::View(id) = outcome {
                        state.select(&format!("view:{id}").into());
                        screen.set(Screen::Library);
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
    let mut bar = nsh_core::desktop::TitleBarOptions::default();
    bar.style = nsh_core::desktop::TitleBarStyle::Hidden;
    bar.height = Some(tokens::title_bar_height());
    let mut attributes = nsh_core::desktop::WindowAttributes::default();
    attributes.title_bar = Some(bar);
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
