# Expression language

What a field reads after `=`, and what a variable's value can be. See [Expressions and variables](../expressions.md) for how they are used.

## Operators

From the tightest to the loosest:

| Operator | Meaning |
| --- | --- |
| `( )` | Grouping |
| `^` | Power. Groups to the right: `2^3^2` is 512 |
| `-x`, `+x` | Sign. Looser than a power: `-2^2` is -4 |
| `*`, `/`, `%` | Times, divided by, and what is left after dividing. `a % b` has the sign of `b` |
| `+`, `-` | Plus and minus |

A product needs its `*`: `2*pi`, not `2pi`.

## Constants

| Name | Value |
| --- | --- |
| `pi` | Half a turn in radians, 3.14159... |
| `tau` | A whole turn in radians, 6.28318... |
| `e` | The base of natural logarithms, 2.71828... |

## Functions

| Function | Gives |
| --- | --- |
| `abs(x)` | The size of x without its sign |
| `acos(x)` | The angle whose cosine is x |
| `asin(x)` | The angle whose sine is x |
| `atan(x)` | The angle whose tangent is x |
| `avg(a, b, ..)` | The average |
| `ceil(x)` | Up to a whole number, in the unit x is written in |
| `cos(angle)` | Cosine; a plain number is in radians |
| `cosh(x)` | Hyperbolic cosine |
| `exp(x)` | e to the power x |
| `floor(x)` | Down to a whole number, in the unit x is written in |
| `ln(x)` | Natural logarithm |
| `log(x, base)` | Logarithm to base 10, or to the base given |
| `max(a, b, ..)` | The largest |
| `mean(a, b, ..)` | The average |
| `min(a, b, ..)` | The smallest |
| `mod(a, b)` | What is left of a after dividing by b |
| `random(lo, hi)` | A random value, drawn when it is entered |
| `round(x, places)` | To a whole number or to decimal places, in the unit x is written in |
| `sign(x)` | -1, 0 or 1 |
| `sin(angle)` | Sine; a plain number is in radians |
| `sinc(x)` | sin(pi x) / (pi x) |
| `sinh(x)` | Hyperbolic sine |
| `sqrt(x)` | Square root |
| `sum(a, b, ..)` | Everything added up |
| `tan(angle)` | Tangent; a plain number is in radians |
| `tanh(x)` | Hyperbolic tangent |

`log(x)` without a base is base 10. `random()` without arguments is between 0 and 1. `round(x)` without places gives a whole number.

A random value is drawn once, when the text is entered, and a seed is written into it: `random(0, 1, 4821)`. That keeps the value the same each time the field is worked out. Take the seed out to draw again.

## Units

A unit goes right after a number: `32 Hz`, `5mm`, `30 deg`, `50%`. These are read:

| Kind | Units |
| --- | --- |
| Length | `m`, `in`, `ft`, `mil` |
| Mass | `g` |
| Time | `s`, `min`, `h` |
| Frequency | `Hz`, `rpm` |
| Angle | `rad`, `deg` or `°`, `turn` |
| Force, energy, power | `N`, `J`, `W` |
| Pressure | `Pa`, `bar`, `atm`, `psi` |
| Electrical | `A`, `V`, `C`, `Ω` or `ohm`, `S`, `F`, `H`, `Wb`, `T` |
| Temperature, amount, light | `K`, `mol`, `cd` |
| Ratio | `%`, `dB` |

SI units take every prefix from yocto to yotta: `kHz`, `mm`, `µs` or `us`. The others, such as `in`, `min` and `bar`, take none.

A compound unit is written without spaces: `9.81 m/s^2`, or `4 N·m` with a middle dot. So `6 m/s` is a speed, and `6 m / s` divides six meters by a variable called `s`. A `*` always multiplies: write newton meters without the dot as `4 N * 1 m`.

Degrees Celsius and Fahrenheit are not read, because they do not start at zero.

## How units combine

- Multiplying and dividing combine them: `5 V * 2 A` is 10 W and `1 / 32 Hz` is 31.25 ms.
- Adding and comparing need the same kind: `3 m + 2 s` is refused.
- A power needs a plain number: `(3 m)^2` is an area.
- Radians count as plain numbers where that cannot mislead: `atan(1) + pi/2` works. `30 deg + 5` is refused, because the 5 could be either.
- A plain result in a field is in the unit the field shows.

## Names

A variable's name starts with a letter or `_` and goes on with letters, digits and `_`. It cannot be the name of a function or a constant. Upper and lower case differ.

A name is always a variable, and a unit only ever follows a number. A variable called `m` and the unit in `5 m` do not get in each other's way.

## Examples

These run with the project's tests:

```rust
use gpui_glass::expr::{eval, Quantity};

// the only variable here is s = 2
let names = |name: &str| (name == "s").then(|| Ok(Quantity::number(2.0)));
let text = |t: &str| eval(t, &[], &names).map(|q| q.to_string());
let is = |t: &str, expected: &str| assert_eq!(text(t).as_deref(), Ok(expected), "{t}");

is("=5 + 2*6", "17");
is("2^3^2", "512");
is("-2^2", "-4");
is("7 % 3", "1");
is("-7 % 3", "2");
is("5 V * 2 A", "10 W");
is("1 / 32 Hz", "31.25 ms");
is("12 cm + 5 mm", "12.5 cm");
is("6 m / s", "3 m");
is("(3 m)^2", "9 m\u{b2}");
is("50% * 8 m", "4 m");
is("round(2.345, 2)", "2.35");
is("sinc(0)", "1");

assert!(text("6 m/s").is_ok());
assert!(text("9.81 m/s^2 * 2 kg").is_ok());
assert!(text("4 N\u{b7}m").is_ok());
assert!(text("4 N * 1 m").is_ok());
assert!(text("atan(1) + pi/2").is_ok());

assert!(text("3 m + 2 s").is_err());
assert!(text("30 deg + 5").is_err());
assert!(text("20 \u{b0}C").is_err());
assert!(text("2pi").is_err());
assert!(text("2 m^s^").is_err());
```
