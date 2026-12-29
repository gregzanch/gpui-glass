//! Run with `cargo run --example workbench`.
mod common;
use gpui_glass::{feedback::Tone, plot::PlotState, prelude::*, table::Cell};
use std::rc::Rc;

struct Bench {
    shot: common::Shot,
    image: std::sync::Arc<RenderImage>,
    trace: Series,
    plot: Entity<PlotState>,
    cursors: [f64; 2],
    band: [f64; 2],
    graph: NodeGraph,
    curve: Curve,
    timeline: Timeline,
    log: Entity<LogConsole>,
    notifications: Entity<ToastStack>,
    channels: Vec<usize>,
    rows: Rc<Vec<[String; 3]>>,
}
impl Bench {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut graph = NodeGraph::new(vec![
            Node::new("Source", [0., 0.2]).output("audio"),
            Node::new("Band pass", [0.5, 0.74])
                .input("audio")
                .output("audio"),
            Node::new("Monitor", [1., 0.2]).input("audio").input("gate"),
        ]);
        graph.connect((0, 0), (1, 0));
        graph.connect((1, 0), (2, 0));
        let mut timeline = Timeline::new(
            10.,
            vec![
                Track::new("Input")
                    .region("Sweep", 0., 4.)
                    .region("Impulse", 5., 8.)
                    .keys([1., 3., 6.]),
                Track::new("Output")
                    .region("Record", 1., 9.)
                    .keys([2., 4.5, 7.]),
            ],
        )
        .unwrap()
        .snap(0.25);
        timeline.seek(3.5);
        let log = cx.new(|cx| {
            let mut log = LogConsole::new(2000);
            for i in 1..=120 {
                log.push(LogLevel::Info, format!("Processed block {i}"), cx);
            }
            log.push(LogLevel::Warn, "Input near clipping", cx);
            log.push(LogLevel::Error, "Monitor disconnected", cx);
            log.push(LogLevel::Info, "Monitor online", cx);
            log
        });
        Self {
            shot: Default::default(),
            image: common::backdrop(),
            plot: cx.new(|_| PlotState::default()),
            trace: Series::new(
                "Input",
                (0..=1000).map(|i| {
                    let x = i as f64 / 1000.;
                    [x, (x * 50.).sin() * (x * 7.).cos()]
                }),
            ),
            cursors: [0.28, 0.64],
            band: [80., 6000.],
            graph,
            timeline,
            log,
            curve: Curve::new(
                vec![
                    Knot::new(0., 0.),
                    Knot::new(0.3, 0.7),
                    Knot::new(0.65, 0.45),
                    Knot::new(1., 1.),
                ],
                Interpolation::Bezier,
            )
            .unwrap(),
            notifications: cx.new(|_| ToastStack::default()),
            channels: vec![0, 1],
            rows: Rc::new(
                (1..=20)
                    .map(|i| {
                        [
                            format!("CH {i:02}"),
                            format!("{}", i * 250),
                            format!("-{} dB", i * 2),
                        ]
                    })
                    .collect(),
            ),
        }
    }
}
impl Render for Bench {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(w, cx);
        let column = || div().flex().flex_col().gap(px(8.)).w_full();
        let signals = column()
            .child(
                Plot::new("trace")
                    .state(&self.plot)
                    .series(self.trace.clone())
                    .height(200.)
                    .cursors(
                        MeasurementCursors::new(&self.trace, self.cursors)
                            .on_change(cx.bind(|s, v| s.cursors = v)),
                    ),
            )
            .child(PlotNavigator::new("overview", &self.trace, &self.plot))
            .child(
                RangeSlider::new(
                    "band",
                    "Passband",
                    self.band,
                    SliderSpec::new(20., 20000., |v| format!("{v:.0} Hz")).log(),
                )
                .on_change(cx.bind(|s, v| s.band = v)),
            )
            .child(TimelineEditor::new(
                "timeline",
                &self.timeline,
                cx.bind(|s, v| s.timeline = v),
            ))
            .child(NodeEditor::new("graph", &self.graph, cx.bind(|s, v| s.graph = v)).height(148.));
        let rows = self.rows.clone();
        let stack = self.notifications.clone();
        let log = self.log.clone();
        let output = column()
            .child(
                Segmented::new(
                    "mode",
                    self.curve.interpolation,
                    &[
                        (Interpolation::Linear, "Linear"),
                        (Interpolation::Spline, "Spline"),
                        (Interpolation::Bezier, "Bézier"),
                    ],
                )
                .on_change(cx.bind(|s, v| s.curve.interpolation = v)),
            )
            .child(CurveEditor::new("curve", &self.curve, cx.bind(|s, v| s.curve = v)).height(140.))
            .child(MultiSelect::new(
                "channels",
                "Channels",
                ["Left", "Right", "Center", "Sub", "Rear"],
                &self.channels,
                cx.bind(|s, v| s.channels = v),
            ))
            .child(
                Table::new("levels")
                    .column(Column::new("Channel").sortable())
                    .column(Column::new("Hz"))
                    .column(Column::new("Level"))
                    .rows(rows.len(), move |r, c| Cell::text(rows[r][c].clone()))
                    .height(162.)
                    .editable(cx.bind(|s, edits: Vec<gpui_glass::table::CellEdit>| {
                        for edit in edits {
                            Rc::make_mut(&mut s.rows)[edit.row][edit.column] = edit.text;
                        }
                    })),
            )
            .child(div().h(px(188.)).flex_none().child(self.log.clone()))
            .child(widgets::chip_button(
                "run",
                "Test notification",
                move |_, cx| {
                    let log = log.clone();
                    stack.update(cx, |s, cx| {
                        s.push(
                            Toast::new("Rendering", Tone::Accent).progress(0.62).action(
                                "Cancel",
                                move |_, cx| {
                                    log.update(cx, |l, cx| {
                                        l.push(LogLevel::Warn, "Render cancelled", cx)
                                    })
                                },
                            ),
                            cx,
                        )
                    });
                },
                cx,
            ));
        app::root(cx)
            .child(common::scene(self.image.clone(), common::PICTURE))
            .child(
                Layout::row("bench")
                    .child(
                        Section::new("signals")
                            .title("Signal path")
                            .content(signals),
                    )
                    .child(Section::new("output").title("Output").content(output)),
            )
            .child(self.notifications.clone())
    }
}
fn main() {
    common::run(
        "gpui-glass: workbench",
        [1200., 810.],
        Assets::new(),
        |_| {},
        |_, cx| Bench::new(cx),
    );
}
