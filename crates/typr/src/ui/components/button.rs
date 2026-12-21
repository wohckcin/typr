//! The app's button: one look per variant, one press feedback, one focus ring, one disabled look.
//!
//! Screens place [`button`] with its props and hear its press; they never style a `nsh_base`
//! button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use nsh_base::{ButtonElement as BaseButtonElement, button as base_button};
use nsh_core::element::{ImageSrc, JsObject, Prop, PropEnum, Renderer};
use nsh_core::prelude::*;

use crate::ui::{
    elevation,
    icons::{self, IconSize},
    motion::{self, PRESS_SCALE, PRESS_SCALE_ICON},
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
    /// A high-contrast inverted call to action (Nex accent blue).
    Inverted,
    /// A quiet action rendered on an inverted surface.
    OnInverted,
    /// A quiet toolbar or inline action.
    Ghost,
    /// A reversible or soft negative action: default button chrome with destructive text.
    QuietDestructive,
    /// An action that deletes or cannot be undone (tinted destructive).
    Destructive,
    /// Solid danger capsule for irreversible confirmation actions.
    Danger,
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
    /// Primary blue CTA fill across interaction states.
    Primary(State),
    /// Elevated default button fill across interaction states.
    Button(State),
    /// High-contrast inverted CTA fill across interaction states.
    Inverted(State),
    /// Quiet action fill on an inverted surface across interaction states.
    OnInverted(State),
    /// Ghost button fill across interaction states.
    Ghost(State),
    /// Quiet destructive button fill across interaction states.
    QuietDestructive(State),
    /// Soft red destructive fill across interaction states.
    Destructive(State),
    /// Solid red danger fill across interaction states.
    Danger(State),
}

/// A fill's colour in the theme.
fn resolve(fill: Fill) -> AdaptiveColor {
    match fill {
        Fill::Primary(State::Rest) => tokens::selection(),
        Fill::Primary(State::Hover) => tokens::primary_hover(),
        Fill::Primary(State::Press) => tokens::primary_active(),
        Fill::Button(State::Rest) => tokens::button_surface(),
        Fill::Button(State::Hover) => tokens::button_hover(),
        Fill::Button(State::Press) => tokens::button_active(),
        Fill::Inverted(State::Rest) => tokens::inverted(),
        Fill::Inverted(State::Hover) => tokens::inverted_hover(),
        Fill::Inverted(State::Press) => tokens::inverted_active(),
        Fill::OnInverted(State::Rest) => AdaptiveColor::TRANSPARENT,
        Fill::OnInverted(State::Hover) => tokens::on_inverted_hover(),
        Fill::OnInverted(State::Press) => tokens::on_inverted_active(),
        Fill::Ghost(State::Rest) => tokens::background().opacity(0.0),
        Fill::Ghost(State::Hover) => {
            if crate::ui::glass::is_glass() {
                tokens::glass_hover()
            } else {
                tokens::sidebar_hover()
            }
        }
        Fill::Ghost(State::Press) => {
            if crate::ui::glass::is_glass() {
                tokens::glass_pressed()
            } else {
                tokens::sidebar_selected()
            }
        }
        Fill::QuietDestructive(State::Rest) => tokens::button_surface(),
        Fill::QuietDestructive(State::Hover) => tokens::destructive_surface(),
        Fill::QuietDestructive(State::Press) => tokens::destructive_hover(),
        Fill::Destructive(State::Rest) => tokens::destructive_surface(),
        Fill::Destructive(State::Hover) => tokens::destructive_hover(),
        Fill::Destructive(State::Press) => tokens::destructive_active(),
        Fill::Danger(State::Rest) => tokens::danger(),
        Fill::Danger(State::Hover) => tokens::danger_hover(),
        Fill::Danger(State::Press) => tokens::danger_active(),
    }
}

impl Variant {
    /// The text and icon colour the variant draws with.
    fn text_color(self) -> AdaptiveColor {
        match self {
            Variant::Primary => tokens::selection_foreground(),
            Variant::Default | Variant::Ghost => tokens::foreground(),
            Variant::Inverted | Variant::OnInverted => tokens::inverted_foreground(),
            Variant::QuietDestructive | Variant::Destructive => tokens::destructive(),
            Variant::Danger => tokens::danger_foreground(),
        }
    }

    /// What the control paints in `state`: Nex's state token per variant.
    fn fill(self, state: State) -> Fill {
        match self {
            Variant::Primary => Fill::Primary(state),
            Variant::Default => Fill::Button(state),
            Variant::Inverted => Fill::Inverted(state),
            Variant::OnInverted => Fill::OnInverted(state),
            Variant::Ghost => Fill::Ghost(state),
            Variant::QuietDestructive => Fill::QuietDestructive(state),
            Variant::Destructive => Fill::Destructive(state),
            Variant::Danger => Fill::Danger(state),
        }
    }

    /// The flat background used when disabled or pending (transparent for quiet variants).
    fn disabled_fill(self) -> AdaptiveColor {
        match self {
            Variant::Ghost | Variant::OnInverted => AdaptiveColor::TRANSPARENT,
            _ => tokens::disabled_surface(),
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

/// Shared button chrome across [`Button`] and [`IconButton`]: Mochi's variant fills, borders,
/// elevation, press scale (respecting reduced motion), disabled/pending blocking, and focus ring.
#[allow(clippy::too_many_arguments)]
fn styled_button(
    variant: Variant,
    _sized: Size,
    press_scale: f32,
    disabled: Prop<bool>,
    focusable_when_disabled: Option<Prop<bool>>,
    pending: Prop<bool>,
    accessible: impl Fn() -> Option<SharedString> + 'static,
    on_press: impl Fn() + 'static,
) -> BaseButtonElement {
    // NSH's `disabled(true)` removes a view from Tab order, so `focusable_when_disabled` and
    // `pending` keep `disabled(false)` on the base button while refusing presses and dimming
    // visually, matching ui-sdk.
    let natively_disabled =
        move || disabled.get() && !focusable_when_disabled.is_some_and(|focusable| focusable.get());
    let blocked = computed(move || disabled.get() || pending.get());

    let styled = base_button()
        .disabled(natively_disabled)
        .busy(move || pending.get())
        .on_press(move || {
            if !disabled.get_untracked() && !pending.get_untracked() {
                on_press();
            }
        })
        .accessibility_label(accessible)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || {
            if blocked.get() {
                variant.disabled_fill()
            } else {
                resolve(variant.fill(State::Rest))
            }
        })
        .text_color(move || {
            if blocked.get() {
                tokens::disabled_foreground()
            } else {
                variant.text_color()
            }
        })
        .transition_colors()
        .transition_transform()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if blocked.get() {
                    variant.disabled_fill()
                } else {
                    resolve(variant.fill(State::Hover))
                }
            })
        })
        .active(move |style| {
            let style = style.bg(move || {
                if blocked.get() {
                    variant.disabled_fill()
                } else {
                    resolve(variant.fill(State::Press))
                }
            });
            if reduce_motion() {
                style
            } else {
                style.scale(move || if blocked.get() { 1.0 } else { press_scale })
            }
        })
        .focus_visible(tokens::focus_ring);

    match variant {
        Variant::Primary => styled.style_when(
            move || !blocked.get(),
            |style| {
                elevation::inverted_button(style)
                    .border_1()
                    .border_color(tokens::primary_border)
            },
        ),
        Variant::Default => styled.style_when(move || !blocked.get(), elevation::button),
        Variant::Inverted | Variant::Danger => {
            styled.style_when(move || !blocked.get(), elevation::inverted_button)
        }
        Variant::QuietDestructive => styled.style_when(move || !blocked.get(), elevation::button),
        Variant::Destructive => styled.style_when(
            move || !blocked.get(),
            |style| style.border_1().border_color(tokens::destructive_border),
        ),
        Variant::Ghost | Variant::OnInverted => styled,
    }
}

/// A button, filled with the variant's colours and sized from the scale.
#[component]
pub fn Button(props: ButtonProps, cx: Scope<ButtonEvent>) -> impl IntoElement {
    announce_pending(props.pending, props.pending_announcement);

    let variant = props.variant.get_untracked();
    let sized = props.size.get_untracked();
    let has_render = computed(move || props.render.with(Option::is_some));
    let disabled_or_pending = computed(move || props.disabled.get() || props.pending.get());

    styled_button(
        variant,
        sized,
        PRESS_SCALE,
        props.disabled,
        Some(props.focusable_when_disabled),
        props.pending,
        move || props.accessible.get(),
        move || cx.emit(ButtonEvent::Press),
    )
    .min_h(sized.min_height())
    .px(sized.pad_x())
    .py(sized.pad_y())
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
                    .style_when(
                        matches!(
                            variant,
                            Variant::Inverted | Variant::Primary | Variant::Danger
                        ),
                        |s| s.font_weight(FontWeight::MEDIUM),
                    )
                    .text_color(move || {
                        if disabled_or_pending.get() {
                            tokens::disabled_foreground()
                        } else {
                            variant.text_color()
                        }
                    })
                    .into_element(),
            )
        }
    }))
}

/// An icon-only button's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct IconButtonProps {
    /// The icon glyph drawn inside the button (for example `Lucide::Plus`).
    pub icon: Prop<SharedString>,
    /// What screen readers say for this icon-only button.
    pub accessible: Prop<SharedString>,
    /// What it is for: the variant sets its colours.
    #[prop(default)]
    pub variant: Prop<Variant>,
    /// How large it is: square frame and icon tier together.
    #[prop(default)]
    pub size: Prop<Size>,
    /// Whether presses do nothing and the button leaves Tab order.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Whether the button's action is still running. Keeps focus, sets `busy`, and ignores
    /// presses meanwhile.
    #[prop(default)]
    pub pending: Prop<bool>,
    /// What screen readers hear once [`Self::pending`] has held for [`PENDING_ANNOUNCE_DELAY`].
    /// An empty string announces nothing.
    #[prop(default = DEFAULT_PENDING_ANNOUNCEMENT.into())]
    pub pending_announcement: Prop<SharedString>,
}

/// What an icon button reports.
#[derive(Event)]
pub enum IconButtonEvent {
    /// Pressed while neither disabled nor pending.
    Press,
}

/// A compact square icon button with a required accessible label and icon press scale.
#[component]
pub fn IconButton(props: IconButtonProps, cx: Scope<IconButtonEvent>) -> impl IntoElement {
    announce_pending(props.pending, props.pending_announcement);

    let variant = props.variant.get_untracked();
    let sized = props.size.get_untracked();
    let icon_size = match sized {
        Size::Sm => IconSize::Sm,
        Size::Md => IconSize::Md,
        Size::Lg => IconSize::Lg,
    };
    let disabled_or_pending = computed(move || props.disabled.get() || props.pending.get());

    styled_button(
        variant,
        sized,
        PRESS_SCALE_ICON,
        props.disabled,
        None,
        props.pending,
        move || Some(props.accessible.get()),
        move || cx.emit(IconButtonEvent::Press),
    )
    .size(sized.min_height())
    .child(
        icons::icon(move || ImageSrc::from(props.icon.get()), icon_size).text_color(move || {
            if disabled_or_pending.get() {
                tokens::disabled_foreground()
            } else {
                variant.text_color()
            }
        }),
    )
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
    /// Whether hovering or pressing paints a fill inside the tile. Set `false` when an outer card
    /// surface already owns the hover/press fill.
    #[prop(default = true)]
    pub hover_fill: Prop<bool>,
}

/// What a tile reports.
#[derive(Event)]
pub enum TileEvent {
    /// Pressed.
    Press,
    /// Pressed with Shift held: it selects the tile rather than opening it.
    ShiftPress,
}

/// A card's tile: its own drawing, its own name for a screen reader.
#[component]
pub fn Tile(props: TileProps, cx: Scope<TileEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();
    let paint_hover = props.hover_fill.get_untracked();
    // The button's press carries no modifiers, so the last pointer event on it says whether Shift
    // is held. shortcut: a Shift pressed while the pointer rests on the tile is seen at the next
    // pointer event; replace with the press's own modifiers when the base button reports them.
    let shifted = Rc::new(Cell::new(false));
    let (moved, released, left) = (shifted.clone(), shifted.clone(), shifted.clone());
    let btn = base_button()
        .on_mouse_move(move |at: &MouseEvent| moved.set(at.modifiers.shift))
        .on_mouse_up(move |at: &MouseEvent| released.set(at.modifiers.shift))
        // Gone from the tile, the pointer says nothing: a key press on it later is not a Shift-press.
        .on_mouse_leave(move |_: &MouseEvent| left.set(false))
        .on_press(move || {
            // Taken, so a press by key after a Shift-click is a plain press.
            cx.emit(if shifted.take() {
                TileEvent::ShiftPress
            } else {
                TileEvent::Press
            })
        })
        .accessibility_label(move || Some(props.label.get()))
        .rounded(tokens::radius_card())
        .transition_transform()
        .duration(motion::FAST)
        .focus_visible(tokens::focus_ring);
    let btn = if paint_hover {
        btn.hover(|style| style.bg(tokens::hover().opacity(0.6)))
            .active(move |style| {
                if reduce_motion() {
                    style.bg(tokens::hover().opacity(0.9))
                } else {
                    style.bg(tokens::hover().opacity(0.9)).scale(PRESS_SCALE)
                }
            })
    } else {
        btn.active(move |style| {
            if reduce_motion() {
                style
            } else {
                style.scale(PRESS_SCALE)
            }
        })
    };
    btn.child(props.children)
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

/// Flush-leading quiet breadcrumb link button so parent crumbs align directly with the deck title
/// spine instead of being inset by standard button padding.
pub fn crumb_button(
    icon: Option<icons::Icon>,
    label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    let leading = icon.map(|glyph| {
        icons::icon(glyph, IconSize::Sm)
            .flex_shrink_0()
            .test_id(&format!("crumb-icon:{label}"))
    });
    base_button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .gap_1()
        .px_0()
        .py(px(2.0))
        .rounded(tokens::radius_field())
        .text_color(tokens::muted_foreground)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.text_color(tokens::foreground))
        .active(|s| s.text_color(tokens::foreground))
        .focus_visible(tokens::focus_ring)
        .children(leading)
        .child(text(label).text_sm())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_VARIANTS: [Variant; 8] = [
        Variant::Primary,
        Variant::Default,
        Variant::Inverted,
        Variant::OnInverted,
        Variant::Ghost,
        Variant::QuietDestructive,
        Variant::Destructive,
        Variant::Danger,
    ];

    #[test]
    fn every_variant_paints_a_different_fill_in_each_state() {
        for variant in ALL_VARIANTS {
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
        for variant in ALL_VARIANTS {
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

    #[test]
    fn every_variant_resolves_distinct_light_and_dark_state_colors() -> Result<(), String> {
        #[component]
        fn ThemeProbe() -> impl IntoElement {
            crate::ui::tokens::install();
            view().child(text(move || {
                // `tokens::install()` takes effect once the queued theme action commits.
                if nsh_base::theme().color("sidebar-hover").is_none() {
                    return "waiting".to_owned();
                }
                for variant in ALL_VARIANTS {
                    let rest = resolve(variant.fill(State::Rest));
                    let hover = resolve(variant.fill(State::Hover));
                    let press = resolve(variant.fill(State::Press));
                    assert_ne!(rest.light, hover.light, "{variant:?} light rest == hover");
                    assert_ne!(hover.light, press.light, "{variant:?} light hover == press");
                    assert_ne!(rest.light, press.light, "{variant:?} light rest == press");
                    assert_ne!(rest.dark, hover.dark, "{variant:?} dark rest == hover");
                    assert_ne!(hover.dark, press.dark, "{variant:?} dark hover == press");
                    assert_ne!(rest.dark, press.dark, "{variant:?} dark rest == press");
                }
                "all-distinct".to_owned()
            }))
        }

        let mut app =
            nsh_testing::Headless::start(nsh_engine::EngineConfig::new(nsh_engine::Root::of::<
                ThemeProbe,
            >()))
            .unwrap();
        app.wait_for("all-distinct")?;
        Ok(())
    }
}
