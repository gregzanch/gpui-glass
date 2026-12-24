# Loaders and status

The `feedback` module tells the user how things stand when there is nothing else to show.

![Players, gradients and history in the feedback example](images/feedback.webp)

## While work is under way

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(running: bool, cx: &App) -> impl IntoElement {
div()
    // a loader moves for as long as it is drawn, so draw it only while the work runs
    .children(running.then(|| feedback::spinner("solve").size(14.0)))
    .child(feedback::loading_row("files", "Reading the files", cx))
# }
```

| Loader | Looks like |
| --- | --- |
| `spinner(id)` | An arc that turns on a faint ring |
| `dots(id)` | Three dots that swell one after the other |
| `bars(id)` | Four bars that rise and fall, like a level meter |
| `pulse(id)` | A dot with a ring that spreads: something is live |

Each takes `.size(points)` and `.color(color)`. When you know how far along the work is, use a [progress row](controls.md#progress).

A loader asks for a new frame on every frame. One that stays on screen after the work ends keeps the app busy.

## Before content arrives

Skeletons hold the shape of what is coming:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f() -> impl IntoElement {
div()
    .child(feedback::skeleton("thumb").round(32.0))
    .child(feedback::skeleton("title").width(140.0).height(14.0))
    .child(feedback::skeleton_lines("summary", 3))
# }
```

## When there is nothing

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::icons::Glyph;

# struct Main;
# impl Main { fn run(&mut self) {}
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
feedback::empty_state("No runs yet")
    .detail("Press Run to make one.")
    .icon(Glyph::Play)
    .action(widgets::primary_button("run", "Run", cx.press(|main| main.run()), cx))
# }}
```

## A status in a word

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::feedback::Tone;

# fn f(cx: &App) -> impl IntoElement {
div()
    .child(feedback::badge("3 new", Tone::Neutral, cx))
    .child(feedback::badge("Failed", Tone::Danger, cx))
    .child(feedback::live_badge("rec", "Recording", Tone::Good, cx))
# }
```

The tones are `Neutral`, `Accent`, `Good`, `Warn` and `Danger`. A live badge has a pulse before its text.
