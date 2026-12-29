//! Data-space fills, clipped to the same well as the traces.

use std::rc::Rc;

use gpui_kit::*;

use super::paint::{draw, shape};
use super::{axis, AxisScale, Heatmap, PlotMap};
use crate::theme::{accent, fade};

/// A shaded envelope of `[x, low, high]` samples in increasing x order.
/// A nonfinite sample, a reversed pair or an invalid log position breaks the fill.
#[derive(Clone)]
pub struct Band {
    values: Rc<[[f64; 3]]>,
    color: Option<Rgba>,
}

impl Band {
    /// The default fill is the theme accent at 20% opacity.
    pub fn new(values: impl IntoIterator<Item = [f64; 3]>) -> Self {
        Self {
            values: values.into_iter().collect(),
            color: None,
        }
    }

    /// Override the fill, including its alpha.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    fn samples(&self, scales: [AxisScale; 2]) -> impl Iterator<Item = Option<[f64; 3]>> + '_ {
        self.values.iter().map(move |&[x, lo, hi]| {
            if lo > hi {
                return None;
            }
            Some([
                scales[0].place(x)?,
                scales[1].place(lo)?,
                scales[1].place(hi)?,
            ])
        })
    }

    fn paint(&self, map: &PlotMap, window: &mut Window, cx: &App) {
        let color = self.color.unwrap_or_else(|| fade(accent(cx), 0.20));
        let mut upper = Vec::new();
        let mut lower = Vec::new();
        let mut flush = |upper: &mut Vec<Point<Pixels>>, lower: &mut Vec<Point<Pixels>>| {
            if upper.len() >= 2 {
                upper.extend(lower.drain(..).rev());
                let mut path = PathBuilder::fill();
                path.add_polygon(upper, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
            upper.clear();
            lower.clear();
        };
        let well = map.well;
        let margin = px(20_000.);
        let y = |v| map.y(v).clamp(well.top() - margin, well.bottom() + margin);
        let mut previous = f64::NEG_INFINITY;
        for sample in self.samples(map.scales) {
            let Some([x, lo, hi]) = sample else {
                flush(&mut upper, &mut lower);
                previous = f64::NEG_INFINITY;
                continue;
            };
            if x <= previous {
                flush(&mut upper, &mut lower);
            }
            previous = x;
            let at = map.x(x).clamp(well.left() - margin, well.right() + margin);
            upper.push(point(at, y(hi)));
            lower.push(point(at, y(lo)));
        }
        flush(&mut upper, &mut lower);
    }
}

/// A labeled x or y interval, for example a time gate or tolerance.
#[derive(Clone)]
pub struct Span {
    axis: usize,
    edges: [f64; 2],
    label: SharedString,
    color: Option<Rgba>,
}

impl Span {
    /// Shade from `a` to `b` along x, in either order.
    pub fn x(a: f64, b: f64, label: impl Into<SharedString>) -> Self {
        Self {
            axis: 0,
            edges: [a, b],
            label: label.into(),
            color: None,
        }
    }

    /// Shade from `a` to `b` along y, in either order.
    pub fn y(a: f64, b: f64, label: impl Into<SharedString>) -> Self {
        Self {
            axis: 1,
            ..Self::x(a, b, label)
        }
    }

    /// Set the label color. The fill uses the same color at 12% opacity.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    fn bounds(&self, map: &PlotMap) -> Option<Bounds<Pixels>> {
        let [a, b] = self.edges;
        if !a.is_finite() || !b.is_finite() {
            return None;
        }
        let [start, end] = map.spans[self.axis];
        let scale = map.scales[self.axis];
        let lo = scale.place(a.min(b)).unwrap_or(start).max(start);
        let hi = scale.place(a.max(b))?.min(end);
        if hi <= lo {
            return None;
        }
        let well = map.well;
        Some(if self.axis == 0 {
            Bounds::from_corners(
                point(map.x(lo), well.top()),
                point(map.x(hi), well.bottom()),
            )
        } else {
            Bounds::from_corners(
                point(well.left(), map.y(hi)),
                point(well.right(), map.y(lo)),
            )
        })
    }
}

#[derive(Default)]
pub(super) struct Layers {
    pub bands: Vec<Band>,
    pub spans: Vec<Span>,
    pub field: Option<(SharedString, Heatmap)>,
}

impl Layers {
    pub fn has_data(&self) -> bool {
        self.field.is_some() || self.bands.iter().any(|b| b.values.len() >= 2)
    }

    pub fn extent(&self, index: usize, scales: [AxisScale; 2]) -> Option<[f64; 2]> {
        let grid = self
            .field
            .as_ref()
            .and_then(|(_, f)| f.extent(index, scales[index]));
        let bounds = self
            .bands
            .iter()
            .flat_map(|b| b.samples(scales).flatten())
            .flat_map(|[x, lo, hi]| if index == 0 { [x, x] } else { [lo, hi] });
        axis::extent(grid.into_iter().flatten().chain(bounds))
    }

    pub fn paint(&self, map: &PlotMap, size: f32, window: &mut Window, cx: &mut App) {
        for span in &self.spans {
            let Some(rect) = span.bounds(map) else {
                continue;
            };
            let color = span.color.unwrap_or_else(|| accent(cx));
            window.paint_quad(fill(rect, fade(color, 0.12)));
            if !span.label.is_empty() {
                let label = shape(span.label.clone(), color, size, window, cx);
                if label.width() + px(10.) <= rect.size.width
                    && super::paint::line_height(size, cx) + px(4.) <= rect.size.height
                {
                    draw(
                        &label,
                        rect.origin + point(px(5.), px(2.)),
                        size,
                        window,
                        cx,
                    );
                }
            }
        }
        for band in &self.bands {
            band.paint(map, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn the_fit_includes_both_edges_but_ignores_gaps_and_spans() {
        let layers = Layers {
            bands: vec![Band::new([
                [1., 1., 3.],
                [2., -1., 5.],
                [4., 8., 7.],
                [5., 0., f64::NAN],
            ])],
            spans: vec![Span::x(-10., 10., "")],
            field: None,
        };
        assert_eq!(layers.extent(0, [AxisScale::Linear; 2]), Some([1., 2.]));
        assert_eq!(layers.extent(1, [AxisScale::Linear; 2]), Some([-1., 5.]));
        assert_eq!(layers.extent(0, [AxisScale::Log; 2]), Some([0., 0.]));
    }

    #[test]
    fn spans_clip_to_log_and_linear_axes() {
        let well = Bounds::new(point(px(10.), px(10.)), size(px(100.), px(100.)));
        let map = PlotMap {
            bounds: well,
            well,
            scales: [AxisScale::Log, AxisScale::Linear],
            spans: [[0., 2.], [0., 10.]],
        };
        let x = Span::x(10., -1., "").bounds(&map).unwrap();
        assert_eq!((x.left(), x.right()), (px(10.), px(60.)));
        let y = Span::y(4., 12., "").bounds(&map).unwrap();
        assert_eq!((y.top(), y.bottom()), (px(10.), px(70.)));
        assert!(Span::x(-1., 0., "").bounds(&map).is_none());
        assert!(Span::y(f64::NAN, 1., "").bounds(&map).is_none());
    }
}
