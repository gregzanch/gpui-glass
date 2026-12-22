# Changes

Version 0.1.0. Newest first.

- [x] Movable panels in one call: `panels` module. `Panels::new(&layout).show(window, cx, |pane, cx| body)` draws a `PanelLayout`'s panels and connects every gesture on them to it, so an app no longer copies `examples/common/panels.rs` for its own pane type. A body is any element, or a `PaneContent` for a caption, header buttons, a minimized summary or a close button; `visible` is for panes that come and go, `titled` for names that change.
  - Decisions: `Titled` moved into the crate and `layout.rs` is untouched; `show` takes the same `cx` as `render` and hands it to the body, so a body can use `cx.entity()` and `cx.listener`; the panels and the drag layer are one element; the steps (`arrange`, `Drawn::panel`, `Drawn::place`, `drags`) stay public.
  - Not done: the header's pin button and locking a panel in place (use `Drawn::panel` for those), skipping the body of a minimized panel.
  - Verified: headless window tests that drag a header, tab, split, minimize and close through `Panels`; `gallery` and `workspace` run on a virtual display match main pixel for pixel, at rest and after a move, a split and a tab torn out with the pointer. Linux only.
  - Commit 3ea4f92.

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
