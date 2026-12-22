//! The diagram pane: the picture, a cover per rectangle, the drag that draws one, and the geometry
//! that turns a drag into fractions of the picture.

use nsh_core::keyboard::KeyEvent;
use nsh_core::prelude::*;
use nsh_core::{TouchEvent, TouchPhase};
use typr_core::model::MaskRect;

use super::events::{
    Cover, Diagram, EditorEvent, GroupMerge, MaskAdded, MaskGroup, MaskMoved, MaskRemoved,
};
use crate::ui::{
    button::{Variant, action, button},
    text_view::text_view,
    tokens,
};

/// The diagram pane: the picture, a cover per rectangle labelled with its group, a drag across it
/// that adds a rectangle to the last group, and actions that add a rectangle in a new group, merge
/// the picked group into one rectangle or remove the picked group. A cover that has the keyboard
/// moves with the arrows, is resized with Shift and the arrows, and is removed with Delete.
///
/// `live` is the rectangles as the library holds them, followed for as long as the pane is up.
pub fn diagram_pane(
    diagram: Diagram,
    live: impl Fn() -> Vec<Cover> + 'static,
    cx: Scope<EditorEvent>,
) -> impl IntoElement {
    let Diagram { image, caption, .. } = diagram;
    // How large the picture is drawn, and where a finger went down on it.
    let size = signal((300.0_f32, 200.0_f32));
    let from = signal(None::<(f32, f32)>);
    let to = signal(None::<(f32, f32)>);
    let picked = signal(None::<u32>);
    // The covers as drawn, each under a number of its own that outlives a move, so its view and
    // the keyboard on it stay. An arrow moves a cover here at once.
    let shown = signal(Vec::<Keyed>::new());
    effect(move || {
        let rows = live();
        shown.update(|shown| *shown = keep_keys(shown, rows));
    });
    // The cover the arrows have moved and not stored yet, with where it is stored: one write when
    // the key comes up, not one per repeat, each racing the library's answer to the last.
    let held = signal(None::<(u32, Cover)>);
    let flush = move || {
        let Some((key, stored)) = held.get_untracked() else {
            return;
        };
        held.set(None);
        if let Some(now) = cover_of(&shown.get_untracked(), key)
            && now != stored
        {
            cx.emit(EditorEvent::MoveMask(MaskMoved {
                from: stored,
                to: now,
            }));
        }
    };
    // The cover the button asked for, which takes the keyboard when it arrives.
    let wanted = signal(None::<Cover>);
    let chosen = move || {
        let key = picked.get()?;
        shown.with(|shown| cover_of(shown, key))
    };
    let chosen_now = move || cover_of(&shown.get_untracked(), picked.get_untracked()?);
    let layer = each(
        shown,
        |(key, _): &Keyed| *key,
        move |row: ReadSignal<Keyed>, _| {
            let (key, first) = row.get_untracked();
            let cover = move || row.get().1;
            let node = element_ref();
            let focused = signal(false);
            let asked = signal(wanted.get_untracked() == Some(first));
            if asked.get_untracked() {
                wanted.set(None);
            }
            // One press of one of `MASK_KEYS`.
            let act = move |stroke: &str| {
                if matches!(stroke, "delete" | "backspace") {
                    flush();
                    if let Some(mask) = cover_of(&shown.get_untracked(), key) {
                        cx.emit(EditorEvent::RemoveMask(MaskRemoved { mask }));
                    }
                    return;
                }
                let covers = shown.get_untracked();
                let Some(now) = cover_of(&covers, key) else {
                    return;
                };
                let others: Vec<Cover> = covers
                    .iter()
                    .filter(|(other, _)| *other != key)
                    .map(|(_, cover)| *cover)
                    .collect();
                let (arrow, resize) = match stroke.strip_prefix("shift+") {
                    Some(arrow) => (arrow, true),
                    None => (stroke, false),
                };
                let next = stepped(now, arrow, resize, &others);
                if next == now {
                    return;
                }
                if held.get_untracked().is_none() {
                    held.set(Some((key, now)));
                }
                shown.update(|shown| {
                    for (_, cover) in shown.iter_mut().filter(|(other, _)| *other == key) {
                        *cover = next;
                    }
                });
            };
            let place = move || {
                let (left, top, width, height) = cover_box(size.get(), cover().rect());
                [left, top, width, height].map(tokens::points)
            };
            view()
                .absolute()
                .left(move || place()[0])
                .top(move || place()[1])
                .w(move || place()[2])
                .h(move || place()[3])
                .bg(move || match picked.get() == Some(key) {
                    true => tokens::selection(),
                    false => tokens::selection().opacity(0.25),
                })
                .border_1()
                .border_color(tokens::selection)
                // A press from the keyboard or a screen reader picks its group.
                .on_press(move || picked.set(Some(key)))
                .focus_visible(tokens::focus_ring)
                .accessible(true)
                .label(move || format!("rectangle in {}", shown.with(|shown| name_of(shown, key))))
                .element_ref(&node)
                // Its first layout is the first moment it is there to be focused.
                .on_layout(move |_: &Bounds<Points>| {
                    if asked.get_untracked() {
                        asked.set(false);
                        node.focus();
                    }
                })
                .on_key_up(move |event: &KeyEvent| {
                    if event.key.starts_with("Arrow") {
                        flush();
                    }
                })
                .on_focus(move || focused.set(true))
                .on_blur(move || {
                    focused.set(false);
                    flush();
                })
                // While the cover has the keyboard, the arrows and Delete are its own: bound as the
                // focused view's, or the library's bindings of the same keys would take them.
                .child(when(focused, move || {
                    for stroke in MASK_KEYS {
                        on_key_with(
                            stroke,
                            KeyOptions {
                                for_focus: true,
                                repeat: true,
                                ..KeyOptions::default()
                            },
                            act,
                        );
                    }
                    // Inside the ring, in the page's own color, so one of the two shows over any
                    // picture.
                    view()
                        .absolute()
                        .inset(tokens::flush())
                        .border_2()
                        .border_color(tokens::background)
                }))
                .child(text(move || format!("group {}", cover().group)).text_xs())
        },
    );
    let strip = view().flex_row().flex_wrap().gap_2().child(each(
        shown,
        |(key, _): &Keyed| *key,
        move |row: ReadSignal<Keyed>, _| {
            let key = row.get_untracked().0;
            button()
                .variant(Variant::Default)
                .label(move || SharedString::from(capitalized(shown.with(|s| name_of(s, key)))))
                .on_press(move || picked.set(Some(key)))
        },
    ));
    view()
        .flex_1()
        .gap_2()
        .claim_touches(TouchClaim::on_move())
        // A drag across the picture runs from where the finger went down to where it lifted.
        .on_touch(move |event: &TouchEvent| {
            let (width, height) = size.get_untracked();
            // The picture takes the touches itself (`PointerEvents::BoxOnly`), so a finger's
            // position is already relative to it.
            let position = event
                .points
                .first()
                .map(|point| (point.location.x.0, point.location.y.0));
            match event.phase {
                TouchPhase::Start => {
                    if let Some(at) = position {
                        from.set(Some(at));
                        to.set(Some(at));
                    }
                }
                TouchPhase::Move => {
                    if let Some(at) = position {
                        to.set(Some(at));
                    }
                }
                TouchPhase::End | TouchPhase::Cancel => {
                    let started = from.get_untracked();
                    let ended = position.or_else(|| to.get_untracked());
                    from.set(None);
                    to.set(None);
                    let (Some(started), Some(ended), TouchPhase::End) =
                        (started, ended, &event.phase)
                    else {
                        return;
                    };
                    let Some(rect) = rect_from_corners((width, height), started, ended) else {
                        return;
                    };
                    // A drag joins the last group, so repeated drags build one answer.
                    let group = last_group(&shown.get_untracked()).unwrap_or(1);
                    cx.emit(EditorEvent::AddMask(MaskAdded {
                        mask: Cover {
                            group,
                            x: rect.x,
                            y: rect.y,
                            w: rect.w,
                            h: rect.h,
                        },
                    }));
                }
            }
        })
        .child(
            view()
                .relative()
                .flex_1()
                .min_h(tokens::diagram_min_height())
                .overflow_hidden()
                .child(
                    view()
                        .flex_1()
                        .accessible(true)
                        .role(AccessibilityRole::Image)
                        .label("the picture")
                        .pointer_events(PointerEvents::BoxOnly)
                        .on_layout(move |bounds: &Bounds<Points>| {
                            size.set((bounds.size.width.0, bounds.size.height.0));
                        })
                        .child(
                            text("diagram")
                                .text_xs()
                                .text_color(tokens::muted_foreground),
                        )
                        .child(
                            text_view().source(move || SharedString::from(format!("![]({image})"))),
                        ),
                )
                // Beside the picture, not in it, so each cover is heard and focused on its own.
                .child(
                    view()
                        .absolute()
                        .inset(tokens::flush())
                        .pointer_events(PointerEvents::None)
                        .child(layer),
                ),
        )
        .child(text(caption).text_sm())
        .child(strip)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(action(Variant::Default, "Add mask", move || {
                    let covers = shown.get_untracked();
                    let group = last_group(&covers).map_or(1, |last| last + 1);
                    if let Some(mask) = centred(group, &covers) {
                        wanted.set(Some(mask));
                        cx.emit(EditorEvent::AddMask(MaskAdded { mask }));
                    }
                }))
                .child(
                    button()
                        .variant(Variant::Default)
                        .label("Merge group")
                        .disabled(move || chosen().is_none())
                        .on_press(move || {
                            let Some(Cover { group, .. }) = chosen_now() else {
                                return;
                            };
                            let rects: Vec<Cover> = shown
                                .get_untracked()
                                .iter()
                                .map(|(_, cover)| *cover)
                                .filter(|cover| cover.group == group)
                                .collect();
                            cx.emit(EditorEvent::MergeMasks(GroupMerge { group, rects }));
                        }),
                )
                .child(
                    button()
                        .variant(Variant::Default)
                        .label("Remove group")
                        .disabled(move || chosen().is_none())
                        .on_press(move || {
                            if let Some(Cover { group, .. }) = chosen_now() {
                                cx.emit(EditorEvent::RemoveMaskGroup(MaskGroup { group }));
                            }
                        }),
                ),
        )
}

/// A cover under the number its view is kept by.
type Keyed = (u32, Cover);

/// The keys a focused cover answers to.
const MASK_KEYS: [&str; 10] = [
    "left",
    "right",
    "up",
    "down",
    "shift+left",
    "shift+right",
    "shift+up",
    "shift+down",
    "delete",
    "backspace",
];

/// How far one arrow press moves or resizes a cover, as a fraction of the picture.
const STEP: f32 = 0.01;

/// `rows` under the numbers `shown` already gave them: the same cover keeps its own, a changed one
/// takes over a number its group lost, and the order on screen does not change.
fn keep_keys(shown: &[Keyed], mut rows: Vec<Cover>) -> Vec<Keyed> {
    let mut kept: Vec<(u32, u32, Option<Cover>)> = shown
        .iter()
        .map(|&(key, old)| {
            let same = rows.iter().position(|row| *row == old);
            (key, old.group, same.map(|at| rows.remove(at)))
        })
        .collect();
    for (_, group, slot) in kept.iter_mut().filter(|(.., slot)| slot.is_none()) {
        let changed = rows.iter().position(|row| row.group == *group);
        *slot = changed.map(|at| rows.remove(at));
    }
    let next = shown.iter().map(|(key, _)| key + 1).max().unwrap_or(0);
    kept.into_iter()
        .filter_map(|(key, _, slot)| Some((key, slot?)))
        .chain((next..).zip(rows))
        .collect()
}

fn cover_of(shown: &[Keyed], key: u32) -> Option<Cover> {
    let found = shown.iter().find(|(other, _)| *other == key);
    found.map(|(_, cover)| *cover)
}

fn last_group(shown: &[Keyed]) -> Option<u32> {
    shown.iter().map(|(_, cover)| cover.group).max()
}

/// The group of the cover under `key` and its place in it: "group 1, mask 2 of 3".
fn name_of(shown: &[Keyed], key: u32) -> String {
    let Some(group) = cover_of(shown, key).map(|cover| cover.group) else {
        return String::new();
    };
    let mates: Vec<u32> = shown
        .iter()
        .filter(|(_, cover)| cover.group == group)
        .map(|(other, _)| *other)
        .collect();
    let place = mates.iter().take_while(|other| **other != key).count() + 1;
    format!("group {group}, mask {place} of {}", mates.len())
}

fn capitalized(name: String) -> String {
    name.replacen('g', "G", 1)
}

/// The store knows a rectangle by its corners, so no two covers may have the same ones.
fn same_place(a: Cover, b: Cover) -> bool {
    a.rect() == b.rect()
}

/// A fifth of the picture each way at its center, or a little down and right of the covers already
/// there.
fn centred(group: u32, shown: &[Keyed]) -> Option<Cover> {
    (0..9u8)
        .map(|step| {
            let at = 0.4 + 0.05 * f32::from(step);
            Cover::new(group, MaskRect::new(at, at, 0.2, 0.2))
        })
        .find(|new| !shown.iter().any(|(_, cover)| same_place(*cover, *new)))
}

/// `cover` after one press of `arrow`, moved or with `resize` resized, and kept on the picture. A
/// step that would land exactly on one of `others` goes one further.
fn stepped(cover: Cover, arrow: &str, resize: bool, others: &[Cover]) -> Cover {
    let (dx, dy) = match arrow {
        "left" => (-STEP, 0.0),
        "right" => (STEP, 0.0),
        "up" => (0.0, -STEP),
        "down" => (0.0, STEP),
        _ => return cover,
    };
    let mut next = cover;
    loop {
        let before = next;
        if resize {
            next.w = (next.w + dx).max(STEP).min(1.0 - next.x);
            next.h = (next.h + dy).max(STEP).min(1.0 - next.y);
        } else {
            next.x = (next.x + dx).min(1.0 - next.w).max(0.0);
            next.y = (next.y + dy).min(1.0 - next.h).max(0.0);
            // The sum must not pass one by a float's width, which the store would refuse.
            next.w = next.w.min(1.0 - next.x);
            next.h = next.h.min(1.0 - next.y);
        }
        if !others.iter().any(|other| same_place(*other, next)) {
            return next;
        }
        if next == before {
            return cover;
        }
    }
}

/// The rectangle between two points on the picture, as fractions of the pane `size` points wide.
///
/// `None` when either side is under one percent — the spec's floor — so a click or a twitch adds
/// nothing, and when the pane has no size yet.
pub fn rect_from_corners(size: (f32, f32), from: (f32, f32), to: (f32, f32)) -> Option<MaskRect> {
    let (pane_w, pane_h) = size;
    if pane_w <= 0.0 || pane_h <= 0.0 {
        return None;
    }
    let fraction = |value: f32, span: f32| (value / span).clamp(0.0, 1.0);
    let x0 = fraction(from.0.min(to.0), pane_w);
    let x1 = fraction(from.0.max(to.0), pane_w);
    let y0 = fraction(from.1.min(to.1), pane_h);
    let y1 = fraction(from.1.max(to.1), pane_h);
    // The far edge is clamped twice over: a drag that runs off the picture ends at its edge, and
    // the sum stays within one without a float-error overshoot the store would refuse.
    let rect = MaskRect::new(x0, y0, (x1 - x0).min(1.0 - x0), (y1 - y0).min(1.0 - y0));
    if rect.w < 0.01 || rect.h < 0.01 || !rect.inside_the_image() {
        return None;
    }
    Some(rect)
}

/// Where a cover sits inside a pane `size` points wide, in points: `(left, top, width, height)`.
pub fn cover_box(size: (f32, f32), rect: MaskRect) -> (f32, f32, f32, f32) {
    (
        rect.x * size.0,
        rect.y * size.1,
        rect.w * size.0,
        rect.h * size.1,
    )
}
