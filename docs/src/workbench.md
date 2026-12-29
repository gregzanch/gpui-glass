# Signal workbench

Run `cargo run --example workbench` to try these controls together. Each editor reports a new value to its callback. Store it in your view and pass it back on the next draw.

![A selected time interval, signal path, curve, spreadsheet, filtered log and two notifications](images/workbench.webp)

## Measuring and navigating a trace

```rust
use gpui_glass::prelude::*;
let trace = Series::samples("V", 0., 0.5, &[3., 4., 5.]);
let reading = trace.measure([0., 1.]).unwrap();
assert_eq!(reading.delta, [1., 2.]);
assert_eq!(reading.frequency, Some(1.));
```

Pass `MeasurementCursors::new(&trace, self.positions).on_change(cx.bind(|s, x| s.positions = x))` to `Plot::cursors`. Drag A or B. Both snap to samples on the given ordered series. Differences are B minus A. Frequency is 1/|ΔX|, in Hz when x is seconds. Coincident x values have no frequency or slope. RMS counts finite samples including both endpoints, with equal weight per sample. For long recordings use `Series::signal` so measurements use cached summaries.

Put `PlotNavigator::new("overview", &trace, &self.plot)` below a plot with `.state(&self.plot)`. The linear overview spans the trace. Drag an edge to zoom or the middle to pan. For linked plots pass the same `.link_x(&self.link)` to the navigator. The navigation lock keeps the window fixed while the measurement cursors remain available.

`RangeSlider::new("band", "Passband", self.band, spec)` takes two values and a `SliderSpec`. Use `.on_change(cx.bind(|s, band| s.band = band))`. Drag either handle or the fill. Left and Right adjust the low end; add Shift for the high end.

## Graphical editors

```rust
use gpui_glass::prelude::*;
let mut graph = NodeGraph::new(vec![
    Node::new("Source", [0., 0.5]).output("audio"),
    Node::new("Monitor", [1., 0.5]).input("audio"),
]);
assert!(graph.connect((0, 0), (1, 0)));
let track = Track::new("Voice").region("Intro", 1., 3.).keys([1.5, 2.]);
let timeline = Timeline::new(5., vec![track]).unwrap().snap(0.25);
let curve = Curve::new(vec![Knot::new(0., 0.), Knot::new(1., 1.)], Interpolation::Linear).unwrap();
assert_eq!(curve.sample(0.5), 0.5);
```

Each editor takes an ID, a reference to its model and a callback, for example `NodeEditor::new("patch", &self.graph, cx.bind(|s, g| s.graph = g))`.

- **NodeEditor:** Drag blocks to move them. Drag from an output to an input, or click them in that order. Types must match exactly and connections cannot form a cycle. Each input accepts one wire. Click an input alone to unplug it. Enter selects the next block; arrows move it.
- **TimelineEditor:** Drag a region, a key or the ruler. Double-click in a key lane to add a key or on a key to remove it. Left and Right step the playhead. `seek` follows an external clock in seconds without snapping.
- **CurveEditor:** Drag knots or the green Bézier handles. Double-click to add or remove a knot. Left and Right select a knot, Up and Down adjust its height. Coordinates run from zero to one. `Interpolation::Spline` uses adjacent knots to calculate tangents. Bézier handles move vertically at one third of each segment.

## Editing a grid

Add `.editable(callback)` to a [Table](tables-and-trees.md). Cell selection replaces row selection. Drag a rectangle or extend it with Shift-click or Shift-arrows. Cmd/Ctrl+A selects all. Cmd/Ctrl+C copies display text with tabs between columns and newlines between rows. Tabs and line breaks inside cells become spaces. Cmd/Ctrl+V pastes from the top left, clipping at the table edges. Use single-line values without embedded tabs.

Double-click or press Enter to edit. Enter or leaving the input commits; Escape cancels. The callback receives a `Vec<gpui_glass::table::CellEdit>` with zero-based **source** rows, columns and strings. Validate and apply the batch before changing the sort order. Increment the table data version if you use cached sorting.

`MultiSelect::new("channels", "Channels", ["L", "R"], &self.selected, cx.bind(|s, v| s.selected = v))` returns sorted option indices. Type to filter. Select matches changes only the visible choices. Click a chip to remove it.

## Logs and notifications

Create a `LogConsole::new(2000)` entity with `cx.new` and give it a parent with a height. Append with `log.update(cx, |l, cx| l.push(LogLevel::Warn, "Clipping", cx))`. The oldest rows expire at capacity. Search ignores case; Warn+ includes errors. Uncheck Follow to read older events.

Draw a `ToastStack::default()` entity last in a relatively positioned root. `push` returns a handle for `set_progress` and `dismiss`. The newest five messages stay visible for four seconds by default. Set `.timeout(None)` for work that stays until dismissed, or `Some(duration)` for a custom lifetime. An action dismisses its toast before running.

```rust,no_run
use gpui_glass::{prelude::*, feedback::Tone};
fn notify(stack: &Entity<ToastStack>, cx: &mut App) {
    stack.update(cx, |stack, cx| {
        let id = stack.push(Toast::new("Export", Tone::Accent)
            .timeout(None).progress(0.), cx);
        stack.set_progress(id, 0.5, cx);
    });
}
```
