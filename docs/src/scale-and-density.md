# Scale and density

Two settings change the size of the interface:

- **Scale**, from 75% to 200%, grows everything in a panel together: text, rows, controls and gaps.
- **Density** says how tightly rows are packed. `Comfortable` is the design's own spacing. `Compact` has shorter rows, smaller controls and tighter gaps, for panels with many rows. Text keeps its size.

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::theme::Density;

# fn f(cx: &mut App) {
settings::change(cx, |s| {
    s.density = Density::Compact;
    s.scale = 1.25;
});
# }
```

Users have both in the [settings panel](settings.md), and the scale on Cmd or Ctrl with `+`, `-` and `0`.

## Rows that follow

Take your sizes from the theme and your own rows follow both settings:

```rust,no_run
use gpui_glass::prelude::*;

/// A label and a value on one line, as tall as a switch row.
fn readout(label: &'static str, value: String, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .h(s.row_h)
        .flex()
        .items_center()
        .justify_between()
        .gap(s.space_m)
        .child(label)
        .child(value)
}
```

| For | Use |
| --- | --- |
| A size in the table below | `theme::sizes(cx).row_h` |
| A length of your own that grows with the scale | `theme::scaled(110.0, cx)` |
| Text | `pt(theme::TEXT_BODY, cx)` |
| A size in design points, to pass to a control | `theme::tokens(cx).metrics.button_h` |

## The table

`theme::Metrics` holds these, in design points:

| Name | Comfortable | Compact | For |
| --- | --- | --- | --- |
| `space_xxs` | 2 | 1 | Between the items of one grouped control |
| `space_xs` | 4 | 3 | Between small buttons that sit together |
| `space_s` | 6 | 4 | Between the rows of a form |
| `space_m` | 8 | 6 | Between the parts of one row |
| `space_l` | 10 | 8 | Between a label and its control |
| `space_xl` | 12 | 8 | Between the sections of a panel |
| `panel_pad` | 14 | 10 | Inside a panel |
| `control_pad` | 14 | 10 | Sideways inside segments and dropdowns |
| `button_pad` | 12 | 9 | Sideways inside a text button or a tab |
| `field_pad` | 8 | 6 | Sideways inside a number field |
| `tab_pad_y` | 5 | 3 | Above and below a tab's label |
| `row_h` | 30 | 24 | A row with a label and a switch |
| `control_h` | 34 | 26 | A dropdown or a square tool button |
| `segment_h` | 32 | 24 | An item of a segmented control |
| `button_h` | 28 | 22 | A text button |
| `field_h` | 26 | 22 | A number field |
| `label_h` | 18 | 16 | The line over a slider's rail |
| `rail_h` | 20 | 16 | The strip a slider is dragged in |
| `handle_r` | 7 | 6 | Radius of a slider's handle |
| `toolbar_h` | 44 | 34 | The toolbar |
| `swatch` | 28 | 22 | A color swatch |
| `r_control` | 7 | 6 | Corners of a control |
| `r_group` | 9 | 7 | Corners of what holds controls |

You can change one with `theme::update(cx, |t| t.metrics.row_h = 22.0)`. It lasts until the user picks the other density.

## What does not scale

Three things follow the density but not the scale, because the floating panel layout counts on their size: the toolbar's height, a floating panel's padding, and the gaps between panels and the window's edge.
