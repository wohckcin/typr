//! Semantic typographic roles, tracking, line-heights, and monospace helpers.
//!
//! Keeps `typr` on the native platform UI font while centralizing hierarchy, tabular numerals,
//! reading leading, and editor/monospace metrics so screens never assemble type styles ad hoc.

use nsh_base::theme;
use nsh_core::LineHeight;
use nsh_core::prelude::{FontWeight, Points, SharedString, Styled, px};

use super::tokens::{big_number_size, deck_title_size};

/// The theme's monospace font family, falling back to `"monospace"` when unset.
pub fn mono_family() -> SharedString {
    theme()
        .font_mono
        .clone()
        .unwrap_or_else(|| SharedString::from("monospace"))
}

/// Source editor font size (`14pt`).
pub fn editor_font_size() -> Points {
    px(14.0)
}

/// Source editor line height (`25pt`, `~1.8×` at `14pt`).
pub fn editor_line_height() -> Points {
    px(25.0)
}

/// Semantic typographic role modifiers for any [`Styled`] element.
pub trait TypographyExt: Styled + Sized {
    /// Page-level display title (`28pt`, bold, `-0.6pt` tracking, `1.2×` line-height).
    fn role_page_title(self) -> Self {
        self.text_size(deck_title_size())
            .font_weight(FontWeight::BOLD)
            .letter_spacing(px(-0.6))
            .line_height(LineHeight::Multiple(1.2))
    }

    /// Dashboard large stat figure (`28pt`, bold, `-0.6pt` tracking, `1.15×` line-height, tabular).
    fn role_big_number(self) -> Self {
        self.text_size(big_number_size())
            .font_weight(FontWeight::BOLD)
            .letter_spacing(px(-0.6))
            .line_height(LineHeight::Multiple(1.15))
            .tabular_nums()
    }

    /// Completion/hero display title (`text_xl`, bold, `-0.4pt` tracking, `1.25×` line-height).
    fn role_hero_title(self) -> Self {
        self.text_xl()
            .font_weight(FontWeight::BOLD)
            .letter_spacing(px(-0.4))
            .line_height(LineHeight::Multiple(1.25))
    }

    /// Major section heading (`text_base`, semibold, `-0.2pt` tracking, `1.35×` line-height).
    fn role_section_title(self) -> Self {
        self.text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .letter_spacing(px(-0.2))
            .line_height(LineHeight::Multiple(1.35))
    }

    /// Subsection, card, or dialog heading (`text_sm`, semibold, `1.4×` line-height).
    fn role_subsection_title(self) -> Self {
        self.text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(LineHeight::Multiple(1.4))
    }

    /// Standard UI body copy (`text_sm`, `1.5×` line-height).
    fn role_body(self) -> Self {
        self.text_sm().line_height(LineHeight::Multiple(1.5))
    }

    /// Multi-line UI descriptions and empty states (`text_sm`, `1.5×` line-height, `text_pretty`).
    fn role_body_pretty(self) -> Self {
        self.text_sm()
            .line_height(LineHeight::Multiple(1.5))
            .text_pretty()
    }

    /// Card/reading prose leading (`1.6×` line-height, preserving caller's font size).
    fn role_prose(self) -> Self {
        self.line_height(LineHeight::Multiple(1.6))
    }

    /// Secondary captions, timestamps, and helper copy (`text_xs`, `1.4×` line-height).
    fn role_meta(self) -> Self {
        self.text_xs().line_height(LineHeight::Multiple(1.4))
    }

    /// Eyebrow, group, and column header (`text_xs`, medium, `+0.2pt` tracking, `1.35×` line-height).
    fn role_eyebrow(self) -> Self {
        self.text_xs()
            .font_weight(FontWeight::MEDIUM)
            .letter_spacing(px(0.2))
            .line_height(LineHeight::Multiple(1.35))
    }

    /// Monospace text for keycaps, file paths, and code/timings (`1.45×` line-height, tabular).
    fn role_mono(self) -> Self {
        self.font_family(mono_family)
            .line_height(LineHeight::Multiple(1.45))
            .tabular_nums()
    }

    /// Tabular numeral figures while preserving size, weight, and leading.
    fn role_numeric(self) -> Self {
        self.tabular_nums()
    }
}

impl<S: Styled + Sized> TypographyExt for S {}
