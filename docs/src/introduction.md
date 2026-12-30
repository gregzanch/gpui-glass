# gpui-glass

gpui-glass is a set of building blocks for desktop apps whose controls float as dark glass panels over a full-window scene. It is a Rust library for [gpui](https://www.gpui.rs), used through [gpui-kit](https://crates.io/crates/gpui-kit) 1.1.

![A workspace with floating panels over a picture and a toolbar at the bottom](images/workspace.webp)

It suits tools that show something and let the user adjust it: simulations, editors, viewers, instruments. You get:

- **Panels** that tile the window, or that the user drags, tabs together, splits and resizes.
- **Controls** made for engineering values: sliders and number fields that read units and `=expressions`, and follow named variables.
- **Data views**: plots the user zooms, restyles and annotates, waveforms of long recordings, sortable tables and trees.
- **Scenes**: a camera to orbit, pan and zoom, and a run loop that plays a simulation at its own rate.
- **One look**: colors, sizes and motion from a single set of tokens, with an interface scale, two densities and five color themes the user can choose from.

## Where to go

| You want to | Read |
| --- | --- |
| Get a window on screen | [Getting started](getting-started.md) |
| Know who keeps what state | [How it fits together](concepts.md) |
| See what the parts look like | [Examples](examples.md) |
| Look up a type or a method | [The API reference on docs.rs](https://docs.rs/gpui-glass) |
| Find which key or gesture does what | [Mouse and keyboard](reference/input.md) |
| Work on the library itself | [Contributing](contributing.md) |

## Versions

This guide describes the `main` branch, which can be ahead of the version on [crates.io](https://crates.io/crates/gpui-glass). The [changelog](https://github.com/gregzanch/gpui-glass/blob/main/CHANGELOG.md) lists what is not released yet under "Unreleased", and docs.rs has the API of each released version.

gpui-glass follows semantic versioning. A release that can break your app raises the first number, one that adds something raises the middle, and one that only fixes raises the last. So `gpui-glass = "2.0"` accepts later 2.x releases.

When upgrading from 1.x, add `corners: CornerStyle::ROUND` if you list every field of `theme::Tokens`. The [design library](design-library.md) now uses FigCraft.
