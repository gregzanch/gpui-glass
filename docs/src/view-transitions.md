# View transitions

When a panel switches from one view to another, a `ViewTransition` turns the controls of the first into the controls of the second. Three buttons run together into one. A slider splits into two. What they hold crossfades on top.

![Three buttons half way to becoming one, and a slider splitting into two](images/view-transition.webp)

```rust,no_run
use gpui_glass::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tab {
    Edit,
    Share,
}

struct Clip {
    tab: Tab,
}

impl Clip {
    /// What a tab holds, with its parts named.
    fn body(&mut self, tab: Tab, cx: &mut Context<Self>) -> Div {
        let page = div().flex().flex_col().gap(sizes(cx).space_l);
        match tab {
            Tab::Edit => page.children(["copy", "paste", "clear"].map(|name| {
                widgets::chip_button(name, name, |_, _| {}, cx).morph_part(name)
            })),
            Tab::Share => page.child(
                widgets::primary_button("share", "Share", |_, _| {}, cx).morph_part("share"),
            ),
        }
    }
}

impl Render for Clip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = ViewTransition::new("body", self.tab)
            // these three become this one, and the other way round
            .morph(["copy", "paste", "clear"], ["share"])
            .view(cx.processor(|clip, tab, _, cx| clip.body(tab, cx)));
        let tabs = vec![(Tab::Edit, "Edit".into()), (Tab::Share, "Share".into())];
        let choose = cx.processor(|clip: &mut Self, tab, _, cx| {
            clip.tab = tab;
            cx.notify();
        });
        GlassPanel::new("clip", 280.0, "Clip")
            .tabs(tabs, Some(self.tab), choose)
            // the transition makes the change, so the panel's own fade is off
            .fade_body(false)
            .body(body)
    }
}
```

`cargo run --example transition` is a panel to try it on, with sliders for how long it takes and how sticky the shapes are.

## Which part becomes which

Name the parts with `.morph_part(name)`. It works on any element, and changes nothing about where the element sits.

| You write | What happens |
| --- | --- |
| `.morph(["a", "b", "c"], ["x"])` | `a`, `b` and `c` run together into `x` |
| `.morph(["gain"], ["left", "right"])` | `gain` splits into `left` and `right` |
| `.morph(["a", "b", "c"], ["x", "y"])` | The longer list is shared out in order: `a` and `b` become `x`, `c` becomes `y` |
| The same name in both views | The part moves to its new place and does not fade |
| Neither | It fades out with its view, or in with the next one |

A `morph` holds in both directions. Names that are in neither view are passed over, so one list can serve any number of tabs.

## The tabs of floating panels

[`Panels`](floating-panels.md) can do this for every panel. Name the parts in the panes' bodies and give the list once:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::transition::Morphs;

# #[derive(Clone, Copy, Debug, PartialEq)]
# enum MyPane { Edit, Share }
# impl Pane for MyPane {
#     const FIXED: &'static [Self] = &[MyPane::Edit, MyPane::Share];
#     fn width(self) -> f32 { 280.0 }
#     fn key(self) -> Option<&'static str> { None }
#     fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
#         vec![(vec![MyPane::Edit, MyPane::Share], PanelAnchor::Left(0))]
#     }
# }
# impl Titled for MyPane { fn title(self) -> &'static str { "Pane" } }
# struct Main { layout: Entity<PanelLayout<MyPane>> }
# impl Main {
# fn body(&mut self, pane: MyPane, cx: &mut Context<Self>) -> Div { div() }
# fn panels(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
let morphs = Morphs::new().morph(["copy", "paste", "clear"], ["share"]);
let layout = self.layout.clone();
Panels::new(&layout)
    .morphs(morphs)
    .show(window, cx, |pane, cx| self.body(pane, cx))
# }}
```

## What flows

Each control says what it is made of, and a shape flows into its own kind: a rail into rails, a handle into handles, a box into boxes. When one side is a box and the other a rail, the one becomes the other.

| Part | What it does |
| --- | --- |
| Buttons, metric tiles, segmented controls, sliders | Their shapes flow |
| Number fields, text boxes, dropdowns, multi-select, split buttons, switches, checkboxes, color swatches, progress rows, range sliders | Their shapes flow, over the control's own box as that fades |
| Plots, tables, trees, players, editors, code blocks and any other element | They move and crossfade, with no outline of their own |

An element of your own gets an outline with `.morph_shape(..)`:

```rust,no_run
use gpui_glass::prelude::*;

fn card(cx: &App) -> impl IntoElement {
    let p = pal(cx);
    div()
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(p.chip)
        .child("A card")
        .morph_shape(MorphShape { fill: p.chip, edge: p.hairline, radius: 8.0 })
        .morph_part("card")
}
```

## Tuning it

`.seconds(s)` sets how long it takes (0.5 unless told). `.stretch(points)` sets how far two shapes hold on to each other (28 unless told): two edges half that far apart are bridged. At 0 they only overlap.

## While it runs

- The view that leaves is drawn from your state as it is now, so it must still be drawable. It takes no presses. The next view takes them from the start.
- Going back before it has finished turns it round where it is. Going on to a third view finishes the first change at once.
- With [less motion](motion.md#less-motion) asked for, the next view is simply there.
- If you use [squircle corners](theme.md), the moving outlines use circular arcs at the theme's scaled radius. The controls return to their squircle shape when the transition ends.
- Each view is drawn under its key's name, so two views can use the same ids for different things. Scroll positions and open groups are kept for the view on show, not for one that has left.

gpui gives an app no shaders and no blur, so the outline is worked out on the processor and painted as a path, and what the controls hold fades without a blur. Between changes it costs nothing.
