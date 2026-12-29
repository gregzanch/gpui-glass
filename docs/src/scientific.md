# Scientific plots

Run `cargo run --example scientific`. Select a bearing in the top left plot. The line on the heatmap, the three readouts and the frequency response below follow it. Switch between stems and a histogram to see where the samples came from and how often each level occurred.

![Polar plot, heatmap, response band and stems](images/scientific.webp)

## Polar plots

Each pair is `[bearing in degrees, radius]`. Zero points up, 90° right. Angles increase clockwise. A full circle accepts signed angles too. Trace order follows sample order. To close a curve, repeat the first point one turn later. A missing sample breaks the line.

```rust,no_run
# use gpui_glass::prelude::*;
struct View { bearing: f64 }
# impl View {
fn pattern(&self, cx: &Context<Self>) -> impl IntoElement {
    PolarPlot::new("pattern")
        .semicircle()
        .radial_range(-40., 0.)
        .unit("dB")
        .grid(4, 6)
        .series(Series::new("Level", [
            [-90., -34.], [-45., -12.], [0., 0.], [45., -10.], [90., -35.]
        ]))
        .selected(self.bearing)
        .on_pick(cx.bind(|view, angle| view.bearing = angle))
}
# }
```

The default is a full circle, with radii from 0 to 1. `.radial_range(center, rim)` sets the limits. Values beyond either limit stay on that boundary. `.grid(rings, divisions)` divides the visible arc. `.semicircle()` shows only angles from -90° to 90°.

Hover for each visible trace's nearest sample by angle. The legend toggles traces. With `on_pick`, click inside the plot or Tab to it and use Left and Right for one-degree steps. The callback gets the bearing from 0° up to 360° (exclusive), or the signed bearing on a semicircle. Store it and pass it back with `.selected(...)`. `.interactive(false)` disables these gestures.

## Heatmaps and color scales

`Heatmap::new(x_edges, y_edges, columns, values)` takes a flat grid, left to right with the **bottom row first**. The bounds are the outer edges of the grid. The number of complete rows determines its height. Invalid bounds, an empty grid or a partial row return `None`. Nonfinite cells are transparent.

```rust
use gpui_glass::prelude::*;

let key = ColorScale::new([-40., 0.], Gradient::preset(GradientPreset::Magma))
    .unwrap().unit("dB");
let field = Heatmap::new([0., 3.], [0., 2.], 3, [
    -40., -20., -10.,
    -30.,  -5.,   0.,
]).unwrap().color_scale(key);
assert_eq!(field.value_at([1.5, 1.5]), Some(-5.));
let chart = div().flex().flex_col()
    .child(Plot::new("map").heatmap("Level", &field).y_label("Height (m)"))
    .child(field.scale().clone());
```

Keep the field on the view. Clones share the cells, and the plot reuses its image while the view stays the same. The default scale fits the finite values with Viridis. Share a `ColorScale` across charts to keep colors comparable. Values outside the limits use the nearest end color.

Hover reads the cell and both coordinates. Cells have equal widths and heights in **data units**. Zoom and log axes change their on-screen size. The display samples the cell at each raster pixel's center, up to 2048 pixels per axis. Zoom in to inspect cells narrower than a pixel.

## Bands and spans

Heatmaps, bands and other layers share the [plot's zoom and pan lock](plots.md#what-the-user-can-do).

Use `Band` for a lower and upper curve. Supply `[x, low, high]` in increasing x order. A gap or reversed pair interrupts the fill. Bands contribute to the fit. `Span::x` and `Span::y` highlight intervals without changing it. Both sit behind the traces and accept `.color(...)`.

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::plot::{Band, MarkerShape, Span};
let chart = Plot::new("range")
    .span(Span::x(1., 2., "Gate"))
    .band(Band::new([[0., 2., 4.], [1., 4., 6.], [2., 1., 5.]]))
    .series(Series::new("Mean", [[0., 3.], [1., 5.], [2., 3.]])
        .markers(MarkerShape::Diamond, 4.));
```

## Markers, stems and histograms

Use `.markers(shape, radius)` to keep the line and mark each sample. Add `.points()` for markers alone. The shapes are `Circle`, `Square`, `Diamond`, `Triangle` and `Cross`. The radius is in screen points. Use these builders with explicit samples, including `Series::xy` and `Series::samples`.

```rust,no_run
# use gpui_glass::prelude::*;
let events = Series::new("Events", [[0.1, 3.], [0.8, 2.]]).stems(0.);
let bars = Series::new("Totals", [[1., 4.], [2., 5.]]).bars(0., 0.8);
let counts = Series::histogram("Counts", &[0.2, 0.5, 1., 2.], [0., 2.], 4).unwrap();
let chart = Plot::new("distribution").series(counts);
```

Stems run from the baseline to each sample. Bars take a baseline and full width in x units. Histograms count values in equal bins, ignoring missing values and outliers. A boundary belongs to the bin on its right, except that the final bin includes the range's upper end. Use 1 to 65,536 bins.

## Metric tiles

Use `MetricTile` in a flex row to show one value per tile. Supply the formatted value, including any units or sign.

```rust,no_run
# use gpui_glass::prelude::*;
let tile = MetricTile::new("Bearing", "+25.0°").detail("Selected direction");
```
