# Design library

`assets/gpui-glass.free` in the repository is the library as a [Lunacy](https://icons8.com/lunacy) design file, for mockups that look like the coded result. It holds:

- the palette as color variables, with a theme for each color preset
- the sizes of both densities, and the text styles
- all the icons
- every control as a component with its states, the menu bar and the command runner included
- styled text, code blocks and formulas, with the syntax colors

Its pages are Foundations, Icons, Widgets, Panels and Toolbar, Feedback and Data, and Mockups. Install the Geist fonts from `assets/fonts` first.

On **Feedback and Data**, scroll below the main board to [Scientific plots](scientific.md). The traces are editable paths, the heatmap uses rows of gradients, and the metric tile exposes its label, value and detail as text properties. The **Plot lock** states are below the marker shapes.

The file is kept in step with the code: a change to how a control looks is made in both.

The [widget catalog](catalog.md) lists the same controls for a program to read, with their properties and the code that makes them.

## For coding agents

`gpui-glass-lunacy` is an agent skill for working on such files, this one or your app's. It covers what Lunacy's MCP server does not document, and brings `lunacyctl`, which saves an open document and checks the result. Lunacy's sandbox keeps the server from saving by itself.

```bash
scripts/install-skill.sh gpui-glass-lunacy
```

It needs macOS, Lunacy 16 or later and Python 3.8 or later.
