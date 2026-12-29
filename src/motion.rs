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
//! Beside a state's number there are three more ways in:
//!
//! - [`switched`] restarts from 0 each time a key changes, for content
//!   that is swapped (the body under a row of tabs).
//! - [`Reveal`] opens and closes its content by height, for rows that
//!   fold away.
//! - [`phase`] runs round and round for as long as it is drawn, for the
//!   loaders of [`crate::feedback`].
//!
//! When the system asks for less motion (`App::reduce_motion`), every
//! change lands at once and a [`phase`] stands still.

use std::cell::Cell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    canvas, div, px, AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Rgba, Styled, Window,
};

use super::theme;
mod system;
pub(crate) use system::follow_system;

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

/// An easing that starts and ends gently (a cubic ease-in-out), for a
/// move the eye follows from one place to another. `t` and the result run
/// 0..1.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// The number `t` of the way from `a` to `b` (0 gives `a`, 1 gives `b`).
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// The id of a part of the element `id`: `name` under it. For the state a
/// component keeps beside its own (`child_id(&id, "open")`).
pub fn child_id(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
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
    /// How long the current move takes, in seconds.
    seconds: f32,
}

impl Tween {
    /// A number resting at `value`.
    pub fn at(value: f32) -> Tween {
        Tween {
            from: value,
            to: value,
            started: None,
            seconds: theme::EASE_S,
        }
    }

    /// A number that starts at `from` and is on its way to `to` from
    /// `now`, over `seconds`.
    pub fn moving(from: f32, to: f32, now: Instant, seconds: f32) -> Tween {
        Tween {
            from,
            to,
            started: Some(now),
            seconds,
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
        self.step_over(target, now, reduce, theme::EASE_S)
    }

    /// [`step`](Self::step) for a move that takes `seconds` instead of
    /// [`theme::EASE_S`]. A move under way keeps the time it started with.
    pub fn step_over(
        &mut self,
        target: f32,
        now: Instant,
        reduce: bool,
        seconds: f32,
    ) -> (f32, bool) {
        if reduce || !target.is_finite() || seconds.is_nan() || seconds <= 0.0 {
            *self = Tween::at(target);
            return (target, false);
        }
        if target != self.to {
            self.from = self.value(now);
            self.to = target;
            self.started = Some(now);
            self.seconds = seconds;
        }
        let value = self.value(now);
        (value, self.started.is_some())
    }

    /// The value at `now`; a move that has run its time is over.
    fn value(&mut self, now: Instant) -> f32 {
        let Some(started) = self.started else {
            return self.to;
        };
        let t = now.saturating_duration_since(started).as_secs_f32() / self.seconds;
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
    eased_over(id, target, theme::EASE_S, window, cx)
}

/// [`eased`] for a change that takes `seconds`: a panel that folds wants
/// longer than a fill that fades.
pub fn eased_over(
    id: impl Into<ElementId>,
    target: f32,
    seconds: f32,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let tween = window.use_keyed_state(id, cx, |_, _| Tween::at(target));
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let (value, moving) =
        tween.update(cx, |tween, _| tween.step_over(target, now, reduce, seconds));
    if moving {
        window.request_animation_frame();
    }
    value
}

/// [`eased`] for a state that is on or off: 0 when off, 1 when on.
pub fn eased_flag(id: impl Into<ElementId>, on: bool, window: &mut Window, cx: &mut App) -> f32 {
    eased(id, if on { 1.0 } else { 0.0 }, window, cx)
}

/// How long content that was swapped takes to come in: a little longer
/// than a state change, so the eye sees it arrive.
pub const SWITCH_S: f32 = 0.2;

/// How long a panel or a group of rows takes to fold or unfold.
pub const FOLD_S: f32 = 0.22;

/// What [`switched`] keeps: the key drawn last and the way in.
struct Switch {
    key: u64,
    tween: Tween,
}

fn hash_of(key: impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// 1 while `key` stays the same; each time it changes, 0 and then the way
/// back to 1 over [`SWITCH_S`]. For content that is swapped, such as the
/// body under a row of tabs: draw it at this opacity, or this far from its
/// place. The first frame is 1, so nothing animates in when it first
/// appears.
///
/// ```no_run
/// # use gpui_kit::*;
/// # use gpui_glass::motion;
/// # fn body(tab: usize, window: &mut Window, cx: &mut App) -> Div {
/// let t = motion::switched("body", tab, window, cx);
/// div().opacity(t).child(format!("tab {tab}"))
/// # }
/// ```
pub fn switched(
    id: impl Into<ElementId>,
    key: impl Hash,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let key = hash_of(key);
    let state = window.use_keyed_state(id, cx, |_, _| Switch {
        key,
        tween: Tween::at(1.0),
    });
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let (value, moving) = state.update(cx, |state, _| {
        if state.key != key {
            state.key = key;
            state.tween = Tween::moving(0.0, 1.0, now, SWITCH_S);
        }
        state.tween.step_over(1.0, now, reduce, SWITCH_S)
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

/// Where a cycle of `period` is at `elapsed`, 0..1. A period of no length
/// stays at 0.
pub fn phase_at(elapsed: Duration, period: Duration) -> f32 {
    let period = period.as_secs_f64();
    if period <= 0.0 {
        return 0.0;
    }
    (elapsed.as_secs_f64() / period).fract() as f32
}

/// A number that runs from 0 to 1 every `period` and starts over, for as
/// long as the caller keeps drawing: what turns a spinner. The cycle
/// starts when `id` is first drawn. It asks for a frame every frame, so
/// draw it only while there is something to wait for. With less motion
/// asked for it stays at 0 and asks for nothing.
pub fn phase(id: impl Into<ElementId>, period: Duration, window: &mut Window, cx: &mut App) -> f32 {
    let now = cx.background_executor().now();
    let started = *window.use_keyed_state(id, cx, |_, _| now).read(cx);
    if cx.reduce_motion() {
        return 0.0;
    }
    window.request_animation_frame();
    phase_at(now.saturating_duration_since(started), period)
}

/// Content that opens and closes by height: while `open` it takes its own
/// height, and a change slides it open or shut over [`FOLD_S`] and fades
/// it with the move. Closed, it draws nothing. What follows it in a
/// column moves with it.
///
/// ```no_run
/// # use gpui_kit::*;
/// # use gpui_glass::motion::Reveal;
/// # fn rows(open: bool) -> impl IntoElement {
/// div()
///     .flex()
///     .flex_col()
///     .child("Advanced")
///     .child(Reveal::new("advanced", open).child("the rows that fold away"))
/// # }
/// ```
#[derive(IntoElement)]
pub struct Reveal {
    id: ElementId,
    open: bool,
    children: Vec<AnyElement>,
}

impl Reveal {
    /// Content under `id` (unique among its siblings) that shows while
    /// `open`.
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Reveal {
            id: id.into(),
            open,
            children: Vec::new(),
        }
    }
}

impl ParentElement for Reveal {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Reveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = eased_over(
            child_id(&self.id, "open"),
            if self.open { 1.0 } else { 0.0 },
            FOLD_S,
            window,
            cx,
        );
        let frame = div().id(self.id.clone()).w_full();
        if !self.open && t <= 0.0 {
            return frame;
        }
        // the content's own height, measured each frame it is drawn
        let measured = window
            .use_keyed_state(child_id(&self.id, "height"), cx, |_, _| {
                Rc::new(Cell::new(0.0f32))
            })
            .read(cx)
            .clone();
        let height = measured.get();
        let content = div()
            .relative()
            .flex_none()
            .w_full()
            .children(self.children)
            .child(
                canvas(
                    move |bounds, _, _| measured.set(f32::from(bounds.size.height)),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        if t >= 1.0 {
            return frame.child(content);
        }
        // on the way: a window of the eased height over the content, which
        // keeps its own height behind it
        frame
            .flex()
            .flex_col()
            .overflow_hidden()
            .h(px(height * t))
            .opacity(t)
            .child(content)
    }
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
    fn a_move_takes_the_time_it_was_given() {
        let t0 = Instant::now();
        let mut tween = Tween::at(0.0);
        tween.step_over(1.0, t0, false, 1.0);
        // well past the usual ease time, and still on its way
        let (mid, moving) = tween.step_over(1.0, t0 + Duration::from_millis(500), false, 1.0);
        assert!(moving && mid > 0.5 && mid < 1.0, "{mid}");
        assert_eq!(
            tween.step_over(1.0, t0 + Duration::from_secs(1), false, 1.0),
            (1.0, false)
        );
        // no time at all, or none that is a number, lands at once
        assert_eq!(tween.step_over(0.0, t0, false, 0.0), (0.0, false));
        assert_eq!(tween.step_over(1.0, t0, false, f32::NAN), (1.0, false));
    }

    #[test]
    fn a_tween_made_moving_runs_from_its_start() {
        let t0 = Instant::now();
        let mut tween = Tween::moving(0.0, 1.0, t0, SWITCH_S);
        assert_eq!(tween.step_over(1.0, t0, false, SWITCH_S), (0.0, true));
        let end = t0 + Duration::from_secs_f32(SWITCH_S);
        assert_eq!(tween.step_over(1.0, end, false, SWITCH_S), (1.0, false));
    }

    #[test]
    fn a_phase_runs_round_its_period() {
        let period = Duration::from_millis(1000);
        assert_eq!(phase_at(Duration::ZERO, period), 0.0);
        assert!((phase_at(Duration::from_millis(250), period) - 0.25).abs() < 1e-6);
        assert!((phase_at(Duration::from_millis(2750), period) - 0.75).abs() < 1e-6);
        assert_eq!(phase_at(Duration::from_millis(400), Duration::ZERO), 0.0);
    }

    #[test]
    fn the_gentle_easing_is_even_about_its_middle() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!(ease_in_out(0.25) < 0.25 && ease_in_out(0.75) > 0.75);
        assert_eq!(lerp(2.0, 6.0, 0.25), 3.0);
        assert_eq!(lerp(2.0, 6.0, 9.0), 6.0);
        assert_ne!(hash_of("a"), hash_of("b"));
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
