//! A table of rows and columns in the glass look: results, parameter
//! lists, anything an app reads off line by line.
//!
//! The app says what the columns are and hands over one closure that
//! gives the cell at a row and column. The table draws only the rows in
//! view, so a hundred thousand rows cost the same as ten.
//!
//! ```no_run
//! use gpui_glass::table::{Cell, Column, Table};
//! # let modes: std::rc::Rc<Vec<(String, f64)>> = Default::default();
//! # let rows = modes.len();
//! Table::new("modes")
//!     .column(Column::new("Mode").width(120.0))
//!     .column(Column::new("Frequency").right().sortable())
//!     .rows(rows, move |row, col| match col {
//!         0 => Cell::text(modes[row].0.clone()),
//!         _ => Cell::number(modes[row].1, format!("{:.1} Hz", modes[row].1)),
//!     })
//!     .height(220.0);
//! ```
//!
//! # What the user can do
//!
//! - Click a header of a sortable column to sort by it, again to turn
//!   the order round, a third time to go back to the app's order.
//!   Number cells sort as numbers and text cells as text.
//! - Drag the edge of a header to change a column's width.
//! - Click a row to select it, or move the selection with the arrow
//!   keys, Home, End and the page keys.
//!
//! # What it is built on
//!
//! The scrolling, the header band, column sizing, row selection and
//! the keys are gpui-component's [`DataTable`]; this module gives it a
//! ready delegate that sorts, header cells that sort on a click
//! anywhere in them, the glass colors and a short way to say what is in
//! it. An app that needs more than this offers (fixed columns, cell
//! selection, loading more rows on demand) writes its own
//! [`gpui_kit::component::table::TableDelegate`] and still gets the
//! colors from [`apply_theme`].
//!
//! # Where its state is kept
//!
//! The sort order and column widths belong to the table and are kept
//! under its id. The selected row is the app's when it passes
//! [`Table::selected`], and the table's own otherwise. Rows are always
//! counted in the app's order, whatever the table is sorted by.

use std::cmp::Ordering;
use std::rc::Rc;

use gpui_kit::component::table::{
    Column as StockColumn, DataTable, TableDelegate, TableEvent, TableState,
};
use gpui_kit::component::{Icon, IconName, Sizable, Size, Theme};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::rich_text::RichText;
use crate::theme::{self, fade, pal, pt};
mod grid;
pub use grid::CellEdit;
use grid::Grid;

/// Test selector of the table's outer element.
pub const TABLE: &str = "glass-table";
/// Test selector of a column's header, followed by `-` and its number
/// from 0.
pub const TABLE_HEAD: &str = "glass-table-head";

/// How a column lines its cells up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// One column: its header and how its cells sit.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    title: RichText,
    width: f32,
    align: Align,
    sortable: bool,
    resizable: bool,
}

impl Column {
    pub fn new(title: impl Into<RichText>) -> Self {
        Column {
            title: title.into(),
            width: 110.0,
            align: Align::Left,
            sortable: false,
            resizable: true,
        }
    }

    /// The width it starts with, in points. The user can drag it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(24.0);
        self
    }

    /// Cells and header against the right edge, the way numbers read.
    pub fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }

    /// Cells and header in the middle of the column.
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    /// Lets a click on the header sort the rows by this column.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Keeps the width as given: no drag handle on its edge.
    pub fn fixed_width(mut self) -> Self {
        self.resizable = false;
        self
    }
}

/// What a cell sorts by.
#[derive(Debug, Clone, PartialEq)]
enum Key {
    Number(f64),
    Text(SharedString),
}

/// One cell: what it shows and what it sorts by.
pub struct Cell {
    text: RichText,
    key: Key,
    color: Option<Rgba>,
    /// Drawn in the theme's caption color unless `color` is set. Kept as
    /// a flag, since the cell is made where there is no app context to
    /// read the theme with; the table looks the color up when it draws.
    muted: bool,
    mono: bool,
    element: Option<AnyElement>,
}

impl Cell {
    /// A cell of text. It sorts by that text, ignoring case.
    pub fn text(text: impl Into<RichText>) -> Self {
        let text = text.into();
        Cell {
            key: Key::Text(text.plain_text()),
            text,
            color: None,
            muted: false,
            mono: false,
            element: None,
        }
    }

    /// A number, shown as `text` and sorted by `value`. Drawn in the
    /// monospace face so digits line up down the column.
    pub fn number(value: f64, text: impl Into<RichText>) -> Self {
        Cell {
            text: text.into(),
            key: Key::Number(value),
            color: None,
            muted: false,
            mono: true,
            element: None,
        }
    }

    /// A number shown the short way: `1.5`, `-0.25`, `12000`.
    pub fn value(value: f64) -> Self {
        Cell::number(value, value_text(value))
    }

    /// Any element, for a cell that is more than text: a switch, a
    /// swatch, a bar. It sorts as empty text until [`Cell::sort_number`]
    /// or [`Cell::sort_text`] says otherwise.
    pub fn element(element: impl IntoElement) -> Self {
        Cell {
            text: RichText::new(),
            key: Key::Text(SharedString::default()),
            color: None,
            muted: false,
            mono: false,
            element: Some(element.into_any_element()),
        }
    }

    /// Sorts this cell as the number `value`, whatever it shows.
    pub fn sort_number(mut self, value: f64) -> Self {
        self.key = Key::Number(value);
        self
    }

    /// Sorts this cell as `text`, whatever it shows.
    pub fn sort_text(mut self, text: impl Into<SharedString>) -> Self {
        self.key = Key::Text(text.into());
        self
    }

    /// The text color, for a value out of range or a status.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// The quiet color of captions, read from the theme when the table
    /// draws. A [`color`](Self::color) set on the cell wins over it.
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }
}

/// A number written the short way, without trailing zeros.
pub fn value_text(value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "–".into()
        } else if value > 0.0 {
            "∞".into()
        } else {
            "-∞".into()
        };
    }
    let size = value.abs();
    if size != 0.0 && !(1e-4..1e9).contains(&size) {
        return format!("{value:.3e}");
    }
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn compare(a: &Key, b: &Key) -> Ordering {
    match (a, b) {
        // a value that is not a number goes last either way up
        (Key::Number(a), Key::Number(b)) => match (a.is_nan(), b.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => a.total_cmp(b),
        },
        (Key::Number(_), Key::Text(_)) => Ordering::Less,
        (Key::Text(_), Key::Number(_)) => Ordering::Greater,
        (Key::Text(a), Key::Text(b)) => {
            let folded = a
                .chars()
                .flat_map(char::to_lowercase)
                .cmp(b.chars().flat_map(char::to_lowercase));
            folded.then_with(|| a.cmp(b))
        }
    }
}

/// The rows in the order a sort shows them: place in view to the app's
/// row. Rows that compare equal keep the app's order.
fn sorted(keys: &[Key], descending: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| {
        let by_key = compare(&keys[a], &keys[b]);
        // empty and not-a-number cells stay last when the order turns
        let last = |key: &Key| match key {
            Key::Number(v) => v.is_nan(),
            Key::Text(t) => t.is_empty(),
        };
        match (last(&keys[a]), last(&keys[b])) {
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ if descending => by_key.reverse(),
            _ => by_key,
        }
    });
    order
}

type CellAt = Rc<dyn Fn(usize, usize) -> Cell>;
type OnSelect = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;
type OnOpen = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The delegate behind every [`Table`]: the columns, the cell closure
/// and the sort.
pub struct Rows {
    grid: Option<Grid>,
    columns: Vec<Column>,
    rows: usize,
    cell: CellAt,
    /// Whether headers sort at all.
    sortable: bool,
    /// Column widths as the user left them, in points.
    widths: Vec<f32>,
    /// Column and whether descending.
    sort: Option<(usize, bool)>,
    /// Place in view to the app's row, while sorted.
    order: Option<Vec<usize>>,
    /// The row count and version the order was worked out for.
    sorted_for: (usize, Option<u64>),
    /// The selected row, in the app's order, as last reported.
    shown: Option<usize>,
    on_select: Option<OnSelect>,
    on_open: Option<OnOpen>,
    empty: SharedString,
}

/// Below this many rows a sorted table sorts again on every draw, so it
/// follows the data without being told.
const ALWAYS_SORT: usize = 5_000;

impl Rows {
    fn new() -> Self {
        Rows {
            grid: None,
            columns: Vec::new(),
            rows: 0,
            cell: Rc::new(|_, _| Cell::text("")),
            sortable: true,
            widths: Vec::new(),
            sort: None,
            order: None,
            sorted_for: (0, None),
            shown: None,
            on_select: None,
            on_open: None,
            empty: "No rows".into(),
        }
    }

    /// The app's row drawn at this place in view.
    pub fn source(&self, view: usize) -> usize {
        match &self.order {
            Some(order) => order.get(view).copied().unwrap_or(view),
            None => view,
        }
    }

    /// The place in view of one of the app's rows.
    pub fn place(&self, source: usize) -> Option<usize> {
        if source >= self.rows {
            return None;
        }
        match &self.order {
            Some(order) => order.iter().position(|&row| row == source),
            None => Some(source),
        }
    }

    /// The sorted column and whether it is descending.
    pub fn sort(&self) -> Option<(usize, bool)> {
        self.sort
    }

    /// What a click on a column's header does: sort by it going up,
    /// then going down, then back to the app's order.
    pub fn sort_by(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((ix, false)) if ix == column => Some((column, true)),
            Some((ix, true)) if ix == column => None,
            _ => Some((column, false)),
        };
        let version = self.sorted_for.1;
        self.resort(version);
    }

    fn resort(&mut self, version: Option<u64>) {
        self.sorted_for = (self.rows, version);
        self.order = self.sort.filter(|s| s.0 < self.columns.len()).map(|sort| {
            let keys: Vec<Key> = (0..self.rows)
                .map(|row| (self.cell)(row, sort.0).key)
                .collect();
            sorted(&keys, sort.1)
        });
    }

    /// Brings the order up to date with new data.
    fn follow(&mut self, version: Option<u64>) {
        if self.sort.is_none() {
            self.order = None;
            return;
        }
        let stale = self.sorted_for != (self.rows, version)
            || self.order.as_ref().map(Vec::len) != Some(self.rows)
            || (version.is_none() && self.rows <= ALWAYS_SORT);
        if stale {
            self.resort(version);
        }
    }
}

impl TableDelegate for Rows {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows
    }

    fn column(&self, col_ix: usize, _: &App) -> StockColumn {
        let Some(column) = self.columns.get(col_ix) else {
            return StockColumn::new(format!("c{col_ix}"), "");
        };
        let mut stock = StockColumn::new(format!("c{col_ix}"), column.title.plain_text())
            .width(px(self.widths.get(col_ix).copied().unwrap_or(column.width)))
            .resizable(column.resizable)
            .movable(false);
        stock = match column.align {
            Align::Left => stock,
            Align::Center => stock.text_center(),
            Align::Right => stock.text_right(),
        };
        stock
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let p = pal(cx);
        let Some(column) = self.columns.get(col_ix) else {
            return div().into_any_element();
        };
        let sortable = column.sortable && self.sortable;
        let by_this = self.sort.filter(|s| s.0 == col_ix && sortable);
        let arrow = sortable.then(|| {
            Icon::new(match by_this {
                Some((_, false)) => IconName::SortAscending,
                Some((_, true)) => IconName::SortDescending,
                None => IconName::ChevronsUpDown,
            })
            .size_3()
            .text_color(if by_this.is_some() { p.ink } else { p.faint })
        });
        div()
            .id(("th", col_ix))
            .debug_selector(move || format!("{TABLE_HEAD}-{col_ix}"))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .gap(px(4.0))
            .map(|d| match column.align {
                Align::Left => d,
                Align::Center => d.justify_center(),
                Align::Right => d.justify_end(),
            })
            .text_size(pt(theme::TEXT_SMALL, cx))
            .text_color(if by_this.is_some() { p.ink } else { p.muted })
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(column.title.clone()),
            )
            .children(arrow)
            .when(sortable, |d| {
                d.cursor_pointer()
                    .hover(|s| s.text_color(p.ink))
                    .on_click(cx.listener(move |state, _, _, cx| {
                        state.delegate_mut().sort_by(col_ix);
                        cx.notify();
                    }))
            })
            .into_any_element()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let source = self.source(row_ix);
        if source >= self.rows || col_ix >= self.columns.len() {
            return div().into_any_element();
        }
        let cell = (self.cell)(source, col_ix);
        let align = self.columns[col_ix].align;
        let content = if let Some(element) = cell.element {
            div()
                .w_full()
                .flex()
                .items_center()
                .map(|d| match align {
                    Align::Left => d,
                    Align::Center => d.justify_center(),
                    Align::Right => d.justify_end(),
                })
                .child(element)
        } else {
            div()
                .w_full()
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(cell.color.unwrap_or_else(|| {
                    let p = pal(cx);
                    if cell.muted {
                        p.muted
                    } else {
                        p.ink
                    }
                }))
                .when(cell.mono, |d| d.font_family(theme::FONT_MONO))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(cell.text)
        };
        match &self.grid {
            Some(grid) => grid.cell([row_ix, col_ix], source, content, window, cx),
            None => content.into_any_element(),
        }
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(pt(theme::TEXT_SMALL, cx))
            .text_color(pal(cx).faint)
            .child(self.empty.clone())
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        let source = self.source(row_ix);
        if source >= self.rows || col_ix >= self.columns.len() {
            return String::new();
        }
        (self.cell)(source, col_ix).text.plain_text().to_string()
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, cx: &App) -> Option<SharedString> {
        let text = self.cell_text(row_ix, col_ix, cx);
        (!text.is_empty()).then(|| text.into())
    }
}

/// The table's kept state: gpui-component's own, with this module's
/// delegate.
pub type TableModel = TableState<Rows>;

/// Holds the stock state and passes its events on.
struct Keeper {
    state: Entity<TableModel>,
    _events: Subscription,
}

impl Keeper {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            TableState::new(Rows::new(), window, cx)
                .col_movable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let events = cx.subscribe_in(&state, window, |_, state, event, window, cx| match event {
            TableEvent::SelectRow(view) => {
                let (source, on_select) = state.update(cx, |state, _| {
                    let rows = state.delegate_mut();
                    let source = rows.source(*view);
                    if rows.shown == Some(source) {
                        return (source, None);
                    }
                    rows.shown = Some(source);
                    (source, rows.on_select.clone())
                });
                if let Some(on_select) = on_select {
                    on_select(Some(source), window, cx);
                }
            }
            TableEvent::ClearSelection => {
                let on_select = state.update(cx, |state, _| {
                    let rows = state.delegate_mut();
                    rows.shown.take().and(rows.on_select.clone())
                });
                if let Some(on_select) = on_select {
                    on_select(None, window, cx);
                }
            }
            TableEvent::ColumnWidthsChanged(widths) => {
                let widths: Vec<f32> = widths.iter().map(|w| f32::from(*w)).collect();
                state.update(cx, |state, _| state.delegate_mut().widths = widths);
            }
            TableEvent::DoubleClickedRow(view) => {
                let (source, on_open) = state.read_with(cx, |state, _| {
                    let rows = state.delegate();
                    (rows.source(*view), rows.on_open.clone())
                });
                if let Some(on_open) = on_open {
                    on_open(source, window, cx);
                }
            }
            _ => {}
        });
        Keeper {
            state,
            _events: events,
        }
    }
}

/// Rows and columns that sort and select, drawing only the rows in view.
/// See the [module docs](self).
#[derive(IntoElement)]
pub struct Table {
    edit: Option<crate::widgets::ChangeHandler<Vec<CellEdit>>>,
    id: ElementId,
    columns: Vec<Column>,
    rows: usize,
    cell: CellAt,
    version: Option<u64>,
    selected: Option<Option<usize>>,
    on_select: Option<OnSelect>,
    on_open: Option<OnOpen>,
    height: Option<f32>,
    stripe: bool,
    compact: bool,
    sortable: bool,
    selectable: bool,
    empty: SharedString,
}

impl Table {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Table {
            edit: None,
            id: id.into(),
            columns: Vec::new(),
            rows: 0,
            cell: Rc::new(|_, _| Cell::text("")),
            version: None,
            selected: None,
            on_select: None,
            on_open: None,
            height: Some(200.0),
            stripe: false,
            compact: false,
            sortable: true,
            selectable: true,
            empty: "No rows".into(),
        }
    }

    /// Adds a column, left to right.
    pub fn column(mut self, column: Column) -> Self {
        self.columns.push(column);
        self
    }

    /// All columns at once.
    pub fn columns(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.columns.extend(columns);
        self
    }

    /// How many rows there are and the cell at a row and column. The
    /// closure is asked only for rows in view, and once for every row of
    /// a column when the user sorts by it.
    pub fn rows(mut self, rows: usize, cell: impl Fn(usize, usize) -> Cell + 'static) -> Self {
        self.rows = rows;
        self.cell = Rc::new(cell);
        self
    }

    /// A number the app changes when its data does. A sorted table of
    /// more than a few thousand rows sorts again only when this or the
    /// row count changes; smaller tables follow the data anyway.
    pub fn version(mut self, version: u64) -> Self {
        self.version = Some(version);
        self
    }

    /// The selected row, counted in the app's order. Passing this makes
    /// the selection the app's: the table shows what it is told and
    /// reports clicks through [`Table::on_select`].
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = Some(row);
        self
    }

    /// Called with the row the user picked, counted in the app's order.
    pub fn on_select(
        mut self,
        on_select: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(on_select));
        self
    }

    /// Called when a row is double-clicked.
    pub fn on_open(mut self, on_open: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(on_open));
        self
    }

    /// The height in points, header included. 200 unless told.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(40.0));
        self
    }

    /// Takes all the height its parent gives it.
    pub fn fill(mut self) -> Self {
        self.height = None;
        self
    }

    /// Tints every other row.
    pub fn striped(mut self) -> Self {
        self.stripe = true;
        self
    }

    /// Lower rows, for long lists of numbers.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Turns sorting off whatever the columns say.
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }

    /// Rows cannot be selected: a table to read only.
    pub fn read_only(mut self) -> Self {
        self.selectable = false;
        self
    }

    /// Enable rectangular cell selection in place of row selection.
    /// Double-click or Enter edits a cell. Copy and paste use tab-separated
    /// display text and the callback receives source indices in one batch.
    /// Apply and validate the changes in the backing model.
    pub fn editable(
        mut self,
        edit: impl Fn(Vec<CellEdit>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.edit = Some(Rc::new(edit));
        self
    }

    /// What an empty table says in place of rows.
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_theme(cx);
        let keeper = window.use_keyed_state(self.id.clone(), cx, Keeper::new);
        let state = keeper.read(cx).state.clone();
        let editable = self.edit.is_some();
        let controlled = if editable { Some(None) } else { self.selected };
        let (sortable, selectable) = (self.sortable, self.selectable && !editable);
        state.update(cx, |state, cx| {
            // the header sorts through this module's delegate
            state.sortable = false;
            state.row_selectable = selectable;
            let rows = state.delegate_mut();
            rows.sortable = sortable;
            let reshaped = rows.columns != self.columns;
            if rows.columns.len() != self.columns.len() {
                rows.widths.clear();
            }
            if !sortable {
                rows.sort = None;
            }
            rows.columns = self.columns;
            rows.rows = self.rows;
            let dims = [rows.rows, rows.columns.len()];
            rows.grid = self.edit.map(|handler| {
                let mut grid = rows
                    .grid
                    .take()
                    .unwrap_or_else(|| Grid::new(handler.clone(), window, cx));
                grid.sync(handler, dims);
                grid
            });
            rows.cell = self.cell;
            rows.on_select = self.on_select;
            rows.on_open = self.on_open;
            rows.empty = self.empty;
            if rows.sort.is_some_and(|s| s.0 >= rows.columns.len()) {
                rows.sort = None;
            }
            rows.follow(self.version);
            // the highlight follows its row through a sort, and follows
            // the app when the selection is the app's
            let wanted = match controlled {
                Some(row) => row,
                None => rows.shown,
            }
            .filter(|&row| row < rows.rows);
            rows.shown = wanted;
            let place = wanted.and_then(|row| rows.place(row));
            if reshaped {
                state.refresh(cx);
            }
            if state.selected_row() != place {
                match place {
                    Some(place) => state.set_selected_row(place, cx),
                    None => state.clear_selection(cx),
                }
            }
        });

        let p = pal(cx);
        div()
            .id(self.id)
            .debug_selector(|| TABLE.into())
            .when(editable, |d| {
                let table = state.clone();
                let focus = state
                    .read(cx)
                    .delegate()
                    .grid
                    .as_ref()
                    .expect("installed above")
                    .focus
                    .clone();
                d.track_focus(&focus).capture_key_down(move |e, w, cx| {
                    table.update(cx, |table, cx| grid::key(table, e, w, cx));
                })
            })
            .w_full()
            .map(|d| match self.height {
                Some(height) => d.h(px(height)).flex_none(),
                None => d.h_full().min_h(px(80.0)),
            })
            .skin(Skin::new(px(theme::R_CARD)).edge(px(1.0), p.hairline), cx)
            .overflow_hidden()
            .text_color(p.ink)
            .child(
                DataTable::new(&state)
                    .bordered(false)
                    .stripe(self.stripe)
                    .with_size(if self.compact {
                        Size::XSmall
                    } else {
                        Size::Small
                    }),
            )
    }
}

/// The table colors of the component theme, from the live palette.
struct Look {
    table: Hsla,
    head: Hsla,
    head_text: Hsla,
    hover: Hsla,
    active: Hsla,
    active_border: Hsla,
    even: Hsla,
    row_border: Hsla,
}

impl Look {
    fn now(cx: &App) -> Self {
        let p = pal(cx);
        let accent = theme::accent(cx);
        Look {
            table: p.plot_bg.into(),
            head: p.chip.into(),
            head_text: p.muted.into(),
            hover: p.chip.into(),
            active: fade(accent, 0.2).into(),
            active_border: fade(accent, 0.7).into(),
            even: fade(p.ink, 0.035).into(),
            row_border: p.hairline.into(),
        }
    }

    fn is_set(&self, cx: &App) -> bool {
        let c = &Theme::global(cx).colors;
        c.table == self.table
            && c.table_head == self.head
            && c.table_head_foreground == self.head_text
            && c.table_hover == self.hover
            && c.table_active == self.active
            && c.table_active_border == self.active_border
            && c.table_even == self.even
            && c.table_row_border == self.row_border
    }
}

/// Gives gpui-component's tables the glass colors of the live palette.
///
/// [`Table`] does this by itself before it draws, so an app that only
/// uses [`Table`] never calls it. An app that draws a stock `DataTable`
/// with its own delegate calls it after the palette or the accent
/// changes.
pub fn apply_theme(cx: &mut App) {
    let look = Look::now(cx);
    Theme::update(cx, |th| {
        let c = &mut th.colors;
        c.table = look.table;
        c.table_head = look.head;
        c.table_head_foreground = look.head_text;
        c.table_hover = look.hover;
        c.table_active = look.active;
        c.table_active_border = look.active_border;
        c.table_even = look.even;
        c.table_row_border = look.row_border;
    });
}

fn ensure_theme(cx: &mut App) {
    if !Look::now(cx).is_set(cx) {
        apply_theme(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn numbers(values: &[f64]) -> Vec<Key> {
        values.iter().map(|&v| Key::Number(v)).collect()
    }

    fn texts(values: &[&str]) -> Vec<Key> {
        values
            .iter()
            .map(|&t| Key::Text(SharedString::from(t.to_string())))
            .collect()
    }

    #[test]
    fn numbers_sort_as_numbers_not_as_text() {
        let keys = numbers(&[10.0, 9.0, 100.0, -2.5]);
        assert_eq!(sorted(&keys, false), [3, 1, 0, 2]);
        assert_eq!(sorted(&keys, true), [2, 0, 1, 3]);
    }

    #[test]
    fn text_sorts_without_regard_to_case() {
        let keys = texts(&["beam", "Anchor", "cable", "anchor"]);
        // equal but for case: the capital first, as plain text orders them
        assert_eq!(sorted(&keys, false), [1, 3, 0, 2]);
    }

    #[test]
    fn equal_rows_keep_the_apps_order() {
        let keys = numbers(&[2.0, 1.0, 2.0, 1.0]);
        assert_eq!(sorted(&keys, false), [1, 3, 0, 2]);
        assert_eq!(sorted(&keys, true), [0, 2, 1, 3]);
    }

    #[test]
    fn missing_values_stay_last_either_way_up() {
        let keys = numbers(&[3.0, f64::NAN, 1.0]);
        assert_eq!(sorted(&keys, false), [2, 0, 1]);
        assert_eq!(sorted(&keys, true), [0, 2, 1]);
        let keys = texts(&["b", "", "a"]);
        assert_eq!(sorted(&keys, false), [2, 0, 1]);
        assert_eq!(sorted(&keys, true), [0, 2, 1]);
    }

    #[test]
    fn numbers_come_before_text_in_a_mixed_column() {
        let keys = vec![Key::Text("n/a".into()), Key::Number(4.0), Key::Number(-1.0)];
        assert_eq!(sorted(&keys, false), [2, 1, 0]);
    }

    #[test]
    fn a_sorted_delegate_maps_places_to_the_apps_rows() {
        let data = Rc::new(vec![30.0, 10.0, 20.0]);
        let mut rows = Rows::new();
        rows.columns = vec![Column::new("v").sortable()];
        rows.rows = data.len();
        rows.cell = Rc::new(move |row, _| Cell::value(data[row]));
        assert_eq!(rows.source(0), 0);
        rows.sort = Some((0, false));
        rows.follow(None);
        assert_eq!([rows.source(0), rows.source(1), rows.source(2)], [1, 2, 0]);
        assert_eq!(rows.place(0), Some(2));
        assert_eq!(rows.place(3), None);
        rows.sort = None;
        rows.follow(None);
        assert_eq!(rows.place(0), Some(0));
    }

    #[test]
    fn a_large_sorted_table_waits_for_a_new_version() {
        let mut rows = Rows::new();
        rows.columns = vec![Column::new("v").sortable()];
        rows.rows = ALWAYS_SORT + 1;
        let flip = Rc::new(std::cell::Cell::new(false));
        let seen = flip.clone();
        rows.cell = Rc::new(move |row, _| {
            Cell::value(if seen.get() {
                -(row as f64)
            } else {
                row as f64
            })
        });
        rows.sort = Some((0, false));
        rows.follow(Some(1));
        assert_eq!(rows.source(0), 0);
        flip.set(true);
        rows.follow(Some(1));
        assert_eq!(rows.source(0), 0, "same version: the order is kept");
        rows.follow(Some(2));
        assert_eq!(rows.source(0), ALWAYS_SORT);
    }

    #[test]
    fn values_are_written_the_short_way() {
        assert_eq!(value_text(1.5), "1.5");
        assert_eq!(value_text(-0.25), "-0.25");
        assert_eq!(value_text(12000.0), "12000");
        assert_eq!(value_text(0.0), "0");
        assert_eq!(value_text(-0.00001), "-1.000e-5");
        assert_eq!(value_text(f64::NAN), "–");
        assert_eq!(value_text(2.0e12), "2.000e12");
    }
}
