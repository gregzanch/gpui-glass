# Units

A `Unit` says what a field's number means. The field writes the value with it, and reads other units back when they are typed: "12 cm" in a millimeter field is 120, and "12 kg" is refused.

```rust
use gpui_glass::units::{Prefix, Unit};
use gpui_glass::widgets::{NumberField, SliderSpec};

// the model holds millimeters
let width = SliderSpec::with_unit(0.0, 300.0, Unit::METER.milli());

// the model holds meters, and the field picks the prefix: 0.0125 is "12.5 mm"
let length = NumberField::with_unit("length", "", 0.0125, Unit::METER.auto());

// the model holds meters and the field always shows kilometers
const DEPTH: Unit = Unit::METER.show(Prefix::Kilo);
# let _ = (width, length, DEPTH);
```

A number typed without a unit is in the unit the field shows. Ranges, steps and drag speeds are in the unit your model holds.

## Ready units

| Kind | Constants |
| --- | --- |
| SI | `METER`, `SECOND`, `HERTZ`, `GRAM`, `KILOGRAM`, `PASCAL`, `NEWTON`, `JOULE`, `WATT`, `VOLT`, `AMPERE`, `KELVIN` |
| Angles | `DEGREE`, `RADIAN`, `RADIANS_AS_DEGREES` (the model holds radians, the field shows degrees) |
| Ratios | `PERCENT`, `FRACTION_AS_PERCENT` (the model holds 0.5, the field shows 50%), `DECIBEL` |
| None | `NUMBER` |

Some read other units as well: a length reads `in`, `ft` and `mil`, a time reads `min` and `h`, a frequency reads `rpm`.

## Your own

Units are constants, built up by methods:

```rust
use gpui_glass::units::Unit;

const SOUND_SPEED: Unit = Unit::new("m/s").decimals(0);
const CAPACITANCE: Unit = Unit::si("F").auto();
const THICKNESS: Unit = Unit::si("m").milli().also(&[("in", 0.0254)]);

assert_eq!(SOUND_SPEED.format(1482.4), "1482 m/s");
assert_eq!(CAPACITANCE.format(4.7e-9), "4.7 nF");
assert_eq!(THICKNESS.parse("1 in"), Ok(25.4));
```

| Method | What it does |
| --- | --- |
| `Unit::new("px")` | A unit without prefixes |
| `Unit::si("V")` | A unit that takes every SI prefix, from yocto to yotta |
| `.nano()` to `.giga()`, `.prefix(p)` | The model holds the value with this prefix |
| `.show(p)` | Show this prefix, whatever the model holds |
| `.auto()`, `.auto_between(a, b)` | Show the prefix that keeps the number between 1 and 1000 |
| `.also(&[(symbol, factor)])` | More units to read, each with how many of this unit it is |
| `.scaled(factor)` | The model's number times the factor is in this unit |
| `.decimals(n)`, `.up_to(n)`, `.digits(n)` | Exactly n decimals, at most n, or n significant digits |
| `.tight()` | No space before the symbol: 90°, 50% |
| `.shorthand()` | Read a prefix typed alone, as in circuit tools: 4.7k, 100n |

`.also` counts in the unit without a prefix, so an inch is 0.0254 even in a millimeter field.

## Outside a field

`unit.format(value)` writes a value with its unit and `unit.parse(text)` reads one, with an error that says what was wrong. A field that takes a closure instead of a `Unit` ignores a unit that is typed.
