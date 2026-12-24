//! Scrubbing a number with the pointer: [`Scrub`], its pace, and the readout that scrubs and opens for typing.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::Sizable;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{
    at_rest, editing_box, set_nudge, tab_stop, trim_number, ChangeHandler, CommitHandler, EditText,
    Nudge, SliderSpec, ValueEditor,
};
use crate::focus;
use crate::pointer::PointerLock;
use crate::theme::{self, pal, pt};

/// Points of pointer travel that sweep a slider's whole range at the
/// normal pace.
pub const SCRUB_SPAN_PT: f64 = 300.0;
/// Points a press must travel before it is a drag rather than a click.
const DRAG_THRESHOLD_PT: f64 = 3.0;
/// How far the hidden cursor may wander before it is put back.
const RECENTER_PT: f64 = 120.0;

/// How fast a scrub moves, from the keys held: Shift is fine (a tenth),
/// Cmd/Ctrl coarse (ten times).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrubPace {
    Fine,
    Normal,
    Coarse,
}

impl ScrubPace {
    /// The pace for the modifier keys held.
    pub fn from_modifiers(m: &Modifiers) -> Self {
        if m.shift {
            ScrubPace::Fine
        } else if m.control || m.platform {
            ScrubPace::Coarse
        } else {
            ScrubPace::Normal
        }
    }

    /// Travel multiplier.
    pub fn factor(self) -> f64 {
        match self {
            ScrubPace::Fine => 0.1,
            ScrubPace::Normal => 1.0,
            ScrubPace::Coarse => 10.0,
        }
    }
}

/// How a dragged number follows the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scrub {
    /// Value per point, or on a log scale the change of ln(value) per point.
    rate: f64,
    logarithmic: bool,
    min: f64,
    max: f64,
    /// Results are rounded to multiples of this.
    step: Option<f64>,
    /// A coarse scrub also rounds to multiples of this.
    coarse_snap: Option<f64>,
}

impl Scrub {
    /// `per_point` value units per point of travel, kept within `min..max`.
    pub fn linear(per_point: f64, min: f64, max: f64) -> Self {
        Scrub {
            rate: if per_point.is_finite() && per_point > 0.0 {
                per_point
            } else {
                1.0
            },
            logarithmic: false,
            min,
            max,
            step: None,
            coarse_snap: None,
        }
    }

    /// A slider's range swept in [`SCRUB_SPAN_PT`] points, evenly in
    /// decades on a log slider; rounded to its step.
    pub fn for_slider(spec: &SliderSpec) -> Self {
        let log = spec.logarithmic && spec.min > 0.0 && spec.max > spec.min;
        let span = if log {
            spec.max.ln() - spec.min.ln()
        } else {
            (spec.max - spec.min).abs()
        };
        Scrub {
            logarithmic: log,
            ..Scrub::linear(span / SCRUB_SPAN_PT, spec.min, spec.max)
        }
        .with_step(spec.step)
    }

    /// Round results to multiples of `step`.
    pub fn with_step(mut self, step: Option<f64>) -> Self {
        self.step = step.filter(|s| *s > 0.0);
        self
    }

    /// Round coarse results to multiples of `snap` (45 degrees, say).
    pub fn with_coarse_snap(mut self, snap: Option<f64>) -> Self {
        self.coarse_snap = snap.filter(|s| *s > 0.0);
        self
    }

    /// The value after `travel` points (already weighted by pace) from
    /// `start`. It stays within the bounds, or within `start` when a typed
    /// value already lies past one, so a scrub never jumps.
    pub fn value_at(&self, start: f64, travel: f64, pace: ScrubPace) -> f64 {
        let mut v = if self.logarithmic {
            start.max(self.min) * (travel * self.rate).exp()
        } else {
            start + travel * self.rate
        };
        let round = |v: f64, s: f64| (v / s).round() * s;
        if let Some(snap) = self.coarse_snap.filter(|_| pace == ScrubPace::Coarse) {
            v = round(v, snap);
        }
        if let Some(step) = self.step {
            v = round(v, step);
        }
        v.clamp(self.min.min(start), self.max.max(start))
    }

    /// The value one press of an arrow key from `value`, up (`dir` 1) or
    /// down (-1): what `points` of drag would do, a tenth of that fine and
    /// ten times coarse. A stepped value moves one step (ten coarse), and a
    /// coarse press moves to the next multiple of the coarse snap if there
    /// is one, so a press always lands somewhere new until a bound stops it.
    pub fn nudged(&self, value: f64, dir: f64, pace: ScrubPace, points: f64) -> f64 {
        let coarse = pace == ScrubPace::Coarse;
        // `n` multiples of `grid` on from `value`; off the grid, the nearest
        // multiple that way is the first
        let along = |grid: f64, n: f64| {
            let on = (value / grid).round() * grid;
            let first = if (on - value) * dir > grid * 1e-9 {
                on
            } else {
                on + dir * grid
            };
            first + dir * (n - 1.0) * grid
        };
        let next = match (self.coarse_snap.filter(|_| coarse), self.step) {
            (Some(snap), _) => along(snap, 1.0),
            (None, Some(step)) => along(step, if coarse { 10.0 } else { 1.0 }),
            (None, None) => return self.value_at(value, dir * points * pace.factor(), pace),
        };
        next.clamp(self.min.min(value), self.max.max(value))
    }
}

/// One press on a scrubbable number, from mouse down to mouse up.
pub(super) struct ScrubPress {
    start: f64,
    press_x: f64,
    last_x: f64,
    /// Pace-weighted travel since the drag began.
    travel: f64,
    /// Raw travel before the drag threshold was crossed.
    raw: f64,
    pub(super) moved: bool,
    /// After the cursor is put back, gpui may still replay the event from
    /// before; an event at exactly this position is that replay.
    replay_x: Option<f64>,
    lock: PointerLock,
}

impl ScrubPress {
    pub(super) fn new(start: f64, x: f64, lock: PointerLock) -> Self {
        ScrubPress {
            start,
            press_x: x,
            last_x: x,
            travel: 0.0,
            raw: 0.0,
            moved: false,
            replay_x: None,
            lock,
        }
    }

    /// Follow the pointer to `x`. Once past the drag threshold, hides the
    /// cursor and returns the scrubbed value.
    pub(super) fn advance(&mut self, x: f64, pace: ScrubPace, scrub: &Scrub) -> Option<f64> {
        if self.replay_x == Some(x) {
            return None;
        }
        self.replay_x = None;
        let mut dx = x - self.last_x;
        self.last_x = x;
        if !self.moved {
            self.raw += dx;
            if self.raw.abs() < DRAG_THRESHOLD_PT {
                return None;
            }
            self.moved = true;
            self.lock.hide();
            dx = self.raw;
        }
        self.travel += dx * pace.factor();
        if (x - self.press_x).abs() > RECENTER_PT && self.lock.recenter() {
            self.replay_x = Some(x);
            self.last_x = self.press_x;
        }
        Some(scrub.value_at(self.start, self.travel, pace))
    }
}

/// A press on a scrubbable number, kept per number across frames.
#[derive(Default)]
struct ScrubState {
    press: Option<ScrubPress>,
}

pub(super) type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a scrub layer drives.
pub(super) struct ScrubTarget {
    pub(super) value: f64,
    pub(super) scrub: Scrub,
    pub(super) on_scrub: Option<ChangeHandler<f64>>,
    /// A press released without a drag.
    pub(super) on_click: Option<ClickHandler>,
    /// How the field writes a value for typing, for a readout's nudge.
    pub(super) text: Option<EditText>,
}

/// An invisible layer over a number: a horizontal resize cursor on hover,
/// a sideways drag scrubs the value with the cursor hidden (it reappears
/// where the drag began), and a click without a drag calls `on_click`.
pub(super) fn scrub_layer(
    id: ElementId,
    target: ScrubTarget,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state(id, cx, |_, _| ScrubState::default());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.set_cursor_style(CursorStyle::ResizeLeftRight, &hitbox);
            let ScrubTarget {
                value,
                scrub,
                on_scrub,
                on_click,
                ..
            } = target;
            {
                let state = state.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let x = f64::from(f32::from(e.position.x));
                        state.update(cx, |s, _| {
                            s.press = Some(ScrubPress::new(value, x, PointerLock::capture()))
                        });
                        cx.stop_propagation();
                    }
                });
            }
            {
                let state = state.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || state.read(cx).press.is_none() {
                        return;
                    }
                    if !e.dragging() {
                        // the button came up where we did not see it
                        state.update(cx, |s, _| s.press = None);
                        window.refresh();
                        return;
                    }
                    let x = f64::from(f32::from(e.position.x));
                    let pace = ScrubPace::from_modifiers(&e.modifiers);
                    let next = state.update(cx, |s, _| {
                        s.press.as_mut().and_then(|p| p.advance(x, pace, &scrub))
                    });
                    if let (Some(v), Some(f)) = (next, &on_scrub) {
                        f(v, window, cx);
                    }
                });
            }
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // dropping the press shows the cursor where it began
                let Some(press) = state.update(cx, |s, _| s.press.take()) else {
                    return;
                };
                if let Some(f) = on_click.as_ref().filter(|_| !press.moved) {
                    f(window, cx);
                }
                window.refresh();
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The right-hand value of a slider row: shows the formatted value (marked
/// `=` when it holds a kept expression); drag it sideways to scrub, click
/// to turn it into a text box.
pub(super) fn value_readout(
    id: ElementId,
    shown: String,
    edit_text: String,
    commit: CommitHandler,
    scrub: ScrubTarget,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let editor = window.use_keyed_state(id.clone(), cx, ValueEditor::new);
    editor.update(cx, |e, _| e.on_commit = Some(commit));
    // an arrow press moves a hundredth of what a full scrub covers
    let nudge = Nudge {
        value: scrub.value,
        scrub: scrub.scrub,
        points: SCRUB_SPAN_PT / 100.0,
        text: scrub.text.clone().unwrap_or_else(|| Rc::new(trim_number)),
        on_change: scrub.on_scrub.clone(),
    };
    set_nudge(&editor, nudge, window, cx);
    let (editing, error, input) = {
        let e = editor.read(cx);
        (e.editing, e.error.clone(), e.input.clone())
    };
    let p = pal(cx);
    if editing {
        return editing_box(
            editor,
            Input::new(&input).small().font_family(theme::FONT_MONO),
        )
        .w(theme::scaled(110.0, cx))
        .into_any_element();
    }
    let stop = tab_stop(&editor, &edit_text, window, cx);
    let resting = at_rest(&editor, window, cx);
    let open: ClickHandler = Rc::new(move |window, cx| {
        let text = edit_text.clone();
        editor.update(cx, |ed, cx| ed.begin(text, window, cx));
    });
    let layer = scrub_layer(
        ElementId::NamedChild(std::sync::Arc::new(id.clone()), "scrub".into()),
        ScrubTarget {
            on_click: Some(open),
            ..scrub
        },
        window,
        cx,
    );
    div()
        .id(id)
        .relative()
        .font_family(theme::FONT_MONO)
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(if error.is_some() { p.danger } else { p.ink })
        // the keyboard rests on this value
        .when(resting, |d| d.text_color(focus::ring_color(cx)))
        .children(stop)
        .child(shown)
        .child(layer)
        .into_any_element()
}
