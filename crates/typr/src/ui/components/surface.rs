//! Card surfaces: Mochi's elevated `card-box` [`Surface`] and dashed [`DashedCard`] action tile.

use nsh_base::button as base_button;
use nsh_core::element::{ImageSrc, Prop};
use nsh_core::prelude::*;

use crate::ui::{
    elevation,
    icons::{self, IconSize},
    motion::{self, PRESS_SCALE},
    tokens,
};

/// A surface's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SurfaceProps {
    /// What it holds.
    pub children: Children,
}

/// A Nex `card`: elevated card surface with `radius_card` (`10pt`) and a crisp `1pt` hairline
/// border.
#[component]
pub fn Surface(props: SurfaceProps) -> impl IntoElement {
    elevation::card(
        view()
            .p_4()
            .gap_2()
            .rounded(tokens::radius_card)
            .bg(tokens::card)
            .border_1()
            .border_color(tokens::card_border),
    )
    .child(props.children)
}

/// An interactive card container with a single hairline border (eliminating double-border halos),
/// smooth hover surface wash, and focus/selected border transition.
pub fn interactive_card(
    chosen: impl Fn() -> bool + 'static,
    hovered: impl Fn() -> bool + 'static,
) -> View {
    let base = elevation::card(
        view()
            .rounded(tokens::radius_card)
            .border_1()
            .bg(move || {
                if hovered() {
                    tokens::card_hover()
                } else {
                    tokens::card()
                }
            })
            .border_color(move || {
                if chosen() {
                    tokens::selection()
                } else {
                    tokens::card_border()
                }
            }),
    );
    if reduce_motion() {
        base
    } else {
        base.transition_colors().duration(motion::INSTANT)
    }
}

/// A dashed card's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct DashedCardProps {
    /// The visible label inside the dashed card, and its screen-reader name.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon (for example `Lucide::Plus`) shown beside the label.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Whether presses do nothing and the card leaves Tab order.
    #[prop(default)]
    pub disabled: Prop<bool>,
}

/// What a dashed card reports.
#[derive(Event)]
pub enum DashedCardEvent {
    /// Pressed while enabled.
    Press,
}

/// Mochi's dashed `new-card` button: 2pt dashed border, transparent rest fill, and subtle hover
/// wash.
#[component]
pub fn DashedCard(props: DashedCardProps, cx: Scope<DashedCardEvent>) -> impl IntoElement {
    let disabled = props.disabled;
    let hover_fill = move || {
        if disabled.get() {
            tokens::background().opacity(0.0)
        } else {
            tokens::card_dashed_hover()
        }
    };
    base_button()
        .disabled(move || disabled.get())
        .on_press(move || {
            if !disabled.get_untracked() {
                cx.emit(DashedCardEvent::Press);
            }
        })
        .w_full()
        .flex_1()
        .p_4()
        .items_center()
        .justify_center()
        .rounded(tokens::radius_card)
        .bg(move || tokens::background().opacity(0.0))
        .border_2()
        .border_dashed()
        .border_color(tokens::card_dashed_border)
        .text_color(tokens::card_dashed_foreground)
        .transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |style| style.bg(hover_fill))
        .active(move |style| {
            let style = style.bg(hover_fill);
            if reduce_motion() {
                style
            } else {
                style.scale(move || if disabled.get() { 1.0 } else { PRESS_SCALE })
            }
        })
        .focus_visible(tokens::focus_ring)
        .opacity(move || if disabled.get() { 0.5_f32 } else { 1.0_f32 })
        .disabled_style(|style| style.opacity(0.5))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .child(dynamic(move || {
                    props
                        .icon
                        .get()
                        .filter(|glyph| !glyph.is_empty())
                        .map(|glyph| {
                            icons::icon(ImageSrc::from(glyph), IconSize::Md)
                                .text_color(tokens::card_dashed_foreground)
                        })
                }))
                .child(
                    text(props.label)
                        .text_sm()
                        .text_color(tokens::card_dashed_foreground),
                ),
        )
}
