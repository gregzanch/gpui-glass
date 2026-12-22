//! The slim toolbar over a small 3D scene: app modes, tools with
//! shortcuts, view controls and toggles in one row.
//!
//! ```text
//! cargo run --example toolbar
//! ```
//!
//! - The mode switch changes which tools the bar holds.
//! - Orbit, Pan and Zoom drag the view; with any tool the middle button
//!   orbits, the right button pans and the wheel zooms; Fit, or a double
//!   click, puts the view back. All of it is `viewport::Viewport`.
//! - Animate mode plays the turning cube on `run::RunLoop`, with its Play,
//!   Pause and Step buttons.
//! - A bare key picks its tool (V, G, R, S, B, E, P, T, O, H, Z, and F to
//!   fit); rest the pointer on a button to see its key.
//! - The last button moves the bar to the other edge.
//!
//! `GLASS_TOOLBAR=bottom` starts with the bar at the bottom.

mod common;

use gpui_glass::glass::frosted_glass;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::run::{self, RunLoop};
use gpui_glass::theme::{self, pal};
use gpui_glass::toolbar::{tool_for_key, ToolButton, Toolbar, ToolbarEdge};
use gpui_glass::viewport::{Camera, Draw, Gesture, Viewport};
use gpui_kit::*;

/// What the app is being used for; each mode has its own tools.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Model,
    Animate,
    Render,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
    Rectangle,
    Ellipse,
    Pen,
    Text,
    Orbit,
    Pan,
    Zoom,
}

impl Tool {
    /// The tools of Model mode: pick, transform, draw.
    const MODELING: [Tool; 8] = [
        Tool::Select,
        Tool::Move,
        Tool::Rotate,
        Tool::Scale,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Pen,
        Tool::Text,
    ];
    /// The view tools, in every mode.
    const VIEW: [Tool; 3] = [Tool::Orbit, Tool::Pan, Tool::Zoom];

    /// Every tool with its key, for [`tool_for_key`].
    const KEYS: [(Tool, &'static str); 11] = [
        (Tool::Select, "V"),
        (Tool::Move, "G"),
        (Tool::Rotate, "R"),
        (Tool::Scale, "S"),
        (Tool::Rectangle, "B"),
        (Tool::Ellipse, "E"),
        (Tool::Pen, "P"),
        (Tool::Text, "T"),
        (Tool::Orbit, "O"),
        (Tool::Pan, "H"),
        (Tool::Zoom, "Z"),
    ];

    fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Move => "Move",
            Tool::Rotate => "Rotate",
            Tool::Scale => "Scale",
            Tool::Rectangle => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Pen => "Pen",
            Tool::Text => "Text",
            Tool::Orbit => "Orbit",
            Tool::Pan => "Pan",
            Tool::Zoom => "Zoom",
        }
    }

    fn key(self) -> &'static str {
        Tool::KEYS
            .iter()
            .find(|(tool, _)| *tool == self)
            .map_or("", |(_, key)| key)
    }

    fn glyph(self) -> Glyph {
        match self {
            Tool::Select => Glyph::Pointer,
            Tool::Move => Glyph::Move,
            Tool::Rotate => Glyph::Rotate,
            Tool::Scale => Glyph::Scale,
            Tool::Rectangle => Glyph::Square,
            Tool::Ellipse => Glyph::Ellipse,
            Tool::Pen => Glyph::Pen,
            Tool::Text => Glyph::Type,
            Tool::Orbit => Glyph::Orbit,
            Tool::Pan => Glyph::Hand,
            Tool::Zoom => Glyph::ZoomIn,
        }
    }

    /// Whether the tool is on the bar in `mode`.
    fn available(self, mode: Mode) -> bool {
        Tool::VIEW.contains(&self) || mode == Mode::Model
    }

    /// What the left button drags in the viewport with this tool: the
    /// view tools move the view, the others keep the button.
    fn gesture(self) -> Option<Gesture> {
        match self {
            Tool::Orbit => Some(Gesture::Orbit),
            Tool::Pan => Some(Gesture::Pan),
            Tool::Zoom => Some(Gesture::Zoom),
            _ => None,
        }
    }
}

/// Screen points per scene unit at 100% zoom.
const UNIT: f32 = 110.0;
/// The zoom range, as a factor.
const ZOOM_RANGE: [f32; 2] = [0.25, 4.0];
/// The view Fit goes back to: a three quarter view of the origin, x to
/// the right, y up, z toward the viewer.
const HOME: Camera = Camera::new(UNIT);
/// Animate mode: steps a second, and the points of orbit drag each turns
/// the cube by.
const TURN_RATE: f64 = 60.0;
const TURN: f32 = 0.8;

/// The corners of a unit cube sitting on the ground, and its twelve edges.
const CORNERS: [[f32; 3]; 8] = [
    [-0.5, 0.0, -0.5],
    [0.5, 0.0, -0.5],
    [0.5, 0.0, 0.5],
    [-0.5, 0.0, 0.5],
    [-0.5, 1.0, -0.5],
    [0.5, 1.0, -0.5],
    [0.5, 1.0, 0.5],
    [-0.5, 1.0, 0.5],
];
const EDGES: [[usize; 2]; 12] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 0],
    [4, 5],
    [5, 6],
    [6, 7],
    [7, 4],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];
/// Half the ground grid's side, in scene units (and lines).
const GRID: u32 = 3;

/// What the scene draws, copied into its paint closure.
#[derive(Clone, Copy)]
struct SceneLook {
    grid: bool,
    axes: bool,
    cube: Rgba,
}

fn paint_scene(look: SceneLook, draw: &mut Draw) {
    if look.grid {
        draw.ground(GRID, 1.0);
    }
    if look.axes {
        draw.axes(1.5);
    }
    for [a, b] in EDGES {
        draw.line(CORNERS[a], CORNERS[b], 2.0, look.cube);
    }
}

struct Editor {
    mode: Mode,
    tool: Tool,
    edge: ToolbarEdge,
    camera: Camera,
    grid: bool,
    axes: bool,
    /// Animate mode: the cube turns by itself, a little each step.
    run: Entity<RunLoop>,
    /// Render mode: pictures taken so far.
    snapshots: u32,
    /// The root's place in the focus order, so bare keys reach it.
    focus: FocusHandle,
    shot: common::Shot,
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let bottom = std::env::var("GLASS_TOOLBAR").is_ok_and(|v| v == "bottom");
        Editor {
            mode: Mode::Model,
            tool: Tool::Select,
            edge: if bottom {
                ToolbarEdge::Bottom
            } else {
                ToolbarEdge::Top
            },
            camera: HOME,
            grid: true,
            axes: true,
            run: run::drive(TURN_RATE, cx, |editor: &mut Editor, steps, _| {
                editor.camera.orbit(TURN * steps as f32, 0.0)
            }),
            snapshots: 0,
            focus,
            shot: common::Shot::default(),
        }
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.run.update(cx, |run, cx| run.pause(cx));
        // a tool the new mode does not have gives way to its first one
        if !self.tool.available(mode) {
            self.tool = Tool::Orbit;
        }
    }

    /// A bare key: a tool's shortcut, or F to fit. Returns whether the key
    /// was one.
    fn key(&mut self, keystroke: &Keystroke) -> bool {
        if let Some(tool) = tool_for_key(keystroke, &Tool::KEYS) {
            if tool.available(self.mode) {
                self.tool = tool;
            }
            return true;
        }
        if tool_for_key(keystroke, &[((), "F")]).is_some() {
            self.camera = HOME;
            return true;
        }
        false
    }

    /// A handler that changes the editor and redraws.
    fn change(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Editor) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let editor = cx.entity();
        move |_, cx| {
            editor.update(cx, |editor, cx| {
                f(editor);
                cx.notify();
            })
        }
    }

    fn tool_button(&self, tool: Tool, cx: &mut Context<Self>) -> ToolButton {
        ToolButton::new(tool.label(), tool.glyph())
            .label(tool.label())
            .shortcut(tool.key())
            .selected(self.tool == tool)
            .on_click(Self::change(cx, move |e| e.tool = tool))
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Toolbar {
        let mode = cx.entity();
        let bar = Toolbar::new("toolbar")
            .edge(self.edge)
            .modes(
                "mode",
                self.mode,
                &[
                    (Mode::Model, "Model"),
                    (Mode::Animate, "Animate"),
                    (Mode::Render, "Render"),
                ],
                move |m, _, cx| {
                    mode.update(cx, |e, cx| {
                        e.set_mode(m, cx);
                        cx.notify();
                    })
                },
            )
            .divider();
        // the mode's own tools
        let bar = match self.mode {
            Mode::Model => {
                let (pick, draw) = Tool::MODELING.split_at(4);
                bar.tools(pick.iter().map(|&t| self.tool_button(t, cx)))
                    .divider()
                    .tools(draw.iter().map(|&t| self.tool_button(t, cx)))
            }
            // Play (or Pause) and Step, wired to the run loop
            Mode::Animate => bar.tools(run::transport(&self.run, cx)).tool(
                ToolButton::new("rewind", Glyph::Reset)
                    .label("Rewind")
                    .on_click(Self::change(cx, |e| e.camera.yaw = HOME.yaw)),
            ),
            Mode::Render => bar
                .tool(
                    ToolButton::new("snapshot", Glyph::Camera)
                        .label("Take a picture")
                        .on_click(Self::change(cx, |e| e.snapshots += 1)),
                )
                .readout(format!("{} taken", self.snapshots)),
        };
        // the view controls, in every mode
        bar.divider()
            .tools(Tool::VIEW.map(|t| self.tool_button(t, cx)))
            .tool(
                ToolButton::new("fit", Glyph::Frame)
                    .label("Fit")
                    .shortcut("F")
                    .disabled(self.camera == HOME)
                    .on_click(Self::change(cx, |e| e.camera = HOME)),
            )
            .readout(format!("{:.0}%", self.camera.scale / UNIT * 100.0))
            .divider()
            .tool(
                ToolButton::new("grid", Glyph::Layers)
                    .label("Ground grid")
                    .toggled(self.grid)
                    .on_click(Self::change(cx, |e| e.grid = !e.grid)),
            )
            .tool(
                ToolButton::new("axes", if self.axes { Glyph::Eye } else { Glyph::EyeOff })
                    .label("Axes")
                    .toggled(self.axes)
                    .on_click(Self::change(cx, |e| e.axes = !e.axes)),
            )
            .tool(match self.edge {
                ToolbarEdge::Top => ToolButton::new("edge", Glyph::DockBottom)
                    .label("Move the bar to the bottom")
                    .on_click(Self::change(cx, |e| e.edge = ToolbarEdge::Bottom)),
                ToolbarEdge::Bottom => ToolButton::new("edge", Glyph::DockTop)
                    .label("Move the bar to the top")
                    .on_click(Self::change(cx, |e| e.edge = ToolbarEdge::Top)),
            })
    }

    /// A frosted chip on the edge the bar is not on, saying what is going on.
    fn status(&self, cx: &mut App) -> Div {
        let text = format!(
            "{:?}  \u{b7}  {}  \u{b7}  yaw {:.0}\u{b0}  pitch {:.0}\u{b0}",
            self.mode,
            self.tool.label(),
            self.camera.yaw.to_degrees().rem_euclid(360.0),
            self.camera.pitch.to_degrees(),
        );
        let chip = frosted_glass(14.0, cx)
            .h(px(28.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .font_family(theme::FONT_MONO)
            .text_size(theme::pt(theme::TEXT_SMALL, cx))
            .text_color(pal(cx).ink_2)
            .child(text);
        let row = div().absolute().left_0().right_0().flex().justify_center();
        match self.edge {
            ToolbarEdge::Top => row.bottom(px(theme::EDGE)),
            ToolbarEdge::Bottom => row.top(px(theme::EDGE)),
        }
        .child(chip)
    }

    /// The scene, filling the window: the viewport turns drags, the wheel
    /// and a double click into the camera it reports.
    fn viewport(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let look = SceneLook {
            grid: self.grid,
            axes: self.axes,
            cube: match self.mode {
                Mode::Model => p.ink,
                Mode::Animate => theme::accent(cx),
                Mode::Render => p.blue,
            },
        };
        Viewport::new("viewport", self.camera)
            .absolute()
            .inset_0()
            .home(HOME)
            // a view tool drags the view; any other keeps the left button
            .drag(MouseButton::Left, self.tool.gesture())
            .scale_range(UNIT * ZOOM_RANGE[0], UNIT * ZOOM_RANGE[1])
            .on_change(cx.listener(|editor, camera: &Camera, _, cx| {
                editor.camera = *camera;
                cx.notify();
            }))
            .paint(move |draw, _| paint_scene(look, draw))
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        common::root(cx)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|editor, e: &KeyDownEvent, window, cx| {
                // a bare letter is a shortcut only while no text box has
                // the keyboard: that is, while the root itself has it
                if editor.focus.is_focused(window) && editor.key(&e.keystroke) {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(self.viewport(cx))
            .child(self.status(cx))
            .child(self.toolbar(cx))
    }
}

fn main() {
    common::run(
        "gpui-glass: toolbar",
        [1100.0, 700.0],
        Assets::new(),
        |_| {},
        Editor::new,
    );
}
