# Examples

The repository has an example for each part of the library. They are the quickest way to see what something looks like, and their source is a good start for your own code.

```bash
git clone https://github.com/gregzanch/gpui-glass
cd gpui-glass
cargo run --example gallery
```

| Example | What it shows | Guide |
| --- | --- | --- |
| `minimal` | The least an app needs: one glass panel, placed by hand, with two rows | [Glass](glass.md) |
| `layout` | A tiled window with dividers that drag | [Tiled layouts](tiled-layouts.md) |
| `gallery` | A small app: movable panels, sliders, a color swatch, help tooltips, a theme switch | [Floating panels](floating-panels.md) |
| `workspace` | The pieces together: panels, a docked toolbar, panes shown and hidden, settings | [Floating panels](floating-panels.md) |
| `widgets` | Every row, with every kind of slider and number field | [Controls](controls.md) |
| `variables` | The variables list beside fields that use it | [Expressions](expressions.md) |
| `toolbar` | The toolbar over a small 3D scene | [Toolbar](toolbar.md) |
| `menu_bar` | A notes window with its menus and their shortcuts | [Menu bar](menu-bar.md) |
| `commands` | The command runner over a small modeling app | [Command runner](command-runner.md) |
| `text` | Styled text, code blocks and formulas, with a box to try the markup in | [Styled text](styled-text.md) |
| `simulation` | A wave on a membrane, with play, pause and step | [Run loop](run-loop.md) |
| `plots` | A filter's response and a recording of 1.44 million samples | [Plots](plots.md) |
| `scientific` | Pick a bearing on a polar plot to inspect a heatmap and response curve. Switch between stems and a histogram | [Scientific plots](scientific.md) |
| `workbench` | Measure and navigate a signal, connect nodes, edit a curve, timeline and grid, select channels, search logs and display notifications | [Signal workbench](workbench.md) |
| `data` | A sortable table, a tree and an inspector | [Tables and trees](tables-and-trees.md) |
| `feedback` | Players, loaders, badges, gradients and an undo history | [Loaders](feedback.md) |
| `settings` | The interface settings and the line they save | [Interface settings](settings.md) |
| `transition` | A panel whose controls run together and split when its tab changes | [View transitions](view-transitions.md) |
| `morph_lab` | A bench for tuning how parts merge, split and move, with a slider for every number | [The Morph Lab](view-transitions.md#the-morph-lab) |
| `icons` | Every icon, and a set declared by the example | [Icons](icons.md) |
| `frost` | Glass over a moving picture, and hold-to-hide | [Glass](glass.md) |

![The gallery example](images/gallery.webp)

## Options for every example

Start at another scale, density or color with a [saved settings line](settings.md):

```bash
GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run --example widgets
```

Start with [squircle corners](theme.md#squircle-corners), or with a smoothing and a scale of your own (`GLASS_CORNERS=0.6,1`):

```bash
GLASS_CORNERS=squircle cargo run --example workspace
```

Save a picture of the window and quit, without taking the keyboard from the window you are working in:

```bash
GLASS_SCREENSHOT=shot.png cargo run --features test-support --example toolbar
```

Some examples read a variable of their own, listed under [Environment variables](reference/environment.md#read-by-the-examples).

## Over SSH

On a Linux machine you are connected to, `source scripts/use-desktop.sh` makes your shell open windows on that machine's own screen. You have to be logged in to its desktop as the same user.
