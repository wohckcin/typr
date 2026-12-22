//! A menu of commands: nsh_base's menu in the app's popup surface.

use nsh_base::{button as base_button, menu as base_menu, menu_item};
use nsh_core::{element::StyleRefinement, prelude::*};

use crate::ui::{
    icons::{self, IconSize},
    popover::popup_surface,
    separator::separator,
    tokens,
};
use nsh_icon_lucide::Lucide;

/// The popup surface every anchored overlay shares.
fn popup() -> StyleRefinement {
    popup_surface(StyleRefinement::default().min_w(px(192.0)).p_1())
}

/// A menu opened from `trigger`, with commands as its items.
pub fn menu(trigger: impl IntoElement, commands: Commands) -> impl IntoElement {
    menu_of(
        trigger,
        commands
            .into_iter()
            .map(|(label, action)| Entry::new(label, action))
            .collect(),
    )
}

/// The rows a menu shows: a label and what it does.
pub type Commands = Vec<(&'static str, Box<dyn Fn()>)>;

/// One row of a menu: a label that may be built at run time, what it does, and optionally a check
/// mark or a refusal.
pub struct Entry {
    label: SharedString,
    action: Box<dyn Fn()>,
    checked: Option<bool>,
    disabled: bool,
}

impl Entry {
    /// A plain row.
    pub fn new(label: impl Into<SharedString>, action: Box<dyn Fn()>) -> Self {
        Self {
            label: label.into(),
            action,
            checked: None,
            disabled: false,
        }
    }

    /// Makes the row a choice, marked when `on`.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Refuses presses.
    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }
}

/// A menu opened from `trigger` over [`Entry`] rows.
pub fn menu_of(trigger: impl IntoElement, entries: Vec<Entry>) -> impl IntoElement {
    build_menu(trigger, entries, None::<fn(bool)>)
}

/// Like [`menu`], notifying `on_open_change` when the popup opens or closes.
pub fn menu_tracked(
    trigger: impl IntoElement,
    commands: Commands,
    on_open_change: impl Fn(bool) + Clone + 'static,
) -> impl IntoElement {
    menu_of_tracked(
        trigger,
        commands
            .into_iter()
            .map(|(label, action)| Entry::new(label, action))
            .collect(),
        on_open_change,
    )
}

/// Like [`menu_of`], notifying `on_open_change` when the popup opens or closes.
pub fn menu_of_tracked(
    trigger: impl IntoElement,
    entries: Vec<Entry>,
    on_open_change: impl Fn(bool) + Clone + 'static,
) -> impl IntoElement {
    build_menu(trigger, entries, Some(on_open_change))
}

fn build_menu<F>(
    trigger: impl IntoElement,
    entries: Vec<Entry>,
    on_open_change: Option<F>,
) -> impl IntoElement
where
    F: Fn(bool) + Clone + 'static,
{
    let mut m = base_menu()
        .offset(px(4.0))
        .popup_style(|_| popup())
        .trigger(trigger);
    if let Some(callback) = on_open_change {
        let on_open = callback.clone();
        let on_close = callback;
        m = m
            .on_open(move || on_open(true))
            .on_close(move || on_close(false));
    }
    for Entry {
        label,
        action,
        checked,
        disabled,
    } in entries
    {
        m = m.child(
            menu_item()
                .on_select(action)
                .checked(checked)
                .disabled(disabled)
                .px_3()
                .py_1()
                .rounded(tokens::radius)
                .text_color(tokens::foreground)
                .hover(|s| {
                    s.bg(tokens::selection_row)
                        .text_color(tokens::selection_row_foreground)
                })
                .focus(|s| {
                    s.bg(tokens::selection_row)
                        .text_color(tokens::selection_row_foreground)
                })
                .child(text(label).text_sm()),
        );
    }
    m
}

/// What a row shows at its trailing edge when it is in force.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    /// Nothing: the row is an action.
    None,
    /// A tick, for one choice of several.
    Check,
    /// A filled box, for a choice that stands alone.
    Box,
}

/// A menu row as Rex's: `28pt`, a glyph, the label, and the mark. Its `selected` state is what a
/// screen reader hears as checked.
pub fn menu_row(
    glyph: nsh_icon_lucide::Icon,
    label: impl Into<SharedString>,
    mark: Mark,
) -> MenuRow {
    MenuRow {
        glyph,
        label: label.into(),
        mark,
        selected: None,
        disabled: None,
        press: None,
    }
}

/// A row built by [`menu_row`].
pub struct MenuRow {
    glyph: nsh_icon_lucide::Icon,
    label: SharedString,
    mark: Mark,
    selected: Option<Box<dyn Fn() -> bool>>,
    disabled: Option<Box<dyn Fn() -> bool>>,
    press: Option<Box<dyn Fn()>>,
}

impl MenuRow {
    /// Shows the mark, and tells a screen reader the row is checked, while `on` holds.
    pub fn selected(mut self, on: impl Fn() -> bool + 'static) -> Self {
        self.selected = Some(Box::new(on));
        self
    }
    /// Dims the row and ignores presses while `off` holds.
    pub fn disabled(mut self, off: impl Fn() -> bool + 'static) -> Self {
        self.disabled = Some(Box::new(off));
        self
    }
    /// What a press does.
    pub fn on_press(mut self, press: impl Fn() + 'static) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl IntoElement for MenuRow {
    fn into_element(self) -> AnyElement {
        let on = computed({
            let selected = self.selected;
            move || selected.as_ref().is_some_and(|f| f())
        });
        let off = computed({
            let disabled = self.disabled;
            move || disabled.as_ref().is_some_and(|f| f())
        });
        let press = self.press;
        let mark = self.mark;
        let label = self.label.clone();
        base_button()
            .group()
            .on_press(move || {
                if let Some(press) = &press {
                    press()
                }
            })
            .accessibility_label(move || Some(label.clone()))
            .selected(move || on.get())
            .disabled(move || off.get())
            .w_full()
            .h(px(28.0))
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .rounded(tokens::radius)
            .text_color(move || {
                if off.get() {
                    tokens::muted_foreground()
                } else {
                    tokens::foreground()
                }
            })
            .hover(move |s| {
                s.bg(move || {
                    if off.get() {
                        AdaptiveColor::TRANSPARENT
                    } else {
                        tokens::glass_hover()
                    }
                })
            })
            .focus(|s| {
                s.bg(tokens::selection_row)
                    .text_color(tokens::selection_row_foreground)
            })
            // The glyph and the mark set their own colours, so they follow the focus fill themselves.
            .child(
                icons::icon(self.glyph, IconSize::Sm)
                    .text_color(tokens::muted_foreground)
                    .group_focus_within(on_focus_fill),
            )
            .child(text(self.label).text_sm().flex_1())
            .child(dynamic(move || match (mark, on.get()) {
                (Mark::Check, true) => icons::icon(Lucide::Check, IconSize::Sm)
                    .text_color(tokens::muted_foreground)
                    .group_focus_within(on_focus_fill)
                    .into_element(),
                (Mark::Box, true) => view()
                    .size(px(14.0))
                    .rounded(px(3.0))
                    .bg(tokens::selection)
                    .group_focus_within(|s| s.bg(tokens::selection_row_foreground))
                    .items_center()
                    .justify_center()
                    .child(
                        icons::icon(Lucide::Check, IconSize::Sm)
                            .size(px(11.0))
                            .text_color(tokens::selection_foreground)
                            .group_focus_within(|s| s.text_color(tokens::selection_row)),
                    )
                    .into_element(),
                (Mark::Box, false) => view()
                    .size(px(14.0))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(tokens::control_border)
                    .group_focus_within(|s| s.border_color(tokens::selection_row_foreground))
                    .into_element(),
                _ => view().into_element(),
            }))
            .into_element()
    }
}

/// What a row's own marks turn to on the focus fill.
fn on_focus_fill(style: StyleRefinement) -> StyleRefinement {
    style.text_color(tokens::selection_row_foreground)
}

/// The hairline between a menu's groups, inset as Rex's.
pub fn menu_rule() -> impl IntoElement {
    view().px_2().py_1().child(separator())
}

/// A small dot at a menu trigger's corner, shown while `on` holds: the menu's choices are not
/// their defaults. Its parent is `relative`.
pub fn changed_dot(on: impl Fn() -> bool + 'static) -> impl IntoElement {
    when(on, || {
        view()
            .absolute()
            .top(px(4.0))
            .right(px(4.0))
            .size(px(6.0))
            .rounded_full()
            .bg(tokens::selection)
    })
}

/// The width of a menu of rows, as Rex's filter menu (`220pt`).
pub fn menu_width() -> Points {
    px(220.0)
}
