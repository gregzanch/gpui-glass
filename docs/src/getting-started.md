# Getting started

## What you need

- **Rust 1.100.** gpui-kit 1.1 builds on it. A `rust-toolchain.toml` in your project keeps everyone on the same version:

  ```toml
  [toolchain]
  channel = "1.100.0"
  ```

- **On macOS**, the Xcode command line tools.
- **On Linux**, the libraries gpui links and builds against. On Debian and Ubuntu:

  ```bash
  sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libfreetype-dev
  ```

> [!NOTE]
> The library is developed and driven by hand on macOS. CI builds it and runs its tests on Linux, and they are run on macOS before each release. It is not tested on Windows.

## Add it to a project

```toml
[dependencies]
gpui-kit = "1.1"
gpui-glass = "2.0"
```

To use what is on `main` and not yet released, take it from the repository:

```toml
gpui-glass = { git = "https://github.com/gregzanch/gpui-glass" }
```

To change your app and the library together, point Cargo at a checkout. The path is relative to your app's `Cargo.toml`:

```toml
[patch.crates-io]
gpui-glass = { path = "../gpui-glass" }
```

## A first window

Put this in `src/main.rs` and run `cargo run`:

```rust,no_run
use gpui_glass::prelude::*;

struct Main {
    gain: f64,
    muted: bool,
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "gain",
                    "Gain",
                    self.gain,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)),
                )
                .on_change(cx.bind_value(|main, v| main.gain = v)),
            )
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                cx.bind(|main, on| main.muted = on),
                cx,
            ));

        app::root(cx).child(
            Layout::row("app")
                .child(Section::new("controls").title("Controls").size(280.0).content(controls))
                .child(Section::new("scene").plain()),
        )
    }
}

fn main() {
    GlassApp::new("My app").run(|_, _| Main { gain: 0.5, muted: false });
}
```

What each part does:

- `prelude` is the one import an app's files need. It brings in gpui itself and the names used most.
- `GlassApp` starts gpui with the library's fonts and icons, opens one window on your view, and quits when the last window closes.
- `app::root(cx)` is the element every root view returns. It fills the window, and sets the background, font and text color.
- `Layout` tiles the window into `Section`s. The gap between two sections is a divider the user can drag.
- `cx.bind_value` and `cx.bind` make the handlers that store a control's new value in your view and redraw it.

## Window options

```rust,no_run
# use gpui_glass::prelude::*;
# use gpui_glass::icons::Assets;
# use gpui_glass::settings::InterfaceSettings;
# struct Main;
# impl Render for Main {
#     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { app::root(cx) }
# }
GlassApp::new("My app")
    .size(1180.0, 720.0)        // 1100 by 700 unless told
    .min_size(800.0, 500.0)
    .assets(Assets::new())      // add your own icon sets here
    .focus(true)                // false opens the window behind the active one
    .setup(|cx| {
        // runs once, before the window opens: the place for app-wide state
        settings::init(cx, InterfaceSettings::default());
    })
    .run(|_window, _cx| Main);
```

## Without `GlassApp`

An app with several windows, or its own window options, does the same steps itself. Start gpui with the library's assets, then call both `init` functions once:

```rust,no_run
use gpui_kit::*;

# struct Main;
# impl Render for Main {
#     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { gpui_glass::app::root(cx) }
# }
gpui_kit::application()
    .with_assets(gpui_glass::icons::Assets::new())
    .run(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Main))
            .detach_and_log_err(cx);
    });
```

Open windows with `gpui_kit::open_window`. It wraps your view in the root that handles Tab, tooltips and menus.

For a second window, use `gpui_glass::window_frame::open(options, cx, build)`. It does the same, draws a frame where the desktop has none, and lets the window animate at the full rate of the screen while another one is active. gpui holds an inactive window to 30 frames a second otherwise.

## With a coding agent

The repository has an agent skill, `gpui-glass-code`, for writing apps with the library. It has three apps to start from, the rules, the calls and the common mistakes, and a script (it needs Python 3) that looks up a name in the version you build with and checks your code for broken rules. Install it for every project of yours from a checkout of the repository:

```bash
scripts/install-skill.sh gpui-glass-code
```

To have the agent check the running app as well, add [`gpui-glass-verify`](testing.md#for-coding-agents).

## Next

[How it fits together](concepts.md) explains the few ideas the rest of the library relies on.
