# Environment variables and features

## Cargo features

`code` and `math` are on by default. `default-features = false` turns them off.

| Feature | What it adds |
| --- | --- |
| `code` | The colors in a [`CodeBlock`](../styled-text.md#code), for more than 150 languages |
| `math` | [LaTeX math](../styled-text.md#math), and the KaTeX fonts it is drawn with |
| `test-support` | gpui's headless test windows, and marks on every control for tests to find |
| `driver` | gpui-kit's driver in debug builds. Brings `test-support` |
| `driver-in-release` | The same in release builds. For builds that stay on machines you trust |

## Read by the library

| Variable | What it does |
| --- | --- |
| `GLASS_DEBUG_DUMP=<file.json>` | Debug mode on. Ctrl+Alt+Shift+D writes the dump to this file |
| `GLASS_DEBUG_OVERLAY=1` | Debug mode on, with the outlines showing |

The library reads no other variable by itself. `Rest::from_env` and `Chrome::from_env` read one that your app names.

## Read by the driver

These need the `driver` feature.

| Variable | What it does |
| --- | --- |
| `GPUI_KIT_DRIVER=stdin` | Takes commands from standard input, and quits at the end |
| `GPUI_KIT_DRIVER=socket:<path>` | Serves commands on a socket until told to quit |
| `GPUI_KIT_DRIVER_SIZE=1100x700` | Size of new windows, in points |

## Read by the examples

| Variable | Example | What it does |
| --- | --- | --- |
| `GLASS_SETTINGS=<line>` | All | Starts with this [settings line](../settings.md#the-saved-line) |
| `GLASS_CORNERS=squircle` or `<smoothing>,<scale>` | All | Starts with these [corners](../theme.md#squircle-corners) |
| `GLASS_SCREENSHOT=<file.png>` | All | Saves a picture and quits. Needs `test-support` |
| `GLASS_LAYOUT=<line>` | `workspace` | Starts with this panel layout |
| `GLASS_LAYOUT_SIZES=<line>` | `layout` | Starts with these section sizes |
| `GLASS_PLOT=<line>` | `plots` | Starts with this plot state |
| `GLASS_VARIABLES=<file>` | `variables` | Keeps the list in this file |
| `GLASS_TOOLBAR=bottom` | `toolbar` | Puts the bar at the bottom |
| `GLASS_MENU_BAR=1` | `menu_bar` | Draws the bar on a Mac as well |
| `GLASS_TEXT_LANGUAGE=<name>` | `text` | The language the code block starts with |
| `GLASS_BACKDROP=hopf` | All but `frost` | Puts a [moving backdrop](../glass.md#a-moving-backdrop) behind the panels |
| `GLASS_CHROME=scene` or `status` | `frost` | Starts as if a hide key were held |
| `GLASS_FEEDBACK_POSE=<name>` | `feedback` | The moment a screenshot shows |
