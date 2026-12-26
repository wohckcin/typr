//! The card info drawer: tags, the card's options, its links and its review history. It holds no
//! card; what it shows is passed in, and every change leaves as an [`EditorEvent`].

use nsh_core::prelude::*;
use typr_core::model::Id;

use super::events::EditorEvent;
use crate::pages::history::{Record, compact_history};
use crate::ui::{
    button::{Variant, action, icon_button},
    dialog::{cancel_keycap, confirm_body, dialog_flush_dismissed, dialog_footer},
    icons::Lucide,
    input::{InputSubmit, InputValueChange, input},
    select::{SelectItem, select},
    separator::separator,
    size::Size,
    status::badge,
    switch::switch,
    tokens,
    typography::TypographyExt,
};

/// A card another card links to, or is linked from.
#[derive(Clone, PartialEq, Debug, Default, JsObject)]
pub struct CardRef {
    pub id: Id,
    pub name: String,
}

/// What the drawer shows about the open card.
#[derive(Clone, PartialEq, Debug, Default, JsObject)]
pub struct Inspector {
    pub tags: Vec<String>,
    pub pinned: bool,
    /// The card's own reverse choice; none follows the deck.
    pub reverse: Option<bool>,
    pub references: Vec<CardRef>,
    pub backlinks: Vec<CardRef>,
    /// Oldest first, as the store lists them.
    pub history: Vec<Record>,
}

/// The drawer: nothing until \`open\` is set and the card is known. \`resetting\` is the reset
/// question's own state, held by the editor so its Escape can answer it; \`on_cancel\` runs when
/// that question is dismissed.
pub(super) fn drawer(
    open: Prop<bool>,
    inspector: Prop<Option<Inspector>>,
    resetting: Signal<bool>,
    on_cancel: impl Fn() + Clone + 'static,
    on_open: impl Fn(Id) + Clone + 'static,
    cx: Scope<EditorEvent>,
) -> impl IntoElement {
    dynamic(move || match (open.get(), inspector.get()) {
        (true, Some(card)) => {
            panel(card, resetting, on_cancel.clone(), on_open.clone(), cx).into_element()
        }
        _ => view().into_element(),
    })
}

fn heading(label: &'static str) -> impl IntoElement {
    text(label)
        .role_subsection_title()
        .text_color(tokens::foreground)
}

fn caption(label: &'static str) -> impl IntoElement {
    text(label)
        .role_eyebrow()
        .text_color(tokens::muted_foreground)
}

fn panel(
    card: Inspector,
    resetting: Signal<bool>,
    on_cancel: impl Fn() + Clone + 'static,
    on_open: impl Fn(Id) + Clone + 'static,
    cx: Scope<EditorEvent>,
) -> impl IntoElement {
    let Inspector {
        tags,
        pinned,
        reverse,
        references,
        backlinks,
        history,
    } = card;
    let mut keys: Vec<String> = Vec::new();
    for record in &history {
        if !keys.iter().any(|key| key.as_str() == record.key.as_ref()) {
            keys.push(record.key.to_string());
        }
    }
    let has_history = !history.is_empty();
    scroll().w(tokens::inspector_width()).flex_shrink_0().child(
        view()
            .test_id("inspector")
            .gap_3()
            .p_4()
            .child(heading("Tags"))
            .child(tag_editor(tags, cx))
            .child(separator())
            .child(heading("Card options"))
            .child(
                switch()
                    .label("Pin to top")
                    .checked(pinned)
                    .on_change(move |on: &bool| cx.emit(EditorEvent::SetPinned(*on))),
            )
            .child(reverse_select(reverse, cx))
            .child(separator())
            .child(heading("Links"))
            .child(links("References", references, on_open.clone()))
            .child(links("Backlinks", backlinks, on_open))
            .child(separator())
            .child(heading("Review history"))
            .child(compact_history(history))
            .child(view().flex_row().child(dynamic(move || {
                if !has_history {
                    return view().into_element();
                }
                action(Variant::Ghost, "Reset history…", move || {
                    resetting.set(true)
                })
                .into_element()
            })))
            .child(reset_question(resetting, keys, on_cancel, cx)),
    )
}

/// The card's tags as removable chips, then a field that adds one on Return.
fn tag_editor(tags: Vec<String>, cx: Scope<EditorEvent>) -> impl IntoElement {
    let typed = signal(SharedString::default());
    let mut chips = view().flex_row().flex_wrap().items_center().gap_1();
    for tag in &tags {
        let rest: Vec<String> = tags.iter().filter(|other| *other != tag).cloned().collect();
        chips = chips.child(
            view()
                .flex_row()
                .items_center()
                .child(badge().label(tag.clone()))
                .child(
                    icon_button()
                        .icon(Lucide::X)
                        .accessible(format!("Remove {tag}"))
                        .variant(Variant::Ghost)
                        .on_press(move || cx.emit(EditorEvent::SetTags(rest.clone()))),
                ),
        );
    }
    view().gap_2().child(chips).child(
        input()
            .size(Size::Sm)
            .placeholder("Add tag")
            .accessibility_label("Add tag")
            .value(move || Some(typed.get()))
            .on_value_change(move |change: &InputValueChange| typed.set(change.value.clone()))
            .on_submit(move |submit: &InputSubmit| {
                let tag = submit.value.trim().to_owned();
                typed.set(SharedString::default());
                if !tag.is_empty() && !tags.contains(&tag) {
                    let mut next = tags.clone();
                    next.push(tag);
                    cx.emit(EditorEvent::SetTags(next));
                }
            }),
    )
}

/// The three-way reverse choice: follow the deck, or force it on or off.
fn reverse_select(reverse: Option<bool>, cx: Scope<EditorEvent>) -> impl IntoElement {
    let value = match reverse {
        None => "inherit",
        Some(true) => "on",
        Some(false) => "off",
    };
    view().gap_1().child(caption("Reverse")).child(
        select()
            .size(Size::Sm)
            .items(vec![
                SelectItem::new("inherit", "Inherit deck"),
                SelectItem::new("on", "On"),
                SelectItem::new("off", "Off"),
            ])
            .value(move || Some(SharedString::from(value)))
            .accessibility_label("Reverse")
            .on_change(move |chosen: &Option<SharedString>| {
                let reverse = match chosen.as_deref() {
                    Some("on") => Some(true),
                    Some("off") => Some(false),
                    _ => None,
                };
                cx.emit(EditorEvent::SetReverse(reverse));
            }),
    )
}

/// One group of linked cards, each a button that opens it.
fn links(
    label: &'static str,
    cards: Vec<CardRef>,
    on_open: impl Fn(Id) + Clone + 'static,
) -> impl IntoElement {
    let mut column = view().gap_1().child(caption(label));
    if cards.is_empty() {
        column = column.child(
            text("None")
                .role_meta()
                .text_color(tokens::muted_foreground),
        );
    }
    for card in cards {
        let id = card.id;
        let on_open = on_open.clone();
        column = column.child(view().flex_row().child(action(
            Variant::Ghost,
            card.name,
            move || on_open(id),
        )));
    }
    column
}

/// The question before the history goes: Phase 4's copy, and one reset per prompt key.
fn reset_question(
    open: Signal<bool>,
    keys: Vec<String>,
    on_cancel: impl Fn() + Clone + 'static,
    cx: Scope<EditorEvent>,
) -> impl IntoElement {
    dialog_flush_dismissed(open, on_cancel, move || {
        let keys = keys.clone();
        view()
            .child(confirm_body(
                text("Reset this card's history?")
                    .role_subsection_title()
                    .text_color(tokens::foreground),
            ))
            .child(dialog_footer(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(action(Variant::Default, "Cancel", move || open.set(false)))
                            .child(cancel_keycap()),
                    )
                    .child(action(Variant::Danger, "Reset", move || {
                        open.set(false);
                        cx.emit(EditorEvent::ResetHistory(keys.clone()));
                    })),
            ))
    })
}
