---
name: gpui-glass-verify
description: Visually debug, test and inspect Rust desktop apps built with gpui (gpui-kit, gpui-glass). Runs the real app without taking the keyboard or coming to the front, clicks, types and drags by role or label, takes screenshots, and reads every control's value and the app's state as text; also covers headless UI tests. Use when changing, debugging or reviewing a gpui, gpui-kit or gpui-glass UI, when asked to verify, screenshot, inspect or drive a gpui window, or when a gpui UI test fails.
---

# gpui-glass-verify

Three ways to see what a gpui app does, cheapest first. Use the first that answers the question.

| Question | Tool | Cost |
| --- | --- | --- |
| Does this control change that value? | headless test (`#[gpui_kit::test]`) | milliseconds, no window |
| What does the running app hold, and does a click do the right thing? | driver + dump (`glassctl dump`, `send`) | one debug build |
| Does it look right? | driver screenshot (`glassctl shot`), then read the PNG | same build |

The driver runs inside the app (gpui-kit's `driver` feature). It sends real pointer and key events to the window without moving the system pointer or taking the keyboard, and on macOS the window never comes to the front. Never use OS-level automation or bring the window forward.

## Setup, once per app

The app needs gpui-kit 1.1 or later and must open its window with `gpui_kit::open_window` (gpui-glass's `GlassApp` does).

```toml
# Cargo.toml of the app
[features]
driver = ["gpui-glass/driver"]      # without gpui-glass: ["gpui-kit/driver"]
```

The driver starts only in a debug build (`cargo run`, not `--release`). Always start through `cargo run --features driver`, not a binary found in `target/`: a build without the feature opens an ordinary window in front of the user. For gpui-glass itself use `--features driver --example <name>`.

## Drive the running app

`scripts/glassctl` (beside this file; Python 3, macOS and Linux) keeps the app running in the background between calls.

```sh
G=<this skill's directory>/scripts/glassctl
$G start --size 1100x700 -- cargo run --features driver   # waits for the build and the window
$G dump                          # every control: n, role, label, value, state, bounds, id
$G send 'click label:Muted' 'key cmd-z' 'type hello'   # one driver command per argument
$G dump --role slider            # check what changed
$G shot --overlay                # prints the PNG path; then Read the PNG
$G stop                          # always stop what you started
```

- `send` prints one JSON reply per command and exits 1 if any failed. A failed `click label:X` lists the labels that are visible.
- Targets are `x y` in window points or selectors: `label:"Save as"`, `id:apply`, `role:button`, combined, with `nth=0` or `within=<ancestor id>` to pick one of several.
- `dump` also prints `state`: what the app handed to `gpui_glass::debug::record`. Compare it with the controls to tell a wrong value from a wrong drawing.
- `shot --overlay` outlines each element and numbers it with its `n` from the dump.
- A screenshot's pixels are window points times `scale` (2 on a Retina display): divide before using a position from the picture.
- After an action that animates, `send 'wait 300'` before the screenshot.

For a fixed sequence, skip the session: pipe the commands in. The app quits at the end and exits 1 if a command failed.

```sh
printf 'click label:Run\nwait 500\nkey ctrl-alt-shift-d\nscreenshot /tmp/run.png\n' \
  | GPUI_KIT_DRIVER=stdin GLASS_DEBUG_DUMP=/tmp/state.json cargo run --features driver
```

## Make the app say more

- **State**: `gpui_glass::debug::record(cx, "selection", format!("{:?}", self.selection));` in `render` or where the value changes. It costs nothing while debug mode is off.
- **Your own controls**: `div().id("gain").on_click(..).mark(Mark::new(Role::Slider, "Gain").value(text).numeric(v))` with `use gpui_glass::debug::{Mark, Marked};`. Attach it to the part a press should land on. gpui-glass's and gpui-kit's controls are marked already.
- Without gpui-glass, `div().id(..).role(..).aria_label(..).test_support()` does the same for the driver; there is no dump.

## Headless tests

For behavior that has to stay right, write a test rather than a session:

```rust
use gpui_kit::test::{TestQueryExt, TestWindowExt};

#[gpui_kit::test]
fn muting_stops_the_sound(cx: &mut TestAppContext) {
    cx.update(|cx| { gpui_kit::init(cx); gpui_glass::init(cx); });
    let (view, cx) = cx.add_window_view(|_, _| Player::new());
    cx.run_until_parked();
    let at = cx.update(|window, _| window.find_by_label("Muted")).bounds().center();
    cx.simulate_click(at, Modifiers::none());
    assert!(view.read_with(cx, |v, _| v.muted));
}
```

Run with `cargo test --features test-support` (the app forwards `test-support = ["gpui-glass/test-support"]`).

## Workflow

1. Reproduce: `start`, `dump`, drive to the state in question, `dump` and `shot`.
2. Read the screenshot. A screenshot nobody looked at verifies nothing.
3. Fix, rebuild (`stop`, then `start` again), repeat the same commands.
4. Pin it with a headless test when the behavior matters.
5. `stop` every session you started (`$G status` lists them), and say what was verified by test, by dump and by eye.

Check layout at more than one size (`send 'resize 800 500'`) when the change touches it.

The driver has no command for the interface scale and density. A gpui-glass app takes them at its start, if it reads them. The crate's examples and the templates of `gpui-glass-code` do, from `GLASS_SETTINGS`, and `glassctl` hands its variables on:

```sh
GLASS_SETTINGS="1|scale=1.25 density=compact" $G start -- cargo run --features driver
$G dump                          # the first line says text_scale 1.25
```

The dump has no line for the density. An app can add one in `render`: `gpui_glass::debug::record(cx, "density", settings::get(cx).density.key())`. The crate itself does not read `GLASS_SETTINGS`. In an app that does not either, change its `setup` to `settings::init(cx, look())`:

```rust
fn look() -> InterfaceSettings {
    std::env::var("GLASS_SETTINGS")
        .ok()
        .and_then(|line| InterfaceSettings::from_pref(&line))
        .unwrap_or_default() // or the app's saved line
}
```

See [REFERENCE.md](REFERENCE.md) for every driver command, the dump's format, what each gpui-glass control reports, apps on plain gpui, and troubleshooting.
