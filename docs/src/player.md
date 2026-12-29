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
#     fn looping(&self) -> bool { false }
#     fn set_looping(&mut self, _: bool) {}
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
    .looping(self.audio.looping())
    .on_loop(cx.bind(|clip, repeat| clip.audio.set_looping(repeat)))
    .on_toggle(cx.press(|clip| clip.audio.toggle()))
    .on_seek(cx.bind(|clip, seconds| clip.audio.seek(seconds)))
    .on_stop(cx.press(|clip| clip.audio.stop()))
# }}
```

`Peaks::of` keeps a copy of one channel of `f32` samples for zoom and frequency analysis. If you already have an `Arc<[f32]>`, pass it to `Peaks::from_shared` to share that memory. Give the player the exact duration of that channel in seconds (`sample_count / sample_rate`), since it uses this to label frequencies. While `playing(true)`, the player keeps the window drawing.

## Right-click the display

![A zoomed spectrogram with Loop enabled, and a live FFT with a peak readout](images/player-views.webp)

- **Loop clip** repeats the whole clip, even when zoomed in. The item appears when you supply `.on_loop`. Apply the requested setting in your audio backend and pass its current state to `.looping`.
- **Waveform** shows peaks relative to the loudest sample.
- **Spectrogram** shows time from left to right and frequency from zero at the bottom to half the sample rate at the top. Brighter areas are louder. The player builds the image in the background.
- **Live FFT** shows the spectrum at the playhead, from DC to half the sample rate. The readout gives the strongest bin and its level in dBFS, assuming full scale is 1.0. Pausing holds the spectrum.

Both frequency views use a 4,096-sample periodic Hann window centered on the playhead or column, with silence beyond the clip ends. Hops alternate between 409 and 410 samples for 90% overlap on average. At 48 kHz that gives a bin spacing of 11.72 Hz and a hop of 8.53 ms. The FFT draws the nearest frame at each screen update. The display spans -96 to 0 dBFS at the default gain.

Press or drag to seek in the waveform or spectrogram. Turn the wheel to zoom time around the pointer. Shift-scroll or scroll sideways to pan. Option-scroll (Alt-scroll) changes display amplitude. In Live FFT, the wheel always changes amplitude. The menu also has zoom controls and **Reset zoom**. Zoom never changes the audio level or the peak readout.

Hover over the display and click the top-right padlock to hold the time range and amplitude. The lock stays visible across all three views. Click it again to unlock. Seeking and playback still work while locked.

Try both clips in `cargo run --example feedback`. Each has its own view, zoom and loop setting.

## Player options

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
clock.set_looping(true, start + Duration::from_secs(5));
assert_eq!(clock.position_s(start + Duration::from_secs(13)), 1.0);
```

For a long recording to zoom and measure in, use a [`Waveform`](plots.md#long-recordings).
