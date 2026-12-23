//! The part of the library a sidebar key names: its path and title, its filter and its counts. The
//! components, the pages and the shell all read it, so it knows none of them and draws nothing.

pub mod counts;
pub mod filter;
pub mod key;

use nsh_core::prelude::SharedString;
use typr_core::model::Snapshot;

use self::key::{deck_of_key, view_of_key};

/// One step of the path above the cards: the sidebar key it returns to, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub key: SharedString,
    pub label: String,
}

fn crumb(key: impl Into<SharedString>, label: impl Into<String>) -> Crumb {
    Crumb {
        key: key.into(),
        label: label.into(),
    }
}

/// Home, then the deck's live ancestors top-down and the deck, or the one scope `key` names.
pub fn crumbs(snapshot: &Snapshot, key: Option<&str>) -> Vec<Crumb> {
    let mut path = vec![crumb("home", "Home")];
    let Some(key) = key else { return path };
    if let Some(id) = deck_of_key(key) {
        let mut chain = Vec::new();
        let mut seen = Vec::new();
        let mut current = snapshot.decks.iter().find(|deck| deck.id == id);
        while let Some(deck) = current {
            if seen.contains(&deck.id) {
                break;
            }
            seen.push(deck.id);
            if deck.id == id || !deck.archived {
                chain.push(crumb(format!("deck:{}", deck.id), deck.name.clone()));
            }
            current = deck
                .parent
                .and_then(|parent| snapshot.decks.iter().find(|d| d.id == parent));
        }
        path.extend(chain.into_iter().rev());
        return path;
    }
    let title = match key {
        "all" => "All cards".to_owned(),
        "inbox" => "Inbox".to_owned(),
        "inbox:due" => "Due today".to_owned(),
        "inbox:new" => "New cards".to_owned(),
        "archived" => "Archived".to_owned(),
        other => match (other.strip_prefix("tag:"), view_of_key(other)) {
            (Some(tag), _) => format!("Tag: {tag}"),
            (None, Some(id)) => match snapshot.views.iter().find(|v| v.id == id) {
                Some(view) => format!("View: {}", view.name),
                None => return path,
            },
            _ => return path,
        },
    };
    path.push(crumb(key.to_owned(), title));
    path
}

/// The heading of the workspace: the last crumb.
pub fn title_of(snapshot: &Snapshot, key: Option<&str>) -> String {
    crumbs(snapshot, key)
        .pop()
        .map(|c| c.label)
        .unwrap_or_default()
}
