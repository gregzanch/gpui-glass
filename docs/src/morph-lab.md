# Morph Lab

An app for tuning a [`MorphStyle`](view-transitions.md#the-numbers), built with this crate. It has a version of its own, in `apps/morph-lab`.

```sh
cargo run --release -p morph-lab
```

![The Morph Lab: a window full of changes over a moving backdrop, with graphs and a panel with a slider for each number](images/morph-lab.webp)

The window is full of examples, one for each kind of change, all looping in the style you tune. Those in the first row show [text that bends](view-transitions.md#text-that-bends). Two of them are for your hands: tabs to press in the middle of a change, and drops to drag together. The controls are in one panel over them, which you can drag by its header.

Rest the pointer on a name to read what it does and which examples show it best. **Progress** stops the clock and holds every example at one point, and **In step** lets them all set off at once. Style A and B are two sets of numbers to compare, and both are kept for the next run.

| Control | What it does |
| --- | --- |
| **Preset** | Starts from one of 31 styles that come with the Lab, or from one you saved. `lens`, `tide`, `dew`, `shiver` and `afloat` are made for text and light. `damped` and its kin do not swing at all, `overshoot` and its kin go a little too far once, and those that start with `neck` differ in how drops hold on to each other |
| **Randomize** | Draws every number again, from the part of its range that tends to look good. **Reset** goes back to the preset |
| **Save** | Keeps the style on show under the name you type (Enter does the same). It says **Replace** when a preset of yours has that name |
| **Copy as Rust** | Puts the style on the clipboard, written as what differs from one of the crate's four |
| **Show graphs** | Opens the performance panel |
| **Backdrop** | Holds the picture behind the glass still, or sets how fast it moves. It drifts slowly unless told |
| The gear | Opens the settings of the interface: scale, density, theme, colors and glass |

## Keys

Everything is in the menus too: the system's on a Mac, and a bar in the window on Linux and Windows. **Help > Keyboard Shortcuts** lists every key.

| Keys (Ctrl for Cmd on Linux and Windows) | What they do |
| --- | --- |
| Shift+Right, Shift+Left | Next and previous preset |
| Cmd+T | Switch between style A and B |
| Cmd+E | Fold the controls to their header, or open them |
| Cmd+P | Show or hide the performance graphs |
| Space | Play or pause |
| Cmd+R, Cmd+Shift+R | Randomize, and reset to the preset |
| Cmd+Z, Cmd+Shift+Z | Undo and redo a change to either style |
| Cmd+N, Cmd+Shift+N | New style, new window |
| Cmd+O, Cmd+S, Cmd+Shift+S | Open, save and save as a preset |
| Cmd+Shift+C | Copy the style as Rust |
| Cmd+B, Cmd+Shift+O | Hold the backdrop still, show the outlines |
| Cmd+, and Cmd+/ | Interface settings, and the list of keys |

While you type in a text box, Space and Shift with an arrow do there what they always do.

## Performance

The graphs show the last eight seconds: the time between two frames, the time worked on each (the whole window's on the UI thread, the part of it for the shapes, and the backdrop's on its own threads), and how many shapes and points were drawn. Times when nothing moved are left out.

## Presets

A saved preset is a text file in `~/.config/gpui-glass/morph-lab/presets`, with a number on each line. **File > Show Presets** opens the folder. Copy a file there to add it to the list, and delete one to take it off; the Lab reads the folder when a window opens. File names are small letters, digits and dashes, and end in `.txt`. `XDG_CONFIG_HOME` puts the folder somewhere else, and on Windows it is in `%APPDATA%`. The interface's settings and the backdrop's speed are beside it, in `interface.txt` and `backdrop.txt`.

## Package it

| Script in `apps/morph-lab/scripts` | What it makes in `dist/` |
| --- | --- |
| `build_macos_app.sh` | `Morph Lab.app` and a `.dmg`. `--universal` builds for Apple and Intel processors |
| `build_linux.sh` | A `.tar.gz` to unpack into `~/.local`, with the icon and the desktop entry |
| `make_icon.sh` | The icon, drawn by the backdrop's own code |

The Mac app is signed ad hoc and not notarized, so another Mac asks before it opens it. The script says at its top how to sign it with a developer account. There is no installer for Windows; `cargo build --release -p morph-lab` makes the program.
