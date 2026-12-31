# gpui-glass

The look and the building blocks of a desktop app whose controls float as dark glass panels over a full-window scene, for [gpui](https://www.gpui.rs) through [gpui-kit](https://crates.io/crates/gpui-kit) 1.1.

**[Read the user guide](https://gregzanch.github.io/gpui-glass/)** for how to use each part, with samples and pictures. The [API reference](https://docs.rs/gpui-glass) is on docs.rs.

It started as the `ui` module of beluga's app (`crates/fdtd-ui`), which now uses it as a dependency. Nothing in it knows about that app: no simulation types, no pane names, no environment variables, no addresses.

## What is in it

| Module | What it gives you |
| --- | --- |
| `theme` | Design tokens (colors, radii, type sizes, spacing and control sizes) and the live look, `Tokens`: the palette, the accent, glass opacity and blur, the interface scale, the `CornerStyle` (round or squircle) and the `Metrics` of a `Density`, kept in one gpui global (`pal(cx)`, `sizes(cx)`, `tokens(cx)`, `update(cx, ..)`). Five color themes, and the bundled Geist fonts with their bold and italic faces (`install`). |
| `glass` | `glass(radius, cx)` and `frosted_glass(radius, cx)` containers, and `GlassPanel`: a floating panel with a header, tabs, pin, minimize and close, a scrolling body, a split lower section and resize grips. |
| `layout` | `PanelLayout<P>`: where the panels sit and the gestures that change it: move, merge into tabs, split, tear a tab out, resize, pin in place, pin a pane to something. Saved to and read from one line of text. You describe your panes with the `Pane` trait. |
| `panels` | `Panels`: draws a `PanelLayout`'s panels and connects every gesture on them to it, in one call. You say what each pane holds; a pane can add a caption, header buttons and a close button (`PaneContent`). The steps it takes (`arrange`, `Drawn`, `drags`) are there for an app that needs to do them itself. |
| `frost` | The frosted backdrop. gpui cannot blur what is under an element, so the view behind the panels offers its picture each frame (`frost::offer`) and the panels paint a blurred copy, made on a worker thread. |
| `live` | `LivePicture`: an animation that fills the window and shows through the glass, painted on a thread of its own by a `Painter` you write or by `Hopf`, the one that comes with the crate. |
| `widgets` | The rows panels are built from: `SliderRow` (drag, click to type a value or an `=expression`, linear or log), `NumberField` (scrubs), `switch_row`, `Segmented`, `text_row`, `text_area_row`, `dropdown`, `choice_row`, `icon_button`, `chip_button`, `primary_button`, `SplitButton` (a primary action with a menu), captions and notes. |
| `bind` | `Bind`: the handler a row wants, from the one line that stores its value: `cx.bind(\|view, on\| view.enabled = on)`, `cx.bind_value(..)` for sliders and number chips, `cx.press(..)` for buttons. |
| `app` | `GlassApp`: start the app and open its window in one call. `root(cx)`: the root element of that window. |
| `app_layout` | `Layout`: the window tiled the way the app says, as rows and columns of glass `Section`s, nested as needed, each a fixed size or a share of what is left, with dividers the user drags. `LayoutSizes` keeps the dragged sizes as one line of text to save. |
| `plot` | `Plot`: engineering data over numeric axes, linear or log. The user zooms with the wheel (over an axis, that axis alone; Shift pans it), drags to pan, double clicks to fit, and right clicks to restyle a trace, switch an axis to log, change the plot's text and ticks, or add a callout or a marker line. What they did is a `PlotState`, saved as one line of text. `Waveform`: a long recording, one lane a channel, drawn from the smallest to the largest sample under every pixel so that no peak is lost; a right click colors it by frequency or shows it as a spectrogram. |
| `table` | `Table`: columns and one closure that gives the cell at a row and column. Only rows in view are drawn. A click on a header sorts (numbers as numbers), header edges drag, rows select by click or arrow keys. Over gpui-component's `DataTable`. |
| `tree` | `Tree`: `TreeItem`s with an id, a label and children, handed over on every draw; what is open and what is selected is kept by id. Over gpui-kit's `TreeState`. |
| `controls` | `checkbox_row`, `Collapsing` (a heading whose rows slide away under it) and `progress_row` (its bar glides to a new value). |
| `feedback` | Loaders for work with no progress to report: `spinner`, `dots`, `bars` and `pulse`. `skeleton` and `skeleton_lines` for content on its way, `empty_state` for a list with nothing in it, `badge` and `live_badge` for a status in a word, `loading_row`. |
| `player` | `Player`: a clip's waveform as bars with a playhead (bright where it has played, faint where it has not; press or drag to seek), play and pause, stop, the time and room for the app's buttons. It makes no sound: the app owns the audio and says where the playhead is. `Peaks` is the waveform's outline and `PlayClock` a playhead on the wall clock. |
| `rich_text` | `RichText`: words in bold, italic, struck out, underlined, highlighted or as code, and math, in one line of text. Built by hand or read from markup, and taken by the crate's labels, captions, badges, buttons and table cells in place of a string. `Emphasis` styles one string: `"new".bold()`. |
| `code` | `CodeBlock`: a snippet in the colors of its language (more than 150), with a title, line numbers, highlighted lines and a copy button. Its text can be selected. `highlight` is the reading alone. |
| `math` | `Math`: LaTeX math as KaTeX sets it, in a line or on one of its own. `Formula` measures and paints one, and says what is wrong with one that does not parse. |
| `gradient` | `Gradient`: color stops along 0 to 1 for coloring a picture by a value, with six presets, the edits an editor makes, a color table and one line of text to save. `gradient_bar` draws it. |
| `history` | `History<S>`: undo, redo and a jump to any change, over whole states. Quick changes of one name are one entry, so a dragged slider is one undo. |
| `command_runner` | `CommandRunner`: a bar that opens over the window with Cmd-Shift-P (Ctrl-Shift-P off macOS), suggests the app's `Command`s as the user types, with their descriptions and shortcuts, and runs the chosen one, in the manner of macOS Spotlight. |
| `menu_bar` | `MenuBar`: the app's menus in a slim bar along the top of the window, for the platforms whose system has no menu bar; on a Mac the system draws the same menus. Items show the shortcut their action is bound to. |
| `toolbar` | `Toolbar`: a slim one-row frosted bar that floats at the top or bottom of the window, for the app's modes, tools (`ToolButton`, with a tooltip and shortcut) and view controls. It is shorter at the compact density (`toolbar::height(cx)`). |
| `viewport` | `Viewport`: the scene's place in the window. It is given a `Camera` (orbit, pan, zoom about the pointer, fit to a box), turns drags, the wheel and a pinch into the camera it reports, and hands the scene a painter for lines, grids and axes. `Camera::clip_matrix` is the same view for a scene drawn on the GPU. |
| `run` | `RunLoop`: play, pause and step a simulation at a number of steps a second of its own, whatever the display's rate; `drive` connects one to a view and `transport` is its toolbar buttons. `Clock` is the arithmetic alone, and `Pacer` runs `rest`'s timer for you. |
| `settings` | `InterfaceSettings`: the part of the look the user changes (scale, density, colors, glass opacity and blur) as one value, read from and written to the theme's tokens and saved as one line of text; Cmd/Ctrl `+`, `-`, `0` for the scale; `InterfaceSettingsPanel`, the rows that edit it. |
| `color_picker` | `color_swatch`: a swatch that opens a picker (hex, hue, saturation, lightness, ready colors). |
| `units` | `Unit`: what a field's number means. It writes the value with its unit ("12.5 mm") and reads typed units back with SI prefixes, so "12 cm" in a millimeter field is 120 and "12 kg" is refused. |
| `expr` | What `=5+2*6` typed into a field means: arithmetic with `+ - * / % ^`, functions, and values with units (`=2*3 m`, `=1/f`). A result of the wrong kind is refused with the reason. |
| `variables` | `Variables`: named values (`f = 32 Hz`) that every field's expression can use, kept for the whole app and saved as one line. `VariablesPanel` is the list that edits them: drag a number, double click to type. |
| `help` | `Help` and `.help(..)`: a tooltip that explains a property and, once `set_docs_base` is called, ends in a `?` button that opens the property's page of your user guide. |
| `focus` | `Pressable`: `.key_stop(cx)` makes any pressable element a Tab stop that Enter and Space press, with a focus ring; `.disabled(true)` switches it off. Every button of the crate is a key stop already. |
| `motion` | `eased(id, target, ..)`: a number that eases to its target over `theme::EASE_S` (0.15 s), for state changes that fade or slide instead of jumping; `mix` blends two colors by it. `eased_over` takes its own time, `switched` restarts when a key changes (content that is swapped), `Reveal` opens and closes content by height, and `phase` runs round and round (what turns a spinner). |
| `transition` | `ViewTransition`: one view turning into the next when a tab or page changes. Parts named with `.morph_part("name")` run together, split or move, as `.morph(["copy", "paste"], ["send"])` says, and what they hold crossfades. `MorphStyle` says how: evenly, or like raindrops with `MorphStyle::rain()`. `Panels::morphs` does it for the tabs of floating panels, and `Droplets` draws such drops wherever you put them. |
| `debug` | Debug mode, for checking an app without looking at the screen. Every control says what it is (role, label, value) to gpui-kit's tests and driver; a key writes what the windows hold and the app's recorded state (`debug::record`) to a file; another outlines and numbers the controls. `Mark` and `.mark(..)` do the same for your own controls. |
| `icons` | `Glyph` (39 stroke icons), `stroke_icons!` to declare your own set, and `Assets`, the asset source that serves them. |
| `hide`, `rest`, `pointer` | Hold-to-hide for the interface, resting a window that shows a still picture, and hiding the pointer while a number is scrubbed (macOS). |

## Using it from another project

Add it to your app's `Cargo.toml`, with gpui-kit:

```toml
[dependencies]
gpui-kit = "1.1"
gpui-glass = "2.0"
```

To build against a checkout of this repository instead, for a change you are making to both, add this to your app's `Cargo.toml`. The path is relative to that file:

```toml
[patch.crates-io]
gpui-glass = { path = "../gpui-glass" }
```

What is on `main` and not yet released is `gpui-glass = { git = "https://github.com/gregzanch/gpui-glass" }`.

This repository pins Rust 1.100, which gpui-kit 1.1 builds on. It builds independently
of beluga and does not need beluga's patched `gpui-pre-apple`; that patch is only
for the app's zero-copy scene picture on macOS.

`use gpui_glass::prelude::*;` is the one import an app's files need. It brings in gpui (what `use gpui_kit::*;` does) and the names from the table above that an app uses most, with `app`, `widgets`, `controls`, `theme`, `settings`, `frost` and `run` as namespaces for their plain functions. The `prelude` module's documentation lists it all. The samples further down spell their imports out module by module, which works the same.

The short way is `GlassApp` and a `Layout`: a left panel, a middle split into top and bottom, and a right panel.

```rust
use gpui_glass::prelude::*;

struct Main;

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(
            Layout::row("app")
                .child(Section::new("files").title("Files").size(260.0).content(files()))
                .child(
                    Layout::column("middle")
                        .child(Section::new("viewport").plain().content(viewport()))
                        .child(Section::new("timeline").title("Timeline").size(200.0).content(timeline())),
                )
                .child(Section::new("inspector").title("Inspector").size(300.0).content(inspector())),
        )
    }
}

fn main() {
    GlassApp::new("My app").size(1180.0, 720.0).run(|_, _| Main);
}
```

A section is `size(points)` or `flex(weight)` (the default), with optional `min` and `max`; `plain()` drops the card for the part that shows the scene. The gap between two sections is a divider: drag it to resize, double click it to put the sizes back. The dragged sizes last while the window is open. To keep them for the next run, hold a `LayoutSizes` and give it to the outermost layout; it is one line of text to save:

```rust
use gpui_glass::app_layout::{Layout, LayoutSizes};

// in your root view: `sizes: Entity<LayoutSizes>`, read from the line saved last time
let sizes = cx.new(|_| LayoutSizes::from_pref(&saved_line).unwrap_or_default());
// when you build the layout
let layout = Layout::row("app").sizes(&sizes);
// observe `sizes` and save `sizes.to_pref()` whenever `sizes.revision()` has changed
```

By hand, without `GlassApp`: start the app with the crate's assets, then call `init` once:

```rust
use gpui_kit::*;

gpui_kit::application()
    .with_assets(gpui_glass::icons::Assets::new())
    .run(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        // open a window with gpui_kit::open_window(..).detach_and_log_err(cx): gpui
        // opens it on a later turn of its loop and hands back a task to
        // detach or await. Build its views from gpui_glass::glass and ::widgets
    });
```

For panels the user moves, tabs and splits instead of a fixed tiling, describe your panes, and `PanelLayout` does the rest:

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

Drawing them is one call in the root view's `render`. Name the panes (`Titled`), keep the layout in an entity, and say what each pane holds:

```rust
use gpui_glass::panels::{Panels, Titled};

impl Titled for MyPane {
    fn title(self) -> &'static str {
        match self {
            MyPane::Files => "Files",
            MyPane::Details => "Details",
        }
    }
}

// in `render`, with `self.layout: Entity<PanelLayout<MyPane>>`
app::root(cx)
    .child(scene)
    .child(Panels::new(&self.layout).show(window, cx, |pane, cx| match pane {
        MyPane::Files => self.files(cx),
        MyPane::Details => self.details(cx),
    }))
```

`show` asks only for the panes showing this frame. Return a `PaneContent` in place of a plain element to give a pane a caption, header buttons or a close button; `.visible(&panes)` is for panes that come and go, and `Panels::titled` for names that change.

### The theme

The look is kept in one place: `theme::Tokens`, a gpui global. Everything that draws reads it through the app context, so a view, a widget and a stock gpui-component control always agree, and two apps in one process (two tests, say) each have their own.

```rust
use gpui_glass::theme::{self, pal, pt};

// reading: any function with the app context
let p = pal(cx);
div().text_size(pt(theme::TEXT_BODY, cx)).text_color(p.ink).bg(p.chip);

// changing: one call clamps the values, points gpui-component's theme
// at them and redraws every window
theme::update(cx, |t| t.glass_opacity = 0.5);

// hearing about changes
cx.observe_global::<theme::Tokens>(|cx| { /* .. */ }).detach();
```

The helpers that take their colors from the theme take the app context as their last argument: `widgets::eyebrow("Scale", cx)`, `widgets::hairline(cx)`, `widgets::chip_button(id, "Apply", on_click, cx)`, `glass(radius, cx)`, `app::root(cx)`. The palette is any `Palette` value, so an app can set one of its own with `theme::update`.

Corners are round by default. `theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE)` turns them into squircles in everything the crate draws, and `.skin(Skin::new(px(12.0)).fill(p.chip), cx)` gives an element of your own the same ones. Popups and text boxes are gpui-component's and stay round.

A `PanelLayout` widens its panes with the interface scale, which it is told each frame with what was drawn: `layout.set_drawn(drawn, viewport, theme::tokens(cx).text_scale)`.

### Binding values

The widgets keep no state: each shows the value it is given and reports a change, and your view stores it and redraws. `bind::Bind` writes that handler from the one line that stores the value, on the `cx` that `render` is handed:

```rust
use gpui_glass::bind::Bind;
use gpui_glass::widgets::{self, SliderRow, SliderSpec};

div()
    // a slider or a number chip: its new number
    .child(
        SliderRow::new("gain", "Gain", self.gain, SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")))
            .on_change(cx.bind_value(|view, v| view.gain = v)),
    )
    // any other control: whatever it reports (a bool, an option, an index, a String, a color)
    .child(widgets::switch_row("muted", "Muted", self.muted, cx.bind(|view, on| view.muted = on), cx))
    // a button: nothing to store but the press
    .child(widgets::chip_button("reset", "Reset", cx.press(|view| view.gain = 0.5), cx))
```

Each call stands for the clone of the view's handle, the `update`, the assignment and the `notify` that the row would otherwise spell out. `bind_with` also hands the closure the window and the view's context, for a change that reaches past the view (`cx.bind_with(|view, theme, _, cx| view.set_theme(theme, cx))`). The same four are on any `Entity`, for a row that edits a model other than the view that draws it: `layout.press(|l| *l = PanelLayout::default())`. A handler holds its view weakly, so a control that outlives the view does not keep it alive.

### Interface settings

`settings::init` makes the look the user's to change: it draws every window with the saved `InterfaceSettings` and binds Cmd (Ctrl off macOS) with `+`, `-` and `0` to the interface scale. The settings are the part of the tokens the user changes, read from them and written to them, so there is nothing to keep in step. `InterfaceSettingsPanel` is the rows that edit them; put it in a panel's body.

```rust
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel};

// at startup, with the line saved last time (if any)
let saved = InterfaceSettings::from_pref(&line).unwrap_or_default();
settings::init(cx, saved);
// every change lands here: write the line to your settings file
settings::observe(cx, |settings, _| save(settings.to_pref())).detach();

// in a panel's body
InterfaceSettingsPanel::new("interface")
```

`settings::change(cx, |s| ..)` changes them from your own code, and the `ZoomIn`, `ZoomOut` and `ZoomReset` actions can go in a View menu.

### Scale and density

The interface scale (75% to 200%) grows everything in a panel together: text, rows, controls and the gaps between them. The density says how tightly they are packed: `Density::Comfortable` is the design's own spacing, and `Density::Compact` has shorter rows, smaller controls and tighter gaps, for inspectors with many rows. Text keeps its size at either density. Both are in `InterfaceSettings` (the panel has a switch for the density), and the saved line carries them:

```rust
settings::change(cx, |s| {
    s.density = Density::Compact;
    s.scale = 1.25;
});
// saved as "1|scale=1.25 opacity=0.86 blur=18 density=compact"
```

Behind both is one table, `theme::Metrics`: spacing steps (`space_xxs` to `space_xl`), paddings, control heights (`row_h`, `control_h`, `field_h`, ..) and corner radii, in design points, with one set of values per density. Every row of the crate draws from it, the loaders, badges, player and gradient bar included, and a row of your own that does the same follows the scale and the density without knowing either. `theme::sizes(cx)` is the table at the live scale, as gpui lengths:

```rust
use gpui_glass::theme;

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
| A size the table names | `theme::sizes(cx).row_h`, `.space_m`, `.r_control`, .. |
| A one-off length that should grow with the scale (a fixed box width, an icon) | `theme::scaled(110.0, cx)` |
| Text | `theme::pt(theme::TEXT_BODY, cx)` |
| The table in design points (to pass a metric to `icon_button` or `Segmented::height`) | `theme::tokens(cx).metrics` |
| Metrics of your own | `theme::update(cx, \|t\| t.metrics.row_h = 22.0)` |

A size you give an element (`Loader::size`, `Skeleton::height`, `Player::wave_height`, `GradientBar::height`, `Segmented::height`) is in design points too: it grows with the scale and is the same at both densities.

Metrics an app sets itself outlive a change of scale, and give way when the user picks the other density. Three things follow the density but not the scale, because the floating panel layout counts on their sizes: the toolbar's height, a floating panel's padding, and the gaps between panels and the window's edge.

### Units

Give a slider or a number chip a `Unit` and it writes the readout and reads what is typed:

```rust
use gpui_glass::units::{Prefix, Unit};
use gpui_glass::widgets::{NumberField, SliderSpec};

// the model holds millimeters: "12 cm" typed here is 120, "12 kg" is refused
let width = SliderSpec::with_unit(0.0, 300.0, Unit::METER.milli());

// the model holds meters and the chip picks the prefix: 0.0125 is "12.5 mm"
let length = NumberField::with_unit("length", "", 0.0125, Unit::METER.auto());

// your own units are constants
const SOUND_SPEED: Unit = Unit::new("m/s").decimals(0);
const DEPTH: Unit = Unit::METER.show(Prefix::Kilo); // meters held, km shown
```

A number typed without a unit is in the unit the field shows. `Unit::si("V")` takes every SI prefix, `.also(&[("in", 0.0254)])` adds other units to read, and `.scaled(..)` puts another unit behind the field (`Unit::RADIANS_AS_DEGREES`, `Unit::FRACTION_AS_PERCENT`). Ranges, steps and drag speeds stay in the model's unit. A field without a `Unit` works as before: its format is a closure and a typed unit is ignored.

### Expressions and variables

Every `SliderRow` and `NumberField` reads an expression typed after `=`. Without anything else it gives its value once. With `.formula(..)` your app keeps the text, and the field follows the variables in it:

```rust
use gpui_glass::prelude::*;

// the state: a value and the expression that gives it, if one was typed
struct Main { cutoff: f64, cutoff_text: Option<String> }

variables::change(cx, |v| v.add("f", "32 Hz", "Lowest note"))?;

SliderRow::new("cutoff", "Cutoff", self.cutoff, SliderSpec::with_unit(20.0, 100_000.0, Unit::HERTZ))
    .formula(self.cutoff_text.clone())                 // "=f*1000" is 32 kHz
    .on_change(cx.bind(|m, e: SliderEdit| e.store(&mut m.cutoff, &mut m.cutoff_text)))

VariablesPanel::new("variables")                       // the list, in any panel
```

- **While a field keeps an expression it is locked**: the rail is dimmed and neither a drag nor the arrows move it. Click the value to edit the expression, or type a plain number to have the slider back.
- **It follows its variables.** When one changes, a field that is drawn gets the new value through `on_change`; one that is not drawn gets it when it next is. A renamed variable is renamed in the text too. An expression that has no value any more turns red, says why on hover, and leaves the last value in place.
- **Names are offered while you type**, with their values. Tab takes the highlighted one, Up and Down choose and show its note, Escape closes the list.
- **The language**: `+ - * / %` and `^`, parentheses, `pi`, `tau`, `e`, and `sqrt exp ln log sin cos tan sinc asin acos atan sinh cosh tanh abs sign floor ceil round mod min max sum avg mean random`. `log` is base 10 (`log(x, base)` for others), trigonometry is in radians unless the angle says `deg`, `sinc` is sin(pi x)/(pi x), and `random()` is drawn once, when the text is entered.
- **Units** belong to the number before them: `32 Hz`, `3 m/s`, `50%`. A name on its own is always a variable, so one may be called `m`. `3 m + 2 s` is refused, `1/f` is a time, and a plain result is in the unit the field shows.
- **Variables** are named like in a programming language, may use each other, and refuse to go in a circle. `variables::observe` is where to save `to_pref()`.

An app with a language of its own keeps using `.expression(current, parser)`. `expr::eval` works out a text without a field.

### Menu bar

The menus are gpui's own `Menu` and `MenuItem`, said once. On macOS they are in the system's menu bar. Everywhere else `MenuBar` draws them in the window, and on a Mac it draws nothing and takes no room:

```rust
use gpui_glass::prelude::*;

actions!(notes, [Save, Quit]);

fn main() {
    GlassApp::new("Notes")
        .setup(|cx| {
            cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)]);
            cx.on_action(|_: &Quit, cx| cx.quit());
        })
        .menus([
            Menu::new("Notes").items([MenuItem::action("Quit Notes", Quit)]),
            Menu::new("File").items([MenuItem::action("Save", Save)]), // shows Ctrl+S
        ])
        .run(|_, _| Main);
}

// in `render`
app::root(cx)
    .on_action(cx.listener(|main, _: &Save, _, cx| main.save(cx)))
    .child(MenuBar::new("menus"))
    .child(Layout::row("app").below_menu_bar() /* .child(..) */)
```

A shortcut is never typed into a menu: it is read from the app's key bindings when the menu opens. An item is dimmed while nothing would answer its action, so Copy is live with a text box in use and dimmed without one. Submenus, separators, `checked` and `disabled` are gpui's; to change one, call `cx.set_menus(..)` with all the menus again.

A press opens a menu and the pointer then moves between them; pressing, dragging to an item and letting go chooses it. F10 opens the first menu from the keyboard, unless something in the app answers that key.

The bar is `menu_bar::height(cx)` points tall, 0 on a Mac. For floating panels add that to the top of the layout's `Insets`, and start anything placed by hand (a `Toolbar` at the top) that much lower. `menu_bar::show_on_macos(cx, true)` draws the bar on a Mac as well, to see how the app looks on the other platforms.

### Toolbar

`Toolbar` holds what it is given, in order, and reports presses; it keeps no state.

```rust
use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge};

Toolbar::new("toolbar")
    .edge(ToolbarEdge::Bottom)
    .modes("mode", mode, &[(Mode::Model, "Model"), (Mode::Render, "Render")], on_mode)
    .divider()
    .tool(
        ToolButton::new("select", Glyph::Pointer)
            .label("Select")
            .shortcut("V")
            .selected(tool == Tool::Select)
            .on_click(choose_select),
    )
    .readout("100%")
    // a bar at the bottom: the layout keeps its panels clear of it
    .on_bounds(move |bounds, cx| layout.update(cx, |l, _| l.set_dock(bounds)))
```

The bar shows a tool's shortcut in its tooltip; `toolbar::tool_for_key` looks a pressed key up, and the app decides when a bare key counts (not while a text box has the keyboard).

### Command runner

`CommandRunner` gives every command of an app one place to be found by name. Keep one per window, draw it as the last child of the root view, and give it the app's commands:

```rust
use gpui_glass::command_runner::{self, Command, CommandRunner, CommandRunnerEvent};

// at startup, after `gpui_glass::init` (in `GlassApp::setup`, say)
command_runner::bind_key(cx, command_runner::TOGGLE_KEY); // cmd-shift-p, ctrl-shift-p off macOS

// where the root view is built
let runner = cx.new(|cx| {
    CommandRunner::new(window, cx).commands([
        // an action of the app's: the key it is bound to is shown beside it
        Command::action("Join bodies", JoinBodies)
            .description("Merge the selected bodies into one.")
            .keywords(["union", "combine"])
            .icon(Glyph::Group)
            .disabled(selected < 2),
        // or a closure, with a shortcut to show if it has one
        Command::new("collapse", "Collapse all layers", collapse_layers)
            .description("Close every group in the layer list.")
            .shortcut("cmd-shift-l"),
    ])
});

// in `render`, last
app::root(cx).key_context("MyApp").child(scene).child(self.runner.clone())
```

It opens as a bar alone. The suggestions come with the first letter, or with Down, which lists everything; `.show_all(true)` lists it at once. A command is found by the start of any word of its name, by initials ("cal" is "Collapse all layers"), by a keyword or a word of its description, and with one wrong letter when nothing else fits. Of those that match about as well, the one that ran last comes first.

Enter or a click closes the runner, gives the keyboard back to the view it came from, and then runs the command there, so an action is heard as if its key had been pressed. Escape or a press beside the bar closes it. `set_commands` replaces the commands when what can be done changes. To keep the recent commands for the next start, save `runner.recent()` on `CommandRunnerEvent::Ran` and hand it back to `.with_recent(..)`.

Bind the app's keys in a `key_context` of its root view, as above. Then a letter or Backspace the app has bound is typed into the runner while it is open. In gpui a binding with no context at all comes before any text box's own keys.

### Corners, insets and snapping

A `PanelLayout` fits the shape of your window rather than one app's:

```rust
use gpui_glass::layout::{Anchor, Corner, Flow, Insets, PanelLayout};
use gpui_glass::theme;

// where a group starts: any corner, side by side or stacked
let outline = Anchor::Corner(Corner::TopLeft, Flow::Column, 0);
let details = Anchor::Corner(Corner::TopLeft, Flow::Column, 1); // under the outline
let plots = Anchor::Corner(Corner::BottomRight, Flow::Row, 0);

// the room the panels keep from the window's edges: by default a bar's
// height at the top and a margin elsewhere; here an app with no bars
let mut layout = PanelLayout::<MyPane>::default().with_insets(Insets::uniform(theme::EDGE));

// a moved or resized panel snaps to the insets and to its neighbors when
// it comes within 8 points; 0 turns that off
layout.set_snap_distance(12.0);
```

`Anchor::Left(n)` and `Anchor::Right(n)` are the top-left row and the top-right column, and `Anchor::Bottom` is centered along the bottom.

### Viewport and run loop

`Viewport` shows the scene through a `Camera` and reports the camera each gesture asks for: left or middle drag orbits, right drag or Shift pans, the wheel and a pinch zoom about the pointer, a double click goes back to `home`. `.drag(MouseButton::Left, tool)` gives the left button to a tool (or to the app, with `None`), and `.flat()` is a view of a plane that never turns. `run::drive` makes a `RunLoop` that tells the view how many steps of the simulation are due, on a clock of its own.

```rust
use gpui_glass::run::{self, RunLoop};
use gpui_glass::viewport::{Camera, Viewport};

struct Sim {
    camera: Camera,
    run: Entity<RunLoop>,
    world: World,
}

// once, where the view is built: 120 steps a second on any display
let run = run::drive(120.0, cx, |sim: &mut Sim, steps, _| {
    for _ in 0..steps {
        sim.world.step();
    }
});

// in render
Viewport::new("scene", self.camera)
    .home(Camera::new(110.0))
    .on_change(cx.listener(|sim, camera: &Camera, _, cx| {
        sim.camera = *camera;
        cx.notify();
    }))
    .paint(move |draw, cx| {
        draw.ground(3, 1.0);
        draw.axes(1.5);
        draw.polyline(path, 2.0, pal(cx).blue);
    });
Toolbar::new("toolbar").tools(run::transport(&self.run, cx)); // Play or Pause, and Step
```

The steps run on the app's thread between frames, at most `Clock::max_steps` a frame; a solver too slow for that belongs on a worker thread, with the clock only saying whether it runs.

### Plots, tables and trees

For bearings, use `PolarPlot`. `Plot` also draws scalar fields with a `Heatmap` and `ColorScale`, uncertainty bands, shaded intervals, stems, histograms and point markers. See [Scientific plots](docs/src/scientific.md) for examples.

A plot is given its series on every draw and keeps what the user did to it (the view, the styles, the annotations) under its id, or in a `PlotState` of the app's when it is to be saved:

```rust
use gpui_glass::plot::{Annotation, Plot, Series};

Plot::new("response")
    .series(Series::new("Measured", measured))
    .series(Series::new("Model", model).dashed())
    .log_x()
    .x_label("Frequency (Hz)")
    .y_label("Level (dB)")
    .annotation(Annotation::vertical(707.0, "-3 dB").dotted())
    .state(&self.response) // an Entity<PlotState>; to_pref() is its saved line
    .height(260.0)
```

| On the plot | What it does |
| --- | --- |
| Wheel | Zooms about the pointer. Over an axis, zooms that axis alone (Cmd or Ctrl held changes nothing there). |
| Shift + wheel | Pans: over an axis, that axis; over the plot, x. |
| Drag | Pans. Drag a callout, its arrow tip or a marker line to move it. |
| Double click | Fits the data again, axes and all. On an axis, that axis. On an annotation, opens its editor. |
| Right click a trace or its legend entry | Edit style (color, width, solid, dashed or dotted, line, steps or points), add a callout on it, hide it. |
| Right click an axis | Linear or logarithmic, fit that axis, plot style. |
| Right click the plot | Add a callout, a vertical or a horizontal line; fit; plot style (text size, how many ticks, steps between ticks, grid, colors). |

A callout's arrow snaps to the nearest trace when dropped near one and takes that trace's color. `Waveform` is for recordings: build a `Signal` once from the samples, then

```rust
use gpui_glass::plot::{Signal, Waveform};

let left = Rc::new(Signal::from_rate(samples, 48_000.0)); // once, not per draw
Waveform::new("take").channel("L", &left).channel("R", &right).cursor(playhead)
```

Right click a lane to show them all as a plain waveform, a waveform colored by frequency (red low, green middle, blue high; `.bands(300.0, 3_000.0)` says where they meet) or a spectrogram.

A table and a tree are told what is in them the same way, on every draw:

```rust
use gpui_glass::table::{Cell, Column, Table};
use gpui_glass::tree::{Tree, TreeItem};

Table::new("modes")
    .column(Column::new("Mode").width(140.0).sortable())
    .column(Column::new("Frequency").right().sortable())
    .rows(modes.len(), move |row, col| match col {
        0 => Cell::text(modes[row].name.clone()),
        _ => Cell::number(modes[row].hz, format!("{:.1} Hz", modes[row].hz)),
    })
    .selected(self.mode)
    .on_select(cx.bind(|view, row| view.mode = row));

Tree::new("parts", vec![TreeItem::new("rig", "Rig").child(TreeItem::new("rig/arm", "Arm"))])
    .on_select(cx.bind(|view, id| view.part = Some(id)));
```

Rows are always counted in the app's order, whatever the table is sorted by.

### Player, loaders and feedback

`Player` draws a clip and reports what the user asked for; the sound is the app's. Build the outline once, then say where the playhead is on every draw. While `playing(true)` the player keeps the window drawing, so the playhead moves without a timer of yours.

```rust
use gpui_glass::player::{Peaks, Player};

// once, when the clip is loaded: `samples` is one channel of f32
let peaks = Rc::new(Peaks::of(&samples));

// in render: `audio` is your backend (rodio, cpal, ..)
Player::new("clip", &peaks, duration_s)
    .position(audio.position_s())
    .playing(audio.is_playing())
    .looping(audio.looping())
    .on_loop(cx.bind(|view, repeat| view.audio.set_looping(repeat)))
    .on_toggle(cx.press(|view| view.audio.toggle()))
    .on_seek(cx.bind(|view, seconds| view.audio.seek(seconds)))
    .on_stop(cx.press(|view| view.audio.stop()))
    // your own buttons sit at the right end of the row
    .action(widgets::icon_button("save", Glyph::Camera, 28.0, ButtonLook::Chip, save, cx));
```

Right-click to switch between waveform, spectrogram and live FFT, zoom or toggle whole-clip looping (with `.on_loop`). `Peaks::of` keeps the samples; `Peaks::from_shared` shares an `Arc<[f32]>`. See the [player guide](docs/src/player.md) for gestures and analysis settings.

In a list of clips of which one plays at a time, give the others `.loaded(false)`: they show no playhead. `PlayClock` is a playhead that runs on the wall clock, for a backend that plays but does not say where it is.

Loaders say that work is under way when there is no progress to report. Each moves for as long as it is drawn, so draw one only while the work runs:

```rust
use gpui_glass::feedback::{self, Tone};

feedback::spinner("solve").size(14.0);              // also dots, bars and pulse
feedback::loading_row("files", "Reading the files", cx);
feedback::skeleton_lines("summary", 3);             // the shape of text to come
feedback::skeleton("thumb").round(32.0);
feedback::empty_state("No runs yet").detail("Press Run to make one.").icon(Glyph::Play);
feedback::badge("Failed", Tone::Danger, cx);
feedback::live_badge("rec", "Recording", Tone::Good, cx);
```

`Gradient` colors a value and `History` steps back through changes; both are plain data with no window in them:

```rust
use gpui_glass::gradient::{gradient_bar, Gradient, GradientPreset};
use gpui_glass::history::History;

let gradient = Gradient::preset(GradientPreset::Viridis);
let table = gradient.table(256);         // one color per byte of a picture
let key = gradient_bar(&gradient);       // the bar beside the picture
let saved = gradient.to_pref();          // one line of text

// after anything that may have changed the state, hand it over
history.record(self.state.clone(), |_| "Gain".into(), Instant::now());
if let Some(state) = history.undo() { self.state = state.clone(); }
```

### Styled text, code and math

`RichText` is an element that takes the size, the color and the font of the text around it. Every label, caption, note, badge, button and table cell of the crate takes one where it takes a string:

```rust
use gpui_glass::prelude::*;

// by hand
RichText::new().text("Runs are ").bold("not").text(" saved until you press ").code("Export")

// from markup: your own text, or what a user typed
RichText::markup("The ==peak== is at *f* = $\\frac{1}{2\\pi\\sqrt{LC}}$, ~~not~~ **near** it.")

// one word, wherever a label goes
widgets::caption("Unsaved".italic(), cx)
SliderRow::new("gain", RichText::markup("Gain $g_0$"), self.gain, spec)
```

| Markup | Shows |
| --- | --- |
| `**bold**`, `*italic*`, `***both***` (or with `_`) | bold, italic, both |
| `~~gone~~`, `==marked==`, `++under++` | struck out, highlighted, underlined |
| `` `code` `` | monospace on a chip |
| `$x^2$`, `$$x^2$$` | math in the line, or centered on a line of its own |
| `\*`, `\$` | the character itself |

Only `RichText::markup` reads markup: a plain string given to a label is shown as it is. A mark that is never closed, `2 * 3`, `snake_case` and `$5 or $10` stay plain text. Panel titles and tabs, the toolbar, tree rows, dropdown and segment names, and a plot's texts are plain strings.

```rust
CodeBlock::new("snippet", source)
    .language("rust")          // a name, a short name or a file extension
    .title("wave.rs")
    .line_numbers()
    .highlight_lines(5..=6)
    .max_height(240.0)         // scrolls past that

Math::display(r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}")
```

The math is what KaTeX reads: fractions, roots, sums, integrals, limits, matrices, `cases`, `aligned`, accents, the math alphabets, `\text`, `\color` and `\newcommand` within one formula. There are no packages, so no `\ce`, `\SI` or `tikzcd`, and no `\label` or `\ref`. A formula that does not parse is shown as written, in the danger color. Formulas cannot be selected or copied, and neither can `RichText`; the text of a `CodeBlock` can.

Both come from crates that an app can leave out. `math` and `code` are features, on by default:

```toml
gpui-glass = { version = "2.0", default-features = false, features = ["code"] }
```

Without `code` a `CodeBlock` shows its text in one color, and without `math` a `$` is a dollar sign.

## Examples

| Example | What it shows |
| --- | --- |
| `minimal` | The least an app needs: one glass panel, placed by hand, with two rows. |
| `layout` | `GlassApp` and `Layout`: a left panel, a middle split into top and bottom, and a right panel, with dividers that drag and sizes that are kept in a `LayoutSizes` and read back (`GLASS_LAYOUT_SIZES`). |
| `gallery` | A whole small app: three movable panels over a picture, with sliders, a number field, a switch, segmented controls, a color swatch, help tooltips and a theme switch. |
| `widgets` | Every row: sliders (log, stepped, strict, limits, `=expressions`), number chips, switches, segmented controls, dropdowns, buttons, text boxes, captions and help. Tab through it; the Enabled switch turns the small segments, round buttons and split button off. |
| `text` | Styled text in sentences and labels, with a box to try the markup in; code blocks in six languages (`GLASS_TEXT_LANGUAGE`); and math, with a formula that does not parse. |
| `variables` | `VariablesPanel` beside sliders and chips that hold expressions over it. Drag `f` and watch them follow; the list can be kept in a file (`GLASS_VARIABLES`). |
| `icons` | Every `Glyph`, and an icon set of the app's own declared with `stroke_icons!`. |
| `settings` | `InterfaceSettingsPanel` with the scale keys and the density switch, and the saved line read back (`GLASS_SETTINGS`). |
| `menu_bar` | A notes window with its menus: shortcuts, a submenu, a check mark, and an Edit menu that comes alive with the text box. `GLASS_MENU_BAR=1` draws the bar on a Mac as well. |
| `toolbar` | The toolbar over a small 3D scene in a `Viewport`: modes, tools with shortcuts, orbit, pan, zoom and fit, a cube that plays on a `RunLoop`, toggles, at the top or the bottom. |
| `commands` | The `CommandRunner` over a small modeling app: layers to collapse, bodies to join, undo, themes, and commands that switch on with the selection. |
| `simulation` | A wave on a membrane in a `Viewport`, run by `run::drive`: Play, Pause and Step, a speed switch, view tools and Fit. |
| `plots` | A filter's response on a log axis with marker lines at its -3 dB points and a callout, kept in a saved `PlotState` (`GLASS_PLOT`), and a 1.44 million sample recording as a `Waveform`. |
| `scientific` | Pick a bearing on a polar plot and inspect the response on a heatmap, metric tiles and a curve with an uncertainty band. Compare stems and a histogram. |
| `workbench` | [Measure a trace](docs/src/workbench.md), navigate a signal, set a band, connect nodes, edit a timeline and curve, select channels, edit a grid, search a log and try notifications. |
| `data` | A sortable `Table` of a few hundred rows, a `Tree`, and an inspector of `Collapsing` groups with checkbox and progress rows. |
| `feedback` | Two clips in `Player`s (one plays at a time, on a `PlayClock`), every loader, skeletons, badges and an empty state around a make-believe run, gradient presets with their bar, and a `History` to step through. Its panels show the motion: minimize one, switch tabs, fold a group. |
| `transition` | A panel whose controls turn into each other when its tab changes: three buttons run together into one and a slider splits into two, with sliders for the time it takes and how sticky the shapes are. |
| `frost` | Frosted glass over a moving picture (the Hopf fibration), a second window with one of its own, and hold-to-hide (`\` and Shift+`\`). |
| `workspace` | The pieces together: movable panels, a toolbar docked at the bottom (`set_dock`), panes shown and hidden from the bar, and the interface settings. |

```bash
cargo run --example gallery
```

`examples/common` holds what they share: opening the window and the picture behind the glass. `GLASS_BACKDROP=hopf` puts the moving picture behind any of them.

`apps/morph-lab` is an app built with the crate, with a version, an icon and packaging scripts of its own: a bench for tuning a `MorphStyle` (`cargo run --release -p morph-lab`). [Its page in the guide](https://gregzanch.github.io/gpui-glass/morph-lab.html) says what it does.

`GLASS_SETTINGS=<saved line>` starts any example at that scale, density and those colors:

```bash
GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run --example widgets
```

With the `test-support` feature, `GLASS_SCREENSHOT=<file.png>` makes any example save a picture of its window and quit, without taking the keyboard from the window in front:

```bash
GLASS_SCREENSHOT=shot.png cargo run --features test-support --example toolbar
```

## The coding skill

`skills/gpui-glass-code` is an agent skill for writing apps with the crate: steps to follow in order, three whole apps to start from, twelve rules as wrong and right pairs (who keeps the state, no literal colors or sizes, what never belongs in `render`), which part to use for what, a page with the calls of those parts, and what the common errors mean. It is written so that a model that has never seen the crate, or a less capable one, can copy or look up every call instead of guessing it.

Its script needs Python 3. `glass new` starts an app that builds, `glass find` shows a name as it is in the version the app uses or says that there is none, and `glass check` reads the app's code for broken rules.

`tests/skill.rs` compiles and runs the samples and the three apps, and compares the page of calls with the source. After changing a public call, write that page again: `python3 skills/gpui-glass-code/scripts/glass api . > skills/gpui-glass-code/API.md`.

```bash
scripts/install-skill.sh gpui-glass-code
```

## Debug mode and the verify skill

Debug mode lets a developer or a coding agent check a running app by reading text, without bringing its window to the front. It is off until the environment asks for it, and an app needs no change beyond a feature of its own:

```toml
[features]
driver = ["gpui-glass/driver"]   # gpui-kit's driver, in debug builds only
```

```bash
printf 'click label:Muted\nkey ctrl-alt-shift-d\nscreenshot /tmp/shot.png\n' \
  | GPUI_KIT_DRIVER=stdin GLASS_DEBUG_DUMP=/tmp/state.json \
    cargo run --features driver --example minimal
```

- **The driver** (gpui-kit's) presses, types, drags and takes screenshots inside the app. It finds elements by role, label or id (`click label:Muted`, `find role:slider`), does not move the system pointer and, on macOS, keeps the app from becoming active.
- **Marks**: every control of the crate says what it is and what it shows, so `label:Volume` is the slider under that label with the value "70%". `gpui_glass::debug` lists what each control says. Your own: `div().id("gain")...mark(Mark::new(Role::Slider, "Gain").value(text))`. Without the `test-support` feature (which `driver` brings) no mark is built.
- **The dump**: with `GLASS_DEBUG_DUMP=<file.json>` set, `ctrl-alt-shift-d` writes each window's size and marked elements (one to a line: role, label, value, state, bounds) and the app's recorded state. An app records it where it is drawn or changed: `debug::record(cx, "volume", self.volume)`, which does nothing while debug mode is off.
- **The overlay**: `ctrl-alt-shift-o` outlines every marked element and numbers it with its `n` in the dump (`GLASS_DEBUG_OVERLAY=1` starts with it on). `app::root` draws it; another root adds `debug::overlay(cx)` as a child.

`skills/gpui-glass-verify` is an agent skill that puts this to work: when to use a headless test, the driver or a screenshot, the driver's commands, and `glassctl`, a helper that keeps an app running in the background between commands (`start`, `dump`, `send`, `shot`, `stop`). Install it for every project of yours and every agent that reads `~/.agents/skills`, with a link for Claude Code:

```bash
scripts/install-skill.sh              # --link keeps it in step with this checkout; --uninstall removes it
```

## Design library and the FigCraft skill

`assets/widgets.json`, which is also `gpui_glass::catalog::JSON`, lists every widget for a program to read: an id that stays, the properties, the variants, the Rust that makes it and an example. The guide's [Widget catalog](https://gregzanch.github.io/gpui-glass/catalog.html) page explains it.

`assets/gpui-glass.figcraft` is the crate as a [FigCraft](https://github.com/gregzanch/figcraft/tree/offline) design file, for mockups that look like the coded result: the palette as color variables with a mode per `ThemePreset`, the density tokens, the text styles, all the icons, and every control as a component with its states (pages Foundations, Icons, Widgets, Panels and Toolbar, Feedback and Data, Mockups). It is published as a local library, so your app's own design file can place its components and take their updates. It needs the Geist fonts of `assets/fonts` installed.

`skills/gpui-glass-figcraft` is an agent skill for working on such files, this one or an app's own: how to read, change and render them with `figcraft-cli`, and how to keep a design file in step with the code. The tool works on the file itself, offline, with no plugin, server or open window:

```bash
figcraft-cli run edit.jsonl --in assets/gpui-glass.figcraft --out assets/gpui-glass.figcraft --in-place
figcraft-cli render assets/gpui-glass.figcraft --page Widgets -o widgets.png
```

`scripts/install-skill.sh` installs all three skills; give it a name (`scripts/install-skill.sh gpui-glass-figcraft`) for one. `figcraft-cli` is inside `FigCraft.app` (`Contents/MacOS/figcraft-cli`), or build it from the `offline` branch with `cargo build --release -p figcraft-cli`.

## Keyboard, disabled controls and motion

Every control can be reached and used without the mouse. Tab is bound by gpui-kit's window root; the order is the order the controls are drawn in.

| Control | From the keyboard |
| --- | --- |
| `SliderRow`, `NumberField` | Tab opens the value for typing. Up and Down nudge it: a hundredth of a slider's range, a chip's step or drag speed; Shift a tenth of that, Cmd/Ctrl ten times (and a chip's `snap`). Enter commits and Escape leaves; either way the keyboard stays on the closed field, where Tab goes on, Enter opens it again and the arrows still nudge. |
| The same, holding an expression | Tab opens it. While names are offered, Tab takes one, Up and Down choose and Escape closes the list. The arrows do not nudge. |
| `VariablesPanel` | A Tab stop for every cell. In the value of a plain number, Up and Down nudge as in a `NumberField`. |
| `Segmented` | One Tab stop. Left and Right (or Up and Down) move the choice, Home and End jump to its ends. |
| `chip_button`, `icon_button`, `tool_button`, `ToolButton` | A Tab stop each. Enter or Space press it. |
| `SplitButton` | Tab to the primary action or the menu. Enter or Space presses that half. Up and Down move through the menu, Enter chooses and Escape closes it. |

A ring in the accent color marks the control the keyboard is on. It shows only while the keyboard put the focus there, and a press with the mouse never moves the focus to a button or a segmented control, so a root view that takes bare keys while it has the focus (the toolbar's shortcuts) keeps them after a click. While Tab has the focus on a control, such a root does not have it; a click on the scene gives it back.

`.disabled(true)` dims a control, makes it ignore the mouse and the keyboard and takes it out of the tab order: on `SliderRow`, `NumberField`, `Segmented`, `SplitButton` and `ToolButton`, and through `focus::Pressable` on the buttons and on any pressable element of your own.

```rust
use gpui_glass::focus::Pressable;

SliderRow::new("gain", "Gain", gain, spec).disabled(!linked);
chip_button("apply", "Apply", apply, cx).disabled(!dirty);
// an element of the app's own joins the tab order the same way
div().id("own").on_click(on_click).key_stop(cx);
```

State changes ease instead of jumping:

| What changes | How it moves |
| --- | --- |
| The chosen segment of a `Segmented`, the toolbar's tool in use, the chosen tab of a panel | The fill fades across over `theme::EASE_S`. |
| A slider's halo | Grows under the pointer. |
| A panel minimized or restored | Folds to its header and back over `motion::FOLD_S` (0.22 s); its corners and padding go with it and the body fades. Panels laid out under it follow. |
| A panel's tab | The new body fades in and settles into place over `motion::SWITCH_S` (0.2 s). With a `ViewTransition` its controls turn into the new ones instead. |
| A `Collapsing` group | Its rows slide open and shut, and what is under them moves with them. |
| A `progress_row` | The bar glides to its new value; the percentage shows the real one at once. |

An app gets the same for its own states from `motion`: `eased` for a number (a fill, a width), `switched` for content that is swapped, `Reveal` for rows that fold away. Everything lands at once, and the loaders stand still, when gpui is told to reduce motion (`App::set_reduce_motion`).

```rust
use gpui_glass::motion::{self, Reveal};

// 0 while closed, 1 while open, and the values between on the way
let t = motion::eased("drawer", if open { 1.0 } else { 0.0 }, window, cx);
div().w(px(240.0 * t));
// the page fades in each time `tab` changes
div().opacity(motion::switched("page", tab, window, cx)).child(page);
// rows that slide open under a heading of your own
Reveal::new("advanced", open).child(rows);
```

## What stays with your app

- **Your panes.** Their widths, their names in the saved layout and where they start (`Pane`), and the room your own bars take at the window's edges (`Insets`). A migration hook (`Pane::migrate`) lets a layout line saved by an older version of your app still read.
- **Your icons.** Declare them with `stroke_icons!` and add the set to `Assets`.
- **The picture behind the panels.** Offer it to `frost::offer` from the view that draws it.
- **Your user guide's address** (`help::set_docs_base`). Without one, help tooltips show their text and no `?` button.
- **Kept expressions.** A field's `=expression` is stored beside its value (`SliderEdit::store`), so that your undo and your files hold both.
- **Saving.** `PanelLayout::to_pref`, `LayoutSizes::to_pref`, `InterfaceSettings::to_pref`, `PlotState::to_pref`, `Variables::to_pref` and `Gradient::to_pref` each give you one line of text to store; where it is stored is yours.
- **Sound.** `Player` shows a clip and asks for play, pause and seek; decoding and playing it is yours.
- **Shortcuts for tools.** The toolbar shows them; your root view decides when a bare key picks a tool.

## Versions

The version is the `version` line of `Cargo.toml`, and `gpui_glass::VERSION` gives it to your app. Every release is a tag, `vX.Y.Z`, with a GitHub release, and the crate of that version on crates.io is built from that tag. `CHANGELOG.md` lists what each one changed; what is on `main` and not yet released is under its "Unreleased" heading.

The numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as Cargo reads it. A release that can break your app (a public name removed or renamed, a signature changed, a saved line that no longer reads) raises the first number, one that adds raises the middle, and one that only fixes raises the last. `gpui-glass = "2.0"` accepts later 2.x releases. If you are upgrading from 1.x, see the [migration notes](CHANGELOG.md#upgrading-from-1x) for the new `Tokens::corners` field and the move to FigCraft.

`RELEASING.md` has how a release is cut: `scripts/release.sh prepare` writes it, and the Release workflow tags and publishes it once it is on `main`.

## Tests

```bash
cargo test -p gpui-glass                           # models, tokens, icons, layout
cargo test -p gpui-glass --features test-support   # also the widgets, the menu bar, the toolbar, the settings, the viewport, the run loop, the plot, the table, the tree and styled text, in gpui's headless windows
```

`test-support` turns on gpui-kit's feature of the same name. An app that tests its own views in headless windows turns it on the same way.

## Checks

CI (`.github/workflows/ci.yml`) runs these on Linux for every pull request and every push to staging or main. The tests are run on macOS by hand before a release:

```bash
cargo fmt --all --check
cargo clippy --all-targets --features test-support -- -D warnings
cargo test --features test-support
cargo check --all-targets                       # the library and the examples as an app builds them
cargo clippy --all-targets --no-default-features --features test-support -- -D warnings  # without `code` and `math`
cargo check --all-targets --features driver     # with gpui-kit's driver
cargo clippy -p morph-lab --all-targets --features test-support -- -D warnings  # the app in apps/
cargo test -p morph-lab --features test-support
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

The user guide is an [mdBook](https://rust-lang.github.io/mdBook/) in `docs/`: `mdbook serve docs --open` shows it, `cargo test` compiles its samples and checks its links, and `.github/workflows/docs.yml` publishes it from `main`.

`rust-toolchain.toml` installs rustfmt and clippy with the pinned Rust. On Linux the build needs xkbcommon, fontconfig and freetype: `apt install libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libfreetype-dev`.

## License

Licensed under either of the Apache License, Version 2.0 (`LICENSE-APACHE`) or the MIT license (`LICENSE-MIT`), at your option. The Geist fonts in `assets/fonts` are under the SIL Open Font License (`assets/fonts/OFL.txt`), as are the KaTeX fonts that the `math` feature brings in with the `ratex-katex-fonts` crate.
