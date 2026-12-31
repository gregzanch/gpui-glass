//! Drops that an app moves itself.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::*;

use super::drops::{area, loose_swing};
use super::fluid::{blobs, Bridge, Drop, Fluid, Rect};
use super::paint_shape;
use super::plan::{mean, Outline, Painted};
use super::style::MorphStyle;
use crate::motion::{child_id, lerp, Tween};

/// One drop of [`Droplets`]: a box with round corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Droplet {
    /// Where it is, beside the top left corner of the [`Droplets`].
    pub bounds: Bounds<Pixels>,
    /// Its corner radius, in points. More than half its shorter side makes
    /// it a ball or a pill.
    pub radius: f32,
    /// Its color. Drops that have run together share the mean of theirs.
    pub fill: Rgba,
}

/// Shapes that run together when they come close and part when they are
/// drawn away from each other, wherever the app puts them: for markers,
/// for something that is dragged, or to try a [`MorphStyle`] by hand.
///
/// Two drops join when the gap between them is down to
/// [`join`](MorphStyle::join), and hold on until it is past
/// [`release`](MorphStyle::release). It fills its parent and takes no
/// presses. With less motion asked for they join and part at once and do
/// not swing.
///
/// ```no_run
/// use gpui_glass::prelude::*;
/// use gpui_glass::transition::{Droplet, Droplets, MorphStyle};
///
/// fn two(x: f32, cx: &App) -> impl IntoElement {
///     let drop = |x: f32| Droplet {
///         bounds: Bounds::new(point(px(x), px(20.0)), size(px(48.0), px(48.0))),
///         radius: 24.0,
///         fill: pal(cx).blue,
///     };
///     div()
///         .relative()
///         .h(px(90.0))
///         .child(Droplets::new("two", [drop(20.0), drop(x)]).style(MorphStyle::rain()))
/// }
/// ```
#[derive(IntoElement)]
pub struct Droplets {
    id: ElementId,
    drops: Vec<Droplet>,
    style: MorphStyle,
}

impl Droplets {
    /// `drops`, in an order that stays the same from frame to frame. `id`
    /// is unique among its siblings.
    pub fn new(id: impl Into<ElementId>, drops: impl IntoIterator<Item = Droplet>) -> Self {
        Droplets {
            id: id.into(),
            drops: drops.into_iter().collect(),
            style: MorphStyle::rain(),
        }
    }

    /// How they join and part, [`MorphStyle::rain`] unless told. What is
    /// about time and way in it is only used for the neck and the swing.
    pub fn style(mut self, style: MorphStyle) -> Self {
        self.style = style.sound();
        self
    }
}

/// Two drops that hold on to each other, or have just let go.
struct Bond {
    holds: bool,
    neck: Tween,
    /// When it last changed, for the swing.
    since: Option<Instant>,
}

#[derive(Default)]
struct Bonds(HashMap<(usize, usize), Bond>);

/// The width of the gap between two boxes, 0 when they touch.
fn gap(a: Rect, b: Rect) -> f32 {
    let x = (a.x.max(b.x) - a.right().min(b.right())).max(0.0);
    let y = (a.y.max(b.y) - a.bottom().min(b.bottom())).max(0.0);
    x.hypot(y)
}

/// The gap between two drops along the line between their middles, which
/// for round ones is less wide across a corner than that of their boxes.
fn between(a: &Drop, b: &Drop) -> f32 {
    let (ca, cb) = (a.rect.center(), b.rect.center());
    // from the point of each that is nearest to the other's middle
    let mid = [(ca[0] + cb[0]) * 0.5, (ca[1] + cb[1]) * 0.5];
    let round = a.distance(mid[0], mid[1]) + b.distance(mid[0], mid[1]);
    round.max(gap(a.rect, b.rect)).max(0.0)
}

impl Bonds {
    /// Take the drops as they are at `now`: the blends between them, how
    /// each swings, and whether anything is still moving.
    fn step(
        &mut self,
        drops: &mut [Drop],
        s: &MorphStyle,
        now: Instant,
        still: bool,
    ) -> (Vec<(usize, usize, Bridge)>, bool) {
        self.0.retain(|&(_, j), _| j < drops.len());
        let snap = s.seconds.clamp(0.05, 10.0) * s.snap;
        let swing_s = s.seconds.clamp(0.05, 10.0) * (1.0 - s.meet);
        // it cannot let go nearer than it takes hold
        let release = s.release.max(s.join);
        let (mut reaches, mut moving) = (Vec::new(), false);
        let mut swings = vec![(0.0f32, true); drops.len()];
        for j in 1..drops.len() {
            for i in 0..j {
                let gap = between(&drops[i], &drops[j]);
                let known = self.0.contains_key(&(i, j));
                if !known && gap > s.join {
                    continue;
                }
                let bond = self.0.entry((i, j)).or_insert(Bond {
                    holds: false,
                    neck: Tween::at(0.0),
                    since: None,
                });
                let holds = gap <= if bond.holds { release } else { s.join };
                if holds != bond.holds {
                    bond.holds = holds;
                    bond.since = Some(now);
                }
                let target = if holds { 1.0 } else { 0.0 };
                let (open, busy) = bond.neck.step_over(target, now, still, snap);
                let since = bond.since.map(|at| now.saturating_duration_since(at));
                let swung = since.map_or(1.0, |d| d.as_secs_f32() / swing_s);
                let swinging = !still && swung < 1.0;
                if !holds && !busy && !swinging {
                    self.0.remove(&(i, j));
                    continue;
                }
                moving |= busy || swinging;
                if swinging {
                    let (a, b) = (drops[i].rect.center(), drops[j].rect.center());
                    let across = (a[0] - b[0]).abs() >= (a[1] - b[1]).abs();
                    for k in [i, j] {
                        swings[k] = (swings[k].0 + s.swing(swung), across);
                    }
                }
                let reach = if holds {
                    let far = if release > 0.0 { gap / release } else { 1.0 };
                    lerp(s.neck.max(2.0 * release), 2.0 * release, far)
                } else {
                    2.0 * release
                };
                reaches.push((i, j, reach * open));
            }
        }
        for (drop, (swing, across)) in drops.iter_mut().zip(swings) {
            if swing != 0.0 {
                *drop = loose_swing(drop, across, swing);
            }
        }
        let bridges = reaches
            .into_iter()
            .map(|(i, j, k)| (i, j, Bridge::between(&drops[i], &drops[j], k)))
            .collect();
        (bridges, moving)
    }
}

/// The shapes `drops` make with these blends.
fn shapes(
    drops: Vec<Drop>,
    fills: &[Rgba],
    bridges: Vec<(usize, usize, Bridge)>,
    s: &MorphStyle,
) -> Vec<Painted> {
    let plain = |outline, fill, drops| Painted {
        outline,
        fill,
        edge: Rgba::default(),
        edge_w: 0.0,
        shine: s.shine,
        drops,
    };
    let fluid = Fluid::pooled(drops.clone(), bridges);
    if s.shine <= 0.0 && !fluid.joined() {
        let each = drops.into_iter().zip(fills);
        return each
            .map(|(drop, &fill)| plain(Outline::Box(drop), fill, 1))
            .collect();
    }
    let rects: Vec<Rect> = drops.iter().map(|d| d.rect).collect();
    let (outer, inner) = fluid.outline(if s.shine > 0.0 { super::plan::RIM } else { 0.0 });
    blobs(outer, inner, &rects)
        .into_iter()
        .map(|mut blob| {
            let apart = |&i: &usize, &j: &usize| gap(rects[i], rects[j]) > 0.0;
            let loose = blob.drops.windows(2).all(|p| apart(&p[0], &p[1]));
            if loose && blob.drops.len() > 1 {
                // a neck is drawn from the drops it joins
                let want = blob.drops.iter().map(|&i| area(&drops[i])).sum();
                blob.hold(want, s.volume, &drops);
            }
            let fill = mean(blob.drops.iter().map(|&i| fills[i]));
            let n = blob.drops.len();
            plain(Outline::Lines(blob.outer, blob.inner), fill, n)
        })
        .collect()
}

impl RenderOnce for Droplets {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bonds =
            window.use_keyed_state(child_id(&self.id, "bonds"), cx, |_, _| Bonds::default());
        let (now, still) = (cx.background_executor().now(), cx.reduce_motion());
        let sound = |d: &&Droplet| {
            let b = d.bounds;
            let all = [b.origin.x, b.origin.y, b.size.width, b.size.height];
            all.iter().all(|v| f32::from(*v).is_finite()) && d.radius.is_finite()
        };
        // one with no place would pull the outline apart
        let good: Vec<&Droplet> = self.drops.iter().filter(sound).collect();
        let mut drops: Vec<Drop> = good
            .iter()
            .map(|d| {
                let rect = super::shell::beside(d.bounds, Point::default());
                Drop {
                    rect,
                    radius: d.radius.clamp(0.0, rect.short().max(0.0) * 0.5),
                }
            })
            .collect();
        let fills: Vec<Rgba> = good.iter().map(|d| d.fill).collect();
        let (bridges, moving) = bonds.update(cx, |bonds, _| {
            bonds.step(&mut drops, &self.style, now, still)
        });
        if moving {
            window.request_animation_frame();
        }
        let shapes = Rc::new(shapes(drops, &fills, bridges, &self.style));
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for shape in shapes.iter() {
                    paint_shape(shape, bounds.origin, window);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}
