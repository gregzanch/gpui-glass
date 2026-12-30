# Motion

State changes ease instead of jumping. The library's own controls do this already:

| What changes | How it moves |
| --- | --- |
| The chosen segment, tool or tab | The fill fades across in 0.15 s |
| A panel minimized or restored | Folds to its header and back in 0.22 s |
| A panel's tab | The new body fades in over 0.2 s, or its controls turn into the new ones with a [view transition](view-transitions.md) |
| A `Collapsing` group | Its rows slide open and shut |
| A `progress_row` | The bar glides, and the percentage shows the real value at once |
| Notifications | Slide and fade in and out over 0.2 s. Other cards move to make room. Progress eases to each update. |
| Cursors, slider, navigator and editors | Drag feedback eases while positions track the pointer directly. Bézier handles appear and recede with the interpolation mode. |
| Multi-select, grid and console | The options ease into view, chips and cell highlights fade, and the log eases in after a filter change. Live entries appear immediately. |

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

`gpui_glass::init` follows the system preference at startup and when it changes. Sources include macOS and iOS Reduce Motion, Windows animation settings, the Linux desktop portal and the browser's `prefers-reduced-motion`. If no preference is available, motion is on. Calling `cx.set_reduce_motion(true)` before initialization keeps motion off regardless of the system setting. In headless tests, set the flag explicitly.

Reduced motion immediately finishes transitions and leaves loaders still. Notification timeouts, playback clocks, live data and direct manipulation continue to work. Use the helpers above for your own controls to follow the same preference.
