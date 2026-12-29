//! Pointer capture shared by the range rail and the graphical editors.
use gpui_kit::*;
use std::rc::Rc;

use crate::motion::child_id;

pub(crate) type Rect = Bounds<Pixels>;
pub(crate) type Pos = Point<Pixels>;

/// The response to a press owns the original grab offset, not a position
/// accumulated over a sequence of repaints.
pub(crate) type Move = Rc<dyn Fn(Pos, Rect, &mut Window, &mut App)>;

pub(crate) fn surface(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
    paint: impl Fn(Rect, f32, &mut Window, &mut App) + 'static,
    press: impl Fn(&MouseDownEvent, Rect, &mut Window, &mut App) -> Option<Move> + 'static,
) -> impl IntoElement {
    surface_with_release(id, window, cx, paint, press, |_, _, _, _| {})
}

pub(crate) fn surface_with_release(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
    paint: impl Fn(Rect, f32, &mut Window, &mut App) + 'static,
    press: impl Fn(&MouseDownEvent, Rect, &mut Window, &mut App) -> Option<Move> + 'static,
    release: impl Fn(Pos, Rect, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let capture = window.use_keyed_state(child_id(id, "drag"), cx, |_, _| None::<Move>);
    let emphasis =
        crate::motion::eased_flag(child_id(id, "grip"), capture.read(cx).is_some(), window, cx);
    canvas(
        |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hit, w, cx| {
            if bounds.size.width <= px(1.) || bounds.size.height <= px(1.) {
                return;
            }
            w.with_content_mask(Some(ContentMask { bounds }), |w| {
                paint(bounds, emphasis, w, cx)
            });
            let down = capture.clone();
            w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                if phase == DispatchPhase::Bubble
                    && e.button == MouseButton::Left
                    && hit.is_hovered(w)
                {
                    let drag = press(e, bounds, w, cx);
                    down.update(cx, |s, cx| {
                        *s = drag;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            });
            let moving = capture.clone();
            w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                if let Some(action) = moving.read(cx).clone() {
                    if e.dragging() {
                        action(e.position, bounds, w, cx);
                        cx.stop_propagation();
                    } else {
                        moving.update(cx, |s, cx| {
                            *s = None;
                            cx.notify();
                        });
                    }
                }
            });
            w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                if phase == DispatchPhase::Capture
                    && e.button == MouseButton::Left
                    && capture.read(cx).is_some()
                {
                    capture.update(cx, |s, cx| {
                        *s = None;
                        cx.notify();
                    });
                    release(e.position, bounds, w, cx);
                }
            });
        },
    )
    .size_full()
}

pub(crate) fn stroke(
    w: &mut Window,
    color: Rgba,
    width: f32,
    points: impl IntoIterator<Item = Pos>,
) {
    let mut points = points.into_iter();
    let Some(first) = points.next() else { return };
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(first);
    for pt in points {
        path.line_to(pt);
    }
    if let Ok(path) = path.build() {
        w.paint_path(path, color);
    }
}

pub(crate) fn dot(w: &mut Window, at: Pos, radius: f32, color: Rgba) {
    let r = px(radius);
    w.paint_quad(fill(Bounds::new(at - point(r, r), size(r * 2., r * 2.)), color).corner_radii(r));
}
