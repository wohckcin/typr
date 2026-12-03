//! The app's styled layer: the one place a control's look comes from.
//!
//! `nsh_base` supplies behaviour and no appearance, so every screen draws with a component from
//! here ([`button`], [`input`], ...) rather than with a base control. Colours, radii and durations
//! are named in [`tokens`] and [`motion`]; a screen that writes a value of its own is the defect
//! `tests/tokens.rs` looks for.

pub mod button;
pub mod checkbox;
pub mod command;
pub mod dialog;
pub mod editor;
pub mod input;
pub mod markdown_support;
pub mod menu;
pub mod motion;
pub mod popover;
pub mod rows;
pub mod select;
pub mod size;
pub mod status;
pub mod surface;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod text_view;
pub mod toast;
pub mod toggle;
pub mod tokens;
pub mod tree;
