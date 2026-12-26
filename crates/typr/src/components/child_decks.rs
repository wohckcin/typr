//! The child decks of the deck on screen, as tiles above its cards.

use nsh_core::prelude::*;
use typr_core::model::Id;

use crate::scope::counts::ChildDeck;
use crate::ui::{
    button::tile,
    icons::{self, IconSize, Lucide},
    tokens,
    typography::TypographyExt,
};

/// A wrapping row of one tile per child deck, each opening its deck. An empty list draws nothing.
pub fn child_decks_strip(
    decks: Memo<Vec<ChildDeck>>,
    on_open: impl Fn(Id) + Clone + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let list = decks.get();
        if list.is_empty() {
            return view().into_element();
        }
        let mut row = view().flex_row().flex_wrap().gap_3();
        for deck in list {
            let on_open = on_open.clone();
            let id = deck.id;
            let count = if deck.cards == 1 {
                "1 card".to_owned()
            } else {
                format!("{} cards", deck.cards)
            };
            let mut meta = view().flex_row().items_center().gap_1().child(
                text(count)
                    .role_meta()
                    .role_numeric()
                    .text_color(tokens::muted_foreground),
            );
            if deck.due > 0 {
                meta = meta
                    .child(text("·").role_meta().text_color(tokens::muted_foreground))
                    .child(
                        text(format!("{} due", deck.due))
                            .role_meta()
                            .role_numeric()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(tokens::link),
                    );
            }
            // The rim is the border colour showing 2pt under the tile's own hairline surface.
            row = row.child(
                view()
                    .min_w(tokens::child_deck_min_width())
                    .rounded(tokens::radius_card)
                    .bg(tokens::border)
                    .pb_0p5()
                    .child(
                        view()
                            .rounded(tokens::radius_card)
                            .border_1()
                            .border_color(tokens::card_border)
                            .bg(tokens::card)
                            .overflow_hidden()
                            .child(
                                tile()
                                    .label(format!("Open {}", deck.name))
                                    .on_press(move || on_open(id))
                                    .child(
                                        view()
                                            .p_3()
                                            .gap_1()
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        icons::icon(Lucide::Folder, IconSize::Md)
                                                            .text_color(tokens::muted_foreground),
                                                    )
                                                    .child(
                                                        text(deck.name.clone())
                                                            .role_body()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(tokens::foreground),
                                                    ),
                                            )
                                            .child(meta),
                                    ),
                            ),
                    ),
            );
        }
        row.into_element()
    })
}
