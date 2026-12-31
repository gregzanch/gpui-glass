//! One import for an app built with this crate:
//!
//! ```no_run
//! use gpui_glass::prelude::*;
//!
//! struct Main {
//!     gain: f64,
//!     muted: bool,
//! }
//!
//! impl Render for Main {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let controls = div()
//!             .flex()
//!             .flex_col()
//!             .gap(pt(6.0, cx))
//!             .child(
//!                 SliderRow::new(
//!                     "gain",
//!                     "Gain",
//!                     self.gain,
//!                     SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)),
//!                 )
//!                 .on_change(cx.bind_value(|main, v| main.gain = v)),
//!             )
//!             .child(widgets::switch_row(
//!                 "muted",
//!                 "Muted",
//!                 self.muted,
//!                 cx.bind(|main, on| main.muted = on),
//!                 cx,
//!             ));
//!         app::root(cx).child(
//!             Layout::row("app")
//!                 .child(Section::new("controls").title("Controls").size(280.0).content(controls))
//!                 .child(Section::new("scene").plain()),
//!         )
//!     }
//! }
//!
//! fn main() {
//!     GlassApp::new("My app").run(|_, _| Main { gain: 0.5, muted: false });
//! }
//! ```
//!
//! # What it brings in
//!
//! - **gpui itself**: everything `use gpui_kit::*;` does (`div`, `px`,
//!   `Render`, `Window`, `Context`, `App`, `Entity`, the styling traits)
//!   and gpui's own prelude (`FluentBuilder` for `.when(..)`, among
//!   others). An app's views need no second import. The app still lists
//!   `gpui-kit` in its `Cargo.toml`, and anything deeper stays under
//!   `gpui_kit::component`.
//! - **The builders by name**: [`GlassApp`], [`Layout`], [`Section`],
//!   [`GlassPanel`], [`PanelLayout`], [`MenuBar`], [`Toolbar`],
//!   [`ToolButton`], [`SplitButton`], [`SliderRow`], [`NumberField`], [`Segmented`],
//!   [`color_swatch`], [`Plot`], [`PolarPlot`], [`Heatmap`], [`ColorScale`],
//!   [`MetricTile`], [`Table`], [`Tree`], [`Panels`], [`ViewTransition`],
//!   [`Viewport`], [`Camera`], [`RunLoop`], [`CommandRunner`],
//!   [`VariablesPanel`], [`RichText`], [`CodeBlock`], `Math` (with the
//!   `math` feature), [`InterfaceSettingsPanel`], [`Glyph`],
//!   [`Help`] and the types they take.
//! - **The traits that add methods**: [`Bind`] (`cx.bind(..)`,
//!   `cx.bind_value(..)`, `cx.press(..)`), [`Pressable`]
//!   (`.key_stop(cx)`, `.disabled(..)`), [`HelpExt`] (`.help(..)`),
//!   [`MorphPart`] (`.morph_part("name")`), [`Emphasis`] (`"word".bold()`)
//!   and [`Skinned`] (`.skin(..)`, a fill and an edge with the live corners).
//! - **The live look**: [`pal`], [`accent`] and [`pt`], [`CornerStyle`]
//!   to turn on squircles; and [`Unit`] for values with units.
//! - **Eleven modules, as namespaces** for their plain functions:
//!   [`app`] (`app::root(cx)`), [`widgets`] (`widgets::switch_row(..)`,
//!   `widgets::caption(..)`), [`controls`] (`controls::checkbox_row(..)`),
//!   [`theme`] (the tokens), [`settings`] (`settings::init(..)`),
//!   [`frost`] (`frost::offer(..)`), [`run`] (`run::drive(..)`,
//!   `run::transport(..)`), [`variables`] (`variables::change(..)`),
//!   [`feedback`] (`feedback::spinner(..)`),
//!   [`motion`] (`motion::eased(..)`) and [`window_frame`]
//!   (`window_frame::content(..)`). Their
//!   names are short enough to meet an app's own; a module or item of the
//!   app's with the same name wins over a glob import, and the crate's
//!   stays reachable as `gpui_glass::theme` and so on.
//!
//! What an app touches once or rarely is not here and keeps its full
//! path: `gpui_glass::help::set_docs_base`,
//! `gpui_glass::command_runner::bind_key`, `gpui_glass::rest::Rest`,
//! `gpui_glass::pointer::PointerLock`, the layout's geometry types and
//! the parsing and formatting helpers in [`widgets`].
//!
//! No name here means something else in gpui, so the prelude can sit
//! beside `use gpui_kit::*;` in a file that already has it
//! (`tests/prelude.rs` holds the crate to that). For that reason
//! [`layout::Anchor`](crate::layout::Anchor), where a group of panels
//! starts, is [`PanelAnchor`] here: gpui has an `Anchor` of its own. The
//! one exception is `test`, below.
//!
//! # Tests
//!
//! gpui exports a `test` attribute of its own, and after
//! `use gpui_kit::*;` a plain `#[test]` no longer means the built-in one:
//! it stops compiling with "recursion limit reached", and so does
//! `#[gpui_kit::test]`, which expands to it. The prelude puts the
//! built-in attribute back. With the prelude as a file's only glob
//! import, `#[test]` and `#[gpui_kit::test]` both work as written. A file
//! that also has `use gpui_kit::*;` still needs
//! `use core::prelude::v1::test;`, as it did before.

// gpui, as `use gpui_kit::*;` gives it, and the traits of its prelude
pub use gpui_kit::prelude::*;
pub use gpui_kit::*;

// the built-in `#[test]`, in place of the one the gpui glob brings
pub use core::prelude::v1::test;

// namespaces for the plain functions
pub use crate::{
    app, controls, feedback, frost, motion, run, settings, theme, variables, widgets, window_frame,
};

// starting an app and tiling its window
pub use crate::app::GlassApp;
pub use crate::app_layout::{Layout, Section};

// glass and the floating panels
pub use crate::glass::{frosted_glass, glass, GlassPanel};
// gpui has an `Anchor` of its own, so the panels' goes by a longer name here
pub use crate::layout::{Anchor as PanelAnchor, Pane, PanelLayout};

// one-line handlers, keyboard reach, values with units
pub use crate::bind::Bind;
pub use crate::focus::Pressable;
pub use crate::units::Unit;

// named values for the fields' expressions, and the list that edits them
pub use crate::variables::{Variables, VariablesPanel};

// the panels of a layout in one call, and the data views
pub use crate::editors::{
    Curve, CurveEditor, Interpolation, Knot, Node, NodeEditor, NodeGraph, Timeline, TimelineEditor,
    Track,
};
pub use crate::feedback::{LogConsole, LogLevel, Toast, ToastStack};
pub use crate::panels::{Panels, Titled};
pub use crate::plot::{ColorScale, Heatmap, Plot, PolarPlot, Series};
pub use crate::plot::{MeasurementCursors, PlotNavigator};
pub use crate::table::{Column, Table};
pub use crate::tree::{Tree, TreeItem};

// the rows
pub use crate::color_picker::color_swatch;
pub use crate::widgets::{
    ButtonLook, MetricTile, MultiSelect, NumberField, RangeSlider, Segmented, SliderEdit,
    SliderRow, SliderSpec, SplitButton,
};

// styled text, code and math
pub use crate::code::CodeBlock;
#[cfg(feature = "math")]
pub use crate::math::Math;
pub use crate::rich_text::{Emphasis, RichText};

// what can be heard, what colors a value, and undo
pub use crate::gradient::{gradient_bar, Gradient, GradientPreset};
pub use crate::history::History;
pub use crate::player::{Peaks, PlayClock, Player};

// the scene and the simulation's clock
pub use crate::run::RunLoop;
pub use crate::viewport::{Camera, Viewport};

// the app's menus, and the toolbar
pub use crate::menu_bar::MenuBar;
pub use crate::toolbar::{tool_for_key, ToolButton, Toolbar, ToolbarEdge};

// one view turning into the next
pub use crate::transition::{
    LiquidText, MorphBox, MorphPart, MorphShape, MorphStyle, MorphText, ViewTransition,
};

// every command of the app by name
pub use crate::command_runner::{Command, CommandRunner};

// the look and the settings that change it
pub use crate::corners::{Skin, Skinned};
pub use crate::settings::{InterfaceSettings, InterfaceSettingsPanel};
pub use crate::theme::{accent, pal, pt, sizes, CornerStyle, Density, ThemePreset};

// help, icons, hold-to-hide
pub use crate::help::{Help, HelpExt};
pub use crate::hide::Chrome;
pub use crate::icons::{Assets, Glyph, IconSet};
pub use crate::stroke_icons;
