//! A table of read-only records: the base table's rows and cells, drawn with the app's type.

use nsh_base::{table as base_table, table_body, table_cell, table_head, table_header, table_row};
use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A table's props: its columns, its rows and what a screen reader calls it.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct TableProps {
    /// One heading per column.
    pub headers: Prop<Vec<SharedString>>,
    /// The rows, already ordered; one cell per column.
    pub rows: Prop<Vec<Vec<SharedString>>>,
    /// What a screen reader announces the table as.
    #[prop(default)]
    pub accessibility_label: Prop<SharedString>,
}

/// A table of its rows under its headers, one cell per column.
///
/// The rows arrive already ordered; the screen decides what a column means, and this decides only
/// how the base table's rows read: a muted header, then one line per record.
#[component]
pub fn Table(props: TableProps) -> impl IntoElement {
    let mut head = table_row().gap_2();
    for heading in props.headers.get_untracked() {
        head = head.child(
            table_head()
                .flex_1()
                .px_3()
                .py_2()
                .child(text(heading).text_xs().text_color(tokens::muted_foreground)),
        );
    }
    let rows = props.rows.get_untracked();
    let row_count = rows.len();
    let mut body = table_body();
    for (idx, row) in rows.into_iter().enumerate() {
        let mut line = table_row().px_3().py_2().gap_2();
        // Every row except the last draws a bottom hairline; the card border closes the last row.
        if idx + 1 < row_count {
            line = line.border_b_1().border_color(tokens::border);
        }
        for cell in row {
            line = line.child(
                table_cell()
                    .flex_1()
                    .child(text(cell).text_sm().text_color(tokens::foreground)),
            );
        }
        body = body.child(line);
    }
    view()
        .rounded(tokens::radius_card)
        .border_1()
        .border_color(tokens::border)
        .bg(tokens::card)
        .overflow_hidden()
        .child(
            base_table()
                .accessibility_label(move || Some(props.accessibility_label.get()))
                .child(
                    table_header()
                        .bg(tokens::canvas)
                        .border_b_1()
                        .border_color(tokens::border)
                        .child(head),
                )
                .child(body),
        )
}
