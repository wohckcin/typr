//! The command list's state: the highlighted command, the search text, and which command is
//! pending. Filtering lives in [`crate::text_match`]; highlight movement stays with the toolkit.

use std::rc::Rc;

use crate::{Change, Controllable, Key};

/// Why the highlighted command changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum CommandValueChangeReason {
    /// The highlight moved by keyboard or pointer.
    #[default]
    Highlight,
}

/// Why the search text changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "nsh", derive(nsh_core::element::PropEnum))]
pub enum CommandQueryChangeReason {
    /// The user typed.
    #[default]
    Input,
}

pub type CommandValueChange = Change<Option<Key>, CommandValueChangeReason>;
pub type CommandQueryChange = Change<Rc<str>, CommandQueryChangeReason>;

pub struct CommandPrimitive {
    value: Controllable<Option<Key>>,
    query: Controllable<Rc<str>>,
    pending: Option<Key>,
    pending_announcement: Rc<str>,
}

impl CommandPrimitive {
    /// `value` and `query` are the parent's controlled values, if any.
    pub fn new(value: Option<Key>, query: Option<Rc<str>>, default_query: Rc<str>) -> Self {
        Self {
            value: Controllable::new(value.map(Some), None),
            query: Controllable::new(query, default_query),
            pending: None,
            pending_announcement: Rc::from(""),
        }
    }

    pub fn sync(
        &mut self,
        value: Option<Key>,
        query: Option<Rc<str>>,
        pending: Option<Key>,
        pending_announcement: Rc<str>,
    ) {
        self.value.sync(value.map(Some));
        self.query.sync(query);
        self.pending = pending;
        self.pending_announcement = pending_announcement;
    }

    pub fn value(&self) -> Option<&Key> {
        self.value.get().as_ref()
    }

    pub fn query(&self) -> &Rc<str> {
        self.query.get()
    }

    /// The toolkit moved the highlight to `next`.
    pub fn highlight(&mut self, next: Option<Key>) -> Option<CommandValueChange> {
        self.value
            .request(next, CommandValueChangeReason::Highlight)
    }

    /// The user typed `next`.
    pub fn type_query(&mut self, next: Rc<str>) -> Option<CommandQueryChange> {
        self.query.request(next, CommandQueryChangeReason::Input)
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether running `id` should report an action: not while that very command is pending.
    pub fn can_run(&self, id: &Key) -> bool {
        self.pending.as_ref() != Some(id)
    }

    /// What to announce once pending has lasted long enough; `None` when nothing is pending or
    /// the announcement is empty.
    pub fn announcement(&self) -> Option<&str> {
        (self.is_pending() && !self.pending_announcement.is_empty())
            .then_some(&*self.pending_announcement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        Key::from(s)
    }

    fn prim() -> CommandPrimitive {
        CommandPrimitive::new(None, None, Rc::from(""))
    }

    #[test]
    fn uncontrolled_query_is_stored_and_reported() {
        let mut p = prim();
        let change = p.type_query(Rc::from("se")).unwrap();
        assert_eq!(&*change.value, "se");
        assert_eq!(&**p.query(), "se");
        assert_eq!(p.type_query(Rc::from("se")), None);
    }

    #[test]
    fn controlled_query_reports_without_storing() {
        let mut p = CommandPrimitive::new(None, Some(Rc::from("a")), Rc::from(""));
        assert!(p.type_query(Rc::from("ab")).is_some());
        assert_eq!(&**p.query(), "a");
    }

    #[test]
    fn highlight_is_stored_when_uncontrolled() {
        let mut p = prim();
        assert!(p.highlight(Some(key("open"))).is_some());
        assert_eq!(p.value(), Some(&key("open")));
    }

    #[test]
    fn pending_command_cannot_run_and_announces() {
        let mut p = prim();
        assert_eq!(p.announcement(), None);
        p.sync(None, None, Some(key("save")), Rc::from("Loading"));
        assert!(!p.can_run(&key("save")));
        assert!(p.can_run(&key("open")));
        assert_eq!(p.announcement(), Some("Loading"));
        p.sync(None, None, Some(key("save")), Rc::from(""));
        assert_eq!(p.announcement(), None);
    }
}
