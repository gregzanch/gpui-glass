//! The functions and constants of the language.

use super::quantity::{Dimension, Quantity};
use super::ErrorKind;

/// A function of the language, for a list of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function {
    /// How it is called.
    pub name: &'static str,
    /// The call with its values named: `round(x, places)`.
    pub usage: &'static str,
    /// What it gives, in a line.
    pub about: &'static str,
}

const fn function(name: &'static str, usage: &'static str, about: &'static str) -> Function {
    Function { name, usage, about }
}

/// Every function.
pub const FUNCTIONS: &[Function] = &[
    function("abs", "abs(x)", "The size of x without its sign"),
    function("acos", "acos(x)", "The angle whose cosine is x"),
    function("asin", "asin(x)", "The angle whose sine is x"),
    function("atan", "atan(x)", "The angle whose tangent is x"),
    function("avg", "avg(a, b, ..)", "The average"),
    function(
        "ceil",
        "ceil(x)",
        "Up to a whole number, in the unit x is written in",
    ),
    function("cos", "cos(angle)", "Cosine; a plain number is in radians"),
    function("cosh", "cosh(x)", "Hyperbolic cosine"),
    function("exp", "exp(x)", "e to the power x"),
    function(
        "floor",
        "floor(x)",
        "Down to a whole number, in the unit x is written in",
    ),
    function("ln", "ln(x)", "Natural logarithm"),
    function(
        "log",
        "log(x, base)",
        "Logarithm to base 10, or to the base given",
    ),
    function("max", "max(a, b, ..)", "The largest"),
    function("mean", "mean(a, b, ..)", "The average"),
    function("min", "min(a, b, ..)", "The smallest"),
    function("mod", "mod(a, b)", "What is left of a after dividing by b"),
    function(
        "random",
        "random(lo, hi)",
        "A random value, drawn when it is entered",
    ),
    function(
        "round",
        "round(x, places)",
        "To a whole number or to decimal places, in the unit x is written in",
    ),
    function("sign", "sign(x)", "-1, 0 or 1"),
    function("sin", "sin(angle)", "Sine; a plain number is in radians"),
    function("sinc", "sinc(x)", "sin(pi x) / (pi x)"),
    function("sinh", "sinh(x)", "Hyperbolic sine"),
    function("sqrt", "sqrt(x)", "Square root"),
    function("sum", "sum(a, b, ..)", "Everything added up"),
    function("tan", "tan(angle)", "Tangent; a plain number is in radians"),
    function("tanh", "tanh(x)", "Hyperbolic tangent"),
];

/// Every constant: its name, its value and what it is.
pub const CONSTANTS: &[(&str, f64, &str)] = &[
    ("e", std::f64::consts::E, "The base of natural logarithms"),
    ("pi", std::f64::consts::PI, "Half a turn, in radians"),
    ("tau", std::f64::consts::TAU, "A whole turn, in radians"),
];

fn domain(text: &str) -> ErrorKind {
    ErrorKind::Domain(text.into())
}

/// Sine and cosine of the angles that should give zero miss it by a
/// rounding error; this puts them on it.
fn clean(v: f64) -> f64 {
    if v.abs() < 1e-15 {
        0.0
    } else {
        v
    }
}

/// `f` of `x` in the unit it is written in.
fn in_own_unit(x: &Quantity, f: impl Fn(f64) -> f64) -> Quantity {
    let factor = x.shown_factor();
    // 0.029 m is 28.999999999999996 mm, whose floor is not 28
    x.with_value(f(super::tidy(x.value() / factor)) * factor)
}

pub(super) fn call(name: &str, args: &[Quantity]) -> Result<Quantity, ErrorKind> {
    let usage = FUNCTIONS
        .iter()
        .find(|f| f.name == name)
        .map_or(name, |f| f.usage);
    let wrong = || ErrorKind::Arguments(format!("{name} is written {usage}"));
    let one = || match args {
        [x] => Ok(x),
        _ => Err(wrong()),
    };
    let plain = |x: &Quantity| {
        x.radians()
            .ok_or_else(|| ErrorKind::Units(format!("{name} takes a plain number, not {x}")))
    };
    // a plain number in, a plain number out
    let map = |f: fn(f64) -> f64| Ok(Quantity::number(f(plain(one()?)?)));
    let angle = |v: f64| Quantity::new(v, Dimension::ANGLE);
    match name {
        "abs" => one().map(|x| x.with_value(x.value().abs())),
        "sign" => {
            let v = one()?.value();
            Ok(Quantity::number(if v == 0.0 { 0.0 } else { v.signum() }))
        }
        "floor" => one().map(|x| in_own_unit(x, f64::floor)),
        "ceil" => one().map(|x| in_own_unit(x, f64::ceil)),
        "round" => match args {
            [x] => Ok(in_own_unit(x, f64::round)),
            [x, places] => {
                let places = plain(places)?;
                if places.fract() != 0.0 || places.abs() > 15.0 {
                    return Err(domain("the places are a whole number, up to 15"));
                }
                let k = 10f64.powi(places as i32);
                Ok(in_own_unit(x, |v| (v * k).round() / k))
            }
            _ => Err(wrong()),
        },
        "sqrt" => {
            let x = one()?;
            if x.value() < 0.0 {
                return Err(domain("the square root of a negative number"));
            }
            x.to_power(&Quantity::number(0.5))
        }
        "exp" => map(f64::exp),
        "sinh" => map(f64::sinh),
        "cosh" => map(f64::cosh),
        "tanh" => map(f64::tanh),
        "sin" => map(|v| clean(v.sin())),
        "cos" => map(|v| clean(v.cos())),
        "tan" => {
            let v = plain(one()?)?;
            if clean(v.cos()) == 0.0 {
                return Err(domain("the tangent of a quarter turn has no value"));
            }
            Ok(Quantity::number(clean(v.tan())))
        }
        "sinc" => map(|v| {
            let x = std::f64::consts::PI * v;
            if x == 0.0 {
                1.0
            } else {
                clean(x.sin() / x)
            }
        }),
        "asin" | "acos" => {
            let v = plain(one()?)?;
            if !(-1.0..=1.0).contains(&v) {
                return Err(ErrorKind::Domain(format!("{name} takes -1 to 1")));
            }
            Ok(angle(if name == "asin" { v.asin() } else { v.acos() }))
        }
        "atan" => Ok(angle(plain(one()?)?.atan())),
        "ln" | "log" => {
            let (x, base) = match (name, args) {
                (_, [x]) => (plain(x)?, None),
                ("log", [x, base]) => (plain(x)?, Some(plain(base)?)),
                _ => return Err(wrong()),
            };
            if x <= 0.0 {
                return Err(domain("the logarithm of a number that is not positive"));
            }
            let v = match (name, base) {
                ("ln", _) => x.ln(),
                (_, None) => x.log10(),
                (_, Some(b)) if b > 0.0 && b != 1.0 => super::tidy(x.ln() / b.ln()),
                _ => return Err(domain("the base has to be positive and not 1")),
            };
            Ok(Quantity::number(v))
        }
        "mod" => match args {
            [a, b] => a.modulo(b),
            _ => Err(wrong()),
        },
        "sum" | "avg" | "mean" => {
            let (first, rest) = args.split_first().ok_or_else(wrong)?;
            let total = rest.iter().try_fold(first.clone(), |sum, x| sum.plus(x))?;
            if name == "sum" {
                Ok(total)
            } else {
                Ok(total.with_value(total.value() / args.len() as f64))
            }
        }
        "min" | "max" => {
            let (first, rest) = args.split_first().ok_or_else(wrong)?;
            rest.iter().try_fold(first.clone(), |best, x| {
                // the difference checks that the two compare
                let less = x.minus(&best)?.value() < 0.0;
                Ok(if less == (name == "min") && x.value() != best.value() {
                    x.clone()
                } else {
                    best
                })
            })
        }
        "random" => {
            let (lo, hi, seed) = match args {
                [] => (Quantity::number(0.0), Quantity::number(1.0), 0.0),
                [lo, hi] => (lo.clone(), hi.clone(), 0.0),
                [lo, hi, seed] => (lo.clone(), hi.clone(), plain(seed)?),
                _ => return Err(wrong()),
            };
            let span = hi.minus(&lo)?;
            lo.plus(&span.with_value(span.value() * unit_random(seed)))
        }
        _ => Err(ErrorKind::UnknownName(name.into())),
    }
}

/// A number from 0 to 1 that depends on nothing but `seed` (SplitMix64).
fn unit_random(seed: f64) -> f64 {
    let mut z = seed.to_bits().wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}
