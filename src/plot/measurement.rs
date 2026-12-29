//! Sample-based measurements and an overview controlled by the same plot state.
use super::{paint, series::Data, AxisLink, AxisScale, Frame, PlotMap, PlotState, Series};
use crate::drag;
use crate::theme::{self, accent, pal, pt};
use crate::widgets::{ChangeHandler, RangeSlider, SliderSpec};
use gpui_kit::*;
use std::rc::Rc;

/// The endpoints are the nearest samples, including both ends in the RMS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    /// Sample coordinates `[x, y]` at A and B.
    pub samples: [[f64; 2]; 2],
    /// B minus A, in data units.
    pub delta: [f64; 2],
    /// Change in y per unit x. Undefined at coincident x values.
    pub slope: Option<f64>,
    /// Reciprocal of absolute x separation. Hertz for x in seconds.
    pub frequency: Option<f64>,
    /// Root mean square of finite y samples in the interval.
    pub rms: f64,
}

impl Series {
    /// Measure a signal or ordered trace. Returns `None` for unordered or
    /// empty traces, nonfinite endpoints, and unrepresentable differences.
    pub fn measure(&self, x: [f64; 2]) -> Option<Measurement> {
        if !x.iter().all(|v| v.is_finite()) {
            return None;
        }
        let (i, a) = self.nearest(x[0])?;
        let (j, b) = self.nearest(x[1])?;
        let (lo, hi) = (i.min(j), i.max(j));
        let delta = [b[0] - a[0], b[1] - a[1]];
        if !delta.iter().all(|v| v.is_finite()) {
            return None;
        }
        let rms = match &self.data {
            Data::Signal(s) => s.peak(lo, hi + 1)?.rms as f64,
            Data::Points(pts, true) => {
                let mut count = 0;
                let mut mean = 0.;
                for y in pts[lo..=hi].iter().map(|p| p[1]).filter(|v| v.is_finite()) {
                    count += 1;
                    // Scale the running RMS instead of squaring large values.
                    let inv = 1. / count as f64;
                    mean = (mean * (1. - inv).sqrt()).hypot(y * inv.sqrt());
                }
                mean
            }
            _ => return None,
        };
        let finite = |v: f64| v.is_finite().then_some(v);
        Some(Measurement {
            samples: [a, b],
            delta,
            rms: finite(rms)?,
            slope: finite(delta[1] / delta[0]),
            frequency: finite(1. / delta[0].abs()),
        })
    }
}

/// A pair of cursors on a trace. Add with [`super::Plot::cursors`].
pub struct MeasurementCursors {
    trace: Series,
    x: [f64; 2],
    change: Option<ChangeHandler<[f64; 2]>>,
}

impl MeasurementCursors {
    /// Pick the nearest two samples by x, in the order A, B.
    pub fn new(trace: &Series, x: [f64; 2]) -> Self {
        Self {
            trace: trace.clone(),
            x,
            change: None,
        }
    }
    /// Enable dragging. The callback receives the two snapped x coordinates.
    pub fn on_change(mut self, f: impl Fn([f64; 2], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    pub(super) fn move_to(&self, i: usize, x: f64, w: &mut Window, cx: &mut App) {
        if let (Some(change), Some((_, sample))) = (&self.change, self.trace.nearest(x)) {
            let mut next = self.x;
            next[i] = sample[0];
            if next != self.x {
                change(next, w, cx);
            }
        }
    }
    fn points(&self, map: &PlotMap) -> [Option<Point<Pixels>>; 2] {
        self.x.map(|x| {
            let (_, sample) = self.trace.nearest(x)?;
            map.point(sample)
                .filter(|p| p.x >= map.well.left() && p.x <= map.well.right())
        })
    }
    pub(super) fn paint(&self, map: &PlotMap, grip: [f32; 2], w: &mut Window, cx: &mut App) {
        for (i, at) in self.points(map).into_iter().enumerate() {
            let Some(at) = at else { continue };
            let color = [accent(cx), pal(cx).live][i];
            let top = point(at.x, map.well.top());
            drag::stroke(w, color, 1.5, [top, point(at.x, map.well.bottom())]);
            if map.well.contains(&at) {
                drag::dot(w, at, 4. + 2. * grip[i], color);
            }
            let label = paint::shape(["A", "B"][i], color, 11., w, cx);
            paint::draw(
                &label,
                point(
                    (at.x + px(4.)).min(map.well.right() - px(9.)),
                    top.y + px(2.),
                ),
                11.,
                w,
                cx,
            );
        }
    }
    pub(super) fn readout(&self, cx: &App) -> Div {
        let number = |v: Option<f64>| v.map_or_else(|| "n/a".into(), |n| format!("{n:.4}"));
        let text = self.trace.measure(self.x).map_or_else(
            || "No measurement".into(),
            |m| {
                format!(
                    "ΔX {:.4}   ΔY {:.4}   slope {}   1/|ΔX| {}   RMS {:.4}",
                    m.delta[0],
                    m.delta[1],
                    number(m.slope),
                    number(m.frequency),
                    m.rms
                )
            },
        );
        div()
            .text_size(pt(11., cx))
            .text_color(pal(cx).ink_2)
            .font_family(theme::FONT_MONO)
            .child(text)
    }
}
impl Frame {
    pub(super) fn cursor_at(&self, map: &PlotMap, at: Point<Pixels>) -> Option<usize> {
        let cursors = self.cursors.as_ref()?;
        cursors.change.as_ref()?;
        if !map.well.contains(&at) {
            return None;
        }
        cursors
            .points(map)
            .into_iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, (p?.x - at.x).abs())))
            .filter(|(_, d)| *d <= px(6.))
            .min_by(|a, b| a.1.cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// A compact, linear overview. Drag either edge to zoom or the middle
/// to pan the plot that uses `state`. The plot's navigation lock applies.
#[derive(IntoElement)]
pub struct PlotNavigator {
    id: ElementId,
    series: Series,
    state: Entity<PlotState>,
    link: Option<Entity<AxisLink>>,
}
impl PlotNavigator {
    /// The overview spans the x extent of `series`.
    pub fn new(id: impl Into<ElementId>, series: &Series, state: &Entity<PlotState>) -> Self {
        Self {
            id: id.into(),
            series: series.clone(),
            state: state.clone(),
            link: None,
        }
    }
    /// Pass the same time link as the plots being navigated.
    pub fn link_x(mut self, link: &Entity<AxisLink>) -> Self {
        self.link = Some(link.clone());
        self
    }
}
impl RenderOnce for PlotNavigator {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            series,
            state,
            link,
        } = self;
        w.use_keyed_state(crate::motion::child_id(&id, "watch"), cx, |_, cx| {
            super::Watch {
                _state: Some(cx.observe(&state, |_, _, cx| cx.notify())),
                _link: link.as_ref().map(|l| cx.observe(l, |_, _, cx| cx.notify())),
            }
        });
        let Some([lo, hi]) = series.extent(0, AxisScale::Linear).filter(|[a, b]| b > a) else {
            return div()
                .text_color(pal(cx).muted)
                .child("No range")
                .into_any_element();
        };
        let [bottom, top] = super::axis::padded(series.extent(1, AxisScale::Linear));
        let span = match &link {
            Some(l) => l.read(cx).span,
            None => state.read(cx).x.span,
        }
        .unwrap_or([lo, hi]);
        let locked = state.read(cx).navigation_locked;
        let plot = canvas(
            |_, _, _| {},
            move |b, (), w, cx| {
                let ink = pal(cx).ink_2;
                w.paint_quad(fill(b, pal(cx).plot_bg));
                let y =
                    |v: f64| b.bottom() - b.size.height * ((v - bottom) / (top - bottom)) as f32;
                match &series.data {
                    Data::Points(pts, _) => {
                        for run in pts
                            .split(|p| !p.iter().all(|v| v.is_finite()))
                            .filter(|r| r.len() > 1)
                        {
                            let points = run.iter().map(|p| {
                                point(
                                    b.left() + b.size.width * ((p[0] - lo) / (hi - lo)) as f32,
                                    y(p[1]),
                                )
                            });
                            drag::stroke(w, ink, 1., points);
                        }
                    }
                    Data::Signal(signal) | Data::Spectrogram(signal, _) => {
                        let n = b.size.width.as_f32().ceil().clamp(1., 8192.) as usize;
                        for i in 0..n {
                            if let Some(peak) = signal
                                .peak(i * signal.len() / n, ((i + 1) * signal.len()).div_ceil(n))
                            {
                                let x = b.left() + b.size.width * (i as f32 / n as f32);
                                w.paint_quad(fill(
                                    Bounds::from_corners(
                                        point(x, y(peak.max as f64)),
                                        point(
                                            x + b.size.width / n as f32,
                                            y(peak.min as f64) + px(1.),
                                        ),
                                    ),
                                    ink,
                                ));
                            }
                        }
                    }
                }
            },
        )
        .size_full();
        let mut slider = RangeSlider::new(
            id,
            "Plot navigator",
            span,
            SliderSpec::new(lo, hi, |v| format!("{v:.4}")),
        )
        .overview(plot.into_any_element(), (hi - lo) * 1e-6);
        if !locked {
            slider = slider.on_change(move |span, _, cx| {
                if state.read(cx).navigation_locked {
                    return;
                }
                if let Some(link) = &link {
                    link.update(cx, |l, cx| {
                        l.span = Some(span);
                        cx.notify();
                    });
                } else {
                    state.update(cx, |s, cx| {
                        s.x.span = Some(span);
                        cx.notify();
                    });
                }
            });
        }
        slider.into_any_element()
    }
}
