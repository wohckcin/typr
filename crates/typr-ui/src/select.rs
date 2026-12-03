//! Selecting one value from a list in a popup or sheet, aligned with `ui-sdk`'s `Select` API.

use nsh_base::select as base_select;
pub use nsh_base::{OpenChangeReason, SelectEntry, SelectGroup, SelectItem, SelectValue};
use nsh_core::element::{JsObject, Prop, PropEnum, Renderer, StyleRefinement};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use typr_ui_core::{Filter, Key, SelectPrimitive, filter};

use super::{motion, size::Size, tokens};

use std::cell::RefCell;
use std::rc::Rc;

/// How typing in the search field narrows the option list, matching `SelectOptions["filter"]` in
/// `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum SelectFilter {
    /// Matches items whose title contains the query (ignoring case).
    #[default]
    Contains,
    /// Matches items whose title starts with the query (ignoring case).
    StartsWith,
}

/// Whether options are idle, loading, or errored, matching `SelectOptions["status"]` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum SelectStatus {
    /// Ready and showing matching options (or the empty state when none match).
    #[default]
    Idle,
    /// Options are loading; the trigger marks itself busy and the empty state shows a loading note.
    Loading,
    /// Loading options failed.
    Error,
}

/// The resolved display state passed to [`SelectProps::render_value`], matching `SelectValueState`
/// in `ui-sdk`.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SelectValueState {
    /// The selected item's value, or `None` when nothing is selected.
    pub value: Option<SharedString>,
    /// The selected item's title (falling back to the raw value if no matching item is present),
    /// or empty when nothing is selected.
    pub label: SharedString,
    /// Whether nothing is selected so the placeholder should show.
    pub placeholder: bool,
}

/// Payload for [`SelectEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SelectValueChange {
    /// The newly selected value, or `None` when cleared.
    pub value: Option<SharedString>,
}

/// Payload for [`SelectEvent::OpenChange`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SelectOpenChange {
    /// Whether the popup wants to open (`true`) or close (`false`).
    pub open: bool,
    /// Why the open state changed.
    pub reason: OpenChangeReason,
}

/// Payload for [`SelectEvent::OpenChangeComplete`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SelectOpenChangeComplete {
    /// Whether the popup finished opening (`true`) or closing (`false`).
    pub open: bool,
}

/// Payload for [`SelectEvent::QueryChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct SelectQueryChange {
    /// The updated search text.
    pub query: SharedString,
}

/// What [`Select`] reports.
#[derive(Event)]
pub enum SelectEvent {
    /// The selected value changed.
    ValueChange(SelectValueChange),
    /// The popup opened or closed.
    OpenChange(SelectOpenChange),
    /// The popup finished opening or closing.
    OpenChangeComplete(SelectOpenChangeComplete),
    /// The search text changed.
    QueryChange(SelectQueryChange),
    /// The popup was dismissed without picking an option.
    Cancel,
}

/// A select's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct SelectProps {
    /// How large the trigger and clear button are: height, padding, text, and radius together.
    #[prop(default)]
    pub size: Prop<Size>,
    /// The options, in order.
    #[prop(default)]
    pub items: Prop<Vec<SelectItem>>,
    /// Options shown instead of [`Self::items`] while [`Self::searchable`] is enabled and the
    /// search query is empty.
    #[prop(default)]
    pub empty_items: Prop<Vec<SelectItem>>,
    /// Controlled selected value (`SelectValue::Uncontrolled` by default).
    #[prop(default)]
    pub value: Prop<SelectValue>,
    /// Initial value while [`Self::value`] is uncontrolled.
    #[prop(default)]
    pub default_value: Prop<Option<SharedString>>,
    /// Controlled open state (`None` for uncontrolled).
    #[prop(default)]
    pub open: Prop<Option<bool>>,
    /// Whether the popup starts open when uncontrolled.
    #[prop(default)]
    pub default_open: Prop<bool>,
    /// Text shown in the trigger when no value is selected.
    #[prop(default)]
    pub placeholder: Prop<Option<SharedString>>,
    /// Shows a search input inside the popup to filter options by title.
    #[prop(default)]
    pub searchable: Prop<bool>,
    /// Controlled search query when [`Self::searchable`] is enabled.
    #[prop(default)]
    pub query: Prop<Option<SharedString>>,
    /// Initial search query each opening starts with when [`Self::query`] is uncontrolled.
    #[prop(default)]
    pub default_query: Prop<Option<SharedString>>,
    /// How typing narrows options when [`Self::searchable`] is enabled.
    #[prop(default)]
    pub filter: Prop<SelectFilter>,
    /// Placeholder text for the search input.
    #[prop(default)]
    pub search_placeholder: Prop<Option<SharedString>>,
    /// Accessible name for the search input.
    #[prop(default)]
    pub search_accessibility_label: Prop<Option<SharedString>>,
    /// Test identifier for the search input.
    #[prop(default)]
    pub search_test_id: Prop<Option<SharedString>>,
    /// Loading or error status of the option list.
    #[prop(default)]
    pub status: Prop<SelectStatus>,
    /// Shows a clear button beside the trigger while a value is selected (hidden when disabled or
    /// read-only).
    #[prop(default)]
    pub clearable: Prop<bool>,
    /// Accessible name for the clear button.
    #[prop(default)]
    pub clear_accessibility_label: Prop<Option<SharedString>>,
    /// Disables the select: leaves Tab order, cannot open or change.
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Keeps the trigger focusable while refusing to open or change the value.
    #[prop(default)]
    pub read_only: Prop<bool>,
    /// Marks selection as required.
    #[prop(default)]
    pub required: Prop<bool>,
    /// Marks the trigger invalid for assistive technology and draws the destructive border tone.
    #[prop(default)]
    pub invalid: Prop<bool>,
    /// Accessible name of the combobox trigger.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Element describing the select (for example help or error text).
    #[prop(default)]
    pub accessibility_described_by: Prop<Option<nsh_core::element::ElementTarget>>,
    /// Desktops: side of the trigger the popup opens on.
    #[prop(default)]
    pub placement: Prop<Placement>,
    /// Desktops: alignment of the popup relative to the trigger.
    #[prop(default = Align::Start)]
    pub align: Prop<Align>,
    /// Desktops: distance between trigger and popup.
    #[prop(default = px(4.0))]
    pub offset: Prop<Points>,
    /// Desktops: whether the popup overlaps the trigger so the chosen item sits over it (`None`
    /// follows the platform convention).
    #[prop(default)]
    pub align_item_with_trigger: Prop<Option<bool>>,
    /// Custom renderer for the trigger's selected value or placeholder state.
    pub render_value: Prop<Option<Renderer<SelectValueState>>>,
    /// Custom row renderer for each [`SelectEntry`].
    pub render_item: Prop<Option<Renderer<SelectEntry>>>,
    /// Custom heading renderer for each [`SelectGroup`].
    pub render_group: Prop<Option<Renderer<SelectGroup>>>,
    /// Custom trigger element replacing the built-in styled trigger button.
    pub trigger: Prop<Option<Slot>>,
    /// Custom content shown when no options match and status is not [`SelectStatus::Loading`].
    pub empty: Prop<Option<Slot>>,
}

impl From<SelectFilter> for Filter {
    fn from(filter: SelectFilter) -> Self {
        match filter {
            SelectFilter::Contains => Filter::Contains,
            SelectFilter::StartsWith => Filter::StartsWith,
        }
    }
}

/// Filters `items` against `query` according to `filter`.
pub fn filter_items(items: &[SelectItem], query: &str, mode: SelectFilter) -> Vec<SelectItem> {
    filter(items, |item| item.title.as_str(), query, mode.into())
        .into_iter()
        .cloned()
        .collect()
}

/// Resolves the trigger's display [`SelectValueState`] from `items` and `empty_items`.
pub fn resolve_value_state(
    items: &[SelectItem],
    empty_items: &[SelectItem],
    value: Option<SharedString>,
) -> SelectValueState {
    let options = items
        .iter()
        .chain(empty_items)
        .map(|item| (item.value.as_str(), item.title.as_str()));
    let resolved = typr_ui_core::resolve_value_state(options, value.as_ref().map(key_of));
    SelectValueState {
        value: resolved
            .value
            .as_ref()
            .map(|v| SharedString::from(v.to_string())),
        label: SharedString::from(resolved.label.to_string()),
        placeholder: resolved.placeholder,
    }
}

fn key_of(value: &SharedString) -> Key {
    Key::from(value.as_str())
}

fn default_item_row(entry: &SelectEntry, active_value: Memo<Option<SharedString>>) -> AnyElement {
    let item_value = entry.value.clone();
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(entry.title.clone())
                .text_sm()
                .text_color(tokens::foreground),
        )
        .child(dynamic(move || {
            let selected = active_value.with(|v| v.as_ref() == Some(&item_value));
            if selected {
                view()
                    .text_color(tokens::foreground)
                    .child(nsh_icon::icon(Lucide::Check))
                    .into_element()
            } else {
                view().into_element()
            }
        }))
        .into_element()
}

fn build_trigger(
    props: SelectProps,
    sized: Size,
    active_value: Memo<Option<SharedString>>,
) -> AnyElement {
    let props_copy = props.clone();
    let has_render_value = computed(move || props_copy.render_value.with(Option::is_some));

    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .min_h(sized.min_height())
        .px(sized.pad_x())
        .py(sized.pad_y())
        .rounded(sized.radius())
        .bg(tokens::card)
        .border_1()
        .border_color(move || {
            if props.invalid.get() {
                tokens::destructive()
            } else {
                tokens::border()
            }
        })
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(move |s| {
            s.bg(move || {
                if props.disabled.get() || props.read_only.get() {
                    tokens::card()
                } else {
                    tokens::hover()
                }
            })
        })
        .focus_visible(tokens::focus_ring)
        .opacity(move || {
            if props.disabled.get() {
                0.5_f32
            } else {
                1.0_f32
            }
        })
        .accessibility_state(move || AccessibilityState {
            invalid: props.invalid.get(),
            busy: props.status.get() == SelectStatus::Loading,
            ..AccessibilityState::default()
        })
        .child(dynamic(move || {
            let value = active_value.get();
            let state = props.items.with(|items| {
                props
                    .empty_items
                    .with(|empty| resolve_value_state(items, empty, value))
            });
            if has_render_value.get() {
                let render = props.render_value.get()?;
                Some(render.render("value", state).into_element())
            } else if state.placeholder {
                let ph = props
                    .placeholder
                    .get()
                    .unwrap_or_else(|| SharedString::from("Select…"));
                Some(
                    sized
                        .text(ph)
                        .text_color(tokens::muted_foreground)
                        .into_element(),
                )
            } else {
                Some(
                    sized
                        .text(state.label)
                        .text_color(tokens::foreground)
                        .into_element(),
                )
            }
        }))
        .child(
            view()
                .text_color(tokens::muted_foreground)
                .child(nsh_icon::icon(Lucide::ChevronDown)),
        )
        .into_element()
}

fn default_query(prop: Prop<Option<SharedString>>) -> Rc<str> {
    Rc::from(prop.get_untracked().unwrap_or_default().as_str())
}

/// One value from a list; the closed trigger shows the selected item's title or placeholder.
#[component]
pub fn Select(props: SelectProps, cx: Scope<SelectEvent>) -> impl IntoElement {
    let sized = props.size.get_untracked();

    let version = signal(0_u64);
    let prim = Rc::new(RefCell::new(SelectPrimitive::new(
        props.default_value.get_untracked().as_ref().map(key_of),
        props.default_open.get_untracked(),
        default_query(props.default_query),
    )));
    // Props are the controlled values; the primitive holds the rest.
    let sync: Rc<dyn Fn()> = {
        let prim = prim.clone();
        Rc::new(move || {
            let value = match props.value.get_untracked() {
                SelectValue::Uncontrolled => None,
                SelectValue::Controlled(v) => Some(v.as_ref().map(key_of)),
            };
            prim.borrow_mut().sync(
                value,
                props.open.get_untracked(),
                props.query.get_untracked().map(|q| Rc::from(q.as_str())),
                props.disabled.get_untracked(),
                props.read_only.get_untracked(),
            );
        })
    };
    let active_value = {
        let (prim, sync) = (prim.clone(), sync.clone());
        computed(move || {
            version.get();
            props.value.get();
            sync();
            prim.borrow()
                .value()
                .map(|k| SharedString::from(k.to_string()))
        })
    };
    let is_open = {
        let (prim, sync) = (prim.clone(), sync.clone());
        computed(move || {
            version.get();
            props.open.get();
            props.disabled.get();
            props.read_only.get();
            sync();
            prim.borrow().is_open()
        })
    };
    let active_query = {
        let (prim, sync) = (prim.clone(), sync.clone());
        computed(move || {
            version.get();
            props.query.get();
            sync();
            SharedString::from(prim.borrow().query().to_string())
        })
    };

    // Keep uncontrolled openings starting at `default_query` and clear transient search queries on
    // close, matching ui-sdk's query reset behavior.
    let was_open = stored(false);
    {
        let (prim, sync) = (prim.clone(), sync.clone());
        effect(move || {
            let now_open = is_open.get();
            let prev = was_open.replace(now_open);
            if prev == now_open {
                return;
            }
            untracked(|| {
                sync();
                if now_open {
                    prim.borrow_mut()
                        .start_query(default_query(props.default_query));
                    version.update(|v| *v += 1);
                    return;
                }
                let change = prim
                    .borrow_mut()
                    .reset_query(default_query(props.default_query));
                version.update(|v| *v += 1);
                if let Some(change) = change {
                    cx.emit(SelectEvent::QueryChange(SelectQueryChange {
                        query: SharedString::from(change.value.to_string()),
                    }));
                }
            });
        });
    }

    // Only apply empty_items / filtering while the popup is open and searchable so the closed
    // trigger's accessibility value and typeahead always see the full `items`.
    let visible_items = computed(move || {
        if is_open.get() && props.searchable.get() {
            let q = active_query.get();
            if q.trim().is_empty() && !props.empty_items.with(Vec::is_empty) {
                props.empty_items.get()
            } else {
                props
                    .items
                    .with(|items| filter_items(items, &q, props.filter.get()))
            }
        } else {
            props.items.get()
        }
    });

    let custom_trigger = props.trigger.with_untracked(Option::is_some);
    let custom_item = props.render_item;
    let custom_group = props.render_group;

    let base = base_select()
        .flex_row()
        .items_center()
        .gap_1()
        .items(move || visible_items.get())
        .value(move || SelectValue::Controlled(active_value.get()))
        .open(move || Some(is_open.get()))
        .placeholder(move || props.placeholder.get())
        .searchable(move || props.searchable.get())
        .query(move || Some(active_query.get()))
        .search_placeholder(move || {
            props
                .search_placeholder
                .get()
                .or_else(|| Some("Search…".into()))
        })
        .search_accessibility_label(move || {
            props
                .search_accessibility_label
                .get()
                .or_else(|| props.search_placeholder.get())
                .or_else(|| Some("Search options".into()))
        })
        .search_test_id(move || props.search_test_id.get())
        .cleanable(move || props.clearable.get() && !props.disabled.get() && !props.read_only.get())
        .clear_button_accessibility_label(move || {
            props
                .clear_accessibility_label
                .get()
                .or_else(|| Some("Clear selection".into()))
        })
        .clear_button_class("hover:bg-accent")
        .clear_button_style(move |s: StyleRefinement| {
            s.w(sized.min_height())
                .h(sized.min_height())
                .items_center()
                .justify_center()
                .rounded(sized.radius())
                .border_1()
                .border_color(tokens::border())
                .bg(tokens::card())
        })
        .clear_button(
            view()
                .text_color(tokens::muted_foreground)
                .child(nsh_icon::icon(Lucide::X)),
        )
        .disabled(move || props.disabled.get())
        .accessibility_label(move || props.accessibility_label.get())
        .accessibility_described_by(move || props.accessibility_described_by.get())
        .placement(move || props.placement.get())
        .align(move || props.align.get())
        .offset(move || props.offset.get())
        .cover(move || props.align_item_with_trigger.get())
        .popup_style(|s: StyleRefinement| {
            let s = s
                .p_1()
                .rounded(tokens::radius())
                .border_1()
                .border_color(tokens::border())
                .bg(tokens::popover());
            if reduce_motion() {
                s
            } else {
                s.transition_all().duration(motion::INSTANT)
            }
        })
        .search_style(|s: StyleRefinement| {
            s.px_2()
                .py_1()
                .mb_1()
                .rounded(tokens::radius())
                .border_1()
                .border_color(tokens::border())
                .bg(tokens::card())
                .text_color(tokens::foreground())
        })
        .item_class("focus:bg-accent disabled:opacity-50")
        .item_style(|s: StyleRefinement| s.px_2().py_1().rounded(tokens::radius()))
        .group_style(|s: StyleRefinement| {
            s.px_2()
                .pt_2()
                .pb_1()
                .text_xs()
                .text_color(tokens::muted_foreground())
        })
        .render_item(move |entry: &SelectEntry| {
            if let Some(render) = custom_item.get() {
                render
                    .render(format!("item:{}", entry.value), entry.clone())
                    .into_element()
            } else {
                default_item_row(entry, active_value)
            }
        })
        .render_group(move |group: &SelectGroup| {
            if let Some(render) = custom_group.get() {
                render
                    .render(format!("group:{}", group.title), group.clone())
                    .into_element()
            } else {
                text(group.title.clone())
                    .text_xs()
                    .text_color(tokens::muted_foreground)
                    .into_element()
            }
        })
        .empty(dynamic(move || {
            let content = match props.status.get() {
                SelectStatus::Loading => text("Loading…")
                    .text_sm()
                    .text_color(tokens::muted_foreground)
                    .into_element(),
                SelectStatus::Error => match props.empty.get() {
                    Some(slot) => slot.element().into_element(),
                    None => text("Could not load options")
                        .text_sm()
                        .text_color(tokens::destructive)
                        .into_element(),
                },
                SelectStatus::Idle => match props.empty.get() {
                    Some(slot) => slot.element().into_element(),
                    None => text("No options")
                        .text_sm()
                        .text_color(tokens::muted_foreground)
                        .into_element(),
                },
            };
            view().px_2().py_2().child(content).into_element()
        }))
        .on_change({
            let (prim, sync) = (prim.clone(), sync.clone());
            move |next: &Option<SharedString>| {
                sync();
                let change = prim.borrow_mut().change_value(next.as_ref().map(key_of));
                if change.is_some() {
                    version.update(|v| *v += 1);
                    cx.emit(SelectEvent::ValueChange(SelectValueChange {
                        value: next.clone(),
                    }));
                }
            }
        })
        .on_open_change({
            let (prim, sync) = (prim.clone(), sync.clone());
            move |event: &nsh_base::SelectEvent| {
                let nsh_base::SelectEvent::OpenChange(next, reason) = event else {
                    return;
                };
                sync();
                let change = prim.borrow_mut().change_open(*next, *reason);
                if let Some(change) = change {
                    version.update(|v| *v += 1);
                    cx.emit(SelectEvent::OpenChange(SelectOpenChange {
                        open: change.value,
                        reason: change.reason,
                    }));
                }
            }
        })
        .on_open(move || {
            cx.emit(SelectEvent::OpenChangeComplete(SelectOpenChangeComplete {
                open: true,
            }));
        })
        .on_close(move || {
            cx.emit(SelectEvent::OpenChangeComplete(SelectOpenChangeComplete {
                open: false,
            }));
        })
        .on_query_change(move |query: &SharedString| {
            sync();
            let change = prim.borrow_mut().type_query(Rc::from(query.as_str()));
            version.update(|v| *v += 1);
            if change.is_some() {
                cx.emit(SelectEvent::QueryChange(SelectQueryChange {
                    query: query.clone(),
                }));
            }
        })
        .on_cancel(move || cx.emit(SelectEvent::Cancel));

    let base = if reduce_motion() {
        base
    } else {
        base.popup_starting_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
            .popup_ending_style(|s: StyleRefinement| s.opacity(0.0).scale(motion::ENTER_SCALE))
    };

    if custom_trigger {
        base.trigger(props.trigger.place(|t| t))
    } else {
        base.trigger(build_trigger(props, sized, active_value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<SelectItem> {
        vec![
            SelectItem::new("apple", "Apple"),
            SelectItem::new("apricot", "Apricot"),
            SelectItem::new("pineapple", "Pineapple"),
        ]
    }

    #[test]
    fn resolve_value_state_finds_titles_in_items_empty_items_or_falls_back() {
        let items = sample_items();
        let empty_items = vec![SelectItem::new("recent", "Recent Pick")];

        let none = resolve_value_state(&items, &empty_items, None);
        assert_eq!(
            none,
            SelectValueState {
                value: None,
                label: SharedString::default(),
                placeholder: true,
            }
        );

        let from_items = resolve_value_state(&items, &empty_items, Some("apricot".into()));
        assert_eq!(from_items.label, "Apricot");
        assert!(!from_items.placeholder);

        let from_empty = resolve_value_state(&items, &empty_items, Some("recent".into()));
        assert_eq!(from_empty.label, "Recent Pick");
        assert!(!from_empty.placeholder);

        let fallback = resolve_value_state(&items, &empty_items, Some("custom".into()));
        assert_eq!(fallback.label, "custom");
        assert!(!fallback.placeholder);
    }
}
