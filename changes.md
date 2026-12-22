# Changes

Version 0.1.0. Newest first.

- [x] One-line value binding: `bind` module. `Bind` is on a view's `Context` and on any `Entity`: `bind` (a control that reports a value), `bind_value` (a slider or number chip, given the number out of its `SliderEdit`), `press` (a button) and `bind_with` (the closure also gets the window and the view's context). Each returns the handler the control takes; the closure is only the line that stores the value, and the redraw is asked for.
  - Decisions: the handlers are boxed (`Handler<T>`, `PressHandler`), so they have a name and can be returned from a function or kept in a field; they hold the view weakly; no widget changed, so the old hand-written handlers still work.
  - Not done: a row that takes the value and the binding in one argument (`SliderRow::bound(..)`), which would need the widgets to change.
  - Verified: headless window tests in `src/bind.rs` (a pressed slider reaches the view, each handler stores and asks for one redraw, a dropped model is released), the doc example compiles, all nine examples moved to it and built; `widgets`, `gallery` and `workspace` clicked through under a virtual display on Linux.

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
