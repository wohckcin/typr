//! Multi-layer box-shadow presets matching Mochi's light and dark elevation hierarchy.

use nsh_core::prelude::{BoxShadow, Points, Styled};
use nsh_core::{Color, Rgba};

const fn rgba_color(r: u8, g: u8, b: u8, a: f32) -> Color {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
    .to_packed()
}

const fn layer(offset: (f32, f32), blur: f32, spread: f32, color: Color, inset: bool) -> BoxShadow {
    BoxShadow {
        offset_x: Points(offset.0),
        offset_y: Points(offset.1),
        blur: Points(blur),
        spread: Points(spread),
        color,
        inset,
    }
}

const CARD_LIGHT: &[BoxShadow] = &[
    layer((0.0, 7.0), 14.0, 0.0, rgba_color(60, 66, 87, 0.06), false),
    layer((0.0, 3.0), 6.0, 0.0, rgba_color(0, 0, 0, 0.06), false),
];
const CARD_DARK: &[BoxShadow] = &[
    layer((0.0, 7.0), 14.0, 0.0, rgba_color(0, 0, 0, 0.12), false),
    layer((0.0, 3.0), 6.0, 0.0, rgba_color(0, 0, 0, 0.12), false),
];

const BUTTON_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.7), true),
    layer((0.0, 1.0), 2.0, 0.0, rgba_color(15, 15, 15, 0.1), false),
];
const BUTTON_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.12), false),
    layer((0.0, 2.0), 5.0, 0.0, rgba_color(0, 0, 0, 0.2), false),
];

const INVERTED_BUTTON_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.12), false),
    layer((0.0, 2.0), 5.0, 0.0, rgba_color(60, 66, 87, 0.12), false),
];
const INVERTED_BUTTON_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.2), false),
    layer((0.0, 2.0), 5.0, 0.0, rgba_color(0, 0, 0, 0.28), false),
];

const POPUP_LIGHT: &[BoxShadow] = &[
    layer((0.0, 5.0), 10.0, 0.0, rgba_color(15, 15, 15, 0.1), false),
    layer((0.0, 15.0), 40.0, 0.0, rgba_color(15, 15, 15, 0.2), false),
];
const POPUP_DARK: &[BoxShadow] = &[
    layer((0.0, 5.0), 10.0, 0.0, rgba_color(15, 15, 15, 0.2), false),
    layer((0.0, 15.0), 40.0, 0.0, rgba_color(15, 15, 15, 0.4), false),
];

const TOOLTIP_LIGHT: &[BoxShadow] = &[layer((0.0, 1.0), 4.0, 0.0, rgba_color(0, 0, 0, 0.3), false)];
const TOOLTIP_DARK: &[BoxShadow] = &[
    layer((0.0, 4.0), 12.0, -2.0, rgba_color(0, 0, 0, 0.08), false),
    layer((0.0, 0.0), 0.0, 1.0, rgba_color(255, 255, 255, 0.08), true),
];

fn apply<S: Styled>(style: S, light: &'static [BoxShadow], dark: &'static [BoxShadow]) -> S {
    style
        .shadow(light.iter().copied())
        .dark(|s| s.shadow(dark.iter().copied()))
}

/// Applies Mochi's elevated card shadow (`card-box`).
pub fn card<S: Styled>(style: S) -> S {
    apply(style, CARD_LIGHT, CARD_DARK)
}

/// Applies Mochi's tactile button shadow.
pub fn button<S: Styled>(style: S) -> S {
    apply(style, BUTTON_LIGHT, BUTTON_DARK)
}

/// Applies Mochi's crisp inverted CTA shadow.
pub fn inverted_button<S: Styled>(style: S) -> S {
    apply(style, INVERTED_BUTTON_LIGHT, INVERTED_BUTTON_DARK)
}

/// Applies Mochi's floating menu, popover, and modal shadow.
pub fn popup<S: Styled>(style: S) -> S {
    apply(style, POPUP_LIGHT, POPUP_DARK)
}

/// Applies Mochi's floating tooltip shadow.
pub fn tooltip<S: Styled>(style: S) -> S {
    apply(style, TOOLTIP_LIGHT, TOOLTIP_DARK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_presets_have_distinct_visible_light_and_dark_layers() {
        for (name, light, dark) in [
            ("card", CARD_LIGHT, CARD_DARK),
            ("button", BUTTON_LIGHT, BUTTON_DARK),
            (
                "inverted_button",
                INVERTED_BUTTON_LIGHT,
                INVERTED_BUTTON_DARK,
            ),
            ("popup", POPUP_LIGHT, POPUP_DARK),
            ("tooltip", TOOLTIP_LIGHT, TOOLTIP_DARK),
        ] {
            assert!(!light.is_empty(), "{name} light layers empty");
            assert!(!dark.is_empty(), "{name} dark layers empty");
            assert_ne!(light, dark, "{name} light and dark layers must differ");
            assert!(
                light.iter().all(BoxShadow::is_visible),
                "{name} light layer invisible"
            );
            assert!(
                dark.iter().all(BoxShadow::is_visible),
                "{name} dark layer invisible"
            );
        }
    }
}
