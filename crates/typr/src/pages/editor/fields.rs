//! The field table a templated card fills, and the template rendered from it.

use nsh_core::element::JsObject;
use nsh_core::prelude::*;

use crate::ui::{
    input::{InputValueChange, input},
    status::badge,
    tokens,
    typography::TypographyExt,
};

/// One row of a card's field table: the name a template uses, the value typed for it, and whether
/// the app computes it (which makes it read-only).
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
#[non_exhaustive]
pub struct TemplateField {
    pub name: String,
    pub value: String,
    pub computed: bool,
}

impl TemplateField {
    /// A field the user fills.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> TemplateField {
        TemplateField {
            name: name.into(),
            value: value.into(),
            computed: false,
        }
    }

    /// A field the app works out, drawn read-only.
    pub fn computed(name: impl Into<String>, value: impl Into<String>) -> TemplateField {
        TemplateField {
            computed: true,
            ..TemplateField::new(name, value)
        }
    }
}

/// The fields a card's template fills from, as the editor shows them: a value per name, computed
/// rows read-only, and `on_edit(name, value)` when the user types one.
pub fn field_table(
    fields: Vec<TemplateField>,
    on_edit: impl Fn(&str, &str) + Clone + 'static,
) -> impl IntoElement {
    let mut column = view().gap_2().child(badge().label("Fields"));
    for row in fields {
        let name = row.name.clone();
        let edit = on_edit.clone();
        if row.computed {
            column = column.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(row.name)
                            .role_eyebrow()
                            .text_color(tokens::muted_foreground),
                    )
                    .child(
                        text(row.value)
                            .role_body()
                            .role_numeric()
                            .text_color(tokens::foreground),
                    )
                    .child(badge().label("computed")),
            );
        } else {
            let value = signal(row.value);
            let edited = name.clone();
            column = column.child(
                view()
                    .gap_1()
                    .child(
                        text(name.clone())
                            .role_eyebrow()
                            .text_color(tokens::muted_foreground),
                    )
                    .child(
                        input()
                            .accessibility_label(name.clone())
                            .placeholder("Value")
                            .value(move || Some(SharedString::from(value.get())))
                            .on_value_change(move |ev: &InputValueChange| {
                                value.set(ev.value.to_string());
                                edit(&edited, ev.value.as_str());
                            }),
                    ),
            );
        }
    }
    column
}

/// Whether two sets of field values say the same: a field missing from one is blank there, and the
/// order does not matter.
pub fn same_values(a: &[(String, String)], b: &[(String, String)]) -> bool {
    let within = |a: &[(String, String)], b: &[(String, String)]| {
        a.iter().all(|(name, value)| {
            let other = b.iter().find(|(own, _)| own == name);
            other.map_or("", |(_, value)| value.as_str()) == value
        })
    };
    within(a, b) && within(b, a)
}

/// A card's text as its template renders it, for the editor's preview of a templated card.
pub fn template_preview(template: &str, fields: &[(String, String)], deck: Option<&str>) -> String {
    typr_core::content::template::render_card(template, fields, deck)
}
