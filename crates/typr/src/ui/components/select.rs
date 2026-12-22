//! Selecting one value from a list in a popup: nsh_base's select with the app's trigger, popup and
//! rows. The app owns `value` and follows `Change`.

use nsh_base::select as base_select;
pub use nsh_base::{SelectEntry, SelectItem, SelectValue};
use nsh_core::element::{Prop, StyleRefinement};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

use crate::ui::{
    icons::{self, IconSize},
    motion,
    popover::popup_surface,
    size::Size,
    tokens,
};

/// What a [`Select`] reports.
#[derive(Event)]
pub enum SelectEvent {
    /// Another item was chosen (its value), or the value was cleared.
    #[args(value)]
    Change(Option<SharedString>),
}

/// A select's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SelectProps {
    /// How large the trigger is: height, padding, text, and radius together.
    #[prop(default)]
    pub size: Prop<Size>,
    /// The options, in order.
    #[prop(default)]
    pub items: Prop<Vec<SelectItem>>,
    /// The chosen value, if any.
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// Text shown in the trigger when nothing is chosen.
    #[prop(default)]
    pub placeholder: Prop<Option<SharedString>>,
    /// Refuses to open.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Marks the trigger invalid and draws the destructive border.
    #[prop(default)]
    pub invalid: Prop<bool>,
    /// Accessible name of the trigger.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// One value from a list; the closed trigger shows the chosen item's title or the placeholder.
#[component]
pub fn Select(props: SelectProps, cx: Scope<SelectEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let (value, disabled, invalid) = (props.value, props.disabled, props.invalid);
    // The title of the chosen item; its raw value when no item matches.
    let title = computed(move || {
        let chosen = value.get()?;
        Some(props.items.with(|items| {
            items
                .iter()
                .find(|i| i.value == chosen)
                .map_or(chosen.clone(), |i| i.title.clone())
        }))
    });

    let trigger = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .min_h(sized.min_height())
        .px(sized.pad_x())
        // Subtract the 1pt top/bottom border so Size::Md (20pt text + 2*3pt + 2*1pt) hits 28pt.
        .py(px((sized.pad_y().0 - 1.0).max(0.0)))
        .rounded_full()
        .bg(move || {
            if disabled.get() {
                tokens::disabled_surface()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .border_1()
        .border_color(move || {
            if invalid.get() {
                tokens::destructive()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |s| {
            s.bg(move || {
                if disabled.get() {
                    tokens::disabled_surface()
                } else {
                    tokens::hover()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .accessibility_state(move || AccessibilityState {
            invalid: invalid.get(),
            ..AccessibilityState::default()
        })
        .child(
            sized
                .text(move || {
                    title.get().unwrap_or_else(|| {
                        props
                            .placeholder
                            .get()
                            .unwrap_or_else(|| SharedString::from("Select…"))
                    })
                })
                .text_color(move || {
                    if disabled.get() {
                        tokens::disabled_foreground()
                    } else if title.with(Option::is_some) {
                        tokens::foreground()
                    } else {
                        tokens::muted_foreground()
                    }
                }),
        )
        .child(
            view()
                .size(px(20.0))
                .rounded_full()
                .bg(tokens::popup_badge)
                .items_center()
                .justify_center()
                .text_color(move || {
                    if disabled.get() {
                        tokens::disabled_foreground()
                    } else {
                        tokens::foreground()
                    }
                })
                .child(icons::icon(Lucide::ChevronsUpDown, IconSize::Sm)),
        );

    let base = base_select()
        .items(props.items)
        .value(move || SelectValue::Controlled(value.get()))
        .disabled(disabled)
        .accessibility_label(props.accessibility_label)
        .on_change(move |next: &Option<SharedString>| cx.emit(SelectEvent::Change(next.clone())))
        .offset(px(4.0))
        .popup_style(|s: StyleRefinement| {
            let s = popup_surface(s.p_1());
            if reduce_motion() {
                s
            } else {
                s.transition_all().duration(motion::INSTANT)
            }
        })
        .item_class("text-foreground focus:bg-primary focus:text-primary-foreground hover:bg-primary hover:text-primary-foreground disabled:text-disabled-foreground")
        .item_style(|s: StyleRefinement| {
            s.px_2()
                .py_1()
                .rounded(tokens::radius())
                .text_color(tokens::foreground())
        })
        .render_item(move |entry: &SelectEntry| {
            let item_value = entry.value.clone();
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(text(entry.title.clone()).text_sm())
                .child(dynamic(move || {
                    value.with(|v| v.as_ref() == Some(&item_value)).then(|| {
                        icons::icon(Lucide::Check, IconSize::Sm)
                    })
                }))
                .into_element()
        });

    let base = if reduce_motion() {
        base
    } else {
        base.popup_starting_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
            .popup_ending_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
    };
    base.trigger(trigger)
}
