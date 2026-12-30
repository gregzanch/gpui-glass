//! Uniform grids sampled in data coordinates, even when the axes are logarithmic.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::*;

use super::{axis::valid_range, tick_text, AxisScale, PlotMap};
use crate::frost::image_from_bgra;
use crate::gradient::{gradient_bar, Gradient, GradientPreset};
use crate::theme;

/// A gradient and its numeric limits. Use the same scale on several fields
/// to compare them, or draw it directly as a labeled color bar.
#[derive(Clone, IntoElement)]
pub struct ColorScale {
    limits: [f64; 2],
    gradient: Gradient,
    unit: SharedString,
}

impl ColorScale {
    /// Returns `None` unless the range is increasing with a finite width.
    pub fn new(limits: [f64; 2], gradient: Gradient) -> Option<Self> {
        valid_range(limits).then_some(Self {
            limits,
            gradient,
            unit: SharedString::default(),
        })
    }

    /// Unit shown in the key and pointer readout.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Values at the left and right of the key.
    pub fn limits(&self) -> [f64; 2] {
        self.limits
    }

    fn fraction(&self, value: f64) -> f64 {
        let [lo, hi] = self.limits;
        ((value - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    /// Values outside the range take the end colors. Missing cells are transparent.
    pub fn color(&self, value: f64) -> Rgba {
        if value.is_finite() {
            self.gradient.rgba_at(self.fraction(value))
        } else {
            theme::rgba8(0, 0, 0, 0)
        }
    }

    pub(super) fn format(&self, value: f64) -> String {
        let mut text = tick_text(
            value,
            if self.limits.contains(&value) {
                0.
            } else {
                (self.limits[1] - self.limits[0]) / 1000.0
            },
        );
        if !self.unit.is_empty() {
            text.push(' ');
            text.push_str(&self.unit);
        }
        text
    }
}

impl RenderOnce for ColorScale {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let [lo, hi] = self.limits;
        div()
            .flex()
            .w_full()
            .items_center()
            .gap(theme::scaled(8.0, cx))
            .text_color(theme::pal(cx).ink_2)
            .text_size(theme::pt(theme::TEXT_CAPTION, cx))
            .child(self.format(lo))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(gradient_bar(&self.gradient).height(7.0)),
            )
            .child(self.format(hi))
    }
}

/// A rectangular field for [`Plot::heatmap`](super::Plot::heatmap).
/// Build it once and reuse it. Clones share the cells.
#[derive(Clone)]
pub struct Heatmap {
    bounds: [[f64; 2]; 2],
    counts: [usize; 2],
    cells: Rc<[f64]>,
    scale: Rc<ColorScale>,
}

impl Heatmap {
    /// Row-major samples from left to right, bottom row first. `x` and `y`
    /// are the outer edges in data units. Nonfinite cells are gaps. Returns
    /// `None` for invalid ranges, empty grids or incomplete rows.
    pub fn new(
        x: [f64; 2],
        y: [f64; 2],
        columns: usize,
        values: impl Into<Rc<[f64]>>,
    ) -> Option<Self> {
        let cells = values.into();
        if !valid_range(x)
            || !valid_range(y)
            || cells.is_empty()
            || columns == 0
            || !cells.len().is_multiple_of(columns)
        {
            return None;
        }
        let range = super::axis::extent(cells.iter().copied().filter(|v| v.is_finite()));
        let limits = match range {
            Some([lo, hi]) if lo == hi => super::axis::padded(range),
            Some(pair) => pair,
            None => [0., 1.],
        };
        let scale = ColorScale::new(limits, Gradient::preset(GradientPreset::Viridis))?;
        Some(Self {
            bounds: [x, y],
            counts: [columns, cells.len() / columns],
            cells,
            scale: Rc::new(scale),
        })
    }

    /// Replace the automatic Viridis scale.
    pub fn color_scale(mut self, scale: ColorScale) -> Self {
        self.scale = Rc::new(scale);
        self
    }

    /// Clone this to draw the key beside the plot.
    pub fn scale(&self) -> &ColorScale {
        &self.scale
    }

    fn index(&self, axis: usize, at: f64) -> Option<usize> {
        super::axis::bin(self.bounds[axis], self.counts[axis], at)
    }

    /// Cell containing `[x,y]`, including the outer edges. Missing or outside is `None`.
    pub fn value_at(&self, [x, y]: [f64; 2]) -> Option<f64> {
        let value = self.cells[self.index(1, y)? * self.counts[0] + self.index(0, x)?];
        value.is_finite().then_some(value)
    }

    pub(super) fn extent(&self, axis: usize, scale: AxisScale) -> Option<[f64; 2]> {
        let [lo, hi] = self.bounds[axis];
        let end = scale.place(hi)?;
        // A log view crossing zero starts at the first positive cell edge.
        let start = scale.place(lo).or_else(|| {
            let step = (hi - lo) / self.counts[axis] as f64;
            let first = hi - ((hi / step).ceil() - 1.) * step;
            scale.place(first.min(hi * 0.5))
        })?;
        Some([start, end])
    }

    // Map each row and column just once. Only the visible rectangle is rasterized.
    fn pixels(&self, view: &View) -> Vec<u8> {
        let [w, h] = view.size;
        let cell = |axis: usize, i: usize| {
            let [lo, hi] = view.spans[axis];
            let at = lo + (hi - lo) * ((i as f64 + 0.5) / view.size[axis] as f64);
            self.index(axis, view.scales[axis].value(at))
        };
        let columns: Vec<_> = (0..w).map(|i| cell(0, i)).collect();
        let table = self.scale.gradient.table(256);
        let mut bytes = vec![0; w * h * 4];
        for (j, row) in bytes.chunks_exact_mut(w * 4).enumerate() {
            let Some(y) = cell(1, h - 1 - j) else {
                continue;
            };
            let start = y * self.counts[0];
            for (pixel, index) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                let Some(x) = *index else { continue };
                let value = self.cells[start + x];
                if value.is_finite() {
                    let [r, g, b] = table[(self.scale.fraction(value) * 255.).round() as usize];
                    pixel.copy_from_slice(&[b, g, r, 255]);
                }
            }
        }
        bytes
    }
}

#[derive(PartialEq)]
struct View {
    spans: [[f64; 2]; 2],
    scales: [AxisScale; 2],
    size: [usize; 2],
}

#[derive(Default)]
pub(super) struct Raster(Option<(Heatmap, View, Arc<RenderImage>)>);

impl Raster {
    pub(super) fn clear(&mut self, cx: &mut App) {
        if let Some((_, _, image)) = self.0.take() {
            cx.drop_image(image, None);
        }
    }

    pub(super) fn paint(
        &mut self,
        field: &Heatmap,
        map: &PlotMap,
        window: &mut Window,
        cx: &mut App,
    ) {
        let well = map.well;
        let size = [well.size.width, well.size.height]
            .map(|v| (v.as_f32().ceil() as usize).clamp(1, 2048));
        let view = View {
            spans: map.spans,
            scales: map.scales,
            size,
        };
        let hit = self.0.as_ref().is_some_and(|(prev, old, _)| {
            old == &view
                && Rc::ptr_eq(&prev.cells, &field.cells)
                && Rc::ptr_eq(&prev.scale, &field.scale)
        });
        if !hit {
            self.clear(cx);
            let image = image_from_bgra(size[0] as u32, size[1] as u32, field.pixels(&view));
            self.0 = Some((field.clone(), view, image));
        }
        if let Some((_, _, image)) = &self.0 {
            let corners = Corners::all(theme::corner_radius(px(6.0), cx));
            let _ = window.paint_image(well, well, corners, image.clone(), 0, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn cells_have_edges_and_missing_values_are_transparent() {
        let field = Heatmap::new([-2., 2.], [0., 2.], 2, [0., 1., 2., f64::NAN]).unwrap();
        assert_eq!(field.value_at([-2., 0.]), Some(0.));
        assert_eq!(field.value_at([0., 0.]), Some(1.));
        assert_eq!(field.value_at([-1., 2.]), Some(2.));
        assert_eq!(field.value_at([2., 2.]), None);
        assert_eq!(field.value_at([-2.1, 0.]), None);
        assert_eq!(field.scale().limits(), [0., 2.]);
        let bytes = field.pixels(&View {
            size: [2, 2],
            scales: [AxisScale::Linear; 2],
            spans: field.bounds,
        });
        let [r, g, b] = field.scale().gradient.color_at(1.);
        assert_eq!(bytes[..8], [b, g, r, 255, 0, 0, 0, 0]);
        let [r, g, b] = field.scale().gradient.color_at(0.);
        assert_eq!(bytes[8..12], [b, g, r, 255]);
    }

    #[test]
    fn log_zoom_resamples_the_grid_in_data_units() {
        let field = Heatmap::new([0., 100.], [0., 1.], 2, [0., 1.]).unwrap();
        let view = View {
            size: [2, 1],
            scales: [AxisScale::Log, AxisScale::Linear],
            spans: [[0., 2.], [0., 1.]],
        };
        let bytes = field.pixels(&view);
        // Both pixel centers, sqrt(10) and sqrt(1000), lie in the first cell.
        assert_eq!(bytes[..4], bytes[4..]);
        let zoom = field.pixels(&View {
            spans: [[1.8, 2.], [0., 1.]],
            ..view
        });
        assert_ne!(zoom, bytes);
    }

    #[test]
    fn reject_incomplete_grids_and_invalid_limits() {
        for count in [0, 2, 4] {
            assert!(Heatmap::new([0., 1.], [0., 1.], count, [1., 2., 3.]).is_none());
        }
        assert!(Heatmap::new([0., 1.], [0., 1.], 1, []).is_none());
        for range in [[1., 1.], [1., 0.], [0., f64::INFINITY], [f64::NAN, 0.]] {
            assert!(Heatmap::new(range, [0., 1.], 1, [1.]).is_none());
            assert!(ColorScale::new(range, Gradient::preset(GradientPreset::Gray)).is_none());
        }
        let scale = ColorScale::new([-1., 1.], Gradient::preset(GradientPreset::Gray)).unwrap();
        assert_eq!(scale.color(5.), scale.color(1.));
        assert_eq!(scale.color(f64::NAN).a, 0.);
    }
}
