//! Motion: state changes ease over [`theme::EASE_S`] instead of jumping.
//!
//! A control that shows a state (chosen or not, hovered or not) turns
//! the state into a number and asks [`eased`] for that number's value
//! this frame. While the number is on its way the window keeps drawing;
//! once it arrives nothing more is asked for, so a still interface costs
//! nothing.
//!
//! ```no_run
//! # use gpui_kit::*;
//! # use gpui_glass::{motion, theme::pal};
//! # fn row(open: bool, window: &mut Window, cx: &mut App) -> Div {
//! // 0 while closed, 1 while open, and the values between on the way
//! let t = motion::eased("drawer", if open { 1.0 } else { 0.0 }, window, cx);
//! div()
//!     .h(px(120.0 * t))
//!     .bg(motion::mix(pal(cx).chip, pal(cx).chip_hover, t))
//! # }
//! ```
//!
//! When the system asks for less motion (`App::reduce_motion`), every
//! change lands at once.

use std::time::{Duration, Instant};

use gpui_kit::{App, ElementId, Rgba, Window};

use super::theme;

/// How long a state change takes: [`theme::EASE_S`] as a duration.
pub fn duration() -> Duration {
    Duration::from_secs_f32(theme::EASE_S)
}

/// The easing every state change uses: quick at first, settling into
/// place (a cubic ease-out). `t` and the result run 0..1.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// A gpui [`Animation`](gpui_kit::Animation) with the same duration and
/// easing, for `with_animation`.
pub fn animation() -> gpui_kit::Animation {
    gpui_kit::Animation::new(duration()).with_easing(ease)
}

/// `a` blended toward `b` by `t` (0 gives `a`, 1 gives `b`), channel by
/// channel with straight alpha.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
}

/// A number on its way to a target. It starts where it is told, and each
/// new target is reached [`duration`] later, from wherever the number was
/// when the target changed.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    from: f32,
    to: f32,
    /// When the current move began; `None` once it has arrived.
    started: Option<Instant>,
}

impl Tween {
    /// A number resting at `value`.
    pub fn at(value: f32) -> Tween {
        Tween {
            from: value,
            to: value,
            started: None,
        }
    }

    /// Where the number is heading.
    pub fn target(&self) -> f32 {
        self.to
    }

    /// Head for `target` and return the number's value at `now`, and
    /// whether it is still moving (so another frame is wanted). With
    /// `reduce` (less motion asked for) it arrives at once.
    pub fn step(&mut self, target: f32, now: Instant, reduce: bool) -> (f32, bool) {
        if reduce || !target.is_finite() {
            *self = Tween::at(target);
            return (target, false);
        }
        if target != self.to {
            self.from = self.value(now);
            self.to = target;
            self.started = Some(now);
        }
        let value = self.value(now);
        (value, self.started.is_some())
    }

    /// The value at `now`; a move that has run its time is over.
    fn value(&mut self, now: Instant) -> f32 {
        let Some(started) = self.started else {
            return self.to;
        };
        let t = now.saturating_duration_since(started).as_secs_f32() / theme::EASE_S;
        if t >= 1.0 {
            self.started = None;
            return self.to;
        }
        self.from + (self.to - self.from) * ease(t)
    }
}

/// The value this frame of a number that eases toward `target`, kept
/// under `id` (unique among its siblings, like an element id) while the
/// caller keeps drawing. The first frame starts at the target, so nothing
/// animates in when it first appears. Asks for another frame while the
/// number is moving.
pub fn eased(id: impl Into<ElementId>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let tween = window.use_keyed_state(id, cx, |_, _| Tween::at(target));
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let (value, moving) = tween.update(cx, |tween, _| tween.step(target, now, reduce));
    if moving {
        window.request_animation_frame();
    }
    value
}

/// [`eased`] for a state that is on or off: 0 when off, 1 when on.
pub fn eased_flag(id: impl Into<ElementId>, on: bool, window: &mut Window, cx: &mut App) -> f32 {
    eased(id, if on { 1.0 } else { 0.0 }, window, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(t0: Instant, fraction: f32) -> Instant {
        t0 + Duration::from_secs_f32(theme::EASE_S * fraction)
    }

    #[test]
    fn a_tween_rests_until_its_target_moves() {
        let t0 = Instant::now();
        let mut tween = Tween::at(0.25);
        assert_eq!(tween.step(0.25, t0, false), (0.25, false));
        assert_eq!(tween.step(0.25, after(t0, 5.0), false), (0.25, false));
    }

    #[test]
    fn a_new_target_is_reached_after_the_ease_time() {
        let t0 = Instant::now();
        let mut tween = Tween::at(0.0);
        // the frame the target changes still shows the old value
        assert_eq!(tween.step(1.0, t0, false), (0.0, true));
        let (mid, moving) = tween.step(1.0, after(t0, 0.5), false);
        assert!(moving);
        assert!(mid > 0.5 && mid < 1.0, "ease-out is past half way: {mid}");
        assert_eq!(tween.step(1.0, after(t0, 1.0), false), (1.0, false));
        // and it stays there
        assert_eq!(tween.step(1.0, after(t0, 3.0), false), (1.0, false));
    }

    #[test]
    fn a_change_of_mind_starts_from_where_the_number_is() {
        let t0 = Instant::now();
        let mut tween = Tween::at(0.0);
        tween.step(1.0, t0, false);
        let (mid, _) = tween.step(1.0, after(t0, 0.5), false);
        // turning back does not jump
        let (turned, moving) = tween.step(0.0, after(t0, 0.5), false);
        assert_eq!(turned, mid);
        assert!(moving);
        assert_eq!(tween.target(), 0.0);
        let (later, _) = tween.step(0.0, after(t0, 1.0), false);
        assert!(later < mid && later > 0.0, "{later}");
        assert_eq!(tween.step(0.0, after(t0, 1.5), false), (0.0, false));
    }

    #[test]
    fn less_motion_lands_at_once() {
        let t0 = Instant::now();
        let mut tween = Tween::at(0.0);
        assert_eq!(tween.step(1.0, t0, true), (1.0, false));
        // a move under way is cut short too
        tween.step(0.0, t0, false);
        assert_eq!(tween.step(0.0, after(t0, 0.1), true), (0.0, false));
    }

    #[test]
    fn easing_and_mixing_hit_their_ends() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert_eq!(ease(7.0), 1.0);
        assert!(ease(0.5) > 0.5);
        let (a, b) = (theme::white(0.0), theme::rgb8(0, 0, 0));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        let half = mix(a, b, 0.5);
        assert_eq!((half.r, half.a), (0.5, 0.5));
    }
}
