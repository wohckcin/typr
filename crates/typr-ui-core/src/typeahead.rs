//! Type-to-find: a query that builds up while keys arrive close together.

use crate::Key;
use std::rc::Rc;

#[derive(Debug)]
pub struct Typeahead {
    timeout_ms: u64,
    last_at: Option<u64>,
    buffer: String,
}

impl Typeahead {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            timeout_ms,
            last_at: None,
            buffer: String::new(),
        }
    }

    /// Whether a query is still being typed, so a space belongs to it rather than to activation.
    pub fn active(&self, now_ms: u64) -> bool {
        self.last_at.is_some_and(|at| {
            now_ms.saturating_sub(at) < self.timeout_ms && !self.buffer.is_empty()
        })
    }

    /// Adds `ch` to the query and finds the first enabled label that starts with it, searching
    /// from `from` and wrapping. A query of one repeated character cycles through matches.
    pub fn push(
        &mut self,
        ch: char,
        now_ms: u64,
        labels: &[(Key, Rc<str>, bool)],
        from: Option<&Key>,
    ) -> Option<Key> {
        if !self.active(now_ms) {
            self.buffer.clear();
        }
        self.last_at = Some(now_ms);
        self.buffer.push(ch);
        find(labels, from, &self.buffer)
    }
}

fn starts_folded(label: &str, prefix: &str) -> bool {
    let mut label_chars = label.chars().flat_map(char::to_lowercase);
    prefix
        .chars()
        .flat_map(char::to_lowercase)
        .all(|c| label_chars.next() == Some(c))
}

fn find(labels: &[(Key, Rc<str>, bool)], from: Option<&Key>, typed: &str) -> Option<Key> {
    let first = typed.chars().next()?;
    let repeated = typed.chars().all(|c| c == first);
    let single = first.to_string();
    let prefix = if repeated { single.as_str() } else { typed };
    let count = labels.len();
    if count == 0 {
        return None;
    }
    let start = match from.and_then(|f| labels.iter().position(|(k, _, _)| k == f)) {
        Some(idx) if repeated => idx + 1,
        Some(idx) => idx,
        None => 0,
    };
    (0..count)
        .map(|offset| &labels[(start + offset) % count])
        .find(|(_, label, disabled)| !disabled && starts_folded(label, prefix))
        .map(|(k, _, _)| k.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(spec: &[(&str, &str, bool)]) -> Vec<(Key, Rc<str>, bool)> {
        spec.iter()
            .map(|(k, l, d)| (Key::from(*k), Rc::from(*l), *d))
            .collect()
    }

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    #[test]
    fn typeahead_space_continues_active_query() {
        let l = labels(&[
            ("a", "Alpha", false),
            ("n", "N otes", false),
            ("m", "Name", false),
        ]);
        let mut t = Typeahead::new(1000);
        assert_eq!(t.push('n', 0, &l, None), Some(key("n")));
        assert!(t.active(500));
        // "n " only matches "N otes", not "Name".
        assert_eq!(t.push(' ', 500, &l, Some(&key("m"))), Some(key("n")));
        assert!(t.active(900));
    }

    #[test]
    fn typeahead_repeated_letter_cycles() {
        let l = labels(&[
            ("1", "Beta", false),
            ("2", "Bravo", false),
            ("3", "Alpha", false),
        ]);
        let mut t = Typeahead::new(1000);
        assert_eq!(t.push('b', 0, &l, None), Some(key("1")));
        assert_eq!(t.push('b', 100, &l, Some(&key("1"))), Some(key("2")));
        assert_eq!(t.push('b', 200, &l, Some(&key("2"))), Some(key("1")));
    }

    #[test]
    fn typeahead_resets_after_timeout() {
        let l = labels(&[("a", "Apple", false), ("b", "Bat", false)]);
        let mut t = Typeahead::new(1000);
        assert_eq!(t.push('a', 0, &l, None), Some(key("a")));
        assert!(!t.active(1000));
        // A stale "a" must not turn this into the query "ab".
        assert_eq!(t.push('b', 1000, &l, Some(&key("a"))), Some(key("b")));
    }

    #[test]
    fn typeahead_skips_disabled_and_folds_case() {
        let l = labels(&[("a", "Apple", true), ("b", "apricot", false)]);
        let mut t = Typeahead::new(1000);
        assert_eq!(t.push('A', 0, &l, None), Some(key("b")));
    }
}
