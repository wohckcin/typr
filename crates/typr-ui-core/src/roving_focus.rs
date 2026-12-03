//! Which item keyboard focus lands on next, skipping disabled items.

use crate::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Next,
    Prev,
    First,
    Last,
}

/// The item to focus after `m`, or `None` when every item is disabled. Without `wrap`, moving
/// past an edge stays on the edge item so the key counts as handled.
pub fn step(order: &[(Key, bool)], from: Option<&Key>, m: Move, wrap: bool) -> Option<Key> {
    let len = order.len();
    let at = from.and_then(|f| order.iter().position(|(k, _)| k == f));
    // Candidate indices in the order they are tried.
    let tries: Vec<usize> = match (m, at) {
        (Move::First, _) | (Move::Next, None) => (0..len).collect(),
        (Move::Last, _) | (Move::Prev, None) => (0..len).rev().collect(),
        (Move::Next, Some(i)) if wrap => (1..=len).map(|o| (i + o) % len).collect(),
        (Move::Next, Some(i)) => (i + 1..len).collect(),
        (Move::Prev, Some(i)) if wrap => (1..=len).map(|o| (i + len - o) % len).collect(),
        (Move::Prev, Some(i)) => (0..i).rev().collect(),
    };
    tries
        .into_iter()
        .find(|&i| !order[i].1)
        // At an edge without wrapping, stay put so the key still counts as handled.
        .or(at.filter(|&i| !order[i].1))
        .map(|i| order[i].0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(spec: &[(&str, bool)]) -> Vec<(Key, bool)> {
        spec.iter().map(|(k, d)| (Key::from(*k), *d)).collect()
    }

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    #[test]
    fn step_skips_disabled() {
        let o = order(&[("a", false), ("b", true), ("c", false)]);
        assert_eq!(step(&o, Some(&key("a")), Move::Next, false), Some(key("c")));
        assert_eq!(step(&o, Some(&key("c")), Move::Prev, false), Some(key("a")));
    }

    #[test]
    fn first_and_last_land_on_enabled() {
        let o = order(&[("a", true), ("b", false), ("c", true)]);
        assert_eq!(step(&o, None, Move::First, false), Some(key("b")));
        assert_eq!(step(&o, None, Move::Last, false), Some(key("b")));
    }

    #[test]
    fn step_without_wrap_stops_at_edge() {
        let o = order(&[("a", false), ("b", false)]);
        assert_eq!(step(&o, Some(&key("b")), Move::Next, false), Some(key("b")));
        assert_eq!(step(&o, Some(&key("a")), Move::Prev, false), Some(key("a")));
    }

    #[test]
    fn step_wraps_and_none_starts_at_edges() {
        let o = order(&[("a", false), ("b", false)]);
        assert_eq!(step(&o, Some(&key("b")), Move::Next, true), Some(key("a")));
        assert_eq!(step(&o, Some(&key("a")), Move::Prev, true), Some(key("b")));
        assert_eq!(step(&o, None, Move::Next, false), Some(key("a")));
        assert_eq!(step(&o, None, Move::Prev, false), Some(key("b")));
    }

    #[test]
    fn all_disabled_or_empty_gives_none() {
        assert_eq!(step(&order(&[("a", true)]), None, Move::Next, true), None);
        assert_eq!(step(&[], None, Move::Next, true), None);
    }
}
