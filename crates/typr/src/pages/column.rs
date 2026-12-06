//! The column view: the cards as a compact list on the left and the chosen card on the right,
//! read-only, with a find row over its text and an info bar under it.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use nsh_core::prelude::*;

use typr_core::content::sides;
use typr_core::model::{CardSummary, Id, folded};

use crate::pages::grid::{Schedule, Tile, chosen_index, follow_chosen, schedule_text};
use crate::ui::{
    button::{Variant, button, icon_button, tile},
    icons::Lucide,
    input::{InputValueChange, input},
    resizable::column_split,
    separator::separator,
    size::Size,
    status::badge,
    text_view::text_view,
    toggle::toggle,
    tokens,
};

/// Where `needle` occurs in `text`, as byte ranges into `text`. Case and accents are ignored, so
/// `cancion` finds `Canción`. Matches do not overlap; an empty needle finds nothing.
pub fn find_matches(text: &str, needle: &str) -> Vec<Range<usize>> {
    let needle = folded(needle);
    if needle.is_empty() {
        return Vec::new();
    }
    // Fold one character at a time, so every byte of the folded text knows the character it came from.
    let mut flat = String::new();
    let mut source: Vec<Range<usize>> = Vec::new();
    for (start, character) in text.char_indices() {
        let part = folded(character.encode_utf8(&mut [0; 4]));
        source.extend(part.bytes().map(|_| start..start + character.len_utf8()));
        flat.push_str(&part);
    }
    flat.match_indices(&needle)
        .map(|(at, found)| source[at].start..source[at + found.len() - 1].end)
        .collect()
}

/// The column over `cards`, with `tiles` drawing its rows. `chosen` is the card on the right; with
/// none chosen the first is. `on_edit` opens a card in the editor and `on_reverse` is the grid
/// tile's ask-both-ways choice.
pub fn column(
    tiles: Memo<Vec<Tile>>,
    cards: Memo<Vec<CardSummary>>,
    chosen: Signal<Option<Id>>,
    on_edit: impl Fn(Id) + Clone + 'static,
    on_reverse: impl Fn(Id, Option<bool>) + 'static,
) -> impl IntoElement {
    effect(move || {
        let first = cards.with(|c| c.first().map(|c| c.id));
        let held = chosen.get();
        if !cards.with(|c| c.iter().any(|c| Some(c.id) == held)) {
            chosen.set(first);
        }
    });
    let rows = virtual_list(
        move || tiles.with(Vec::len),
        move |at| row(tiles, at, chosen),
    )
    .keys(move || tiles.with(|t| t.iter().map(|t| t.id).collect::<Vec<_>>()))
    .estimated_item_size(tokens::list_row_min_height())
    .flex_1();
    let list = view()
        .flex_1()
        .child(follow_chosen(rows, move || chosen_index(tiles, chosen)));
    column_split(
        signal(tokens::column_list_width()),
        list,
        reading(tiles, cards, chosen, on_edit, Rc::new(on_reverse)),
    )
}

/// A row of the list. It keeps no state: every binding reads the tile at its current index.
fn row(tiles: Memo<Vec<Tile>>, at: Position, chosen: Signal<Option<Id>>) -> impl IntoElement {
    let at_tile = computed(move || tiles.with(|t| t.get(at.index()).cloned()));
    let id = move || at_tile.with(|t| t.as_ref().map(|t| t.id));
    let named = move || -> SharedString {
        at_tile.with(|t| {
            let preview = t.as_ref().map(|t| t.preview.clone()).unwrap_or_default();
            typr_core::content::embed::plain(&preview).into()
        })
    };
    let is_chosen = move || id().is_some() && id() == chosen.get();
    let due = move || at_tile.with(|t| t.as_ref().is_some_and(|t| t.schedule == Schedule::Due));
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(tokens::list_row_min_height())
        .px_2()
        .border_b_1()
        .border_color(tokens::border)
        .bg(move || tokens::row_fill(is_chosen()))
        .test_id("column-row")
        .child(
            tile()
                .label(named)
                .on_press(move || {
                    if let Some(id) = id() {
                        chosen.set(Some(id));
                    }
                })
                .flex_1()
                .child(text(named).text_color(tokens::foreground).truncate()),
        )
        .child(dynamic(move || {
            due().then(|| {
                view()
                    .w_2()
                    .h_2()
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(tokens::progress_fill_strong)
            })
        }))
}

/// The chosen card: the find row, its sides, and the info bar.
fn reading(
    tiles: Memo<Vec<Tile>>,
    cards: Memo<Vec<CardSummary>>,
    chosen: Signal<Option<Id>>,
    on_edit: impl Fn(Id) + Clone + 'static,
    on_reverse: Rc<dyn Fn(Id, Option<bool>)>,
) -> impl IntoElement {
    let card = computed(move || {
        let held = chosen.get();
        cards.with(|c| c.iter().find(|c| Some(c.id) == held).cloned())
    });
    let tile_of = computed(move || {
        let held = chosen.get();
        tiles.with(|t| t.iter().find(|t| Some(t.id) == held).cloned())
    });
    let sides_of = computed(move || {
        card.with(|c| {
            c.as_ref()
                .map(|c| {
                    sides::split(&c.markdown)
                        .into_iter()
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_else(Vec::new)
        })
    });
    let find = signal(String::new());
    // The side each match is in, in reading order.
    let matches = computed(move || {
        let needle = find.get();
        sides_of.with(|sides: &Vec<String>| {
            sides
                .iter()
                .enumerate()
                .flat_map(|(side, text)| find_matches(text, &needle).into_iter().map(move |_| side))
                .collect::<Vec<usize>>()
        })
    });
    let current = signal(0_usize);
    // A new needle or a new card starts again at its first match.
    effect(move || {
        find.get();
        chosen.get();
        current.set(0);
    });
    let refs: Rc<RefCell<Vec<ElementRef>>> = Rc::default();
    let reveal = {
        let refs = refs.clone();
        move |at: usize| {
            let Some(side) = matches.with_untracked(|m| m.get(at).copied()) else {
                return;
            };
            if let Some(side) = refs.borrow().get(side) {
                let mut options = RevealOptions::default();
                options.animated = !reduce_motion();
                side.reveal(options);
            }
        }
    };
    let step = {
        let reveal = reveal.clone();
        move |delta: isize| {
            let n = matches.with_untracked(Vec::len) as isize;
            if n == 0 {
                return;
            }
            let next = (current.get_untracked() as isize + delta).rem_euclid(n) as usize;
            current.set(next);
            reveal(next);
        }
    };
    let (back, forward) = (step.clone(), step);
    let count = move || -> SharedString {
        let n = matches.with(Vec::len);
        if n > 0 {
            // `current` may lag a shorter list for a turn: never read past its end.
            format!("{} of {n}", current.get().min(n - 1) + 1).into()
        } else if find.with(|f| f.is_empty()) {
            SharedString::default()
        } else {
            "No match".into()
        }
    };
    let edit = move || {
        if let Some(id) = chosen.get_untracked() {
            on_edit(id);
        }
    };
    let find_row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            input()
                .size(Size::Sm)
                .accessibility_label("Find in card")
                .placeholder("Find in card")
                .on_value_change({
                    let reveal = reveal.clone();
                    move |ev: &InputValueChange| {
                        find.set(ev.value.to_string());
                        reveal(0);
                    }
                }),
        )
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::ChevronUp)
                .accessible("Previous match")
                .on_press(move || back(-1)),
        )
        .child(
            icon_button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .icon(Lucide::ChevronDown)
                .accessible("Next match")
                .on_press(move || forward(1)),
        )
        .child(text(count).text_xs().text_color(tokens::muted_foreground))
        .child(
            button()
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .label("Edit")
                .on_press(edit),
        );
    let body = dynamic(move || {
        let mut stack = view().gap_3().p_4();
        let mut made = Vec::new();
        for (at, side) in sides_of.get().into_iter().enumerate() {
            if at > 0 {
                stack = stack.child(separator());
            }
            let handle = element_ref();
            made.push(handle);
            stack = stack.child(view().element_ref(&handle).child(text_view().source(side)));
        }
        *refs.borrow_mut() = made;
        stack
    });
    view().flex_1().items_center().child(
        view()
            .flex_1()
            .w_full()
            .max_w(tokens::reading_width())
            .child(view().p_2().child(find_row))
            .child(scroll().flex_1().child(body))
            .child(separator())
            .child(dynamic(move || {
                info(card, tile_of, on_reverse.clone()).into_element()
            })),
    )
}

/// The bar under the card: its tags, due date, schedule, the cards that link to it and the
/// ask-both-ways choice.
fn info(
    card: Memo<Option<CardSummary>>,
    tile_of: Memo<Option<Tile>>,
    on_reverse: Rc<dyn Fn(Id, Option<bool>)>,
) -> impl IntoElement {
    let Some(card) = card.get() else {
        return view();
    };
    let mut bar = view().flex_row().flex_wrap().items_center().gap_2().p_2();
    for tag in &card.tags {
        bar = bar.child(badge().label(tag.clone()));
    }
    let due = card
        .due_at
        .and_then(crate::pages::table::day)
        .map(|day| format!("Due {day}"));
    let schedule = schedule_text(tile_of.with(|t| t.as_ref().map(|t| t.schedule)));
    let muted = |line: String| text(line).text_xs().text_color(tokens::muted_foreground);
    bar = bar.child(muted(schedule));
    if let Some(due) = due {
        bar = bar.child(muted(due));
    }
    if !card.backlinks.is_empty() {
        let names: Vec<&str> = card.backlinks.iter().map(|l| l.name.as_str()).collect();
        bar = bar.child(muted(format!("Linked from {}", names.join(", "))));
    }
    let id = card.id;
    let both = tile_of.with(|t| t.as_ref().is_some_and(|t| t.both_ways));
    bar.child(
        toggle()
            .size(Size::Sm)
            .label("Ask both ways")
            .icon(Some(Lucide::ArrowLeftRight.into()))
            .pressed(both)
            .on_change(move |next: &bool| on_reverse(id, Some(*next))),
    )
}
