//! The study session: the asked face of the current card, the reveal, and the two grades. The
//! session's rules (the queue, the order of sides, what a grade schedules) are typr-core's; this
//! screen shows the session and sends each grade out through `on_grade`, which the caller writes.

use crate::keymap::{Command, Surface, bindings_of};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use typr_core::model::{Grade, Id, Settings};
use typr_core::session::{Mode, Session};
pub use typr_core::session::{entries_for, entry_for};
use typr_core::time::{Clock, SystemClock};

use crate::pages::editor::{cover_box, image_reference, resolve_images};
use crate::pages::keymap::{keystroke_of, keystroke_of_chord};
use crate::ui::{
    button::{Variant, action, button, icon_button},
    icons::{self, IconSize},
    input::{InputSubmit, InputValueChange, input},
    menu::{Entry as MenuEntry, menu_of},
    motion,
    progress::{ProgressTone, progress},
    separator::separator,
    size::Size,
    status::keycap,
    surface::surface,
    text_view::text_view,
    tokens,
    tooltip::tooltip,
};

/// The line a refused grade leaves on screen, so a failed write is visible.
pub const REFUSED: &str = "The grade was not saved. Grade again to retry.";

/// The text of the keycap for a command: its chord from the keymap table, formatted as the tooltip
/// keycaps are. `None` when the surface binds nothing, so no hint is drawn.
pub fn hint_label(surface: Surface, command: Command) -> Option<String> {
    crate::keymap::chord_of(surface, command).map(|chord| chord.to_string())
}

/// What the header's menu asks of the screen's owner.
#[derive(Clone, Debug, PartialEq)]
pub enum ReviewAction {
    /// Open this card in the editor.
    Edit(Id),
    /// Clear the history of this card's prompt.
    ResetHistory(Id, String),
    /// Cram the cards of the session's scope.
    Cram,
    /// Save the session's scope as a view with this name.
    SaveView(String),
}

/// What the review screen shows and asks beyond the session itself.
#[derive(Clone)]
pub struct Review {
    /// The header's title: what is being reviewed.
    pub title: SharedString,
    /// The directory a card's attachments live in.
    pub attachments: std::path::PathBuf,
    /// Where the menu and the summary send what the person asked.
    pub on_action: std::rc::Rc<dyn Fn(ReviewAction)>,
    /// How many cards are due now in the library; read when the summary draws, so it is live.
    pub due_now: std::rc::Rc<dyn Fn() -> usize>,
    /// Whether the summary offers Cram: a scope without a view spec (an inbox) has none to run.
    pub can_cram: bool,
    /// The name the session's cram was saved under, once the store accepted it.
    pub saved_view: Signal<Option<SharedString>>,
    /// Preview font size in points (`0` falls back to [`Settings::DEFAULT_PREVIEW_FONT_SIZE`]).
    pub preview_font_size: std::rc::Rc<dyn Fn() -> u32>,
    /// Whether an overlay above the session suppresses study keybindings.
    pub blocked: std::rc::Rc<dyn Fn() -> bool>,
}

impl Default for Review {
    fn default() -> Self {
        Self {
            title: "Review".into(),
            attachments: std::path::PathBuf::new(),
            on_action: std::rc::Rc::new(|_| {}),
            due_now: std::rc::Rc::new(|| 0),
            can_cram: true,
            saved_view: signal(None),
            preview_font_size: std::rc::Rc::new(|| Settings::DEFAULT_PREVIEW_FONT_SIZE),
            blocked: std::rc::Rc::new(|| false),
        }
    }
}

/// `Save as view…`, which opens a field for the name; `Save` stays off while the name is empty.
fn save_as_view(
    on_action: std::rc::Rc<dyn Fn(ReviewAction)>,
    saved: Signal<Option<SharedString>>,
    naming: Signal<bool>,
) -> impl IntoElement {
    let draft = signal(SharedString::default());
    let save = move || {
        let name = draft.get_untracked().trim().to_owned();
        if !name.is_empty() {
            on_action(ReviewAction::SaveView(name));
            naming.set(false);
        }
    };
    dynamic(move || {
        if let Some(name) = saved.get() {
            return text(format!("Saved as {name}"))
                .text_sm()
                .text_color(tokens::muted_foreground)
                .into_element();
        }
        if !naming.get() {
            return action(Variant::Ghost, "Save as view…", move || naming.set(true))
                .into_element();
        }
        let save = save.clone();
        let submit = save.clone();
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                input()
                    .size(Size::Sm)
                    .placeholder("View name")
                    .auto_focus(true)
                    .value(move || Some(draft.get()))
                    .on_value_change(move |ev: &InputValueChange| draft.set(ev.value.clone()))
                    .on_submit(move |_: &InputSubmit| submit()),
            )
            .child(
                button()
                    .variant(Variant::Inverted)
                    .label("Save")
                    .disabled(move || draft.get().trim().is_empty())
                    .on_press(save),
            )
            .into_element()
    })
}

/// Reveals the answer when the face allows it. Grading is never offered before a reveal.
pub fn can_reveal(session: &Session) -> bool {
    !session.finished() && !session.gradeable()
}

/// Why a grade was not written: the store refused it, so the card stays answerable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradeRefused;

/// The study screen over `session`, which the caller builds for the queue it wants (due, new,
/// reverse or cram). `on_grade` writes each grade for its card; a refusal leaves the card answerable
/// and says so in its error.
pub fn study(
    session: std::rc::Rc<std::cell::RefCell<Session>>,
    on_grade: impl Fn(Id, String, Grade) -> Result<(), GradeRefused> + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    study_with(session, Review::default(), on_grade, on_leave, on_settings)
}

/// [`study`] with the header title, attachments directory and menu actions of `review`.
pub fn study_with(
    session: std::rc::Rc<std::cell::RefCell<Session>>,
    review: Review,
    on_grade: impl Fn(Id, String, Grade) -> Result<(), GradeRefused> + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let version = signal(0_u32);
    let refused = signal(false);
    study_view(
        session,
        version,
        refused,
        review,
        move |session_ref, id, key, grade| {
            let taken = on_grade(id, key, grade).is_ok();
            refused.set(!taken);
            if taken {
                session_ref.borrow_mut().sent(id as u64);
                session_ref
                    .borrow_mut()
                    .acknowledge(id as u64, SystemClock.now_ms());
            } else {
                session_ref.borrow_mut().refuse(id as u64);
            }
        },
        on_leave,
        on_settings,
    )
}

/// The study screen driven by an asynchronous store worker: `on_grade` submits the grade and
/// returns the command id (`None` if the worker is closed), and the caller acknowledges or refuses
/// that id on `session` when the worker answers and bumps `version`.
pub fn study_async(
    session: std::rc::Rc<std::cell::RefCell<Session>>,
    version: Signal<u32>,
    refused: Signal<bool>,
    review: Review,
    on_grade: impl Fn(Id, String, Grade) -> Option<u64> + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    study_view(
        session,
        version,
        refused,
        review,
        move |session_ref, id, key, grade| match on_grade(id, key, grade) {
            Some(command_id) => {
                refused.set(false);
                session_ref.borrow_mut().sent(command_id);
            }
            None => {
                refused.set(true);
                session_ref.borrow_mut().refuse(0);
            }
        },
        on_leave,
        on_settings,
    )
}

/// A diagram face: the picture with a cover over each rectangle of the active group. A picture that
/// is missing from disk leaves a muted frame, so the card still reviews. shortcut: the frame is 4:3
/// whatever the picture's own shape, so a picture of another shape is stretched under its covers;
/// upgrade when the image's natural size is available.
fn diagram_face(
    root: &std::path::Path,
    name: &str,
    caption: Option<String>,
    masks: Vec<typr_core::model::MaskRect>,
    shown: bool,
) -> impl IntoElement {
    let size = signal((0.0_f32, 0.0_f32));
    let mut frame = view()
        .w_full()
        .aspect_ratio(4.0 / 3.0)
        .overflow_hidden()
        .bg(tokens::muted)
        .test_id("review-diagram")
        .on_layout(move |bounds: &Bounds<Points>| {
            size.set((bounds.size.width.0, bounds.size.height.0));
        });
    if root.join(name).is_file() {
        // The editor's own rewrite, so a folder with spaces or parentheses still draws.
        let markdown = resolve_images(&image_reference("", name), root);
        frame = frame.child(text_view().source(move || SharedString::from(markdown.clone())));
    }
    let covers = dynamic(move || {
        let dims = size.get();
        let mut layer = view().absolute().inset(tokens::flush());
        for rect in masks.iter().copied() {
            let (left, top, width, height) = cover_box(dims, rect);
            let cover = view()
                .absolute()
                .left(tokens::points(left))
                .top(tokens::points(top))
                .w(tokens::points(width))
                .h(tokens::points(height));
            layer = layer.child(if shown {
                cover
                    .border_1()
                    .border_color(tokens::success)
                    .test_id("review-mask-shown")
            } else {
                cover.bg(tokens::muted).test_id("review-mask")
            });
        }
        layer.into_element()
    });
    let mut face = view().w_full().gap_2().child(frame.child(covers));
    if let Some(caption) = caption {
        face = face.child(text(caption).text_sm().text_color(tokens::muted_foreground));
    }
    face
}

fn study_view(
    session: std::rc::Rc<std::cell::RefCell<Session>>,
    version: Signal<u32>,
    refused: Signal<bool>,
    review: Review,
    dispatch_grade: impl Fn(&std::cell::RefCell<Session>, Id, String, Grade) + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let session = stored(session);
    let reveal = move || {
        session.with(|s| {
            s.borrow_mut().reveal();
        });
        version.update(|v| *v += 1);
    };
    let grade = move |g: Grade| {
        let sent = session.with(|s| s.borrow_mut().grade(g));
        if let Some((id, key, grade)) = sent {
            // A cram answer is kept in the session; it never reaches the store.
            session.with(|s| {
                if s.borrow().mode() == Mode::Cram {
                    s.borrow_mut().answer_here();
                } else {
                    dispatch_grade(s, id, key, grade);
                }
            });
            version.update(|v| *v += 1);
        }
    };
    let grade_forgot = grade.clone();
    let grade_remembered = grade;
    let blocked = review.blocked.clone();
    // The keys come from the keymap table, so a rebinding moves them here too.
    if let Some(key) = keystroke_of(Surface::Session, Command::Reveal) {
        let blocked = blocked.clone();
        on_key(&key, move |_| {
            if blocked() {
                return;
            }
            reveal();
        });
    }
    if let Some(key) = keystroke_of(Surface::Session, Command::GradeForgot) {
        let forgot = grade_forgot.clone();
        let blocked = blocked.clone();
        on_key(&key, move |_| {
            if blocked() {
                return;
            }
            forgot(Grade::Forgot);
        });
    }
    if let Some(key) = keystroke_of(Surface::Session, Command::GradeRemembered) {
        let remembered = grade_remembered.clone();
        let blocked = blocked.clone();
        on_key(&key, move |_| {
            if blocked() {
                return;
            }
            remembered(Grade::Remembered);
        });
    }
    if let Some(key) = keystroke_of(Surface::Session, Command::Back) {
        let blocked = blocked.clone();
        on_key(&key, move |_| {
            if blocked() {
                return;
            }
            session.with(|s| s.borrow_mut().backward());
            version.update(|v| *v += 1);
        });
    }
    let shuffle = move || {
        let seed = SystemClock.now_ms() as u64;
        session.with(|s| s.borrow_mut().reshuffle(seed));
        version.update(|v| *v += 1);
    };
    if let Some(key) = keystroke_of(Surface::Session, Command::Shuffle) {
        let blocked = blocked.clone();
        on_key(&key, move |_| {
            if blocked() {
                return;
            }
            shuffle();
        });
    }
    if let Some(key) = keystroke_of(Surface::Session, Command::Leave) {
        let leave = on_leave.clone();
        let blocked = blocked.clone();
        // Pass through so an Escape over an active modal dialog still reaches `dialog.on_cancel`.
        on_key_with(
            &key,
            KeyOptions {
                pass_through: true,
                ..KeyOptions::default()
            },
            move |_| {
                if blocked() {
                    return;
                }
                leave();
            },
        );
    }
    for binding in bindings_of(Surface::Session).filter(|b| b.command == Command::Settings) {
        let open = on_settings.clone();
        let blocked = blocked.clone();
        on_key(&keystroke_of_chord(binding.chord), move |_| {
            if blocked() {
                return;
            }
            open();
        });
    }
    let on_action = review.on_action.clone();
    let current =
        move || session.with(|s| s.borrow().current().map(|e| (e.card, e.prompt.clone())));
    let (edit_action, reset_action) = (on_action.clone(), on_action);
    let (leave_menu, settings_menu) = (on_leave.clone(), on_settings.clone());
    // Rebuilt as the session moves, so a finished one drops the entries that act on a card.
    let menu = dynamic(move || {
        version.get();
        let (finished, cram) = session.with(|s| {
            let s = s.borrow();
            (s.finished(), s.mode() == Mode::Cram)
        });
        let mut entries = Vec::new();
        if !finished {
            let (edit, reset) = (edit_action.clone(), reset_action.clone());
            entries.push(MenuEntry::new(
                "Edit card",
                Box::new(move || {
                    if let Some((card, _)) = current() {
                        edit(ReviewAction::Edit(card));
                    }
                }),
            ));
            // A cram writes nothing, so there is no history of its own to reset.
            if !cram {
                entries.push(MenuEntry::new(
                    "Reset history",
                    Box::new(move || {
                        if let Some((card, key)) = current() {
                            reset(ReviewAction::ResetHistory(card, key));
                        }
                    }),
                ));
            }
        }
        entries.push(MenuEntry::new("Shuffle queue", Box::new(shuffle)));
        entries.push(MenuEntry::new("Settings", Box::new(settings_menu.clone())));
        entries.push(MenuEntry::new(
            "Leave session",
            Box::new(leave_menu.clone()),
        ));
        menu_of(
            icon_button()
                .icon(Lucide::Ellipsis)
                .accessible("Session menu")
                .variant(Variant::Ghost)
                .tooltip(tooltip().label("Session menu"))
                .test_id("review-menu")
                .on_press(|| {}),
            entries,
        )
        .into_element()
    });
    // The bar fills with what is answered; a forgotten card waiting to come back turns it red.
    let progress_row = dynamic(move || {
        version.get();
        let (done, total, waiting) = session.with(|s| {
            let s = s.borrow();
            let done = s.grades().len();
            (
                done,
                done + s.remaining(),
                s.next_wake(SystemClock.now_ms()).is_some(),
            )
        });
        let tone = if waiting {
            ProgressTone::Danger
        } else {
            ProgressTone::Strong
        };
        let value = if total == 0 {
            0.0
        } else {
            done as f32 / total as f32 * 100.0
        };
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                view().flex_1().test_id("review-progress").child(
                    progress()
                        .value(value)
                        .tone(tone)
                        .accessibility_label("Review progress"),
                ),
            )
            .child(
                text(format!("{done} / {total}"))
                    .text_xs()
                    .text_color(tokens::muted_foreground)
                    .test_id("review-counter"),
            )
            .into_element()
    });
    let leave_back = on_leave.clone();
    let leave_chord = hint_label(Surface::Session, Command::Leave).map(SharedString::from);
    let top_bar = view()
        .w_full()
        .max_w(tokens::reading_max_width)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .pt_3()
        .pb_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    icon_button()
                        .icon(Lucide::ArrowLeft)
                        .accessible("Back")
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .tooltip(tooltip().label("Leave session").chord(leave_chord))
                        .test_id("review-back")
                        .on_press(leave_back),
                )
                .child(
                    text(review.title.clone())
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tokens::muted_foreground),
                ),
        )
        .child(menu);
    let header = view().w_full().items_center().px_4().child(top_bar).child(
        view()
            .w_full()
            .max_w(tokens::reading_max_width)
            .pb_2()
            .child(progress_row),
    );
    let attachments = review.attachments.clone();
    let preview_font_size = review.preview_font_size.clone();
    // Split card identity from reveal count so revealing an answer keeps the prompt mounted and
    // stationary while animating only the divider and answer band.
    let card_key = computed(move || {
        version.get();
        session.with(|s| {
            let s = s.borrow();
            if s.finished() {
                None
            } else {
                s.current().map(|e| (e.card, e.prompt.clone()))
            }
        })
    });
    let answer_count = computed(move || {
        version.get();
        session.with(|s| s.borrow().lines().len().saturating_sub(1))
    });
    let diagram_shown = computed(move || {
        version.get();
        session.with(|s| {
            let s = s.borrow();
            let Some(entry) = s.current() else {
                return false;
            };
            let at = s.revealed().min(entry.faces.len().saturating_sub(1));
            s.revealed() > at
        })
    });
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ActionPhase {
        Reveal,
        Grade,
        Done,
    }
    let action_phase = computed(move || {
        version.get();
        session.with(|s| {
            let s = s.borrow();
            if s.finished() {
                ActionPhase::Done
            } else if s.gradeable() {
                ActionPhase::Grade
            } else {
                ActionPhase::Reveal
            }
        })
    });
    let body = view()
        .gap_4()
        .child(dynamic(move || {
            let active_key = card_key.get();
            if active_key.is_none() {
                let cram = session.with(|s| s.borrow().mode() == Mode::Cram);
                let (remembered, forgot) = session.with(|s| {
                    let grades = s.borrow().grades().to_vec();
                    let remembered = grades.iter().filter(|g| **g == Grade::Remembered).count();
                    (remembered, grades.len() - remembered)
                });
                let answers = remembered + forgot;
                // The count is read inside the text, so a snapshot refresh redraws the line and not the
                // buttons under it: a press landing in a rebuild is lost.
                let due_now = std::rc::Rc::clone(&review.due_now);
                let stats = move || {
                    if cram {
                        let noun = if answers == 1 { "answer" } else { "answers" };
                        format!("{answers} {noun} · nothing was scheduled")
                    } else {
                        format!(
                            "Remembered {remembered} · Forgot {forgot} · {} due now",
                            due_now()
                        )
                    }
                };
                let naming = signal(false);
                let (leave, again) = (on_leave.clone(), review.on_action.clone());
                let back_to_library = dynamic(move || {
                    let variant = if naming.get() {
                        Variant::Default
                    } else {
                        Variant::Inverted
                    };
                    let leave = leave.clone();
                    action(variant, "Back to library", move || leave.clone()()).into_element()
                });
                let mut buttons = view().flex_row().gap_2().child(back_to_library);
                if review.can_cram {
                    buttons = buttons.child(action(Variant::Default, "Cram", move || {
                        again(ReviewAction::Cram)
                    }));
                }
                let summary_motion = nsh_core::prelude::motion().entering(motion::summary_enter());
                let medallion = view()
                    .size(tokens::summary_medallion_size())
                    .rounded_full()
                    .bg(tokens::success_surface)
                    .items_center()
                    .justify_center()
                    .child(
                        icons::icon(Lucide::CircleCheck, IconSize::Lg).text_color(tokens::success),
                    );
                let mut card = surface()
                    .p_8()
                    .gap_4()
                    .items_center()
                    .test_id("review-summary")
                    .bind_motion(&summary_motion)
                    .child(medallion)
                    .child(
                        text("You're done!")
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(tokens::foreground),
                    )
                    .child(text(stats).text_sm().text_color(tokens::muted_foreground))
                    .child(buttons);
                if cram {
                    card = card.child(save_as_view(
                        review.on_action.clone(),
                        review.saved_view,
                        naming,
                    ));
                }
                return card.into_element();
            }
            // A picture face is drawn here (the core's `lines` skips it): masked while it is the face
            // asked, uncovered once revealed. shortcut: one picture per card, drawn above its text.
            let picture = session.with(|s| {
                let s = s.borrow();
                let entry = s.current()?;
                let at = s.revealed().min(entry.faces.len().saturating_sub(1));
                let (image, caption, masks) = entry.faces.get(at)?.picture()?;
                Some((image.to_owned(), caption.map(str::to_owned), masks.to_vec()))
            });
            let has_prompt_line: bool = session.with(|s| !s.borrow().lines().is_empty());
            // Two reserved bands keep the prompt anchored on reveal while tall sides grow downward.
            // Each band reserves half the card's minimum inner height (minus p_8 padding, borders,
            // and 1pt divider) so short cards split evenly and tall content grows naturally without
            // crushing either band.
            let band_min_h = move || {
                let card_min = tokens::review_card_min_height_for(window().height).0;
                tokens::points(((card_min - 68.0) * 0.5).max(0.0))
            };

            let mut prompt_band = view()
                .test_id("prompt-band")
                .w_full()
                .min_h(band_min_h)
                .items_center()
                .justify_center()
                .py_4()
                .gap_4();
            if let Some((image, caption, masks)) = picture {
                let attachments = attachments.clone();
                prompt_band = prompt_band.child(dynamic(move || {
                    let shown = diagram_shown.get();
                    diagram_face(&attachments, &image, caption.clone(), masks.clone(), shown)
                        .into_element()
                }));
            }
            if has_prompt_line {
                let preview_font_size = preview_font_size.clone();
                prompt_band = prompt_band.child(
                    text_view()
                        .text_size(move || {
                            let size = match (preview_font_size)() {
                                0 => Settings::DEFAULT_PREVIEW_FONT_SIZE,
                                chosen => chosen,
                            };
                            tokens::points(size as f32)
                        })
                        .text_color(tokens::foreground)
                        .source(move || {
                            version.get();
                            session.with(|s| {
                                s.borrow()
                                    .lines()
                                    .first()
                                    .map(|(t, _)| SharedString::from(t.to_string()))
                                    .unwrap_or_default()
                            })
                        }),
                );
            }

            let divider = view()
                .test_id("review-divider")
                .w_full()
                .flex_shrink_0()
                .opacity(move || {
                    if answer_count.get() > 0 {
                        1.0_f32
                    } else {
                        0.0_f32
                    }
                })
                .child(separator());
            let divider = if reduce_motion() {
                divider
            } else {
                divider
                    .transition_opacity()
                    .duration(motion::FAST)
                    .ease_out()
            };

            let answer_preview_font = preview_font_size.clone();
            let answer_band = view()
                .test_id("answer-band")
                .w_full()
                .min_h(band_min_h)
                .items_center()
                .justify_center()
                .py_4()
                .gap_4()
                .child(dynamic(move || {
                    let count = answer_count.get();
                    if count == 0 {
                        return view().into_element();
                    }
                    let answer_lines: Vec<String> = session.with(|s| {
                        s.borrow()
                            .lines()
                            .iter()
                            .skip(1)
                            .map(|(t, _)| t.to_string())
                            .collect()
                    });
                    let reveal_motion =
                        nsh_core::prelude::motion().entering(motion::answer_reveal());
                    let mut revealed = view()
                        .w_full()
                        .items_center()
                        .gap_4()
                        .bind_motion(&reveal_motion);
                    for (i, line) in answer_lines.into_iter().enumerate() {
                        if i > 0 {
                            revealed = revealed.child(separator());
                        }
                        let preview_font_size = answer_preview_font.clone();
                        revealed = revealed.child(
                            text_view()
                                .text_size(move || {
                                    let size = match (preview_font_size)() {
                                        0 => Settings::DEFAULT_PREVIEW_FONT_SIZE,
                                        chosen => chosen,
                                    };
                                    tokens::points(size as f32)
                                })
                                .text_color(tokens::foreground)
                                .source(move || SharedString::from(line.clone())),
                        );
                    }
                    revealed.into_element()
                }));

            let card_motion = nsh_core::prelude::motion().entering(motion::card_enter());
            surface()
                .p_8()
                .gap_0()
                .min_h(move || tokens::review_card_min_height_for(window().height))
                .test_id("review-card")
                .bind_motion(&card_motion)
                .child(prompt_band)
                .child(divider)
                .child(answer_band)
                .into_element()
        }))
        .child(
            view()
                .w_full()
                .items_center()
                .gap_3()
                .child(dynamic(move || {
                    let phase = action_phase.get();
                    let actions_motion =
                        nsh_core::prelude::motion().entering(motion::actions_enter());
                    let mut row = view()
                        .flex_row()
                        .gap_2()
                        .test_id("review-actions")
                        .bind_motion(&actions_motion);
                    if phase == ActionPhase::Reveal {
                        row = row.child(
                            button()
                                .variant(Variant::Inverted)
                                .size(Size::Lg)
                                .label("Show answer")
                                .on_press(reveal),
                        );
                    }
                    if phase == ActionPhase::Grade {
                        let forgot = grade_forgot.clone();
                        let remembered = grade_remembered.clone();
                        row = row
                            .child(
                                button()
                                    .variant(Variant::QuietDestructive)
                                    .size(Size::Lg)
                                    .label("Forgot")
                                    .on_press(move || forgot(Grade::Forgot)),
                            )
                            .child(
                                button()
                                    .variant(Variant::Inverted)
                                    .size(Size::Lg)
                                    .label("Remembered")
                                    .on_press(move || remembered(Grade::Remembered)),
                            );
                    }
                    row.into_element()
                }))
                .child(dynamic(move || {
                    if refused.get() {
                        text(REFUSED)
                            .text_sm()
                            .text_color(tokens::destructive)
                            .into_element()
                    } else {
                        view().into_element()
                    }
                })),
        );
    let footer = view()
        .test_id("review-footer")
        .w_full()
        .flex_shrink_0()
        .items_center()
        .px_4()
        .pt_2()
        .pb_4()
        .bg(tokens::review_backdrop)
        .child(dynamic(move || {
            version.get();
            let reveal_ok = session.with(|s| can_reveal(&s.borrow()));
            let pairs = if session.with(|s| s.borrow().finished()) {
                vec![(Command::Leave, "Leave")]
            } else if reveal_ok {
                vec![(Command::Reveal, "Show answer")]
            } else {
                vec![
                    (Command::GradeForgot, "Forgot"),
                    (Command::GradeRemembered, "Remembered"),
                    (Command::Shuffle, "Shuffle"),
                    (Command::Leave, "Leave"),
                ]
            };
            let mut row = view()
                .flex_row()
                .items_center()
                .gap_3()
                .test_id("review-hints");
            let mut first = true;
            for (command, label) in pairs {
                let Some(chord) = hint_label(Surface::Session, command) else {
                    continue;
                };
                if !first {
                    row = row.child(text("·").text_xs().text_color(tokens::muted_foreground));
                }
                first = false;
                row = row.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(keycap().chord(chord))
                        .child(text(label).text_xs().text_color(tokens::muted_foreground)),
                );
            }
            row.into_element()
        }));
    // A tall card scrolls the page, not the card; the card is top-anchored so a reveal never moves it.
    view()
        .test_id("study-screen")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(tokens::review_backdrop)
        .child(header)
        .child(
            scroll().flex_1().child(
                view()
                    .test_id("review-canvas")
                    .flex_1()
                    .items_center()
                    .pt(move || tokens::review_top_buffer_for(window().height))
                    .pb_6()
                    .px_4()
                    .bg(tokens::review_backdrop)
                    .child(view().w_full().max_w(tokens::reading_max_width).child(body)),
            ),
        )
        .child(footer)
}
