//! The command list: the base `Command` element, with the app's row look, filtering, status,
//! pending announcements, and `ui-sdk`-aligned props and events.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use nsh_base::command as base_command;
pub use nsh_base::{CommandEntry, CommandGroup, CommandItem};
use nsh_core::element::{JsObject, Prop, PropEnum, Renderer, StyleRefinement};
use nsh_core::prelude::*;
use typr_ui_core::{CommandPrimitive, Filter, Key, filter_any};

use super::{status::keycap, tokens};

/// What a pending command announces once it has been running for [`PENDING_ANNOUNCE_DELAY`].
pub const DEFAULT_PENDING_ANNOUNCEMENT: &str = "Loading";

/// How long a command must remain pending before screen readers announce it.
pub const PENDING_ANNOUNCE_DELAY: Duration = Duration::from_secs(1);

/// How typing narrows the command list, matching `CommandOptions["filter"]` in `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum CommandFilter {
    /// Matches commands whose label or keywords contain the query characters in order, ranked by
    /// match quality.
    #[default]
    Fuzzy,
    /// Matches commands whose label or keywords contain the query substring, preserving order.
    Contains,
    /// Matches commands whose label or keywords start with the query prefix, preserving order.
    StartsWith,
    /// Keeps every item as supplied, for server- or caller-filtered results.
    None,
}

/// Whether command results are idle, loading, or errored, matching `CommandOptions["status"]` in
/// `ui-sdk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum CommandStatus {
    /// Ready and showing the matching items (or the empty slot when none match).
    #[default]
    Idle,
    /// Results are loading; the list marks itself busy and hides the empty state.
    Loading,
    /// Loading results failed.
    Error,
}

/// Payload for [`CommandEvent::Action`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct CommandAction {
    /// The `id` of the chosen command.
    pub value: SharedString,
}

/// Payload for [`CommandEvent::ValueChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct CommandValueChange {
    /// The newly highlighted command `id`, or `None` when nothing is highlighted.
    pub value: Option<SharedString>,
}

/// Payload for [`CommandEvent::QueryChange`].
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[non_exhaustive]
pub struct CommandQueryChange {
    /// The updated search text.
    pub query: SharedString,
}

/// What [`Command`] reports.
#[derive(Event)]
pub enum CommandEvent {
    /// The user ran a command (by pressing it or pressing Return while highlighted), unless that
    /// command's `id` matches [`CommandProps::pending`].
    Action(CommandAction),
    /// The highlighted command changed.
    ValueChange(CommandValueChange),
    /// The search text changed.
    QueryChange(CommandQueryChange),
    /// Escape was pressed with an empty search field.
    Cancel,
}

/// A command palette's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct CommandProps {
    /// The commands, in order.
    #[prop(default)]
    pub items: Prop<Vec<CommandItem>>,
    /// Commands shown instead of [`Self::items`] while the search query is empty.
    #[prop(default)]
    pub empty_items: Prop<Vec<CommandItem>>,
    /// Controlled search query. Leave unset for uncontrolled mode.
    #[prop(default)]
    pub query: Prop<Option<SharedString>>,
    /// Initial search query while [`Self::query`] is unset.
    #[prop(default)]
    pub default_query: Prop<Option<SharedString>>,
    /// Controlled highlighted command `id`.
    #[prop(default)]
    pub value: Prop<Option<SharedString>>,
    /// How typing filters and ranks items.
    #[prop(default)]
    pub filter: Prop<CommandFilter>,
    /// Loading status of the command list.
    #[prop(default)]
    pub status: Prop<CommandStatus>,
    /// The `id` of a command whose async action is currently running. Duplicate runs of that id are
    /// ignored while pending.
    #[prop(default)]
    pub pending: Prop<Option<SharedString>>,
    /// What screen readers hear once [`Self::pending`] stays `Some` for
    /// [`PENDING_ANNOUNCE_DELAY`]. An empty string announces nothing.
    #[prop(default = DEFAULT_PENDING_ANNOUNCEMENT.into())]
    pub pending_announcement: Prop<SharedString>,
    /// Placeholder text in the search field.
    #[prop(default)]
    pub placeholder: Prop<Option<SharedString>>,
    /// Whether the search field is shown and filters items.
    #[prop(default = true)]
    pub searchable: Prop<bool>,
    /// Whether the search field takes focus when mounted.
    #[prop(default)]
    pub auto_focus: Prop<bool>,
    /// Whether separators appear between adjacent groups.
    #[prop(default = true)]
    pub separator: Prop<bool>,
    /// Accessible name of the list and search field.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Content shown above the search bar.
    pub header: Prop<Option<Slot>>,
    /// Content shown below the list.
    pub footer: Prop<Option<Slot>>,
    /// Content shown when no items match and [`Self::status`] is not [`CommandStatus::Loading`].
    pub empty: Prop<Option<Slot>>,
    /// Custom row renderer for each [`CommandEntry`].
    pub render_item: Prop<Option<Renderer<CommandEntry>>>,
    /// Custom heading renderer for each [`CommandGroup`].
    pub render_group: Prop<Option<Renderer<CommandGroup>>>,
}

impl From<CommandFilter> for Filter {
    fn from(filter: CommandFilter) -> Self {
        match filter {
            CommandFilter::Fuzzy => Filter::Fuzzy,
            CommandFilter::Contains => Filter::Contains,
            CommandFilter::StartsWith => Filter::StartsWith,
            CommandFilter::None => Filter::None,
        }
    }
}

/// Filters and (for [`CommandFilter::Fuzzy`]) ranks `items` against `query` by label and keywords.
pub fn filter_items(items: &[CommandItem], query: &str, filter: CommandFilter) -> Vec<CommandItem> {
    fn texts(item: &CommandItem) -> Vec<&str> {
        std::iter::once(item.label.as_str())
            .chain(item.keywords.iter().map(|kw| kw.as_str()))
            .collect()
    }
    filter_any(items, texts, query, filter.into())
        .into_iter()
        .cloned()
        .collect()
}

fn key_of(value: &SharedString) -> Key {
    Key::from(value.as_str())
}

type Prim = Rc<RefCell<CommandPrimitive>>;

fn announce_pending(pending: Prop<Option<SharedString>>, prim: Prim, sync: Rc<dyn Fn()>) {
    let alive = Rc::new(Cell::new(true));
    let timer: Rc<RefCell<Option<Spawned<()>>>> = Rc::new(RefCell::new(None));
    {
        let alive = alive.clone();
        let timer = timer.clone();
        effect(move || {
            let is_pending = pending.with(Option::is_some);
            let prev = timer.borrow_mut().take();
            if let Some(handle) = prev {
                handle.cancel();
            }
            if is_pending {
                let alive = alive.clone();
                let prim = prim.clone();
                let sync = sync.clone();
                let timer_done = timer.clone();
                let handle = set_timeout(PENDING_ANNOUNCE_DELAY, move || {
                    *timer_done.borrow_mut() = None;
                    if !alive.get() {
                        return;
                    }
                    sync();
                    if let Some(msg) = prim.borrow().announcement() {
                        announce_for_accessibility(msg);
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

fn default_item_row(entry: &CommandEntry) -> AnyElement {
    let mut row = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(entry.label.clone())
                .text_sm()
                .text_color(tokens::foreground),
        );
    if let Some(label) = entry.shortcut_label.clone() {
        row = row.child(keycap().chord(label));
    }
    row.into_element()
}

/// A searchable command list built over `nsh_base::command` with the app's styling and `ui-sdk`
/// props and events.
#[component]
pub fn Command(props: CommandProps, cx: Scope<CommandEvent>) -> impl IntoElement {
    let version = signal(0_u64);
    let prim: Prim = Rc::new(RefCell::new(CommandPrimitive::new(
        None,
        None,
        Rc::from(
            props
                .default_query
                .get_untracked()
                .unwrap_or_default()
                .as_str(),
        ),
    )));
    // Props are the controlled values; the primitive holds the rest.
    let sync: Rc<dyn Fn()> = {
        let prim = prim.clone();
        Rc::new(move || {
            prim.borrow_mut().sync(
                props.value.get_untracked().as_ref().map(key_of),
                props.query.get_untracked().map(|q| Rc::from(q.as_str())),
                props.pending.get_untracked().as_ref().map(key_of),
                Rc::from(props.pending_announcement.get_untracked().as_str()),
            );
        })
    };
    announce_pending(props.pending, prim.clone(), sync.clone());

    let active_query = {
        let prim = prim.clone();
        let sync = sync.clone();
        computed(move || {
            version.get();
            props.query.get();
            sync();
            SharedString::from(prim.borrow().query().to_string())
        })
    };

    let visible_items = computed(move || {
        let q = active_query.get();
        let use_empty = q.trim().is_empty() && !props.empty_items.with(Vec::is_empty);
        let source = if use_empty {
            props.empty_items.get()
        } else {
            props.items.get()
        };
        if props.searchable.get() {
            filter_items(&source, &q, props.filter.get())
        } else {
            source
        }
    });

    let base = component_ref::<nsh_base::Command>();
    effect(move || {
        if let Some(target) = props.value.get()
            && let Some(api) = base.api::<nsh_base::CommandApi>()
        {
            api.highlight(target.to_string());
        }
    });

    let custom_item = props.render_item;
    let custom_group = props.render_group;

    base_command()
        .component_ref(&base)
        .items(move || visible_items.get())
        .query(move || Some(active_query.get()))
        .searchable(move || props.searchable.get())
        // `visible_items` handles Fuzzy / Contains / StartsWith / None / empty_items.
        .filterable(false)
        .auto_focus(move || props.auto_focus.get())
        .loading(move || props.status.get() == CommandStatus::Loading)
        .separator(move || props.separator.get())
        .placeholder(move || props.placeholder.get())
        .accessibility_label(move || props.accessibility_label.get())
        // The base element's field has no colours of its own; without these the placeholder is
        // the window's, which is invisible on the app's dark surface.
        .search_style(|s| s.text_color(tokens::foreground()))
        // The field's own surface: without it the query line is the dialog's background and the
        // placeholder reads as empty space.
        .search_bar_style(|s: StyleRefinement| {
            s.px_3()
                .py_2()
                .mb_2()
                .rounded(tokens::radius())
                .border_1()
                .border_color(tokens::border())
                .bg(tokens::card())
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
        .separator_style(|s: StyleRefinement| s.h(px(1.0)).my_1().bg(tokens::border()))
        .header(props.header.place(|e| e))
        .footer(props.footer.place(|e| e))
        .empty(dynamic(move || match props.empty.get() {
            Some(slot) => slot.element().into_element(),
            None => view()
                .child(
                    text("No matching command")
                        .text_sm()
                        .text_color(tokens::muted_foreground),
                )
                .into_element(),
        }))
        .render_item(move |entry: &CommandEntry| {
            if let Some(render) = custom_item.get() {
                render
                    .render(format!("item:{}", entry.id), entry.clone())
                    .into_element()
            } else {
                default_item_row(entry)
            }
        })
        .render_group(move |group: &CommandGroup| {
            if let Some(render) = custom_group.get() {
                render
                    .render(format!("group:{}", group.heading), group.clone())
                    .into_element()
            } else {
                text(group.heading.clone())
                    .text_xs()
                    .text_color(tokens::muted_foreground)
                    .into_element()
            }
        })
        .on_select({
            let prim = prim.clone();
            let sync = sync.clone();
            move |id: &SharedString| {
                sync();
                if prim.borrow().can_run(&key_of(id)) {
                    cx.emit(CommandEvent::Action(CommandAction { value: id.clone() }));
                }
            }
        })
        .on_highlight_change({
            let prim = prim.clone();
            let sync = sync.clone();
            move |highlighted: &Option<SharedString>| {
                sync();
                // Skipping repeats relies on nsh_base reporting every highlight move.
                let change = prim
                    .borrow_mut()
                    .highlight(highlighted.as_ref().map(key_of));
                if change.is_some() {
                    cx.emit(CommandEvent::ValueChange(CommandValueChange {
                        value: highlighted.clone(),
                    }));
                }
            }
        })
        .on_query_change(move |query: &SharedString| {
            sync();
            let change = prim.borrow_mut().type_query(Rc::from(query.as_str()));
            version.update(|v| *v += 1);
            if change.is_some() {
                cx.emit(CommandEvent::QueryChange(CommandQueryChange {
                    query: query.clone(),
                }));
            }
        })
        .on_cancel(move || cx.emit(CommandEvent::Cancel))
        .flex_1()
}
