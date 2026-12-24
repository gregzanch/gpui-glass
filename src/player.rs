//! A player for anything that can be heard: its waveform with a playhead
//! to seek with, play and pause, stop, the time, and room for the app's
//! own buttons (save, reveal).
//!
//! [`Player`] draws and reports; it makes no sound. The app owns the
//! audio (rodio, cpal, a web audio node) and tells the player where the
//! playhead is each time it draws: the played part is bright, the rest
//! faint, and a press or a drag in the waveform asks the app to seek.
//! While `playing` the player keeps the window drawing, so the playhead
//! moves without the app running a timer.
//!
//! [`Peaks`] is the waveform's outline, built once from the samples.
//! [`PlayClock`] is a playhead that runs on the wall clock, for an app
//! whose audio backend does not report a position (and for the example).
//!
//! ```no_run
//! use gpui_glass::player::{Peaks, PlayClock, Player};
//! use gpui_glass::prelude::*;
//! use std::rc::Rc;
//! use std::time::Instant;
//!
//! struct Clip {
//!     peaks: Rc<Peaks>,
//!     clock: PlayClock,
//! }
//!
//! impl Render for Clip {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let now = Instant::now();
//!         Player::new("clip", &self.peaks, self.clock.duration_s())
//!             .position(self.clock.position_s(now))
//!             .playing(self.clock.is_playing(now))
//!             // start, pause and seek the audio in these too
//!             .on_toggle(cx.press(|clip| clip.clock.toggle(Instant::now())))
//!             .on_seek(cx.bind(|clip, seconds| clip.clock.seek(seconds, Instant::now())))
//!     }
//! }
//! ```

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::*;

use crate::debug::{Mark, Marked};

use crate::icons::Glyph;
use crate::motion::child_id;
use crate::theme::{self, accent, fade, pal, pt};
use crate::widgets::{self, ButtonLook};

/// Test selector of a [`Player`]'s waveform.
pub const PLAYER_WAVE: &str = "player-wave";
/// Test selector of a [`Player`]'s play and pause button.
pub const PLAYER_PLAY: &str = "player-play";
/// Test selector of a [`Player`]'s stop button.
pub const PLAYER_STOP: &str = "player-stop";

/// The waveform is drawn as bars this wide, this far apart.
const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 1.0;
/// Room kept above and below the tallest bar, in design points.
const WAVE_PADDING: f32 = 7.0;
/// A bar is never shorter than this either side of the middle, so silence
/// still draws a line.
const QUIET_BAR: f32 = 0.75;
/// What is still to come is drawn this much fainter than what has played.
const AHEAD_ALPHA: f32 = 0.32;
/// The part already played is tinted this strongly behind its bars.
const PLAYED_TINT: f32 = 0.10;
const PLAYHEAD_WIDTH: f32 = 1.5;
/// The knob's radius and the waveform's corners, in design points.
const PLAYHEAD_KNOB: f32 = 3.5;
const WAVE_RADIUS: f32 = 6.0;
/// A waveform's outline is kept at this many levels: more than a wide
/// window has bars.
const PEAK_BUCKETS: usize = 2048;
/// The times written under the waveform, as shares of its length.
const TIME_MARKS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
/// A clip shorter than this shows hundredths of a second (s).
const SHORT_CLIP_S: f64 = 10.0;

/// The outline of a waveform: its loudest sample in each of a row of
/// equal stretches, as a share of the loudest of all. Built once from the
/// samples and shared with the [`Player`] by `Rc`.
#[derive(Clone, Debug, PartialEq)]
pub struct Peaks {
    levels: Vec<f32>,
}

impl Peaks {
    /// The outline of `samples` (one channel). Samples that are not
    /// numbers count as silence.
    pub fn of(samples: &[f32]) -> Self {
        let buckets = samples.len().min(PEAK_BUCKETS);
        let mut levels = vec![0.0f32; buckets];
        for (index, sample) in samples.iter().enumerate() {
            let bucket = index * buckets / samples.len();
            if sample.is_finite() {
                levels[bucket] = levels[bucket].max(sample.abs());
            }
        }
        let loudest = levels.iter().copied().fold(0.0, f32::max);
        if loudest > 0.0 {
            for level in &mut levels {
                *level /= loudest;
            }
        }
        Self { levels }
    }

    /// The levels, first stretch to last, each 0 to 1.
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    /// Whether there is nothing to draw: no samples at all.
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// The loudest level between two shares of the length, 0 to 1. A
    /// stretch narrower than one level reads the level it is in.
    pub fn level(&self, from: f32, to: f32) -> f32 {
        let count = self.levels.len();
        if count == 0 || !(from.is_finite() && to.is_finite()) {
            return 0.0;
        }
        let first = ((from.clamp(0.0, 1.0) * count as f32) as usize).min(count - 1);
        let last = ((to.clamp(0.0, 1.0) * count as f32).ceil() as usize).clamp(first + 1, count);
        self.levels[first..last].iter().copied().fold(0.0, f32::max)
    }
}

/// Minutes and seconds, as a player shows them: `1:05`. In a clip of
/// `duration_s` too short for whole seconds to say much, with hundredths:
/// `0:00.12`.
pub fn clock_text(seconds: f64, duration_s: f64) -> String {
    let seconds = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    let whole = seconds.floor() as u64;
    let (minutes, rest) = (whole / 60, whole % 60);
    if duration_s < SHORT_CLIP_S {
        let hundredths = ((seconds - seconds.floor()) * 100.0).floor() as u64;
        format!("{minutes}:{rest:02}.{hundredths:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

/// How far along `position_s` is in `duration_s`, in 0 to 1.
pub fn progress(position_s: f64, duration_s: f64) -> f32 {
    if duration_s > 0.0 && position_s.is_finite() {
        (position_s / duration_s).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// A playhead that runs on the wall clock: where a clip of a known length
/// is, given when it was started. For an app whose audio backend plays
/// but does not say where it is. Every method that depends on the time
/// takes it, so the clock itself never reads one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayClock {
    duration_s: f64,
    /// Where the playhead was when it last stopped moving or was moved.
    at_s: f64,
    /// When it began to run from there; `None` while paused.
    since: Option<Instant>,
}

impl PlayClock {
    /// A clip of `duration_s` seconds, paused at its start. A length that
    /// is not a positive number is 0.
    pub fn new(duration_s: f64) -> Self {
        let duration_s = if duration_s.is_finite() {
            duration_s.max(0.0)
        } else {
            0.0
        };
        PlayClock {
            duration_s,
            at_s: 0.0,
            since: None,
        }
    }

    /// The clip's length, in seconds.
    pub fn duration_s(&self) -> f64 {
        self.duration_s
    }

    /// Seconds from the start at `now`; it stops at the end.
    pub fn position_s(&self, now: Instant) -> f64 {
        let run = self.since.map_or(0.0, |since| {
            now.saturating_duration_since(since).as_secs_f64()
        });
        (self.at_s + run).min(self.duration_s)
    }

    /// Whether it has played to its end.
    pub fn ended(&self, now: Instant) -> bool {
        self.position_s(now) >= self.duration_s
    }

    /// Whether the playhead is moving at `now`: started, and not yet at
    /// the end.
    pub fn is_playing(&self, now: Instant) -> bool {
        self.since.is_some() && !self.ended(now)
    }

    /// Start, or carry on, from where the playhead is; from the start if
    /// it is at the end.
    pub fn play(&mut self, now: Instant) {
        self.at_s = if self.ended(now) {
            0.0
        } else {
            self.position_s(now)
        };
        self.since = Some(now);
    }

    /// Hold the playhead where it is.
    pub fn pause(&mut self, now: Instant) {
        self.at_s = self.position_s(now);
        self.since = None;
    }

    /// Play if paused or ended, pause if playing.
    pub fn toggle(&mut self, now: Instant) {
        if self.is_playing(now) {
            self.pause(now);
        } else {
            self.play(now);
        }
    }

    /// Back to the start, paused.
    pub fn stop(&mut self) {
        self.at_s = 0.0;
        self.since = None;
    }

    /// Move the playhead to `seconds`, held inside the clip. It keeps
    /// playing if it was, unless it had ended.
    pub fn seek(&mut self, seconds: f64, now: Instant) {
        let playing = self.is_playing(now);
        self.at_s = if seconds.is_finite() {
            seconds.clamp(0.0, self.duration_s)
        } else {
            0.0
        };
        self.since = playing.then_some(now);
    }
}

type SeekHandler = Rc<dyn Fn(f64, &mut Window, &mut App)>;
type PressHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The controls of one clip: its waveform to seek in, the times along it,
/// and a row with play and pause, stop, the time and the app's buttons.
/// See the [module](self).
#[derive(IntoElement)]
pub struct Player {
    id: ElementId,
    peaks: Rc<Peaks>,
    duration_s: f64,
    position_s: f64,
    playing: bool,
    loaded: bool,
    color: Option<Rgba>,
    wave_height: Option<f32>,
    marks: bool,
    on_seek: Option<SeekHandler>,
    on_toggle: Option<PressHandler>,
    on_stop: Option<PressHandler>,
    actions: Vec<AnyElement>,
}

impl Player {
    /// A player under `id` for a clip of `duration_s` seconds whose
    /// outline is `peaks`.
    pub fn new(id: impl Into<ElementId>, peaks: &Rc<Peaks>, duration_s: f64) -> Self {
        Player {
            id: id.into(),
            peaks: peaks.clone(),
            duration_s: if duration_s.is_finite() {
                duration_s.max(0.0)
            } else {
                0.0
            },
            position_s: 0.0,
            playing: false,
            loaded: true,
            color: None,
            wave_height: None,
            marks: true,
            on_seek: None,
            on_toggle: None,
            on_stop: None,
            actions: Vec::new(),
        }
    }

    /// Where the playhead is, in seconds from the start.
    pub fn position(mut self, seconds: f64) -> Self {
        self.position_s = if seconds.is_finite() {
            seconds.clamp(0.0, self.duration_s)
        } else {
            0.0
        };
        self
    }

    /// Whether the clip is sounding. While it is, the button shows pause
    /// and the player keeps the window drawing.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// Whether this clip is the one the app's audio has loaded. One that
    /// is not shows no playhead and its whole waveform faint: for a list
    /// of clips of which one plays at a time. True unless told.
    pub fn loaded(mut self, loaded: bool) -> Self {
        self.loaded = loaded;
        self
    }

    /// The waveform's color. The accent unless told.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// The waveform's height in design points, at least 24; it grows with
    /// the interface scale. Unless told it also follows the density: 76
    /// when comfortable, 58 when compact.
    pub fn wave_height(mut self, height: f32) -> Self {
        if height.is_finite() {
            self.wave_height = Some(height.max(24.0));
        }
        self
    }

    /// Leave out the row of times under the waveform.
    pub fn no_marks(mut self) -> Self {
        self.marks = false;
        self
    }

    /// Called with a time in seconds when the waveform is pressed, and
    /// again as a drag moves over it. Without it the waveform only shows.
    pub fn on_seek(mut self, f: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_seek = Some(Rc::new(f));
        self
    }

    /// Called when play or pause is pressed. Without it there is no such
    /// button.
    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called when stop is pressed. Without it there is no stop button.
    pub fn on_stop(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(f));
        self
    }

    /// A button of the app's own at the right end of the row: save,
    /// reveal in the file manager.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

/// What the waveform is drawn from.
struct Wave {
    peaks: Rc<Peaks>,
    duration_s: f64,
    position_s: f64,
    playing: bool,
    loaded: bool,
    color: Rgba,
    /// Whether a drag that began in the waveform is under way.
    scrubbing: Rc<Cell<bool>>,
    on_seek: Option<SeekHandler>,
}

/// The waveform as bars, bright where it has played and faint where it
/// has not, with a playhead between. A press jumps there; a drag scrubs.
fn paint_wave(
    wave: &Wave,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    let palette = pal(cx);
    let color = wave.color;
    let (corner, knob_r) = (pt(WAVE_RADIUS, cx), pt(PLAYHEAD_KNOB, cx));
    // the playhead moves every frame while the clip plays
    if wave.playing {
        window.request_animation_frame();
    }
    let width = bounds.size.width.max(px(1.0));
    let head_x = bounds.left() + width * progress(wave.position_s, wave.duration_s);
    window.paint_quad(fill(bounds, palette.chip).corner_radii(corner));
    if wave.loaded && head_x > bounds.left() {
        let played = Bounds::from_corners(bounds.origin, point(head_x, bounds.bottom()));
        window.paint_quad(fill(played, fade(color, PLAYED_TINT)).corner_radii(corner));
    }
    let pitch = BAR_WIDTH + BAR_GAP;
    let count = (f32::from(width) / pitch).floor().max(1.0) as usize;
    let middle = bounds.center().y;
    let tallest = f32::from(bounds.size.height * 0.5 - pt(WAVE_PADDING, cx)).max(1.0);
    let ahead = fade(color, AHEAD_ALPHA);
    for bar in 0..count {
        let level = wave
            .peaks
            .level(bar as f32 / count as f32, (bar + 1) as f32 / count as f32);
        let half = (level * tallest).max(QUIET_BAR);
        let x = bounds.left() + px(bar as f32 * pitch);
        let place = Bounds::new(
            point(x, middle - px(half)),
            size(px(BAR_WIDTH), px(2.0 * half)),
        );
        let played = wave.loaded && x + px(BAR_WIDTH) <= head_x;
        window.paint_quad(fill(place, if played { color } else { ahead }));
    }
    let line = |x: Pixels, color: Rgba| {
        fill(
            Bounds::new(
                point(x - px(PLAYHEAD_WIDTH / 2.0), bounds.top()),
                size(px(PLAYHEAD_WIDTH), bounds.size.height),
            ),
            color,
        )
    };
    let Some(on_seek) = wave.on_seek.clone() else {
        // a waveform that only shows still marks where it is
        if wave.loaded {
            window.paint_quad(line(head_x, palette.ink));
        }
        return;
    };
    let scrubbing = wave.scrubbing.clone();
    // where a press would jump to
    if hitbox.is_hovered(window) && !scrubbing.get() {
        let x = window
            .mouse_position()
            .x
            .clamp(bounds.left(), bounds.right());
        window.paint_quad(line(x, fade(palette.ink, 0.3)));
    }
    if wave.loaded {
        window.paint_quad(line(head_x, palette.ink));
        let knob = Bounds::new(
            point(head_x - knob_r, bounds.top() - knob_r),
            size(knob_r * 2.0, knob_r * 2.0),
        );
        window.paint_quad(fill(knob, palette.ink).corner_radii(knob_r));
    }
    window.set_cursor_style(CursorStyle::PointingHand, hitbox);

    let (left, duration_s) = (bounds.left(), wave.duration_s);
    let seconds_at = move |x: Pixels| {
        let fraction = f64::from(((x - left) / width).clamp(0.0, 1.0));
        fraction * duration_s
    };
    {
        let (scrubbing, on_seek, hitbox) = (scrubbing.clone(), on_seek.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let pressed = phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window);
            if pressed {
                // the press is the waveform's, not a drag of the panel
                cx.stop_propagation();
                scrubbing.set(true);
                on_seek(seconds_at(event.position.x), window, cx);
                window.refresh();
            }
        });
    }
    {
        let (scrubbing, hitbox) = (scrubbing.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            if !scrubbing.get() {
                // the line under the pointer follows it
                if hitbox.is_hovered(window) {
                    window.refresh();
                }
                return;
            }
            if event.dragging() {
                on_seek(seconds_at(event.position.x), window, cx);
            } else {
                // the button came up outside the window
                scrubbing.set(false);
            }
            window.refresh();
        });
    }
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
        if phase == DispatchPhase::Bubble && scrubbing.get() {
            scrubbing.set(false);
            window.refresh();
        }
    });
}

impl RenderOnce for Player {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let s = theme::sizes(cx);
        // in design points: the buttons scale the diameter they are given
        let metrics = theme::tokens(cx).metrics;
        let wave_height = match self.wave_height {
            Some(height) => theme::scaled(height, cx),
            None => s.control_h * 2.0 + s.space_m,
        };
        let (duration_s, position_s) = (self.duration_s, self.position_s.min(self.duration_s));
        let scrubbing = window
            .use_keyed_state(child_id(&self.id, "scrub"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let wave = Wave {
            peaks: self.peaks,
            duration_s,
            position_s,
            playing: self.playing,
            loaded: self.loaded,
            color: self.color.unwrap_or_else(|| accent(cx)),
            scrubbing,
            on_seek: self.on_seek,
        };
        let waveform = div()
            .debug_selector(|| PLAYER_WAVE.into())
            .w_full()
            .h(wave_height)
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, cx| {
                        paint_wave(&wave, bounds, &hitbox, window, cx)
                    },
                )
                .size_full(),
            );
        let mono = |color: Rgba| {
            div()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_CAPTION, cx))
                .text_color(color)
        };
        let marks = self.marks.then(|| {
            TIME_MARKS
                .iter()
                .fold(mono(p.muted).flex().justify_between(), |row, share| {
                    row.child(clock_text(share * duration_s, duration_s))
                })
        });
        let play = self.on_toggle.map(|f| {
            widgets::icon_button(
                child_id(&self.id, "play"),
                if self.playing {
                    Glyph::Pause
                } else {
                    Glyph::Play
                },
                metrics.control_h,
                if self.playing {
                    ButtonLook::Selected
                } else {
                    ButtonLook::Chip
                },
                move |window, cx| f(window, cx),
                cx,
            )
            .debug_selector(|| PLAYER_PLAY.into())
            .flex_none()
        });
        let stop = self.on_stop.map(|f| {
            widgets::icon_button(
                child_id(&self.id, "stop"),
                Glyph::Stop,
                metrics.button_h,
                ButtonLook::Chip,
                move |window, cx| f(window, cx),
                cx,
            )
            .debug_selector(|| PLAYER_STOP.into())
            .flex_none()
        });
        let clock = format!(
            "{} / {}",
            clock_text(position_s, duration_s),
            clock_text(duration_s, duration_s)
        );
        // the clip as a whole: whether it plays, and where the playhead is
        let mark = Mark::group(self.id.to_string())
            .value(format!(
                "{} {clock}",
                if self.playing { "playing" } else { "paused" }
            ))
            .numeric(position_s)
            .disabled(!self.loaded);
        let time = mono(if self.loaded { p.ink } else { p.muted })
            .flex_1()
            .min_w_0()
            .child(clock);
        div()
            .id(self.id)
            .mark(mark)
            .w_full()
            .flex()
            .flex_col()
            .gap(s.space_s)
            .child(waveform)
            .children(marks)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(s.space_s)
                    .children(play)
                    .children(stop)
                    .child(time)
                    .children(self.actions),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;
    use std::time::Duration;

    #[test]
    fn a_waveform_outline_holds_the_loudest_of_each_stretch() {
        // quiet, then a burst at half scale in the third quarter
        let mut samples = vec![0.05f32; 8000];
        for sample in &mut samples[4000..6000] {
            *sample = -0.5;
        }
        samples[7000] = f32::NAN;
        let peaks = Peaks::of(&samples);
        assert_eq!(peaks.levels().len(), PEAK_BUCKETS);
        // levels are shares of the loudest sample
        assert_eq!(peaks.level(0.5, 0.75), 1.0);
        assert!((peaks.level(0.0, 0.4) - 0.1).abs() < 1e-6);
        assert_eq!(peaks.level(0.0, 1.0), 1.0);
        // a stretch narrower than one level still reads the level it is in
        assert_eq!(peaks.level(0.6, 0.6), 1.0);
        assert_eq!(peaks.level(f32::NAN, 1.0), 0.0);
        // fewer samples than levels, silence, and nothing at all
        assert_eq!(Peaks::of(&[0.2, -0.4]).levels(), [0.5, 1.0]);
        assert_eq!(Peaks::of(&[0.0; 10]).level(0.0, 1.0), 0.0);
        assert_eq!(Peaks::of(&[]).level(0.0, 1.0), 0.0);
        assert!(Peaks::of(&[]).is_empty());
    }

    #[test]
    fn times_read_as_minutes_and_seconds() {
        assert_eq!(clock_text(0.0, 20.0), "0:00");
        assert_eq!(clock_text(9.99, 20.0), "0:09");
        assert_eq!(clock_text(65.2, 90.0), "1:05");
        assert_eq!(clock_text(3600.0, 3600.0), "60:00");
        assert_eq!(clock_text(-4.0, 20.0), "0:00");
        assert_eq!(clock_text(f64::NAN, 20.0), "0:00");
        // a clip that lasts a fraction of a second
        assert_eq!(clock_text(0.125, 0.25), "0:00.12");
        assert_eq!(clock_text(0.0, 0.25), "0:00.00");
    }

    #[test]
    fn progress_stays_between_the_ends_of_the_rail() {
        assert_eq!(progress(5.0, 20.0), 0.25);
        assert_eq!(progress(30.0, 20.0), 1.0);
        assert_eq!(progress(-1.0, 20.0), 0.0);
        assert_eq!(progress(1.0, 0.0), 0.0);
        assert_eq!(progress(f64::NAN, 20.0), 0.0);
    }

    #[test]
    fn a_play_clock_runs_pauses_and_stops_at_the_end() {
        let t0 = Instant::now();
        let at = |seconds: f64| t0 + Duration::from_secs_f64(seconds);
        let mut clock = PlayClock::new(10.0);
        assert_eq!(clock.position_s(at(5.0)), 0.0, "paused until told");
        assert!(!clock.is_playing(t0));

        clock.play(t0);
        assert!(clock.is_playing(at(3.0)));
        assert!((clock.position_s(at(3.0)) - 3.0).abs() < 1e-9);
        clock.pause(at(3.0));
        assert!((clock.position_s(at(8.0)) - 3.0).abs() < 1e-9, "held");

        // carries on from where it was held
        clock.toggle(at(8.0));
        assert!((clock.position_s(at(9.0)) - 4.0).abs() < 1e-9);
        // and stops at the end
        assert_eq!(clock.position_s(at(60.0)), 10.0);
        assert!(clock.ended(at(60.0)) && !clock.is_playing(at(60.0)));
        // play at the end starts over
        clock.toggle(at(60.0));
        assert!((clock.position_s(at(61.0)) - 1.0).abs() < 1e-9);

        clock.stop();
        assert_eq!(clock.position_s(at(99.0)), 0.0);
    }

    #[test]
    fn a_seek_keeps_the_clock_playing_and_stays_inside_the_clip() {
        let t0 = Instant::now();
        let at = |seconds: f64| t0 + Duration::from_secs_f64(seconds);
        let mut clock = PlayClock::new(10.0);
        clock.seek(4.0, t0);
        assert_eq!(
            clock.position_s(at(5.0)),
            4.0,
            "a paused clock stays paused"
        );
        clock.play(t0);
        clock.seek(7.0, at(1.0));
        assert!((clock.position_s(at(2.0)) - 8.0).abs() < 1e-9);
        clock.seek(99.0, at(2.0));
        assert_eq!(clock.position_s(at(2.0)), 10.0);
        clock.seek(-3.0, at(2.0));
        assert_eq!(clock.position_s(at(2.0)), 0.0);
        clock.seek(f64::NAN, at(2.0));
        assert_eq!(clock.position_s(at(2.0)), 0.0);
        // a clip with no length is always at its end
        let empty = PlayClock::new(f64::NAN);
        assert_eq!(empty.duration_s(), 0.0);
        assert!(empty.ended(t0));
    }

    #[test]
    fn a_player_keeps_its_playhead_inside_the_clip() {
        let peaks = Rc::new(Peaks::of(&[0.1, 0.2]));
        assert_eq!(
            Player::new("p", &peaks, 10.0).position(99.0).position_s,
            10.0
        );
        assert_eq!(
            Player::new("p", &peaks, 10.0).position(f64::NAN).position_s,
            0.0
        );
        assert_eq!(Player::new("p", &peaks, f64::INFINITY).duration_s, 0.0);
        assert_eq!(
            Player::new("p", &peaks, 10.0).wave_height(2.0).wave_height,
            Some(24.0)
        );
    }
}
