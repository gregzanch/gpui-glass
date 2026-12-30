# Theme

The look is kept in one gpui global, `theme::Tokens`: the palette, the accent, how opaque and blurred the glass is, the interface scale and the sizes. Everything that draws reads it, stock gpui-component controls included, so nothing gets out of step.

## Reading it

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
let p = pal(cx);
div()
    .text_size(pt(theme::TEXT_BODY, cx))
    .text_color(p.ink)
    .bg(p.chip)
    .border_1()
    .border_color(accent(cx))
# }
```

The colors you will use most:

| `pal(cx)` | For |
| --- | --- |
| `ink`, `ink_2`, `muted`, `faint` | Text, from the main color to the quietest |
| `icon` | Icons |
| `ground` | The window behind everything |
| `glass_rgb`, `glass_stroke`, `shadow` | Panels |
| `chip`, `chip_hover`, `quiet` | Fills of buttons, boxes and hovered rows |
| `hairline` | Rules between groups |
| `live`, `warn`, `danger` | States: good, worth a look, failed |
| `blue` | A second data color |
| `plot_bg`, `graticule`, `tick` | Plots of your own |

Text sizes are `TEXT_CAPTION` (11), `TEXT_SMALL` (12), `TEXT_BODY` (13) and `TEXT_TITLE` (15). Fonts are `FONT` (Geist) and `FONT_MONO` (Geist Mono), both bundled with their bold and italic faces. For sizes of rows and gaps, see [Scale and density](scale-and-density.md).

Primary buttons and [split buttons](split-button.md) use white text and icons on deep purple (`#7054D8`) when the accent is the default lavender. With another accent, they use that color and choose a contrasting foreground. For a spinner or other content inside the button, use the second color in `let (fill, ink) = theme::tokens(cx).primary_button_colors();`.

## Changing it

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &mut App) {
theme::update(cx, |t| {
    t.glass_opacity = 0.5;
    t.accent = rgb(0x4fd1e0);
});
# }
```

`update` clamps the values, updates gpui-component's theme to match and redraws every window. To let the user change the look, use [Interface settings](settings.md).

To hear of changes:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &mut App) {
cx.observe_global::<theme::Tokens>(|cx| {
    let _opacity = theme::tokens(cx).glass_opacity;
})
.detach();
# }
```

## Squircle corners

Corners are plain round ones until your app asks for squircles, whose corners ease into the sides:

![The same panel with round corners and with squircles](images/squircle.webp)

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &mut App) {
theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE);
# }
```

Put it in `GlassApp::setup` to start that way. Panels, sections, the toolbar, buttons, tabs, number fields, rows, plots, code blocks and notifications follow it. Nothing changes size or place.

`CornerStyle` has two values to set yourself:

| Field | What it does | `ROUND` | `SQUIRCLE` |
| --- | --- | --- | --- |
| `smoothing` | How far a corner eases into its sides, 0 to 1. Figma's iOS setting is 0.6 | 0 | 1 |
| `scale` | What the design's corner radii are multiplied by, up to 4 | 1 | 4/3 |

Smoothing alone is subtle: on a panel it moves the outline by about half a point, because the middle of the corner stays where it was. The larger radius is what makes the shape easy to see. A `scale` without smoothing gives larger or smaller round corners.

An element of your own takes the live corners with a `Skin`, in place of `.rounded(..)`, `.bg(..)`, a border and `.hover(..)`:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
let p = pal(cx);
div()
    .id("card")
    .p(theme::sizes(cx).panel_pad)
    .skin(
        Skin::new(px(theme::R_CARD))
            .fill(p.chip)
            .hover(p.chip_hover)
            .edge(px(1.0), p.hairline),
        cx,
    )
    .child("Drawn like the rest of the app")
# }
```

Call `.skin(..)` before you add children, and after `.key_stop(cx)`. A fill you put on a panel or a button of the crate with `.bg(..)` keeps round corners. In a canvas, `corners::paint` draws a quad with them, and `corners::path` gives the outline to fill or stroke.

gpui draws round corners itself, and squircles as vector paths, so they cost a little more to draw. Round corners cost what they always did.

Some things stay round:

- Pills, circles and slider rails. They have no straight side for a corner to ease into.
- What gpui-component draws: menus, dropdown lists, popovers, tooltips, text boxes, checkboxes and switches.
- Shadows, the ring of the keyboard focus, and the pictures inside plots. They have the squircle's radius, so they differ from it by a fraction of a point.
- Details with a radius of 5 points or less, such as the zoom lock of a plot and the colors in the picker's grid.

## Color themes

Five presets set the main colors in one go:

| `ThemePreset` | Colors |
| --- | --- |
| `Midnight` | Lavender on blue-black. The default |
| `DeepSea` | Cyan on deep blue |
| `Kelp` | Green on dark teal |
| `Ember` | Orange on warm brown-black |
| `Graphite` | Soft blue on neutral gray |

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::theme::ThemePreset;

# fn f(cx: &mut App) {
settings::change(cx, |s| s.colors = ThemePreset::Kelp.colors());
# }
```

A preset sets the seven colors in `UiRole`: accent, panels, background, text, secondary text, captions and danger. Each can still be changed afterwards. For finer control, set `t.palette` to a `Palette` of your own with `theme::update`.

Every theme is dark. The fills and edges are white at low opacity over the panel color, so a light palette would need other values throughout.
