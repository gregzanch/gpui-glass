# Design library

`assets/gpui-glass.figcraft` in the repository is the library as a [FigCraft](https://github.com/gregzanch/figcraft/tree/offline) design file, for mockups that look like the coded result. FigCraft is a design app that works offline, on files on your disk. The file holds:

- the palette as color variables, with a mode for each color preset
- the sizes of both densities, and the text styles
- all the icons
- every control as a component with its states, the menu bar and the command runner included
- styled text, code blocks and formulas, with the syntax colors

Its pages are Foundations, Icons, Widgets, Panels and Toolbar, Feedback and Data, and Mockups. Install the Geist fonts from `assets/fonts` first.

On **Feedback and Data**, scroll below the main board to [Scientific plots](scientific.md). The traces are editable paths, the heatmap uses rows of gradients, and the metric tile exposes its label, value and detail as text properties. The **Plot lock** states are below the marker shapes.

The file is kept in step with the code: a change to how a control looks is made in both.

The [widget catalog](catalog.md) lists the same controls for a program to read, with their properties and the code that makes them.

## Use it in your own design file

The file is published as a local library. In your app's design file, add it as a library and place its components from the Assets panel. Set the **Theme** mode on a frame to see everything inside it in another color preset. When the library changes, FigCraft offers the update.

## For coding agents

`gpui-glass-figcraft` is an agent skill for working on such files, this one or your app's. It uses `figcraft-cli`, which reads, changes and renders a design file with no window open, and needs no plugin, server or network.

```bash
scripts/install-skill.sh gpui-glass-figcraft
```

`figcraft-cli` comes inside `FigCraft.app`, at `Contents/MacOS/figcraft-cli`. To build it instead:

```bash
git clone -b offline https://github.com/gregzanch/figcraft
cd figcraft && cargo build --release -p figcraft-cli
```
