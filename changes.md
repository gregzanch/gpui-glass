# Changes

Version 0.1.0. Newest first.

- [x] Movable panels in one call: `panels` module. `Panels::new(&layout).show(window, cx, |pane, cx| body)` draws a `PanelLayout`'s panels and connects every gesture on them to it, so an app no longer copies `examples/common/panels.rs` for its own pane type. A body is any element, or a `PaneContent` for a caption, header buttons, a minimized summary or a close button; `visible` is for panes that come and go, `titled` for names that change.
  - Decisions: `Titled` moved into the crate and `layout.rs` is untouched; `show` takes the same `cx` as `render` and hands it to the body, so a body can use `cx.entity()` and `cx.listener`; the panels and the drag layer are one element; the steps (`arrange`, `Drawn::panel`, `Drawn::place`, `drags`) stay public.
  - Not done: the header's pin button and locking a panel in place (use `Drawn::panel` for those), skipping the body of a minimized panel.
  - Verified: headless window tests that drag a header, tab, split, minimize and close through `Panels`; `gallery` and `workspace` run on a virtual display match main pixel for pixel, at rest and after a move, a split and a tab torn out with the pointer. Linux only.
  - Commit 3ea4f92.

- [x] A panel layout that fits any app's window, not one app's: `layout` module, now `src/layout/` (`mod`, `insets`, `arrange`, `gesture`, `snap`, `edit`, `pref`, `tests`). Every name that was public still is, at the same path.
  - Insets: `Insets { top, right, bottom, left }` is the room the panels keep from the window's edges (`PanelLayout::with_insets`, `set_insets`, `insets`). The default is what was fixed before (`theme::PANEL_TOP` at the top, `theme::EDGE` elsewhere), so nothing moves until an app says so. `clear_dock` forgets the bottom dock.
  - Anchors: `Anchor::Corner(Corner, Flow, slot)` docks a group in any corner, side by side (`Flow::Row`) or stacked (`Flow::Column`). `Anchor::Left(n)` and `Anchor::Right(n)` are the top-left row and the top-right column (`Anchor::dock`). Saved as `TLc0`, `BRr1` and so on; older lines read as before.
  - Snapping: a moved or resized panel snaps to the insets, to a gap beside a neighbor and level with the neighbor above, below or beside it, within `SNAP_DISTANCE` (8 points; `set_snap_distance`, 0 for off). `drag_free_to` follows the pointer without snapping, `snap_lines` gives the lines snapped to, and `snap_move` / `snap_resize` are the plain functions.
  - Saved tiled sizes: `app_layout::LayoutSizes`, held by the app and given to the outermost `Layout` (`Layout::sizes`). `to_pref` / `from_pref` are one line of text; `revision` changes when a drag ends or sizes are put back.
  - Decisions: a panel over a drop target does not snap; a snap that would break a size limit is let go; the insets and the snap distance are the app's and are not in the saved line; a bottom-centered group still starts above a dock's height (`bottom_edge`) and a bottom-corner group sits on the bottom inset; a layout whose children changed since the sizes were saved starts from the app's sizes.
  - Not done: drawing snap guides and passing a held modifier to `drag_free_to` (both belong to the wiring between the layout and its panels); a moved panel does not follow the window's right or bottom edge when the window is resized.
  - Verified on Linux: unit tests for insets, corners, the saved line and snapping; the old layout tests unchanged but for their panes' names; a headless window test that drags dividers and reads the saved sizes back in a second window (`tests/layout_sizes.rs`); `gallery` and `workspace` drawn the same as before, pixel for pixel; `examples/layout.rs` with dividers dragged and started again from its saved line (`GLASS_LAYOUT_SIZES`); a panel dragged beside another in `gallery`, which snapped to the gap. Not run on macOS.
  - Commit 856e23d.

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

- [x] Units as a type: `units` module. A `Unit` writes a field's value with its unit and reads typed text back, with SI prefixes: "12 cm" typed into a millimeter field is 120 (it used to read as 12), and a unit the field does not know is refused. `SliderSpec::with_unit` / `.unit`, `NumberField::with_unit` / `.unit`; ready units (`METER`, `SECOND`, `HERTZ`, `PASCAL`, `DEGREE`, `PERCENT` and more) and `Unit::new` / `Unit::si` for an app's own.
  - Decisions: the model's unit, the shown prefix (fixed or picked from the value with `auto`) and the precision are separate; a number typed alone is in the unit on show; a field opens for typing with its unit ("12.5 mm"); a prefix typed alone ("4.7k") is read only with `.shorthand()`; one-letter symbols match by case ("m" is not "M"), longer ones do not ("khz"). Fields without a `Unit` are unchanged, and `parse_number` / `parse_si_meters` stay.
  - Not done: units with an offset (°C, °F), compound units worked out from their parts ("m/s" is one symbol), showing the refusal's reason under a chip (the box stays open, as for any text that will not parse).
  - Verified: unit tests for parsing, writing and the round trip, headless window tests that type into a slider and a chip, and `examples/widgets.rs` driven by hand under a virtual display (Linux).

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
