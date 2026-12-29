//! The plot, driven through the crate's public API with a simulated
//! pointer and keys in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test plot
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use gpui_glass::plot::{
    Annotation, AxisLink, AxisScale, Band, Heatmap, MarkerShape, Plot, PlotEditor, PlotMap,
    PlotState, PlotZoom, PolarPlot, Series, Signal, Span, Waveform, PLOT_EDITOR, PLOT_LOCK,
};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

/// A window with one plot over 0 to 10 on both axes, whose state the test
/// owns and whose layout and zoom reports it keeps.
struct Lab {
    state: Entity<PlotState>,
    map: Rc<RefCell<Option<PlotMap>>>,
    zooms: Rc<RefCell<Vec<PlotZoom>>>,
    setup: fn(Plot) -> Plot,
}

/// A level line at 5.
fn flat() -> Series {
    Series::new("Flat", [[0.0, 5.0], [10.0, 5.0]])
}

/// y = x, a sample at every whole x.
fn ramp() -> Series {
    Series::new("Ramp", (0..=10).map(|i| [i as f64, i as f64]))
}

impl Render for Lab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (map, zooms) = (self.map.clone(), self.zooms.clone());
        let plot = Plot::new("lab")
            .state(&self.state)
            .x_range(0.0, 10.0)
            .y_range(0.0, 10.0)
            .height(300.0)
            .on_layout(move |m, _, _| *map.borrow_mut() = Some(*m))
            .on_zoom(move |z, _, _| zooms.borrow_mut().push(z));
        div()
            .size_full()
            .p(px(20.0))
            .child(div().w(px(600.0)).child((self.setup)(plot)))
    }
}

struct Bench<'a> {
    cx: &'a mut VisualTestContext,
    state: Entity<PlotState>,
    map: Rc<RefCell<Option<PlotMap>>>,
    zooms: Rc<RefCell<Vec<PlotZoom>>>,
}

fn lab<'a>(cx: &'a mut TestAppContext, setup: fn(Plot) -> Plot) -> Bench<'a> {
    start(cx);
    let map = Rc::new(RefCell::new(None));
    let zooms = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let (map, zooms) = (map.clone(), zooms.clone());
        move |_, cx| Lab {
            state: cx.new(|_| PlotState::default()),
            map,
            zooms,
            setup,
        }
    });
    let state = view.read_with(cx, |lab, _| lab.state.clone());
    let mut bench = Bench {
        cx,
        state,
        map,
        zooms,
    };
    bench.redraw();
    bench
}

impl Bench<'_> {
    fn redraw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    /// Where the plot put things in the last frame.
    fn map(&mut self) -> PlotMap {
        self.redraw();
        self.map.borrow().expect("the plot drew")
    }

    fn state(&mut self) -> PlotState {
        self.state.read_with(self.cx, |s, _| s.clone())
    }

    fn change(&mut self, f: impl FnOnce(&mut PlotState)) {
        self.state.update(self.cx, |s, cx| {
            f(s);
            cx.notify();
        });
        self.redraw();
    }

    /// Turn the wheel `lines` lines (up is positive) at `at`.
    fn wheel(&mut self, at: Point<Pixels>, lines: f32, modifiers: Modifiers) {
        self.cx.simulate_mouse_move(at, None, modifiers);
        self.cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Lines(point(0.0, lines)),
            modifiers,
            ..Default::default()
        });
        self.redraw();
    }

    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        let none = Modifiers::none();
        self.cx.simulate_mouse_move(from, None, none);
        self.cx.simulate_mouse_down(from, MouseButton::Left, none);
        self.redraw();
        // in two moves, as a hand does
        let half = point((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
        self.cx
            .simulate_mouse_move(half, Some(MouseButton::Left), none);
        self.redraw();
        self.cx
            .simulate_mouse_move(to, Some(MouseButton::Left), none);
        self.redraw();
        self.cx.simulate_mouse_up(to, MouseButton::Left, none);
        self.redraw();
    }

    fn double_click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        for count in [1, 2] {
            self.cx.simulate_event(MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                click_count: count,
                modifiers: Modifiers::none(),
                first_mouse: false,
            });
            self.cx
                .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            self.redraw();
        }
    }

    /// Right click at `at`, then pick from the menu with these keys.
    fn menu(&mut self, at: Point<Pixels>, keys: &str) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.redraw();
        self.cx
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        self.cx
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        self.redraw();
        self.cx.simulate_keystrokes(keys);
        self.redraw();
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * a.abs().max(b.abs()).max(1.0)
}

fn length([lo, hi]: [f64; 2]) -> f64 {
    hi - lo
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::none()
    }
}

fn command() -> Modifiers {
    Modifiers {
        platform: true,
        ..Modifiers::none()
    }
}

#[gpui_kit::test]
fn heatmap_and_overlay_geometry_follow_zoom_and_reset(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| {
        let field = Heatmap::new([0., 10.], [0., 10.], 2, [0., 1., 2., 3.]).unwrap();
        p.heatmap("Level", &field)
            .span(Span::x(4., 1., "Gate"))
            .span(Span::y(-3., 2., "Floor"))
            .band(Band::new([[0., 2., 5.], [6., 1., 4.], [10., 5., 6.]]))
            .series(
                Series::new("Events", [[1., 4.], [5., 9.]])
                    .stems(0.)
                    .markers(MarkerShape::Triangle, 3.),
            )
    });
    let start = b.map();
    let at = start.point([3., 4.]).unwrap();
    b.wheel(at, 3., Modifiers::none());
    assert_ne!(b.map().spans, start.spans);
    assert!((b.map().values(at)[1] - 4.).abs() < 1e-5);
    b.double_click(at);
    assert_eq!(b.map().spans, start.spans);
}

#[gpui_kit::test]
fn polar_selection_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    struct Picker(f64);
    impl Render for Picker {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = cx.entity();
            div().w(px(400.)).child(
                PolarPlot::new("bearing")
                    .height(300.)
                    .series(Series::new("A", [[0., 1.], [90., 0.5]]))
                    .selected(self.0)
                    .on_pick(move |angle, _, cx| {
                        view.update(cx, |s, cx| {
                            s.0 = angle;
                            cx.notify();
                        })
                    }),
            )
        }
    }
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Picker(0.));
    cx.run_until_parked();
    cx.simulate_click(point(px(275.), px(150.)), Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.0), 90.);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.0), 90.);
    // The test window has no app root to dispatch Tab.
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("left");
    assert_eq!(view.read_with(cx, |s, _| s.0), 89.);
}

#[gpui_kit::test]
fn the_plot_lays_its_axes_out_as_asked(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let map = b.map();
    assert_eq!(map.shown(0), [0.0, 10.0]);
    assert_eq!(map.shown(1), [0.0, 10.0]);
    // the well is inside the area, with room for the labels left and below
    assert!(map.well.left() > map.bounds.left() && map.well.bottom() < map.bounds.bottom());
    assert!(map.well.size.width > px(400.0) && map.well.size.height > px(200.0));
    // values land where the axes say, y upward
    let middle = map.point([5.0, 5.0]).expect("in range");
    assert!((middle.x - map.well.center().x).abs() < px(0.01));
    assert!((middle.y - map.well.center().y).abs() < px(0.01));
    let corner = map.point([0.0, 10.0]).expect("in range");
    assert!((corner.x - map.well.left()).abs() < px(0.01));
    assert!((corner.y - map.well.top()).abs() < px(0.01));
    assert_eq!(b.state(), PlotState::default(), "drawing changes nothing");
}

#[gpui_kit::test]
fn the_wheel_zooms_both_axes_about_the_pointer(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let at = b.map().point([2.5, 7.5]).expect("in range");
    // a notch of the wheel: three lines up
    b.wheel(at, 3.0, Modifiers::none());
    let map = b.map();
    let [x, y] = map.values(at);
    assert!(
        close(x, 2.5) && close(y, 7.5),
        "the point under the pointer stays: {x}, {y}"
    );
    let closer = 1.0022f64.powf(-48.0);
    assert!(close(length(map.shown(0)), 10.0 * closer));
    assert!(close(length(map.shown(1)), 10.0 * closer));
    // the app heard it, in the data's units
    let zoom = b.state().zoom();
    assert_eq!(b.zooms.borrow().as_slice(), [zoom]);
    assert_eq!(
        zoom.x.map(length).map(|l| close(l, 10.0 * closer)),
        Some(true)
    );
    // and down again is further away
    b.wheel(at, -3.0, Modifiers::none());
    assert!(close(length(b.map().shown(0)), 10.0));
    // Cmd (or Ctrl) and the wheel zooms too
    b.wheel(at, 3.0, command());
    assert!(close(length(b.map().shown(0)), 10.0 * closer));
}

#[gpui_kit::test]
fn over_an_axis_the_wheel_is_that_axis_alone(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let map = b.map();
    let on_x = map.x_axis().center();
    let on_y = map.y_axis().center();

    // Shift and the wheel pans the axis: same length, moved
    b.wheel(on_x, 3.0, shift());
    let s = b.state();
    let x = s.x.span.expect("x moved");
    assert!(close(length(x), 10.0));
    assert!(x[0] < 0.0, "scrolling up brings earlier x in: {x:?}");
    assert_eq!(s.y.span, None, "y is left alone");

    // Cmd and the wheel scales it, about the pointer
    b.wheel(on_x, 3.0, command());
    let s = b.state();
    let zoomed = s.x.span.expect("x zoomed");
    assert!(length(zoomed) < 10.0);
    assert!(close((zoomed[0] + zoomed[1]) * 0.5, (x[0] + x[1]) * 0.5));
    assert_eq!(s.y.span, None);

    // the y axis the same, and x stays as it was
    b.wheel(on_y, 3.0, shift());
    let s = b.state();
    let y = s.y.span.expect("y moved");
    assert!(close(length(y), 10.0) && y[0] > 0.0, "{y:?}");
    assert_eq!(s.x.span, Some(zoomed));
    b.wheel(on_y, -3.0, command());
    assert!(length(b.state().y.span.expect("y zoomed")) > 10.0);

    // a double click on an axis fits that axis again
    b.double_click(on_x);
    let s = b.state();
    assert_eq!(s.x.span, None);
    assert!(s.y.span.is_some());
}

#[gpui_kit::test]
fn shift_and_the_wheel_pans_the_plot_along_x(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let at = b.map().well.center();
    b.wheel(at, -3.0, shift());
    let s = b.state();
    let x = s.x.span.expect("x moved");
    assert!(close(length(x), 10.0) && x[0] > 0.0);
    assert_eq!(s.y.span, None);
}

#[gpui_kit::test]
fn a_drag_pans_and_a_double_click_fits_again(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let map = b.map();
    let from = map.point([4.0, 4.0]).expect("in range");
    let to = from + point(px(60.0), px(-30.0));
    b.drag(from, to);
    // the data went with the pointer
    let moved = b.map();
    let [x, y] = moved.values(to);
    assert!(close(x, 4.0) && close(y, 4.0), "{x}, {y}");
    assert!(close(length(moved.shown(0)), 10.0));
    // dragging an axis moves that axis only
    b.double_click(map.well.center());
    assert_eq!(b.state().zoom(), PlotZoom::default());
    let on_x = map.x_axis().center();
    b.drag(on_x, on_x + point(px(50.0), px(0.0)));
    let s = b.state();
    assert!(s.x.span.is_some() && s.y.span.is_none());

    // a double click on the plot puts everything back: zoom and scales
    b.change(|s| s.y.scale = Some(AxisScale::Log));
    b.double_click(map.well.center());
    assert_eq!(b.state(), PlotState::default());
    assert_eq!(b.map().shown(0), [0.0, 10.0]);
}

#[gpui_kit::test]
fn a_locked_axis_keeps_still_under_the_plot(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()).lock_y());
    let map = b.map();
    b.wheel(map.well.center(), 3.0, Modifiers::none());
    let s = b.state();
    assert!(s.x.span.is_some() && s.y.span.is_none());
    b.drag(
        map.well.center(),
        map.well.center() + point(px(40.0), px(40.0)),
    );
    assert_eq!(b.state().y.span, None);
    // its own axis still moves it
    b.wheel(map.y_axis().center(), 3.0, Modifiers::none());
    assert!(b.state().y.span.is_some());
}

#[gpui_kit::test]
fn navigation_lock_guards_the_well_and_both_axes(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(ramp()));
    let none = Modifiers::none();
    let at = b.map().well.center();
    assert!(b.cx.debug_bounds(PLOT_LOCK).is_none());
    b.wheel(at, 3., none);
    let map = b.map();
    let button = b.cx.debug_bounds(PLOT_LOCK).unwrap();
    assert!(map.well.contains(&button.center()));
    assert!(button.right() > map.well.right() - px(10.));
    assert!(button.top() < map.well.top() + px(10.));
    b.cx.simulate_mouse_move(button.center(), None, none);
    b.redraw();
    b.cx.simulate_click(button.center(), none);
    b.cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
    b.redraw();
    assert!(b.state().navigation_locked);
    assert_eq!(b.cx.debug_bounds(PLOT_LOCK), Some(button));
    for pos in [at, map.x_axis().center(), map.y_axis().center()] {
        for modifiers in [none, shift(), command()] {
            b.wheel(pos, 3., modifiers);
        }
        b.drag(pos, pos + point(px(30.), px(30.)));
        b.double_click(pos);
        assert_eq!(b.map().spans, map.spans);
    }
    assert_eq!(b.zooms.borrow().len(), 1);
    b.change(|s| s.annotations.push(Annotation::vertical(5., "Gate")));
    b.drag(at, at + point(px(60.), px(0.)));
    assert!(matches!(&b.state().annotations[0], Annotation::Line(l) if l.value > 5.));
    b.cx.simulate_click(button.center(), none);
    b.cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
    b.redraw();
    assert!(!b.state().navigation_locked);
    assert!(b.cx.debug_bounds(PLOT_LOCK).is_none());
    b.wheel(at, 3., none);
    assert_ne!(b.map().spans, map.spans);
}

#[gpui_kit::test]
fn a_plot_that_only_shows_ignores_the_pointer(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()).interactive(false));
    let map = b.map();
    b.wheel(map.well.center(), 3.0, Modifiers::none());
    assert!(b.cx.debug_bounds(PLOT_LOCK).is_none());
    b.drag(
        map.well.center(),
        map.well.center() + point(px(40.0), px(40.0)),
    );
    b.menu(map.well.center(), "down enter");
    assert_eq!(b.state(), PlotState::default());
}

#[gpui_kit::test]
fn a_right_click_on_a_trace_edits_its_style(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()).series(ramp()));
    let map = b.map();
    // on the level line, away from the ramp
    let on_flat = map.point([2.0, 5.0]).expect("in range");
    b.menu(on_flat, "down enter");
    assert_eq!(
        b.state().editor(),
        Some(&PlotEditor::Trace("Flat".into())),
        "the first thing its menu offers is its style"
    );
    assert!(
        b.cx.debug_bounds(PLOT_EDITOR).is_some(),
        "the panel is drawn"
    );
    // a press on the plot beside the panel closes it and does no more
    let aside = map.point([9.0, 1.0]).expect("in range");
    b.cx.simulate_click(aside, Modifiers::none());
    b.redraw();
    assert_eq!(b.state().editor(), None);
    assert_eq!(b.state().zoom(), PlotZoom::default());

    // the third thing hides the trace
    let on_ramp = map.point([8.0, 8.0]).expect("in range");
    b.menu(on_ramp, "down down down enter");
    assert!(b.state().is_hidden("Ramp"));
    assert!(!b.state().is_hidden("Flat"));
}

#[gpui_kit::test]
fn a_right_click_on_an_axis_switches_its_scale(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(ramp()).x_range(1.0, 100.0));
    let map = b.map();
    assert_eq!(map.scales[0], AxisScale::Linear);
    b.menu(map.x_axis().center(), "down down enter");
    assert_eq!(b.state().x.scale, Some(AxisScale::Log));
    let map = b.map();
    assert_eq!(map.scales, [AxisScale::Log, AxisScale::Linear]);
    // 10 is now half way between 1 and 100
    let ten = map.point([10.0, 5.0]).expect("in range");
    assert!((ten.x - map.well.center().x).abs() < px(0.01));
    // and back
    b.menu(map.x_axis().center(), "down enter");
    assert_eq!(b.state().x.scale, Some(AxisScale::Linear));
}

#[gpui_kit::test]
fn a_right_click_on_the_plot_adds_a_line_to_drag(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    let map = b.map();
    // clear of the level line
    let at = map.point([3.0, 8.5]).expect("in range");
    b.menu(at, "down down enter");
    let s = b.state();
    let [Annotation::Line(line)] = s.annotations.as_slice() else {
        panic!("one line: {:?}", s.annotations)
    };
    assert!(line.vertical && close(line.value, 3.0), "{line:?}");
    assert_eq!(line.label, "3.00", "it is named for where it is");

    // take it by any point of it and move it to 7
    let hold = map.point([3.0, 2.0]).expect("in range");
    let to = map.point([7.0, 4.0]).expect("in range");
    b.drag(hold, to);
    let s = b.state();
    let Annotation::Line(line) = &s.annotations[0] else {
        panic!("a line")
    };
    assert!(close(line.value, 7.0), "{}", line.value);
    assert_eq!(s.zoom(), PlotZoom::default(), "the plot did not pan");

    // a double click on it opens its editor; its menu deletes it
    b.double_click(to);
    assert_eq!(b.state().editor(), Some(&PlotEditor::Annotation(0)));
    b.change(|s| s.close_editor());
    b.menu(to, "down down enter");
    assert!(b.state().annotations.is_empty());
}

#[gpui_kit::test]
fn a_callout_snaps_to_the_trace_it_points_at(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(ramp()));
    b.change(|s| {
        s.annotations = vec![
            Annotation::callout([2.0, 2.0], "here").on_trace("Ramp"),
            Annotation::callout([8.0, 3.0], "free"),
        ]
    });
    let map = b.map();
    let boxed = |s: &PlotState, map: &PlotMap, i: usize| {
        let Annotation::Callout(c) = &s.annotations[i] else {
            panic!("a callout")
        };
        let tip = map.point(c.at).expect("in range");
        (c.at, tip + point(px(c.offset[0]), px(c.offset[1])))
    };
    let (_, middle) = boxed(&b.state(), &map, 0);

    // let go of the tip near x = 6.3, off the line: it lands on the sample
    // at 6
    let from = map.point([2.0, 2.0]).expect("in range");
    let to = map.point([6.3, 5.0]).expect("in range");
    b.drag(from, to);
    let (at, still) = boxed(&b.state(), &map, 0);
    assert_eq!(at, [6.0, 6.0]);
    assert!(
        (still.x - middle.x).abs() < px(0.01) && (still.y - middle.y).abs() < px(0.01),
        "the box stays where it was"
    );

    // the free one's tip goes where the pointer does
    let from = map.point([8.0, 3.0]).expect("in range");
    let to = map.point([9.0, 1.5]).expect("in range");
    b.drag(from, to);
    let (at, _) = boxed(&b.state(), &map, 1);
    assert!(close(at[0], 9.0) && close(at[1], 1.5), "{at:?}");

    // a new callout from the menu, next to the ramp, is the ramp's
    let near = map.point([4.0, 4.0]).expect("in range") + point(px(0.0), px(-16.0));
    b.menu(near, "down enter");
    let s = b.state();
    let Some(Annotation::Callout(c)) = s.annotations.last() else {
        panic!("a callout")
    };
    assert_eq!((c.at, c.trace.as_deref()), ([4.0, 4.0], Some("Ramp")));
    assert_eq!(c.text, "4.00, 4.00");
    assert_eq!(
        s.editor(),
        Some(&PlotEditor::Annotation(2)),
        "ready to be worded"
    );
}

#[gpui_kit::test]
fn the_legend_hides_and_edits_traces(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()).series(ramp()));
    let entry =
        b.cx.debug_bounds("plot-legend-1")
            .expect("two series show a legend");
    b.cx.simulate_click(entry.center(), Modifiers::none());
    b.redraw();
    assert_eq!(b.state().hidden, ["Ramp"]);
    // with only the level line showing, a fitted y axis would hug it; here
    // the range was given, so it stays
    assert_eq!(b.map().shown(1), [0.0, 10.0]);
    b.cx.simulate_click(entry.center(), Modifiers::none());
    b.redraw();
    assert!(b.state().hidden.is_empty());
    // a right click on an entry opens that trace's style
    let entry = b.cx.debug_bounds("plot-legend-0").expect("drawn");
    b.cx.simulate_mouse_down(entry.center(), MouseButton::Right, Modifiers::none());
    b.cx.simulate_mouse_up(entry.center(), MouseButton::Right, Modifiers::none());
    b.redraw();
    assert_eq!(b.state().editor(), Some(&PlotEditor::Trace("Flat".into())));
}

#[gpui_kit::test]
fn a_state_the_app_changes_redraws_the_plot(cx: &mut TestAppContext) {
    let mut b = lab(cx, |p| p.series(flat()));
    assert_eq!(b.map().shown(0), [0.0, 10.0]);
    // no redraw asked for but the state's own notify
    b.state.update(b.cx, |s, cx| {
        s.x.span = Some([2.0, 4.0]);
        cx.notify();
    });
    assert_eq!(b.map().shown(0), [2.0, 4.0]);
    // a span the axis cannot show (nothing at or under zero on a log axis)
    // falls back to the range
    b.change(|s| {
        s.x.scale = Some(AxisScale::Log);
        s.x.span = Some([-5.0, 4.0]);
    });
    let map = b.map();
    assert_eq!(map.scales[0], AxisScale::Log);
    assert!(map.shown(0)[0] > 0.0);
}

/// Two plots on one x axis link.
struct Pair {
    link: Entity<AxisLink>,
    maps: [Rc<RefCell<Option<PlotMap>>>; 2],
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let plot = |id: &'static str, map: &Rc<RefCell<Option<PlotMap>>>| {
            let map = map.clone();
            Plot::new(id)
                .series(ramp())
                .link_x(&self.link)
                .height(200.0)
                .on_layout(move |m, _, _| *map.borrow_mut() = Some(*m))
        };
        div()
            .w(px(600.0))
            .child(plot("upper", &self.maps[0]))
            .child(plot("lower", &self.maps[1]))
    }
}

#[gpui_kit::test]
fn linked_plots_share_their_x_axis(cx: &mut TestAppContext) {
    start(cx);
    let maps: [Rc<RefCell<Option<PlotMap>>>; 2] = Default::default();
    let (view, cx) = cx.add_window_view({
        let maps = maps.clone();
        move |_, cx| Pair {
            link: cx.new(|_| AxisLink::default()),
            maps,
        }
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    };
    draw(cx);
    let upper = maps[0].borrow().expect("drawn");
    let before = maps[1].borrow().expect("drawn").shown(0);
    // zoom the upper one's x axis
    let at = upper.x_axis().center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, 6.0)),
        ..Default::default()
    });
    draw(cx);
    let (upper, lower) = (
        maps[0].borrow().expect("drawn"),
        maps[1].borrow().expect("drawn"),
    );
    assert!(
        length(lower.shown(0)) < length(before),
        "the lower one followed"
    );
    assert_eq!(upper.shown(0), lower.shown(0));
    let span = view.read_with(cx, |pair, cx| pair.link.read(cx).span);
    assert_eq!(span, Some(upper.shown(0)));
    // y is each plot's own
    assert_eq!(upper.shown(1), lower.shown(1));
    // a double click on either fits both again
    let at = lower.well.center();
    for count in [1, 2] {
        cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count: count,
            modifiers: Modifiers::none(),
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(cx);
    }
    assert_eq!(view.read_with(cx, |pair, cx| pair.link.read(cx).span), None);
    assert_eq!(maps[0].borrow().expect("drawn").shown(0), before);
}

/// A waveform of two channels.
struct Tape {
    left: Rc<Signal>,
    right: Rc<Signal>,
}

impl Render for Tape {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.0)).child(
            Waveform::new("tape")
                .channel("L", &self.left)
                .channel("R", &self.right)
                .cursor(0.5),
        )
    }
}

#[gpui_kit::test]
fn a_waveform_draws_from_the_whole_recording_down_to_single_samples(cx: &mut TestAppContext) {
    start(cx);
    let samples = |phase: f32| -> Vec<f32> {
        (0..200_000)
            .map(|i| (i as f32 * 0.01 + phase).sin() * 0.8)
            .collect()
    };
    let (_, cx) = cx.add_window_view(|_, _| Tape {
        left: Rc::new(Signal::from_rate(samples(0.0), 48_000.0)),
        right: Rc::new(Signal::from_rate(samples(1.0), 48_000.0)),
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    };
    draw(cx);
    let lane = cx
        .debug_bounds(gpui_glass::plot::PLOT_AREA)
        .expect("a lane");
    // in, notch by notch, from four seconds to a few samples across; every
    // frame on the way has to draw
    let at = lane.center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    for _ in 0..140 {
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Lines(point(0.0, 3.0)),
            ..Default::default()
        });
        draw(cx);
    }
    // and all the way out again, past the ends of the recording
    for _ in 0..200 {
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Lines(point(0.0, -3.0)),
            ..Default::default()
        });
        draw(cx);
    }
}

/// What the waveform named "tape" says it shows.
fn tape_shows(cx: &mut VisualTestContext) -> String {
    use gpui_kit::test::TestQueryExt;
    cx.update(|window, _| {
        window
            .find_by_label("tape")
            .value()
            .expect("a view")
            .to_string()
    })
}

#[gpui_kit::test]
fn a_right_click_chooses_what_a_waveform_shows(cx: &mut TestAppContext) {
    start(cx);
    let tone = |hz: f32| -> Vec<f32> {
        (0..96_000)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin() * 0.5)
            .collect()
    };
    let (_, cx) = cx.add_window_view(|_, _| Tape {
        left: Rc::new(Signal::from_rate(tone(1_000.0), 48_000.0)),
        // a lane with nothing in it has to draw as well
        right: Rc::new(Signal::from_rate(Vec::new(), 48_000.0)),
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    };
    let menu = |cx: &mut VisualTestContext, at: Point<Pixels>, keys: &str| {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        draw(cx);
        cx.simulate_keystrokes(keys);
        draw(cx);
    };
    draw(cx);
    assert_eq!(tape_shows(cx), "Waveform");
    let lane = cx
        .debug_bounds(gpui_glass::plot::PLOT_AREA)
        .expect("a lane");
    // on the trace, whose own menu follows the views
    menu(cx, lane.center(), "down down enter");
    assert_eq!(tape_shows(cx), "Colored by frequency");
    // from the whole of it to a line through single samples, and back
    for lines in [3.0, -3.0] {
        for _ in 0..90 {
            cx.simulate_event(ScrollEvent {
                position: lane.center(),
                delta: ScrollDelta::Lines(point(0.0, lines)),
                ..Default::default()
            });
            draw(cx);
        }
    }
    menu(cx, lane.center(), "down down down enter");
    assert_eq!(tape_shows(cx), "Spectrogram");

    // every zoom on the way in and out draws, pictures late or not
    for lines in [3.0, -3.0] {
        for _ in 0..60 {
            cx.simulate_event(ScrollEvent {
                position: lane.center(),
                delta: ScrollDelta::Lines(point(0.0, lines)),
                ..Default::default()
            });
            draw(cx);
        }
    }
    // the frequency axis has the plot's own menu: logarithmic
    let axis = point(lane.left() + px(4.0), lane.center().y);
    menu(cx, axis, "down down enter");
    assert_eq!(tape_shows(cx), "Spectrogram");
    // choosing the view on show keeps it; the first one goes back
    menu(cx, lane.center(), "down down down enter");
    assert_eq!(tape_shows(cx), "Spectrogram");
    menu(cx, lane.center(), "down enter");
    assert_eq!(tape_shows(cx), "Waveform");
}

#[gpui_kit::test]
fn every_kind_of_series_draws_on_every_kind_of_axis(cx: &mut TestAppContext) {
    // nothing here can be read back: this is the frames not panicking on
    // empty, single, broken and out-of-range data
    let mut b = lab(cx, |p| {
        let signal = Rc::new(Signal::new(vec![0.5f32; 5000], 0.002));
        p.series(Series::new("Empty", []))
            .series(Series::new("One", [[5.0, 5.0]]))
            .series(
                Series::new("Gap", [[1.0, 1.0], [2.0, f64::NAN], [3.0, 3.0], [4.0, 4.0]]).dashed(),
            )
            .series(Series::new("Below", [[1.0, -4.0], [9.0, 0.0]]).steps())
            .series(ramp().points())
            .series(
                Series::new("Loop", [[2.0, 2.0], [8.0, 8.0], [3.0, 9.0]])
                    .dotted()
                    .width(3.0),
            )
            .series(Series::signal("Signal", &signal).rms(true))
            .marker_x(5.0, "here")
            .marker_y(-100.0, "out of view")
            .annotation(Annotation::callout([5.0, 5.0], "two\nlines"))
    });
    b.redraw();
    for (x, y) in [
        (AxisScale::Log, AxisScale::Linear),
        (AxisScale::Linear, AxisScale::Log),
        (AxisScale::Log, AxisScale::Log),
    ] {
        b.change(|s| {
            s.x.scale = Some(x);
            s.y.scale = Some(y);
        });
        let at = b.map().well.center();
        b.wheel(at, 9.0, Modifiers::none());
        b.wheel(at, -30.0, Modifiers::none());
    }
    // hide everything: no data at all
    b.change(|s| {
        s.reset_view();
        s.hidden = ["Empty", "One", "Gap", "Below", "Ramp", "Loop", "Signal"]
            .map(SharedString::from)
            .to_vec();
    });
    assert_eq!(b.map().shown(0), [0.0, 10.0]);
}
