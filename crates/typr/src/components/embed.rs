//! Card embeds: `![[Name]]` in a card's text draws that card's body where it stands, set apart from
//! the text around it. An embed is one level deep: an embedded body is drawn as written, and a card
//! that embeds itself draws a marker instead of repeating its own text.
//!
//! The rewrite is typr-core's (`markdown_ext::expand`); this screen only draws the blocks it leaves.

use std::path::Path;

use nsh_core::prelude::*;
use typr_core::content::embed::{INFO, MISSING, embeds, expand};

use crate::components::card_text::{card_text, resolve_images};
use crate::ui::text_view::{CodeBlock, text_view_with_blocks};
use crate::ui::{surface, tokens};

/// The name and body of every card the embeds may name.
pub type Cards = Vec<(String, String)>;

fn body_of<'a>(cards: &'a Cards, name: &str) -> Option<&'a str> {
    cards
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, body)| body.as_str())
}

/// The card's text with its embeds drawn. `this` is the card's own name, which an embed of itself
/// is checked against.
pub fn embedded(
    markdown: &str,
    cards: Cards,
    this: String,
    root: &Path,
) -> impl IntoElement + use<> {
    let source = expand(markdown, |name| body_of(&cards, name).map(str::to_owned));
    let render_cards = cards.clone();
    let render_this = this.clone();
    let render_root = root.to_owned();
    text_view_with_blocks(
        resolve_images(&source, root).into(),
        move |block: &CodeBlock| {
            let name = block.code.trim().to_owned();
            match block.language.as_deref() {
                Some(INFO) if name == render_this => surface::surface()
                    .child(
                        text(format!("“{name}” embeds itself"))
                            .text_sm()
                            .text_color(tokens::muted_foreground),
                    )
                    .into_element(),
                Some(INFO) => {
                    let body = body_of(&render_cards, &name).unwrap_or("").to_owned();
                    // One level only: a body that embeds another card is named, not drawn.
                    if !embeds(&body).is_empty() {
                        return surface::surface()
                            .child(
                                text(format!("“{name}” embeds another card"))
                                    .text_sm()
                                    .text_color(tokens::muted_foreground),
                            )
                            .into_element();
                    }
                    surface::surface()
                        .child(card_text(&render_root, move || {
                            SharedString::from(body.clone())
                        }))
                        .into_element()
                }
                Some(MISSING) => surface::surface()
                    .child(
                        text(format!("No card named {name}"))
                            .text_sm()
                            .text_color(tokens::destructive),
                    )
                    .into_element(),
                _ => view().child(text(block.code.clone())).into_element(),
            }
        },
    )
}
