//! Card editor opening, draft loading, save-then-leave coordination, and editor view wiring.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::library::deck_for_new_card;
use typr_core::model::{CardKind, CardSummary, Grade, Id, MaskRect, ReviewRow, Snapshot};
use typr_core::store::{Command, Outcome};

use crate::components::sidebar::Sidebar;
use crate::pages::editor::{
    self, CardRef, Cover, DeckChoice, Diagram, EditorMode, EditorPresentation, Inspector, Template,
    TemplateField,
};
use crate::pages::grid::both_ways;
use crate::pages::history::{Record, when};
use crate::pages::library::deck_rank;

use super::dialogs::Overlays;
use super::navigator::{Navigator, Ticket};
use super::screen::{Screen, screen_for_key};
use super::store_bridge::StoreBridge;

/// Template field values as name and value pairs.
type FieldRows = Vec<(String, String)>;

/// Text and field values typed and not saved, each with its card.
type Typed = (Option<(Id, String)>, Option<(Id, FieldRows)>);

fn rows_of(values: &editor::FieldValues) -> FieldRows {
    let rows = values.fields.iter();
    rows.map(|field| (field.name.clone(), field.value.clone()))
        .collect()
}

/// Whether what was typed into `card` differs from what is saved: the field values of a card with a
/// template, the text of any other. A card that gains or loses its template keeps what was typed the
/// other way, but shows none of it.
fn unsaved(
    card: &CardSummary,
    draft: &Option<(Id, String)>,
    fields: &Option<(Id, FieldRows)>,
) -> bool {
    if card.template.is_some() {
        let rows = fields.as_ref().filter(|(id, _)| *id == card.id);
        return rows.is_some_and(|(_, rows)| !editor::same_values(rows, &card.fields));
    }
    let text = draft.as_ref().filter(|(id, _)| *id == card.id);
    text.is_some_and(|(_, text)| *text != card.markdown)
}

/// Whether `deck` or a deck above it has a template, which a card moved there comes under.
fn deck_templated(snapshot: &Snapshot, deck: Id) -> bool {
    let find = |id| snapshot.decks.iter().find(|deck| deck.id == id);
    std::iter::successors(find(deck), |deck| deck.parent.and_then(find))
        .any(|deck| deck.template.is_some())
}

/// What an editor shows of the library: its card, the decks the card can move to, whether the card
/// is asked both ways, and the preview's text size.
type Shown = (CardSummary, Vec<DeckChoice>, bool, u32);

/// What an editor reads once: the template's text with its field names, and a diagram's picture
/// and caption. Its masks are followed in place.
type Frame = (Option<(String, Vec<String>)>, Option<(String, String)>);

fn frame_of(card: &CardSummary) -> Frame {
    let template = card.template.as_ref().map(|text| {
        let fields = asked_fields(text, &card.fields);
        (text.clone(), fields.into_iter().map(|f| f.name).collect())
    });
    let diagram = diagram_of(card).map(|diagram| (diagram.image, diagram.caption));
    (template, diagram)
}

fn diagram_of(card: &CardSummary) -> Option<Diagram> {
    (card.kind == CardKind::Diagram).then(|| Diagram {
        image: card.image.clone().unwrap_or_default(),
        caption: card.caption.clone().unwrap_or_default(),
        rows: card.masks.iter().map(Cover::of).collect(),
    })
}

fn template_fields(rows: &[(String, String)]) -> Vec<TemplateField> {
    rows.iter()
        .map(|(name, value)| TemplateField::new(name.clone(), value.clone()))
        .collect()
}

/// Every field `template` names, in its order and blank without a stored row, then the card's other
/// rows. The order is the same before and after a save, which keeps the editor and the keyboard.
fn asked_fields(template: &str, rows: &[(String, String)]) -> Vec<TemplateField> {
    let names = typr_core::content::template::placeholders(template);
    let (asked, other): (Vec<_>, Vec<_>) = rows
        .iter()
        .cloned()
        .partition(|(name, _)| names.contains(name));
    let value = |name: &String| asked.iter().find(|(own, _)| own == name);
    let mut fields: Vec<TemplateField> = names
        .iter()
        .map(|name| TemplateField::new(name, value(name).map_or("", |(_, value)| value)))
        .collect();
    fields.extend(template_fields(&other));
    fields
}

/// A history row as the drawer shows it.
fn record_of(row: &ReviewRow) -> Record {
    let due = row
        .due_at
        .and_then(crate::pages::table::day)
        .unwrap_or_else(|| "-".to_owned());
    Record::new(when(row.at), due).keyed(row.key.clone(), row.grade == Grade::Remembered)
}

/// Coordinates opening, creating, drafting, and saving cards in the editor over the store worker.
#[derive(Clone)]
pub(super) struct EditorController {
    bridge: StoreBridge,
    snapshot_signal: Signal<Snapshot>,
    screen: Signal<Screen>,
    navigator: Navigator,
    sidebar: Sidebar,
    attachments: PathBuf,
    /// The stored draft and the card it is for: an editor shows only its own card's draft.
    draft: Rc<RefCell<Option<(Id, String)>>>,
    /// Bumped whenever `draft` or `fields` changes so reactive menu state tracks save eligibility.
    draft_version: Signal<u32>,
    /// How many mask moves the store has answered, written or refused.
    mask_answers: Signal<u32>,
    /// Why the last save was refused; any other refusal is a toast.
    save_error: Signal<Option<SharedString>>,
    save_in_flight: Signal<bool>,
    leave_after_save: Rc<Cell<bool>>,
    /// Counts the saves sent and the cards opened: only the last save of the open card settles
    /// whether to leave and what to say.
    save_number: Rc<Cell<u64>>,
    /// How the open card is shown; resets to a modal on every open.
    presentation: Signal<EditorPresentation>,
    /// The source, the split or the preview; kept for the session.
    mode: Signal<EditorMode>,
    info_open: Signal<bool>,
    /// The open card's review history, loaded when it opens and after a reset.
    history: Signal<Vec<ReviewRow>>,
    /// Template field values typed and not saved, and their card, so a remount keeps them.
    fields: Rc<RefCell<Option<(Id, FieldRows)>>>,
    /// The card whose draft the inline editor has asked the store for; the draft Rc is that card's.
    inline_asked: Rc<Cell<Option<Id>>>,
    /// The card whose stored draft has arrived for the inline editor.
    inline_ready: Signal<Option<Id>>,
    /// The card whose inline editor is on screen.
    inline_shown: Signal<Option<Id>>,
    /// Whether a shell modal overlay is currently open above the editor.
    overlay_open: Memo<bool>,
    /// Whether an editor-local confirmation dialog is currently open.
    editor_modal_open: Signal<bool>,
    /// Monotonic timestamp (ms) when a shell overlay was last dismissed by Escape or backdrop.
    overlay_dismissed_ms: Signal<Option<i64>>,
}

impl EditorController {
    pub(super) fn presentation(&self) -> Signal<EditorPresentation> {
        self.presentation
    }

    /// The modal's Escape or backdrop press: the editor decides whether to ask or leave.
    pub(super) fn dismiss(&self) {
        self.navigator.request_leave();
    }

    pub(super) fn navigator(&self) -> Navigator {
        self.navigator.clone()
    }

    /// Toggles the open card's info/history drawer.
    pub(super) fn toggle_info(&self) {
        self.info_open.update(|open| *open = !*open);
    }

    /// The card Save acts on: the open editor's, else the one edited in place in the library.
    fn editing(&self) -> Option<Id> {
        match self.screen.get() {
            Screen::Editor(id) => Some(id),
            Screen::Library => self.inline_shown.get(),
            _ => None,
        }
    }

    /// Returns whether the card being edited has valid, unsaved edits ready to save.
    pub(super) fn can_save(&self, snapshot: &Snapshot) -> bool {
        self.draft_version.get();
        if self.save_in_flight.get() {
            return false;
        }
        self.editing()
            .is_some_and(|id| self.pending_save(id, snapshot).is_some())
    }

    /// Saves any pending valid draft or field edits on the card being edited.
    pub(super) fn save_active(&self) {
        if self.save_in_flight.get_untracked() {
            return;
        }
        let Some(id) = untracked(|| self.editing()) else {
            return;
        };
        let Some(command) = self
            .snapshot_signal
            .with_untracked(|snapshot| self.pending_save(id, snapshot))
        else {
            return;
        };
        self.save_dispatcher(id)(command);
    }

    fn pending_save(&self, id: Id, snapshot: &Snapshot) -> Option<Command> {
        let card = snapshot
            .cards
            .iter()
            .find(|card| card.id == id && card.trashed_at.is_none())?;
        if card.kind == CardKind::Diagram {
            return None;
        }
        if card.template.is_some() {
            let rows = self
                .fields
                .borrow()
                .as_ref()
                .filter(|(card_id, _)| *card_id == id)?
                .1
                .clone();
            return (!editor::same_values(&rows, &card.fields)).then_some(Command::SetFields {
                card: id,
                fields: rows,
            });
        }
        let markdown = self
            .draft
            .borrow()
            .as_ref()
            .filter(|(card_id, _)| *card_id == id)?
            .1
            .clone();
        (markdown != card.markdown && typr_core::library::has_content(&markdown))
            .then_some(Command::SaveCard { id, markdown })
    }

    pub(super) fn new(
        bridge: StoreBridge,
        snapshot_signal: Signal<Snapshot>,
        screen: Signal<Screen>,
        sidebar: Sidebar,
        attachments: PathBuf,
        overlays: Overlays,
    ) -> Self {
        let editor_modal_open = overlays.editor;
        let draft: Rc<RefCell<Option<(Id, String)>>> = Rc::new(RefCell::new(None));
        let fields: Rc<RefCell<Option<(Id, FieldRows)>>> = Rc::new(RefCell::new(None));
        let navigator = Navigator::new(screen, {
            let (draft, fields) = (Rc::clone(&draft), Rc::clone(&fields));
            move || {
                let Screen::Editor(id) = screen.get_untracked() else {
                    return false;
                };
                snapshot_signal.with_untracked(|snapshot| {
                    let card = snapshot.cards.iter().find(|card| card.id == id);
                    card.is_some_and(|card| unsaved(card, &draft.borrow(), &fields.borrow()))
                })
            }
        });
        let controller = Self {
            bridge,
            snapshot_signal,
            screen,
            navigator,
            sidebar,
            attachments,
            draft,
            draft_version: signal(0),
            mask_answers: signal(0),
            save_error: signal(None::<SharedString>),
            save_in_flight: signal(false),
            leave_after_save: Rc::new(Cell::new(false)),
            save_number: Rc::new(Cell::new(0)),
            presentation: signal(EditorPresentation::Modal),
            mode: signal(EditorMode::Split),
            info_open: signal(false),
            history: signal(Vec::new()),
            fields,
            inline_asked: Rc::new(Cell::new(None)),
            inline_ready: signal(None),
            inline_shown: signal(None),
            overlay_open: overlays.outer_open,
            editor_modal_open,
            overlay_dismissed_ms: overlays.dismissed_ms,
        };
        // Leaving or switching screens/presentations always closes any editor-local confirmation dialog.
        effect(move || {
            screen.get();
            if editor_modal_open.get_untracked() {
                editor_modal_open.set(false);
            }
        });
        // A card can vanish under the open editor (trashed elsewhere, or gone from a refreshed
        // snapshot). The route follows the snapshot rather than the render that noticed.
        let vanished = controller.clone();
        effect(move || {
            if let Screen::Editor(id) = screen.get()
                && snapshot_signal.with(|snapshot| {
                    !snapshot
                        .cards
                        .iter()
                        .any(|card| card.id == id && card.trashed_at.is_none())
                })
            {
                untracked(|| vanished.leave());
            }
        });
        controller
    }

    /// Writes a moved or resized mask of card `id`.
    fn move_mask(&self, id: Id, moved: editor::MaskMoved) {
        let rect = |cover: editor::Cover| MaskRect::new(cover.x, cover.y, cover.w, cover.h);
        let replace = Command::ReplaceMask {
            card: id,
            group: moved.from.group,
            from: rect(moved.from),
            to: rect(moved.to),
        };
        let done = self.bridge.clone();
        let answers = self.mask_answers;
        self.bridge.submit(
            replace,
            true,
            Some(Box::new(move |result| {
                if let Err(error) = result {
                    done.tell("Not moved", &error);
                }
                // Refused or written, the pane goes back to what the library holds.
                answers.update(|answers| *answers += 1);
            })),
        );
    }

    /// Leaves the editor for the place the user asked for, or else for the sidebar's row in force.
    fn leave(&self) {
        // Closed first: a command waiting to run does nothing under an open dialog.
        self.editor_modal_open.set(false);
        if !self.navigator.left() {
            let key = untracked(|| self.sidebar.selected_key());
            self.screen.set(screen_for_key(key.as_ref()));
        }
    }

    fn typed(&self) -> Typed {
        (self.draft.borrow().clone(), self.fields.borrow().clone())
    }

    /// Lets go of what was typed into `id`. Another card's unsaved work, opened since, stays.
    fn forget_typed(&self, id: Id) {
        self.draft.borrow_mut().take_if(|(card, _)| *card == id);
        self.fields.borrow_mut().take_if(|(card, _)| *card == id);
        self.draft_version.update(|v| *v += 1);
    }

    /// [`Self::forget_typed`], in the library too.
    fn drop_drafts(&self, id: Id) {
        self.forget_typed(id);
        self.bridge.quiet_apply(Command::SetDraft {
            card: id,
            text: None,
        });
        self.bridge.quiet_apply(Command::SetFieldDraft {
            card: id,
            fields: None,
        });
    }

    /// Asks the store for what was typed into `id` and not saved, then hands `done` the text and the
    /// field values. The saved card is intact, so a refused load is told and reads as nothing typed.
    fn load_drafts(&self, id: Id, done: impl FnOnce(Option<String>, Option<FieldRows>) + 'static) {
        if !self.bridge.has_store() {
            return done(None, None);
        }
        let text = Rc::new(RefCell::new(None));
        let loaded = Rc::clone(&text);
        let bridge = self.bridge.clone();
        self.bridge.submit(
            Command::Draft { card: id },
            false,
            Some(Box::new(move |result| match result {
                Ok(Outcome::Draft(draft)) => *loaded.borrow_mut() = draft,
                Ok(_) => {}
                Err(error) => bridge.tell("Draft not loaded", &error),
            })),
        );
        let bridge = self.bridge.clone();
        // The worker answers in order, so the text is here by the time the fields are.
        self.bridge.submit(
            Command::FieldDraft { card: id },
            false,
            Some(Box::new(move |result| {
                let rows = match result {
                    Ok(Outcome::FieldDraft(rows)) => rows,
                    Ok(_) => Vec::new(),
                    Err(error) => {
                        bridge.tell("Unsaved fields not loaded", &error);
                        Vec::new()
                    }
                };
                done(text.take(), (!rows.is_empty()).then_some(rows));
            })),
        );
    }

    /// Opens a card in the editor after loading any stored draft from the store worker.
    pub(super) fn open(&self, id: Id) {
        self.open_as(id, EditorPresentation::Modal);
    }

    fn open_as(&self, id: Id, shown: EditorPresentation) {
        tracing::debug!(card = id, "opening card in editor");
        let ticket = self.navigator.ticket();
        self.reset_view();
        self.load_history(id);
        let this = self.clone();
        self.load_drafts(id, move |text, rows| {
            if !this.navigator.is_current(&ticket) {
                return;
            }
            // Again: a save of the last card sent since the open was asked for is not this card's.
            this.reset_view();
            this.hold(id, text, rows);
            this.presentation.set(shown);
            this.screen.set(Screen::Editor(id));
        });
    }

    /// Takes `id`'s unsaved text and field values as what the editor shows.
    fn hold(&self, id: Id, text: Option<String>, rows: Option<FieldRows>) {
        *self.draft.borrow_mut() = text.map(|text| (id, text));
        *self.fields.borrow_mut() = rows.map(|rows| (id, rows));
        self.draft_version.update(|v| *v += 1);
    }

    /// Creates a blank card in the active deck and opens it in the editor.
    pub(super) fn new_card(&self, sidebar: Sidebar) {
        let Some(deck) = deck_for_new_card(
            &self.snapshot_signal.get_untracked(),
            sidebar
                .selected_key()
                .as_deref()
                .and_then(crate::scope::key::deck_of_key),
        ) else {
            return;
        };
        tracing::info!(deck, "creating new card");
        let ticket = self.navigator.ticket();
        let this = self.clone();
        self.bridge.submit(
            Command::CreateCard {
                deck,
                markdown: String::new(),
            },
            true,
            Some(Box::new(move |result| match result {
                Ok(Outcome::Card(id)) => this.show_new(id, &ticket),
                Ok(_) => {}
                Err(error) => sidebar.refuse(crate::logging::describe(&error)),
            })),
        );
    }

    /// Creates a blank card next to `anchor` in the anchor's deck, then opens it. If the move is
    /// refused the card stays at the end of the deck, is opened anyway, and the refusal is stated.
    pub(super) fn new_card_at(&self, sidebar: Sidebar, anchor: Id, below: bool) {
        let snapshot = self.snapshot_signal.get_untracked();
        let (Some(card), Some(rank)) = (
            snapshot.cards.iter().find(|c| c.id == anchor),
            deck_rank(&snapshot, anchor),
        ) else {
            return;
        };
        let deck = card.deck;
        tracing::info!(deck, anchor, below, "creating new card beside a card");
        let ticket = self.navigator.ticket();
        let this = self.clone();
        self.bridge.submit(
            Command::CreateCard {
                deck,
                markdown: String::new(),
            },
            true,
            Some(Box::new(move |result| match result {
                Ok(Outcome::Card(id)) => {
                    let command = Command::MoveCardTo {
                        card: id,
                        position: rank + u32::from(below),
                    };
                    let opener = this.clone();
                    // A command that cannot be sent is answered with a refusal: this always runs.
                    this.bridge.submit(
                        command,
                        true,
                        Some(Box::new(move |moved| {
                            if let Err(error) = moved {
                                sidebar.refuse(crate::logging::describe(&error));
                            }
                            opener.show_new(id, &ticket);
                        })),
                    );
                }
                Ok(_) => {}
                Err(error) => sidebar.refuse(crate::logging::describe(&error)),
            })),
        );
    }

    /// A card opens as a modal with no save carried over.
    fn reset_view(&self) {
        self.forget_save();
        self.editor_modal_open.set(false);
        self.presentation.set(EditorPresentation::Modal);
        // The draft is now another card's, so the inline editor loads its own again.
        self.inline_asked.set(None);
        self.bridge.rearm_draft_notice();
    }

    /// The last save was another card's: its message goes, and a late answer is told by toast.
    fn forget_save(&self) {
        self.save_error.set(None);
        self.save_in_flight.set(false);
        self.leave_after_save.set(false);
        self.save_number.set(self.save_number.get() + 1);
    }

    /// Asks the store for the card's review history; the drawer shows it when it arrives.
    fn load_history(&self, id: Id) {
        let history = self.history;
        // The last card's rows must not show under this one while its own are on the way.
        history.set(Vec::new());
        self.bridge.submit(
            Command::History { card: id },
            false,
            Some(Box::new(move |result| {
                if let Ok(Outcome::History { rows, .. }) = result {
                    history.set(rows);
                }
            })),
        );
    }

    /// Opens a card just created: no draft to load, nothing pending. A card the user no longer waits
    /// for stays in the library unopened.
    fn show_new(&self, id: Id, ticket: &Ticket) {
        if !self.navigator.is_current(ticket) {
            return;
        }
        self.reset_view();
        self.history.set(Vec::new());
        self.hold(id, None, None);
        self.screen.set(Screen::Editor(id));
    }

    /// Renders the editor for `id`, or runs `fallback` if the card disappeared from the snapshot.
    pub(super) fn render(&self, id: Id, fallback: impl FnOnce() -> AnyElement) -> AnyElement {
        self.build(id, false, fallback)
    }

    /// The editor inside a page, for the chosen card. It never changes the screen: the stored draft
    /// is loaded once per card, and nothing shows until it has arrived.
    pub(super) fn render_inline(&self, id: Id) -> AnyElement {
        // Under the modal the page shows the card read-only, so the open editor alone has the keys.
        if matches!(self.screen.get_untracked(), Screen::Editor(_)) {
            let markdown = self.snapshot_signal.with(|snapshot| {
                let card = snapshot.cards.iter().find(|card| card.id == id);
                card.map(|card| card.markdown.clone()).unwrap_or_default()
            });
            return crate::pages::notebook::sides_view(&markdown, &self.attachments).into_element();
        }
        if self.inline_asked.get() != Some(id) {
            if self.editor_modal_open.get_untracked() {
                self.editor_modal_open.set(false);
            }
            self.inline_asked.set(Some(id));
            self.inline_ready.set(None);
            self.forget_save();
            self.bridge.rearm_draft_notice();
            self.load_history(id);
            let this = self.clone();
            self.load_drafts(id, move |text, rows| {
                // A newer choice or a modal open has taken the draft since: drop this answer.
                if this.inline_asked.get() == Some(id) {
                    this.hold(id, text, rows);
                    this.inline_ready.set(Some(id));
                }
            });
        }
        if self.inline_ready.get() != Some(id) {
            return view().into_element();
        }
        self.build(id, true, || view().into_element())
    }

    fn build(&self, id: Id, inline: bool, fallback: impl FnOnce() -> AnyElement) -> AnyElement {
        // A rebuilt editor has lost its open question, and the jump that raised it goes with it. A
        // save in flight still answers for that jump.
        if !inline && !self.save_in_flight.get_untracked() {
            self.navigator.stayed();
        }
        let find = move |snapshot: &Snapshot| -> Option<Shown> {
            let card = snapshot
                .cards
                .iter()
                .find(|card| card.id == id && card.trashed_at.is_none())?;
            let decks: Vec<DeckChoice> = snapshot
                .decks
                .iter()
                .filter(|deck| !deck.archived || deck.id == card.deck)
                .map(|deck| DeckChoice {
                    id: deck.id,
                    name: deck.name.clone().into(),
                })
                .collect();
            Some((
                card.clone(),
                decks,
                both_ways(snapshot, card),
                snapshot.settings.preview_font_size,
            ))
        };
        let snapshot_signal = self.snapshot_signal;
        // Only these build the editor again. It follows everything else in place, so a save or any
        // other write leaves the keyboard and the caret where they are.
        let frame = computed(move || {
            snapshot_signal.with(|snapshot| find(snapshot).map(|(card, ..)| frame_of(&card)))
        });
        let (Some(_), Some(first)) = (frame.get(), snapshot_signal.with_untracked(find)) else {
            // The card went away under the editor. The effect above moves the screen back; until
            // that runs, show the library rather than nothing.
            return fallback();
        };
        let templated = first.0.template.is_some();
        let last = RefCell::new(first);
        let shown = computed(move || {
            if let Some(now) = snapshot_signal.with(find) {
                last.replace(now);
            }
            last.borrow().clone()
        });
        let template = move || {
            shown.with(|(card, ..)| {
                card.template.as_ref().map(|text| Template {
                    text: text.clone(),
                    fields: asked_fields(text, &card.fields),
                    deck: None,
                    keeps_text: card.typed,
                })
            })
        };
        let answers = self.mask_answers;
        // A mask moved by a key still down when the editor goes away, however it goes.
        let held = Rc::new(Cell::new(None::<editor::MaskMoved>));
        if inline {
            self.inline_shown.set(Some(id));
        }
        cleanup({
            let (held, this) = (Rc::clone(&held), self.clone());
            move || {
                if inline && this.inline_shown.get_untracked() == Some(id) {
                    this.inline_shown.set(None);
                }
                if let Some(moved) = held.take() {
                    this.move_mask(id, moved);
                }
            }
        });
        let draft_version = self.draft_version;
        let draft = {
            let held = Rc::clone(&self.draft);
            move || {
                draft_version.get();
                let held = held.borrow();
                let (_, text) = held
                    .as_ref()
                    .filter(|(card, _)| !templated && *card == id)?;
                Some(SharedString::from(text.clone()))
            }
        };
        let fields_draft = {
            let held = Rc::clone(&self.fields);
            move || {
                draft_version.get();
                let held = held.borrow();
                let (_, rows) = held.as_ref().filter(|(card, _)| templated && *card == id)?;
                Some(template_fields(rows))
            }
        };
        let send_save = self.save_dispatcher(id);
        let save_error = self.save_error;
        let (presentation, mode, info_open) = (self.presentation, self.mode, self.info_open);
        let history = self.history;
        let link = |card: &typr_core::model::CardRef| CardRef {
            id: card.id,
            name: card.name.clone(),
        };
        let opener = self.clone();
        let expander = self.clone();
        let resetter = self.clone();
        // Counted from here and not from the mount, which may come after the next request.
        let leave_request = self.navigator.leave_request();
        let answered = leave_request.get_untracked();
        let editor_modal_open = self.editor_modal_open;
        editor::editor()
            .presentation(if inline {
                EditorPresentation::Inline
            } else {
                presentation.get_untracked()
            })
            .mode(mode.get_untracked())
            .decks(move || shown.with(|(_, decks, ..)| decks.clone()))
            .deck(move || shown.with(|(card, ..)| Some(card.deck)))
            .pinned(move || shown.with(|(card, ..)| card.pinned))
            .reversed(move || shown.with(|(_, _, reversed, _)| *reversed))
            .info_open(move || info_open.get())
            .inspector(move || {
                // Only this card's rows: the last card's may still be in the signal.
                let history = history.with(|rows| {
                    rows.iter()
                        .filter(|row| row.card == id)
                        .map(record_of)
                        .collect()
                });
                shown.with(|(card, ..)| {
                    Some(Inspector {
                        tags: card.tags.clone(),
                        pinned: card.pinned,
                        reverse: card.reverse,
                        references: card.references.iter().map(link).collect(),
                        backlinks: card.backlinks.iter().map(link).collect(),
                        history,
                    })
                })
            })
            .preview_font_size(move || shown.with(|(.., size)| *size))
            .fields_draft(fields_draft)
            .leave_request(move || leave_request.get() - answered)
            .blocked(self.overlay_open)
            .overlay_dismissed_ms(self.overlay_dismissed_ms)
            .on_mode(move |chosen: &EditorMode| mode.set(*chosen))
            .on_toggle_expand(move || {
                if inline {
                    // A page's editor has no larger size of its own: the card opens full screen.
                    expander.open_as(id, EditorPresentation::FullScreen);
                    return;
                }
                editor_modal_open.set(false);
                presentation.update(|shown| {
                    *shown = if *shown == EditorPresentation::Modal {
                        EditorPresentation::FullScreen
                    } else {
                        EditorPresentation::Modal
                    }
                });
            })
            .on_toggle_info(move || info_open.update(|open| *open = !*open))
            .on_fields({
                let bridge = self.bridge.clone();
                let fields = Rc::clone(&self.fields);
                let draft_version = self.draft_version;
                move |values: &editor::FieldValues| {
                    save_error.set(None);
                    let rows = rows_of(values);
                    *fields.borrow_mut() = Some((id, rows.clone()));
                    draft_version.update(|v| *v += 1);
                    bridge.quiet_apply(Command::SetFieldDraft {
                        card: id,
                        fields: Some(rows),
                    });
                }
            })
            .on_move({
                let bridge = self.bridge.clone();
                let (draft, fields) = (Rc::clone(&self.draft), Rc::clone(&self.fields));
                move |deck: &Id| {
                    // Under a template the source is read-only: what was typed would be out of reach.
                    let hides_text = snapshot_signal.with_untracked(|snapshot| {
                        let card = snapshot.cards.iter().find(|card| card.id == id);
                        card.is_some_and(|card| {
                            card.template.is_none()
                                && unsaved(card, &draft.borrow(), &fields.borrow())
                        }) && deck_templated(snapshot, *deck)
                    });
                    if hides_text {
                        bridge.say("Not moved: save or discard your changes first.");
                        return;
                    }
                    let teller = bridge.clone();
                    bridge.submit(
                        Command::MoveCard { id, deck: *deck },
                        true,
                        Some(Box::new(move |result| {
                            if let Err(error) = result {
                                teller.tell("Not moved", &error);
                            }
                        })),
                    );
                }
            })
            .on_set_pinned({
                let bridge = self.bridge.clone();
                move |pinned: &bool| {
                    bridge.apply(Command::SetPinned {
                        card: id,
                        pinned: *pinned,
                    });
                }
            })
            .on_set_reverse({
                let bridge = self.bridge.clone();
                move |reverse: &Option<bool>| {
                    bridge.apply(Command::SetCardReverse {
                        card: id,
                        reverse: *reverse,
                    });
                }
            })
            .on_set_tags({
                let bridge = self.bridge.clone();
                move |tags: &Vec<String>| {
                    bridge.apply(Command::SetTags {
                        card: id,
                        tags: tags.clone(),
                    });
                }
            })
            .on_open_card(move |card: &Id| {
                let (opener, card) = (opener.clone(), *card);
                opener.navigator().leave_then(move || opener.open(card));
            })
            .on_reset_history(move |keys: &Vec<String>| resetter.reset_history(id, keys))
            .on_modal_change(move |open: &bool| editor_modal_open.set(*open))
            .on_archive({
                let this = self.clone();
                move || {
                    editor_modal_open.set(false);
                    tracing::info!(card = id, "archiving card from editor");
                    let done = this.clone();
                    this.bridge.submit(
                        Command::ArchiveCard { id, archived: true },
                        true,
                        Some(Box::new(move |result| match result {
                            // Another card may be open by now, or none: a page's editor.
                            Ok(_) if done.is_open(id) => done.leave(),
                            Ok(_) => {}
                            Err(error) => done.bridge.tell("Not archived", &error),
                        })),
                    );
                }
            })
            .saved(move || shown.with(|(card, ..)| SharedString::from(card.markdown.clone())))
            .draft(draft)
            .template(template)
            .diagram(move || shown.with(|(card, ..)| diagram_of(card)))
            .attachments(self.attachments.to_string_lossy().to_string())
            .save_error(move || save_error.get())
            .on_save({
                let send_save = send_save.clone();
                move |saved: &editor::CardText| {
                    send_save(Command::SaveCard {
                        id,
                        markdown: saved.text.clone(),
                    });
                }
            })
            .on_save_fields(move |saved: &editor::FieldValues| {
                send_save(Command::SetFields {
                    card: id,
                    fields: rows_of(saved),
                });
            })
            .on_draft({
                let bridge = self.bridge.clone();
                let draft_ref = Rc::clone(&self.draft);
                let draft_version = self.draft_version;
                move |draft: &editor::CardText| {
                    save_error.set(None);
                    *draft_ref.borrow_mut() = Some((id, draft.text.clone()));
                    draft_version.update(|v| *v += 1);
                    bridge.quiet_apply(Command::SetDraft {
                        card: id,
                        text: Some(draft.text.clone()),
                    });
                }
            })
            .on_leave({
                let this = self.clone();
                move || {
                    if inline {
                        return;
                    }
                    editor_modal_open.set(false);
                    if this.save_in_flight.get_untracked() {
                        this.leave_after_save.set(true);
                    } else if save_error.get_untracked().is_none() {
                        this.leave();
                    } else {
                        this.navigator.stayed();
                    }
                }
            })
            .on_stay({
                let navigator = self.navigator.clone();
                move || navigator.stayed()
            })
            .on_discard({
                let this = self.clone();
                move || {
                    tracing::debug!(card = id, "discarding card draft");
                    // Discarding drops the stored drafts, so the next open is the card.
                    this.drop_drafts(id);
                    this.leave();
                }
            })
            .on_delete({
                let this = self.clone();
                move || {
                    editor_modal_open.set(false);
                    tracing::info!(card = id, "trashing card from editor");
                    let done = this.clone();
                    this.bridge.submit(
                        Command::TrashCard { id },
                        true,
                        Some(Box::new(move |result| match result {
                            Ok(_) => {
                                done.drop_drafts(id);
                                if done.is_open(id) {
                                    done.leave();
                                }
                            }
                            // The card stays open, and so does what was typed into it.
                            Err(error) => done.bridge.tell("Not deleted", &error),
                        })),
                    );
                }
            })
            .on_add_mask({
                let bridge = self.bridge.clone();
                move |added: &editor::MaskAdded| {
                    let mask = added.mask;
                    bridge.apply(Command::AddMask {
                        card: id,
                        group: (mask.group != 0).then_some(mask.group),
                        rect: MaskRect::new(mask.x, mask.y, mask.w, mask.h),
                    });
                }
            })
            .mask_answers(move || answers.get())
            .on_move_mask({
                let this = self.clone();
                move |moved: &editor::MaskMoved| this.move_mask(id, *moved)
            })
            .on_hold_mask({
                let held = Rc::clone(&held);
                move |mask: &editor::MaskHeld| held.set(mask.held)
            })
            .on_remove_mask({
                let bridge = self.bridge.clone();
                move |removed: &editor::MaskRemoved| {
                    let mask = removed.mask;
                    bridge.apply(Command::RemoveMask {
                        card: id,
                        rect: MaskRect::new(mask.x, mask.y, mask.w, mask.h),
                    });
                }
            })
            .on_merge_masks({
                let bridge = self.bridge.clone();
                move |merged: &editor::GroupMerge| {
                    bridge.apply(Command::MergeMasks {
                        card: id,
                        group: merged.group,
                        rects: merged
                            .rects
                            .iter()
                            .map(|rect| MaskRect::new(rect.x, rect.y, rect.w, rect.h))
                            .collect(),
                    });
                }
            })
            .on_remove_mask_group({
                let bridge = self.bridge.clone();
                move |masked: &editor::MaskGroup| {
                    bridge.apply(Command::RemoveMaskGroup {
                        card: id,
                        group: masked.group,
                    });
                }
            })
            .on_clear_diagram({
                let bridge = self.bridge.clone();
                move || {
                    editor_modal_open.set(false);
                    bridge.apply(Command::ClearDiagram { card: id });
                }
            })
            .on_start_diagram({
                let bridge = self.bridge.clone();
                move |started: &editor::DiagramStart| {
                    bridge.apply(Command::SetDiagram {
                        card: id,
                        image: started.name.clone(),
                        caption: String::new(),
                    });
                }
            })
            .into_element()
    }

    /// Resets the history of each prompt key, then reloads what the drawer shows. A refusal is told
    /// in a toast and the history is reloaded all the same, so the drawer never lies.
    fn reset_history(&self, card: Id, keys: &[String]) {
        for key in keys {
            let this = self.clone();
            self.bridge.submit(
                Command::ResetHistory {
                    card,
                    key: key.clone(),
                },
                true,
                Some(Box::new(move |result| {
                    if let Err(error) = result {
                        this.bridge.tell("History not reset", &error);
                    }
                    this.load_history(card);
                })),
            );
        }
    }

    fn save_dispatcher(&self, id: Id) -> Rc<dyn Fn(Command)> {
        let this = self.clone();
        Rc::new(move |command: Command| {
            this.save_in_flight.set(true);
            this.save_error.set(None);
            this.save_number.set(this.save_number.get() + 1);
            let (number, sent) = (this.save_number.get(), this.typed());
            let done = this.clone();
            this.bridge.submit(
                command,
                true,
                Some(Box::new(move |result| {
                    if done.save_number.get() != number {
                        if let Err(error) = result {
                            done.bridge.tell("Not saved", &error);
                        }
                        return;
                    }
                    done.save_in_flight.set(false);
                    let leaving = done.leave_after_save.replace(false);
                    match result {
                        Ok(_) => {
                            tracing::info!("card saved");
                            // The save dropped the stored drafts. Each edit typed since was sent
                            // after it, and the store works in order, so the newer text is stored.
                            let newer = done.typed() != sent;
                            if !newer {
                                done.drop_drafts(id);
                            }
                            if done.is_open(id) && (leaving || done.navigator.is_waiting()) {
                                if newer {
                                    // The question was about the text sent: it is asked again.
                                    done.navigator.request_leave();
                                } else {
                                    // A jump made while the save ran needs no question now.
                                    done.leave();
                                }
                            }
                        }
                        Err(error) => {
                            // A refused save keeps the user here, so a later Close must not follow
                            // a jump made while it ran. An open question then leads back.
                            if done.is_open(id) {
                                done.navigator.stayed();
                            }
                            done.save_error.set(Some(
                                format!("Not saved: {}", crate::logging::describe(&error)).into(),
                            ));
                        }
                    }
                })),
            );
        })
    }

    fn is_open(&self, id: Id) -> bool {
        matches!(self.screen.get_untracked(), Screen::Editor(open) if open == id)
    }
}
