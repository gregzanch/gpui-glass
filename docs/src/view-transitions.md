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

`cargo run --example transition` is a panel to try it on, with sliders for how long it takes and how sticky the shapes are. The [Morph Lab](#the-morph-lab) has a slider for everything.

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

An element of your own gets an outline with `.morph_shape(..)`. It keeps its own box, which fades as the flowing one comes up:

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

Give the box over with `.morph_box()` instead when the element is a `div` of your own. The transition then draws the fill and the border while it moves, and only what is inside fades, as with the crate's buttons:

```rust,no_run
use gpui_glass::prelude::*;

fn card(cx: &App) -> impl IntoElement {
    div()
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(pal(cx).chip)
        // after the fill, the border and the corners, before the children
        .morph_box()
        .child("A card")
        .morph_part("card")
}
```

## Like raindrops

By default the shapes blend evenly from one view to the other. With `MorphStyle::rain()` they move like drops on a window: they drift together, snap into one as they touch, and wobble. A split stretches, thins to a neck, pinches off and springs back.

```rust,no_run
use gpui_glass::prelude::*;

# fn body(tab: usize) -> impl IntoElement {
ViewTransition::new("body", tab)
    .morph(["copy", "paste", "clear"], ["share"])
    .morph_style(MorphStyle {
        neck: 44.0,
        wobble: 7.0,
        ..MorphStyle::rain()
    })
    .view(|tab, _, _| div().child(format!("tab {tab}")))
# }
```

| Style | How it moves |
| --- | --- |
| `MorphStyle::classic()` | The even blend, 0.5 s. What you get unless told |
| `MorphStyle::rain()` | Raindrops, 0.8 s |
| `MorphStyle::syrup()` | Long necks that part slowly, hardly a wobble, 1.2 s |
| `MorphStyle::snappy()` | Short and dry, 0.4 s, for a change that is made often |

`.morph_with([..], [..], style)` gives one pair a style of its own. All of a change shares one duration. [`Panels::morphs`](floating-panels.md) takes the same through `Morphs::style`.

## Text that bends

Words fade with their part, as everything a part holds does. Use `LiquidText` for a paragraph and the drop bends it instead: the block is pressed into the moving shape, seen through its curved edge, and crossed by a ring of waves.

![A paragraph seen through a drop, and one that turns into another where a wave runs across it](images/liquid-text.webp)

```rust,no_run
use gpui_glass::prelude::*;

fn note(part: &'static str, words: &'static str, cx: &App) -> impl IntoElement {
    div()
        .p(px(14.0))
        .rounded(px(12.0))
        .bg(pal(cx).chip)
        .morph_box()
        .child(LiquidText::new(words))
        .morph_part(part)
}

# fn body(tab: usize) -> impl IntoElement {
ViewTransition::new("body", tab)
    .morph(["first"], ["second"])
    .morph_style(MorphStyle {
        text: MorphText::Wave,
        ..MorphStyle::rain()
    })
    .view(|tab, _, cx| match tab {
        0 => note("first", "What the first tab says.", cx),
        _ => note("second", "And what the other one does.", cx),
    })
# }
```

| `text` | What the words do |
| --- | --- |
| `MorphText::Fade` | Keep their shape and fade. What `classic()` does |
| `MorphText::Drift` | Whole letters are carried along. Works with every font |
| `MorphText::Lens` | The letters themselves bend. What `rain()`, `syrup()` and `snappy()` do |
| `MorphText::Wave` | They bend, and the old words turn into the new ones where a wave has passed |

- A part with the same name in both views can hold other words in each: they turn into each other. The same words are drawn once, and only bend.
- When several parts become one, their words go before the drops have run together.
- `Lens` and `Wave` need the outlines of the font. Geist and Geist Mono are there. Give the file of a font of your own to `transition::add_text_outlines` as well as to gpui, one file for each weight. Letters it has no outline for drift.
- `.highlights(..)` gives ranges of the text a style. Underlines and backgrounds are left out while the text moves.
- At rest, and with [less motion](motion.md#less-motion) asked for, it is gpui's own text.

### The numbers

Times are shares of the whole change, 0 to 1. Lengths are in points. A value out of range is held to the nearest one that works.

| Field | What it does |
| --- | --- |
| `seconds` | How long the change takes |
| `ease` | How parts speed up and slow down: `MorphEase::Linear`, `Gentle` or `Quick` |
| `meet`, `pinch` | When drops that merge touch, and when one that splits comes apart |
| `settle` | The time left at the end for the wobble |
| `stagger` | How far apart in time the drops of a group arrive or leave |
| `lag` | How far the back of a part trails its front |
| `arc` | How far a part swings out of the straight line |
| `join`, `release` | The gap at which two drops reach each other, and the one at which they let go |
| `neck` | How thick the neck is. It forms once this is more than twice `join` |
| `snap` | How long a neck takes to open or to draw back |
| `roundness` | How round a part is drawn up on its way |
| `volume` | How well drops keep their area |
| `bead` | The size of the small drop left when a neck breaks |
| `wobble`, `bounces`, `damping` | How far the edge swings, how often, and how fast that dies down |
| `fade` | When the old contents have gone |
| `shine`, `rim`, `rim_reach` | Light on the rim while a shape moves: how bright, how wide, and how far across the shape it goes |
| `light` | Where the light comes from, in degrees clockwise from above. All lights and shadows follow it |
| `glint` | A bright crescent just inside the rim, on the side of the light |
| `backlight` | The light that comes out on the far side, as from a drop of water |
| `shade` | How dark the inside gets away from the light |
| `shadow`, `shadow_far`, `shadow_soft` | The shadow a moving shape casts: how dark, how far it falls and how soft its edge is |
| `text` | What the words of a `LiquidText` do. The rest of these are for them |
| `squeeze` | How well a block of text keeps to the shape it is in |
| `refraction`, `lens` | How strongly the curved edge bends text, and how far in from the edge it is curved. Below 0 it makes the middle smaller |
| `ripple`, `ripple_length` | How far the ring of waves moves the text, and how long its waves are |
| `dispersion` | How far bent text comes apart into colors |
| `alone` | What a named part with no partner does |
| `drops` | Off, the shapes blend evenly and only `seconds`, `neck`, `fade`, `alone`, the lights and shadows, and what is about text count |

`alone` is one of `MorphAlone::Fade`, `Slide`, `Scale` and `Bud`. With `Bud` the part splits off the nearest part that is changing, or runs into it.

## The Morph Lab

```sh
cargo run --release --example morph_lab
```

![The Morph Lab: a window full of changes, and one panel with a clock and a slider for each number](images/morph-lab.webp)

The window is full of examples, one for each kind of change, all looping in the style you tune: paragraphs that turn into others, several into one, one into several, a button into a card, an icon into a field, parts that change places, parts with no partner, sliders, tabs to press in the middle of a change and drops to drag together by hand. The controls are in one panel over them. Drag it by its header, or fold it to its header with the button there; the examples stay where they are.

Rest the pointer on a name to read what it does. **Progress** stops the clock and holds every example at one point, and **In step** lets them all set off at once. Style A and B are two sets of numbers to compare, and both are kept for the next run.

| Control | What it does |
| --- | --- |
| **Preset** | Starts from one of 31 styles that come with the Lab, or from one you saved. `lens`, `tide`, `dew`, `shiver` and `afloat` are made for text and light. `damped` and its kin do not swing at all, `overshoot` and its kin go a little too far once, and those that start with `neck` differ in how drops hold on to each other |
| **Randomize** | Draws every number again, from the part of its range that tends to look good. **Reset** goes back to the preset |
| **Save** | Keeps the style on show under the name you type (Enter does the same). It says **Replace** when a preset of yours has that name |
| **Copy as Rust** | Puts the style on the clipboard, written as what differs from one of the crate's four |
| The gear, or Cmd+, (Ctrl+, on Linux and Windows) | Opens and closes the settings of the interface: scale, density, theme, colors and glass. They are kept in `morph-lab/interface.txt` in the folder below |

A saved preset is a text file in `~/.config/gpui-glass/morph-lab/presets`, with a number on each line. Copy one there to add it to the list, and delete one to take it off; the Lab reads the folder when it starts. File names are small letters, digits and dashes, and end in `.txt`. `XDG_CONFIG_HOME` puts the folder somewhere else, and on Windows it is in `%APPDATA%`.

## Holding it by hand

`.progress(from, t)` holds the change from the view `from` at `t`, for a swipe or a scrub. Stop calling it and the change runs on to the key from there. Give `from` as the key to let it go back.

`Droplets` draws the same drops without any views. You place them and it joins those that come near:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::transition::{Droplet, Droplets};

fn markers(places: &[Point<Pixels>], cx: &App) -> impl IntoElement {
    let fill = pal(cx).blue;
    Droplets::new("markers", places.iter().map(|&at| Droplet {
        bounds: Bounds::centered_at(at, size(px(32.0), px(32.0))),
        radius: 16.0,
        fill,
    }))
}
```

## Tuning it

`.seconds(s)` sets how long it takes (0.5 unless told). `.stretch(points)` sets how far two shapes hold on to each other (28 unless told): two edges half that far apart are bridged. At 0 they only overlap. They change two of the numbers of the style, so call them after `.morph_style(..)`.

`.show_outlines(true)` marks the points of the outlines, and `.on_frame(..)` tells how many there are and how long they took.

## While it runs

- The view that leaves is drawn from your state as it is now, so it must still be drawable. It takes no presses. The next view takes them from the start.
- Going back before it has finished turns it round where it is. Going on to a third view sets off from the shapes on screen. What is left of the first view's contents goes at once.
- With [less motion](motion.md#less-motion) asked for, the next view is simply there.
- If you use [squircle corners](theme.md), the moving outlines use circular arcs at the theme's scaled radius. The controls return to their squircle shape when the transition ends.
- When one view has more parts than the other but not one alone, such as two to three, each group moves by itself. Shapes of two groups can pass over each other.
- Each view is drawn under its key's name, so two views can use the same ids for different things. Scroll positions and open groups are kept for the view on show, not for one that has left.

A bent paragraph is moved by one field that is worked out on a coarse grid, and its letters are filled as one path, so a long text costs little more than a short one.

gpui gives an app no shaders and no blur, so the outline is worked out on the processor and painted as a path, and what the controls hold fades without a blur. Between changes it costs nothing.
