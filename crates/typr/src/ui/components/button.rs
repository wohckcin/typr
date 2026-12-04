//! The app's button: one look per variant, one press feedback, one focus ring, one disabled look.
//!
//! Screens place [`button`] with its props and hear its press; they never style a `nsh_base`
//! button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use nsh_base::button as base_button;
use nsh_core::element::{JsObject, Prop, PropEnum, Renderer};
use nsh_core::prelude::*;

use crate::ui::{
    motion::{self, PRESS_SCALE},
    size::Size,
    tokens,
};

/// What a pending button announces once it has been running for [`PENDING_ANNOUNCE_DELAY`].
pub const DEFAULT_PENDING_ANNOUNCEMENT: &str = "Loading";

/// How long a press must remain pending before screen readers announce it.
pub const PENDING_ANNOUNCE_DELAY: Duration = Duration::from_secs(1);

/// What a button is for. The variant sets its colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum Variant {
    /// The one commitment in a decision area.
    Primary,
    /// An ordinary visible action.
    #[default]
    Default,
    /// A quiet toolbar or inline action.
    Ghost,
    /// An action that deletes or cannot be undone.
    Destructive,
}

/// The interaction state a fill is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Rest,
    Hover,
    Press,
}

/// A fill by role, before the theme resolves it: what the control paints in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    /// The selection colour, at a percent of its strength.
    Selection(u8),
    /// The card surface.
    Card,
    /// The hover wash, at a percent of its strength.
    Hover(u8),
    /// Nothing at rest.
    Clear,
    /// The destructive colour, at a percent of its strength.
    Destructive(u8),
}

/// A fill's colour in the theme.
fn resolve(fill: Fill) -> AdaptiveColor {
    fn at(color: AdaptiveColor, percent: u8) -> AdaptiveColor {
        color.opacity(f32::from(percent) / 100.0)
    }
    match fill {
        Fill::Selection(percent) => at(tokens::selection(), percent),
        Fill::Card => tokens::card(),
        Fill::Hover(percent) => at(tokens::hover(), percent),
        Fill::Clear => at(tokens::background(), 0),
        Fill::Destructive(percent) => at(tokens::destructive(), percent),
    }
}

impl Variant {
    /// The fill and the text colour the variant draws with at rest.
    fn colors(self) -> (AdaptiveColor, AdaptiveColor) {
        let text = match self {
            Variant::Primary | Variant::Destructive => tokens::selection_foreground(),
            Variant::Default | Variant::Ghost => tokens::foreground(),
        };
        (resolve(self.fill(State::Rest)), text)
    }

    /// What the control paints in `state`: a wash over the rest fill, deeper when pressed.
    fn fill(self, state: State) -> Fill {
        match (self, state) {
            (Variant::Primary, State::Rest) => Fill::Selection(100),
            (Variant::Primary, State::Hover) => Fill::Selection(85),
            (Variant::Primary, State::Press) => Fill::Selection(75),
            (Variant::Destructive, State::Rest) => Fill::Destructive(100),
            (Variant::Destructive, State::Hover) => Fill::Destructive(85),
            (Variant::Destructive, State::Press) => Fill::Destructive(75),
            (Variant::Default, State::Rest) => Fill::Card,
            (Variant::Default, State::Hover) => Fill::Hover(100),
            (Variant::Default, State::Press) => Fill::Hover(90),
            (Variant::Ghost, State::Rest) => Fill::Clear,
            (Variant::Ghost, State::Hover) => Fill::Hover(60),
            (Variant::Ghost, State::Press) => Fill::Hover(90),
        }
    }
}

/// The state passed to [`ButtonProps::render`], matching `ButtonState` in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct ButtonState {
    /// Whether the button is disabled. A running press shows in [`Self::pending`] instead.
    pub disabled: bool,
    /// Whether the press action is still running. Presses do nothing meanwhile.
    pub pending: bool,
    /// Why the last press failed, if any.
    pub error: Option<SharedString>,
}

/// A button's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ButtonProps {
    /// What it is for: the variant sets its colours.
    #[prop(default)]
    pub variant: Prop<Variant>,
    /// How large it is: height, padding, text and radius together.
    #[prop(default)]
    pub size: Prop<Size>,
    /// The words on it.
    #[prop(default)]
    pub label: Prop<SharedString>,
    /// The name a screen reader says, when the visible mark is not the name: an icon-only control
    /// says itself while it draws a glyph.
    #[prop(default)]
    pub accessible: Prop<Option<SharedString>>,
    /// Whether presses do nothing and the button leaves Tab order.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Keeps a disabled button in Tab order while still refusing presses.
    #[prop(default)]
    pub focusable_when_disabled: Prop<bool>,
    /// Whether the button's action is still running. Keeps focus, sets `busy`, and ignores
    /// presses meanwhile.
    #[prop(default)]
    pub pending: Prop<bool>,
    /// Why the last press failed, passed through to [`Self::render`].
    #[prop(default)]
    pub error: Prop<Option<SharedString>>,
    /// What screen readers hear once [`Self::pending`] has held for [`PENDING_ANNOUNCE_DELAY`].
    /// An empty string announces nothing.
    #[prop(default = DEFAULT_PENDING_ANNOUNCEMENT.into())]
    pub pending_announcement: Prop<SharedString>,
    /// Custom content driven by the button's current [`ButtonState`].
    pub render: Prop<Option<Renderer<ButtonState>>>,
}

/// What a button reports.
#[derive(Event)]
pub enum ButtonEvent {
    /// Pressed while neither disabled nor pending.
    Press,
}

fn announce_pending(pending: Prop<bool>, announcement: Prop<SharedString>) {
    let alive = Rc::new(Cell::new(true));
    let timer: Rc<RefCell<Option<Spawned<()>>>> = Rc::new(RefCell::new(None));
    {
        let alive = alive.clone();
        let timer = timer.clone();
        effect(move || {
            let is_pending = pending.get();
            let prev = timer.borrow_mut().take();
            if let Some(handle) = prev {
                handle.cancel();
            }
            if is_pending {
                let alive = alive.clone();
                let timer_done = timer.clone();
                let handle = set_timeout(PENDING_ANNOUNCE_DELAY, move || {
                    *timer_done.borrow_mut() = None;
                    if !alive.get() || !pending.get_untracked() {
                        return;
                    }
                    let msg = announcement.get_untracked();
                    if !msg.is_empty() {
                        announce_for_accessibility(msg.as_str());
                    }
                });
                *timer.borrow_mut() = Some(handle);
            }
        });
    }
    cleanup(move || {
        alive.set(false);
        let prev = timer.borrow_mut().take();
        if let Some(handle) = prev {
            handle.cancel();
        }
    });
}

/// A button, filled with the variant's colours and sized from the scale.
#[component]
pub fn Button(props: ButtonProps, cx: Scope<ButtonEvent>) -> impl IntoElement {
    announce_pending(props.pending, props.pending_announcement);

    let variant = props.variant.get_untracked();
    let sized = props.size.get_untracked();
    let (fill, text_color) = variant.colors();

    // NSH's `disabled(true)` removes a view from Tab order, so `focusable_when_disabled` and
    // `pending` keep `disabled(false)` on the base button while refusing presses and dimming
    // visually, matching ui-sdk.
    let natively_disabled = move || props.disabled.get() && !props.focusable_when_disabled.get();
    let blocked = computed(move || props.disabled.get() || props.pending.get());
    let has_render = computed(move || props.render.with(Option::is_some));

    base_button()
        .disabled(natively_disabled)
        .busy(move || props.pending.get())
        .on_press(move || {
            if !props.disabled.get_untracked() && !props.pending.get_untracked() {
                cx.emit(ButtonEvent::Press);
            }
        })
        .accessibility_label(move || props.accessible.get())
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .items_center()
        .justify_center()
        .rounded(sized.radius())
        .bg(move || fill)
        .text_color(move || text_color)
        .border_1()
        .border_color(tokens::border)
        .transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                resolve(if blocked.get() {
                    variant.fill(State::Rest)
                } else {
                    variant.fill(State::Hover)
                })
            })
        })
        .active(move |style| {
            let style = style.bg(move || {
                resolve(if blocked.get() {
                    variant.fill(State::Rest)
                } else {
                    variant.fill(State::Press)
                })
            });
            if reduce_motion() {
                style
            } else {
                style.scale(move || if blocked.get() { 1.0 } else { PRESS_SCALE })
            }
        })
        .focus_visible(tokens::focus_ring)
        .opacity(move || if blocked.get() { 0.5_f32 } else { 1.0_f32 })
        .disabled_style(|style| style.opacity(0.5))
        .child(dynamic(move || {
            if has_render.get() {
                let render = props.render.get()?;
                let state = ButtonState {
                    disabled: props.disabled.get(),
                    pending: props.pending.get(),
                    error: props.error.get(),
                };
                Some(render.render("content", state).into_element())
            } else {
                Some(
                    sized
                        .text(props.label)
                        .text_color(move || text_color)
                        .into_element(),
                )
            }
        }))
}

/// A press target drawn as its own children, for a card that is more than a label: a grid tile
/// opens its card, and its name is what a screen reader says instead of its whole content.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TileProps {
    /// What a screen reader says for it.
    pub label: Prop<SharedString>,
    /// What it draws.
    pub children: Children,
    /// How large it is: its radius follows the size.
    #[prop(default)]
    pub size: Prop<Size>,
}

/// What a tile reports.
#[derive(Event)]
pub enum TileEvent {
    /// Pressed.
    Press,
}

/// A card's tile: its own drawing, its own name for a screen reader.
#[component]
pub fn Tile(props: TileProps, cx: Scope<TileEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    base_button()
        .on_press(move || cx.emit(TileEvent::Press))
        .accessibility_label(move || Some(props.label.get()))
        .rounded(sized.radius())
        .transition_transform()
        .duration(motion::FAST)
        .hover(|style| style.bg(tokens::hover().opacity(0.6)))
        .active(move |style| {
            if reduce_motion() {
                style.bg(tokens::hover().opacity(0.9))
            } else {
                style.bg(tokens::hover().opacity(0.9)).scale(PRESS_SCALE)
            }
        })
        .focus_visible(tokens::focus_ring)
        .child(props.children)
}

/// A button that is always enabled.
pub fn action(
    variant: Variant,
    label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .variant(variant)
        .label(label.into())
        .on_press(on_press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_paints_a_different_fill_in_each_state() {
        for variant in [
            Variant::Primary,
            Variant::Default,
            Variant::Ghost,
            Variant::Destructive,
        ] {
            let rest = variant.fill(State::Rest);
            let hover = variant.fill(State::Hover);
            let press = variant.fill(State::Press);
            assert_ne!(rest, hover, "{variant:?} changes when hovered");
            assert_ne!(hover, press, "{variant:?} deepens when pressed");
            assert_ne!(rest, press, "{variant:?} differs from rest when pressed");
        }
    }

    #[test]
    fn the_press_fill_is_mapped_without_motion() {
        // Reduced motion skips the scale only, so the fills stay apart whatever the setting says.
        for variant in [Variant::Primary, Variant::Default, Variant::Ghost] {
            assert_ne!(
                variant.fill(State::Hover),
                variant.fill(State::Press),
                "{variant:?} keeps hover and press apart"
            );
        }
    }

    #[test]
    fn state_default_matches_ui_sdk() {
        let state = ButtonState::default();
        assert!(!state.disabled);
        assert!(!state.pending);
        assert_eq!(state.error, None);
    }
}
