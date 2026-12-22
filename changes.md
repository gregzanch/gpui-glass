# Changes

Version 0.1.0. Newest first.

- [x] A panel layout that fits any app's window, not one app's: `layout` module, now `src/layout/` (`mod`, `insets`, `arrange`, `gesture`, `snap`, `edit`, `pref`, `tests`). Every name that was public still is, at the same path.
  - Insets: `Insets { top, right, bottom, left }` is the room the panels keep from the window's edges (`PanelLayout::with_insets`, `set_insets`, `insets`). The default is what was fixed before (`theme::PANEL_TOP` at the top, `theme::EDGE` elsewhere), so nothing moves until an app says so. `clear_dock` forgets the bottom dock.
  - Anchors: `Anchor::Corner(Corner, Flow, slot)` docks a group in any corner, side by side (`Flow::Row`) or stacked (`Flow::Column`). `Anchor::Left(n)` and `Anchor::Right(n)` are the top-left row and the top-right column (`Anchor::dock`). Saved as `TLc0`, `BRr1` and so on; older lines read as before.
  - Snapping: a moved or resized panel snaps to the insets, to a gap beside a neighbor and level with the neighbor above, below or beside it, within `SNAP_DISTANCE` (8 points; `set_snap_distance`, 0 for off). `drag_free_to` follows the pointer without snapping, `snap_lines` gives the lines snapped to, and `snap_move` / `snap_resize` are the plain functions.
  - Saved tiled sizes: `app_layout::LayoutSizes`, held by the app and given to the outermost `Layout` (`Layout::sizes`). `to_pref` / `from_pref` are one line of text; `revision` changes when a drag ends or sizes are put back.
  - Decisions: a panel over a drop target does not snap; a snap that would break a size limit is let go; the insets and the snap distance are the app's and are not in the saved line; a bottom-centered group still starts above a dock's height (`bottom_edge`) and a bottom-corner group sits on the bottom inset; a layout whose children changed since the sizes were saved starts from the app's sizes.
  - Not done: drawing snap guides and passing a held modifier to `drag_free_to` (both belong to the wiring between the layout and its panels); a moved panel does not follow the window's right or bottom edge when the window is resized.
  - Verified on Linux: unit tests for insets, corners, the saved line and snapping; the old layout tests unchanged but for their panes' names; a headless window test that drags dividers and reads the saved sizes back in a second window (`tests/layout_sizes.rs`); `gallery` and `workspace` drawn the same as before, pixel for pixel; `examples/layout.rs` with dividers dragged and started again from its saved line (`GLASS_LAYOUT_SIZES`); a panel dragged beside another in `gallery`, which snapped to the gap. Not run on macOS.
  - Commit 856e23d.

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
