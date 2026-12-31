# Changelog of the Morph Lab

The app has a version of its own, in `apps/morph-lab/Cargo.toml`. What changed in the library is in the `CHANGELOG.md` at the top of the repository.

## [Unreleased]

### Added

- Controls for light and shadow, and for what words do while their box changes.
- Five examples with text and five presets for it: lens, tide, dew, shiver and afloat.

## [1.0.0] - 2026-12-31

The first version as an app. It was an example of gpui-glass before, and finds the styles, presets and settings saved then.

### Added

- Menus with everything the app does, a list of its keys, and an About panel. They are in the system's menu bar on a Mac and in the window on Linux and Windows.
- Shift+Right and Shift+Left go through the presets, Cmd+T (Ctrl+T) switches between style A and B, and Cmd+E folds the controls.
- Undo and redo for both styles.
- Opening a preset from a file and saving one to a file.
- Any number of windows, each with styles and a backdrop of its own.
- A moving backdrop, the Hopf fibration, behind thinner glass. It drifts slowly; a slider sets how fast, and Cmd+B holds it still.
- A performance panel (Cmd+P) with live graphs of frame times, the work in them, shapes and points.
- Each number's tooltip says which examples show it best.
- An icon, and scripts that package the app for macOS and Linux.
