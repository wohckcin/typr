//! The Filter & Sort popover: what narrows and orders the workspace's cards, and saving that as a
//! view. It edits the `Filter` it is given and asks its owner to save; it writes to no store.

use nsh_core::prelude::*;
use typr_core::model::{CardMode, Snapshot, Sort, SortDir};

use crate::pages::library::Filter;
use crate::ui::{
    button::{Variant, button},
    input::{InputSubmit, InputValueChange, input},
    popover::popover_start,
    select::{SelectItem, select},
    size::Size,
    switch::switch,
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
};

/// A `Filter & Sort` button that opens the controls over `filter`. `key` is the scope on screen:
/// what Reset returns to, and what the dot compares against. `on_save` hears the name of a view to
/// save from the current filter.
pub fn filter_popover(
    snapshot: Signal<Snapshot>,
    key: Memo<Option<SharedString>>,
    filter: Signal<Filter>,
    on_save: impl Fn(String) + Clone + 'static,
) -> impl IntoElement {
    let changed = computed(move || {
        snapshot.with(|s| key.with(|k| filter.with(|f| !f.is_default_for(s, k.as_deref()))))
    });
    let naming = signal(false);
    let draft = signal(SharedString::default());

    // A dot after the label says the filter is not the scope's default; the name stays the same.
    let trigger = button()
        .variant(Variant::Ghost)
        .accessible("Filter & Sort")
        .label(move || {
            if changed.get() {
                "Filter & Sort •"
            } else {
                "Filter & Sort"
            }
        })
        .on_press(|| {});

    let heading = |label: &'static str| text(label).text_sm().text_color(tokens::muted_foreground);

    let sort = select()
        .items(
            Sort::ALL
                .into_iter()
                .map(|sort| SelectItem::new(sort.as_str(), sort.label()))
                .collect::<Vec<_>>(),
        )
        .value(move || Some(SharedString::from(filter.with(|f| f.sort.as_str()))))
        .accessibility_label("Sort by")
        .on_change(move |value: &Option<SharedString>| {
            if let Some(sort) = value.as_deref().and_then(Sort::parse) {
                filter.update(|f| {
                    f.sort = sort;
                    f.dir = sort.natural();
                });
            }
        });

    let direction = toggle()
        .label(move || match filter.with(|f| f.dir) {
            SortDir::Ascending => "Ascending",
            SortDir::Descending => "Descending",
        })
        .pressed(move || filter.with(|f| f.dir) == SortDir::Descending)
        .on_change(move |_: &bool| filter.update(|f| f.dir = f.dir.flipped()));

    let mut modes = toggle_group();
    for (mode, label) in [
        (CardMode::Active, "Active"),
        (CardMode::Archived, "Archived"),
    ] {
        modes = modes.child(
            toggle()
                .variant(ToggleVariant::Segment)
                .label(label)
                .pressed(move || filter.with(|f| f.mode) == mode)
                .on_change(move |_: &bool| filter.update(|f| f.mode = mode)),
        );
    }

    let pinned = switch()
        .label("Pinned only")
        .checked(move || filter.with(|f| f.pinned_only))
        .on_change(move |on: &bool| filter.update(|f| f.pinned_only = *on));

    let tags = dynamic(move || {
        let roots: Vec<String> =
            snapshot.with(|s| s.tag_tree().into_iter().map(|branch| branch.path).collect());
        let mut row = view().flex_row().flex_wrap().gap_1();
        for path in roots {
            let on = path.clone();
            let flip = path.clone();
            row = row.child(
                toggle()
                    .label(path)
                    .pressed(move || filter.with(|f| f.tags.contains(&on)))
                    .on_change(move |_: &bool| {
                        filter.update(|f| match f.tags.iter().position(|t| *t == flip) {
                            Some(at) => {
                                f.tags.remove(at);
                            }
                            None => f.tags.push(flip.clone()),
                        })
                    }),
            );
        }
        row.into_element()
    });

    let save = dynamic(move || {
        if !naming.get() {
            return button()
                .variant(Variant::Ghost)
                .label("Save as view…")
                .on_press(move || naming.set(true))
                .into_element();
        }
        let on_save = on_save.clone();
        input()
            .size(Size::Sm)
            .auto_focus(true)
            .placeholder("View name")
            .accessibility_label("View name")
            .value(move || Some(draft.get()))
            .on_value_change(move |ev: &InputValueChange| draft.set(ev.value.clone()))
            .on_submit(move |ev: &InputSubmit| {
                let name = ev.value.trim().to_owned();
                if name.is_empty() {
                    return;
                }
                naming.set(false);
                draft.set(SharedString::default());
                on_save(name);
            })
            .into_element()
    });

    let reset = button()
        .variant(Variant::Ghost)
        .label("Reset filter")
        .disabled(move || !changed.get())
        .on_press(move || {
            filter.set(
                snapshot
                    .with_untracked(|s| key.with_untracked(|k| Filter::for_scope(s, k.as_deref()))),
            )
        });

    popover_start(
        trigger,
        view()
            .gap_3()
            .child(heading("Sort"))
            .child(sort)
            .child(direction)
            .child(heading("Show"))
            .child(modes)
            .child(pinned)
            .child(heading("Tags"))
            .child(tags)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(save)
                    .child(reset),
            ),
    )
}
