# Widget catalog

`assets/widgets.json` in the repository lists every widget of the crate for a program to read: its name, its properties, its variants and the Rust that makes it. A design tool can offer the widgets from it, and a coding agent can turn a design back into code without guessing from a picture.

It is written from the source, so the code decides what it says. An app has the same text for the version it was built with:

```rust
let catalog: &str = gpui_glass::catalog::JSON;
# assert!(catalog.contains("split-button"));
```

## One widget

This is the [split button](split-button.md), shortened:

```json
{
  "id": "split-button",
  "name": "Split button",
  "group": "buttons",
  "kind": "element",
  "rust": {
    "path": "gpui_glass::widgets::SplitButton",
    "source": "src/widgets/split_button.rs"
  },
  "make": [
    { "name": "new", "code": "SplitButton::new(id, label, on_click)", "args": ["id", "label", "on_click"] }
  ],
  "props": [
    { "name": "label", "kind": "text", "styled": true, "required": true, "argument_of": ["new"] },
    { "name": "item", "kind": "call", "repeats": true, "method": ".item(label, on_click)",
      "args": [{ "name": "label", "kind": "text" }, { "name": "on_click", "kind": "action", "gives": [] }] },
    { "name": "disabled", "kind": "boolean", "default": false, "method": ".disabled(disabled)" }
  ],
  "variants": [
    { "name": "disabled", "default": "false", "values": [
      { "name": "false", "code": ".disabled(false)" },
      { "name": "true", "code": ".disabled(true)" }
    ] }
  ],
  "states": ["hover", "focus", "open"],
  "example": "SplitButton::new(\"merge\", \"Merge\", |_, _| { /* merge */ })\n    .item(\"Rebase and merge\", ..)"
}
```

To write the call, start with the `code` of a `make`, fill in its arguments, and add the `method` of each property that is set. The names are those of the [prelude](getting-started.md), which `prelude` at the top of the file holds as a line of Rust. Where a name is not in it, `import` has the line to add.

## The fields

| Field | What it is |
| --- | --- |
| `id` | The widget's name for good. Keep this one in a file: it stays when the Rust name changes |
| `kind` | `element` stands on its own. `part` is handed to another widget, named in `part_of`. `entity` is made with `cx.new` and kept in the view, and `updates` lists what changes it later |
| `rust` | Its path, the file it is written in, the `feature` it needs, and the pages about it |
| `make` | The functions that make one |
| `props` | What can be set. The `required` ones have to be given |
| `variants` | How it can look by what the code says. Each value has its code, empty for what is there when nothing is written |
| `states` | How it can look by what the user does: `hover`, `focus`, `open`, `dragging`, `editing`, `chosen`. There is no code to write for these |
| `example` | One use of it, complete with the prelude. The tests compile and draw every one |

A property's `kind` says what fills it in:

| Kind | Takes |
| --- | --- |
| `id` | A name that is unique among its neighbors |
| `text` | Words. With `styled`, [styled text](styled-text.md) too |
| `boolean`, `number`, `integer`, `color`, `icon` | One of those |
| `flag` | Nothing: calling the method switches it on |
| `choice` | One of `options`, each with its code |
| `element` | Any element |
| `part` | One of the widgets named in `of` |
| `list` | Several of what `of` names, a kind or widgets |
| `call` | The several arguments in `args` |
| `action` | A closure that hears of a change. `gives` has what it is called with, before the window and the app |
| `function` | A closure that gives something back, such as a number's text |
| `entity`, `data` | A value of the type in `rust` |

`repeats` marks a method that adds one more each time. `optional` marks a value that is wrapped in `Some`.

`format` is 1. It grows if a change would break a program that reads the file; new fields alone do not change it, so skip the ones you do not know.

## What it leaves out

Colors, sizes and spacing are in the [theme](theme.md), and the drawn shapes in the [design library](design-library.md). Plain boxes are gpui's own `div()`, with its flex and grid methods, and are not listed. Neither are the models some widgets show, such as `Curve` or `Timeline`: a property that takes one names its type.

## Keeping it up to date

A test compares the file with the source and fails when it is behind. Write it again with:

```bash
GLASS_WRITE_CATALOG=1 cargo test --features test-support --test catalog
```

A new widget also needs an entry in `tests/catalog/entries.rs`, a use in `tests/catalog/examples.rs` and its id in `tests/catalog/ids.txt`. The tests name what is missing.
