//! A bearing selected on the polar plot follows the same data across three views.
//! Run with `cargo run --example scientific`.
mod common;

use std::sync::Arc;

use gpui_glass::plot::{Band, MarkerShape, Span};
use gpui_glass::prelude::*;

struct Survey {
    shot: common::Shot,
    backdrop: Arc<RenderImage>,
    angle: f64,
    half: bool,
    histogram: bool,
    field: Heatmap,
}

// Synthetic directional response. The ridge turns as the frequency rises.
fn level(angle: f64, frequency: f64) -> f64 {
    let t = (angle - 28. * (frequency * 0.8).sin()).to_radians();
    let power = (0.5 + 0.5 * t.cos()).powf(3. + frequency)
        * (0.03 + 0.97 * (t * (1.8 + frequency)).cos().powi(2));
    10. * power.max(0.0001).log10()
}

impl Survey {
    fn new() -> Self {
        let values: Vec<_> = (0..180)
            .flat_map(|row| {
                let f = (row as f64 + 0.5) / 30.;
                (0..360).map(move |i| level(i as f64 - 179.5, f))
            })
            .collect();
        let field = Heatmap::new([-180., 180.], [0., 6.], 360, values)
            .expect("complete rows")
            .color_scale(
                ColorScale::new([-40., 0.], Gradient::preset(GradientPreset::Magma))
                    .expect("fixed limits")
                    .unit("dB"),
            );
        Self {
            shot: common::Shot::default(),
            backdrop: common::backdrop(),
            angle: 25.,
            half: false,
            histogram: false,
            field,
        }
    }

    fn bearings(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut polar = PolarPlot::new("direction")
            .fill()
            .unit("dB")
            .radial_range(-40., 0.)
            .selected(self.angle)
            .on_pick(cx.bind(|s, a| s.angle = if a > 180. { a - 360. } else { a }));
        if self.half {
            polar = polar.semicircle().grid(4, 6);
        }
        for f in [1., 3.] {
            polar = polar.series(
                Series::new(
                    format!("{f} kHz"),
                    (-180..=180).map(|a| [a as f64, level(a as f64, f)]),
                )
                .width(2.),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        Segmented::new("arc", self.half, &[(false, "360°"), (true, "180°")])
                            .on_change(cx.bind(|s, half| {
                                s.half = half;
                                if half {
                                    s.angle = s.angle.clamp(-90., 90.);
                                }
                            })),
                    )
                    .child(widgets::caption("Pick a bearing", cx).flex_shrink_0()),
            )
            .child(div().min_h(px(0.)).flex_1().child(polar))
    }

    fn map(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(MetricTile::new("Bearing", format!("{:+.1}°", self.angle)))
                    .child(
                        MetricTile::new("1 kHz (dB)", format!("{:.1}", level(self.angle, 1.)))
                            .color(accent(cx)),
                    )
                    .child(
                        MetricTile::new("3 kHz (dB)", format!("{:.1}", level(self.angle, 3.)))
                            .color(pal(cx).live),
                    ),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    Plot::new("field")
                        .heatmap("Level", &self.field)
                        .x_label("Bearing (°)")
                        .y_label("Frequency (kHz)")
                        .marker_x(self.angle, "")
                        .fill(),
                ),
            )
            .child(self.field.scale().clone())
    }

    fn envelope(&self, cx: &App) -> Plot {
        let samples = (0..=120).map(|n| {
            let f = n as f64 / 20.;
            let v = level(self.angle, f);
            let error = 1. + f * 0.35;
            [f, v - error, v + error]
        });
        Plot::new("response")
            .fill()
            .x_label("Frequency (kHz)")
            .y_label("Level (dB)")
            .x_range(0., 6.)
            .span(Span::x(2., 3.5, "Passband").color(pal(cx).live))
            .band(Band::new(samples))
            .series(Series::new(
                "Model",
                (0..=300).map(|n| {
                    let f = n as f64 / 50.;
                    [f, level(self.angle, f)]
                }),
            ))
            .series(
                Series::new(
                    "Samples",
                    (0..=15).map(|i| {
                        let f = i as f64 * 0.4;
                        [f, level(self.angle, f) + (f * 4.).sin()]
                    }),
                )
                .points()
                .markers(MarkerShape::Diamond, 4.),
            )
    }

    fn distribution(&self, cx: &Context<Self>) -> impl IntoElement {
        let samples: Vec<_> = (0..36)
            .map(|i| [i as f64 * 10. - 180., level(i as f64 * 10. - 180., 3.)])
            .collect();
        let plot = if self.histogram {
            let values: Vec<_> = samples.iter().map(|s| s[1]).collect();
            Plot::new("histogram")
                .x_label("Level (dB)")
                .y_label("Count")
                .series(
                    Series::histogram("Count", &values, [-40., 0.], 16)
                        .expect("valid bins")
                        .color(pal(cx).blue),
                )
        } else {
            Plot::new("stems")
                .x_label("Bearing (°)")
                .y_label("Level (dB)")
                .y_range(-42., 2.)
                .series(
                    Series::new("Samples", samples)
                        .stems(-40.)
                        .markers(MarkerShape::Circle, 3.)
                        .color(pal(cx).live),
                )
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                Segmented::new(
                    "distribution",
                    self.histogram,
                    &[(false, "Stems"), (true, "Histogram")],
                )
                .on_change(cx.bind(|s, v| s.histogram = v)),
            )
            .child(div().flex_1().min_h(px(0.)).child(plot.fill()))
    }
}

impl Render for Survey {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let layout = Layout::column("survey")
            .child(
                Layout::row("top")
                    .child(
                        Section::new("polar")
                            .title("Directivity")
                            .no_scroll()
                            .content(self.bearings(cx)),
                    )
                    .child(
                        Section::new("map")
                            .title("Response map")
                            .no_scroll()
                            .content(self.map(cx)),
                    ),
            )
            .child(
                Layout::row("bottom")
                    .size(
                        (window_frame::content(window, cx).size.height.as_f32() * 0.38)
                            .clamp(225., 340.),
                    )
                    .child(
                        Section::new("envelope")
                            .title("Selected bearing")
                            .no_scroll()
                            .content(self.envelope(cx)),
                    )
                    .child(
                        Section::new("distribution")
                            .title("Samples at 3 kHz")
                            .no_scroll()
                            .content(self.distribution(cx)),
                    ),
            );
        app::root(cx)
            .child(common::scene(self.backdrop.clone(), common::PICTURE))
            .child(layout)
    }
}

fn main() {
    common::run(
        "gpui-glass: scientific plots",
        [1120., 790.],
        Assets::new(),
        |_| {},
        |_, _| Survey::new(),
    );
}
