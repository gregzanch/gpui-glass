# Player

`Player` shows a clip as a waveform with a playhead, play and stop buttons and the time. It makes no sound. Your audio code plays the clip and tells the player where the playhead is, and the player tells you what the user asked for.

```rust,no_run
use std::rc::Rc;
use gpui_glass::player::{Peaks, Player};
# use gpui_glass::prelude::*;
# struct Audio;
# impl Audio {
#     fn position_s(&self) -> f64 { 0.0 }
#     fn is_playing(&self) -> bool { false }
#     fn toggle(&mut self) {}
#     fn seek(&mut self, _: f64) {}
#     fn stop(&mut self) {}
# }

struct Clip {
    audio: Audio,        // your backend: rodio, cpal, ..
    peaks: Rc<Peaks>,    // made once, with Peaks::of(&samples)
    duration_s: f64,
}

# impl Clip {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
Player::new("clip", &self.peaks, self.duration_s)
    .position(self.audio.position_s())
    .playing(self.audio.is_playing())
    .on_toggle(cx.press(|clip| clip.audio.toggle()))
    .on_seek(cx.bind(|clip, seconds| clip.audio.seek(seconds)))
    .on_stop(cx.press(|clip| clip.audio.stop()))
# }}
```

`Peaks::of` takes one channel of `f32` samples. Pressing or dragging in the waveform seeks. While `playing(true)`, the player keeps the window drawing, so the playhead moves without a timer of yours.

| Method | What it does |
| --- | --- |
| `.on_toggle(f)`, `.on_stop(f)` | Adds the play and stop buttons. Without them there are none |
| `.action(element)` | Your own button at the right end: save, reveal |
| `.loaded(false)` | Shows no playhead: for the clips of a list that are not the one playing |
| `.color(color)`, `.wave_height(points)` | The waveform's look |
| `.no_marks()` | Leaves out the row of times |

## Without a position from your backend

Some audio libraries play but do not say where they are. `PlayClock` is a playhead that runs on the wall clock:

```rust
use std::time::{Duration, Instant};
use gpui_glass::player::PlayClock;

let mut clock = PlayClock::new(12.0); // a 12 second clip
let start = Instant::now();
clock.play(start);
assert_eq!(clock.position_s(start + Duration::from_secs(5)), 5.0);
assert!(clock.ended(start + Duration::from_secs(13)));
```

For a long recording to zoom and measure in, use a [`Waveform`](plots.md#long-recordings).
