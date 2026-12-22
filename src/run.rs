//! Running a simulation: play, pause and step at a rate of the app's
//! choosing, whatever the display's rate and however often the window
//! redraws.
//!
//! - [`Clock`] is the arithmetic: how many steps are due now. It knows
//!   nothing of gpui and can pace anything.
//! - [`RunLoop`] is the clock as a gpui entity that drives itself: while
//!   playing it wakes on every frame of its window and reports the steps
//!   due as a [`Steps`] event. [`drive`] makes one and connects it to a
//!   view in one call, and [`transport`] is its Play, Pause and Step
//!   buttons for a [`Toolbar`](crate::toolbar::Toolbar).
//! - [`Pacer`] looks after [`Rest`]: full rate while the app is busy, a
//!   slow tick once it shows a still picture.
//!
//! ```no_run
//! use gpui_glass::run::{self, RunLoop};
//! use gpui_glass::toolbar::Toolbar;
//! use gpui_kit::*;
//!
//! struct Sim {
//!     run: Entity<RunLoop>,
//!     angle: f64,
//! }
//!
//! impl Sim {
//!     fn new(cx: &mut Context<Self>) -> Self {
//!         Sim {
//!             // 120 steps a second, on a 60 Hz display or a 144 Hz one
//!             run: run::drive(120.0, cx, |sim: &mut Sim, steps, _| {
//!                 for _ in 0..steps {
//!                     sim.angle += 0.01;
//!                 }
//!             }),
//!             angle: 0.0,
//!         }
//!     }
//! }
//!
//! impl Render for Sim {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         div().child(Toolbar::new("bar").tools(run::transport(&self.run, cx)))
//!     }
//! }
//! ```
//!
//! The steps run on the app's thread between frames, so a step has to be
//! short. The loop asks for at most [`Clock::max_steps`] a frame and lets
//! the simulation fall behind the clock rather than the window stall
//! ([`Clock::behind`] says when). A solver too slow for that belongs on a
//! worker thread, with the clock only saying whether it should run.
//!
//! The loop follows its window's frames: a window that is hidden or
//! covered is not asked for frames, and the simulation waits with it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use super::icons::Glyph;
use super::rest::{Rest, IDLE_FRAME};
use super::toolbar::ToolButton;

/// The longest gap between two frames that counts in full. After a longer
/// one (the window was covered, the app was stopped in a debugger) the
/// simulation picks up where it was and does not race to catch up.
pub const MAX_GAP: Duration = Duration::from_millis(250);

/// The most steps asked for in one frame, unless [`Clock::set_max_steps`]
/// says otherwise.
pub const MAX_STEPS: u32 = 8;

/// How many steps of a simulation are due: a rate in steps per second of
/// real time, a speed factor on top, and play, pause and single steps.
///
/// The app tells it the time ([`Clock::advance`]) and runs the steps it
/// answers with. Steps are whole: what is left of one carries to the next
/// frame, so the rate holds on any display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    rate: f64,
    speed: f64,
    max_steps: u32,
    playing: bool,
    /// When time was last counted, while playing.
    last: Option<Instant>,
    /// Steps earned and not yet run: under one, unless behind.
    owed: f64,
    steps: u64,
    behind: bool,
}

impl Clock {
    /// A paused clock that, playing, runs `rate` steps per second. A rate
    /// that is not a positive number counts as zero.
    pub fn new(rate: f64) -> Clock {
        let mut clock = Clock {
            rate: 0.0,
            speed: 1.0,
            max_steps: MAX_STEPS,
            playing: false,
            last: None,
            owed: 0.0,
            steps: 0,
            behind: false,
        };
        clock.set_rate(rate);
        clock
    }

    /// Steps per second of real time at speed 1.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Change the rate; steps already counted stay.
    pub fn set_rate(&mut self, rate: f64) {
        self.rate = if rate.is_finite() { rate.max(0.0) } else { 0.0 };
    }

    /// The factor on the rate: 2 runs twice as fast, 0.5 half.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Change the speed factor. One that is not a positive number counts
    /// as zero: the clock plays and nothing comes due.
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = if speed.is_finite() {
            speed.max(0.0)
        } else {
            0.0
        };
    }

    /// The most steps [`Clock::advance`] answers with at once.
    pub fn max_steps(&self) -> u32 {
        self.max_steps
    }

    /// Change the most steps asked for at once: at least one.
    pub fn set_max_steps(&mut self, max: u32) {
        self.max_steps = max.max(1);
    }

    /// Whether the clock is running.
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Steps counted since the start or the last [`Clock::reset`].
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Whether the last [`Clock::advance`] had more steps due than
    /// [`Clock::max_steps`]: the simulation is running slower than asked.
    pub fn behind(&self) -> bool {
        self.behind
    }

    /// How far the clock is into the next step, from 0 to 1: for drawing
    /// between two states of the simulation.
    pub fn fraction(&self) -> f64 {
        self.owed.clamp(0.0, 1.0)
    }

    /// Start counting from `now`. Does nothing if already playing.
    pub fn play(&mut self, now: Instant) {
        if !self.playing {
            self.playing = true;
            self.last = Some(now);
        }
    }

    /// Stop counting. The part of a step under way is dropped.
    pub fn pause(&mut self) {
        self.playing = false;
        self.last = None;
        self.owed = 0.0;
        self.behind = false;
    }

    /// Play if paused, pause if playing.
    pub fn toggle(&mut self, now: Instant) {
        if self.playing {
            self.pause();
        } else {
            self.play(now);
        }
    }

    /// Count one step by hand.
    ///
    /// # Returns
    ///
    /// Whether it counted: only a paused clock steps by hand.
    pub fn step(&mut self) -> bool {
        if self.playing {
            return false;
        }
        self.steps += 1;
        true
    }

    /// Back to step zero. Playing or paused, it stays so.
    pub fn reset(&mut self) {
        self.steps = 0;
        self.owed = 0.0;
        self.behind = false;
    }

    /// The time is `now`.
    ///
    /// # Returns
    ///
    /// How many steps to run: none while paused, and never more than
    /// [`Clock::max_steps`]. Steps beyond that are forgotten, not saved up.
    pub fn advance(&mut self, now: Instant) -> u32 {
        if !self.playing {
            return 0;
        }
        let elapsed = match self.last.replace(now) {
            Some(last) => now.saturating_duration_since(last).min(MAX_GAP),
            None => Duration::ZERO,
        };
        self.owed += elapsed.as_secs_f64() * self.rate * self.speed;
        let due = self.owed.floor();
        let run = due.min(f64::from(self.max_steps));
        self.behind = due > run;
        self.owed = if self.behind { 0.0 } else { self.owed - run };
        // `run` is whole and at most a u32
        let run = run as u32;
        self.steps += u64::from(run);
        run
    }
}

/// Steps of the simulation are due: run this many. The event a
/// [`RunLoop`] emits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps(pub u32);

/// A [`Clock`] that drives itself from its window's frames.
///
/// Make one with [`drive`], or `cx.new(|_| RunLoop::new(rate))` and
/// subscribe to its [`Steps`]. It notifies its observers when it starts,
/// stops, steps or is reset, so a view that observes it shows the right
/// button.
pub struct RunLoop {
    clock: Clock,
    /// A frame callback is waiting, so no second one is asked for.
    armed: bool,
}

impl EventEmitter<Steps> for RunLoop {}

impl RunLoop {
    /// A paused loop that, playing, runs `rate` steps per second.
    pub fn new(rate: f64) -> RunLoop {
        RunLoop {
            clock: Clock::new(rate),
            armed: false,
        }
    }

    /// The clock, to read.
    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    /// Whether the loop is running.
    pub fn playing(&self) -> bool {
        self.clock.playing()
    }

    /// Steps counted since the start or the last [`RunLoop::reset`].
    pub fn steps(&self) -> u64 {
        self.clock.steps()
    }

    /// Start running, on `window`'s frames.
    pub fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.clock.playing() {
            self.clock.play(cx.background_executor().now());
            cx.notify();
        }
        self.arm(window, cx);
    }

    /// Stop running.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.clock.playing() {
            self.clock.pause();
            cx.notify();
        }
    }

    /// Play if paused, pause if playing.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_playing(!self.clock.playing(), window, cx);
    }

    /// Play or pause.
    pub fn set_playing(&mut self, playing: bool, window: &mut Window, cx: &mut Context<Self>) {
        if playing {
            self.play(window, cx);
        } else {
            self.pause(cx);
        }
    }

    /// Run one step now. Does nothing while playing.
    pub fn step(&mut self, cx: &mut Context<Self>) {
        if self.clock.step() {
            cx.emit(Steps(1));
            cx.notify();
        }
    }

    /// Count from step zero again. Playing or paused, it stays so. The
    /// simulation's own state is the app's to put back.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.clock.reset();
        cx.notify();
    }

    /// Change the speed factor ([`Clock::set_speed`]).
    pub fn set_speed(&mut self, speed: f64, cx: &mut Context<Self>) {
        self.clock.set_speed(speed);
        cx.notify();
    }

    /// Change the rate, in steps per second ([`Clock::set_rate`]).
    pub fn set_rate(&mut self, rate: f64, cx: &mut Context<Self>) {
        self.clock.set_rate(rate);
        cx.notify();
    }

    /// Change the most steps run in one frame ([`Clock::set_max_steps`]).
    pub fn set_max_steps(&mut self, max: u32) {
        self.clock.set_max_steps(max);
    }

    /// Ask `window` for a frame callback, once.
    fn arm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.armed {
            return;
        }
        self.armed = true;
        // weak: a loop the app let go of stops with it
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            if let Some(this) = this.upgrade() {
                this.update(cx, |run, cx| run.frame(window, cx));
            }
        });
    }

    /// A frame of the window: report the steps due and ask for the next.
    fn frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.armed = false;
        if !self.clock.playing() {
            return;
        }
        let was_behind = self.clock.behind();
        let steps = self.clock.advance(cx.background_executor().now());
        if steps > 0 {
            cx.emit(Steps(steps));
            cx.notify();
        } else if was_behind != self.clock.behind() {
            cx.notify();
        }
        self.arm(window, cx);
    }
}

/// A [`RunLoop`] at `rate` steps per second, connected to the view being
/// built: `on_steps` runs with the view and the number of steps due, and
/// the view redraws after it and whenever the loop starts, stops or is
/// reset. Keep the entity to play, pause and step it.
pub fn drive<V: 'static>(
    rate: f64,
    cx: &mut Context<V>,
    on_steps: impl Fn(&mut V, u32, &mut Context<V>) + 'static,
) -> Entity<RunLoop> {
    let run = cx.new(|_| RunLoop::new(rate));
    cx.subscribe(&run, move |view, _, steps: &Steps, cx| {
        on_steps(view, steps.0, cx);
        cx.notify();
    })
    .detach();
    cx.observe(&run, |_, _, cx| cx.notify()).detach();
    run
}

/// The labels of [`transport`]'s buttons: Play, Pause (which takes Play's
/// place while playing) and Step. A test finds a button by
/// [`ToolButton::selector`] of its label.
pub const TRANSPORT_LABELS: [&str; 3] = ["Play", "Pause", "Step"];

/// The transport of `run` as toolbar buttons: Play (Pause while playing),
/// then Step, which is dimmed while playing. Hand them to
/// [`Toolbar::tools`](crate::toolbar::Toolbar::tools).
pub fn transport(run: &Entity<RunLoop>, cx: &App) -> [ToolButton; 2] {
    let playing = run.read(cx).playing();
    let [play, pause, step] = TRANSPORT_LABELS;
    let (toggled, stepped) = (run.clone(), run.clone());
    [
        ToolButton::new("run-play", if playing { Glyph::Pause } else { Glyph::Play })
            .label(if playing { pause } else { play })
            .toggled(playing)
            .on_click(move |window, cx| toggled.update(cx, |run, cx| run.toggle(window, cx))),
        ToolButton::new("run-step", Glyph::Step)
            .label(step)
            .disabled(playing)
            .on_click(move |_, cx| stepped.update(cx, |run, cx| run.step(cx))),
    ]
}

/// Paces a window's redraws with [`Rest`]: every frame while the app is
/// busy or was touched a moment ago, then one every
/// [`IDLE_FRAME`].
///
/// Keep one in the root view and call [`Pacer::frame`] at the top of its
/// `render`. It owns the resting timer and its flags, which
/// [`rest`](crate::rest) otherwise leaves to the app.
///
/// ```no_run
/// # use gpui_glass::rest::Rest;
/// # use gpui_glass::run::{Pacer, RunLoop};
/// # use gpui_kit::*;
/// struct Main {
///     pacer: Pacer,
///     run: Entity<RunLoop>,
/// }
///
/// impl Render for Main {
///     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
///         let busy = self.run.read(cx).playing();
///         self.pacer.frame(busy, window, cx);
///         div()
///     }
/// }
/// # fn build(cx: &mut Context<Main>) -> Main {
/// Main {
///     pacer: Pacer::new(Rest::from_env("MYAPP_NO_REST")),
///     run: cx.new(|_| RunLoop::new(60.0)),
/// }
/// # }
/// ```
pub struct Pacer {
    /// Shared with the resting timer, which sets its flags.
    rest: Rc<Cell<Rest>>,
}

impl Pacer {
    /// A pacer that rests as `rest` says.
    pub fn new(rest: Rest) -> Pacer {
        Pacer {
            rest: Rc::new(Cell::new(rest)),
        }
    }

    /// Something happened that the window's own redraws would not show
    /// (the model changed from a worker thread): draw at the full rate
    /// for a while again.
    pub fn touch(&self, cx: &App) {
        let mut rest = self.rest.get();
        rest.touch(cx.background_executor().now());
        self.rest.set(rest);
    }

    /// A frame of the root view is being drawn: ask for the next one, at
    /// the display's rate while `busy` (running, animating, mid-gesture)
    /// or lately active, and after [`IDLE_FRAME`]
    /// otherwise. Call it from the root view's `render`.
    ///
    /// # Returns
    ///
    /// Whether this frame is a resting one.
    pub fn frame(&self, busy: bool, window: &mut Window, cx: &mut App) -> bool {
        let now = cx.background_executor().now();
        let mut rest = self.rest.get();
        rest.frame(now);
        let idle = rest.idle(busy, now);
        rest.was_idle = idle;
        if !idle {
            window.request_animation_frame();
        } else if !rest.timer_pending {
            rest.timer_pending = true;
            let shared = self.rest.clone();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(IDLE_FRAME).await;
                    let mut rest = shared.get();
                    rest.timer_pending = false;
                    rest.timer_fired = true;
                    shared.set(rest);
                    // the window may have closed meanwhile
                    let _ = cx.update(|window, _| window.refresh());
                })
                .detach();
        }
        self.rest.set(rest);
        idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_paused_clock_counts_nothing_and_steps_by_hand() {
        let t0 = Instant::now();
        let mut clock = Clock::new(60.0);
        assert!(!clock.playing());
        assert_eq!(clock.advance(t0 + ms(500)), 0);
        assert!(clock.step());
        assert!(clock.step());
        assert_eq!(clock.steps(), 2);
        // playing, a step by hand is refused
        clock.play(t0);
        assert!(!clock.step());
        assert_eq!(clock.steps(), 2);
    }

    #[test]
    fn the_rate_holds_whatever_the_frame_rate() {
        // one second of 100 steps a second, seen at 60 Hz and at 144 Hz
        for hz in [60u32, 144] {
            let t0 = Instant::now();
            let mut clock = Clock::new(100.0);
            clock.play(t0);
            let mut total = 0;
            for frame in 1..=hz {
                total +=
                    clock.advance(t0 + Duration::from_secs_f64(f64::from(frame) / f64::from(hz)));
            }
            assert!((99..=100).contains(&total), "{total} steps at {hz} Hz");
            assert_eq!(clock.steps(), u64::from(total));
            assert!(!clock.behind());
        }
    }

    #[test]
    fn a_slow_rate_waits_for_a_whole_step() {
        let t0 = Instant::now();
        // 10 steps a second at 60 Hz: one step every six frames
        let mut clock = Clock::new(10.0);
        clock.play(t0);
        let frames: Vec<u32> = (1..=12)
            .map(|f| clock.advance(t0 + Duration::from_secs_f64(f64::from(f) / 60.0)))
            .collect();
        assert_eq!(frames.iter().sum::<u32>(), 2);
        assert!(frames.iter().all(|&n| n <= 1));
        assert!((0.0..1.0).contains(&clock.fraction()));
    }

    #[test]
    fn speed_scales_the_rate() {
        let t0 = Instant::now();
        let mut clock = Clock::new(100.0);
        clock.set_max_steps(1000);
        clock.set_speed(2.0);
        clock.play(t0);
        assert_eq!(clock.advance(t0 + ms(100)), 20);
        clock.set_speed(0.5);
        assert_eq!(clock.advance(t0 + ms(200)), 5);
        // nonsense is zero: playing, and nothing comes due
        clock.set_speed(f64::NAN);
        assert_eq!(clock.advance(t0 + ms(300)), 0);
        clock.set_speed(-3.0);
        assert_eq!(clock.advance(t0 + ms(400)), 0);
        assert_eq!(Clock::new(f64::INFINITY).rate(), 0.0);
        assert_eq!(Clock::new(-1.0).rate(), 0.0);
    }

    #[test]
    fn a_frame_never_asks_for_more_than_the_most_and_drops_the_rest() {
        let t0 = Instant::now();
        let mut clock = Clock::new(1000.0);
        clock.play(t0);
        // 100 ms is 100 steps; only 8 are asked for and the rest forgotten
        assert_eq!(clock.advance(t0 + ms(100)), MAX_STEPS);
        assert!(clock.behind());
        assert_eq!(clock.fraction(), 0.0);
        // the next frame owes only its own time
        assert_eq!(clock.advance(t0 + ms(104)), 4);
        assert!(!clock.behind());
        clock.set_max_steps(0);
        assert_eq!(clock.max_steps(), 1, "at least one");
    }

    #[test]
    fn a_long_gap_counts_as_a_short_one() {
        let t0 = Instant::now();
        let mut clock = Clock::new(10.0);
        clock.set_max_steps(1000);
        clock.play(t0);
        // ten minutes behind a covered window: MAX_GAP's worth, no more
        assert_eq!(clock.advance(t0 + Duration::from_secs(600)), 2);
        // a clock that reads earlier than last time owes nothing
        assert_eq!(clock.advance(t0), 0);
    }

    #[test]
    fn pausing_drops_the_time_and_playing_starts_from_now() {
        let t0 = Instant::now();
        let mut clock = Clock::new(10.0);
        clock.play(t0);
        assert_eq!(clock.advance(t0 + ms(150)), 1);
        clock.pause();
        assert_eq!(clock.fraction(), 0.0);
        // the pause itself is not time owed
        clock.toggle(t0 + Duration::from_secs(60));
        assert!(clock.playing());
        assert_eq!(clock.advance(t0 + Duration::from_secs(60) + ms(50)), 0);
        assert_eq!(clock.advance(t0 + Duration::from_secs(60) + ms(100)), 1);
        // playing again while playing does not restart the count
        clock.play(t0 + Duration::from_secs(90));
        assert_eq!(clock.advance(t0 + Duration::from_secs(60) + ms(200)), 1);
    }

    #[test]
    fn reset_goes_back_to_step_zero_and_keeps_playing() {
        let t0 = Instant::now();
        let mut clock = Clock::new(100.0);
        clock.play(t0);
        clock.advance(t0 + ms(50));
        assert_eq!(clock.steps(), 5);
        clock.reset();
        assert_eq!(clock.steps(), 0);
        assert!(clock.playing());
        assert_eq!(clock.advance(t0 + ms(70)), 2);
    }
}
