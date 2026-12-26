//! The workspace's header: the path to the scope, its title (a deck's can be renamed in place), and
//! the toolbar of review, new card, view switch, search and the deck's menu.
//!
//! The header holds no data of its own. It reads the snapshot, says what the person asked as a
//! [`HeaderAction`], and leaves the doing to its owner, so the shell writes through the store the
//! same way the sidebar does.

use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use typr_core::library::deck_contents;
use typr_core::model::{Id, Snapshot, ViewMode};
use typr_core::session::Queue;

use crate::components::filter_popover::filter_popover;
use crate::components::sidebar::search_chord;
use crate::scope::counts::review_counts;
use crate::scope::filter::{Filter, offers_new_card};
use crate::scope::key::{deck_of_key, view_of_key};
use crate::scope::{Crumb, crumbs, title_of};
use crate::ui::{
    button::{ButtonState, Variant, button, crumb_button, icon_button},
    icons::{self, IconSize},
    input::{Input, InputSubmit, InputValueChange, input},
    menu::{Entry, menu_of},
    rows::inline_heading_button,
    size::Size,
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
    tooltip::tooltip,
    typography::TypographyExt,
};

/// What the header asks of its owner.
#[derive(Clone, Debug)]
pub enum HeaderAction {
    /// Show the scope under this sidebar key.
    Navigate(SharedString),
    /// Rename a deck. The name is trimmed and may be empty or taken: the owner refuses those.
    Rename { id: Id, name: String },
    /// Study the due or new cards of the scope.
    Review(Queue),
    /// Cram the cards the filter selects.
    Cram,
    /// Start a card in the scope.
    NewCard,
    /// Read the scope in this layout.
    SetView(ViewMode),
    /// Start naming a deck under this one.
    NewSubDeck(Id),
    /// Set whether a deck's cards are asked in reverse; `None` inherits.
    SetReverse { id: Id, reverse: Option<bool> },
    /// Save a deck's cards to a file.
    Export { id: Id, markdown: bool },
    /// Archive a deck.
    Archive(Id),
    /// Delete an empty deck.
    Delete(Id),
}

/// What the deck menu needs: the deck, how it reverses, and what stops its deletion.
type DeckFacts = Option<(Id, Option<bool>, Option<String>)>;

/// The header over the scope `key` names. `on_save` hears the name of a view to save from `filter`.
/// `editing` says whether the title is being renamed; the
/// owner clears it when the scope changes.
#[allow(clippy::too_many_arguments)]
pub fn deck_header(
    snapshot: Signal<Snapshot>,
    now: Memo<i64>,
    new_available: Signal<Option<usize>>,
    key: Memo<Option<SharedString>>,
    filter: Signal<Filter>,
    layout: Memo<ViewMode>,
    closed: Memo<bool>,
    search: ComponentRef<Input>,
    editing: Signal<bool>,
    on_save: impl Fn(String) + Clone + 'static,
    on_action: impl Fn(HeaderAction) + Clone + 'static,
) -> impl IntoElement {
    let path = computed(move || snapshot.with(|s| key.with(|k| crumbs(s, k.as_deref()))));
    let title = computed(move || snapshot.with(|s| key.with(|k| title_of(s, k.as_deref()))));
    let deck = computed(move || {
        let id = key.with(|k| k.as_deref().and_then(deck_of_key))?;
        snapshot.with(|s| s.decks.iter().any(|d| d.id == id).then_some(id))
    });
    let deck_gone = computed(move || {
        let id = key.with(|k| k.as_deref().and_then(view_of_key));
        snapshot.with(|s| {
            let view = s.views.iter().find(|v| Some(v.id) == id);
            view.is_some_and(|v| v.scope_missing(s))
        })
    });
    let facts = computed(move || -> DeckFacts {
        let id = deck.get()?;
        snapshot.with(|s| {
            let reverse = s.decks.iter().find(|d| d.id == id)?.reverse;
            Some((id, reverse, deck_contents(s, id).blocker_reason()))
        })
    });
    // One primary action: due cards first, then new ones, then a cram of whatever is there.
    let counts = computed(move || {
        let (now, allowance) = (now.get(), new_available.get());
        snapshot.with(|s| key.with(|k| review_counts(s, k.as_deref(), now, allowance)))
    });
    let new_card_offered =
        computed(move || key.with(|k| filter.with(|f| offers_new_card(k.as_deref(), &f.query))));
    let draft = signal(SharedString::default());

    let breadcrumbs = {
        let on_action = on_action.clone();
        dynamic(move || {
            let list: Vec<Crumb> = path.get();
            let last = list.len().saturating_sub(1);
            let mut row = view().flex_row().items_center().gap_1();
            for (at, crumb) in list.into_iter().enumerate() {
                if at > 0 {
                    row = row.child(
                        icons::icon(Lucide::ChevronRight, IconSize::Sm)
                            .text_color(tokens::muted_foreground),
                    );
                }
                let is_home = crumb.key.as_ref() == "home";
                if at == last {
                    row = row.child(if is_home {
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .text_color(tokens::muted_foreground)
                            .child(
                                icons::icon(Lucide::House, IconSize::Sm)
                                    .flex_shrink_0()
                                    .test_id("crumb-icon:Home"),
                            )
                            .child(text(crumb.label).role_body())
                            .into_element()
                    } else {
                        text(crumb.label)
                            .role_body()
                            .text_color(tokens::muted_foreground)
                            .into_element()
                    });
                    continue;
                }
                let on_action = on_action.clone();
                let target = crumb.key.clone();
                row = row.child(crumb_button(
                    is_home.then_some(Lucide::House),
                    crumb.label,
                    move || on_action(HeaderAction::Navigate(target.clone())),
                ));
            }
            row.into_element()
        })
    };

    let heading = {
        let on_action = on_action.clone();
        dynamic(move || {
            let big = |label: String| text(label).role_page_title().text_color(tokens::foreground);
            let Some(id) = deck.get() else {
                return big(title.get()).into_element();
            };
            // Not read while editing: a snapshot refresh must keep the field and its text.
            if editing.get() {
                let (submit, leave) = (on_action.clone(), on_action.clone());
                let commit = move |on_action: &dyn Fn(HeaderAction), value: &str| {
                    if !editing.get_untracked() {
                        return;
                    }
                    editing.set(false);
                    let name = value.trim().to_owned();
                    let current = snapshot.with_untracked(|s| {
                        s.decks.iter().find(|d| d.id == id).map(|d| d.name.clone())
                    });
                    if current.as_deref() != Some(name.as_str()) {
                        on_action(HeaderAction::Rename { id, name });
                    }
                };
                let blurred = commit;
                return input()
                    .size(Size::Lg)
                    .auto_focus(true)
                    .accessibility_label("Deck title")
                    .value(move || Some(draft.get()))
                    .on_value_change(move |ev: &InputValueChange| draft.set(ev.value.clone()))
                    .on_submit(move |ev: &InputSubmit| commit(&submit, ev.value.as_str()))
                    .on_blur(move || blurred(&leave, draft.get_untracked().as_str()))
                    .into_element();
            }
            let name = title.get();
            let current = name.clone();
            inline_heading_button(format!("Rename {name}"), name, move || {
                draft.set(current.clone().into());
                editing.set(true);
            })
            .into_element()
        })
    };

    let primary = {
        let on_action = on_action.clone();
        dynamic(move || {
            let (due, new) = counts.get();
            let on_action = on_action.clone();
            let (label, action) = if due > 0 {
                (
                    format!("Review due {due}"),
                    HeaderAction::Review(Queue::Due),
                )
            } else if new > 0 {
                (
                    format!("Review new {new}"),
                    HeaderAction::Review(Queue::New),
                )
            } else {
                ("Cram".to_owned(), HeaderAction::Cram)
            };
            // The study filters queue cards a spec cannot name, so they have no cram.
            let inbox = key.with(|k| k.as_deref().is_some_and(|k| k.starts_with("inbox")));
            let off = inbox && matches!(action, HeaderAction::Cram);
            button()
                .variant(Variant::Inverted)
                .accessible(Some(SharedString::from(label.clone())))
                .disabled(off)
                .on_press(move || on_action(action.clone()))
                .render(move |state: &ButtonState| {
                    Size::Md
                        .text(label.clone())
                        .font_weight(FontWeight::MEDIUM)
                        .role_numeric()
                        .text_color(if state.disabled || state.pending {
                            tokens::disabled_foreground()
                        } else {
                            tokens::inverted_foreground()
                        })
                })
                .into_element()
        })
    };

    let new_card = {
        let on_action = on_action.clone();
        dynamic(move || {
            if !new_card_offered.get() {
                return view().into_element();
            }
            let on_action = on_action.clone();
            button()
                .variant(Variant::Default)
                .label("New card")
                .on_press(move || on_action(HeaderAction::NewCard))
                .into_element()
        })
    };

    let switcher = {
        let mut group = toggle_group();
        for mode in ViewMode::ALL {
            let on_action = on_action.clone();
            group = group.child(
                toggle()
                    .variant(ToggleVariant::Segment)
                    .size(Size::Sm)
                    .icon(Some(SharedString::from(icon_of(mode))))
                    .accessibility_label(Some(SharedString::from(mode.label())))
                    .pressed(move || layout.get() == mode)
                    .on_change(move |_: &bool| on_action(HeaderAction::SetView(mode)))
                    .tooltip(tooltip().label(mode.label())),
            );
        }
        group
    };

    let search_keycap = {
        let chord = search_chord();
        (!chord.is_empty()).then(|| SharedString::from(chord))
    };
    // It takes the toolbar's spare width, so Filter & Sort and the menu stay on the row.
    let search_field = input()
        .component_ref(&search)
        .pill(true)
        .flex_1()
        .min_w(tokens::search_min_width())
        .placeholder("Search cards")
        .trailing_keycap(search_keycap)
        .value(move || Some(SharedString::from(filter.with(|f| f.query.clone()))))
        .on_value_change(move |ev: &InputValueChange| {
            filter.update(|f| f.query = ev.value.to_string())
        });

    let deck_menu = dynamic(move || {
        let Some((id, reverse, blocker)) = facts.get() else {
            return view().into_element();
        };
        let off = closed.get();
        let send = |action: HeaderAction| -> Box<dyn Fn()> {
            let on_action = on_action.clone();
            Box::new(move || on_action(action.clone()))
        };
        let delete = match &blocker {
            Some(reason) => format!("Delete deck (has {reason})"),
            None => "Delete deck".to_owned(),
        };
        let mut entries =
            vec![Entry::new("New sub-deck", send(HeaderAction::NewSubDeck(id))).disabled(off)];
        for (label, choice) in [
            ("Reverse cards: On", Some(true)),
            ("Reverse cards: Off", Some(false)),
            ("Reverse cards: Inherit", None),
        ] {
            entries.push(
                Entry::new(
                    label,
                    send(HeaderAction::SetReverse {
                        id,
                        reverse: choice,
                    }),
                )
                .checked(reverse == choice)
                .disabled(off),
            );
        }
        entries.extend([
            Entry::new(
                "Export CSV…",
                send(HeaderAction::Export {
                    id,
                    markdown: false,
                }),
            )
            .disabled(off),
            Entry::new(
                "Export Markdown…",
                send(HeaderAction::Export { id, markdown: true }),
            )
            .disabled(off),
            Entry::new("Archive deck", send(HeaderAction::Archive(id))).disabled(off),
            Entry::new(delete, send(HeaderAction::Delete(id))).disabled(off || blocker.is_some()),
        ]);
        menu_of(
            icon_button()
                .icon(Lucide::Ellipsis)
                .accessible("Deck menu")
                .variant(Variant::Default)
                .tooltip(tooltip().label("Deck menu"))
                .on_press(|| {}),
            entries,
        )
        .into_element()
    });

    view()
        .gap_3()
        .child(
            view()
                .gap_1()
                .child(breadcrumbs)
                .child(heading)
                .child(dynamic(move || {
                    deck_gone.get().then(|| {
                        text("This view's deck was deleted, so it shows every card.")
                            .role_body_pretty()
                            .text_color(tokens::muted_foreground)
                    })
                })),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(primary)
                .child(new_card)
                .child(switcher)
                .child(search_field)
                .child(filter_popover(snapshot, key, filter, on_save))
                .child(deck_menu),
        )
}

/// The glyph of each layout in the switcher.
fn icon_of(mode: ViewMode) -> nsh_icon_lucide::Icon {
    match mode {
        ViewMode::Grid => Lucide::LayoutGrid,
        ViewMode::Notebook => Lucide::NotebookText,
        ViewMode::Table => Lucide::Table,
    }
}
