# gpui-glass-lunacy reference

Found by experiment against Lunacy 16.0 on macOS. `documentation` `free_format` (an MCP tool) has the documented part of the layer format; this file has the rest.

## Calling the server

Eleven tools: `session, documents, pages, components, styles, variables, libraries, layers, images, history, documentation`. Each takes `{"request": {"operation": "...", ...}}`.

- Mutating calls on `documents`, `pages`, `components`, `styles`, `variables` need `documentHandle`, `expectedRevision` (from `documents.list`, it changes with every edit) and a unique `requestId`.
- `layers.create` takes `documentHandle`, `pageId` and `layersJson` (a JSON string of a layer array) and answers only "Created N layers successfully".
- `layers.get` with `ids` returns the full subtree; `layers.area` with `maxDepth: 1` lists what is in a rectangle (top-level layers of a page: a very large rectangle).
- `layers.update` takes `layersJson` with `_t`, `id` and the fields to change. To insert a child at a place, read the parent, put the child into its `layers` and update the parent; `layers.create` with `parentId` puts it first. Do not send a parent and its descendants in one update: the parent's copy wins. `layers.delete` takes `ids`.
- `images.screenshot_area` returns a PNG at 1x of `x, y, width, height` on `pageId`.
- `apply` batches: at most 100 changes, 2 MiB a request. `clientId` names a created thing so later changes of the same batch can use `{"clientRef": "..."}`; the answer's `data.clientIds` maps them to real ids.
- `documentation` `topic` (`overview, components, styles, variables, documents, libraries`) has each tool's actions.

## Layer JSON

`_t` first: `FRAME, COMPONENT, STATES, INSTANCE, TEXT, RECT, OVAL, PATH, SHAPE, GROUP`. Colors are ARGB hex without `#`, alpha first and optional (`0FFFFFFF` is white at 6 %); Lunacy shortens them on read (`F` is white).

```json
{"_t":"FRAME","id":"<id>","name":"chip button","size":[100,28],
 "autoLayout":{"padding":[12,0,12,0],"align":1,"valign":1,"fixHeight":true},
 "fills":[{"color":"0FFFFFFF","colorId":"<variable id>"}],
 "cornerRadius":[14,14,14,14],"clipContent":false,
 "layers":[{"_t":"TEXT","id":"<id>","text":"Apply","font":"Geist-Medium","fontSize":12,"lineHeight":19.4,
            "textStyleId":"<style id>","fills":[{"color":"B9BFD0","colorId":"<variable id>"}]}]}
```

- **Auto layout**: `vertical`, `spacing`, `padding` (`[left, top, right, bottom]`, or one number), `align` (0 left, 1 center, 2 right, 3 distribute), `valign` (0 top, 1 center, 2 bottom, 3 distribute), `fixWidth`, `fixHeight` (false hugs), `wrap`, `wrapSpacing`. On a child: `stretchWidth`, `stretchHeight`, `absolutePos`.
- **Position and size**: `pos`, `size`, or `frame: [x, y, w, h]`.
- **Border**: `borders` (paints), `thickness`, `linePos` (0 center, 1 inside, 2 outside), `lineCap`, `lineJoin` (1 round).
- **Effects**: `shadows: [{"radius":50,"offset":[0,24],"color":"73000000","colorId":"..."}]` (radius at most 50), `blur: {"type":3,"radius":12}` (3 is background blur, the frosted glass).
- **Gradient fill**: `{"type":1,"gradient":{"type":0,"from":[0,0.5],"to":[1,0.5],"stops":[{"pos":0,"color":"0C102E"}, ...]}}`; gradient `type` 0 linear, 1 radial (`from` the center, `to` and `side` the two radii, in 0..1 of the layer).
- **Text**: `font` is a PostScript name; `behavior` 0 hugs, 1 fixed width and growing height (give `size`), 2 fixed; `align` 0 left, 1 right, 2 center; `casing` 1 uppercase; `textStyleId` links a text style. A text style's `lineHeight` wins over the layer's after a reload: keep them equal.
- **Several styles in one text**: `"inlines":[{"range":[0,5],"font":"Geist-Regular","fontSize":13,"lineHeight":21,"fills":[...]},{"range":[6,9],"font":"Geist-Bold",...}]`. A `range` is `[first, last]` character with **the last one included**. The runs must cover the text from 0 without a gap or an overlap: an overlap draws wrong. `underline` and `strikethrough` are booleans on a run, `colorId` works in its `fills`. The first run becomes the layer's own style on read, so leave `textStyleId` out. A run has no background: put highlighted words in a small filled frame beside the text.
- **Vector**: `{"_t":"PATH","pathData":"M9 3H15...","frame":[x,y,w,h],"open":true,...}`. `pathData` is SVG path data in the parent's coordinates and `frame` must be its exact bounds. Several subpaths read back as a `SHAPE` of `PATH`s, placed right only when the path starts at 0, 0: put it in a frame of its own and move that. An SVG icon is its paths scaled into a frame; a stroke width scales with it.
- **Opacity**: `opacity` on any layer (a disabled control: 0.35).

### Variables on layers

- Color: `colorId` beside `color` in a paint or a shadow.
- Number: `"binds":[{"field":20,"numberId":"<variable id>","number":16}]`. Fields 20 to 23 are the four corner radii.
- Updating a frame that has a `themes` key keeps the key but writes the colors you send: under another theme, send that theme's values as `color`. Loading a file can also resolve such a frame against the default theme until its theme is chosen again in the app.
- A layer's own theme: `variables.apply` with `{"action":"setLayerTheme","layerIds":[...],"collection":{"id":...},"theme":{"id":...}}`. It reads back as `"themes":[{"id":"<collection>","themeId":"<theme>"}]`.

### Components, state sets, text properties

A component is a frame with `"_t":"COMPONENT"` and a `componentId`. A state set (variants) is a `STATES` layer holding one component per state:

```json
{"_t":"STATES","id":"<id>","name":"Chip button","clipContent":false,
 "autoLayout":{"spacing":16,"padding":[16],"wrap":true,"wrapSpacing":16},
 "properties":[
   {"_t":"STATE","id":"<P>","name":"State","value":"Default","values":["Default","Hover"]},
   {"_t":"TEXT","id":"<T>","name":"Label","value":"Apply"}],
 "layers":[
   {"_t":"COMPONENT","id":"<id>","componentId":"<id>","name":"Chip button / Default",
    "states":[{"id":"<P>","name":"Default"}],
    "layers":[{"_t":"TEXT","text":"Apply","binds":[{"field":58,"ref":"<T>"}], ...}]},
   {"_t":"COMPONENT", ... "states":[{"id":"<P>","name":"Hover"}], ...}]}
```

- Several state properties: one `STATE` each, and each component lists a value for every one.
- A text property is a `TEXT` entry in `properties` (on the `STATES`, or on a lone `COMPONENT`) and a `{"field":58,"ref":"<property id>"}` bind on each text layer it drives.
- A component may sit inside ordinary frames, so a page can be one dark board with labelled rows of components.
- A component cannot be a bare text or shape: wrap it in a hugging frame.
- Instances: `components.apply` `{"action":"createInstances","component":{"id":...},"placements":[{"parentId":...,"x":0,"y":0}]}`. Moving one with `layers.update` (`pos` only) and `layers.duplicate` keep it working; writing `settings` or `stretchWidth` on it through `layers.update` breaks it. `setInstanceProperties` sets a state; setting a text property through it failed here.

### Variables and styles

```json
{"action":"createCollection","clientId":"col","name":"Theme","defaultThemeName":"Midnight","defaultThemeClientId":"t0"}
{"action":"createTheme","clientId":"t1","collection":{"clientRef":"col"},"name":"Ember","sourceTheme":{"clientRef":"t0"}}
{"action":"createVariable","clientId":"accent","collection":{"clientRef":"col"},"name":"core/accent","type":"color",
 "values":[{"theme":{"clientRef":"t0"},"value":{"kind":"literal","value":"9D8CFF"}}, ...]}
```

- Change a value: `{"action":"setValues","variable":{"id":...},"values":[{"theme":{"id":...},"value":{"kind":"literal","value":"DB161820"}}]}`. In a large document (4900 layers here) a color that many layers use fails with `InternalError`, and `setLayerTheme` with `too many text layers`, even for one icon. Then export, change the value in the file's `document.json` and `reopen` it.
- Delete a variable: `{"action":"deleteVariable","variable":{"id":...}}`. Rebind the layers that use it first.
- Variable `type`: `color`, `float`, `bool`, `text`. A `/` in a name makes a group.
- Text style: `styles.apply` `{"action":"create","name":"Body","type":"text","value":{"font":"Geist-Regular","fontSize":13,"lineHeight":21}}`.
- Effect style: `create` refuses large shadows; make a layer with the effect and use `{"action":"createFromLayer","type":"effect","layerId":...}`.
- A new document comes with a collection named `Collection` (ten `Palette / ...` colors). Leave it or delete it; `export` writes whatever is there.

## The .free file

A zip:

| Entry | Holds |
| --- | --- |
| `meta.json` | `{"version":13,"app":"lunacy","variant":"Standalone","appVersion":"16.0.0.0"}` |
| `document.json` | `id`, `variableCollections` (`id`, `name`, `themes`, `variables` with `_t` `COLOR` or `FLOAT` and a value per theme), `textStyles`, `effectStyles`, `pages` (ids in order) |
| `pages/<id>.json` | `id`, `name`, `background`, `zoom`, `origin`, `layers` (the same JSON as above) |
| `preview.webp` | the thumbnail |

Lunacy treats a file whose `document.json` `id` matches an open tab as that tab, and does not read it again.

## lunacyctl export

- Reads every page's layers, every local variable, collection, theme and style from the open document and writes the zip atomically.
- The server does not report everything a file holds. Carried over from the file being replaced, when there is one: each page's `background`, `zoom` and `origin`; a variable's `type` and `version` and a collection's `version`; the order of the variable and style lists (the server lists by name, the file keeps the order of the app's panels); the preview image; and the document's `id`, so the file keeps its identity. A first export has Lunacy's defaults and no preview until someone saves from the app.
- Against a save from the app, the result differs only in how colors are spelled (`F` in the app's file is `FFFFFF` here) - checked on the gpui-glass library, every page file equal.
- Writes text and effect styles. A color or guide style stops the export with an error rather than being dropped.
- Images (bitmap fills) have not been tried: check `--verify` and the file by eye before relying on them.
- `--verify` copies the file under a new document id, opens it with `open -g` (no focus change), visits each page, compares all layers by id (fields and child order), the names of variables, collections, themes, styles and components, then closes the copy. For a paint bound to a variable it compares the binding, not the stored color, which Lunacy refreshes lazily after a load.
- The open tab keeps showing "unsaved changes" (or its old file): the app did not write the file. `--reopen` verifies, closes the tab without saving and loads the written file, which leaves the app showing the saved document. Closing a tab by hand without saving loses nothing that was exported.
- `--verify` and `--reopen` load a file with `open -g`. "Lunacy did not load the written file" with a correct file on disk means the app is not taking files just now: look for a dialog waiting in Lunacy.

## Errors

| Message | Cause |
| --- | --- |
| `PermissionDenied: The destination has not been granted filesystem access` | `documents.save` to a path. Use `lunacyctl export`. |
| `PermissionDenied: The source has not been granted filesystem access` | `documents.open` with a path. Use `lunacyctl open`. |
| `Cancelled` from `save` with `allowDialog` | Nobody answered the native dialog. |
| `PermissionDenied: The destination cannot be written` | `documents.save` on a document that has a file. The server cannot write it either. Use `lunacyctl export`. |
| `... is not allowed assistive access` | Something tried to script Lunacy's windows. Not supported: see "Pressing Save" in SKILL.md. |
| `InvalidId: The identifier is not a UUID or ShortGuid` on `components.apply` | A component was created without `componentId`. Delete it and create it with one. |
| `UnsupportedOperation: Generated instances cannot be edited as definitions` | `components.apply` on layers made with `layers.create`. Write the properties as JSON. |
| `Invalid JSON or unsupported operation properties` | A wrong field name, or a float where an integer is wanted. |
| `The number is outside the supported range` | A shadow radius over 50 in a style. |
| A pink dashed box with a question mark | An `INSTANCE` written as JSON. |
