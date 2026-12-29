# Tables and trees

Both are told what is in them on every draw, and draw only the rows in view.

![A tree, a table and an inspector](images/data.webp)

## Tables

To enter values or paste a rectangle of cells, see [Editing a grid](workbench.md#editing-a-grid).

Name the columns, then give one closure that makes the cell at a row and column:

```rust,no_run
# use gpui_glass::prelude::*;
use std::rc::Rc;
use gpui_glass::table::Cell;

struct Mode { name: String, hz: f64 }

struct Main {
    modes: Rc<Vec<Mode>>,
    chosen: Option<usize>,
}

# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
let modes = self.modes.clone();
Table::new("modes")
    .column(Column::new("Mode").width(140.0).sortable())
    .column(Column::new("Frequency").right().sortable())
    .rows(modes.len(), move |row, col| match col {
        0 => Cell::text(modes[row].name.clone()),
        _ => Cell::number(modes[row].hz, format!("{:.1} Hz", modes[row].hz)),
    })
    .selected(self.chosen)
    .on_select(cx.bind(|main, row| main.chosen = row))
    .fill()
# }}
```

Rows are always counted in your order, whatever the table is sorted by. So `modes[row]` is right in the closure and in `on_select`.

| Cell | Shows |
| --- | --- |
| `Cell::text(text)` | Text, sorted ignoring case |
| `Cell::number(value, text)` | `text`, sorted by `value` |
| `Cell::value(value)` | A number written the short way |
| `Cell::element(element)` | Anything. Add `.sort_number(v)` or `.sort_text(t)` to make it sortable |

`.color(color)` and `.muted()` set a cell's text color.

| Table | What it does |
| --- | --- |
| `.selected(row)` | The selection is yours; without it the table keeps its own |
| `.on_open(f)` | A row was double clicked |
| `.version(n)` | A number that changes with your data. See below |
| `.height(points)`, `.fill()` | A fixed height, or all the parent gives |
| `.striped()`, `.compact()` | Tint every other row; lower rows |
| `.read_only()`, `.unsorted()` | No selection; no sorting |
| `.empty_text(text)` | What an empty table says |

> [!TIP]
> A sorted table of up to a few thousand rows follows your data by itself. A longer one sorts again only when the number of rows or the sort changes. If its values change in place, pass `.version(n)` with a number you raise on each change.

The user clicks a header to sort, again to reverse, and a third time for your order. Header edges drag to change a width, and the arrow keys, Home, End and the page keys move the selection.

## Trees

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::tree::TreeItem;

# struct Main { part: Option<SharedString> }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
Tree::new(
    "parts",
    vec![TreeItem::new("rig", "Test rig")
        .expanded(true)
        .child(TreeItem::new("rig/arm", "Arm"))
        .child(TreeItem::new("rig/base", "Base plate"))],
)
.selected(self.part.clone())
.on_select(cx.bind(|main, id| main.part = Some(id)))
.fill()
# }}
```

An item is an id, a label and children. Open branches and the selection are kept by id, so you can rebuild the items from your model at any time. Ids have to be unique in the whole tree, which is why paths work well.

| Tree | What it does |
| --- | --- |
| `.on_toggle(f)` | A branch was opened or closed |
| `.icon(f)` | An icon before a row's label |
| `.detail(f)` | Quiet text at the right end: a count, a kind |
| `.trailing(f)` | An element at the right end, such as a visibility button |
| `.height(points)`, `.fill()` | A fixed height, or all the parent gives |

`Tree::with_state` takes a state you made with `tree_state(items, cx)`, for reading the selection or scrolling to an item outside a draw.

## Beyond these

`Table` is built on gpui-component's `DataTable`, and `Tree` on gpui-kit's `TreeState`. For fixed columns, cell selection or rows loaded on demand, write a `TableDelegate` for `DataTable` yourself. `table::apply_theme(cx)` gives it the same colors.
