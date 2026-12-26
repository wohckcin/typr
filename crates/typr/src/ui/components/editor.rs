//! The markdown source editor: a card's text, written in the monospaced code editor.

use nsh_base::editor as base_editor;
use nsh_base::editor::{Editor, EditorApi};
use nsh_core::prelude::*;

use crate::ui::{tokens, typography};

/// A handle on a source editor, so a screen can type into it at its caret.
pub fn editor_handle() -> ComponentRef<Editor> {
    component_ref()
}

/// Types `text` at the editor's caret (in place of its selection), the way a paste would, and says
/// whether the editor took it: `false` while the editor is not mounted.
pub fn insert_at_caret(handle: &ComponentRef<Editor>, text: &str) -> bool {
    match handle.api::<EditorApi>() {
        Some(api) => {
            api.insert(text.to_owned());
            true
        }
        None => false,
    }
}

/// A markdown source that reports each edit, for a draft that must be written down as it is typed.
/// `handle`, when given, is where the editor is reached so a reference can be typed at its caret.
pub fn editor(
    value: Signal<String>,
    on_change: impl Fn(&str) + 'static,
    handle: Option<&ComponentRef<Editor>>,
) -> impl IntoElement {
    editor_with_min_height(
        value,
        on_change,
        handle,
        tokens::editor_source_min_height(),
        false,
    )
}

/// [`editor`] with an explicit minimum height so callers in fixed short slots (such as the narrow
/// stacked layout) do not overflow while unsized containers stay visible. A `read_only` source can be
/// selected and copied, not changed.
pub fn editor_with_min_height(
    value: Signal<String>,
    on_change: impl Fn(&str) + 'static,
    handle: Option<&ComponentRef<Editor>>,
    min_height: Points,
    read_only: bool,
) -> impl IntoElement {
    let source = base_editor()
        .test_id("card-source-editor")
        .value(move || Some(value.get().into()))
        .language("markdown")
        .soft_wrap(true)
        .read_only(read_only)
        .font_size(typography::editor_font_size())
        .line_height(typography::editor_line_height())
        .accessibility_label("Card source")
        .on_change(move |text: &SharedString| {
            value.set(text.to_string());
            on_change(text);
        })
        .flex_1()
        .min_h(min_height)
        .rounded(tokens::radius_field)
        .overflow_hidden()
        .border_1()
        .border_color(tokens::control_border)
        .focus_within(|s| s.border_color(tokens::input_border_active));
    match handle {
        Some(handle) => source.component_ref(handle).into_element(),
        None => source.into_element(),
    }
}
