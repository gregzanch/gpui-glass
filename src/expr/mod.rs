//! The expression language of value fields: `=5 + 2*6`, `=f * 1000`,
//! `=sqrt(L / C)`.
//!
//! [`eval`] reads and works out an expression. The names in it are looked
//! up by the caller, which is how the variables of
//! [`variables`](crate::variables) get into every field. Nothing here
//! touches gpui.
//!
//! ```
//! use gpui_glass::expr::{eval, Quantity};
//! use gpui_glass::units::Unit;
//!
//! let none = |_: &str| None;
//! assert_eq!(eval("=5 + 2*6", &[], &none).unwrap().value(), 17.0);
//!
//! // a value carries its unit through the arithmetic
//! let f = eval("32 Hz", &[], &none).unwrap();
//! let names = |name: &str| (name == "f").then(|| Ok(f.clone()));
//! let product = eval("=f * 1000", &[], &names).unwrap();
//! assert_eq!(product.to_string(), "32000 Hz");
//! // and a field takes it in the unit it holds
//! assert_eq!(product.in_unit(&Unit::HERTZ.kilo()), Ok(32.0));
//! assert!(eval("=f + 2 mm", &[], &names).is_err());
//! ```
//!
//! # What it reads
//!
//! - `+ - * / %`, `^` for powers, and parentheses. `^` binds tightest and
//!   groups to the right: `-2^2` is -4 and `2^3^2` is 512. `a % b` is what
//!   is left of `a` after dividing by `b`, with the sign of `b`.
//! - The functions of [`FUNCTIONS`] and the constants of [`CONSTANTS`].
//! - A unit right after a number: `32 Hz`, `5mm`, `9.81 m/s^2`, `30 deg`,
//!   `50%`. Only a number takes a unit, so a variable may be called `m` or
//!   `s`. A compound unit is written without spaces: `6 m/s` is a speed and
//!   `6 m / s` divides by a variable `s`.
//!
//! # Units
//!
//! Lengths, times and the rest combine as in SI: volts times amperes are
//! watts, and one over seconds is hertz. Adding or comparing different
//! kinds is an error. Radians count as plain numbers wherever that cannot
//! mislead: `atan(1) + pi/2` and `r * angle` work, while `30 deg + 5` is
//! refused, because the 5 could be either.
//!
//! # Random numbers
//!
//! `random()` is 0 to 1 and `random(lo, hi)` between two values. A field
//! that keeps an expression works it out again and again, so a draw has to
//! stay: [`freeze`] writes a seed into the call when it is committed
//! (`random(0, 1, 4821)`). Take the seed out to draw again.

mod complete;
mod functions;
mod parse;
mod quantity;

use std::fmt;
use std::ops::Range;

pub use complete::{suggestions, word_at, Suggestion, SuggestionKind};
pub use functions::{Function, CONSTANTS, FUNCTIONS};
pub use quantity::{Dimension, Quantity};

pub(crate) use quantity::{number_text, tidy};

use crate::units::Unit;
use parse::{Node, Op};

/// The longest expression read, in bytes: more than anyone types, and
/// short enough that working one out cannot run out of stack.
pub const MOST_BYTES: usize = 1000;

/// What is wrong with an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// It is not finished or does not read as an expression.
    Syntax(String),
    /// A name that is no variable, function or constant.
    UnknownName(String),
    /// A word after a number that is no unit.
    UnknownUnit(String),
    /// Units that do not go together, or that the field does not take.
    Units(String),
    /// A function given the wrong number of values.
    Arguments(String),
    /// A value outside what the operation is defined for: a division by
    /// zero, the root of a negative number, a result too large.
    Domain(String),
    /// A variable it uses has an error of its own.
    Variable(String),
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::UnknownName(name) => write!(f, "nothing is called \"{name}\""),
            ErrorKind::UnknownUnit(name) => {
                write!(f, "\"{name}\" is not a unit; to multiply, write *")
            }
            ErrorKind::Syntax(text)
            | ErrorKind::Units(text)
            | ErrorKind::Arguments(text)
            | ErrorKind::Domain(text)
            | ErrorKind::Variable(text) => f.write_str(text),
        }
    }
}

/// An [`ErrorKind`] and where in the text it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExprError {
    /// What is wrong.
    pub kind: ErrorKind,
    /// The bytes of the text it is about.
    pub at: Range<usize>,
}

impl ExprError {
    fn new(kind: ErrorKind, at: Range<usize>) -> Self {
        ExprError { kind, at }
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for ExprError {}

impl From<ExprError> for String {
    fn from(e: ExprError) -> String {
        e.to_string()
    }
}

/// Finds what a name stands for: `None` if there is no such variable, and
/// an error's text if it has no value.
pub type Names<'a> = dyn Fn(&str) -> Option<Result<Quantity, String>> + 'a;

/// An expression that has been read, to work out more than once.
#[derive(Clone, Debug)]
pub struct Expr {
    root: Node,
}

impl Expr {
    /// Read `text`, with or without its leading `=`. `units` are units of
    /// the app's own (`Unit::new("px")`) to read besides the usual ones.
    ///
    /// # Errors
    ///
    /// If it does not read as an expression, or a unit is not known.
    /// Names are not looked up until [`eval`](Self::eval).
    pub fn parse(text: &str, units: &[Unit]) -> Result<Expr, ExprError> {
        parse::parse(text, units).map(|root| Expr { root })
    }

    /// Work it out, finding its variables with `names`.
    ///
    /// # Errors
    ///
    /// If a name is unknown or has no value, units do not go together, or
    /// a value is outside what an operation is defined for.
    pub fn eval(&self, names: &Names) -> Result<Quantity, ExprError> {
        value_of(&self.root, names)
    }

    /// The variables it refers to and where, in the order written.
    pub fn names(&self) -> Vec<(&str, Range<usize>)> {
        let mut found = Vec::new();
        self.root.visit(&mut |node| {
            if let Node::Name { name, at } = node {
                found.push((name.as_str(), at.clone()));
            }
        });
        found
    }

    /// The value, if it is only a number with or without a unit and a
    /// minus sign: what can be dragged as a slider can.
    pub fn literal(&self) -> Option<Quantity> {
        match &self.root {
            Node::Number { value, .. } => Some(value.clone()),
            Node::Negative { of, .. } => match of.as_ref() {
                Node::Number { value, .. } => Some(value.negated()),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Read `text` and work it out: [`Expr::parse`] and [`Expr::eval`].
///
/// # Errors
///
/// As those two.
pub fn eval(text: &str, units: &[Unit], names: &Names) -> Result<Quantity, ExprError> {
    Expr::parse(text, units)?.eval(names)
}

/// `text` with every mention of the variable `from` now `to`. Text that
/// does not read as an expression comes back as it is.
pub fn rename(text: &str, units: &[Unit], from: &str, to: &str) -> String {
    let Ok(expr) = Expr::parse(text, units) else {
        return text.to_string();
    };
    let mut out = text.to_string();
    // from the end, so the places before stay where they are
    let mut places = expr.names();
    places.sort_by_key(|(_, at)| std::cmp::Reverse(at.start));
    for (name, at) in places {
        if name == from {
            out.replace_range(at, to);
        }
    }
    out
}

/// `text` with a seed from `draw` in every `random` call that has none, so
/// that it gives the same number each time it is worked out. Text that
/// does not read as an expression comes back as it is.
pub fn freeze(text: &str, units: &[Unit], mut draw: impl FnMut() -> u32) -> String {
    let Ok(expr) = Expr::parse(text, units) else {
        return text.to_string();
    };
    // where each closing parenthesis is, and what goes before it
    let mut seeds = Vec::new();
    expr.root.visit(&mut |node| {
        if let Node::Call { name, args, at, .. } = node {
            if name == "random" && args.len() != 3 {
                let lead = if args.is_empty() { "0, 1, " } else { ", " };
                seeds.push((at.end - 1, format!("{lead}{}", draw() % 10_000)));
            }
        }
    });
    seeds.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut out = text.to_string();
    for (at, seed) in seeds {
        out.insert_str(at, &seed);
    }
    out
}

/// Whether `name` can name a variable: letters, digits and `_`, not
/// starting with a digit, and not a function or a constant.
///
/// # Errors
///
/// What to say to someone who typed it.
pub fn check_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let first = chars.next().ok_or("a variable needs a name")?;
    if first.is_ascii_digit() {
        return Err("a name cannot start with a digit".into());
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '_'))
    {
        return Err(match bad {
            ' ' => "a name cannot have spaces; use _".into(),
            bad => format!("a name cannot have \"{bad}\"; use letters, digits and _"),
        });
    }
    if FUNCTIONS.iter().any(|f| f.name == name) {
        return Err(format!("{name} is a function"));
    }
    if CONSTANTS.iter().any(|(n, ..)| *n == name) {
        return Err(format!("{name} is a constant"));
    }
    Ok(())
}

fn value_of(node: &Node, names: &Names) -> Result<Quantity, ExprError> {
    let fail = |kind, at: &Range<usize>| Err(ExprError::new(kind, at.clone()));
    let (result, at) = match node {
        Node::Number { value, .. } => return Ok(value.clone()),
        Node::Name { name, at } => {
            return match names(name) {
                Some(Ok(value)) => Ok(value),
                Some(Err(_)) => fail(ErrorKind::Variable(format!("{name} has an error")), at),
                None => match CONSTANTS.iter().find(|(n, ..)| n == name) {
                    Some((_, value, _)) => Ok(Quantity::number(*value)),
                    None => fail(ErrorKind::UnknownName(name.clone()), at),
                },
            }
        }
        Node::Negative { of, .. } => return Ok(value_of(of, names)?.negated()),
        Node::Binary {
            op,
            left,
            right,
            at,
        } => {
            let (a, b) = (value_of(left, names)?, value_of(right, names)?);
            let result = match op {
                Op::Add => a.plus(&b),
                Op::Subtract => a.minus(&b),
                Op::Multiply => a.times(&b),
                Op::Divide => a.over(&b),
                Op::Modulo => a.modulo(&b),
                Op::Power => a.to_power(&b),
            };
            (result, at)
        }
        Node::Call { name, args, at } => {
            let args = args
                .iter()
                .map(|arg| value_of(arg, names))
                .collect::<Result<Vec<_>, _>>()?;
            (functions::call(name, &args), at)
        }
    };
    match result {
        Ok(value) if value.value().is_finite() => Ok(value),
        Ok(_) => fail(
            ErrorKind::Domain("the result is too large".into()),
            at,
        ),
        Err(kind) => fail(kind, at),
    }
}

#[cfg(test)]
mod tests;
