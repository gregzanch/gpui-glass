# Changelog

What changed in each version of gpui-glass, for someone who builds an app on it. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html); the README's "Versions" section says what a version number promises, and `RELEASING.md` how a release is cut.

A change that an app can notice gets a line under Unreleased in the pull request that makes it. `changes.md` keeps the longer notes behind each piece of work.

## [Unreleased]

## [2.1.0] - 2026-12-31

### Added

- `MorphStyle` says how a `ViewTransition` moves. `MorphStyle::rain()` makes the parts merge and split like raindrops: they snap together as they touch, wobble, stretch to a neck and pinch off. `syrup()` and `snappy()` are two more, and `classic()` is the look there was, which stays the default. Set one with `.morph_style(..)`, for one pair with `.morph_with(..)`, or for floating panels with `Morphs::style`.
- The Morph Lab, an app in `apps/morph-lab` for tuning a `MorphStyle` (`cargo run --release -p morph-lab`): a window full of examples, one for each kind of change, a slider for every number, presets to start from and save, and the result as Rust code. It has a version and a changelog of its own.
- `live::LivePicture` shows an animation behind the glass, painted on a thread of its own. `live::Hopf` is one to start with, the Hopf fibration in motion, and `live::Painter` or a closure makes your own. `GLASS_BACKDROP=hopf` puts it behind any example.
- `frost::backdrop_in(window, cx)` gives the blurred backdrop of one window.
- `ViewTransition::progress` holds a change at any point, for a gesture. `show_outlines` and `on_frame` show what it draws and what that took.
- `.morph_box()` lets a transition draw the fill and border of a `div` of your own, as it does for the crate's buttons. `MorphStyle::alone` gives named parts with no partner a way in and out.
- `LiquidText` is a paragraph that bends with the drop it is in while a `ViewTransition` runs. `MorphStyle::text` says how: `MorphText::Drift` carries whole letters along, `Lens` bends the letters themselves, and `Wave` turns the old words into the new ones where a ring of water runs across them. `squeeze`, `refraction`, `lens`, `ripple`, `ripple_length` and `dispersion` tune it. `transition::add_text_outlines` lets it bend a font of your own.
- More light and shadow on moving shapes: `MorphStyle` has `light` (where it comes from), `rim` and `rim_reach`, `glint`, `backlight`, `shade`, and a soft `shadow` with `shadow_far` and `shadow_soft`. All but `shine` are off in the crate's own styles.
- `Droplets` draws shapes that run together when they come near and part when they are pulled away, wherever your app puts them.
- `window_frame`: windows opened with `GlassApp` or `window_frame::open` draw a title bar, buttons, round corners and a shadow of their own where the desktop draws none (GNOME on Wayland). `window_frame::content` says which part of the window the root view fills, and `GlassApp::size` is the size of that part.
- `catalog::JSON`, also `assets/widgets.json` in the repository: every widget with an id that stays, its properties, its variants, the Rust that makes it and an example, for design tools and coding agents to read.

### Changed

- A change to a third view in the middle of another sets off from the shapes on screen instead of finishing the first at once.
- The outlines of a transition take less time to work out, and nothing is worked out again while a change is held.

### Fixed

- Every window has a frosted backdrop of its own. Two windows with different pictures behind their panels took turns with one, so the glass of each showed the other's.
- The blur behind the glass follows a moving picture up to 60 times a second instead of 20.
- The shapes of a transition no longer shift by up to half a pixel from frame to frame.
- Parts that merge or split as drops (`MorphStyle::rain()` and the others) no longer stop for a moment in the middle of the change.
- A part with the same name in both views no longer leaves a faint copy behind when `MorphStyle::alone` is not `Fade`.
- Windows opened with `GlassApp` or `window_frame::open` animate at the full rate of the screen while another window is the active one. gpui held them to 30 frames a second, so with two windows open one always moved in steps. An `inactive_frame_interval` other than gpui's default is kept.

## [2.0.0] - 2026-12-30

### Upgrading from 1.x

- Set `gpui-glass = "2.0"` in `Cargo.toml`. If you list every field of `theme::Tokens`, add `corners: CornerStyle::ROUND` to keep the previous appearance.
- The design library is now a FigCraft file, `assets/gpui-glass.figcraft`, in place of the Lunacy file `assets/gpui-glass.free`. It has the same variables, text styles, icons and components, and it is published as a local library, so an app's own design file can use the components and follow their updates.
- The agent skill `gpui-glass-figcraft` replaces `gpui-glass-lunacy`. It reads, changes and renders design files with `figcraft-cli`, offline and with no plugin or open window. `scripts/install-skill.sh` installs it and removes the old one.

### Added

- Squircle corners: `theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE)` draws panels, buttons, tabs, fields, rows, plots and notifications with corners that ease into their sides. `CornerStyle` sets the smoothing and the size of the corners. The default, `CornerStyle::ROUND`, looks as before. Popups and text boxes, which gpui-component draws, stay round.
- `Skin` gives an element of your own the same corners (`div().skin(Skin::new(px(12.0)).fill(color), cx)`). `corners::paint` and `corners::path` do the same in a canvas. `GLASS_CORNERS=squircle` starts any example with them.
- `skills/gpui-glass-code`: an agent skill for writing apps with the crate, with three apps to start from, the rules, a page of the calls, the common mistakes, and a script that looks up a name in the version an app uses and checks its code. `scripts/install-skill.sh` installs it with the others, or by name.
- `SliderRow::on_change_end` is called once when the user has finished a change, with its last value: at the end of a drag, and at once for a typed value, an arrow key or a double click. Use it for undo entries, saving and slow work.
- `ViewTransition` animates tab and page changes. Name controls with `.morph_part("name")` and map them with `.morph([..], [..])` to move, merge or split them while their contents crossfade. Run `cargo run --example transition` to try it.
- `Panels::morphs` adds transitions to floating panel tabs. Use `GlassPanel::fade_body(false)` to disable the built-in fade when you supply your own transition.

### Fixed

- The guide's sample of a headless test imports the trait it uses.
- A press on a button that an app puts in a floating panel's header (`PaneContent::actions`, `GlassPanel::actions`) no longer drags the panel, or tears the lower pane out of a split one. An app that stopped the press itself can leave that out.

## [1.7.0] - 2026-12-29

### Added

- Interactive plots, waveform lanes and player displays have a top-right zoom and pan lock. It appears on hover and stays visible while locked. `PlotState` saves the lock with the view.
- `MeasurementCursors` reports sample differences, slope, frequency and RMS. `PlotNavigator` controls the visible range. `RangeSlider` selects an interval on a linear or logarithmic rail.
- `NodeEditor`, `TimelineEditor` and `CurveEditor` edit typed connections, timed regions and keyframes, and linear, spline or Bézier curves.
- `MultiSelect` filters options and shows removable chips. `Table::editable` adds inline editing, rectangular selections and tab-separated copy and paste.
- `LogConsole` shows a searchable, bounded live log. `ToastStack` displays timed messages with actions and progress. Run `cargo run --example workbench` to try the new controls.
- Controls animate state changes by default. Notifications slide and fade in and out. `gpui_glass::init` follows the system reduced-motion preference, including changes while the app runs.

## [1.6.0] - 2026-12-29

### Added

- `PolarPlot` draws full circles and semicircles with interactive bearing selection. `Plot` supports heatmaps with color scales, shaded intervals and uncertainty bands. `Series` supports shaped markers, stems, bars and histograms.
- `MetricTile` pairs a label and formatted value with an optional note. The `scientific` example links tiles to a polar plot and heatmap.
- `SplitButton` pairs a primary action with a menu of alternatives. Both halves support the keyboard. The widgets example and Lunacy library include a Merge button.

### Changed

- Primary and split buttons now use white text and icons on deep purple (`#7054D8`) with the default lavender accent. `Tokens::primary_button_colors()` returns the fill and foreground for matching custom content.

## [1.4.0] - 2026-12-28

### Added

- Right-click a `Waveform` and choose "Colored by frequency": red where the sound is low, green in the middle, blue where it is high, and the mix where it is several, with a key over the lanes. `Waveform::bands` sets where the bands meet (300 Hz and 3 kHz by default).

## [1.3.0] - 2026-12-28

### Added

- Right-click a `Waveform` to switch its lanes between the waveform and a spectrogram, with a linear or logarithmic frequency axis and a readout of frequency and level. The time zoom and the playhead stay.
- A `Waveform` is marked for the debug dump and the driver: a `group` whose value is the view on show.

## [1.2.0] - 2026-12-24

### Added

- Right-click `Player` for waveform, spectrogram and live FFT views, time and amplitude zoom and optional whole-clip looping. `PlayClock` can repeat a clip. `Peaks::of` now keeps the samples; `Peaks::from_shared` accepts an `Arc<[f32]>` without copying.

## [1.1.0] - 2026-12-24

### Added

- The design library, `assets/gpui-glass.free` in the repository, has the menu bar, the command runner, styled text, code blocks, math and the split panel, and its settings panel matches the crate's again.

### Changed

- The glass is a little less clear and a little more blurred to start with: `theme::DEFAULT_GLASS_OPACITY` is 0.86 (it was 0.8) and `theme::DEFAULT_BLUR_RADIUS` is 18 points (12). A saved settings line keeps the values it holds.
- The examples draw a quiet 3D scene behind their panels, in place of the blue and rose rings.

## [1.0.0] - 2026-12-24

### Added

- `command_runner`: `CommandRunner`, a bar that opens over the window (Cmd-Shift-P, or Ctrl-Shift-P off macOS, once `bind_key` is called), suggests the app's commands as the user types, with each one's description and shortcut, and runs the chosen one. A `Command` is an action, whose shortcut is looked up, or a closure. It opens, grows and closes with an animation. `Command` and `CommandRunner` are in the prelude.
- Example: `commands`.
- `menu_bar`: `MenuBar`, a slim bar of the app's menus along the top of the window, for the platforms whose system has no menu bar. It draws the menus given to `cx.set_menus`, which macOS shows itself, with the shortcut each action is bound to. `menu_bar::height(cx)` is the room it takes, 0 on macOS.
- `GlassApp::menus` sets the app's menus once its key bindings are made.
- `Layout::below_menu_bar` leaves the bar's room at the top of the window.
- A user guide, at <https://gregzanch.github.io/gpui-glass/>: a page for each part of the crate, with samples that are compiled by its tests.
- `expr`: an expression language for the value fields. `=5+2*6`, `=sqrt(2)*3 m`, `=1/f`: `+ - * / % ^`, functions, constants, and values with units whose dimensions are checked.
- `variables`: `Variables`, named values that every field's expression can use, saved as one line with `to_pref`, and `VariablesPanel`, the list that edits them. A number in it drags like a slider's; a double click types.
- `SliderRow::formula` and `NumberField::formula` keep an expression in that language, follow the variables it uses, and offer names while it is typed. `SliderEdit::store` writes a value and its expression.
- `ScrubPace::Snap`: holding Option/Alt while dragging a number stops at its snap, its step, or round numbers. With the arrows it goes from one to the next.
- A value box says under itself why the typed text was refused, and a kept expression shows on hover.
- `rich_text`: `RichText`, text with words in bold, italic, struck out, underlined, highlighted or as code, and math, built by hand or from markup (`RichText::markup("**bold** ~~gone~~ $x^2$")`). `Emphasis` styles one string (`"new".bold()`).
- `code`: `CodeBlock` shows a snippet in the colors of its language (more than 150), with a title, line numbers, highlighted lines and a copy button. `code::highlight` is the reading alone.
- `math`: `Math` and `Formula` set LaTeX math as KaTeX does, in a line or on one of its own.
- `theme`: the bold and italic faces of Geist and Geist Mono are bundled, so `font_weight(FontWeight::BOLD)` and `italic()` show in them.
- The features `code` and `math`, on by default. Turn them off to leave out the grammars and the KaTeX fonts, and the crates that read them.

### Changed

- Labels, captions, notes, badges, buttons, table cells and section titles take a `RichText` where they took a string. Strings work as before.
- A field that keeps an expression, with `.formula` or `.expression`, is locked: it does not drag or nudge, and a slider's rail is dimmed. It used to drop the expression on a drag. Type a plain number to unlock it.
- A `SliderRow` or `NumberField` without `.expression` now reads `=expressions` and takes their value once.
- `ScrubPace` has a new variant, `Snap`: a `match` over it needs an arm for it.

## [0.2.0] - 2026-12-24

### Added

- `viewport`: `Viewport` and `Camera` (orbit, pan, zoom about the pointer, fit a box) with a painter for lines, grids and axes.
- `run`: `RunLoop` plays, pauses and steps a simulation at its own rate, with `drive`, `transport`, `Clock` and `Pacer`.
- `plot`: `Plot` for engineering data over linear or log axes, which the user zooms, pans, restyles and annotates, and `Waveform` for long recordings. `PlotState` saves as one line.
- `table`: `Table`, with columns that sort and resize and rows that select.
- `tree`: `Tree`, which keeps what is open and selected by id.
- `controls`: `checkbox_row`, `Collapsing` and `progress_row`.
- `units`: `Unit` writes a field's value with its unit and reads typed units back with SI prefixes. `SliderSpec` and `NumberField` take one with `with_unit` or `.unit`.
- `bind`: `Bind` gives a control its handler from the one line that stores the value (`cx.bind`, `cx.bind_value`, `cx.press`, `cx.bind_with`).
- `panels`: `Panels::new(&layout).show(..)` draws a `PanelLayout`'s panels and connects their gestures in one call.
- `layout`: `Insets` for the room panels keep from the window's edges, `Anchor::Corner` to dock a group in any corner, and snapping of a moved or resized panel to the insets and its neighbors.
- `app_layout`: `LayoutSizes` saves the sizes the user dragged as one line.
- `focus` and `motion`: every button is a Tab stop that Enter and Space press, a `Segmented` moves with the arrow keys, an open value nudges with Up and Down, and a ring shows the keyboard focus. `.disabled(true)` on `SliderRow`, `NumberField`, `Segmented` and any `Pressable`. `motion::eased` eases a number to its target.
- `theme`: spacing and size tokens. `Metrics` is one table of gaps, paddings, control heights and radii, and `theme::sizes(cx)` hands a view that table at the interface scale, so a row built from it matches the crate's own. `theme::scaled(v, cx)` scales a one-off length.
- `theme::Density`: `Comfortable` or `Compact`, which has shorter rows, smaller controls and tighter gaps. It is in `InterfaceSettings` (`density`), saved as `density=compact`, and `InterfaceSettingsPanel` has a switch for it.
- `toolbar::height(cx)`: the bar's height at the live density.
- `prelude`: `use gpui_glass::prelude::*;` is the one import an app's files need. It brings in gpui and the names an app uses most.
- `VERSION`: the crate's version, for an app to show or log.
- `feedback`: loaders for work with no progress to report (`spinner`, `dots`, `bars`, `pulse`), `skeleton` and `skeleton_lines` for content on its way, `empty_state`, `badge`, `live_badge` and `loading_row`.
- `player`: `Player`, a clip's waveform with a playhead to seek with, play and pause, stop and the time. `Peaks` is the waveform's outline and `PlayClock` a playhead on the wall clock. The app plays the sound.
- `gradient`: `Gradient`, color stops along 0 to 1 with six presets, a color table and a saved line, and `gradient_bar`.
- `history`: `History<S>`, undo and redo over whole states, where quick changes of one name are one entry.
- `motion`: `eased_over` (a change with its own duration), `switched` (content that is swapped), `phase` (a repeating cycle), `Reveal` (content that opens by height), `ease_in_out`, `lerp` and `child_id`.
- `widgets::primary_button`: the accent-filled button for a panel's main action.
- `debug`: debug mode. Every control carries a `Mark` (role, label, value, state) that gpui-kit's headless tests and driver find it by; `GLASS_DEBUG_DUMP=<file>` and `ctrl-alt-shift-d` write the windows' elements and the state the app handed to `debug::record`; `ctrl-alt-shift-o` (or `GLASS_DEBUG_OVERLAY=1`) outlines and numbers the elements. `Mark` and `Marked::mark` are for an app's own controls.
- Features `driver` and `driver-in-release`, which forward gpui-kit's driver: clicks, keys, text, screenshots and element queries in the running app, asked for with `GPUI_KIT_DRIVER`.
- `skills/gpui-glass-verify`: an agent skill for testing, driving and inspecting gpui apps, with the `glassctl` helper, and `scripts/install-skill.sh` to install it for all projects.
- `skills/gpui-glass-lunacy`: an agent skill for building and maintaining Lunacy design files for gpui apps, with the `lunacyctl` helper that writes and verifies `.free` files. `scripts/install-skill.sh` now installs every skill, or the ones named.
- Examples: `simulation`, `plots`, `data` and `feedback`.
- On crates.io: `gpui-glass = "0.2"`. A version there is built from the tag of the same version.

### Changed

- **Breaking:** built on gpui-kit 1.1, which brings gpui 0.3.0, up from gpui-kit 0.12. An app moves to `gpui-kit = "1.1"` in the same step, because its gpui has to be the same crate as this one's. In gpui 0.3.0 a window opens on a later turn of the loop: `gpui_kit::open_window` hands back a task to detach or await where it returned a result. `GlassApp` does that for you.
- With gpui-kit 1.1 an empty checkbox has a brighter border, and a `checkbox_row` sits one pixel lower.
- The license is MIT OR Apache-2.0, in place of GPL-2.0-or-later. The bundled Geist fonts are under OFL-1.1, which `Cargo.toml` now says too.
- **Breaking:** the theme lives in one gpui global, `theme::Tokens`. The readers (`pal`, `accent`, `pt`, `tokens`) and the helpers that draw with theme colors take `cx` as their last argument, as in `pal(cx)` and `widgets::eyebrow("Scene", cx)`. `theme::update` is the one way to change it.
- **Breaking:** `InterfaceSettings` is no longer a global of its own. Read it with `settings::get`, change it with `settings::change` and observe it with `settings::observe`.
- **Breaking:** `theme::Tokens` has a new field, `metrics`, and `InterfaceSettings` a new one, `density`. A struct literal of either needs it, or `..Default::default()`.
- The interface scale grows controls and the gaps between them, not only text, and now runs to 200%. At a scale other than 100% rows are taller or shorter than they were; at 100% nothing moves. `Segmented::height` and `icon_button`'s diameter are sizes at 100% that grow with the scale.
- `feedback`, `player` and `gradient_bar` follow the density and the interface scale. Sizes given to them (`Loader::size`, `Skeleton::height`, `Player::wave_height`, `GradientBar::height`) are design points that grow with the scale. At 100% and the comfortable density nothing moves. `skeleton_lines` returns a `SkeletonLines` element in place of a `Div`.
- The chosen segment, the toolbar's tool in use and a slider's halo fade between states instead of switching at once.
- A panel folds to its header and back when minimized or restored, instead of jumping. Its body stays drawn for the 0.22 s the fold takes.
- A panel's chosen tab fades across, and the body of a newly chosen tab fades in.
- A `Collapsing` group's rows slide open and shut. They stay drawn (and `COLLAPSING_BODY` stays findable) until the slide ends.
- A `progress_row`'s bar glides to a new value.
- A unit typed into a field with a `Unit` is converted, so "12 cm" in a millimeter field is 120. Fields without a `Unit` read text as before.
- With the `test-support` feature each control holds one more child element, its mark (see `debug`): it draws nothing and takes no presses, and it shares the control's id, so `window.find("apply")` in a gpui-kit test finds the button made with that id. Without the feature nothing is added.
- A `switch_row`'s switch has an accessible name, the row's label.
- `Pressable` is implemented for elements that are also gpui `Element`s, which every element it was used on is.

### Fixed

- After Enter or Escape closed a value box, no key did anything until the next click. The keyboard now stays on the closed field.

## [0.1.0] - 2026-12-21

The crate as it left beluga's app and became a repository of its own. It was not tagged.

### Added

- `theme`: design tokens, the live palette, five color themes and the bundled Geist fonts.
- `glass`: `glass()`, `frosted_glass()` and `GlassPanel`, a floating panel with a header, tabs, a scrolling body and resize grips.
- `layout`: `PanelLayout`, where the panels sit and the gestures that move, merge, split, tear out, resize and pin them, saved as one line.
- `frost`: the frosted backdrop behind the panels.
- `widgets`: `SliderRow`, `NumberField`, `switch_row`, `Segmented`, text rows, dropdowns and buttons.
- `app` and `app_layout`: `GlassApp` starts an app and opens its window in one call, and `Layout` tiles the window into `Section`s with dividers that drag.
- `toolbar`: `Toolbar`, a slim one-row bar for modes, tools and view controls.
- `settings`: `InterfaceSettings` (scale, colors, glass opacity and blur), its keys and `InterfaceSettingsPanel`.
- `color_picker`, `help`, `icons` (39 glyphs), `hide`, `rest` and `pointer`.
- Examples: `gallery`, `minimal`, `widgets`, `icons`, `settings`, `toolbar`, `frost`, `workspace` and `layout`.

[Unreleased]: https://github.com/gregzanch/gpui-glass/compare/v2.1.0...HEAD
[2.1.0]: https://github.com/gregzanch/gpui-glass/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/gregzanch/gpui-glass/compare/v1.7.0...v2.0.0
[1.7.0]: https://github.com/gregzanch/gpui-glass/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/gregzanch/gpui-glass/compare/v1.4.0...v1.6.0
[1.4.0]: https://github.com/gregzanch/gpui-glass/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/gregzanch/gpui-glass/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/gregzanch/gpui-glass/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/gregzanch/gpui-glass/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/gregzanch/gpui-glass/compare/v0.2.0...v1.0.0
[0.2.0]: https://github.com/gregzanch/gpui-glass/compare/274951460fb8b232ab06df63f7a34048fb533ff8...v0.2.0
[0.1.0]: https://github.com/gregzanch/gpui-glass/tree/274951460fb8b232ab06df63f7a34048fb533ff8
