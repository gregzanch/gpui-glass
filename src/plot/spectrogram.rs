//! A [`Signal`] drawn by frequency: the picture of the part a lane shows,
//! computed on the background executor for exactly the pixels it covers.

use std::ops::Range;
use std::sync::{Arc, Weak};

use gpui_kit::{px, App, Bounds, Context, Pixels, RenderImage, Rgba, Task};

use super::axis::AxisScale;
use super::paint::PlotMap;
use super::series::Signal;
use crate::frost::image_from_bgra;
use crate::spectrum::{heat, level, Analyzer, BINS, N};

/// The largest picture, in columns and rows.
const MAX_SIZE: [usize; 2] = [2048, 1024];
/// The most samples between two transforms of one column: three quarters
/// of overlap, so the shortest click still reads within 1.5 dB.
const HOP: f64 = (N / 4) as f64;
/// How many times wider than the plot an earlier picture may be stretched
/// while the next is on its way.
const MAX_STRETCH: f64 = 64.0;

/// What a picture shows: a part of the axes, in so many pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    /// Axis positions, x then y.
    spans: [[f64; 2]; 2],
    scales: [AxisScale; 2],
    /// Columns and rows.
    size: [usize; 2],
    color: Rgba,
    x0: f64,
    dx: f64,
}

impl View {
    /// The picture that fills the well of `map` at `pixels` per point.
    pub fn of(map: &PlotMap, signal: &Signal, color: Rgba, pixels: f32) -> Self {
        let count = |length: Pixels, most: usize| {
            ((length.as_f32() * pixels).round() as usize).clamp(1, most)
        };
        View {
            spans: map.spans,
            scales: map.scales,
            size: [
                count(map.well.size.width, MAX_SIZE[0]),
                count(map.well.size.height, MAX_SIZE[1]),
            ],
            color,
            x0: signal.x(0),
            dx: signal.dx(),
        }
    }

    /// The values cell `index` of `axis` runs from and to.
    fn cell(&self, axis: usize, index: usize) -> [f64; 2] {
        let [lo, hi] = self.spans[axis];
        [index, index + 1].map(|edge| {
            let along = edge as f64 / self.size[axis] as f64;
            self.scales[axis].value(lo + along * (hi - lo))
        })
    }

    /// The samples columns `from..to` cover, of a signal `len` long, if
    /// they cover any.
    fn samples(&self, from: usize, to: usize, len: usize) -> Option<[f64; 2]> {
        let last = len.checked_sub(1)? as f64;
        let index = |x: f64| (x - self.x0) / self.dx;
        let (a, b) = (index(self.cell(0, from)[0]), index(self.cell(0, to - 1)[1]));
        (a <= last && b >= 0.0).then(|| [a.max(0.0), b.min(last)])
    }

    /// The bins row `row` (0 at the bottom) covers: every bin falls in one
    /// row while rows are wider than bins, and a narrower row takes the bin
    /// nearest it.
    fn bins(&self, row: usize) -> Range<usize> {
        let top = (BINS - 1) as f64;
        let [lo, hi] = self.cell(1, row).map(|hz| hz * N as f64 * self.dx);
        if !(lo < top && hi > 0.0) {
            return 0..0;
        }
        if hi - lo < 1.0 {
            let bin = ((lo + hi) * 0.5).clamp(0.0, top).round() as usize;
            return bin..bin + 1;
        }
        let from = lo.max(0.0).round() as usize;
        let to = if hi >= top { BINS } else { hi.round() as usize };
        from..to.max(from + 1)
    }

    /// About how many transforms the picture takes.
    fn work(&self, len: usize) -> f64 {
        let covered = self
            .samples(0, self.size[0], len)
            .map_or(0.0, |[a, b]| b - a);
        self.size[0] as f64 + covered / HOP
    }
}

/// A finished picture and the amplitudes it was colored from.
pub(crate) struct Tile {
    view: View,
    pub image: Arc<RenderImage>,
    /// Row by row, the lowest frequencies first.
    amplitudes: Vec<f32>,
}

impl Tile {
    /// Where the picture lies in the window, if `map` can still show it:
    /// another part of the same axes, not stretched past use.
    pub fn place(&self, map: &PlotMap) -> Option<Bounds<Pixels>> {
        let near = (0..2).all(|axis| {
            let length = |[lo, hi]: [f64; 2]| hi - lo;
            length(self.view.spans[axis]) <= MAX_STRETCH * length(map.spans[axis])
        });
        let [[left, right], [bottom, top]] = self.view.spans;
        let place = Bounds::from_corners(
            gpui_kit::point(map.x(left), map.y(top)),
            gpui_kit::point(map.x(right), map.y(bottom)),
        );
        let seen = place.size.width > px(0.0) && place.size.height > px(0.0);
        (near && seen && self.view.scales == map.scales).then_some(place)
    }

    /// The amplitude drawn at the axis positions `at`, 1 for full scale.
    pub fn amplitude(&self, at: [f64; 2]) -> Option<f32> {
        let cell = |axis: usize| -> Option<usize> {
            let [lo, hi] = self.view.spans[axis];
            let along = (at[axis] - lo) / (hi - lo);
            let count = self.view.size[axis];
            (0.0..=1.0)
                .contains(&along)
                .then(|| ((along * count as f64) as usize).min(count - 1))
        };
        let (column, row) = (cell(0)?, cell(1)?);
        self.amplitudes
            .get(row * self.view.size[0] + column)
            .copied()
    }
}

/// Draw `view` of `samples`. Every column and row holds the loudest of what
/// it covers, so a click or a thin tone shows at any zoom. `None` once
/// `cancelled`.
fn raster(samples: &[f32], view: View, cancelled: impl Fn() -> bool) -> Option<Tile> {
    let [columns, rows] = view.size;
    let bins: Vec<Range<usize>> = (0..rows).map(|row| view.bins(row)).collect();
    let mut analyzer = Analyzer::new();
    let mut amplitudes = vec![0.0f32; columns * rows];
    // the center in the analyzer, which neighbors share when zoomed in
    let mut held = None;
    for column in 0..columns {
        let Some([a, b]) = view.samples(column, column + 1, samples.len()) else {
            continue;
        };
        let count = ((b - a) / HOP).ceil().max(1.0) as usize;
        for k in 0..count {
            if cancelled() {
                return None;
            }
            let center = (a + (k as f64 + 0.5) * (b - a) / count as f64).round() as usize;
            if held != Some(center) {
                analyzer.analyze(samples, center);
                held = Some(center);
            }
            for (row, bins) in bins.iter().enumerate() {
                let cell = &mut amplitudes[row * columns + column];
                *cell = bins
                    .clone()
                    .map(|bin| analyzer.amplitude(bin))
                    .fold(*cell, f32::max);
            }
        }
    }
    let mut pixels = Vec::with_capacity(amplitudes.len() * 4);
    for row in amplitudes.chunks_exact(columns).rev() {
        for amplitude in row {
            // squared, so that opacity follows the level: a lane is mostly
            // background noise, which should not hide what stands out of it
            let strength = level(*amplitude, 1.0).powi(2);
            pixels.extend(heat(strength, view.color));
        }
    }
    Some(Tile {
        view,
        image: image_from_bgra(columns as u32, rows as u32, pixels),
        amplitudes,
    })
}

/// The samples and the view a picture is of.
struct Job {
    samples: Weak<Vec<f32>>,
    view: View,
}

impl Job {
    fn is_of(&self, signal: &Signal) -> bool {
        self.samples.ptr_eq(&Arc::downgrade(signal.shared()))
    }

    fn is(&self, signal: &Signal, view: &View) -> bool {
        self.is_of(signal) && self.view == *view
    }
}

/// One lane's picture: the last one finished, and the next on its way.
#[derive(Default)]
pub(crate) struct Spectrogram {
    shown: Option<(Job, Tile)>,
    running: Option<(Job, Task<()>)>,
}

impl Spectrogram {
    /// Free the picture. For when the lane goes away.
    pub fn clear(&mut self, cx: &mut App) {
        self.running = None;
        if let Some((_, tile)) = self.shown.take() {
            cx.drop_image(tile.image, None);
        }
    }

    /// The last picture finished of `signal`.
    pub fn tile(&self, signal: &Signal) -> Option<&Tile> {
        self.shown
            .as_ref()
            .filter(|(job, _)| job.is_of(signal))
            .map(|(_, tile)| tile)
    }

    /// Ask for the picture of `view`, on every frame. One job runs at a
    /// time: during a zoom or a pan it is left to finish, so the picture
    /// keeps up, unless it is much longer than the one now asked for.
    pub fn request(&mut self, signal: &Signal, view: View, cx: &mut Context<Self>) {
        if self
            .shown
            .as_ref()
            .is_some_and(|(j, _)| j.is(signal, &view))
        {
            self.running = None;
            return;
        }
        let len = signal.len();
        if let Some((job, _)) = &self.running {
            let short = job.view.work(len) <= 2.0 * view.work(len);
            if job.is(signal, &view) || (job.is_of(signal) && short) {
                return;
            }
        }
        let samples = signal.shared().clone();
        let job = Job {
            samples: Arc::downgrade(&samples),
            view,
        };
        let task = cx.spawn(async move |this, cx| {
            // dropping this task, for another job, also stops its worker
            let guard = Arc::new(());
            let ticket = Arc::downgrade(&guard);
            let tile = cx
                .background_executor()
                .spawn(async move { raster(&samples, view, || ticket.strong_count() == 0) })
                .await;
            drop(guard);
            let _ = this.update(cx, |this, cx| {
                // the task is done: letting go of it here cancels nothing
                if let (Some((job, _)), Some(tile)) = (this.running.take(), tile) {
                    if let Some((_, old)) = this.shown.replace((job, tile)) {
                        cx.drop_image(old.image, None);
                    }
                }
                cx.notify();
            });
        });
        self.running = Some((job, task));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // a second of sound at a rate that puts a bin on every hertz
    const RATE: f64 = N as f64;

    fn view(x: [f64; 2], y: [f64; 2], size: [usize; 2]) -> View {
        View {
            spans: [x, y],
            scales: [AxisScale::Linear; 2],
            size,
            color: gpui_kit::rgb(0x9d8cff),
            x0: 0.0,
            dx: 1.0 / RATE,
        }
    }

    fn tone(hz: f64, count: usize) -> Vec<f32> {
        (0..count)
            .map(|i| 0.5 * (std::f64::consts::TAU * hz * i as f64 / RATE).sin() as f32)
            .collect()
    }

    /// The row and the amplitude of the loudest cell of `column`.
    fn loudest(tile: &Tile, column: usize) -> (usize, f32) {
        let columns = tile.view.size[0];
        (0..tile.view.size[1])
            .map(|row| (row, tile.amplitudes[row * columns + column]))
            .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    }

    #[test]
    fn a_tone_shows_at_its_frequency_on_both_scales() {
        let samples = tone(300.0, 4 * N);
        let linear = view([0.0, 4.0], [0.0, 2048.0], [40, 128]);
        let tile = raster(&samples, linear, || false).expect("not cancelled");
        // 16 Hz a row: 300 Hz is in the 19th
        let (row, amplitude) = loudest(&tile, 20);
        assert_eq!(row, 18);
        assert!((amplitude - 0.5).abs() < 1e-3);
        // read back at the pointer, and drawn with the low rows at the bottom
        assert_eq!(tile.amplitude([2.05, 300.0]), Some(amplitude));
        assert_eq!(tile.amplitude([5.0, 300.0]), None);
        let bytes = tile.image.as_bytes(0).expect("one frame");
        let alpha = |row: usize| bytes[((127 - row) * 40 + 20) * 4 + 3];
        assert!(alpha(18) > 230 && alpha(100) == 0);

        // 10 to 1000 Hz over two decades
        let mut log = view([0.0, 4.0], [1.0, 3.0], [40, 100]);
        log.scales[1] = AxisScale::Log;
        let tile = raster(&samples, log, || false).expect("not cancelled");
        let expected = ((300f64.log10() - 1.0) / 2.0 * 100.0) as usize;
        assert_eq!(loudest(&tile, 20).0, expected);
    }

    #[test]
    fn a_click_survives_any_zoom_and_silence_stays_clear() {
        let mut samples = vec![0.0f32; 400 * N];
        samples[200 * N + 700] = 1.0;
        let alone = 2.0 / N as f32 * 2.0;
        // 40 s a column, then a few samples a column
        for (x, column) in [
            ([0.0, 400.0], 5),
            ([200.0 + 690.0 / RATE, 200.0 + 710.0 / RATE], 5),
        ] {
            let tile = raster(&samples, view(x, [0.0, 2048.0], [10, 16]), || false)
                .expect("not cancelled");
            let peak = loudest(&tile, column).1;
            assert!(peak > alone * 0.84 && peak <= alone * 1.001, "{peak}");
        }
        let tile = raster(
            &samples,
            view([0.0, 100.0], [0.0, 2048.0], [10, 16]),
            || false,
        )
        .expect("not cancelled");
        assert!(tile.amplitudes.iter().all(|a| *a == 0.0));
    }

    #[test]
    fn nothing_is_drawn_past_the_recording_or_half_the_rate() {
        let samples = vec![1.0f32; N];
        // half a second either side of the sound, and up to twice the band
        let around = view([-1.0, 2.0], [0.0, 4096.0], [30, 64]);
        let tile = raster(&samples, around, || false).expect("not cancelled");
        assert_eq!(loudest(&tile, 2).1, 0.0);
        assert!(loudest(&tile, 15).1 > 0.9);
        assert_eq!(loudest(&tile, 25).1, 0.0);
        assert!((32..64).all(|row| around.bins(row).is_empty()));
        for samples in [&[][..], &[f32::NAN, f32::INFINITY][..]] {
            let tile = raster(samples, around, || false).expect("not cancelled");
            assert!(tile.amplitudes.iter().all(|a| *a == 0.0));
        }
        assert!(raster(&samples, around, || true).is_none());
    }

    #[test]
    fn rows_share_out_the_bins_without_a_gap() {
        for rows in [7, 100, 1024] {
            let all = view([0.0, 1.0], [0.0, 2048.0], [1, rows]);
            let mut next = 0;
            for row in 0..rows {
                let bins = all.bins(row);
                assert_eq!(bins.start, next, "row {row} of {rows}");
                next = bins.end;
            }
            assert_eq!(next, BINS);
        }
        // finer than a bin: the nearest
        let close = view([0.0, 1.0], [100.0, 102.0], [1, 10]);
        assert_eq!(close.bins(0), 100..101);
        assert_eq!(close.bins(9), 102..103);
    }

    #[test]
    fn an_earlier_picture_moves_with_the_axes() {
        let tile = raster(
            &tone(300.0, N),
            view([0.0, 1.0], [0.0, 2048.0], [8, 8]),
            || false,
        )
        .expect("not cancelled");
        let well = Bounds::new(
            gpui_kit::point(px(0.0), px(0.0)),
            gpui_kit::size(px(100.0), px(100.0)),
        );
        let mut map = PlotMap {
            bounds: well,
            well,
            spans: [[0.0, 1.0], [0.0, 2048.0]],
            scales: [AxisScale::Linear; 2],
        };
        assert_eq!(tile.place(&map), Some(well));
        map.spans[0] = [0.5, 1.0];
        let place = tile.place(&map).expect("still useful");
        assert_eq!((place.left(), place.right()), (px(-100.0), px(100.0)));
        // stretched to a smear, or on another scale: not shown
        map.spans[0] = [0.5, 0.501];
        assert_eq!(tile.place(&map), None);
        map.spans[0] = [0.0, 1.0];
        map.scales[1] = AxisScale::Log;
        assert_eq!(tile.place(&map), None);
    }
}
