//! Controls shown beside their trigger: nsh_base's popover in the app's popup surface.

use nsh_base::popover as base_popover;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// Controls shown beside their trigger without interrupting the task.
pub fn popover(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    base_popover().offset(px(6.0)).trigger(trigger).child(
        view()
            .p_3()
            .child(content)
            .bg(tokens::popover())
            .rounded(tokens::radius),
    )
}
