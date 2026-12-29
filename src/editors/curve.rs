use super::*;
use crate::{drag, widgets::ChangeHandler};
use std::rc::Rc;

/// How to interpolate between successive knots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    /// Straight lines.
    #[default]
    Linear,
    /// Cubic Hermite with tangents from adjacent knots.
    Spline,
    /// Cubic Bézier, with handles a third of the way along each interval.
    Bezier,
}

/// One point of a normalized transfer function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    /// Horizontal position, increasing from left to right.
    pub x: f32,
    /// Vertical position, increasing upwards.
    pub y: f32,
    /// Incoming and outgoing Bézier handle heights.
    pub handles: [f32; 2],
}
impl Knot {
    /// Start with horizontal handles.
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            handles: [y, y],
        }
    }
}

/// A normalized curve. Outside the knots, the end values hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    knots: Vec<Knot>,
    /// Switching modes keeps the Bézier handles.
    pub interpolation: Interpolation,
}
impl Curve {
    /// Requires at least two knots with strictly increasing x and all
    /// coordinates (including handle heights) in 0..=1.
    pub fn new(knots: Vec<Knot>, interpolation: Interpolation) -> Option<Self> {
        (knots.len() >= 2
            && knots.windows(2).all(|k| k[0].x < k[1].x)
            && knots.iter().all(|k| {
                [k.x, k.y, k.handles[0], k.handles[1]]
                    .iter()
                    .all(|v| (0.0..=1.).contains(v))
            }))
        .then_some(Self {
            knots,
            interpolation,
        })
    }
    /// The current points, in x order.
    pub fn knots(&self) -> &[Knot] {
        &self.knots
    }
    /// Evaluate the curve. Spline overshoot is clipped to the unit interval.
    pub fn sample(&self, x: f32) -> f32 {
        let k = &self.knots;
        let j = k.partition_point(|k| k.x < x);
        if j == 0 {
            return k[0].y;
        }
        if j == k.len() {
            return k[j - 1].y;
        }
        let i = j - 1;
        let (a, b) = (k[i], k[j]);
        let dx = b.x - a.x;
        let t = (x - a.x) / dx;
        let u = 1. - t;
        let (p, q) = match self.interpolation {
            Interpolation::Linear => return u * a.y + t * b.y,
            Interpolation::Bezier => (a.handles[1], b.handles[0]),
            Interpolation::Spline => {
                let prev = k[i.saturating_sub(1)];
                let next = k[(j + 1).min(k.len() - 1)];
                (
                    a.y + (b.y - prev.y) * (dx / (b.x - prev.x)) / 3.,
                    b.y - (next.y - a.y) * (dx / (next.x - a.x)) / 3.,
                )
            }
        };
        (u * u * u * a.y + 3. * u * t * (u * p + t * q) + t * t * t * b.y).clamp(0., 1.)
    }
    fn adjust(&mut self, i: usize, handle: Option<usize>, x: f32, y: f32) {
        let y = y.clamp(0., 1.);
        if let Some(h) = handle {
            self.knots[i].handles[h] = y;
            return;
        }
        let lo = if i == 0 {
            0.
        } else {
            self.knots[i - 1].x + 0.001
        };
        let hi = self.knots.get(i + 1).map_or(1., |k| k.x - 0.001);
        let k = &mut self.knots[i];
        if lo <= hi {
            k.x = x.clamp(lo, hi);
        }
        k.handles = k.handles.map(|h| (h + y - k.y).clamp(0., 1.));
        k.y = y;
    }
    fn handles(&self) -> impl Iterator<Item = (usize, usize, f32, f32)> + '_ {
        self.knots.windows(2).enumerate().flat_map(|(i, p)| {
            let d = (p[1].x - p[0].x) / 3.;
            [
                (i, 1, p[0].x + d, p[0].handles[1]),
                (i + 1, 0, p[1].x - d, p[1].handles[0]),
            ]
        })
    }
}

/// Drag knots or their Bézier handles. Double-click empty space to add
/// a knot, or an existing one to remove it (at least two remain).
#[derive(IntoElement)]
pub struct CurveEditor {
    id: ElementId,
    curve: Curve,
    change: ChangeHandler<Curve>,
    height: f32,
}
impl CurveEditor {
    /// Report the entire updated curve after each edit.
    pub fn new(
        id: impl Into<ElementId>,
        curve: &Curve,
        change: impl Fn(Curve, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            curve: curve.clone(),
            change: Rc::new(change),
            height: 180.,
        }
    }
    /// Drawing height in points.
    pub fn height(mut self, h: f32) -> Self {
        if h.is_finite() {
            self.height = h.clamp(70., 4096.);
        }
        self
    }
}
fn area(b: Rect) -> Rect {
    let inset = point(px(9.).min(b.size.width * 0.25), px(9.));
    Bounds::from_corners(b.origin + inset, b.bottom_right() - inset)
}
fn at(b: Rect, x: f32, y: f32) -> Pos {
    point(b.left() + b.size.width * x, b.bottom() - b.size.height * y)
}
impl RenderOnce for CurveEditor {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            curve,
            change,
            height,
        } = self;
        let model = Rc::new(curve);
        let paint = model.clone();
        let selected = w.use_keyed_state(crate::motion::child_id(&id, "point"), cx, |_, _| 0usize);
        let active = (*selected.read(cx)).min(model.knots.len() - 1);
        let keys = model.clone();
        let key_change = change.clone();
        let pick = selected.clone();
        let handles = crate::motion::eased_flag(
            crate::motion::child_id(&id, "handles"),
            model.interpolation == Interpolation::Bezier,
            w,
            cx,
        );
        let surface = drag::surface(
            &id,
            w,
            cx,
            move |b, grip, w, cx| {
                let b = area(b);
                let p = pal(cx);
                for i in 0..=4 {
                    let f = i as f32 / 4.;
                    drag::stroke(w, p.graticule, 1., [at(b, f, 0.), at(b, f, 1.)]);
                    drag::stroke(w, p.graticule, 1., [at(b, 0., f), at(b, 1., f)]);
                }
                let n = b.size.width.as_f32().clamp(32., 2048.) as usize;
                drag::stroke(
                    w,
                    accent(cx),
                    2.,
                    (0..=n).map(|i| {
                        let x = i as f32 / n as f32;
                        at(b, x, paint.sample(x))
                    }),
                );
                if handles > 0. {
                    for (i, _, x, y) in paint.handles() {
                        let k = paint.knots[i];
                        drag::stroke(
                            w,
                            crate::theme::fade(p.muted, handles),
                            1.,
                            [at(b, k.x, k.y), at(b, x, y)],
                        );
                        drag::dot(w, at(b, x, y), 3.5 * handles, p.live);
                    }
                }
                for (i, k) in paint.knots.iter().enumerate() {
                    if i == active {
                        drag::dot(w, at(b, k.x, k.y), 7. + grip * 2., accent(cx));
                    }
                    drag::dot(w, at(b, k.x, k.y), 4.5, p.pure_white);
                }
            },
            move |e, b, w, cx| {
                let b = area(b);
                let [x, y] = fraction(e.position, b);
                let knot = model
                    .knots
                    .iter()
                    .position(|k| near(e.position, at(b, k.x, k.y)));
                let handle = model.handles().find(|&(_, _, x, y)| {
                    model.interpolation == Interpolation::Bezier && near(e.position, at(b, x, y))
                });
                if e.click_count >= 2 && handle.is_none() {
                    let mut next = (*model).clone();
                    if let Some(i) = knot {
                        if next.knots.len() <= 2 {
                            return None;
                        }
                        next.knots.remove(i);
                    } else {
                        let i = next.knots.partition_point(|k| k.x < x);
                        if next.knots.iter().any(|k| (k.x - x).abs() < 0.001) {
                            return None;
                        }
                        next.knots.insert(i, Knot::new(x, 1. - y));
                    }
                    change(next, w, cx);
                    return None;
                }
                let (i, h) = match knot {
                    Some(i) => (i, None),
                    None => {
                        let (i, h, _, _) = handle?;
                        (i, Some(h))
                    }
                };
                pick.update(cx, |v, cx| {
                    *v = i;
                    cx.notify();
                });
                let (original, change) = (model.clone(), change.clone());
                Some(Rc::new(move |pos, b, w, cx| {
                    let [x, y] = fraction(pos, area(b));
                    let mut next = (*original).clone();
                    next.adjust(i, h, x, 1. - y);
                    change(next, w, cx);
                }))
            },
        );
        panel(id, "curve-editor", height, cx)
            .child(surface)
            .on_key_down(move |e, w, cx| {
                let mut next = (*keys).clone();
                let k = next.knots[active];
                match e.keystroke.key.as_str() {
                    "left" | "right" => selected.update(cx, |s, cx| {
                        *s = if e.keystroke.key == "left" {
                            active.saturating_sub(1)
                        } else {
                            (active + 1).min(keys.knots.len() - 1)
                        };
                        cx.notify();
                    }),
                    "up" | "down" => {
                        next.adjust(
                            active,
                            None,
                            k.x,
                            k.y + if e.keystroke.key == "up" { 0.01 } else { -0.01 },
                        );
                        key_change(next, w, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            })
    }
}
