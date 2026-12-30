# gpui-glass-figcraft reference

Found by building the gpui-glass library with the offline FigCraft (0.21, `offline` branch). Its own documentation is `docs/cli.md` for the tool and `docs/mcp.md`, section "Conventions agents must know", for what every property means; the commands are the same ones.

## Running

| Command | Does |
| --- | --- |
| `$F info FILE [--json]` | Pages, boards, counts, missing fonts, characters a font lacks |
| `$F run SCRIPT` | Runs a script on a new document; prints results, saves nothing |
| `$F run SCRIPT --in FILE` | The same on a file, for reading |
| `$F run SCRIPT --in FILE --out FILE --in-place` | Changes the file |
| `$F render FILE --page NAME -o OUT.png [--scale N]` | A whole page with its background |
| `$F export FILE --page NAME --node "NAME or id" -o OUT.png [--scale N]` | One layer, on a transparent ground: export a frame that has a fill, or light text shows on white. The picture grows by the shadows that reach past it |
| `$F diff A B` | Counts that differ between two files, exit 1 if any. Equal counts do not prove equal files |
| `$F commands [ID...] [--filter TEXT]` | Commands and their parameters |

A script is a JSON array of `{"command", "params", "as"?}` or one object a line (`.jsonl`; `//` lines are comments). `--automation-read-root DIR` and `--automation-write-root DIR` keep a run inside folders.

## Layers

```json
{"command": "node.create", "as": "chip", "params": {
  "type": "frame", "name": "chip button", "height": 28,
  "props": {"layout": "horizontal", "paddingHorizontal": 12, "mainAlign": "center", "crossAlign": "center",
            "sizingH": "hug", "cornerRadius": 14, "fill": {"$var": "Theme/surface/chip"}},
  "children": [{"type": "text", "name": "label", "text": "Apply",
                "props": {"textStyle": "Small medium", "fill": {"$var": "Theme/text/ink-2"}}}]}}
```

- New layers go on the current page: `page.select` first, or give a `parent`.
- `children` builds a whole tree in one step. Its ids are `{"$ref": "chip", "field": "children/0/id"}`.
- A new frame is white. Give it `"fills": []` for none.
- **Auto layout**: `layout` `horizontal`, `vertical` or `grid`; `gap`; `padding`, `paddingHorizontal`, `paddingLeft`...; `mainAlign` `min`, `center`, `max`, `spaceBetween`; `crossAlign`; `wrap` with `crossGap`. `sizingH`/`sizingV` are `fixed`, `hug` or `fill`; `absolute: true` takes a child out of the flow.
- An inside stroke takes up space like a gpui border. `strokesIncluded: false` draws it over the padding instead; the gpui-glass library is built that way.
- **Stroke**: `strokeWeight`, `strokeAlign` (`inside`, `center`, `outside`), `strokeCap`, `strokeJoin`, `dashes`.
- **Corners**: `cornerRadius`, or `topLeftRadius` and the rest. `cornerSmoothing` (0 to 1) is `CornerStyle::smoothing`: a squircle is smoothing 1 and the radius times 4/3.
- **Effects**: `"effects": [{"type": "dropShadow", "color": "#00000073", "offset": [0, 24], "radius": 60}, {"type": "backgroundBlur", "radius": 18}]`, or the library's `"effectStyle": "Glass panel"`. Give glass a translucent fill, or the blur does not show.
- **Gradient**: `{"type": "linearGradient", "from": [0, 0.5], "to": [1, 0.5], "stops": [{"position": 0, "color": "#0C102E"}, ...]}` in `fills`; points are 0..1 of the layer. `radialGradient` adds `width`, the end of its second radius.
- **Vector**: `"type": "vector", "path": "M9 3H15..."`. The path keeps its own coordinates, so with `x` and `y` 0 it lands where the data says. `"closed": false` for a stroke that is not an area. Holes work: put the subpaths of a glyph in one `path`.

## Text

- `fontFamily`, `fontStyle` (`Regular`, `Medium`, `SemiBold`, `Bold Italic`), `fontSize`, `lineHeight` in px, `textCase: "upper"`. A text without a width hugs its content; with one it wraps.
- **A text style's case is `case`, not `textCase`**, in `style.create`: `{"type": "text", "name": "Eyebrow", "value": {"fontFamily": "Geist", "fontStyle": "Medium", "fontSize": 11, "lineHeight": 17.8, "case": "upper"}}`. Unknown keys in a style's `value` are ignored without a word, so read the style back.
- **Several styles in one text**: a `node.set` per run with `start` and `end` (the end is not included) in `props`: `{"start": 7, "end": 11, "fontStyle": "Bold", "textFills": ["#C0A8FF"]}`.
- A run's color cannot be bound to a variable. Bind the layer's `fill` to the color most of the text has and give only the other runs a `textFills`; under another theme those stay as they are.
- A run has no background: put highlighted words in a small filled frame beside the text.
- Geist has no `⌘ ⇧ ✓` and Geist Mono no `☐ ☑ ▾ Δ`. The warnings about them are expected; the app draws them in a fallback font too.

## Variables and styles

```jsonl
{"command": "variable.createCollection", "params": {"name": "Theme", "modes": ["Midnight", "Ember"]}}
{"command": "variable.create", "params": {"collection": "Theme", "name": "core/accent", "type": "color", "values": {"Midnight": "#9D8CFF", "Ember": "#FF9D5C"}}}
{"command": "variable.set", "params": {"variable": "core/accent", "mode": "Ember", "value": "#FFA25C"}}
{"command": "variable.bind", "params": {"ids": [12], "field": "cornerRadius", "variable": "Metrics/radius/control"}}
{"command": "variable.setMode", "params": {"ids": [12], "collection": "Theme", "mode": "Ember"}}
{"command": "style.bind", "params": {"style": "Glass panel", "field": "effects/0/color", "variable": "surface/shadow"}}
```

- A `/` in a name makes a folder. `$var` and `variable.bind` take `Collection/name` (or the bare name, when only one variable has it); `style.bind` and `variable.set` take the bare name alone.
- Bind the first paint with `$var`, another with `variable.bind` and `fills/1/color`, an effect with `effects/0/color`.
- A variable's own alpha is used, so `Theme/surface/chip` is already white at 6 %.
- Setting a bound value by hand (`node.set` with a new radius) unbinds it.

## Components

```jsonl
{"command": "node.create", "as": "a", "params": {"type": "component", "name": "State=Default", "...": "..."}}
{"command": "component.addVariant", "as": "b", "params": {"id": {"$ref": "a"}, "property": "State", "value": "Hover"}}
{"command": "component.properties", "as": "p", "params": {"id": {"$ref": "b"}}}
{"command": "node.set", "params": {"ids": [{"$ref": "p", "field": "set"}], "props": {"name": "Chip button", "layout": "horizontal", "gap": 16, "padding": 16, "wrap": true}}}
{"command": "component.addProperty", "params": {"id": {"$ref": "p", "field": "set"}, "name": "Label", "type": "text", "default": "Apply", "layer": {"$ref": "a", "field": "children/0/id"}}}
```

- Variants are components named `Property=value, Other=value` in one set. `component.combineVariants {ids}` makes a set of components that are already named that way, in place.
- Add a text property to the set, once it is one, and bind the same layer of every other variant with `component.bindProperty {layer, property, field: "characters"}`.
- Bind one layer of a component to a text property. With two, an instance shows the same text in both: the library's panels have `Label`, `Label 2`, `Value`, `Value 2`.
- `instance.create {component, parent}` takes the set's top left variant; `instance.setProperties {ids, properties}` switches variants and sets texts.
- An icon at another size: `transform.scale {ids, factor}` (16 pt from 24 is 0.6667) scales the stroke with it. Setting `width` and `height` keeps the stroke at 1.7.
- The dashed purple outline of a component set is FigCraft's own; it is not in instances.

## Libraries

- `library.publish {description}` in the library file, in the script that made the change, before the file is saved. With nothing new to publish it is refused, and a refused step fails the whole script: leave it out when only a mockup or a note on a board changed.
- In a file that uses it: `library.list {"assets": true}` shows what there is, `library.updates` what is new, `library.acceptUpdates` takes it. The copies in the file still draw when the library file is gone.
- The library's components and variables are read only there. Change them in the library file.

## Errors

| Message | Cause |
| --- | --- |
| `the following required arguments were not provided: --out <FILE>` | `--in-place` without `--out`. Name the same file twice. |
| `the script's document changes were rolled back` | One step failed and nothing was saved. The line before says which step and why. |
| `unknown field ...; valid keys: ...` | A wrong name in `fields`. The message lists the right ones. |
| `no such variable` | `Collection/name` in `style.bind` or `variable.set`, which take the bare name, or a misspelled one. |
| `missing font "Geist"` from `info` | The font is not installed: text sizes and wrapping are a stand-in's. Install it before measuring or rendering. |
