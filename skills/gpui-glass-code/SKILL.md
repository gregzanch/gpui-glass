---
name: gpui-glass-code
description: Write and review the Rust code of desktop apps built with the gpui-glass crate (on gpui and gpui-kit) - picking the right widget, laying out a window, binding controls to state, theming, keyboard shortcuts, saving, and keeping the UI fast. Use when a project depends on gpui-glass or imports gpui_glass, when asked to build or change a window, panel, inspector, plot, table, toolbar or tool with it, to turn a mockup or design file into gpui-glass code, or when such code does not compile or a control does not respond.
---

# gpui-glass-code

gpui-glass gives an app its look, its controls and its window layouts. The app keeps the state.

You have probably seen little or no code that uses this crate, and half remember gpui from another version. So do not write a call from memory. Copy it from the files of this skill, or look it up. Follow the steps in order.

This skill is for apps that use the crate. To change the crate itself, follow the `AGENTS.md` in its repository. To run or screenshot an app, use the `gpui-glass-verify` skill.

## Steps

`$S` stands for the folder this file is in. The `glass` script needs Python 3.

1. **Read the template that is closest to the job**, all of it. It is a whole app that builds, with its tests, and shows how the parts go together. If the job needs parts of two, start from the one with the right window and read those parts in the other.

   | Template | It has |
   | --- | --- |
   | [templates/tiled.rs](templates/tiled.rs) | Fixed sections with dividers, a form with every kind of control, a plot, read-only values, a file that keeps the sizes |
   | [templates/floating.rs](templates/floating.rs) | A 3D scene, panels the user moves, a list with rows of your own, a toolbar, play and step, one-letter keys, Delete |
   | [templates/document.rs](templates/document.rs) | Menus, a tree, a table, work in the background, toasts, undo and redo, a command runner |

2. **A new app: start from it.** `$S/scripts/glass new my-app tiled` makes a folder that builds. Then replace its content bit by bit. In a project that exists, copy the methods you need instead, and check that `Cargo.toml` has `gpui-kit = "1.1"` and `gpui-glass = "1.7"`.
3. **List the parts before writing.** For each thing the user asked for, write down one line of the table [Which part to use](#which-part-to-use). If something has no line there, look in [REFERENCE.md](REFERENCE.md), which has recipes and says which page of the guide to read.
4. **Look up every other name before you use it.** Open [API.md](API.md): it lists the methods of the parts above, in the newest source, which can be ahead of the version your project has. For an older version, or a name that is not there, run this in the project:

   ```sh
   $S/scripts/glass find ToolButton        # its methods, or "There is no such name"
   $S/scripts/glass guide "menu bar"       # where the guide speaks of it
   ```

   If neither has it, it does not exist. Do not try a likely name.
5. **Write one part, then build.** Run `cargo check --all-targets --features test-support` after each part of the window, not once at the end. Fix the first error first, with the table [When it does not compile](#when-it-does-not-compile).
6. **Check the rules**: run `$S/scripts/glass check` in the project and fix what it prints.
7. **Test and finish**: do [Before saying it is done](#before-saying-it-is-done).

## The rules

1. **The view owns every value.** A control shows what it is given and reports a change. Without `on_change` it does not move.
    - Wrong: `SliderRow::new("gain", "Gain", self.gain, spec)`
    - Right: the same with `.on_change(cx.bind_value(|v, gain| v.gain = gain))`
2. **Make handlers with `cx.bind_value` (sliders, number fields), `cx.bind` (all others that report a value) and `cx.press` (buttons).** They redraw for you.
    - Wrong: `chip_button("go", "Go", cx.listener(..), cx)`
    - Right: `chip_button("go", "Go", cx.press(|v| v.go()), cx)`
3. **No color or size as a number, so the theme, the scale and the density work.**
    - Wrong: `.p(px(12.0))` `.bg(rgb(0x222222))`
    - Right: `.p(theme::sizes(cx).space_xl)` `.bg(pal(cx).chip)`
4. **Text sizes and other lengths follow the scale too.**
    - Wrong: `.text_size(px(13.0))` `.w(px(110.0))`
    - Right: `.text_size(pt(theme::TEXT_BODY, cx))` `.w(theme::scaled(110.0, cx))`
5. **Use the crate's part before building one from `div()`.**
    - Wrong: a `div` that is dragged as a slider
    - Right: `SliderRow`
6. **`render` runs up to every frame: it makes no entity, reads no file, works nothing out.**
    - Wrong: `cx.new(..)` or a loop over the data in `render`
    - Right: done in `new` or in the handler that changes the input, kept in a field as an `Rc`
7. **Nothing slow in a handler.**
    - Wrong: `std::fs::read(..)` in a button
    - Right: `cx.background_executor().spawn(..)`, see [Work that takes time](#work-that-takes-time)
8. **An id is unique, and in a list it is made from the item.**
    - Wrong: `("row", index)`
    - Right: `("row", item.id)`
9. **A number has a `Unit`.**
    - Wrong: `format!("{v} Hz")`
    - Right: `SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ)`
10. **The root's children go in this order.**
    - Wrong: the toolbar before the panels
    - Right: scene, `MenuBar`, `Layout` or `Panels`, `Toolbar`, `ToastStack`, `CommandRunner`
11. **A loader keeps the window drawing.**
    - Wrong: a spinner that is always there
    - Right: `.children(running.then(|| feedback::loading_row("busy", "Reading", cx)))`
12. **One import.**
    - Wrong: `use gpui::*;` `use gpui_kit::*;`
    - Right: `use gpui_glass::prelude::*;`

Plain numbers are right in the crate's own setters, such as `Section::size(280.0)` and `Pane::width`: they are design points.

These are not in the prelude and need their path:

```text
gpui_glass::app_layout::LayoutSizes          gpui_glass::panels::PaneContent
gpui_glass::table::Cell                      gpui_glass::viewport::{Gesture, Up}
gpui_glass::controls::Collapsing             gpui_glass::bind::PressHandler
gpui_glass::feedback::Tone                   gpui_glass::debug::{Mark, Marked}
gpui_glass::command_runner                   gpui_glass::menu_bar
gpui_glass::plot::{PlotState, Signal, Waveform, Annotation, MarkerShape}
```

The modules `app`, `widgets`, `controls`, `theme`, `settings`, `feedback`, `motion` and `run` are in the prelude: write `widgets::caption(..)`.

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

Give each part of the window its own method that takes `&self` and `cx: &mut Context<Self>`, and let it return its own type: `Div`, `Table`, `Tree`, `Toolbar`, `Viewport`, not `impl IntoElement`. Keep the domain, such as solvers, files and audio, in modules that do not import gpui.

## Which part to use

`on_change` and `on_click` are made with `cx.bind`, `cx.bind_value` and `cx.press`. Mind which calls end in `cx`.

| For | Write | The handler gets |
| --- | --- | --- |
| A number with a range | `SliderRow::new(id, label, value, spec)` `.on_change(cx.bind_value(..))` | `f64` |
| A number without one | `NumberField::with_unit(id, prefix, value, unit)` `.on_change(cx.bind_value(..))` | `f64` |
| The range of a slider | `SliderSpec::with_unit(min, max, unit)` `.log()` `.step(..)` `.with_default(..)`, or `SliderSpec::new(min, max, format)` | |
| A low and a high end | `RangeSlider::new(id, label, range, spec)` `.on_change(..)` | `[f64; 2]` |
| On or off | `widgets::switch_row(id, label, on, on_change, cx)` | `bool` |
| A tick in a list of options | `controls::checkbox_row(id, label, on, on_change, cx)` | `bool` |
| One of two to five short options | `Segmented::new(id, value, options)` `.on_change(..)`, options `&[(Wave::Sine, "Sine")]` | the option |
| One of many | `widgets::choice_row(id, label, value, options, on_change, cx)`, options `&[String]`, value an index | `usize` |
| The same with the box under its caption | `widgets::choice_block(id, caption, value, options, on_change, cx)` | `usize` |
| Several of many | `MultiSelect::new(id, label, options, selected, change)`, selected `&[usize]` | `Vec<usize>` |
| A line of text | `widgets::text_row(id, label, value, on_change)` `.placeholder(..)`, no `cx` | `String` |
| Several lines | `widgets::text_area_row(id, label, value, rows, on_change)`, no `cx` | `String` |
| A color, as `[u8; 3]` | `color_swatch(id, value, on_change)`, no `cx` | `[u8; 3]` |
| The one main action | `widgets::primary_button(id, label, on_click, cx)` | nothing |
| Any other command | `widgets::chip_button(id, label, on_click, cx)` | nothing |
| A button that is only an icon | `widgets::icon_button(id, icon, diameter, look, on_click, cx)`, `Glyph::Plus`, `26.0`, `ButtonLook::Chip` | nothing |
| A button with a menu of related ones | `SplitButton::new(id, label, on_click)` `.item(label, on_click)`, no `cx` | nothing |
| Words | `widgets::field_label(text, cx)`, `widgets::caption(text, cx)`, `widgets::note(text, cx)`, `widgets::eyebrow(text, cx)` | |
| A value to read | `MetricTile::new(label, value)`, or `readout` in `templates/tiled.rs` | |
| Rows that fold away | `Collapsing::new(id, title)` `.open(open)` `.on_toggle(..)` `.child(..)` | `bool` |
| Rows and columns | `Table::new(id)`, see `templates/document.rs` | `Option<usize>` |
| A hierarchy | `Tree::new(id, items)`, see `templates/document.rs` | `SharedString` |
| A curve | `Plot::new(id)`, see `templates/tiled.rs` | |
| A state in a word | `feedback::badge(text, tone, cx)`, `Tone::{Neutral, Accent, Good, Warn, Danger}` | |
| How far along it is | `controls::progress_row(id, label, fraction)`, 0 to 1, no `cx` | |
| Waiting | `feedback::loading_row(id, label, cx)` | |
| Nothing there | `feedback::empty_state(title)` `.detail(..)`, no `cx` | |
| A message that goes away | `Toast::new(text, tone)` pushed on a `ToastStack`, see `templates/document.rs` | |
| Tools and modes | `Toolbar::new(id)` with `ToolButton::new(id, icon)`, see `templates/floating.rs` | nothing |
| A scene | `Viewport::new(id, camera)`, see `templates/floating.rs` | `&Camera` |
| A simulation's clock | `run::drive(rate, cx, on_steps)`, see `templates/floating.rs`. Its `play` and `toggle` need the window: `press_with` below | |
| The user's scale and density | `InterfaceSettingsPanel::new(id)` | |

For the window: `Layout` with `Section`s when the parts have fixed places, `Panels` over a `PanelLayout` when the user arranges them over a scene, one `GlassPanel::<()>::new(id, width, title)` when there is a single panel.

A value typed into a slider may go past its range. `.strict()` on the `SliderSpec` holds it there, for a fraction or a hard limit. `Segmented` lights none of its options when the value is none of them.

`.disabled(on)` is on `SliderRow`, `NumberField`, `Segmented`, `SplitButton`, `ToolButton`, `Command` and the buttons of `widgets`, where it comes last. Any `div()` with an id has it too. Switches, checkboxes, choices, text rows, `MultiSelect`, `RangeSlider` and `color_swatch` do not: leave the row out, or show its value as text.

Names that are often guessed wrong:

- **Units**: `METER` `SECOND` `HERTZ` `GRAM` `KILOGRAM` `PASCAL` `NEWTON` `JOULE` `WATT` `VOLT` `AMPERE` `KELVIN` `DEGREE` `RADIAN` `PERCENT` (0 to 100) `FRACTION_AS_PERCENT` (0 to 1) `DECIBEL` `NUMBER`. Any other is made: `Unit::new("\u{b0}C").up_to(1)`.
- **Colors** in `pal(cx)`: text `ink` `ink_2` `muted` `faint`; fills `chip` `chip_hover` `segment_on` `quiet` `ground`; lines `hairline` `glass_stroke`; states `live` (green) `warn` `danger` `danger_ink` `blue`. The accent is `accent(cx)`. They are `Rgba`: where gpui wants an `Hsla`, add `.into()`.
- **Sizes** in `theme::sizes(cx)`: gaps `space_xxs` `space_xs` `space_s` `space_m` `space_l` `space_xl`; `panel_pad`; heights `row_h` `control_h` `button_h`; radii `r_control` `r_group`.
- **Icons**, `Glyph::..`: `Plus` `Minus` `Trash` `Search` `Eye` `EyeOff` `Lock` `Unlock` `Play` `Pause` `Stop` `Step` `Reset` `Record` `Pointer` `Move` `Rotate` `Scale` `Hand` `Orbit` `ZoomIn` `Frame` `Pen` `Type` `Comment` `Layers` `Group` `Cube` `Square` `Ellipse` `Ruler` `Crosshair` `Camera` `Gear` `Sliders` `Pin` `Help` `DockTop` `DockBottom`. There are no others, no star and no arrow: for one, use a character such as `"\u{2605}"` in the text.

## A button that needs the window or the context

`cx.press` hands its closure the view alone. To start a task, open a window or update another entity from a button, use this:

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

`cx.listener` does not fit the crate's buttons: it makes a handler that also takes an event. It is right for gpui's own `div().on_click(..)`, for `on_action`, and for `Viewport::on_change`.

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

## When it does not compile

| The error says | Do this |
| --- | --- |
| no method, variant or function named .. | You guessed it. Find the real one in [API.md](API.md) or with `glass find` |
| cannot find type `LayoutSizes`, `Cell`, `Tone`, `Collapsing`, `Gesture` .. | It needs its path: see the list under [The rules](#the-rules) |
| closure takes 3 arguments, but 2 are expected, on a button | It got a `cx.listener`. Use `cx.press`, or `press_with` above |
| expected `Hsla`, found `Rgba` | Add `.into()` |
| missing generics for `PanelLayout`, `Panels` or `GlassPanel` | `PanelLayout<MyPane>` with your enum of panels; `GlassPanel::<()>::new(..)` for a single one |
| type annotations needed, at `.into()` | Name the type: `SharedString::from(text)` |
| cannot borrow `*cx` as mutable more than once | Make the parts one after the other in `let`s, and return `Div`, `Table` or `AnyElement`, not `impl IntoElement` |
| `cx` was moved, or a value of `self` does not live long enough, in a `'static` closure | Clone what the closure needs before it, and `move` the clone in |
| `#[test]`: recursion limit reached | A `use gpui_kit::*;`: import the prelude instead |
| `Anchor` has no variant `Left` | That is gpui's. The one for panels is `PanelAnchor` |

## When it runs but looks or acts wrong

- **A control does not move**: No `on_change`, or it stores somewhere other than what the control is given.
- **A `Table`, `Tree` or `Plot` is 200 points tall, or has no height**: `.fill()` in a parent with a height. In a `Section` add `.no_scroll()`. A `LogConsole` fills its parent by itself and needs the same.
- **One drag of a slider fills the undo history, or saves or solves far too often**: `on_change` of a `SliderRow` is called for every movement of a drag, not once at its end. `NumberField`, `RangeSlider` and `color_swatch` do the same. Change the view's value each time, but add to the history only when the drag has finished. If `$S/scripts/glass find SliderRow` lists `on_change_end`, a slider calls that once at the end. The others have no such call, and nor does a slider in 1.8.0 or older: there, watch for the mouse button going up, as `edit`, `record` and `watch_presses` in `templates/document.rs` do. `History` merges changes less than a second apart, which hides this until someone pauses in a drag. The same goes for writing a file or starting slow work. See [REFERENCE.md](REFERENCE.md#one-undo-step-for-a-drag).
- **The view does not redraw after another entity changed**: `cx.observe(&entity, |_, _, cx| cx.notify()).detach()` in the constructor.
- **Icons are missing, or the font is not Geist**: the app was not started with `GlassApp`.
- **A letter typed in a text box runs a command**: bind keys in the root's `key_context`, and act on bare keys only while the root has the focus: `templates/floating.rs`.
- **A button in a floating panel's header drags the panel** (1.8.0 or older): `.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())` on it.

`troubleshooting.md` in the guide has more.

## Before saying it is done

Do all of these, and say which you could not do:

1. `cargo fmt`
2. `cargo clippy --all-targets --features test-support -- -D warnings`
3. `cargo test --features test-support`, with a test for each control whose effect matters: press it by its label, then check the view. The templates have tests to copy, and `Cargo.toml` needs `test-support = ["gpui-glass/test-support"]` under `[features]`. Without the feature the tests are left out without a word.
4. `$S/scripts/glass check`
5. Read the request again, line by line, and point to the code that does each line.
6. Look at the window with the `gpui-glass-verify` skill, if you have it: at two sizes, and once at 125% with the compact density. A size written as a number shows up there. The driver has no command for scale and density. The app reads them from a variable when it starts, as `look()` in each template does, and `glassctl` hands its variables on to the app:

   ```sh
   GLASS_SETTINGS="1|scale=1.25 density=compact" $G start -- cargo run --features driver
   $G dump                    # says text_scale 1.25 and, under state, density = compact
   $G shot                    # then read the picture (macOS only)
   $G stop
   ```

   `$G` is `glassctl` of that skill. The crate itself does not read `GLASS_SETTINGS`: in an app without `look()`, copy it and call `settings::init(cx, look())` in `setup`. The `density` line comes from the `debug::record` in the template's `render`. Without a window to look at, do the same in a test: [REFERENCE.md](REFERENCE.md#at-another-scale-and-density).

## From a mockup or a design file

Name the part behind each thing in the picture first, with the table above, then write the code. Take the words, the order, the grouping and the ranges from the design. Leave the colors, radii, paddings and row heights to the parts: copying them as numbers gives a picture that does not follow the theme. If the design has something no part matches, build it from the theme's colors and sizes, and say which piece it is.
