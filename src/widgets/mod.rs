//! The shared rows panels are built from:
//!
//! - [`eyebrow`], [`caption`], [`note`], [`warn_note`], [`hairline`]: text and rules
//! - [`SliderRow`]: label, value readout (click to type a value or a kept
//!   `=expression`), and a 2 px rail with an accent fill and a white handle;
//!   linear or log, with optional step and strict typed limits
//! - [`switch_row`]: label and a switch
//! - [`Segmented`]: a segmented control over a few values
//! - [`NumberField`]: a value with units, typed like the slider readout
//! - [`icon_button`]: a round icon button, chip or selected look
//! - [`SplitButton`]: a primary action with a menu of alternatives
//! - [`MetricTile`]: a labeled number with an optional detail
//! - [`help_label`], [`help_caption`], [`help_choice_row`], `SliderRow::help`,
//!   `Segmented::help`: the same rows with a help tooltip on the name
//!
//! From the keyboard: Tab opens each value for typing, Up and Down nudge
//! it (Shift fine, Cmd/Ctrl coarse), and after Enter or Escape the
//! keyboard stays on the closed value; Tab stops at a
//! [`Segmented`], whose arrow keys move the choice, and at every button,
//! which Enter and Space press ([`Pressable`]). `disabled(true)` switches a
//! [`SliderRow`], a [`NumberField`], a [`Segmented`] or a button off.
//!
//! Every widget is stateless toward the model: it shows the value it is
//! given and reports changes through a callback, which updates the app's model.

mod buttons;
mod cell;
mod choice;
mod editor;
mod formula;
mod labels;
mod multi_select;
mod number_field;
mod offers;
mod range;
mod scrub;
mod slider;
mod split_button;
#[cfg(test)]
mod tests;
mod text;
mod toggles;
mod value;

pub use buttons::*;
pub(crate) use cell::*;
pub use choice::*;
pub use editor::*;
use formula::*;
pub use labels::*;
pub use multi_select::MultiSelect;
pub use number_field::*;
pub(crate) use offers::*;
pub use range::RangeSlider;
pub use scrub::*;
pub use slider::*;
pub use split_button::SplitButton;
pub use text::*;
pub use toggles::*;
pub use value::*;

pub use super::color_picker::{color_swatch, rgb_bytes, ColorSwatch, SWATCH};
pub use super::focus::Pressable;
