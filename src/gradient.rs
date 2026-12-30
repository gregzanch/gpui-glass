//! A color gradient: stops along 0 to 1, each with a color, for coloring
//! a picture by a value (a heat map, a field, a depth) and for the key
//! that explains it.
//!
//! [`Gradient`] is the model: ready [`GradientPreset`]s to start from,
//! the color at any place, a table of colors for a picture, and the edits
//! an editor makes (add, move, recolor, remove, reverse). It saves as one
//! line of text. [`gradient_bar`] draws it.
//!
//! ```
//! use gpui_glass::gradient::{Gradient, GradientPreset};
//!
//! let mut gradient = Gradient::preset(GradientPreset::Viridis);
//! let table = gradient.table(256); // one color per byte of a picture
//! assert_eq!(table[0], gradient.color_at(0.0));
//! gradient.add(0.5);
//! let saved = gradient.to_pref();
//! assert_eq!(Gradient::from_pref(&saved), Some(gradient));
//! ```

use gpui_kit::*;

use crate::corners;
use crate::theme;

/// A gradient keeps at least this many stops.
pub const FEWEST_STOPS: usize = 2;
/// And at most this many.
pub const MOST_STOPS: usize = 12;

/// One stop of a [`Gradient`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Where the stop is, 0 (the lowest value) to 1 (the highest).
    pub at: f64,
    /// Its color, as red, green and blue.
    pub color: [u8; 3],
}

/// Ready gradients to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientPreset {
    /// Dark blue through teal and yellow to orange.
    Thermal,
    /// Near black through blues to pale cyan.
    Deep,
    /// Purple through green to yellow; even to the eye and readable
    /// without color vision.
    Viridis,
    /// Black through purple and orange to pale yellow.
    Magma,
    /// Blue and red either side of a dark middle, for values about zero.
    Diverging,
    /// Dark to light.
    Gray,
}

impl GradientPreset {
    /// Every preset, in the order above.
    pub const ALL: [GradientPreset; 6] = [
        Self::Thermal,
        Self::Deep,
        Self::Viridis,
        Self::Magma,
        Self::Diverging,
        Self::Gray,
    ];

    /// The preset's name, for a menu.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Thermal => "Thermal",
            Self::Deep => "Deep",
            Self::Viridis => "Viridis",
            Self::Magma => "Magma",
            Self::Diverging => "Diverging",
            Self::Gray => "Gray",
        }
    }

    /// The preset's name in a saved setting.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Thermal => "thermal",
            Self::Deep => "deep",
            Self::Viridis => "viridis",
            Self::Magma => "magma",
            Self::Diverging => "diverging",
            Self::Gray => "gray",
        }
    }

    /// The preset a saved [`key`](Self::key) names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.key() == key)
    }

    /// The colors, evenly spaced from 0 to 1.
    const fn colors(self) -> &'static [[u8; 3]] {
        match self {
            Self::Thermal => &[
                [0x0C, 0x10, 0x2E],
                [0x1D, 0x2C, 0x73],
                [0x1E, 0x6E, 0x92],
                [0x3A, 0xB8, 0xA0],
                [0xEF, 0xD0, 0x6C],
                [0xF0, 0x7E, 0x55],
            ],
            Self::Deep => &[
                [0x05, 0x0B, 0x1F],
                [0x10, 0x3A, 0x7A],
                [0x2E, 0x9B, 0xC9],
                [0xD6, 0xF3, 0xF7],
            ],
            Self::Viridis => &[
                [0x44, 0x01, 0x54],
                [0x3B, 0x52, 0x8B],
                [0x21, 0x91, 0x8C],
                [0x5E, 0xC9, 0x62],
                [0xFD, 0xE7, 0x25],
            ],
            Self::Magma => &[
                [0x00, 0x00, 0x04],
                [0x51, 0x12, 0x7C],
                [0xB7, 0x37, 0x79],
                [0xFC, 0x89, 0x61],
                [0xFC, 0xFD, 0xBF],
            ],
            Self::Diverging => &[[0x3B, 0x82, 0xD6], [0x0E, 0x14, 0x24], [0xE0, 0x60, 0x3F]],
            Self::Gray => &[[0x0A, 0x0C, 0x12], [0xE8, 0xEC, 0xF2]],
        }
    }
}

/// Stops in order along 0 to 1; never fewer than [`FEWEST_STOPS`] or more
/// than [`MOST_STOPS`]. See the [module](self).
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    stops: Vec<Stop>,
}

/// A place along the gradient: inside 0 to 1, and 0 for what is not a
/// number.
fn share(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn mix(from: [u8; 3], to: [u8; 3], amount: f64) -> [u8; 3] {
    std::array::from_fn(|channel| {
        let (from, to) = (f64::from(from[channel]), f64::from(to[channel]));
        (from + (to - from) * amount).round() as u8
    })
}

fn rgba([r, g, b]: [u8; 3]) -> Rgba {
    theme::rgb8(r, g, b)
}

impl Gradient {
    /// A ready gradient.
    pub fn preset(preset: GradientPreset) -> Self {
        let colors = preset.colors();
        let last = (colors.len() - 1).max(1) as f64;
        let stops = colors
            .iter()
            .enumerate()
            .map(|(index, color)| Stop {
                at: index as f64 / last,
                color: *color,
            })
            .collect();
        Self { stops }
    }

    /// A gradient of these stops, put in order and inside 0 to 1. `None`
    /// for too few or too many of them, or one whose place is not a
    /// number.
    pub fn from_stops(mut stops: Vec<Stop>) -> Option<Self> {
        let countable = (FEWEST_STOPS..=MOST_STOPS).contains(&stops.len());
        if !countable || stops.iter().any(|stop| !stop.at.is_finite()) {
            return None;
        }
        for stop in &mut stops {
            stop.at = share(stop.at);
        }
        stops.sort_by(|a, b| a.at.total_cmp(&b.at));
        Some(Self { stops })
    }

    /// The stops, in order.
    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }

    /// The color at `at`: between its neighbors in a straight line, and
    /// the end stop's beyond the ends.
    pub fn color_at(&self, at: f64) -> [u8; 3] {
        let at = share(at);
        let after = self.stops.partition_point(|stop| stop.at <= at);
        match (after.checked_sub(1), self.stops.get(after)) {
            (Some(before), Some(next)) => {
                let before = self.stops[before];
                let span = next.at - before.at;
                let amount = if span > 0.0 {
                    (at - before.at) / span
                } else {
                    0.0
                };
                mix(before.color, next.color, amount)
            }
            (Some(before), None) => self.stops[before].color,
            (None, Some(next)) => next.color,
            (None, None) => [0; 3],
        }
    }

    /// [`color_at`](Self::color_at) as a color to draw with.
    pub fn rgba_at(&self, at: f64) -> Rgba {
        rgba(self.color_at(at))
    }

    /// The gradient sampled evenly from 0 to 1 into `size` colors (at
    /// least 2), for coloring a picture: 256 gives one per byte.
    pub fn table(&self, size: usize) -> Vec<[u8; 3]> {
        let size = size.max(2);
        (0..size)
            .map(|index| self.color_at(index as f64 / (size - 1) as f64))
            .collect()
    }

    /// Whether there is room for another stop.
    pub fn can_add(&self) -> bool {
        self.stops.len() < MOST_STOPS
    }

    /// Whether a stop can be taken out.
    pub fn can_remove(&self) -> bool {
        self.stops.len() > FEWEST_STOPS
    }

    /// A new stop at `at` in the color the gradient has there, and its
    /// index. `None` when the gradient is full.
    pub fn add(&mut self, at: f64) -> Option<usize> {
        if !self.can_add() {
            return None;
        }
        let at = share(at);
        let color = self.color_at(at);
        let index = self.stops.partition_point(|stop| stop.at <= at);
        self.stops.insert(index, Stop { at, color });
        Some(index)
    }

    /// Moves a stop, past its neighbors if need be, and gives its new
    /// index. An index that is not there changes nothing.
    pub fn move_stop(&mut self, index: usize, at: f64) -> usize {
        if index >= self.stops.len() {
            return index.min(self.stops.len().saturating_sub(1));
        }
        let mut stop = self.stops.remove(index);
        stop.at = share(at);
        let place = self.stops.partition_point(|other| other.at < stop.at);
        // among stops at the same place, stay on the side it came from
        let place = if place < index {
            self.stops
                .partition_point(|other| other.at <= stop.at)
                .min(index)
        } else {
            place
        };
        self.stops.insert(place, stop);
        place
    }

    /// Gives a stop another color.
    pub fn recolor(&mut self, index: usize, color: [u8; 3]) {
        if let Some(stop) = self.stops.get_mut(index) {
            stop.color = color;
        }
    }

    /// Takes a stop out, unless only two are left. True when it did.
    pub fn remove(&mut self, index: usize) -> bool {
        if !self.can_remove() || index >= self.stops.len() {
            return false;
        }
        self.stops.remove(index);
        true
    }

    /// The same colors the other way round.
    pub fn reverse(&mut self) {
        self.stops.reverse();
        for stop in &mut self.stops {
            stop.at = 1.0 - stop.at;
        }
    }

    /// The gradient as one line of text to save: each stop's place and
    /// color, `0:0c102e 0.2:1d2c73 ..`.
    pub fn to_pref(&self) -> String {
        let stops: Vec<String> = self
            .stops
            .iter()
            .map(|stop| {
                let [r, g, b] = stop.color;
                format!("{}:{r:02x}{g:02x}{b:02x}", stop.at)
            })
            .collect();
        stops.join(" ")
    }

    /// The gradient a saved line holds. `None` for a line that is damaged
    /// anywhere: half a gradient is not the user's gradient.
    pub fn from_pref(line: &str) -> Option<Self> {
        let stops = line
            .split_whitespace()
            .map(|part| {
                let (at, hex) = part.split_once(':')?;
                let at: f64 = at.parse().ok()?;
                if hex.len() != 6 || !hex.is_ascii() {
                    return None;
                }
                let channel = |i: usize| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok();
                Some(Stop {
                    at,
                    color: [channel(0)?, channel(1)?, channel(2)?],
                })
            })
            .collect::<Option<Vec<Stop>>>()?;
        Self::from_stops(stops)
    }
}

/// A [`Gradient`] drawn as a bar from its lowest value on the left to its
/// highest on the right: the key beside a colored picture. See
/// [`gradient_bar`].
#[derive(IntoElement)]
pub struct GradientBar {
    stops: Vec<Stop>,
    height: Option<f32>,
    radius: Option<f32>,
}

/// A bar that shows `gradient`, as wide as its container.
pub fn gradient_bar(gradient: &Gradient) -> GradientBar {
    GradientBar {
        stops: gradient.stops.clone(),
        height: None,
        radius: None,
    }
}

impl GradientBar {
    /// The bar's height in design points, which grow with the interface
    /// scale. Unless told it also follows the density: 10 when
    /// comfortable, 8 when compact.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(1.0));
        self
    }

    /// The corner radius, in design points. Half the height unless told.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius.max(0.0));
        self
    }
}

/// The stretches a bar is painted in, each a straight blend: its ends as
/// shares of the bar's width and the colors there. The ends of the bar
/// hold the end stops' colors.
fn stretches(stops: &[Stop]) -> Vec<([f64; 2], [[u8; 3]; 2])> {
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return Vec::new();
    };
    let mut places = vec![(0.0, first.color)];
    places.extend(stops.iter().map(|stop| (stop.at, stop.color)));
    places.push((1.0, last.color));
    places
        .windows(2)
        .filter(|pair| pair[1].0 > pair[0].0)
        .map(|pair| ([pair[0].0, pair[1].0], [pair[0].1, pair[1].1]))
        .collect()
}

impl RenderOnce for GradientBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let height = match self.height {
            Some(height) => theme::scaled(height, cx),
            None => theme::sizes(cx).space_l,
        };
        let radius = self.radius.map_or(height * 0.5, |r| theme::pt(r, cx));
        let style = theme::tokens(cx).corners;
        let stretches = stretches(&self.stops);
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let width = bounds.size.width;
                let count = stretches.len();
                for (index, ([from, to], [left, right])) in stretches.iter().enumerate() {
                    // a hair of overlap hides the seam between stretches
                    let x0 = bounds.left() + width * (*from as f32);
                    let x1 = (bounds.left() + width * (*to as f32) + px(0.5)).min(bounds.right());
                    let place =
                        Bounds::from_corners(point(x0, bounds.top()), point(x1, bounds.bottom()));
                    // only the bar's own ends are round
                    let round = |at_end: bool| if at_end { radius } else { px(0.0) };
                    let (start, end) = (round(index == 0), round(index + 1 == count));
                    let blend = linear_gradient(
                        90.0,
                        linear_color_stop(rgba(*left), 0.0),
                        linear_color_stop(rgba(*right), 1.0),
                    );
                    let bar = fill(place, blend).corner_radii(Corners {
                        top_left: start,
                        bottom_left: start,
                        top_right: end,
                        bottom_right: end,
                    });
                    corners::paint(bar, style, window);
                }
            },
        )
        .w_full()
        .h(height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn gray() -> Gradient {
        Gradient::preset(GradientPreset::Gray)
    }

    #[test]
    fn presets_run_from_zero_to_one_in_order() {
        for preset in GradientPreset::ALL {
            let gradient = Gradient::preset(preset);
            let stops = gradient.stops();
            assert!(stops.len() >= 2, "{}", preset.label());
            assert_eq!(stops[0].at, 0.0);
            assert_eq!(stops[stops.len() - 1].at, 1.0);
            assert!(stops.windows(2).all(|pair| pair[0].at < pair[1].at));
            assert_eq!(GradientPreset::from_key(preset.key()), Some(preset));
        }
        assert_eq!(GradientPreset::from_key("plaid"), None);
    }

    #[test]
    fn colors_are_mixed_between_stops_and_held_beyond_them() {
        let mut gradient = gray();
        gradient.recolor(0, [0, 0, 0]);
        gradient.recolor(1, [200, 100, 50]);
        assert_eq!(gradient.color_at(0.5), [100, 50, 25]);
        assert_eq!(gradient.color_at(-3.0), [0, 0, 0]);
        assert_eq!(gradient.color_at(9.0), [200, 100, 50]);
        assert_eq!(gradient.color_at(f64::NAN), [0, 0, 0]);
        gradient.move_stop(0, 0.5);
        // before the first stop, its color
        assert_eq!(gradient.color_at(0.2), [0, 0, 0]);
        assert_eq!(gradient.color_at(0.75), [100, 50, 25]);
        let table = gradient.table(256);
        assert_eq!(table.len(), 256);
        assert_eq!(table[0], [0, 0, 0]);
        assert_eq!(table[255], [200, 100, 50]);
        // a table too small to have two ends still has them
        assert_eq!(gradient.table(0), [[0, 0, 0], [200, 100, 50]]);
        assert_eq!(gradient.rgba_at(1.0), theme::rgb8(200, 100, 50));
    }

    #[test]
    fn a_new_stop_takes_the_color_already_there() {
        let mut gradient = gray();
        let before = gradient.color_at(0.3);
        assert_eq!(gradient.add(0.3), Some(1));
        assert_eq!(gradient.stops()[1].color, before);
        assert_eq!(gradient.stops().len(), 3);
        while gradient.can_add() {
            gradient.add(0.5);
        }
        assert_eq!(gradient.stops().len(), MOST_STOPS);
        assert_eq!(gradient.add(0.5), None);
    }

    #[test]
    fn a_moved_stop_keeps_the_stops_in_order() {
        let mut gradient = Gradient::preset(GradientPreset::Thermal);
        let moved = gradient.stops()[1].color;
        // past two neighbors to the right, and back again
        assert_eq!(gradient.move_stop(1, 0.7), 3);
        assert_eq!(gradient.stops()[3].color, moved);
        assert_eq!(gradient.move_stop(3, 0.1), 1);
        assert_eq!(gradient.stops()[1].color, moved);
        // dragged onto another stop it stays on the side it came from
        assert_eq!(gradient.move_stop(1, 2.0), 4);
        assert_eq!(gradient.stops()[4].at, 1.0);
        assert_eq!(gradient.move_stop(4, -1.0), 1);
        assert!(gradient
            .stops()
            .windows(2)
            .all(|pair| pair[0].at <= pair[1].at));
        // an index that is not there changes nothing
        let same = gradient.clone();
        assert_eq!(gradient.move_stop(17, 0.5), 5);
        assert_eq!(gradient, same);
    }

    #[test]
    fn stops_from_a_file_are_ordered_and_checked() {
        let stop = |at: f64| Stop {
            at,
            color: [1, 2, 3],
        };
        let gradient = Gradient::from_stops(vec![stop(0.8), stop(-1.0), stop(0.4)]).unwrap();
        let places: Vec<f64> = gradient.stops().iter().map(|stop| stop.at).collect();
        assert_eq!(places, [0.0, 0.4, 0.8]);
        assert!(Gradient::from_stops(vec![stop(0.5)]).is_none());
        assert!(Gradient::from_stops(vec![stop(0.0), stop(f64::NAN)]).is_none());
        assert!(Gradient::from_stops(vec![stop(0.5); MOST_STOPS + 1]).is_none());
        for preset in GradientPreset::ALL {
            let made = Gradient::preset(preset);
            assert_eq!(Gradient::from_stops(made.stops().to_vec()), Some(made));
        }
    }

    #[test]
    fn two_stops_always_remain() {
        let mut gradient = Gradient::preset(GradientPreset::Diverging);
        assert!(gradient.remove(1));
        assert!(!gradient.remove(0));
        assert!(!gradient.can_remove());
        assert_eq!(gradient.stops().len(), 2);
    }

    #[test]
    fn reversing_swaps_the_ends() {
        let mut gradient = Gradient::preset(GradientPreset::Thermal);
        let (first, last) = (gradient.color_at(0.0), gradient.color_at(1.0));
        gradient.move_stop(1, 0.1);
        gradient.reverse();
        assert_eq!(gradient.color_at(0.0), last);
        assert_eq!(gradient.color_at(1.0), first);
        assert!((gradient.stops()[4].at - 0.9).abs() < 1e-12);
        assert!(gradient
            .stops()
            .windows(2)
            .all(|pair| pair[0].at < pair[1].at));
    }

    #[test]
    fn a_gradient_comes_back_from_its_saved_line() {
        for preset in GradientPreset::ALL {
            let mut gradient = Gradient::preset(preset);
            gradient.add(0.33);
            gradient.move_stop(0, 0.07);
            assert_eq!(Gradient::from_pref(&gradient.to_pref()), Some(gradient));
        }
        assert_eq!(gray().to_pref(), "0:0a0c12 1:e8ecf2");
        // a damaged line is no gradient
        for line in [
            "",
            "0:0a0c12",
            "0:0a0c12 1:e8ec",
            "0:0a0c12 x:e8ecf2",
            "0:0a0c12 1:zzzzzz",
            "0:0a0c12 1",
        ] {
            assert_eq!(Gradient::from_pref(line), None, "{line:?}");
        }
        // and a multi-byte character where the color should be does not panic
        assert_eq!(Gradient::from_pref("0:0a0c12 1:\u{e9}\u{e9}\u{e9}"), None);
    }

    #[test]
    fn a_bar_is_painted_in_stretches_that_cover_it() {
        let covers = |stops: &[Stop]| {
            let parts = stretches(stops);
            assert_eq!(parts.first().map(|part| part.0[0]), Some(0.0));
            assert_eq!(parts.last().map(|part| part.0[1]), Some(1.0));
            assert!(parts.windows(2).all(|pair| pair[0].0[1] == pair[1].0[0]));
            parts.len()
        };
        assert_eq!(covers(gray().stops()), 1);
        assert_eq!(covers(Gradient::preset(GradientPreset::Thermal).stops()), 5);
        // stops that leave the ends free get a flat stretch either side
        let mut inset = gray();
        inset.move_stop(0, 0.25);
        inset.move_stop(1, 0.75);
        let parts = stretches(inset.stops());
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].1[0], parts[0].1[1]);
        assert!(stretches(&[]).is_empty());
    }
}
