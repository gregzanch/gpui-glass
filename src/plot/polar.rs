//! Radial traces. Angles are bearings in degrees, increasing clockwise from the top.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::paint::{disc, draw, line_height, shape, Frame};
use super::series::{color_of, Data};
use super::{series_color, tick_text, MarkerShape, Series, SeriesKind};
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::Pressable;
use crate::theme::{self, fade, pal};

type Pick = Rc<dyn Fn(f64, &mut Window, &mut App)>;

#[derive(Clone, Default)]
struct State {
    hidden: Vec<SharedString>,
    hover: Option<Point<Pixels>>,
}

#[derive(Clone, Copy)]
struct Dial {
    center: Point<Pixels>,
    radius: Pixels,
    half: bool,
}

impl Dial {
    fn layout(bounds: Bounds<Pixels>, half: bool, font: Pixels) -> Option<Self> {
        let width = bounds.size.width * 0.5 - font * 3.5;
        let height = bounds.size.height - font * 4.5;
        let radius = width.min(if half { height } else { height * 0.5 });
        if radius < px(8.) {
            return None;
        }
        let mut center = bounds.center();
        if half {
            center.y += radius * 0.5;
        }
        Some(Self {
            center,
            radius,
            half,
        })
    }

    fn at(self, degrees: f64, distance: Pixels) -> Point<Pixels> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.center + point(distance * sin as f32, distance * (-cos as f32))
    }

    fn angle(self, at: Point<Pixels>) -> Option<f64> {
        let d = at - self.center;
        let r = d.x.as_f32().hypot(d.y.as_f32());
        if r < 0.5 || r > self.radius.as_f32() + 1. || (self.half && d.y > px(0.)) {
            return None;
        }
        let a = f64::from(d.x.as_f32())
            .atan2(-f64::from(d.y.as_f32()))
            .to_degrees();
        Some(if self.half { a } else { a.rem_euclid(360.) })
    }
}

/// A circular or semicircular plot of `[angle in degrees, radius]` pairs.
/// Zero is up and positive angles turn clockwise. Repeat the first sample at
/// 360 degrees to close a curve. Missing samples leave gaps.
#[derive(IntoElement)]
pub struct PolarPlot {
    id: ElementId,
    series: Vec<Series>,
    range: [f64; 2],
    half: bool,
    rings: usize,
    spokes: usize,
    height: Option<f32>,
    unit: SharedString,
    selected: Option<f64>,
    pick: Option<Pick>,
    legend: Option<bool>,
    interactive: bool,
}

impl PolarPlot {
    /// A full circle from 0 to 1 with four rings and twelve spokes.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            series: vec![],
            range: [0., 1.],
            half: false,
            rings: 4,
            spokes: 12,
            height: Some(320.),
            unit: SharedString::default(),
            selected: None,
            pick: None,
            legend: None,
            interactive: true,
        }
    }

    /// Add an angular trace. Uses the series' stroke, color and markers.
    /// Steps are drawn as straight segments; bars and stems are Cartesian only.
    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    /// Show only samples from -90 to 90 degrees, inclusive.
    pub fn semicircle(mut self) -> Self {
        self.half = true;
        self
    }

    /// Values at the center and rim, e.g. `(-40., 0.)` for decibels.
    /// Outlying radii clamp to the nearest end. Invalid ranges are ignored.
    pub fn radial_range(mut self, center: f64, rim: f64) -> Self {
        if super::axis::valid_range([center, rim]) {
            self.range = [center, rim];
        }
        self
    }

    /// Number of rings (1 to 16) and angular divisions (2 to 72) across the visible arc.
    pub fn grid(mut self, rings: usize, divisions: usize) -> Self {
        self.rings = rings.clamp(1, 16);
        self.spokes = divisions.clamp(2, 72);
        self
    }

    /// Append a unit to the radial readout.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Mark a bearing. Pass the angle reported by [`on_pick`](Self::on_pick) to keep the selection.
    pub fn selected(mut self, angle: f64) -> Self {
        self.selected = angle.is_finite().then_some(angle);
        self
    }

    /// Report the bearing on a press, or a one-degree change with Left/Right.
    /// A full circle reports [0,360); a semicircle reports [-90,90].
    pub fn on_pick(mut self, pick: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Set the height in points, including the legend.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(60.));
        self
    }

    /// Take the height of the containing element.
    pub fn fill(mut self) -> Self {
        self.height = None;
        self
    }

    /// Show or hide the legend. The default shows it for multiple series.
    pub fn legend(mut self, show: bool) -> Self {
        self.legend = Some(show);
        self
    }

    /// Turn the readout, selection and legend controls on or off.
    pub fn interactive(mut self, on: bool) -> Self {
        self.interactive = on;
        self
    }

    fn color(&self, i: usize, cx: &App) -> Rgba {
        self.series[i]
            .style
            .color
            .map_or_else(|| series_color(i, cx), color_of)
    }

    fn radius(&self, v: f64, dial: Dial) -> Pixels {
        let [lo, hi] = self.range;
        dial.radius * ((v.clamp(lo, hi) - lo) / (hi - lo)) as f32
    }

    fn label(&self, value: f64) -> String {
        tick_text(value, (self.range[1] - self.range[0]) / 1000.)
    }

    fn draw_grid(&self, dial: Dial, window: &mut Window, cx: &mut App) {
        let p = pal(cx);
        let font = theme::TEXT_CAPTION;
        let h = line_height(font, cx);
        let (start, sweep) = if self.half { (-90., 180.) } else { (0., 360.) };
        let mut grid = PathBuilder::stroke(px(1.));
        let [lo, hi] = self.range;
        let ring_step = (hi - lo) / self.rings as f64;
        let mut last_y = dial.center.y + h;
        for i in 1..=self.rings {
            let r = dial.radius * (i as f32 / self.rings as f32);
            grid.move_to(dial.at(start, r));
            for k in 1..=144 {
                grid.line_to(dial.at(start + sweep * k as f64 / 144., r));
            }
            let y = dial.center.y - r;
            if y + h <= last_y && dial.radius > h * 3. {
                let label = shape(
                    tick_text(lo + ring_step * i as f64, ring_step),
                    p.muted,
                    font,
                    window,
                    cx,
                );
                let at = if dial.half {
                    point(dial.center.x - label.width() - px(4.), y + px(1.))
                } else {
                    point(
                        dial.center.x - label.width() - px(4.),
                        dial.center.y + r - h,
                    )
                };
                if label.width() < dial.radius * 0.65 {
                    draw(&label, at, font, window, cx);
                }
                last_y = y;
            }
        }
        let gap = theme::pt(font, cx) * 1.55;
        let count = self.spokes + usize::from(self.half);
        let mut labels = Vec::<Bounds<Pixels>>::new();
        for i in 0..count {
            let a = start + sweep * i as f64 / self.spokes as f64;
            grid.move_to(dial.center);
            grid.line_to(dial.at(a, dial.radius));
            let label = shape(
                format!("{}°", tick_text(a, sweep / self.spokes as f64)),
                p.ink_2,
                font,
                window,
                cx,
            );
            let mid = dial.at(a, dial.radius + gap);
            let at = mid - point(label.width() * 0.5, h * 0.5);
            let rect = Bounds::new(at, size(label.width() + px(3.), h));
            if !labels.iter().any(|prev| prev.intersects(&rect)) {
                draw(&label, at, font, window, cx);
                labels.push(rect);
            }
        }
        if let Ok(path) = grid.build() {
            window.paint_path(
                path,
                Rgba {
                    a: p.graticule.a.max(0.12),
                    ..p.graticule
                },
            );
        }
    }

    fn paint(
        &self,
        bounds: Bounds<Pixels>,
        dial: Dial,
        state: &State,
        window: &mut Window,
        cx: &mut App,
    ) {
        let p = pal(cx);
        self.draw_grid(dial, window, cx);
        let hover = state
            .hover
            .filter(|_| self.interactive)
            .and_then(|at| Some((at, dial.angle(at)?)));
        let bearing = hover
            .map(|(_, a)| a)
            .or(self.selected)
            .filter(|a| !self.half || a.abs() <= 90.);
        if let Some(angle) = bearing {
            let mut ray = PathBuilder::stroke(px(1.5));
            ray.move_to(dial.center);
            ray.line_to(dial.at(angle, dial.radius));
            if let Ok(path) = ray.build() {
                window.paint_path(path, p.hold_line);
            }
        }
        let mut rows = Vec::new();
        let mut any = false;
        for (i, series) in self.series.iter().enumerate() {
            if self.interactive && state.hidden.contains(&series.name) {
                continue;
            }
            let color = self.color(i, cx);
            let style = series.style;
            let mut path = PathBuilder::stroke(px(style.width));
            if let Some([d, g]) = style.line.dashes(style.width) {
                path = path.dash_array(&[px(d), px(g)]);
            }
            let mut connected = false;
            let mut nearest: Option<(f64, f64, Point<Pixels>)> = None;
            let marker = series.marker.or_else(|| {
                (style.kind == SeriesKind::Points)
                    .then_some((MarkerShape::Circle, style.width + 1.))
            });
            for j in 0..series.len() {
                let [angle, v] = match &series.data {
                    Data::Points(points, _) => points[j],
                    Data::Signal(signal) => [signal.x(j), signal.samples()[j] as f64],
                    Data::Spectrogram(..) => break,
                };
                if !v.is_finite() || !angle.is_finite() || (self.half && angle.abs() > 90.) {
                    connected = false;
                    continue;
                }
                let at = dial.at(angle, self.radius(v, dial));
                any = true;
                if style.kind != SeriesKind::Points {
                    if connected {
                        path.line_to(at);
                    } else {
                        path.move_to(at);
                    }
                    connected = true;
                }
                if let Some((glyph, r)) = marker {
                    glyph.paint(at, r, color, window);
                }
                if let Some(a) = bearing {
                    let distance = angular_distance(angle, a);
                    if nearest.is_none_or(|(d, _, _)| distance < d) {
                        nearest = Some((distance, v, at));
                    }
                }
            }
            if style.kind != SeriesKind::Points {
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
            if let Some((_, v, at)) = nearest {
                disc(at, 5.5, fade(color, 0.35), window);
                disc(at, 3., color, window);
                rows.push((
                    color,
                    series.name.clone(),
                    format!("{} {}", self.label(v), self.unit),
                ));
            }
        }
        if !any {
            let label = shape("No data", p.muted, theme::TEXT_CAPTION, window, cx);
            draw(
                &label,
                bounds.center() - point(label.width() * 0.5, px(7.)),
                theme::TEXT_CAPTION,
                window,
                cx,
            );
        } else if let Some((at, a)) = hover {
            Frame::readout(
                bounds,
                at,
                format!("{a:.1}°"),
                rows,
                theme::TEXT_CAPTION,
                window,
                cx,
            );
        }
    }
}

fn angular_distance(a: f64, b: f64) -> f64 {
    let delta = (a - b).rem_euclid(360.);
    delta.min(360. - delta)
}

impl RenderOnce for PolarPlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let state =
            window.use_keyed_state(super::part(&self.id, "polar"), cx, |_, _| State::default());
        let mut root = div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(4.))
            .map(|d| match self.height {
                Some(h) => d.h(px(h)).flex_shrink_0(),
                None => d.h_full().min_h(px(60.)),
            });
        if self.legend.unwrap_or(self.series.len() > 1) {
            let mut legend = div().flex().flex_wrap().gap_x(px(10.)).justify_center();
            for (i, s) in self.series.iter().enumerate() {
                let toggle = state.clone();
                let name = s.name.clone();
                let off = self.interactive && state.read(cx).hidden.contains(&name);
                let color = self.color(i, cx);
                let entry = div()
                    .id(ElementId::NamedChild(
                        std::sync::Arc::new(self.id.clone()),
                        format!("legend-{i}").into(),
                    ))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(4.))
                    .text_size(theme::pt(theme::TEXT_CAPTION, cx))
                    .text_color(if off { p.faint } else { p.ink_2 })
                    .child(div().w(px(12.)).h(px(3.)).bg(if off {
                        fade(color, 0.3)
                    } else {
                        color
                    }))
                    .child(name.clone())
                    .when(self.interactive, |d| {
                        d.cursor_pointer()
                            .key_stop(cx)
                            .mark(Mark::button(name.clone()).selected(!off))
                            .on_click(move |_, _, cx| {
                                toggle.update(cx, |s, cx| {
                                    if s.hidden.contains(&name) {
                                        s.hidden.retain(|n| n != &name);
                                    } else {
                                        s.hidden.push(name.clone());
                                    }
                                    cx.notify();
                                })
                            })
                    });
                legend = legend.child(entry);
            }
            root = root.child(legend);
        }
        let geometry = Rc::new(Cell::new(None::<Dial>));
        let mut mark = Mark::group(self.id.to_string());
        if let Some(a) = self.selected {
            mark = mark.value(format!("{a:.1}°")).numeric(a);
        }
        let mut area = div()
            .id(self.id.clone())
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .skin(Skin::new(px(6.)).fill(p.plot_bg), cx)
            .mark(mark);
        if self.interactive {
            let (moving, exiting) = (state.clone(), state.clone());
            area = area
                .on_mouse_move(move |e, _, cx| {
                    moving.update(cx, |s, cx| {
                        s.hover = Some(e.position);
                        cx.notify();
                    })
                })
                .on_hover(move |inside, _, cx| {
                    if !inside {
                        exiting.update(cx, |s, cx| {
                            s.hover = None;
                            cx.notify();
                        })
                    }
                });
            if let Some(pick) = self.pick.clone() {
                let (pointer, dial, selected, half) = (
                    pick.clone(),
                    geometry.clone(),
                    self.selected.unwrap_or(0.),
                    self.half,
                );
                area = area
                    .key_stop(cx)
                    .cursor_crosshair()
                    .on_mouse_down(MouseButton::Left, move |e, w, cx| {
                        if let Some(a) = dial.get().and_then(|d| d.angle(e.position)) {
                            pointer(a, w, cx);
                        }
                    })
                    .on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers.modified() {
                            return;
                        }
                        let delta = match e.keystroke.key.as_str() {
                            "left" => -1.,
                            "right" => 1.,
                            _ => return,
                        };
                        let next = selected + delta;
                        cx.stop_propagation();
                        pick(
                            if half {
                                next.clamp(-90., 90.)
                            } else {
                                next.rem_euclid(360.)
                            },
                            w,
                            cx,
                        );
                    });
            }
        }
        root.child(
            area.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        let dial =
                            Dial::layout(bounds, self.half, theme::pt(theme::TEXT_CAPTION, cx));
                        geometry.set(dial);
                        if let Some(dial) = dial {
                            self.paint(bounds, dial, &state.read(cx).clone(), window, cx);
                        }
                    },
                )
                .size_full(),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn bearings_round_trip_and_wrap_at_north() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(480.), px(300.)));
        let mut dial = Dial::layout(bounds, false, px(11.)).unwrap();
        for a in [0., 45., 90., 180., 270., 359.] {
            let bearing = dial.angle(dial.at(a, dial.radius)).unwrap();
            assert!(angular_distance(a, bearing) < 1e-4);
        }
        assert_eq!(angular_distance(359., -2.), 1.);
        assert_eq!(dial.angle(dial.center), None);
        assert_eq!(dial.angle(dial.at(0., dial.radius * 2.)), None);
        dial.half = true;
        assert_eq!(dial.angle(dial.at(180., dial.radius)), None);
        assert_eq!(dial.angle(dial.at(-90., dial.radius)), Some(-90.));
        let polar = PolarPlot::new("angle").radial_range(-40., 0.);
        assert_eq!(polar.radius(-20., dial), dial.radius * 0.5);
        assert_eq!(polar.radius(-50., dial), px(0.));
        assert_eq!(polar.radius(10., dial), dial.radius);
    }
}
