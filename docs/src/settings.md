# Interface settings

`InterfaceSettings` is the part of the look that belongs to the user: scale, density, colors, and how opaque and blurred the glass is. The library has the panel that edits it, the keys for the scale, and a line of text to save.

![The interface settings panel](images/settings.webp)

Set it up once at startup, and save each change:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::settings::InterfaceSettings;

# fn load() -> String { String::new() }
# fn store(_: String) {}
# struct Main;
# impl Render for Main {
#     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { app::root(cx) }
# }
fn main() {
    GlassApp::new("My app")
        .setup(|cx| {
            let saved = InterfaceSettings::from_pref(&load()).unwrap_or_default();
            settings::init(cx, saved);
            settings::observe(cx, |settings, _| store(settings.to_pref())).detach();
        })
        .run(|_, _| Main);
}
```

Then put the rows in the body of any panel:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f() -> impl IntoElement {
InterfaceSettingsPanel::new("interface")
# }
```

`.without_colors()` leaves out the seven color swatches and keeps the choice of theme.

## Keys

`settings::init` binds Cmd (Ctrl off macOS) with `+`, `-` and `0` to make the interface larger, smaller and 100%. The actions `settings::ZoomIn`, `ZoomOut` and `ZoomReset` can go in your View menu too.

## From code

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &mut App) {
let now = settings::get(cx);
settings::change(cx, |s| s.blur_radius = now.blur_radius + 4.0);
# }
```

There is no second copy to keep in step: the settings are read from the [theme](theme.md) and written to it.

## The saved line

```text
1|scale=1.25 opacity=0.86 blur=18 density=compact
```

Anything left out has its default, and values are clamped to their range. The same line works in `GLASS_SETTINGS` for the [examples](examples.md#options-for-every-example).
