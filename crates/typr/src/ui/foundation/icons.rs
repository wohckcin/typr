//! Lucide icon wrapper with Mochi's three desktop size tiers (`14pt`, `16pt`, `18pt`).
//!
//! Screens render glyphs through [`icon`] or [`labeled_icon`] instead of sizing `Svg` elements
//! with raw `px(...)` literals.

use nsh_core::element::{ImageSrc, Svg};
use nsh_core::prelude::*;
pub use nsh_icon::Icon;
pub use nsh_icon_lucide::Lucide;

/// A desktop icon size tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum IconSize {
    /// A compact icon for dense toolbars and inline badges (`14pt`).
    Sm,
    /// The standard body-text icon (`16pt`).
    #[default]
    Md,
    /// A larger icon for primary actions and prominent tiles (`18pt`).
    Lg,
}

impl IconSize {
    /// The icon square side length in points.
    pub fn pts(self) -> f32 {
        match self {
            IconSize::Sm => 14.0,
            IconSize::Md => 16.0,
            IconSize::Lg => 18.0,
        }
    }
}

/// Renders a decorative icon at `size`, hidden from screen readers.
pub fn icon(src: impl IntoReactive<ImageSrc>, size: IconSize) -> Svg {
    nsh_icon::icon(src).size(px(size.pts()))
}

/// Renders an accessible standalone icon at `size` with a screen-reader `label`.
pub fn labeled_icon(
    src: impl IntoReactive<ImageSrc>,
    size: IconSize,
    label: impl Into<SharedString>,
) -> Svg {
    nsh_icon::labeled_icon(src, label).size(px(size.pts()))
}
