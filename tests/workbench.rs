use gpui_glass::prelude::*;

#[test]
fn measurements_snap_reverse_and_skip_gaps() {
    let s = Series::samples("v", 0., 0.5, &[3., f64::NAN, 4.]);
    let m = s.measure([1.1, 0.1]).unwrap();
    assert_eq!(m.delta, [-1., -1.]);
    assert_eq!(m.frequency, Some(1.));
    assert_eq!(m.slope, Some(1.));
    assert!((m.rms - 12.5f64.sqrt()).abs() < 1e-10);
    let m = s.measure([0., 0.]).unwrap();
    assert_eq!((m.frequency, m.slope), (None, None));
    assert!(s.measure([0., 0.5]).is_none());
    assert!(Series::new("empty", []).measure([1., 2.]).is_none());
}

#[test]
fn typed_wires_replace_atomically_and_refuse_cycles() {
    let mut g = NodeGraph::new(vec![
        Node::new("a", [0., 0.]).input("v").output("v"),
        Node::new("b", [1., 1.]).input("v").output("v"),
        Node::new("c", [0., 1.]).output("t").output("v"),
    ]);
    assert!(g.connect((0, 0), (1, 0)));
    assert!(!g.connect((1, 0), (0, 0)));
    assert!(!g.connect((2, 0), (1, 0)));
    assert!(!g.connect((9, 0), (1, 0)));
    assert_eq!(g.connections()[0].from, (0, 0));
    assert!(g.connect((2, 1), (1, 0)));
    assert_eq!(g.connections().len(), 1);
    assert!(g.disconnect((1, 0)));
    assert!(g.connections().is_empty());
}

#[test]
fn interpolation_keeps_knots() {
    let knots = vec![Knot::new(0., 0.), Knot::new(0.5, 1.), Knot::new(1., 0.)];
    let mut curve = Curve::new(knots, Interpolation::Linear).unwrap();
    assert_eq!(curve.sample(0.125), 0.25);
    curve.interpolation = Interpolation::Bezier;
    assert_eq!(curve.sample(0.125), 0.15625);
    curve.interpolation = Interpolation::Spline;
    assert_eq!(curve.sample(0.25), 0.625);
    assert_eq!(curve.sample(0.5), 1.);
    assert!(Curve::new(vec![Knot::new(0., 0.); 2], Interpolation::Linear).is_none());
}

#[cfg(feature = "test-support")]
mod ui {
    use super::*;
    use gpui_glass::{
        feedback::Tone,
        table::{Cell, CellEdit},
    };
    use std::time::Duration;

    #[gpui_kit::test]
    fn log_evicts_matching_rows_and_filters_new_ones(cx: &mut TestAppContext) {
        let log = cx.new(|_| LogConsole::new(2));
        log.update(cx, |l, cx| {
            l.push(LogLevel::Error, "Stop", cx);
            l.push(LogLevel::Info, "stop", cx);
            l.filter("STOP".into(), LogLevel::Warn, cx);
            assert_eq!(l.matching(), 1);
            l.push(LogLevel::Warn, "go", cx);
            assert_eq!(l.matching(), 0);
            l.push(LogLevel::Warn, "STOP!", cx);
            assert_eq!(l.matching(), 1);
            l.clear(cx);
            assert_eq!(l.matching(), 0);
        });
    }

    #[gpui_kit::test]
    fn timers_only_dismiss_their_own_toast(cx: &mut TestAppContext) {
        let stack = cx.new(|_| ToastStack::default());
        let (a, b) = stack.update(cx, |s, cx| {
            (
                s.push(Toast::new("temp", Tone::Good), cx),
                s.push(Toast::new("stay", Tone::Warn).timeout(None), cx),
            )
        });
        cx.run_until_parked();
        cx.background_executor.advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        stack.update(cx, |s, cx| {
            assert!(!s.contains(a));
            s.set_progress(a, 0.5, cx);
            assert!(s.contains(b));
            s.dismiss(b, cx);
            assert!(!s.contains(b));
        });
    }

    #[derive(Default)]
    struct View {
        edits: Vec<CellEdit>,
        band: [f64; 2],
        graph: NodeGraph,
    }
    impl Render for View {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(500.))
                .flex()
                .flex_col()
                .child(
                    Table::new("sheet")
                        .column(Column::new("A").sortable())
                        .column(Column::new("B"))
                        .rows(3, |r, c| Cell::text(format!("{r}{c}")))
                        .editable(cx.bind(|s, v| s.edits = v)),
                )
                .child(
                    RangeSlider::new(
                        "range",
                        "Range",
                        self.band,
                        SliderSpec::new(0., 100., |v| v.to_string()).step(1.),
                    )
                    .on_change(cx.bind(|s, v| s.band = v)),
                )
                .child(NodeEditor::new(
                    "graph",
                    &self.graph,
                    cx.bind(|s, v| s.graph = v),
                ))
        }
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<View>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (v, cx) = cx.add_window_view(|_, _| View {
            band: [20., 80.],
            graph: NodeGraph::new(vec![
                Node::new("a", [0., 0.]).output("v"),
                Node::new("b", [1., 0.]).input("v"),
            ]),
            ..Default::default()
        });
        cx.run_until_parked();
        (v, cx)
    }
    #[gpui_kit::test]
    fn grid_pastes_clipped_tsv_and_commits_inline(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        cx.simulate_click(point(px(40.), px(46.)), Modifiers::none());
        cx.simulate_keystrokes("shift-right shift-down ctrl-c");
        assert_eq!(
            cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
                .as_deref(),
            Some("00\t01\n10\t11")
        );
        cx.update(|_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("a\tb\tc\r\nd\t\r\n".into()))
        });
        cx.simulate_keystrokes("ctrl-v");
        let edits = v.read_with(cx, |s, _| s.edits.clone());
        assert_eq!(edits.len(), 4);
        assert_eq!(
            edits[3],
            CellEdit {
                row: 1,
                column: 1,
                text: String::new()
            }
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_input("test");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            v.read_with(cx, |s, _| s.edits.clone()),
            [CellEdit {
                row: 1,
                column: 1,
                text: "test".into()
            }]
        );
    }
    #[gpui_kit::test]
    fn drag_range_and_wire(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        let drag = |cx: &mut VisualTestContext, a, b| {
            cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_move(b, Some(MouseButton::Left), Modifiers::none());
            cx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
        };
        let b = cx.debug_bounds("range-slider").unwrap();
        drag(
            cx,
            point(px(105.), b.bottom() - px(12.)),
            point(px(250.), b.bottom() - px(12.)),
        );
        assert_eq!(v.read_with(cx, |s, _| s.band), [50., 80.]);
        let b = cx.debug_bounds("node-editor").unwrap();
        drag(
            cx,
            b.origin + point(px(139.), px(50.)),
            b.origin + point(px(361.), px(50.)),
        );
        assert_eq!(v.read_with(cx, |s, _| s.graph.connections().len()), 1);
    }
}
