//! Store command protocol: typed commands, outcomes, events, and the asynchronous `Store` trait.

use std::sync::Arc;
use std::time::Duration;

use crate::error::StoreError;
use crate::model::{
    CardSummary, DayActivity, DuePrompt, Grade, Id, ImportReport, MaskRect, MaskRow, NewPrompt,
    Phase, ReviewRow, SettingKey, SettingValue, Snapshot, Stats, ViewMode, ViewSpec,
};

/// A typed mutation or query. Every command produces exactly one [`Event`].
///
/// `PartialEq` and not `Eq`: a mask's corners are fractions, and a float has no total equality.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    CreateDeck {
        parent: Option<Id>,
        name: String,
    },
    RenameDeck {
        id: Id,
        name: String,
    },
    ArchiveDeck {
        id: Id,
        archived: bool,
    },
    MoveDeck {
        id: Id,
        parent: Option<Id>,
    },
    DeleteDeck {
        id: Id,
    },
    CreateCard {
        deck: Id,
        markdown: String,
    },
    /// A card whose faces are groups of rectangles drawn on an image.
    CreateDiagram {
        deck: Id,
        image: String,
        caption: String,
    },
    /// Replace the picture and the caption of a diagram card; the masks stay where they are.
    SetDiagram {
        card: Id,
        image: String,
        caption: String,
    },
    /// Draw one rectangle in `group`, or with none in a new group, numbered above every group the
    /// card has had, so it starts with no review history.
    AddMask {
        card: Id,
        group: Option<u32>,
        rect: MaskRect,
    },
    /// Move one rectangle into another group. The pair of groups may end up as one.
    SetMaskGroup {
        card: Id,
        rect: MaskRect,
        group: u32,
    },
    RemoveMask {
        card: Id,
        rect: MaskRect,
    },
    /// Move or resize one rectangle of a group. The group is untouched, so its review history
    /// stays. Refused when `to` is where another rectangle already is.
    ReplaceMask {
        card: Id,
        group: u32,
        from: MaskRect,
        to: MaskRect,
    },
    /// Remove every rectangle of one group. Its prompt is retired and its review history stays
    /// readable, the way editing a card's sides never resets its schedule.
    RemoveMaskGroup {
        card: Id,
        group: u32,
    },
    /// Turn a diagram card back into an empty text card: the picture, its caption and every
    /// rectangle go, and the card is edited as markdown again. Only a diagram can be cleared.
    ClearDiagram {
        card: Id,
    },
    /// Put every listed rectangle into one group, which is how a rectangle that is one answer is
    /// made from several.
    MergeMasks {
        card: Id,
        rects: Vec<MaskRect>,
        group: u32,
    },
    MaskGroups {
        card: Id,
    },
    Masks {
        card: Id,
    },
    SaveCard {
        id: Id,
        markdown: String,
    },
    /// Replace a card's fields wholesale; the card's text is re-rendered from its template.
    SetFields {
        card: Id,
        fields: Vec<(String, String)>,
    },
    /// A card's own templates. `template` renders its text, `name` names it, and `None` in either
    /// clears that one: the text falls back to the deck's template, the name to the first side.
    SetCardTemplate {
        card: Id,
        template: Option<String>,
        name: Option<String>,
    },
    /// `None` takes the deck, and every card under it without a template of its own, back to
    /// rendering the text each already holds.
    SetDeckTemplate {
        deck: Id,
        template: Option<String>,
    },
    MoveCard {
        id: Id,
        deck: Id,
    },
    ArchiveCard {
        id: Id,
        archived: bool,
    },
    EmptyTrash,
    SetTags {
        card: Id,
        tags: Vec<String>,
    },
    TrashCard {
        id: Id,
    },
    RestoreCard {
        id: Id,
    },
    SetDraft {
        card: Id,
        text: Option<String>,
    },
    Draft {
        card: Id,
    },
    /// Keep a templated card's field values as typed; `None` drops them.
    SetFieldDraft {
        card: Id,
        fields: Option<Vec<(String, String)>>,
    },
    FieldDraft {
        card: Id,
    },
    Grade {
        card: Id,
        key: String,
        grade: Grade,
        duration_ms: Option<i64>,
    },
    ResetHistory {
        card: Id,
        key: String,
    },
    /// The due queue, ordered and capped exactly as the scheduler would serve it.
    DuePrompts {
        now_ms: i64,
        offset_ms: i64,
        seed: u64,
        deck: Option<Id>,
    },
    /// The new-card queue, capped by what the study day still allows.
    NewPrompts {
        now_ms: i64,
        offset_ms: i64,
        seed: u64,
        deck: Option<Id>,
    },
    /// Change one setting.
    SetSetting {
        key: SettingKey,
        value: SettingValue,
    },
    SetCardReverse {
        card: Id,
        reverse: Option<bool>,
    },
    SetDeckReverse {
        deck: Id,
        reverse: Option<bool>,
    },
    SetDeckView {
        deck: Id,
        view: ViewMode,
    },
    MoveCardTo {
        card: Id,
        position: u32,
    },
    CreateView {
        spec: ViewSpec,
        name: String,
    },
    RenameView {
        id: Id,
        name: String,
    },
    DeleteView {
        id: Id,
    },
    UpdateView {
        id: Id,
        spec: ViewSpec,
    },
    SetPinned {
        card: Id,
        pinned: bool,
    },
    ImportArchive {
        archive: std::path::PathBuf,
        attachments: std::path::PathBuf,
    },
    ExportLibrary {
        target: std::path::PathBuf,
    },
    ImportCsv {
        deck: Id,
        source: std::path::PathBuf,
    },
    ExportCsv {
        deck: Id,
        target: std::path::PathBuf,
    },
    ImportMarkdown {
        deck: Id,
        source: std::path::PathBuf,
    },
    ExportMarkdown {
        deck: Id,
        target: std::path::PathBuf,
    },
    History {
        card: Id,
    },
    Stats {
        from_ms: i64,
        to_ms: i64,
    },
    DailyActivity {
        from_ms: i64,
        to_ms: i64,
        offset_ms: i64,
    },
    CardsForView {
        spec: ViewSpec,
    },
}

impl Command {
    /// The command's name, for the diagnostics list of slow writes.
    pub fn name(&self) -> &'static str {
        match self {
            Command::CreateDeck { .. } => "CreateDeck",
            Command::RenameDeck { .. } => "RenameDeck",
            Command::ArchiveDeck { .. } => "ArchiveDeck",
            Command::MoveDeck { .. } => "MoveDeck",
            Command::DeleteDeck { .. } => "DeleteDeck",
            Command::SetDeckTemplate { .. } => "SetDeckTemplate",
            Command::SetDeckReverse { .. } => "SetDeckReverse",
            Command::SetDeckView { .. } => "SetDeckView",
            Command::CreateDiagram { .. } => "CreateDiagram",
            Command::SetDiagram { .. } => "SetDiagram",
            Command::AddMask { .. } => "AddMask",
            Command::SetMaskGroup { .. } => "SetMaskGroup",
            Command::RemoveMask { .. } => "RemoveMask",
            Command::ReplaceMask { .. } => "ReplaceMask",
            Command::RemoveMaskGroup { .. } => "RemoveMaskGroup",
            Command::ClearDiagram { .. } => "ClearDiagram",
            Command::MergeMasks { .. } => "MergeMasks",
            Command::MaskGroups { .. } => "MaskGroups",
            Command::Masks { .. } => "Masks",
            Command::CreateCard { .. } => "CreateCard",
            Command::SaveCard { .. } => "SaveCard",
            Command::SetFields { .. } => "SetFields",
            Command::SetCardTemplate { .. } => "SetCardTemplate",
            Command::MoveCard { .. } => "MoveCard",
            Command::MoveCardTo { .. } => "MoveCardTo",
            Command::SetTags { .. } => "SetTags",
            Command::SetCardReverse { .. } => "SetCardReverse",
            Command::ArchiveCard { .. } => "ArchiveCard",
            Command::EmptyTrash => "EmptyTrash",
            Command::TrashCard { .. } => "TrashCard",
            Command::RestoreCard { .. } => "RestoreCard",
            Command::SetDraft { .. } => "SetDraft",
            Command::Draft { .. } => "Draft",
            Command::SetFieldDraft { .. } => "SetFieldDraft",
            Command::FieldDraft { .. } => "FieldDraft",
            Command::SetPinned { .. } => "SetPinned",
            Command::Grade { .. } => "Grade",
            Command::ResetHistory { .. } => "ResetHistory",
            Command::DuePrompts { .. } => "DuePrompts",
            Command::NewPrompts { .. } => "NewPrompts",
            Command::SetSetting { .. } => "SetSetting",
            Command::History { .. } => "History",
            Command::Stats { .. } => "Stats",
            Command::DailyActivity { .. } => "DailyActivity",
            Command::CreateView { .. } => "CreateView",
            Command::RenameView { .. } => "RenameView",
            Command::DeleteView { .. } => "DeleteView",
            Command::UpdateView { .. } => "UpdateView",
            Command::CardsForView { .. } => "CardsForView",
            Command::ImportArchive { .. } => "ImportArchive",
            Command::ExportLibrary { .. } => "ExportLibrary",
            Command::ImportCsv { .. } => "ImportCsv",
            Command::ExportCsv { .. } => "ExportCsv",
            Command::ImportMarkdown { .. } => "ImportMarkdown",
            Command::ExportMarkdown { .. } => "ExportMarkdown",
        }
    }
}

/// What a command did.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Deck(Id),
    Card(Id),
    View(Id),
    /// How many rows changed; zero means the id did not exist.
    Changed(usize),
    /// Where the grade left the prompt.
    Graded {
        phase: Phase,
        due_at: Option<i64>,
    },
    History {
        rows: Vec<ReviewRow>,
        /// Real reviews, the ones the summary and the history panel count.
        reviews: u32,
    },
    Due(Vec<DuePrompt>),
    New(Vec<NewPrompt>),
    MaskGroups(Vec<u32>),
    Masks(Vec<MaskRow>),
    Draft(Option<String>),
    /// The field values as they were left, in order; empty when none were left unsaved.
    FieldDraft(Vec<(String, String)>),
    /// A draft was kept or dropped, which no snapshot shows.
    Drafted,
    Stats(Stats),
    DailyActivity(Vec<DayActivity>),
    Cards(Vec<CardSummary>),
    Imported(ImportReport),
    Exported,
    Ok,
}

impl Outcome {
    /// Whether this answer came from a command that wrote something a snapshot shows.
    pub fn writes(&self) -> bool {
        match self {
            Outcome::Deck(_)
            | Outcome::Card(_)
            | Outcome::View(_)
            | Outcome::Changed(_)
            | Outcome::Graded { .. }
            | Outcome::Imported(_)
            | Outcome::Ok => true,
            Outcome::MaskGroups(_) | Outcome::Masks(_) | Outcome::Exported => false,
            Outcome::History { .. }
            | Outcome::Due(_)
            | Outcome::New(_)
            | Outcome::Draft(_)
            | Outcome::FieldDraft(_)
            | Outcome::Drafted
            | Outcome::Stats(_)
            | Outcome::DailyActivity(_)
            | Outcome::Cards(_) => false,
        }
    }
}

/// The answer to one command, carrying the id it was submitted with and how long the worker
/// spent applying it.
#[derive(Debug)]
#[non_exhaustive]
pub struct Event {
    pub id: u64,
    pub result: Result<Outcome, StoreError>,
    pub elapsed: Duration,
}

impl Event {
    /// A store completion event carrying `id` and `result`.
    pub fn new(id: u64, result: Result<Outcome, StoreError>) -> Self {
        Self {
            id,
            result,
            elapsed: Duration::ZERO,
        }
    }
}

/// The only way the UI reaches the store.
pub trait Store: Send + Sync {
    fn snapshot(&self) -> Arc<Snapshot>;
    fn poll(&self) -> Vec<Event>;
    fn submit(&self, command: Command) -> Result<u64, StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_names_are_non_empty() {
        let samples = [
            Command::CreateDeck {
                parent: None,
                name: String::new(),
            },
            Command::ClearDiagram { card: 1 },
            Command::CreateCard {
                deck: 1,
                markdown: String::new(),
            },
            Command::EmptyTrash,
            Command::History { card: 1 },
            Command::DeleteView { id: 1 },
            Command::ExportLibrary {
                target: Default::default(),
            },
            Command::DailyActivity {
                from_ms: 0,
                to_ms: 1,
                offset_ms: 0,
            },
        ];
        for command in samples {
            assert!(!command.name().is_empty(), "{command:?}");
        }
        assert!(!Outcome::DailyActivity(Vec::new()).writes());
    }
}
