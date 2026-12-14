//! Declarative macOS application menu derived from the app's keymap and live shell state.

use std::rc::Rc;

use nsh_core::desktop::MenuRole;
use nsh_core::element::desktop::MenuItem;
use nsh_core::keymap::{Modifiers, When};

use crate::keymap::{Chord, Command, Surface, chord_of};
use crate::pages::keymap::keystroke;

/// Reactive shell state driving which application menu items are enabled or checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub screen_is_study: bool,
    pub screen_is_editor: bool,
    pub has_selection: bool,
    pub has_due: bool,
    pub has_new: bool,
    pub can_cram: bool,
    pub library_open: bool,
    pub sidebar_open: bool,
}

/// Inspectable summary of one action or role entry in the application menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuDescriptor {
    pub menu: &'static str,
    pub command: Option<Command>,
    pub role: Option<MenuRole>,
    pub label: String,
    pub shortcut: Option<String>,
    pub enabled: bool,
    pub when: When,
}

/// Converts a keymap [`Chord`] into an `nsh` menu shortcut string (`"mod+k"`, `"shift+/"`, `"s"`).
pub fn chord_to_shortcut_str(chord: Chord) -> String {
    let stroke = keystroke(chord);
    let m = stroke.modifiers;
    let mut out = String::new();
    for (on, name) in [
        (m.ctrl, "ctrl+"),
        (m.alt, "alt+"),
        (m.shift, "shift+"),
        (m.cmd, "mod+"),
    ] {
        if on {
            out.push_str(name);
        }
    }
    let key_only = nsh_core::keymap::Keystroke {
        modifiers: Modifiers::default(),
        key: stroke.key,
    };
    out.push_str(&key_only.to_string());
    out
}

fn when_for_chord(chord: Chord) -> When {
    let mods = chord.mods_of();
    if mods.cmd || mods.ctrl {
        When::Auto
    } else {
        When::NotEditing
    }
}

enum SpecItem {
    Role(MenuRole),
    Command {
        command: Command,
        label: &'static str,
        shortcut: Option<String>,
        enabled: bool,
        checked: Option<bool>,
        when: When,
    },
    Separator,
}

struct SubmenuSpec {
    title: &'static str,
    items: Vec<SpecItem>,
}

fn command_item(surface: Surface, command: Command, enabled: bool) -> SpecItem {
    let chord = chord_of(surface, command);
    SpecItem::Command {
        command,
        label: command.label(),
        shortcut: chord.map(chord_to_shortcut_str),
        enabled,
        checked: None,
        when: chord.map_or(When::NotEditing, when_for_chord),
    }
}

fn menu_specs(state: &MenuState) -> Vec<SubmenuSpec> {
    let in_library = !state.screen_is_study && !state.screen_is_editor;
    let can_study_start = state.library_open && in_library;
    let can_act_on_card = state.library_open && state.has_selection && in_library;

    vec![
        SubmenuSpec {
            title: "typr",
            items: vec![
                SpecItem::Role(MenuRole::About),
                SpecItem::Separator,
                SpecItem::Command {
                    command: Command::Settings,
                    label: "Settings…",
                    shortcut: Some("mod+,".to_owned()),
                    enabled: true,
                    checked: None,
                    when: When::Auto,
                },
                SpecItem::Separator,
                SpecItem::Role(MenuRole::Hide),
                SpecItem::Role(MenuRole::HideOthers),
                SpecItem::Role(MenuRole::ShowAll),
                SpecItem::Separator,
                SpecItem::Role(MenuRole::Quit),
            ],
        },
        SubmenuSpec {
            title: "Edit",
            items: vec![
                SpecItem::Role(MenuRole::Undo),
                SpecItem::Role(MenuRole::Redo),
                SpecItem::Separator,
                SpecItem::Role(MenuRole::Cut),
                SpecItem::Role(MenuRole::Copy),
                SpecItem::Role(MenuRole::Paste),
                SpecItem::Role(MenuRole::SelectAll),
            ],
        },
        SubmenuSpec {
            title: "View",
            items: vec![
                SpecItem::Command {
                    command: Command::ToggleSidebar,
                    label: "Toggle Sidebar",
                    shortcut: chord_of(Surface::Library, Command::ToggleSidebar)
                        .map(chord_to_shortcut_str),
                    enabled: true,
                    checked: Some(state.sidebar_open),
                    when: When::Auto,
                },
                command_item(Surface::Library, Command::ShowPalette, true),
                SpecItem::Separator,
                SpecItem::Role(MenuRole::ToggleFullScreen),
            ],
        },
        SubmenuSpec {
            title: "Study",
            items: vec![
                command_item(
                    Surface::Library,
                    Command::StartDueSession,
                    can_study_start && state.has_due,
                ),
                command_item(
                    Surface::Library,
                    Command::StartNewSession,
                    can_study_start && state.has_new,
                ),
                command_item(
                    Surface::Library,
                    Command::CramSession,
                    can_study_start && state.can_cram,
                ),
                SpecItem::Separator,
                command_item(Surface::Session, Command::Reveal, state.screen_is_study),
                command_item(
                    Surface::Session,
                    Command::GradeRemembered,
                    state.screen_is_study,
                ),
                command_item(
                    Surface::Session,
                    Command::GradeForgot,
                    state.screen_is_study,
                ),
                command_item(Surface::Session, Command::Forward, state.screen_is_study),
                command_item(Surface::Session, Command::Back, state.screen_is_study),
                command_item(Surface::Session, Command::Shuffle, state.screen_is_study),
                command_item(Surface::Session, Command::Leave, state.screen_is_study),
            ],
        },
        SubmenuSpec {
            title: "Cards",
            items: vec![
                command_item(
                    Surface::Library,
                    Command::NewCard,
                    state.library_open && in_library,
                ),
                command_item(Surface::Library, Command::EditCard, can_act_on_card),
                command_item(Surface::Library, Command::PreviewCard, false),
                command_item(
                    Surface::Editor,
                    Command::Save,
                    state.library_open && state.screen_is_editor,
                ),
                command_item(Surface::Library, Command::DeleteCard, can_act_on_card),
                SpecItem::Separator,
                command_item(Surface::Library, Command::AddCardBelow, can_act_on_card),
                command_item(Surface::Library, Command::AddCardAbove, can_act_on_card),
                command_item(Surface::Library, Command::MoveCardUp, can_act_on_card),
                command_item(Surface::Library, Command::MoveCardDown, can_act_on_card),
                SpecItem::Separator,
                command_item(
                    Surface::Library,
                    Command::FocusSearch,
                    state.library_open && in_library,
                ),
                command_item(Surface::Library, Command::SelectionNext, in_library),
                command_item(Surface::Library, Command::SelectionPrevious, in_library),
                command_item(Surface::Library, Command::SelectionFirst, in_library),
                command_item(Surface::Library, Command::SelectionLast, in_library),
                SpecItem::Separator,
                command_item(
                    Surface::Editor,
                    Command::ToggleHistory,
                    state.screen_is_editor,
                ),
                command_item(
                    Surface::Editor,
                    Command::AddRectangle,
                    state.screen_is_editor,
                ),
                command_item(
                    Surface::Editor,
                    Command::WiderRectangle,
                    state.screen_is_editor,
                ),
                command_item(
                    Surface::Editor,
                    Command::NarrowerRectangle,
                    state.screen_is_editor,
                ),
                command_item(
                    Surface::Editor,
                    Command::TallerRectangle,
                    state.screen_is_editor,
                ),
                command_item(
                    Surface::Editor,
                    Command::ShorterRectangle,
                    state.screen_is_editor,
                ),
            ],
        },
        SubmenuSpec {
            title: "Window",
            items: vec![
                SpecItem::Role(MenuRole::Minimize),
                SpecItem::Role(MenuRole::Zoom),
                SpecItem::Separator,
                SpecItem::Role(MenuRole::Close),
            ],
        },
        SubmenuSpec {
            title: "Help",
            items: vec![command_item(Surface::Library, Command::ShowShortcuts, true)],
        },
    ]
}

/// Returns the flat descriptor list of all non-separator application menu items for `state`.
pub fn describe_application_menu(state: &MenuState) -> Vec<MenuDescriptor> {
    let mut out = Vec::new();
    for submenu in menu_specs(state) {
        for item in submenu.items {
            match item {
                SpecItem::Role(role) => out.push(MenuDescriptor {
                    menu: submenu.title,
                    command: None,
                    role: Some(role),
                    label: role.label().to_owned(),
                    shortcut: None,
                    enabled: true,
                    when: When::Always,
                }),
                SpecItem::Command {
                    command,
                    label,
                    shortcut,
                    enabled,
                    when,
                    ..
                } => out.push(MenuDescriptor {
                    menu: submenu.title,
                    command: Some(command),
                    role: None,
                    label: label.to_owned(),
                    shortcut,
                    enabled,
                    when,
                }),
                SpecItem::Separator => {}
            }
        }
    }
    out
}

/// Builds the NSH application menu items for `state`, invoking `dispatch` on selection.
pub fn build_application_menu(
    state: &MenuState,
    dispatch: Rc<dyn Fn(Command)>,
) -> Vec<MenuItem> {
    menu_specs(state)
        .into_iter()
        .map(|submenu| {
            let children = submenu.items.into_iter().map(|spec| match spec {
                SpecItem::Separator => MenuItem::separator(),
                SpecItem::Role(role) => MenuItem::role(role),
                SpecItem::Command {
                    command,
                    label,
                    shortcut,
                    enabled,
                    checked,
                    when,
                } => {
                    let dispatch = Rc::clone(&dispatch);
                    let mut item = MenuItem::new(label)
                        .disabled(!enabled)
                        .shortcut_when(when)
                        .on_select(move || dispatch(command));
                    if let Some(keystroke) = shortcut {
                        item = item.shortcut(&keystroke);
                    }
                    if let Some(checked) = checked {
                        item = item.checked(checked);
                    }
                    item
                }
            });
            MenuItem::submenu(submenu.title, children)
        })
        .collect()
}
