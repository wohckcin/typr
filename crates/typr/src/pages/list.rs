//! The list view: one row per card in a virtual list, its first side on the left and its tags,
//! schedule and quick actions on the right.

use std::collections::BTreeSet;
use std::rc::Rc;

use nsh_core::prelude::*;

use typr_core::content::embed;
use typr_core::model::Id;

use crate::pages::grid::{
    Schedule, Tile, chosen_index, follow_chosen, pick_box, schedule_text, spoken, toggle_picked,
};
use crate::ui::{
    button::{Variant, icon_button},
    icons::Lucide,
    size::Size,
    status::badge,
    tokens,
};

/// Tags a row names before it counts the rest.
const TAGS_SHOWN: usize = 3;

/// The list over `tiles`. `on_open` edits a card and `on_delete` trashes it.
pub fn list(
    tiles: Memo<Vec<Tile>>,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    on_open: impl Fn(i64) + 'static,
    on_delete: impl Fn(i64) + 'static,
) -> impl IntoElement {
    let open: Rc<dyn Fn(i64)> = Rc::new(on_open);
    let delete: Rc<dyn Fn(i64)> = Rc::new(on_delete);
    let list = nsh_core::prelude::list(
        move || tiles.with(Vec::len),
        move |at| row(tiles, at, chosen, picked, open.clone(), delete.clone()),
    )
    .keys(move || tiles.with(|t| t.iter().map(|t| t.id).collect::<Vec<_>>()))
    .estimated_item_size(tokens::list_row_min_height())
    .flex_1();
    view()
        .flex_1()
        .child(follow_chosen(list, move || chosen_index(tiles, chosen)))
}

/// A row. It keeps no state: every binding reads the tile at its current index.
fn row(
    tiles: Memo<Vec<Tile>>,
    at: Position,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    open: Rc<dyn Fn(i64)>,
    delete: Rc<dyn Fn(i64)>,
) -> impl IntoElement {
    let tile = computed(move || tiles.with(|t| t.get(at.index()).cloned()));
    let preview = move || tile.with(|t| t.as_ref().map(|t| t.preview.clone()).unwrap_or_default());
    let id = move || tile.with(|t| t.as_ref().map(|t| t.id));
    let named = move || -> SharedString { embed::plain(&preview()).into() };
    let on = |act: Rc<dyn Fn(i64)>| {
        move || {
            if let Some(id) = id() {
                act(id);
            }
        }
    };
    let press = on(open.clone());
    let shift_press = move || {
        if let Some(id) = id() {
            toggle_picked(picked, id);
        }
    };
    let edit = on(open);
    let trash = on(delete);
    let is_chosen = move || {
        let chosen_id = chosen.get();
        tile.with(|t| t.as_ref().is_some_and(|t| chosen_id == Some(t.id)))
    };
    let hovered = signal(false);
    let shown = move || hovered.get() || is_chosen();
    let tags = move || {
        let tags = tile.with(|t| t.as_ref().map(|t| t.tags.clone()).unwrap_or_default());
        let more = tags.len().saturating_sub(TAGS_SHOWN);
        let mut line = view().flex_row().gap_1();
        for tag in tags.into_iter().take(TAGS_SHOWN) {
            line = line.child(badge().label(tag));
        }
        if more > 0 {
            line = line.child(badge().label(format!("{more} more")));
        }
        line
    };
    let schedule = move || tile.with(|t| schedule_text(t.as_ref().map(|t| t.schedule)));
    let due = move || tile.with(|t| t.as_ref().is_some_and(|t| t.schedule == Schedule::Due));
    // Hidden until the pointer or the keyboard is on the row, but always in the tree so Tab and a
    // screen reader still reach them.
    let quick = view()
        .flex_row()
        .gap_1()
        .opacity(move || if shown() { 1.0_f32 } else { 0.0_f32 })
        .focus_within(|s| s.opacity(1.0_f32))
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::Pencil)
                .accessible(spoken("Edit", preview))
                .on_press(edit),
        )
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::Trash)
                .accessible(spoken("Trash", preview))
                .on_press(trash),
        );
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(tokens::list_row_min_height())
        .px_2()
        .border_b_1()
        .border_color(tokens::border)
        .bg(move || tokens::row_fill(is_chosen()))
        .test_id("list-row")
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(pick_box(shown, picked, id, spoken("Select", preview)))
        .child(
            crate::ui::button::tile()
                .label(named)
                .on_press(press)
                .on_shift_press(shift_press)
                .flex_1()
                .child(text(named).text_color(tokens::foreground).truncate()),
        )
        .child(dynamic(move || tags().into_element()))
        .child(dynamic(move || {
            if due() {
                badge().label(schedule()).into_element()
            } else {
                text(schedule())
                    .text_xs()
                    .text_color(tokens::muted_foreground)
                    .into_element()
            }
        }))
        .child(quick)
}
