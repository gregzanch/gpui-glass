# Gradients

A `Gradient` is a list of color stops from 0 to 1, for coloring a picture by a value. It is plain data, with no window in it.

```rust
use gpui_glass::gradient::{Gradient, GradientPreset};

let mut gradient = Gradient::preset(GradientPreset::Viridis);

// a color for each byte of a picture
let table = gradient.table(256);
assert_eq!(table.len(), 256);

// or one value at a time
let _rgb = gradient.color_at(0.4);

// the edits of an editor
if let Some(stop) = gradient.add(0.5) {
    gradient.recolor(stop, [255, 255, 255]);
}
gradient.reverse();

// one line of text to save
let line = gradient.to_pref();
assert_eq!(Gradient::from_pref(&line), Some(gradient));
```

`gradient_bar(&gradient)` draws it as a bar as wide as its container, for a color key beside the picture. `.height(points)` and `.radius(points)` shape it.

| Preset | Colors |
| --- | --- |
| `Thermal` | Dark blue through teal and yellow to orange |
| `Deep` | Near black through blues to pale cyan |
| `Viridis` | Purple through green to yellow. Even to the eye, and readable without color vision |
| `Magma` | Black through purple and orange to pale yellow |
| `Diverging` | Blue and red either side of a dark middle, for values about zero |
| `Gray` | Dark to light |

A gradient has 2 to 12 stops. `move_stop` returns the stop's new index, since it can pass its neighbors.
