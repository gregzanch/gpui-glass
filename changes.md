# Changes

Version 0.1.0. Newest first.

- [x] The theme has one home: `theme::Tokens` is a gpui global, and everything that draws reads it through the app context (`pal(cx)`, `accent(cx)`, `pt(v, cx)`, `tokens(cx)`). `theme::update(cx, ..)` is the one way to change it: it clamps, points gpui-component's theme at the result and redraws. Before, the look was kept in a process-wide static, in the `InterfaceSettings` global and in gpui-component's theme, in step by hand.
  - Breaking: the theme readers take `cx`, and so do the helpers that draw with theme colors, as their last argument: `widgets::{eyebrow, caption, note, warn_note, hairline, field_label, help_label, help_caption, switch_row, dropdown, choice_row, help_choice_row, choice_block, chip_button, icon_button, tool_button, toolbar_divider}`, `glass::{glass, dialog_backing}`, `app::root`. `theme::update` takes `cx` first. `layout::pane_width` takes the scale, and `PanelLayout::set_drawn` takes it as a third argument (the layout read it from the static).
  - Breaking: `InterfaceSettings` is no longer a global. It is read from the tokens (`settings::get`, `InterfaceSettings::of`) and written to them (`settings::change`, `InterfaceSettings::write`). Observe with `settings::observe(cx, |settings, cx| ..)` or `cx.observe_global::<theme::Tokens>(..)`. Careful: an old `cx.observe_global::<InterfaceSettings>(..)` written in a view (a `Context<T>`) still compiles and never fires.
  - Decisions: readers are free functions that take `cx`, so the change at each call site is one argument; a settings change lays the colors over the design's palette again only when a color changed, so a palette an app set itself outlives a change of scale or glass (the way to a light palette); `Toolbar::divider` and `Toolbar::readout` keep their signatures and are built when the bar is drawn.
  - Not done: a light palette and theme presets for it; an extension trait (`cx.pal()`); helpers that need no `cx` (components that read the theme when drawn).
  - Verified on Linux: the tests no longer take turns (the lock in `tests/components.rs` is gone), with new ones for the global, the observer, the clamping, a palette of the app's own and the layout's scale; clippy clean; pictures of all nine examples match main pixel for pixel at the defaults (`frost` is animated and was compared by eye), and so do `settings` started from a saved line and `settings` and `workspace` zoomed to 125% with the keyboard.

- [x] A viewport and a run loop, the two things every simulation otherwise writes for itself: `viewport` and `run` modules. `Viewport` is given a `Camera` (orbit about a target, pan, zoom about a point, fit a box, y or z up), turns drags, the wheel, a pinch and a double click into the camera it reports, and hands the scene a painter (`Draw`: lines, polylines, dots, a grid, the axes). `RunLoop` plays, pauses and steps at a rate in steps per second whatever the display's rate; `run::drive` connects one to a view, `run::transport` is its toolbar buttons, `Clock` is the arithmetic alone, and `Pacer` runs `rest`'s timer and flags.
  - Decisions: the viewport keeps no camera of its own, like the other widgets; orthographic only; left and middle drag orbit, right drag and Shift pan, and a button can go to a tool or stay with the app; a two finger scroll zooms unless `.trackpad()` is asked for, because some platforms report a wheel the way they report a trackpad; the loop runs at most `MAX_STEPS` a frame and drops the rest rather than stall the window; a gap over a quarter second counts as a quarter second.
  - Also: `examples/toolbar.rs` uses `Viewport` in place of its own camera and handlers, `examples/workspace.rs` plays its timeline on a `RunLoop` (it advanced once per redraw), and `examples/simulation.rs` is new.
  - Not done: a perspective camera, filled faces, keys that move the view, saving the camera (no `to_pref`), a driver for a solver on a worker thread. No example uses `Pacer` yet.
  - Verified on Linux: unit tests for the camera and the clock, headless window tests for the gestures, the run loop and the pacer (`tests/viewport_run.rs`), and the three examples driven with a real pointer under Xvfb (orbit, pan, wheel zoom, double click, Play, Pause, Step). Not run on macOS; `.trackpad()` and the pinch were only driven with simulated events.
  - Commit b36533b.

- [x] A layout component that makes an app-like window simple to set up: `app_layout` module. `Layout::row` / `Layout::column` hold `Section`s (glass cards with a title, or `plain`) and nested layouts; each is `size(points)` or `flex(weight)` with `min` / `max`; the gaps are dividers that drag, double click to reset. Also `app::GlassApp`, which starts the app and opens its window in one call, and `app::root`.
  - Decisions: named `app_layout` because `layout` is the floating `PanelLayout`; the layout fills the window unless given a `frame`; dragged sizes are kept per layout while it is drawn.
  - Not done: saving the dragged sizes (no `to_pref` yet), collapsing a section.
  - Verified: unit tests for the sizing, a headless window test that checks every section's bounds and drags three dividers, a screenshot of `examples/layout.rs`.
  - Commit 8de9419.

- [x] A component that handles the interface settings: `settings` module. `InterfaceSettings` (scale, the seven colors, glass opacity, glass blur) lives in a gpui global, is saved as one line of text (`to_pref` / `from_pref`), and `settings::init` binds Cmd/Ctrl `+`, `-`, `0` to the scale. `InterfaceSettingsPanel` is the rows that edit it.
  - Decisions: the scale steps through fixed stops (75% to 150%, the range gpui can honor); a damaged saved line keeps what it can; saving stays with the app (observe the global).
  - Verified: unit tests for the model, headless window tests for the keys and the panel (`tests/components.rs`), screenshots of `examples/settings.rs` at the defaults and from a saved line.
  - Commit 7682a42.
- [x] A slim one-row toolbar like Figma's, at the top or bottom of the window: `toolbar` module. `Toolbar` with a mode switch, `ToolButton`s (selected, toggled, disabled, tooltip with shortcut), dividers, readouts and any element; `tool_for_key` for bare-key shortcuts; `on_bounds` feeds `PanelLayout::set_dock`.
  - Decisions: the bar keeps no state and only shows shortcuts; the app decides when a bare key picks a tool.
  - Verified: unit tests for `tool_for_key`, headless window tests for presses, placement and reported bounds, screenshots of `examples/toolbar.rs` at both edges and `examples/workspace.rs` (docked).
  - Commit 7682a42.
- [x] More examples: `minimal`, `widgets`, `icons`, `settings`, `toolbar`, `frost`, `workspace`, beside `gallery`. Shared code in `examples/common`; `GLASS_SCREENSHOT` no longer takes the keyboard.
  - Also: ten more glyphs (39), theme helpers `on_accent`, `luminance`, `clamp_glass_opacity`, `clamp_blur_radius`.
  - Verified: every example built, run in screenshot mode and its picture inspected. Pointer gestures in the examples (dragging the 3D view, moving panels) were not driven by hand.
  - Commits 7682a42, d428f5b.
