//! The child decks of the deck on screen, as tiles above its cards.

use nsh_core::prelude::*;
use typr_core::model::Id;

use crate::pages::library::ChildDeck;
use crate::ui::{
    button::tile,
    icons::{self, IconSize, Lucide},
    tokens,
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
            let mut meta = view().flex_row().items_center().gap_2().child(
                text(format!("{} cards", deck.cards))
                    .text_xs()
                    .text_color(tokens::muted_foreground),
            );
            if deck.due > 0 {
                meta = meta.child(
                    text(format!("{} due", deck.due))
                        .text_xs()
                        .text_color(tokens::muted_foreground),
                );
            }
            // The rim is the border colour showing 2pt under the tile's own surface.
            row = row.child(
                view()
                    .min_w(tokens::child_deck_min_width())
                    .rounded(tokens::radius_card)
                    .bg(tokens::border)
                    .pb_0p5()
                    .child(
                        view()
                            .rounded(tokens::radius_card)
                            .bg(tokens::card)
                            .p_3()
                            .child(
                                tile()
                                    .label(format!("Open {}", deck.name))
                                    .on_press(move || on_open(id))
                                    .child(
                                        view()
                                            .gap_1()
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(icons::icon(
                                                        Lucide::Folder,
                                                        IconSize::Md,
                                                    ))
                                                    .child(
                                                        text(deck.name.clone())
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
