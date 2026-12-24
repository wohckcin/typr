//! The Filter & Sort popover: what narrows and orders the workspace's cards, and saving that as a
//! view. It edits the `Filter` it is given and asks its owner to save; it writes to no store.

use nsh_core::prelude::*;
use typr_core::model::{CardMode, Snapshot, Sort, SortDir};

use crate::scope::filter::Filter;
use nsh_icon_lucide::Lucide;

use crate::ui::{
    button::{Variant, icon_button},
    input::{InputSubmit, InputValueChange, input},
    menu::{Mark, changed_dot, menu_row, menu_rule, menu_width},
    popover::popover_menu,
    size::Size,
    tooltip::tooltip,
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

    // Icon-only, as Rex's Filter button; a dot at its corner says the filter is not the scope's
    // default.
    let trigger = icon_button()
        .icon(Lucide::ListFilter)
        .accessible("Filter & Sort")
        .variant(Variant::Default)
        .tooltip(tooltip().label("Filter & sort"))
        .on_press(|| {});
    let dot = changed_dot(move || changed.get());

    let sorts = Sort::ALL.map(|sort| {
        menu_row(sort_icon(sort), sort.label(), Mark::Check)
            .selected(move || filter.with(|f| f.sort) == sort)
            .on_press(move || {
                filter.update(|f| {
                    f.sort = sort;
                    f.dir = sort.natural();
                })
            })
    });
    let dirs = [
        (SortDir::Ascending, Lucide::ArrowUp, "Ascending"),
        (SortDir::Descending, Lucide::ArrowDown, "Descending"),
    ]
    .map(|(dir, glyph, label)| {
        menu_row(glyph, label, Mark::Check)
            .selected(move || filter.with(|f| f.dir) == dir)
            .on_press(move || filter.update(|f| f.dir = dir))
    });
    let modes = [
        (CardMode::Active, Lucide::Layers, "Active"),
        (CardMode::Archived, Lucide::Archive, "Archived"),
    ]
    .map(|(mode, glyph, label)| {
        menu_row(glyph, label, Mark::Check)
            .selected(move || filter.with(|f| f.mode) == mode)
            .on_press(move || filter.update(|f| f.mode = mode))
    });
    let pinned = menu_row(Lucide::Pin, "Pinned only", Mark::Box)
        .selected(move || filter.with(|f| f.pinned_only))
        .on_press(move || filter.update(|f| f.pinned_only = !f.pinned_only));

    let tags = dynamic(move || {
        let roots: Vec<String> =
            snapshot.with(|s| s.tag_tree().into_iter().map(|branch| branch.path).collect());
        if roots.is_empty() {
            return view().into_element();
        }
        let mut list = view().child(menu_rule());
        for path in roots {
            let on = path.clone();
            let flip = path.clone();
            list = list.child(
                menu_row(Lucide::Tag, path, Mark::Box)
                    .selected(move || filter.with(|f| f.tags.contains(&on)))
                    .on_press(move || {
                        filter.update(|f| match f.tags.iter().position(|t| *t == flip) {
                            Some(at) => {
                                f.tags.remove(at);
                            }
                            None => f.tags.push(flip.clone()),
                        })
                    }),
            );
        }
        list.into_element()
    });

    let save = dynamic(move || {
        if !naming.get() {
            return menu_row(Lucide::BookmarkPlus, "Save as view…", Mark::None)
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

    let reset = menu_row(Lucide::RotateCcw, "Reset filter", Mark::None)
        .disabled(move || !changed.get())
        .on_press(move || {
            filter.set(
                snapshot
                    .with_untracked(|s| key.with_untracked(|k| Filter::for_scope(s, k.as_deref()))),
            )
        });

    view()
        .relative()
        .child(popover_menu(
            trigger,
            view()
                .w(menu_width())
                .children(sorts)
                .child(menu_rule())
                .children(dirs)
                .child(menu_rule())
                .children(modes)
                .child(pinned)
                .child(tags)
                .child(menu_rule())
                .child(save)
                .child(reset),
        ))
        .child(dot)
}

/// The glyph of each order.
fn sort_icon(sort: Sort) -> nsh_icon_lucide::Icon {
    match sort {
        Sort::Position => Lucide::ListOrdered,
        Sort::LastEdited => Lucide::Pencil,
        Sort::Created => Lucide::CalendarPlus,
        Sort::FirstSide => Lucide::CaseSensitive,
        Sort::DueDate => Lucide::CalendarClock,
        Sort::Reviews => Lucide::Repeat,
    }
}
