# Troubleshooting

## It does not build

**A dependency needs a newer Rust.** gpui-kit 1.1 needs a recent one. Pin 1.100 as shown in [Getting started](getting-started.md#what-you-need).

**The linker cannot find `xkbcommon`, `fontconfig` or `freetype` on Linux.** Install the [libraries gpui needs](getting-started.md#what-you-need).

**`#[test]` fails with "recursion limit reached".** gpui exports a `test` attribute of its own, and `use gpui_kit::*;` brings it in. Import `gpui_glass::prelude::*` instead, which puts the built-in one back, or add `use core::prelude::v1::test;`.

**`Anchor` is ambiguous or has no variant `Left`.** gpui has an `Anchor` too. With the prelude, the one for panels is `PanelAnchor`.

## Something does not respond

**A control does not move.** The controls keep no value. Check that it has an `on_change`, and that the value it is given comes from what the handler stores. See [How it fits together](concepts.md#your-view-keeps-the-state).

**The view does not redraw after a model changes.** Observe the model: `cx.observe(&model, |_, _, cx| cx.notify()).detach()`.

**A control loses its state, or two move together.** Their ids are not unique among siblings, or an id changes between draws.

**A slider ignores the mouse.** It may hold an [expression](expressions.md#keep-the-expression), which locks it. Type a plain number to unlock it.

**A kept expression does not follow a variable.** Fields update only while they are drawn. See the note under [Keep the expression](expressions.md#keep-the-expression).

**A letter typed in a text box changes the tool.** Act on bare keys only while the root view itself has the keyboard. See [Tool shortcuts](toolbar.md#tool-shortcuts).

## Something looks wrong

**The glass is a flat tint.** Nothing is offered to blur. See [The frosted backdrop](glass.md#the-frosted-backdrop). The blur can also be set to 0 in the settings.

**Icons are missing.** The app was started without the library's `Assets`, or your set was not added to them. See [Icons](icons.md#your-own).

**The fonts are not Geist.** Without `GlassApp`, call `gpui_glass::init(cx)` after `gpui_kit::init(cx)`.

**Panels cover the bar at the bottom.** Tell the layout where the bar is, with [`set_dock`](toolbar.md#at-the-bottom).

**A row of yours does not grow with the interface scale.** Replace `px(..)` with a size from [the theme](scale-and-density.md#rows-that-follow).

## It uses too much CPU

**The app is never idle.** A loader or `motion::phase` that is still drawn asks for a frame on every frame. So does a view that calls `request_animation_frame` without a reason. See [Resting](run-loop.md#resting).

**Memory grows with a moving picture.** Give the old one back with `window.drop_image(old)` when you replace it.

**A plot is slow with a lot of data.** Keep the points in a [`Signal` or an `Rc`](plots.md#series) instead of copying them on every draw.

## Still stuck?

[Debug mode](testing.md#the-debug-dump) shows what a window holds. If it looks like a fault in the library, [open an issue](https://github.com/gregzanch/gpui-glass/issues) with the version, the platform and the smallest view that shows it.
