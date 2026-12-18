//! A two-state button and a strip of them: nsh_base's toggle and toggle group in the app's
//! colours. The app owns `pressed` and follows `Change`.

use nsh_base::{toggle as base_toggle, toggle_group as base_toggle_group};
use nsh_core::element::{ImageSrc, Prop};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use crate::ui::{
    elevation, glass,
    icons::{self, IconSize},
    motion,
    size::Size,
    tokens,
};

/// What a [`Toggle`] reports.
#[derive(Event)]
pub enum ToggleEvent {
    /// Pressed: the value it asks for.
    #[args(pressed)]
    Change(bool),
}

/// How a [`Toggle`] shows that it is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum ToggleVariant {
    /// Pressed fills with the inverted primary colour.
    #[default]
    Default,
    /// One choice of several in a [`ToggleGroup`]: the pressed one is lifted off the group's track
    /// by the selected segment fill and border, the others sit on the track in the muted tone.
    Segment,
}

/// Props for [`Toggle`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleProps {
    /// How the pressed state looks.
    #[prop(default)]
    pub variant: Prop<ToggleVariant>,
    /// Size of the button.
    #[prop(default)]
    pub size: Prop<Size>,
    /// Whether it is pressed.
    #[prop(default)]
    pub pressed: Prop<bool>,
    /// Visible label inside the toggle.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// Optional decorative icon before the label.
    #[prop(default)]
    pub icon: Prop<Option<SharedString>>,
    /// Refuses presses.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Accessible name for icon-only toggles.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

#[derive(Clone, Copy)]
enum PointerState {
    Rest,
    Hover,
    Press,
}

#[derive(Clone, Copy)]
struct ToggleGroupDisabled(Memo<bool>);

fn fill_for(segment: bool, pressed: bool, state: PointerState) -> AdaptiveColor {
    match (segment, pressed, state) {
        (true, true, _) => tokens::segment_selected(),
        (true, false, PointerState::Rest) => AdaptiveColor::TRANSPARENT,
        (true, false, PointerState::Hover | PointerState::Press) => tokens::hover(),
        (false, true, PointerState::Rest) => tokens::inverted(),
        (false, true, PointerState::Hover) => tokens::inverted_hover(),
        (false, true, PointerState::Press) => tokens::inverted_active(),
        (false, false, PointerState::Rest) => tokens::button_surface(),
        (false, false, PointerState::Hover) => tokens::button_hover(),
        (false, false, PointerState::Press) => tokens::button_active(),
    }
}

/// A pressed or unpressed button, alone or inside a [`ToggleGroup`].
#[component]
pub fn Toggle(props: ToggleProps, cx: Scope<ToggleEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let icon_size = match sized {
        Size::Sm => IconSize::Sm,
        Size::Md => IconSize::Md,
        Size::Lg => IconSize::Lg,
    };
    let pressed = props.pressed;
    let group_disabled = use_context::<ToggleGroupDisabled>();
    let disabled = computed(move || {
        props.disabled.get() || group_disabled.is_some_and(|g| g.0.try_get().unwrap_or(false))
    });
    let segment = props.variant.get_untracked() == ToggleVariant::Segment;
    let fill = move |state: PointerState| {
        move || {
            if disabled.get() {
                tokens::disabled_surface()
            } else {
                fill_for(segment, pressed.get(), state)
            }
        }
    };
    let tone = move || {
        if disabled.get() {
            tokens::disabled_foreground()
        } else {
            match (segment, pressed.get()) {
                (true, true) => tokens::foreground(),
                (true, false) => tokens::muted_foreground(),
                (false, true) => tokens::inverted_foreground(),
                (false, false) => tokens::foreground(),
            }
        }
    };
    let has_icon = computed(move || {
        props
            .icon
            .with(|icon| icon.as_ref().is_some_and(|glyph| !glyph.is_empty()))
    });
    let has_label = computed(move || props.label.with(|label| !label.is_empty()));

    let base = base_toggle()
        .pressed(pressed)
        .disabled(props.disabled)
        .accessibility_label(props.accessibility_label)
        .on_change(move |next: &bool| cx.emit(ToggleEvent::Change(*next)))
        .min_h(sized.min_height())
        .px(move || {
            if has_label.get() {
                sized.pad_x()
            } else {
                px(7.0)
            }
        })
        .py(sized.pad_y())
        .flex_row()
        .items_center()
        .justify_center()
        .style_when(move || has_icon.get() && has_label.get(), |s| s.gap_2())
        .rounded_full();

    let base = if segment {
        base.style_with(move |s| {
            if disabled.get() {
                return s
                    .glass_effect(nsh_core::GlassEffect::None)
                    .glass_tint_color(None)
                    .backdrop_filter_none()
                    .shadow_none()
                    .bg(tokens::disabled_surface());
            }
            if !pressed.get() {
                return s
                    .glass_effect(nsh_core::GlassEffect::None)
                    .glass_tint_color(None)
                    .backdrop_filter_none()
                    .shadow_none()
                    .bg(AdaptiveColor::TRANSPARENT);
            }
            if glass::is_glass() {
                s.glass_effect(nsh_core::GlassEffect::Regular.interactive())
                    .backdrop_blur(px(24.0))
                    .backdrop_saturate(1.6)
                    .bg(tokens::segment_selected().opacity(0.65))
                    .shadow_none()
            } else {
                elevation::selected_pill(
                    s.glass_effect(nsh_core::GlassEffect::None)
                        .glass_tint_color(None)
                        .backdrop_filter_none()
                        .border_1()
                        .border_color(tokens::button_border())
                        .bg(tokens::segment_selected()),
                )
            }
        })
    } else {
        base.bg(fill(PointerState::Rest))
            .style_when(
                move || !disabled.get() && pressed.get(),
                elevation::inverted_button,
            )
            .style_when(move || !disabled.get() && !pressed.get(), elevation::button)
    };

    base.transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |s| s.bg(fill(PointerState::Hover)))
        .active(move |s| {
            let s = s.bg(fill(PointerState::Press));
            if reduce_motion() {
                s
            } else {
                s.scale(move || {
                    if disabled.get() {
                        1.0
                    } else {
                        motion::PRESS_SCALE
                    }
                })
            }
        })
        .focus_visible(tokens::focus_ring)
        .child(dynamic(move || {
            props
                .icon
                .get()
                .filter(|glyph| !glyph.is_empty())
                .map(|glyph| icons::icon(ImageSrc::from(glyph), icon_size).text_color(tone))
        }))
        .child(dynamic(move || {
            (!props.label.with(|l| l.is_empty())).then(|| sized.text(props.label).text_color(tone))
        }))
}

/// Props for [`ToggleGroup`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ToggleGroupProps {
    /// The direction the toggles run, which picks the arrow keys; none: both pairs, laid out in
    /// a row.
    #[prop(default)]
    pub axis: Prop<Option<Axis>>,
    /// Disables every toggle inside.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// The [`Toggle`]s.
    pub children: Prop<Children>,
}

/// A strip of toggles on one Tab stop with arrow-key movement; the app keeps which are pressed.
#[component]
pub fn ToggleGroup(props: ToggleGroupProps) -> impl IntoElement {
    let parent_disabled = use_context::<ToggleGroupDisabled>();
    let group_disabled = computed(move || {
        props.disabled.get() || parent_disabled.is_some_and(|g| g.0.try_get().unwrap_or(false))
    });
    provide_context(ToggleGroupDisabled(group_disabled));

    let axis = props.axis.get_untracked();
    let group = base_toggle_group()
        .axis(axis)
        .disabled(props.disabled)
        .gap(px(2.0))
        .p(px(1.0))
        .rounded_full()
        .style_with(|s| {
            if glass::is_glass() {
                s.border_1()
                    .border_color(tokens::glass_rim())
                    .bg(tokens::segment_track().opacity(0.55))
            } else {
                s.border_1()
                    .border_color(AdaptiveColor::TRANSPARENT)
                    .bg(tokens::segment_track())
            }
        });
    let group = match axis {
        Some(Axis::Vertical) => group.flex_col().items_stretch(),
        _ => group.flex_row().items_center(),
    };
    group.child(props.children)
}
