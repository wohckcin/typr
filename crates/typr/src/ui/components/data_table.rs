//! DataTable: `nsh_base`'s data table, drawn with the app's tokens. The base table owns scrolling,
//! only making the rows in view, column resizing and what a screen reader hears; this names the
//! columns and rows by the app's ids and paints the header, rows and selection.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_base::text_view::PartStyle;
use nsh_base::{
    DataTable as BaseTable, DataTableCell, DataTableColumn, DataTablePress, DataTableRows,
    DataTableSelection, DataTableSort, DataTableSortDirection, DataTableStyles,
    data_table as base_table,
};
use nsh_core::element::{JsObject, Prop, StyleRefinement};
use nsh_core::prelude::*;
use typr_core::model::Id;

use crate::ui::checkbox::checkbox;
use crate::ui::tokens;
use crate::ui::typography::TypographyExt;

/// A column of a [`DataTable`].
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct Column {
    /// Who it is: what a header press reports.
    pub key: SharedString,
    /// The words of its header.
    pub title: SharedString,
    /// Its starting width; a drag of its edge changes it.
    pub width: Points,
    /// Its header sorts.
    #[prop(default)]
    pub sortable: bool,
    /// Its share of the width the columns leave free, added to its width; `None` keeps its width.
    #[prop(default)]
    pub grow: Option<f32>,
}

impl Column {
    /// A column that does not sort.
    pub fn new(
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        width: Points,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            width,
            sortable: false,
            grow: None,
        }
    }

    /// The column, sortable.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// The column, taking `share` of the width the columns leave free.
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = Some(share);
        self
    }
}

/// The column the rows are ordered by, and which way.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct Sorted {
    /// The column's key.
    pub key: SharedString,
    /// Largest first.
    #[prop(default)]
    pub descending: bool,
}

/// What a data table reports.
#[derive(Debug, Clone, PartialEq, Event)]
pub enum DataTableEvent {
    /// A row was pressed, or Enter was pressed on the table's row: its id.
    #[args(id)]
    RowPressed(Id),
    /// A row was pressed with Shift held, or its picked mark was unticked: its id.
    #[args(id)]
    RowShiftPressed(Id),
    /// The table's own keys moved its selection to a row: its id.
    #[args(id)]
    SelectionChanged(Id),
    /// A sortable column's header was pressed: its key.
    #[args(key)]
    HeaderPressed(SharedString),
}

/// Props for [`DataTable`]: the app orders the rows and keeps the selection.
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct DataTableProps {
    /// The columns, left to right.
    #[prop(default)]
    pub columns: Prop<Vec<Column>>,
    /// The rows, already ordered: one text per column.
    #[prop(default)]
    pub rows: Prop<Vec<Vec<SharedString>>>,
    /// The id of each row, in the rows' order.
    #[prop(default)]
    pub row_ids: Prop<Vec<Id>>,
    /// The column the rows are ordered by, shown on its header.
    #[prop(default)]
    pub sorted: Prop<Option<Sorted>>,
    /// The selected row's id.
    #[prop(default)]
    pub selected: Prop<Option<Id>>,
    /// The picked rows' ids: each wears a ticked box in its first column.
    #[prop(default)]
    pub picked: Prop<Vec<Id>>,
    /// What a screen reader calls the table.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// The parts' looks: a recessed header in small muted type, rows over a hairline, the selected row
/// filled.
fn styles() -> DataTableStyles {
    let part = |s: StyleRefinement| Some(PartStyle(s.into()));
    let mut styles = DataTableStyles::default();
    styles.header = part(
        StyleRefinement::default()
            .bg(tokens::canvas())
            .border_b_1()
            .border_color(tokens::border()),
    );
    styles.header_cell = part(
        StyleRefinement::default()
            .px_3()
            .role_eyebrow()
            .text_color(tokens::muted_foreground()),
    );
    styles.row = part(
        StyleRefinement::default()
            .bg(tokens::background())
            .border_b_1()
            .border_color(tokens::border()),
    );
    styles.row_hover = part(StyleRefinement::default().bg(tokens::hover()));
    // A neutral wash; the text keeps its colours. Not the sidebar's selected fill, which in light
    // is the table's own background.
    styles.row_selected = part(StyleRefinement::default().bg(tokens::table_selected()));
    styles.cell = part(
        StyleRefinement::default()
            .px_3()
            .role_body()
            .role_numeric()
            .text_color(tokens::foreground()),
    );
    styles
}

/// A table of the app's rows that scrolls over any number of them, selecting by id.
#[component]
pub fn DataTable(props: DataTableProps, cx: Scope<DataTableEvent>) -> impl IntoElement {
    // The widths the user dragged to, by key; a column not dragged keeps its own.
    let widths = signal(Vec::<(SharedString, Points)>::new());
    let table = component_ref::<BaseTable>();
    let id_at = move |row: u32| props.row_ids.with(|ids| ids.get(row as usize).copied());
    // A press reports its selection before the press itself, so a selection change waits a turn:
    // the press that follows takes it over, and a key's change is reported on its own.
    let pending = Rc::new(Cell::new(None::<u32>));
    let report = Rc::new(RefCell::new(None::<Spawned<()>>));
    let flush = {
        let pending = pending.clone();
        move || {
            if let Some(id) = pending.take().and_then(id_at) {
                cx.emit(DataTableEvent::SelectionChanged(id));
            }
        }
    };
    let (press_pending, activate_flush) = (pending.clone(), flush.clone());
    let columns = move || {
        let dragged = widths.get();
        props.columns.with(|columns| {
            columns
                .iter()
                .map(|c| {
                    let mut column = DataTableColumn::default();
                    column.key = c.key.clone();
                    column.title = Some(c.title.clone());
                    column.width = Some(
                        dragged
                            .iter()
                            .find(|(k, _)| *k == c.key)
                            .map_or(c.width, |(_, w)| *w),
                    );
                    column.sortable = c.sortable;
                    column.grow = c.grow;
                    column
                })
                .collect::<Vec<_>>()
        })
    };
    let data = move || {
        let rows = props.rows.get();
        let keys: Vec<SharedString> = props
            .columns
            .with(|c| c.iter().map(|c| c.key.clone()).collect());
        keys.iter()
            .enumerate()
            .fold(DataTableRows::new(rows.len()), |data, (at, key)| {
                data.texts(
                    key,
                    rows.iter()
                        .map(|row| row.get(at).cloned().unwrap_or_default()),
                )
            })
    };
    let selection = move || {
        let selected = props.selected.get()?;
        let row = props
            .row_ids
            .with(|ids| ids.iter().position(|id| *id == selected))?;
        let mut selection = DataTableSelection::default();
        selection.row = u32::try_from(row).ok();
        Some(selection)
    };
    let sort = move || {
        props.sorted.get().map(|s| {
            let mut sort = DataTableSort::default();
            sort.key = s.key;
            sort.direction = if s.descending {
                DataTableSortDirection::Descending
            } else {
                DataTableSortDirection::Ascending
            };
            sort
        })
    };
    let key_at = move |column: u32| props.columns.with(|c| c.get(column as usize).cloned());
    // The app moves the selection from its own keys: its ref's `select` scrolls the row into view,
    // as the table's own keys do.
    effect(move || {
        let Some(chosen) = selection() else {
            return;
        };
        if let Some(api) = table.api::<nsh_base::DataTableApi>() {
            api.select(Some(chosen));
        }
    });
    base_table()
        .component_ref(&table)
        .flex_1()
        .columns(columns)
        .data(data)
        .row_height(tokens::list_row_min_height())
        .font_size(tokens::points(14.0))
        .sort(sort)
        .selection(selection)
        .render_cell(move |cell: &DataTableCell| {
            let (row, first, words) = (cell.row, cell.column == 0, cell.text.clone());
            let id = move || id_at(row);
            let is_picked =
                move || first && id().is_some_and(|id| props.picked.with(|p| p.contains(&id)));
            let name: SharedString = format!("Select {words}").into();
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .child(when(is_picked, move || {
                    let name = name.clone();
                    checkbox()
                        .compact(true)
                        .label(name)
                        .checked(true)
                        .on_change(move |_: &bool| {
                            if let Some(id) = id() {
                                cx.emit(DataTableEvent::RowShiftPressed(id));
                            }
                        })
                }))
                .child(text(words).number_of_lines(1).flex_1().min_w(px(0.0)))
        })
        .column_selectable(false)
        .movable_columns(false)
        .accessibility_label(move || props.accessibility_label.get())
        // Read where the theme is in force, so the parts take the installed tokens.
        .styles(styles)
        .on_row_press(move |press: &DataTablePress| {
            // The keys stay the workspace's, so the arrows go on from the row the press chose.
            if let Some(api) = table.api::<nsh_base::DataTableApi>() {
                api.blur();
            }
            press_pending.set(None);
            if let Some(id) = id_at(press.row) {
                cx.emit(if press.shift {
                    DataTableEvent::RowShiftPressed(id)
                } else {
                    DataTableEvent::RowPressed(id)
                });
            }
        })
        .on_selection_change(move |selection: &Option<DataTableSelection>| {
            pending.set(selection.and_then(|s| s.row));
            let flush = flush.clone();
            *report.borrow_mut() = Some(spawn(async move { flush() }));
        })
        .on_row_activate(move |row: &u32| {
            activate_flush();
            if let Some(id) = id_at(*row) {
                cx.emit(DataTableEvent::RowPressed(id));
            }
        })
        .on_column_press(move |press: &nsh_base::DataTableColumnPress| {
            if let Some(api) = table.api::<nsh_base::DataTableApi>() {
                api.blur();
            }
            if let Some(column) = key_at(press.column).filter(|c| c.sortable) {
                cx.emit(DataTableEvent::HeaderPressed(column.key));
            }
        })
        .on_sort_change(move |next: &Option<DataTableSort>| {
            // The app decides the next order; the base table's cycle only names the column.
            let key = next
                .as_ref()
                .map(|s| s.key.clone())
                .or_else(|| props.sorted.get().map(|s| s.key));
            if let Some(key) = key {
                cx.emit(DataTableEvent::HeaderPressed(key));
            }
        })
        .on_column_resize(move |event: &nsh_base::DataTableEvent| {
            if let nsh_base::DataTableEvent::ColumnResize(key, width) = event {
                widths.update(|w| {
                    w.retain(|(k, _)| k != key);
                    w.push((key.clone(), *width));
                });
            }
        })
}
