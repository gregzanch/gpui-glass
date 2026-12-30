---
name: gpui-glass-code
description: Write and review the Rust code of desktop apps built with the gpui-glass crate (on gpui and gpui-kit) - picking the right widget, laying out a window, binding controls to state, theming, keyboard shortcuts, saving, and keeping the UI fast. Use when a project depends on gpui-glass or imports gpui_glass, when asked to build or change a window, panel, inspector, plot, table, toolbar or tool with it, to turn a mockup or design file into gpui-glass code, or when such code does not compile or a control does not respond.
---

# gpui-glass-code

gpui-glass gives an app its look, its controls and its window layouts. The app keeps the state. Most wrong code comes from three habits: guessing a signature, keeping a value inside a control, and writing a color or a size as a number. The rules below are about those.

This skill is for apps that use the crate. To change the crate itself, follow the `AGENTS.md` in its repository. To run, drive or screenshot an app, use the `gpui-glass-verify` skill.

## Before writing: read the version you have

The crate changes often, and what you remember of it may be older than the project. Its own guide, examples and changelog are inside the downloaded crate, for exactly the version the project builds with:

```sh
GLASS=$(dirname "$(cargo metadata --format-version 1 | python3 -c \
  'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"]=="gpui-glass"))')")
ls "$GLASS/docs/src" "$GLASS/examples"         # the guide, a page for each part, and the example apps
grep -rn "pub fn choice_row" -B6 -A10 "$GLASS/src"   # a signature, with what its comment promises
```

- Read the guide page of every part you are about to use. [REFERENCE.md](REFERENCE.md) says which page that is and lists the calls.
- Never write a call from memory. If a name is not in `$GLASS/src`, it does not exist in this version: look for the current one, or raise the version in `Cargo.toml` and say so.
- A name added in 1.7 needs `gpui-glass = "1.7"`, not `"1.0"`. The changelog says when each came.

A new app needs `gpui-kit = "1.1"` beside `gpui-glass`, and Rust 1.100 or later.

## The shape of an app

```rust
use std::rc::Rc;

use gpui_glass::prelude::*;
use gpui_glass::table::Cell;

#[derive(Clone, Copy, PartialEq)]
enum Wave {
    Sine,
    Pulse,
}

struct Run {
    name: String,
    peak_db: f64,
}

/// The view: everything the window shows is a field here.
struct Main {
    cutoff: f64, // Hz
    wave: Wave,
    muted: bool,
    runs: Rc<Vec<Run>>, // shared with the table, not copied on every draw
    chosen: Option<usize>,
}

impl Main {
    fn new() -> Self {
        Main {
            cutoff: 1000.0,
            wave: Wave::Sine,
            muted: false,
            runs: Rc::new(Vec::new()),
            chosen: None,
        }
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "cutoff",
                    "Cutoff",
                    self.cutoff,
                    SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ)
                        .log()
                        .with_default(1000.0),
                )
                .on_change(cx.bind_value(|main, v| main.cutoff = v)),
            )
            .child(
                Segmented::new(
                    "wave",
                    self.wave,
                    &[(Wave::Sine, "Sine"), (Wave::Pulse, "Pulse")],
                )
                .on_change(cx.bind(|main, wave| main.wave = wave)),
            )
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                cx.bind(|main, on| main.muted = on),
                cx,
            ))
            .child(widgets::chip_button(
                "reset",
                "Reset",
                cx.press(|main| main.cutoff = 1000.0),
                cx,
            ))
    }

    fn table(&self, cx: &mut Context<Self>) -> Table {
        let runs = self.runs.clone();
        Table::new("runs")
            .column(Column::new("Run").sortable())
            .column(Column::new("Peak").right().sortable())
            .rows(runs.len(), move |row, col| match col {
                0 => Cell::text(runs[row].name.clone()),
                _ => Cell::number(runs[row].peak_db, format!("{:.1} dB", runs[row].peak_db)),
            })
            .selected(self.chosen)
            .on_select(cx.bind(|main, row| main.chosen = row))
            .empty_text("No runs yet")
            .fill()
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(
            Layout::row("app")
                .child(
                    Section::new("controls")
                        .title("Controls")
                        .size(280.0)
                        .content(self.controls(cx)),
                )
                .child(
                    Section::new("runs")
                        .title("Runs")
                        .no_scroll() // the table scrolls itself
                        .content(self.table(cx)),
                ),
        )
    }
}

fn main() {
    GlassApp::new("Filter")
        .setup(|cx| settings::init(cx, InterfaceSettings::default()))
        .run(|_, _| Main::new());
}
```

Give each part of the window its own method that takes `&self` and `cx`, and let it return its own type (`Div`, `Table`, `Toolbar`). Keep the domain, such as solvers, files and audio, in modules that do not import gpui.

## The rules

1. **The view owns every value.** A control shows what it is given and reports a change. It has no value to read back. Without `on_change` it looks right and does nothing.
2. **Write handlers with `Bind`.** `cx.bind_value` for `SliderRow` and `NumberField`, `cx.bind` for everything else that reports a value, `cx.press` for buttons, `cx.bind_with` when the change needs the window or the context. They redraw for you and hold the view weakly. The same methods are on any `Entity`.
3. **No literal look.** Colors come from `pal(cx)` and `accent(cx)`, gaps and heights from `theme::sizes(cx)`, text sizes from `pt(theme::TEXT_BODY, cx)`, other lengths from `theme::scaled(110.0, cx)`. A `px(..)` or `rgb(..)` in a view ignores the user's theme, scale and density. The exception is a length passed to one of the crate's own setters, such as `Section::size(280.0)`: a plain number of design points.
4. **Use the crate's part before making one.** Look in the table below, then in gpui-component (`gpui_kit::component`), and only then build your own from `div()`.
5. **Create once, draw often.** `render` runs on every change and up to every frame. Entities (`cx.new`), `Signal`, `Peaks`, `Heatmap`, parsed files and anything that loops over the data belong in the constructor or in the handler that changes them, kept in an `Rc`. `render` only hands them over. When a result follows from several inputs, let every handler that changes one call the same method, which works the result out again.
6. **Never block a draw or a handler.** Files, solvers and decoding go to the background executor: see [Work that takes time](#work-that-takes-time).
7. **Ids are names.** Unique among siblings and the same on every draw. In a list, make them from the item (`("clip", clip.id)`), not from its place on screen. Two controls that move together share an id.
8. **Numbers have units.** Give a slider or field a `Unit` rather than a closure that adds the text, so "12 cm" can be typed. The range, the step and the model stay in the model's unit: say which in the field's comment.
9. **Paint in order.** Children of the root: the scene, then the `Layout` or `Panels`, then the `Toolbar`, then a `ToastStack`, then a `CommandRunner`.
10. **Let it rest.** Draw a loader or `motion::phase` only while the work runs, and ask for animation frames only while something moves. Otherwise the app never goes idle.

Import `gpui_glass::prelude::*` and nothing else from gpui. It holds gpui, the common names and the modules `app`, `widgets`, `controls`, `theme`, `settings`, `feedback`, `motion`, `run`, `frost` and `variables`. The rest is reached by path under `gpui_glass`. The ones most often needed: `table::Cell`, `plot::{PlotState, Signal, Waveform, Annotation, MarkerShape}`, `controls::Collapsing`, `feedback::Tone`, `panels::PaneContent`.

## Which part to use

| To show or ask for | Use |
| --- | --- |
| A number with a natural range | `SliderRow` |
| A number without one: a coordinate, an angle | `NumberField` beside a `widgets::field_label` |
| A low and a high end | `RangeSlider` |
| On or off | `widgets::switch_row`; `controls::checkbox_row` in a list of options |
| One of two to five short options | `Segmented` |
| One of many, or long names | `widgets::choice_row`, `widgets::choice_block` |
| Several of many | `MultiSelect` |
| Text | `widgets::text_row`, `widgets::text_area_row` |
| A color | `color_swatch` |
| The one main action of a panel | `widgets::primary_button`, at most one in sight |
| Any other command | `widgets::chip_button`; related ones behind a main one: `SplitButton` |
| Tools and modes | `Toolbar` with `ToolButton`s |
| A value to read, not change | `MetricTile`, or your own row (REFERENCE.md) |
| Rows and columns; a hierarchy | `Table`; `Tree` |
| A curve, a recording, a clip to play | `Plot`; `Waveform`; `Player` |
| Progress, waiting, nothing there, a state in a word | `controls::progress_row`, `feedback::loading_row`, `feedback::empty_state`, `feedback::badge` |
| A message that goes away; a log | `ToastStack`; `LogConsole` |
| Rows that fold away | `controls::Collapsing` |
| A scene to orbit; a simulation's clock | `Viewport`; `run::drive` |

For the window itself: `Layout` and `Section` when the parts have fixed places, `Panels` over a `PanelLayout` when the user arranges them over a scene, one `GlassPanel` when there is a single panel.

## A button that needs the window or the context

`cx.press` hands its closure the view alone. To open a window, start a task or update another entity from a button, use this:

```rust
use gpui_glass::bind::PressHandler;

/// `cx.press` for an action that also needs the window and the context.
fn press_with<V: 'static>(
    cx: &Context<V>,
    act: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> PressHandler {
    let run = cx.bind_with(move |view, (), window, cx| act(view, window, cx));
    Box::new(move |window, cx| run((), window, cx))
}
```

`cx.listener` does not fit the crate's buttons: it makes a handler that also takes an event. It is right for gpui's own `div().on_click(..)`, for `on_action`, and for `Viewport::on_change`, which reports a `&Camera`.

## Work that takes time

```rust
struct Solver {
    result: Option<Rc<Vec<f64>>>,
    running: Option<Task<()>>, // dropping the task cancels it
}

impl Solver {
    fn solve(&mut self, input: Vec<f64>, cx: &mut Context<Self>) {
        self.running = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { heavy(&input) })
                .await;
            // the view may be gone by now
            let _ = this.update(cx, |solver, cx| {
                solver.result = Some(Rc::new(result));
                solver.running = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}
```

Show `feedback::loading_row` while `running.is_some()`. Keep the last result on screen until the new one is there.

## When it goes wrong

| What you see | Why |
| --- | --- |
| A control does not move | No `on_change`, or it stores somewhere other than what the control is given |
| An error about taking 2 and 3 arguments, on a button | It was given a `cx.listener`, or a closure with an event. Use `cx.press`, or `press_with` above |
| "cannot borrow `*cx` as mutable more than once" when two helpers' results are kept in variables | In edition 2024 `-> impl IntoElement` holds on to `cx`. Return the type itself (`Div`, `Table`) or `AnyElement` |
| `#[test]`: "recursion limit reached" | A `use gpui_kit::*;`. Import the prelude instead |
| `Anchor` has no variant `Left` | That is gpui's. The one for panels is `PanelAnchor` |
| No method `disabled` | Switches, checkboxes, dropdowns, text rows, `MultiSelect`, `RangeSlider` and `color_swatch` have no disabled state. Leave the row out, or show its value as text |
| A `Table`, `Tree`, `Plot` or `LogConsole` is 200 points tall, or has no height | `.fill()` in a parent with a height. In a `Section` add `.no_scroll()` |
| The view does not redraw after another entity changed | `cx.observe(&entity, \|_, _, cx\| cx.notify()).detach()` in the constructor |
| Icons are missing, or the font is not Geist | The app was not started with `GlassApp`. See "Without `GlassApp`" in `getting-started.md` |
| A letter typed in a text box runs a command | Bind keys in the root's `key_context`, and act on bare keys only while the root has the focus. See REFERENCE.md |

`troubleshooting.md` in the guide has more.

## Before saying it is done

1. `cargo fmt`, then `cargo clippy --all-targets --features test-support -- -D warnings` and `cargo test --features test-support`, with that feature set up as in REFERENCE.md. Without it the headless tests do not compile, or are skipped without a word.
2. A headless test for each control whose effect matters: press it by its label, then check the view. REFERENCE.md has one to copy.
3. Look at it, with the `gpui-glass-verify` skill: at two window sizes, and once at 125% with the compact density (`InterfaceSettings::from_pref("1|scale=1.25 density=compact")`). A literal size shows up there.
4. Reach every control with Tab. A pressable `div()` of your own needs an id and `.key_stop(cx)`, and `.mark(..)` so tests and screen readers can name it.

## From a mockup or a design file

Name the part behind each thing in the picture first, with the table above, then write the code. Take the words, the order, the grouping and the ranges from the design. Leave the colors, radii, paddings and row heights to the parts: copying them as numbers gives a picture that does not follow the theme. If the design has something no part matches, build it from tokens, and say which piece it is.
