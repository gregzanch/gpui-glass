# Toolbar

`Toolbar` is a slim frosted bar centered on the top or bottom edge of the window. It holds what you give it, in order: modes, tools, view controls and readouts.

![The toolbar over a small 3D scene](images/toolbar.webp)

```rust,no_run
use gpui_glass::icons::Glyph;
use gpui_glass::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Mode { Model, Render }

#[derive(Clone, Copy, PartialEq)]
enum Tool { Select, Move }

# struct Main { mode: Mode, tool: Tool, snap: bool, zoom: f32 }
# impl Main {
# fn bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
Toolbar::new("toolbar")
    .modes(
        "mode",
        self.mode,
        &[(Mode::Model, "Model"), (Mode::Render, "Render")],
        cx.bind(|main, mode| main.mode = mode),
    )
    .divider()
    .tool(
        ToolButton::new("select", Glyph::Pointer)
            .label("Select")
            .shortcut("V")
            .selected(self.tool == Tool::Select)
            .on_click(cx.press(|main| main.tool = Tool::Select)),
    )
    .tool(
        ToolButton::new("snap", Glyph::Crosshair)
            .label("Snap to grid")
            .toggled(self.snap)
            .on_click(cx.press(|main| main.snap = !main.snap)),
    )
    .divider()
    .readout(format!("{:.0}%", self.zoom * 100.0))
# }}
```

Add it to the root view last, so it draws above the panels.

| On the bar | Use |
| --- | --- |
| `.modes(id, value, options, on_change)` | A switch between a few modes |
| `.tool(button)`, `.tools(buttons)` | Icon buttons |
| `.divider()` | A thin rule between groups |
| `.readout(text)` | A short value in the monospace face |
| `.child(element)` | Anything else |
| `.inline()` | Lay the bar out where you put it, instead of floating it |

| On a `ToolButton` | Use |
| --- | --- |
| `.label(name)` | Its name, in the tooltip and for assistive technology |
| `.shortcut(key)` | The key shown after the name |
| `.selected(on)` | The tool in use: filled with the accent |
| `.toggled(on)` | A toggle that is on: filled quietly |
| `.disabled(on)` | Dimmed, and out of the tab order |

## Tool shortcuts

The bar only shows the key. Your root view acts on it, and only while the root itself has the keyboard. Otherwise a letter typed into a text box would change the tool:

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::toolbar::tool_for_key;

# #[derive(Clone, Copy, PartialEq)] enum Tool { Select, Move }
# struct Main { tool: Tool, focus: FocusHandle }
# impl Main {
const TOOLS: &'static [(Tool, &'static str)] = &[(Tool::Select, "V"), (Tool::Move, "G")];

fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    if !self.focus.is_focused(window) {
        return;
    }
    if let Some(tool) = tool_for_key(&e.keystroke, Self::TOOLS) {
        self.tool = tool;
        cx.stop_propagation();
        cx.notify();
    }
}
# }
```

`tool_for_key` ignores a key pressed with Cmd, Ctrl, Alt or Fn, so your other bindings stay free.

## At the bottom

A bar at the top fits above the [floating panels](floating-panels.md) as they are. For one at the bottom, tell the layout where the bar is, and panels stop above it:

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::toolbar::ToolbarEdge;

# fn f<P: Pane>(layout: &Entity<PanelLayout<P>>) -> impl IntoElement {
let layout = layout.clone();
Toolbar::new("toolbar")
    .edge(ToolbarEdge::Bottom)
    .on_bounds(move |bounds, cx| layout.update(cx, |l, _| l.set_dock(bounds)))
# }
```

Call `clear_dock()` if the bar goes away.

## Its height

The bar is 44 points tall, or 34 at the compact density: `toolbar::height(cx)`. The interface scale enlarges its text but not its height, because the room above the panels is fixed.
