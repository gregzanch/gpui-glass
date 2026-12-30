//! Scrubbing a number with the pointer: [`Scrub`], its pace, and the readout that scrubs and opens for typing.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Sizable;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{
    at_rest, editing_box, set_nudge, tab_stop, trim_number, ChangeHandler, CommitHandler, EditText,
    Formula, Nudge, SliderSpec, ValueEditor,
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

/// How a scrub moves, from the keys held: Shift is fine (a tenth),
/// Cmd/Ctrl coarse (ten times), and Option/Alt goes at the normal pace
/// from one mark of a grid to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrubPace {
    Fine,
    Normal,
    Coarse,
    /// On a grid: the field's snap or step, or round numbers.
    Snap,
}

impl ScrubPace {
    /// The pace for the modifier keys held.
    pub fn from_modifiers(m: &Modifiers) -> Self {
        if m.shift {
            ScrubPace::Fine
        } else if m.control || m.platform {
            ScrubPace::Coarse
        } else if m.alt {
            ScrubPace::Snap
        } else {
            ScrubPace::Normal
        }
    }

    /// Travel multiplier.
    pub fn factor(self) -> f64 {
        match self {
            ScrubPace::Fine => 0.1,
            ScrubPace::Normal | ScrubPace::Snap => 1.0,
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
    /// Results are rounded to what a point of travel is worth.
    tidy: bool,
}

/// The numbers 1, 2 and 5 times a power of ten around `v` (above 0), in
/// order: the marks of a log scale.
fn log_marks(v: f64) -> impl DoubleEndedIterator<Item = f64> {
    let decade = v.log10().floor() as i32;
    (decade - 1..=decade + 1).flat_map(|d| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(d)))
}

/// The first of 1, 2 and 5 times a power of ten that is not under `v`.
fn round_up(v: f64) -> f64 {
    log_marks(v).find(|m| *m >= v * (1.0 - 1e-9)).unwrap_or(v)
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
            tidy: false,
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

    /// Round results to what one point of travel is worth (a tenth of it
    /// at the fine pace), so that a dragged number stays short.
    pub(crate) fn tidied(mut self) -> Self {
        self.tidy = true;
        self
    }

    /// The spacing of the marks that [`ScrubPace::Snap`] stops at on a
    /// linear scale: the coarse snap, else the step, else a round number
    /// about ten points of travel wide.
    fn grid(&self) -> f64 {
        self.coarse_snap
            .or(self.step)
            .unwrap_or_else(|| round_up(self.rate * 10.0))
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
        } else if pace == ScrubPace::Snap {
            v = if self.logarithmic && self.coarse_snap.or(self.step).is_none() {
                // the mark that is nearest on the scale, which is the
                // smallest ratio
                log_marks(v)
                    .min_by(|a, b| (a / v).ln().abs().total_cmp(&(b / v).ln().abs()))
                    .unwrap_or(v)
            } else {
                round(v, self.grid())
            };
        } else if self.tidy {
            v = round(v, self.rate * pace.factor().min(1.0));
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
            _ if pace == ScrubPace::Snap => {
                if self.logarithmic && self.coarse_snap.or(self.step).is_none() && value > 0.0 {
                    let past = |m: &f64| (m / value - 1.0) * dir > 1e-9;
                    let mut marks = log_marks(value);
                    if dir > 0.0 {
                        marks.find(past)
                    } else {
                        marks.rfind(past)
                    }
                    .unwrap_or(value)
                } else {
                    along(self.grid(), 1.0)
                }
            }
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
    /// The press, and the scrub as it was when it began: one whose speed
    /// follows the value must not change speed under the pointer.
    press: Option<(ScrubPress, Scrub)>,
    /// The last value this press has reported, if it has changed any.
    changed: Option<f64>,
}

pub(super) type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a scrub layer drives.
pub(super) struct ScrubTarget {
    pub(super) value: f64,
    pub(super) scrub: Scrub,
    pub(super) on_scrub: Option<ChangeHandler<f64>>,
    /// The last value of a drag, once it is over. In a [`value_readout`]
    /// each arrow press is one too.
    pub(super) on_scrub_end: Option<ChangeHandler<f64>>,
    /// A press released without a drag.
    pub(super) on_click: Option<ClickHandler>,
    /// How the field writes a value for typing, for a readout's nudge.
    pub(super) text: Option<EditText>,
    /// The number cannot be dragged: an expression gives it. A click
    /// still opens it.
    pub(super) locked: bool,
    /// It takes a double click to open.
    pub(super) double: bool,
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
            let ScrubTarget {
                value,
                scrub,
                on_scrub,
                on_scrub_end,
                on_click,
                locked,
                double,
                ..
            } = target;
            window.set_cursor_style(
                match (locked, double) {
                    (false, _) => CursorStyle::ResizeLeftRight,
                    (true, false) => CursorStyle::PointingHand,
                    (true, true) => CursorStyle::IBeam,
                },
                &hitbox,
            );
            // the press is over: say so if it changed anything
            let finish = {
                let state = state.clone();
                move |window: &mut Window, cx: &mut App| {
                    let last = state.update(cx, |s, _| s.changed.take());
                    if let (Some(v), Some(f)) = (last, &on_scrub_end) {
                        f(v, window, cx);
                    }
                }
            };
            {
                let state = state.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let x = f64::from(f32::from(e.position.x));
                        state.update(cx, |s, _| {
                            s.changed = None;
                            s.press =
                                Some((ScrubPress::new(value, x, PointerLock::capture()), scrub))
                        });
                        cx.stop_propagation();
                    }
                });
            }
            {
                let (state, finish) = (state.clone(), finish.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || state.read(cx).press.is_none() {
                        return;
                    }
                    if !e.dragging() {
                        // the button came up where we did not see it
                        state.update(cx, |s, _| s.press = None);
                        finish(window, cx);
                        window.refresh();
                        return;
                    }
                    if locked {
                        return;
                    }
                    let x = f64::from(f32::from(e.position.x));
                    let pace = ScrubPace::from_modifiers(&e.modifiers);
                    let next = state.update(cx, |s, _| {
                        s.press
                            .as_mut()
                            .and_then(|(press, scrub)| press.advance(x, pace, scrub))
                    });
                    if let (Some(v), Some(f)) = (next, &on_scrub) {
                        state.update(cx, |s, _| s.changed = Some(v));
                        f(v, window, cx);
                    }
                });
            }
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // dropping the press shows the cursor where it began
                let Some((press, _)) = state.update(cx, |s, _| s.press.take()) else {
                    return;
                };
                finish(window, cx);
                let opens = !press.moved && (!double || e.click_count >= 2);
                if let Some(f) = on_click.as_ref().filter(|_| opens) {
                    f(window, cx);
                }
                window.refresh();
            });
        },
    )
    .absolute()
    .inset_0()
}

/// What a [`value_readout`] shows, opens for typing and does with it.
pub(super) struct Readout {
    pub(super) id: ElementId,
    pub(super) shown: String,
    pub(super) edit_text: String,
    pub(super) commit: CommitHandler,
}

/// The right-hand value of a slider row: shows the formatted value (marked
/// `=` when it holds a kept expression); drag it sideways to scrub, click
/// to turn it into a text box.
pub(super) fn value_readout(
    readout: Readout,
    scrub: ScrubTarget,
    formula: &Formula,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Readout {
        id,
        shown,
        edit_text,
        commit,
    } = readout;
    let editor = window.use_keyed_state(id.clone(), cx, ValueEditor::new);
    editor.update(cx, |e, _| {
        e.on_commit = Some(commit);
        e.completer.clone_from(&formula.completer);
    });
    // an arrow press moves a hundredth of what a full scrub covers
    let nudge = Nudge {
        value: scrub.value,
        scrub: scrub.scrub,
        points: SCRUB_SPAN_PT / 100.0,
        text: scrub.text.clone().unwrap_or_else(|| Rc::new(trim_number)),
        on_change: match (scrub.on_scrub.clone(), scrub.on_scrub_end.clone()) {
            // a press of the key is a change begun and finished
            (Some(change), Some(end)) => Some(Rc::new(move |v, window, cx| {
                change(v, window, cx);
                end(v, window, cx);
            })),
            (change, _) => change,
        },
    };
    set_nudge(&editor, (!scrub.locked).then_some(nudge), window, cx);
    let (editing, error, input) = {
        let e = editor.read(cx);
        (e.editing, e.error.clone(), e.input.clone())
    };
    let p = pal(cx);
    if editing {
        // room to read an expression
        let long = input.read(cx).value().trim_start().starts_with('=');
        let width = if long { 180.0 } else { 110.0 };
        return editing_box(
            editor,
            Input::new(&input).small().font_family(theme::FONT_MONO),
            cx,
        )
        .w(theme::scaled(width, cx))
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
    let error = error.or_else(|| formula.error.clone());
    let tip = error.clone().map(SharedString::from).or(formula.tip());
    div()
        .id(id)
        .relative()
        .when_some(tip, |d, tip| {
            d.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        })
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
