# Binding values

A control reports a change to its handler, and your view stores the value and draws again. The `Bind` trait, in the prelude, writes that handler from the one line that stores the value:

```rust,no_run
# use gpui_glass::prelude::*;
struct Main {
    gain: f64,
    muted: bool,
}

# impl Main {
# fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    // a slider or a number field: the new number
    .child(
        SliderRow::new("gain", "Gain", self.gain, SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")))
            .on_change(cx.bind_value(|main, v| main.gain = v)),
    )
    // any other control: whatever it reports
    .child(widgets::switch_row("muted", "Muted", self.muted, cx.bind(|main, on| main.muted = on), cx))
    // a button: nothing to store but the press
    .child(widgets::chip_button("reset", "Reset", cx.press(|main| main.gain = 0.5), cx))
# }}
```

| Method | For | The closure gets |
| --- | --- | --- |
| `bind_value` | `SliderRow`, `NumberField` | The view and an `f64` |
| `bind` | Everything else | The view and what the control reports |
| `bind_with` | A change that needs the window or the context | The view, the value, the window and the context |
| `press` | Buttons | The view |

What the controls report:

| Control | Reports |
| --- | --- |
| `switch_row`, `checkbox_row`, `Collapsing` | `bool` |
| `Segmented`, `Toolbar::modes` | The chosen option |
| `dropdown`, `choice_row`, `choice_block` | The index of the choice |
| `text_row`, `text_area_row` | `String` |
| `color_swatch` | `[u8; 3]` |
| `SliderRow`, `NumberField` | `SliderEdit`; `bind_value` takes the number out of it |
| `Table::on_select` | `Option<usize>`, a row |
| `Tree::on_select` | `SharedString`, an item's id |

## Models other than the view

The same four methods are on any `Entity`, for a control that edits something your view does not own:

```rust,no_run
# use gpui_glass::prelude::*;
struct Audio {
    volume: f64,
}

fn volume(audio: &Entity<Audio>, cx: &App) -> impl IntoElement {
    let spec = SliderSpec::with_unit(0.0, 1.0, Unit::FRACTION_AS_PERCENT);
    SliderRow::new("volume", "Volume", audio.read(cx).volume, spec)
        .on_change(audio.bind_value(|audio, v| audio.volume = v))
}
```

This redraws the views that observe the entity. Call `cx.observe(&audio, |_, _, cx| cx.notify()).detach()` once in the view that shows it.

## Without `Bind`

Every `on_change` takes a plain closure, for a change that goes nowhere near a view:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
let look = settings::get(cx);
SliderRow::new(
    "blur",
    "Blur",
    f64::from(look.blur_radius),
    SliderSpec::new(0.0, 40.0, |v| format!("{v:.0} pt")),
)
.on_change(|edit, _window, cx| settings::change(cx, |s| s.blur_radius = edit.value as f32))
# }
```

A handler made by `Bind` holds its view weakly. A control that outlives the view does not keep it alive, and a change that arrives afterwards is dropped.
