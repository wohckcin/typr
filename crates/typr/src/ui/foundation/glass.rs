//! Classic vs Liquid Glass material helpers (`Settings -> General -> Interface style`).
//!
//! `Classic` (default) renders opaque Merino chrome and crisp hairline borders. `Glass` enables
//! macOS 26+ Liquid Glass (`GlassEffect::Regular`) with translucent chrome washes and frosted
//! backdrop blur fallback on earlier macOS / other platforms.

use nsh_core::GlassEffect;
use nsh_core::prelude::*;
use typr_core::model::InterfaceStyle;

use super::{elevation, tokens};

/// Reactive context holding the active [`InterfaceStyle`].
#[derive(Clone, Copy)]
pub struct InterfaceStyleContext(pub Signal<InterfaceStyle>);

/// Provides `style` as the active [`InterfaceStyle`] for all descendant UI views.
pub fn provide_interface_style(style: Signal<InterfaceStyle>) {
    provide_context(InterfaceStyleContext(style));
}

/// Returns `true` when the active [`InterfaceStyle`] is [`InterfaceStyle::Glass`].
pub fn is_glass() -> bool {
    use_context::<InterfaceStyleContext>()
        .is_some_and(|ctx| ctx.0.get() == InterfaceStyle::Glass)
}

fn glass_chrome_tint() -> AdaptiveColor {
    AdaptiveColor {
        light: tokens::chrome().light.opacity(0.28),
        dark: tokens::chrome().dark.opacity(0.62),
    }
}

fn glass_chrome_wash() -> AdaptiveColor {
    AdaptiveColor {
        light: tokens::chrome().light.opacity(0.56),
        dark: tokens::chrome().dark.opacity(0.66),
    }
}

fn glass_pill_tint() -> AdaptiveColor {
    AdaptiveColor {
        light: tokens::popover().light.opacity(0.22),
        dark: tokens::popover().dark.opacity(0.18),
    }
}

/// Styles the outer window chrome: opaque `tokens::chrome()` in Classic, or Liquid Glass tinted
/// wash in Glass.
pub fn apply_window_chrome<S: Styled>(style: S) -> S {
    style.style_with(|s| {
        if is_glass() {
            s.glass_effect(GlassEffect::Regular)
                .glass_tint_color(Some(glass_chrome_tint()))
                .bg(glass_chrome_wash())
        } else {
            s.glass_effect(GlassEffect::None)
                .glass_tint_color(None)
                .bg(tokens::chrome())
        }
    })
}

/// Styles the sidebar background: opaque `tokens::sidebar_bg()` in Classic, or transparent over the
/// window's Liquid Glass chrome in Glass.
pub fn apply_sidebar_surface<S: Styled>(style: S) -> S {
    style.style_with(|s| {
        if is_glass() {
            s.bg(AdaptiveColor::TRANSPARENT)
        } else {
            s.bg(tokens::sidebar_bg())
        }
    })
}

/// Styles a pill surface when `selected()` holds: Nex's interactive Liquid Glass pill in Glass
/// mode, or `tokens::sidebar_selected()` with `elevation::selected_pill` in Classic.
pub fn apply_selected_pill<S: Styled>(
    style: S,
    selected: impl Fn() -> bool + Clone + 'static,
) -> S {
    style.style_with(move |s| {
        if !selected() {
            return s
                .glass_effect(GlassEffect::None)
                .glass_tint_color(None)
                .backdrop_filter_none()
                .shadow_none()
                .bg(AdaptiveColor::TRANSPARENT);
        }
        if is_glass() {
            s.glass_effect(GlassEffect::Regular.interactive())
                .glass_tint_color(Some(glass_pill_tint()))
                .backdrop_blur(px(24.0))
                .backdrop_saturate(1.6)
                .bg(AdaptiveColor::TRANSPARENT)
                .shadow_none()
        } else {
            elevation::selected_pill(
                s.glass_effect(GlassEffect::None)
                    .glass_tint_color(None)
                    .backdrop_filter_none()
                    .bg(tokens::sidebar_selected()),
            )
        }
    })
}

/// Styles floating popovers, menus, command palettes, and modal dialogs: opaque `tokens::popover()`
/// (or `tokens::modal()`) with layered shadow in Classic, or frosted Liquid Glass in Glass.
pub fn apply_frosted_panel<S: Styled>(style: S, is_dialog: bool) -> S {
    style.style_with(move |s| {
        let base_fill = if is_dialog {
            tokens::modal()
        } else {
            tokens::popover()
        };
        if is_glass() {
            elevation::glass_popup(
                s.glass_effect(GlassEffect::Regular)
                    .backdrop_blur(px(28.0))
                    .backdrop_saturate(1.7)
                    .border_1()
                    .border_color(tokens::glass_rim())
                    .bg(base_fill.opacity(0.76)),
            )
        } else {
            let s = s
                .glass_effect(GlassEffect::None)
                .glass_tint_color(None)
                .backdrop_filter_none()
                .border_1()
                .border_color(tokens::card_border())
                .bg(base_fill);
            if is_dialog {
                elevation::dialog(s)
            } else {
                elevation::popup(s)
            }
        }
    })
}
