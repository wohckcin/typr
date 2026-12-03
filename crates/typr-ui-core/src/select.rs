//! The select's state: the chosen value, whether the popup is open, and the search text.
//! Filtering lives in [`crate::text_match`]; highlight and typeahead stay with the toolkit.

use std::rc::Rc;

use crate::{Change, Controllable, Key};

/// Why the selected value changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum SelectValueChangeReason {
    /// An option was picked.
    #[default]
    Pick,
    /// The selection was cleared.
    Clear,
}

/// Why the search text changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum SelectQueryChangeReason {
    /// The user typed.
    #[default]
    Input,
    /// The popup opened or closed and the query went back to its default.
    Reset,
}

pub type SelectValueChange = Change<Option<Key>, SelectValueChangeReason>;
pub type SelectQueryChange = Change<Rc<str>, SelectQueryChangeReason>;

/// What the closed trigger shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedValue {
    pub value: Option<Key>,
    /// The chosen option's title, the raw value when no option matches, empty when nothing is chosen.
    pub label: Rc<str>,
    /// Whether nothing is chosen so the placeholder shows.
    pub placeholder: bool,
}

/// Resolves the trigger's display from `(value, title)` `options`.
pub fn resolve_value_state<'a>(
    options: impl IntoIterator<Item = (&'a str, &'a str)>,
    value: Option<Key>,
) -> ResolvedValue {
    let Some(raw) = value else {
        return ResolvedValue {
            value: None,
            label: Rc::from(""),
            placeholder: true,
        };
    };
    let label = options
        .into_iter()
        .find(|(v, _)| *v == &*raw)
        .map_or_else(|| raw.clone(), |(_, title)| Rc::from(title));
    ResolvedValue {
        value: Some(raw),
        label,
        placeholder: false,
    }
}

pub struct SelectPrimitive {
    value: Controllable<Option<Key>>,
    open: Controllable<bool>,
    query: Controllable<Rc<str>>,
    disabled: bool,
    read_only: bool,
}

impl SelectPrimitive {
    pub fn new(default_value: Option<Key>, default_open: bool, default_query: Rc<str>) -> Self {
        Self {
            value: Controllable::new(None, default_value),
            open: Controllable::new(None, default_open),
            query: Controllable::new(None, default_query),
            disabled: false,
            read_only: false,
        }
    }

    /// Follows the parent's controlled `value` (`Some(None)` is a controlled empty selection),
    /// `open` and `query`; `None` leaves each uncontrolled.
    pub fn sync(
        &mut self,
        value: Option<Option<Key>>,
        open: Option<bool>,
        query: Option<Rc<str>>,
        disabled: bool,
        read_only: bool,
    ) {
        self.value.sync(value);
        self.open.sync(open);
        self.query.sync(query);
        self.disabled = disabled;
        self.read_only = read_only;
    }

    fn locked(&self) -> bool {
        self.disabled || self.read_only
    }

    pub fn value(&self) -> Option<&Key> {
        self.value.get().as_ref()
    }

    /// Never open while disabled or read-only.
    pub fn is_open(&self) -> bool {
        !self.locked() && *self.open.get()
    }

    pub fn query(&self) -> &Rc<str> {
        self.query.get()
    }

    /// The user picked or cleared; nothing is reported when locked or unchanged.
    pub fn change_value(&mut self, next: Option<Key>) -> Option<SelectValueChange> {
        if self.locked() {
            return None;
        }
        let reason = if next.is_some() {
            SelectValueChangeReason::Pick
        } else {
            SelectValueChangeReason::Clear
        };
        self.value.request(next, reason)
    }

    /// The popup wants to open or close, for `reason` (the toolkit's); nothing when locked.
    pub fn change_open<R>(&mut self, next: bool, reason: R) -> Option<Change<bool, R>> {
        if self.locked() {
            return None;
        }
        self.open.request(next, reason)
    }

    /// The user typed `next`.
    pub fn type_query(&mut self, next: Rc<str>) -> Option<SelectQueryChange> {
        self.query.request(next, SelectQueryChangeReason::Input)
    }

    /// The popup opened: an uncontrolled query starts again at `default`, silently.
    pub fn start_query(&mut self, default: Rc<str>) {
        self.query.request(default, SelectQueryChangeReason::Reset);
    }

    /// The popup closed: an uncontrolled query goes back to `default`; a controlled non-empty one
    /// is asked to clear. Reports the change, if any.
    pub fn reset_query(&mut self, default: Rc<str>) -> Option<SelectQueryChange> {
        let next = if self.query.is_controlled() {
            Rc::from("")
        } else {
            default
        };
        self.query.request(next, SelectQueryChangeReason::Reset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    fn prim() -> SelectPrimitive {
        SelectPrimitive::new(None, false, Rc::from(""))
    }

    #[test]
    fn resolve_value_state_finds_titles_or_falls_back() {
        let options = [("apple", "Apple"), ("recent", "Recent Pick")];
        let none = resolve_value_state(options, None);
        assert!(none.placeholder && none.value.is_none() && none.label.is_empty());
        let found = resolve_value_state(options, Some(key("recent")));
        assert_eq!((&*found.label, found.placeholder), ("Recent Pick", false));
        let fallback = resolve_value_state(options, Some(key("custom")));
        assert_eq!(&*fallback.label, "custom");
    }

    #[test]
    fn picking_and_clearing_report_their_reason() {
        let mut p = prim();
        assert_eq!(
            p.change_value(Some(key("a"))).unwrap().reason,
            SelectValueChangeReason::Pick
        );
        assert_eq!(p.value(), Some(&key("a")));
        assert_eq!(
            p.change_value(None).unwrap().reason,
            SelectValueChangeReason::Clear
        );
    }

    #[test]
    fn locked_select_neither_opens_nor_changes() {
        let mut p = prim();
        p.change_open(true, ()).unwrap();
        assert!(p.is_open());
        p.sync(None, None, None, false, true);
        assert!(!p.is_open());
        assert!(p.change_value(Some(key("a"))).is_none());
        assert!(p.change_open(false, ()).is_none());
    }

    #[test]
    fn controlled_open_reports_without_storing() {
        let mut p = prim();
        p.sync(None, Some(false), None, false, false);
        assert!(p.change_open(true, ()).is_some());
        assert!(!p.is_open());
    }

    #[test]
    fn uncontrolled_query_resets_to_default_on_close() {
        let mut p = prim();
        p.type_query(Rc::from("ap"));
        let change = p.reset_query(Rc::from("")).unwrap();
        assert_eq!(&*change.value, "");
        assert_eq!(&**p.query(), "");
        assert!(p.reset_query(Rc::from("")).is_none());
    }

    #[test]
    fn controlled_query_is_asked_to_clear_on_close() {
        let mut p = prim();
        p.sync(None, None, Some(Rc::from("ap")), false, false);
        assert_eq!(&*p.reset_query(Rc::from("x")).unwrap().value, "");
        assert_eq!(&**p.query(), "ap");
    }
}
