//! What a [`Plot`](super::Plot) draws: [`Series`] of samples, how each is
//! drawn ([`TraceStyle`]), and [`Signal`], a long evenly sampled recording
//! that draws right however many samples share a pixel.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{App, Entity, Pixels, Point, Rgba, SharedString};

use super::axis::AxisScale;
use super::bands::Tint;
use super::spectrogram::Spectrogram;
use crate::theme::{accent, pal, rgb8};

/// How a series is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeriesKind {
    /// Straight segments between the samples.
    #[default]
    Line,
    /// Each value held until the next sample: for sampled-and-held signals
    /// and histograms.
    Steps,
    /// A dot at each sample, no line.
    Points,
}

impl SeriesKind {
    pub const ALL: [SeriesKind; 3] = [SeriesKind::Line, SeriesKind::Steps, SeriesKind::Points];

    /// The kind's name in a saved line.
    pub const fn key(self) -> &'static str {
        match self {
            SeriesKind::Line => "line",
            SeriesKind::Steps => "steps",
            SeriesKind::Points => "points",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// The stroke of a line: a trace, a marker line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineType {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl LineType {
    pub const ALL: [LineType; 3] = [LineType::Solid, LineType::Dashed, LineType::Dotted];

    /// The dash and gap lengths in points for a line `width` wide, or
    /// `None` for a solid one.
    pub fn dashes(self, width: f32) -> Option<[f32; 2]> {
        match self {
            LineType::Solid => None,
            LineType::Dashed => Some([4.0 * width.max(1.0) + 2.0, 3.0 * width.max(1.0)]),
            LineType::Dotted => Some([width.max(1.0), 2.0 * width.max(1.0) + 1.0]),
        }
    }

    /// The type's name in a saved line.
    pub const fn key(self) -> &'static str {
        match self {
            LineType::Solid => "solid",
            LineType::Dashed => "dashed",
            LineType::Dotted => "dotted",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// The narrowest and widest line a style holds, in points.
pub const LINE_WIDTHS: [f32; 2] = [0.5, 8.0];

/// How one trace is drawn: what the app gives a [`Series`], and what the
/// user changes from the plot's "Edit style" (kept in
/// [`PlotState`](super::PlotState) by the series' name).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceStyle {
    /// `None` takes the series' turn in [`series_color`].
    pub color: Option<[u8; 3]>,
    /// Line width in points; the dots of [`SeriesKind::Points`] are one
    /// point wider in radius.
    pub width: f32,
    pub line: LineType,
    pub kind: SeriesKind,
}

impl Default for TraceStyle {
    fn default() -> Self {
        TraceStyle {
            color: None,
            width: 1.5,
            line: LineType::Solid,
            kind: SeriesKind::Line,
        }
    }
}

impl TraceStyle {
    /// The style with its width inside [`LINE_WIDTHS`].
    pub fn normalized(mut self) -> Self {
        self.width = if self.width.is_finite() {
            self.width.clamp(LINE_WIDTHS[0], LINE_WIDTHS[1])
        } else {
            1.5
        };
        self
    }
}

/// The color the `index`-th series of a plot draws in when it names none:
/// the accent, then the palette's signal colors in an order that keeps
/// neighbors apart, around again after six.
pub fn series_color(index: usize, cx: &App) -> Rgba {
    let p = pal(cx);
    [accent(cx), p.live, p.warn, p.blue, p.danger, p.ink_2][index % 6]
}

/// `rgb` as an opaque color.
pub(crate) fn color_of([r, g, b]: [u8; 3]) -> Rgba {
    rgb8(r, g, b)
}

/// The samples behind a series.
#[derive(Clone)]
pub(crate) enum Data {
    /// `[x, y]` pairs, and whether x never goes back along them.
    Points(Rc<[[f64; 2]]>, bool),
    Signal(Rc<Signal>),
    /// A signal by frequency: y is in hertz when x is in seconds.
    Spectrogram(Rc<Signal>, Entity<Spectrogram>),
}

/// One named set of samples.
#[derive(Clone)]
pub struct Series {
    pub(crate) name: SharedString,
    pub(crate) data: Data,
    pub(crate) style: TraceStyle,
    pub(super) marker: Option<(MarkerShape, f32)>,
    pub(super) columns: Option<Columns>,
    /// Draw a signal's RMS band inside its peaks.
    pub(crate) rms: bool,
    /// Color a signal by its frequencies, split at these two.
    pub(crate) tint: Option<(Entity<Tint>, [f64; 2])>,
}

/// Glyph at a sample on a Cartesian or polar trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerShape {
    /// Filled circle.
    Circle,
    /// Axis-aligned square.
    Square,
    /// Square standing on one corner.
    Diamond,
    /// Upward triangle.
    Triangle,
    /// Plus sign.
    Cross,
}

#[derive(Clone, Copy)]
pub(super) struct Columns {
    pub baseline: f64,
    /// Full width in x units; `None` for a hairline stem.
    pub width: Option<f64>,
}

impl Series {
    /// A line through `points`, each an `[x, y]`.
    pub fn new(name: impl Into<SharedString>, points: impl IntoIterator<Item = [f64; 2]>) -> Self {
        Self::shared(name, points.into_iter().collect())
    }

    /// A line through the pairs of `xs` and `ys` (as many as the shorter
    /// one has).
    pub fn xy(name: impl Into<SharedString>, xs: &[f64], ys: &[f64]) -> Self {
        Self::new(name, xs.iter().zip(ys).map(|(&x, &y)| [x, y]))
    }

    /// A line through evenly spaced samples: `ys[i]` at `x0 + i * dx`. For
    /// a short signal; a long one draws faster and truer as a
    /// [`Signal`] ([`Series::signal`]).
    pub fn samples(name: impl Into<SharedString>, x0: f64, dx: f64, ys: &[f64]) -> Self {
        Self::new(
            name,
            ys.iter().enumerate().map(|(i, &y)| [x0 + i as f64 * dx, y]),
        )
    }

    /// A line through points the app already keeps behind an `Rc`: nothing
    /// is copied.
    pub fn shared(name: impl Into<SharedString>, points: Rc<[[f64; 2]]>) -> Self {
        let rising = points.windows(2).all(|w| w[0][0] <= w[1][0]);
        Series {
            name: name.into(),
            data: Data::Points(points, rising),
            style: TraceStyle::default(),
            marker: None,
            columns: None,
            rms: false,
            tint: None,
        }
    }

    /// A recording drawn from its [`Signal`]: its peaks per pixel column
    /// while many samples share one, the samples themselves once they are
    /// apart.
    pub fn signal(name: impl Into<SharedString>, signal: &Rc<Signal>) -> Self {
        Series {
            name: name.into(),
            data: Data::Signal(signal.clone()),
            marker: None,
            columns: None,
            style: TraceStyle {
                width: 1.0,
                ..TraceStyle::default()
            },
            rms: false,
            tint: None,
        }
    }

    /// A recording's frequencies over time, its picture kept in `picture`.
    pub(crate) fn spectrogram(
        name: impl Into<SharedString>,
        signal: &Rc<Signal>,
        picture: &Entity<Spectrogram>,
    ) -> Self {
        Series {
            data: Data::Spectrogram(signal.clone(), picture.clone()),
            ..Self::signal(name, signal)
        }
    }

    /// Also draw a signal's RMS level as a solid band inside its lighter
    /// peaks, as audio editors do. Only a [`Series::signal`] has one.
    pub fn rms(mut self, show: bool) -> Self {
        self.rms = show;
        self
    }

    /// Color a [`Series::signal`] by how its low, middle and high bands
    /// compare, which meet at `splits` (cycles per unit of x).
    pub(crate) fn tint(mut self, tint: &Entity<Tint>, splits: [f64; 2]) -> Self {
        self.tint = Some((tint.clone(), splits));
        self
    }

    /// The whole style at once.
    pub fn style(mut self, style: TraceStyle) -> Self {
        self.style = style.normalized();
        self
    }

    /// Draw in `color` instead of the series' turn in [`series_color`].
    pub fn color(mut self, color: Rgba) -> Self {
        self.style.color = Some(crate::color_picker::rgb_bytes(color));
        self
    }

    /// Draw as [`SeriesKind::Steps`].
    pub fn steps(mut self) -> Self {
        self.style.kind = SeriesKind::Steps;
        self
    }

    /// Draw as [`SeriesKind::Points`].
    pub fn points(mut self) -> Self {
        self.style.kind = SeriesKind::Points;
        self
    }

    /// Put glyphs on the samples, keeping the line unless `.points()` is
    /// also set. Radius is in points (1 to 16). For explicit pairs, not recordings.
    pub fn markers(mut self, shape: MarkerShape, radius: f32) -> Self {
        if radius.is_finite() {
            self.marker = Some((shape, radius.clamp(1., 16.)));
        }
        self
    }

    /// Draw each pair as an independent vertical stroke from `baseline`.
    /// For Cartesian pairs only. On a log y axis a nonpositive baseline
    /// starts at the bottom of the visible range.
    pub fn stems(mut self, baseline: f64) -> Self {
        if baseline.is_finite() && matches!(self.data, Data::Points(..)) {
            self.style.kind = SeriesKind::Line;
            self.columns = Some(Columns {
                baseline,
                width: None,
            });
        }
        self
    }

    /// Like [`stems`](Self::stems) with filled bars of full `width` in x units.
    pub fn bars(mut self, baseline: f64, width: f64) -> Self {
        if baseline.is_finite()
            && width.is_finite()
            && width > 0.
            && matches!(self.data, Data::Points(..))
        {
            self.style.kind = SeriesKind::Line;
            self.columns = Some(Columns {
                baseline,
                width: Some(width),
            });
        }
        self
    }

    /// Count finite values in equal bins. Bins include their left edge;
    /// the last also includes the right endpoint. Outliers are ignored.
    /// Returns `None` for invalid ranges or bin counts outside 1..=65536.
    pub fn histogram(
        name: impl Into<SharedString>,
        values: &[f64],
        range: [f64; 2],
        bins: usize,
    ) -> Option<Self> {
        if !(1..=65536).contains(&bins) || !super::axis::valid_range(range) {
            return None;
        }
        let [lo, hi] = range;
        let width = (hi - lo) / bins as f64;
        if lo + width <= lo || hi - width >= hi {
            return None;
        }
        let mut counts = vec![0.; bins];
        for &v in values {
            if let Some(i) = super::axis::bin(range, bins, v) {
                counts[i] += 1.;
            }
        }
        Some(Self::samples(name, lo + width * 0.5, width, &counts).bars(0., width))
    }

    /// A dashed line.
    pub fn dashed(mut self) -> Self {
        self.style.line = LineType::Dashed;
        self
    }

    /// A dotted line.
    pub fn dotted(mut self) -> Self {
        self.style.line = LineType::Dotted;
        self
    }

    /// The line's width in points (1.5 by default).
    pub fn width(mut self, width: f32) -> Self {
        self.style.width = width;
        self.style = self.style.normalized();
        self
    }

    /// The series' name: its legend entry, and what its style and hidden
    /// state are kept by.
    pub fn name(&self) -> &SharedString {
        &self.name
    }

    /// How many samples it has.
    pub fn len(&self) -> usize {
        match &self.data {
            Data::Points(points, _) => points.len(),
            Data::Signal(signal) | Data::Spectrogram(signal, _) => signal.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The smallest and largest place of its samples along x (`axis` 0) or
    /// y (`axis` 1), if any sample has a place there.
    pub(crate) fn extent(&self, axis: usize, scale: AxisScale) -> Option<[f64; 2]> {
        match &self.data {
            Data::Points(points, _) => {
                let samples = points.iter().filter_map(|pt| scale.place(pt[axis]));
                match (axis, self.columns) {
                    (1, Some(c)) if !points.is_empty() => {
                        super::axis::extent(samples.chain(scale.place(c.baseline)))
                    }
                    (0, Some(Columns { width: Some(w), .. })) => super::axis::extent(
                        points
                            .iter()
                            .flat_map(|pt| [pt[0] - w * 0.5, pt[0], pt[0] + w * 0.5])
                            .filter_map(|x| scale.place(x)),
                    ),
                    _ => super::axis::extent(samples),
                }
            }
            Data::Signal(signal) | Data::Spectrogram(signal, _) => {
                let values = match &self.data {
                    _ if axis == 0 => signal.span()?,
                    Data::Spectrogram(..) => signal.band(scale)?,
                    _ => signal.range()?,
                };
                let mut placed = values.into_iter().filter_map(|v| scale.place(v));
                // a log axis has no place for the low end of a signal
                // around zero: show what it can
                match (placed.next(), placed.next()) {
                    (Some(lo), Some(hi)) => Some([lo, hi]),
                    (Some(one), None) => Some([one, one]),
                    _ => None,
                }
            }
        }
    }

    /// Whether it is drawn over frequency instead of level.
    pub(crate) fn is_spectrogram(&self) -> bool {
        matches!(self.data, Data::Spectrogram(..))
    }

    /// The sample nearest the value `x`, as an `[x, y]`, with its index. A
    /// spectrogram has no one value at an x.
    pub(crate) fn nearest(&self, x: f64) -> Option<(usize, [f64; 2])> {
        match &self.data {
            Data::Signal(signal) => {
                let i = signal.index_at(x)?;
                Some((i, [signal.x(i), signal.samples[i] as f64]))
            }
            Data::Spectrogram(..) => None,
            Data::Points(points, true) => {
                let after = points.partition_point(|pt| pt[0] < x);
                [after.checked_sub(1), Some(after)]
                    .into_iter()
                    .flatten()
                    .filter(|i| *i < points.len())
                    .min_by(|a, b| {
                        (points[*a][0] - x)
                            .abs()
                            .total_cmp(&(points[*b][0] - x).abs())
                    })
                    .map(|i| (i, points[i]))
            }
            Data::Points(points, false) => points
                .iter()
                .enumerate()
                .filter(|(_, pt)| pt[0].is_finite())
                .min_by(|a, b| (a.1[0] - x).abs().total_cmp(&(b.1[0] - x).abs()))
                .map(|(i, pt)| (i, *pt)),
        }
    }
}

/// The part of `points` that can show within `span` on the x axis: for
/// samples in rising x order, those inside plus one either side, found by
/// bisection; otherwise all of them.
pub(crate) fn visible(
    points: &[[f64; 2]],
    rising: bool,
    scale: AxisScale,
    span: [f64; 2],
) -> std::ops::Range<usize> {
    if !rising {
        return 0..points.len();
    }
    let (lo, hi) = (scale.value(span[0]), scale.value(span[1]));
    let start = points.partition_point(|pt| pt[0] < lo).saturating_sub(1);
    let end = (points.partition_point(|pt| pt[0] <= hi) + 1).min(points.len());
    start..end.max(start)
}

/// `run` thinned to at most four points per pixel column: the first, the
/// lowest, the highest and the last of each, in the order they came. The
/// line through them covers the same pixels as the line through them all.
/// A run that doubles back in x is left as it is.
pub(crate) fn envelope(run: &[Point<Pixels>]) -> Vec<Point<Pixels>> {
    if run.windows(2).any(|w| w[1].x < w[0].x) {
        return run.to_vec();
    }
    let mut out = Vec::with_capacity(run.len().min(4096));
    let mut i = 0;
    while i < run.len() {
        let column = run[i].x.as_f32().floor();
        let mut j = i;
        let (mut lo, mut hi) = (i, i);
        while j < run.len() && run[j].x.as_f32().floor() == column {
            if run[j].y < run[lo].y {
                lo = j;
            }
            if run[j].y > run[hi].y {
                hi = j;
            }
            j += 1;
        }
        let mut keep = [i, lo.min(hi), lo.max(hi), j - 1];
        keep.sort_unstable();
        let mut last = usize::MAX;
        for k in keep {
            if k != last {
                out.push(run[k]);
                last = k;
            }
        }
        i = j;
    }
    out
}

/// How many samples one block of a [`Signal`]'s first summary holds, and
/// how many blocks of one summary make a block of the next.
const FAN: usize = 4;

/// The peaks and the mean square of every block of a signal, at one block
/// size.
struct Summary {
    block: usize,
    min: Vec<f32>,
    max: Vec<f32>,
    square: Vec<f32>,
}

/// What a stretch of a signal covers: its lowest and highest sample and
/// its RMS level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

/// A long, evenly sampled recording: an audio file, a sensor log, a
/// simulation's probe.
///
/// Drawing every sample of a long recording is slow, and drawing every
/// n-th one is wrong: a narrow peak between the ones drawn vanishes, and a
/// tone near the pixel rate turns into a slow wobble that is not in the
/// data. A `Signal` keeps, beside the samples, the lowest and highest
/// sample of every 4, every 16, every 64 and so on. A pixel column that
/// covers many samples is then drawn from its lowest to its highest
/// sample, read from the summaries in a few dozen lookups: every peak
/// shows at every zoom, in the column it belongs to, and a frame costs the
/// same for a second of sound as for an hour. The summaries take about as
/// much memory again as the samples themselves.
///
/// Build it once, when the recording is loaded, and keep it in an `Rc`:
///
/// ```
/// use std::rc::Rc;
/// use gpui_glass::plot::{Series, Signal};
///
/// let samples: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.05).sin()).collect();
/// let signal = Rc::new(Signal::from_rate(samples, 48_000.0));
/// assert_eq!(signal.len(), 48_000);
/// let series = Series::signal("Left", &signal);
/// # let _ = series;
/// ```
pub struct Signal {
    /// Shared with the worker that draws its spectrogram.
    samples: Arc<Vec<f32>>,
    x0: f64,
    dx: f64,
    summaries: Vec<Summary>,
}

impl Signal {
    /// `samples` spaced `dx` apart along x, the first at x = 0.
    pub fn new(samples: impl Into<Vec<f32>>, dx: f64) -> Self {
        let samples: Vec<f32> = samples.into();
        let dx = if dx.is_finite() && dx > 0.0 { dx } else { 1.0 };
        let mut summaries: Vec<Summary> = Vec::new();
        // the first summary reads the samples, each next one the one before
        let mut block = FAN;
        while samples.len() / block >= 2 {
            let count = samples.len().div_ceil(block);
            let mut next = Summary {
                block,
                min: Vec::with_capacity(count),
                max: Vec::with_capacity(count),
                square: Vec::with_capacity(count),
            };
            match summaries.last() {
                None => {
                    for chunk in samples.chunks(FAN) {
                        let (mut lo, mut hi, mut sq) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
                        let mut n = 0;
                        for &v in chunk.iter().filter(|v| v.is_finite()) {
                            lo = lo.min(v);
                            hi = hi.max(v);
                            sq += v * v;
                            n += 1;
                        }
                        next.min.push(lo);
                        next.max.push(hi);
                        next.square.push(if n > 0 { sq / n as f32 } else { 0.0 });
                    }
                }
                Some(prev) => {
                    for at in (0..prev.min.len()).step_by(FAN) {
                        let end = (at + FAN).min(prev.min.len());
                        let lo = prev.min[at..end]
                            .iter()
                            .copied()
                            .fold(f32::INFINITY, f32::min);
                        let hi = prev.max[at..end]
                            .iter()
                            .copied()
                            .fold(f32::NEG_INFINITY, f32::max);
                        let sq = prev.square[at..end].iter().sum::<f32>() / (end - at) as f32;
                        next.min.push(lo);
                        next.max.push(hi);
                        next.square.push(sq);
                    }
                }
            }
            summaries.push(next);
            block *= FAN;
        }
        Signal {
            samples: Arc::new(samples),
            x0: 0.0,
            dx,
            summaries,
        }
    }

    /// `samples` taken `rate` times per unit of x: 48 000 per second, say,
    /// for an x axis in seconds.
    pub fn from_rate(samples: impl Into<Vec<f32>>, rate: f64) -> Self {
        Self::new(samples, 1.0 / rate)
    }

    /// Put the first sample at `x0` instead of 0.
    pub fn starting_at(mut self, x0: f64) -> Self {
        if x0.is_finite() {
            self.x0 = x0;
        }
        self
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The samples themselves.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// The samples, for work on another thread.
    pub(crate) fn shared(&self) -> &Arc<Vec<f32>> {
        &self.samples
    }

    /// The frequencies its spectrogram covers on an axis with `scale`: from
    /// zero, or the first a transform tells from it, to half the sample
    /// rate. In cycles per unit of x.
    pub(crate) fn band(&self, scale: AxisScale) -> Option<[f64; 2]> {
        let first = match scale {
            AxisScale::Linear => 0.0,
            AxisScale::Log => 1.0 / (crate::spectrum::N as f64 * self.dx),
        };
        (!self.is_empty()).then(|| [first, 0.5 / self.dx])
    }

    /// The distance along x from one sample to the next.
    pub fn dx(&self) -> f64 {
        self.dx
    }

    /// Where sample `index` sits along x.
    pub fn x(&self, index: usize) -> f64 {
        self.x0 + index as f64 * self.dx
    }

    /// The x of the first and the last sample, if there are any.
    pub fn span(&self) -> Option<[f64; 2]> {
        (!self.is_empty()).then(|| [self.x0, self.x(self.len() - 1)])
    }

    /// The lowest and highest sample of the whole signal.
    pub fn range(&self) -> Option<[f64; 2]> {
        let peak = self.peak(0, self.len())?;
        Some([peak.min as f64, peak.max as f64])
    }

    /// The sample nearest `x`, if the signal has any.
    pub fn index_at(&self, x: f64) -> Option<usize> {
        if self.is_empty() || !x.is_finite() {
            return None;
        }
        let i = ((x - self.x0) / self.dx).round();
        Some(i.clamp(0.0, (self.len() - 1) as f64) as usize)
    }

    /// The peaks and RMS of samples `from..to`, exactly, in a few dozen
    /// lookups however long the stretch is: the whole blocks inside it are
    /// read from the summaries, coarsest in the middle, and only the few
    /// samples at its ends from the signal itself. `None` for an empty
    /// stretch, or one with no finite sample.
    pub fn peak(&self, from: usize, to: usize) -> Option<Peak> {
        let (mut a, mut b) = (from, to.min(self.len()));
        if a >= b {
            return None;
        }
        // lowest, highest, sum of squares and how many samples it is of
        let mut acc = (f32::INFINITY, f32::NEG_INFINITY, 0.0f64, 0usize);
        let mut sample = |v: f32| {
            if v.is_finite() {
                acc = (
                    acc.0.min(v),
                    acc.1.max(v),
                    acc.2 + (v * v) as f64,
                    acc.3 + 1,
                );
            }
        };
        // the ends that do not fill a block of the first summary
        while a < b && a % FAN != 0 {
            sample(self.samples[a]);
            a += 1;
        }
        while b > a && b % FAN != 0 {
            b -= 1;
            sample(self.samples[b]);
        }
        if self.summaries.is_empty() {
            for &v in &self.samples[a..b] {
                sample(v);
            }
            a = b;
        }
        let len = self.len();
        let mut block = |s: &Summary, i: usize| {
            if s.min[i] <= s.max[i] {
                // the last block of a summary may be short
                let n = s.block.min(len - i * s.block);
                acc = (
                    acc.0.min(s.min[i]),
                    acc.1.max(s.max[i]),
                    acc.2 + s.square[i] as f64 * n as f64,
                    acc.3 + n,
                );
            }
        };
        // now `a..b` counts blocks of each summary in turn
        (a, b) = (a / FAN, b / FAN);
        for (level, s) in self.summaries.iter().enumerate() {
            if a >= b {
                break;
            }
            if level + 1 == self.summaries.len() {
                for i in a..b {
                    block(s, i);
                }
                break;
            }
            while a < b && a % FAN != 0 {
                block(s, a);
                a += 1;
            }
            while b > a && b % FAN != 0 {
                b -= 1;
                block(s, b);
            }
            (a, b) = (a / FAN, b / FAN);
        }
        let (lo, hi, squares, n) = acc;
        (lo <= hi && n > 0).then(|| Peak {
            min: lo,
            max: hi,
            rms: (squares / n as f64).max(0.0).sqrt() as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px};

    #[test]
    fn only_the_samples_in_view_are_drawn() {
        let points: Vec<[f64; 2]> = (0..100).map(|i| [i as f64, 0.0]).collect();
        let l = AxisScale::Linear;
        // 10 to 20 shows, with one sample either side for the line in
        assert_eq!(visible(&points, true, l, [10.0, 20.0]), 9..22);
        assert_eq!(visible(&points, true, l, [-5.0, 500.0]), 0..100);
        assert_eq!(visible(&points, true, l, [200.0, 300.0]), 99..100);
        // a curve that doubles back is drawn whole
        let circle = [[0.0, 0.0], [1.0, 1.0], [0.0, 2.0]];
        assert_eq!(visible(&circle, false, l, [5.0, 6.0]), 0..3);
        assert_eq!(visible(&[], true, l, [0.0, 1.0]), 0..0);
    }

    #[test]
    fn a_dense_run_thins_to_its_envelope() {
        // 10 000 samples of a sine over 100 px
        let run: Vec<Point<Pixels>> = (0..10_000)
            .map(|i| {
                let x = i as f32 * 0.01;
                point(px(x), px((i as f32 * 0.37).sin() * 50.0))
            })
            .collect();
        let thin = envelope(&run);
        assert!(thin.len() <= 400, "{} points", thin.len());
        assert_eq!(thin.first(), run.first());
        assert_eq!(thin.last(), run.last());
        // the extremes of every column survive
        for column in 0..100 {
            let of = |points: &[Point<Pixels>]| {
                points
                    .iter()
                    .filter(|p| p.x.as_f32().floor() == column as f32)
                    .map(|p| p.y.as_f32())
                    .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
            };
            assert_eq!(of(&thin), of(&run), "column {column}");
        }
        // x never goes back
        assert!(thin.windows(2).all(|w| w[0].x <= w[1].x));
        // a loop is left alone
        let circle = [
            point(px(0.0), px(0.0)),
            point(px(1.0), px(1.0)),
            point(px(0.0), px(2.0)),
        ];
        assert_eq!(envelope(&circle), circle);
    }

    #[test]
    fn discrete_series_fit_the_baseline_and_bin_edges() {
        let s = Series::new("Arrival", [[1., -5.], [3., -9.]]).stems(-40.);
        assert_eq!(s.extent(1, AxisScale::Linear), Some([-40., -5.]));
        assert_eq!(s.nearest(2.8), Some((1, [3., -9.])));
        let values = [-1., 0., 0.99, 1., 1., 2., 3., f64::NAN, f64::INFINITY];
        let hist = Series::histogram("bins", &values, [0., 2.], 2).unwrap();
        assert_eq!(hist.extent(0, AxisScale::Linear), Some([0., 2.]));
        assert_eq!(hist.extent(1, AxisScale::Linear), Some([0., 3.]));
        assert_eq!(hist.nearest(0.), Some((0, [0.5, 2.])));
        assert_eq!(hist.nearest(2.), Some((1, [1.5, 3.])));
        let decimal =
            Series::histogram("edges", &[0.29, 0.29_f64.next_down()], [0., 1.], 100).unwrap();
        assert_eq!(decimal.nearest(0.285).unwrap().1[1], 1.);
        assert_eq!(decimal.nearest(0.295).unwrap().1[1], 1.);
        assert!(Series::histogram("", &values, [1., 1.], 2).is_none());
        assert!(Series::histogram("", &values, [0., 1.], 0).is_none());
        assert!(Series::histogram("", &values, [0., 1.], usize::MAX).is_none());
    }

    #[test]
    fn series_pair_and_space_their_samples() {
        let s = Series::xy("a", &[1.0, 2.0, 3.0], &[10.0, 20.0]);
        let Data::Points(points, rising) = &s.data else {
            panic!("points")
        };
        assert_eq!(&**points, &[[1.0, 10.0], [2.0, 20.0]]);
        assert!(*rising);
        let s = Series::samples("b", 0.5, 0.25, &[7.0, 8.0, 9.0]);
        let Data::Points(points, _) = &s.data else {
            panic!("points")
        };
        assert_eq!(&**points, &[[0.5, 7.0], [0.75, 8.0], [1.0, 9.0]]);
        assert_eq!(s.style.kind, SeriesKind::Line);
        assert_eq!(s.clone().steps().style.kind, SeriesKind::Steps);
        assert_eq!(s.clone().points().style.kind, SeriesKind::Points);
        assert_eq!(s.clone().dashed().style.line, LineType::Dashed);
        // widths stay in range
        assert_eq!(s.clone().width(100.0).style.width, LINE_WIDTHS[1]);
        assert_eq!(s.width(f32::NAN).style.width, 1.5);
        // a curve that goes back in x is not "rising"
        let loop_ = Series::new("c", [[0.0, 0.0], [1.0, 1.0], [0.5, 2.0]]);
        assert!(matches!(loop_.data, Data::Points(_, false)));
    }

    #[test]
    fn the_nearest_sample_is_found_either_way() {
        let rising = Series::new("a", (0..10).map(|i| [i as f64, i as f64 * 10.0]));
        assert_eq!(rising.nearest(3.4), Some((3, [3.0, 30.0])));
        assert_eq!(rising.nearest(3.6), Some((4, [4.0, 40.0])));
        assert_eq!(rising.nearest(-5.0), Some((0, [0.0, 0.0])));
        assert_eq!(rising.nearest(50.0), Some((9, [9.0, 90.0])));
        let back = Series::new("b", [[0.0, 1.0], [2.0, 2.0], [1.0, 3.0]]);
        assert_eq!(back.nearest(1.2), Some((2, [1.0, 3.0])));
        assert_eq!(Series::new("c", []).nearest(1.0), None);
        let signal = Rc::new(Signal::new(vec![0.0, 1.0, 4.0, 9.0], 0.5).starting_at(10.0));
        let s = Series::signal("d", &signal);
        assert_eq!(s.nearest(10.9), Some((2, [11.0, 4.0])));
        assert_eq!(s.nearest(0.0), Some((0, [10.0, 0.0])));
        assert_eq!(s.nearest(99.0), Some((3, [11.5, 9.0])));
    }

    #[test]
    fn a_signals_summaries_keep_every_peak() {
        // a quiet signal with one spike in a hundred thousand samples
        let mut samples = vec![0.0f32; 100_000];
        for (i, v) in samples.iter_mut().enumerate() {
            *v = (i as f32 * 0.01).sin() * 0.1;
        }
        samples[61_803] = 0.9;
        samples[12_345] = -0.8;
        let signal = Signal::from_rate(samples.clone(), 1000.0);
        assert_eq!(signal.len(), 100_000);
        assert!((signal.dx() - 0.001).abs() < 1e-12);
        let whole = signal.peak(0, signal.len()).expect("samples");
        assert_eq!((whole.min, whole.max), (-0.8, 0.9));
        assert_eq!(signal.range(), Some([-0.8f32 as f64, 0.9f32 as f64]));
        // drawn 1000 columns wide, the spike is in exactly the column it
        // belongs to
        let columns: Vec<Peak> = (0..1000)
            .map(|c| signal.peak(c * 100, (c + 1) * 100).expect("samples"))
            .collect();
        let spiked: Vec<usize> = (0..1000).filter(|c| columns[*c].max > 0.5).collect();
        assert_eq!(spiked, [618]);
        // and every column reads exactly what its samples hold
        for (c, peak) in columns.iter().enumerate() {
            let of = &samples[c * 100..(c + 1) * 100];
            let lo = of.iter().copied().fold(f32::MAX, f32::min);
            let hi = of.iter().copied().fold(f32::MIN, f32::max);
            assert_eq!((peak.min, peak.max), (lo, hi), "column {c}");
        }
        // so do stretches of every length and place
        for (from, to) in [
            (0, 1),
            (3, 5),
            (7, 4099),
            (1, 99_999),
            (65_536, 65_600),
            (99_990, 100_000),
        ] {
            let of = &samples[from..to];
            let lo = of.iter().copied().fold(f32::MAX, f32::min);
            let hi = of.iter().copied().fold(f32::MIN, f32::max);
            let rms = (of.iter().map(|v| (v * v) as f64).sum::<f64>() / of.len() as f64).sqrt();
            let peak = signal.peak(from, to).expect("samples");
            assert_eq!((peak.min, peak.max), (lo, hi), "{from}..{to}");
            assert!((peak.rms as f64 - rms).abs() < 1e-4, "{from}..{to}: rms");
        }
        let exact = signal.peak(61_800, 61_806).expect("samples");
        assert_eq!(exact.max, 0.9);
        assert_eq!(signal.peak(5, 5), None);
        assert_eq!(signal.peak(200_000, 300_000), None);
    }

    #[test]
    fn a_signals_rms_is_that_of_its_samples() {
        // a full-scale sine has an RMS of 1/sqrt(2)
        let samples: Vec<f32> = (0..65_536)
            .map(|i| (i as f32 * std::f32::consts::TAU / 64.0).sin())
            .collect();
        let signal = Signal::new(samples, 1.0);
        let peak = signal.peak(0, 65_536).expect("samples");
        assert!((peak.rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
        assert!((peak.max - 1.0).abs() < 1e-3 && (peak.min + 1.0).abs() < 1e-3);
        // a short one too, straight from the samples
        let short = Signal::new(vec![3.0, -3.0, 3.0], 1.0);
        assert_eq!(short.peak(0, 3).map(|p| p.rms), Some(3.0));
    }

    #[test]
    fn a_signal_knows_where_its_samples_are() {
        let signal = Signal::new(vec![1.0, 2.0, 3.0, 4.0], 0.25).starting_at(2.0);
        assert_eq!(signal.span(), Some([2.0, 2.75]));
        assert_eq!(signal.x(2), 2.5);
        assert_eq!(signal.index_at(2.4), Some(2));
        assert_eq!(signal.index_at(-9.0), Some(0));
        assert_eq!(signal.index_at(9.0), Some(3));
        assert_eq!(signal.index_at(f64::NAN), None);
        let none = Signal::new(Vec::<f32>::new(), 1.0);
        assert!(none.is_empty());
        assert_eq!(
            (none.span(), none.range(), none.index_at(0.0)),
            (None, None, None)
        );
        // a spacing that is nothing falls back to 1
        assert_eq!(Signal::new(vec![0.0], 0.0).dx(), 1.0);
        // samples that are not numbers are skipped
        let gaps = Signal::new(
            vec![f32::NAN, 1.0, f32::NAN, -2.0, 0.5, 0.0, 0.0, 0.0, 3.0],
            1.0,
        );
        let peak = gaps.peak(0, 9).expect("samples");
        assert_eq!((peak.min, peak.max), (-2.0, 3.0));
    }

    #[test]
    fn dashes_scale_with_the_line() {
        assert_eq!(LineType::Solid.dashes(2.0), None);
        let thin = LineType::Dashed.dashes(1.0).expect("dashed");
        let thick = LineType::Dashed.dashes(3.0).expect("dashed");
        assert!(thick[0] > thin[0] && thick[1] > thin[1]);
        let dots = LineType::Dotted.dashes(2.0).expect("dotted");
        assert!(dots[0] < dots[1], "dots are shorter than their gaps");
        for t in LineType::ALL {
            assert_eq!(LineType::from_key(t.key()), Some(t));
        }
        for k in SeriesKind::ALL {
            assert_eq!(SeriesKind::from_key(k.key()), Some(k));
        }
    }
}
