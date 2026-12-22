//! The card editor: the markdown source on one side, its sides as previewed on the other.
//!
//! Saving is explicit. The screen reports the text through `on_save`; the caller writes it. A card
//! with no content is not saved: its save button is disabled.

use std::path::{Path, PathBuf};

use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::keymap::{Command, Surface, bindings_of};
use nsh_core::element::Prop;
use typr_core::content::{destination, hidden, sides};
use typr_core::error::StoreError;
use typr_core::library::has_content;
use typr_core::model::{Id, Settings};

use crate::pages::keymap::{keystroke_of, keystroke_of_chord};

use crate::ui::{
    button::{Variant, action, button, icon_button},
    editor::{self as source_editor, editor_handle, insert_at_caret},
    icons::Lucide,
    menu::{Entry, menu_of},
    resizable::editor_split,
    select::{SelectItem, select},
    size::Size,
    status::badge,
    surface::surface,
    text_view::text_view,
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
};

mod diagram;
mod dialogs;
mod events;
mod fields;
mod inspector;
mod moving;

pub use diagram::{cover_box, diagram_pane, rect_from_corners};
pub use dialogs::{
    Answer, ESCAPE_ONCE, Escape, Leaving, clear_question, escape_outcome, escape_suppressed_ms,
    leave_decision, leave_decision_with_cancel, leaving_choice, monotonic_ms,
};
pub use events::{
    CardText, Cover, DeckChoice, Diagram, DiagramStart, EditorEvent, EditorMode,
    EditorPresentation, FieldValues, GroupMerge, MaskAdded, MaskGroup, MaskHeld, MaskMoved,
    MaskRemoved, Template,
};
pub use fields::{TemplateField, field_table, same_values, template_preview};
use inspector::drawer;
pub use inspector::{CardRef, Inspector};

/// The file name a chosen picture is copied to, which is also the reference the card holds. A name
/// already in use gets `-2`, `-3`, so a second picture never replaces the first.
///
/// A copy that cannot be made is refused rather than reported: a card keeps its previous picture
/// and the caller shows why.
pub fn attach_image(source: &Path, root: &Path) -> Result<String, StoreError> {
    typr_core::transfer::attach(root, source)
}

/// The image reference written into the card: `![alt](name)`, so a card's text stays a markdown
/// image and the store copies the picture beside the library.
pub fn image_reference(alt: &str, name: &str) -> String {
    format!("![{alt}]({})", destination::write(name))
}

/// The card's text with `![alt](name)` rewritten to the absolute path under `root`, so the renderer
/// loads the copy beside the library. A reference that escapes `root` (an absolute path, a `..`
/// segment) or names nothing is left as written, which draws the renderer's placeholder.
pub fn resolve_images(markdown: &str, root: &Path) -> String {
    if root.as_os_str().is_empty() {
        return markdown.to_owned();
    }
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(at) = rest.find("![") {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(close) = after.find("](") else {
            out.push_str(after);
            return out;
        };
        let tail = &after[close + 2..];
        let Some((src, used)) = destination::read(tail) else {
            out.push_str(after);
            return out;
        };
        let inside = !src.trim().is_empty()
            && Path::new(src.trim()).is_absolute().eq(&false)
            && !Path::new(src.trim())
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir));
        out.push_str(&after[..close + 2]);
        if inside {
            out.push_str(&destination::write(
                &root.join(src.trim()).display().to_string(),
            ));
        } else {
            out.push_str(&tail[..used - 1]);
        }
        out.push(')');
        rest = &tail[used..];
    }
    out.push_str(rest);
    out
}

/// The prompts a card's text holds: one per numbered hidden-text group, the plain group as one, or
/// one for a card of two or more sides. A note holds none.
pub fn prompt_count(markdown: &str) -> usize {
    let shape = hidden::shape(markdown);
    if let hidden::Shape::Sides(sides) = &shape {
        return usize::from(sides.len() >= 2);
    }
    shape.prompt_keys().len()
}

/// Whether a card's text names any local image, and the reference of each, in order.
pub fn image_references(markdown: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = markdown;
    while let Some(at) = rest.find("![") {
        let after = &rest[at + 2..];
        let Some(close) = after.find("](") else { break };
        let tail = &after[close + 2..];
        let Some((src, used)) = destination::read(tail) else {
            break;
        };
        found.push(src.to_owned());
        rest = &tail[used..];
    }
    found
}

/// A side as its preview shows it: hidden answers masked, the rest as written.
pub fn preview_of(side: &str) -> String {
    let shape = hidden::shape(side);
    match &shape {
        hidden::Shape::Hidden { .. } => hidden::masked_all(side, &shape),
        hidden::Shape::Sides(_) => side.to_owned(),
    }
}

/// What the editor shows: the card as the store has it, and what was typed since. The text, the
/// fields' values and the card's details are followed. The template's text, its field names, the
/// diagram and the presentation are read once, so a caller builds the editor again when one of them
/// changes. The mode and the attachments' directory are only what it opens with.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct EditorProps {
    /// The card's text as last saved.
    pub saved: Prop<SharedString>,
    /// The text typed since, when a draft is held.
    pub draft: Prop<Option<SharedString>>,
    /// The template in force, when the card fills one.
    #[prop(default)]
    pub template: Prop<Option<Template>>,
    /// The diagram, when the card is one rather than text.
    #[prop(default)]
    pub diagram: Prop<Option<Diagram>>,
    /// The directory attached pictures are copied to.
    #[prop(default)]
    pub attachments: Prop<SharedString>,
    /// Why the last save was refused, shown under the Save button until the caller clears it.
    #[prop(default)]
    pub save_error: Prop<Option<SharedString>>,
    /// Where the editor is shown; Inline has no Close (its Expand opens the card full screen).
    #[prop(default)]
    pub presentation: Prop<EditorPresentation>,
    /// Which of the source and the preview it opens on.
    #[prop(default)]
    pub mode: Prop<EditorMode>,
    /// The decks the card can move to.
    #[prop(default)]
    pub decks: Prop<Vec<DeckChoice>>,
    /// The deck the card is in.
    #[prop(default)]
    pub deck: Prop<Option<Id>>,
    /// Whether the card is pinned.
    #[prop(default)]
    pub pinned: Prop<bool>,
    /// The card's own reverse choice; none follows the deck.
    #[prop(default)]
    pub reversed: Prop<bool>,
    /// Whether the card's info is open.
    #[prop(default)]
    pub info_open: Prop<bool>,
    /// What the info drawer shows; it is drawn when this is set and `info_open` is.
    #[prop(default)]
    pub inspector: Prop<Option<Inspector>>,
    /// The preview's text size in points; 0 is the settings default.
    #[prop(default)]
    pub preview_font_size: Prop<u32>,
    /// Template field values typed and not yet saved, kept by the caller across a remount.
    #[prop(default)]
    pub fields_draft: Prop<Option<Vec<TemplateField>>>,
    /// How often the caller has asked this editor to leave, bumped each time: it asks first when
    /// dirty, as Close does.
    #[prop(default)]
    pub leave_request: Prop<u32>,
    /// Whether an outer overlay currently suppresses editor keybindings.
    #[prop(default)]
    pub blocked: Prop<bool>,
    /// How many [`EditorEvent::MoveMask`] the caller has answered, written or refused. A moved
    /// mask is drawn where it was put until the count catches up, then where `diagram` has it.
    #[prop(default)]
    pub mask_answers: Prop<u32>,
    /// Monotonic timestamp (ms) when an outer overlay was last dismissed by Escape or backdrop.
    #[prop(default)]
    pub overlay_dismissed_ms: Prop<Option<i64>>,
}

/// The whole editor: the source or the diagram pane, the preview (from the template when one is in
/// force), the field table, the image action, and the Save/Discard/Stay question before leaving
/// unsaved work. Every change leaves as an [`EditorEvent`]; what no one listens for is dropped.
#[component]
pub fn Editor(props: EditorProps, cx: Scope<EditorEvent>) -> impl IntoElement {
    let saved = props.saved;
    let template = props.template.get_untracked();
    let diagram = props.diagram.get_untracked();
    let root: std::rc::Rc<PathBuf> =
        std::rc::Rc::new(PathBuf::from(props.attachments.get_untracked().to_string()));
    let mode = signal(props.mode.get_untracked());
    let leave_request = props.leave_request;
    let seen_request = std::cell::Cell::new(0);
    let presentation = props.presentation.get_untracked();
    let modal = presentation == EditorPresentation::Modal;
    // When the ask last closed by its own Escape: the same key press must not also leave.
    let cancelled_at = std::rc::Rc::new(std::cell::Cell::new(None::<std::time::Instant>));
    let prop_blocked = props.blocked;
    let overlay_dismissed_ms = props.overlay_dismissed_ms;
    let overlay_active = move || {
        prop_blocked.get_untracked()
            || escape_suppressed_ms(overlay_dismissed_ms.get_untracked(), monotonic_ms())
    };
    if let Some(diagram) = diagram {
        // The masks are followed in place, so a stored step keeps the keyboard on its mask.
        let live = props.diagram;
        let answers = props.mask_answers;
        let rows = computed(move || live.get().map(|diagram| diagram.rows).unwrap_or_default());
        effect(move || {
            let asked = leave_request.get();
            if asked != seen_request.replace(asked) {
                cx.emit(EditorEvent::Leave);
            }
        });
        // A diagram clears back to a text card, which is the only way its picture is let go; the
        // question keeps one press from throwing the rectangles away.
        let asking_clear = signal(false);
        let resetting = signal(false);
        track_modal_state(asking_clear, resetting, cx);
        // The clear question closes itself, by its button or its Escape.
        let was_asking = std::cell::Cell::new(false);
        let closed_at = cancelled_at.clone();
        effect(move || {
            let asking = asking_clear.get();
            if was_asking.replace(asking) && !asking {
                closed_at.set(Some(std::time::Instant::now()));
            }
        });
        if presentation != EditorPresentation::Inline {
            leave_on_escape(
                overlay_active,
                asking_clear,
                resetting,
                cancelled_at.clone(),
                || {},
                move || cx.emit(EditorEvent::Leave),
            );
        }
        return framed(modal)
            .p_4()
            .gap_2()
            .child(header(&props, cx, mode, view(), view(), move || {
                cx.emit(EditorEvent::Leave)
            }))
            // A page's diagram scrolls too: its columns have no height to give up.
            .child(below_header(
                presentation != EditorPresentation::Inline,
                !modal,
                view()
                    .flex_1()
                    .gap_2()
                    .child(diagram_pane(diagram, move || rows.get(), answers, cx))
                    .child(action(
                        Variant::Default,
                        "Clear the diagram…",
                        move || asking_clear.set(true),
                    )),
                drawer(
                    props.info_open,
                    props.inspector,
                    resetting,
                    move || {
                        cancelled_at.set(Some(std::time::Instant::now()));
                        resetting.set(false);
                    },
                    move |id| cx.emit(EditorEvent::OpenCard(id)),
                    cx,
                ),
            ))
            .child(clear_question(asking_clear, move || {
                cx.emit(EditorEvent::ClearDiagram);
            }))
            .into_element();
    }
    let source_handle = editor_handle();
    let asking = signal(false);
    let resetting = signal(false);
    track_modal_state(asking, resetting, cx);
    // The caller holds what is typed and lets go of it once it is saved, so the text and the fields
    // follow the caller. While the user types the two are equal and nothing under the caret moves.
    let (typed_text, typed_fields) = (props.draft, props.fields_draft);
    let held_text = move || typed_text.get().unwrap_or_else(|| saved.get()).to_string();
    let draft = signal(untracked(held_text));
    effect(move || {
        let held = held_text();
        if draft.with_untracked(|shown| *shown != held) {
            draft.set(held);
        }
    });
    let preview_template = template.clone();
    let table_template = template;
    let template_now = props.template;
    let saved_fields = computed(move || {
        template_now
            .get()
            .map(|template| {
                template
                    .fields
                    .into_iter()
                    .filter(|field| !field.computed)
                    .map(|field| (field.name, field.value))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let held_fields = move || {
        typed_fields
            .get()
            .map(|rows| rows.into_iter().map(|row| (row.name, row.value)).collect())
            .unwrap_or_else(|| saved_fields.get())
    };
    let fields = signal(untracked(held_fields));
    // Bumped when the values change other than by typing, which draws the table again.
    let refilled = signal(0_u32);
    effect(move || {
        let held = held_fields();
        if fields.with_untracked(|shown| *shown != held) {
            fields.set(held);
            refilled.update(|count| *count += 1);
        }
    });
    // Text the user wrote shows until a field changes, as the store keeps it until one is saved.
    let keeps_text = computed(move || {
        template_now.with(|now| now.as_ref().is_some_and(|template| template.keeps_text))
            && fields.with(|now| saved_fields.with(|saved| same_values(now, saved)))
    });
    let attach_error = signal(None::<SharedString>);
    let save_error = props.save_error;
    let templated = table_template.is_some();
    // Leaving asks first only when the draft or a field differs from what was saved.
    let dirty = move || {
        draft.with(|d| saved.with(|s| d.as_str() != s.as_str()))
            || fields.with(|now| saved_fields.with(|saved| !same_values(now, saved)))
    };
    // A save that ends under the open question has answered it.
    effect(move || {
        if !dirty() && asking.get_untracked() {
            asking.set(false);
            cx.emit(EditorEvent::Leave);
        }
    });
    // A templated card's text is rendered from its fields, so its fields are what Save writes.
    let emit_save = move || {
        if templated {
            let fields = fields
                .get_untracked()
                .into_iter()
                .map(|(name, value)| TemplateField::new(name, value))
                .collect();
            cx.emit(EditorEvent::SaveFields(FieldValues { fields }));
        } else {
            let text = draft.get_untracked();
            cx.emit(EditorEvent::Save(CardText { text }));
        }
    };
    // The way out: asks when dirty, leaves when clean. Close, Escape and the caller's request all take it.
    let request_leave = move || {
        if dirty() {
            asking.set(true);
        } else {
            cx.emit(EditorEvent::Leave);
        }
    };
    effect(move || {
        let asked = leave_request.get();
        if asked != seen_request.replace(asked) {
            request_leave();
        }
    });
    // Inline has no leave guard (R7), so its Escape does nothing.
    if presentation != EditorPresentation::Inline {
        leave_on_escape(
            overlay_active,
            asking,
            resetting,
            cancelled_at.clone(),
            move || cx.emit(EditorEvent::Stay),
            request_leave,
        );
    }
    // h and the command-I chord show or hide the card's info. A plain letter is not heard while the
    // source holds the keyboard, so typing an h there never opens it.
    for binding in bindings_of(Surface::Editor).filter(|b| b.command == Command::ToggleHistory) {
        on_key(&keystroke_of_chord(binding.chord), move |_| {
            if overlay_active() || asking.get_untracked() || resetting.get_untracked() {
                return;
            }
            cx.emit(EditorEvent::ToggleInfo)
        });
    }
    let state_badge = dynamic(move || {
        badge()
            .label(if dirty() { "Unsaved" } else { "Saved" })
            .into_element()
    });
    let preview_size = props.preview_font_size;
    // The source is half the panes' width, re-derived on every layout until the user drags the
    // edge; `placed` is the last width set here, so a different value is the user's.
    let split_width = signal(tokens::editor_split_min_width());
    let placed = signal(tokens::editor_split_min_width());
    let dragged = signal(false);
    // Typed at the caret; an editor that is not mounted gets the text on a new line instead.
    let insert = move |text: &str| {
        if !insert_at_caret(&source_handle, text) {
            draft.update(|d| *d = format!("{d}\n{text}"));
            let text = draft.get_untracked();
            cx.emit(EditorEvent::Draft(CardText { text }));
        }
    };
    // The actions under the source: small buttons in a row that wraps, never stretched.
    // A refused save is told beside the actions, and under the header where there are none.
    let refused = move || {
        dynamic(move || match save_error.get() {
            Some(reason) => text(reason)
                .text_xs()
                .text_color(tokens::destructive)
                .into_element(),
            None => view().into_element(),
        })
    };
    let source_from = move || {
        text(move || match keeps_text.get() {
            true => "Changing a field replaces this text.",
            false => "This text comes from the fields above.",
        })
        .text_xs()
        .text_color(tokens::muted_foreground)
    };
    let toolbar = {
        let root = root.clone();
        move || {
            let drawn_root = root.clone();
            let attach_root = root.clone();
            let attach = || {
                small("Attach image…", move || {
                    let root = attach_root.clone();
                    spawn(async move {
                        let answer = pick_paths(OpenDialog::files().multiple(true)).await;
                        let path = match first_picked(answer) {
                            Ok(Some(path)) => path,
                            Ok(None) => return,
                            Err(why) => {
                                attach_error.set(Some(why.into()));
                                return;
                            }
                        };
                        match attach_image(&path, root.as_path()) {
                            Ok(name) => {
                                let reference = image_reference(
                                    path.file_stem()
                                        .and_then(|stem| stem.to_str())
                                        .unwrap_or("image"),
                                    &name,
                                );
                                insert(&reference);
                                attach_error.set(None);
                            }
                            Err(error) => {
                                attach_error.set(Some(crate::logging::describe(&error).into()))
                            }
                        }
                    });
                })
            };
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                // Nothing here types into a templated card's read-only source.
                .child(templated.then(source_from))
                .child((!templated).then(|| small("+ Add side", move || insert("\n---\n"))))
                .child((!templated).then(|| small("Hide text", move || insert("{{}}"))))
                .child(dynamic(move || {
                    if has_content(&draft.get()) {
                        return view().into_element();
                    }
                    let pressed_root = drawn_root.clone();
                    small("Make it a diagram…", move || {
                        let root = pressed_root.clone();
                        spawn(async move {
                            let answer = pick_paths(OpenDialog::files().multiple(false)).await;
                            let path = match first_picked(answer) {
                                Ok(Some(path)) => path,
                                Ok(None) => return,
                                Err(why) => {
                                    attach_error.set(Some(why.into()));
                                    return;
                                }
                            };
                            match attach_image(&path, root.as_path()) {
                                Ok(name) => {
                                    attach_error.set(None);
                                    cx.emit(EditorEvent::StartDiagram(DiagramStart { name }));
                                }
                                Err(error) => {
                                    attach_error.set(Some(crate::logging::describe(&error).into()))
                                }
                            }
                        });
                    })
                    .into_element()
                }))
                .child((!templated).then(attach))
                .child(dynamic(move || match attach_error.get() {
                    Some(reason) => text(reason)
                        .text_xs()
                        .text_color(tokens::destructive)
                        .into_element(),
                    None => view().into_element(),
                }))
                .child(refused())
        }
    };
    let narrow = signal(false);
    let source_pane = move |padded: bool, stacked: bool| {
        let pane = view().test_id("source-pane").min_w_0().gap_2();
        let pane = if stacked {
            pane.w_full()
        } else {
            pane.flex_1()
        };
        let pane = if padded {
            pane.px_8()
        } else if !stacked {
            pane.pr_3()
        } else {
            pane
        };
        let table_template = table_template.clone();
        let source = source_editor::editor_with_min_height(
            draft,
            move |text: &str| {
                cx.emit(EditorEvent::Draft(CardText {
                    text: text.to_owned(),
                }))
            },
            Some(&source_handle),
            if stacked {
                tokens::editor_narrow_source_min_height()
            } else {
                tokens::editor_source_min_height()
            },
            templated,
        );
        let source_slot = if stacked {
            view()
                .w_full()
                .h(tokens::editor_narrow_source_min_height())
                .child(source)
                .into_element()
        } else {
            source.into_element()
        };
        // A templated card is edited through its fields, so they sit above the source in both modes.
        pane.child(dynamic(move || match &table_template {
            // The field table is the card's own only when a template is in force. It opens on the
            // values held now, so a mode switch or a remount keeps what was typed.
            Some(template) => {
                refilled.get();
                let held = fields.get_untracked();
                let rows = template
                    .fields
                    .iter()
                    .cloned()
                    .map(|mut row| {
                        if let Some((_, value)) = held.iter().find(|(name, _)| *name == row.name)
                            && !row.computed
                        {
                            row.value.clone_from(value);
                        }
                        row
                    })
                    .collect();
                field_table(rows, move |name, value| {
                    fields.update(
                        |rows| match rows.iter_mut().find(|(field, _)| field == name) {
                            Some(row) => row.1 = value.to_owned(),
                            None => rows.push((name.to_owned(), value.to_owned())),
                        },
                    );
                    let fields = fields
                        .get_untracked()
                        .into_iter()
                        .map(|(name, value)| TemplateField::new(name, value))
                        .collect();
                    cx.emit(EditorEvent::Fields(FieldValues { fields }));
                })
                .into_element()
            }
            None => view().into_element(),
        }))
        .child(source_slot)
        .child(toolbar())
    };
    // The card as it will read: the field table (for a template), then each side on its own surface.
    let preview_pane = {
        let root = root.clone();
        move |stacked: bool, split_gutter: bool| {
            let root = root.clone();
            let preview_template = preview_template.clone();
            let pane = view().test_id("preview-pane").min_w_0().gap_3();
            let pane = if stacked {
                pane.w_full()
            } else if split_gutter {
                pane.flex_1().pl_3()
            } else {
                pane.flex_1()
            };
            pane.child(
                text("Preview")
                    .text_xs()
                    .text_color(tokens::muted_foreground),
            )
            .child(dynamic(move || {
                let sides_of: Vec<String> = match &preview_template {
                    // A templated card's text is the template rendered from its fields.
                    Some(template) if !keeps_text.get() => {
                        let rendered = template_preview(
                            &template.text,
                            &fields.get(),
                            template.deck.as_deref(),
                        );
                        sides::split(&rendered)
                            .iter()
                            .map(|side| side.to_string())
                            .collect()
                    }
                    _ => sides::split(&draft.get())
                        .iter()
                        .map(|side| side.to_string())
                        .collect(),
                };
                // 0 is "not chosen yet": the settings default.
                let size = match preview_size.get() {
                    0 => Settings::DEFAULT_PREVIEW_FONT_SIZE,
                    chosen => chosen,
                };
                let mut column = view().gap_3();
                for side in sides_of {
                    let drawn = resolve_images(&preview_of(&side), root.as_path());
                    column = column.child(
                        surface().test_id("preview-side").child(
                            text_view()
                                .text_size(tokens::points(size as f32))
                                .source(move || SharedString::from(drawn.clone())),
                        ),
                    );
                }
                column.into_element()
            }))
        }
    };
    framed(modal)
        .gap_3()
        .p_4()
        // The header sits above both columns, so nothing the columns draw can cover the way back.
        .child(header(
            &props,
            cx,
            mode,
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(dynamic(move || {
                    let count = prompt_count(&draft.get());
                    let label = match count {
                        0 => "note".to_owned(),
                        1 => "1 prompt".to_owned(),
                        n => format!("{n} prompts"),
                    };
                    badge().label(label).into_element()
                }))
                .child(state_badge),
            button()
                .variant(Variant::Inverted)
                .label("Save")
                // A templated card's text is the last one rendered, blank or not.
                .disabled(move || !dirty() || !templated && draft.with(|d| !has_content(d)))
                .on_press(emit_save),
            // The way back, reachable without a key: it asks what the key asks.
            request_leave,
        ))
        .child(below_header(
            modal,
            !modal,
            // min_w_0: the panes may shrink, so the drawer keeps its width in the 780pt modal.
            view()
                .flex_1()
                .flex_row()
                .min_w_0()
                .min_h_0()
                .on_layout(move |bounds: &Bounds<Points>| {
                    let is_narrow = bounds.size.width.0 < tokens::editor_split_min_width().0 * 2.0;
                    if narrow.get_untracked() != is_narrow {
                        narrow.set(is_narrow);
                    }
                    if split_width.get_untracked() != placed.get_untracked() {
                        dragged.set(true);
                    }
                    if !dragged.get_untracked() {
                        let half = tokens::points(bounds.size.width.0 / 2.0);
                        placed.set(half);
                        split_width.set(half);
                    }
                })
                .child(dynamic(move || match mode.get() {
                    EditorMode::Edit => source_pane(true, false).into_element(),
                    EditorMode::Split if narrow.get() => view()
                        .w_full()
                        .min_w_0()
                        .gap_3()
                        .child(source_pane(false, true))
                        .child(preview_pane(true, false))
                        .into_element(),
                    EditorMode::Split => editor_split(
                        split_width,
                        source_pane(false, false),
                        preview_pane(false, true),
                    )
                    .into_element(),
                    EditorMode::Preview => view()
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .child(refused())
                        .child(preview_pane(false, false))
                        .into_element(),
                })),
            drawer(
                props.info_open,
                props.inspector,
                resetting,
                {
                    let cancelled_at = cancelled_at.clone();
                    move || {
                        cancelled_at.set(Some(std::time::Instant::now()));
                        resetting.set(false);
                    }
                },
                // The caller opens the card. It asks about unsaved text through `leave_request`
                // first, but not for an inline editor, which has no leave guard.
                move |id| cx.emit(EditorEvent::OpenCard(id)),
                cx,
            ),
        ))
        .child(leave_decision_with_cancel(
            asking,
            move |answer| match answer {
                Answer::Save => {
                    // A blank card is sent too: the store refuses it and says why.
                    emit_save();
                    cx.emit(EditorEvent::Leave);
                }
                Answer::Discard => cx.emit(EditorEvent::Discard),
            },
            move || {
                cancelled_at.set(Some(std::time::Instant::now()));
                asking.set(false);
                cx.emit(EditorEvent::Stay);
            },
        ))
        .into_element()
}

/// The editor's frame. A modal's takes its content's height up to what the dialog leaves it; a page's
/// fills the page.
fn framed(modal: bool) -> View {
    if modal {
        view().min_h_0().flex_shrink(1.0)
    } else {
        view().flex_1()
    }
}

/// What sits under the header: the card's columns, then the info drawer. Where `scrolls`, only the
/// columns scroll, so no scroll offset can put the header or the drawer out of sight. `fills` takes
/// the page's height.
fn below_header(
    scrolls: bool,
    fills: bool,
    columns: impl IntoElement,
    drawer: impl IntoElement,
) -> View {
    let mut row = view().flex_row().gap_3();
    row = if fills {
        row.flex_1().min_h_0()
    } else {
        row.min_h_0().flex_shrink(1.0)
    };
    if scrolls {
        // The wrapper keeps the columns' own height: squeezed to the visible one, they overlap.
        // Its right padding keeps the overlay scrollbar off the controls.
        row.child(
            scroll().flex_1().min_w_0().child(
                view()
                    .flex_row()
                    .flex_grow(1.0)
                    .flex_shrink_0()
                    .pr_3()
                    .child(columns),
            ),
        )
        .child(drawer)
    } else {
        row.child(columns).child(drawer)
    }
}

/// Binds the leave key: it answers an open question first, then leaves.
fn leave_on_escape(
    overlay_active: impl Fn() -> bool + 'static,
    asking: Signal<bool>,
    resetting: Signal<bool>,
    cancelled_at: std::rc::Rc<std::cell::Cell<Option<std::time::Instant>>>,
    stay: impl Fn() + 'static,
    leave: impl Fn() + 'static,
) {
    let Some(key) = keystroke_of(Surface::Editor, Command::Leave) else {
        return;
    };
    // Escape on an open ask answers it with Stay, as the ask's own Escape does.
    // Pass through so an Escape over an active shell modal still reaches `dialog.on_cancel`.
    on_key_with(
        &key,
        KeyOptions {
            pass_through: true,
            ..KeyOptions::default()
        },
        move |_| {
            if overlay_active() {
                return;
            }
            let since = cancelled_at.get().map(|at| at.elapsed());
            match escape_outcome(asking.get_untracked() || resetting.get_untracked(), since) {
                Escape::CloseAsk => {
                    if asking.get_untracked() {
                        asking.set(false);
                        stay();
                    }
                    resetting.set(false);
                }
                Escape::Ignore => {}
                Escape::Leave => leave(),
            }
        },
    );
}

/// Emits `EditorEvent::ModalChange` whenever either editor-local confirmation dialog opens or closes.
fn track_modal_state(primary: Signal<bool>, secondary: Signal<bool>, cx: Scope<EditorEvent>) {
    let last_modal = std::cell::Cell::new(false);
    effect(move || {
        let open = primary.get() || secondary.get();
        if last_modal.replace(open) != open {
            cx.emit(EditorEvent::ModalChange(open));
        }
    });
}

/// The header both kinds of card share: the deck, then (after `lead`) the mode switch and the
/// card's actions, then `save` and Close. Close asks `close`, which decides whether to ask first.
fn header(
    props: &EditorProps,
    cx: Scope<EditorEvent>,
    mode: Signal<EditorMode>,
    lead: impl IntoElement,
    save: impl IntoElement,
    close: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let (presentation, decks, deck) = (props.presentation, props.decks, props.deck);
    let (pinned, reversed) = (props.pinned, props.reversed);
    let deck_select = select()
        .size(Size::Md)
        .items(move || {
            decks.with(|decks| {
                decks
                    .iter()
                    .map(|d| SelectItem::new(d.id.to_string(), d.name.clone()))
                    .collect::<Vec<_>>()
            })
        })
        .value(move || deck.get().map(|id| SharedString::from(id.to_string())))
        .accessibility_label("Deck")
        .on_change(move |value: &Option<SharedString>| {
            if let Some(id) = value.as_deref().and_then(|v| v.parse::<Id>().ok()) {
                cx.emit(EditorEvent::Move(id));
            }
        });
    let mut modes = toggle_group();
    for (choice, label) in [
        (EditorMode::Edit, "Edit"),
        (EditorMode::Split, "Split"),
        (EditorMode::Preview, "Preview"),
    ] {
        modes = modes.child(
            toggle()
                .variant(ToggleVariant::Segment)
                .size(Size::Sm)
                .label(label)
                .pressed(move || mode.get() == choice)
                .on_change(move |_: &bool| {
                    mode.set(choice);
                    cx.emit(EditorEvent::Mode(choice));
                }),
        );
    }
    let overflow = dynamic(move || {
        let on = pinned.get();
        let reverse = reversed.get();
        let send =
            |event: fn() -> EditorEvent| -> Box<dyn Fn()> { Box::new(move || cx.emit(event())) };
        let entries = vec![
            Entry::new(
                "Pin card",
                Box::new(move || cx.emit(EditorEvent::SetPinned(!pinned.get_untracked()))),
            )
            .checked(on),
            Entry::new(
                "Reverse sides",
                Box::new(move || cx.emit(EditorEvent::SetReverse(Some(!reversed.get_untracked())))),
            )
            .checked(reverse),
            Entry::new("Archive card", send(|| EditorEvent::Archive)),
            Entry::new("Delete card", send(|| EditorEvent::Delete)),
        ];
        menu_of(
            icon_button()
                .icon(Lucide::Ellipsis)
                .accessible("More")
                .variant(Variant::Ghost)
                .on_press(|| {}),
            entries,
        )
        .into_element()
    });
    let docked = move || presentation.get() != EditorPresentation::Inline;
    let mut row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(deck_select)
        .child(lead)
        .child(view().flex_1());
    // A diagram has one view, so the switch would do nothing but push Close to a second line.
    if props.diagram.get_untracked().is_none() {
        row = row.child(modes);
    }
    row.child(
        icon_button()
            .icon(Lucide::Info)
            .accessible("Card info")
            .variant(Variant::Ghost)
            .on_press(move || cx.emit(EditorEvent::ToggleInfo)),
    )
    .child(dynamic(move || {
        let full = presentation.get() == EditorPresentation::FullScreen;
        icon_button()
            .icon(if full {
                Lucide::Minimize2
            } else {
                Lucide::Maximize2
            })
            .accessible(if full { "Shrink" } else { "Expand" })
            .variant(Variant::Ghost)
            .on_press(move || cx.emit(EditorEvent::ToggleExpand))
            .into_element()
    }))
    .child(overflow)
    .child(save)
    .child(dynamic(move || {
        if !docked() {
            return view().into_element();
        }
        let close = close.clone();
        icon_button()
            .icon(Lucide::X)
            .accessible("Close")
            .variant(Variant::Ghost)
            .on_press(close)
            .into_element()
    }))
}

/// A toolbar button: small, and as wide as its label.
fn small(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .size(Size::Sm)
        .variant(Variant::Default)
        .label(label)
        .on_press(on_press)
}

/// The first picture a dialog returned. A cancelled dialog is no error; a failed one says why.
fn first_picked<E: std::fmt::Display>(
    answer: Result<Option<Vec<PathBuf>>, E>,
) -> Result<Option<PathBuf>, String> {
    match answer {
        Ok(paths) => Ok(paths.and_then(|paths| paths.into_iter().next())),
        Err(error) => Err(format!("The file picker failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::first_picked;

    #[test]
    fn a_cancelled_dialog_is_not_an_error() {
        assert_eq!(first_picked::<String>(Ok(None)), Ok(None));
        assert_eq!(first_picked::<String>(Ok(Some(vec![]))), Ok(None));
    }

    #[test]
    fn a_failed_dialog_says_why() {
        let err = first_picked(Err("portal unavailable")).unwrap_err();
        assert!(err.contains("portal unavailable"));
    }
}
