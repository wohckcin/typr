//! Soft multi-layer box-shadow and specular-rim presets matching Nex's light and dark
//! elevation hierarchy.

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
    layer((0.0, 1.0), 3.0, 0.0, rgba_color(0, 0, 0, 0.05), false),
    layer((0.0, 4.0), 12.0, 0.0, rgba_color(31, 35, 40, 0.04), false),
];
const CARD_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.06), true),
    layer((0.0, 4.0), 12.0, 0.0, rgba_color(0, 0, 0, 0.24), false),
];

const BUTTON_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.65), true),
    layer((0.0, 1.0), 2.0, 0.0, rgba_color(0, 0, 0, 0.08), false),
];
const BUTTON_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.08), true),
    layer((0.0, 1.0), 3.0, 0.0, rgba_color(0, 0, 0, 0.28), false),
];

const INVERTED_BUTTON_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.22), true),
    layer((0.0, 1.0), 3.0, 0.0, rgba_color(9, 105, 218, 0.22), false),
];
const INVERTED_BUTTON_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.16), true),
    layer((0.0, 2.0), 6.0, 0.0, rgba_color(0, 0, 0, 0.34), false),
];

const POPUP_LIGHT: &[BoxShadow] = &[
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.14), false),
    layer((0.0, 4.0), 10.0, 0.0, rgba_color(0, 0, 0, 0.08), false),
    layer((0.0, 14.0), 36.0, 0.0, rgba_color(0, 0, 0, 0.14), false),
];
const POPUP_DARK: &[BoxShadow] = &[
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.45), false),
    layer((0.0, 4.0), 10.0, 0.0, rgba_color(0, 0, 0, 0.26), false),
    layer((0.0, 14.0), 36.0, 0.0, rgba_color(0, 0, 0, 0.42), false),
];

const DIALOG_LIGHT: &[BoxShadow] = &[
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.16), false),
    layer((0.0, 6.0), 14.0, 0.0, rgba_color(0, 0, 0, 0.10), false),
    layer((0.0, 22.0), 56.0, 0.0, rgba_color(0, 0, 0, 0.18), false),
];
const DIALOG_DARK: &[BoxShadow] = &[
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.50), false),
    layer((0.0, 6.0), 14.0, 0.0, rgba_color(0, 0, 0, 0.30), false),
    layer((0.0, 22.0), 56.0, 0.0, rgba_color(0, 0, 0, 0.52), false),
];

const GLASS_POPUP_LIGHT: &[BoxShadow] = &[
    layer((0.0, 0.0), 0.0, 0.5, rgba_color(0, 0, 0, 0.14), false),
    layer((0.0, 6.0), 20.0, 0.0, rgba_color(0, 0, 0, 0.10), false),
];
const GLASS_POPUP_DARK: &[BoxShadow] = &[
    layer((0.0, 0.0), 0.0, 0.5, rgba_color(255, 255, 255, 0.12), false),
    layer((0.0, 6.0), 20.0, 0.0, rgba_color(0, 0, 0, 0.32), false),
];

const TOOLTIP_LIGHT: &[BoxShadow] = &[layer(
    (0.0, 2.0),
    6.0,
    0.0,
    rgba_color(0, 0, 0, 0.22),
    false,
)];
const TOOLTIP_DARK: &[BoxShadow] = &[
    layer((0.0, 4.0), 12.0, -2.0, rgba_color(0, 0, 0, 0.30), false),
    layer((0.0, 0.0), 0.0, 1.0, rgba_color(255, 255, 255, 0.08), true),
];

const KNOB_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 2.0, 0.0, rgba_color(0, 0, 0, 0.24), false),
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.16), false),
];
const KNOB_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 2.0, 0.0, rgba_color(0, 0, 0, 0.40), false),
    layer((0.0, 0.0), 1.0, 0.0, rgba_color(0, 0, 0, 0.28), false),
];

const SELECTED_PILL_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.95), true),
    layer((0.0, 0.0), 0.0, 0.5, rgba_color(0, 0, 0, 0.08), false),
    layer((0.0, 1.0), 3.0, 0.0, rgba_color(0, 0, 0, 0.06), false),
];
const SELECTED_PILL_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.18), true),
    layer((0.0, -1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.10), true),
    layer((0.0, 0.0), 0.0, 0.5, rgba_color(0, 0, 0, 0.40), false),
    layer((0.0, 1.0), 4.0, 0.0, rgba_color(0, 0, 0, 0.24), false),
];

const PANE_EDGE_LIGHT: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.65), true),
    layer((0.0, -1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.45), true),
    layer((0.0, 1.0), 3.0, 0.0, rgba_color(0, 0, 0, 0.05), false),
];
const PANE_EDGE_DARK: &[BoxShadow] = &[
    layer((0.0, 1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.08), true),
    layer((0.0, -1.0), 0.0, 0.0, rgba_color(255, 255, 255, 0.10), true),
    layer((0.0, 0.0), 0.0, 0.5, rgba_color(0, 0, 0, 0.45), false),
];

fn apply<S: Styled>(style: S, light: &'static [BoxShadow], dark: &'static [BoxShadow]) -> S {
    style
        .shadow(light.iter().copied())
        .dark(|s| s.shadow(dark.iter().copied()))
}

/// Applies Nex's elevated card shadow.
pub fn card<S: Styled>(style: S) -> S {
    apply(style, CARD_LIGHT, CARD_DARK)
}

/// Applies Nex's subtle button shadow.
pub fn button<S: Styled>(style: S) -> S {
    apply(style, BUTTON_LIGHT, BUTTON_DARK)
}

/// Applies Nex's primary CTA shadow.
pub fn inverted_button<S: Styled>(style: S) -> S {
    apply(style, INVERTED_BUTTON_LIGHT, INVERTED_BUTTON_DARK)
}

/// Applies Nex's floating menu and popover shadow.
pub fn popup<S: Styled>(style: S) -> S {
    apply(style, POPUP_LIGHT, POPUP_DARK)
}

/// Applies Nex's higher dialog shadow.
pub fn dialog<S: Styled>(style: S) -> S {
    apply(style, DIALOG_LIGHT, DIALOG_DARK)
}

/// Applies Nex's lighter glass overlay shadow.
pub fn glass_popup<S: Styled>(style: S) -> S {
    apply(style, GLASS_POPUP_LIGHT, GLASS_POPUP_DARK)
}

/// Applies Nex's floating tooltip shadow.
pub fn tooltip<S: Styled>(style: S) -> S {
    apply(style, TOOLTIP_LIGHT, TOOLTIP_DARK)
}

/// Applies Nex's switch thumb shadow.
pub fn knob<S: Styled>(style: S) -> S {
    apply(style, KNOB_LIGHT, KNOB_DARK)
}

/// Applies Nex's classic selected pill specular rim.
pub fn selected_pill<S: Styled>(style: S) -> S {
    apply(style, SELECTED_PILL_LIGHT, SELECTED_PILL_DARK)
}

/// Applies Nex's inset work-pane top/bottom specular edge highlights.
pub fn pane_edge<S: Styled>(style: S) -> S {
    apply(style, PANE_EDGE_LIGHT, PANE_EDGE_DARK)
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
            ("dialog", DIALOG_LIGHT, DIALOG_DARK),
            ("glass_popup", GLASS_POPUP_LIGHT, GLASS_POPUP_DARK),
            ("tooltip", TOOLTIP_LIGHT, TOOLTIP_DARK),
            ("knob", KNOB_LIGHT, KNOB_DARK),
            ("selected_pill", SELECTED_PILL_LIGHT, SELECTED_PILL_DARK),
            ("pane_edge", PANE_EDGE_LIGHT, PANE_EDGE_DARK),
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
