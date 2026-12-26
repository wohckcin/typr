//! Markdown content: a card's text, rendered as the app draws prose.

use nsh_base::text_view as base_text_view;

pub mod extensions;
pub mod pictures;
use std::path::Path;

use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;
use crate::ui::typography::TypographyExt;

/// A prose block's props.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TextViewProps {
    /// The markdown it draws.
    pub source: Prop<SharedString>,
    /// Where its pictures' files are; with none, only web addresses load.
    #[prop(default)]
    pub root: Prop<SharedString>,
    /// Clamps top-level headings (`H1`–`H2` → `H3`) for compact card tile previews.
    #[prop(default)]
    pub compact: Prop<bool>,
}

/// The markdown `source` drawn as prose, in the foreground colour, at the body size.
#[component]
pub fn TextView(props: TextViewProps) -> impl IntoElement {
    // Read again only when the text, folder, or compact flag changes.
    let document = computed(move || {
        pictures::document_with_options(
            &props.source.get(),
            Path::new(&*props.root.get()),
            props.compact.get(),
        )
    });
    base_text_view()
        .document(move || Some(document.get()))
        .extensions(extensions::extensions())
        .render_custom(extensions::render)
        .text_sm()
        .role_prose()
        .text_color(tokens::foreground)
}

pub use nsh_base::text_view::CodeBlock;

/// Markdown whose fenced blocks are drawn by `block`, for content that carries app blocks such as
/// card embeds. Every other part of the markdown is drawn as [`text_view`] draws it.
pub fn text_view_with_blocks<B: Fn(&CodeBlock) -> AnyElement + 'static>(
    source: &str,
    root: &Path,
    block: B,
) -> impl IntoElement + use<B> {
    let document = pictures::document(source, root);
    base_text_view()
        .document(move || Some(document.clone()))
        .extensions(extensions::extensions())
        .render_custom(extensions::render)
        .gap_3()
        .text_sm()
        .role_prose()
        .text_color(tokens::foreground)
        .render_code_block(move |code: &CodeBlock| block(code))
}
