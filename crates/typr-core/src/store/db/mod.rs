//! The synchronous half of the store: one `Connection`, one command at a time.
//!
//! Every method here runs on the store task's thread and is exercised by tests directly, which is
//! what keeps the threaded part (`task`) down to plumbing.

mod cards;
mod core;
mod decks;
mod review;
mod snapshot;
mod views;

#[cfg(test)]
pub(crate) use self::cards::{CARDS_NAMING, COLLIDING_NAMES, NAMED_ANYWHERE, NAMED_IN_DECK};
pub use self::core::Db;
#[cfg(test)]
pub(crate) use self::core::Record;
use crate::error::StoreError;
use crate::model::{Grade, Id, Snapshot};
use crate::store::command::{Command, Outcome};
use crate::transfer::{self, TransferTarget, mochi};

impl Db {
    /// Apply one command and report what it did. `now_ms` is the caller's clock, never this
    /// module's.
    ///
    /// The whole command is one transaction: a command that fails halfway leaves nothing behind,
    /// and a command that writes several rows pays one fsync.
    pub fn apply(&self, command: &Command, now_ms: i64) -> Result<Outcome, StoreError> {
        // `VACUUM INTO` refuses to run inside a transaction, so the whole-library export is the
        // one command that does its work before the transaction rather than in it.
        if let Command::ExportLibrary { target } = command {
            transfer::export_library(&self.path, target)?;
            return Ok(Outcome::Exported);
        }
        let tx = self.conn.unchecked_transaction()?;
        // The import copies pictures before the rows commit, so it owns the commit to undo them.
        if let Command::ImportArchive {
            archive,
            attachments,
        } = command
        {
            let commit = move || tx.commit().map_err(StoreError::from);
            return mochi::import(self, archive, attachments, now_ms, commit)
                .map(Outcome::Imported);
        }
        let outcome = self.dispatch(command, now_ms)?;
        tx.commit()?;
        Ok(outcome)
    }

    /// Run one command inside the transaction the caller already holds. The import uses this so a
    /// forty-card archive pays one commit, and a failure halfway leaves no deck behind.
    pub(crate) fn staged(&self, command: &Command, now_ms: i64) -> Result<Outcome, StoreError> {
        self.dispatch(command, now_ms)
    }

    /// The body of one command, run inside the transaction [`Db::apply`] opens.
    fn dispatch(&self, command: &Command, now_ms: i64) -> Result<Outcome, StoreError> {
        match command {
            Command::CreateDeck { parent, name } => self.create_deck(*parent, name),
            Command::RenameDeck { id, name } => self.rename_deck(*id, name, now_ms),
            Command::ArchiveDeck { id, archived } => self.archive_deck(*id, *archived),
            Command::MoveDeck { id, parent } => self.move_deck(*id, *parent, now_ms),
            Command::DeleteDeck { id } => self.delete_deck(*id),
            Command::SetDeckTemplate { deck, template } => {
                self.set_deck_template(*deck, template.as_deref(), now_ms)
            }
            Command::SetDeckReverse { deck, reverse } => self.set_deck_reverse(*deck, *reverse),
            Command::SetDeckView { deck, view } => self.set_deck_view(*deck, *view),

            Command::CreateDiagram {
                deck,
                image,
                caption,
            } => self.create_diagram(*deck, image, caption, now_ms),
            Command::SetDiagram {
                card,
                image,
                caption,
            } => self.set_diagram(*card, image, caption, now_ms),
            Command::AddMask { card, group, rect } => self.add_mask(*card, *group, *rect),
            Command::SetMaskGroup { card, rect, group } => {
                self.set_mask_group(*card, *rect, *group)
            }
            Command::RemoveMask { card, rect } => self.remove_mask(*card, *rect),
            Command::ReplaceMask {
                card,
                group,
                from,
                to,
            } => self.replace_mask(*card, *group, *from, *to),
            Command::RemoveMaskGroup { card, group } => self.remove_mask_group(*card, *group),
            Command::ClearDiagram { card } => self.clear_diagram(*card, now_ms),
            Command::MergeMasks { card, rects, group } => self.merge_masks(*card, rects, *group),
            Command::MaskGroups { card } => Ok(Outcome::MaskGroups(self.mask_groups(*card)?)),
            Command::Masks { card } => Ok(Outcome::Masks(self.masks(*card)?)),

            Command::CreateCard { deck, markdown } => {
                self.create_card(*deck, markdown, false, now_ms)
            }
            Command::SaveCard { id, markdown } => self.save_card(*id, markdown, now_ms),
            Command::MoveCard { id, deck } => self.move_card(*id, *deck, now_ms),
            Command::MoveCardTo { card, position } => self.move_card_to(*card, *position),
            Command::SetFields { card, fields } => self.set_fields(*card, fields, now_ms),
            Command::SetCardTemplate {
                card,
                template,
                name,
            } => self.set_card_template(*card, template.as_deref(), name.as_deref(), now_ms),
            Command::SetTags { card, tags } => self.set_tags(*card, tags),
            Command::SetCardReverse { card, reverse } => self.set_card_reverse(*card, *reverse),

            Command::ArchiveCard { id, archived } => self.archive_card(*id, *archived, now_ms),
            Command::EmptyTrash => self.empty_trash(),
            Command::TrashCard { id } => self.trash_card(*id, now_ms),
            Command::RestoreCard { id } => self.restore_card(*id),
            Command::SetPinned { card, pinned } => self.set_pinned(*card, *pinned),
            Command::SetDraft { card, text } => self.set_draft(*card, text.as_deref(), now_ms),
            Command::Draft { card } => Ok(Outcome::Draft(self.draft(*card)?)),
            Command::SetFieldDraft { card, fields } => {
                self.set_field_draft(*card, fields.as_deref())
            }
            Command::FieldDraft { card } => Ok(Outcome::FieldDraft(self.field_draft(*card)?)),

            Command::SetSetting { key, value } => self.write_setting(*key, value),
            Command::Grade {
                card,
                key,
                grade,
                duration_ms,
            } => self.grade(*card, key, *grade, *duration_ms, now_ms),
            Command::ResetHistory { card, key } => self.reset_history(*card, key),
            Command::DuePrompts {
                now_ms,
                offset_ms,
                seed,
                deck,
            } => Ok(Outcome::Due(
                self.due_prompts(*now_ms, *offset_ms, *seed, *deck)?,
            )),
            Command::NewPrompts {
                now_ms,
                offset_ms,
                seed,
                deck,
            } => Ok(Outcome::New(
                self.new_prompts(*now_ms, *offset_ms, *seed, *deck)?,
            )),
            Command::History { card } => Ok(Outcome::History {
                rows: self.history(*card)?,
                reviews: self.review_count(*card)?,
            }),
            Command::Stats { from_ms, to_ms } => Ok(Outcome::Stats(self.stats(*from_ms, *to_ms)?)),
            Command::DailyActivity {
                from_ms,
                to_ms,
                offset_ms,
            } => Ok(Outcome::DailyActivity(
                self.daily_activity(*from_ms, *to_ms, *offset_ms)?,
            )),

            Command::CardsForView { spec } => Ok(Outcome::Cards(self.cards_for_view(spec)?)),
            Command::CreateView { spec, name } => self.create_view(spec, name),
            Command::RenameView { id, name } => self.rename_view(*id, name),
            Command::DeleteView { id } => self.delete_view(*id),
            Command::UpdateView { id, spec } => self.update_view(*id, spec),

            Command::ImportArchive {
                archive,
                attachments,
            } => Ok(Outcome::Imported(mochi::import(
                self,
                archive,
                attachments,
                now_ms,
                || Ok(()),
            )?)),
            // Export normally never reaches here: `apply` runs it before opening a transaction.
            // The arm keeps the match total and gives a clear failure if it is ever staged.
            Command::ExportLibrary { target } => {
                transfer::export_library(&self.path, target)?;
                Ok(Outcome::Exported)
            }
            Command::ImportCsv { deck, source } => Ok(Outcome::Imported(transfer::import_csv(
                self, *deck, source, now_ms,
            )?)),
            Command::ExportCsv { deck, target } => {
                transfer::export_csv(self, *deck, target)?;
                Ok(Outcome::Exported)
            }
            Command::ImportMarkdown { deck, source } => Ok(Outcome::Imported(
                transfer::import_markdown(self, *deck, source, now_ms)?,
            )),
            Command::ExportMarkdown { deck, target } => {
                transfer::export_markdown(self, *deck, target)?;
                Ok(Outcome::Exported)
            }
        }
    }
}

impl TransferTarget for Db {
    fn snapshot(&self) -> Result<Snapshot, StoreError> {
        Db::snapshot(self)
    }

    fn staged(&self, command: &Command, now_ms: i64) -> Result<Outcome, StoreError> {
        Db::staged(self, command, now_ms)
    }

    fn import_text(&self, deck: Id, markdown: &str, now_ms: i64) -> Result<Outcome, StoreError> {
        self.create_card(deck, markdown, true, now_ms)
    }

    fn import_fields(
        &self,
        card: Id,
        text: &str,
        fields: &[(String, String)],
        now_ms: i64,
    ) -> Result<(), StoreError> {
        Db::import_fields(self, card, text, fields, now_ms)
    }

    fn record_review(
        &self,
        card: Id,
        key: &str,
        grade: Grade,
        duration_ms: Option<i64>,
        at_ms: i64,
    ) -> Result<Outcome, StoreError> {
        Db::record_review(self, card, key, grade, duration_ms, at_ms)
    }
}
