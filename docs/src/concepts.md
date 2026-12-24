# How it fits together

A handful of ideas explain most of the library.

## Your view keeps the state

The controls keep no values of their own. You build them on every draw from your state, they show what they are given, and they report what the user did. Your view stores the change and draws again.

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { muted: bool }
# impl Main {
# fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
widgets::switch_row(
    "muted",
    "Muted",
    self.muted,                          // what it shows
    cx.bind(|main, on| main.muted = on), // what a change does
    cx,
)
# }
# }
```

If a control does not move when it is used, its `on_change` is missing or stores to the wrong place. [Binding values](binding.md) covers the handlers.

A few things are awkward to keep in a plain struct because gestures change them on their own: the arrangement of floating panels, dragged divider sizes, a plot's zoom. Those are gpui entities you create once and hand over by reference:

| Entity | Holds |
| --- | --- |
| `Entity<PanelLayout<P>>` | Where the [floating panels](floating-panels.md) sit |
| `Entity<LayoutSizes>` | Divider positions of a [tiled layout](tiled-layouts.md) |
| `Entity<PlotState>` | Zoom, styles and annotations of a [plot](plots.md) |
| `Entity<RunLoop>` | Whether a [simulation](run-loop.md) plays, and its clock |

`LayoutSizes` and `PlotState` are optional. Without them the control remembers the same things under its id for as long as the window is open.

## Ids are names

Every control takes an id, which gpui uses to match it with itself from one draw to the next. An id has to be unique among its siblings and the same on every draw. A row in a list takes an id made from the item, such as `("clip", index)`, and not from its place on screen if the order can change.

## The look is one global

Colors, sizes, the accent, the interface scale and the density live in one gpui global, `theme::Tokens`. Everything that draws reads it through `cx`, which is why many functions take `cx` as their last argument:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
let p = pal(cx); // the palette
div()
    .p(theme::sizes(cx).space_m)               // a size from the density table
    .text_size(pt(theme::TEXT_BODY, cx))       // a text size, scaled
    .text_color(p.ink)
    .bg(p.chip)
    .child("Drawn with the theme")
# }
```

A row of your own that takes its sizes and colors this way follows the user's theme, scale and density without more code. See [Theme](theme.md) and [Scale and density](scale-and-density.md).

## Lengths are design points

A length you pass to a control, such as `Segmented::height(26.0)`, is in design points: what it measures at an interface scale of 100%. The control multiplies it by the scale. For lengths you give gpui yourself, use `theme::sizes(cx)`, `theme::scaled(110.0, cx)` or `pt(13.0, cx)` in place of `px(..)`.

## Saved state is one line of text

Everything worth keeping between runs turns into one line with `to_pref()` and back with `from_pref(..)`: layouts, settings, plots, variables, gradients. The library never touches a file. [Saving and restoring](saving.md) lists them all.

## The scene comes first

gpui paints children in order, so a root view adds the scene, then the panels, then the toolbar:

```rust,ignore
app::root(cx)
    .child(scene)
    .child(panels)
    .child(toolbar)
```

The glass blurs a picture that the scene offers it each frame. Without one the panels are a plain tint. See [Glass and the scene behind it](glass.md).

## What stays with your app

The library knows nothing about files, sound or your domain. These are yours:

- **Panes**: what they are, how wide, and where they start.
- **Saving**: where the lines of text are stored.
- **Sound**: `Player` shows a clip and asks for play and seek; your audio code plays it.
- **Shortcuts**: the toolbar shows a tool's key; your root view decides when a bare key counts.
- **The user guide's address**, for the `?` button in [help tooltips](controls.md#help).
