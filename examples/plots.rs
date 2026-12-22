//! Plots: a filter's response over a log axis, with marker lines at its
//! -3 dB points and a callout on its peak, and a long recording as a
//! waveform.
//!
//! ```text
//! cargo run --example plots
//! ```
//!
//! Try it:
//!
//! - wheel over a plot to zoom about the pointer, drag to pan, double
//!   click to fit the data again
//! - over an axis, the wheel zooms that axis alone, Shift + wheel pans it
//! - right click a trace (or its legend entry) to edit its style
//! - right click an axis to switch it between linear and log
//! - right click the plot to add a callout or a line, or to change the
//!   plot's own style; drag what you added, double click it to edit it
//!
//! The response plot keeps what you do to it in a `PlotState` the example
//! owns: its saved line shows under the sliders, and `GLASS_PLOT=<line>`
//! starts the example from one.

mod common;

use std::rc::Rc;
use std::sync::Arc;

use gpui_glass::app;
use gpui_glass::app_layout::{Layout, Section};
use gpui_glass::icons::Assets;
use gpui_glass::plot::{Annotation, Plot, PlotState, Series, Signal, Waveform};
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, SliderEdit, SliderRow, SliderSpec};
use gpui_kit::*;

/// The sample rate of the make-believe recording.
const RATE: f64 = 48_000.0;
/// Its length in seconds: 1.44 million samples a channel.
const SECONDS: f64 = 30.0;

struct Bench {
    picture: Arc<RenderImage>,
    /// The filter's center frequency in Hz and its quality factor.
    f0: f64,
    q: f64,
    /// What the user did to the response plot: saved, so it is ours.
    response: Entity<PlotState>,
    left: Rc<Signal>,
    right: Rc<Signal>,
    shot: common::Shot,
}

/// The level in dB of a second order band-pass at `f`.
fn band_pass(f: f64, f0: f64, q: f64) -> f64 {
    let x = f / f0 - f0 / f;
    -10.0 * (1.0 + q * q * x * x).log10()
}

/// The two frequencies where the band-pass is 3 dB down.
fn corners(f0: f64, q: f64) -> [f64; 2] {
    let half = 1.0 / (2.0 * q);
    let root = (1.0 + half * half).sqrt();
    [f0 * (root - half), f0 * (root + half)]
}

/// A repeatable stand-in for noise, -1 to 1.
fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

/// Two channels of something like a recording: decaying tone bursts on
/// the left; on the right a rising sweep under a slow swell, with one
/// single-sample click that a careless drawing would lose.
fn recording() -> (Signal, Signal) {
    let count = (RATE * SECONDS) as usize;
    let mut seed = 7u32;
    let mut left = Vec::with_capacity(count);
    let mut right = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f64 / RATE;
        // a burst every 2.5 s, each a little higher
        let since = t % 2.5;
        let pitch = 110.0 * (1.0 + (t / 2.5).floor() * 0.25);
        let burst = (-since * 2.2).exp() * (std::f64::consts::TAU * pitch * since).sin();
        left.push((burst * 0.85) as f32 + noise(&mut seed) * 0.01);
        let sweep = (std::f64::consts::TAU * (40.0 * t + 6.0 * t * t)).sin();
        let swell = 0.25 + 0.5 * (std::f64::consts::PI * t / SECONDS).sin().powi(2);
        right.push((sweep * swell) as f32 + noise(&mut seed) * 0.02);
    }
    right[(12.345 * RATE) as usize] = 0.98;
    (
        Signal::from_rate(left, RATE),
        Signal::from_rate(right, RATE),
    )
}

impl Bench {
    fn new(cx: &mut Context<Self>) -> Self {
        let (f0, q) = (1000.0, 2.0);
        // the plot starts with what a user might have left on it, unless a
        // saved line says otherwise
        let saved = std::env::var("GLASS_PLOT")
            .ok()
            .and_then(|line| PlotState::from_pref(&line));
        let state = saved.unwrap_or_else(|| {
            let [lo, hi] = corners(f0, q);
            let mut state = PlotState::default();
            state.annotations = vec![
                Annotation::vertical(lo, "-3 dB").dotted(),
                Annotation::vertical(hi, "-3 dB").dotted(),
                Annotation::callout([f0, 0.0], "f0 = 1 kHz").on_trace("Model"),
            ];
            // the callout's box sits low and right of its point, clear of
            // the lines' words
            if let Some(Annotation::Callout(c)) = state.annotations.last_mut() {
                c.offset = [150.0, 40.0];
            }
            state
        });
        let response = cx.new(|_| state);
        // redraw the saved line when the plot changes
        cx.observe(&response, |_, _, cx| cx.notify()).detach();
        let (left, right) = recording();
        Bench {
            picture: common::rings(),
            f0,
            q,
            response,
            left: Rc::new(left),
            right: Rc::new(right),
            shot: common::Shot::default(),
        }
    }

    /// A handler that stores a value in the view and redraws.
    fn set<T: 'static>(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Bench, T) + 'static,
    ) -> impl Fn(T, &mut Window, &mut App) + 'static {
        let view = cx.entity();
        move |value, _, cx| {
            view.update(cx, |bench, cx| {
                f(bench, value);
                cx.notify();
            })
        }
    }

    fn response(&self) -> impl IntoElement {
        // 400 frequencies, evenly spaced on the log axis
        let freq: Vec<f64> = (0..400)
            .map(|i| 20.0 * 1000f64.powf(i as f64 / 399.0))
            .collect();
        let model: Vec<f64> = freq
            .iter()
            .map(|f| band_pass(*f, self.f0, self.q))
            .collect();
        // the "measurement": the model with a ripple and a noise floor
        let mut seed = 3u32;
        let measured: Vec<f64> = freq
            .iter()
            .zip(&model)
            .map(|(f, level)| {
                let ripple = 0.6 * (f.ln() * 9.0).sin() + 0.5 * noise(&mut seed) as f64;
                (level + ripple).max(-52.0 + 2.0 * noise(&mut seed) as f64)
            })
            .collect();
        Plot::new("response")
            .state(&self.response)
            .series(Series::xy("Measured", &freq, &measured))
            .series(Series::xy("Model", &freq, &model).dashed())
            .x_label("Frequency (Hz)")
            .y_label("Level (dB)")
            .log_x()
            .y_range(-60.0, 6.0)
            .fill()
    }

    fn recording(&self) -> impl IntoElement {
        Waveform::new("recording")
            .channel("Left", &self.left)
            .channel("Right", &self.right)
            .cursor(8.0)
            .lane_height(132.0)
    }

    fn inspector(&self, cx: &mut Context<Self>) -> Div {
        let [lo, hi] = corners(self.f0, self.q);
        let p = pal();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::eyebrow("Band-pass"))
            .child(
                SliderRow::new(
                    "f0",
                    "Center",
                    self.f0,
                    SliderSpec::new(50.0, 10_000.0, |v| format!("{v:.0} Hz"))
                        .log()
                        .with_default(1000.0),
                )
                .on_change(Self::set(cx, |bench, e: SliderEdit| bench.f0 = e.value)),
            )
            .child(
                SliderRow::new(
                    "q",
                    "Q",
                    self.q,
                    SliderSpec::new(0.3, 20.0, |v| format!("{v:.2}"))
                        .log()
                        .with_default(2.0),
                )
                .on_change(Self::set(cx, |bench, e: SliderEdit| bench.q = e.value)),
            )
            .child(widgets::note(format!(
                "3 dB down at {lo:.0} Hz and {hi:.0} Hz, {:.0} Hz apart.",
                hi - lo
            )))
            .child(widgets::hairline())
            .child(widgets::eyebrow("Saved line"))
            .child(
                div()
                    .font_family(theme::FONT_MONO)
                    .text_size(pt(theme::TEXT_CAPTION))
                    .text_color(p.ink_2)
                    .child(self.response.read(cx).to_pref()),
            )
            .child(widgets::hairline())
            .child(widgets::note(
                "Wheel to zoom, drag to pan, double click to fit. Over an axis the \
                 wheel zooms that axis and Shift + wheel pans it. Right click a \
                 trace, an axis or the plot for more.",
            ))
            .child(widgets::note(format!(
                "The recording is {:.2} million samples a channel; the click at \
                 12.345 s is one sample.",
                self.left.len() as f64 / 1e6
            )))
    }
}

impl Render for Bench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let layout = Layout::row("app")
            .child(
                Layout::column("plots")
                    .child(
                        Section::new("response")
                            .title("Response")
                            .no_scroll()
                            .content(self.response()),
                    )
                    .child(
                        Section::new("recording")
                            .title("Recording")
                            .size(372.0)
                            .no_scroll()
                            .content(self.recording()),
                    ),
            )
            .child(
                Section::new("filter")
                    .title("Filter")
                    .size(280.0)
                    .content(self.inspector(cx)),
            );
        app::root()
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(layout)
    }
}

fn main() {
    common::run(
        "gpui-glass: plots",
        [1180.0, 760.0],
        Assets::new(),
        |_| {},
        |_, cx| Bench::new(cx),
    );
}
