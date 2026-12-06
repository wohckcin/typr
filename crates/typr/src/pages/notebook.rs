//! The notebook view: the cards as notes, one under another in deck order, each showing every
//! side. A plain scroll of full cards rather than a virtual list, which is what a notebook is.

use std::rc::Rc;

use nsh_core::prelude::*;

use typr_core::content::sides;
use typr_core::model::{CardSummary, Id};

use crate::ui::{
    button::{Variant, button, icon_button},
    icons::Lucide,
    separator::separator,
    size::Size,
    surface::surface,
    text_view::text_view,
    tokens,
};

/// The notebook over `cards`. `chosen` is the card the keys act on; `on_open` edits a card,
/// `on_insert(anchor, below)` adds a card beside it and `on_move(card, up)` steps it along its deck.
pub fn notebook(
    cards: Memo<Vec<CardSummary>>,
    chosen: Signal<Option<Id>>,
    on_open: impl Fn(Id) + 'static,
    on_insert: impl Fn(Id, bool) + 'static,
    on_move: impl Fn(Id, bool) + 'static,
) -> impl IntoElement {
    let open: Rc<dyn Fn(Id)> = Rc::new(on_open);
    let insert: Rc<dyn Fn(Id, bool)> = Rc::new(on_insert);
    let step: Rc<dyn Fn(Id, bool)> = Rc::new(on_move);
    scroll().flex_1().child(dynamic(move || {
        let mut stack = view().w_full().items_center().gap_4().p_4();
        for card in cards.get() {
            stack = stack.child(note(
                card,
                chosen,
                open.clone(),
                insert.clone(),
                step.clone(),
            ));
        }
        stack
    }))
}

/// One note. Its actions and the divider under it show while the pointer or the keyboard is on it,
/// but stay in the tree so Tab and a screen reader reach them.
fn note(
    card: CardSummary,
    chosen: Signal<Option<Id>>,
    open: Rc<dyn Fn(Id)>,
    insert: Rc<dyn Fn(Id, bool)>,
    step: Rc<dyn Fn(Id, bool)>,
) -> impl IntoElement {
    let id = card.id;
    let hovered = signal(false);
    let is_chosen = move || chosen.get() == Some(id);
    let shown = move || {
        if hovered.get() || is_chosen() {
            1.0_f32
        } else {
            0.0_f32
        }
    };
    let mut body = view().gap_3();
    for (at, side) in sides::split(&card.markdown).into_iter().enumerate() {
        if at > 0 {
            body = body.child(separator());
        }
        body = body.child(text_view().source(side.to_owned()));
    }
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
                .on_press(move || up(id, true)),
        )
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::ChevronDown)
                .accessible("Move down")
                .on_press(move || down(id, false)),
        )
        .child(
            button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .label("Edit")
                .on_press(move || open(id)),
        );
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
