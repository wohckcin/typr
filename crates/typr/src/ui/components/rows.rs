//! Settings as rows in one card: a label at the leading edge, its control at the trailing edge.
//!
//! The card is the border colour with a hairline gap between rows, and each row is the card colour,
//! so every line between two rows is drawn once, by the card, and a row hidden by a search leaves
//! neither a double line nor a stray one.

use nsh_base::button as base_button;
use nsh_core::element::{ImageSrc, Prop};
use nsh_core::prelude::*;

use crate::ui::{
    glass,
    icons::{self, Icon, IconSize, Lucide},
    motion,
    size::Size,
    status::{badge, keycap},
    tokens,
    tooltip::tooltip,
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
        .px_3()
        .py_1()
        .min_h(tokens::sidebar_row_height())
        .rounded_full()
        .style_when(!outlined, |s| {
            glass::apply_selected_pill(s, move || props.selected.get())
        })
        .style_when(outlined, |s| {
            s.bg(move || tokens::row_fill(props.selected.get()))
        })
        // Hover uses the sidebar hover wash, and a press deepens to the sidebar selection wash; a
        // row does not scale, because its fill is the state.
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |style| {
            style.bg(move || {
                if props.disabled.get() {
                    tokens::row_fill(props.selected.get())
                } else if props.selected.get() {
                    if glass::is_glass() {
                        AdaptiveColor::TRANSPARENT
                    } else {
                        tokens::sidebar_selected()
                    }
                } else if glass::is_glass() {
                    tokens::glass_hover()
                } else {
                    tokens::sidebar_hover()
                }
            })
        })
        .active(move |style| {
            style.bg(move || {
                if props.disabled.get() {
                    tokens::row_fill(props.selected.get())
                } else if glass::is_glass() {
                    tokens::glass_pressed()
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
        .child(
            text(props.title)
                .text_sm()
                .style_when(
                    move || props.selected.get(),
                    |s| s.font_weight(FontWeight::MEDIUM),
                )
                .text_color(tone),
        )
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
                    .child(text(words).text_xs().text_color(tokens::muted_foreground))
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

/// The group every sidebar section heading's hover-revealed controls answer to.
const SECTION_HEADER: &str = "section-header";

fn section_hover_control(child: impl IntoElement) -> impl IntoElement {
    let wrapped = view()
        .flex_shrink_0()
        .opacity(0.0)
        .group_hover_named(SECTION_HEADER, |s| s.opacity(1.0))
        .group_focus_within_named(SECTION_HEADER, |s| s.opacity(1.0))
        .child(child);
    if reduce_motion() {
        wrapped
    } else {
        wrapped.transition_opacity().duration(motion::INSTANT)
    }
}

/// Rex-style sidebar search trigger pill (`32pt` tall, capsule radius, fill-only press feedback).
/// The leading `14pt` icon sits in a `16pt` slot so the label aligns with every sidebar row label.
pub fn sidebar_trigger(
    label: &'static str,
    icon: Icon,
    chord: String,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    base_button()
        .accessibility_label(label)
        .on_press(on_press)
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(11.0))
        .py_1()
        .min_h(tokens::sidebar_row_height())
        .rounded_full()
        .bg(tokens::input)
        .border_1()
        .border_color(tokens::border)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|style| {
            style.bg(|| {
                if glass::is_glass() {
                    tokens::glass_hover()
                } else {
                    tokens::sidebar_hover()
                }
            })
        })
        .active(|style| {
            style.bg(|| {
                if glass::is_glass() {
                    tokens::glass_pressed()
                } else {
                    tokens::sidebar_selected()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .child(
            view()
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .text_color(tokens::muted_foreground)
                .child(icons::icon(icon, IconSize::Sm)),
        )
        .child(
            text(label)
                .flex_1()
                .text_sm()
                .text_color(tokens::muted_foreground),
        )
        .children((!chord.is_empty()).then(|| keycap().chord(chord).flex_shrink_0()))
}

/// Rex-style sidebar section header (`25pt` tall): label aligned to the row icon spine, with a
/// persistent collapsed chevron when folded and hover/focus-revealed chevron and trailing action.
pub fn sidebar_section_header(
    label: &'static str,
    open: impl Fn() -> bool + Clone + 'static,
    on_toggle: impl Fn() + 'static,
    trailing: Option<AnyElement>,
) -> impl IntoElement {
    let open_a11y = open.clone();
    let open_vis = open.clone();
    let open_glyph = open;
    let chevron = view()
        .test_id(&format!("section-chevron:{label}"))
        .flex_shrink_0()
        .style_with(move |s| s.opacity(if open_vis() { 0.0 } else { 1.0 }))
        .group_hover_named(SECTION_HEADER, |s| s.opacity(1.0))
        .group_focus_within_named(SECTION_HEADER, |s| s.opacity(1.0))
        .child(dynamic(move || {
            icons::icon(
                if open_glyph() {
                    Lucide::ChevronDown
                } else {
                    Lucide::ChevronRight
                },
                IconSize::Sm,
            )
        }));
    let chevron = if reduce_motion() {
        chevron
    } else {
        chevron.transition_opacity().duration(motion::INSTANT)
    };
    view()
        .group_named(SECTION_HEADER)
        .flex_row()
        .items_center()
        .gap_1()
        .h(tokens::sidebar_header_height())
        .pl_3()
        .pr(px(7.0))
        .child(
            base_button()
                .accessibility_label(label)
                .accessibility_state(move || AccessibilityState {
                    expanded: Some(open_a11y()),
                    ..AccessibilityState::default()
                })
                .on_press(on_toggle)
                .flex_1()
                .h_full()
                .flex_row()
                .items_center()
                .gap_1()
                .rounded_full()
                .text_color(tokens::muted_foreground)
                .hover(|s| s.text_color(tokens::foreground))
                .focus_visible(tokens::focus_ring)
                .child(text(label).text_xs().font_weight(FontWeight::MEDIUM))
                .child(chevron),
        )
        .children(trailing.map(section_hover_control))
}

/// Compact Rex-style icon button (with optional count and shortcut tooltip) for the sidebar
/// utility footer bar.
pub fn sidebar_utility_button(
    label: &'static str,
    icon: Icon,
    count: Option<SharedString>,
    chord: Option<SharedString>,
    selected: impl Fn() -> bool + Clone + 'static,
    disabled: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let hover_sel = selected.clone();
    let active_sel = selected.clone();
    let tone = if disabled {
        tokens::muted_foreground
    } else {
        tokens::foreground
    };
    let count = count.filter(|c| !c.is_empty());
    let mut btn = glass::apply_selected_pill(
        base_button()
            .accessibility_label(label)
            .selected(selected)
            .disabled(disabled)
            .on_press(on_press)
            .min_h(tokens::sidebar_row_height())
            .min_w(tokens::sidebar_row_height())
            .px_2()
            .py_1()
            .rounded_full()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_1(),
        hover_sel.clone(),
    )
    .transition_colors()
    .duration(motion::INSTANT)
    .hover(move |style| {
        style.bg(move || {
            if disabled {
                tokens::row_fill(hover_sel())
            } else if hover_sel() {
                if glass::is_glass() {
                    AdaptiveColor::TRANSPARENT
                } else {
                    tokens::sidebar_selected()
                }
            } else if glass::is_glass() {
                tokens::glass_hover()
            } else {
                tokens::sidebar_hover()
            }
        })
    })
    .active(move |style| {
        style.bg(move || {
            if disabled {
                tokens::row_fill(active_sel())
            } else if glass::is_glass() {
                tokens::glass_pressed()
            } else {
                tokens::sidebar_selected()
            }
        })
    })
    .focus_visible(tokens::focus_ring)
    .child(
        view()
            .flex_shrink_0()
            .text_color(tone)
            .child(icons::icon(icon, IconSize::Md)),
    );
    if let Some(count) = count {
        btn = btn.child(
            text(count)
                .flex_shrink_0()
                .text_xs()
                .text_color(tokens::muted_foreground),
        );
    }
    btn.tooltip(tooltip().label(label).chord(chord))
}

/// Flush-leading editable heading button for deck titles: quiet hover wash, no press scaling,
/// aligned cleanly to the workspace content spine.
pub fn inline_heading_button(
    accessible: impl Into<SharedString>,
    title: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let btn = base_button()
        .accessibility_label(accessible.into())
        .on_press(on_press)
        .rounded(tokens::radius)
        .px_0()
        .py_0()
        .hover(|s| s.bg(tokens::sidebar_hover))
        .active(|s| s.bg(tokens::sidebar_selected))
        .focus_visible(tokens::focus_ring)
        .child(
            text(title.into())
                .text_size(tokens::deck_title_size())
                .font_weight(FontWeight::BOLD)
                .text_color(tokens::foreground),
        );
    if reduce_motion() {
        btn
    } else {
        btn.transition_colors().duration(motion::INSTANT)
    }
}

/// Category gradient palette for Nex-style `20×20pt` Settings sidebar tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsIconTone {
    Account,
    General,
    Review,
    Shortcuts,
    Transfer,
    Library,
}

impl SettingsIconTone {
    fn colors(self) -> (AdaptiveColor, AdaptiveColor, AdaptiveColor) {
        match self {
            SettingsIconTone::Account => (
                tokens::settings_icon_hi("icon-account-hi"),
                tokens::settings_icon_lo("icon-account-lo"),
                tokens::settings_icon_glyph("icon-glyph"),
            ),
            SettingsIconTone::General => (
                tokens::settings_icon_hi("icon-general-hi"),
                tokens::settings_icon_lo("icon-general-lo"),
                tokens::settings_icon_glyph("icon-silver-glyph"),
            ),
            SettingsIconTone::Review => (
                tokens::settings_icon_hi("icon-review-hi"),
                tokens::settings_icon_lo("icon-review-lo"),
                tokens::settings_icon_glyph("icon-glyph"),
            ),
            SettingsIconTone::Shortcuts => (
                tokens::settings_icon_hi("icon-shortcuts-hi"),
                tokens::settings_icon_lo("icon-shortcuts-lo"),
                tokens::settings_icon_glyph("icon-glyph"),
            ),
            SettingsIconTone::Transfer => (
                tokens::settings_icon_hi("icon-transfer-hi"),
                tokens::settings_icon_lo("icon-transfer-lo"),
                tokens::settings_icon_glyph("icon-glyph"),
            ),
            SettingsIconTone::Library => (
                tokens::settings_icon_hi("icon-library-hi"),
                tokens::settings_icon_lo("icon-library-lo"),
                tokens::settings_icon_glyph("icon-library-glyph"),
            ),
        }
    }
}

/// Nex's `20×20pt` rounded-square gradient category badge for Settings navigation rows.
pub fn settings_app_icon(icon: Icon, tone: SettingsIconTone) -> impl IntoElement {
    let (hi, lo, glyph) = tone.colors();
    view()
        .size(px(20.0))
        .rounded(px(5.0))
        .overflow_hidden()
        .items_center()
        .justify_center()
        .bg_linear_to_b()
        .gradient_from(hi)
        .gradient_to(lo)
        .text_color(glyph)
        .child(icons::icon(icon, IconSize::Sm))
}

/// Nex's Settings rail row (`32pt` tall, `8pt` radius, `20pt` gradient category badge).
pub fn settings_rail_row(
    label: &'static str,
    icon: Icon,
    tone: SettingsIconTone,
    selected: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let border_sel = selected.clone();
    let bg_sel = selected.clone();
    let hover_sel = selected.clone();
    let text_sel = selected.clone();
    base_button()
        .accessibility_label(label)
        .selected(selected)
        .on_press(on_press)
        .w_full()
        .min_h(px(32.0))
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(tokens::radius)
        .border_1()
        .border_color(move || {
            if border_sel() {
                tokens::border()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .bg(move || {
            if bg_sel() {
                tokens::sidebar_selected()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |s| {
            s.bg(move || {
                if hover_sel() {
                    tokens::sidebar_selected()
                } else {
                    tokens::sidebar_hover()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .child(settings_app_icon(icon, tone))
        .child(
            text(label)
                .text_sm()
                .style_when(text_sel, |s| s.font_weight(FontWeight::SEMIBOLD))
                .text_color(tokens::foreground),
        )
}

/// Nex's inset-grouped Settings section: optional title/subtitle header, grouped card, optional footnote.
pub fn settings_section(
    title: Option<&'static str>,
    subtitle: Option<&'static str>,
    card: impl IntoElement,
    footnote: Option<&'static str>,
) -> impl IntoElement {
    let mut section = view().w_full().gap_2();
    if let Some(heading) = title {
        let mut head = view().px_2().gap_0p5().child(
            text(heading)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens::foreground),
        );
        if let Some(sub) = subtitle {
            head = head.child(text(sub).text_xs().text_color(tokens::muted_foreground));
        }
        section = section.child(head);
    }
    section = section.child(card);
    if let Some(note) = footnote {
        section = section.child(
            view()
                .px_2()
                .child(text(note).text_xs().text_color(tokens::muted_foreground)),
        );
    }
    section
}

/// Nex's inset-grouped Settings card (`10pt` radius, `settings-card` fill, `1pt` border).
pub fn settings_card(children: impl IntoElement) -> impl IntoElement {
    view()
        .w_full()
        .rounded(tokens::radius_card)
        .bg(tokens::settings_card)
        .border_1()
        .border_color(tokens::border)
        .px_3()
        .child(children)
}

/// One row inside a [`settings_card`], separated from its predecessor by a `1pt` inset hairline.
pub fn settings_inset_row(
    first: bool,
    title: &'static str,
    description: impl IntoElement,
    control: impl IntoElement,
    error: Option<Signal<Option<SharedString>>>,
) -> impl IntoElement {
    let row_body = view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .py_2()
        .min_h(px(44.0))
        .child(
            view()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(text(title).text_sm().text_color(tokens::foreground))
                .child(description),
        )
        .child(control);

    let mut wrapper = view().w_full();
    if !first {
        wrapper = wrapper.child(view().w_full().h(px(1.0)).bg(tokens::border));
    }
    wrapper = wrapper.child(row_body);
    if let Some(error_sig) = error {
        wrapper = wrapper.child(dynamic(move || match error_sig.get() {
            Some(reason) => view()
                .w_full()
                .pb_2()
                .child(
                    text(reason)
                        .w_full()
                        .text_xs()
                        .text_color(tokens::destructive),
                )
                .into_element(),
            None => view().into_element(),
        }));
    }
    wrapper
}

/// A stacked full-width row inside a [`settings_card`], separated from its predecessor by a `1pt`
/// inset hairline.
pub fn settings_inset_stacked_row(
    first: bool,
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    let mut header = view()
        .gap_0p5()
        .child(text(title).text_sm().text_color(tokens::foreground));
    if !description.is_empty() {
        header = header.child(
            text(description)
                .text_xs()
                .text_color(tokens::muted_foreground),
        );
    }
    let mut wrapper = view().w_full();
    if !first {
        wrapper = wrapper.child(view().w_full().h(px(1.0)).bg(tokens::border));
    }
    wrapper.child(view().w_full().py_3().gap_2().child(header).child(control))
}
