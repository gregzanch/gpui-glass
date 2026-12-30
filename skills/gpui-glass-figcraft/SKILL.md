---
name: gpui-glass-figcraft
description: Build and maintain FigCraft (.figcraft) design files for apps made with gpui, gpui-kit or gpui-glass - component libraries, tokens as variables, themes, and mockups that match the coded result. Works offline on the file itself through figcraft-cli, with no plugin, server or open window. Use when asked to create, update, render or read a FigCraft or .figcraft file, to mock up a gpui UI, or when a change to a gpui-glass component, token or icon has to be mirrored in its design library.
---

# gpui-glass-figcraft

FigCraft is a design app with Figma's model: frames with auto layout, components with variants, variables with modes. Everything it can do is a command, and `figcraft-cli` runs commands on a `.figcraft` file with no window open. That is all this skill uses: no plugin, no server, no network.

## Setup, once

Find the command line tool and call it `$F` below:

```sh
F=$(command -v figcraft-cli || echo /Applications/FigCraft.app/Contents/MacOS/figcraft-cli)
$F --version
```

If neither is there, build it from the offline fork (Rust needed):

```sh
git clone -b offline https://github.com/gregzanch/figcraft
cd figcraft && cargo build --release -p figcraft-cli    # target/release/figcraft-cli
```

Install the fonts the app uses, or text is measured and drawn in a stand-in (gpui-glass: Geist and Geist Mono, in its `assets/fonts`). `$F info FILE` names every missing font.

## The loop

1. Look at what is there: `git log -- FILE`, then `$F info FILE` for the pages and their boards. Another person or session may have changed it; never rebuild a page you have not read.
2. Find the layers to change and read them, with a script that only reads (no `--out`): see [Reading](#reading).
3. Write the change as a script, taking sizes, radii, colors and type from the source code, not from a guess: see [Matching the code](#matching-the-code).
4. Run it on the file. It is one undo step, all or nothing: if a step fails, nothing is saved and the exit code is 1.

   ```sh
   $F run edit.jsonl --in FILE --out FILE --in-place
   ```

   All three options are needed; `--in-place` alone is an error. Read the output: one JSON line per step, then `warning:` lines.
5. Look: `$F render FILE --page Widgets -o /tmp/page.png`, or one frame at 2x with `$F export FILE --page Mockups --node "Widgets example" --scale 2 -o /tmp/frame.png`. Then read the PNG and compare it with a screenshot of the real app.
6. Commit the `.figcraft` file with the code change it mirrors.

A FigCraft window that has the file open loads the new version by itself, unless it holds unsaved changes. Then it says that the file changed on disk: ask the person to save or discard theirs first, and never write over a file they are editing.

## Reading

```jsonl
{"command": "page.select", "params": {"index": 2}}
{"command": "node.find", "params": {"name": "slider row", "limit": 5}}
{"command": "node.get", "params": {"id": 2108, "depth": 4, "outline": true}}
{"command": "component.list"}
{"command": "variable.list"}
{"command": "style.list", "params": {"type": "text"}}
```

- `node.find` searches the current page (`page.select` first), or under `root`. A layer id is good on any page and stays the same between runs.
- `node.get` with `outline` gives ids, names, types and text; without it, everything, or the keys named in `fields`.
- `$F commands ID...` prints a command's parameters and `$F commands --filter TEXT` finds one. Look there before guessing a name: an unknown parameter fails the script.

## Rules that save hours

- **Bind colors to variables**: `"fill": {"$var": "Theme/core/accent"}`, the same for `stroke`. A plain hex color does not follow the theme.
- **Colors are `#RRGGBB` or `#RRGGBBAA`**, alpha last: white at 6 % is `#FFFFFF0F`.
- **Use auto layout for everything** (`layout`, `gap`, `padding`, `sizingH`, `sizingV`), so nothing needs hand-computed positions.
- **Place copies as instances** (`instance.create`), not as copied layers, so a change to the component reaches them.
- **A text style wins over text properties in the same step.** Set what differs in a later step.
- **Name steps with `"as"`** and use `{"$ref": "name"}` for the id a step returned. Do not count ids.
- **Publish after changing a component, style or variable** (`library.publish`, in the same script): files that use this one as a library see only what was published.

REFERENCE.md has working recipes for each of these, and what the command line does not say.

## Matching the code

A design library is only useful if a mockup looks like the app. For gpui-glass the values live in:

| What | Where |
| --- | --- |
| Colors, radii, spacing, text sizes, theme presets, densities | `src/theme.rs` (`Palette`, `Metrics`, the layout constants, `ThemePreset`) |
| Glass surface (fill, border, blur, shadow) | `src/glass.rs` |
| Control sizes and states | the module of the control (`src/widgets/`, `src/toolbar.rs`, `src/controls.rs`, `src/feedback.rs`, ...) |
| Icons | `src/icons.rs`: 24-unit SVG bodies, usable as a vector's `path` |

- One color variable per palette token, one mode per preset; store alpha tokens with their alpha. One number variable per layout constant, one mode per density.
- One text style per size and weight in use.
- Controls drawn by gpui-component (switch, checkbox, text input) have no constants in the crate: measure them from a screenshot of the app at 2x.
- Take the reference screenshot without stealing focus: `GLASS_SCREENSHOT=out.png cargo run --features test-support --example widgets`, or the gpui-glass-verify skill.
- When a component, token or icon changes in code, make the same change to its component, variable or style in the file, in the same task.

## The gpui-glass library

`assets/gpui-glass.figcraft` in the gpui-glass repository: pages Foundations, Icons, Widgets, Panels and Toolbar, Feedback and Data, Mockups. Its variables are the `Theme` collection (a mode per color preset) and `Metrics` (Comfortable, Compact). It is published as a local library, so an app's own design file can use its components and follow their updates:

```jsonl
{"command": "library.add", "params": {"path": "/path/to/gpui-glass/assets/gpui-glass.figcraft"}}
{"command": "node.create", "as": "win", "params": {"type": "frame", "name": "Main window", "width": 900, "height": 600, "props": {"fills": ["#07080C"], "clip": true}}}
{"command": "library.setVariableMode", "params": {"ids": [{"$ref": "win"}], "library": "gpui-glass", "collection": "Theme", "mode": "Ember"}}
{"command": "library.place", "as": "save", "params": {"library": "gpui-glass", "component": "Split button", "x": 100, "y": 60}}
{"command": "instance.setProperties", "params": {"ids": [{"$ref": "save"}], "properties": {"Label": "Export", "State": "Hover action"}}}
```

Run it with `$F run app.jsonl --out app.figcraft` (no `--in`: a new document). `library.place` centers the instance on the point, inside the frame that is there.
