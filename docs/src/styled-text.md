# Styled text, code and math

![Styled text, code blocks and formulas](images/text.webp)

## Styled text

`RichText` is text with some words in another style. Build it by hand, read it from markup, or style one string:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
div()
    .child(
        RichText::new()
            .text("Runs are ")
            .bold("not")
            .text(" saved until you press ")
            .code("Export")
            .text("."),
    )
    .child(RichText::markup(
        "The ==peak== is at *f* = $\\frac{1}{2\\pi\\sqrt{LC}}$, ~~not~~ **near** it.",
    ))
    .child(widgets::caption("Unsaved".italic(), cx))
# }
```

It takes the size, color and font of the text around it, and wraps as text does.

Labels, captions, notes, badges, buttons, table cells and section titles take a `RichText` where they take a string. Panel titles and tabs, the toolbar, tree rows, dropdown and segment names and a plot's texts take plain strings only.

### Markup

| Written | Shown |
| --- | --- |
| `**bold**` or `__bold__` | Bold |
| `*italic*` or `_italic_` | Italic |
| `***both***` | Bold italic |
| `~~gone~~` | Struck out |
| `==marked==` | Highlighted |
| `++under++` | Underlined |
| `` `code` `` | Monospace on a chip |
| `$x^2$` | Math in the line |
| `$$x^2$$` | Math on a line of its own |
| `\*`, `\$` | The character itself |

Only `RichText::markup` reads markup. A plain string given to a label shows as it is, so a file name with a `*` in it is safe. `2 * 3`, `snake_case`, `$5 or $10` and a mark that is never closed stay plain text.

## Code

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(source: &'static str) -> impl IntoElement {
CodeBlock::new("snippet", source)
    .language("rust")
    .title("wave.rs")
    .line_numbers()
    .highlight_lines(5..=6)
    .max_height(240.0)
# }
```

- `language` takes a name (`"rust"`), a short name (`"py"`) or a file extension (`"tsx"`). More than 150 are known, and `code::languages()` lists them. An unknown one shows as plain text.
- `line_numbers_from(120)` numbers part of a file. `highlight_lines` goes by the numbers shown.
- `bare()` leaves out the header, with the names and the copy button.
- The text can be selected. Long lines scroll sideways and never wrap.
- `colors(..)` takes a `CodeColors` of your own. `code::highlight` gives the colored pieces alone, for text you draw yourself.

## Math

```rust,no_run
# use gpui_glass::prelude::*;
# fn f() -> impl IntoElement {
div()
    .child(Math::inline(r"E = mc^2"))
    .child(Math::display(r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}"))
# }
```

For a formula inside a sentence use `RichText`, which puts words and formulas on one baseline.

It reads the LaTeX math that [KaTeX](https://katex.org/docs/supported) does: fractions, roots, sums, integrals, matrices, `cases`, `aligned`, accents, the math alphabets, `\text`, `\color`, and `\newcommand` within one formula. There are no packages, so no `\ce`, `\SI` or `tikzcd`, and no `\label` or `\ref`.

A formula that does not parse shows as it was written, in the danger color. To check one first:

```rust
use gpui_glass::math::Formula;

assert!(Formula::parse(r"\frac{1}{2}", false).is_ok());

let error = Formula::parse(r"\frac{1}{2", false).err().expect("a brace is missing");
assert!(!error.message().is_empty());
```

Formulas and `RichText` cannot be selected or copied.

## Leave them out

Code colors and math are the Cargo features `code` and `math`, on by default. To build without the crates and fonts behind one, name the other:

```toml
gpui-glass = { version = "1.0", default-features = false, features = ["code"] }
```

Without `code`, a `CodeBlock` shows its text in one color. Without `math`, there is no `Math`, and a `$` is a dollar sign.
