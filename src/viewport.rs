//! A viewport: a [`Camera`] that orbits, pans and zooms, and [`Viewport`],
//! the element that turns drags, the wheel and a pinch into camera changes
//! and hands the app a [`Draw`] to paint its scene with.
//!
//! Like the other widgets the element keeps no state of the app's: it is
//! given the camera, reports each change, and the app stores it.
//!
//! ```no_run
//! use gpui_glass::viewport::{Camera, Viewport};
//! use gpui_kit::*;
//!
//! struct Scene {
//!     camera: Camera,
//! }
//!
//! impl Render for Scene {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         Viewport::new("scene", self.camera)
//!             .home(Camera::new(110.0))
//!             .on_change(cx.listener(|scene, camera: &Camera, _, cx| {
//!                 scene.camera = *camera;
//!                 cx.notify();
//!             }))
//!             .paint(|draw, _| {
//!                 draw.ground(3, 1.0);
//!                 draw.axes(1.5);
//!                 draw.line([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 2.0, rgb(0xe8eaf0));
//!             })
//!     }
//! }
//! ```
//!
//! # Gestures
//!
//! | Input | What it does |
//! | --- | --- |
//! | Left drag | Orbit, or whatever [`Viewport::drag`] gives the left button |
//! | Middle drag | Orbit |
//! | Right drag | Pan |
//! | Shift with an orbit drag | Pan |
//! | Wheel | Zoom about the pointer |
//! | Pinch | Zoom about the pinch |
//! | Double click | Back to [`Viewport::home`], when one is given |
//!
//! A [`Viewport::flat`] view never turns: its orbit drags pan. With
//! [`Viewport::trackpad`], a two finger scroll moves the view (orbit, or
//! pan with Shift) and zooms only with Ctrl or Cmd held.
//!
//! A drag goes on outside the element until its button comes up.
//!
//! # A scene drawn elsewhere
//!
//! An app that draws its scene on the GPU needs the same camera there:
//! [`Camera::axes`] is the view's frame and [`Camera::clip_matrix`] the
//! matrix that takes scene points to clip space.

use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use gpui_kit::*;

use super::theme::{self, pal};

/// Radians an orbit drag turns the view per point of pointer travel.
pub const ORBIT_RATE: f32 = 0.01;
/// Octaves of zoom per point of wheel travel: 240 points double the scale.
pub const WHEEL_RATE: f32 = 1.0 / 240.0;
/// Octaves of zoom per point of a [`Gesture::Zoom`] drag: 140 points up
/// double the scale.
pub const ZOOM_DRAG_RATE: f32 = 1.0 / 140.0;
/// The widest a [`Camera`]'s scale goes, whatever asks.
const SCALE_LIMITS: [f32; 2] = [1e-6, 1e9];
/// The height of a line of wheel travel, in points.
const WHEEL_LINE: f32 = 20.0;

/// Which scene axis points up on screen when the view is level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Up {
    /// y up, x to the right, z toward the viewer.
    #[default]
    Y,
    /// z up, x to the right, y away from the viewer.
    Z,
}

/// An orthographic view of a scene: turned about [`Camera::target`], then
/// scaled. Scene coordinates are right handed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Turn about the up axis, radians.
    pub yaw: f32,
    /// Tilt toward the viewer, radians: 0 looks level, a quarter turn
    /// looks straight down.
    pub pitch: f32,
    /// Screen points per scene unit.
    pub scale: f32,
    /// The scene point at the middle of the view. Orbiting turns about it.
    pub target: [f32; 3],
    /// The scene axis that points up.
    pub up: Up,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add_scaled(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

impl Camera {
    /// A three quarter view of the origin at `scale` points per unit, y up.
    pub const fn new(scale: f32) -> Camera {
        Camera {
            yaw: 0.6,
            pitch: 0.45,
            scale,
            target: [0.0; 3],
            up: Up::Y,
        }
    }

    /// A plan view of the x, y plane at `scale` points per unit: x to the
    /// right, y up. The camera of a [`Viewport::flat`] view.
    pub const fn flat(scale: f32) -> Camera {
        Camera {
            yaw: 0.0,
            pitch: 0.0,
            scale,
            target: [0.0; 3],
            up: Up::Y,
        }
    }

    /// The same view with `up` as the up axis.
    pub const fn with_up(mut self, up: Up) -> Camera {
        self.up = up;
        self
    }

    /// The same view centered on the scene point `target`.
    pub const fn looking_at(mut self, target: [f32; 3]) -> Camera {
        self.target = target;
        self
    }

    /// The same view turned to `yaw` and `pitch`, radians.
    pub const fn turned(mut self, yaw: f32, pitch: f32) -> Camera {
        self.yaw = yaw;
        self.pitch = pitch;
        self
    }

    /// The view's frame as unit vectors in scene coordinates: the screen's
    /// right, the screen's up, and the direction toward the viewer.
    pub fn axes(&self) -> [[f32; 3]; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        // in the y-up frame
        let frame = [
            [cos_yaw, 0.0, sin_yaw],
            [sin_yaw * sin_pitch, cos_pitch, -cos_yaw * sin_pitch],
            [-sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch],
        ];
        match self.up {
            Up::Y => frame,
            // z-up scene (x, y, z) is the y-up point (x, z, -y)
            Up::Z => frame.map(|[x, y, z]| [x, -z, y]),
        }
    }

    /// Where scene point `p` lands on screen, in points, in a view whose
    /// middle is at `center`. The screen's y runs down.
    pub fn project(&self, p: [f32; 3], center: [f32; 2]) -> [f32; 2] {
        let [right, up, _] = self.axes();
        let rel = add_scaled(p, self.target, -1.0);
        [
            center[0] + dot(rel, right) * self.scale,
            center[1] - dot(rel, up) * self.scale,
        ]
    }

    /// How far scene point `p` is toward the viewer from the plane through
    /// the target, in scene units: larger is nearer.
    pub fn depth(&self, p: [f32; 3]) -> f32 {
        let [_, _, toward] = self.axes();
        dot(add_scaled(p, self.target, -1.0), toward)
    }

    /// The scene point under the screen point `at`, on the plane through
    /// the target that faces the viewer. The inverse of
    /// [`Camera::project`] for points on that plane.
    pub fn unproject(&self, at: [f32; 2], center: [f32; 2]) -> [f32; 3] {
        let [right, up, _] = self.axes();
        let x = (at[0] - center[0]) / self.scale;
        let y = -(at[1] - center[1]) / self.scale;
        add_scaled(add_scaled(self.target, right, x), up, y)
    }

    /// Turn and tilt by a drag of `dx`, `dy` points. The tilt stops at
    /// straight down and straight up.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * ORBIT_RATE;
        self.pitch = (self.pitch + dy * ORBIT_RATE).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    /// Slide the view so the scene follows a drag of `dx`, `dy` points.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let [right, up, _] = self.axes();
        self.target = add_scaled(self.target, right, -dx / self.scale);
        self.target = add_scaled(self.target, up, dy / self.scale);
    }

    /// Scale by `factor`, keeping the scene point under `anchor` where it
    /// is. `anchor` is in points from the middle of the view. A factor
    /// that is not a positive number does nothing.
    pub fn zoom_about(&mut self, factor: f32, anchor: [f32; 2]) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let before = self.scale;
        self.scale = (self.scale * factor).clamp(SCALE_LIMITS[0], SCALE_LIMITS[1]);
        // the anchor's scene point moves by this much unless the target does
        let slip = 1.0 / before - 1.0 / self.scale;
        let [right, up, _] = self.axes();
        self.target = add_scaled(self.target, right, anchor[0] * slip);
        self.target = add_scaled(self.target, up, -anchor[1] * slip);
    }

    /// Scale by `factor` about the middle of the view.
    pub fn zoom(&mut self, factor: f32) {
        self.zoom_about(factor, [0.0, 0.0]);
    }

    /// Center on the box from `min` to `max` and scale it to fill a view
    /// of `size` points, less `margin` points on every side. The turn and
    /// tilt stay. A box or view with no extent keeps the scale.
    pub fn fit(&mut self, min: [f32; 3], max: [f32; 3], size: [f32; 2], margin: f32) {
        let mid = [0, 1, 2].map(|i| (min[i] + max[i]) * 0.5);
        self.target = mid;
        let [right, up, _] = self.axes();
        let (mut half_w, mut half_h) = (0.0f32, 0.0f32);
        for corner in 0..8 {
            let p = [0, 1, 2].map(|i| if corner >> i & 1 == 0 { min[i] } else { max[i] });
            let rel = add_scaled(p, mid, -1.0);
            half_w = half_w.max(dot(rel, right).abs());
            half_h = half_h.max(dot(rel, up).abs());
        }
        let room = [size[0] * 0.5 - margin, size[1] * 0.5 - margin];
        let scale = (room[0] / half_w).min(room[1] / half_h);
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale.clamp(SCALE_LIMITS[0], SCALE_LIMITS[1]);
        }
    }

    /// The matrix that takes scene points to clip space for a view of
    /// `size` points, for an app that draws its scene on the GPU: column
    /// major, x and y from -1 to 1 with y up, and z from 0 (`depth` scene
    /// units nearer than the target) to 1 (`depth` units beyond it).
    pub fn clip_matrix(&self, size: [f32; 2], depth: f32) -> [[f32; 4]; 4] {
        let [right, up, toward] = self.axes();
        let sx = 2.0 * self.scale / size[0];
        let sy = 2.0 * self.scale / size[1];
        let sz = -0.5 / depth;
        let column = |i: usize| [right[i] * sx, up[i] * sy, toward[i] * sz, 0.0];
        [
            column(0),
            column(1),
            column(2),
            [
                -dot(self.target, right) * sx,
                -dot(self.target, up) * sy,
                0.5 - dot(self.target, toward) * sz,
                1.0,
            ],
        ]
    }
}

impl Default for Camera {
    /// [`Camera::new`] at 100 points per unit.
    fn default() -> Camera {
        Camera::new(100.0)
    }
}

/// What a drag does to the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Turn and tilt about the target.
    Orbit,
    /// Slide the view.
    Pan,
    /// Scale: up zooms in.
    Zoom,
}

/// What each mouse button drags, in the order left, middle, right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Buttons([Option<Gesture>; 3]);

impl Buttons {
    fn slot(button: MouseButton) -> Option<usize> {
        match button {
            MouseButton::Left => Some(0),
            MouseButton::Middle => Some(1),
            MouseButton::Right => Some(2),
            _ => None,
        }
    }

    /// The gesture a press of `button` starts: its own, with Shift turning
    /// an orbit into a pan, and a flat view never orbiting.
    fn gesture(&self, button: MouseButton, shift: bool, flat: bool) -> Option<Gesture> {
        let gesture = self.0[Buttons::slot(button)?]?;
        Some(match gesture {
            Gesture::Orbit if shift || flat => Gesture::Pan,
            other => other,
        })
    }
}

/// What a scroll does: `precise` is a trackpad's continuous delta.
fn scroll_gesture(trackpad: bool, precise: bool, modifiers: Modifiers, flat: bool) -> Gesture {
    if !(trackpad && precise) || modifiers.control || modifiers.platform {
        Gesture::Zoom
    } else if modifiers.shift || flat {
        Gesture::Pan
    } else {
        Gesture::Orbit
    }
}

/// The limits a [`Viewport`] keeps its camera within.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Limits {
    scale: [f32; 2],
    flat: bool,
}

impl Limits {
    /// `next` brought within the limits: a flat view keeps `was`'s turn.
    fn apply(&self, was: &Camera, mut next: Camera) -> Camera {
        if self.flat {
            next.yaw = was.yaw;
            next.pitch = was.pitch;
        }
        next
    }

    /// Zoom `camera` by `factor` about `anchor`, stopping at the scale
    /// limits. A camera already outside them (the app's choice) only
    /// moves toward them.
    fn zoom(&self, camera: &mut Camera, factor: f32, anchor: [f32; 2]) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let [min, max] = self.scale;
        let reach = (camera.scale * factor).clamp(min.min(camera.scale), max.max(camera.scale));
        camera.zoom_about(reach / camera.scale, anchor);
    }

    /// One step of `gesture`: the pointer moved `dx`, `dy` points and
    /// sits `anchor` points from the middle of the view.
    fn step(&self, camera: &mut Camera, gesture: Gesture, dx: f32, dy: f32, anchor: [f32; 2]) {
        match gesture {
            Gesture::Orbit => camera.orbit(dx, dy),
            Gesture::Pan => camera.pan(dx, dy),
            Gesture::Zoom => self.zoom(camera, (-dy * ZOOM_DRAG_RATE).exp2(), anchor),
        }
    }
}

/// A drag under way.
#[derive(Clone, Copy, Debug)]
struct Drag {
    gesture: Gesture,
    button: MouseButton,
    last: Point<Pixels>,
    /// Where the press landed, from the middle of the view: a zoom drag
    /// scales about it.
    anchor: [f32; 2],
}

/// What the element keeps between frames.
struct ViewState {
    /// The camera as last drawn, moved on by every event since: several
    /// events can arrive before the app draws again.
    camera: Camera,
    drag: Option<Drag>,
}

type ChangeHandler = Rc<dyn Fn(&Camera, &mut Window, &mut App)>;
type PaintHandler = Box<dyn FnOnce(&mut Draw, &mut App)>;

/// The scene's place in the window: it draws through a [`Camera`] and
/// reports the camera the user's gestures ask for. See the
/// [module](self) for the gestures.
///
/// It fills its parent unless styled otherwise (it takes gpui's style
/// methods), and its children are drawn over the scene.
#[derive(IntoElement)]
pub struct Viewport {
    id: ElementId,
    camera: Camera,
    home: Option<Camera>,
    buttons: Buttons,
    flat: bool,
    trackpad: bool,
    scale_range: [f32; 2],
    on_change: Option<ChangeHandler>,
    paint: Option<PaintHandler>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Viewport {
    /// A viewport showing the scene through `camera`.
    pub fn new(id: impl Into<ElementId>, camera: Camera) -> Self {
        Viewport {
            id: id.into(),
            camera,
            home: None,
            buttons: Buttons([
                Some(Gesture::Orbit),
                Some(Gesture::Orbit),
                Some(Gesture::Pan),
            ]),
            flat: false,
            trackpad: false,
            scale_range: SCALE_LIMITS,
            on_change: None,
            paint: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Called with the camera each gesture asks for. Store it and redraw:
    /// `cx.listener(|view, camera: &Camera, _, cx| { view.camera = *camera; cx.notify() })`.
    pub fn on_change(mut self, f: impl Fn(&Camera, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Paint the scene. `f` runs each frame with a [`Draw`] for this
    /// viewport's camera and bounds; what it paints is clipped to them.
    pub fn paint(mut self, f: impl FnOnce(&mut Draw, &mut App) + 'static) -> Self {
        self.paint = Some(Box::new(f));
        self
    }

    /// The view a double click goes back to.
    pub fn home(mut self, camera: Camera) -> Self {
        self.home = Some(camera);
        self
    }

    /// What dragging with `button` (left, middle or right) does; `None`
    /// leaves the button to the app, for a tool that selects or draws.
    pub fn drag(mut self, button: MouseButton, gesture: impl Into<Option<Gesture>>) -> Self {
        if let Some(slot) = Buttons::slot(button) {
            self.buttons.0[slot] = gesture.into();
        }
        self
    }

    /// A view that never turns, for a scene in a plane: orbit drags pan.
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }

    /// Let a two finger scroll move the view (orbit, or pan with Shift)
    /// and zoom only with Ctrl or Cmd held. A wheel still zooms. Off by
    /// default, because some platforms report a wheel the way they report
    /// a trackpad.
    pub fn trackpad(mut self) -> Self {
        self.trackpad = true;
        self
    }

    /// The smallest and largest scale gestures can reach, in points per
    /// scene unit.
    pub fn scale_range(mut self, min: f32, max: f32) -> Self {
        self.scale_range = [
            min.max(SCALE_LIMITS[0]),
            max.min(SCALE_LIMITS[1]).max(min.max(SCALE_LIMITS[0])),
        ];
        self
    }
}

impl Styled for Viewport {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Viewport {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Viewport {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Viewport {
            id,
            camera,
            home,
            buttons,
            flat,
            trackpad,
            scale_range,
            on_change,
            paint,
            children,
            style,
        } = self;
        let limits = Limits {
            scale: scale_range,
            flat,
        };
        let state = window.use_keyed_state(id, cx, |_, _| ViewState { camera, drag: None });
        // the palette's quiet line, for the ground grid
        let ground: Hsla = pal(cx).zero_line.into();
        let scene = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                // what is drawn is the truth the next events start from
                let dragging = state.update(cx, |s, _| {
                    s.camera = camera;
                    s.drag.is_some()
                });
                if let Some(paint) = paint {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        let mut draw = Draw {
                            window,
                            camera,
                            bounds,
                            ground,
                        };
                        paint(&mut draw, cx);
                    });
                }
                if dragging {
                    window.set_cursor_style(CursorStyle::ClosedHand, &hitbox);
                }
                let Some(on_change) = on_change else {
                    return;
                };
                let center = bounds.center();
                let from_center = move |at: Point<Pixels>| {
                    [f32::from(at.x - center.x), f32::from(at.y - center.y)]
                };
                // move the kept camera by `change` and tell the app if it moved
                let apply = {
                    let state = state.clone();
                    move |change: &dyn Fn(&mut Camera), window: &mut Window, cx: &mut App| {
                        let moved = state.update(cx, |s, _| {
                            let mut next = s.camera;
                            change(&mut next);
                            let next = limits.apply(&s.camera, next);
                            (next != s.camera).then(|| {
                                s.camera = next;
                                next
                            })
                        });
                        if let Some(next) = moved {
                            on_change(&next, window, cx);
                        }
                    }
                };

                {
                    let (state, hitbox, apply) = (state.clone(), hitbox.clone(), apply.clone());
                    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                            return;
                        }
                        if let (Some(home), MouseButton::Left, 2) = (home, e.button, e.click_count)
                        {
                            cx.stop_propagation();
                            state.update(cx, |s, _| s.drag = None);
                            apply(&|c| *c = home, window, cx);
                            return;
                        }
                        let Some(gesture) = buttons.gesture(e.button, e.modifiers.shift, flat)
                        else {
                            return;
                        };
                        cx.stop_propagation();
                        state.update(cx, |s, _| {
                            s.drag = Some(Drag {
                                gesture,
                                button: e.button,
                                last: e.position,
                                anchor: from_center(e.position),
                            })
                        });
                        window.refresh();
                    });
                }
                {
                    let (state, apply) = (state.clone(), apply.clone());
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let Some(drag) = state.read(cx).drag else {
                            return;
                        };
                        if e.pressed_button != Some(drag.button) {
                            // the button came up outside the window
                            state.update(cx, |s, _| s.drag = None);
                            window.refresh();
                            return;
                        }
                        let moved = e.position - drag.last;
                        state.update(cx, |s, _| {
                            if let Some(d) = &mut s.drag {
                                d.last = e.position;
                            }
                        });
                        let (dx, dy) = (f32::from(moved.x), f32::from(moved.y));
                        apply(
                            &|c| limits.step(c, drag.gesture, dx, dy, drag.anchor),
                            window,
                            cx,
                        );
                    });
                }
                {
                    let state = state.clone();
                    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let ended = state.update(cx, |s, _| {
                            let ours = s.drag.is_some_and(|d| d.button == e.button);
                            if ours {
                                s.drag = None;
                            }
                            ours
                        });
                        if ended {
                            window.refresh();
                        }
                    });
                }
                {
                    let (hitbox, apply) = (hitbox.clone(), apply.clone());
                    window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                            return;
                        }
                        cx.stop_propagation();
                        let delta = e.delta.pixel_delta(px(WHEEL_LINE));
                        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                        let anchor = from_center(e.position);
                        match scroll_gesture(trackpad, e.delta.precise(), e.modifiers, flat) {
                            Gesture::Zoom => apply(
                                &|c| limits.zoom(c, (dy * WHEEL_RATE).exp2(), anchor),
                                window,
                                cx,
                            ),
                            gesture => {
                                apply(&|c| limits.step(c, gesture, dx, dy, anchor), window, cx)
                            }
                        }
                    });
                }
                window.on_mouse_event(move |e: &PinchEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                        return;
                    }
                    cx.stop_propagation();
                    let anchor = from_center(e.position);
                    apply(&|c| limits.zoom(c, 1.0 + e.delta, anchor), window, cx);
                });
            },
        )
        .absolute()
        .size_full();

        let mut root = div().relative().size_full();
        root.style().refine(&style);
        root.child(scene).children(children)
    }
}

/// The scene's painter: lines, dots, a grid and the axes, placed through
/// the viewport's camera. For anything else, [`Draw::at`] gives the window
/// point of a scene point and [`Draw::window`] gpui's own paint calls.
pub struct Draw<'a> {
    window: &'a mut Window,
    camera: Camera,
    bounds: Bounds<Pixels>,
    /// The color [`Draw::ground`] draws in.
    ground: Hsla,
}

impl Draw<'_> {
    /// The camera the scene is drawn through.
    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    /// The viewport's place in the window.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// The window, for gpui's paint calls.
    pub fn window(&mut self) -> &mut Window {
        self.window
    }

    /// Where scene point `p` is drawn, in window coordinates.
    pub fn at(&self, p: [f32; 3]) -> Point<Pixels> {
        let center = self.bounds.center();
        let [x, y] = self
            .camera
            .project(p, [f32::from(center.x), f32::from(center.y)]);
        point(px(x), px(y))
    }

    /// A straight stroke `width` points wide between scene points.
    pub fn line(&mut self, from: [f32; 3], to: [f32; 3], width: f32, color: impl Into<Hsla>) {
        self.polyline([from, to], width, color);
    }

    /// One stroke `width` points wide through the scene points in order.
    pub fn polyline(
        &mut self,
        points: impl IntoIterator<Item = [f32; 3]>,
        width: f32,
        color: impl Into<Hsla>,
    ) {
        let mut path = PathBuilder::stroke(px(width));
        for (i, p) in points.into_iter().enumerate() {
            let at = self.at(p);
            if i == 0 {
                path.move_to(at);
            } else {
                path.line_to(at);
            }
        }
        // a stroke with no length (one point, or all on one spot) builds
        // no path
        if let Ok(path) = path.build() {
            self.window.paint_path(path, color.into());
        }
    }

    /// A filled disc of `radius` points at scene point `p`.
    pub fn dot(&mut self, p: [f32; 3], radius: f32, color: impl Into<Hsla>) {
        let at = self.at(p);
        let side = px(2.0 * radius);
        self.window.paint_quad(
            fill(
                Bounds::new(
                    point(at.x - px(radius), at.y - px(radius)),
                    size(side, side),
                ),
                color.into(),
            )
            .corner_radii(px(radius)),
        );
    }

    /// A grid through the origin spanned by the scene vectors `u` and
    /// `v`: `half` cells either way along each, one point wide.
    pub fn grid(&mut self, u: [f32; 3], v: [f32; 3], half: u32, color: impl Into<Hsla>) {
        let color = color.into();
        let far = half as f32;
        for i in -(half as i32)..=half as i32 {
            let i = i as f32;
            for (along, across) in [(u, v), (v, u)] {
                let base = add_scaled([0.0; 3], across, i);
                self.line(
                    add_scaled(base, along, -far),
                    add_scaled(base, along, far),
                    1.0,
                    color,
                );
            }
        }
    }

    /// The ground: a grid in the plane the up axis stands on, `half`
    /// cells of `spacing` scene units either way, in the palette's quiet
    /// line color.
    pub fn ground(&mut self, half: u32, spacing: f32) {
        let (u, v) = match self.camera.up {
            Up::Y => ([spacing, 0.0, 0.0], [0.0, 0.0, spacing]),
            Up::Z => ([spacing, 0.0, 0.0], [0.0, spacing, 0.0]),
        };
        self.grid(u, v, half, self.ground);
    }

    /// The x, y and z axes from the origin, `length` scene units long, in
    /// the theme's axis colors.
    pub fn axes(&mut self, length: f32) {
        for (i, color) in theme::AXIS_COLORS.into_iter().enumerate() {
            let mut end = [0.0; 3];
            end[i] = length;
            self.line([0.0; 3], end, 2.0, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn close3(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| close(a[i], b[i]))
    }

    const CENTER: [f32; 2] = [400.0, 300.0];

    #[test]
    fn a_level_view_puts_x_right_and_the_up_axis_up() {
        let y_up = Camera::flat(10.0);
        assert_eq!(y_up.project([1.0, 0.0, 0.0], CENTER), [410.0, 300.0]);
        assert_eq!(y_up.project([0.0, 1.0, 0.0], CENTER), [400.0, 290.0]);
        // z comes toward the viewer: it does not move on screen
        assert_eq!(y_up.project([0.0, 0.0, 1.0], CENTER), CENTER);
        assert!(close(y_up.depth([0.0, 0.0, 1.0]), 1.0));

        let z_up = Camera::flat(10.0).with_up(Up::Z);
        assert_eq!(z_up.project([1.0, 0.0, 0.0], CENTER), [410.0, 300.0]);
        assert_eq!(z_up.project([0.0, 0.0, 1.0], CENTER), [400.0, 290.0]);
        // y goes away from the viewer
        assert!(close(z_up.depth([0.0, 1.0, 0.0]), -1.0));
    }

    #[test]
    fn the_frame_is_right_handed_and_unit_whatever_the_turn() {
        for up in [Up::Y, Up::Z] {
            for (yaw, pitch) in [(0.0, 0.0), (0.6, 0.45), (-2.0, 1.2), (4.0, -FRAC_PI_2)] {
                let [r, u, t] = Camera::new(1.0).with_up(up).turned(yaw, pitch).axes();
                for v in [r, u, t] {
                    assert!(close(dot(v, v), 1.0));
                }
                assert!(close(dot(r, u), 0.0) && close(dot(u, t), 0.0));
                let cross = [
                    r[1] * u[2] - r[2] * u[1],
                    r[2] * u[0] - r[0] * u[2],
                    r[0] * u[1] - r[1] * u[0],
                ];
                assert!(close3(cross, t), "{up:?} {yaw} {pitch}");
            }
        }
    }

    #[test]
    fn looking_down_shows_the_ground_plane_face_on() {
        let top = Camera::new(10.0).turned(0.0, FRAC_PI_2);
        // x right, and z (toward the viewer when level) now runs down the screen
        let x = top.project([1.0, 0.0, 0.0], CENTER);
        let z = top.project([0.0, 0.0, 1.0], CENTER);
        assert!(close(x[0], 410.0) && close(x[1], 300.0));
        assert!(close(z[0], 400.0) && close(z[1], 310.0));
    }

    #[test]
    fn a_pan_moves_the_scene_with_the_pointer() {
        for up in [Up::Y, Up::Z] {
            let mut camera = Camera::new(40.0).with_up(up).turned(1.1, 0.7);
            let p = [0.3, -1.2, 2.0];
            let before = camera.project(p, CENTER);
            camera.pan(25.0, -40.0);
            let after = camera.project(p, CENTER);
            assert!(close(after[0] - before[0], 25.0));
            assert!(close(after[1] - before[1], -40.0));
        }
    }

    #[test]
    fn a_zoom_keeps_the_point_under_the_anchor_in_place() {
        let mut camera = Camera::new(40.0)
            .turned(0.4, 0.9)
            .looking_at([1.0, 2.0, 3.0]);
        let anchor = [120.0, -80.0];
        let at = [CENTER[0] + anchor[0], CENTER[1] + anchor[1]];
        let under = camera.unproject(at, CENTER);
        camera.zoom_about(2.5, anchor);
        assert!(close(camera.scale, 100.0));
        let now = camera.project(under, CENTER);
        assert!(close(now[0], at[0]) && close(now[1], at[1]));
        // about the middle, the target stays
        let target = camera.target;
        camera.zoom(0.5);
        assert!(close3(camera.target, target));
        // nonsense factors change nothing
        let was = camera;
        camera.zoom(0.0);
        camera.zoom(-2.0);
        camera.zoom(f32::NAN);
        assert_eq!(camera, was);
    }

    #[test]
    fn an_orbit_turns_about_the_target_and_stops_at_the_poles() {
        let mut camera = Camera::new(40.0).looking_at([1.0, 2.0, 3.0]);
        camera.orbit(50.0, 30.0);
        assert!(close(camera.yaw, 0.6 + 0.5) && close(camera.pitch, 0.45 + 0.3));
        // the target stays in the middle of the view
        assert!(close(camera.project(camera.target, CENTER)[0], CENTER[0]));
        camera.orbit(0.0, 10_000.0);
        assert_eq!(camera.pitch, FRAC_PI_2);
        camera.orbit(0.0, -10_000.0);
        assert_eq!(camera.pitch, -FRAC_PI_2);
    }

    #[test]
    fn unproject_undoes_project_on_the_target_plane() {
        let camera = Camera::new(64.0)
            .with_up(Up::Z)
            .turned(2.2, 0.3)
            .looking_at([-1.0, 0.5, 2.0]);
        let at = [433.0, 121.0];
        let p = camera.unproject(at, CENTER);
        assert!(close(camera.depth(p), 0.0));
        let back = camera.project(p, CENTER);
        assert!(close(back[0], at[0]) && close(back[1], at[1]));
    }

    #[test]
    fn fit_centers_the_box_and_fills_the_view_less_the_margin() {
        let mut camera = Camera::flat(1.0);
        camera.fit([-2.0, -1.0, 0.0], [2.0, 1.0, 0.0], [800.0, 600.0], 50.0);
        assert_eq!(camera.target, [0.0, 0.0, 0.0]);
        // the width decides: 4 units in 700 points
        assert!(close(camera.scale, 175.0));
        let corner = camera.project([2.0, 1.0, 0.0], CENTER);
        assert!(close(corner[0], 750.0));
        // turned, every corner still lands inside the margin
        let mut turned = Camera::new(1.0);
        turned.fit([0.0; 3], [3.0, 1.0, 2.0], [800.0, 600.0], 50.0);
        assert!(close3(turned.target, [1.5, 0.5, 1.0]));
        for corner in 0..8 {
            let far = [3.0, 1.0, 2.0];
            let p = [0, 1, 2].map(|i| if corner >> i & 1 == 0 { 0.0 } else { far[i] });
            let [x, y] = turned.project(p, CENTER);
            assert!((49.9..=750.1).contains(&x) && (49.9..=550.1).contains(&y));
        }
        // a box with no extent keeps the scale
        let mut point_box = Camera::flat(7.0);
        point_box.fit([1.0; 3], [1.0; 3], [800.0, 600.0], 0.0);
        assert_eq!(point_box.scale, 7.0);
        assert_eq!(point_box.target, [1.0; 3]);
    }

    #[test]
    fn the_clip_matrix_agrees_with_project() {
        let camera = Camera::new(55.0)
            .with_up(Up::Z)
            .turned(0.9, 0.5)
            .looking_at([0.4, -0.2, 1.0]);
        let size = [800.0, 600.0];
        let m = camera.clip_matrix(size, 10.0);
        for p in [[0.0, 0.0, 0.0], [1.0, 2.0, 3.0], [-4.0, 0.5, -1.5]] {
            let clip: [f32; 4] = std::array::from_fn(|row| {
                (0..3).map(|c| m[c][row] * p[c]).sum::<f32>() + m[3][row]
            });
            let [x, y] = camera.project(p, [400.0, 300.0]);
            assert!(close(clip[0], (x - 400.0) / 400.0));
            assert!(close(clip[1], -(y - 300.0) / 300.0));
            assert!(close(clip[2], 0.5 - camera.depth(p) / 20.0));
            assert_eq!(clip[3], 1.0);
        }
    }

    #[test]
    fn shift_pans_and_a_flat_view_never_orbits() {
        let buttons = Buttons([
            Some(Gesture::Orbit),
            Some(Gesture::Orbit),
            Some(Gesture::Pan),
        ]);
        let gesture = |b, shift, flat| buttons.gesture(b, shift, flat);
        assert_eq!(
            gesture(MouseButton::Left, false, false),
            Some(Gesture::Orbit)
        );
        assert_eq!(gesture(MouseButton::Left, true, false), Some(Gesture::Pan));
        assert_eq!(
            gesture(MouseButton::Middle, false, true),
            Some(Gesture::Pan)
        );
        assert_eq!(
            gesture(MouseButton::Right, false, false),
            Some(Gesture::Pan)
        );
        // a button left to the app starts nothing, Shift or not
        let free = Buttons([None, Some(Gesture::Zoom), None]);
        assert_eq!(free.gesture(MouseButton::Left, true, false), None);
        assert_eq!(
            free.gesture(MouseButton::Middle, true, true),
            Some(Gesture::Zoom)
        );
        assert_eq!(
            free.gesture(
                MouseButton::Navigate(NavigationDirection::Back),
                false,
                false
            ),
            None
        );
    }

    #[test]
    fn a_scroll_zooms_unless_a_trackpad_is_asked_to_move_the_view() {
        let none = Modifiers::none();
        let shift = Modifiers {
            shift: true,
            ..none
        };
        let ctrl = Modifiers {
            control: true,
            ..none
        };
        // off: everything zooms
        assert_eq!(scroll_gesture(false, true, none, false), Gesture::Zoom);
        assert_eq!(scroll_gesture(false, false, shift, false), Gesture::Zoom);
        // on: a wheel still zooms, two fingers move the view
        assert_eq!(scroll_gesture(true, false, none, false), Gesture::Zoom);
        assert_eq!(scroll_gesture(true, true, none, false), Gesture::Orbit);
        assert_eq!(scroll_gesture(true, true, shift, false), Gesture::Pan);
        assert_eq!(scroll_gesture(true, true, none, true), Gesture::Pan);
        assert_eq!(scroll_gesture(true, true, ctrl, false), Gesture::Zoom);
    }

    #[test]
    fn the_limits_hold_the_scale_and_a_flat_views_turn() {
        let limits = Limits {
            scale: [10.0, 100.0],
            flat: false,
        };
        // a zoom past the limit stops on it, still about its anchor
        let mut camera = Camera::flat(80.0);
        let anchor = [50.0, -20.0];
        let at = [CENTER[0] + anchor[0], CENTER[1] + anchor[1]];
        let under = camera.unproject(at, CENTER);
        limits.zoom(&mut camera, 2.0, anchor);
        assert!(close(camera.scale, 100.0));
        let now = camera.project(under, CENTER);
        assert!(close(now[0], at[0]) && close(now[1], at[1]));
        // at the limit, more of the same changes nothing
        let was = camera;
        limits.zoom(&mut camera, 2.0, anchor);
        assert_eq!(camera, was);
        limits.zoom(&mut camera, 0.001, [0.0, 0.0]);
        assert!(close(camera.scale, 10.0));
        // a camera the app put outside the range only comes back toward it
        let mut outside = Camera::flat(400.0);
        limits.zoom(&mut outside, 2.0, [0.0, 0.0]);
        assert_eq!(outside.scale, 400.0);
        limits.zoom(&mut outside, 0.5, [0.0, 0.0]);
        assert!(close(outside.scale, 200.0));
        // a zoom drag: up zooms in
        let mut dragged = Camera::flat(20.0);
        limits.step(&mut dragged, Gesture::Zoom, 0.0, -140.0, [0.0, 0.0]);
        assert!(close(dragged.scale, 40.0));

        let flat = Limits {
            scale: SCALE_LIMITS,
            flat: true,
        };
        let was = Camera::flat(20.0);
        let mut next = was;
        next.orbit(40.0, 40.0);
        next.pan(5.0, 0.0);
        let kept = flat.apply(&was, next);
        assert_eq!((kept.yaw, kept.pitch), (0.0, 0.0));
        assert_eq!(kept.target, next.target);
    }
}
