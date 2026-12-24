---
name: gpui-glass-lunacy
description: Build and maintain Lunacy (.free) design files for apps made with gpui, gpui-kit or gpui-glass - component libraries, tokens as variables, themes, and mockups that match the coded result. Covers driving Lunacy through its MCP server, the layer JSON the server does not document (variable bindings, state sets, text properties, themes), and lunacyctl, a helper that writes and verifies .free files because Lunacy's sandbox blocks the server from saving. Use when asked to create, update, export or screenshot a Lunacy or .free file, to mock up a gpui UI, or when a change to a gpui-glass component, token or icon has to be mirrored in its design library.
---

# gpui-glass-lunacy

Lunacy's MCP server edits a document that is open in the app. It cannot save or open files by path (the app is sandboxed), and much of the layer JSON it accepts is not in its documentation. This skill holds what works, and `scripts/lunacyctl` fills the file gap.

## Setup, once

- macOS with Lunacy 16 or later, running. The server is the app's own binary:
  `claude mcp add lunacy -- /Applications/Lunacy.app/Contents/MacOS/Lunacy -mcp` (any MCP client: command `Lunacy`, argument `-mcp`).
- `scripts/lunacyctl` needs Python 3.8 or later and no packages. It starts its own `Lunacy -mcp`, so it works with or without the server configured in the agent. `LUNACY_BIN` moves the binary.
- For a faithful mockup, the fonts the app uses must be installed (gpui-glass: Geist and Geist Mono, in its `assets/fonts`).

## The loop

1. `lunacyctl docs` - which tabs are open, which is unsaved, where each lives. To work on a file, `lunacyctl open path/to/file.free` loads it without raising Lunacy. A new document: `documents.create`.
2. Read before writing: `git log -- <file>` and the document's pages, variables and components. Another person or session may have changed it; never rebuild a page you have not read.
3. Edit through the MCP tools (`layers`, `components`, `variables`, `styles`, `pages`). Take sizes, radii, colors and type from the source code, not from a guess: see [Matching the code](#matching-the-code).
4. Look: `lunacyctl shot out.png X Y W H --page Widgets`, then read the PNG. Compare with a screenshot of the real app.
5. Write the file: `lunacyctl export --out path/to/file.free --verify`. Exit 0 and "0 difference(s)" mean the file on disk reloads to the same layers, variables, styles and components the app holds. With `--reopen` it then swaps the tab for the written file, so the app shows it saved.
6. Commit the `.free` file with the code change it mirrors.

Do not call `documents.save` or `documents.open` with a path: both return `PermissionDenied`, also for a file that was saved from the app before. `save` with `allowDialog` opens a native dialog that waits for a person.

**Pressing Save for the user is not part of this skill.** A helper that drove Lunacy's Save dialog with AppleScript was tried and taken out: it needs the Accessibility permission, macOS ties that approval to the exact build of the helper, and every change to the script silently voided it (the switch in System Settings stays on, the helper is refused). Saving in place worked once approved; Save As was never seen working. Do not rebuild it with `osascript`, System Events or a daemon; `export` gives the same file with no permission and without taking the screen. If it is revisited, the helper needs a stable signing identity (a certificate, not an ad-hoc signature) and a script that no longer changes.

## Rules that save hours

- **Give every layer an `id`, and every component a `componentId`.** `layers.create` returns no ids, and a component without `componentId` gets the zero id and cannot be addressed afterwards. Ids are 22-character base64url GUIDs.
- **Bind colors to variables**: `"fills":[{"color":"9D8CFF","colorId":"<variable id>"}]` (same for `borders`, and `colorId` on a shadow). `color` is the resolved copy, write the default theme's value.
- **State sets and text properties are written as layers**, not through `components.apply` (which refuses generated layers). See REFERENCE.md.
- **Do not write `INSTANCE` layers as JSON**: they render as broken placeholders. Create instances with `components.apply` `createInstances`, or compose mockups from plain copies of the parts.
- **A frame's theme is set with `variables.apply` `setLayerTheme`.** A `themes` key in created JSON is stored but not applied.
- **Use auto layout for everything** (`autoLayout`, `stretchWidth`), so nothing needs hand-computed positions. A text with no size hugs its content.
- **Send whole numbers as integers** in tool arguments (`100000`, not `100000.0`), at most 100 changes per `apply`, and read `expectedRevision` from `documents.list` right before each mutating call.
- **Limits of Lunacy**: a shadow's blur radius is capped at 50; `dash` on a rectangle is ignored.

## Matching the code

A design library is only useful if a mockup looks like the app. For gpui-glass the values live in:

| What | Where |
| --- | --- |
| Colors, radii, spacing, text sizes, theme presets | `src/theme.rs` (`Palette`, the layout constants, `ThemePreset`) |
| Glass surface (fill, border, blur, shadow) | `src/glass.rs` |
| Control sizes and states | the module of the control (`src/widgets/`, `src/toolbar.rs`, `src/controls.rs`, `src/feedback.rs`, ...) |
| Icons | `src/icons.rs`: 24-unit SVG bodies, usable as `pathData` |

- One color variable per palette token, one theme per preset; store alpha tokens with their alpha (ARGB hex, no `#`). One float variable per layout constant.
- One text style per size and weight in use. Fonts are named by PostScript name (`Geist-Medium`, `GeistMono-Regular`).
- Controls drawn by gpui-component (switch, checkbox, text input) have no constants in the crate: measure them from a screenshot of the app at 2x.
- Take the reference screenshot without stealing focus: `GLASS_SCREENSHOT=out.png cargo run --features test-support --example widgets`, or the gpui-glass-verify skill.
- When a component, token or icon changes in code, make the same change to its component, variable or style in the file, in the same task.

The gpui-glass library itself is `assets/gpui-glass.free` in the gpui-glass repository: pages Foundations, Icons, Widgets, Panels and Toolbar, Feedback and Data, Mockups. Open it to copy from, or as the base of an app's own file.

## lunacyctl

```
lunacyctl docs
lunacyctl open FILE.free
lunacyctl export --out FILE.free [--name TAB] [--verify] [--reopen] [--allow N]
lunacyctl shot OUT.png X Y W H [--name TAB] [--page PAGE]
lunacyctl call TOOL JSON|@FILE
```

`export` takes the tab named like the file unless `--name` says otherwise. `call` is for requests too large for a tool call, such as a page of layers built by a script: `lunacyctl call layers @request.json`.

REFERENCE.md has the layer JSON recipes, the tool call shapes, the .free file layout and what `export` cannot carry.
