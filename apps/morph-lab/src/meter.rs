//! What the frames of a window took, and the panel that draws it.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_glass::panels::PaneContent;
use gpui_glass::prelude::*;
use gpui_glass::widgets;

/// How far back the graphs go, in seconds.
const SPAN: f64 = 8.0;
/// A longer time between two frames is a pause and not a slow frame.
const PAUSE: Duration = Duration::from_millis(250);

/// One frame. Times are in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Since the frame before.
    pub between: f64,
    /// On the UI thread, from the start of the view to its last element.
    pub frame: f64,
    /// The part of that for the shapes of the changes.
    pub morphs: f64,
    /// The backdrop's picture, on a thread of its own.
    pub backdrop: f64,
    /// The backdrop's pictures shown so far.
    pub pictures: u64,
    pub shapes: usize,
    pub points: usize,
}

/// The frames of the last few seconds.
#[derive(Default)]
pub struct Meter {
    /// Each with its moment on a clock that skips the pauses, in seconds.
    samples: VecDeque<(f64, Sample)>,
    last: Option<Instant>,
    /// How long the last frame took, noted by the element drawn last.
    spent: Rc<Cell<Duration>>,
}

impl Meter {
    /// Note the frame that starts `now`. Its `between` and `frame` are
    /// filled in here.
    pub fn note(&mut self, sample: Sample, now: Instant) {
        let between = self.last.replace(now).map(|last| now - last);
        let Some(between) = between.filter(|b| *b < PAUSE) else {
            return;
        };
        let at = self.samples.back().map_or(0.0, |(at, _)| *at) + between.as_secs_f64();
        let sample = Sample {
            between: ms(between),
            frame: ms(self.spent.get()),
            ..sample
        };
        self.samples.push_back((at, sample));
        while self.samples.front().is_some_and(|(t, _)| at - t > SPAN) {
            self.samples.pop_front();
        }
    }

    /// An element to draw last, which times the frame that started at
    /// `begun`.
    pub fn stop(&self, begun: Instant) -> impl IntoElement {
        let spent = self.spent.clone();
        canvas(|_, _, _| {}, move |_, _, _, _| spent.set(begun.elapsed()))
            .absolute()
            .size_0()
    }

    /// The samples of the last `seconds`.
    fn recent(&self, seconds: f64) -> impl Iterator<Item = &Sample> {
        let now = self.samples.back().map_or(0.0, |(at, _)| *at);
        self.samples
            .iter()
            .filter(move |(at, _)| now - at <= seconds)
            .map(|(_, sample)| sample)
    }

    /// Frames and pictures a second, over the last one.
    fn rates(&self) -> [f64; 2] {
        let time: f64 = self.recent(1.0).map(|s| s.between).sum::<f64>() / 1e3;
        if time <= 0.0 {
            return [0.0; 2];
        }
        let pictures = |s: Option<&Sample>| s.map_or(0, |s| s.pictures);
        let shown = pictures(self.recent(1.0).last()) - pictures(self.recent(1.0).next());
        [self.recent(1.0).count() as f64 / time, shown as f64 / time]
    }

    fn most(&self, value: impl Fn(&Sample) -> f64) -> f64 {
        self.recent(SPAN).map(value).fold(0.0, f64::max)
    }

    /// `value` over the time before now.
    fn line(&self, name: &'static str, value: impl Fn(&Sample) -> f64) -> Series {
        let now = self.samples.back().map_or(0.0, |(at, _)| *at);
        Series::new(
            name,
            self.samples.iter().map(|(at, s)| [at - now, value(s)]),
        )
    }

    /// The panel's content.
    pub fn panel(&self, cx: &App) -> PaneContent {
        let gap = sizes(cx).space_m;
        let [frames, pictures] = self.rates();
        let tile = |label: &'static str, value: String, detail: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .child(MetricTile::new(label, value).detail(detail))
        };
        let row = |tiles: [Div; 2]| div().flex().gap(gap).children(tiles);
        let last = self.recent(SPAN).last().copied().unwrap_or_default();
        let graph = |id: &'static str, title: &'static str, top: f64, lines: Vec<Series>| {
            let several = lines.len() > 1;
            let plot = lines
                .into_iter()
                .fold(Plot::new(id), Plot::series)
                .x_range(-SPAN, 0.0)
                .y_range(0.0, round_up(top))
                .x_format(|v| format!("{v:.0} s"))
                .height(if several { 128.0 } else { 96.0 })
                .legend(several)
                .interactive(false);
            div()
                .flex()
                .flex_col()
                .gap(sizes(cx).space_s)
                .child(widgets::eyebrow(title, cx))
                .child(plot)
        };
        PaneContent::new(
            div()
                .flex()
                .flex_col()
                .gap(gap)
                .child(row([
                    tile("Frames", format!("{frames:.0}/s"), "Drawn by this window"),
                    tile("Backdrop", format!("{pictures:.0}/s"), "New pictures"),
                ]))
                .child(row([
                    tile(
                        "Slowest",
                        format!("{:.1} ms", self.most(|s| s.between)),
                        "Between two frames",
                    ),
                    tile("Shapes", last.shapes.to_string(), "Moving in the examples"),
                ]))
                .child(graph(
                    "between",
                    "Time between frames, ms",
                    self.most(|s| s.between),
                    vec![self.line("Between", |s| s.between)],
                ))
                .child(graph(
                    "work",
                    "Time worked per frame, ms",
                    self.most(|s| s.frame.max(s.morphs).max(s.backdrop)),
                    vec![
                        self.line("Frame", |s| s.frame),
                        self.line("Morphs", |s| s.morphs),
                        self.line("Backdrop", |s| s.backdrop),
                    ],
                ))
                .child(graph(
                    "shapes",
                    "Shapes",
                    self.most(|s| s.shapes as f64),
                    vec![self.line("Shapes", |s| s.shapes as f64)],
                ))
                .child(graph(
                    "points",
                    "Points in their outlines",
                    self.most(|s| s.points as f64),
                    vec![self.line("Points", |s| s.points as f64)],
                ))
                .child(widgets::caption(
                    "Frame is all of the window's work on the UI thread, and has Morphs in it. \
                     The backdrop is painted on threads of its own.",
                    cx,
                )),
        )
        .summary(format!("{frames:.0}/s"))
    }
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

/// The next of 1, 2, 5, 10, 20.. from `v` up: an axis that ends there does
/// not move with every frame.
fn round_up(v: f64) -> f64 {
    let v = v.max(1.0);
    let ten = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0]
        .map(|step| step * ten)
        .into_iter()
        .find(|end| *end >= v)
        .unwrap_or(10.0 * ten)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn frames_are_counted_over_the_last_second_and_pauses_left_out() {
        let (mut meter, start) = (Meter::default(), Instant::now());
        assert_eq!(meter.rates(), [0.0; 2]);
        for i in 0..200 {
            let sample = Sample {
                pictures: i / 2,
                ..Sample::default()
            };
            meter.note(sample, after(start, i * 10));
        }
        let [frames, pictures] = meter.rates();
        assert!((frames - 100.0).abs() < 1.5, "{frames}");
        assert!((pictures - 50.0).abs() < 1.5, "{pictures}");
        // a minute in which nothing was drawn is not a slow frame
        meter.note(Sample::default(), after(start, 62_000));
        meter.note(Sample::default(), after(start, 62_012));
        assert_eq!(meter.most(|s| s.between), 12.0);
    }

    #[test]
    fn it_keeps_the_last_seconds_only() {
        let (mut meter, start) = (Meter::default(), Instant::now());
        for i in 0..3000 {
            meter.note(Sample::default(), after(start, i * 10));
        }
        assert!((meter.samples.len() as f64 - SPAN * 100.0).abs() < 3.0);
    }

    #[test]
    fn an_axis_ends_at_a_round_number() {
        for (v, end) in [
            (0.0, 1.0),
            (1.2, 2.0),
            (4.0, 5.0),
            (8.4, 10.0),
            (2515.0, 5000.0),
        ] {
            assert_eq!(round_up(v), end);
        }
    }
}
