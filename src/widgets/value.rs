//! What a value row is given and reports: [`SliderSpec`], [`SliderEdit`], the handler types, and the parsing and formatting of typed numbers.

use std::rc::Rc;

use gpui_kit::*;

use crate::units::Unit;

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

    /// Snap to multiples of `step` along the rail. A typed value is snapped
    /// too only when the slider is [`strict`](Self::strict).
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

impl SliderEdit {
    /// Store the edit in the two values an app keeps for a field that
    /// takes expressions ([`SliderRow::formula`](super::SliderRow::formula)).
    pub fn store(self, value: &mut f64, expression: &mut Option<String>) {
        *value = self.value;
        if let Some(changed) = self.expression {
            *expression = changed;
        }
    }
}

/// Parses a typed `=expression` into the field's unit.
pub type ExprParser = Rc<dyn Fn(&str) -> Result<f64, String>>;
pub(super) type EditHandler = Rc<dyn Fn(SliderEdit, &mut Window, &mut App)>;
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
