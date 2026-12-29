# Switches, choices, text and buttons

For a read-only number with a label and an optional note, see [Metric tiles](scientific.md#metric-tiles).

These are the rows panels are made of. Stack them in a column with the theme's row gap:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
div().flex().flex_col().gap(theme::sizes(cx).space_s)
# }
```

Numbers have [a page of their own](numbers.md). The handlers below are made with [`Bind`](binding.md).

## On and off

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { muted: bool, damping: bool }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    .child(widgets::switch_row("muted", "Muted", self.muted, cx.bind(|m, on| m.muted = on), cx))
    .child(controls::checkbox_row(
        "damping",
        "Include damping",
        self.damping,
        cx.bind(|m, on| m.damping = on),
        cx,
    ))
# }}
```

## One of a few

`Segmented` shows every option. Its values can be any small type that is `Copy` and `PartialEq`:

```rust,no_run
# use gpui_glass::prelude::*;
#[derive(Clone, Copy, PartialEq)]
enum Wave { Sine, Pulse, Sweep }

# struct Main { wave: Wave }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
Segmented::new(
    "wave",
    self.wave,
    &[(Wave::Sine, "Sine"), (Wave::Pulse, "Pulse"), (Wave::Sweep, "Sweep")],
)
.on_change(cx.bind(|main, wave| main.wave = wave))
# }}
```

`.compact()` sizes it to its labels instead of filling the row, `.height(points)` sets its height, and `.disabled(true)` switches it off.

## One of many

The dropdowns take a list of names and report an index:

| Function | Looks like |
| --- | --- |
| `widgets::choice_row(id, label, value, options, on_change, cx)` | A label with the box beside it |
| `widgets::choice_block(id, caption, value, options, on_change, cx)` | A caption over a full-width box, for long names |
| `widgets::dropdown(id, value, options, on_change, cx)` | The box alone |

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { quality: usize }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
let names = ["Draft", "Good", "Best"].map(String::from);
widgets::choice_row(
    "quality",
    "Quality",
    self.quality,
    &names,
    cx.bind(|main, i| main.quality = i),
    cx,
)
# }}
```

## Text

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { name: String, notes: String }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    .child(
        widgets::text_row("name", "Name", &self.name, cx.bind(|main, text| main.name = text))
            .placeholder("Untitled"),
    )
    .child(widgets::text_area_row(
        "notes",
        "Notes",
        &self.notes,
        3,
        cx.bind(|main, text| main.notes = text),
    ))
# }}
```

The fourth argument of `text_area_row` is how many lines it shows.

## Buttons

| Function | For |
| --- | --- |
| `widgets::primary_button(id, label, on_click, cx)` | The main action in a panel, such as Run or Save. White on deep purple in the default [theme](theme.md) |
| [`SplitButton::new(id, label, on_click)`](split-button.md) | A primary action with an arrow for related commands |
| `widgets::chip_button(id, label, on_click, cx)` | Any other command in words |
| `widgets::icon_button(id, icon, diameter, look, on_click, cx)` | A round icon button. `ButtonLook::Selected` fills it |
| `widgets::tool_button(id, icon, on, on_click, cx)` | A square icon button that is quiet until hovered |

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::icons::Glyph;
use gpui_glass::widgets::ButtonLook;

# struct Main { dirty: bool }
# impl Main { fn run(&mut self) {} fn apply(&mut self) {}
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    .flex()
    .gap(theme::sizes(cx).space_s)
    .child(widgets::primary_button("run", "Run", cx.press(|main| main.run()), cx))
    .child(
        widgets::chip_button("apply", "Apply", cx.press(|main| main.apply()), cx)
            .disabled(!self.dirty),
    )
    .child(widgets::icon_button("rewind", Glyph::Reset, 28.0, ButtonLook::Chip, |_, _| {}, cx))
# }}
```

For a button that a tooltip and a shortcut belong to, use a [`ToolButton`](toolbar.md).

## Colors

`color_swatch` shows a color and opens a picker with a hex field, sliders and ready colors. It has no label:

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { tint: [u8; 3] }
# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
div()
    .flex()
    .items_center()
    .justify_between()
    .child(widgets::field_label("Tint", cx))
    .child(color_swatch("tint", self.tint, cx.bind(|main, rgb| main.tint = rgb)))
# }}
```

## Groups that fold

`Collapsing` is a heading whose rows slide away under it. It remembers whether it is open, unless you say so with `.open(..)` and `.on_toggle(..)`:

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::controls::Collapsing;

# fn f(rows: Div) -> impl IntoElement {
Collapsing::new("solver", "Solver")
    .closed()           // starts folded
    .detail("3 set")    // quiet text at the right
    .child(rows)
# }
```

## Progress

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(done: f32, cx: &App) -> impl IntoElement {
div()
    // from 0 to 1
    .child(controls::progress_row("mesh", "Mesh", done))
    // words in place of the percentage
    .child(controls::progress_row("export", "Export", 0.0).text("waiting"))
    // no end in sight
    .child(controls::progress_row("solve", "Solving", 0.0).busy())
# }
```

For work without a bar, see [Loaders and status](feedback.md).

## Words

| Function | For |
| --- | --- |
| `widgets::eyebrow(text, cx)` | The small uppercase caption over a group of rows |
| `widgets::field_label(text, cx)` | The label of a row you lay out yourself |
| `widgets::caption(text, cx)` | One muted line |
| `widgets::note(text, cx)` | A few lines of explanation |
| `widgets::warn_note(text, cx)` | The same in the warning color |
| `widgets::hairline(cx)` | A thin rule between groups |

For bold or italic words, code or math in any of these, pass a [`RichText`](styled-text.md) in place of the string.

## Help

A `Help` explains a property when the pointer rests on its name:

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { gain: f64 }
const GAIN: Help = Help {
    label: "Gain",
    text: "How much louder the output is than the input.",
    page: "controls.html#gain",
};

# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
SliderRow::new(
    "gain",
    GAIN.label,
    self.gain,
    SliderSpec::new(0.0, 2.0, |v| format!("{v:.2}")),
)
.help(GAIN)
.on_change(cx.bind_value(|main, v| main.gain = v))
# }}
```

`Segmented` has the same `.help(..)`, dropdowns have `help_choice_row`, and any element with an id takes `.help(..)` from the `HelpExt` trait. `widgets::help_label` is a label with help.

If your app has a user guide on the web, say where at startup:

```rust,no_run
gpui_glass::help::set_docs_base("https://example.org/guide");
```

Each tooltip then ends in a `?` button that opens `page` under that address.
