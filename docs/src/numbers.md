# Sliders and number fields

Two controls edit a number. `SliderRow` is for a value with a natural range. `NumberField` is a small box for a value without one, such as a coordinate. Both can be dragged, typed into and nudged from the keyboard, and both read [units](units.md) and [expressions](expressions.md).

![Sliders and number fields in the widgets example](images/widgets.webp)

## Sliders

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { cutoff: f64 }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
SliderRow::new(
    "cutoff",
    "Cutoff",
    self.cutoff,
    SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ)
        .log()
        .with_default(1000.0),
)
.on_change(cx.bind_value(|main, v| main.cutoff = v))
# }}
```

`SliderSpec` says how the number behaves:

| Method | What it does |
| --- | --- |
| `new(min, max, format)` | A range and a closure that writes the value |
| `with_unit(min, max, unit)` | A range, with the value written and read by a [`Unit`](units.md) |
| `.with_default(value)` | A double click on the rail goes back to this |
| `.log()` | A logarithmic rail. `min` has to be positive |
| `.step(size)` | Dragging stops at multiples of this |
| `.strict()` | A typed value is held to the range and the step |
| `.limits(lo, hi)` | A typed value may go past the rail, but no further than this |

By default a typed value may go past the ends of the rail: the rail covers the usual range, and typing covers the rest. Use `.strict()` where a value outside makes no sense, such as a percentage.

### When a drag ends

A slider calls `on_change` for every movement of a drag. For what should happen once, such as an entry in the undo history, a saved file or a slow calculation, add `on_change_end`:

```rust,no_run
# use gpui_glass::prelude::*;
# use std::time::Instant;
# struct Main { gain: f64, history: History<f64> }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
SliderRow::new("gain", "Gain", self.gain, SliderSpec::with_unit(-60.0, 12.0, Unit::DECIBEL))
    .on_change(cx.bind_value(|main, v| main.gain = v))
    .on_change_end(cx.bind_value(|main, _| {
        main.history.record(main.gain, |_| "Gain".into(), Instant::now());
    }))
# }}
```

It is called when the button comes up, even outside the window, and at once for a typed value, an arrow key or a double click. `on_change` always comes first, with the same value, and still has to store it.

## Number fields

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { x: f64, angle: f64 }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    .child(
        NumberField::with_unit("x", "X", self.x, Unit::METER.milli())
            .prefix_color(theme::AXIS_COLORS[0])
            .on_change(cx.bind_value(|main, v| main.x = v)),
    )
    .child(
        NumberField::with_unit("angle", "", self.angle, Unit::DEGREE)
            .range(0.0, 360.0)
            .step(1.0)
            .snap(45.0)
            .on_change(cx.bind_value(|main, v| main.angle = v)),
    )
# }}
```

The second argument is a prefix drawn inside the box, such as an axis letter.

| Method | What it does |
| --- | --- |
| `.range(min, max)` | The values it may take |
| `.step(size)` | Dragging and the arrows stop at multiples of this |
| `.drag_speed(speed)` | The change for each point dragged. The step unless told, or else 1 |
| `.snap(size)` | What a drag with Cmd or Ctrl held also rounds to |
| `.number_parser(f)` | Read typed numbers your own way |

A number field has no label. Put one beside it with `widgets::field_label("Angle", cx)`.

## Using them

| Input | Slider | Number field |
| --- | --- | --- |
| Drag the value sideways | Changes it | Changes it |
| Drag the rail | Goes to the pointer | |
| Double click the rail | Back to the default | |
| Click the value, or Tab to it | Opens it for typing | Opens it for typing |
| Up and Down | A hundredth of the range | One step |

While dragging or using the arrows, a key changes the pace:

| Held | Pace |
| --- | --- |
| Shift | A tenth: fine |
| Cmd or Ctrl | Ten times: coarse. A number field also rounds to its `snap` |
| Option or Alt | From one mark to the next: the snap, the step, or round numbers |

Enter keeps what was typed and Escape puts the old value back. Text that cannot be read, or has the wrong unit, stays open with the reason under it.

On macOS the pointer hides while a value is dragged and comes back where it started, so the edge of the screen never stops a long drag.

## Disabled

`.disabled(true)` dims either one, ignores the mouse and the keyboard, and takes it out of the tab order.
