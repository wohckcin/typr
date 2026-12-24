//! Where a card's pictures load from, decided on the parsed document so that no text is rewritten:
//! whatever the parser reads as a picture passes through here, however it was written.

use std::path::{Component, Path, PathBuf};

use nsh_base::text_view::{Block, Document, Image, Inline, TextView};

use super::extensions;

/// A source nsh's text view never loads: it draws the alt text instead (`text_view/view.rs`,
/// `loadable`).
const REFUSED: &str = "cid:refused";

/// `markdown` as the text view would read it, each picture's source pointing where it may load from:
/// an http(s) address as written, a file under `root`, or nowhere. When `compact` is true, H1 and
/// H2 headings are clamped to H3 so tile previews stay subordinate to the page title.
pub fn document(markdown: &str, root: &Path) -> Document {
    document_with_options(markdown, root, false)
}

/// [`document`] with optional compact heading clamping for card grid tiles.
pub fn document_with_options(markdown: &str, root: &Path, compact: bool) -> Document {
    let mut document = TextView::parse(markdown.to_owned(), None, Some(extensions::extensions()));
    blocks(&mut document.blocks, root, compact);
    for footnote in &mut document.footnotes {
        blocks(&mut footnote.children, root, compact);
    }
    document
}

/// Where `src` is under `root`; `None` for no root, no name, an absolute path or a `..` segment.
pub fn local(root: &Path, src: &str) -> Option<PathBuf> {
    let src = src.trim();
    let inside = !root.as_os_str().is_empty()
        && !src.is_empty()
        && !Path::new(src).is_absolute()
        && !Path::new(src)
            .components()
            .any(|c| c == Component::ParentDir);
    inside.then(|| root.join(src))
}

fn picture(image: &mut Image, root: &Path) {
    let src = image.src.trim();
    let web = ["http://", "https://"].iter().any(|prefix| {
        src.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    });
    // Anything else is a file name, colons and all (`Q1:Q2.png`): joined to the folder it can only
    // name a file inside it, and the loader takes an absolute path without reading it as a URL.
    image.src = if web {
        Some(src.to_owned())
    } else {
        local(root, src).map(|path| path.display().to_string())
    }
    .unwrap_or_else(|| REFUSED.to_owned());
}

fn blocks(list: &mut [Block], root: &Path, compact: bool) {
    for block in list {
        match block {
            Block::Paragraph { content, .. } => inlines(content, root, compact),
            Block::Heading { level, content, .. } => {
                if compact && *level < 3 {
                    *level = 3;
                }
                inlines(content, root, compact);
            }
            Block::Blockquote { children, .. } => blocks(children, root, compact),
            Block::List { items, .. } => {
                for item in items {
                    blocks(&mut item.children, root, compact);
                }
            }
            Block::CodeBlock(code) => inlines(&mut code.content, root, compact),
            Block::Table(table) => {
                for cell in table.head.iter_mut().chain(table.rows.iter_mut().flatten()) {
                    inlines(&mut cell.content, root, compact);
                }
            }
            Block::Details {
                summary, children, ..
            } => {
                inlines(summary, root, compact);
                blocks(children, root, compact);
            }
            Block::Custom(node) => {
                inlines(&mut node.content, root, compact);
                blocks(&mut node.children, root, compact);
            }
            Block::Math { .. } | Block::Rule => {}
            // An nsh upgrade: a new Block lands here and draws as plain text; give it an arm that
            // walks whatever can hold a picture in it.
            other => *other = Block::paragraph(vec![Inline::text(other.plain_text())]),
        }
    }
}

fn inlines(list: &mut [Inline], root: &Path, compact: bool) {
    for inline in list {
        match inline {
            Inline::Image(image) => picture(image, root),
            Inline::Strong { content }
            | Inline::Emphasis { content }
            | Inline::Strikethrough { content }
            | Inline::Underline { content }
            | Inline::Highlight { content, .. }
            | Inline::SearchMatch { content, .. }
            | Inline::TextStyle { content, .. }
            | Inline::Superscript { content }
            | Inline::Small { content }
            | Inline::Subscript { content }
            | Inline::Link { content, .. } => inlines(content, root, compact),
            Inline::Custom(node) => {
                inlines(&mut node.content, root, compact);
                blocks(&mut node.children, root, compact);
            }
            Inline::Text { .. }
            | Inline::Code { .. }
            | Inline::Keyboard { .. }
            | Inline::Math { .. }
            | Inline::Break
            | Inline::FootnoteReference { .. } => {}
            // An nsh upgrade: a new Inline lands here and draws as plain text; give it an arm that
            // walks whatever can hold a picture in it.
            other => *other = Inline::text(other.plain_text()),
        }
    }
}
