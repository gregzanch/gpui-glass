# Icons

`Glyph` is a set of 39 stroke icons, for any place that takes an icon:

![Every shared icon, and four declared by the example](images/icons.webp)

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::icons::Glyph;

# fn f() -> ToolButton {
ToolButton::new("orbit", Glyph::Orbit)
# }
```

gpui-component's own icons work in the same places. They cover the general ones, such as chevrons and close.

## Your own

Declare a set with `stroke_icons!`. Each icon is a name and the inside of an SVG drawn on a 24 by 24 grid. The macro adds white strokes 1.7 units wide with round ends, and gpui colors them when it draws.

```rust
gpui_glass::stroke_icons! {
    /// My app's icons, served under `demo/`.
    pub enum DemoIcon("demo/") {
        Wave = "wave" => r#"<path d="M3 12C6 4 9 4 12 12S18 20 21 12"/>"#,
        Dot = "dot" => r#"<circle cx="12" cy="12" r="3"/>"#,
    }
}
# fn main() {}
```

Then serve the set with the library's assets:

```rust,no_run
# use gpui_glass::prelude::*;
# gpui_glass::stroke_icons! {
#     pub enum DemoIcon("demo/") { Dot = "dot" => r#"<circle cx="12" cy="12" r="3"/>"#, }
# }
# struct Main;
# impl Render for Main {
#     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { app::root(cx) }
# }
# fn main() {
use gpui_glass::icons::Assets;

GlassApp::new("My app")
    .assets(Assets::new().with::<DemoIcon>())
    .run(|_, _| Main);
# }
```

`DemoIcon::Wave` now goes anywhere a `Glyph` does. An icon that shows as an empty space is usually one whose set was not added to `Assets`.
