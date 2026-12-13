//! Settings as rows in one card: a label at the leading edge, its control at the trailing edge.
//!
//! The card is the border colour with a hairline gap between rows, and each row is the card colour,
//! so every line between two rows is drawn once, by the card, and a row hidden by a search leaves
//! neither a double line nor a stray one.

use nsh_base::button as base_button;
use nsh_core::element::{ImageSrc, Prop};
use nsh_core::prelude::*;

use crate::ui::{
    icons::{self, IconSize},
    motion,
    size::Size,
    status::badge,
    tokens,
};

/// The card holding `rows`, drawn by the caller as [`setting_row`]s.
pub fn rows() -> View {
    view()
        .rounded(tokens::radius)
        .overflow_hidden()
        .border_1()
        .border_color(tokens::border)
        .bg(tokens::border)
        .gap(px(1.0))
}

/// One setting: `label` at the start, `control` at the end. A control that does not fit wraps under
/// the label rather than leaving the card.
pub fn setting_row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .min_h(Size::Lg.min_height())
        .bg(tokens::card)
        .child(text(label).text_sm().text_color(tokens::foreground))
        .child(control)
}

/// A row's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ListRowProps {
    /// The words on the row.
    pub title: Prop<SharedString>,
    /// Whether it is the row in force.
    #[prop(default)]
    pub selected: Prop<bool>,
    /// The glyph before the words; it decorates the title and is not announced.
    #[prop(default)]
    pub icon: Prop<SharedString>,
    /// Words at the trailing edge, such as a chord.
    #[prop(default)]
    pub trailing: Prop<Option<SharedString>>,
    /// Short pill at the trailing edge, such as a count or status.
    #[prop(default)]
    pub trailing_badge: Prop<Option<SharedString>>,
    /// No presses; the row reads dimmed.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Drawn as a bordered field rather than a bare row.
    #[prop(default)]
    pub outlined: Prop<bool>,
}

/// What a row reports.
#[derive(Event)]
pub enum ListRowEvent {
    /// Pressed.
    Press,
}

/// A selectable row: its own surface shows the selection, not a marker at the edge.
///
/// A control's props are made by the component that owns the control: a prop made in the region
/// that renders a list is read after that region goes, and the engine logs "a prop read or written
/// after its owner was disposed". `tests/startup.rs` holds the rule.
#[component]
pub fn ListRow(props: ListRowProps, cx: Scope<ListRowEvent>) -> impl IntoElement {
    // A row is a control like any other: it says what it is, answers hover and press, and shows the
    // keyboard's ring while the focus is on it.
    let outlined = props.outlined.get_untracked();
    let tone = move || {
        if props.disabled.get() {
            tokens::muted_foreground()
        } else {
            tokens::foreground()
        }
    };
    let mut row = base_button();
    if outlined {
        row = row.border_1().border_color(tokens::border);
    }
    row.on_press(move || cx.emit(ListRowEvent::Press))
        .accessibility_label(move || Some(props.title.get()))
        .disabled(move || props.disabled.get())
        .selected(move || props.selected.get())
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(tokens::radius)
        .bg(move || tokens::row_fill(props.selected.get()))
        // Hover uses the sidebar hover wash, and a press deepens to the sidebar selection wash; a
        // row does not scale, because its fill is the state.
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if props.disabled.get() {
                    tokens::row_fill(props.selected.get())
                } else if props.selected.get() {
                    tokens::sidebar_selected()
                } else {
                    tokens::sidebar_hover()
                }
            })
        })
        .active(move |style| {
            style.bg(move || {
                if props.disabled.get() {
                    tokens::row_fill(props.selected.get())
                } else {
                    tokens::sidebar_selected()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .child(dynamic(move || {
            let glyph = props.icon.get();
            if glyph.is_empty() {
                view().into_element()
            } else {
                view()
                    .text_color(tone)
                    .child(icons::icon(ImageSrc::from(glyph), IconSize::Md))
                    .into_element()
            }
        }))
        .child(text(props.title).text_sm().text_color(tone))
        .child(view().flex_1())
        .child(dynamic(move || {
            let badge_label = props.trailing_badge.get().filter(|s| !s.is_empty());
            let trailing_words = props.trailing.get().filter(|s| !s.is_empty());
            match (badge_label, trailing_words) {
                (Some(label), Some(words)) => view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(badge().label(label))
                    .child(
                        text(words)
                            .text_xs()
                            .text_color(tokens::muted_foreground),
                    )
                    .into_element(),
                (Some(label), None) => view()
                    .flex_shrink_0()
                    .child(badge().label(label))
                    .into_element(),
                (None, Some(words)) => text(words)
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(tokens::muted_foreground)
                    .into_element(),
                (None, None) => view().into_element(),
            }
        }))
}
