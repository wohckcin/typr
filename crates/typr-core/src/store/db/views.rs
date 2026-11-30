//! Saved views, view filtering, and import/export command dispatch.

use rusqlite::params;

use super::core::{Db, encode_tags, mode_text};
use crate::error::StoreError;
use crate::model::{CardSummary, Id, ViewSpec};
use crate::store::command::Outcome;

impl Db {
    pub(super) fn create_view(&self, spec: &ViewSpec, name: &str) -> Result<Outcome, StoreError> {
        let name = name.trim();
        let changed = self.named_write(
            "INSERT INTO view (name, deck, query, tags, mode, pinned_only, sort_key, sort_dir)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                name,
                spec.deck,
                spec.query,
                encode_tags(&spec.tags),
                mode_text(spec.mode),
                i64::from(spec.pinned_only),
                spec.sort.as_str(),
                spec.dir.as_str(),
            ],
            "view",
            name,
        )?;
        debug_assert_eq!(changed, 1, "one row is one view");
        Ok(Outcome::View(self.conn.last_insert_rowid()))
    }

    pub(super) fn rename_view(&self, id: Id, name: &str) -> Result<Outcome, StoreError> {
        let name = name.trim();
        let changed = self.named_write(
            "UPDATE view SET name = ?2 WHERE id = ?1",
            params![id, name],
            "view",
            name,
        )?;
        Ok(Outcome::Changed(changed))
    }

    pub(super) fn delete_view(&self, id: Id) -> Result<Outcome, StoreError> {
        Ok(Outcome::Changed(
            self.conn
                .execute("DELETE FROM view WHERE id = ?1", params![id])?,
        ))
    }

    pub(super) fn update_view(&self, id: Id, spec: &ViewSpec) -> Result<Outcome, StoreError> {
        Ok(Outcome::Changed(self.conn.execute(
            "UPDATE view SET deck = ?2, query = ?3, tags = ?4, mode = ?5, pinned_only = ?6,
                            sort_key = ?7, sort_dir = ?8
             WHERE id = ?1",
            params![
                id,
                spec.deck,
                spec.query,
                encode_tags(&spec.tags),
                mode_text(spec.mode),
                i64::from(spec.pinned_only),
                spec.sort.as_str(),
                spec.dir.as_str(),
            ],
        )?))
    }

    /// The cards a filter selects, for a cram run: the library's list, minus what cannot be asked.
    ///
    /// The filter is the snapshot's own, so the drill and the list it was started from can never
    /// disagree about what is selected. Only the schedule is left out: a cram run has none, which
    /// is the whole point of it.
    pub fn cards_for_view(&self, spec: &ViewSpec) -> Result<Vec<CardSummary>, StoreError> {
        let snapshot = self.snapshot()?;
        Ok(snapshot
            .cards_matching(spec)
            .into_iter()
            .filter(|card| card.prompts > 0)
            .cloned()
            .collect())
    }
}
