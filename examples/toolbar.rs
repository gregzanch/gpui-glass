//! The slim toolbar over a small 3D scene: app modes, tools with
//! shortcuts, view controls and toggles in one row.
//!
//! ```text
//! cargo run --example toolbar
//! ```
//!
//! - The mode switch changes which tools the bar holds.
//! - Orbit, Pan and Zoom drag the view; the wheel zooms with any tool;
//!   Fit puts the view back.
//! - A bare key picks its tool (V, G, R, S, B, E, P, T, O, H, Z, and F to
//!   fit); rest the pointer on a button to see its key.
//! - The last button moves the bar to the other edge.
//!
//! `GLASS_TOOLBAR=bottom` starts with the bar at the bottom.

mod common;

use gpui_glass::glass::frosted_glass;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::theme::{self, pal};
use gpui_glass::toolbar::{tool_for_key, ToolButton, Toolbar, ToolbarEdge};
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
}

/// Screen points per scene unit at 100% zoom.
const UNIT: f32 = 110.0;
/// The zoom range, as a factor.
const ZOOM_RANGE: [f32; 2] = [0.25, 4.0];

/// An orthographic view of the scene: turned, then scaled, then moved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    /// Turn about the vertical axis, radians.
    yaw: f32,
    /// Tilt toward the viewer, radians, kept short of straight down or up.
    pitch: f32,
    /// Scale factor, within [`ZOOM_RANGE`].
    zoom: f32,
    /// Offset of the scene's origin from the window's center, points.
    pan: [f32; 2],
}

impl Camera {
    /// The view Fit goes back to.
    const HOME: Camera = Camera {
        yaw: 0.6,
        pitch: 0.45,
        zoom: 1.0,
        pan: [0.0, 0.0],
    };

    /// Where scene point `p` (x right, y up, z toward the viewer) lands in
    /// a window centered on `center`.
    fn project(&self, [x, y, z]: [f32; 3], center: Point<Pixels>) -> Point<Pixels> {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let turned_x = x * cos_yaw + z * sin_yaw;
        let turned_z = z * cos_yaw - x * sin_yaw;
        let tilted_y = y * cos_pitch - turned_z * sin_pitch;
        let scale = UNIT * self.zoom;
        point(
            center.x + px(turned_x * scale + self.pan[0]),
            // the window's y runs down
            center.y + px(-tilted_y * scale + self.pan[1]),
        )
    }

    /// Turn and tilt by a drag of `dx`, `dy` points.
    fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.4, 1.4);
    }

    /// Scale by `factor`, within the zoom range.
    fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(ZOOM_RANGE[0], ZOOM_RANGE[1]);
        }
    }
}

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
const GRID: i32 = 3;

/// A straight stroke between two window points.
fn stroke(window: &mut Window, from: Point<Pixels>, to: Point<Pixels>, width: f32, color: Rgba) {
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(from);
    path.line_to(to);
    // a degenerate segment (both ends on one point) builds no path
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// What the scene draws, copied into its paint closure.
#[derive(Clone, Copy)]
struct SceneLook {
    camera: Camera,
    grid: bool,
    axes: bool,
    cube: Rgba,
}

fn paint_scene(look: SceneLook, bounds: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let p = pal(cx);
    let center = bounds.center();
    let at = |v: [f32; 3]| look.camera.project(v, center);
    if look.grid {
        let far = GRID as f32;
        for i in -GRID..=GRID {
            let i = i as f32;
            stroke(
                window,
                at([i, 0.0, -far]),
                at([i, 0.0, far]),
                1.0,
                p.zero_line,
            );
            stroke(
                window,
                at([-far, 0.0, i]),
                at([far, 0.0, i]),
                1.0,
                p.zero_line,
            );
        }
    }
    if look.axes {
        let ends = [[1.5, 0.0, 0.0], [0.0, 1.5, 0.0], [0.0, 0.0, 1.5]];
        for (end, color) in ends.into_iter().zip(theme::AXIS_COLORS) {
            stroke(window, at([0.0; 3]), at(end), 2.0, color);
        }
    }
    for [a, b] in EDGES {
        stroke(window, at(CORNERS[a]), at(CORNERS[b]), 2.0, look.cube);
    }
}

struct Editor {
    mode: Mode,
    tool: Tool,
    edge: ToolbarEdge,
    camera: Camera,
    grid: bool,
    axes: bool,
    /// Animate mode: the cube turns by itself.
    playing: bool,
    /// Render mode: pictures taken so far.
    snapshots: u32,
    /// Where the pointer was at the last step of a view drag.
    drag: Option<Point<Pixels>>,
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
            camera: Camera::HOME,
            grid: true,
            axes: true,
            playing: false,
            snapshots: 0,
            drag: None,
            focus,
            shot: common::Shot::default(),
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.playing = false;
        // a tool the new mode does not have gives way to its first one
        if !self.tool.available(mode) {
            self.tool = Tool::Orbit;
        }
    }

    /// A view drag moved by `dx`, `dy` points with the current tool.
    fn drag_view(&mut self, dx: f32, dy: f32) {
        match self.tool {
            Tool::Orbit => self.camera.orbit(dx, dy),
            Tool::Pan => {
                self.camera.pan[0] += dx;
                self.camera.pan[1] += dy;
            }
            // up zooms in, a doubling every 140 points
            Tool::Zoom => self.camera.zoom_by((-dy / 140.0).exp2()),
            _ => {}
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
            self.camera = Camera::HOME;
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
                        e.set_mode(m);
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
            Mode::Animate => bar
                .tool(
                    ToolButton::new(
                        "play",
                        if self.playing {
                            Glyph::Pause
                        } else {
                            Glyph::Play
                        },
                    )
                    .label(if self.playing { "Pause" } else { "Play" })
                    .toggled(self.playing)
                    .on_click(Self::change(cx, |e| e.playing = !e.playing)),
                )
                .tool(
                    ToolButton::new("step", Glyph::Step)
                        .label("Step")
                        .disabled(self.playing)
                        .on_click(Self::change(cx, |e| e.camera.orbit(9.0, 0.0))),
                )
                .tool(
                    ToolButton::new("rewind", Glyph::Reset)
                        .label("Rewind")
                        .on_click(Self::change(cx, |e| e.camera.yaw = Camera::HOME.yaw)),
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
                    .disabled(self.camera == Camera::HOME)
                    .on_click(Self::change(cx, |e| e.camera = Camera::HOME)),
            )
            .readout(format!("{:.0}%", self.camera.zoom * 100.0))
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

    /// The scene, filling the window, with the view gestures on it.
    fn viewport(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let look = SceneLook {
            camera: self.camera,
            grid: self.grid,
            axes: self.axes,
            cube: match self.mode {
                Mode::Model => p.ink,
                Mode::Animate => theme::accent(cx),
                Mode::Render => p.blue,
            },
        };
        div()
            .id("viewport")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|editor, e: &MouseDownEvent, _, _| editor.drag = Some(e.position)),
            )
            .on_mouse_move(cx.listener(|editor, e: &MouseMoveEvent, _, cx| {
                let Some(last) = editor.drag else {
                    return;
                };
                if !e.dragging() {
                    // the button came up outside the window
                    editor.drag = None;
                    return;
                }
                let moved = e.position - last;
                editor.drag = Some(e.position);
                editor.drag_view(f32::from(moved.x), f32::from(moved.y));
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|editor, _, _, _| editor.drag = None),
            )
            .on_scroll(cx.listener(|editor, e: &ScrollEvent, _, cx| {
                let lines = f32::from(e.delta.pixel_delta(px(20.0)).y);
                editor.camera.zoom_by((lines / 240.0).exp2());
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| paint_scene(look, bounds, window, cx),
                )
                .size_full(),
            )
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        if self.playing {
            self.camera.orbit(0.8, 0.0);
            window.request_animation_frame();
        }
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
