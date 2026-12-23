//! What narrows and orders a scope's cards, and what each scope opens with.

use typr_core::model::{CardMode, Snapshot, Sort, SortDir, ViewSpec};

/// The filter a sidebar key stands for, when it is one `ViewSpec` can say: Home and All cards, a tag
/// (its child tags included), a saved view, or Archived. `None` for a deck, a study filter, or a key
/// that names nothing.
pub fn spec_of(snapshot: &Snapshot, key: Option<&str>) -> Option<ViewSpec> {
    let mut spec = ViewSpec::default();
    match key {
        None | Some("home" | "all") => {}
        Some("archived") => spec.mode = CardMode::Archived,
        Some(other) => {
            if let Some(path) = other.strip_prefix("tag:") {
                spec.tags = vec![path.to_owned()];
            } else {
                let id: i64 = other.strip_prefix("view:")?.parse().ok()?;
                return snapshot
                    .views
                    .iter()
                    .find(|v| v.id == id)
                    .map(|v| v.spec.clone());
            }
        }
    }
    Some(spec)
}

/// What narrows and orders the workspace's cards: the search, tags, mode, pin filter and sort. A
/// scope opens with its own default, and the user's changes live here until the scope changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub query: String,
    pub tags: Vec<String>,
    pub mode: CardMode,
    pub pinned_only: bool,
    pub sort: Sort,
    pub dir: SortDir,
}

impl Filter {
    /// The filter `key` opens with. A saved view copies its spec; a deck, the study filters and
    /// Archived read in deck order; the rest start with the latest edit.
    pub fn for_scope(snapshot: &Snapshot, key: Option<&str>) -> Filter {
        let spec = spec_of(snapshot, key).unwrap_or_default();
        let saved = key.is_some_and(|k| k.starts_with("view:"));
        let by_position = key
            .is_some_and(|k| k == "archived" || k.starts_with("deck:") || k.starts_with("inbox"));
        let (sort, dir) = if by_position && !saved {
            (Sort::Position, Sort::Position.natural())
        } else if saved {
            (spec.sort, spec.dir)
        } else {
            (spec.sort, spec.sort.natural())
        };
        Filter {
            query: spec.query,
            tags: spec.tags,
            mode: spec.mode,
            pinned_only: spec.pinned_only,
            sort,
            dir,
        }
    }

    /// Whether nothing has been changed from what `key` opens with.
    pub fn is_default_for(&self, snapshot: &Snapshot, key: Option<&str>) -> bool {
        *self == Filter::for_scope(snapshot, key)
    }
}

/// Whether an empty grid offers New card: not under a search or a study filter, where a new card
/// would not show.
pub fn offers_new_card(key: Option<&str>, query: &str) -> bool {
    query.is_empty()
        && !matches!(key, Some("inbox:due" | "inbox:new" | "archived"))
        && !key.is_some_and(|k| k.starts_with("tag:") || k.starts_with("view:"))
}
