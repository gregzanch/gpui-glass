# gpui-glass

The look and the building blocks of a desktop app whose controls float as dark glass panels over a full-window scene, for [gpui](https://www.gpui.rs) through [gpui-kit](https://crates.io/crates/gpui-kit) 0.12.

It started as the `ui` module of beluga's app (`crates/fdtd-ui`), which now uses it as a dependency. Nothing in it knows about that app: no simulation types, no pane names, no environment variables, no addresses.

## What is in it

| Module | What it gives you |
| --- | --- |
| `theme` | Design tokens (colors, radii, type sizes), the live palette (`pal()`), the accent, glass opacity and blur, interface scale, five color themes, and the bundled Geist fonts (`install`). |
| `glass` | `glass()` and `frosted_glass()` containers, and `GlassPanel`: a floating panel with a header, tabs, pin, minimize and close, a scrolling body, a split lower section and resize grips. |
| `layout` | `PanelLayout<P>`: where the panels sit and the gestures that change it: move, merge into tabs, split, tear a tab out, resize, pin in place, pin a pane to something. Saved to and read from one line of text. You describe your panes with the `Pane` trait. |
| `frost` | The frosted backdrop. gpui cannot blur what is under an element, so the view behind the panels offers its picture each frame (`frost::offer`) and the panels paint a blurred copy, made on a worker thread. |
| `widgets` | The rows panels are built from: `SliderRow` (drag, click to type a value or an `=expression`, linear or log), `NumberField` (scrubs), `switch_row`, `Segmented`, `text_row`, `text_area_row`, `dropdown`, `choice_row`, `icon_button`, `chip_button`, captions and notes. |
| `color_picker` | `color_swatch`: a swatch that opens a picker (hex, hue, saturation, lightness, ready colors). |
| `help` | `Help` and `.help(..)`: a tooltip that explains a property and, once `set_docs_base` is called, ends in a `?` button that opens the property's page of your user guide. |
| `icons` | `Glyph` (29 stroke icons), `stroke_icons!` to declare your own set, and `Assets`, the asset source that serves them. |
| `hide`, `rest`, `pointer` | Hold-to-hide for the interface, resting a window that shows a still picture, and hiding the pointer while a number is scrubbed (macOS). |

## Using it from another project

Keep this repository next to your app's checkout and depend on it by path:

```toml
[dependencies]
gpui-kit = "0.12"
gpui-glass = { path = "../gpui-glass" }
```

The path is relative to your app's `Cargo.toml`; adjust it for nested crates.
Once you host this repository, a Git dependency can use its remote URL instead.

This repository pins Rust 1.100, as required by gpui-kit 0.12. It builds independently
of beluga and does not need beluga's patched `gpui-pre-apple`; that patch is only
for the app's zero-copy scene picture on macOS.

Start the app with the crate's assets, then call `init` once:

```rust
use gpui_kit::*;

gpui_kit::application()
    .with_assets(gpui_glass::icons::Assets::new())
    .run(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        // open a window; build its views from gpui_glass::glass and ::widgets
    });
```

Describe your panes, and the layout does the rest:

```rust
use gpui_glass::layout::{Anchor, Pane, PanelLayout};

#[derive(Clone, Copy, Debug, PartialEq)]
enum MyPane {
    Files,
    Details,
}

impl Pane for MyPane {
    const FIXED: &'static [Self] = &[MyPane::Files, MyPane::Details];

    fn width(self) -> f32 {
        280.0
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            MyPane::Files => "files",
            MyPane::Details => "details",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
        vec![
            (vec![MyPane::Files], Anchor::Left(0)),
            (vec![MyPane::Details], Anchor::Right(0)),
        ]
    }
}

let layout = PanelLayout::<MyPane>::default();
let saved = layout.to_pref(); // one line, for your settings file
```

`examples/gallery.rs` is a whole small app built this way: three panels over a picture, with sliders, a number field, a switch, segmented controls, a color swatch, help tooltips and a theme switch.

```bash
cargo run -p gpui-glass --example gallery
```

## What stays with your app

- **Your panes.** Their widths, their names in the saved layout and where they start (`Pane`). A migration hook (`Pane::migrate`) lets a layout line saved by an older version of your app still read.
- **Your icons.** Declare them with `stroke_icons!` and add the set to `Assets`.
- **The picture behind the panels.** Offer it to `frost::offer` from the view that draws it.
- **Your user guide's address** (`help::set_docs_base`). Without one, help tooltips show their text and no `?` button.
- **Expressions.** `SliderRow::expression` and `NumberField` take a parser callback; the crate has no expression language of its own.
- **Saving.** `PanelLayout::to_pref` and `theme::UiColors` give you values to store; where they are stored is yours.

## Tests

```bash
cargo test -p gpui-glass                           # models, tokens, icons, layout
cargo test -p gpui-glass --features test-support   # also the widgets, in gpui's headless windows
```

`test-support` turns on gpui-kit's feature of the same name. An app that tests its own views in headless windows turns it on the same way.

## License

GPL-2.0-or-later, like beluga. The Geist fonts in `assets/fonts` are under the SIL Open Font License (`assets/fonts/OFL.txt`).
