//! Where drops of water would be: how several run together into one, how
//! one comes apart, and how one goes from place to place.
//!
//! Nothing is simulated. Everything here is a function of how far the
//! change has come, so it looks the same at any frame rate, can be held or
//! run backwards, and starts and ends exactly on the controls. There are
//! two halves. Before they touch, drops go from their places to a row in
//! which they lie [`join`](MorphStyle::join) apart; from then on each one
//! grows into the whole. A split is the same two halves the other way
//! round, with its own times and with a longer reach before it lets go.
//!
//! Nothing stops between the halves. The row is on its way from the one
//! view to the other all the time, and a drop comes into the second half
//! as fast as it left the first.

use super::fluid::{Bridge, Drop, Fluid, Rect};
use super::plan::{smooth, swell};
use super::style::{MorphEase, MorphStyle};
use crate::motion::lerp;

/// Drops on their way, in the order they were given in, then the beads.
pub(super) struct Pool {
    pub drops: Vec<Drop>,
    pub bridges: Vec<(usize, usize, Bridge)>,
    /// How much area each drop stands for, in square points.
    pub areas: Vec<f32>,
    /// How far they have come toward the one, 0.5 as they touch.
    pub near: f32,
}

/// The corner radius of a drop as a share of its shorter side.
pub(super) fn roundness(d: &Drop) -> f32 {
    d.radius.min(d.rect.short() * 0.5) / d.rect.short().max(0.01)
}

fn drop_of(rect: Rect, share: f32) -> Drop {
    Drop {
        rect,
        radius: rect.short() * share,
    }
}

pub(super) fn area(d: &Drop) -> f32 {
    let r = d.radius.min(d.rect.short() * 0.5).max(0.0);
    (d.rect.w * d.rect.h - (4.0 - std::f32::consts::PI) * r * r).max(0.01)
}

/// `rect` drawn up toward a square of the same area.
fn rounded_up(rect: Rect, by: f32) -> Rect {
    let area = rect.w.max(0.01) * rect.h.max(0.01);
    let w = lerp(rect.w.max(0.01), area.sqrt(), by);
    centered(rect.center(), w, area / w)
}

fn centered([x, y]: [f32; 2], w: f32, h: f32) -> Rect {
    Rect::new(x - w * 0.5, y - h * 0.5, w, h)
}

/// `rect` with its sides along the axis pulled in by `swing` points each
/// and the others let out to keep the area, about `about`.
fn swung(rect: Rect, about: [f32; 2], size: [f32; 2], across: bool, swing: f32) -> Rect {
    let half = size[if across { 0 } else { 1 }].max(1.0) * 0.5;
    let squeeze = 1.0 - (swing / half).clamp(-0.3, 0.3);
    let [sx, sy] = if across {
        [squeeze, 1.0 / squeeze]
    } else {
        [1.0 / squeeze, squeeze]
    };
    let [cx, cy] = rect.center();
    centered(
        [
            about[0] + (cx - about[0]) * sx,
            about[1] + (cy - about[1]) * sy,
        ],
        rect.w * sx,
        rect.h * sy,
    )
}

fn moved(rect: Rect, [x, y]: [f32; 2]) -> Rect {
    Rect::new(rect.x + x, rect.y + y, rect.w, rect.h)
}

/// From 0 to 1 as `t` does, `start` times as fast as an even move at the
/// one end and `end` times at the other. It never turns back while both
/// are 0 to 3.
fn run(t: f32, start: f32, end: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    start * (t3 - 2.0 * t2 + t) + 3.0 * t2 - 2.0 * t3 + end * (t3 - t2)
}

/// How fast a move of two halves goes through the middle: for each half,
/// which take `first` and `second` of the time, the speed there against
/// that of an even move over it.
fn through(first: f32, second: f32, ease: MorphEase) -> [f32; 2] {
    let (first, second) = (first.max(0.01), second.max(0.01));
    let brisk = if ease == MorphEase::Gentle { 1.5 } else { 1.0 };
    let speed = (brisk * 2.0 / (first + second)).min(3.0 / first.max(second));
    [speed * first, speed * second]
}

/// A point `swell` out of the straight way from `a` to `b`.
fn aside(a: [f32; 2], b: [f32; 2], by: f32) -> [f32; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1.0 {
        return [0.0; 2];
    }
    // a short way has no room for a wide swing
    let by = by.clamp(-length, length);
    [-dy / length * by, dx / length * by]
}

/// Whether `rects` lie beside each other rather than one above the other.
pub(super) fn lie_across(rects: impl Iterator<Item = Rect> + Clone) -> bool {
    let spread = |axis: usize| {
        let (lo, hi) = rects
            .clone()
            .map(|r| r.center()[axis])
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        hi - lo
    };
    spread(0) >= spread(1)
}

/// The many and the one at `t`. `merging` says which way the change goes.
pub(super) fn pool(many: &[Drop], one: &Drop, merging: bool, t: f32, s: &MorphStyle) -> Pool {
    let n = many.len();
    let across = lie_across(many.iter().map(|d| d.rect));
    let axis = if across { 0 } else { 1 };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| many[a].rect.center()[axis].total_cmp(&many[b].rect.center()[axis]));
    let event = if merging { s.meet } else { s.pinch };
    let after = ((t - event) / (1.0 - event)).clamp(0.0, 1.0);
    let landing = (1.0 - s.settle).max(0.05);
    let last_turn = s.stagger * (n - 1) as f32 / n as f32;
    // the time the drops have for the way to the row, or from it
    let apart = if merging {
        event * (1.0 - last_turn)
    } else {
        landing * (1.0 - last_turn).max(0.02) * (1.0 - event)
    };
    let set_off = match s.ease {
        MorphEase::Linear => 1.0,
        MorphEase::Gentle => 0.0,
        MorphEase::Quick => 3.0,
    };
    let (fused, pace) = if merging {
        let [pace, on] = through(apart, landing * (1.0 - event), s.ease);
        (run(after / landing, on, 0.0), pace)
    } else {
        let [on, pace] = through(event, apart, s.ease);
        (1.0 - run(t / event, set_off, on), pace)
    };
    // when each has reached the row, or left it; the whole waits for all
    let turn = |place: usize| s.stagger * place as f32 / n as f32;
    let arrival = |place: usize| event * (1.0 - s.stagger + turn(place + 1));
    let gathered = |place: usize| {
        if merging {
            run(1.0 - (arrival(place) - t) / apart, set_off, pace)
        } else {
            let left = event + turn(place) * landing * (1.0 - event);
            1.0 - run((t - left) / apart, pace, 0.0)
        }
    };

    // the row, around a place between where they are and where they go
    let gap = if merging { s.join } else { s.release };
    let whole = area(one);
    let areas: Vec<f32> = many.iter().map(area).collect();
    let total: f32 = areas.iter().sum();
    let round_one = roundness(one);
    let scale = (whole / total).sqrt().sqrt().clamp(0.25, 4.0);
    let rowed: Vec<Rect> = many
        .iter()
        .map(|d| {
            let r = d.rect;
            rounded_up(centered(r.center(), r.w * scale, r.h * scale), s.roundness)
        })
        .collect();
    let long = |r: Rect| if across { r.w } else { r.h };
    let length: f32 = rowed.iter().map(|&r| long(r)).sum::<f32>() + gap * (n - 1) as f32;
    let goal = one.rect.center();
    let start = {
        let sum = many.iter().fold([0.0, 0.0], |sum: [f32; 2], d| {
            let [x, y] = d.rect.center();
            [sum[0] + x, sum[1] + y]
        });
        [sum[0] / n as f32, sum[1] / n as f32]
    };
    // where the row is: it goes all the way at one stretch
    let come = s.ease.at(t / (event + landing * (1.0 - event)));
    let come = if merging { come } else { 1.0 - come };
    let middle = [lerp(start[0], goal[0], come), lerp(start[1], goal[1], come)];
    let halfway = [(start[0] + goal[0]) * 0.5, (start[1] + goal[1]) * 0.5];
    let beside = |from: [f32; 2]| [middle[0] - from[0], middle[1] - from[1]];
    let whole_now = moved(one.rect, beside(goal));
    let mut at = -length * 0.5;
    let mut drops = many.to_vec();
    let mut stands_for = areas.clone();
    let mut mean_near = 0.0;
    for (place, &i) in order.iter().enumerate() {
        let half = long(rowed[i]) * 0.5;
        let mut place_in_row = [0.0; 2];
        place_in_row[axis] = at + half;
        at += half * 2.0 + gap;
        let there = gathered(place);
        let by = |to: [f32; 2]| [to[0] + place_in_row[0], to[1] + place_in_row[1]];
        let bow = aside(many[i].rect.center(), by(halfway), s.arc * swell(there));
        let home = centered(by(middle), rowed[i].w, rowed[i].h);
        let near = moved(many[i].rect, beside(start)).toward(home, there);
        let near = moved(near, bow);
        let share = lerp(roundness(&many[i]), 0.5, s.roundness * there);
        let loose = drop_of(near, share);
        // what it holds when the drops touch is what it has then
        stands_for[i] = area(&loose).powf(1.0 - fused) * (whole * areas[i] / total).powf(fused);
        drops[i] = drop_of(near.toward(whole_now, fused), lerp(share, round_one, fused));
        mean_near += there / n as f32;
    }

    let mut bridges = Vec::new();
    for (a, &i) in order.iter().enumerate() {
        for (b, &j) in order.iter().enumerate().skip(a + 1) {
            let k = if merging {
                let open = ((t - arrival(a).max(arrival(b))) / s.snap).clamp(0.0, 1.0);
                // a neck widens fast and then slower, as the root of time
                s.neck * open.sqrt()
            } else if t < event {
                let near = t / event;
                lerp(s.neck.max(2.0 * s.release), 2.0 * s.release, near) * smooth(0.0, 0.3, near)
            } else {
                2.0 * s.release * (1.0 - (t - event) / s.snap).clamp(0.0, 1.0)
            };
            let k = k * (1.0 - smooth(0.6, 1.0, fused));
            if k > 0.0 {
                bridges.push((i, j, Bridge::between(&drops[i], &drops[j], k)));
            }
        }
    }

    // the swing: of the whole when it has merged, of each when it is loose
    let swing = s.swing(after);
    if swing != 0.0 {
        let all = Rect::around(drops.iter().map(|d| d.rect)).unwrap_or(one.rect);
        for d in &mut drops {
            let share = roundness(d);
            let own = if merging { all } else { d.rect };
            *d = drop_of(
                swung(d.rect, own.center(), [own.w, own.h], across, swing),
                share,
            );
        }
    }

    if !merging && s.bead > 0.0 && t > event {
        // what was the middle of a neck is left between the two, and is
        // drawn to the larger
        let gone = after / 0.45;
        let size = s.bead * smooth(0.0, 0.08, gone) * (1.0 - smooth(0.35, 1.0, gone));
        for pair in order.windows(2).filter(|_| size > 0.4) {
            let (a, b) = (drops[pair[0]], drops[pair[1]]);
            let mut mid = middle;
            mid[axis] = {
                let far = |r: Rect| [r.right(), r.bottom()][axis];
                let near = |r: Rect| [r.x, r.y][axis];
                (far(a.rect) + near(b.rect)) * 0.5
            };
            mid[1 - axis] = (a.rect.center()[1 - axis] + b.rect.center()[1 - axis]) * 0.5;
            let to = if area(&a) >= area(&b) { a } else { b };
            let c = to.rect.center();
            let pull = smooth(0.3, 1.0, gone);
            let c = [lerp(mid[0], c[0], pull), lerp(mid[1], c[1], pull)];
            let bead = drop_of(centered(c, size, size), 0.5);
            stands_for.push(area(&bead));
            drops.push(bead);
        }
    }
    Pool {
        drops,
        bridges,
        areas: stands_for,
        near: mean_near * 0.5 + fused * 0.5,
    }
}

impl Pool {
    pub fn fluid(&self) -> Fluid {
        Fluid::pooled(self.drops.clone(), self.bridges.clone())
    }
}

/// A part that goes alone from `from` to `to`, at `t`. Its front leads, it
/// draws up on the way and swings as it arrives. A part that `stays` itself
/// only moves.
pub(super) fn glide(from: &Drop, to: &Drop, t: f32, stays: bool, s: &MorphStyle) -> Drop {
    let share = |m: f32| lerp(roundness(from), roundness(to), m);
    let (a, b) = (from.rect, to.rect);
    let (ca, cb) = (a.center(), b.center());
    let whole = s.travel(t);
    let [ax, ay] = aside(ca, cb, s.arc * swell(whole));
    if stays {
        let r = a.toward(b, whole);
        return drop_of(Rect::new(r.x + ax, r.y + ay, r.w, r.h), share(whole));
    }
    let time = (1.0 - s.settle).max(0.05);
    let lag = s.lag * time;
    let front = s.ease.at(t / (time - lag));
    let back = s.ease.at((t - lag) / (time - lag));
    let side = |a0: f32, a1: f32, b0: f32, b1: f32| {
        let way = (b0 + b1 - a0 - a1) * 0.5;
        // what hardly moves has no front
        let lead = way.abs() / (way.abs() + 12.0);
        let (front, back) = (lerp(whole, front, lead), lerp(whole, back, lead));
        let (lo, hi) = if way >= 0.0 {
            (back, front)
        } else {
            (front, back)
        };
        let (lo, hi) = (lerp(a0, b0, lo), lerp(a1, b1, hi));
        (lo, (hi - lo).max(0.01))
    };
    let (x, w) = side(a.x, a.right(), b.x, b.right());
    let (y, h) = side(a.y, a.bottom(), b.y, b.bottom());
    let up = s.roundness * swell(whole);
    let r = rounded_up(Rect::new(x + ax, y + ay, w, h), up * 0.5);
    let across = (cb[0] - ca[0]).abs() >= (cb[1] - ca[1]).abs();
    let swing = s.swing((t - time) / (1.0 - time).max(0.01));
    let r = swung(r, r.center(), [r.w, r.h], across, swing);
    drop_of(r, lerp(share(whole), 0.5, up))
}

/// `d` as it swings on its own, `swing` points inward along the axis.
pub(super) fn loose_swing(d: &Drop, across: bool, swing: f32) -> Drop {
    let r = d.rect;
    drop_of(
        swung(r, r.center(), [r.w, r.h], across, swing),
        roundness(d),
    )
}
