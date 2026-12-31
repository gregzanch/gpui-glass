# Modules

Each module's page on docs.rs has every type and method. `prelude` brings in the names used most; the rest are reached by their path.

| Module | What it holds | Guide |
| --- | --- | --- |
| [`app`](https://docs.rs/gpui-glass/latest/gpui_glass/app/) | `GlassApp`, `root` | [Getting started](../getting-started.md) |
| [`app_layout`](https://docs.rs/gpui-glass/latest/gpui_glass/app_layout/) | `Layout`, `Section`, `LayoutSizes` | [Tiled layouts](../tiled-layouts.md) |
| [`bind`](https://docs.rs/gpui-glass/latest/gpui_glass/bind/) | `Bind` | [Binding values](../binding.md) |
| [`catalog`](https://docs.rs/gpui-glass/latest/gpui_glass/catalog/) | `JSON`: every widget, for a program to read | [Widget catalog](../catalog.md) |
| [`code`](https://docs.rs/gpui-glass/latest/gpui_glass/code/) | `CodeBlock`, `highlight` | [Styled text, code and math](../styled-text.md) |
| [`color_picker`](https://docs.rs/gpui-glass/latest/gpui_glass/color_picker/) | `color_swatch` | [Switches, choices, text and buttons](../controls.md) |
| [`command_runner`](https://docs.rs/gpui-glass/latest/gpui_glass/command_runner/) | `CommandRunner`, `Command`, `bind_key` | [Command runner](../command-runner.md) |
| [`controls`](https://docs.rs/gpui-glass/latest/gpui_glass/controls/) | `checkbox_row`, `Collapsing`, `progress_row` | [Switches, choices, text and buttons](../controls.md) |
| [`corners`](https://docs.rs/gpui-glass/latest/gpui_glass/corners/) | `CornerStyle`, `Skin`, `paint`, `path` | [Theme](../theme.md#squircle-corners) |
| [`debug`](https://docs.rs/gpui-glass/latest/gpui_glass/debug/) | `record`, `Mark`, `Marked`, the dump and the outlines | [Testing and debug mode](../testing.md) |
| [`expr`](https://docs.rs/gpui-glass/latest/gpui_glass/expr/) | `eval`, `Quantity`, `Dimension` | [Expressions and variables](../expressions.md) |
| [`feedback`](https://docs.rs/gpui-glass/latest/gpui_glass/feedback/) | Loaders, skeletons, `empty_state`, `badge` | [Loaders and status](../feedback.md) |
| [`focus`](https://docs.rs/gpui-glass/latest/gpui_glass/focus/) | `Pressable` | [Keyboard and disabled controls](../keyboard.md) |
| [`frost`](https://docs.rs/gpui-glass/latest/gpui_glass/frost/) | `offer`, `Picture` | [Glass and the scene behind it](../glass.md) |
| [`glass`](https://docs.rs/gpui-glass/latest/gpui_glass/glass/) | `glass`, `frosted_glass`, `GlassPanel` | [Glass and the scene behind it](../glass.md) |
| [`live`](https://docs.rs/gpui-glass/latest/gpui_glass/live/) | `LivePicture`, `Hopf`, `Painter` | [Glass and the scene behind it](../glass.md#a-moving-backdrop) |
| [`gradient`](https://docs.rs/gpui-glass/latest/gpui_glass/gradient/) | `Gradient`, `gradient_bar` | [Gradients](../gradients.md) |
| [`help`](https://docs.rs/gpui-glass/latest/gpui_glass/help/) | `Help`, `HelpExt`, `set_docs_base` | [Switches, choices, text and buttons](../controls.md) |
| [`hide`](https://docs.rs/gpui-glass/latest/gpui_glass/hide/) | `Chrome`: hold to hide | [Glass and the scene behind it](../glass.md) |
| [`history`](https://docs.rs/gpui-glass/latest/gpui_glass/history/) | `History` | [Undo history](../history.md) |
| [`icons`](https://docs.rs/gpui-glass/latest/gpui_glass/icons/) | `Glyph`, `Assets`, `IconSet` | [Icons](../icons.md) |
| [`layout`](https://docs.rs/gpui-glass/latest/gpui_glass/layout/) | `PanelLayout`, `Pane`, `Anchor`, `Insets` | [Floating panels](../floating-panels.md) |
| [`math`](https://docs.rs/gpui-glass/latest/gpui_glass/math/) | `Math`, `Formula` | [Styled text, code and math](../styled-text.md) |
| [`menu_bar`](https://docs.rs/gpui-glass/latest/gpui_glass/menu_bar/) | `MenuBar`, `height` | [Menu bar](../menu-bar.md) |
| [`motion`](https://docs.rs/gpui-glass/latest/gpui_glass/motion/) | `eased`, `switched`, `Reveal`, `Tween` | [Motion](../motion.md) |
| [`panels`](https://docs.rs/gpui-glass/latest/gpui_glass/panels/) | `Panels`, `Titled`, `PaneContent` | [Floating panels](../floating-panels.md) |
| [`player`](https://docs.rs/gpui-glass/latest/gpui_glass/player/) | `Player`, `Peaks`, `PlayClock` | [Player](../player.md) |
| [`plot`](https://docs.rs/gpui-glass/latest/gpui_glass/plot/) | `Plot`, `Series`, `Signal`, `Waveform`, `PlotState` | [Plots and waveforms](../plots.md) |
| [`pointer`](https://docs.rs/gpui-glass/latest/gpui_glass/pointer/) | `PointerLock`: hiding the pointer during a drag (macOS) |  |
| [`prelude`](https://docs.rs/gpui-glass/latest/gpui_glass/prelude/) | The one import of an app's files | [Getting started](../getting-started.md) |
| [`rest`](https://docs.rs/gpui-glass/latest/gpui_glass/rest/) | `Rest`: when a window may stop drawing | [Run loop](../run-loop.md) |
| [`rich_text`](https://docs.rs/gpui-glass/latest/gpui_glass/rich_text/) | `RichText`, `Emphasis` | [Styled text, code and math](../styled-text.md) |
| [`run`](https://docs.rs/gpui-glass/latest/gpui_glass/run/) | `RunLoop`, `Clock`, `Pacer`, `drive`, `transport` | [Run loop](../run-loop.md) |
| [`settings`](https://docs.rs/gpui-glass/latest/gpui_glass/settings/) | `InterfaceSettings`, `InterfaceSettingsPanel` | [Interface settings](../settings.md) |
| [`table`](https://docs.rs/gpui-glass/latest/gpui_glass/table/) | `Table`, `Column`, `Cell` | [Tables and trees](../tables-and-trees.md) |
| [`theme`](https://docs.rs/gpui-glass/latest/gpui_glass/theme/) | `Tokens`, `Palette`, `Metrics`, `Density`, `ThemePreset` | [Theme](../theme.md) |
| [`toolbar`](https://docs.rs/gpui-glass/latest/gpui_glass/toolbar/) | `Toolbar`, `ToolButton` | [Toolbar](../toolbar.md) |
| [`transition`](https://docs.rs/gpui-glass/latest/gpui_glass/transition/) | `ViewTransition`, `Morphs`, `MorphStyle`, `LiquidText`, `MorphPart`, `MorphBox`, `MorphShape`, `Droplets` | [View transitions](../view-transitions.md) |
| [`tree`](https://docs.rs/gpui-glass/latest/gpui_glass/tree/) | `Tree`, `TreeItem` | [Tables and trees](../tables-and-trees.md) |
| [`units`](https://docs.rs/gpui-glass/latest/gpui_glass/units/) | `Unit`, `Prefix` | [Units](../units.md) |
| [`variables`](https://docs.rs/gpui-glass/latest/gpui_glass/variables/) | `Variables`, `VariablesPanel` | [Expressions and variables](../expressions.md) |
| [`viewport`](https://docs.rs/gpui-glass/latest/gpui_glass/viewport/) | `Viewport`, `Camera`, `Draw` | [Viewport and camera](../viewport.md) |
| [`widgets`](https://docs.rs/gpui-glass/latest/gpui_glass/widgets/) | Sliders, number fields, switches, choices, text, buttons, labels | [Switches, choices, text and buttons](../controls.md) |
