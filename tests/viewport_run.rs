//! The viewport's gestures and the run loop, driven through the crate's
//! public API with simulated input, frames and time in gpui's headless
//! windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test viewport_run
//! ```

// gpui's test windows need its test-support
#![cfg(feature = "test-support")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_glass::rest::{Rest, IDLE_FRAME, SETTLE};
use gpui_glass::run::{self, Pacer, RunLoop, Steps, MAX_STEPS, TRANSPORT_LABELS};
use gpui_glass::toolbar::{ToolButton, Toolbar};
use gpui_glass::viewport::{Camera, Gesture, Viewport, ORBIT_RATE};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
#[allow(unused_imports)]
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Where the test window puts its viewport: 400 by 300 points.
const LEFT: f32 = 100.0;
const TOP: f32 = 50.0;
const SIZE: [f32; 2] = [400.0, 300.0];
/// The middle of the viewport, in window points.
const MID: [f32; 2] = [LEFT + SIZE[0] / 2.0, TOP + SIZE[1] / 2.0];
/// The side of the square in the viewport's top left corner that an
/// element of the app's covers.
const COVER: f32 = 40.0;

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// A point `dx`, `dy` from the middle of the viewport.
fn mid(dx: f32, dy: f32) -> Point<Pixels> {
    at(MID[0] + dx, MID[1] + dy)
}

/// The bounds a scene was painted in, and where its origin landed.
type Painted = (Bounds<Pixels>, Point<Pixels>);

/// A window with one viewport in it, set up by `setup`.
struct Scene {
    camera: Camera,
    setup: fn(Viewport) -> Viewport,
    /// Left presses that got past the viewport to the window's root.
    presses: Rc<Cell<u32>>,
    /// What the last frame painted.
    drawn: Rc<RefCell<Option<Painted>>>,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (presses, drawn) = (self.presses.clone(), self.drawn.clone());
        let viewport = Viewport::new("view", self.camera)
            .on_change(cx.listener(|scene, camera: &Camera, _, cx| {
                scene.camera = *camera;
                cx.notify();
            }))
            .paint(move |draw, _| {
                let seen = (draw.bounds(), draw.at([0.0; 3]));
                drawn.replace(Some(seen));
                draw.ground(2, 1.0);
                draw.axes(1.0);
                draw.dot([0.0; 3], 3.0, rgb(0xffffff));
            })
            // something of the app's over a corner of the scene
            .child(div().absolute().left_0().top_0().size(px(COVER)).occlude());
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                presses.set(presses.get() + 1)
            })
            .child(
                div()
                    .absolute()
                    .left(px(LEFT))
                    .top(px(TOP))
                    .w(px(SIZE[0]))
                    .h(px(SIZE[1]))
                    .child((self.setup)(viewport)),
            )
    }
}

fn scene(
    camera: Camera,
    setup: fn(Viewport) -> Viewport,
    cx: &mut TestAppContext,
) -> (Entity<Scene>, &mut VisualTestContext) {
    start(cx);
    let (scene, cx) = cx.add_window_view(|_, _| Scene {
        camera,
        setup,
        presses: Rc::default(),
        drawn: Rc::default(),
    });
    cx.run_until_parked();
    (scene, cx)
}

fn camera(scene: &Entity<Scene>, cx: &mut VisualTestContext) -> Camera {
    scene.read_with(cx, |s, _| s.camera)
}

/// Press `button` at `from`, move to each of `to` with it held, and let go
/// at the last.
fn drag(
    cx: &mut VisualTestContext,
    button: MouseButton,
    modifiers: Modifiers,
    from: Point<Pixels>,
    to: &[Point<Pixels>],
) {
    cx.simulate_mouse_move(from, None, modifiers);
    cx.simulate_mouse_down(from, button, modifiers);
    for &p in to {
        cx.simulate_mouse_move(p, button, modifiers);
    }
    cx.simulate_mouse_up(*to.last().unwrap_or(&from), button, modifiers);
}

/// Turn the wheel `lines` lines at `position`: 12 lines double the scale.
fn wheel(cx: &mut VisualTestContext, position: Point<Pixels>, lines: f32) {
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0.0, lines)),
        ..Default::default()
    });
}

const START: Camera = Camera::new(50.0);

#[gpui_kit::test]
fn the_scene_is_painted_through_the_camera_in_the_viewports_bounds(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START.looking_at([1.0, 0.0, 0.0]), |v| v, cx);
    let (bounds, origin) = scene
        .read_with(cx, |s, _| *s.drawn.borrow())
        .expect("painted");
    assert_eq!(bounds.origin, at(LEFT, TOP));
    assert_eq!(bounds.size, size(px(SIZE[0]), px(SIZE[1])));
    // the target is in the middle, so the origin is one unit to its left,
    // turned by the yaw
    let [x, y] = START.looking_at([1.0, 0.0, 0.0]).project([0.0; 3], MID);
    assert!(close(f32::from(origin.x), x) && close(f32::from(origin.y), y));
    assert!(x < MID[0]);
}

#[gpui_kit::test]
fn a_left_drag_orbits_and_goes_on_outside_the_viewport(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v, cx);
    let none = Modifiers::none();
    cx.simulate_mouse_move(mid(0.0, 0.0), None, none);
    cx.simulate_mouse_down(mid(0.0, 0.0), MouseButton::Left, none);
    cx.simulate_mouse_move(mid(50.0, 30.0), MouseButton::Left, none);
    let c = camera(&scene, cx);
    assert!(close(c.yaw, START.yaw + 50.0 * ORBIT_RATE));
    assert!(close(c.pitch, START.pitch + 30.0 * ORBIT_RATE));
    assert_eq!((c.scale, c.target), (START.scale, START.target));
    // past the viewport's right edge, over the bare window
    cx.simulate_mouse_move(mid(300.0, 30.0), MouseButton::Left, none);
    assert!(close(
        camera(&scene, cx).yaw,
        START.yaw + 300.0 * ORBIT_RATE
    ));
    // the viewport took the press: the window's root did not hear it
    assert_eq!(scene.read_with(cx, |s, _| s.presses.get()), 0);
    cx.simulate_mouse_up(mid(300.0, 30.0), MouseButton::Left, none);
    let let_go = camera(&scene, cx);
    cx.simulate_mouse_move(mid(0.0, 0.0), None, none);
    assert_eq!(camera(&scene, cx), let_go, "the drag is over");
}

#[gpui_kit::test]
fn a_drag_ends_when_its_button_came_up_outside_the_window(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v, cx);
    let none = Modifiers::none();
    cx.simulate_mouse_move(mid(0.0, 0.0), None, none);
    cx.simulate_mouse_down(mid(0.0, 0.0), MouseButton::Left, none);
    cx.simulate_mouse_move(mid(10.0, 0.0), MouseButton::Left, none);
    let dragged = camera(&scene, cx);
    // the next move arrives with no button held: no release was seen
    cx.simulate_mouse_move(mid(60.0, 0.0), None, none);
    cx.simulate_mouse_move(mid(90.0, 0.0), MouseButton::Left, none);
    assert_eq!(camera(&scene, cx), dragged);
}

#[gpui_kit::test]
fn shift_the_right_button_and_the_middle_button_do_what_the_table_says(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v, cx);
    let none = Modifiers::none();
    let shift = Modifiers {
        shift: true,
        ..none
    };
    // a pan moves the scene with the pointer: the origin follows the drag
    let origin = |cx: &mut VisualTestContext| {
        let c = camera(&scene, cx);
        (c.project([0.0; 3], MID), c)
    };
    let (before, _) = origin(cx);
    drag(
        cx,
        MouseButton::Left,
        shift,
        mid(0.0, 0.0),
        &[mid(40.0, -25.0)],
    );
    let (after, c) = origin(cx);
    assert!(close(after[0] - before[0], 40.0) && close(after[1] - before[1], -25.0));
    assert_eq!((c.yaw, c.pitch), (START.yaw, START.pitch));

    drag(
        cx,
        MouseButton::Right,
        none,
        mid(0.0, 0.0),
        &[mid(-40.0, 25.0)],
    );
    let (back, _) = origin(cx);
    assert!(close(back[0], before[0]) && close(back[1], before[1]));

    drag(
        cx,
        MouseButton::Middle,
        none,
        mid(0.0, 0.0),
        &[mid(20.0, 0.0)],
    );
    let (_, c) = origin(cx);
    assert!(close(c.yaw, START.yaw + 20.0 * ORBIT_RATE));
}

#[gpui_kit::test]
fn the_wheel_and_a_pinch_zoom_about_the_pointer(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v, cx);
    let pointer = mid(120.0, -60.0);
    let screen = [MID[0] + 120.0, MID[1] - 60.0];
    let under = camera(&scene, cx).unproject(screen, MID);
    wheel(cx, pointer, 12.0);
    let c = camera(&scene, cx);
    assert!(close(c.scale, 100.0));
    let now = c.project(under, MID);
    assert!(close(now[0], screen[0]) && close(now[1], screen[1]));
    // the other way
    wheel(cx, pointer, -12.0);
    assert!(close(camera(&scene, cx).scale, 50.0));

    cx.simulate_event(PinchEvent {
        position: pointer,
        delta: 0.2,
        ..Default::default()
    });
    let c = camera(&scene, cx);
    assert!(close(c.scale, 60.0));
    let now = c.project(under, MID);
    assert!(close(now[0], screen[0]) && close(now[1], screen[1]));

    // outside the viewport the wheel is not its business
    wheel(cx, at(LEFT / 2.0, TOP / 2.0), 12.0);
    assert!(close(camera(&scene, cx).scale, 60.0));
}

#[gpui_kit::test]
fn a_zoom_stops_at_the_scale_range(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v.scale_range(25.0, 80.0), cx);
    wheel(cx, mid(0.0, 0.0), 120.0);
    assert!(close(camera(&scene, cx).scale, 80.0));
    wheel(cx, mid(0.0, 0.0), -1200.0);
    assert!(close(camera(&scene, cx).scale, 25.0));
}

#[gpui_kit::test]
fn a_double_click_goes_home_when_there_is_one(cx: &mut TestAppContext) {
    const HOME: Camera = Camera::new(75.0).turned(1.0, 0.2);
    let double_click = |cx: &mut VisualTestContext| {
        let none = Modifiers::none();
        cx.simulate_click(mid(0.0, 0.0), none);
        cx.simulate_event(MouseDownEvent {
            position: mid(0.0, 0.0),
            modifiers: none,
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_mouse_up(mid(0.0, 0.0), MouseButton::Left, none);
    };
    let (scene, cx) = scene(START, |v| v.home(HOME), cx);
    double_click(cx);
    assert_eq!(camera(&scene, cx), HOME);

    let (scene, cx) = self::scene(START, |v| v, cx);
    double_click(cx);
    assert_eq!(camera(&scene, cx), START);
}

#[gpui_kit::test]
fn a_button_left_to_the_app_reaches_the_app(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v.drag(MouseButton::Left, None), cx);
    drag(
        cx,
        MouseButton::Left,
        Modifiers::none(),
        mid(0.0, 0.0),
        &[mid(50.0, 50.0)],
    );
    assert_eq!(camera(&scene, cx), START);
    assert_eq!(scene.read_with(cx, |s, _| s.presses.get()), 1);
    // the other buttons and the wheel still move the view
    drag(
        cx,
        MouseButton::Middle,
        Modifiers::none(),
        mid(0.0, 0.0),
        &[mid(10.0, 0.0)],
    );
    assert!(close(camera(&scene, cx).yaw, START.yaw + 10.0 * ORBIT_RATE));
}

#[gpui_kit::test]
fn the_left_button_can_be_a_zoom_tool(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v.drag(MouseButton::Left, Gesture::Zoom), cx);
    // 140 points up doubles the scale, about where the press landed
    let press = mid(-80.0, 40.0);
    let screen = [MID[0] - 80.0, MID[1] + 40.0];
    let under = START.unproject(screen, MID);
    drag(
        cx,
        MouseButton::Left,
        Modifiers::none(),
        press,
        &[mid(-80.0, -30.0), mid(-80.0, -100.0)],
    );
    let c = camera(&scene, cx);
    assert!(close(c.scale, 100.0));
    let now = c.project(under, MID);
    assert!(close(now[0], screen[0]) && close(now[1], screen[1]));
}

#[gpui_kit::test]
fn a_flat_view_pans_where_another_would_orbit(cx: &mut TestAppContext) {
    let flat = Camera::flat(50.0);
    let (scene, cx) = scene(flat, |v| v.flat(), cx);
    drag(
        cx,
        MouseButton::Left,
        Modifiers::none(),
        mid(0.0, 0.0),
        &[mid(100.0, 50.0)],
    );
    let c = camera(&scene, cx);
    assert_eq!((c.yaw, c.pitch), (0.0, 0.0));
    // 100 points right and 50 down at 50 points a unit: the view's middle
    // is now 2 units left of and 1 unit above where it was
    assert!(close(c.target[0], -2.0) && close(c.target[1], 1.0));
}

#[gpui_kit::test]
fn what_the_app_puts_over_the_scene_keeps_its_own_input(cx: &mut TestAppContext) {
    let (scene, cx) = scene(START, |v| v, cx);
    let covered = at(LEFT + COVER / 2.0, TOP + COVER / 2.0);
    drag(
        cx,
        MouseButton::Left,
        Modifiers::none(),
        covered,
        &[mid(0.0, 0.0)],
    );
    wheel(cx, covered, 12.0);
    assert_eq!(camera(&scene, cx), START);
}

/// A simulation counting its steps, with the run loop's buttons on a bar.
struct Sim {
    run: Entity<RunLoop>,
    steps: u32,
    /// The steps each frame asked for.
    batches: Vec<u32>,
}

impl Sim {
    fn new(rate: f64, cx: &mut Context<Self>) -> Self {
        Sim {
            run: run::drive(rate, cx, |sim: &mut Sim, steps, _| {
                sim.steps += steps;
                sim.batches.push(steps);
            }),
            steps: 0,
            batches: Vec::new(),
        }
    }
}

impl Render for Sim {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        gpui_glass::app::root(cx).child(Toolbar::new("bar").tools(run::transport(&self.run, cx)))
    }
}

fn sim(rate: f64, cx: &mut TestAppContext) -> (Entity<Sim>, &mut VisualTestContext) {
    start(cx);
    let (sim, cx) = cx.add_window_view(|_, cx| Sim::new(rate, cx));
    cx.run_until_parked();
    (sim, cx)
}

/// Press the transport button labeled `label`; panics if it is not drawn.
fn press(cx: &mut VisualTestContext, label: &str) {
    let selector: &'static str = Box::leak(ToolButton::selector(label).into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{label} was drawn"))
        .center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
}

fn drawn(cx: &mut VisualTestContext, label: &str) -> bool {
    let selector: &'static str = Box::leak(ToolButton::selector(label).into_boxed_str());
    cx.debug_bounds(selector).is_some()
}

/// Let `elapsed` pass and deliver the window's next frame.
///
/// # Returns
///
/// How many frame callbacks were waiting.
fn frame(cx: &mut VisualTestContext, elapsed: Duration) -> usize {
    cx.executor().advance_clock(elapsed);
    let ran = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    ran
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[gpui_kit::test]
fn play_runs_the_rate_on_the_windows_frames_and_pause_stops_them(cx: &mut TestAppContext) {
    let [play, pause, _] = TRANSPORT_LABELS;
    let (sim, cx) = sim(100.0, cx);
    assert!(drawn(cx, play) && !drawn(cx, pause));
    // paused, no frame is asked for and nothing runs
    assert_eq!(frame(cx, ms(16)), 0);
    assert_eq!(sim.read_with(cx, |s, _| s.steps), 0);

    press(cx, play);
    assert!(sim.read_with(cx, |s, cx| s.run.read(cx).playing()));
    assert!(drawn(cx, pause) && !drawn(cx, play), "the button turned");
    // ten frames 16 ms apart: 160 ms at 100 steps a second
    for _ in 0..10 {
        assert!(frame(cx, ms(16)) >= 1, "the loop asked for this frame");
    }
    let (steps, batches) = sim.read_with(cx, |s, _| (s.steps, s.batches.clone()));
    assert_eq!(steps, 16);
    assert!(batches.iter().all(|&n| n == 1 || n == 2), "{batches:?}");
    assert_eq!(sim.read_with(cx, |s, cx| s.run.read(cx).steps()), 16);

    press(cx, pause);
    assert!(drawn(cx, play));
    // the frame already asked for arrives and asks for no other
    frame(cx, ms(16));
    assert_eq!(frame(cx, ms(16)), 0);
    assert_eq!(sim.read_with(cx, |s, _| s.steps), 16);

    // the pause is not owed when it plays again
    cx.executor().advance_clock(Duration::from_secs(30));
    press(cx, play);
    frame(cx, ms(20));
    assert_eq!(sim.read_with(cx, |s, _| s.steps), 18);
}

#[gpui_kit::test]
fn step_runs_one_step_while_paused_and_is_dimmed_while_playing(cx: &mut TestAppContext) {
    let [play, _, step] = TRANSPORT_LABELS;
    let (sim, cx) = sim(100.0, cx);
    press(cx, step);
    press(cx, step);
    assert_eq!(sim.read_with(cx, |s, _| s.batches.clone()), [1, 1]);
    assert_eq!(sim.read_with(cx, |s, cx| s.run.read(cx).steps()), 2);

    press(cx, play);
    press(cx, step);
    assert_eq!(sim.read_with(cx, |s, _| s.steps), 2, "dimmed");
    // nor does the loop step by hand while it plays
    sim.update(cx, |s, cx| s.run.update(cx, |run, cx| run.step(cx)));
    cx.run_until_parked();
    assert_eq!(sim.read_with(cx, |s, _| s.steps), 2);
}

#[gpui_kit::test]
fn a_frame_runs_no_more_than_the_most_steps_and_says_it_fell_behind(cx: &mut TestAppContext) {
    let [play, _, _] = TRANSPORT_LABELS;
    let (sim, cx) = sim(10_000.0, cx);
    press(cx, play);
    frame(cx, ms(16));
    assert_eq!(sim.read_with(cx, |s, _| s.batches.clone()), [MAX_STEPS]);
    assert!(sim.read_with(cx, |s, cx| s.run.read(cx).clock().behind()));
    // at half speed and a bigger allowance it keeps up: 16 ms is 80 steps
    sim.update(cx, |s, cx| {
        s.run.update(cx, |run, cx| {
            run.set_max_steps(100);
            run.set_speed(0.5, cx);
        })
    });
    frame(cx, ms(16));
    assert_eq!(sim.read_with(cx, |s, _| s.batches.clone()), [MAX_STEPS, 80]);
    assert!(!sim.read_with(cx, |s, cx| s.run.read(cx).clock().behind()));
}

#[gpui_kit::test]
fn reset_counts_from_zero_and_a_loop_let_go_of_stops(cx: &mut TestAppContext) {
    let [play, _, _] = TRANSPORT_LABELS;
    let (sim, cx) = sim(100.0, cx);
    press(cx, play);
    frame(cx, ms(50));
    assert_eq!(sim.read_with(cx, |s, cx| s.run.read(cx).steps()), 5);
    sim.update(cx, |s, cx| s.run.update(cx, |run, cx| run.reset(cx)));
    assert_eq!(sim.read_with(cx, |s, cx| s.run.read(cx).steps()), 0);
    assert!(sim.read_with(cx, |s, cx| s.run.read(cx).playing()));

    // a loop of its own, heard through its events, then dropped while playing
    let heard = Rc::new(Cell::new(0));
    let own = cx.update(|window, cx| {
        let own = cx.new(|_| RunLoop::new(1000.0));
        let heard = heard.clone();
        cx.subscribe(&own, move |_, steps: &Steps, _| {
            heard.set(heard.get() + steps.0)
        })
        .detach();
        own.update(cx, |run, cx| run.play(window, cx));
        own
    });
    frame(cx, ms(4));
    assert_eq!(heard.get(), 4);
    drop(own);
    frame(cx, ms(4));
    frame(cx, ms(4));
    assert_eq!(heard.get(), 4);
}

/// A root view that paces its redraws and counts them.
struct Paced {
    pacer: Pacer,
    busy: bool,
    frames: u32,
    idle: bool,
}

impl Render for Paced {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frames += 1;
        self.idle = self.pacer.frame(self.busy, window, cx);
        div().size_full()
    }
}

#[gpui_kit::test]
fn the_pacer_draws_every_frame_then_rests_until_something_happens(cx: &mut TestAppContext) {
    start(cx);
    let now = cx.executor().now();
    let (paced, cx) = cx.add_window_view(|_, _| Paced {
        pacer: Pacer::new(Rest::new(true, now)),
        busy: false,
        frames: 0,
        idle: false,
    });
    cx.run_until_parked();
    let state = |cx: &mut VisualTestContext| paced.read_with(cx, |p, _| (p.frames, p.idle));

    // lately active: every frame of the display is drawn. (The window's
    // first draws each asked for the frame, so more than one callback may
    // be waiting; they make one redraw.)
    assert!(!state(cx).1);
    assert!(frame(cx, ms(16)) >= 1);
    let (first, idle) = state(cx);
    assert!(!idle);
    assert_eq!(frame(cx, ms(16)), 1);
    assert_eq!(frame(cx, ms(16)), 1);
    assert_eq!(state(cx), (first + 2, false));

    // nothing for a while: the next frame is a resting one, and asks the
    // display for no more
    assert_eq!(frame(cx, SETTLE), 1);
    assert_eq!(state(cx), (first + 3, true));
    assert_eq!(frame(cx, ms(16)), 0);
    assert_eq!(state(cx), (first + 3, true));
    // the slow tick draws, and stays resting
    cx.executor().advance_clock(IDLE_FRAME);
    cx.run_until_parked();
    assert_eq!(state(cx), (first + 4, true));
    cx.executor().advance_clock(IDLE_FRAME);
    cx.run_until_parked();
    assert_eq!(state(cx), (first + 5, true));

    // a redraw the tick did not ask for is activity: full rate again
    paced.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(state(cx), (first + 6, false));
    assert_eq!(frame(cx, ms(16)), 1);
    assert_eq!(state(cx), (first + 7, false));

    // busy, it never rests
    paced.update(cx, |p, cx| {
        p.busy = true;
        cx.notify();
    });
    assert!(frame(cx, SETTLE * 4) >= 1);
    assert!(!state(cx).1);
    // done, and told so by a touch: it settles again after a moment
    paced.update(cx, |p, cx| {
        p.busy = false;
        p.pacer.touch(cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!state(cx).1);
    frame(cx, SETTLE);
    assert!(state(cx).1);
}
