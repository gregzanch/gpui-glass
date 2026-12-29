# gpui-glass-verify reference

## Driver commands

One command per line; `#` starts a comment. Each gets a one-line JSON reply, `{"ok":true,...}` or `{"ok":false,"error":"..."}`. Positions are window points from the top left corner.

| Command | Does |
| --- | --- |
| `windows` | lists windows: id, title, size, which one is the target |
| `target <id or title>` | makes another window the target of later commands |
| `find <selector>` | lists matching elements: role, label, value, bounds, state, path |
| `move <target>` | moves the pointer (hover, tooltips) |
| `click <target> [left\|right\|middle] [count=2] [mods=cmd,shift]` | presses and releases |
| `down <target> [button] [mods=..]`, `up <target> ...` | one half of a press, to look at the state in between |
| `drag <target> [to] <target> [steps=8] [duration=300] [mods=..]` | press, move, release; `duration` in ms spreads the moves |
| `scroll <target> <dx> <dy> [lines\|pixels]` | wheel at the target; pixels unless `lines` |
| `key <keystroke>...` | `key enter`, `key cmd-s`, `key secondary-a` (cmd on macOS, ctrl elsewhere); runs key bindings, types no text |
| `type [delay=<ms>] <text>` | types the rest of the line into the focused element |
| `wait <ms>` | lets time pass while frames are drawn (up to 600000) |
| `frame [n]` | draws n frames (default 1) |
| `screenshot <file.png>` | saves the target window as drawn; reply has `width`, `height`, `scale` |
| `record start <file.mp4\|file.gif> [fps=30]`, `record stop` | records the window; needs `ffmpeg` on PATH |
| `resize <width> <height>` | resizes the window, in points |
| `appearance light\|dark` | switches the system appearance the app sees |
| `foreground on\|off` | lets the app come to the front (macOS); leave it off |
| `quit` | quits the app |

A target is `x y` or a selector. Selector terms, combined with spaces:

- `label:Save`, `label:"Save as"`: the exact, case-sensitive name.
- `id:apply`: the last part of the element's id path.
- `role:button`: lowercase, no separators (`checkbox`, `radiobutton`, `spinbutton`, `combobox`, `treeitem`, `columnheader`).
- `within=<id>`: only under an ancestor with that id. `nth=0`: the first of several, top to bottom then left to right.

Several matches are an error unless exactly one is visible. A click by selector lands on the center of the element's bounds and is refused if the element is not visible, is outside the window, or reports `disabled`.

### Environment

| Variable | Effect |
| --- | --- |
| `GPUI_KIT_DRIVER=stdin` | commands from standard input, replies on standard output; quits at the end, exit 1 if a command failed |
| `GPUI_KIT_DRIVER=socket:<path>` | serves a Unix socket (a named pipe on Windows) until `quit`; what `glassctl` uses |
| `GPUI_KIT_DRIVER_SIZE=1100x700` | size of new windows, in points |
| `GPUI_KIT_DRIVER_FOREGROUND=1` | normal activation; do not set it during agent work |
| `GLASS_DEBUG_DUMP=<file.json>` | gpui-glass: debug mode on; `ctrl-alt-shift-d` writes the dump there |
| `GLASS_DEBUG_OVERLAY=1` | gpui-glass: debug mode on with the outlines showing; `ctrl-alt-shift-o` toggles them |

The driver starts only with the `driver` feature, in a build with debug assertions (or the `driver-in-release` feature, which lets any process of the same user control the app: never ship it).

## glassctl

```text
glassctl [-n NAME] start [--size WxH] [--overlay] [--cwd DIR] [--timeout S] -- <command...>
glassctl [-n NAME] send <command>...        (no arguments or -: commands from stdin)
glassctl [-n NAME] dump [--json] [--all] [--role R] [--label TEXT]
glassctl [-n NAME] shot [--overlay] [file.png]
glassctl [-n NAME] stop
glassctl status
```

A session lives in `/tmp/gpui-glass-verify-<uid>/<name>/`: `app.log` (the app's output, build errors included), `state.json` (the last dump), `shot-*.png`. `-n` names a second session when two apps run at once. `dump` hides invisible and role-less elements unless `--all`.

## The dump

```json
{
  "glass": "0.1.0",
  "state": {"muted": "false", "volume": "0.7"},
  "text_scale": 1,
  "windows": [
    {"id": 1, "title": "Sound", "width": 640, "height": 400, "scale": 2, "active": false,
     "elements": [
      {"n": 1, "id": "volume", "role": "slider", "label": "Volume", "value": "70%", "numeric": 0.7, "bounds": {"x": 55, "y": 115, "width": 258, "height": 20}, "visible": true, "path": ["sound", "volume"]}
     ]}
  ]
}
```

- One element per line, so `grep '"label": "Volume"' state.json` works.
- `n` is the number the overlay draws. `value` is what the control shows; `numeric` the number behind it.
- `checked`, `selected`, `expanded`, `disabled`, `focused` appear only when the element reports them: absent is "not reported", not false.
- Elements are those of the last frame drawn, sorted top to bottom then left to right. Only marked elements appear: plain text and custom-painted canvases (plots, viewports) do not. Use `state` and screenshots for those.
- `active: false` is normal: the driver keeps the app in the background.

## What gpui-glass controls report

| Control | Role | Label | Value and state |
| --- | --- | --- | --- |
| `GlassPanel` | `group` | its title | `expanded`: not minimized |
| a panel's tab | `tab` | the pane's title | `selected` |
| a panel's pin, minimize, close | `button` | the button's id | pin: `selected` |
| `Section` | `group` | its title, or its id | |
| `SliderRow` | `slider` | the row's label | the readout, `numeric` |
| `NumberField` | `spinbutton` | its prefix, or its id | what it shows, `numeric` |
| `switch_row` | `switch` | the row's label | `checked` |
| `checkbox_row` | `checkbox` | the row's label | `checked` |
| a segment of `Segmented` | `radiobutton` | its words | `selected` |
| `choice_row`, `choice_block` | `combobox` | the row's label | the choice |
| the dropdown box itself | `button` | the current choice | |
| `chip_button`, `primary_button` | `button` | its words | |
| `SplitButton` | two `button`s | its words and `More options for {label}` or `menu_label` | `expanded` on the menu button, `disabled` on both |
| `icon_button`, `tool_button` | `button` | its id | `selected` |
| `ToolButton` | `button` | its label, or its id | `selected`, `checked` while toggled |
| `Toolbar` | `toolbar` | its id | |
| `Collapsing` | `button` | its title | `expanded` |
| `progress_row` | `progressindicator` | the row's label | the percentage, `numeric` 0 to 1 |
| `Player` | `group` | its id | "playing 0:01 / 0:10", `numeric` seconds |
| `PolarPlot` | `group` | its id | selected bearing in degrees, `numeric`; legend buttons report `selected` for visible traces |
| `Waveform` | `group` | its id | "Waveform", "Colored by frequency" or "Spectrogram" (right click a lane, then `key down`, `key enter`) |
| text boxes | `textinput` | the placeholder | the text |
| `Table` | `row`, `cell`, `columnheader` | the text | row: `selected` |
| `Tree` | `treeitem` | the item's label | `selected`, `expanded` |

A control switched off with `.disabled(true)` (the buttons) holds an element `id:<id>-disabled` with `disabled: true`; a click on it does nothing. Rows with their own `disabled` setter report it on their mark.

How to work each:

- Slider: a click on the mark sets the middle of the range. For another value, `find label:Volume` for the bounds and `drag` along the rail's middle line, or click the readout above the rail and `type` a number, then `key enter`.
- Number field: `click label:x`, `type 7.25`, `key enter` (or `key escape` to cancel), then `frame 2` before reading it. While its text box is open the field is a `textinput`, not a `spinbutton`.
- Dropdown: `click label:Blend`, `wait 200`, then `click label:Multiply` (menu items are labeled by their text).
- Panel: drag it by its title to move it: `drag 950 88 to 600 300 duration=400`, from a point on the title about 30 points below the top of the panel's `group` bounds, not on a tab or a header button. `click label:<tab title>` switches tabs.

## Apps without gpui-glass

- **gpui-kit only**: enable `gpui-kit/driver`; everything above but the dump, the overlay and `state` works. gpui-kit's components (Button, Switch, Input, Checkbox, Table, Tree) are findable. To list what is there, `find role:button`, `find role:textinput` and so on; a failed `click label:?` names the visible labels. Make custom elements findable with `.id(..).role(Role::Button).aria_label("Name").test_support()` (`use gpui_kit::TestSupportExt;`), placing `.test_support()` before `.track_focus(..)`.
- **Plain gpui (no gpui-kit)**: there is no driver. Use gpui's `test-support` feature: `#[gpui::test]` with `TestAppContext::add_window_view`, `VisualTestContext::simulate_click`, `simulate_keystrokes`, `simulate_input`, and `.debug_selector(|| "name".into())` with `cx.debug_bounds("name")` to find an element. For a picture, add a hook that calls `window.render_to_image()` (test-support) after a few frames, saves the PNG and quits, and open the window with `focus: false` so it stays behind the window in front (gpui-glass's `examples/common/mod.rs` has one as `Shot`). Do not use `screencapture` or bring the app forward.

## Headless test notes

- `cx.run_until_parked()` after opening the window and after anything asynchronous; `window.render_frame(cx)` (`TestWindowExt`) after changing state from outside.
- `window.find_by_label`, `find_all_by_role`, `elements()` (`TestQueryExt`) and `window.find("id")`, `window.click("id", cx)`, `window.press("enter", cx)`, `window.input("text", cx)` (`TestWindowExt`) read and work the last frame.
- Snapshots are immutable: query again after an interaction.
- gpui's animations run on wall time: assert the end state, or wait for it with `cx.executor().advance_clock(..)` where the code uses gpui timers.
- A window lent to an update is not in `gpui_glass::debug::dump_json`: call it from the app context (`cx.cx.update(debug::dump_json)` on a `VisualTestContext`), not from inside `cx.update(|window, cx| ..)`.

## Troubleshooting

| Symptom | Cause |
| --- | --- |
| `start` says the command exited before the driver started | build error: the end of `app.log` is printed |
| `start` says the app runs without starting the driver | the binary was built without the `driver` feature (start through `cargo run --features driver`: a later `cargo build` or `cargo test` without the feature replaces the binary), it is a release build, or the window is opened with gpui's own `cx.open_window` instead of `gpui_kit::open_window`. `start` closes the app when this happens |
| behavior differs from a window in front | under the driver the window is inactive (`"active": false`): code that asks `window.is_window_active()` sees false. Pin such behavior with a headless test |
| `no element matches label:..` | the label is the accessible name, not always the visible text: run `dump`; icon buttons go by id |
| `N elements match` | add `role:`, `within=<id>` or `nth=` |
| the click reports ok but nothing changes | the control is disabled (look for `<id>-disabled`), something covers it (a menu, a dialog: take a screenshot), or the mark covers more than the pressable part |
| `the app wrote no dump` | not a gpui-glass app, or `gpui_glass::init` is not called |
| the screenshot is blank or stale | take it after `frame 2` or `wait 200`; the first frames load fonts and blur the backdrop |
| positions from a screenshot miss | divide the picture's pixels by `scale` |
| a socket path error on macOS | the path is over about 100 bytes; `glassctl` keeps sessions in `/tmp` for this reason |
