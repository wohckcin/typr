//! The notebook view: the cards as notes, one under another in deck order, each showing every
//! side. A plain scroll of full cards rather than a virtual list, which is what a notebook is.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use nsh_core::prelude::*;

use typr_core::content::sides;
use typr_core::model::{CardSummary, Id};

use crate::components::card_text::card_text;
use crate::ui::{
    button::{Variant, button, icon_button},
    icons::Lucide,
    motion,
    separator::separator,
    size::Size,
    surface::surface,
    tokens,
    tooltip::tooltip,
};

/// The notebook over `cards`. `chosen` is the card the keys act on; `inline` draws the editor that
/// replaces the text of the note being edited (one at a time),
/// `on_insert(anchor, below)` adds a card beside it and `on_move(card, up)` steps it along its deck.
pub fn notebook(
    cards: Memo<Vec<CardSummary>>,
    chosen: Signal<Option<Id>>,
    root: PathBuf,
    inline: impl Fn(Id) -> AnyElement + Clone + 'static,
    on_insert: impl Fn(Id, bool) + 'static,
    on_move: impl Fn(Id, bool) + 'static,
) -> impl IntoElement {
    let editing = signal(None::<Id>);
    let insert: Rc<dyn Fn(Id, bool)> = Rc::new(on_insert);
    let step: Rc<dyn Fn(Id, bool)> = Rc::new(on_move);
    // Keyed, so a write to one card leaves the editor open in another note, or in its own, alone.
    let notes = each(
        cards,
        |card: &CardSummary| card.id,
        move |card, _| {
            note(
                card,
                chosen,
                editing,
                root.clone(),
                inline.clone(),
                insert.clone(),
                step.clone(),
            )
        },
    );
    scroll()
        .flex_1()
        .child(view().w_full().items_center().gap_4().p_4().child(notes))
}

/// A card's sides as read-only text, a line between each.
pub fn sides_view(markdown: &str, root: &Path) -> View {
    let mut text_body = view().gap_3();
    for (at, side) in sides::split(markdown).into_iter().enumerate() {
        if at > 0 {
            text_body = text_body.child(separator());
        }
        let side = side.to_owned();
        text_body = text_body.child(card_text(root, move || side.clone().into()));
    }
    text_body
}

/// One note. Its actions and the divider under it show while the pointer or the keyboard is on it,
/// but stay in the tree so Tab and a screen reader reach them.
fn note(
    card: ReadSignal<CardSummary>,
    chosen: Signal<Option<Id>>,
    editing: Signal<Option<Id>>,
    root: PathBuf,
    inline: impl Fn(Id) -> AnyElement + 'static,
    insert: Rc<dyn Fn(Id, bool)>,
    step: Rc<dyn Fn(Id, bool)>,
) -> impl IntoElement {
    let id = card.with_untracked(|card| card.id);
    let hovered = signal(false);
    let is_chosen = move || chosen.get() == Some(id);
    let shown = move || {
        if hovered.get() || is_chosen() {
            1.0_f32
        } else {
            0.0_f32
        }
    };
    let markdown = computed(move || card.with(|card| card.markdown.clone()));
    let body = dynamic(move || {
        if editing.get() == Some(id) {
            return view().flex_1().child(inline(id)).into_element();
        }
        markdown
            .with(|markdown| sides_view(markdown, &root))
            .into_element()
    });
    let (up, down) = (step.clone(), step);
    // Over the note's top-right corner rather than a row of their own, so a hidden row leaves no
    // blank band above the text.
    let actions = view()
        .absolute()
        .top_0()
        .right_0()
        .p_1()
        .flex_row()
        .gap_1()
        .opacity(shown)
        .focus_within(|s| s.opacity(1.0_f32))
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::ChevronUp)
                .accessible("Move up")
                .tooltip(tooltip().label("Move up"))
                .on_press(move || up(id, true)),
        )
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::ChevronDown)
                .accessible("Move down")
                .tooltip(tooltip().label("Move down"))
                .on_press(move || down(id, false)),
        )
        .child(dynamic(move || {
            let on = editing.get() == Some(id);
            button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .label(if on { "Done" } else { "Edit" })
                .on_press(move || editing.set((!on).then_some(id)))
        }));
    let actions = if reduce_motion() {
        actions
    } else {
        actions.transition_opacity().duration(motion::INSTANT)
    };
    let divider = view()
        .flex_row()
        .justify_center()
        .opacity(shown)
        .focus_within(|s| s.opacity(1.0_f32))
        .child(
            button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .label("+ Add card")
                .on_press(move || insert(id, true)),
        );
    let divider = if reduce_motion() {
        divider
    } else {
        divider.transition_opacity().duration(motion::INSTANT)
    };
    view()
        .w_full()
        .max_w(tokens::reading_width())
        .gap_1()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(move || chosen.set(Some(id)))
        .child(
            view()
                .relative()
                .child(
                    surface()
                        .border_color(move || {
                            if is_chosen() {
                                tokens::ring()
                            } else {
                                tokens::card_border()
                            }
                        })
                        .child(body),
                )
                .child(actions),
        )
        .child(divider)
}
