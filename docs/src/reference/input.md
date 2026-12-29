# Mouse and keyboard

Cmd is the key on macOS. Elsewhere it is Ctrl.

## Everywhere

| Input | What it does |
| --- | --- |
| Tab, Shift+Tab | Next and previous control |
| Enter, Space | Press the button the keyboard is on |
| Cmd `+`, Cmd `-`, Cmd `0` | Larger, smaller, 100%. After [`settings::init`](../settings.md) |
| Hold `\`, hold Shift+`\` | Only the scene; the scene and the readouts. In apps that use [hold to hide](../glass.md#hold-to-hide) |

## Split button

Tab stops first on the [primary action](../split-button.md), then on the arrow. Enter or Space presses the focused half. In the menu, Up and Down move between actions, Enter runs one and Escape closes the menu.

## Menu bar

Where the app [draws its own menus](../menu-bar.md), which is everywhere but on macOS.

| Input | What it does |
| --- | --- |
| Press a menu's name | Opens it; the pointer then moves between menus |
| Click an item, or press, drag to it and let go | Chooses it |
| F10 | Opens the first menu, unless the app uses the key |
| Arrow keys, Enter, Escape | Move, choose, close |

## Command runner

In apps that use the [command runner](../command-runner.md).

| Input | What it does |
| --- | --- |
| Cmd+Shift+P | Opens and closes it, in apps that bind the usual key |
| Up, Down, Tab, Shift+Tab, Ctrl+P, Ctrl+N | Move through the suggestions |
| Page Up, Page Down | Move by a page |
| Enter, or a click | Runs the command |
| Escape, or a press beside the bar | Closes it and runs nothing |

## Numbers

| Input | What it does |
| --- | --- |
| Drag the value | Changes it |
| Drag a slider's rail | Goes to the pointer |
| Double click a slider's rail | Back to the default |
| Click, Tab, or Enter when closed | Opens the value for typing |
| Up, Down | Nudges it: a hundredth of a slider's range, or a number field's step |
| Shift while dragging or nudging | A tenth of the pace |
| Cmd or Ctrl while dragging or nudging | Ten times the pace |
| Option or Alt while dragging or nudging | From one mark to the next |
| Enter, Escape while typing | Keeps the text; puts the old value back |

A field that keeps an [expression](../expressions.md#keep-the-expression) does not drag or nudge.

While names are offered:

| Key | What it does |
| --- | --- |
| Tab | Takes the highlighted name |
| Up, Down | Moves the highlight |
| Escape | Closes the list |

## Variables panel

| Input | What it does |
| --- | --- |
| Double click a cell, or Tab to it | Opens it for typing |
| Drag a plain number | Changes it |
| Up, Down in a plain number | Nudges it |

## Segmented controls

| Key | What it does |
| --- | --- |
| Left, Right, Up, Down | Moves the choice |
| Home, End | First and last |

The whole control is one Tab stop.

## Panels and sections

| Input | What it does |
| --- | --- |
| Drag a panel's header | Moves it |
| Drop a panel on another, or on its lower part | Joins its tabs; splits it |
| Drag a tab out | A panel of its own |
| Drag a panel's edge or bottom corner | Resizes it |
| Double click a panel's edge | Its own size again |
| Drag the gap between sections | Resizes both |
| Double click the gap | The sizes the app gave |

## Tables and trees

| Input | What it does |
| --- | --- |
| Click a header | Sorts; again reverses; a third time restores the order |
| Drag a header's edge | Changes the column's width |
| Up, Down, Home, End, Page Up, Page Down in a table | Moves the selection |
| Up, Down in a tree | Moves the selection |
| Right, Left in a tree | Opens and closes a branch |

## Plots

| Input | What it does |
| --- | --- |
| Hover, then click the top-right padlock | Locks zoom, pan and fit on the plot and its axes. Click again to unlock |
| Wheel | Zooms about the pointer; over an axis, that axis |
| Shift + wheel | Pans |
| Drag | Pans, or moves an annotation |
| Double click | Fits the data; over an annotation, edits it |
| Right click | A menu for the trace, the axis or the plot |
| Hover a heatmap | Reads the cell value and both coordinates |
| Hover a polar plot | Reads the nearest sample on each visible trace by angle |
| Click a polar plot with `on_pick` | Selects a bearing |
| Tab to a polar plot, then Left or Right | Changes the selected bearing by one degree |
| Click a polar legend entry, or focus it and press Enter or Space | Hides or shows the trace |

## Viewport

| Input | What it does |
| --- | --- |
| Left or middle drag | Orbits |
| Right drag, Shift + drag | Pans |
| Wheel, pinch | Zooms about the pointer |
| Double click | Home |

## Debug mode

| Key | What it does |
| --- | --- |
| Ctrl+Alt+Shift+D | Writes the [dump](../testing.md#the-debug-dump) |
| Ctrl+Alt+Shift+O | Shows or hides the outlines |
