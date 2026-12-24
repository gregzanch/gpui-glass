//! The shared rows panels are built from:
//!
//! - [`eyebrow`], [`caption`], [`note`], [`warn_note`], [`hairline`]: text and rules
//! - [`SliderRow`]: label, value readout (click to type a value or a kept
//!   `=expression`), and a 2 px rail with an accent fill and a white handle;
//!   linear or log, with optional step and strict typed limits
//! - [`switch_row`]: label and a switch
//! - [`Segmented`]: a segmented control over a few values
//! - [`NumberField`]: a value with units, typed like the slider readout
//! - [`icon_button`]: a round icon button, chip or selected look
//! - [`help_label`], [`help_caption`], [`help_choice_row`], `SliderRow::help`,
//!   `Segmented::help`: the same rows with a help tooltip on the name
//!
//! From the keyboard: Tab opens each value for typing, Up and Down nudge
//! it (Shift fine, Cmd/Ctrl coarse), and after Enter or Escape the
//! keyboard stays on the closed value; Tab stops at a
//! [`Segmented`], whose arrow keys move the choice, and at every button,
//! which Enter and Space press ([`Pressable`]). `disabled(true)` switches a
//! [`SliderRow`], a [`NumberField`], a [`Segmented`] or a button off.
//!
//! Every widget is stateless toward the model: it shows the value it is
//! given and reports changes through a callback, which updates the app's model.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IconName, Sizable, Size};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::debug::{Mark, Marked};
pub use super::focus::Pressable;
use super::focus::{self, DISABLED_OPACITY, RING_W};
use super::help::{Help, HelpExt};
use super::motion::{self, Tween};
use super::pointer::PointerLock;
use super::theme::{self, accent, fade, pal, pt};
use super::units::Unit;

/// Uppercase 11 px muted caption above a section or title.
pub fn eyebrow(text: impl Into<SharedString>, cx: &App) -> Div {
    let text: SharedString = text.into();
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(pal(cx).muted)
        .child(SharedString::from(text.to_uppercase()))
}

/// An 11 px muted label.
pub fn caption(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .text_color(pal(cx).muted)
        .child(text.into())
}

/// An 11 px muted line of analysis text.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    caption(text, cx)
}

/// A warning line, in the warning color.
pub fn warn_note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .text_color(pal(cx).warn)
        .child(text.into())
}

/// A 1 px separator.
pub fn hairline(cx: &App) -> Div {
    div().h(px(1.0)).w_full().bg(pal(cx).hairline)
}

/// A 13 px row label, for a control laid out by hand.
pub fn field_label(text: impl Into<SharedString>, cx: &App) -> Div {
    row_label(text.into(), cx)
}

/// A 13 px row label.
fn row_label(text: SharedString, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(pal(cx).ink_2)
        .truncate()
        .child(text)
}

/// A 13 px row label that shows `help` when the pointer rests on it.
pub fn help_label(id: impl Into<ElementId>, help: Help, cx: &App) -> Stateful<Div> {
    row_label(help.label.into(), cx)
        .id(id)
        .hover(|s| s.text_color(pal(cx).ink))
        .help(help)
}

/// An 11 px caption that shows `help` when the pointer rests on it.
pub fn help_caption(id: impl Into<ElementId>, help: Help, cx: &App) -> Stateful<Div> {
    // a caption fills its row; the box keeps the hover target to the words
    div().flex().id(id).child(
        caption(help.label, cx)
            .id("words")
            .hover(|s| s.text_color(pal(cx).ink_2))
            .help(help),
    )
}

/// How a slider maps its value and formats it.
#[derive(Clone)]
pub struct SliderSpec {
    pub min: f64,
    pub max: f64,
    pub logarithmic: bool,
    /// Snap to this increment (1.0 for integers) along the rail. A typed
    /// value is snapped too only when the slider is [`strict`](Self::strict).
    pub step: Option<f64>,
    /// Formats the value for the readout.
    pub format: Rc<dyn Fn(f64) -> String>,
    /// Bounds a typed value is clamped to. The rail's own range is only
    /// what a drag covers: by default a typed value may go past it either
    /// way, and these are the limits of what the setting can actually hold.
    /// `None` (the default) leaves typed values free.
    pub limits: Option<(f64, f64)>,
    /// Typed values are held to the rail: its range and its step. Off by
    /// default, so any value can be typed (-3.5 on a 0..10 rail, or 1.75
    /// on one stepped by 0.5).
    pub restricted: bool,
    /// What a double click on the rail resets the value to.
    pub default: Option<f64>,
    /// The unit the value is in, if it has one: typed text is read with
    /// it, so "12 cm" on a millimeter rail is 120 and an unknown unit is
    /// refused. Without one a typed unit is ignored, as [`parse_number`]
    /// does.
    pub unit: Option<Unit>,
}

impl SliderSpec {
    pub fn new(min: f64, max: f64, format: impl Fn(f64) -> String + 'static) -> Self {
        SliderSpec {
            min,
            max,
            logarithmic: false,
            step: None,
            format: Rc::new(format),
            limits: None,
            restricted: false,
            default: None,
            unit: None,
        }
    }

    /// A slider over a value in `unit`: the readout is written by the
    /// unit and typed text is read by it. `min` and `max` are in the
    /// model's unit, like the value.
    pub fn with_unit(min: f64, max: f64, unit: Unit) -> Self {
        SliderSpec::new(min, max, |v| v.to_string()).unit(unit)
    }

    /// Write and read the value with `unit` (this replaces the format).
    pub fn unit(mut self, unit: Unit) -> Self {
        self.format = Rc::new(move |v| unit.format(v));
        self.unit = Some(unit);
        self
    }

    /// The text a value opens for typing with: the number, and its unit
    /// if the slider has one.
    pub fn edit_text(&self, v: f64) -> String {
        match &self.unit {
            Some(unit) => unit.edit_text(v),
            None => trim_number(v),
        }
    }

    /// The value a double click on the rail resets to, in the slider's
    /// own (shown) unit.
    pub fn with_default(mut self, value: f64) -> Self {
        self.default = Some(value).filter(|v| v.is_finite());
        self
    }

    /// A log scale (only when `min` is positive).
    pub fn log(mut self) -> Self {
        self.logarithmic = self.min > 0.0;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// The flag that holds typed values to the rail: clamped to its range
    /// and snapped to its step. For settings that cannot go past it (a
    /// fraction, a layer of the box, a count).
    pub fn strict(mut self) -> Self {
        let (min, max) = (self.min, self.max);
        self.restricted = true;
        self.limits(min, max)
    }

    /// Let typed values go past the rail, but no further than `lo..hi` (in
    /// either order; an infinite end is open). For settings whose rail
    /// covers the usual range but which can hold more.
    pub fn limits(mut self, lo: f64, hi: f64) -> Self {
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        self.limits = (!lo.is_nan() && !hi.is_nan()).then_some((lo, hi));
        self
    }

    /// Where `v` sits along the rail, 0..1.
    pub fn fraction_of(&self, v: f64) -> f32 {
        if self.max <= self.min {
            return 0.0;
        }
        let t = if self.logarithmic {
            (v.max(self.min).ln() - self.min.ln()) / (self.max.ln() - self.min.ln())
        } else {
            (v - self.min) / (self.max - self.min)
        };
        t.clamp(0.0, 1.0) as f32
    }

    /// The value at rail fraction `t`.
    pub fn value_at(&self, t: f32) -> f64 {
        let t = t.clamp(0.0, 1.0) as f64;
        let v = if self.logarithmic {
            (self.min.ln() + t * (self.max.ln() - self.min.ln())).exp()
        } else {
            self.min + t * (self.max - self.min)
        };
        self.snap(v)
    }

    fn snap(&self, v: f64) -> f64 {
        match self.step {
            Some(s) if s > 0.0 => (v / s).round() * s,
            _ => v,
        }
    }

    /// A typed value: as typed unless the slider is strict (then snapped
    /// to the step), and clamped to the limits if there are any.
    pub fn typed_value(&self, v: f64) -> f64 {
        let v = if self.restricted { self.snap(v) } else { v };
        match self.limits {
            Some((lo, hi)) => v.clamp(lo, hi),
            None => v,
        }
    }
}

/// What a slider or number field edit did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SliderEdit {
    /// The new value.
    pub value: f64,
    /// `Some(Some(text))` to keep a typed `=expression`, `Some(None)` to drop
    /// the stored one, `None` to leave it alone.
    pub expression: Option<Option<String>>,
}

/// Parses a typed `=expression` into the field's unit.
pub type ExprParser = Rc<dyn Fn(&str) -> Result<f64, String>>;
type EditHandler = Rc<dyn Fn(SliderEdit, &mut Window, &mut App)>;
/// Checks and applies typed text; an `Err` is shown under the field.
pub type CommitHandler = Rc<dyn Fn(&str, &mut Window, &mut App) -> Result<(), String>>;
/// Called with a control's new value.
pub type ChangeHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Accept "27", "27 mm", "-90" and similar; units are ignored. A field
/// that knows its [`Unit`] reads typed units instead of dropping them.
pub fn parse_number(text: &str) -> Option<f64> {
    let cleaned: String = text
        .replace('\u{2212}', "-")
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E' | ' '))
        .filter(|c| *c != ' ')
        .collect();
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A length typed with an optional SI prefix (f to k) and an optional
/// trailing "m" ("12.5 mm", "40u", "2"); the result is in meters.
pub fn parse_si_meters(text: &str) -> Option<f64> {
    let t = text.trim().replace('\u{2212}', "-");
    let t = t.strip_suffix('m').map(str::trim_end).unwrap_or(&t);
    let split = t
        .char_indices()
        .find(|&(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .map_or(t.len(), |(i, _)| i);
    let (num, unit) = t.split_at(split);
    let base: f64 = num.trim().parse().ok()?;
    let scale = match unit.trim() {
        "" => 1.0,
        "m" => 1e-3,
        "\u{3bc}" | "\u{b5}" | "u" => 1e-6,
        "n" => 1e-9,
        "p" => 1e-12,
        "f" => 1e-15,
        "k" => 1e3,
        _ => return None,
    };
    Some(base * scale).filter(|v| v.is_finite())
}

/// An angle with at most one decimal and a degree sign ("90°", "12.5°").
pub fn degrees_text(v: f64) -> String {
    let s = format!("{v:.1}");
    let s = s.strip_suffix(".0").unwrap_or(&s);
    let s = if s == "-0" { "0" } else { s };
    format!("{s}\u{b0}")
}

/// A value for editing: up to six decimals, trailing zeros dropped.
pub fn trim_number(v: f64) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// Turn typed text into an edit. A leading `=` is an expression, kept if
/// it evaluates; anything else is a plain number.
pub fn commit_text(
    raw: &str,
    spec: &SliderSpec,
    current_expression: Option<&str>,
    parse_expression: Option<&ExprParser>,
) -> Result<SliderEdit, String> {
    commit_text_beside(raw, spec, f64::NAN, current_expression, parse_expression)
}

/// [`commit_text`] for a field that shows `shown`: when the spec has a
/// [`Unit`], a number typed without one is in the unit `shown` is
/// written in.
pub fn commit_text_beside(
    raw: &str,
    spec: &SliderSpec,
    shown: f64,
    current_expression: Option<&str>,
    parse_expression: Option<&ExprParser>,
) -> Result<SliderEdit, String> {
    let raw = raw.trim();
    if raw.starts_with('=') {
        let parse = parse_expression.ok_or("this field takes numbers only")?;
        let v = parse(raw)?;
        return Ok(SliderEdit {
            value: spec.typed_value(v),
            expression: Some(Some(raw.to_string())),
        });
    }
    let v = match &spec.unit {
        Some(unit) => unit.parse_beside(raw, shown)?,
        None => parse_number(raw).ok_or("expected a number or =expression")?,
    };
    Ok(SliderEdit {
        value: spec.typed_value(v),
        expression: current_expression.map(|_| None),
    })
}

/// The text box behind a value readout, kept per field across frames.
pub struct ValueEditor {
    input: Entity<InputState>,
    /// The closed field's stop in the tab order; see [`tab_stop`].
    tab_proxy: FocusHandle,
    editing: bool,
    error: Option<String>,
    on_commit: Option<CommitHandler>,
    /// What Up and Down do while the box is open.
    nudge: Option<Nudge>,
    /// The text the box was opened with or last set to by a nudge;
    /// anything else in it was typed.
    opened_text: String,
    /// An arrow press waiting for typed text to reach the model first.
    pending_nudge: Option<(f64, ScrubPace)>,
    /// The box was closed with Enter or Escape and the keyboard is back on
    /// the field's tab stop, which for once does not open it again.
    resting: bool,
    _subscription: Subscription,
}

/// What the Up and Down keys do to an open value box: move the value as
/// a short drag on it would.
#[derive(Clone)]
struct Nudge {
    /// The value the row was last drawn with.
    value: f64,
    scrub: Scrub,
    /// Points of drag one plain press stands for.
    points: f64,
    /// Writes a value as the field opens it for typing (with its unit,
    /// if it has one), so the text a nudge leaves in the box reads back
    /// as the same value.
    text: EditText,
    on_change: Option<ChangeHandler<f64>>,
}

/// Writes a value as the text its field opens for typing.
type EditText = Rc<dyn Fn(f64) -> String>;

impl ValueEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this: &mut ValueEditor, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.commit(false, window, cx);
                    if !this.editing {
                        this.rest(window, cx);
                    }
                }
                InputEvent::Blur => this.commit(true, window, cx),
                _ => {}
            },
        );
        ValueEditor {
            input,
            tab_proxy: cx.focus_handle().tab_stop(true),
            editing: false,
            error: None,
            on_commit: None,
            nudge: None,
            opened_text: String::new(),
            pending_nudge: None,
            resting: false,
            _subscription: subscription,
        }
    }

    fn begin(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = true;
        self.resting = false;
        self.error = None;
        self.pending_nudge = None;
        self.opened_text.clone_from(&text);
        self.input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    /// Apply the typed text. A bad value keeps the box open to be fixed,
    /// unless `leaving` (focus or the pointer went elsewhere): then the
    /// box closes and the readout shows the error color.
    fn commit(&mut self, leaving: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let result = match self.on_commit.clone() {
            Some(f) => f(&text, window, cx),
            None => Ok(()),
        };
        match result {
            Ok(()) => {
                self.editing = false;
                self.error = None;
            }
            Err(e) => {
                self.editing = !leaving;
                self.error = Some(e);
            }
        }
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.editing = false;
        cx.notify();
    }

    /// The box has closed under the keyboard (Enter or Escape): keep the
    /// keyboard on this field, closed, so that Tab goes on from here. With
    /// the text box gone the focus would otherwise be on nothing, and no
    /// key would do anything until the next click.
    fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resting = true;
        self.tab_proxy.focus(window, cx);
        cx.notify();
    }

    /// Up (`dir` 1) or Down (-1) in the open box. Typed text is applied
    /// first, as Enter would (a value that will not parse stays to be
    /// fixed), and the nudge then starts from what the row shows next.
    fn nudge(&mut self, dir: f64, pace: ScrubPace, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text == self.opened_text {
            return self.apply_nudge(dir, pace, window, cx);
        }
        let result = match self.on_commit.clone() {
            Some(f) => f(&text, window, cx),
            None => Ok(()),
        };
        self.error = result.err();
        if self.error.is_none() {
            self.opened_text = text;
            self.pending_nudge = Some((dir, pace));
            // the row is drawn again with the typed value, and nudges then
            window.refresh();
        }
        cx.notify();
    }

    /// Move the value one press and show it in the box, selected.
    fn apply_nudge(
        &mut self,
        dir: f64,
        pace: ScrubPace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.editing;
        let Some(nudge) = self.nudge.as_mut().filter(|_| open || self.resting) else {
            return;
        };
        let next = nudge.scrub.nudged(nudge.value, dir, pace, nudge.points);
        if next == nudge.value {
            return;
        }
        // presses before the row is drawn again add up
        nudge.value = next;
        let (on_change, nudge) = (nudge.on_change.clone(), nudge.clone());
        self.error = None;
        if open {
            let text = (nudge.text)(next);
            self.opened_text.clone_from(&text);
            self.input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.select_all(window, cx);
            });
        }
        if let Some(f) = on_change {
            f(next, window, cx);
        }
        cx.notify();
    }
}

/// Hand a value editor this frame's [`Nudge`], and run an arrow press that
/// was waiting for typed text to be applied.
fn set_nudge(editor: &Entity<ValueEditor>, nudge: Nudge, window: &mut Window, cx: &mut App) {
    let pending = editor.update(cx, |ed, _| {
        ed.nudge = Some(nudge);
        ed.pending_nudge.take()
    });
    if let Some((dir, pace)) = pending {
        let editor = editor.clone();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |ed, cx| ed.apply_nudge(dir, pace, window, cx))
        });
    }
}

/// A closed value field's stop in the tab order. Tab (or Shift-Tab) from
/// the field before it lands here, and that opens this field for typing
/// with `text`, as a click on it would; the field it came from commits as
/// focus leaves it. The stop is a point out of the layout flow, so only
/// the keyboard reaches it: a press on the readout still scrubs or opens
/// it as before. An open field has no stop of its own (its text box is
/// one), so Shift-Tab from it goes to the field before.
///
/// After Enter or Escape closes the box the keyboard rests here with the
/// field closed ([`ValueEditor::rest`]): Tab moves on, Enter opens the box
/// again and Up and Down nudge the value as they do in the open box.
fn tab_stop(
    editor: &Entity<ValueEditor>,
    text: &str,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let (proxy, resting) = {
        let ed = editor.read(cx);
        (ed.tab_proxy.clone(), ed.resting)
    };
    let focused = proxy.is_focused(window);
    if resting && !focused {
        // the keyboard has moved on: the next visit opens the field again
        editor.update(cx, |ed, _| ed.resting = false);
    }
    if focused && !resting {
        let (editor, text) = (editor.clone(), text.to_string());
        // open it once this frame is drawn, not while it is being built
        window.defer(cx, move |window, cx| {
            editor.update(cx, |ed, cx| {
                if !ed.editing {
                    ed.begin(text, window, cx)
                }
            })
        });
        return None;
    }
    let (keys, text) = (editor.clone(), text.to_string());
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .track_focus(&proxy)
            .when(focused, |d| {
                d.on_key_down(
                    move |e: &KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            let text = text.clone();
                            keys.update(cx, |ed, cx| ed.begin(text, window, cx));
                        }
                        key @ ("up" | "down") => {
                            cx.stop_propagation();
                            let dir = if key == "up" { 1.0 } else { -1.0 };
                            let pace = ScrubPace::from_modifiers(&e.keystroke.modifiers);
                            keys.update(cx, |ed, cx| ed.apply_nudge(dir, pace, window, cx));
                        }
                        _ => {}
                    },
                )
            })
            .into_any_element(),
    )
}

/// Whether the keyboard rests on a closed value field (see [`tab_stop`]),
/// which then shows the focus color.
fn at_rest(editor: &Entity<ValueEditor>, window: &Window, cx: &App) -> bool {
    let ed = editor.read(cx);
    ed.resting && ed.tab_proxy.is_focused(window) && window.last_input_was_keyboard()
}

/// The open text box of a value editor: Escape cancels, Up and Down
/// nudge the value (Shift fine, Cmd/Ctrl coarse), and a press anywhere
/// outside it commits the value like Enter and lets go of the keyboard.
fn editing_box(editor: Entity<ValueEditor>, input: Input) -> Div {
    let keys = editor.clone();
    let keys_for_mac = editor.clone();
    let boxed = div()
        .on_key_down(
            move |e: &KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                "escape" => keys.update(cx, |ed, cx| {
                    ed.cancel(cx);
                    ed.rest(window, cx);
                }),
                key @ ("up" | "down") => {
                    cx.stop_propagation();
                    let dir = if key == "up" { 1.0 } else { -1.0 };
                    let pace = ScrubPace::from_modifiers(&e.keystroke.modifiers);
                    keys.update(cx, |ed, cx| ed.nudge(dir, pace, window, cx));
                }
                // Tab commits like Enter, then moves on (Shift-Tab back) in
                // the order last drawn, where this box is still a stop; a
                // value that will not parse keeps the box and the keyboard
                "tab" => {
                    cx.stop_propagation();
                    let ok = keys.update(cx, |ed, cx| {
                        ed.commit(false, window, cx);
                        !ed.editing
                    });
                    if ok {
                        if e.keystroke.modifiers.shift {
                            window.focus_prev(cx)
                        } else {
                            window.focus_next(cx)
                        }
                    }
                }
                _ => {}
            },
        )
        .on_mouse_down_out(move |_, window, cx| {
            if editor.read(cx).editing {
                editor.update(cx, |ed, cx| ed.commit(true, window, cx));
                window.blur(cx);
            }
        })
        .child(input);
    mac_nudge_keys(boxed, keys_for_mac)
}

/// On macOS the text box binds Cmd+Up and Cmd+Down (to the start and the
/// end of the text) and their Shift forms (select to there). gpui runs a
/// bound key's action and never sends the key to `on_key_down`, so the
/// coarse nudge would be lost on a Mac alone. This takes the four actions
/// on their way down to the box and nudges instead: Cmd is coarse, and
/// Shift wins and is fine, as [`ScrubPace::from_modifiers`] has it. Other
/// platforms bind these actions to Home and End keys, which stay the
/// box's own.
#[cfg(target_os = "macos")]
fn mac_nudge_keys(boxed: Div, editor: Entity<ValueEditor>) -> Div {
    use gpui_kit::component::input::{MoveToEnd, MoveToStart, SelectToEnd, SelectToStart};

    fn nudge<A: Action>(
        boxed: Div,
        editor: &Entity<ValueEditor>,
        dir: f64,
        pace: ScrubPace,
    ) -> Div {
        let editor = editor.clone();
        boxed.capture_action(move |_: &A, window, cx| {
            cx.stop_propagation();
            editor.update(cx, |ed, cx| ed.nudge(dir, pace, window, cx));
        })
    }

    let boxed = nudge::<MoveToStart>(boxed, &editor, 1.0, ScrubPace::Coarse);
    let boxed = nudge::<MoveToEnd>(boxed, &editor, -1.0, ScrubPace::Coarse);
    let boxed = nudge::<SelectToStart>(boxed, &editor, 1.0, ScrubPace::Fine);
    nudge::<SelectToEnd>(boxed, &editor, -1.0, ScrubPace::Fine)
}

/// Only a Mac's text box takes the nudge keys for itself.
#[cfg(not(target_os = "macos"))]
fn mac_nudge_keys(boxed: Div, _editor: Entity<ValueEditor>) -> Div {
    boxed
}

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
struct ScrubPress {
    start: f64,
    press_x: f64,
    last_x: f64,
    /// Pace-weighted travel since the drag began.
    travel: f64,
    /// Raw travel before the drag threshold was crossed.
    raw: f64,
    moved: bool,
    /// After the cursor is put back, gpui may still replay the event from
    /// before; an event at exactly this position is that replay.
    replay_x: Option<f64>,
    lock: PointerLock,
}

impl ScrubPress {
    fn new(start: f64, x: f64, lock: PointerLock) -> Self {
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
    fn advance(&mut self, x: f64, pace: ScrubPace, scrub: &Scrub) -> Option<f64> {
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

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a scrub layer drives.
struct ScrubTarget {
    value: f64,
    scrub: Scrub,
    on_scrub: Option<ChangeHandler<f64>>,
    /// A press released without a drag.
    on_click: Option<ClickHandler>,
    /// How the field writes a value for typing, for a readout's nudge.
    text: Option<EditText>,
}

/// An invisible layer over a number: a horizontal resize cursor on hover,
/// a sideways drag scrubs the value with the cursor hidden (it reappears
/// where the drag began), and a click without a drag calls `on_click`.
fn scrub_layer(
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
fn value_readout(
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

/// A labeled slider with a typed-value readout.
#[derive(IntoElement)]
pub struct SliderRow {
    id: ElementId,
    label: SharedString,
    value: f64,
    spec: SliderSpec,
    expression: Option<String>,
    parse: Option<ExprParser>,
    on_change: Option<EditHandler>,
    help: Option<Help>,
    disabled: bool,
}

impl SliderRow {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        spec: SliderSpec,
    ) -> Self {
        SliderRow {
            id: id.into(),
            label: label.into(),
            value,
            spec,
            expression: None,
            parse: None,
            on_change: None,
            help: None,
            disabled: false,
        }
    }

    /// Accept `=expressions`, with the one currently kept (if any).
    pub fn expression(
        mut self,
        current: Option<String>,
        parse: impl Fn(&str) -> Result<f64, String> + 'static,
    ) -> Self {
        self.expression = current;
        self.parse = Some(Rc::new(parse));
        self
    }

    /// Dim the row and take no input: the value shows but cannot be
    /// dragged or typed, and Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show `help` when the pointer rests on the label.
    pub fn help(mut self, help: Help) -> Self {
        self.help = Some(help);
        self
    }

    /// Called with each change: a drag, a click on the rail, or a typed value.
    pub fn on_change(mut self, f: impl Fn(SliderEdit, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SliderRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = if self.expression.is_some() {
            format!("= {}", (self.spec.format)(self.value))
        } else {
            (self.spec.format)(self.value)
        };
        if self.disabled {
            // the same row with nothing to press: no editor, no tab stop
            let s = theme::sizes(cx);
            return div()
                .flex()
                .flex_col()
                .gap(s.space_xxs)
                .opacity(DISABLED_OPACITY)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(s.space_m)
                        .h(s.label_h)
                        .child(row_label(self.label.clone(), cx))
                        .child(
                            div()
                                .font_family(theme::FONT_MONO)
                                .text_size(pt(theme::TEXT_BODY, cx))
                                .text_color(pal(cx).ink)
                                .child(shown.clone()),
                        ),
                )
                .child(marked_rail(
                    Mark::new(Role::Slider, self.label)
                        .id(self.id.clone())
                        .value(shown.clone())
                        .numeric(self.value)
                        .disabled(true),
                    rail_canvas(
                        ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                        self.value,
                        self.spec,
                        None,
                        false,
                        window,
                        cx,
                    ),
                ))
                .into_any_element();
        }
        let edit_text = self
            .expression
            .clone()
            .unwrap_or_else(|| self.spec.edit_text(self.value));
        let commit = {
            let spec = self.spec.clone();
            let shown = self.value;
            let current = self.expression.clone();
            let parse = self.parse.clone();
            let f = self.on_change.clone();
            Rc::new(move |text: &str, window: &mut Window, cx: &mut App| {
                let edit =
                    commit_text_beside(text, &spec, shown, current.as_deref(), parse.as_ref())?;
                if let Some(f) = &f {
                    f(edit, window, cx);
                }
                Ok(())
            })
        };
        // dragging drops a kept expression
        let had_expression = self.expression.is_some();
        let on_drag = self.on_change.clone().map(|f| {
            Rc::new(move |v: f64, window: &mut Window, cx: &mut App| {
                f(
                    SliderEdit {
                        value: v,
                        expression: had_expression.then_some(None),
                    },
                    window,
                    cx,
                )
            }) as ChangeHandler<f64>
        });
        let mark = Mark::new(Role::Slider, self.label.clone())
            .id(self.id.clone())
            .value(shown.clone())
            .numeric(self.value);
        let readout = value_readout(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "value".into()),
            shown,
            edit_text,
            commit,
            ScrubTarget {
                value: self.value,
                scrub: Scrub::for_slider(&self.spec),
                on_scrub: on_drag.clone(),
                on_click: None,
                text: Some({
                    let spec = self.spec.clone();
                    Rc::new(move |v| spec.edit_text(v))
                }),
            },
            window,
            cx,
        );
        let label = match self.help {
            Some(help) => help_label(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "label".into()),
                help,
                cx,
            )
            .into_any_element(),
            None => row_label(self.label.clone(), cx).into_any_element(),
        };
        let s = theme::sizes(cx);
        div()
            .flex()
            .flex_col()
            .gap(s.space_xxs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(s.space_m)
                    .h(s.label_h)
                    .child(label)
                    .child(readout),
            )
            .child(marked_rail(
                mark,
                rail(
                    ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                    self.value,
                    self.spec,
                    on_drag,
                    window,
                    cx,
                ),
            ))
            .into_any_element()
    }
}

/// A slider row's rail under the row's mark: a press on the mark's center
/// lands on the middle of the rail.
fn marked_rail(mark: Mark, rail: impl IntoElement) -> Div {
    div().relative().w_full().child(rail).mark(mark)
}

/// Whether a rail is being dragged, and how far its handle's halo has
/// grown toward the hovered size; kept per rail across frames.
struct RailState {
    dragging: bool,
    halo: Tween,
}

/// Just the slider: a 2 pt rail, accent fill and a white handle with a halo.
/// A press jumps to the pointer and drags; a double click resets to the
/// spec's default, if it has one. Its height and its handle are the
/// metrics' `rail_h` and `handle_r`.
pub fn rail(
    id: ElementId,
    value: f64,
    spec: SliderSpec,
    on_change: Option<ChangeHandler<f64>>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    rail_canvas(id, value, spec, on_change, true, window, cx)
}

/// [`rail`], or with `enabled` off a rail that only shows the value: no
/// pointer cursor and no halo growing under the pointer.
fn rail_canvas(
    id: ElementId,
    value: f64,
    spec: SliderSpec,
    on_change: Option<ChangeHandler<f64>>,
    enabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state(id, cx, |_, _| RailState {
        dragging: false,
        halo: Tween::at(0.0),
    });
    let rail_h = theme::sizes(cx).rail_h;
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let p = pal(cx);
            let handle_r = theme::sizes(cx).handle_r;
            // the rail is 2 pt thick, the halo 4 pt wider than the handle
            let thick = theme::scaled(2.0, cx).max(px(1.0));
            let left = bounds.origin.x + handle_r;
            let width = (bounds.size.width - handle_r * 2.0).max(px(1.0));
            let cy = bounds.center().y;
            let t = spec.fraction_of(value);
            let hx = left + width * t;
            let rail = Bounds::new(point(left, cy - thick * 0.5), size(width, thick));
            window.paint_quad(fill(rail, p.track).corner_radii(thick * 0.5));
            window.paint_quad(
                fill(Bounds::new(rail.origin, size(hx - left, thick)), accent(cx))
                    .corner_radii(thick * 0.5),
            );
            let dragging = state.read(cx).dragging;
            let hot = enabled && (dragging || hitbox.is_hovered(window));
            // the halo eases out to its hovered size and back
            let (now, still) = (cx.background_executor().now(), cx.reduce_motion());
            let (hot_t, moving) = state.update(cx, |s, _| {
                s.halo.step(if hot { 1.0 } else { 0.0 }, now, still)
            });
            if moving {
                window.request_animation_frame();
            }
            let halo = handle_r + theme::scaled(4.0, cx) + px(hot_t);
            let circle = |r: Pixels, c: Rgba| {
                fill(
                    Bounds::new(point(hx - r, cy - r), size(r * 2.0, r * 2.0)),
                    c,
                )
                .corner_radii(r)
            };
            window.paint_quad(circle(halo, fade(accent(cx), 0.18 + 0.10 * hot_t)));
            window.paint_quad(circle(handle_r, p.ink));
            if !enabled {
                return;
            }
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);

            let Some(on_change) = on_change else {
                return;
            };
            let default = spec.default;
            let value_at = {
                let spec = spec.clone();
                move |x: Pixels| spec.value_at(((x - left) / width) as f32)
            };
            {
                let (state, on_change, value_at, hitbox) = (
                    state.clone(),
                    on_change.clone(),
                    value_at.clone(),
                    hitbox.clone(),
                );
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        cx.stop_propagation();
                        // a double click puts the default back
                        if let Some(d) = default.filter(|_| e.click_count >= 2) {
                            state.update(cx, |s, _| s.dragging = false);
                            if d != value {
                                on_change(d, window, cx);
                            }
                            return;
                        }
                        state.update(cx, |s, _| s.dragging = true);
                        let v = value_at(e.position.x);
                        if v != value {
                            on_change(v, window, cx);
                        }
                        cx.stop_propagation();
                    }
                });
            }
            {
                let (state, on_change) = (state.clone(), on_change.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                        if e.dragging() {
                            on_change(value_at(e.position.x), window, cx);
                        } else {
                            state.update(cx, |s, _| s.dragging = false);
                        }
                    }
                });
            }
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                    state.update(cx, |s, _| s.dragging = false);
                    window.refresh();
                }
            });
        },
    )
    .w_full()
    .h(rail_h)
}

/// gpui-component's switch comes in three fixed sizes. The one nearest a
/// row of the live density at the interface scale: small in compact
/// panels and at small scales, large from about 115%.
fn switch_size(cx: &App) -> Size {
    let t = theme::tokens(cx);
    // the medium switch is 20 pt tall, made for the comfortable row
    let wanted = 20.0 * t.text_scale * t.metrics.row_h / theme::Metrics::COMFORTABLE.row_h;
    if wanted <= 17.0 {
        Size::Small
    } else if wanted >= 23.0 {
        Size::Large
    } else {
        Size::Medium
    }
}

/// A label and a switch.
pub fn switch_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_m)
        .h(theme::sizes(cx).row_h)
        .child(row_label(label.clone(), cx))
        .child(
            Switch::new(id)
                .with_size(switch_size(cx))
                .checked(on)
                // the name the tests, the driver and a screen reader ask for
                .accessibility_label(label)
                .color(accent(cx))
                .on_click(move |v: &bool, window, cx| on_change(*v, window, cx)),
        )
}

/// A segmented control: one of a few values, the chosen one in white.
/// Tab stops at the control as a whole; Left and Right (or Up and Down)
/// move the choice, Home and End jump to its ends. The chosen fill fades
/// from the old segment to the new.
#[derive(IntoElement)]
pub struct Segmented<T: Copy + PartialEq + 'static> {
    id: ElementId,
    value: T,
    options: Vec<(T, SharedString)>,
    /// Item height in design points; `None` is the metrics' `segment_h`.
    height: Option<f32>,
    /// On the toolbar: sized to its tool buttons and drawn at 100%
    /// whatever the interface scale, as the bar is.
    in_toolbar: bool,
    fill_width: bool,
    on_change: Option<ChangeHandler<T>>,
    help: Option<Help>,
    disabled: bool,
}

/// The option an arrow key moves a segmented control to: `key` pressed
/// with option `current` chosen out of `count`. The ends do not wrap, and
/// with nothing chosen a key enters from its own end.
pub fn segment_for_key(key: &str, current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let next = match (key, current) {
        ("home", _) | ("right" | "down", None) => 0,
        ("end", _) | ("left" | "up", None) => last,
        ("left" | "up", Some(i)) => i.saturating_sub(1),
        ("right" | "down", Some(i)) => (i + 1).min(last),
        _ => return None,
    };
    (Some(next) != current).then_some(next)
}

impl<T: Copy + PartialEq + 'static> Segmented<T> {
    pub fn new(id: impl Into<ElementId>, value: T, options: &[(T, &str)]) -> Self {
        Segmented {
            id: id.into(),
            value,
            options: options
                .iter()
                .map(|(v, l)| (*v, SharedString::from(l.to_string())))
                .collect(),
            height: None,
            in_toolbar: false,
            fill_width: true,
            on_change: None,
            help: None,
            disabled: false,
        }
    }

    /// Dim the control and take no input; Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show `help` when the pointer rests on the control: for one that has
    /// no label of its own to carry it.
    pub fn help(mut self, help: Help) -> Self {
        self.help = Some(help);
        self
    }

    /// Item height in design points, which grow with the interface scale
    /// (36 in a top bar). Left alone, items are the metrics' `segment_h`:
    /// 32 in comfortable panels, 24 in compact ones.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Size the items to the toolbar's tool buttons and draw at 100%
    /// whatever the interface scale: the bar's height is one the panel
    /// layout counts on.
    pub(crate) fn in_toolbar(mut self) -> Self {
        self.in_toolbar = true;
        self
    }

    /// Size to the labels instead of filling the row.
    pub fn compact(mut self) -> Self {
        self.fill_width = false;
        self
    }

    pub fn on_change(mut self, f: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let t = theme::tokens(cx);
        let scale = if self.in_toolbar { 1.0 } else { t.text_scale };
        let s = t.metrics.at(scale);
        let h = match self.height {
            Some(h) => px((h * scale).round()),
            // on the bar, a little under the tool buttons beside it
            None if self.in_toolbar => s.control_h - px(6.0),
            None => s.segment_h,
        };
        let disabled = self.disabled;
        let chosen = self.options.iter().position(|(v, _)| *v == self.value);
        let values: Vec<T> = self.options.iter().map(|(v, _)| *v).collect();
        let on_key = self.on_change.clone();
        let mut row = div()
            .id(self.id.clone())
            .flex()
            // the 2 px around the segments is the focus ring's border, as
            // wide at every density and scale
            .border(px(RING_W))
            .border_color(transparent_black())
            .gap(s.space_xxs)
            .rounded(s.r_group)
            .bg(p.track)
            .when(self.fill_width, |d| d.w_full())
            .when(disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!disabled, |d| {
                d.tab_index(0)
                    // a press does not take the keyboard from where it is
                    .on_any_mouse_down(|_, window, _| window.prevent_default())
                    .focus_visible(|s| s.border_color(focus::ring_color(cx)))
                    .on_key_down(move |e: &KeyDownEvent, window, cx| {
                        if e.keystroke.modifiers.modified() {
                            return;
                        }
                        let key = e.keystroke.key.as_str();
                        if !matches!(key, "left" | "right" | "up" | "down" | "home" | "end") {
                            return;
                        }
                        // the arrows are the control's own, even at an end
                        cx.stop_propagation();
                        if let (Some(i), Some(f)) =
                            (segment_for_key(key, chosen, values.len()), &on_key)
                        {
                            f(values[i], window, cx);
                        }
                    })
            })
            .when_some(self.help, |d, help| d.help(help));
        for (i, (v, label)) in self.options.into_iter().enumerate() {
            let on = v == self.value;
            let f = self.on_change.clone();
            // 1 while chosen, 0 otherwise, eased: the fill fades across
            let t = motion::eased_flag(
                ElementId::NamedChild(
                    std::sync::Arc::new(self.id.clone()),
                    format!("on-{i}").into(),
                ),
                on,
                window,
                cx,
            );
            row = row.child(
                div()
                    .id(i)
                    .h(h)
                    .px(s.control_pad)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.fill_width, |d| d.flex_1())
                    .rounded(s.r_control)
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .bg(fade(p.segment_on, t))
                    .text_color(motion::mix(p.ink_2, p.ink, t))
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .when(!on, |d| d.hover(|s| s.bg(p.chip_hover)))
                            .on_click(move |_, window, cx| {
                                if let Some(f) = &f {
                                    if !on {
                                        f(v, window, cx);
                                    }
                                }
                            })
                    })
                    .mark(
                        Mark::new(Role::RadioButton, label.clone())
                            .selected(on)
                            .disabled(disabled),
                    )
                    .child(label),
            );
        }
        row
    }
}

/// Parses a typed plain number (not an `=expression`) in the field's unit.
pub type NumberParser = Rc<dyn Fn(&str) -> Option<f64>>;

/// A number chip: a rounded box showing an
/// optional prefix and the formatted value ("x 12.5 mm"), always outlined.
/// Drag sideways to scrub (Shift fine, Cmd/Ctrl coarse and on the snap
/// step), click to type a number or `=expression`.
#[derive(IntoElement)]
pub struct NumberField {
    id: ElementId,
    prefix: SharedString,
    /// Draw the prefix in this color, semibold (an axis letter).
    prefix_color: Option<Rgba>,
    value: f64,
    spec: SliderSpec,
    speed: Option<f64>,
    snap: Option<f64>,
    expression: Option<String>,
    parse: Option<ExprParser>,
    number: Option<NumberParser>,
    on_change: Option<EditHandler>,
    disabled: bool,
}

impl NumberField {
    /// `prefix` is drawn inside the chip before the value (an axis such as
    /// "x", or empty); `format` writes the value. For a value with a unit
    /// see [`with_unit`](Self::with_unit).
    pub fn new(
        id: impl Into<ElementId>,
        prefix: impl Into<SharedString>,
        value: f64,
        format: impl Fn(f64) -> String + 'static,
    ) -> Self {
        NumberField {
            id: id.into(),
            prefix: prefix.into(),
            prefix_color: None,
            value,
            spec: SliderSpec::new(f64::MIN, f64::MAX, format),
            speed: None,
            snap: None,
            expression: None,
            parse: None,
            number: None,
            on_change: None,
            disabled: false,
        }
    }

    /// A chip over a value in `unit`: written by the unit ("12.5 mm") and
    /// read by it, so "12 cm" typed into a millimeter chip is 120.
    pub fn with_unit(
        id: impl Into<ElementId>,
        prefix: impl Into<SharedString>,
        value: f64,
        unit: Unit,
    ) -> Self {
        NumberField::new(id, prefix, value, |v| v.to_string()).unit(unit)
    }

    /// Write and read the value with `unit` (this replaces the format).
    /// The range, step and drag speed stay in the model's unit.
    pub fn unit(mut self, unit: Unit) -> Self {
        self.spec = self.spec.unit(unit);
        self
    }

    /// Color the prefix, as transform fields color their axis letters.
    pub fn prefix_color(mut self, color: Rgba) -> Self {
        self.prefix_color = Some(color);
        self
    }

    /// Clamp typed and dragged values to `min..max`.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.spec.min = min;
        self.spec.max = max;
        self.spec = self.spec.strict();
        self
    }

    /// Round typed and dragged values to multiples of `step`; also the
    /// default drag speed.
    pub fn step(mut self, step: f64) -> Self {
        self.spec.step = Some(step);
        self
    }

    /// Value change per point dragged (default: the step, else 1).
    pub fn drag_speed(mut self, speed: f64) -> Self {
        self.speed = Some(speed);
        self
    }

    /// What a coarse (Cmd/Ctrl) drag also rounds to.
    pub fn snap(mut self, snap: f64) -> Self {
        self.snap = Some(snap);
        self
    }

    /// Read typed plain numbers with `parse` (e.g. SI prefixes) instead of
    /// ignoring any unit.
    pub fn number_parser(mut self, parse: impl Fn(&str) -> Option<f64> + 'static) -> Self {
        self.number = Some(Rc::new(parse));
        self
    }

    /// Accept `=expressions`, with the one currently kept (if any).
    pub fn expression(
        mut self,
        current: Option<String>,
        parse: impl Fn(&str) -> Result<f64, String> + 'static,
    ) -> Self {
        self.expression = current;
        self.parse = Some(Rc::new(parse));
        self
    }

    /// Called with every typed or dragged change.
    pub fn on_change(mut self, f: impl Fn(SliderEdit, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Dim the chip and take no input: the value shows but cannot be
    /// dragged or typed, and Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        // a chip is the metrics' `field_h` tall, padded by `field_pad`
        let s = theme::sizes(cx);
        let value_text = (self.spec.format)(self.value);
        // a colored prefix is drawn on its own, before the rest
        let lead = match (&self.prefix_color, self.prefix.is_empty()) {
            (Some(c), false) => Some((self.prefix.clone(), *c)),
            _ => None,
        };
        let prefix = if lead.is_some() {
            ""
        } else {
            self.prefix.as_ref()
        };
        let shown = match (prefix.is_empty(), self.expression.is_some()) {
            (true, false) => value_text,
            (true, true) => format!("= {value_text}"),
            (false, false) => format!("{prefix} {value_text}"),
            (false, true) => format!("{prefix} = {value_text}"),
        };
        let radius = s.r_control;
        // named by its prefix ("x"), or by its id when it has none
        let mark = Mark::new(
            Role::SpinButton,
            if self.prefix.is_empty() {
                SharedString::from(self.id.to_string())
            } else {
                self.prefix.clone()
            },
        )
        .id(self.id.clone())
        .value(shown.clone())
        .numeric(self.value)
        .disabled(self.disabled);
        if self.disabled {
            // the same chip with nothing to press: no editor, no tab stop
            return div()
                .w_full()
                .h(s.field_h)
                .px(s.field_pad)
                .rounded(radius)
                .border_1()
                .border_color(p.hairline)
                .bg(p.chip)
                .opacity(DISABLED_OPACITY)
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(p.ink)
                .gap(theme::scaled(5.0, cx))
                .children(lead.map(|(text, c)| {
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c)
                        .child(text.to_uppercase())
                }))
                .child(div().truncate().child(shown))
                .mark(mark)
                .into_any_element();
        }
        let edit_text = self
            .expression
            .clone()
            .unwrap_or_else(|| self.spec.edit_text(self.value));
        let commit = {
            let spec = self.spec.clone();
            let shown = self.value;
            let current = self.expression.clone();
            let (parse, number, f) = (
                self.parse.clone(),
                self.number.clone(),
                self.on_change.clone(),
            );
            Rc::new(move |text: &str, window: &mut Window, cx: &mut App| {
                let edit = match &number {
                    Some(number) if !text.trim().starts_with('=') => SliderEdit {
                        value: spec.typed_value(number(text).ok_or("expected a number")?),
                        expression: current.as_ref().map(|_| None),
                    },
                    _ => {
                        commit_text_beside(text, &spec, shown, current.as_deref(), parse.as_ref())?
                    }
                };
                if let Some(f) = &f {
                    f(edit, window, cx);
                }
                Ok(())
            }) as CommitHandler
        };
        let editor = window.use_keyed_state(self.id.clone(), cx, ValueEditor::new);
        editor.update(cx, |e, _| e.on_commit = Some(commit));
        let had_expression = self.expression.is_some();
        let on_scrub = self.on_change.clone().map(|f| {
            Rc::new(move |v: f64, window: &mut Window, cx: &mut App| {
                f(
                    SliderEdit {
                        value: v,
                        expression: had_expression.then_some(None),
                    },
                    window,
                    cx,
                )
            }) as ChangeHandler<f64>
        });
        let speed = self.speed.or(self.spec.step).unwrap_or(1.0);
        let scrub = Scrub::linear(speed, self.spec.min, self.spec.max)
            .with_step(self.spec.step)
            .with_coarse_snap(self.snap);
        // an arrow press moves what a point of drag does
        let nudge = Nudge {
            value: self.value,
            scrub,
            points: 1.0,
            text: {
                let spec = self.spec.clone();
                Rc::new(move |v| spec.edit_text(v))
            },
            on_change: on_scrub.clone(),
        };
        set_nudge(&editor, nudge, window, cx);
        let (editing, error, input) = {
            let e = editor.read(cx);
            (e.editing, e.error.clone(), e.input.clone())
        };
        if editing {
            return editing_box(
                editor,
                // `Input::h` is multi-line only; the frame height is `Styled::h`
                Styled::h(Input::new(&input).small(), s.field_h)
                    .rounded(radius)
                    .px(s.field_pad),
            )
            .w_full()
            .h(s.field_h)
            .into_any_element();
        }

        let stop = tab_stop(&editor, &edit_text, window, cx);
        let resting = at_rest(&editor, window, cx);
        let open: ClickHandler = Rc::new(move |window, cx| {
            let text = edit_text.clone();
            editor.update(cx, |ed, cx| ed.begin(text, window, cx));
        });
        let layer = scrub_layer(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "drag".into()),
            ScrubTarget {
                value: self.value,
                scrub,
                on_scrub,
                on_click: Some(open),
                text: None,
            },
            window,
            cx,
        );
        // a quiet box with a hairline edge; the accent is kept for editing
        div()
            .id(self.id)
            .relative()
            .w_full()
            .h(s.field_h)
            .px(s.field_pad)
            .rounded(radius)
            .border_1()
            .border_color(p.hairline)
            // the keyboard rests on this chip
            .when(resting, |d| d.border_color(focus::ring_color(cx)))
            .bg(p.chip)
            .hover(|s| s.bg(p.chip_hover))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .text_size(pt(theme::TEXT_BODY, cx))
            .text_color(if error.is_some() { p.danger } else { p.ink })
            .children(stop)
            .gap(theme::scaled(5.0, cx))
            .children(lead.map(|(text, c)| {
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c)
                    .child(text.to_uppercase())
            }))
            .child(div().truncate().child(shown))
            .child(layer)
            .mark(mark)
            .into_any_element()
    }
}

/// The text box behind a [`text_row`], kept per field across frames.
pub struct TextEditor {
    input: Entity<InputState>,
    placeholder: Option<SharedString>,
    on_change: Option<ChangeHandler<String>>,
    _subscription: Subscription,
}

impl TextEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this: &mut TextEditor, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    if let Some(f) = this.on_change.clone() {
                        f(text, window, cx);
                    }
                }
            },
        );
        TextEditor {
            input,
            placeholder: None,
            on_change: None,
            _subscription: subscription,
        }
    }
}

/// A label over a one-line text box that reports every change. The box
/// follows `value` while it does not have the keyboard.
#[derive(IntoElement)]
pub struct TextRow {
    id: ElementId,
    label: SharedString,
    value: String,
    placeholder: Option<SharedString>,
    box_height: Option<f32>,
    on_change: ChangeHandler<String>,
}

impl TextRow {
    /// Make the box `height` design points tall (they grow with the
    /// interface scale), to line up with controls beside it.
    pub fn box_height(mut self, height: f32) -> Self {
        self.box_height = Some(height);
        self
    }

    /// Gray text shown while the box is empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }
}

pub fn text_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: &str,
    on_change: impl Fn(String, &mut Window, &mut App) + 'static,
) -> TextRow {
    TextRow {
        id: id.into(),
        label: label.into(),
        value: value.to_string(),
        placeholder: None,
        box_height: None,
        on_change: Rc::new(on_change),
    }
}

impl RenderOnce for TextRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editor = window.use_keyed_state(self.id, cx, TextEditor::new);
        let on_change = self.on_change;
        editor.update(cx, |e, _| e.on_change = Some(on_change));
        let input = editor.read(cx).input.clone();
        let typing = input.read(cx).focus_handle(cx).is_focused(window);
        if !typing && input.read(cx).value() != self.value {
            let value = self.value;
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(text) = self.placeholder {
            if editor.read(cx).placeholder.as_ref() != Some(&text) {
                editor.update(cx, |e, _| e.placeholder = Some(text.clone()));
                input.update(cx, |state, cx| state.set_placeholder(text, window, cx));
            }
        }
        let box_height = self.box_height.map(|h| theme::scaled(h, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xs)
            .when(!self.label.is_empty(), |d| {
                d.child(row_label(self.label, cx))
            })
            .child(
                Input::new(&input)
                    .small()
                    // `Input::h` sizes multi-line boxes only
                    .when_some(box_height, Styled::h),
            )
    }
}

/// The multi-line box behind a [`TextAreaRow`], kept per field.
pub struct AreaEditor {
    area: Entity<TextareaState>,
    on_change: Option<ChangeHandler<String>>,
    _subscription: Subscription,
}

impl AreaEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| TextareaState::new(window, cx));
        let subscription = cx.subscribe_in(
            &area,
            window,
            |this: &mut AreaEditor, area, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = area.read(cx).value().to_string();
                    if let Some(f) = this.on_change.clone() {
                        f(text, window, cx);
                    }
                }
            },
        );
        AreaEditor {
            area,
            on_change: None,
            _subscription: subscription,
        }
    }
}

/// A label over a multi-line text box (a callout's note). Like
/// [`TextRow`], the box follows `value` while it does not have the keyboard.
#[derive(IntoElement)]
pub struct TextAreaRow {
    id: ElementId,
    label: SharedString,
    value: String,
    rows: f32,
    on_change: ChangeHandler<String>,
}

pub fn text_area_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: &str,
    rows: usize,
    on_change: impl Fn(String, &mut Window, &mut App) + 'static,
) -> TextAreaRow {
    TextAreaRow {
        id: id.into(),
        label: label.into(),
        value: value.to_string(),
        rows: rows.max(1) as f32,
        on_change: Rc::new(on_change),
    }
}

impl RenderOnce for TextAreaRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editor = window.use_keyed_state(self.id, cx, AreaEditor::new);
        let on_change = self.on_change;
        editor.update(cx, |e, _| e.on_change = Some(on_change));
        let area = editor.read(cx).area.clone();
        let typing = area.read(cx).focus_handle(cx).is_focused(window);
        if !typing && area.read(cx).value().as_ref() != self.value {
            let value = self.value;
            area.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xs)
            .child(row_label(self.label, cx))
            // 18 pt a line and the box's own padding; text does not
            // tighten with the density, so neither does this
            .child(Textarea::new(&area).h(theme::scaled(self.rows * 18.0 + 16.0, cx)))
    }
}

pub use super::color_picker::{color_swatch, rgb_bytes, ColorSwatch, SWATCH};

/// A filled dropdown box showing the current choice and a caret; a click
/// opens the options, the current one checked. It is the metrics'
/// `control_h` tall.
pub fn dropdown(
    id: impl Into<ElementId>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    use gpui_kit::component::button::{Button, ButtonVariants};
    use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
    let p = pal(cx);
    let s = theme::sizes(cx);
    let current = options.get(value).cloned().unwrap_or_default();
    let options: Vec<String> = options.to_vec();
    let on_change = Rc::new(on_change);
    Button::new(id)
        .label(current)
        .ghost()
        .dropdown_caret(true)
        .rounded(s.control_h * 0.5)
        .w_full()
        .h(s.control_h)
        .px(s.control_pad)
        .bg(p.chip)
        .text_color(p.ink)
        .font_weight(FontWeight::MEDIUM)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for (i, o) in options.iter().enumerate() {
                let f = on_change.clone();
                menu = menu.item(
                    PopupMenuItem::new(o.clone())
                        .checked(i == value)
                        .on_click(move |_, window, cx| f(i, window, cx)),
                );
            }
            menu
        })
}

/// Width of the dropdown box beside a label, in design points.
const CHOICE_W: f32 = 150.0;

/// A label with a dropdown box beside it, for short choices.
pub fn choice_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (id, label): (ElementId, SharedString) = (id.into(), label.into());
    let mark = choice_mark(&id, label.clone(), value, options);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_l)
        .child(row_label(label, cx))
        .child(
            div()
                .flex_none()
                .w(theme::scaled(CHOICE_W, cx))
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}

/// The mark of a dropdown row: the row's name, with the choice as its
/// value. (The box itself is a button named by the choice.)
fn choice_mark(id: &ElementId, label: SharedString, value: usize, options: &[String]) -> Mark {
    Mark::new(Role::ComboBox, label)
        .id(ElementId::NamedChild(
            std::sync::Arc::new(id.clone()),
            "choice".into(),
        ))
        .value(options.get(value).cloned().unwrap_or_default())
}

/// [`choice_row`] whose label shows `help` when the pointer rests on it.
pub fn help_choice_row(
    id: impl Into<ElementId>,
    help: Help,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let id: ElementId = id.into();
    let mark = choice_mark(&id, help.label.into(), value, options);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_l)
        .child(help_label(
            ElementId::NamedChild(std::sync::Arc::new(id.clone()), "label".into()),
            help,
            cx,
        ))
        .child(
            div()
                .flex_none()
                .w(theme::scaled(CHOICE_W, cx))
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}

/// A caption over a full-width dropdown box, for long choices.
pub fn choice_block(
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (id, caption): (ElementId, SharedString) = (id.into(), caption.into());
    let mark = choice_mark(&id, caption.clone(), value, options);
    div()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_s)
        .child(self::caption(caption, cx))
        .child(
            div()
                .w_full()
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}

/// A small pill-shaped text button. Tab stops at it and Enter or Space
/// press it; `.disabled(true)` ([`Pressable`]) switches it off.
pub fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let label: SharedString = label.into();
    let s = theme::sizes(cx);
    div()
        .id(id)
        .h(s.button_h)
        // with the focus ring's border, `button_pad` from the edge
        .px(s.button_pad - px(RING_W))
        .flex()
        .items_center()
        .rounded(s.button_h * 0.5)
        .bg(p.chip)
        .hover(|s| s.bg(p.chip_hover))
        .cursor_pointer()
        .text_size(pt(theme::TEXT_SMALL, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink_2)
        .child(label.clone())
        .mark(Mark::button(label))
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// The button for the one thing a panel or a bar is there to do (Run,
/// Save, Export): filled with the accent, so there should be one in
/// sight. Tab stops at it and Enter or Space press it; `.disabled(true)`
/// ([`Pressable`]) switches it off.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let s = theme::sizes(cx);
    let label: SharedString = label.into();
    div()
        .id(id)
        .h(s.control_h)
        .px(theme::scaled(16.0, cx) - px(RING_W))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(s.space_m)
        .rounded(s.r_group)
        .bg(theme::accent(cx))
        .hover(|s| s.opacity(0.9))
        .cursor_pointer()
        .text_size(pt(theme::TEXT_BODY, cx))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::on_accent(cx))
        .child(label.clone())
        .mark(Mark::button(label))
        .on_click(move |_, window, cx| on_click(window, cx))
        // the accent ring would not show against the accent fill
        .key_stop_ring(pal(cx).ink)
}

/// Look of a round icon button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonLook {
    Chip,
    /// White fill with a dark icon: the chosen item, an open sheet.
    Selected,
}

/// A round icon button. `diameter` is in design points, which grow with
/// the interface scale: 44 for primary controls, 34-36 in panels and 28
/// in card headers. For one that also follows the density, pass a metric:
/// `theme::tokens(cx).metrics.button_h`. Tab stops at it and Enter or
/// Space press it; `.disabled(true)` ([`Pressable`]) switches it off.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    diameter: f32,
    look: ButtonLook,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let selected = look == ButtonLook::Selected;
    let icon: Icon = icon.into();
    let icon = if diameter >= 32.0 {
        icon.with_size(theme::scaled(
            if diameter >= 40.0 { 18.0 } else { 16.0 },
            cx,
        ))
    } else {
        icon.small()
    };
    let id: ElementId = id.into();
    // an icon has no words: the button is named by its id
    let mark = Mark::button(id.to_string()).selected(selected);
    div()
        .id(id)
        .size(theme::scaled(diameter, cx))
        .flex()
        // round whatever the row's room: a squeezed row does not flatten it
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(selected, |d| d.bg(p.pure_white))
        .when(!selected, |d| d.bg(p.chip).hover(|s| s.bg(p.chip_hover)))
        .child(icon.text_color(if selected { p.ground } else { p.icon }))
        .mark(mark)
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// A square, borderless icon button for the dock and the top bar: quiet
/// until hovered, filled while `on` (the active tool, an open pane). Tab
/// stops at it and Enter or Space press it; `.disabled(true)`
/// ([`Pressable`]) switches it off.
pub fn tool_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    on: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let s = theme::sizes(cx);
    let icon: Icon = icon.into();
    let id: ElementId = id.into();
    // an icon has no words: the button is named by its id
    let mark = Mark::button(id.to_string()).selected(on);
    div()
        .id(id)
        .size(s.control_h)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(s.r_group)
        .cursor_pointer()
        .when(on, |d| d.bg(p.chip_hover))
        .hover(|s| s.bg(p.chip_hover))
        .child(
            icon.with_size(theme::scaled(16.0, cx))
                .text_color(if on { p.ink } else { p.icon }),
        )
        .mark(mark)
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// A thin vertical rule between groups of dock or toolbar controls.
pub fn toolbar_divider(cx: &App) -> Div {
    div()
        .w(px(1.0))
        .h((theme::sizes(cx).control_h * 0.65).round())
        .flex_none()
        .bg(pal(cx).bar_track)
}

/// An icon by name, for [`icon_button`].
pub fn icon(name: IconName) -> Icon {
    Icon::new(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    #[test]
    fn modifiers_choose_the_scrub_pace() {
        assert_eq!(
            ScrubPace::from_modifiers(&Modifiers::none()),
            ScrubPace::Normal
        );
        assert_eq!(
            ScrubPace::from_modifiers(&Modifiers::shift()),
            ScrubPace::Fine
        );
        assert_eq!(
            ScrubPace::from_modifiers(&Modifiers::command()),
            ScrubPace::Coarse
        );
        assert_eq!(
            ScrubPace::from_modifiers(&Modifiers::control()),
            ScrubPace::Coarse
        );
    }

    #[test]
    fn a_linear_slider_scrubs_its_range_in_a_fixed_travel() {
        let spec = SliderSpec::new(0.0, 30.0, |v| v.to_string());
        let scrub = Scrub::for_slider(&spec);
        let n = ScrubPace::Normal;
        assert!((scrub.value_at(0.0, SCRUB_SPAN_PT, n) - 30.0).abs() < 1e-9);
        assert!((scrub.value_at(15.0, -SCRUB_SPAN_PT / 2.0, n)).abs() < 1e-9);
        // clamped to the range
        assert_eq!(scrub.value_at(10.0, 10.0 * SCRUB_SPAN_PT, n), 30.0);
        // a typed value past a bound is not pulled back by a small scrub
        assert_eq!(scrub.value_at(50.0, 1.0, n), 50.0);
        assert!((scrub.value_at(50.0, -10.0, n) - 49.0).abs() < 1e-9);
    }

    #[test]
    fn a_log_slider_scrubs_evenly_in_decades() {
        let spec = SliderSpec::new(1.0, 1000.0, |v| v.to_string()).log();
        let scrub = Scrub::for_slider(&spec);
        let third = SCRUB_SPAN_PT / 3.0;
        let n = ScrubPace::Normal;
        assert!((scrub.value_at(1.0, third, n) - 10.0).abs() < 1e-9);
        assert!((scrub.value_at(10.0, third, n) - 100.0).abs() < 1e-9);
        assert!((scrub.value_at(100.0, -2.0 * third, n) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn scrubs_round_to_the_step_and_coarse_to_the_snap() {
        let scrub = Scrub::linear(0.5, -360.0, 360.0)
            .with_step(Some(1.0))
            .with_coarse_snap(Some(45.0));
        assert_eq!(scrub.value_at(10.0, 3.0, ScrubPace::Normal), 12.0);
        assert_eq!(scrub.value_at(10.0, 70.0, ScrubPace::Coarse), 45.0);
        // an unbounded chip has no clamp to speak of
        let free = Scrub::linear(1.0, f64::MIN, f64::MAX);
        assert_eq!(free.value_at(-1e6, -5.0, ScrubPace::Normal), -1e6 - 5.0);
    }

    #[test]
    fn a_press_becomes_a_scrub_past_the_threshold_and_paces_its_travel() {
        let scrub = Scrub::linear(1.0, -1000.0, 1000.0);
        let mut press = ScrubPress::new(0.0, 100.0, PointerLock::default());
        assert_eq!(press.advance(101.0, ScrubPace::Normal, &scrub), None);
        assert!(!press.moved);
        // crossing the threshold counts all the travel so far
        assert_eq!(press.advance(104.0, ScrubPace::Normal, &scrub), Some(4.0));
        // a replayed event at the same place adds nothing
        assert_eq!(press.advance(104.0, ScrubPace::Normal, &scrub), Some(4.0));
        // a change of pace mid-drag does not jump
        let v = press
            .advance(114.0, ScrubPace::Fine, &scrub)
            .expect("dragging");
        assert!((v - 5.0).abs() < 1e-9, "{v}");
        assert_eq!(press.advance(115.0, ScrubPace::Coarse, &scrub), Some(15.0));
    }

    #[test]
    fn sliders_keep_only_a_finite_default() {
        let spec = SliderSpec::new(0.0, 1.0, |v| v.to_string());
        assert_eq!(spec.default, None);
        assert_eq!(spec.clone().with_default(0.25).default, Some(0.25));
        assert_eq!(spec.with_default(f64::NAN).default, None);
    }

    #[test]
    fn lengths_take_si_prefixes() {
        assert_eq!(parse_si_meters("12.5 mm"), Some(0.0125));
        assert_eq!(parse_si_meters("2"), Some(2.0));
        let micro = parse_si_meters("\u{2212}40 um").expect("a length");
        assert!((micro + 40e-6).abs() < 1e-18);
        assert_eq!(parse_si_meters("3 km"), Some(3000.0));
        assert_eq!(parse_si_meters("3 cm"), None);
    }

    #[test]
    fn degrees_drop_a_zero_decimal() {
        assert_eq!(degrees_text(90.0), "90\u{b0}");
        assert_eq!(degrees_text(12.25), "12.2\u{b0}");
        assert_eq!(degrees_text(-0.01), "0\u{b0}");
    }

    #[test]
    fn typed_slider_values_can_override_both_bounds_by_default() {
        let spec = SliderSpec::new(0.0, 10.0, |v| v.to_string()).step(0.5);
        assert_eq!(spec.typed_value(-3.5), -3.5, "below the rail");
        assert_eq!(spec.typed_value(10.8), 10.8, "above it");
        assert_eq!(spec.typed_value(1.75), 1.75, "between steps");
        assert_eq!(spec.fraction_of(-2.0), 0.0);
        assert_eq!(spec.fraction_of(11.0), 1.0);
        // the rail itself still moves in steps
        assert_eq!(spec.value_at(0.176), 2.0);
    }

    #[test]
    fn strict_slider_fields_clamp_typed_values_to_their_limits() {
        let spec = SliderSpec::new(1.0, 10.0, |v| v.to_string())
            .step(0.5)
            .strict();
        assert_eq!(spec.typed_value(-2.2), 1.0);
        assert_eq!(spec.typed_value(10.8), 10.0);
        assert_eq!(spec.typed_value(1.75), 2.0, "and snapped to the step");
    }

    #[test]
    fn limits_let_typed_values_past_the_rail_but_no_further() {
        let spec = SliderSpec::new(1.0, 40.0, |v| v.to_string())
            .step(1.0)
            .limits(1.0, 1000.0);
        assert_eq!(spec.typed_value(250.0), 250.0, "past the rail");
        assert_eq!(spec.typed_value(5000.0), 1000.0, "not past the limit");
        assert_eq!(spec.typed_value(-3.0), 1.0);
        assert_eq!(spec.fraction_of(250.0), 1.0, "the handle sits at the end");

        let open = SliderSpec::new(0.0, 4.0, |v| v.to_string()).limits(f64::INFINITY, 0.0);
        assert_eq!(open.typed_value(12.0), 12.0, "an infinite end is open");
        assert_eq!(open.typed_value(-1.0), 0.0, "ends in either order");
        let nan = SliderSpec::new(0.0, 4.0, |v| v.to_string()).limits(f64::NAN, 1.0);
        assert_eq!(nan.limits, None, "a NaN limit is ignored");
    }

    #[test]
    fn log_sliders_map_decades_evenly() {
        let spec = SliderSpec::new(1.0, 100.0, |v| v.to_string()).log();
        assert!((spec.fraction_of(10.0) - 0.5).abs() < 1e-6);
        assert!((spec.value_at(0.5) - 10.0).abs() < 1e-9);
        let linear = SliderSpec::new(0.0, 100.0, |v| v.to_string()).log();
        assert!(!linear.logarithmic, "log needs a positive minimum");
    }

    #[test]
    fn numbers_parse_with_units_and_true_minus() {
        assert_eq!(parse_number("27 mm"), Some(27.0));
        assert_eq!(parse_number("\u{2212}90\u{b0}"), Some(-90.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(trim_number(1.5), "1.5");
        assert_eq!(trim_number(-0.0000001), "0");
    }

    #[test]
    fn typed_text_becomes_an_edit() {
        let spec = SliderSpec::new(0.0, 10.0, |v| v.to_string());
        // a stand-in for an app's expression language: a product of numbers
        let parse: ExprParser = Rc::new(|s: &str| {
            s.trim_start_matches('=')
                .split('*')
                .map(|f| f.trim().parse::<f64>().map_err(|e| e.to_string()))
                .product()
        });
        let e = commit_text("= 2 * 3", &spec, None, Some(&parse)).unwrap();
        assert_eq!(e.value, 6.0);
        assert_eq!(e.expression, Some(Some("= 2 * 3".into())));
        // a plain number drops a kept expression
        let e = commit_text("4", &spec, Some("= 1"), Some(&parse)).unwrap();
        assert_eq!(
            e,
            SliderEdit {
                value: 4.0,
                expression: Some(None)
            }
        );
        let e = commit_text("4", &spec, None, None).unwrap();
        assert_eq!(e.expression, None);
        assert!(commit_text("=1", &spec, None, None).is_err());
        assert!(commit_text("x", &spec, None, Some(&parse)).is_err());
    }
}
