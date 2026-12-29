//! [`Waveform`]: a recording's channels as lanes over one time axis.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::*;

use super::bands::{band_color, Tint, SPLITS};
use super::series::{Series, Signal};
use super::spectrogram::Spectrogram;
use super::{AxisLink, MenuItems, Plot, PlotState, PlotStyle};
use crate::debug::{Mark, Marked};
use crate::theme::accent;

/// A recording, one lane per channel, as audio editors show it: each pixel
/// column runs from its lowest to its highest sample with the RMS level
/// as a solid band inside, and once the samples are apart they are drawn
/// themselves, with a dot on each.
///
/// The lanes share their time axis: the wheel zooms it about the pointer,
/// Shift + wheel and a drag pan it, a double click shows the whole
/// recording again. The level axis of a lane is zoomed and panned on the
/// axis itself. Everything else a [`Plot`] does, a lane does too: the
/// readout, marker lines and callouts, the style editors.
///
/// A right click on a lane chooses what they all show. The time axis and
/// the playhead stay, and frequencies are in hertz when the signals' x axis
/// is in seconds.
///
/// - The waveform in one color.
/// - The waveform colored by frequency: red where it is low, green in the
///   middle, blue where it is high, and the mix where it is several. A key
///   over the first lane says where they meet ([`bands`](Self::bands)).
/// - Its spectrogram: frequency from zero to half the sample rate, brighter
///   where it is louder, down to 96 dB under a full scale of 1. It keeps
///   its own annotations and the zoom of its own upright axis, and a right
///   click on that axis makes it logarithmic.
///
/// ```no_run
/// # use gpui_kit::*;
/// use std::rc::Rc;
/// use gpui_glass::plot::{Signal, Waveform};
///
/// # fn view(left: &Rc<Signal>, right: &Rc<Signal>, playhead: f64) -> impl IntoElement {
/// Waveform::new("take-3")
///     .channel("L", left)
///     .channel("R", right)
///     .cursor(playhead)
/// # }
/// ```
///
/// Build each [`Signal`] once, when the recording is loaded:
/// `Rc::new(Signal::from_rate(samples, 48_000.0))` puts the x axis in
/// seconds.
#[derive(IntoElement)]
pub struct Waveform {
    id: ElementId,
    channels: Vec<(SharedString, Rc<Signal>)>,
    cursor: Option<f64>,
    lane_height: f32,
    level: Option<[f64; 2]>,
    rms: bool,
    splits: [f64; 2],
    color: Option<Rgba>,
    style: PlotStyle,
}

impl Waveform {
    /// A waveform view with no channels yet. `id` keeps the zoom across
    /// frames.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Waveform {
            id: id.into(),
            channels: Vec::new(),
            cursor: None,
            lane_height: 120.0,
            level: Some([-1.0, 1.0]),
            rms: true,
            splits: SPLITS,
            color: None,
            style: PlotStyle {
                x_ticks: 10,
                y_ticks: 4,
                ..PlotStyle::default()
            },
        }
    }

    /// Add a lane for `signal`, named `name` at its top left.
    pub fn channel(mut self, name: impl Into<SharedString>, signal: &Rc<Signal>) -> Self {
        self.channels.push((name.into(), signal.clone()));
        self
    }

    /// A line across every lane at time `x`: the playhead.
    pub fn cursor(mut self, x: f64) -> Self {
        self.cursor = Some(x);
        self
    }

    /// The height of each lane in points (120 by default).
    pub fn lane_height(mut self, height: f32) -> Self {
        self.lane_height = height.max(60.0);
        self
    }

    /// The levels each lane shows from and to (-1 to 1 by default, full
    /// scale for float audio).
    pub fn level_range(mut self, lo: f64, hi: f64) -> Self {
        self.level = Some([lo, hi]);
        self
    }

    /// Fit each lane's level axis to its samples instead of a fixed range.
    pub fn fit_level(mut self) -> Self {
        self.level = None;
        self
    }

    /// Whether to draw the RMS band inside the peaks (it is by default).
    pub fn rms(mut self, show: bool) -> Self {
        self.rms = show;
        self
    }

    /// Draw every lane in `color` (the accent by default).
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// Where the low, middle and high bands meet when the user colors the
    /// waveform by frequency: 300 and 3000 Hz by default, for sound. In
    /// cycles per unit of the signals' x axis; two that are not positive and
    /// apart are ignored.
    pub fn bands(mut self, low: f64, high: f64) -> Self {
        if low > 0.0 && low < high && high.is_finite() {
            self.splits = [low, high];
        }
        self
    }

    /// How the lanes are drawn: text size, ticks, grid, colors.
    pub fn style(mut self, style: PlotStyle) -> Self {
        self.style = style.normalized();
        self
    }
}

/// What the lanes show, as the user last chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    Waveform,
    Colored,
    Spectrogram,
}

impl Shown {
    const ALL: [Shown; 3] = [Shown::Waveform, Shown::Colored, Shown::Spectrogram];

    fn name(self) -> &'static str {
        match self {
            Shown::Waveform => "Waveform",
            Shown::Colored => "Colored by frequency",
            Shown::Spectrogram => "Spectrogram",
        }
    }

    /// The menu items that choose one for every lane.
    fn menu_items(shown: &Entity<Shown>) -> MenuItems {
        let shown = shown.clone();
        Rc::new(move |menu, cx| {
            let now = *shown.read(cx);
            Shown::ALL.into_iter().fold(menu, |menu, to| {
                let shown = shown.clone();
                menu.item(PopupMenuItem::new(to.name()).checked(now == to).on_click(
                    move |_, _, cx| {
                        shown.update(cx, |shown, cx| {
                            *shown = to;
                            cx.notify();
                        })
                    },
                ))
            })
        })
    }
}

impl RenderOnce for Waveform {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mark = Mark::group(self.id.to_string());
        let id = Arc::new(self.id);
        let chosen = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "shown".into()),
            cx,
            |_, _| Shown::default(),
        );
        let shown = *chosen.read(cx);
        let menu_items = Shown::menu_items(&chosen);
        let link = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "time".into()),
            cx,
            |_, _| AxisLink::default(),
        );
        let color = self.color.unwrap_or_else(|| accent(cx));
        let splits = self.splits;
        let count = self.channels.len();
        let lanes: Vec<Plot> = self
            .channels
            .into_iter()
            .enumerate()
            .map(|(i, (name, signal))| {
                let part = |what: &str| {
                    ElementId::NamedChild(id.clone(), format!("lane-{i}-{what}").into())
                };
                // both states every frame: one not asked for is forgotten,
                // and with it the user's work in the view not on show
                let [by_level, by_frequency] = ["level", "frequency"].map(|axis| {
                    window.use_keyed_state(part(axis), cx, |_, _| PlotState::default())
                });
                // another plot for each upright axis; the two waveforms
                // share theirs, and what the user did to it
                let (axis, state) = match shown {
                    Shown::Waveform | Shown::Colored => ("by-level", by_level),
                    Shown::Spectrogram => ("by-frequency", by_frequency),
                };
                let mut plot = Plot::new(part(axis))
                    .state(&state)
                    .y_label(name.clone())
                    .x_format_to(time_text_to)
                    .legend(false)
                    .link_x(&link)
                    .lock_y()
                    .style(self.style)
                    .height(self.lane_height)
                    .menu_items(menu_items.clone());
                plot = match shown {
                    Shown::Waveform | Shown::Colored => {
                        let mut series = Series::signal(name, &signal).rms(self.rms).color(color);
                        if shown == Shown::Colored {
                            let tint =
                                window.use_keyed_state(part("tint"), cx, |_, _| Tint::default());
                            series = series.tint(&tint, splits);
                            if i == 0 {
                                plot = plot.key(band_key(splits));
                            }
                        }
                        let plot = plot.series(series);
                        match self.level {
                            Some([lo, hi]) => plot.y_range(lo, hi),
                            None => plot,
                        }
                    }
                    Shown::Spectrogram => {
                        let picture = window.use_keyed_state(part("picture"), cx, |_, cx| {
                            cx.on_release(Spectrogram::clear).detach();
                            Spectrogram::default()
                        });
                        plot.series(Series::spectrogram(name, &signal, &picture).color(color))
                            .y_format_to(frequency_text_to)
                    }
                };
                if let Some(x) = self.cursor {
                    plot = plot.marker_x(x, "");
                }
                if i + 1 == count {
                    plot = plot.x_label("Time");
                }
                plot
            })
            .collect();
        div()
            .id(ElementId::NamedChild(id, "lanes".into()))
            .mark(mark.value(shown.name()))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w_full()
            .children(lanes)
    }
}

/// A time in seconds as a short text: "250 ms", "1.5 s", "1:15.2". Give
/// it to [`Plot::x_format`](super::Plot::x_format) for a time axis of your
/// own; [`time_text_to`] keeps more digits as the user zooms in.
pub fn time_text(seconds: f64) -> String {
    time_text_to(seconds, 0.0)
}

/// A time in seconds as a text fine enough to tell times `step` seconds
/// apart: "12.3 s" on a wide view, "12.317005 s" between two samples. A
/// `step` of 0 reads to three places of the unit that fits. What a
/// [`Waveform`]'s time axis reads in; give it to
/// [`Plot::x_format_to`](super::Plot::x_format_to) for a time axis of your
/// own.
pub fn time_text_to(seconds: f64, step: f64) -> String {
    if !seconds.is_finite() {
        return String::new();
    }
    let size = seconds.abs();
    if size == 0.0 {
        "0".to_string()
    } else if size >= 60.0 {
        let sign = if seconds < 0.0 { "-" } else { "" };
        let minutes = (size / 60.0).floor();
        let rest = number_text(size - minutes * 60.0, step, 6);
        // seconds keep two digits before the point: 1:05.5
        let pad = if rest.split('.').next().map_or(0, str::len) < 2 {
            "0"
        } else {
            ""
        };
        format!("{sign}{minutes:.0}:{pad}{rest}")
    } else if size >= 1.0 {
        format!("{} s", number_text(seconds, step, 9))
    } else if size >= 1e-3 {
        format!("{} ms", number_text(seconds * 1e3, step * 1e3, 9))
    } else {
        format!("{} \u{b5}s", number_text(seconds * 1e6, step * 1e6, 9))
    }
}

/// The bands' colors and what each covers.
fn band_key([low, high]: [f64; 2]) -> Vec<(Rgba, SharedString)> {
    let (low, high) = (frequency_text_to(low, 0.0), frequency_text_to(high, 0.0));
    let words = [
        format!("under {low}"),
        format!("{low} to {high}"),
        format!("over {high}"),
    ];
    let key = words.into_iter().enumerate();
    key.map(|(band, words)| (band_color(band), words.into()))
        .collect()
}

/// A frequency in hertz as a text fine enough to tell frequencies `step`
/// apart: "440 Hz", "12.5 kHz".
fn frequency_text_to(hz: f64, step: f64) -> String {
    if !hz.is_finite() {
        String::new()
    } else if hz.abs() >= 1e3 {
        format!("{} kHz", number_text(hz * 1e-3, step * 1e-3, 9))
    } else {
        format!("{} Hz", number_text(hz, step, 9))
    }
}

/// `value` with the digits after the point, `most` at the most, that tell
/// values `step` apart. Without a step to line up by it has up to three,
/// and no zeros at its end.
fn number_text(value: f64, step: f64, most: usize) -> String {
    if step.is_finite() && step > 0.0 {
        let places = (-step.log10()).ceil().clamp(0.0, most as f64) as usize;
        return format!("{value:.places$}");
    }
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn times_read_in_the_unit_that_fits() {
        assert_eq!(time_text(0.0), "0");
        assert_eq!(time_text(1.5), "1.5 s");
        assert_eq!(time_text(12.0), "12 s");
        assert_eq!(time_text(0.25), "250 ms");
        assert_eq!(time_text(0.0125), "12.5 ms");
        assert_eq!(time_text(0.0005), "500 \u{b5}s");
        assert_eq!(time_text(-0.002), "-2 ms");
        assert_eq!(time_text(60.0), "1:00");
        assert_eq!(time_text(75.25), "1:15.25");
        assert_eq!(time_text(65.5), "1:05.5");
        assert_eq!(time_text(-3605.0), "-60:05");
        assert_eq!(time_text(f64::NAN), "");
    }

    #[test]
    fn times_keep_the_digits_the_zoom_needs() {
        // ticks a second apart, then a millisecond, then between samples
        assert_eq!(time_text_to(12.0, 1.0), "12 s");
        assert_eq!(time_text_to(12.5, 0.5), "12.5 s");
        assert_eq!(time_text_to(12.317, 0.001), "12.317 s");
        assert_eq!(time_text_to(12.317005, 0.000005), "12.317005 s");
        assert_eq!(time_text_to(12.3170, 0.0002), "12.3170 s");
        // under a second the unit changes, and its digits with it
        assert_eq!(time_text_to(0.25, 0.05), "250 ms");
        assert_eq!(time_text_to(0.2505, 0.0005), "250.5 ms");
        assert_eq!(time_text_to(0.00002, 0.00001), "20 \u{b5}s");
        assert_eq!(time_text_to(75.25, 0.05), "1:15.25");
        assert_eq!(time_text_to(60.0, 10.0), "1:00");
        assert_eq!(time_text_to(0.0, 0.001), "0");
    }

    #[test]
    fn frequencies_read_in_hertz_then_kilohertz() {
        assert_eq!(frequency_text_to(0.0, 5000.0), "0 Hz");
        assert_eq!(frequency_text_to(440.0, 20.0), "440 Hz");
        assert_eq!(frequency_text_to(10_000.0, 5000.0), "10 kHz");
        assert_eq!(frequency_text_to(12_500.0, 500.0), "12.5 kHz");
        assert_eq!(frequency_text_to(1234.5, 0.5), "1.2345 kHz");
        // the decades of a log axis have no step
        assert_eq!(frequency_text_to(20.0, 0.0), "20 Hz");
        assert_eq!(frequency_text_to(1000.0, 0.0), "1 kHz");
        assert_eq!(frequency_text_to(f64::NAN, 1.0), "");
    }
}
