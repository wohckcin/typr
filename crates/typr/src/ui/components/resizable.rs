//! A sidebar beside the main area, split by a draggable edge: `nsh_base`'s resizable group with the
//! sidebar's hairline as the handle.

use nsh_base::{h_resizable, resizable_panel};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::ui::{motion, tokens};

/// The sidebar's hairline: transparent at rest so the `8pt` chrome gutter separates sidebar and
/// inset pane cleanly, lighting up with the focus ring color under the pointer and while dragged.
fn sidebar_handle_line(line: StyleRefinement) -> StyleRefinement {
    let line = line
        .bg(AdaptiveColor::TRANSPARENT)
        .group_hover(|s| s.bg(|| tokens::ring().opacity(0.35)))
        .group_active(|s| s.bg(|| tokens::ring().opacity(0.55)));
    if reduce_motion() {
        line
    } else {
        line.transition_colors().duration(motion::INSTANT)
    }
}

/// The editor split's hairline: a quiet `border` seam at rest so source and preview separate
/// cleanly, lighting up with the focus ring color under the pointer and while dragged.
fn editor_handle_line(line: StyleRefinement) -> StyleRefinement {
    let line = line
        .bg(tokens::border)
        .group_hover(|s| s.bg(|| tokens::ring().opacity(0.35)))
        .group_active(|s| s.bg(|| tokens::ring().opacity(0.55)));
    if reduce_motion() {
        line
    } else {
        line.transition_colors().duration(motion::INSTANT)
    }
}

/// `side` and `main` in a row. The side panel is `width` wide (written back when a drag ends),
/// kept within the sidebar's range, and absent with its handle while `open` is false.
pub fn sidebar_split(
    open: Signal<bool>,
    width: Signal<Points>,
    side: impl IntoElement + 'static,
    main: impl IntoElement + 'static,
) -> impl IntoElement {
    split(
        "Resize sidebar",
        open,
        width,
        tokens::sidebar_min_width()..tokens::sidebar_max_width(),
        sidebar_handle_line,
        side,
        main,
    )
}

/// The card editor's source beside its preview, split by a draggable edge anywhere that leaves
/// both a usable width.
pub fn editor_split(
    width: Signal<Points>,
    side: impl IntoElement + 'static,
    main: impl IntoElement + 'static,
) -> impl IntoElement {
    split(
        "Resize source",
        signal(true),
        width,
        tokens::editor_split_min_width()..tokens::editor_split_max_width(),
        editor_handle_line,
        side,
        main,
    )
}

fn split(
    label: &'static str,
    open: Signal<bool>,
    width: Signal<Points>,
    range: std::ops::Range<Points>,
    handle: fn(StyleRefinement) -> StyleRefinement,
    side: impl IntoElement + 'static,
    main: impl IntoElement + 'static,
) -> impl IntoElement {
    h_resizable()
        .handle_accessibility_label(Some(label.into()))
        .handle_style(handle)
        .child(
            resizable_panel()
                .size(move || Some(width.get()))
                .size_range(range.clone())
                .fixed(true)
                .visible(move || open.get())
                .on_resize(move |size: &Points| width.set(*size))
                .child(side),
        )
        .child(resizable_panel().child(main))
}
