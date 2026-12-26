//! The card grid: the cards of the selected deck as tiles in a virtual list, each showing its
//! first side, how many sides it hides, and its tags.
//!
//! The tiles are data; a cell is made once and given other tiles as it is recycled, so it reads its
//! row through a computed keyed by the index.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use nsh_core::prelude::*;

use typr_core::content::{embed, hidden, sides};
use typr_core::model::{CardKind, CardSummary, Id, Snapshot};
pub use typr_core::schedule::{Schedule, schedule_of};

use crate::ui::{
    button::{Variant, icon_button},
    checkbox::checkbox,
    icons::{self, IconSize, Lucide},
    motion,
    size::Size,
    status::badge,
    surface::{self, dashed_card},
    text_view::text_view,
    toggle::toggle,
    tokens,
    tooltip::tooltip,
    typography::TypographyExt,
};

/// The key of the trailing New card slot: no card has it, so the list's keys stay unique.
const NEW_SLOT: i64 = i64::MIN;

/// What a tile is given for a width: `content_width` shared across its columns.
fn tile_width(content_width: f32) -> f32 {
    let columns = tokens::grid_columns(content_width) as f32;
    (content_width - (columns - 1.0) * tokens::GRID_GAP) / columns
}

/// One card's tile: what it shows, read from the snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Tile {
    /// Identifies the card; the list keys its rows on it.
    pub id: i64,
    /// The first side, as its preview text.
    pub preview: SharedString,
    /// Sides beyond the first, which the tile states rather than shows.
    pub hidden_sides: usize,
    /// The card's tags, in the order they were set.
    pub tags: Vec<SharedString>,
    /// Where the card's schedule stands.
    pub schedule: Schedule,
    /// Whether the card is pinned to the top of its deck.
    pub pinned: bool,
    /// The card's own reverse choice; `None` inherits.
    pub reverse: Option<bool>,
    /// Whether the card is asked both ways once its deck and the library default are counted.
    pub both_ways: bool,
}

impl Tile {
    /// A new tile for `id` showing `preview`, with no hidden sides, tags, or pin.
    pub fn new(id: i64, preview: impl Into<SharedString>) -> Self {
        Self {
            id,
            preview: preview.into(),
            ..Self::default()
        }
    }
}

/// The first side of a card as a tile shows it. A tile shows the question, so every hidden span is
/// masked and labelled by its group; a split side loses its trailing line break, which would read as
/// an empty line. Masking only the first group would leave the other answers readable in the grid.
pub fn first_side(markdown: &str) -> String {
    let shape = hidden::shape(markdown);
    match &shape {
        hidden::Shape::Hidden { .. } => hidden::masked_all(markdown, &shape),
        hidden::Shape::Sides(_) => sides::split(markdown)
            .first()
            .map(|side| side.trim_end().to_string())
            .unwrap_or_default(),
    }
}

/// Whether `card` is asked both ways: its own choice, else the nearest deck's, else the library
/// default. This is the walk the store's `deck_reverse` view makes, over the snapshot.
pub fn both_ways(snapshot: &Snapshot, card: &CardSummary) -> bool {
    let mut deck = Some(card.deck);
    let mut inherited = card.reverse;
    while inherited.is_none() {
        let Some(found) = deck.and_then(|id| snapshot.decks.iter().find(|d| d.id == id)) else {
            break;
        };
        inherited = found.reverse;
        deck = found.parent;
    }
    inherited.unwrap_or(snapshot.settings.reverse_default)
}

/// The tile a card draws, from its snapshot row; `both_ways` is [`both_ways`] for the card.
pub fn tile_of(card: &CardSummary, now_ms: i64, both_ways: bool) -> Tile {
    // A diagram has no text: its tile says what the picture shows.
    let preview = match card.kind {
        CardKind::Diagram => card.caption.clone().unwrap_or_default(),
        _ => first_side(&card.markdown),
    };
    Tile {
        id: card.id,
        preview: preview.into(),
        hidden_sides: (card.sides as usize).saturating_sub(1),
        tags: card
            .tags
            .iter()
            .map(|t| SharedString::from(t.clone()))
            .collect(),
        schedule: schedule_of(card.reviews, card.due_at, now_ms),
        pinned: card.pinned,
        reverse: card.reverse,
        both_ways,
    }
}

/// How a schedule reads on a tile or a row; no schedule reads as New.
pub(crate) fn schedule_text(schedule: Option<Schedule>) -> String {
    match schedule {
        Some(Schedule::New) | None => "New".to_owned(),
        Some(Schedule::Interval(0)) => "Under a day".to_owned(),
        Some(Schedule::Interval(1)) => "1 day".to_owned(),
        Some(Schedule::Interval(days)) => format!("{days} days"),
        Some(Schedule::Due) => "Due".to_owned(),
    }
}

/// Adds `id` to the picked cards, or takes it out when it is there.
pub(crate) fn toggle_picked(picked: Signal<BTreeSet<Id>>, id: Id) {
    picked.update(|set| {
        if !set.remove(&id) {
            set.insert(id);
        }
    });
}

/// A tile or row's box for picking its card: drawn while the pointer or the keyboard is on the card
/// or any card is picked, and always in the tree so Tab and a screen reader reach it.
pub(crate) fn pick_box(
    shown: impl Fn() -> bool + 'static,
    picked: Signal<BTreeSet<Id>>,
    id: impl Fn() -> Option<Id> + Clone + 'static,
    name: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    let checked = {
        let id = id.clone();
        move || id().is_some_and(|id| picked.with(|set| set.contains(&id)))
    };
    let box_view = view()
        .opacity(move || {
            if shown() || picked.with(|set| !set.is_empty()) {
                1.0_f32
            } else {
                0.0_f32
            }
        })
        .focus_within(|s| s.opacity(1.0_f32));
    let box_view = if reduce_motion() {
        box_view
    } else {
        box_view.transition_opacity().duration(motion::INSTANT)
    };
    box_view.child(
        checkbox()
            .compact(true)
            .label(name)
            .checked(checked)
            .on_change(move |_: &bool| {
                if let Some(id) = id() {
                    toggle_picked(picked, id);
                }
            }),
    )
}

/// `list`, keeping the row `index` reads (the chosen card's) in view: scrolled to the nearer edge
/// when the selection moves to a row not wholly shown.
pub(crate) fn follow_chosen(list: List, index: impl Fn() -> Option<usize> + 'static) -> List {
    let handle = element_ref();
    let shown = Rc::new(Cell::new(None::<(usize, usize)>));
    let seen = shown.clone();
    effect(move || {
        let (Some(at), Some((first, last))) = (index(), shown.get()) else {
            return;
        };
        let edge = if at < first {
            0.0
        } else if at > last {
            1.0
        } else {
            return;
        };
        handle.scroll_to_index(
            u32::try_from(at).unwrap_or(u32::MAX),
            Percentage(edge),
            Points::ZERO,
            false,
        );
    });
    list.viewability(Viewability {
        item_visible_threshold: Some(Percentage(1.0)),
        ..Viewability::default()
    })
    .on_viewable_items_change(move |items: &ViewableItems| seen.set(items.viewable))
    .element_ref(&handle)
}

/// The index of the chosen card among `tiles`.
pub(crate) fn chosen_index(tiles: Memo<Vec<Tile>>, chosen: Signal<Option<Id>>) -> Option<usize> {
    let id = chosen.get()?;
    tiles.with(|t| t.iter().position(|t| t.id == id))
}

/// What a tile does, shared by every cell.
#[derive(Clone)]
struct Handlers {
    width: Rc<dyn Fn() -> f32>,
    new: Rc<dyn Fn()>,
    open: Rc<dyn Fn(i64)>,
    delete: Rc<dyn Fn(i64)>,
    pin: Rc<dyn Fn(Id, bool)>,
    reverse: Rc<dyn Fn(Id, Option<bool>)>,
}

/// The grid over `tiles`, then a New card slot while `offers_new` holds. `content_width` is the width the grid has to work
/// with: the window less the sidebar, as it is now, and the page's padding. The column count and each
/// tile's width come from it, so a narrow window shows one full tile rather than two squeezed ones.
#[allow(clippy::too_many_arguments)]
pub fn grid(
    tiles: Memo<Vec<Tile>>,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    content_width: impl Fn() -> f32 + Clone + 'static,
    on_new: impl Fn() + 'static,
    offers_new: impl Fn() -> bool + Clone + 'static,
    on_open: impl Fn(i64) + 'static,
    on_delete: impl Fn(i64) + 'static,
    on_pin: impl Fn(Id, bool) + 'static,
    on_reverse: impl Fn(Id, Option<bool>) + 'static,
) -> impl IntoElement {
    let columns = content_width.clone();
    let handlers = Handlers {
        width: Rc::new(content_width),
        new: Rc::new(on_new),
        open: Rc::new(on_open),
        delete: Rc::new(on_delete),
        pin: Rc::new(on_pin),
        reverse: Rc::new(on_reverse),
    };
    let keyed = offers_new.clone();
    let list = list(
        move || tiles.with(Vec::len) + usize::from(offers_new()),
        move |at| slot(tiles, at, chosen, picked, handlers.clone()),
    )
    .columns(move || tokens::grid_columns(columns()))
    .row_gap(tokens::grid_gap())
    .column_gap(tokens::grid_gap())
    .keys(move || {
        let slot = keyed().then_some(NEW_SLOT);
        tiles.with(|t| t.iter().map(|t| t.id).chain(slot).collect::<Vec<_>>())
    })
    .estimated_item_size(tokens::tile_estimate())
    .flex_1();
    view()
        .flex_1()
        .child(follow_chosen(list, move || chosen_index(tiles, chosen)))
}

/// A cell of the list: a card's tile, or the New card slot after the last. A recycled cell may
/// move from one to the other, so it chooses by its current index.
fn slot(
    tiles: Memo<Vec<Tile>>,
    at: Position,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    handlers: Handlers,
) -> impl IntoElement {
    let is_new = computed(move || at.index() >= tiles.with(Vec::len));
    dynamic(move || {
        if is_new.get() {
            let new = handlers.new.clone();
            view()
                .w_full()
                .h(tokens::tile_height())
                .child(
                    dashed_card()
                        .label("New card")
                        .icon(Some(Lucide::Plus.into()))
                        .on_press(move || new()),
                )
                .into_element()
        } else {
            tile_cell(tiles, at, chosen, picked, handlers.clone()).into_element()
        }
    })
}

/// How a tile's name reads to a screen reader: the first side, or "card" when it has none.
pub(crate) fn spoken(
    verb: &'static str,
    preview: impl Fn() -> SharedString + 'static,
) -> impl Fn() -> SharedString {
    move || {
        let name = embed::plain(&preview());
        if name.is_empty() {
            format!("{verb} card").into()
        } else {
            format!("{verb} {name}").into()
        }
    }
}

/// A cell's tile. It keeps no state: every binding reads the tile at its current index.
fn tile_cell(
    tiles: Memo<Vec<Tile>>,
    at: Position,
    chosen: Signal<Option<Id>>,
    picked: Signal<BTreeSet<Id>>,
    handlers: Handlers,
) -> impl IntoElement {
    let tile = computed(move || tiles.with(|t| t.get(at.index()).cloned()));
    let preview = move || tile.with(|t| t.as_ref().map(|t| t.preview.clone()).unwrap_or_default());
    let hidden = move || tile.with(|t| t.as_ref().map_or(0, |t| t.hidden_sides));
    let pinned = move || tile.with(|t| t.as_ref().is_some_and(|t| t.pinned));
    let both = move || tile.with(|t| t.as_ref().is_some_and(|t| t.both_ways));
    let id = move || tile.with(|t| t.as_ref().map(|t| t.id));
    let schedule = move || tile.with(|t| schedule_text(t.as_ref().map(|t| t.schedule)));
    // The pointer anywhere on the tile, or the keyboard's card, shows the quick actions.
    let hovered = signal(false);
    let width = handlers.width.clone();
    let tag_row = move || {
        let tags = tile.with(|t| t.as_ref().map(|t| t.tags.clone()).unwrap_or_default());
        let names: Vec<&str> = tags.iter().map(|t| t.as_ref()).collect();
        let shown = tokens::tags_that_fit(tile_width(width()), &names);
        let more = tags.len() - shown;
        let mut row = view().flex_row().gap_1();
        for tag in tags.into_iter().take(shown) {
            row = row.child(badge().label(tag));
        }
        if more > 0 {
            row = row.child(badge().label(format!("{more} more")));
        }
        row
    };
    let on = |act: Rc<dyn Fn(i64)>| {
        move || {
            if let Some(id) = id() {
                act(id);
            }
        }
    };
    let press = on(handlers.open.clone());
    let shift_press = move || {
        if let Some(id) = id() {
            toggle_picked(picked, id);
        }
    };
    let edit = on(handlers.open.clone());
    let trash = on(handlers.delete.clone());
    let pin = {
        let pin = handlers.pin.clone();
        move || {
            if let Some(id) = id() {
                pin(id, !pinned());
            }
        }
    };
    let reverse = {
        let reverse = handlers.reverse.clone();
        move |next: &bool| {
            if let Some(id) = id() {
                reverse(id, Some(*next));
            }
        }
    };
    let named = move || -> SharedString { embed::plain(&preview()).into() };
    // The keyboard's card wears a ring, by identity so a filter or a reorder cannot move it to a
    // different card at the same position.
    let is_chosen = move || {
        let chosen_id = chosen.get();
        tile.with(|t| t.as_ref().is_some_and(|t| chosen_id == Some(t.id)))
    };
    // shortcut: a long preview is guessed from its text, since its height is known only once
    // drawn; replace with a measured overflow when the text view reports one.
    let fades = move || {
        let text = preview();
        text.lines().count() > 6 || text.len() > 240
    };
    let preview_box = view()
        .relative()
        .pr_6()
        .max_h(tokens::tile_preview_max_height())
        .overflow_hidden()
        // Not card_text: a tile is a short text preview of fixed height, so a picture shows its alt.
        .child(dynamic(move || {
            let source = preview();
            if source.trim().is_empty() {
                text("Untitled card")
                    .role_body()
                    .text_color(tokens::muted_foreground)
                    .into_element()
            } else {
                text_view().source(source).compact(true).into_element()
            }
        }))
        .child(dynamic(move || {
            fades().then(|| {
                let surface_fill = if hovered.get() {
                    tokens::card_hover
                } else {
                    tokens::card
                };
                view()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .child(view().h_1().bg(move || surface_fill().opacity(0.3)))
                    .child(view().h_1().bg(move || surface_fill().opacity(0.6)))
                    .child(view().h_2().bg(move || surface_fill().opacity(0.9)))
            })
        }));
    // Hidden until the pointer or the keyboard is on it, but always in the tree: a control that is
    // not drawn still has to be reachable by Tab and by a screen reader.
    let shown = move || hovered.get() || is_chosen();
    let status_row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(Size::Sm.min_height())
        .opacity(move || if shown() { 0.0_f32 } else { 1.0_f32 })
        .focus_within(|s| s.opacity(0.0_f32))
        .child(
            text(schedule)
                .role_meta()
                .role_numeric()
                .text_color(tokens::muted_foreground),
        )
        .child(dynamic(move || {
            both().then(|| {
                icons::labeled_icon(Lucide::ArrowLeftRight, IconSize::Sm, "Both ways")
                    .test_id("tile-both-ways")
                    .text_color(tokens::muted_foreground)
            })
        }));
    let status_row = if reduce_motion() {
        status_row
    } else {
        status_row.transition_opacity().duration(motion::INSTANT)
    };
    let quick = view()
        .absolute()
        .inset(tokens::flush())
        .flex_row()
        .items_center()
        .justify_between()
        .gap_1()
        .opacity(move || if shown() { 1.0_f32 } else { 0.0_f32 })
        .focus_within(|s| s.opacity(1.0_f32))
        .child(
            toggle()
                .size(Size::Sm)
                .label("Ask both ways")
                .icon(Some(Lucide::ArrowLeftRight.into()))
                .pressed(both)
                .on_change(reverse),
        )
        .child(
            view()
                .flex_row()
                .gap_1()
                .child(
                    icon_button()
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .icon(Lucide::Pencil)
                        .accessible(spoken("Edit", preview))
                        .tooltip(tooltip().label("Edit"))
                        .on_press(edit),
                )
                .child(
                    icon_button()
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .icon(move || -> SharedString {
                            if pinned() {
                                Lucide::PinOff
                            } else {
                                Lucide::Pin
                            }
                            .into()
                        })
                        .accessible(move || {
                            let verb = if pinned() { "Unpin" } else { "Pin" };
                            spoken(verb, preview)()
                        })
                        .tooltip(tooltip().label(move || if pinned() { "Unpin" } else { "Pin" }))
                        .on_press(pin),
                )
                .child(
                    icon_button()
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .icon(Lucide::Trash)
                        .accessible(spoken("Trash", preview))
                        .tooltip(tooltip().label("Trash"))
                        .on_press(trash),
                ),
        );
    let quick = if reduce_motion() {
        quick
    } else {
        quick
            .translate_y(move || tokens::points(if shown() { 0.0 } else { motion::RISE }))
            .transition_opacity()
            .transition_transform()
            .duration(motion::INSTANT)
            .ease_out()
    };
    let footer_slot = view()
        .relative()
        .w_full()
        .min_h(Size::Sm.min_height())
        .child(status_row)
        .child(quick);
    view()
        .relative()
        .h_full()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(
            surface::interactive_card(is_chosen, move || hovered.get())
                .p_3()
                .h(tokens::tile_height())
                .justify_between()
                .gap_2()
                .child(
                    crate::ui::button::tile()
                        .label(named)
                        .hover_fill(false)
                        .on_press(press)
                        .on_shift_press(shift_press)
                        .child(
                            view()
                                .gap_2()
                                .child(preview_box)
                                .child(dynamic(move || {
                                    if !pinned() {
                                        return view().into_element();
                                    }
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .child(badge().label("Pinned"))
                                        .into_element()
                                }))
                                .child(dynamic(move || {
                                    let n = hidden();
                                    if n == 0 {
                                        return view().into_element();
                                    }
                                    let label = if n == 1 {
                                        "1 hidden side".to_owned()
                                    } else {
                                        format!("{n} hidden sides")
                                    };
                                    text(label)
                                        .role_meta()
                                        .role_numeric()
                                        .text_color(tokens::muted_foreground)
                                        .into_element()
                                }))
                                .child(dynamic(move || tag_row().into_element())),
                        ),
                )
                .child(footer_slot),
        )
        // In the tile's corner rather than the schedule row, so while hidden it leaves no gap there.
        .child(view().absolute().top_0().right_0().p_2().child(pick_box(
            shown,
            picked,
            id,
            spoken("Select", preview),
        )))
}
