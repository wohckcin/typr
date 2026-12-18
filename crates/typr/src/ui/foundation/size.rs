//! The app's control sizes: one value that sets a control's height, horizontal padding, text size
//! and radius together.
//!
//! These are the app's own control geometry, not spacing: the numbers are Nex's compact desktop
//! frames (24, 28, and 36 point tiers), so they live here rather than at a call site. Everything
//! else a screen draws uses the spacing and type scale.

use nsh_core::element::{PropEnum, Text};
use nsh_core::prelude::*;

use super::tokens;

/// The diameter of a state dot, beside the text that names the state.
pub fn dot() -> Points {
    px(8.0)
}

/// A control's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum Size {
    /// A dense toolbar control.
    Sm,
    /// The ordinary control.
    #[default]
    Md,
    /// A comfortable control for a sparse form.
    Lg,
}

impl Size {
    /// The height a control is at least, so a larger text size grows the frame.
    pub fn min_height(self) -> Points {
        match self {
            Size::Sm => px(24.0),
            Size::Md => px(28.0),
            Size::Lg => px(36.0),
        }
    }

    /// The horizontal padding inside a control.
    pub fn pad_x(self) -> Points {
        match self {
            Size::Sm => px(10.0),
            Size::Md => px(12.0),
            Size::Lg => px(16.0),
        }
    }

    /// The vertical padding inside a control, so text keeps its room once the frame grows.
    pub fn pad_y(self) -> Points {
        match self {
            Size::Sm => px(2.0),
            Size::Md => px(4.0),
            Size::Lg => px(6.0),
        }
    }

    /// The radius a rectangular control of this size wears (`radius-field` for `Sm`, `radius` for
    /// `Md`/`Lg`); capsule controls explicitly use `rounded_full()`.
    pub fn radius(self) -> Points {
        match self {
            Size::Sm => tokens::radius_field(),
            Size::Md | Size::Lg => tokens::radius(),
        }
    }

    /// A label at this size's step of the type scale.
    pub fn text(self, label: impl IntoReactive<SharedString>) -> Text {
        match self {
            Size::Sm => text(label).text_xs(),
            Size::Md => text(label).text_sm(),
            Size::Lg => text(label).text_base(),
        }
    }
}
