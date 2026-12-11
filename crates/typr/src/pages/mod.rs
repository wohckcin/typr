//! The app's pages. Each file is one page, built only from `crate::ui` components, the app's own
//! `crate::components` and the tokens.

pub mod column;
pub mod dashboard;
pub mod diagnostics;
pub mod editor;
pub mod grid;
pub mod history;
pub mod keymap;
pub mod library;
pub mod list;
pub mod notebook;
pub mod settings;
pub mod study;
pub mod table;
pub mod trash;

/// Every page module, by file name. The appearance check compares its own list with this one, so a
/// page added here without a light/dark check fails by name.
pub const NAMES: &[&str] = &[
    "column",
    "dashboard",
    "diagnostics",
    "editor",
    "grid",
    "history",
    "keymap",
    "library",
    "list",
    "notebook",
    "settings",
    "study",
    "table",
    "trash",
];
