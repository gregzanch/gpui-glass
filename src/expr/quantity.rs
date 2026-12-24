//! Numbers with units: [`Quantity`] and its [`Dimension`].

use std::fmt;
use std::sync::Arc;

use super::parse::in_name;
use super::ErrorKind;
use crate::units::{same_symbol, significant, trimmed, Prefix, Unit};

/// Exponents are kept in twelfths, so that halves, thirds and quarters
/// (volts per root hertz) are exact.
const PART: i16 = 12;
/// The largest exponent a unit may reach.
const MOST_POWER: i16 = 24 * PART;

// where each kind is in `Dimension::base`
const LENGTH: usize = 0;
const MASS: usize = 1;
const TIME: usize = 2;
const CURRENT: usize = 3;
const TEMPERATURE: usize = 4;
const AMOUNT: usize = 5;
const LIGHT: usize = 6;
const ANGLE: usize = 7;
/// Decibels: a kind of their own that mixes with no other.
const LEVEL: usize = 8;
const KINDS: usize = 9;

/// The coherent unit of each kind.
const BASE: [&str; KINDS] = ["m", "kg", "s", "A", "K", "mol", "cd", "rad", "dB"];

/// What kind of thing a number measures: a length, a frequency, or nothing
/// (a plain number). Made of the powers of the SI base units, the angle,
/// the decibel and any units of the app's own.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Dimension {
    base: [i16; KINDS],
    /// Units the app brought, by symbol, sorted; never a zero power.
    own: Vec<(Arc<str>, i16)>,
}

const fn powers(list: &[(usize, i16)]) -> Dimension {
    let mut base = [0; KINDS];
    let mut i = 0;
    while i < list.len() {
        base[list[i].0] = list[i].1 * PART;
        i += 1;
    }
    Dimension {
        base,
        own: Vec::new(),
    }
}

impl Dimension {
    /// A plain number.
    pub const NONE: Dimension = powers(&[]);
    /// An angle.
    pub const ANGLE: Dimension = powers(&[(ANGLE, 1)]);

    fn own(symbol: &str) -> Dimension {
        Dimension {
            own: vec![(symbol.into(), PART)],
            ..Dimension::NONE
        }
    }

    /// Whether this is a plain number.
    pub fn is_none(&self) -> bool {
        *self == Dimension::NONE
    }

    fn is_angle(&self) -> bool {
        *self == Dimension::ANGLE
    }

    fn without_angle(&self) -> Dimension {
        let mut d = self.clone();
        d.base[ANGLE] = 0;
        d
    }

    /// `self` times `other` to the `sign` (1 or -1).
    fn join(&self, other: &Dimension, sign: i16) -> Result<Dimension, ErrorKind> {
        let mut out = self.clone();
        for (a, b) in out.base.iter_mut().zip(other.base) {
            *a += b * sign;
        }
        for (symbol, power) in &other.own {
            match out.own.iter_mut().find(|(s, _)| s == symbol) {
                Some((_, p)) => *p += power * sign,
                None => out.own.push((symbol.clone(), power * sign)),
            }
        }
        out.settled()
    }

    fn raised(&self, exponent: f64) -> Result<Dimension, ErrorKind> {
        let raise = |power: i16| {
            let p = f64::from(power) * exponent;
            if p.abs() > f64::from(MOST_POWER) {
                return Err(too_high());
            }
            if (p - p.round()).abs() > 1e-6 {
                return Err(ErrorKind::Units(format!(
                    "{} cannot be raised to {exponent}",
                    self.symbol()
                )));
            }
            Ok(p.round() as i16)
        };
        let mut out = self.clone();
        for p in &mut out.base {
            *p = raise(*p)?;
        }
        for (_, p) in &mut out.own {
            *p = raise(*p)?;
        }
        out.settled()
    }

    /// In its one form, with radians dropped where they say nothing: an
    /// arc is radius times angle, and its unit is the radius's. They stay
    /// on an angle and on its rate, which must not pass for hertz.
    fn settled(mut self) -> Result<Dimension, ErrorKind> {
        self.own.retain(|(_, p)| *p != 0);
        self.own.sort();
        let turning = self.base[ANGLE] == PART
            && self.own.is_empty()
            && (0..KINDS).all(|k| k == ANGLE || k == TIME || self.base[k] == 0);
        if !turning {
            self.base[ANGLE] = 0;
        }
        let high = |p: &i16| p.abs() > MOST_POWER;
        if self.base.iter().any(high) || self.own.iter().any(|(_, p)| high(p)) {
            return Err(too_high());
        }
        Ok(self)
    }

    /// The coherent unit, spelled out from the base units: "kg·m/s²".
    fn symbol(&self) -> String {
        let parts = (0..KINDS)
            // mass first, as it is usually written
            .map(|k| {
                [
                    MASS,
                    LENGTH,
                    TIME,
                    CURRENT,
                    TEMPERATURE,
                    AMOUNT,
                    LIGHT,
                    ANGLE,
                    LEVEL,
                ][k]
            })
            .map(|k| (BASE[k], self.base[k]))
            .chain(self.own.iter().map(|(s, p)| (s.as_ref(), *p)))
            .filter(|(_, p)| *p != 0)
            .collect::<Vec<_>>();
        let power = |p: i16| match p.abs() {
            PART => String::new(),
            24 => "\u{b2}".into(),
            36 => "\u{b3}".into(),
            p => format!("^{}", number_text(f64::from(p) / f64::from(PART))),
        };
        let above: Vec<String> = parts
            .iter()
            .filter(|(_, p)| *p > 0)
            .map(|(s, p)| format!("{s}{}", power(*p)))
            .collect();
        let below: String = parts
            .iter()
            .filter(|(_, p)| *p < 0)
            .map(|(s, p)| format!("/{s}{}", power(*p)))
            .collect();
        format!("{}{below}", above.join("\u{b7}"))
    }
}

fn too_high() -> ErrorKind {
    ErrorKind::Units("the units reach too high a power".into())
}

/// A unit the language knows.
struct Known {
    names: &'static [&'static str],
    /// How many of the coherent SI unit one of it is.
    factor: f64,
    dimension: Dimension,
    prefixed: bool,
    /// The unit to write a result of its kind in.
    named: bool,
}

/// A unit that takes prefixes and names results of its kind.
const fn si(names: &'static [&'static str], list: &[(usize, i16)]) -> Known {
    si_of(names, 1.0, list, true)
}

const fn si_of(
    names: &'static [&'static str],
    factor: f64,
    list: &[(usize, i16)],
    prefixed: bool,
) -> Known {
    Known {
        names,
        factor,
        dimension: powers(list),
        prefixed,
        named: true,
    }
}

/// A unit that is only read.
const fn also(names: &'static [&'static str], factor: f64, list: &[(usize, i16)]) -> Known {
    Known {
        names,
        factor,
        dimension: powers(list),
        prefixed: false,
        named: false,
    }
}

/// The units read after a number. The factors of those that
/// [`Unit`]'s constants read too are the same as there.
const KNOWN: &[Known] = &[
    si(&["m"], &[(LENGTH, 1)]),
    si_of(&["g"], 1e-3, &[(MASS, 1)], true),
    si(&["s"], &[(TIME, 1)]),
    si(&["A"], &[(CURRENT, 1)]),
    si(&["K"], &[(TEMPERATURE, 1)]),
    si(&["mol"], &[(AMOUNT, 1)]),
    si(&["cd"], &[(LIGHT, 1)]),
    si(&["Hz"], &[(TIME, -1)]),
    si(&["N"], &[(MASS, 1), (LENGTH, 1), (TIME, -2)]),
    si(&["Pa"], &[(MASS, 1), (LENGTH, -1), (TIME, -2)]),
    si(&["J"], &[(MASS, 1), (LENGTH, 2), (TIME, -2)]),
    si(&["W"], &[(MASS, 1), (LENGTH, 2), (TIME, -3)]),
    si(&["C"], &[(CURRENT, 1), (TIME, 1)]),
    si(&["V"], &[(MASS, 1), (LENGTH, 2), (TIME, -3), (CURRENT, -1)]),
    si(
        &["\u{3a9}", "\u{2126}", "ohm"],
        &[(MASS, 1), (LENGTH, 2), (TIME, -3), (CURRENT, -2)],
    ),
    si(&["S"], &[(MASS, -1), (LENGTH, -2), (TIME, 3), (CURRENT, 2)]),
    si(&["F"], &[(MASS, -1), (LENGTH, -2), (TIME, 4), (CURRENT, 2)]),
    si(&["H"], &[(MASS, 1), (LENGTH, 2), (TIME, -2), (CURRENT, -2)]),
    si(
        &["Wb"],
        &[(MASS, 1), (LENGTH, 2), (TIME, -2), (CURRENT, -1)],
    ),
    si(&["T"], &[(MASS, 1), (TIME, -2), (CURRENT, -1)]),
    si(&["rad"], &[(ANGLE, 1)]),
    si_of(&["dB"], 1.0, &[(LEVEL, 1)], false),
    also(
        &["\u{b0}", "deg", "\u{ba}"],
        std::f64::consts::PI / 180.0,
        &[(ANGLE, 1)],
    ),
    also(&["turn"], std::f64::consts::TAU, &[(ANGLE, 1)]),
    also(&["in"], 0.0254, &[(LENGTH, 1)]),
    also(&["ft"], 0.3048, &[(LENGTH, 1)]),
    also(&["mil"], 2.54e-5, &[(LENGTH, 1)]),
    also(&["min"], 60.0, &[(TIME, 1)]),
    also(&["h"], 3600.0, &[(TIME, 1)]),
    also(&["rpm"], 1.0 / 60.0, &[(TIME, -1)]),
    also(&["bar"], 1e5, &[(MASS, 1), (LENGTH, -1), (TIME, -2)]),
    also(&["atm"], 101_325.0, &[(MASS, 1), (LENGTH, -1), (TIME, -2)]),
    also(
        &["psi"],
        6_894.757_293_168,
        &[(MASS, 1), (LENGTH, -1), (TIME, -2)],
    ),
    also(&["%"], 0.01, &[]),
];

/// A unit as it was written, worked out.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Written {
    name: String,
    factor: f64,
    dimension: Dimension,
}

/// One unit by its name, with a prefix or without.
fn find_unit(text: &str, units: &[Unit]) -> Option<Written> {
    let written = |name: String, factor: f64, dimension: &Dimension| {
        Some(Written {
            name,
            factor,
            dimension: dimension.clone(),
        })
    };
    // a name on its own before one with a prefix: "min" is no milli-inch
    for known in KNOWN {
        if known.names.iter().any(|n| same_symbol(text, n)) {
            return written(known.names[0].into(), known.factor, &known.dimension);
        }
    }
    for known in KNOWN.iter().filter(|k| k.prefixed) {
        let prefixed = Prefix::ALL.into_iter().find(|prefix| {
            prefix.typed().iter().any(|typed| {
                text.strip_prefix(typed)
                    .is_some_and(|rest| known.names.iter().any(|n| same_symbol(rest, n)))
            })
        });
        if let Some(prefix) = prefixed {
            return written(
                format!("{}{}", prefix.symbol(), known.names[0]),
                tidy(known.factor * prefix.factor()),
                &known.dimension,
            );
        }
    }
    units.iter().find_map(|unit| {
        let (factor, exponent) = unit.scale_of(text)?;
        let (one, dimension) = meaning(unit);
        written(
            text.to_string(),
            tidy(one * factor * 10f64.powi(exponent)),
            &dimension,
        )
    })
}

/// The unit `text` starts with, compound ones too ("m/s^2", "N·m"), and
/// how many bytes of it that is. No spaces may be in it.
pub(super) fn scan_unit(text: &str, units: &[Unit]) -> Option<(Written, usize)> {
    let word = |at: usize| {
        let rest = &text[at..];
        let sign = |c: char| matches!(c, '\u{b0}' | '\u{ba}');
        let length = match rest.chars().next()? {
            c if sign(c) => c.len_utf8(),
            _ => rest
                .find(|c: char| !(c.is_alphabetic() || in_name(c)))
                .unwrap_or(rest.len()),
        };
        find_unit(&rest[..length], units).map(|unit| (unit, at + length))
    };
    let (mut whole, mut at) = word(0)?;
    (whole, at) = with_power(whole, text, at)?;
    while let Some(sign @ ('/' | '\u{b7}')) = text[at..].chars().next() {
        let Some((next, end)) = word(at + sign.len_utf8()) else {
            break;
        };
        let (next, end) = with_power(next, text, end)?;
        let over = sign == '/';
        whole = Written {
            name: format!("{}{sign}{}", whole.name, next.name),
            factor: if over {
                whole.factor / next.factor
            } else {
                whole.factor * next.factor
            },
            dimension: whole
                .dimension
                .join(&next.dimension, if over { -1 } else { 1 })
                .ok()?,
        };
        at = end;
    }
    Some((whole, at))
}

/// `unit` to the whole power written after it, if there is one.
fn with_power(unit: Written, text: &str, at: usize) -> Option<(Written, usize)> {
    let rest = &text[at..];
    let (power, length) = match rest.chars().next() {
        Some(c @ '\u{b2}') => (2, c.len_utf8()),
        Some(c @ '\u{b3}') => (3, c.len_utf8()),
        Some('^') => {
            let digits = rest[1..].strip_prefix('-').unwrap_or(&rest[1..]);
            let count = digits.bytes().take_while(u8::is_ascii_digit).count();
            let end = rest.len() - digits.len() + count;
            match rest[1..end].parse::<i32>() {
                Ok(power) if count > 0 => (power, end),
                _ => return Some((unit, at)),
            }
        }
        _ => return Some((unit, at)),
    };
    let shown = match power {
        2 => "\u{b2}".to_string(),
        3 => "\u{b3}".to_string(),
        n => format!("^{n}"),
    };
    Some((
        Written {
            name: format!("{}{shown}", unit.name),
            factor: unit.factor.powi(power),
            dimension: unit.dimension.raised(f64::from(power)).ok()?,
        },
        at + length,
    ))
}

/// What one of a field's unit is, by its symbol: how many of the coherent
/// SI unit, and of what kind. A symbol of the app's own is its own kind.
fn meaning(unit: &Unit) -> (f64, Dimension) {
    let symbol = unit.symbol();
    if symbol.is_empty() {
        return (1.0, Dimension::NONE);
    }
    if symbol == "%" {
        return (0.01, Dimension::NONE);
    }
    match scan_unit(symbol, &[]) {
        Some((written, length)) if length == symbol.len() => (written.factor, written.dimension),
        _ => (1.0, Dimension::own(symbol)),
    }
}

/// The unit a quantity was written in, to write it in again.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    name: Arc<str>,
    factor: f64,
}

/// A number and what it measures. It is kept in coherent SI units and
/// remembers the unit it was written in, so `32 Hz * 1000` is written
/// "32000 Hz" ([`Display`](fmt::Display)).
#[derive(Clone, Debug, PartialEq)]
pub struct Quantity {
    value: f64,
    dimension: Dimension,
    shown: Option<Shown>,
    /// A percentage is in it, so it is a fraction and not a bare number
    /// to a field that shows percent.
    ratio: bool,
}

impl Quantity {
    /// A quantity of `value` coherent SI units (meters, kilograms, radians).
    pub fn new(value: f64, dimension: Dimension) -> Self {
        Quantity {
            value,
            dimension,
            shown: None,
            ratio: false,
        }
    }

    /// A plain number.
    pub fn number(value: f64) -> Self {
        Quantity::new(value, Dimension::NONE)
    }

    /// `number` percent: `percent(50.0)` is one half.
    pub fn percent(number: f64) -> Self {
        Quantity {
            shown: Some(Shown {
                name: "%".into(),
                factor: 0.01,
            }),
            ratio: true,
            ..Quantity::number(tidy(number / 100.0))
        }
    }

    pub(super) fn measured(number: f64, unit: &Written) -> Self {
        Quantity {
            value: tidy(number * unit.factor),
            dimension: unit.dimension.clone(),
            shown: Some(Shown {
                name: unit.name.as_str().into(),
                factor: unit.factor,
            }),
            ratio: false,
        }
    }

    /// The number, in coherent SI units.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// What it measures.
    pub fn dimension(&self) -> &Dimension {
        &self.dimension
    }

    /// The number in the unit it was written in.
    pub fn shown_number(&self) -> f64 {
        tidy(self.value / self.shown_factor())
    }

    /// The same kind of quantity, written in the same unit, whose number
    /// in that unit is `number`.
    pub fn with_shown_number(&self, number: f64) -> Self {
        self.with_value(tidy(number * self.shown_factor()))
    }

    /// The quantity as text that reads back as the same quantity, with
    /// every digit that matters. For one that was written with its unit.
    pub fn edit_text(&self) -> String {
        self.written(12)
    }

    pub(super) fn shown_factor(&self) -> f64 {
        self.shown.as_ref().map_or(1.0, |s| s.factor)
    }

    pub(super) fn with_value(&self, value: f64) -> Self {
        Quantity {
            value,
            ..self.clone()
        }
    }

    pub(super) fn negated(&self) -> Self {
        // no minus zero
        self.with_value(0.0 - self.value)
    }

    fn is_plain(&self) -> bool {
        self.dimension.is_none()
    }

    /// The number, if it is a plain one or an angle, which is in radians.
    pub(super) fn radians(&self) -> Option<f64> {
        (self.is_plain() || self.dimension.is_angle()).then_some(self.value)
    }

    /// An angle in radians or a plain number: the two add up. An angle
    /// written in degrees does not take a plain number, which could be
    /// meant either way.
    fn is_radians(&self) -> bool {
        self.radians().is_some() && (self.is_plain() || self.shown_factor() == 1.0)
    }

    /// `self + sign * other`.
    fn combined(&self, other: &Self, sign: f64) -> Result<Self, ErrorKind> {
        let alike = self.dimension == other.dimension;
        if !alike && !(self.is_radians() && other.is_radians()) {
            let kind = |q: &Quantity| {
                if q.is_plain() {
                    "a plain number".to_string()
                } else {
                    q.unit_text()
                }
            };
            return Err(ErrorKind::Units(format!(
                "{} and {} do not add up",
                kind(self),
                kind(other)
            )));
        }
        let angle = if self.is_plain() { other } else { self };
        Ok(Quantity {
            value: self.value + sign * other.value,
            dimension: angle.dimension.clone(),
            shown: match (&self.shown, &other.shown) {
                _ if !alike => None,
                (Some(shown), _) | (None, Some(shown)) => Some(shown.clone()),
                (None, None) => None,
            },
            ratio: self.ratio || other.ratio,
        })
    }

    pub(super) fn plus(&self, other: &Self) -> Result<Self, ErrorKind> {
        self.combined(other, 1.0)
    }

    pub(super) fn minus(&self, other: &Self) -> Result<Self, ErrorKind> {
        self.combined(other, -1.0)
    }

    pub(super) fn times(&self, other: &Self) -> Result<Self, ErrorKind> {
        // the unit of a measure scaled by a plain number stays as written;
        // a percentage on the right is a part of what is on the left
        let shown = if other.is_plain() {
            self.shown.clone()
        } else if self.is_plain() {
            other.shown.clone()
        } else {
            None
        };
        Ok(Quantity {
            value: self.value * other.value,
            dimension: self.dimension.join(&other.dimension, 1)?,
            shown,
            ratio: self.ratio || other.ratio,
        })
    }

    pub(super) fn over(&self, other: &Self) -> Result<Self, ErrorKind> {
        if other.value == 0.0 {
            return Err(ErrorKind::Domain("a division by zero".into()));
        }
        Ok(Quantity {
            value: self.value / other.value,
            dimension: self.dimension.join(&other.dimension, -1)?,
            shown: self
                .shown
                .clone()
                .filter(|_| other.is_plain() && !other.ratio),
            ratio: self.ratio && other.is_plain() && !other.ratio,
        })
    }

    pub(super) fn modulo(&self, other: &Self) -> Result<Self, ErrorKind> {
        // checks that the two are of one kind
        let kind = self.combined(other, 0.0)?;
        if other.value == 0.0 {
            return Err(ErrorKind::Domain("a division by zero".into()));
        }
        let left = self.value % other.value;
        let wrong_side = left != 0.0 && (left < 0.0) != (other.value < 0.0);
        Ok(kind.with_value(if wrong_side { left + other.value } else { left }))
    }

    pub(super) fn to_power(&self, exponent: &Self) -> Result<Self, ErrorKind> {
        if !exponent.is_plain() {
            return Err(ErrorKind::Units(format!(
                "a power is a plain number, not {exponent}"
            )));
        }
        let n = exponent.value;
        if self.value == 0.0 && n < 0.0 {
            return Err(ErrorKind::Domain("a division by zero".into()));
        }
        let value = self.value.powf(n);
        if value.is_nan() {
            return Err(ErrorKind::Domain(
                "a negative number to a power that is not whole".into(),
            ));
        }
        Ok(Quantity {
            value,
            dimension: self.dimension.raised(n)?,
            shown: self.shown.clone().filter(|_| n == 1.0),
            ratio: self.ratio,
        })
    }

    /// The number a field in `unit` holds for this. A plain number is
    /// taken in the unit the field shows, as a typed one is (for a unit
    /// that picks its prefix, the unit itself).
    ///
    /// # Errors
    ///
    /// If the field measures something else.
    pub fn in_unit(&self, unit: &Unit) -> Result<f64, ErrorKind> {
        let (one, dimension) = meaning(unit);
        if self.is_plain() && !(self.ratio && dimension.is_none()) {
            return Ok(unit.plain_number(self.value));
        }
        let hertz = dimension == powers(&[(TIME, -1)]);
        let fits = self.dimension == dimension
            || (!dimension.is_angle()
                && !hertz
                // radians count for a plain number, but not for percent
                && (!dimension.is_none() || one == 1.0)
                && self.dimension.without_angle() == dimension.without_angle());
        if !fits {
            return Err(ErrorKind::Units(format!(
                "the result is in {}, and this takes {}",
                self.unit_text(),
                match unit.symbol() {
                    "" => "a plain number",
                    symbol => symbol,
                }
            )));
        }
        Ok(tidy(self.value / (one * unit.held_factor())))
    }

    /// The number a field without a unit holds for this.
    ///
    /// # Errors
    ///
    /// If it has a unit, other than an angle's.
    pub fn plain(&self) -> Result<f64, ErrorKind> {
        self.in_unit(&Unit::NUMBER)
    }

    /// The unit it is written in, for a message.
    fn unit_text(&self) -> String {
        match &self.shown {
            Some(shown) => shown.name.to_string(),
            None => self
                .coherent()
                .map_or_else(|| self.dimension.symbol(), |k| k.names[0].to_string()),
        }
    }

    /// The named unit of its kind, if there is one.
    fn coherent(&self) -> Option<&'static Known> {
        KNOWN
            .iter()
            .find(|k| k.named && k.dimension == self.dimension)
    }

    /// Written with up to `digits` significant digits.
    fn written(&self, digits: usize) -> String {
        let spaced = |number: String, unit: &str| match unit {
            "" => number,
            "%" | "\u{b0}" => format!("{number}{unit}"),
            unit => format!("{number} {unit}"),
        };
        if let Some(shown) = &self.shown {
            return spaced(digits_text(self.shown_number(), digits), &shown.name);
        }
        match self.coherent() {
            Some(known) => {
                let value = self.value / known.factor;
                let prefix = if known.prefixed && !self.dimension.is_angle() {
                    Prefix::for_size(value)
                } else {
                    Prefix::None
                };
                let number = digits_text(tidy(value / prefix.factor()), digits);
                spaced(number, &format!("{}{}", prefix.symbol(), known.names[0]))
            }
            None => spaced(digits_text(self.value, digits), &self.dimension.symbol()),
        }
    }
}

/// Written as someone would: up to six significant digits (whole numbers
/// in full) and the unit.
impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written(6))
    }
}

/// `value` with up to six significant digits; whole numbers in full.
pub(crate) fn number_text(value: f64) -> String {
    digits_text(value, 6)
}

fn digits_text(value: f64, digits: usize) -> String {
    let size = value.abs();
    if size != 0.0 && !(1e-6..1e15).contains(&size) {
        let text = format!("{value:.*e}", digits - 1);
        return match text.split_once('e') {
            Some((number, exponent)) => format!("{}e{exponent}", trimmed(number.to_string())),
            None => text,
        };
    }
    significant(value, digits)
}

/// `value` without the last bit of noise that converting between units
/// leaves (12.000000000000002). A number that needs all its digits, as
/// most angles in radians do, is left as it is.
pub(crate) fn tidy(value: f64) -> f64 {
    let text = format!("{value:.14e}");
    let short = text
        .split_once('e')
        .is_some_and(|(number, _)| number.trim_end_matches('0').len() <= 14);
    if short {
        text.parse().unwrap_or(value)
    } else {
        value
    }
}
