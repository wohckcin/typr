//! Rex-style window chrome: the system's own traffic lights sitting in a frosted capsule, beside a
//! round sidebar toggle. The strip hides until the pointer reaches the window's top edge while the
//! sidebar is closed, or while it is open and the user has turned on auto-hide.

use nsh_core::desktop::{TitleBarControls, TitleBarOptions, TitleBarStyle};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

use crate::ui::{
    button::{Variant, icon_button},
    glass, motion,
    size::Size,
    tokens,
};

/// Whether the window chrome is showing, for views that make room for it.
#[derive(Clone, Copy)]
pub struct ChromeShown(pub Memo<bool>);

/// Whether the window chrome is showing; `true` outside a shell that provides [`ChromeShown`].
pub fn chrome_shown() -> bool {
    use_context::<ChromeShown>().is_none_or(|shown| shown.0.get())
}

/// The main window's title bar: the system's traffic lights at Rex's spot when `shown`, none when
/// hidden (macOS has no fade for them, so hiding hands them to the app, which draws nothing).
pub fn title_bar(shown: bool) -> TitleBarOptions {
    // Fields are set one by one: the struct is `#[non_exhaustive]`.
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(tokens::title_bar_height());
    bar.controls = if shown {
        TitleBarControls::System
    } else {
        TitleBarControls::App
    };
    let origin = tokens::traffic_light_origin();
    bar.controls_offset = Some(point(origin, origin));
    bar
}

/// The top-left chrome: a frosted capsule behind the system's traffic lights, then a round
/// `Hide sidebar` / `Show sidebar` toggle. Hovering it sets `hovered`; it is drawn only while
/// `shown`, though it stays in the tree so keyboard focus can still reach the toggle.
pub fn window_chrome(
    sidebar_open: Signal<bool>,
    shown: Memo<bool>,
    hovered: Signal<bool>,
) -> impl IntoElement {
    let capsule = glass::apply_frosted_panel(
        view()
            .test_id("traffic-light-capsule")
            .w(tokens::traffic_light_capsule_width())
            .h(tokens::chrome_control_size())
            .rounded_full(),
        false,
    );

    let toggle = glass::apply_frosted_panel(
        view()
            .size(tokens::chrome_control_size())
            .rounded_full()
            .items_center()
            .justify_center(),
        false,
    )
    .child(dynamic(move || {
        let (icon, label, id) = if sidebar_open.get() {
            (Lucide::PanelLeftClose, "Hide sidebar", "hide-sidebar")
        } else {
            (Lucide::PanelLeftOpen, "Show sidebar", "faux-unhide-sidebar")
        };
        icon_button()
            .icon(icon)
            .accessible(label)
            .test_id(id)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .on_press(move || sidebar_open.update(|open| *open = !*open))
    }));

    let strip = view()
        .test_id("window-chrome")
        .flex_row()
        .items_center()
        .gap(tokens::chrome_gap())
        .pl(tokens::chrome_inset())
        .pt(tokens::chrome_inset())
        .style_with(move |s| s.opacity(if shown.get() { 1.0 } else { 0.0 }))
        .group_focus_within_named("window-chrome", |s| s.opacity(1.0))
        .child(capsule)
        .child(toggle);
    let strip = if reduce_motion() {
        strip
    } else {
        strip.transition_opacity().duration(motion::INSTANT)
    };

    // At rest the hot zone is the window's top edge; once shown it covers the whole strip.
    view()
        .test_id("window-chrome-hotspot")
        .group_named("window-chrome")
        .absolute()
        .top_0()
        .left_0()
        .w(tokens::chrome_hotspot_width())
        .h(move || {
            if shown.get() {
                tokens::title_bar_height()
            } else {
                tokens::chrome_reveal_edge()
            }
        })
        .window_drag(false)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(strip)
}
