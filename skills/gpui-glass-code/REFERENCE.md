# gpui-glass-code reference

The recipes of [SKILL.md](SKILL.md) that did not fit there, and where the crate's own guide says more. The calls are in [API.md](API.md).

The guide, the examples and the changelog are inside the downloaded crate, for exactly the version the project builds with:

```sh
$S/scripts/glass guide                  # the path of every page
$S/scripts/glass guide "dashed"         # the lines that speak of it
```

They are also at https://gregzanch.github.io/gpui-glass/, for `main`, which can be ahead of your version. Read the page of a part before you use more of it than the templates show. The examples are in `examples/` beside `docs/`.

## Which page to read

| For | Page in `docs/src` | Example |
| --- | --- | --- |
| Starting an app, several windows | `getting-started.md` | `minimal` |
| Who keeps what state | `concepts.md`, `binding.md` | |
| Fixed window parts with dividers | `tiled-layouts.md` | `layout` |
| Panels the user moves, tabs and splits | `floating-panels.md` | `workspace`, `gallery` |
| A picture or scene behind the glass | `glass.md`, `viewport.md` | `frost`, `toolbar` |
| Toolbar, menus, command palette | `toolbar.md`, `menu-bar.md`, `command-runner.md` | `toolbar`, `menu_bar`, `commands` |
| Sliders, fields, units | `numbers.md`, `units.md` | `widgets` |
| `=expressions` and named variables | `expressions.md` | `variables` |
| Switches, choices, text, buttons, help | `controls.md`, `split-button.md` | `widgets` |
| Tab order, disabled controls, shortcuts | `keyboard.md` | `commands` |
| Styled words, code, LaTeX | `styled-text.md` | `text` |
| Curves, annotations, waveforms | `plots.md` | `plots` |
| Markers on samples, bars, bands, heatmaps, polar plots | `scientific.md` | `scientific` |
| Cursors, node, curve and timeline editors, logs, toasts | `workbench.md` | `workbench` |
| Tables and trees | `tables-and-trees.md` | `data` |
| Loaders, badges, empty states; clips; undo | `feedback.md`, `player.md`, `history.md` | `feedback` |
| A simulation, and letting a window rest | `run-loop.md` | `simulation` |
| Colors, sizes, density, the user's settings | `theme.md`, `scale-and-density.md`, `settings.md` | `settings` |
| Icons of your own; motion of your own | `icons.md`, `motion.md` | `icons`, `feedback` |
| What to save, and when | `saving.md` | `workspace` |
| Tests, the driver, the debug dump | `testing.md` | |

## What to know of the calls

- `SliderRow` and `NumberField` report a `SliderEdit`. `cx.bind_value` takes the `f64` out of it; with `cx.bind_with(|view, edit: SliderEdit, window, cx| ..)` it is `edit.value`.
- The options of `choice_row`, `choice_block` and `dropdown` are a `&[String]`, not `&[&str]`. They always show one of them. If the value can also be changed elsewhere, add an option such as "Custom" and point at it when none of the others fits.
- Kept in a field and made with `cx.new(..)` in the constructor: `CommandRunner`, `ToastStack`, `LogConsole`, and, when you save them or change them from code, `PanelLayout`, `LayoutSizes` and `PlotState`. A `CommandRunner`, a `ToastStack` and a `LogConsole` are drawn with `.child(self.toasts.clone())`. `run::drive` hands you an `Entity<RunLoop>` already made.
- To change such an entity: `self.toasts.update(cx, |toasts, cx| { toasts.push(toast, cx); })`. To read it: `self.run.read(cx).playing()`.
- A label, caption, note, badge, button or table cell also takes a `RichText`. Panel titles, tabs, the toolbar, dropdown, segment and tree names and a plot's texts take plain strings.
- A text box shows the value it is given only while it does not have the focus.

## Recipes

### A row of your own

Sizes, text and colors from the theme, so it stays in line with the crate's rows:

```rust
/// A label and a value on one line, as tall as a switch row.
fn readout(label: &'static str, value: String, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .h(s.row_h)
        .flex()
        .items_center()
        .justify_between()
        .gap(s.space_m)
        .child(widgets::field_label(label, cx))
        .child(
            div()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(pal(cx).ink)
                .child(value),
        )
}
```

### Cards or rows of your own that can be pressed

What scrolls and what is pressed needs an id. `Mark` and `Marked` come from `gpui_glass::debug`. For a list, leave out `.flex_wrap()` and stack with `.flex_col()`:

```rust
struct Swatch {
    id: u64,
    name: String,
    color: [u8; 3],
}

/// Cards that wrap onto the next line when the row is full, in an area that
/// scrolls. Give it the height it may take: here all of its parent.
fn cards(swatches: &[Swatch], chosen: Option<u64>, cx: &mut Context<Main>) -> AnyElement {
    if swatches.is_empty() {
        return feedback::empty_state("No colors")
            .detail("Try another word")
            .into_any_element();
    }
    let s = theme::sizes(cx);
    let all: Vec<_> = swatches
        .iter()
        .map(|swatch| card(swatch, chosen == Some(swatch.id), cx))
        .collect();
    div()
        .id("cards") // what scrolls needs an id
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_wrap()
        .content_start()
        .gap(s.space_m)
        .children(all)
        .into_any_element()
}

fn card(swatch: &Swatch, on: bool, cx: &mut Context<Main>) -> AnyElement {
    let (p, s) = (pal(cx), theme::sizes(cx));
    let id = swatch.id;
    let [r, g, b] = swatch.color;
    div()
        .id(("swatch", id))
        .w(theme::scaled(96.0, cx))
        .p(s.space_s)
        .flex()
        .flex_col()
        .gap(s.space_xs)
        .rounded(s.r_group)
        .border_1()
        .border_color(if on { accent(cx) } else { p.hairline })
        .bg(p.chip)
        .hover(|d| d.bg(p.chip_hover))
        .cursor_pointer()
        .on_click(cx.listener(move |main, _, _, cx| {
            main.chosen = Some(id);
            cx.notify();
        }))
        .child(
            div()
                .h(theme::scaled(40.0, cx))
                .rounded(s.r_control)
                .bg(theme::rgb8(r, g, b)),
        )
        .child(
            div()
                .text_size(pt(theme::TEXT_SMALL, cx))
                .text_color(p.ink)
                .truncate()
                .child(swatch.name.clone()),
        )
        .key_stop(cx)
        .mark(Mark::button(swatch.name.clone()).selected(on))
        .into_any_element()
}
```

`cx.listener` is right here because this is gpui's own `on_click`. Not every row of a long list is worth drawing: for thousands, use a `Table`, which draws those in view.

### A part that fills what the others leave

`.fill()` takes the height of its parent. To put fixed rows above or below a table or a plot in one `Section`, give the section `.no_scroll()` and its content this shape:

```rust
/// `rows` at their own height, and `rest` in all that is left.
fn above(rows: Div, rest: impl IntoElement, cx: &App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_xl)
        .child(rows.flex_none())
        .child(div().flex_1().min_h_0().child(rest))
}
```

### Data for a plot

Build the points when the data changes, not when it is drawn. Own the `PlotState` if the zoom, styles and notes should be saved:

```rust
use gpui_glass::plot::PlotState;

struct Response {
    points: Rc<[[f64; 2]]>, // Hz, dB
    plot: Entity<PlotState>,
}

impl Response {
    fn new(saved: &str, cx: &mut Context<Self>) -> Self {
        Response {
            points: Rc::new([]),
            plot: cx.new(|_| PlotState::from_pref(saved).unwrap_or_default()),
        }
    }

    fn set(&mut self, points: Vec<[f64; 2]>, cx: &mut Context<Self>) {
        self.points = points.into();
        cx.notify();
    }

    fn draw(&self) -> Plot {
        Plot::new("response")
            .state(&self.plot)
            .series(Series::shared("Measured", self.points.clone()))
            .log_x()
            .x_label("Frequency (Hz)")
            .y_label("Level (dB)")
            .fill()
    }
}
```

A long recording is a `Signal` in a `Waveform`, also built once.

### Work that shows how far it is

```rust
/// The work, one part at a time, so the row and a Cancel button keep up.
/// To cancel, set `main.working` to `None`: dropping the task stops it.
fn work(main: &mut Main, cx: &mut Context<Main>) {
    const PARTS: u32 = 20;
    main.done = 0.0;
    main.working = Some(cx.spawn(async move |this, cx| {
        for part in 0..PARTS {
            cx.background_executor()
                .spawn(async move { slow(part) })
                .await;
            let told = this.update(cx, |main, cx| {
                main.done = (part + 1) as f32 / PARTS as f32;
                cx.notify();
            });
            if told.is_err() {
                return; // the view is gone
            }
        }
        let _ = this.update(cx, |main, cx| {
            main.working = None;
            cx.notify();
        });
    }));
    cx.notify();
}
```

Draw `controls::progress_row("done", "Reading", self.done)` while `self.working.is_some()`.

### One undo step for a drag

`on_change` of a slider or a number field is called for every movement. The value follows each one. The history gets one entry, when the drag has ended.

In 2.0 and later, `SliderRow` reports when a change ends. Check whether yours has the call: `$S/scripts/glass find SliderRow` lists `on_change_end`. It is called once, with the last value, for a drag and for a typed value or an arrow key:

```rust
struct Main {
    gain: f64,
    history: History<f64>,
}

impl Main {
    fn row(&self, cx: &mut Context<Self>) -> SliderRow {
        let spec = SliderSpec::with_unit(-60.0, 12.0, Unit::DECIBEL);
        SliderRow::new("gain", "Gain", self.gain, spec)
            .on_change(cx.bind_value(|main: &mut Self, value| main.gain = value))
            .on_change_end(cx.bind_value(|main: &mut Self, value| {
                main.gain = value;
                main.history
                    .record(value, |_| "Gain".to_string(), Instant::now());
            }))
    }
}
```

An older slider, a `NumberField`, a `RangeSlider` and `color_swatch` do not say. There the entry is made when the mouse button goes up:

```rust
struct Main {
    gain: f64,
    history: History<f64>,
    /// A mouse button is down, so more changes may follow.
    pressed: bool,
    /// The name of a change that is not in the history yet.
    unrecorded: Option<&'static str>,
}

impl Main {
    /// Every change that can be undone goes through here. A typed value or
    /// an arrow key is recorded at once, a drag when it ends.
    fn edit(&mut self, name: &'static str, change: impl FnOnce(&mut Self)) {
        if self.unrecorded.is_some_and(|other| other != name) {
            self.record();
        }
        change(self);
        self.unrecorded = Some(name);
        if !self.pressed {
            self.record();
        }
    }

    fn record(&mut self) {
        if let Some(name) = self.unrecorded.take() {
            self.history
                .record(self.gain, |_| name.to_string(), Instant::now());
        }
    }

    fn undo(&mut self) {
        self.record();
        if let Some(gain) = self.history.undo() {
            self.gain = *gain;
        }
    }
}

/// Draws nothing. Tells the view when a mouse button goes down or up,
/// wherever the pointer is. Make it a child of the root.
fn watch_presses(cx: &Context<Main>) -> impl IntoElement + use<> {
    let main = cx.entity();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let down = main.clone();
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    down.update(cx, |main, _| main.pressed = true);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    main.update(cx, |main, cx| {
                        main.pressed = false;
                        main.record();
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}
```

With `use std::time::Instant;`. The control calls `main.edit("Gain", |main| main.gain = v)` in its `bind_value`, and `render` has `.child(watch_presses(cx))` on the root. Use `record` in the same way for saving a file or starting slow work after a drag.

### A question before something is lost

```rust
/// A question over the window, as the root's last child but for the command
/// runner. Nothing under it can be pressed.
fn question(cx: &mut Context<Main>) -> Div {
    let buttons = div()
        .flex()
        .justify_end()
        .gap(theme::sizes(cx).space_s)
        .child(widgets::chip_button(
            "keep",
            "Keep",
            cx.press(|main| main.asking = false),
            cx,
        ))
        .child(widgets::primary_button(
            "delete",
            "Delete",
            cx.press(|main| {
                main.asking = false;
                main.parts = 0;
            }),
            cx,
        ));
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::fade(pal(cx).ground, 0.6))
        .child(GlassPanel::<()>::new("ask", 320.0, "Delete all parts?").body(buttons))
}
```

In `render`: `.children(self.asking.then(|| question(cx)))`, made in a `let` before the root.

### Shortcuts

Bind keys in a `key_context` of the root view. A binding with no context is taken before a text box sees the key. A key without Cmd or Ctrl counts only while the root itself has the focus:

```rust
actions!(editor, [Delete, Export]);

const CONTEXT: &str = "Editor";

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Move,
}

const TOOLS: &[(Tool, &str)] = &[(Tool::Select, "V"), (Tool::Move, "G")];

struct Editor {
    focus: FocusHandle,
    tool: Tool,
    parts: usize,
}

/// Call this in `GlassApp::setup`.
fn bind_keys(cx: &mut App) {
    let export = if cfg!(target_os = "macos") {
        "cmd-e"
    } else {
        "ctrl-e"
    };
    cx.bind_keys([
        KeyBinding::new("backspace", Delete, Some(CONTEXT)),
        KeyBinding::new(export, Export, Some(CONTEXT)),
    ]);
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Editor {
            focus,
            tool: Tool::Select,
            parts: 3,
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|editor, _: &Delete, _, cx| {
                editor.parts = editor.parts.saturating_sub(1);
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &Export, _, _| { /* write the file */ }))
            .on_key_down(cx.listener(|editor, e: &KeyDownEvent, window, cx| {
                if !editor.focus.is_focused(window) {
                    return;
                }
                if let Some(tool) = tool_for_key(&e.keystroke, TOOLS) {
                    editor.tool = tool;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(widgets::caption(format!("{} parts", self.parts), cx))
    }
}
```

Give the same actions to the menus and the `CommandRunner`: they read the shortcut from the binding, so it is written once.

### A button in a panel's header

In 1.x, the header starts a drag on any press, so a button there keeps its press to itself. Version 2.0 and later do that for you, and the line does no harm there:

```rust
use gpui_glass::panels::PaneContent;

fn pane(body: Div, add: PressHandler, cx: &App) -> PaneContent {
    let button = widgets::icon_button("add", Glyph::Plus, 26.0, ButtonLook::Chip, add, cx)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    PaneContent::new(body).actions(button)
}
```

A `Section`'s header does not drag and needs none of this.

### Saving

`to_pref()` gives one line of text and `from_pref(&line)` reads it, on `InterfaceSettings`, `PanelLayout`, `LayoutSizes`, `PlotState`, `Variables` and `Gradient`. Read with `.unwrap_or_default()`, since a line can be missing or damaged. (`Gradient` has no default: fall back to a preset.) Save once things settle or when the app quits, not on every step of a drag. `saving.md` has when each one changes.

Use `settings::change` for what the user may choose, such as a color theme, and `theme::update` for a look the app fixes itself.

### A headless test

In the app's `Cargo.toml`: `test-support = ["gpui-glass/test-support"]` under `[features]`. Put the tests in a module behind `#[cfg(all(test, feature = "test-support"))]`, so the app still builds without the feature:

```rust
use gpui_kit::test::TestQueryExt;

/// Press the middle of what has this label.
fn press(label: &str, cx: &mut VisualTestContext) {
    let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_switch_mutes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
    let (view, cx) = cx.add_window_view(|_, _| Main::new());
    cx.run_until_parked();

    press("Muted", cx);

    assert!(view.read_with(cx, |main, _| main.muted));
}
```

```sh
cargo test --features test-support        # without the feature these tests are left out
```

#### At another scale and density

A setting is given to the app at its start. In a running app under the driver that is `GLASS_SETTINGS`, read by `look()` in the templates: see the last list of [SKILL.md](SKILL.md#before-saying-it-is-done). In a test it is `settings::init`:

```rust
/// The window at a scale and a density, given as a saved line.
fn open_at<'a>(
    look: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Main>, &'a mut VisualTestContext) {
    let look = InterfaceSettings::from_pref(look).expect("a line that can be read");
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        settings::init(cx, look);
    });
    let (view, cx) = cx.add_window_view(|_, _| Main::new());
    cx.run_until_parked();
    (view, cx)
}

#[gpui_kit::test]
fn the_controls_fit_at_a_large_scale(cx: &mut TestAppContext) {
    let (_, cx) = open_at("1|scale=1.25 density=compact", cx);
    let section = cx.update(|window, _| window.find("section:controls").bounds());
    for label in ["Cutoff", "Sine", "Pulse", "Muted", "Reset"] {
        let at = cx.update(|window, _| window.find_by_label(label).bounds());
        assert!(section.contains(&at.center()), "{label} is out of its section");
        assert!(at.right() <= section.right(), "{label} is cut off");
    }
}
```

`find` takes `"section:"` and the key of the `Section`. This needs `use gpui_kit::test::{TestQueryExt, TestWindowExt};`.

#### Time and presses

A simulation that plays needs frames:

```rust
/// Lets a playing `RunLoop` run in a test, a tenth of a second a frame. It
/// counts at most 0.25 s for one frame, and takes at most 8 steps in it
/// unless `set_max_steps` says more.
fn play(frames: usize, cx: &mut VisualTestContext) {
    for _ in 0..frames {
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}
```

What the label is, and what a press on it does:

| Control | Label | A press |
| --- | --- | --- |
| Switch, checkbox, button | its words | works it |
| Icon button | its id | works it |
| `Segmented` | the words of one segment | chooses it |
| `choice_row`, `choice_block` | the row's label | opens the menu; then press the option by its words |
| `SliderRow` | the row's label | sets the middle of the range: do not press one just to focus it |
| `text_row` | its placeholder, not its label | puts the cursor there |
| `ToolButton` | its `.label(..)` | works it |
| `Collapsing` | its title | folds it |
| `Toast` | none; its button is `Dismiss`, and an action goes by its words | works it |

- Keys: `cx.simulate_keystrokes("ctrl-z")`, several with spaces between them. Text: `cx.simulate_input("Hall")`, at the cursor. An action: `cx.dispatch_action(Undo)`.
- Change the view from the test with `view.update(cx, |main, cx| { main.level = 1.0; cx.notify(); })`, then `cx.run_until_parked()`.
- An app with floating panels is measured by its first draw. Draw it once more before the first press, as `open` in `templates/floating.rs` does.
- A pressed control takes the keyboard. Before a bare key, give the focus back to the root.
- `find_by_label` fails when two things have the label, and a table's column header counts. Give them different words, or take one from `find_all_by_label`.
- Work on the background executor is done after `cx.run_until_parked()`. For a gpui timer, move the clock first: `cx.executor().advance_clock(duration)`.
- What a plot or a viewport paints is not in the tree. Test the state behind it.
