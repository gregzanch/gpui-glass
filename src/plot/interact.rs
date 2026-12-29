//! What the pointer does to a [`Plot`](super::Plot): the wheel zooms and
//! pans, a drag pans or moves an annotation, a double click fits the data
//! again, and a right press says what the menu is for.
//!
//! | Where | Wheel | Shift + wheel | Cmd/Ctrl + wheel | Drag | Double click |
//! | --- | --- | --- | --- | --- | --- |
//! | The plot | zoom both axes about the pointer | pan along x | zoom both axes | pan | fit the data, the plot's own scales |
//! | An axis | zoom that axis | pan that axis | zoom that axis | pan that axis | fit that axis |
//!
//! A sideways scroll (a trackpad, or a wheel that Shift turns sideways)
//! counts like an upright one.

use std::rc::Rc;

use gpui_kit::*;

use super::axis::{panned, zoomed};
use super::paint::{Frame, Grip, Grips, PlotMap};
use super::state::{Annotation, AxisState, Drag, PlotEditor, PlotState, PlotZoom, Target};

/// How close to a trace, in points, a right press counts as on it.
const ON_TRACE: f32 = 7.0;
/// How close to a trace a new callout snaps to it.
const SNAP: f32 = 28.0;

/// A part of the plot the pointer can be over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Well,
    /// 0: the x axis under the well. 1: the y axis beside it.
    Axis(usize),
}

pub(crate) fn zone(map: &PlotMap, at: Point<Pixels>) -> Option<Zone> {
    if map.well.contains(&at) {
        Some(Zone::Well)
    } else if map.x_axis().contains(&at) {
        Some(Zone::Axis(0))
    } else if map.y_axis().contains(&at) {
        Some(Zone::Axis(1))
    } else {
        None
    }
}

/// The grip under `at`, if any.
pub(crate) fn grip_at(grips: &Grips, at: Point<Pixels>) -> Option<Grip> {
    grips
        .iter()
        .find(|(_, bounds)| bounds.contains(&at))
        .map(|(grip, _)| *grip)
}

/// The pointer shape for where it is.
pub(crate) fn cursor(
    frame: &Frame,
    map: &PlotMap,
    grips: &Grips,
    at: Point<Pixels>,
    cx: &App,
) -> CursorStyle {
    match grip_at(grips, at) {
        Some(Grip::Line(i)) => match frame.annotations.get(i) {
            Some(Annotation::Line(l)) if l.vertical => CursorStyle::ResizeLeftRight,
            _ => CursorStyle::ResizeUpDown,
        },
        Some(_) => CursorStyle::PointingHand,
        None if frame.cursor_at(map, at).is_some() => CursorStyle::ResizeLeftRight,
        None => match zone(map, at) {
            Some(Zone::Axis(_)) if frame.state.read(cx).navigation_locked => CursorStyle::Arrow,
            Some(Zone::Axis(0)) => CursorStyle::ResizeLeftRight,
            Some(Zone::Axis(_)) => CursorStyle::ResizeUpDown,
            Some(Zone::Well) => CursorStyle::Crosshair,
            None => CursorStyle::Arrow,
        },
    }
}

impl Frame {
    /// Show `span` (axis positions) on `axis`: in the state, or for a
    /// linked x axis in the link, as values.
    fn show(&self, state: &mut PlotState, axis: usize, span: Option<[f64; 2]>, cx: &mut App) {
        let values = span.map(|s| s.map(|at| self.scales[axis].value(at)));
        match (&self.link_x, axis) {
            (Some(link), 0) => link.update(cx, |link, cx| {
                link.span = values;
                cx.notify();
            }),
            (_, 0) => state.x.span = values,
            _ => state.y.span = values,
        }
    }

    /// Tell the app what the axes show now.
    fn report(&self, state: &PlotState, window: &mut Window, cx: &mut App) {
        if let Some(on_zoom) = &self.on_zoom {
            let x = match &self.link_x {
                Some(link) => link.read(cx).span,
                None => state.x.span,
            };
            on_zoom(PlotZoom { x, y: state.y.span }, window, cx);
        }
    }

    /// What a right press at `at` is on.
    fn target(&self, map: &PlotMap, grips: &Grips, at: Point<Pixels>) -> Option<Target> {
        if let Some(grip) = grip_at(grips, at) {
            return Some(Target::Annotation(grip.index()));
        }
        match zone(map, at)? {
            Zone::Axis(axis) => Some(Target::Axis(axis)),
            Zone::Well => {
                let near = self.nearest_trace(at, map);
                match near {
                    Some((index, sample, distance)) if distance <= ON_TRACE => Some(Target::Trace(
                        self.traces[index].series.name.clone(),
                        sample,
                    )),
                    _ => Some(Target::Well(
                        map.values(at),
                        near.filter(|(_, _, d)| *d <= SNAP)
                            .map(|(i, sample, _)| (self.traces[i].series.name.clone(), sample)),
                    )),
                }
            }
        }
    }

    /// Move annotation `grip` belongs to with the pointer at `at`.
    fn move_annotation(
        &self,
        state: &mut PlotState,
        drag: &Drag,
        map: &PlotMap,
        at: Point<Pixels>,
    ) {
        let well = map.well;
        // inside the well, so the annotation never leaves the view
        let at = point(
            at.x.clamp(well.left(), well.right()),
            at.y.clamp(well.top(), well.bottom()),
        );
        match drag {
            Drag::Line(i) => {
                if let Some(Annotation::Line(l)) = state.annotations.get_mut(*i) {
                    let value = map.values(at)[if l.vertical { 0 } else { 1 }];
                    if value.is_finite() {
                        l.value = value;
                    }
                }
            }
            Drag::Tip(i) => {
                if let Some(Annotation::Callout(c)) = state.annotations.get_mut(*i) {
                    // the box stays where it is: only the arrow turns
                    let middle = map
                        .point(c.at)
                        .map(|tip| tip + point(px(c.offset[0]), px(c.offset[1])));
                    let snapped = c
                        .trace
                        .as_ref()
                        .and_then(|_| self.nearest_trace(at, map))
                        .map(|(index, sample, _)| (sample, self.traces[index].series.name.clone()));
                    match snapped {
                        Some((sample, name)) => {
                            c.at = sample;
                            c.trace = Some(name);
                        }
                        None => c.at = map.values(at),
                    }
                    if let (Some(middle), Some(tip)) = (middle, map.point(c.at)) {
                        c.offset = [(middle.x - tip.x).as_f32(), (middle.y - tip.y).as_f32()];
                    }
                }
            }
            Drag::Box(i, grab) => {
                if let Some(Annotation::Callout(c)) = state.annotations.get_mut(*i) {
                    if let Some(tip) = map.point(c.at) {
                        let middle = at + *grab;
                        c.offset = [(middle.x - tip.x).as_f32(), (middle.y - tip.y).as_f32()];
                    }
                }
            }
            Drag::Pan { .. } | Drag::Cursor(_) => {}
        }
    }
}

/// Hear the pointer for this frame.
pub(crate) fn listen(
    frame: Rc<Frame>,
    map: PlotMap,
    grips: Grips,
    hitbox: Hitbox,
    window: &mut Window,
) {
    let grips = Rc::new(grips);
    let (w, h) = (
        map.well.size.width.as_f32() as f64,
        map.well.size.height.as_f32() as f64,
    );

    // a right press: note what it is on before the menu opens for it
    {
        let (frame, grips, hitbox) = (frame.clone(), grips.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture
                || e.button != MouseButton::Right
                || !hitbox.is_hovered(window)
            {
                return;
            }
            let target = frame.target(&map, &grips, e.position);
            frame.state.update(cx, |state, cx| {
                state.live.target = target;
                state.live.target_at = e.position;
                state.live.editor = None;
                state.live.drag = None;
                cx.notify();
            });
        });
    }

    {
        let (frame, grips, hitbox) = (frame.clone(), grips.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || e.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }
            let grip = grip_at(&grips, e.position);
            let zone = zone(&map, e.position);
            if grip.is_none() && zone.is_none() {
                return;
            }
            cx.stop_propagation();
            frame.state.clone().update(cx, |state, cx| {
                cx.notify();
                // a press beside an open editor closes it, and does no more
                if state.live.editor.take().is_some() && grip.is_none() {
                    return;
                }
                if let Some(grip) = grip {
                    if e.click_count >= 2 {
                        state.live.editor =
                            Some((PlotEditor::Annotation(grip.index()), e.position));
                        return;
                    }
                    state.live.drag = Some(match grip {
                        Grip::Tip(i) => Drag::Tip(i),
                        Grip::Line(i) => Drag::Line(i),
                        Grip::Box(i) => {
                            let middle = grips
                                .iter()
                                .find(|(g, _)| *g == grip)
                                .map_or(e.position, |(_, bounds)| bounds.center());
                            Drag::Box(i, middle - e.position)
                        }
                    });
                    return;
                }
                if let Some(i) = frame.cursor_at(&map, e.position) {
                    state.live.drag = Some(Drag::Cursor(i));
                    return;
                }
                if state.navigation_locked {
                    return;
                }
                let (pan_x, pan_y) = match zone {
                    Some(Zone::Well) => (!frame.locked[0], !frame.locked[1]),
                    Some(Zone::Axis(axis)) => (axis == 0, axis == 1),
                    None => return,
                };
                if e.click_count >= 2 {
                    // back to the whole of the data, on the plot's own scale
                    state.live.drag = None;
                    let whole = zone == Some(Zone::Well);
                    if whole || pan_x {
                        frame.show(state, 0, None, cx);
                        state.x = AxisState::default();
                    }
                    if whole || pan_y {
                        state.y = AxisState::default();
                    }
                    frame.report(state, window, cx);
                    return;
                }
                state.live.drag = Some(Drag::Pan {
                    at: e.position,
                    x: pan_x.then_some(frame.spans[0]),
                    y: pan_y.then_some(frame.spans[1]),
                });
            });
        });
    }

    {
        let (frame, hitbox) = (frame.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let hover = (hitbox.is_hovered(window) && map.bounds.contains(&e.position))
                .then_some(e.position);
            let drag = frame.state.read(cx).live.drag.clone();
            if let Some(Drag::Cursor(i)) = &drag {
                if e.dragging() {
                    if let Some(cursors) = &frame.cursors {
                        let pos = point(
                            e.position.x.clamp(map.well.left(), map.well.right()),
                            e.position.y,
                        );
                        cursors.move_to(*i, map.values(pos)[0], window, cx);
                        return;
                    }
                }
            }
            if let Some(drag) = drag {
                frame.state.clone().update(cx, |state, cx| {
                    state.live.hover = hover;
                    cx.notify();
                    if !e.dragging()
                        || (state.navigation_locked && matches!(drag, Drag::Pan { .. }))
                    {
                        // The button came up outside the window or the app locked the view.
                        state.live.drag = None;
                        return;
                    }
                    match &drag {
                        Drag::Pan { at, x, y } => {
                            let dx = (e.position.x - at.x).as_f32() as f64 / w;
                            let dy = (e.position.y - at.y).as_f32() as f64 / h;
                            if let Some(x) = x {
                                frame.show(state, 0, Some(panned(*x, -dx)), cx);
                            }
                            if let Some(y) = y {
                                frame.show(state, 1, Some(panned(*y, dy)), cx);
                            }
                            frame.report(state, window, cx);
                        }
                        other => frame.move_annotation(state, other, &map, e.position),
                    }
                });
                return;
            }
            if frame.state.read(cx).live.hover != hover {
                frame.state.update(cx, |state, cx| {
                    state.live.hover = hover;
                    cx.notify();
                });
            }
        });
    }

    {
        let frame = frame.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && frame.state.read(cx).live.drag.is_some() {
                frame.state.update(cx, |state, cx| {
                    state.live.drag = None;
                    cx.notify();
                });
            }
        });
    }

    window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || !hitbox.is_hovered(window)
            || frame.state.read(cx).navigation_locked
        {
            return;
        }
        let Some(zone) = zone(&map, e.position) else {
            return;
        };
        let delta = e.delta.pixel_delta(px(16.0));
        let (dx, dy) = (delta.x.as_f32() as f64, delta.y.as_f32() as f64);
        let turn = if dx.abs() > dy.abs() { dx } else { dy };
        if turn == 0.0 {
            return;
        }
        cx.stop_propagation();
        let zoom_key = e.modifiers.platform || e.modifiers.control;
        let pan = e.modifiers.shift && !zoom_key;
        // a wheel notch (about 48 px) is a tenth closer or further
        let factor = (1.0022f64).powf(-turn).clamp(0.5, 2.0);
        // where the pointer is along each axis, 0 to 1
        let fx = ((e.position.x - map.well.left()).as_f32() as f64 / w).clamp(0.0, 1.0);
        let fy = ((map.well.bottom() - e.position.y).as_f32() as f64 / h).clamp(0.0, 1.0);
        let axes: &[usize] = match (zone, pan) {
            (Zone::Axis(0), _) => &[0],
            (Zone::Axis(_), _) => &[1],
            // over the plot Shift pans along x, or along y when x is locked
            (Zone::Well, true) if frame.locked[0] => &[1],
            (Zone::Well, true) => &[0],
            (Zone::Well, false) => match frame.locked {
                [false, false] => &[0, 1],
                [false, true] => &[0],
                [true, false] => &[1],
                [true, true] => &[],
            },
        };
        frame.state.clone().update(cx, |state, cx| {
            for &axis in axes {
                let span = frame.spans[axis];
                let next = if pan {
                    // the data follows the scroll
                    let by = if axis == 0 { -turn / w } else { turn / h };
                    panned(span, by)
                } else {
                    let at = if axis == 0 { fx } else { fy };
                    zoomed(span, frame.homes[axis], at, factor)
                };
                frame.show(state, axis, Some(next), cx);
            }
            frame.report(state, window, cx);
            cx.notify();
        });
    });
}
