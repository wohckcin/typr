//! App-drawn titlebar window controls (Close, Minimize, Enlarge) and the collapsed-sidebar
//! hover pill that reveals them alongside `Show sidebar`.

use nsh_base::button as base_button;
use nsh_core::desktop::WindowMode;
use nsh_core::element::desktop::current_window;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use nsh_icon_lucide::Lucide;

use crate::ui::{
    button::{Variant, icon_button},
    glass, motion,
    size::Size,
    tokens,
};

/// Diameter of each macOS-style traffic-light button (`12pt`).
const DOT_SIZE: f32 = 12.0;

/// Width/height of the hover glyph inside each dot (`8pt`).
const GLYPH_SIZE: f32 = 8.0;

/// One circular window button that reveals its glyph on hover or focus within the traffic-light
/// group.
fn dot_button(
    test_id: &'static str,
    accessible: &'static str,
    glyph: Icon,
    fill: fn() -> AdaptiveColor,
    border: fn() -> AdaptiveColor,
    glyph_color: fn() -> AdaptiveColor,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let icon = nsh_icon::icon(glyph)
        .size(px(GLYPH_SIZE))
        .text_color(glyph_color)
        .opacity(0.0)
        .group_hover_named("traffic-lights", |s| s.opacity(1.0))
        .group_focus_within_named("traffic-lights", |s| s.opacity(1.0));
    let icon = if reduce_motion() {
        icon
    } else {
        icon.transition_opacity().duration(motion::INSTANT)
    };

    let btn = base_button()
        .test_id(test_id)
        .accessibility_label(accessible)
        .size(px(DOT_SIZE))
        .rounded_full()
        .flex_row()
        .items_center()
        .justify_center()
        .bg(fill)
        .border_1()
        .border_color(border)
        .focus_visible(tokens::focus_ring)
        .on_press(on_press)
        .child(icon);

    if reduce_motion() {
        btn
    } else {
        btn.transition_transform()
            .duration(motion::INSTANT)
            .active(|s| s.scale(motion::PRESS_SCALE_ICON))
    }
}

/// Toggles window enlargement (`WindowMode::Maximized` vs `WindowMode::Normal`).
fn toggle_enlarge() {
    let win = current_window();
    let next = match win.state().map(|s| s.mode) {
        Some(WindowMode::Maximized) => WindowMode::Normal,
        _ => WindowMode::Maximized,
    };
    win.set_mode(next);
}

/// Three circular titlebar buttons for **Close**, **Minimize**, and **Enlarge**.
pub fn window_controls() -> impl IntoElement {
    view()
        .test_id("window-controls")
        .group_named("traffic-lights")
        .flex_row()
        .items_center()
        .gap_2()
        .window_drag(false)
        .child(dot_button(
            "window-close",
            "Close window",
            Lucide::X,
            tokens::traffic_close,
            tokens::traffic_close_border,
            tokens::traffic_close_glyph,
            || current_window().close(),
        ))
        .child(dot_button(
            "window-minimize",
            "Minimize window",
            Lucide::Minus,
            tokens::traffic_minimize,
            tokens::traffic_minimize_border,
            tokens::traffic_minimize_glyph,
            || current_window().minimize(),
        ))
        .child(dot_button(
            "window-enlarge",
            "Enlarge window",
            Lucide::Maximize2,
            tokens::traffic_enlarge,
            tokens::traffic_enlarge_border,
            tokens::traffic_enlarge_glyph,
            toggle_enlarge,
        ))
}

/// Auto-hiding top-left overlay shown when the sidebar is collapsed: invisible at rest, revealing
/// `window_controls()` alongside the `Show sidebar` toggle on pointer hover or keyboard focus.
pub fn collapsed_chrome_overlay(on_show_sidebar: impl Fn() + 'static) -> impl IntoElement {
    let pill = glass::apply_frosted_panel(
        view()
            .test_id("collapsed-chrome-pill")
            .rounded_full()
            .px_2()
            .py(px(2.0))
            .flex_row()
            .items_center()
            .gap_2()
            .border_1()
            .border_color(tokens::border)
            .opacity(0.0)
            .group_hover_named("collapsed-chrome", |s| s.opacity(1.0))
            .group_focus_within_named("collapsed-chrome", |s| s.opacity(1.0)),
        false,
    )
    .child(window_controls())
    .child(view().w(px(1.0)).h(px(14.0)).bg(tokens::border))
    .child(
        icon_button()
            .icon(Lucide::PanelLeftOpen)
            .accessible("Show sidebar")
            .test_id("faux-unhide-sidebar")
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .on_press(on_show_sidebar),
    );

    let pill = if reduce_motion() {
        pill
    } else {
        pill.transition_opacity().duration(motion::INSTANT)
    };

    view()
        .test_id("collapsed-chrome-hotspot")
        .group_named("collapsed-chrome")
        .absolute()
        .top_0()
        .left_0()
        .pl(px(12.0))
        .pt(px(3.0))
        .pr(px(20.0))
        .pb(px(16.0))
        .window_drag(false)
        .child(pill)
}
