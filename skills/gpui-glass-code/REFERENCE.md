# gpui-glass-code reference

`$GLASS` is the crate's folder, found as [SKILL.md](SKILL.md) shows. Its guide is in `$GLASS/docs/src`, and also at https://gregzanch.github.io/gpui-glass/ (for `main`, which can be ahead of your version).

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

## Calls

The argument order is easy to get wrong: some calls end in `cx` and some take none. `on_change` and `on_click` are the handlers that `Bind` makes.

### Functions that end in `cx`

| Call | The handler gets |
| --- | --- |
| `widgets::switch_row(id, label, on, on_change, cx)` | `bool` |
| `controls::checkbox_row(id, label, on, on_change, cx)` | `bool` |
| `widgets::dropdown(id, value, options, on_change, cx)` | `usize`, the index |
| `widgets::choice_row(id, label, value, options, on_change, cx)` | `usize` |
| `widgets::help_choice_row(id, help, value, options, on_change, cx)` | `usize` |
| `widgets::choice_block(id, caption, value, options, on_change, cx)` | `usize` |
| `widgets::primary_button(id, label, on_click, cx)` | nothing |
| `widgets::chip_button(id, label, on_click, cx)` | nothing |
| `widgets::icon_button(id, icon, diameter, look, on_click, cx)` | nothing |
| `widgets::tool_button(id, icon, on, on_click, cx)` | nothing |
| `widgets::eyebrow(text, cx)` | |
| `widgets::field_label(text, cx)` | |
| `widgets::caption(text, cx)` | |
| `widgets::note(text, cx)` | |
| `widgets::warn_note(text, cx)` | |
| `widgets::help_label(id, help, cx)` | |
| `widgets::hairline(cx)` | |
| `feedback::badge(text, tone, cx)` | |
| `feedback::live_badge(id, text, tone, cx)` | |
| `feedback::loading_row(id, label, cx)` | |
| `glass::glass(radius, cx)` | |
| `glass::frosted_glass(radius, cx)` | |

The options of a dropdown are a `&[String]`. It always shows one of them. If the value it sets can also be changed elsewhere, add an option such as "Custom" and point `value` at it when none of the others fits.

### Calls that take no `cx`

| Call | The handler gets |
| --- | --- |
| `SliderRow::new(id, label, value, spec)` then `.on_change(..)` | `SliderEdit`; `bind_value` takes the `f64` out |
| `NumberField::with_unit(id, prefix, value, unit)` then `.on_change(..)` | `SliderEdit`, the same |
| `RangeSlider::new(id, label, range, spec)` then `.on_change(..)` | `[f64; 2]` |
| `Segmented::new(id, value, options)` then `.on_change(..)` | the option; options are `&[(T, &str)]` |
| `MultiSelect::new(id, label, options, selected, change)` | `Vec<usize>`, sorted |
| `widgets::text_row(id, label, value, on_change)` | `String` |
| `widgets::text_area_row(id, label, value, rows, on_change)` | `String` |
| `color_picker::color_swatch(id, value, on_change)` | `[u8; 3]` |
| `SplitButton::new(id, label, on_click)` then `.item(label, on_click)` | nothing |
| `ToolButton::new(id, icon)` then `.on_click(..)` | nothing |
| `Toolbar::new(id)` then `.modes(id, value, options, on_change)` | the option |
| `Collapsing::new(id, title)` then `.on_toggle(..)` | `bool` |
| `Table::new(id)` then `.on_select(..)` | `Option<usize>`, a row in your order |
| `Tree::new(id, items)` then `.on_select(..)` | `SharedString`, the item's id |
| `Viewport::new(id, camera)` then `.on_change(cx.listener(..))` | `&Camera` |
| `Player::new(id, peaks, duration_s)` then `.on_seek(..)` | `f64`, seconds |
| `NodeEditor::new(id, graph, change)` | a new `NodeGraph` |
| `CurveEditor::new(id, curve, change)` | a new `Curve` |
| `TimelineEditor::new(id, model, change)` | a new `Timeline` |
| `controls::progress_row(id, label, fraction)` | |
| `feedback::spinner(id)` | |
| `feedback::empty_state(title)` | |
| `feedback::skeleton(id)` | |
| `MetricTile::new(label, value)` | |
| `Plot::new(id)`, `PolarPlot::new(id)`, `Waveform::new(id)` | |
| `GlassPanel::new(id, width, title)` | |

Kept in the view and made with `cx.new(..)` in its constructor: `CommandRunner`, `ToastStack`, `LogConsole`, and, when you save them or change them from code, `PanelLayout`, `LayoutSizes` and `PlotState`. `run::drive` hands you an `Entity<RunLoop>` already made.

`.disabled(on)` is on `SliderRow`, `NumberField`, `Segmented`, `SplitButton`, `ToolButton` and, through `Pressable`, on the buttons and any `div()` with an id. Call it last.

A `GlassPanel` without tabs is written `GlassPanel::<()>::new(..)`.

A label, caption, note, badge, button or table cell also takes a `RichText`. Panel titles, tabs, the toolbar, dropdown, segment and tree names and a plot's texts take plain strings.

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

The header starts a drag on a press, so a button there keeps its press to itself:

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

What the label is, and what a press on it does:

| Control | Label | A press |
| --- | --- | --- |
| Switch, checkbox, button | its words | works it |
| Icon button | its id | works it |
| `Segmented` | the words of one segment | chooses it |
| `choice_row`, `choice_block` | the row's label | opens the menu; then press the option by its words |
| `SliderRow` | the row's label | sets the middle of the range: do not press one just to focus it |
| `text_row` | its placeholder, not its label | puts the cursor there |

- `find_by_label` fails when two things have the label, and a table's column header counts. Give them different words, or take one from `find_all_by_label`.
- Work on the background executor is done after `cx.run_until_parked()`. For a gpui timer, move the clock first: `cx.executor().advance_clock(duration)`.
- What a plot or a viewport paints is not in the tree. Test the state behind it.
