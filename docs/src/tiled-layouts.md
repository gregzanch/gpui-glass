# Tiled layouts

`Layout` divides the window into rows and columns of glass `Section`s. Use it when the parts of your window have fixed places. For panels the user moves around, see [Floating panels](floating-panels.md).

![Files on the left, a scene over a timeline in the middle, an inspector on the right](images/layout.webp)

```rust,no_run
use gpui_glass::prelude::*;

# fn files() -> Div { div() }
# fn scene() -> Div { div() }
# fn timeline() -> Div { div() }
# fn inspector() -> Div { div() }
struct Main;

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(
            Layout::row("app")
                .child(Section::new("files").title("Files").size(260.0).content(files()))
                .child(
                    Layout::column("middle")
                        .child(Section::new("scene").plain().content(scene()))
                        .child(
                            Section::new("timeline")
                                .title("Timeline")
                                .size(200.0)
                                .content(timeline()),
                        ),
                )
                .child(Section::new("inspector").title("Inspector").size(300.0).content(inspector())),
        )
    }
}
```

`Layout::row` places its children side by side and `Layout::column` stacks them. A child is a section or another layout, nested as deep as you need. Each takes a key that is unique among its siblings.

## Sizes

| Method | On a section or a nested layout |
| --- | --- |
| `.size(points)` | A fixed length: a width in a row, a height in a column |
| `.flex(weight)` | A share of what the fixed ones leave. The default, with weight 1 |
| `.min(points)` | Never shorter than this |
| `.max(points)` | Never longer than this (sections only) |

## Sections

| Method | What it does |
| --- | --- |
| `.title("Files")` | A title in the header |
| `.actions(element)` | Buttons at the right of the header |
| `.content(element)` | What the section shows. It scrolls when it is taller than the section |
| `.no_scroll()` | Clip instead of scrolling, for content that fills the section or scrolls itself |
| `.plain()` | No glass card: the content fills the section edge to edge. For the scene |

## Spacing

`.gap(points)` sets the space between children and `.margin(points)` the space around the outermost layout. The outermost layout fills the window; `.frame(width, height)` gives it another size when it shares the window with something else.

## Dividers

Every gap is a divider. Drag it to resize its neighbors, and double click it to put the sizes back.

Dragged sizes last while the window is open. To keep them between runs, hold a `LayoutSizes` and give it to the outermost layout:

```rust,no_run
use gpui_glass::app_layout::{Layout, LayoutSizes, Section};
use gpui_glass::prelude::*;

struct Main {
    sizes: Entity<LayoutSizes>,
}

impl Main {
    fn new(saved: &str, cx: &mut Context<Self>) -> Self {
        let sizes = cx.new(|_| LayoutSizes::from_pref(saved).unwrap_or_default());
        // `revision` changes when a drag ends, not on every step of it
        let mut stored = sizes.read(cx).revision();
        cx.observe(&sizes, move |_, sizes, cx| {
            let sizes = sizes.read(cx);
            if sizes.revision() != stored {
                stored = sizes.revision();
                store(sizes.to_pref());
            }
        })
        .detach();
        Main { sizes }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(
            Layout::row("app")
                .sizes(&self.sizes)
                .child(Section::new("side").size(260.0))
                .child(Section::new("body")),
        )
    }
}
# fn store(_: String) {}
```

`sizes.update(cx, |s, _| s.clear())` is a "Reset layout" command.

The keys of the layouts and sections name the sizes in the saved line, so renaming one forgets its size.
