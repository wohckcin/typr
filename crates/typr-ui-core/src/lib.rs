//! UI behaviour with no toolkit in it: the state machines and change protocol the `typr-ui`
//! components drive. Built without features it depends on nothing, so it tests without a window.

pub mod change;

pub use change::{Change, Controllable, Key, Outcome};
