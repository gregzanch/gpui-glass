# Expressions and variables

> [!NOTE]
> Named variables, `.formula(..)` and the `expr` module are newer than version 0.2.0. Until the next release, take them from the [repository](getting-started.md#add-it-to-a-project).

Every slider and number field reads an expression typed after `=`:

```text
=5 + 2*6
=sqrt(2) * 3 mm
=1 / 32 Hz
```

By itself, a field works the expression out once and keeps the number. It can also keep the expression, and it can use variables that the user names, as parameters do in a CAD program.

![The variables list beside fields that use it](images/variables.webp)

## Keep the expression

Store the text beside the value, hand it to `.formula(..)`, and let `SliderEdit::store` write both:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::widgets::SliderEdit;

struct Main {
    cutoff: f64,
    cutoff_text: Option<String>,
}

# impl Main {
# fn f(&self, cx: &mut Context<Self>) -> impl IntoElement {
SliderRow::new(
    "cutoff",
    "Cutoff",
    self.cutoff,
    SliderSpec::with_unit(20.0, 100_000.0, Unit::HERTZ),
)
.formula(self.cutoff_text.clone())
.on_change(cx.bind(|main, edit: SliderEdit| edit.store(&mut main.cutoff, &mut main.cutoff_text)))
# }}
```

`NumberField` has the same method. A field that keeps an expression:

- **Is locked.** Its rail is dimmed, and dragging and the arrows do nothing. Click the value to edit the expression, or type a plain number to unlock it.
- **Follows its variables.** When one changes, the field reports the new value through `on_change`. A field that is not on screen catches up when it is next drawn.
- **Survives a rename.** Renaming a variable changes the text of the fields that use it.
- **Says what is wrong.** An expression that has no value any more turns red and explains why on hover. The last value stays.

> [!IMPORTANT]
> A field reports a new value only while it is drawn. If a value matters when its panel is closed, work it out where you use it, with `variables::get(cx).eval_in(text, Some(&unit))`.

## Variables

The app has one list of variables. Fill it, show it and save it like this:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::variables::Variables;

# fn store(_: String) {}
fn start(saved: &str, cx: &mut App) {
    // from the last run, or a first list
    variables::change(cx, |v| match Variables::from_pref(saved) {
        Some(kept) => *v = kept,
        None => {
            v.add("f", "32 Hz", "Lowest note").ok();
            v.add("c", "343 m/s", "Speed of sound").ok();
            v.add("wavelength", "c / f", "").ok();
        }
    });
    variables::observe(cx, |v, _| store(v.to_pref())).detach();
}

// in a panel's body
fn list() -> impl IntoElement {
    VariablesPanel::new("variables")
}
```

In the panel, the user:

- **Double clicks a cell** to type in it, or reaches it with Tab.
- **Drags a plain number** sideways to change it, with the same keys for fine and coarse as [any number](numbers.md#using-them).
- **Types an expression** as a value, with or without the `=`. A variable can use others. One that would lead back to itself is refused.

While an expression is typed, in the panel or in a field, matching names are offered with their values. Tab takes the highlighted one, Up and Down choose, and Escape closes the list.

### From code

| Call | What it does |
| --- | --- |
| `variables::get(cx)` | The list as it is now |
| `variables::change(cx, f)` | Change it. Every field that uses a changed variable follows |
| `variables::observe(cx, f)` | Hear of each change |
| `v.add(name, expression, note)` | A new variable |
| `v.find(name)`, `v.value(id)` | Look one up, and its value |
| `v.set_expression(id, text)`, `v.rename(id, name)`, `v.remove(id)` | Change one |
| `v.eval(text)`, `v.eval_in(text, unit)` | Work a text out with these variables |
| `v.with_units(units)` | Units of your own that expressions may use |

`Variables` is `Clone` and `PartialEq`, so it can be part of the state an [undo history](history.md) keeps.

## Values carry their units

`32 Hz` is a frequency, and stays one through the arithmetic. `1/f` is a time, volts times amperes are watts, and `3 m + 2 s` is refused. A result of the wrong kind for its field is refused too. A plain number is taken in the unit the field shows.

A unit belongs to the number right before it. A name on its own is always a variable, so you can call one `m` or `s`.

The [expression language](reference/expressions.md) lists every operator, function and unit.

## Without a field

`expr::eval` works out a text by itself. It touches nothing of gpui:

```rust
use gpui_glass::expr::{eval, Quantity};
use gpui_glass::units::Unit;

let names = |name: &str| (name == "n").then(|| Ok(Quantity::number(4.0)));
assert_eq!(eval("=2^n", &[], &names).unwrap().value(), 16.0);

let period = eval("1 / 32 Hz", &[], &names).unwrap();
assert_eq!(period.in_unit(&Unit::SECOND.milli()), Ok(31.25));
```

## A language of your own

An app that already has an expression language gives it to a field with `.expression(current, parse)` in place of `.formula(..)`. `parse` turns the text into a number in the field's unit, or an error to show.
