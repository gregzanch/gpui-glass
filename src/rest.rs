//! Resting: the window stops redrawing every frame once its scene is
//! paused and nothing has happened for a moment.
//!
//! An app whose scene animates draws every frame. A paused scene nobody
//! is touching is a still picture, and drawing it at
//! the display's rate keeps the GPU and a CPU core busy for nothing. While
//! resting the root view asks for a frame only every [`IDLE_FRAME`], which
//! keeps the per-frame chores going (the undo history, saved settings, a
//! status message timing out), and anything that happens (a pointer press,
//! a key, any change to the model) draws at once and brings the full
//! rate back for [`SETTLE`].
//!
//! An app can let an environment variable turn resting off
//! ([`Rest::from_env`]).

use std::time::{Duration, Instant};

/// How long after the last activity the window keeps drawing every frame:
/// long enough for a camera move, a blur or a readback to finish.
pub const SETTLE: Duration = Duration::from_millis(1500);

/// The pause between frames while resting.
pub const IDLE_FRAME: Duration = Duration::from_millis(250);

/// When the window last had a reason to draw, and whether it may rest.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    enabled: bool,
    last_active: Instant,
    /// A resting frame's timer is running, so no second one is started.
    pub timer_pending: bool,
    /// That timer asked for the frame being drawn. A frame drawn while
    /// resting that it did not ask for was asked for by something else
    /// (a hover, a scroll, a tooltip), which is activity.
    pub timer_fired: bool,
    /// The last frame was a resting one, so the time since is not a frame
    /// time.
    pub was_idle: bool,
}

impl Rest {
    /// Resting on, unless the environment variable `off_var` is set to
    /// something other than 0.
    pub fn from_env(off_var: &str) -> Rest {
        let off = std::env::var(off_var).is_ok_and(|v| !v.is_empty() && v != "0");
        Rest::new(!off, Instant::now())
    }

    /// Whether the window rests at all, from `enabled`; `now` counts as
    /// the last activity.
    pub fn new(enabled: bool, now: Instant) -> Rest {
        Rest {
            enabled,
            last_active: now,
            timer_pending: false,
            timer_fired: false,
            was_idle: false,
        }
    }

    /// Something happened at `now`.
    pub fn touch(&mut self, now: Instant) {
        self.last_active = now;
    }

    /// A frame is being drawn at `now`. While resting, only the resting
    /// timer asks for frames, so one that it did not ask for means
    /// something else changed: that counts as activity.
    pub fn frame(&mut self, now: Instant) {
        let by_timer = std::mem::take(&mut self.timer_fired);
        if self.was_idle && !by_timer {
            self.touch(now);
        }
    }

    /// Whether the frame at `now` is a resting one: nothing is `busy`
    /// (running, animating, mid-gesture) and nothing has happened for
    /// [`SETTLE`].
    pub fn idle(&self, busy: bool, now: Instant) -> bool {
        self.enabled && !busy && now.saturating_duration_since(self.last_active) >= SETTLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_rests_only_when_nothing_is_busy_and_nothing_happened_lately() {
        let t0 = Instant::now();
        let mut rest = Rest::new(true, t0);
        assert!(!rest.idle(false, t0), "just started");
        assert!(!rest.idle(false, t0 + SETTLE / 2));
        assert!(rest.idle(false, t0 + SETTLE));
        // a running simulation or an animation never rests
        assert!(!rest.idle(true, t0 + SETTLE * 10));
        // activity brings the full rate back for a while
        rest.touch(t0 + SETTLE * 3);
        assert!(!rest.idle(false, t0 + SETTLE * 3 + SETTLE / 2));
        assert!(rest.idle(false, t0 + SETTLE * 4));
        // a clock that reads earlier than the last activity is not idle
        assert!(!rest.idle(false, t0));
    }

    #[test]
    fn a_frame_the_resting_timer_did_not_ask_for_is_activity() {
        let t0 = Instant::now();
        let mut rest = Rest::new(true, t0);
        let t1 = t0 + SETTLE * 2;
        assert!(rest.idle(false, t1));
        rest.was_idle = true;
        // the timer's own frame keeps resting
        rest.timer_fired = true;
        rest.frame(t1);
        assert!(rest.idle(false, t1));
        assert!(!rest.timer_fired, "used up");
        // a frame from anywhere else wakes the window
        rest.frame(t1);
        assert!(!rest.idle(false, t1));
        assert!(rest.idle(false, t1 + SETTLE));
    }

    #[test]
    fn resting_can_be_turned_off() {
        let t0 = Instant::now();
        let rest = Rest::new(false, t0);
        assert!(!rest.idle(false, t0 + SETTLE * 100));
    }
}
