# Motion

State changes ease instead of jumping. The library's own controls do this already:

| What changes | How it moves |
| --- | --- |
| The chosen segment, tool or tab | The fill fades across in 0.15 s |
| A panel minimized or restored | Folds to its header and back in 0.22 s |
| A panel's tab | The new body fades in over 0.2 s |
| A `Collapsing` group | Its rows slide open and shut |
| A `progress_row` | The bar glides, and the percentage shows the real value at once |

## Your own

The `motion` module has the same tools. Each keeps its state under an id, so all you give it is where to go:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::motion::Reveal;

fn drawer(open: bool, page: usize, rows: Div, window: &mut Window, cx: &mut App) -> Div {
    // 0 while closed, 1 while open, and the values between on the way
    let t = motion::eased("drawer", if open { 1.0 } else { 0.0 }, window, cx);
    // starts again at 0 each time `page` changes
    let fade = motion::switched("page", page, window, cx);
    div()
        .w(px(240.0 * t))
        .opacity(fade)
        // rows that open and close by height
        .child(Reveal::new("advanced", open).child(rows))
}
```

| Function | Gives |
| --- | --- |
| `eased(id, target, ..)` | A number on its way to `target` over 0.15 s |
| `eased_over(id, target, seconds, ..)` | The same, with your own time |
| `eased_flag(id, on, ..)` | 0 to 1 for something that is on or off |
| `switched(id, key, ..)` | 0 to 1 each time `key` changes, for content that is swapped |
| `phase(id, period, ..)` | Runs from 0 to 1 again and again, for something that turns |
| `mix(a, b, t)`, `lerp(a, b, t)` | A color or a number between two |

They ask for the frames they need, and stop when they arrive. `phase` never arrives, so draw it only while it is needed.

`Tween` is the same easing without gpui, for state you keep yourself.

## Less motion

When gpui is told to reduce motion, with `App::set_reduce_motion`, everything lands at once and loaders stand still. Anything built on these functions follows.
