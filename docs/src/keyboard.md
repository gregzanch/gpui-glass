# Keyboard and disabled controls

Every control can be reached and used without the mouse. Tab and Shift+Tab move through them in the order they are drawn, and a ring in the accent color marks where the keyboard is. The ring shows only when the keyboard put the focus there.

The keys of each control are listed under [Mouse and keyboard](reference/input.md).

## Your own elements

`Pressable`, in the prelude, gives the same to any pressable element that has an id:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &App) -> impl IntoElement {
div()
    .id("card")
    .on_click(|_, _, _| { /* ... */ })
    .key_stop(cx)
# }
```

`key_stop` makes it a Tab stop that Enter and Space press, with the ring.

## Disabled

A disabled control is dimmed, ignores the mouse and the keyboard, and leaves the tab order. `SliderRow`, `NumberField`, `Segmented`, `SplitButton` and `ToolButton` have a `.disabled(on)` of their own. The other buttons and your own elements get it from `Pressable`:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(dirty: bool, cx: &App) -> impl IntoElement {
widgets::chip_button("apply", "Apply", |_, _| {}, cx).disabled(!dirty)
# }
```

`switch_row`, `checkbox_row`, the dropdowns and the text rows have no disabled state.

## Shortcuts of your app

A press with the mouse never moves the keyboard to a button or a segmented control. So a root view that takes bare keys while it has the focus keeps them after a click. While Tab has put the keyboard on a control, the root does not have it, and a click on the scene gives it back.

Use gpui's key bindings and actions for shortcuts with Cmd or Ctrl. For single letters that choose a tool, see [Tool shortcuts](toolbar.md#tool-shortcuts).
