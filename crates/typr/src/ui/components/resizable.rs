//! A sidebar beside the main area, split by a draggable edge: `nsh_base`'s resizable group with the
//! sidebar's hairline as the handle.

use nsh_base::{h_resizable, resizable_panel};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::ui::{motion, tokens};

/// The sidebar's hairline, washed to the primary color (`tokens::selection`) under the pointer and
/// while dragged.
fn handle_line(line: StyleRefinement) -> StyleRefinement {
    let line = line
        .bg(tokens::sidebar_border)
        .group_hover(|s| s.bg(|| tokens::selection().opacity(0.2)))
        .group_active(|s| s.bg(|| tokens::selection().opacity(0.2)));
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
    h_resizable()
        .handle_accessibility_label(Some("Resize sidebar".into()))
        .handle_style(handle_line)
        .child(
            resizable_panel()
                .size(move || Some(width.get()))
                .size_range(tokens::sidebar_min_width()..tokens::sidebar_max_width())
                .fixed(true)
                .visible(move || open.get())
                .on_resize(move |size: &Points| width.set(*size))
                .child(side),
        )
        .child(resizable_panel().child(main))
}
