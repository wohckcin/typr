//! The NSH app's root and its shell: the sidebar beside the work area.
//!
//! Home opens the Dashboard (`Screen::Dashboard`); Trash opens its own screen, Settings opens as
//! a floating modal overlay, other sidebar selections open the library, and Escape returns to Home.

mod dashboard;
mod dialogs;
mod editor;
pub mod menu;
mod navigation;
mod navigator;
mod palette;
mod screen;
mod screens;
mod store_bridge;
mod study;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use crate::keymap::{Command as Key, Surface, bindings_of};
use nsh_core::prelude::*;
use typr_core::library::{deck_contents, due_counts, selection_after_deck_delete};
use typr_core::model::{
    Grade, Id, InterfaceStyle, SettingKey, SettingValue, Snapshot, Sort, Theme,
};
use typr_core::session::Queue;
use typr_core::store::{Command, Handle, Outcome, Store};
use typr_core::time::{Clock, SystemClock, study_day};

use crate::components::deck_header::HeaderAction;
use crate::components::sidebar::{Action, Group, Naming, Sidebar, items_from, sidebar};
use crate::pages::diagnostics::SlowCommand;
use crate::pages::library::{spec_for_new_view, view_of, workspace_spec};
use crate::pages::settings::LibraryInfo;
use crate::scope::filter::Filter;
use crate::scope::key::{deck_of_key, key_of_selection, view_of_key};
use crate::scope::title_of;
use crate::ui::{
    elevation, glass, resizable::sidebar_split, toast::Toasts, tokens, window_controls,
};

pub use store_bridge::{WakeSignal, export_to, import_from};
pub use study::wake_session;

use self::dashboard::DashboardController;
use self::dialogs::{Overlays, reset_dialog, settings_dialog, shortcuts_dialog};
use self::editor::EditorController;
use self::navigation::{LibraryNav, Workspace};
use self::navigator::Navigator;
use self::palette::palette;
use self::screen::{Screen, screen_for, screen_for_key};
use self::screens::{Listing, screens};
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

    let workspace = Workspace::new(snapshot_signal, state);
    let overlays = Overlays::new();
    let is_overlay_active = overlays.blocker();

    let editor_ctl = EditorController::new(
        bridge.clone(),
        snapshot_signal,
        screen,
        state,
        library.attachments.clone(),
        overlays,
    );
    let navigator = editor_ctl.navigator();
    let nav = LibraryNav::new(
        workspace,
        navigator.clone(),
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
    let study_ctl = StudyController::new(
        bridge.clone(),
        snapshot_signal,
        navigator.clone(),
        state,
        library.attachments.clone(),
        sidebar_open,
        overlays.settings,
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

    // The appearance the window follows is the library's `theme`, not `nsh.json`'s. One effect
    // stores a change and then applies it, so the setting is in the library before the frame that
    // draws it; at mount it only applies, which puts the stored theme on the first frame.
    let live = LiveSettings::new(snapshot_signal, &bridge);
    // The window chrome shows while the pointer is on it, and otherwise only beside the open
    // sidebar with auto-hide off; the system's traffic lights follow it.
    let chrome_hovered = signal(false);
    let chrome_shown = computed(move || {
        chrome_hovered.get() || (sidebar_open.get() && !live.auto_hide_window_controls.get())
    });
    provide_context(window_controls::ChromeShown(chrome_shown));
    effect(move || {
        let mut attrs = nsh_core::desktop::WindowAttributes::default();
        attrs.title_bar = Some(window_controls::title_bar(chrome_shown.get()));
        nsh_core::element::desktop::current_window().set(attrs);
    });

    let sidebar_width = signal(tokens::sidebar_width());

    let shell = Rc::new(Shell {
        listing: Listing::new(workspace, now, new_available, stopped),
        workspace,
        screen,
        bridge,
        library,
        nav,
        editor: editor_ctl,
        study: study_ctl,
        dashboard: dashboard_ctl,
        overlays,
        results,
        stopped,
        slow,
        sidebar_open,
        sidebar_width,
    });
    let run = command_runner(Rc::clone(&shell));
    bind_library_keys(screen, run.clone(), is_overlay_active);
    menu::bind_application_menu(Rc::clone(&shell), run.clone());

    // The system title bar is hidden (`App`'s window): sidebar and work_area extend to y = 0, while
    // each screen's content clears the window controls and top drag strip.
    let bar = move || nsh_core::element::desktop::title_bar().top;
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
            .child(screens(Rc::clone(&shell))),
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

    bind_window_title(Rc::clone(&shell));

    glass::apply_window_chrome(view().flex_1().flex_row())
        .child(sidebar_split(
            sidebar_open,
            sidebar_width,
            sidebar(state, sidebar_actions(&shell)),
            work_area,
        ))
        .child(window_controls::window_chrome(
            sidebar_open,
            chrome_shown,
            chrome_hovered,
        ))
        .child(settings_dialog(&shell, live))
        .child(palette(&shell, run))
        .child(reset_dialog(&shell))
        .child(shortcuts_dialog(overlays))
        .child(crate::ui::toast::toast_stack(&results))
}

/// The shell's controllers and the state they share: the screens, the commands, the menu and the
/// dialogs all act through it. It keeps no closure of its own, which would hold it, and with it the
/// store worker, past the shell's end.
struct Shell {
    workspace: Workspace,
    listing: Listing,
    screen: Signal<Screen>,
    bridge: StoreBridge,
    library: LibraryInfo,
    nav: LibraryNav,
    editor: EditorController,
    study: StudyController,
    dashboard: DashboardController,
    overlays: Overlays,
    results: Toasts,
    /// Whether the store worker has stopped, or never started.
    stopped: Signal<bool>,
    slow: Signal<Vec<SlowCommand>>,
    sidebar_open: Signal<bool>,
    sidebar_width: Signal<Points>,
}

impl Shell {
    /// Crams the cards the filter shows: the study filters queue cards a spec cannot name, so
    /// they have no cram. A study session launched from a Dashboard deck card keeps that deck's
    /// scope while the sidebar remains on Home.
    fn cram(&self) {
        let Workspace {
            snapshot: snapshot_signal,
            sidebar,
            filter,
            scope_view,
            ..
        } = self.workspace;
        let selected = sidebar.selected_key();
        let deck_override = matches!(self.screen.get_untracked(), Screen::Study(_))
            .then(|| self.study.session_deck())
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
        self.study.cram(spec, deck_override);
    }

    /// Adds a card beside `anchor`. That is a place in the deck's order, so only under Deck order.
    fn insert_card(&self, anchor: Id, below: bool) {
        let Workspace {
            sidebar, filter, ..
        } = self.workspace;
        if filter.with_untracked(|f| f.sort) == Sort::Position {
            self.editor.new_card_at(sidebar, anchor, below);
        }
    }
}

/// The settings the shell applies as they change, which the Settings dialog edits in place.
#[derive(Clone, Copy)]
struct LiveSettings {
    theme: Signal<Theme>,
    interface_style: Signal<InterfaceStyle>,
    auto_hide_window_controls: Signal<bool>,
}

impl LiveSettings {
    fn new(snapshot: Signal<Snapshot>, bridge: &StoreBridge) -> Self {
        let theme = signal(snapshot.with(|s| s.settings.theme));
        bind_theme(theme, bridge.clone());
        let interface_style = signal(snapshot.with(|s| s.settings.interface_style));
        glass::provide_interface_style(interface_style);
        bind_interface_style(interface_style, bridge.clone());
        Self {
            theme,
            interface_style,
            auto_hide_window_controls: signal(
                snapshot.with(|s| s.settings.auto_hide_window_controls),
            ),
        }
    }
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
fn header_actions(
    shell: Rc<Shell>,
    act: impl Fn(&Action) + Clone + 'static,
) -> impl Fn(HeaderAction) + Clone + 'static {
    let Workspace {
        snapshot: snapshot_signal,
        sidebar: state,
        scope_view,
        ..
    } = shell.workspace;
    let results = shell.results;
    move |action: HeaderAction| match action {
        HeaderAction::Navigate(key) => act(&Action::Select(key)),
        HeaderAction::Rename { id, name } if name.is_empty() => {
            tracing::debug!(deck = id, "empty deck title refused");
            state.refuse("A deck needs a name");
        }
        HeaderAction::Rename { id, name } => act(&Action::RenameDeck { id, name }),
        HeaderAction::Review(queue) => shell.study.start(queue, deck_on_screen(state)),
        HeaderAction::Cram => shell.cram(),
        HeaderAction::NewCard => shell.editor.new_card(state),
        HeaderAction::SetView(view) => match deck_on_screen(state) {
            Some(deck) => {
                let command = Command::SetDeckView { deck, view };
                submit_then(&shell.bridge, state, command, |_| {});
            }
            None => scope_view.set(view),
        },
        HeaderAction::NewSubDeck(id) => state.start_naming(Naming::Deck { parent: Some(id) }),
        HeaderAction::SetReverse { id, reverse } => {
            let command = Command::SetDeckReverse { deck: id, reverse };
            submit_then(&shell.bridge, state, command, |_| {});
        }
        HeaderAction::Export { id, markdown } => {
            let name = deck_name(&snapshot_signal, id);
            shell.bridge.spawn_deck_export(id, name, markdown, results);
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

/// Runs a command wherever it applies: from the keys, the menu and the palette.
fn command_runner(shell: Rc<Shell>) -> Rc<dyn Fn(Key)> {
    let overlays = shell.overlays;
    let Workspace {
        sidebar: state,
        selection,
        ..
    } = shell.workspace;
    Rc::new(move |command: Key| {
        if shell.overlays.is_active() {
            return;
        }
        let current = shell.screen.get_untracked();
        let library_open = !shell.stopped.get_untracked();
        let in_library = matches!(current, Screen::Library);
        let in_dashboard = matches!(current, Screen::Dashboard);
        let in_study = matches!(current, Screen::Study(_));
        let in_editor = matches!(current, Screen::Editor(_));
        tracing::debug!(command = command.name(), "keymap command");
        match command {
            Key::Settings => overlays.settings.set(true),
            Key::ShowPalette => overlays.palette.update(|open| *open = !*open),
            Key::ShowShortcuts => overlays.shortcuts.update(|open| *open = !*open),
            Key::ToggleSidebar => shell.sidebar_open.update(|open| *open = !*open),
            Key::StartDueSession if library_open && (in_library || in_dashboard) => {
                shell.study.start(Queue::Due, deck_on_screen(state));
            }
            Key::StartNewSession if library_open && (in_library || in_dashboard) => {
                shell.study.start(Queue::New, deck_on_screen(state));
            }
            Key::NewCard if library_open && (in_library || in_dashboard) => {
                shell.editor.new_card(state);
            }
            Key::CramSession if library_open && in_library => shell.cram(),
            Key::DeleteCard if library_open && in_library => shell.nav.delete_card(),
            Key::EditCard if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    shell.editor.open(id);
                }
            }
            Key::AddCardBelow | Key::AddCardAbove if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    shell.insert_card(id, command == Key::AddCardBelow);
                }
            }
            Key::MoveCardUp | Key::MoveCardDown if library_open && in_library => {
                if let Some(id) = selection.get_untracked() {
                    shell.nav.shift(id, command == Key::MoveCardUp);
                }
            }
            Key::FocusSearch if library_open && in_library => shell.nav.focus_search(),
            Key::SelectionNext if library_open && in_library => shell.nav.step(1),
            Key::SelectionPrevious if library_open && in_library => shell.nav.step(-1),
            Key::SelectionFirst if library_open && in_library => shell.nav.select_end(true),
            Key::SelectionLast if library_open && in_library => shell.nav.select_end(false),
            Key::Save if library_open => shell.editor.save_active(),
            Key::ToggleHistory if in_editor => shell.editor.toggle_info(),
            Key::Reveal if in_study => shell.study.reveal(),
            Key::GradeRemembered if in_study => shell.study.grade_active(Grade::Remembered),
            Key::GradeForgot if in_study => shell.study.grade_active(Grade::Forgot),
            Key::Forward if in_study => shell.study.forward(),
            Key::Back if in_study => shell.study.backward(),
            Key::Shuffle if in_study => shell.study.shuffle(),
            Key::Leave if in_study => shell.study.leave(),
            Key::Leave if in_editor => shell.editor.dismiss(),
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
fn sidebar_actions(shell: &Shell) -> impl Fn(&Action) + Clone + use<> {
    let Workspace {
        snapshot: snapshot_signal,
        sidebar: state,
        filter,
        ..
    } = shell.workspace;
    let overlays = shell.overlays;
    let bridge = shell.bridge.clone();
    let navigator = shell.editor.navigator();
    let screen = shell.screen;
    move |action: &Action| {
        let snapshot = snapshot_signal.get_untracked();
        let navigator = navigator.clone();
        match action {
            Action::Select(key) if key.as_ref() == "settings" => {
                tracing::debug!("opening settings modal");
                overlays.settings.set(true);
            }
            Action::Select(key) => {
                tracing::debug!(key = %key, "sidebar selected");
                let key = key.clone();
                navigator.leave_then(move || {
                    state.select(&key);
                    screen.set(screen_for(&key));
                });
            }
            Action::OpenJumpTo => overlays.palette.set(true),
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

/// Keeps the OS window title in step with the screen and the scope.
fn bind_window_title(shell: Rc<Shell>) {
    let Workspace {
        snapshot, sidebar, ..
    } = shell.workspace;
    let last_title: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    effect(move || {
        let current_screen = shell.screen.get();
        let selected = sidebar.selected_key();
        let session_deck = shell.study.session_deck();
        let next = snapshot.with(|snapshot| {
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
