//! The change protocol: a value that is either owned here or driven by its parent, and the
//! report of a requested change either way.

use std::rc::Rc;

/// A stable identity for an item (a tree node, a row); cheap to clone and compare.
pub type Key = Rc<str>;

/// A requested move to `value`, and why it happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Change<T, R> {
    pub value: T,
    pub reason: R,
}

/// A value that is controlled when the parent supplies one, otherwise held here.
#[derive(Clone, Debug)]
pub struct Controllable<T> {
    controlled: bool,
    value: T,
}

impl<T: PartialEq> Controllable<T> {
    pub fn new(controlled: Option<T>, default: T) -> Self {
        Self {
            controlled: controlled.is_some(),
            value: controlled.unwrap_or(default),
        }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    pub fn is_controlled(&self) -> bool {
        self.controlled
    }

    /// Follows the parent's latest value; `None` keeps the current one and goes uncontrolled.
    pub fn sync(&mut self, controlled: Option<T>) {
        self.controlled = controlled.is_some();
        if let Some(value) = controlled {
            self.value = value;
        }
    }

    /// Reports a move to `next`. It is stored only when uncontrolled; a controlled value waits for
    /// the parent's `sync`. Asking for the current value reports nothing.
    pub fn request<R>(&mut self, next: T, reason: R) -> Option<Change<T, R>>
    where
        T: Clone,
    {
        if next == self.value {
            return None;
        }
        if !self.controlled {
            self.value = next.clone();
        }
        Some(Change {
            value: next,
            reason,
        })
    }
}

/// What a behaviour hands back from an input: the events to emit and where focus should go.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome<E> {
    pub events: Vec<E>,
    pub focus: Option<Key>,
}

impl<E> Default for Outcome<E> {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            focus: None,
        }
    }
}

impl<E> Outcome<E> {
    pub fn none() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uncontrolled_request_stores_and_reports() {
        let mut value = Controllable::new(None, 1);
        let change = value.request(2, "press");
        assert_eq!(
            change,
            Some(Change {
                value: 2,
                reason: "press"
            })
        );
        assert_eq!(value.get(), &2);
    }

    #[test]
    fn controlled_request_reports_but_keeps_value() {
        let mut value = Controllable::new(Some(1), 0);
        assert!(value.request(2, ()).is_some());
        assert_eq!(value.get(), &1);
        value.sync(Some(2));
        assert_eq!(value.get(), &2);
    }

    #[test]
    fn same_value_is_no_change() {
        let mut value = Controllable::new(None, 1);
        assert_eq!(value.request(1, ()), None);
    }
}
