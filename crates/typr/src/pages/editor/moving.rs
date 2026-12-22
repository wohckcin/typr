//! The covers the pane draws and the mask being moved: which number each view is kept by, where
//! the arrows put a cover, and when the library's answer replaces what is drawn.

use typr_core::model::MaskRect;

use super::events::{Cover, MaskMoved};

/// A cover under the number its view is kept by.
pub(super) type Keyed = (u32, Cover);

/// The keys a focused cover answers to.
pub(super) const MASK_KEYS: [&str; 10] = [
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

/// The mask being moved. The pane draws a step before the library holds it, so while one is
/// [pending](Moving::pending) what the library holds does not replace what is drawn.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Moving {
    /// Steps not yet sent: the cover as last sent, and as drawn.
    held: Option<MaskMoved>,
    /// How many writes have been sent.
    sent: u32,
}

impl Moving {
    /// The cover drawn at `from` is now drawn at `to`. Gives the write now due, when the steps
    /// held so far were another cover's.
    pub(super) fn step(&mut self, from: Cover, to: Cover) -> Option<MaskMoved> {
        if let Some(held) = self.held.as_mut().filter(|held| held.to == from) {
            held.to = to;
            return None;
        }
        let due = self.take();
        self.held = Some(MaskMoved { from, to });
        due
    }

    /// The steps not yet sent.
    pub(super) fn held(&self) -> Option<MaskMoved> {
        self.held.filter(|held| held.from != held.to)
    }

    /// The write the held steps come to, counted as sent.
    pub(super) fn take(&mut self) -> Option<MaskMoved> {
        let held = self.held();
        self.held = None;
        let held = held?;
        self.sent += 1;
        Some(held)
    }

    /// Whether steps are held or a write is unanswered, after `answered` answers.
    pub(super) fn pending(&self, answered: u32) -> bool {
        self.held.is_some() || self.sent > answered
    }
}

/// `rows` under the numbers `shown` already gave them: the same cover keeps its own, a changed one
/// takes over a number its group lost, and the order on screen does not change.
pub(super) fn keep_keys(shown: &[Keyed], mut rows: Vec<Cover>) -> Vec<Keyed> {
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

pub(super) fn cover_of(shown: &[Keyed], key: u32) -> Option<Cover> {
    let found = shown.iter().find(|(other, _)| *other == key);
    found.map(|(_, cover)| *cover)
}

/// The store knows a rectangle by its corners, so no two covers may have the same ones.
fn same_place(a: Cover, b: Cover) -> bool {
    a.rect() == b.rect()
}

/// A fifth of the picture each way at its center, or a little down and right of the covers already
/// there, in a new group.
pub(super) fn centred(shown: &[Keyed]) -> Option<Cover> {
    (0..9u8)
        .map(|step| {
            let at = 0.4 + 0.05 * f32::from(step);
            Cover::new(0, MaskRect::new(at, at, 0.2, 0.2))
        })
        .find(|new| !shown.iter().any(|(_, cover)| same_place(*cover, *new)))
}

/// `cover` after one press of `arrow`, moved or with `resize` resized, and kept on the picture. A
/// step that would land exactly on one of `others` goes one further.
pub(super) fn stepped(cover: Cover, arrow: &str, resize: bool, others: &[Cover]) -> Cover {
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
