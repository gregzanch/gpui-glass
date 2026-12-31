//! A simulation in a viewport: a wave on a square membrane, driven at one
//! point, drawn in 3D and run by the crate's run loop.
//!
//! ```text
//! cargo run --example simulation
//! ```
//!
//! - Play, Pause and Step are `run::transport`; the simulation steps 120
//!   times a second on the run loop's clock, whatever the display's rate.
//! - The speed switch changes how fast that clock runs, not the size of a
//!   step.
//! - Drag to orbit, hold Shift or use the right button to pan, turn the
//!   wheel to zoom about the pointer, double click to go back to the
//!   first view. The three view tools choose what the left button drags.
//!
//! The view is `viewport::Viewport`: it is given the camera, reports each
//! change, and hands the scene a painter.

mod common;

use std::rc::Rc;

use gpui_glass::glass::frosted_glass;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::run::{self, RunLoop};
use gpui_glass::theme::{self, pal};
use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge};
use gpui_glass::viewport::{Camera, Gesture, Up, Viewport};
use gpui_glass::window_frame;
use gpui_kit::*;

/// Points along each side of the membrane.
const N: usize = 41;
/// Half the membrane's side, in scene units.
const HALF: f32 = 1.5;
/// Steps per second of real time at speed 1, and so simulated seconds per
/// step.
const RATE: f64 = 120.0;
/// The wave's speed squared, in grid cells per step: under 0.5 is stable.
const COURANT_2: f32 = 0.2;
/// What is left of the wave after a step.
const DAMPING: f32 = 0.998;
/// The driven point's swing, in scene units, and its turns per second.
const SWING: f32 = 0.35;
const TURNS: f32 = 1.5;
/// Where the membrane is driven: off center, so the pattern is not
/// symmetric.
const SOURCE: [usize; 2] = [N / 3, N / 2];
/// Steps run before the window opens, so it opens on a wave.
const HEAD_START: u32 = 150;

/// The membrane's height at each grid point, its edge held at zero.
struct Membrane {
    now: Vec<f32>,
    before: Vec<f32>,
    steps: u64,
}

impl Membrane {
    fn new() -> Self {
        Membrane {
            now: vec![0.0; N * N],
            before: vec![0.0; N * N],
            steps: 0,
        }
    }

    /// One step of the wave equation (leapfrog), then the driven point.
    fn step(&mut self) {
        for row in 1..N - 1 {
            for col in 1..N - 1 {
                let k = row * N + col;
                let around = self.now[k - 1] + self.now[k + 1] + self.now[k - N] + self.now[k + N];
                let next =
                    2.0 * self.now[k] - self.before[k] + COURANT_2 * (around - 4.0 * self.now[k]);
                // the step before is no longer needed: the next one takes its place
                self.before[k] = next * DAMPING;
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
        self.steps += 1;
        let t = self.steps as f32 / RATE as f32;
        self.now[SOURCE[0] * N + SOURCE[1]] = SWING * (t * TURNS * std::f32::consts::TAU).sin();
    }

    /// Simulated seconds so far.
    fn time(&self) -> f64 {
        self.steps as f64 / RATE
    }
}

/// The scene point of grid point `row`, `col` at `height`: z is up.
fn place(row: usize, col: usize, height: f32) -> [f32; 3] {
    let along = |i: usize| (i as f32 / (N - 1) as f32 * 2.0 - 1.0) * HALF;
    [along(col), along(row), height]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Speed {
    Quarter,
    One,
    Four,
}

impl Speed {
    fn factor(self) -> f64 {
        match self {
            Speed::Quarter => 0.25,
            Speed::One => 1.0,
            Speed::Four => 4.0,
        }
    }
}

/// The view the window opens on and a double click goes back to.
const HOME: Camera = Camera::new(170.0).with_up(Up::Z).turned(0.7, 0.55);

struct Sim {
    membrane: Membrane,
    run: Entity<RunLoop>,
    camera: Camera,
    /// What the left button drags.
    tool: Gesture,
    speed: Speed,
    shot: common::Shot,
}

impl Sim {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut membrane = Membrane::new();
        for _ in 0..HEAD_START {
            membrane.step();
        }
        // the loop says how many steps are due; the view runs them
        let run = run::drive(RATE, cx, |sim: &mut Sim, steps, _| {
            for _ in 0..steps {
                sim.membrane.step();
            }
        });
        // at 4x a 60 Hz frame owes 8 steps: leave room above that
        run.update(cx, |run, _| run.set_max_steps(24));
        Sim {
            membrane,
            run,
            camera: HOME,
            tool: Gesture::Orbit,
            speed: Speed::One,
            shot: common::Shot::default(),
        }
    }

    /// A handler that changes the view and redraws.
    fn change(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Sim, &mut Window, &mut Context<Sim>) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let sim = cx.entity();
        move |window, cx| {
            sim.update(cx, |sim, cx| {
                f(sim, window, cx);
                cx.notify();
            })
        }
    }

    fn start_over(&mut self, cx: &mut Context<Self>) {
        self.membrane = Membrane::new();
        self.run.update(cx, |run, cx| run.reset(cx));
    }

    fn tool_button(&self, tool: Gesture, cx: &mut Context<Self>) -> ToolButton {
        let (label, glyph) = match tool {
            Gesture::Orbit => ("Orbit", Glyph::Orbit),
            Gesture::Pan => ("Pan", Glyph::Hand),
            Gesture::Zoom => ("Zoom", Glyph::ZoomIn),
        };
        ToolButton::new(label, glyph)
            .label(label)
            .selected(self.tool == tool)
            .on_click(Self::change(cx, move |sim, _, _| sim.tool = tool))
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Toolbar {
        let (run, sim) = (self.run.clone(), cx.entity());
        let behind = self.run.read(cx).clock().behind();
        let bar = Toolbar::new("toolbar")
            .edge(ToolbarEdge::Top)
            .tools(run::transport(&self.run, cx))
            .tool(
                ToolButton::new("start-over", Glyph::Reset)
                    .label("Start over")
                    .disabled(self.membrane.steps == 0)
                    .on_click(Self::change(cx, |sim, _, cx| sim.start_over(cx))),
            )
            .readout(format!("t = {:.2} s", self.membrane.time()))
            .divider()
            .modes(
                "speed",
                self.speed,
                &[
                    (Speed::Quarter, "\u{bc}\u{d7}"),
                    (Speed::One, "1\u{d7}"),
                    (Speed::Four, "4\u{d7}"),
                ],
                move |speed, _, cx| {
                    run.update(cx, |run, cx| run.set_speed(speed.factor(), cx));
                    sim.update(cx, |sim, cx| {
                        sim.speed = speed;
                        cx.notify();
                    });
                },
            );
        // the steps asked for outran what a frame may run
        let bar = if behind { bar.readout("behind") } else { bar };
        bar.divider()
            .tools([Gesture::Orbit, Gesture::Pan, Gesture::Zoom].map(|t| self.tool_button(t, cx)))
            .tool(
                ToolButton::new("fit", Glyph::Frame)
                    .label("Fit")
                    .on_click(Self::change(cx, |sim, window, cx| {
                        let size = window_frame::content(window, cx).size;
                        sim.camera.fit(
                            [-HALF, -HALF, -SWING],
                            [HALF, HALF, SWING],
                            [f32::from(size.width), f32::from(size.height)],
                            90.0,
                        );
                    })),
            )
            .readout(format!("{:.0}%", self.camera.scale / HOME.scale * 100.0))
    }

    /// The membrane, filling the window.
    fn viewport(&self, cx: &mut Context<Self>) -> Viewport {
        let heights: Rc<[f32]> = self.membrane.now.as_slice().into();
        Viewport::new("scene", self.camera)
            .home(HOME)
            .drag(MouseButton::Left, self.tool)
            .scale_range(HOME.scale * 0.25, HOME.scale * 6.0)
            .on_change(cx.listener(|sim, camera: &Camera, _, cx| {
                sim.camera = *camera;
                cx.notify();
            }))
            .paint(move |draw, cx| {
                let p = pal(cx);
                draw.ground(6, HALF / 3.0);
                draw.axes(HALF + 0.4);
                // the mesh: one stroke along each row and each column
                let height = |row: usize, col: usize| heights[row * N + col];
                for i in 0..N {
                    draw.polyline((0..N).map(|col| place(i, col, height(i, col))), 1.0, p.blue);
                    draw.polyline((0..N).map(|row| place(row, i, height(row, i))), 1.0, p.blue);
                }
                // the driven point
                let [row, col] = SOURCE;
                draw.dot(place(row, col, height(row, col)), 4.0, theme::accent(cx));
            })
    }

    /// A frosted chip at the bottom saying how the view moves.
    fn hint(&self, cx: &mut App) -> Div {
        let chip = frosted_glass(14.0, cx)
            .h(px(28.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .text_size(theme::pt(theme::TEXT_SMALL, cx))
            .text_color(pal(cx).ink_2)
            .child(
                "Drag to orbit  \u{b7}  Shift or the right button pans  \u{b7}  \
                 the wheel zooms  \u{b7}  double click goes back",
            );
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(theme::EDGE))
            .flex()
            .justify_center()
            .child(chip)
    }
}

impl Render for Sim {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        common::root(cx)
            .child(self.viewport(cx))
            .child(self.hint(cx))
            .child(self.toolbar(cx))
    }
}

fn main() {
    common::run(
        "gpui-glass: simulation",
        [1100.0, 700.0],
        Assets::new(),
        |_| {},
        |_, cx| Sim::new(cx),
    );
}
