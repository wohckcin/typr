//! Card editor opening, draft loading, save-then-leave coordination, and editor view wiring.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::library::deck_for_new_card;
use typr_core::model::{CardKind, Grade, Id, MaskRect, ReviewRow, Snapshot};
use typr_core::store::{Command, Outcome};

use crate::components::sidebar::Sidebar;
use crate::pages::editor::{
    self, CardRef, Cover, DeckChoice, Diagram, EditorMode, EditorPresentation, Inspector, Template,
    TemplateField,
};
use crate::pages::grid::both_ways;
use crate::pages::history::{Record, when};
use crate::pages::library::deck_rank;

use super::screen::{Screen, screen_for_key};
use super::store_bridge::StoreBridge;

/// Template field values as name and value pairs.
type FieldRows = Vec<(String, String)>;

/// A history row as the drawer shows it.
fn record_of(row: &ReviewRow) -> Record {
    let due = row
        .due_at
        .and_then(crate::pages::table::day)
        .unwrap_or_else(|| "-".to_owned());
    Record::new(row.phase.as_str(), row.grade.as_str(), when(row.at), due)
        .keyed(row.key.clone(), row.grade == Grade::Remembered)
}

/// Coordinates opening, creating, drafting, and saving cards in the editor over the store worker.
#[derive(Clone)]
pub(super) struct EditorController {
    bridge: StoreBridge,
    snapshot_signal: Signal<Snapshot>,
    screen: Signal<Screen>,
    sidebar: Sidebar,
    attachments: PathBuf,
    /// The stored draft and the card it is for: an editor shows only its own card's draft.
    draft: Rc<RefCell<Option<(Id, String)>>>,
    /// Bumped whenever `draft` or `fields` changes so reactive menu state tracks save eligibility.
    draft_version: Signal<u32>,
    save_error: Signal<Option<SharedString>>,
    save_in_flight: Signal<bool>,
    leave_after_save: Rc<Cell<bool>>,
    /// How the open card is shown; resets to a modal on every open.
    presentation: Signal<EditorPresentation>,
    /// The source, the split or the preview; kept for the session.
    mode: Signal<EditorMode>,
    info_open: Signal<bool>,
    /// The open card's review history, loaded when it opens and after a reset.
    history: Signal<Vec<ReviewRow>>,
    /// Template field values typed and not saved, and their card, so a remount keeps them.
    fields: Rc<RefCell<Option<(Id, FieldRows)>>>,
    /// Counts the modal's attempts to close, which the editor answers through its leave guard.
    leave_request: Signal<u32>,
    /// The card whose draft the inline editor has asked the store for; the draft Rc is that card's.
    inline_asked: Rc<Cell<Option<Id>>>,
    /// The card whose stored draft has arrived for the inline editor.
    inline_ready: Signal<Option<Id>>,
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
        self.leave_request.update(|asked| *asked += 1);
    }

    /// Toggles the open card's info/history drawer.
    pub(super) fn toggle_info(&self) {
        self.info_open.update(|open| *open = !*open);
    }

    /// Returns whether the open `Screen::Editor` currently has valid, unsaved edits ready to save.
    pub(super) fn can_save(&self, snapshot: &Snapshot) -> bool {
        self.draft_version.get();
        if self.save_in_flight.get() {
            return false;
        }
        let Screen::Editor(id) = self.screen.get() else {
            return false;
        };
        self.pending_save(id, snapshot).is_some()
    }

    /// Saves any pending valid draft or field edits on the card currently open in `Screen::Editor`.
    pub(super) fn save_active(&self) {
        if self.save_in_flight.get_untracked() {
            return;
        }
        let Screen::Editor(id) = self.screen.get_untracked() else {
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
            return (rows != card.fields).then_some(Command::SetFields {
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        bridge: StoreBridge,
        snapshot_signal: Signal<Snapshot>,
        screen: Signal<Screen>,
        sidebar: Sidebar,
        attachments: PathBuf,
        overlay_open: Memo<bool>,
        editor_modal_open: Signal<bool>,
        overlay_dismissed_ms: Signal<Option<i64>>,
    ) -> Self {
        let controller = Self {
            bridge,
            snapshot_signal,
            screen,
            sidebar,
            attachments,
            draft: Rc::new(RefCell::new(None)),
            draft_version: signal(0),
            save_error: signal(None::<SharedString>),
            save_in_flight: signal(false),
            leave_after_save: Rc::new(Cell::new(false)),
            presentation: signal(EditorPresentation::Modal),
            mode: signal(EditorMode::Split),
            info_open: signal(false),
            history: signal(Vec::new()),
            fields: Rc::new(RefCell::new(None)),
            leave_request: signal(0),
            inline_asked: Rc::new(Cell::new(None)),
            inline_ready: signal(None),
            overlay_open,
            editor_modal_open,
            overlay_dismissed_ms,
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
        effect(move || {
            if let Screen::Editor(id) = screen.get()
                && snapshot_signal.with(|snapshot| {
                    !snapshot
                        .cards
                        .iter()
                        .any(|card| card.id == id && card.trashed_at.is_none())
                })
            {
                screen.set(screen_for_key(
                    untracked(|| sidebar.selected_key()).as_ref(),
                ));
            }
        });
        controller
    }

    fn return_screen(&self) -> Screen {
        screen_for_key(untracked(|| self.sidebar.selected_key()).as_ref())
    }

    /// Opens a card in the editor after loading any stored draft from the store worker.
    pub(super) fn open(&self, id: Id) {
        self.open_as(id, EditorPresentation::Modal);
    }

    fn open_as(&self, id: Id, shown: EditorPresentation) {
        tracing::debug!(card = id, "opening card in editor");
        self.reset_view();
        self.load_history(id);
        self.save_error.set(None);
        self.save_in_flight.set(false);
        self.leave_after_save.set(false);
        let draft_done = Rc::clone(&self.draft);
        let draft_version = self.draft_version;
        let screen = self.screen;
        let presentation = self.presentation;
        let save_error = self.save_error;
        let sent = self.bridge.submit(
            Command::Draft { card: id },
            false,
            Some(Box::new(move |result| {
                let loaded = match result {
                    Ok(Outcome::Draft(text)) => text,
                    Ok(_) => None,
                    Err(error) => {
                        // The saved card is intact, so the editor opens without the draft and says so.
                        let why = crate::logging::describe(&error);
                        tracing::warn!(card = id, error = %why, "draft load refused");
                        save_error.set(Some(why.into()));
                        None
                    }
                };
                *draft_done.borrow_mut() = loaded.map(|text| (id, text));
                draft_version.update(|v| *v += 1);
                presentation.set(shown);
                screen.set(Screen::Editor(id));
            })),
        );
        if sent.is_none() {
            *self.draft.borrow_mut() = None;
            self.draft_version.update(|v| *v += 1);
            self.presentation.set(shown);
            self.screen.set(Screen::Editor(id));
        }
    }

    /// Creates a blank card in the active deck and opens it in the editor.
    pub(super) fn new_card(&self, sidebar: Sidebar) {
        let Some(deck) = deck_for_new_card(
            &self.snapshot_signal.get_untracked(),
            sidebar
                .selected_key()
                .as_deref()
                .and_then(crate::components::sidebar::deck_of_key),
        ) else {
            return;
        };
        tracing::info!(deck, "creating new card");
        let this = self.clone();
        self.bridge.submit(
            Command::CreateCard {
                deck,
                markdown: String::new(),
            },
            true,
            Some(Box::new(move |result| match result {
                Ok(Outcome::Card(id)) => this.show_new(id),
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
                    let sent = this.bridge.submit(
                        command,
                        true,
                        Some(Box::new(move |moved| {
                            if let Err(error) = moved {
                                sidebar.refuse(crate::logging::describe(&error));
                            }
                            opener.show_new(id);
                        })),
                    );
                    if sent.is_none() {
                        this.show_new(id);
                    }
                }
                Ok(_) => {}
                Err(error) => sidebar.refuse(crate::logging::describe(&error)),
            })),
        );
    }

    /// A card opens as a modal with no unsaved field values carried over.
    fn reset_view(&self) {
        self.editor_modal_open.set(false);
        self.presentation.set(EditorPresentation::Modal);
        *self.fields.borrow_mut() = None;
        self.draft_version.update(|v| *v += 1);
        // The draft is now another card's, so the inline editor loads its own again.
        self.inline_asked.set(None);
        self.bridge.rearm_draft_notice();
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

    /// Opens a card just created: no draft to load, nothing pending.
    fn show_new(&self, id: Id) {
        self.reset_view();
        self.history.set(Vec::new());
        *self.draft.borrow_mut() = None;
        self.draft_version.update(|v| *v += 1);
        self.save_error.set(None);
        self.save_in_flight.set(false);
        self.leave_after_save.set(false);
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
            return crate::pages::notebook::sides_view(&markdown).into_element();
        }
        if self.inline_asked.get() != Some(id) {
            if self.editor_modal_open.get_untracked() {
                self.editor_modal_open.set(false);
            }
            self.inline_asked.set(Some(id));
            self.inline_ready.set(None);
            self.bridge.rearm_draft_notice();
            self.load_history(id);
            let (draft, ready, asked, draft_version) = (
                Rc::clone(&self.draft),
                self.inline_ready,
                Rc::clone(&self.inline_asked),
                self.draft_version,
            );
            let load = move |text: Option<String>| {
                // A newer choice or a modal open has taken the draft since: drop this answer.
                if asked.get() == Some(id) {
                    *draft.borrow_mut() = text.map(|text| (id, text));
                    draft_version.update(|v| *v += 1);
                    ready.set(Some(id));
                }
            };
            let done = load.clone();
            let sent = self.bridge.submit(
                Command::Draft { card: id },
                false,
                Some(Box::new(move |result| {
                    done(match result {
                        Ok(Outcome::Draft(text)) => text,
                        _ => None,
                    })
                })),
            );
            if sent.is_none() {
                load(None);
            }
        }
        if self.inline_ready.get() != Some(id) {
            return view().into_element();
        }
        self.build(id, true, || view().into_element())
    }

    fn build(&self, id: Id, inline: bool, fallback: impl FnOnce() -> AnyElement) -> AnyElement {
        let found = self.snapshot_signal.with(|snapshot| {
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
        });
        let Some((card, decks, reversed, preview_font_size)) = found else {
            // The card went away under the editor. The effect above moves the screen back; until
            // that runs, show the library rather than nothing.
            return fallback();
        };
        let template = card.template.as_ref().map(|text| Template {
            text: text.clone(),
            fields: card
                .fields
                .iter()
                .map(|(name, value)| TemplateField {
                    name: name.clone(),
                    value: value.clone(),
                    computed: false,
                })
                .collect(),
            deck: None,
        });
        let diagram = (card.kind == CardKind::Diagram).then(|| Diagram {
            image: card.image.clone().unwrap_or_default(),
            caption: card.caption.clone().unwrap_or_default(),
            rows: card.masks.iter().map(Cover::of).collect(),
        });
        let draft = self.draft.borrow().clone().filter(|(card, _)| *card == id);
        let send_save = self.save_dispatcher(id);
        let save_error = self.save_error;
        let fields_draft = self
            .fields
            .borrow()
            .clone()
            .filter(|(card, _)| *card == id)
            .map(|(_, rows)| {
                rows.into_iter()
                    .map(|(name, value)| TemplateField::new(name, value))
                    .collect::<Vec<_>>()
            });
        let (presentation, mode, info_open) = (self.presentation, self.mode, self.info_open);
        let history = self.history;
        let link = |card: &typr_core::model::CardRef| CardRef {
            id: card.id,
            name: card.name.clone(),
        };
        let details = Inspector {
            tags: card.tags.clone(),
            pinned: card.pinned,
            reverse: card.reverse,
            references: card.references.iter().map(link).collect(),
            backlinks: card.backlinks.iter().map(link).collect(),
            history: Vec::new(),
        };
        let opener = self.clone();
        let expander = self.clone();
        let resetter = self.clone();
        let leave_request = self.leave_request;
        let editor_modal_open = self.editor_modal_open;
        editor::editor()
            .presentation(if inline {
                EditorPresentation::Inline
            } else {
                presentation.get_untracked()
            })
            .mode(mode.get_untracked())
            .decks(decks)
            .deck(Some(card.deck))
            .pinned(card.pinned)
            .reversed(reversed)
            .info_open(move || info_open.get())
            .inspector(move || {
                let mut shown = details.clone();
                // Only this card's rows: the last card's may still be in the signal.
                shown.history = history.with(|rows| {
                    rows.iter()
                        .filter(|row| row.card == id)
                        .map(record_of)
                        .collect()
                });
                Some(shown)
            })
            .preview_font_size(preview_font_size)
            .fields_draft(fields_draft)
            .leave_request(move || leave_request.get())
            .blocked(self.overlay_open)
            .overlay_dismissed_ms(self.overlay_dismissed_ms)
            .on_mode(move |chosen: &EditorMode| mode.set(*chosen))
            .on_toggle_expand(move || {
                if inline {
                    // A page's editor has no larger size of its own: the card opens full screen,
                    // keeping its unsaved field values, which only live here.
                    let kept = expander.fields.borrow_mut().take();
                    expander.open_as(id, EditorPresentation::FullScreen);
                    *expander.fields.borrow_mut() = kept;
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
                let fields = Rc::clone(&self.fields);
                let draft_version = self.draft_version;
                move |values: &editor::FieldValues| {
                    *fields.borrow_mut() = Some((
                        id,
                        values
                            .fields
                            .iter()
                            .map(|field| (field.name.clone(), field.value.clone()))
                            .collect(),
                    ));
                    draft_version.update(|v| *v += 1);
                }
            })
            .on_move({
                let bridge = self.bridge.clone();
                move |deck: &Id| {
                    bridge.submit(
                        Command::MoveCard { id, deck: *deck },
                        true,
                        Some(Box::new(move |result| {
                            if let Err(error) = result {
                                save_error.set(Some(
                                    format!("Not moved: {}", crate::logging::describe(&error))
                                        .into(),
                                ));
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
            .on_open_card(move |card: &Id| opener.open(*card))
            .on_reset_history(move |keys: &Vec<String>| resetter.reset_history(id, keys))
            .on_modal_change(move |open: &bool| editor_modal_open.set(*open))
            .on_archive({
                let bridge = self.bridge.clone();
                let screen = self.screen;
                let this = self.clone();
                move || {
                    editor_modal_open.set(false);
                    tracing::info!(card = id, "archiving card from editor");
                    let this = this.clone();
                    bridge.submit(
                        Command::ArchiveCard { id, archived: true },
                        true,
                        Some(Box::new(move |result| match result {
                            Ok(_) => screen.set(this.return_screen()),
                            Err(error) => save_error.set(Some(
                                format!("Not archived: {}", crate::logging::describe(&error))
                                    .into(),
                            )),
                        })),
                    );
                }
            })
            .saved(card.markdown.clone())
            .draft(draft.map(|(_, text)| SharedString::from(text)))
            .template(template)
            .diagram(diagram)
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
                    fields: saved
                        .fields
                        .iter()
                        .map(|field| (field.name.clone(), field.value.clone()))
                        .collect(),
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
                let save_in_flight = self.save_in_flight;
                let leave_after_save = Rc::clone(&self.leave_after_save);
                let screen = self.screen;
                let this = self.clone();
                move || {
                    if inline {
                        return;
                    }
                    editor_modal_open.set(false);
                    if save_in_flight.get_untracked() {
                        leave_after_save.set(true);
                    } else if save_error.get_untracked().is_none() {
                        screen.set(this.return_screen());
                    }
                }
            })
            .on_discard({
                let bridge = self.bridge.clone();
                let draft_ref = Rc::clone(&self.draft);
                let fields = Rc::clone(&self.fields);
                let draft_version = self.draft_version;
                let screen = self.screen;
                let this = self.clone();
                move || {
                    editor_modal_open.set(false);
                    tracing::debug!(card = id, "discarding card draft");
                    // Discarding drops the stored draft, so the next open is the card.
                    *draft_ref.borrow_mut() = None;
                    *fields.borrow_mut() = None;
                    draft_version.update(|v| *v += 1);
                    bridge.quiet_apply(Command::SetDraft {
                        card: id,
                        text: None,
                    });
                    screen.set(this.return_screen());
                }
            })
            .on_delete({
                let bridge = self.bridge.clone();
                let draft_ref = Rc::clone(&self.draft);
                let draft_version = self.draft_version;
                let leave_after_save = Rc::clone(&self.leave_after_save);
                let screen = self.screen;
                let this = self.clone();
                move || {
                    editor_modal_open.set(false);
                    tracing::info!(card = id, "trashing card from editor");
                    *draft_ref.borrow_mut() = None;
                    draft_version.update(|v| *v += 1);
                    save_error.set(None);
                    leave_after_save.set(false);
                    bridge.quiet_apply(Command::SetDraft {
                        card: id,
                        text: None,
                    });
                    let this = this.clone();
                    bridge.submit(
                        Command::TrashCard { id },
                        true,
                        Some(Box::new(move |result| match result {
                            Ok(_) => screen.set(this.return_screen()),
                            Err(error) => save_error.set(Some(
                                format!("Not deleted: {}", crate::logging::describe(&error)).into(),
                            )),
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
                        group: mask.group,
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
    /// beside the toolbar and the history is reloaded all the same, so the drawer never lies.
    fn reset_history(&self, card: Id, keys: &[String]) {
        for key in keys {
            let this = self.clone();
            let save_error = self.save_error;
            self.bridge.submit(
                Command::ResetHistory {
                    card,
                    key: key.clone(),
                },
                true,
                Some(Box::new(move |result| {
                    if let Err(error) = result {
                        save_error.set(Some(
                            format!("History not reset: {}", crate::logging::describe(&error))
                                .into(),
                        ));
                    }
                    this.load_history(card);
                })),
            );
        }
    }

    fn save_dispatcher(&self, id: Id) -> Rc<dyn Fn(Command)> {
        let bridge = self.bridge.clone();
        let save_in_flight = self.save_in_flight;
        let leave_after_save = Rc::clone(&self.leave_after_save);
        let draft_ref = Rc::clone(&self.draft);
        let fields = Rc::clone(&self.fields);
        let draft_version = self.draft_version;
        let save_error = self.save_error;
        let screen = self.screen;
        let this = self.clone();
        Rc::new(move |command: Command| {
            save_in_flight.set(true);
            save_error.set(None);
            let save_in_flight_done = save_in_flight;
            let leave_after_save_done = Rc::clone(&leave_after_save);
            let draft_done = Rc::clone(&draft_ref);
            let fields_done = Rc::clone(&fields);
            let this = this.clone();
            bridge.submit(
                command,
                true,
                Some(Box::new(move |result| {
                    save_in_flight_done.set(false);
                    match result {
                        Ok(_) => {
                            tracing::info!("card saved");
                            // Another card's unsaved work, opened since, stays.
                            if draft_done
                                .borrow()
                                .as_ref()
                                .is_some_and(|(card, _)| *card == id)
                            {
                                *draft_done.borrow_mut() = None;
                                draft_version.update(|v| *v += 1);
                            }
                            if fields_done
                                .borrow()
                                .as_ref()
                                .is_some_and(|(card, _)| *card == id)
                            {
                                *fields_done.borrow_mut() = None;
                                draft_version.update(|v| *v += 1);
                            }
                            if leave_after_save_done.replace(false) {
                                screen.set(this.return_screen());
                            }
                        }
                        Err(error) => {
                            leave_after_save_done.set(false);
                            save_error.set(Some(
                                format!("Not saved: {}", crate::logging::describe(&error)).into(),
                            ));
                        }
                    }
                })),
            );
        })
    }
}
