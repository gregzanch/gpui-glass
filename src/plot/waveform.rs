//! [`Waveform`]: a recording's channels as lanes over one time axis.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::*;

use super::series::{Series, Signal};
use super::{AxisLink, Plot, PlotStyle};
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

    /// How the lanes are drawn: text size, ticks, grid, colors.
    pub fn style(mut self, style: PlotStyle) -> Self {
        self.style = style.normalized();
        self
    }
}

impl RenderOnce for Waveform {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Arc::new(self.id);
        let link = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "time".into()),
            cx,
            |_, _| AxisLink::default(),
        );
        let color = self.color.unwrap_or_else(|| accent(cx));
        let count = self.channels.len();
        let lanes = self
            .channels
            .into_iter()
            .enumerate()
            .map(|(i, (name, signal))| {
                let lane = ElementId::NamedChild(id.clone(), format!("lane-{i}").into());
                let mut plot = Plot::new(lane)
                    .series(
                        Series::signal(name.clone(), &signal)
                            .rms(self.rms)
                            .color(color),
                    )
                    .y_label(name)
                    .x_format_to(time_text_to)
                    .legend(false)
                    .link_x(&link)
                    .lock_y()
                    .style(self.style)
                    .height(self.lane_height);
                if let Some([lo, hi]) = self.level {
                    plot = plot.y_range(lo, hi);
                }
                if let Some(x) = self.cursor {
                    plot = plot.marker_x(x, "");
                }
                if i + 1 == count {
                    plot = plot.x_label("Time");
                }
                plot
            });
        div()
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
    // the places after the point that tell `step` apart, in a unit `unit`
    // seconds long; three when there is no step
    let places = |unit: f64| -> usize {
        if step.is_finite() && step > 0.0 {
            (-(step / unit).log10()).ceil().clamp(0.0, 9.0) as usize
        } else {
            3
        }
    };
    let even = step.is_finite() && step > 0.0;
    let write = |v: f64, places: usize| {
        let text = format!("{v:.places$}");
        // without a step to line the ticks up by, drop the zeros
        if !even && text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        }
    };
    if size == 0.0 {
        "0".to_string()
    } else if size >= 60.0 {
        let sign = if seconds < 0.0 { "-" } else { "" };
        let minutes = (size / 60.0).floor();
        let rest = write(size - minutes * 60.0, places(1.0).min(6));
        // seconds keep two digits before the point: 1:05.5
        let pad = if rest.split('.').next().map_or(0, str::len) < 2 {
            "0"
        } else {
            ""
        };
        format!("{sign}{minutes:.0}:{pad}{rest}")
    } else if size >= 1.0 {
        format!("{} s", write(seconds, places(1.0)))
    } else if size >= 1e-3 {
        format!("{} ms", write(seconds * 1e3, places(1e-3)))
    } else {
        format!("{} \u{b5}s", write(seconds * 1e6, places(1e-6)))
    }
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
}
