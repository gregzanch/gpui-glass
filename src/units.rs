//! Units of measure for value fields.
//!
//! A [`Unit`] says what a field's number means: it writes the value with
//! its unit ("12.5 mm") and reads what is typed back, converting from any
//! unit it knows. Typing "12 cm" into a millimeter field gives 120, and
//! "12 kg" is refused instead of being read as 12.
//!
//! ```
//! use gpui_glass::units::Unit;
//!
//! // the model holds millimeters; the field shows and reads them
//! let mm = Unit::METER.milli();
//! assert_eq!(mm.format(12.5), "12.5 mm");
//! assert_eq!(mm.parse("12 cm"), Ok(120.0));
//! assert_eq!(mm.parse("0.5 m"), Ok(500.0));
//! assert_eq!(mm.parse("7"), Ok(7.0)); // a bare number is in the shown unit
//! assert!(mm.parse("12 kg").is_err());
//!
//! // the model holds meters; the readout picks the prefix
//! let length = Unit::METER.auto();
//! assert_eq!(length.format(0.0125), "12.5 mm");
//! assert_eq!(length.format(3200.0), "3.2 km");
//! assert_eq!(length.parse("40 um"), Ok(40e-6));
//! ```
//!
//! Hand one to a widget with `SliderSpec::with_unit`, `SliderSpec::unit`
//! or `NumberField::unit`; the limits, steps and drag speeds of the widget
//! stay in the model's unit.
//!
//! A unit is a small `Copy` value built in `const` context, so an app can
//! keep its own as constants:
//!
//! ```
//! use gpui_glass::units::Unit;
//!
//! const SOUND_SPEED: Unit = Unit::new("m/s").decimals(0);
//! const PRESSURE: Unit = Unit::si("Pa").kilo(); // held and shown in kPa
//! assert_eq!(SOUND_SPEED.format(1482.4), "1482 m/s");
//! assert_eq!(PRESSURE.parse("1 MPa"), Ok(1000.0));
//! ```

use std::fmt;

/// An SI prefix, yocto to yotta. `None` is the unit itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Prefix {
    Yocto,
    Zepto,
    Atto,
    Femto,
    Pico,
    Nano,
    Micro,
    Milli,
    Centi,
    Deci,
    None,
    Deca,
    Hecto,
    Kilo,
    Mega,
    Giga,
    Tera,
    Peta,
    Exa,
    Zetta,
    Yotta,
}

impl Prefix {
    /// Every prefix, smallest first.
    pub const ALL: [Prefix; 21] = [
        Prefix::Yocto,
        Prefix::Zepto,
        Prefix::Atto,
        Prefix::Femto,
        Prefix::Pico,
        Prefix::Nano,
        Prefix::Micro,
        Prefix::Milli,
        Prefix::Centi,
        Prefix::Deci,
        Prefix::None,
        Prefix::Deca,
        Prefix::Hecto,
        Prefix::Kilo,
        Prefix::Mega,
        Prefix::Giga,
        Prefix::Tera,
        Prefix::Peta,
        Prefix::Exa,
        Prefix::Zetta,
        Prefix::Yotta,
    ];

    /// The power of ten: -3 for milli, 3 for kilo.
    pub const fn exponent(self) -> i32 {
        match self {
            Prefix::Yocto => -24,
            Prefix::Zepto => -21,
            Prefix::Atto => -18,
            Prefix::Femto => -15,
            Prefix::Pico => -12,
            Prefix::Nano => -9,
            Prefix::Micro => -6,
            Prefix::Milli => -3,
            Prefix::Centi => -2,
            Prefix::Deci => -1,
            Prefix::None => 0,
            Prefix::Deca => 1,
            Prefix::Hecto => 2,
            Prefix::Kilo => 3,
            Prefix::Mega => 6,
            Prefix::Giga => 9,
            Prefix::Tera => 12,
            Prefix::Peta => 15,
            Prefix::Exa => 18,
            Prefix::Zetta => 21,
            Prefix::Yotta => 24,
        }
    }

    /// The prefix as written: "m" for milli, "k" for kilo, the micro sign
    /// for micro, nothing for `None`.
    pub const fn symbol(self) -> &'static str {
        match self {
            Prefix::Yocto => "y",
            Prefix::Zepto => "z",
            Prefix::Atto => "a",
            Prefix::Femto => "f",
            Prefix::Pico => "p",
            Prefix::Nano => "n",
            Prefix::Micro => "\u{b5}",
            Prefix::Milli => "m",
            Prefix::Centi => "c",
            Prefix::Deci => "d",
            Prefix::None => "",
            Prefix::Deca => "da",
            Prefix::Hecto => "h",
            Prefix::Kilo => "k",
            Prefix::Mega => "M",
            Prefix::Giga => "G",
            Prefix::Tera => "T",
            Prefix::Peta => "P",
            Prefix::Exa => "E",
            Prefix::Zetta => "Z",
            Prefix::Yotta => "Y",
        }
    }

    /// How many of the unit one prefixed unit is: 0.001 for milli.
    pub fn factor(self) -> f64 {
        pow10(self.exponent())
    }

    /// The spellings read when typed: the symbol, "u" and the Greek mu
    /// for micro, and a capital "K" for kilo.
    pub(crate) fn typed(self) -> &'static [&'static str] {
        match self {
            Prefix::Micro => &["\u{b5}", "\u{3bc}", "u"],
            Prefix::Kilo => &["k", "K"],
            Prefix::Yocto => &["y"],
            Prefix::Zepto => &["z"],
            Prefix::Atto => &["a"],
            Prefix::Femto => &["f"],
            Prefix::Pico => &["p"],
            Prefix::Nano => &["n"],
            Prefix::Milli => &["m"],
            Prefix::Centi => &["c"],
            Prefix::Deci => &["d"],
            Prefix::None => &[],
            Prefix::Deca => &["da"],
            Prefix::Hecto => &["h"],
            Prefix::Mega => &["M"],
            Prefix::Giga => &["G"],
            Prefix::Tera => &["T"],
            Prefix::Peta => &["P"],
            Prefix::Exa => &["E"],
            Prefix::Zetta => &["Z"],
            Prefix::Yotta => &["Y"],
        }
    }

    /// The prefix that keeps `value` between 1 and 1000, femto to tera.
    pub(crate) fn for_size(value: f64) -> Prefix {
        if value == 0.0 || !value.is_finite() {
            return Prefix::None;
        }
        // a hair over, so that 1000 is not taken for 999.99..
        let exponent = (value.abs().log10() + 1e-9).floor() as i32;
        Prefix::engineering((exponent.div_euclid(3) * 3).clamp(-15, 12)).unwrap_or(Prefix::None)
    }

    /// The prefix for ten to the `exponent`, among those that step by
    /// thousands.
    fn engineering(exponent: i32) -> Option<Prefix> {
        Prefix::ALL
            .into_iter()
            .find(|p| p.exponent() == exponent && exponent % 3 == 0)
    }
}

/// How many decimals a unit writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Precision {
    /// The default: up to three decimals, or four significant digits when
    /// the prefix is picked from the value.
    Default,
    /// Exactly this many decimals, like `{:.2}`.
    Exactly(u8),
    /// At most this many decimals, trailing zeros dropped.
    UpTo(u8),
    /// This many significant digits, trailing zeros dropped.
    Digits(u8),
}

/// Which prefix a unit is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Fixed(Prefix),
    /// The prefix that keeps the number between 1 and 1000, within these.
    Auto(Prefix, Prefix),
}

/// A unit of measure: how a field's number is written and how typed text
/// is read back into it. See the [module](self) for the whole picture.
///
/// Three things are kept apart:
///
/// - the unit itself, by its symbol ("m"), with the other units it reads
///   ([`also`](Self::also)) and whether SI prefixes apply ([`si`](Self::si));
/// - what the model's number is in: the unit, a prefixed unit
///   ([`milli`](Self::milli), [`prefix`](Self::prefix)) or a multiple of it
///   ([`scaled`](Self::scaled), for radians behind a degree field);
/// - how it is shown: in the model's prefix, in another
///   ([`show`](Self::show)) or in whichever suits the value
///   ([`auto`](Self::auto)), and with how many decimals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    symbol: &'static str,
    prefixed: bool,
    /// The model's number is in `scale` times ten to this prefix of the unit.
    held: Prefix,
    scale: f64,
    shown: Shown,
    others: &'static [(&'static str, f64)],
    precision: Precision,
    spaced: bool,
    shorthand: bool,
}

/// Why typed text is not a value of a [`Unit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitError {
    /// The text does not start with a number.
    NotANumber,
    /// The number is followed by something the unit does not read.
    UnknownUnit {
        /// What was typed after the number.
        typed: String,
        /// The unit the field shows, to say what would work.
        expected: String,
    },
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnitError::NotANumber => f.write_str("expected a number"),
            UnitError::UnknownUnit { typed, expected } if expected.is_empty() => {
                write!(f, "\"{typed}\" is not a unit here; type a plain number")
            }
            UnitError::UnknownUnit { typed, expected } => {
                write!(f, "\"{typed}\" is not a unit here; try {expected}")
            }
        }
    }
}

impl std::error::Error for UnitError {}

impl From<UnitError> for String {
    fn from(e: UnitError) -> String {
        e.to_string()
    }
}

impl Unit {
    /// Meters; also reads inches ("in"), feet ("ft") and thousandths of an
    /// inch ("mil").
    pub const METER: Unit = Unit::si("m").also(&[("in", 0.0254), ("ft", 0.3048), ("mil", 2.54e-5)]);
    /// Seconds; also reads minutes ("min") and hours ("h").
    pub const SECOND: Unit = Unit::si("s").also(&[("min", 60.0), ("h", 3600.0)]);
    /// Hertz; also reads turns per minute ("rpm").
    pub const HERTZ: Unit = Unit::si("Hz").also(&[("rpm", 1.0 / 60.0)]);
    /// Grams.
    pub const GRAM: Unit = Unit::si("g");
    /// Kilograms: grams held and shown with the kilo prefix.
    pub const KILOGRAM: Unit = Unit::GRAM.kilo();
    /// Pascals; also reads bar, atmospheres ("atm") and pounds per square
    /// inch ("psi").
    pub const PASCAL: Unit =
        Unit::si("Pa").also(&[("bar", 1e5), ("atm", 101_325.0), ("psi", 6_894.757_293_168)]);
    /// Newtons.
    pub const NEWTON: Unit = Unit::si("N");
    /// Joules.
    pub const JOULE: Unit = Unit::si("J");
    /// Watts.
    pub const WATT: Unit = Unit::si("W");
    /// Volts.
    pub const VOLT: Unit = Unit::si("V");
    /// Amperes.
    pub const AMPERE: Unit = Unit::si("A");
    /// Kelvin.
    pub const KELVIN: Unit = Unit::si("K");
    /// Degrees of angle, written tight ("90°"); also reads "deg", radians
    /// ("rad") and turns ("turn"). For a model in radians see
    /// [`RADIANS_AS_DEGREES`](Self::RADIANS_AS_DEGREES).
    pub const DEGREE: Unit = Unit::new("\u{b0}")
        .also(&[
            ("deg", 1.0),
            // the masculine ordinal, often typed for the degree sign
            ("\u{ba}", 1.0),
            ("rad", 180.0 / std::f64::consts::PI),
            ("turn", 360.0),
        ])
        .up_to(1)
        .tight();
    /// Radians; also reads degrees ("°", "deg") and turns ("turn").
    pub const RADIAN: Unit = Unit::si("rad").also(&[
        ("\u{b0}", std::f64::consts::PI / 180.0),
        ("\u{ba}", std::f64::consts::PI / 180.0),
        ("deg", std::f64::consts::PI / 180.0),
        ("turn", std::f64::consts::TAU),
    ]);
    /// A degree field over a model in radians: shows and reads degrees,
    /// hands the app radians.
    pub const RADIANS_AS_DEGREES: Unit = Unit::DEGREE.scaled(180.0 / std::f64::consts::PI);
    /// Percent, written tight ("50%"). For a model that holds the fraction
    /// see [`FRACTION_AS_PERCENT`](Self::FRACTION_AS_PERCENT).
    pub const PERCENT: Unit = Unit::new("%").up_to(1).tight();
    /// A percent field over a model that holds a fraction: 0.5 is shown as
    /// "50%" and "75" or "75%" typed gives 0.75.
    pub const FRACTION_AS_PERCENT: Unit = Unit::PERCENT.scaled(100.0);
    /// Decibels.
    pub const DECIBEL: Unit = Unit::new("dB").up_to(1);
    /// A plain number: no unit is written and none is read.
    pub const NUMBER: Unit = Unit::new("");

    /// A unit written with `symbol` that takes no prefixes ("px", "dB",
    /// "m/s"). An empty symbol is a plain number.
    pub const fn new(symbol: &'static str) -> Unit {
        Unit {
            symbol,
            prefixed: false,
            held: Prefix::None,
            scale: 1.0,
            shown: Shown::Fixed(Prefix::None),
            others: &[],
            precision: Precision::Default,
            spaced: true,
            shorthand: false,
        }
    }

    /// A unit that takes SI prefixes: `Unit::si("m")` reads "mm", "km",
    /// "um" and the rest.
    pub const fn si(symbol: &'static str) -> Unit {
        let mut unit = Unit::new(symbol);
        unit.prefixed = true;
        unit
    }

    /// The model's number is in this prefixed unit, and is shown in it:
    /// `Unit::METER.prefix(Prefix::Milli)` is a millimeter field.
    pub const fn prefix(mut self, prefix: Prefix) -> Unit {
        self.held = prefix;
        self.shown = Shown::Fixed(prefix);
        self
    }

    /// Held and shown in the nano unit.
    pub const fn nano(self) -> Unit {
        self.prefix(Prefix::Nano)
    }

    /// Held and shown in the micro unit.
    pub const fn micro(self) -> Unit {
        self.prefix(Prefix::Micro)
    }

    /// Held and shown in the milli unit.
    pub const fn milli(self) -> Unit {
        self.prefix(Prefix::Milli)
    }

    /// Held and shown in the centi unit.
    pub const fn centi(self) -> Unit {
        self.prefix(Prefix::Centi)
    }

    /// Held and shown in the kilo unit.
    pub const fn kilo(self) -> Unit {
        self.prefix(Prefix::Kilo)
    }

    /// Held and shown in the mega unit.
    pub const fn mega(self) -> Unit {
        self.prefix(Prefix::Mega)
    }

    /// Held and shown in the giga unit.
    pub const fn giga(self) -> Unit {
        self.prefix(Prefix::Giga)
    }

    /// The model's number times `factor` is in this unit. For a model
    /// that keeps another unit than the field shows: radians behind
    /// degrees (`Unit::DEGREE.scaled(180.0 / PI)`), a fraction behind
    /// percent (`Unit::PERCENT.scaled(100.0)`).
    pub const fn scaled(mut self, factor: f64) -> Unit {
        self.scale = factor;
        self
    }

    /// Show the value with this prefix, whatever the model holds:
    /// `Unit::METER.show(Prefix::Milli)` shows meters as millimeters.
    pub const fn show(mut self, prefix: Prefix) -> Unit {
        self.shown = Shown::Fixed(prefix);
        self
    }

    /// Show the value with the prefix that keeps the number between 1 and
    /// 1000 (femto to tera, in steps of a thousand): 0.0125 m is
    /// "12.5 mm", 3200 m is "3.2 km".
    pub const fn auto(self) -> Unit {
        self.auto_between(Prefix::Femto, Prefix::Tera)
    }

    /// Like [`auto`](Self::auto), with the prefix kept within
    /// `smallest..=largest`.
    pub const fn auto_between(mut self, smallest: Prefix, largest: Prefix) -> Unit {
        self.shown = Shown::Auto(smallest, largest);
        self
    }

    /// Other units read when typed, each with how many of this unit one
    /// of it is: `Unit::si("m").also(&[("in", 0.0254)])`. They take no
    /// prefixes.
    pub const fn also(mut self, others: &'static [(&'static str, f64)]) -> Unit {
        self.others = others;
        self
    }

    /// Write exactly `n` decimals, like `{:.n}`: a readout that keeps its
    /// width while it is dragged.
    pub const fn decimals(mut self, n: u8) -> Unit {
        self.precision = Precision::Exactly(n);
        self
    }

    /// Write at most `n` decimals and drop trailing zeros.
    pub const fn up_to(mut self, n: u8) -> Unit {
        self.precision = Precision::UpTo(n);
        self
    }

    /// Write `n` significant digits and drop trailing zeros.
    pub const fn digits(mut self, n: u8) -> Unit {
        self.precision = Precision::Digits(n);
        self
    }

    /// Write the symbol right after the number ("90°", "50%").
    pub const fn tight(mut self) -> Unit {
        self.spaced = false;
        self
    }

    /// Also read a prefix typed alone, as circuit tools do: "4.7k",
    /// "100n", "10u". Off by default, because "5 m" in a field of seconds
    /// would then be five milliseconds; a unit's own symbols always win.
    pub const fn shorthand(mut self) -> Unit {
        self.shorthand = true;
        self
    }

    /// The unit's symbol without a prefix.
    pub const fn symbol(&self) -> &'static str {
        self.symbol
    }

    /// The unit `value` is shown in: "mm" for a millimeter field, and for
    /// an [`auto`](Self::auto) unit whichever its readout uses.
    pub fn label(&self, value: f64) -> String {
        format!("{}{}", self.shown_prefix(value).symbol(), self.symbol)
    }

    /// The value as a readout shows it: "12.5 mm".
    pub fn format(&self, value: f64) -> String {
        if !value.is_finite() {
            return self.with_symbol(value.to_string(), Prefix::None);
        }
        let mut prefix = self.shown_prefix(value);
        let mut number = self.rounded(self.shown_number(value, prefix));
        // rounding can reach the next thousand: 999.96 is "1 k", not "1000"
        if let Shown::Auto(_, largest) = self.shown {
            let next = Prefix::engineering(prefix.exponent() + 3).filter(|p| *p <= largest);
            if let (Some(next), true) = (next, leading_number(&number).abs() >= 1000.0) {
                prefix = next;
                number = self.rounded(self.shown_number(value, prefix));
            }
        }
        self.with_symbol(number, prefix)
    }

    /// The value as the text a field opens for typing: every digit that
    /// matters and the unit, so that editing a digit keeps the unit.
    pub fn edit_text(&self, value: f64) -> String {
        if !value.is_finite() {
            return String::new();
        }
        let prefix = self.shown_prefix(value);
        let number = significant(self.shown_number(value, prefix), 12);
        self.with_symbol(number, prefix)
    }

    /// Read typed text into the model's number. A number alone is taken
    /// in the unit the field shows; for an [`auto`](Self::auto) unit that
    /// is the unit itself (see [`parse_beside`](Self::parse_beside)).
    pub fn parse(&self, text: &str) -> Result<f64, UnitError> {
        self.parse_beside(text, f64::NAN)
    }

    /// Read typed text into the model's number, in a field that shows
    /// `current`. A number alone is taken in the unit `current` is shown
    /// in, so typing "13" over "12.5 mm" gives 13 mm on an
    /// [`auto`](Self::auto) field too.
    pub fn parse_beside(&self, text: &str, current: f64) -> Result<f64, UnitError> {
        let text = text.trim().replace('\u{2212}', "-");
        let (number, rest) = split_number(&text).ok_or(UnitError::NotANumber)?;
        let rest = rest.trim();
        let value = if rest.is_empty() {
            self.model_number(number, 1.0, self.shown_prefix(current).exponent())
        } else {
            let (factor, exponent) = self.scale_of(rest).ok_or_else(|| UnitError::UnknownUnit {
                typed: rest.to_string(),
                expected: self.label(current),
            })?;
            self.model_number(number, factor, exponent)
        };
        if value.is_finite() {
            Ok(value)
        } else {
            Err(UnitError::NotANumber)
        }
    }

    /// How many of the unit (as a factor and a power of ten) the typed
    /// unit `text` is.
    pub(crate) fn scale_of(&self, text: &str) -> Option<(f64, i32)> {
        if self.symbol.is_empty() && self.others.is_empty() {
            return None;
        }
        if same_symbol(text, self.symbol) {
            return Some((1.0, 0));
        }
        if let Some((_, factor)) = self.others.iter().find(|(name, _)| same_symbol(text, name)) {
            return Some((*factor, 0));
        }
        if !self.prefixed {
            return None;
        }
        for prefix in Prefix::ALL {
            for typed in prefix.typed() {
                match text.strip_prefix(typed) {
                    Some(rest) if !rest.is_empty() && same_symbol(rest, self.symbol) => {
                        return Some((1.0, prefix.exponent()));
                    }
                    Some("") if self.shorthand => return Some((1.0, prefix.exponent())),
                    _ => {}
                }
            }
        }
        None
    }

    /// The prefix `value` is shown with.
    fn shown_prefix(&self, value: f64) -> Prefix {
        let (smallest, largest) = match self.shown {
            Shown::Fixed(prefix) => return prefix,
            Shown::Auto(smallest, largest) => (smallest, largest),
        };
        let size = (value * self.scale).abs();
        if !size.is_finite() || size == 0.0 {
            // nothing to go by: the unit the model holds, or the unit itself
            return Prefix::engineering(self.held.exponent())
                .filter(|p| (smallest..=largest).contains(p))
                .unwrap_or(Prefix::None);
        }
        let exponent = size.log10().floor() as i32 + self.held.exponent();
        let exponent = exponent.div_euclid(3) * 3;
        let (low, high) = (ceil3(smallest.exponent()), floor3(largest.exponent()));
        if low > high {
            return Prefix::None;
        }
        Prefix::engineering(exponent.clamp(low, high)).unwrap_or(Prefix::None)
    }

    /// The model's number as the number shown with `prefix`.
    fn shown_number(&self, value: f64, prefix: Prefix) -> f64 {
        let value = if self.scale == 1.0 {
            value
        } else {
            value * self.scale
        };
        shift(value, self.held.exponent() - prefix.exponent())
    }

    /// A typed `number` of `factor` times ten to `exponent` units, as the
    /// model's number.
    fn model_number(&self, number: f64, factor: f64, exponent: i32) -> f64 {
        let number = if factor == self.scale {
            number
        } else {
            number * factor / self.scale
        };
        shift(number, exponent - self.held.exponent())
    }

    /// The model's number for `number` typed without a unit where nothing
    /// is shown yet.
    pub(crate) fn plain_number(&self, number: f64) -> f64 {
        self.model_number(number, 1.0, self.shown_prefix(f64::NAN).exponent())
    }

    /// How many of the unit one of the model's number is.
    pub(crate) fn held_factor(&self) -> f64 {
        self.scale * pow10(self.held.exponent())
    }

    /// The shown number at the unit's precision.
    fn rounded(&self, number: f64) -> String {
        match self.precision {
            Precision::Exactly(n) => fixed(number, n as usize),
            Precision::UpTo(n) => trimmed(fixed(number, n as usize)),
            Precision::Digits(n) => significant(number, n as usize),
            Precision::Default => match self.shown {
                Shown::Fixed(_) => trimmed(fixed(number, 3)),
                Shown::Auto(..) => significant(number, 4),
            },
        }
    }

    fn with_symbol(&self, number: String, prefix: Prefix) -> String {
        if self.symbol.is_empty() {
            return number;
        }
        let gap = if self.spaced { " " } else { "" };
        format!("{number}{gap}{}{}", prefix.symbol(), self.symbol)
    }
}

/// Ten to the `exponent`, exact as far as an `f64` holds powers of ten.
fn pow10(exponent: i32) -> f64 {
    if exponent >= 0 {
        10f64.powi(exponent)
    } else {
        1.0 / 10f64.powi(-exponent)
    }
}

/// `value` times ten to the `exponent`. Dividing by a whole power of ten
/// keeps typed decimals clean: 12.5 mm is 0.0125 m, not 0.012500000000000002.
fn shift(value: f64, exponent: i32) -> f64 {
    if exponent >= 0 {
        value * 10f64.powi(exponent)
    } else {
        value / 10f64.powi(-exponent)
    }
}

fn floor3(exponent: i32) -> i32 {
    exponent.div_euclid(3) * 3
}

fn ceil3(exponent: i32) -> i32 {
    -floor3(-exponent)
}

/// Whether typed `text` names `symbol`. Words such as "Hz" and "rad" are
/// matched without regard to case; a single letter is matched exactly,
/// because case tells "m" from "M".
pub(crate) fn same_symbol(text: &str, symbol: &str) -> bool {
    if symbol.is_empty() {
        return false;
    }
    if symbol.chars().count() > 1 && symbol.is_ascii() {
        text.eq_ignore_ascii_case(symbol)
    } else {
        text == symbol
    }
}

/// Split "12.5e-3 mm" into its leading number and the rest. The exponent
/// is taken only when digits follow it, so "5 em" is 5 and "em".
pub(crate) fn split_number(text: &str) -> Option<(f64, &str)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let digits_from = |mut i: usize| {
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        (i, i - start)
    };
    let (after_whole, whole) = digits_from(i);
    i = after_whole;
    let mut fraction = 0;
    if bytes.get(i) == Some(&b'.') {
        let (after, n) = digits_from(i + 1);
        fraction = n;
        i = after;
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(bytes.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let (after, n) = digits_from(j);
        if n > 0 {
            i = after;
        }
    }
    let number: f64 = text[..i].parse().ok()?;
    number.is_finite().then_some((number, &text[i..]))
}

/// The number a formatted readout starts with.
fn leading_number(text: &str) -> f64 {
    split_number(text).map_or(0.0, |(n, _)| n)
}

/// `value` with exactly `decimals` decimals; a rounded-away minus is dropped.
fn fixed(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| b == b'0' || b == b'.') => rest.to_string(),
        _ => text,
    }
}

/// Drop trailing zeros after the decimal point, and the point with them.
pub(crate) fn trimmed(text: String) -> String {
    if !text.contains('.') {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `value` rounded to `digits` significant digits, trailing zeros dropped.
pub(crate) fn significant(value: f64, digits: usize) -> String {
    if value == 0.0 || !value.is_finite() {
        return fixed(value, 0);
    }
    let magnitude = value.abs().log10().floor() as i64;
    let decimals = (digits as i64 - 1 - magnitude).clamp(0, 15) as usize;
    trimmed(fixed(value, decimals))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_unit_converts_into_the_fields_unit() {
        let mm = Unit::METER.milli();
        assert_eq!(mm.parse("12 cm"), Ok(120.0), "the case that read as 12");
        assert_eq!(mm.parse("12cm"), Ok(120.0));
        assert_eq!(mm.parse("0.5 m"), Ok(500.0));
        assert_eq!(mm.parse("40 um"), Ok(0.04));
        assert_eq!(mm.parse("40 \u{b5}m"), Ok(0.04));
        assert_eq!(mm.parse("40 \u{3bc}m"), Ok(0.04));
        assert_eq!(mm.parse("2 km"), Ok(2_000_000.0));
        assert_eq!(mm.parse("12 mm"), Ok(12.0));
        assert_eq!(mm.parse("1 in"), Ok(25.4));
        assert_eq!(mm.parse("1 dam"), Ok(10_000.0), "deca, not deci");
    }

    #[test]
    fn a_bare_number_is_in_the_shown_unit() {
        assert_eq!(Unit::METER.milli().parse("12"), Ok(12.0));
        assert_eq!(Unit::METER.milli().parse(" \u{2212}7.5 "), Ok(-7.5));
        assert_eq!(Unit::METER.parse("1e3"), Ok(1000.0));
        assert_eq!(Unit::METER.parse(".5"), Ok(0.5));
        // meters held, millimeters shown
        let shown_mm = Unit::METER.show(Prefix::Milli);
        assert_eq!(shown_mm.format(0.0125), "12.5 mm");
        assert_eq!(shown_mm.parse("13"), Ok(0.013));
        assert_eq!(shown_mm.parse("13 m"), Ok(13.0));
    }

    #[test]
    fn an_unknown_unit_is_refused_not_dropped() {
        let mm = Unit::METER.milli();
        assert_eq!(
            mm.parse("12 kg"),
            Err(UnitError::UnknownUnit {
                typed: "kg".into(),
                expected: "mm".into()
            })
        );
        assert_eq!(
            mm.parse("12 kg").unwrap_err().to_string(),
            "\"kg\" is not a unit here; try mm"
        );
        assert_eq!(mm.parse("abc"), Err(UnitError::NotANumber));
        assert_eq!(mm.parse(""), Err(UnitError::NotANumber));
        assert_eq!(mm.parse("mm"), Err(UnitError::NotANumber));
        assert!(
            mm.parse("12 MM").is_err(),
            "a capital M is mega, and M is not m"
        );
        assert!(mm.parse("1e999").is_err(), "not finite");
        // a plain number reads no unit at all
        assert!(Unit::NUMBER.parse("3 m").is_err());
        assert_eq!(Unit::NUMBER.parse("3"), Ok(3.0));
        assert_eq!(
            Unit::NUMBER.parse("3 m").unwrap_err().to_string(),
            "\"m\" is not a unit here; type a plain number"
        );
    }

    #[test]
    fn typed_decimals_stay_clean() {
        assert_eq!(Unit::METER.parse("12.5 mm"), Ok(0.0125));
        assert_eq!(Unit::METER.parse("3 km"), Ok(3000.0));
        assert_eq!(Unit::METER.milli().parse("0.1 cm"), Ok(1.0));
        assert_eq!(Unit::HERTZ.parse("2.4 GHz"), Ok(2.4e9));
        assert_eq!(Unit::HERTZ.kilo().parse("440 Hz"), Ok(0.44));
    }

    #[test]
    fn symbols_and_prefixes_match_as_people_type_them() {
        assert_eq!(Unit::HERTZ.parse("2 khz"), Ok(2000.0));
        assert_eq!(Unit::HERTZ.parse("2 KHZ"), Ok(2000.0));
        assert_eq!(Unit::HERTZ.parse("3 MHz"), Ok(3e6));
        assert_eq!(
            Unit::HERTZ.parse("3 mHz"),
            Ok(0.003),
            "case tells milli from mega"
        );
        assert_eq!(Unit::HERTZ.parse("600 rpm"), Ok(10.0));
        assert_eq!(Unit::PASCAL.parse("1 hPa"), Ok(100.0));
        assert_eq!(Unit::PASCAL.kilo().parse("1 bar"), Ok(100.0));
        assert_eq!(Unit::SECOND.parse("2 min"), Ok(120.0));
        assert_eq!(
            Unit::SECOND.parse("1 h"),
            Ok(3600.0),
            "hours, not a bare hecto"
        );
        assert_eq!(Unit::SECOND.milli().parse("1 s"), Ok(1000.0));
        assert_eq!(Unit::KILOGRAM.parse("500 g"), Ok(0.5));
        assert_eq!(Unit::KILOGRAM.format(2.5), "2.5 kg");
    }

    #[test]
    fn a_bare_prefix_is_read_only_when_asked() {
        assert!(Unit::si("F").parse("100n").is_err());
        let farads = Unit::si("F").shorthand();
        assert_eq!(farads.parse("100n"), Ok(1e-7));
        assert_eq!(farads.parse("4.7u"), Ok(4.7e-6));
        assert_eq!(farads.parse("4.7 uF"), Ok(4.7e-6));
        // the unit's own symbol wins over the prefix it looks like
        assert_eq!(Unit::METER.shorthand().parse("5 m"), Ok(5.0));
        assert_eq!(Unit::METER.shorthand().parse("5 k"), Ok(5000.0));
        assert_eq!(Unit::SECOND.shorthand().parse("5 m"), Ok(0.005));
    }

    #[test]
    fn values_are_written_with_their_unit() {
        assert_eq!(Unit::METER.milli().format(12.5), "12.5 mm");
        assert_eq!(Unit::METER.milli().format(12.0), "12 mm");
        assert_eq!(Unit::METER.milli().format(1.23456), "1.235 mm");
        assert_eq!(Unit::METER.milli().decimals(2).format(12.0), "12.00 mm");
        assert_eq!(Unit::HERTZ.decimals(0).format(440.4), "440 Hz");
        assert_eq!(Unit::METER.micro().format(40.0), "40 \u{b5}m");
        assert_eq!(
            Unit::METER.format(-0.0001),
            "0 m",
            "no minus on a rounded zero"
        );
        assert_eq!(Unit::METER.format(-2.5), "-2.5 m");
        assert_eq!(Unit::new("m/s").decimals(0).format(1482.4), "1482 m/s");
        assert_eq!(Unit::NUMBER.format(3.5), "3.5");
        assert_eq!(Unit::DECIBEL.format(-6.02), "-6 dB");
        assert_eq!(Unit::METER.milli().label(1.0), "mm");
    }

    #[test]
    fn auto_picks_the_prefix_from_the_value() {
        let m = Unit::METER.auto();
        assert_eq!(m.format(0.0125), "12.5 mm");
        assert_eq!(m.format(3200.0), "3.2 km");
        assert_eq!(m.format(1.0), "1 m");
        assert_eq!(m.format(0.0), "0 m");
        assert_eq!(m.format(40e-6), "40 \u{b5}m");
        assert_eq!(m.format(-0.25), "-250 mm");
        assert_eq!(m.format(1234.6), "1.235 km", "four significant digits");
        assert_eq!(m.format(0.99996), "1 m", "rounding up to the next prefix");
        assert_eq!(m.format(999.96), "1 km");
        assert_eq!(m.format(1e15), "1000 Tm", "held at the largest prefix");
        assert_eq!(m.format(1e-18), "0.001 fm");
        // a model in millimeters, shown the same way
        let mm = Unit::METER.milli().auto();
        assert_eq!(mm.format(12.5), "12.5 mm");
        assert_eq!(mm.format(2500.0), "2.5 m");
        assert_eq!(mm.format(0.0), "0 mm");
        // within a range
        let short = Unit::SECOND.auto_between(Prefix::Micro, Prefix::None);
        assert_eq!(short.format(5000.0), "5000 s");
        assert_eq!(short.format(2e-9), "0.002 \u{b5}s");
        assert_eq!(m.digits(2).format(1234.5), "1.2 km");
    }

    #[test]
    fn a_bare_number_on_an_auto_field_takes_the_unit_on_show() {
        let m = Unit::METER.auto();
        assert_eq!(m.parse_beside("13", 0.0125), Ok(0.013), "it shows mm");
        assert_eq!(m.parse_beside("13", 3200.0), Ok(13_000.0), "it shows km");
        assert_eq!(
            m.parse_beside("13 m", 0.0125),
            Ok(13.0),
            "a typed unit wins"
        );
        assert_eq!(m.parse_beside("13", 0.0), Ok(13.0));
        assert_eq!(
            m.parse("13"),
            Ok(13.0),
            "with nothing shown: the unit itself"
        );
        // on a fixed field the value on show changes nothing
        assert_eq!(Unit::METER.milli().parse_beside("13", 5000.0), Ok(13.0));
    }

    #[test]
    fn the_edit_text_reads_back_as_the_same_value() {
        for unit in [
            Unit::METER,
            Unit::METER.milli(),
            Unit::METER.auto(),
            Unit::METER.show(Prefix::Milli),
            Unit::HERTZ.kilo(),
            Unit::RADIANS_AS_DEGREES,
            Unit::FRACTION_AS_PERCENT,
            Unit::DEGREE,
            Unit::NUMBER,
        ] {
            for value in [0.0, 1.0, -2.5, 0.0125, 12.3, 440.0, 20_000.0, 1e-7, 0.3] {
                let text = unit.edit_text(value);
                let back = unit.parse_beside(&text, value).expect(&text);
                assert!(
                    (back - value).abs() <= 1e-9 * value.abs().max(1e-9),
                    "{unit:?}: {value} opened as {text:?} and read back as {back}"
                );
            }
        }
        assert_eq!(Unit::METER.milli().edit_text(12.3), "12.3 mm");
        assert_eq!(Unit::METER.auto().edit_text(0.0123), "12.3 mm");
        assert_eq!(
            Unit::METER.milli().edit_text(1.0 / 3.0),
            "0.333333333333 mm"
        );
        assert_eq!(Unit::DEGREE.edit_text(90.0), "90\u{b0}");
        assert_eq!(Unit::NUMBER.edit_text(2.5), "2.5");
    }

    #[test]
    fn a_model_can_hold_another_unit_than_the_field_shows() {
        let angle = Unit::RADIANS_AS_DEGREES;
        assert_eq!(angle.format(std::f64::consts::FRAC_PI_2), "90\u{b0}");
        let typed = angle.parse("180").unwrap();
        assert!((typed - std::f64::consts::PI).abs() < 1e-12);
        let typed = angle.parse("1 rad").unwrap();
        assert!((typed - 1.0).abs() < 1e-12);
        assert_eq!(Unit::DEGREE.parse("0.5 turn"), Ok(180.0));
        assert_eq!(Unit::DEGREE.parse("90\u{b0}"), Ok(90.0));
        assert_eq!(Unit::DEGREE.parse("90 deg"), Ok(90.0));
        assert_eq!(Unit::DEGREE.format(12.25), "12.2\u{b0}");
        let rad = Unit::RADIAN.parse("180\u{b0}").unwrap();
        assert!((rad - std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(Unit::RADIAN.parse("5 mrad"), Ok(0.005));

        let percent = Unit::FRACTION_AS_PERCENT;
        assert_eq!(percent.format(0.5), "50%");
        assert_eq!(percent.parse("75"), Ok(0.75));
        assert_eq!(percent.parse("75%"), Ok(0.75));
        assert_eq!(Unit::PERCENT.parse("75 %"), Ok(75.0));
    }

    #[test]
    fn prefixes_know_their_size() {
        assert_eq!(Prefix::Milli.factor(), 0.001);
        assert_eq!(Prefix::Kilo.factor(), 1000.0);
        assert_eq!(Prefix::None.factor(), 1.0);
        assert_eq!(Prefix::Micro.symbol(), "\u{b5}");
        assert!(Prefix::Milli < Prefix::Kilo);
        for pair in Prefix::ALL.windows(2) {
            assert!(pair[0].exponent() < pair[1].exponent());
        }
    }

    #[test]
    fn values_that_are_not_numbers_do_not_panic() {
        assert_eq!(Unit::METER.format(f64::NAN), "NaN m");
        assert_eq!(Unit::METER.auto().format(f64::INFINITY), "inf m");
        assert_eq!(Unit::METER.edit_text(f64::NAN), "");
        assert_eq!(Unit::METER.auto().parse_beside("2", f64::NAN), Ok(2.0));
    }
}
