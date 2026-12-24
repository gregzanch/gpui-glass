# Testing and debug mode

There are three ways to check an app, from the cheapest up:

| Question | Way |
| --- | --- |
| Does this control change that value? | A test in a headless window |
| What does the running app hold? | The driver and the debug dump |
| Does it look right? | A screenshot |

## Headless tests

gpui draws a window in a test without a screen. Turn on the feature for tests:

```toml
[features]
test-support = ["gpui-glass/test-support"]
```

Every control carries a mark with its role, label and value, so a test finds it the way a person would:

```rust,ignore
use gpui_glass::prelude::*;
use gpui_kit::test::TestWindowExt;

#[gpui_kit::test]
fn muting_stops_the_sound(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
    let (view, cx) = cx.add_window_view(|_, _| Main { gain: 0.5, muted: false });
    cx.run_until_parked();

    let at = cx.update(|window, _| window.find_by_label("Muted")).bounds().center();
    cx.simulate_click(at, Modifiers::none());

    assert!(view.read_with(cx, |main, _| main.muted));
}
```

```bash
cargo test --features test-support
```

## Drive the running app

gpui-kit has a driver that clicks, types, drags and takes screenshots inside your app. It does not move the system pointer, and on macOS the window stays behind the one you are using. Add a feature for it:

```toml
[features]
driver = ["gpui-glass/driver"]
```

Then send it commands:

```bash
printf 'click label:Muted\nkey ctrl-alt-shift-d\nscreenshot /tmp/shot.png\n' \
  | GPUI_KIT_DRIVER=stdin GLASS_DEBUG_DUMP=/tmp/state.json \
    cargo run --features driver
```

It finds things by `label:`, `role:` or `id:`, or takes a point in the window. The most used commands are `click`, `drag`, `scroll`, `key`, `type`, `find`, `wait`, `resize` and `screenshot`. The [skill's reference](https://github.com/gregzanch/gpui-glass/blob/main/skills/gpui-glass-verify/REFERENCE.md) has them all.

> [!WARNING]
> The driver works in debug builds only. The `driver-in-release` feature lifts that, and then any process of the same user can control the app. Never ship it.

## The debug dump

With `GLASS_DEBUG_DUMP=<file.json>` set, Ctrl+Alt+Shift+D writes what every window holds: each control's role, label, value, state and place. The app can add its own state:

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { gain: f64 }
# impl Main {
# fn f(&self, cx: &App) {
// in render. Does nothing while debug mode is off
gpui_glass::debug::record(cx, "gain", self.gain);
# }}
```

Compare the state with the controls to tell a wrong value from a wrong drawing.

Ctrl+Alt+Shift+O outlines every control and numbers it with its number in the dump. `GLASS_DEBUG_OVERLAY=1` starts with that on. A root view that does not use `app::root` adds `debug::overlay(cx)` as a child.

## Mark your own controls

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::debug::{Mark, Marked};

# fn f(on: bool) -> impl IntoElement {
div()
    .id("record")
    .on_click(|_, _, _| { /* ... */ })
    .mark(Mark::switch("Record", on))
# }
```

Marks cost nothing in a normal build: without the `test-support` feature they are not made.

What a canvas paints, such as a plot or a viewport, is not in the dump. Use `debug::record` for what matters there.

## For coding agents

The repository has an agent skill, `gpui-glass-verify`, that puts this to work, with a helper that keeps an app running between commands. Install it for every project of yours:

```bash
scripts/install-skill.sh
```
