//! Deck mutations, hierarchy traversal, and deck-level template inheritance.

use rusqlite::{OptionalExtension, params};

use super::core::Db;
use crate::error::StoreError;
use crate::library::{DeckContents, deck_name};
use crate::model::{Id, ViewMode};
use crate::store::command::Outcome;

impl Db {
    pub(super) fn create_deck(
        &self,
        parent: Option<Id>,
        name: &str,
    ) -> Result<Outcome, StoreError> {
        let name = deck_name(name).ok_or(StoreError::BlankName { what: "deck" })?;
        self.named_write(
            "INSERT INTO deck (parent_id, name) VALUES (?1, ?2)",
            params![parent, name],
            "deck under that parent",
            name,
        )?;
        Ok(Outcome::Deck(self.conn.last_insert_rowid()))
    }

    pub(super) fn rename_deck(
        &self,
        id: Id,
        name: &str,
        now_ms: i64,
    ) -> Result<Outcome, StoreError> {
        let name = deck_name(name).ok_or(StoreError::BlankName { what: "deck" })?;
        let changed = self.named_write(
            "UPDATE deck SET name = ?2 WHERE id = ?1",
            params![id, name],
            "deck under that parent",
            name,
        )?;
        // `<<Deck>>` is the card's own deck name, and only a template can say it.
        for card in self.subtree_cards(id)? {
            if self.template_of(card)?.is_some() {
                self.rerender(card, now_ms)?;
            }
        }
        Ok(Outcome::Changed(changed))
    }

    pub(super) fn archive_deck(&self, id: Id, archived: bool) -> Result<Outcome, StoreError> {
        let changed = self.conn.execute(
            "UPDATE deck SET archived = ?2 WHERE id = ?1",
            params![id, i64::from(archived)],
        )?;
        Ok(Outcome::Changed(changed))
    }

    pub(super) fn set_deck_reverse(
        &self,
        deck: Id,
        reverse: Option<bool>,
    ) -> Result<Outcome, StoreError> {
        let changed = self.conn.execute(
            "UPDATE deck SET reverse = ?2 WHERE id = ?1",
            params![deck, reverse.map(i64::from)],
        )?;
        if changed == 0 {
            return Err(StoreError::Missing {
                what: "deck",
                id: deck,
            });
        }
        Ok(Outcome::Changed(changed))
    }

    pub(super) fn set_deck_view(&self, deck: Id, view: ViewMode) -> Result<Outcome, StoreError> {
        let changed = self.conn.execute(
            "UPDATE deck SET view = ?2 WHERE id = ?1",
            params![deck, view.as_str()],
        )?;
        if changed == 0 {
            return Err(StoreError::Missing {
                what: "deck",
                id: deck,
            });
        }
        Ok(Outcome::Changed(changed))
    }

    /// Give a deck a template its cards inherit, then re-render every card under it.
    ///
    /// One command, one transaction: a deck template change rewrites every card in that deck, and a
    /// failure halfway would otherwise leave some rendered against the new template and some
    /// against the old.
    pub(super) fn set_deck_template(
        &self,
        deck: Id,
        template: Option<&str>,
        now_ms: i64,
    ) -> Result<Outcome, StoreError> {
        let changed = self.conn.execute(
            "UPDATE deck SET template = ?2 WHERE id = ?1",
            params![deck, template],
        )?;
        if changed == 0 {
            return Err(StoreError::Missing {
                what: "deck",
                id: deck,
            });
        }
        let cards = self.subtree_cards(deck)?;
        for card in &cards {
            // A card's own template still wins: `rerender` reads the template in force, not this
            // deck's.
            self.rerender(*card, now_ms)?;
        }
        Ok(Outcome::Changed(cards.len()))
    }

    /// Every card in a deck and the decks under it.
    pub(super) fn subtree_cards(&self, deck: Id) -> Result<Vec<Id>, StoreError> {
        let mut stmt = self.conn.prepare(
            "WITH RECURSIVE under(id) AS (
                 SELECT ?1
                 UNION ALL
                 SELECT d.id FROM deck d JOIN under u ON d.parent_id = u.id
             )
             SELECT c.id FROM card c JOIN under u ON u.id = c.deck_id ORDER BY c.id",
        )?;
        let rows = stmt.query_map(params![deck], |row| row.get::<_, Id>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Move a deck under another, refusing a move that would put it inside its own subtree.
    pub(super) fn move_deck(
        &self,
        id: Id,
        parent: Option<Id>,
        now_ms: i64,
    ) -> Result<Outcome, StoreError> {
        if let Some(parent) = parent {
            let mut cursor = Some(parent);
            while let Some(deck) = cursor {
                if deck == id {
                    return Err(StoreError::Cycle { deck: id });
                }
                cursor = self
                    .conn
                    .query_row(
                        "SELECT parent_id FROM deck WHERE id = ?1",
                        params![deck],
                        |row| row.get::<_, Option<Id>>(0),
                    )
                    .optional()?
                    .flatten();
            }
        }
        let changed = self.conn.execute(
            "UPDATE deck SET parent_id = ?2 WHERE id = ?1",
            params![id, parent],
        )?;
        if changed > 0 {
            // Every card under the moved deck may now inherit a different template, or none.
            for card in self.subtree_cards(id)? {
                self.rerender(card, now_ms)?;
            }
        }
        Ok(Outcome::Changed(changed))
    }

    /// Delete an empty deck. Any sub-deck or card (live, archived, or still in Trash) refuses the
    /// delete so SQLite's `ON DELETE CASCADE` never silently wipes data.
    pub(super) fn delete_deck(&self, id: Id) -> Result<Outcome, StoreError> {
        let found = self
            .conn
            .query_row("SELECT 1 FROM deck WHERE id = ?1", params![id], |_| Ok(()))
            .optional()?;
        if found.is_none() {
            return Err(StoreError::Missing { what: "deck", id });
        }
        let count = |sql: &str| -> Result<usize, StoreError> {
            let n: i64 = self.conn.query_row(sql, params![id], |row| row.get(0))?;
            Ok(usize::try_from(n.max(0)).unwrap_or(usize::MAX))
        };
        let contents = DeckContents::new(
            count("SELECT COUNT(*) FROM card WHERE deck_id = ?1 AND trashed_at IS NULL")?,
            count("SELECT COUNT(*) FROM card WHERE deck_id = ?1 AND trashed_at IS NOT NULL")?,
            count("SELECT COUNT(*) FROM deck WHERE parent_id = ?1")?,
        );
        if let Some(reason) = contents.blocker_reason() {
            return Err(StoreError::DeckNotEmpty { deck: id, reason });
        }
        // SQLite gives the id to a later deck, and a view left on it would move there.
        self.conn
            .execute("UPDATE view SET deck = 0 WHERE deck = ?1", params![id])?;
        let changed = self
            .conn
            .execute("DELETE FROM deck WHERE id = ?1", params![id])?;
        Ok(Outcome::Changed(changed))
    }
}
