//! Shared editor value types and events reported out of the editor component.

use nsh_core::element::JsObject;
use nsh_core::prelude::*;
use typr_core::model::{Id, MaskRect, MaskRow};

use super::fields::TemplateField;

/// One cover on a diagram's picture: the group it belongs to, and its rectangle as fractions of
/// the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct Cover {
    pub group: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Cover {
    /// The cover `group` draws over `rect`, both as fractions of the picture.
    pub fn new(group: u32, rect: MaskRect) -> Cover {
        Cover {
            group,
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        }
    }

    /// A store row as the pane draws it.
    pub fn of(row: &MaskRow) -> Cover {
        Cover {
            group: row.group,
            x: row.rect.x,
            y: row.rect.y,
            w: row.rect.w,
            h: row.rect.h,
        }
    }

    /// The rectangle the store holds.
    pub(super) fn rect(&self) -> MaskRect {
        MaskRect::new(self.x, self.y, self.w, self.h)
    }
}

/// A diagram card's picture, its caption, and the rectangles drawn on it.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct Diagram {
    pub image: String,
    pub caption: String,
    pub rows: Vec<Cover>,
}

impl Diagram {
    /// A diagram showing `image`, with an empty caption and no masks yet.
    pub fn new(image: impl Into<String>) -> Self {
        Self {
            image: image.into(),
            ..Self::default()
        }
    }
}

/// A template in force on the card: its text, the fields it fills from, and the deck's name.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct Template {
    pub text: String,
    pub fields: Vec<TemplateField>,
    pub deck: Option<String>,
    /// The user wrote the card's text, so it stays until a field is saved.
    pub keeps_text: bool,
}

impl Template {
    /// A template whose text is `text`, with no fields filled and no deck named.
    pub fn new(text: impl Into<String>) -> Template {
        Template {
            text: text.into(),
            ..Template::default()
        }
    }
}

/// The card's text, as the editor reports it.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct CardText {
    /// The whole text.
    pub text: String,
}

/// The fields of a templated card, as the user has them.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct FieldValues {
    pub fields: Vec<TemplateField>,
}

/// One rectangle dragged onto the picture, and the group it joins.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct MaskAdded {
    /// The cover to draw. Group 0 is a new group, which the store numbers.
    pub mask: Cover,
}

/// One rectangle moved or resized; its group does not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct MaskMoved {
    /// The cover as it was stored.
    pub from: Cover,
    /// Where it is now.
    pub to: Cover,
}

/// Arrow steps drawn and not yet reported as a move, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct MaskHeld {
    /// The move they come to.
    pub held: Option<MaskMoved>,
}

/// One rectangle to be let go.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct MaskRemoved {
    /// The cover to remove.
    pub mask: Cover,
}

/// One group's rectangles, to be replaced by the one that holds them all.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct GroupMerge {
    /// The group the rectangles belong to.
    pub group: u32,
    /// Every cover of that group.
    pub rects: Vec<Cover>,
}

/// One group of covers, to be let go.
#[derive(Clone, Copy, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct MaskGroup {
    /// The group's number.
    pub group: u32,
}

/// The picture a card becomes a diagram of.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct DiagramStart {
    /// The picture's name, already copied beside the library.
    pub name: String,
}

/// How the editor is shown: a modal over the library, the whole window, or inside the study screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, PropEnum)]
pub enum EditorPresentation {
    #[default]
    Modal,
    FullScreen,
    Inline,
}

/// Which of the source and the preview the editor shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, PropEnum)]
pub enum EditorMode {
    Edit,
    #[default]
    Split,
    Preview,
}

/// A deck the card can move to.
#[derive(Clone, PartialEq, Debug, JsObject)]
pub struct DeckChoice {
    pub id: Id,
    pub name: SharedString,
}

/// What the editor reports: the card's text, and every edit to what it draws. The caller writes
/// them down; the editor holds nothing of the store.
#[derive(Event)]
pub enum EditorEvent {
    /// The text, to write down as the card.
    Save(CardText),
    /// A templated card's fields, to write down so its text is rendered from them.
    SaveFields(FieldValues),
    /// The text as it is typed, to keep as the draft.
    Draft(CardText),
    /// Leaving, with nothing unsaved.
    Leave,
    /// Leaving without the draft: the in-progress text is thrown away.
    Discard,
    /// Asked whether to leave, the user stays.
    Stay,
    /// Move this card to Trash.
    Delete,
    /// A rectangle dragged on the picture, or added by its button.
    AddMask(MaskAdded),
    /// A rectangle moved or resized with the arrow keys.
    MoveMask(MaskMoved),
    /// The steps of a key still down, each time they change. A caller writes the last of them if
    /// the editor goes away before [`EditorEvent::MoveMask`] reports them.
    HoldMask(MaskHeld),
    /// One rectangle let go.
    RemoveMask(MaskRemoved),
    /// One group's rectangles to replace with the one that holds them all.
    MergeMasks(GroupMerge),
    /// Every rectangle of a group let go.
    RemoveMaskGroup(MaskGroup),
    /// The picture and every rectangle let go; the card is text again.
    ClearDiagram,
    /// The card becomes a diagram of the picture copied under `name`.
    StartDiagram(DiagramStart),
    /// Another of the source and preview was chosen.
    Mode(EditorMode),
    /// Move this card to the deck with this id.
    Move(Id),
    /// Show or hide the card's info.
    ToggleInfo,
    /// Switch between the modal and the full screen.
    ToggleExpand,
    /// Pin or unpin this card.
    SetPinned(bool),
    /// This card's reverse choice: on, off, or none to follow the deck.
    SetReverse(Option<bool>),
    /// Archive this card.
    Archive,
    /// The unsaved template field values, as the user has them after each edit.
    Fields(FieldValues),
    /// The card's tags, as they should be after this change.
    SetTags(Vec<String>),
    /// Open this linked card.
    OpenCard(Id),
    /// Reset the review history of each of these prompt keys.
    ResetHistory(Vec<String>),
    /// Whether an editor-local modal confirmation dialog (`asking`, `resetting`, `asking_clear`) is open.
    ModalChange(bool),
}
