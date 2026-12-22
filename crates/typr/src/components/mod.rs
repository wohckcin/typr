//! The app's own components: pieces that know the app's data and that pages and the shell share,
//! built from `crate::ui` like a page.

pub mod card_text;
pub mod child_decks;
pub mod deck_header;
pub mod embed;
pub mod filter_popover;
pub mod selection_bar;
pub mod sidebar;

/// Every component module, by file name, for the appearance check, as [`crate::pages::NAMES`].
pub const NAMES: &[&str] = &[
    "child_decks",
    "deck_header",
    "embed",
    "filter_popover",
    "selection_bar",
    "sidebar",
];
