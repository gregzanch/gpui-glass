//! gpui-glass: the look and the building blocks of a desktop app whose
//! controls float as dark glass panels over a full-window scene, for
//! [gpui](https://www.gpui.rs) through
//! [gpui-kit](https://crates.io/crates/gpui-kit).
//!
//! The [user guide](https://gregzanch.github.io/gpui-glass/) explains how the
//! parts fit together, with a page for each.
//!
//! `use gpui_glass::prelude::*;` is the one import an app needs: gpui and
//! the names below that an app uses most ([`prelude`]).
//!
//! - [`theme`]: every color, radius, type size and spacing as design
//!   tokens, the live look ([`theme::Tokens`], one gpui global, read with
//!   [`theme::pal`] and [`theme::sizes`] and changed with
//!   [`theme::update`]), color themes, a comfortable and a compact
//!   [`theme::Density`], and the bundled Geist fonts.
//! - [`corners`]: [`theme::CornerStyle`], round corners or squircles for
//!   everything the crate draws, and [`corners::Skin`], which gives an
//!   app's own elements the same.
//! - [`glass`]: the glass container and [`glass::GlassPanel`], a floating
//!   panel with a header, tabs, a scrolling body, a split lower section
//!   and resize grips.
//! - [`layout`]: [`layout::PanelLayout`], where the panels sit and the
//!   gestures that change it (move, merge into tabs, split, tear out,
//!   resize, pin), saved as one line of text. Generic over the app's
//!   [`layout::Pane`] type.
//! - [`panels`]: [`panels::Panels`], which draws a layout's panels and
//!   connects them to it in one call: the app says what each pane holds.
//! - [`app`]: [`app::GlassApp`], which starts an app and opens its window
//!   in one call, and [`app::root`], the root element of that window.
//! - [`window_frame`]: the title bar, window buttons and round corners of
//!   a window the desktop does not frame (GNOME on Wayland).
//! - [`app_layout`]: [`app_layout::Layout`], the window tiled the way the
//!   app says: rows and columns of glass sections, nested as needed, with
//!   dividers that drag.
//! - [`frost`]: the frosted backdrop. gpui cannot blur what lies under an
//!   element, so the view behind the panels offers its picture and the
//!   panels paint a blurred copy.
//! - [`widgets`]: the rows panels are built from: sliders with typed
//!   values and expressions, number fields that scrub, switches,
//!   segmented controls, text rows, dropdowns, icon buttons.
//! - [`bind`]: [`bind::Bind`], the handler a row wants from the one line
//!   that stores its value (`cx.bind(|view, on| view.enabled = on)`).
//! - [`plot`]: [`plot::Plot`], a plot of engineering data that the user
//!   pans, zooms, restyles and annotates, [`plot::Heatmap`] for scalar fields,
//!   [`plot::PolarPlot`] for bearings, and [`plot::Waveform`] for long recordings.
//! - [`table`]: [`table::Table`], rows and columns that sort and select,
//!   drawing only the rows in view.
//! - [`tree`]: [`tree::Tree`], named items in branches that open and
//!   close, kept by id.
//! - [`controls`]: a checkbox row, a group of rows that folds away under
//!   its heading, and a progress row.
//! - [`feedback`]: loaders that turn, swell and pulse while work is under
//!   way, skeletons for content on its way, an empty state and badges.
//! - [`player`]: [`player::Player`], a waveform with a playhead to seek
//!   with and the buttons of a clip that can be heard.
//! - [`rich_text`]: [`rich_text::RichText`], words in bold, italic,
//!   struck out, underlined, highlighted or as code, and math, wherever
//!   the crate takes a label; built by hand or read from markup.
//! - [`code`]: [`code::CodeBlock`], a snippet in the colors of its
//!   language, with line numbers and a button that copies it.
//! - `math`: LaTeX math in a line or on one of its own (the `math`
//!   feature, on by default).
//! - [`gradient`]: [`gradient::Gradient`], color stops along 0 to 1 for
//!   coloring a picture by a value, and the bar that shows it.
//! - [`history`]: [`history::History`], undo and redo over whole states.
//! - [`command_runner`]: [`command_runner::CommandRunner`], a bar that
//!   opens over the window, suggests the app's commands as the user types
//!   and runs the chosen one, in the manner of macOS Spotlight.
//! - [`menu_bar`]: [`menu_bar::MenuBar`], a slim bar of the app's menus
//!   with their shortcuts, for the platforms whose system has none.
//! - [`toolbar`]: a slim one-row bar at the top or bottom of the window
//!   for modes, tools and view controls.
//! - [`viewport`]: [`viewport::Viewport`], the scene's place in the
//!   window, with a [`viewport::Camera`] that drags orbit and pan and the
//!   wheel zooms, and a painter for lines, grids and axes.
//! - [`run`]: [`run::RunLoop`], which plays, pauses and steps a
//!   simulation at a rate of its own, its toolbar buttons, and
//!   [`run::Pacer`], which looks after [`rest`].
//! - [`settings`]: the interface's own settings (scale, density, colors,
//!   glass opacity and blur), their Cmd/Ctrl `+`, `-`, `0` keys and the
//!   rows that edit them.
//! - [`focus`]: keyboard reach for pressable elements: Tab stops, the
//!   focus ring, and a disabled state ([`focus::Pressable`]).
//! - [`motion`]: state changes that ease instead of jumping
//!   ([`motion::eased`]), content that fades in when it is swapped
//!   ([`motion::switched`]) and rows that slide open ([`motion::Reveal`]).
//! - [`transition`]: [`transition::ViewTransition`], one view turning into
//!   the next: controls that run together into one, or split into several.
//! - [`color_picker`]: a color swatch with a picker in the same style.
//! - [`units`]: [`units::Unit`], what a field's number means: it writes
//!   the value with its unit and reads typed units back ("12 cm" in a
//!   millimeter field is 120), with SI prefixes.
//! - [`expr`]: what `=5+2*6` typed into a field means: arithmetic,
//!   functions and values with units, checked for their dimension.
//! - [`variables`]: named values the whole app can use in expressions
//!   ([`variables::Variables`]), and [`variables::VariablesPanel`], the
//!   list that edits them.
//! - [`help`]: tooltips that explain a property and link to its part of
//!   the app's user guide.
//! - [`icons`]: stroke icons, a macro to add an app's own, and the asset
//!   source that serves them.
//! - [`catalog`]: every widget with its properties and variants, as JSON
//!   that a design tool or a coding agent can read.
//! - [`debug`]: debug mode. Every control says what it is (role, label,
//!   value) to gpui-kit's tests and driver, a key writes what the windows
//!   hold and the app's recorded state to a file, and another outlines
//!   the controls.
//! - [`hide`], [`rest`], [`mod@pointer`]: hold-to-hide for the interface,
//!   resting a window that shows a still picture, and hiding the pointer
//!   during a scrub.
//!
//! # Starting an app
//!
//! [`app::GlassApp`] does it in one call. By hand, it is these steps:
//!
//! ```no_run
//! use gpui_kit::*;
//!
//! gpui_kit::application()
//!     .with_assets(gpui_glass::icons::Assets::new())
//!     .run(|cx| {
//!         gpui_kit::init(cx);
//!         gpui_glass::init(cx);
//!         // open a window with
//!         // `window_frame::open(..).detach_and_log_err(cx)` (gpui opens
//!         // it on a later turn of its loop and hands back a task to
//!         // detach or await) and build its views from `gpui_glass::glass`
//!         // and `gpui_glass::widgets`
//!     });
//! ```
//!
//! `examples/minimal.rs` is the least of it and `examples/gallery.rs` a
//! small app built this way; the README lists the rest.

pub mod app;
pub mod app_layout;
pub mod bind;
pub mod catalog;
pub mod code;
pub mod color_picker;
pub mod command_runner;
pub mod controls;
pub mod corners;
pub mod debug;
mod drag;
pub mod editors;
pub mod expr;
pub mod feedback;
pub mod frost;
pub mod glass;
pub mod gradient;
pub mod help;
pub mod hide;
pub mod history;
pub mod icons;
pub mod layout;
pub mod live;
#[cfg(feature = "math")]
pub mod math;
pub mod menu_bar;
pub mod panels;
pub mod player;
pub mod plot;
pub mod pointer;
pub mod prelude;
pub mod rest;
pub mod rich_text;
pub mod run;
pub mod settings;
mod spectrum;
pub mod table;
pub mod theme;
pub mod toolbar;
pub mod transition;
pub mod tree;
pub mod units;
pub mod variables;
pub mod viewport;
pub mod widgets;
pub mod window_frame;

// what the controls share: keyboard focus, and motion between states
pub mod focus;
pub mod motion;

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod unit_tests;
#[cfg(all(test, feature = "test-support"))]
mod widget_tests;
// the keyboard, the disabled controls and the eased motion, the same way
#[cfg(all(test, feature = "test-support"))]
mod keyboard_tests;

/// Load the bundled fonts, start the theme's tokens at the design's look
/// and point gpui-component's theme at them. Call once at startup, after
/// `gpui_kit::init`. This is [`theme::install`], the keys inside the
/// [`command_runner`], and debug mode if the environment asks for it
/// ([`debug`]).
pub fn init(cx: &mut gpui_kit::App) {
    motion::follow_system(cx);
    theme::install(cx);
    command_runner::init(cx);
    debug::init(cx);
}

/// The version of gpui-glass an app was built with, as in the crate's
/// `Cargo.toml`: three numbers, `"1.2.3"`. For an about box or a log line;
/// `CHANGELOG.md` lists what each version changed.
///
/// ```
/// let numbers: Vec<u32> = gpui_glass::VERSION
///     .split('.')
///     .map(|part| part.parse().unwrap())
///     .collect();
/// assert_eq!(numbers.len(), 3);
/// ```
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The user guide's pages, so that `cargo test --doc` compiles their
/// samples (`docs/src`; `tests/guide.rs` checks that none is missing).
#[cfg(doctest)]
mod guide {
    macro_rules! pages {
        ($($(#[$when:meta])* $name:ident: $file:literal),+ $(,)?) => {
            $(
                $(#[$when])*
                #[doc = include_str!(concat!("../docs/src/", $file))]
                mod $name {}
            )+
        };
    }

    pages! {
        getting_started: "getting-started.md",
        concepts: "concepts.md",
        tiled_layouts: "tiled-layouts.md",
        floating_panels: "floating-panels.md",
        glass: "glass.md",
        toolbar: "toolbar.md",
        menu_bar: "menu-bar.md",
        command_runner: "command-runner.md",
        binding: "binding.md",
        numbers: "numbers.md",
        units: "units.md",
        expressions: "expressions.md",
        controls: "controls.md",
        split_button: "split-button.md",
        #[cfg(feature = "math")]
        styled_text: "styled-text.md",
        keyboard: "keyboard.md",
        plots: "plots.md",
        scientific: "scientific.md",
        workbench: "workbench.md",
        tables_and_trees: "tables-and-trees.md",
        feedback: "feedback.md",
        player: "player.md",
        gradients: "gradients.md",
        history: "history.md",
        viewport: "viewport.md",
        run_loop: "run-loop.md",
        theme: "theme.md",
        scale_and_density: "scale-and-density.md",
        settings: "settings.md",
        icons: "icons.md",
        motion: "motion.md",
        view_transitions: "view-transitions.md",
        morph_lab: "morph-lab.md",
        saving: "saving.md",
        testing: "testing.md",
        catalog: "catalog.md",
        reference_expressions: "reference/expressions.md",
    }
}
