//! How a click or key changes the selected set, by selection mode.

use crate::{Key, TreeMode};

/// Removes repeats, keeping the first occurrence and the order.
pub fn dedup_preserve(values: Vec<Key>) -> Vec<Key> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

/// Clamps a selection to what `mode` allows.
pub fn normalize(values: Vec<Key>, mode: TreeMode) -> Vec<Key> {
    match mode {
        TreeMode::None => Vec::new(),
        TreeMode::Single => values.into_iter().take(1).collect(),
        TreeMode::Multiple => dedup_preserve(values),
    }
}

/// A plain choice of `key`: it becomes the whole selection.
pub fn choose(mode: TreeMode, current: &[Key], key: &Key) -> Vec<Key> {
    match mode {
        TreeMode::None => Vec::new(),
        _ => {
            let _ = current;
            vec![key.clone()]
        }
    }
}

/// Flips `key`: in single mode selecting another item replaces, in multiple mode it adds.
pub fn toggle(mode: TreeMode, current: &[Key], key: &Key) -> Vec<Key> {
    let selected = current.contains(key);
    match mode {
        TreeMode::None => Vec::new(),
        TreeMode::Single if selected => Vec::new(),
        TreeMode::Single => vec![key.clone()],
        TreeMode::Multiple if selected => current.iter().filter(|k| *k != key).cloned().collect(),
        TreeMode::Multiple => dedup_preserve(current.iter().chain([key]).cloned().collect()),
    }
}

/// Adds the selectable items between `anchor` and `to` (inclusive, in `order`) to `current`.
/// Either end missing from `order` leaves `current` as it was.
pub fn extend(
    order: &[Key],
    anchor: &Key,
    to: &Key,
    current: &[Key],
    selectable: impl Fn(&Key) -> bool,
) -> Vec<Key> {
    let pos = |k: &Key| order.iter().position(|o| o == k);
    let (Some(a), Some(b)) = (pos(anchor), pos(to)) else {
        return current.to_vec();
    };
    let range = &order[a.min(b)..=a.max(b)];
    dedup_preserve(
        current
            .iter()
            .chain(range.iter().filter(|k| selectable(k)))
            .cloned()
            .collect(),
    )
}

/// Every selectable item, in order.
pub fn all(order: &[Key], selectable: impl Fn(&Key) -> bool) -> Vec<Key> {
    order.iter().filter(|k| selectable(k)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &[&str]) -> Vec<Key> {
        s.iter().map(|k| Key::from(*k)).collect()
    }

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    #[test]
    fn single_mode_choose_replaces() {
        assert_eq!(
            choose(TreeMode::Single, &keys(&["a"]), &key("b")),
            keys(&["b"])
        );
        assert!(choose(TreeMode::None, &[], &key("b")).is_empty());
    }

    #[test]
    fn toggle_by_mode() {
        let cur = keys(&["a", "b"]);
        assert_eq!(toggle(TreeMode::Multiple, &cur, &key("a")), keys(&["b"]));
        assert_eq!(
            toggle(TreeMode::Multiple, &cur, &key("c")),
            keys(&["a", "b", "c"])
        );
        assert_eq!(
            toggle(TreeMode::Single, &keys(&["a"]), &key("b")),
            keys(&["b"])
        );
        assert!(toggle(TreeMode::Single, &keys(&["a"]), &key("a")).is_empty());
    }

    #[test]
    fn extend_skips_unselectable() {
        let order = keys(&["a", "b", "c", "d"]);
        let got = extend(&order, &key("d"), &key("b"), &keys(&["a"]), |k| &**k != "c");
        assert_eq!(got, keys(&["a", "b", "d"]));
        assert_eq!(
            extend(&order, &key("x"), &key("b"), &keys(&["a"]), |_| true),
            keys(&["a"])
        );
    }

    #[test]
    fn all_normalize_and_dedup_keep_order() {
        let order = keys(&["a", "b", "c"]);
        assert_eq!(all(&order, |k| &**k != "b"), keys(&["a", "c"]));
        assert_eq!(dedup_preserve(keys(&["b", "a", "b"])), keys(&["b", "a"]));
        assert_eq!(normalize(keys(&["b", "a"]), TreeMode::Single), keys(&["b"]));
        assert!(normalize(keys(&["a"]), TreeMode::None).is_empty());
    }
}
