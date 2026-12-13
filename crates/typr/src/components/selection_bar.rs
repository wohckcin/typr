//! The floating action bar: what the picked cards can be given at once. It holds no data of its
//! own: it reads how many are picked, says what the person asked as a [`BarAction`], and leaves the
//! doing to its owner.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use nsh_core::prelude::*;
use typr_core::model::Id;

use crate::ui::{
    button::{Variant, button},
    elevation,
    input::{InputSubmit, InputValueChange, input},
    menu::{Entry, menu_of},
    motion,
    popover::popover,
    size::Size,
    tokens,
};

/// What the bar asks of its owner, for every picked card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarAction {
    /// Move the cards to this deck.
    MoveTo(Id),
    /// Add this tag to the cards. It is trimmed and not empty.
    Tag(String),
    /// Pin the cards, or unpin them.
    Pin(bool),
    /// Archive the cards.
    Archive,
    /// Move the cards to the Trash.
    Trash,
    /// Pick nothing.
    Clear,
}

/// The overlay spans the workspace's foot: it lets presses through to the cards on either side of
/// the pill. `None` here would block the pill's buttons too, as would `BoxOnly` on the pill.
const OVERLAY_POINTER: PointerEvents = PointerEvents::BoxNone;
/// The pill and its buttons take presses.
const PILL_POINTER: PointerEvents = PointerEvents::Auto;

/// The bar over `picked` cards, shown while any are. `all_pinned` turns Pin into Unpin; `decks` are
/// the live decks Move to… offers.
pub fn selection_bar(
    picked: Memo<usize>,
    all_pinned: Memo<bool>,
    decks: Memo<Vec<(Id, String)>>,
    on_action: impl Fn(BarAction) + Clone + 'static,
) -> impl IntoElement {
    let shown = computed(move || picked.get() > 0);
    // `mounted` keeps the bar in the tree through its exit; `entered` drives the fade and slide.
    let mounted = signal(false);
    let entered = signal(false);
    // The count the bar last stated, so it does not read "0 selected" while it fades out.
    let last = signal(0usize);
    let timer = Rc::new(RefCell::new(None::<Spawned<()>>));
    effect(move || {
        if shown.get() {
            last.set(picked.get());
        }
    });
    effect(move || {
        let on = shown.get();
        if reduce_motion() {
            mounted.set(on);
            entered.set(on);
        } else if on {
            mounted.set(true);
            *timer.borrow_mut() = Some(request_animation_frame(move |_| entered.set(true)));
        } else {
            entered.set(false);
            *timer.borrow_mut() = Some(set_timeout(
                Duration::from_secs_f32(motion::FAST / 1000.0),
                move || mounted.set(false),
            ));
        }
    });
    dynamic(move || {
        if !mounted.get() {
            return view().into_element();
        }
        // Built untracked: a read while building must not rebuild the bar, which would drop its
        // buttons before they first render.
        untracked(|| bar(last, entered, all_pinned, decks, on_action.clone()))
    })
}

/// The bar itself, over the same memos as [`selection_bar`].
fn bar(
    picked: Signal<usize>,
    entered: Signal<bool>,
    all_pinned: Memo<bool>,
    decks: Memo<Vec<(Id, String)>>,
    on_action: impl Fn(BarAction) + Clone + 'static,
) -> AnyElement {
    {
        let send = |action: BarAction| {
            let on_action = on_action.clone();
            move || on_action(action.clone())
        };
        let step = |label: &'static str, action: BarAction| {
            button()
                .variant(Variant::OnInverted)
                .size(Size::Sm)
                .label(label)
                .on_press(send(action))
        };
        let move_to = {
            let on_action = on_action.clone();
            dynamic(move || {
                let entries = decks
                    .get()
                    .into_iter()
                    .map(|(id, name)| {
                        let on_action = on_action.clone();
                        Entry::new(name, Box::new(move || on_action(BarAction::MoveTo(id))))
                    })
                    .collect::<Vec<_>>();
                menu_of(
                    button()
                        .variant(Variant::OnInverted)
                        .size(Size::Sm)
                        .label("Move to…")
                        .on_press(|| {}),
                    entries,
                )
                .into_element()
            })
        };
        let tag = tag_popover(on_action.clone());
        let pin = dynamic({
            let on_action = on_action.clone();
            move || {
                let pin = !all_pinned.get();
                let label = if pin { "Pin" } else { "Unpin" };
                let on_action = on_action.clone();
                button()
                    .variant(Variant::OnInverted)
                    .size(Size::Sm)
                    .label(label)
                    .on_press(move || on_action(BarAction::Pin(pin)))
                    .into_element()
            }
        });
        let pill = elevation::popup(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(tokens::radius_card)
                .bg(tokens::inverted)
                .test_id("selection-bar")
                .pointer_events(PILL_POINTER),
        );
        // Faded and lowered by `motion::SLIDE` until `entered`, in both directions.
        let pill = if reduce_motion() {
            pill
        } else {
            pill.transition_all()
                .duration(motion::FAST)
                .opacity(move || if entered.get() { 1.0_f32 } else { 0.0_f32 })
                .translate_y(move || {
                    tokens::points(if entered.get() { 0.0 } else { motion::SLIDE })
                })
        };
        let pill = pill.accessibility_elements_hidden(move || !entered.get());
        view()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .pb_6()
            .items_center()
            .pointer_events(OVERLAY_POINTER)
            .child(
                pill.child(
                    text(move || format!("{} selected", picked.get()))
                        .text_sm()
                        .text_color(tokens::inverted_foreground),
                )
                .child(move_to)
                .child(tag)
                .child(pin)
                .child(step("Archive", BarAction::Archive))
                .child(step("Trash", BarAction::Trash))
                .child(step("Clear", BarAction::Clear)),
            )
            .into_element()
    }
}

/// `Tag…`: a popover with one field, where Enter adds the tag.
fn tag_popover(on_action: impl Fn(BarAction) + Clone + 'static) -> impl IntoElement {
    let draft = signal(SharedString::default());
    popover(
        button()
            .variant(Variant::OnInverted)
            .size(Size::Sm)
            .label("Tag…")
            .on_press(|| {}),
        input()
            .size(Size::Sm)
            .auto_focus(true)
            .placeholder("Tag")
            .accessibility_label("Tag")
            .value(move || Some(draft.get()))
            .on_value_change(move |ev: &InputValueChange| draft.set(ev.value.clone()))
            .on_submit(move |ev: &InputSubmit| {
                let name = ev.value.trim().to_owned();
                if name.is_empty() {
                    return;
                }
                draft.set(SharedString::default());
                on_action(BarAction::Tag(name));
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A headless press ignores pointer events, so the bar's reach is pinned here: no view around a
    /// button may refuse a pointer.
    #[test]
    fn the_bars_buttons_receive_presses() {
        assert_eq!(OVERLAY_POINTER, PointerEvents::BoxNone);
        assert!(!matches!(
            PILL_POINTER,
            PointerEvents::None | PointerEvents::BoxOnly
        ));
    }
}
