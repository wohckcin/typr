//! The sidebar keys that name a scope (`deck:3`, `view:1`, `inbox:due`), read and written.

use typr_core::library::{Inbox, Selection};
use typr_core::model::Id;

/// The view a sidebar key `view:<id>` names, if it names one.
pub fn view_of_key(key: &str) -> Option<Id> {
    key.strip_prefix("view:")?.parse().ok()
}

/// The deck a sidebar key `deck:<id>` names, if it names one.
pub fn deck_of_key(key: &str) -> Option<Id> {
    key.strip_prefix("deck:")?.parse().ok()
}

/// Map a sidebar row key onto the backend's typed [`Selection`].
pub fn selection_of_key(key: Option<&str>) -> Selection {
    match key {
        Some("inbox") => Selection::Inbox(Inbox::All),
        Some("inbox:due") => Selection::Inbox(Inbox::Due),
        Some("inbox:new") => Selection::Inbox(Inbox::New),
        Some(other) => deck_of_key(other).map_or(Selection::All, Selection::Deck),
        None => Selection::All,
    }
}

/// Format a backend [`Selection`] back into a sidebar row key.
pub fn key_of_selection(selection: Selection) -> String {
    match selection {
        Selection::Inbox(Inbox::All) | Selection::All => "all".to_owned(),
        Selection::Inbox(Inbox::Due) => "inbox:due".to_owned(),
        Selection::Inbox(Inbox::New) => "inbox:new".to_owned(),
        Selection::Deck(id) => format!("deck:{id}"),
    }
}
