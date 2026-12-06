//! A tab list and its tabs: nsh_base's tabs in the app's colours, with a sliding pill under the
//! selected one. The app owns which tab is `selected`, follows `Press`, and shows the content.

use nsh_base::{tab as base_tab, tabs as base_tabs};
use nsh_core::element::{ImageSrc, Prop, StyleRefinement};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use crate::ui::{
    elevation,
    icons::{self, IconSize},
    motion, tokens,
};

/// Props for [`Tabs`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabsProps {
    /// The direction the tabs run, which picks the arrow keys; none: a row, both pairs move.
    #[prop(default)]
    pub orientation: Prop<Option<Axis>>,
    /// Accessible name read by screen readers for the tablist.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// The [`Tab`]s.
    pub children: Prop<Children>,
}

/// The tab list: arrow-key roving focus and a sliding pill indicator.
#[component]
pub fn Tabs(props: TabsProps) -> impl IntoElement {
    let orientation = props.orientation.get_untracked();
    let list = base_tabs()
        .orientation(orientation)
        .accessibility_label(props.accessibility_label)
        .gap_1()
        .p_1()
        .rounded(tokens::radius)
        .bg(tokens::muted);
    let pill = |s: StyleRefinement| {
        elevation::button(
            s.rounded(tokens::radius())
                .bg(tokens::card())
                .border_1()
                .border_color(tokens::button_border()),
        )
    };
    let list = match orientation {
        Some(Axis::Vertical) => list
            .flex_col()
            .items_stretch()
            .indicator_style(move |s| pill(s.left(px(4.0)).right(px(4.0)))),
        _ => list
            .flex_row()
            .items_center()
            .indicator_style(move |s| pill(s.top(px(4.0)).bottom(px(4.0)))),
    };
    list.child(props.children)
}

/// What a [`Tab`] reports.
#[derive(Event)]
pub enum TabEvent {
    /// Pressed, or reached by an arrow key: the app selects it.
    Press,
}

/// Props for [`Tab`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TabProps {
    /// Whether it is the current tab.
    #[prop(default)]
    pub selected: Prop<bool>,
    /// Visible label inside the tab.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon before the label.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Refuses presses and keyboard activation.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for icon-only tabs.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// One tab of a [`Tabs`] list.
#[component]
pub fn Tab(props: TabProps, cx: Scope<TabEvent>) -> impl IntoElement {
    let (selected, disabled) = (props.selected, props.disabled);
    let tone = move || {
        if selected.get() && !disabled.get() {
            tokens::foreground()
        } else {
            tokens::muted_foreground()
        }
    };
    base_tab()
        .selected(selected)
        .disabled(disabled)
        .accessibility_label(props.accessibility_label)
        .on_press(move |_: &()| cx.emit(TabEvent::Press))
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .rounded(tokens::radius)
        .focus_visible(tokens::focus_ring)
        .transition_colors()
        .duration(motion::INSTANT)
        .opacity(move || if disabled.get() { 0.5_f32 } else { 1.0_f32 })
        .child(dynamic(move || {
            props
                .icon
                .get()
                .map(|glyph| icons::icon(ImageSrc::from(glyph), IconSize::Md).text_color(tone))
        }))
        .child(text(props.label).text_sm().text_color(tone))
}
