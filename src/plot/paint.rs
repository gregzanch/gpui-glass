//! Drawing one frame of a [`Plot`](super::Plot): the well, the grid and
//! tick labels, the traces, the annotations and the pointer's readout.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::*;

use super::axis::{readout_text, tick_text, ticks, AxisScale, Tick};
use super::bands::Bands;
use super::series::{
    color_of, envelope, visible, Columns, Data, LineType, Series, SeriesKind, TraceStyle,
};
use super::spectrogram::{Spectrogram, View};
use super::state::{Annotation, Callout, LineStyle, MarkerLine, PlotState, PlotStyle};
use super::MarkerShape;
use super::{AxisLink, MenuItems, Signal, ValueFormat, ZoomHandler};
use crate::corners;
use crate::spectrum::{decibels, FLOOR_DB};
use crate::theme::{self, fade, pal, pt, Palette};

/// A series as this frame draws it: with the user's style over the app's,
/// and its color settled.
#[derive(Clone)]
pub(crate) struct Trace {
    pub series: Series,
    pub style: TraceStyle,
    pub color: Rgba,
}

impl Trace {
    /// The bands `signal`, the trace's own, is colored by: `None` for a
    /// trace of one color, and until they are worked out.
    fn bands(&self, signal: &Signal, cx: &mut App) -> Option<Arc<Bands>> {
        let (tint, splits) = self.series.tint.as_ref()?;
        tint.update(cx, |tint, cx| tint.bands(signal, *splits, cx))
    }
}

/// The color of sample `index`: its bands', or `plain` without any.
fn tinted(bands: Option<&Bands>, index: usize, plain: Rgba) -> Rgba {
    let at = index as f64;
    bands
        .and_then(|bands| bands.color(at, at + 1.0))
        .unwrap_or(plain)
}

/// `samples` in runs of about one color each, for lines `width` wide: a path
/// has one color, and one for every pair of samples would be many.
fn color_runs(
    bands: Option<&Bands>,
    samples: Range<usize>,
    plain: Rgba,
    width: Pixels,
) -> Vec<(Range<usize>, Rgba)> {
    // too close to tell apart
    let near = |a: Rgba, b: Rgba| {
        let apart = (a.r - b.r).abs().max((a.g - b.g).abs());
        apart.max((a.b - b.b).abs()) < 0.03
    };
    if bands.is_none() {
        return vec![(samples, plain)];
    }
    // a look at every other point of the width is enough
    let step = (samples.len() * 2 / (width.as_f32().max(1.0) as usize).max(1)).max(1);
    let mut runs: Vec<(Range<usize>, Rgba)> = Vec::new();
    for at in samples.clone().step_by(step) {
        let end = (at + step).min(samples.end);
        let color = tinted(bands, at + (end - at) / 2, plain);
        match runs.last_mut() {
            Some((run, held)) if near(*held, color) => run.end = end,
            _ => runs.push((at..end, color)),
        }
    }
    runs
}

/// Gap between the well and the right edge of the plot area.
pub(super) const RIGHT_MARGIN: f32 = 6.;

/// Everything one frame of a plot draws with and reacts with.
pub(crate) struct Frame {
    pub(super) cursors: Option<super::MeasurementCursors>,
    pub(super) layers: super::layers::Layers,
    pub(super) raster: Option<Entity<super::heatmap::Raster>>,
    /// The series that show, in drawing order.
    pub traces: Vec<Trace>,
    /// x, then y.
    pub scales: [AxisScale; 2],
    pub formats: [Option<ValueFormat>; 2],
    pub y_label: Option<SharedString>,
    /// What each axis shows, as axis positions.
    pub spans: [[f64; 2]; 2],
    /// What each axis shows before any zoom: what a reset comes back to.
    pub homes: [[f64; 2]; 2],
    /// Axes the well's wheel and drag leave alone.
    pub locked: [bool; 2],
    /// The app's annotations, drawn but not the user's to move.
    pub fixed: Vec<Annotation>,
    /// The user's annotations, as [`PlotState`] has them.
    pub annotations: Vec<Annotation>,
    pub style: PlotStyle,
    /// The style the app gave, before the user's: what "Reset style" is.
    pub own_style: PlotStyle,
    pub interactive: bool,
    pub on_zoom: Option<ZoomHandler>,
    pub on_layout: Option<super::LayoutHandler>,
    pub menu_items: Option<MenuItems>,
    pub state: Entity<PlotState>,
    pub link_x: Option<Entity<AxisLink>>,
}

/// Where a plot put things in the window this frame: its drawing area, and
/// what its axes show. [`Plot::on_layout`](super::Plot::on_layout) hands
/// it to the app, to draw something of its own over the data or to know
/// what a press was on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotMap {
    /// The whole plot area: the well and its axes.
    pub bounds: Bounds<Pixels>,
    /// Where the data draws.
    pub well: Bounds<Pixels>,
    /// What the x and the y axis show from and to, as axis positions
    /// ([`AxisScale::place`]).
    pub spans: [[f64; 2]; 2],
    /// The scale of the x and of the y axis.
    pub scales: [AxisScale; 2],
}

impl PlotMap {
    /// The window x of axis position `at`.
    pub fn x(&self, at: f64) -> Pixels {
        let [lo, hi] = self.spans[0];
        self.well.left() + self.well.size.width * (((at - lo) / (hi - lo)) as f32)
    }

    /// The window y of axis position `at`.
    pub fn y(&self, at: f64) -> Pixels {
        let [lo, hi] = self.spans[1];
        self.well.bottom() - self.well.size.height * (((at - lo) / (hi - lo)) as f32)
    }

    /// Where the values `[x, y]` land, if both have a place on their axes.
    pub fn point(&self, values: [f64; 2]) -> Option<Point<Pixels>> {
        Some(point(
            self.x(self.scales[0].place(values[0])?),
            self.y(self.scales[1].place(values[1])?),
        ))
    }

    /// The axis positions under the window point `at`.
    pub fn positions(&self, at: Point<Pixels>) -> [f64; 2] {
        let fx = ((at.x - self.well.left()) / self.well.size.width) as f64;
        let fy = ((self.well.bottom() - at.y) / self.well.size.height) as f64;
        [
            self.spans[0][0] + fx * (self.spans[0][1] - self.spans[0][0]),
            self.spans[1][0] + fy * (self.spans[1][1] - self.spans[1][0]),
        ]
    }

    /// The values under the window point `at`.
    pub fn values(&self, at: Point<Pixels>) -> [f64; 2] {
        let [x, y] = self.positions(at);
        [self.scales[0].value(x), self.scales[1].value(y)]
    }

    /// The values the x axis (`axis` 0) or the y axis (1) shows from and
    /// to.
    pub fn shown(&self, axis: usize) -> [f64; 2] {
        self.spans[axis].map(|at| self.scales[axis].value(at))
    }

    /// The strip under the well where the x axis' labels are.
    pub fn x_axis(&self) -> Bounds<Pixels> {
        Bounds::from_corners(
            point(self.well.left(), self.well.bottom()),
            point(self.well.right(), self.bounds.bottom()),
        )
    }

    /// The strip left of the well where the y axis' labels are.
    pub fn y_axis(&self) -> Bounds<Pixels> {
        Bounds::from_corners(
            point(self.bounds.left(), self.well.top()),
            point(self.well.left(), self.well.bottom()),
        )
    }
}

/// A part of an annotation the pointer can take hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Grip {
    /// The arrow tip of callout `0`.
    Tip(usize),
    /// The box of callout `0`.
    Box(usize),
    /// Marker line `0`.
    Line(usize),
}

impl Grip {
    /// The annotation it belongs to.
    pub fn index(self) -> usize {
        match self {
            Grip::Tip(i) | Grip::Box(i) | Grip::Line(i) => i,
        }
    }
}

/// The grips of this frame and where they are, the first drawn last: a
/// press takes the first that holds it.
pub(crate) type Grips = Vec<(Grip, Bounds<Pixels>)>;

/// A line of text at `size` points in the value font.
pub(crate) fn shape(
    text: impl Into<SharedString>,
    color: Rgba,
    size: f32,
    window: &mut Window,
    cx: &App,
) -> ShapedLine {
    let text: SharedString = text.into();
    let mut font = window.text_style().font();
    font.family = theme::FONT_MONO.into();
    let run = TextRun {
        len: text.len(),
        font,
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text, pt(size, cx), &[run], None)
}

/// The height of a line of text `size` points tall.
pub(crate) fn line_height(size: f32, cx: &App) -> Pixels {
    pt(size, cx) * 1.3
}

pub(crate) fn draw(
    line: &ShapedLine,
    at: Point<Pixels>,
    size: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = line.paint(at, line_height(size, cx), TextAlign::Left, None, window, cx);
}

/// A 1 px line from `a` to `b`, which share an x or a y.
fn rule(a: Point<Pixels>, b: Point<Pixels>, color: Rgba, window: &mut Window) {
    styled_rule(a, b, color, 1.0, LineType::Solid, window);
}

/// A line `width` wide from `a` to `b`, which share an x or a y, solid,
/// dashed or dotted. Drawn as boxes, so it stays sharp at any width.
fn styled_rule(
    a: Point<Pixels>,
    b: Point<Pixels>,
    color: Rgba,
    width: f32,
    line: LineType,
    window: &mut Window,
) {
    let half = px(width * 0.5);
    let upright = a.x == b.x;
    let (from, to) = if upright {
        (a.y.min(b.y), a.y.max(b.y))
    } else {
        (a.x.min(b.x), a.x.max(b.x))
    };
    let mut piece = |start: Pixels, end: Pixels| {
        let bounds = if upright {
            Bounds::new(point(a.x - half, start), size(px(width), end - start))
        } else {
            Bounds::new(point(start, a.y - half), size(end - start, px(width)))
        };
        window.paint_quad(fill(bounds, color));
    };
    match line.dashes(width) {
        None => piece(from, to),
        Some([dash, gap]) => {
            let mut at = from;
            while at < to {
                piece(at, (at + px(dash)).min(to));
                at += px(dash + gap);
            }
        }
    }
}

impl Columns {
    /// Painting and picking share the visible rectangle. A stem has zero width.
    fn bounds(self, map: &PlotMap, [x, y]: [f64; 2]) -> Option<Bounds<Pixels>> {
        let well = map.well;
        let at = map.point([x, y])?;
        let base = map.scales[1]
            .place(self.baseline)
            .map_or(well.bottom(), |y| map.y(y));
        let top = at.y.min(base).max(well.top());
        let bottom = at.y.max(base).min(well.bottom());
        if top >= bottom {
            return None;
        }
        let (left, right) = if let Some(width) = self.width {
            let left = map.scales[0]
                .place(x - width * 0.5)
                .map_or(well.left(), |v| map.x(v))
                .max(well.left());
            let right = map.scales[0]
                .place(x + width * 0.5)
                .map_or(well.right(), |v| map.x(v))
                .min(well.right());
            if left >= right {
                return None;
            }
            (left, right)
        } else {
            if at.x < well.left() || at.x > well.right() {
                return None;
            }
            (at.x, at.x)
        };
        Some(Bounds::from_corners(point(left, top), point(right, bottom)))
    }

    fn paint(self, points: &[[f64; 2]], trace: &Trace, map: &PlotMap, window: &mut Window) {
        for bounds in points.iter().filter_map(|&pt| self.bounds(map, pt)) {
            if self.width.is_some() {
                window.paint_quad(fill(bounds, trace.color));
            } else {
                styled_rule(
                    bounds.origin,
                    bounds.bottom_right(),
                    trace.color,
                    trace.style.width,
                    trace.style.line,
                    window,
                );
            }
        }
    }
}

impl MarkerShape {
    pub(super) fn paint(self, at: Point<Pixels>, r: f32, color: Rgba, window: &mut Window) {
        let x = point(px(r), px(0.));
        let y = point(px(0.), px(r));
        match self {
            Self::Circle => disc(at, r, color, window),
            Self::Square => {
                window.paint_quad(fill(Bounds::from_corners(at - x - y, at + x + y), color))
            }
            Self::Cross => {
                styled_rule(at - x, at + x, color, 1.5, LineType::Solid, window);
                styled_rule(at - y, at + y, color, 1.5, LineType::Solid, window);
            }
            Self::Diamond | Self::Triangle => {
                let mut path = PathBuilder::fill();
                if self == Self::Diamond {
                    path.add_polygon(&[at - y, at + x, at + y, at - x], true);
                } else {
                    path.add_polygon(&[at - y, at + x + y, at - x + y], true);
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        }
    }
}

/// A filled circle of radius `r` at `at`.
pub(super) fn disc(at: Point<Pixels>, r: f32, color: Rgba, window: &mut Window) {
    let bounds = Bounds::new(
        point(at.x - px(r), at.y - px(r)),
        size(px(2.0 * r), px(2.0 * r)),
    );
    window.paint_quad(fill(bounds, color).corner_radii(px(r)));
}

/// The colors a frame draws its own parts in: the style's where it names
/// one, else the palette's.
struct Inks {
    background: Rgba,
    grid: Rgba,
    grid_minor: Rgba,
    text: Rgba,
}

impl Inks {
    fn of(style: &PlotStyle, p: &Palette) -> Self {
        let grid = match style.grid_color {
            Some(rgb) => fade(color_of(rgb), 0.3),
            None => p.graticule,
        };
        Inks {
            background: style.background.map_or(p.plot_bg, color_of),
            grid,
            grid_minor: fade(grid, 0.5),
            text: style.text_color.map_or(p.muted, color_of),
        }
    }
}

impl Frame {
    /// The text of `value` on axis `axis` for a tick `step` apart from its
    /// neighbors.
    fn tick_label(&self, axis: usize, tick: &Tick) -> String {
        let value = self.scales[axis].value(tick.at);
        match &self.formats[axis] {
            Some(f) => f(value, tick.step),
            None => tick_text(value, tick.step),
        }
    }

    /// The text of axis position `at` on axis `axis`, as fine as a two
    /// hundredth of the span: for the readout and for new annotations.
    pub(crate) fn value_text(&self, axis: usize, at: f64) -> String {
        let scale = self.scales[axis];
        let resolution = (self.spans[axis][1] - self.spans[axis][0]) / 200.0;
        match &self.formats[axis] {
            Some(f) => {
                let value = scale.value(at);
                // a step along a log axis is a share of the value
                let step = match scale {
                    AxisScale::Linear => resolution,
                    AxisScale::Log => value.abs() * resolution * std::f64::consts::LN_10,
                };
                f(value, step)
            }
            None => readout_text(scale, at, resolution),
        }
    }

    /// Where the well goes inside `bounds`: the y labels set the gutter
    /// beside it, a line of text the one under it.
    pub(crate) fn layout(
        &self,
        bounds: Bounds<Pixels>,
        y_ticks: &[Tick],
        window: &mut Window,
        cx: &App,
    ) -> (PlotMap, Vec<(f64, ShapedLine)>) {
        let size = self.style.text_size;
        let inks = Inks::of(&self.style, &pal(cx));
        let y_labels: Vec<(f64, ShapedLine)> = y_ticks
            .iter()
            .filter(|t| t.major)
            .map(|t| {
                (
                    t.at,
                    shape(self.tick_label(1, t), inks.text, size, window, cx),
                )
            })
            .collect();
        let gutter = y_labels
            .iter()
            .map(|(_, line)| line.width())
            .fold(px(18.0), Pixels::max)
            + px(10.0);
        let line_h = line_height(size, cx);
        let top = bounds.top() + line_h * 0.5;
        let well = Bounds::from_corners(
            point(bounds.left() + gutter, top),
            point(
                (bounds.right() - px(RIGHT_MARGIN)).max(bounds.left() + gutter + px(4.0)),
                (bounds.bottom() - line_h - px(6.0)).max(top + px(4.0)),
            ),
        );
        let map = PlotMap {
            bounds,
            well,
            spans: self.spans,
            scales: self.scales,
        };
        (map, y_labels)
    }

    /// Draw the frame, and return where it put things and what the pointer
    /// can take hold of.
    pub(crate) fn paint(
        &self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> (PlotMap, Grips) {
        let p = pal(cx);
        let style = self.style;
        let size = style.text_size;
        let inks = Inks::of(&style, &p);
        let x_ticks = ticks(self.scales[0], self.spans[0], style.x_ticks, style.steps);
        let y_ticks = ticks(self.scales[1], self.spans[1], style.y_ticks, style.steps);
        let (map, y_labels) = self.layout(bounds, &y_ticks, window, cx);
        let well = map.well;
        let line_h = line_height(size, cx);

        corners::paint(
            fill(well, inks.background).corner_radii(px(6.0)),
            theme::tokens(cx).corners,
            window,
        );
        if let (Some((_, field)), Some(raster)) = (&self.layers.field, &self.raster) {
            raster.update(cx, |cache, cx| cache.paint(field, &map, window, cx));
        }

        if style.grid {
            for t in &x_ticks {
                let x = map.x(t.at);
                let color = if t.major { inks.grid } else { inks.grid_minor };
                rule(point(x, well.top()), point(x, well.bottom()), color, window);
            }
            for t in &y_ticks {
                let y = map.y(t.at);
                let color = if t.major { inks.grid } else { inks.grid_minor };
                rule(point(well.left(), y), point(well.right(), y), color, window);
            }
        }
        // the zero lines, over the grid
        let [sx, sy] = self.spans;
        if self.scales[0] == AxisScale::Linear && sx[0] < 0.0 && sx[1] > 0.0 {
            let x = map.x(0.0);
            rule(
                point(x, well.top()),
                point(x, well.bottom()),
                p.zero_line,
                window,
            );
        }
        if self.scales[1] == AxisScale::Linear && sy[0] < 0.0 && sy[1] > 0.0 {
            let y = map.y(0.0);
            rule(
                point(well.left(), y),
                point(well.right(), y),
                p.zero_line,
                window,
            );
        }

        // tick labels: y right-aligned in the gutter, x under the well and
        // never over each other
        let mut previous_y = well.bottom() + line_h;
        for (at, line) in &y_labels {
            let y = map.y(*at) - line_h * 0.5;
            if y + line_h > previous_y {
                continue;
            }
            previous_y = y;
            let at = point(well.left() - px(7.0) - line.width(), y);
            draw(line, at, size, window, cx);
        }
        let mut free_from = bounds.left();
        for t in x_ticks.iter().filter(|t| t.major) {
            let line = shape(self.tick_label(0, t), inks.text, size, window, cx);
            let left = (map.x(t.at) - line.width() * 0.5)
                .min(bounds.right() - line.width())
                .max(bounds.left());
            if left < free_from {
                continue;
            }
            free_from = left + line.width() + px(8.0);
            let at = point(left, well.bottom() + px(6.0));
            draw(&line, at, size, window, cx);
        }

        let mask = ContentMask { bounds: well };
        window.with_content_mask(Some(mask), |window| {
            self.layers.paint(&map, size, window, cx);
            for trace in &self.traces {
                self.paint_trace(trace, &map, window, cx);
            }
        });
        if self.traces.iter().all(|t| t.series.is_empty()) && !self.layers.has_data() {
            let line = shape("No data", p.faint, size, window, cx);
            let at = point(
                well.center().x - line.width() * 0.5,
                well.center().y - line_h * 0.5,
            );
            draw(&line, at, size, window, cx);
        }

        // annotations: the app's under the user's, lines under callouts
        let mut grips = Grips::new();
        // where the vertical lines stand, so their words keep off each other
        let uprights: Vec<Pixels> = self
            .fixed
            .iter()
            .chain(&self.annotations)
            .filter_map(|a| match a {
                Annotation::Line(l) if l.vertical => Some(map.x(self.scales[0].place(l.value)?)),
                _ => None,
            })
            .collect();
        for a in &self.fixed {
            if let Annotation::Line(l) = a {
                self.paint_line(l, &uprights, &map, window, cx);
            }
        }
        for (i, a) in self.annotations.iter().enumerate() {
            if let Annotation::Line(l) = a {
                if let Some(grip) = self.paint_line(l, &uprights, &map, window, cx) {
                    grips.push((Grip::Line(i), grip));
                }
            }
        }
        for a in &self.fixed {
            if let Annotation::Callout(c) = a {
                self.paint_callout(c, &map, window, cx);
            }
        }
        for (i, a) in self.annotations.iter().enumerate() {
            if let Annotation::Callout(c) = a {
                if let Some((tip, frame)) = self.paint_callout(c, &map, window, cx) {
                    grips.push((Grip::Box(i), frame));
                    grips.push((Grip::Tip(i), tip));
                }
            }
        }
        // the last drawn is on top, and the first to be taken
        grips.reverse();
        (map, grips)
    }

    /// One trace, clipped to the well by the caller's mask.
    fn paint_trace(&self, trace: &Trace, map: &PlotMap, window: &mut Window, cx: &mut App) {
        match &trace.series.data {
            Data::Spectrogram(signal, picture) => {
                self.paint_spectrogram(trace.color, signal, picture, map, window, cx)
            }
            Data::Signal(signal) => {
                let bands = trace.bands(signal, cx);
                self.paint_signal(trace, signal, bands.as_deref(), map, window)
            }
            Data::Points(points, rising) => {
                let columns = trace
                    .series
                    .columns
                    .filter(|_| trace.style.kind != SeriesKind::Points);
                let range = if let Some(width) = columns.and_then(|c| c.width) {
                    // A bar can be visible with its center beyond the edge.
                    let [lo, hi] = map.shown(0);
                    visible(
                        points,
                        *rising,
                        AxisScale::Linear,
                        [lo - width * 0.5, hi + width * 0.5],
                    )
                } else {
                    visible(points, *rising, self.scales[0], self.spans[0])
                };
                let points = &points[range];
                let placed = points.iter().map(|pt| map.point(*pt));
                if let Some(columns) = columns {
                    columns.paint(points, trace, map, window);
                } else if trace.style.kind != SeriesKind::Points || trace.series.marker.is_none() {
                    self.paint_samples(trace, placed.clone(), points.len(), map, window);
                }
                if let Some((shape, r)) = trace.series.marker {
                    for at in placed.flatten().filter(|at| map.well.contains(at)) {
                        shape.paint(at, r, trace.color, window);
                    }
                }
            }
        }
    }

    /// A signal by frequency. The picture is made for what the axes show;
    /// until it is there the one before it stands in, moved and stretched
    /// to its place on them.
    fn paint_spectrogram(
        &self,
        color: Rgba,
        signal: &Signal,
        picture: &Entity<Spectrogram>,
        map: &PlotMap,
        window: &mut Window,
        cx: &mut App,
    ) {
        if signal.is_empty() {
            return;
        }
        let well = map.well;
        let view = View::of(map, signal, color, window.scale_factor());
        picture.update(cx, |picture, cx| picture.request(signal, view, cx));
        let drawn = picture
            .read(cx)
            .tile(signal)
            .and_then(|tile| Some((tile.image.clone(), tile.place(map)?)));
        if let Some((image, place)) = drawn {
            let corners = Corners::all(theme::corner_radius(px(6.0), cx));
            let _ = window.paint_image(well, place, corners, image, 0, false);
            return;
        }
        let size = self.style.text_size;
        let line = shape("Analyzing\u{2026}", pal(cx).faint, size, window, cx);
        let at = point(
            well.center().x - line.width() * 0.5,
            well.center().y - line_height(size, cx) * 0.5,
        );
        draw(&line, at, size, window, cx);
    }

    /// Samples as a line, steps or dots. `None` breaks the line.
    fn paint_samples(
        &self,
        trace: &Trace,
        placed: impl Iterator<Item = Option<Point<Pixels>>>,
        count: usize,
        map: &PlotMap,
        window: &mut Window,
    ) {
        let well = map.well;
        let TraceStyle {
            width, line, kind, ..
        } = trace.style;
        // far outside the well a coordinate only costs the tessellator
        let far = px(20_000.0);
        let near = |at: Point<Pixels>| {
            point(
                at.x.clamp(well.left() - far, well.right() + far),
                at.y.clamp(well.top() - far, well.bottom() + far),
            )
        };

        if kind == SeriesKind::Points {
            let r = width + 1.0;
            let reach = Bounds::from_corners(
                well.origin - point(px(r), px(r)),
                well.bottom_right() + point(px(r), px(r)),
            );
            for at in placed.flatten().filter(|at| reach.contains(at)) {
                disc(at, r, trace.color, window);
            }
            return;
        }

        // runs of placed samples, each thinned to its envelope
        let mut runs: Vec<Vec<Point<Pixels>>> = vec![Vec::new()];
        for at in placed {
            match at {
                Some(at) => runs.last_mut().expect("one run").push(near(at)),
                None => runs.push(Vec::new()),
            }
        }
        let dense = count as f32 > well.size.width.as_f32() * 3.0;
        let dashes = line.dashes(width);
        for mut run in runs {
            if dense {
                run = envelope(&run);
            }
            let Some(first) = run.first().copied() else {
                continue;
            };
            let mut path = PathBuilder::stroke(px(width));
            if let Some([dash, gap]) = dashes {
                path = path.dash_array(&[px(dash), px(gap)]);
            }
            path.move_to(first);
            if run.len() == 1 {
                // a lone sample between gaps still shows
                path.line_to(first + point(px(width.max(1.0)), px(0.0)));
            }
            for pair in run.windows(2) {
                if kind == SeriesKind::Steps {
                    path.line_to(point(pair[1].x, pair[0].y));
                }
                path.line_to(pair[1]);
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, trace.color);
            }
        }
    }

    /// A [`Signal`](super::Signal): while several samples share a pixel
    /// column, each column from its lowest to its highest sample (and its
    /// RMS band inside, if asked for); once they are apart, the samples as
    /// any other series, with a dot on each when there is room.
    fn paint_signal(
        &self,
        trace: &Trace,
        signal: &Signal,
        bands: Option<&Bands>,
        map: &PlotMap,
        window: &mut Window,
    ) {
        let well = map.well;
        let Some([first_x, _]) = signal.span() else {
            return;
        };
        // the sample index at each end of the well
        let index_at = |x: Pixels| -> Option<f64> {
            let at = map.spans[0][0]
                + ((x - well.left()) / well.size.width) as f64
                    * (map.spans[0][1] - map.spans[0][0]);
            let value = self.scales[0].value(at);
            value.is_finite().then(|| (value - first_x) / signal.dx())
        };
        let (Some(i0), Some(i1)) = (index_at(well.left()), index_at(well.right())) else {
            return;
        };
        let per_pixel = (i1 - i0) / well.size.width.as_f32() as f64;
        let last = signal.len() as f64 - 1.0;
        if i1 < 0.0 || i0 > last {
            return;
        }

        if per_pixel < 1.5 || self.scales[0] == AxisScale::Log {
            // the samples in view, with one either side for the line in
            let from = (i0.floor() - 1.0).clamp(0.0, last) as usize;
            let to = ((i1.ceil() + 1.0).clamp(0.0, last) as usize + 1).min(signal.len());
            let samples = &signal.samples()[from..to];
            let place = |i: usize| map.point([signal.x(i), signal.samples()[i] as f64]);
            for (run, color) in color_runs(bands, from..to, trace.color, well.size.width) {
                let part = Trace {
                    color,
                    ..trace.clone()
                };
                // a run starts a sample early, to join the one before it
                let run = run.start.saturating_sub(1).max(from)..run.end;
                self.paint_samples(&part, run.map(place), samples.len(), map, window);
            }
            // room between them: show where each sample is
            if per_pixel < 0.125 && trace.style.kind == SeriesKind::Line {
                for (k, &v) in samples.iter().enumerate() {
                    if let Some(at) = map.point([signal.x(from + k), v as f64]) {
                        let color = tinted(bands, from + k, trace.color);
                        disc(at, trace.style.width + 1.5, color, window);
                    }
                }
            }
            return;
        }

        // one column per device pixel
        let step = 1.0 / window.scale_factor().max(1.0);
        let columns = (well.size.width.as_f32() / step).ceil() as usize;
        let y_of = |v: f32| -> Option<Pixels> { Some(map.y(self.scales[1].place(v as f64)?)) };
        let band = trace.series.rms && self.scales[1] == AxisScale::Linear;
        // where the last column ended, to join this one to it
        let mut before: Option<(Pixels, Pixels)> = None;
        for c in 0..columns {
            let a = i0 + c as f64 * step as f64 * per_pixel;
            let b = a + step as f64 * per_pixel;
            if b < 0.0 || a > last {
                before = None;
                continue;
            }
            let from = a.max(0.0).floor() as usize;
            let to = (b.ceil() as usize).max(from + 1);
            let Some(peak) = signal.peak(from, to) else {
                before = None;
                continue;
            };
            let (Some(mut top), Some(mut bottom)) = (y_of(peak.max), y_of(peak.min)) else {
                before = None;
                continue;
            };
            // a column starts where its neighbor ended, so a steep line has
            // no holes
            if let Some((prev_top, prev_bottom)) = before {
                top = top.min(prev_bottom);
                bottom = bottom.max(prev_top);
            }
            before = Some((top, bottom));
            let x = well.left() + px(c as f32 * step);
            let thin = px(trace.style.width.max(1.0));
            let bar = Bounds::new(
                point(x, top - thin * 0.5),
                size(px(step), (bottom - top).max(px(0.0)) + thin),
            );
            let color = bands
                .and_then(|bands| bands.color(a, b))
                .unwrap_or(trace.color);
            window.paint_quad(fill(bar, if band { fade(color, 0.5) } else { color }));
            if band {
                let rms = peak.rms.min(peak.max.abs().max(peak.min.abs()));
                if let (Some(up), Some(down)) =
                    (y_of(rms.min(peak.max)), y_of((-rms).max(peak.min)))
                {
                    if down > up {
                        let inner = Bounds::new(point(x, up), size(px(step), down - up));
                        window.paint_quad(fill(inner, color));
                    }
                }
            }
        }
    }

    /// A marker line and its word. Returns where the pointer can take hold
    /// of it, if it is in view.
    fn paint_line(
        &self,
        l: &MarkerLine,
        uprights: &[Pixels],
        map: &PlotMap,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        let p = pal(cx);
        let well = map.well;
        let size = self.style.text_size;
        let axis = if l.vertical { 0 } else { 1 };
        let at = self.scales[axis].place(l.value)?;
        if at < self.spans[axis][0] || at > self.spans[axis][1] {
            return None;
        }
        let LineStyle { color, width, line } = l.style;
        let color = color.map_or(p.target_line, color_of);
        let label = shape(
            l.label.clone(),
            color.opacity_at_least(0.85),
            size,
            window,
            cx,
        );
        let line_h = line_height(size, cx);
        let reach = px(4.0f32.max(width * 0.5 + 2.0));
        if l.vertical {
            let x = map.x(at);
            styled_rule(
                point(x, well.top()),
                point(x, well.bottom()),
                color,
                width,
                line,
                window,
            );
            // the word sits right of the line; left of it at the edge, or
            // when another line stands in the way on the right only
            let (right, left) = (x + px(6.0), x - px(6.0) - label.width());
            let crossed = |from: Pixels| {
                uprights
                    .iter()
                    .any(|other| *other != x && *other > from && *other < from + label.width())
            };
            let left = if right + label.width() > well.right()
                || (crossed(right) && !crossed(left) && left >= well.left())
            {
                left
            } else {
                right
            };
            draw(&label, point(left, well.top() + px(4.0)), size, window, cx);
            Some(Bounds::from_corners(
                point(x - reach, well.top()),
                point(x + reach, well.bottom()),
            ))
        } else {
            let y = map.y(at);
            styled_rule(
                point(well.left(), y),
                point(well.right(), y),
                color,
                width,
                line,
                window,
            );
            let top = if y - line_h - px(2.0) < well.top() {
                y + px(3.0)
            } else {
                y - line_h - px(2.0)
            };
            let left = well.right() - px(7.0) - label.width();
            draw(&label, point(left, top), size, window, cx);
            Some(Bounds::from_corners(
                point(well.left(), y - reach),
                point(well.right(), y + reach),
            ))
        }
    }

    /// The color a callout draws in: its trace's, if it has one that
    /// shows.
    pub(crate) fn callout_color(&self, c: &Callout, cx: &App) -> Rgba {
        c.trace
            .as_ref()
            .and_then(|name| self.traces.iter().find(|t| t.series.name == *name))
            .map_or(pal(cx).ink_2, |t| t.color)
    }

    /// A callout: its box, and the arrow from the box to its point.
    /// Returns where the pointer can take hold of the tip and of the box,
    /// if the point is in view.
    fn paint_callout(
        &self,
        c: &Callout,
        map: &PlotMap,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let p = pal(cx);
        let size = self.style.text_size;
        let tip = map.point(c.at)?;
        if !map.well.contains(&tip) {
            return None;
        }
        let color = self.callout_color(c, cx);
        let text = if c.text.is_empty() { " " } else { &c.text };
        let lines: Vec<ShapedLine> = text
            .lines()
            .map(|line| shape(line.to_string(), p.ink, size, window, cx))
            .collect();
        let line_h = line_height(size, cx);
        let inner = size_of(&lines, line_h);
        let frame = callout_frame(tip, c.offset, inner, map.bounds);

        // the arrow, from the edge of the box to the point
        if !frame.contains(&tip) {
            let from = edge_toward(frame, tip);
            let (dx, dy) = ((tip.x - from.x).as_f32(), (tip.y - from.y).as_f32());
            let length = (dx * dx + dy * dy).sqrt();
            if length > 1.0 {
                let (ux, uy) = (dx / length, dy / length);
                let head = 8.0f32.min(length);
                let base = point(tip.x - px(ux * head), tip.y - px(uy * head));
                let mut shaft = PathBuilder::stroke(px(1.5));
                shaft.move_to(from);
                shaft.line_to(base);
                if let Ok(path) = shaft.build() {
                    window.paint_path(path, color);
                }
                let side = point(px(-uy * head * 0.45), px(ux * head * 0.45));
                let mut arrow = PathBuilder::fill();
                arrow.add_polygon(&[tip, base + side, base - side], true);
                if let Ok(path) = arrow.build() {
                    window.paint_path(path, color);
                }
            }
        }
        corners::paint(
            fill(frame, p.float_chip)
                .corner_radii(px(7.0))
                .border_widths(px(1.5))
                .border_color(color),
            theme::tokens(cx).corners,
            window,
        );
        let mut at = frame.origin + point(CALLOUT_PAD.0, CALLOUT_PAD.1);
        for line in &lines {
            draw(line, at, size, window, cx);
            at.y += line_h;
        }
        let grip = Bounds::new(
            tip - point(px(7.0), px(7.0)),
            gpui_kit::size(px(14.0), px(14.0)),
        );
        Some((grip, frame))
    }

    /// The crosshair at the pointer, a dot on the nearest sample of each
    /// trace and the box that reads them.
    pub(crate) fn paint_readout(
        &self,
        at: Point<Pixels>,
        map: &PlotMap,
        window: &mut Window,
        cx: &mut App,
    ) {
        let p = pal(cx);
        let well = map.well;
        let size = self.style.text_size;
        let corner = pt(super::LOCK_SIZE, cx) + px(super::LOCK_INSET);
        if at.x >= well.right() - corner && at.y <= well.top() + corner {
            return;
        }
        rule(
            point(at.x, well.top()),
            point(at.x, well.bottom()),
            p.hold_line,
            window,
        );
        let [pointer_x, _] = map.values(at);
        let pointer_at = map.positions(at);

        // the nearest sample of each trace, by x
        let mut rows: Vec<(Rgba, SharedString, String)> = Vec::new();
        let mut read_x: Option<f64> = None;
        if let Some((name, field)) = &self.layers.field {
            rule(
                point(well.left(), at.y),
                point(well.right(), at.y),
                p.hold_line,
                window,
            );
            read_x = Some(pointer_at[0]);
            rows.push((
                p.ink_2,
                self.y_label.clone().unwrap_or_else(|| "y".into()),
                self.value_text(1, pointer_at[1]),
            ));
            if let Some(value) = field.value_at(map.values(at)) {
                rows.push((
                    field.scale().color(value),
                    name.clone(),
                    field.scale().format(value),
                ));
            }
        }
        for trace in &self.traces {
            if let Data::Spectrogram(signal, picture) = &trace.series.data {
                rule(
                    point(well.left(), at.y),
                    point(well.right(), at.y),
                    p.hold_line,
                    window,
                );
                rows.push((
                    trace.color,
                    trace.series.name.clone(),
                    self.value_text(1, pointer_at[1]),
                ));
                let tile = picture.read(cx).tile(signal);
                if let Some(amplitude) = tile.and_then(|tile| tile.amplitude(pointer_at)) {
                    rows.push((trace.color, "Level".into(), level_text(amplitude)));
                }
                continue;
            }
            let Some((index, sample)) = trace.series.nearest(pointer_x) else {
                continue;
            };
            let color = match &trace.series.data {
                Data::Signal(signal) => {
                    tinted(trace.bands(signal, cx).as_deref(), index, trace.color)
                }
                _ => trace.color,
            };
            let (Some(x), Some(y)) = (
                self.scales[0].place(sample[0]),
                self.scales[1].place(sample[1]),
            ) else {
                continue;
            };
            if x < self.spans[0][0] || x > self.spans[0][1] {
                continue;
            }
            let dot = point(map.x(x), map.y(y));
            if well.contains(&dot) {
                disc(dot, 5.5, fade(color, 0.3), window);
                disc(dot, 3.0, color, window);
            }
            // the box reads x once, from the first trace under the pointer
            read_x.get_or_insert(x);
            rows.push((color, trace.series.name.clone(), self.value_text(1, y)));
        }

        // Leave the corner clear of the lock on either side of the pointer.
        let mut available = well;
        available.size.width -= corner;
        Self::readout(
            available,
            at,
            self.value_text(0, read_x.unwrap_or(pointer_at[0])),
            rows,
            size,
            window,
            cx,
        );
    }

    pub(super) fn readout(
        well: Bounds<Pixels>,
        at: Point<Pixels>,
        title: String,
        rows: Vec<(Rgba, SharedString, String)>,
        size: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let p = pal(cx);
        let head = shape(title, p.ink, size, window, cx);
        let lines: Vec<(Rgba, ShapedLine, ShapedLine)> = rows
            .into_iter()
            .map(|(color, name, value)| {
                (
                    color,
                    shape(name, p.ink_2, size, window, cx),
                    shape(value, p.ink, size, window, cx),
                )
            })
            .collect();
        let line_h = line_height(size, cx);
        let (pad, swatch, gap) = (px(8.0), px(12.0), px(14.0));
        let names = lines
            .iter()
            .map(|(_, name, _)| name.width())
            .fold(px(0.0), Pixels::max);
        let values = lines
            .iter()
            .map(|(_, _, value)| value.width())
            .fold(px(0.0), Pixels::max);
        let inner = head.width().max(swatch + names + gap + values);
        let box_size = gpui_kit::size(
            inner + pad * 2.0,
            line_h * (lines.len() + 1) as f32 + pad * 2.0 - px(2.0),
        );
        // away from the pointer: top right while it is in the left half
        let left = if at.x < well.center().x {
            well.right() - box_size.width - px(6.0)
        } else {
            well.left() + px(6.0)
        };
        let frame = Bounds::new(point(left, well.top() + px(6.0)), box_size);
        if frame.size.width > well.size.width || frame.size.height > well.size.height {
            return;
        }
        corners::paint(
            fill(frame, p.float_chip)
                .corner_radii(px(8.0))
                .border_widths(px(1.0))
                .border_color(p.float_chip_stroke),
            theme::tokens(cx).corners,
            window,
        );
        let mut y = frame.top() + pad - px(1.0);
        draw(&head, point(frame.left() + pad, y), size, window, cx);
        for (color, name, value) in &lines {
            y += line_h;
            let mark = Bounds::new(
                point(frame.left() + pad, y + line_h * 0.5 - px(1.5)),
                gpui_kit::size(px(7.0), px(3.0)),
            );
            window.paint_quad(fill(mark, *color).corner_radii(px(1.5)));
            draw(
                name,
                point(frame.left() + pad + swatch, y),
                size,
                window,
                cx,
            );
            let at = point(frame.right() - pad - value.width(), y);
            draw(value, at, size, window, cx);
        }
    }

    /// The trace nearest the window point `at`: its place in
    /// [`traces`](Self::traces), its sample nearest the pointer's x, and how
    /// far its line is from the pointer in points.
    pub(crate) fn nearest_trace(
        &self,
        at: Point<Pixels>,
        map: &PlotMap,
    ) -> Option<(usize, [f64; 2], f32)> {
        let [pointer_x, _] = map.values(at);
        let mut best: Option<(usize, [f64; 2], f32)> = None;
        for (place, trace) in self.traces.iter().enumerate() {
            let Some((index, sample)) = trace.series.nearest(pointer_x) else {
                continue;
            };
            let Some(on) = map.point(sample) else {
                continue;
            };
            let to = |pt: Point<Pixels>| {
                let (dx, dy) = ((pt.x - at.x).as_f32(), (pt.y - at.y).as_f32());
                (dx * dx + dy * dy).sqrt()
            };
            let mut distance = to(on);
            // the line between the sample and its neighbors may pass closer
            // than the sample itself
            let neighbor = |i: usize| -> Option<Point<Pixels>> {
                match &trace.series.data {
                    Data::Points(points, _) => map.point(*points.get(i)?),
                    Data::Signal(signal) => {
                        let v = *signal.samples().get(i)?;
                        map.point([signal.x(i), v as f64])
                    }
                    Data::Spectrogram(..) => None,
                }
            };
            if let Some(c) = trace
                .series
                .columns
                .filter(|_| trace.style.kind != SeriesKind::Points)
            {
                if let Some(bounds) = c.bounds(map, sample) {
                    distance = to(point(
                        at.x.clamp(bounds.left(), bounds.right()),
                        at.y.clamp(bounds.top(), bounds.bottom()),
                    ));
                } else if trace.series.marker.is_none() {
                    continue;
                }
            } else if trace.style.kind != SeriesKind::Points {
                for other in [index.checked_sub(1), Some(index + 1)]
                    .into_iter()
                    .flatten()
                {
                    if let Some(next) = neighbor(other) {
                        distance = distance.min(segment_distance(at, on, next));
                    }
                }
            }
            if let Some((_, radius)) = trace.series.marker {
                distance = distance.min((to(on) - radius).max(0.));
            }
            // many samples in a column: anywhere between its peaks is on it
            if let Data::Signal(signal) = &trace.series.data {
                let per_pixel = {
                    let [a, b] = [
                        map.values(map.well.origin)[0],
                        map.values(map.well.bottom_right())[0],
                    ];
                    (b - a) / signal.dx() / map.well.size.width.as_f32() as f64
                };
                if per_pixel >= 1.5 {
                    let half = (per_pixel * 0.5).ceil() as usize;
                    if let Some(peak) = signal.peak(index.saturating_sub(half), index + half + 1) {
                        if let (Some(top), Some(bottom)) = (
                            map.point([sample[0], peak.max as f64]),
                            map.point([sample[0], peak.min as f64]),
                        ) {
                            distance = if at.y >= top.y && at.y <= bottom.y {
                                (on.x - at.x).abs().as_f32()
                            } else {
                                distance
                                    .min(to(point(on.x, top.y)))
                                    .min(to(point(on.x, bottom.y)))
                            };
                        }
                    }
                }
            }
            if best.as_ref().is_none_or(|(_, _, d)| distance < *d) {
                best = Some((place, sample, distance));
            }
        }
        best
    }
}

/// How the readout writes a spectrogram's `amplitude`.
fn level_text(amplitude: f32) -> String {
    let db = decibels(amplitude);
    if db < FLOOR_DB {
        format!("< {FLOOR_DB:.0} dBFS")
    } else {
        format!("{db:.1} dBFS")
    }
}

/// Padding inside a callout's box: sideways, then up and down.
const CALLOUT_PAD: (Pixels, Pixels) = (px(8.0), px(5.0));

/// The size the `lines` of a callout take.
fn size_of(lines: &[ShapedLine], line_h: Pixels) -> Size<Pixels> {
    let width = lines
        .iter()
        .map(|line| line.width())
        .fold(px(12.0), Pixels::max);
    gpui_kit::size(width, line_h * lines.len().max(1) as f32)
}

/// A callout's box: its middle `offset` from `tip`, sized for `inner`
/// text, and kept inside `within`.
pub(crate) fn callout_frame(
    tip: Point<Pixels>,
    offset: [f32; 2],
    inner: Size<Pixels>,
    within: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let size = gpui_kit::size(
        inner.width + CALLOUT_PAD.0 * 2.0,
        inner.height + CALLOUT_PAD.1 * 2.0,
    );
    let middle = tip + point(px(offset[0]), px(offset[1]));
    let left = (middle.x - size.width * 0.5)
        .min(within.right() - size.width)
        .max(within.left());
    let top = (middle.y - size.height * 0.5)
        .min(within.bottom() - size.height)
        .max(within.top());
    Bounds::new(point(left, top), size)
}

/// The point on the edge of `frame` on the way from its middle to `to`.
fn edge_toward(frame: Bounds<Pixels>, to: Point<Pixels>) -> Point<Pixels> {
    let c = frame.center();
    let (dx, dy) = ((to.x - c.x).as_f32(), (to.y - c.y).as_f32());
    let (hw, hh) = (
        frame.size.width.as_f32() * 0.5,
        frame.size.height.as_f32() * 0.5,
    );
    let scale = if dx == 0.0 && dy == 0.0 {
        0.0
    } else {
        (hw / dx.abs().max(f32::MIN_POSITIVE)).min(hh / dy.abs().max(f32::MIN_POSITIVE))
    };
    point(c.x + px(dx * scale), c.y + px(dy * scale))
}

/// How far `at` is from the segment `a`-`b`, in points.
fn segment_distance(at: Point<Pixels>, a: Point<Pixels>, b: Point<Pixels>) -> f32 {
    let (px_, py) = (at.x.as_f32(), at.y.as_f32());
    let (ax, ay) = (a.x.as_f32(), a.y.as_f32());
    let (bx, by) = (b.x.as_f32(), b.y.as_f32());
    let (dx, dy) = (bx - ax, by - ay);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((px_ - ax) * dx + (py - ay) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (ax + t * dx, ay + t * dy);
    ((px_ - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

/// Colors that may be faint: at least this strong for words.
trait AtLeast {
    fn opacity_at_least(self, least: f32) -> Self;
}

impl AtLeast for Rgba {
    fn opacity_at_least(self, least: f32) -> Self {
        Rgba {
            a: self.a.max(least),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn map() -> PlotMap {
        PlotMap {
            bounds: Bounds::new(point(px(0.0), px(0.0)), size(px(240.0), px(140.0))),
            well: Bounds::new(point(px(40.0), px(10.0)), size(px(200.0), px(100.0))),
            spans: [[0.0, 10.0], [1.0, 3.0]],
            scales: [AxisScale::Linear, AxisScale::Log],
        }
    }

    #[test]
    fn bars_clip_at_both_axes_and_stems_keep_their_center() {
        let m = map();
        let bars = Columns {
            baseline: 0.,
            width: Some(2.),
        };
        let rect = bars.bounds(&m, [-0.5, 100.]).unwrap();
        assert_eq!(rect.origin, point(px(40.), px(60.)));
        assert_eq!(rect.bottom_right(), point(px(50.), px(110.)));
        assert!(bars.bounds(&m, [-1., 100.]).is_none());
        assert!(bars.bounds(&m, [5., 5.]).is_none());
        assert!(bars.bounds(&m, [5., f64::NAN]).is_none());
        let stem = Columns {
            width: None,
            ..bars
        };
        assert!(stem.bounds(&m, [-0.5, 100.]).is_none());
        let rect = stem.bounds(&m, [5., 2000.]).unwrap();
        assert_eq!(rect.origin, point(px(140.), px(10.)));
        assert_eq!(rect.bottom_right(), point(px(140.), px(110.)));
    }

    #[test]
    fn values_land_in_the_well_and_read_back() {
        let m = map();
        // x 5 of 0..10 is the middle; y 100 of 10..1000 (log) is too
        assert_eq!(m.point([5.0, 100.0]), Some(point(px(140.0), px(60.0))));
        assert_eq!(m.point([0.0, 1000.0]), Some(point(px(40.0), px(10.0))));
        // nothing at or under zero on a log axis
        assert_eq!(m.point([5.0, 0.0]), None);
        let [x, y] = m.values(point(px(140.0), px(60.0)));
        assert!((x - 5.0).abs() < 1e-9 && (y - 100.0).abs() < 1e-6);
        assert_eq!(m.positions(point(px(40.0), px(110.0))), [0.0, 1.0]);
        // the axes are the strips beside and under the well
        assert_eq!(m.x_axis().top(), px(110.0));
        assert_eq!(m.x_axis().bottom(), px(140.0));
        assert_eq!(m.y_axis().right(), px(40.0));
        assert_eq!(m.y_axis().left(), px(0.0));
    }

    #[test]
    fn a_callouts_box_stays_inside_the_plot() {
        let within = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let inner = size(px(60.0), px(14.0));
        // up and right of its point
        let frame = callout_frame(point(px(50.0), px(60.0)), [64.0, -44.0], inner, within);
        assert_eq!(frame.center(), point(px(114.0), px(16.0)));
        // pushed back in at the right and the top
        let frame = callout_frame(point(px(190.0), px(5.0)), [64.0, -44.0], inner, within);
        assert_eq!(frame.right(), px(200.0));
        assert_eq!(frame.top(), px(0.0));
    }

    #[test]
    fn the_arrow_starts_at_the_edge_of_the_box() {
        let frame = Bounds::new(point(px(0.0), px(0.0)), size(px(100.0), px(40.0)));
        // straight down, straight right, and through a corner
        assert_eq!(
            edge_toward(frame, point(px(50.0), px(200.0))),
            point(px(50.0), px(40.0))
        );
        assert_eq!(
            edge_toward(frame, point(px(300.0), px(20.0))),
            point(px(100.0), px(20.0))
        );
        assert_eq!(
            edge_toward(frame, point(px(150.0), px(60.0))),
            point(px(100.0), px(40.0))
        );
        // its own middle is no direction
        assert_eq!(edge_toward(frame, frame.center()), frame.center());
    }

    #[test]
    fn distance_to_a_segment_is_to_its_nearest_point() {
        let (a, b) = (point(px(0.0), px(0.0)), point(px(10.0), px(0.0)));
        assert_eq!(segment_distance(point(px(5.0), px(3.0)), a, b), 3.0);
        // past an end: to that end
        assert_eq!(segment_distance(point(px(14.0), px(3.0)), a, b), 5.0);
        // a segment of no length is a point
        assert_eq!(segment_distance(point(px(3.0), px(4.0)), a, a), 5.0);
    }
}
