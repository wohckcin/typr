//! The app's styled layer: the one place a control's look comes from.
//!
//! `nsh_base` supplies behaviour and no appearance, so every screen draws with a component from
//! here ([`button`], [`input`], ...) rather than with a base control. Colours, radii and durations
//! are named in [`tokens`] and [`motion`]; a screen that writes a value of its own is the defect
//! `tests/tokens.rs` looks for.

pub mod components;
pub mod foundation;

// Screens reach a component as `ui::button` and a token as `ui::tokens`, not through the folder.
pub use components::*;
pub use foundation::*;
