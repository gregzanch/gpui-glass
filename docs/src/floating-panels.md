# Floating panels

Floating panels sit over the scene, and the user arranges them: drags them about, tabs them together, splits and resizes them. The arrangement is one line of text to save.

![Floating panels over a picture, one of them with two tabs](images/workspace.webp)

There are three parts:

- A **pane** is one thing your app shows in a panel: an inspector, a readout. You list them in an enum that implements `Pane`.
- `PanelLayout<P>` is the model. It says which panes share a panel and where each panel sits.
- `Panels` draws the layout and sends every gesture back to it.

## Describe the panes

```rust,no_run
use gpui_glass::panels::Titled;
use gpui_glass::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum MyPane {
    Files,
    Details,
}

impl Pane for MyPane {
    // the panes every layout holds
    const FIXED: &'static [Self] = &[MyPane::Files, MyPane::Details];

    // width of the content in design points
    fn width(self) -> f32 {
        280.0
    }

    // the name in the saved line: letters, digits and underscores
    fn key(self) -> Option<&'static str> {
        Some(match self {
            MyPane::Files => "files",
            MyPane::Details => "details",
        })
    }

    // the starting layout: each panel's panes and where it sits
    fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
        vec![
            (vec![MyPane::Files], PanelAnchor::Left(0)),
            (vec![MyPane::Details], PanelAnchor::Right(0)),
        ]
    }
}

impl Titled for MyPane {
    fn title(self) -> &'static str {
        match self {
            MyPane::Files => "Files",
            MyPane::Details => "Details",
        }
    }
}
```

`PanelAnchor` is `gpui_glass::layout::Anchor`. The prelude renames it because gpui has an `Anchor` too.

## Draw them

Keep the layout in an entity and say what each pane holds:

```rust,no_run
# use gpui_glass::panels::Titled;
# use gpui_glass::prelude::*;
# #[derive(Clone, Copy, Debug, PartialEq)]
# enum MyPane { Files, Details }
# impl Pane for MyPane {
#     const FIXED: &'static [Self] = &[MyPane::Files, MyPane::Details];
#     fn width(self) -> f32 { 280.0 }
#     fn key(self) -> Option<&'static str> { Some(match self { MyPane::Files => "files", MyPane::Details => "details" }) }
#     fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> { vec![] }
# }
# impl Titled for MyPane { fn title(self) -> &'static str { "" } }
struct Main {
    layout: Entity<PanelLayout<MyPane>>,
}

impl Main {
    fn new(cx: &mut Context<Self>) -> Self {
        Main { layout: cx.new(|_| PanelLayout::default()) }
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(Panels::new(&self.layout).show(window, cx, |pane, cx| match pane {
            MyPane::Files => widgets::note("A list of files", cx),
            MyPane::Details => widgets::note("The details of one", cx),
        }))
    }
}
```

`show` calls the closure once for each pane that is on screen, so a tab that is not showing costs nothing. Add the result after the scene and before anything that sits above the panels.

### More in a pane

Return a `PaneContent` in place of an element to add to the panel's header:

```rust,no_run
# use gpui_glass::prelude::*;
# use gpui_glass::icons::Glyph;
# use gpui_glass::widgets::ButtonLook;
use gpui_glass::panels::PaneContent;

# struct Main;
# impl Main { fn close(&mut self) {}
# fn pane(&self, body: Div, cx: &mut Context<Self>) -> PaneContent {
PaneContent::new(body)
    .eyebrow("Source")        // a small caption above the title
    .summary("440 Hz")        // shown while the panel is minimized
    .compact(true)            // a smaller, one-line title
    .actions(widgets::icon_button("add", Glyph::Plus, 26.0, ButtonLook::Chip, |_, _| {}, cx))
    .on_close(cx.press(|main| main.close()))
# }}
```

A press on the `.actions(..)` does not drag the panel. The rest of the header does.

### Panes that come and go

`Panels::new(&layout).visible(&panes)` draws only those panes. One that is left out keeps its place for when it returns.

`Panels::titled(&layout, |pane| name)` takes the names from a closure, for panes whose names change.

A pane for each object the user opens, such as a plot of one probe, carries that object in the enum (`MyPane::Probe(u32)`). Leave it out of `FIXED`, and return `None` from `key` so that it is not saved. `layout.open_beside(pane, near, cascade)` opens one next to another panel, `layout.pin(live, pinned)` keeps what a live pane shows in a panel of its own, and `layout.remove_pane(pane)` closes one.

### Tabs that turn into each other

When a panel changes tab, the new pane fades in. `Panels::morphs` turns the controls of the one pane into those of the other instead: see [View transitions](view-transitions.md#the-tabs-of-floating-panels).

## Gestures

| Gesture | What it does |
| --- | --- |
| Drag a header | Moves the panel. It snaps to the window's insets and to its neighbors |
| Drop it on another panel | Joins its tabs |
| Drop it on the lower part of another panel | Splits that panel and shows the dropped panes below its own |
| Drag a tab out | Gives it a panel of its own |
| Drag the left, right or bottom edge, or a bottom corner | Resizes the panel |
| Double click an edge | Gives the panel its own size back |
| Drag the divider of a split panel | Shares its height between the two |

The minimize button folds a panel to its header.

From code, a layout has the same moves as methods: `merge`, `split_into`, `tear_out`, `focus(pane)` to bring a pane to the front, `toggle_minimized(group)`, and `toggle_locked(group)`, which holds a panel in place. `group_of(pane)` finds the group. To go back to the start, replace the layout:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f<P: Pane>(layout: &Entity<PanelLayout<P>>, cx: &App) -> impl IntoElement {
widgets::chip_button("reset", "Reset layout", layout.press(|l| *l = PanelLayout::default()), cx)
# }
```

## Where panels start

| Anchor | Place |
| --- | --- |
| `Left(n)` | The nth from the left along the top left |
| `Right(n)` | The nth down the top right |
| `Bottom` | Centered along the bottom |
| `Corner(corner, flow, n)` | Any corner, side by side (`Flow::Row`) or stacked (`Flow::Column`) |

Slot 0 sits in the corner and later slots run away from it. A stack closes up when one of its panels is hidden or dragged away.

```rust
use gpui_glass::layout::{Anchor, Corner, Flow};

let outline = Anchor::Corner(Corner::TopLeft, Flow::Column, 0);
let details = Anchor::Corner(Corner::TopLeft, Flow::Column, 1); // under the outline
let plots = Anchor::Corner(Corner::BottomRight, Flow::Row, 0);
# let _ = (outline, details, plots);
```

## Room for your own bars

`Insets` is the space panels keep from the window's edges. The default leaves room for a [toolbar](toolbar.md) at the top.

```rust,no_run
use gpui_glass::layout::{Insets, PanelLayout, Pane};
use gpui_glass::theme;

# fn f<P: Pane>() {
// no bars: the same margin on every side
let mut layout = PanelLayout::<P>::default().with_insets(Insets::uniform(theme::EDGE));
// snap from 12 points away instead of 8; 0 turns snapping off
layout.set_snap_distance(12.0);
# }
```

For a bar at the bottom, tell the layout where it was drawn with `set_dock`; see [Toolbar](toolbar.md#at-the-bottom).

## Saving the arrangement

`layout.to_pref()` is the line to save, and `PanelLayout::from_pref(&line)` reads it. `layout.revision()` goes up on every change worth saving:

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main;
# fn store(_: String) {}
# impl Main {
fn restore<P: Pane>(saved: &str, cx: &mut Context<Self>) -> Entity<PanelLayout<P>> {
    let layout = cx.new(|_| PanelLayout::from_pref(saved).unwrap_or_default());
    let mut stored = layout.read(cx).revision();
    cx.observe(&layout, move |_, layout, cx| {
        let layout = layout.read(cx);
        if layout.revision() != stored {
            stored = layout.revision();
            store(layout.to_pref());
        }
    })
    .detach();
    layout
}
# }
```

A line has to hold every pane in `FIXED` exactly once, or it is refused and you get the default. When a new version of your app adds a pane, implement `Pane::migrate` to put it into the groups read from an older line.

## Drawing panels yourself

`Panels` is built from public steps, for an app that needs to do something between them: `panels::arrange` places the groups, `Drawn::panel` builds one `GlassPanel` with its gestures connected, `Drawn::place` positions it, and `panels::drags` follows the pointer. See the [`panels` module](https://docs.rs/gpui-glass/latest/gpui_glass/panels/).
