//! The fluid outline: rounded rectangles that run together as they come
//! close, like drops.
//!
//! Each shape is a signed distance (negative inside). A smooth minimum of
//! the distances is the distance to the drops run together, and the line
//! where it is zero is traced on a grid (marching squares) into closed
//! loops for gpui's path painter: gpui takes no shader of an app's own.
//! Only the blocks of the grid the line can pass through are worked out, so
//! the cost follows the length of the outline and not the area. The grid is
//! coarse: each point found on it is then moved onto the line itself.

use std::cell::RefCell;

/// An upright rectangle, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn center(self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    /// The shorter side.
    pub fn short(self) -> f32 {
        self.w.min(self.h)
    }

    pub fn grown(self, by: f32) -> Rect {
        Rect::new(
            self.x - by,
            self.y - by,
            self.w + 2.0 * by,
            self.h + 2.0 * by,
        )
    }

    pub fn union(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// `t` of the way from this one to `other`, side by side.
    pub fn toward(self, other: Rect, t: f32) -> Rect {
        let at = |a: f32, b: f32| a + (b - a) * t;
        Rect::new(
            at(self.x, other.x),
            at(self.y, other.y),
            at(self.w, other.w),
            at(self.h, other.h),
        )
    }

    /// The rectangle around all of `rects`.
    pub fn around(rects: impl IntoIterator<Item = Rect>) -> Option<Rect> {
        rects.into_iter().reduce(Rect::union)
    }

    pub fn is_finite(self) -> bool {
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
    }
}

/// One drop: a rectangle with round corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drop {
    pub rect: Rect,
    pub radius: f32,
}

impl Drop {
    /// The signed distance from `x`, `y` to the edge, negative inside.
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let [cx, cy] = self.rect.center();
        let r = self.radius.min(self.rect.short() * 0.5).max(0.0);
        let qx = (x - cx).abs() - self.rect.w * 0.5 + r;
        let qy = (y - cy).abs() - self.rect.h * 0.5 + r;
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        outside + qx.max(qy).min(0.0) - r
    }
}

/// The smooth minimum of two distances: a quadratic blend over `k` points.
/// Nothing changes where they differ by more than `k`, and the result is
/// never more than `k / 4` below the smaller.
pub(super) fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The bridge between a drop and the one before it: how far the blend
/// reaches, strongest in the middle of where the two face each other, so
/// that a long pair pinches apart from its ends instead of all at once.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Bridge {
    reach: f32,
    center: [f32; 2],
    /// One over half the length the two share, along the seam.
    fall: [f32; 2],
}

/// How much of a bridge's reach is left at the ends of the seam.
const ENDS: f32 = 0.2;

impl Bridge {
    pub fn between(a: &Drop, b: &Drop, k: f32) -> Bridge {
        let overlap = |a0: f32, a1: f32, b0: f32, b1: f32| a1.min(b1) - a0.max(b0);
        let (ra, rb) = (a.rect, b.rect);
        let ox = overlap(ra.x, ra.right(), rb.x, rb.right());
        let oy = overlap(ra.y, ra.bottom(), rb.y, rb.bottom());
        // two drops already inside each other have no gap to fill, and a
        // blend would swell them: it dies away as they sink into each other
        let round = |d: &Drop| d.radius.min(d.rect.short() * 0.5);
        let sunk = ox.min(oy).max(0.0) / (1.5 * round(a).min(round(b))).max(1.0);
        let reach = k * (1.0 - sunk).clamp(0.0, 1.0);
        // the seam runs along the axis on which they face each other
        let along_x = ox > oy;
        let middle = |a0: f32, a1: f32, b0: f32, b1: f32| (a0.max(b0) + a1.min(b1)) * 0.5;
        let center = [
            middle(ra.x, ra.right(), rb.x, rb.right()),
            middle(ra.y, ra.bottom(), rb.y, rb.bottom()),
        ];
        let seam = ox.max(oy);
        let half = (seam * 0.5).max(1.0);
        // only a seam much longer than the drops are thick has ends to
        // speak of: two handles are held the same all round
        let long = seam > 1.5 * ra.short().min(rb.short());
        Bridge {
            reach,
            center,
            fall: if !long {
                [0.0, 0.0]
            } else if along_x {
                [1.0 / half, 0.0]
            } else {
                [0.0, 1.0 / half]
            },
        }
    }

    fn reach_at(&self, x: f32, y: f32) -> f32 {
        let d = ((x - self.center[0]) * self.fall[0]).abs()
            + ((y - self.center[1]) * self.fall[1]).abs();
        let d = d.min(1.0);
        self.reach * (1.0 - (1.0 - ENDS) * d * d)
    }
}

/// Which drops hold on to each other.
enum Bonds {
    /// Each to the one before it.
    Row(Vec<Bridge>),
    /// These pairs, by place.
    Pairs(Vec<(usize, usize, Bridge)>),
}

/// The most drops whose pairs are blended all at once; past it, those of a
/// pool are only laid over each other.
const MOST: usize = 16;

/// Drops that run together.
pub(super) struct Fluid {
    drops: Vec<Drop>,
    bonds: Bonds,
    /// What the blend may not swell out of.
    within: Option<Rect>,
}

/// A closed line, without its first point again at the end.
pub(super) type Loop = Vec<[f32; 2]>;

impl Fluid {
    /// `drops`, in the order they sit beside each other, blended over `k`
    /// points.
    pub fn new(drops: Vec<Drop>, k: f32) -> Fluid {
        let bridges = drops
            .windows(2)
            .map(|pair| Bridge::between(&pair[0], &pair[1], k))
            .collect();
        Fluid {
            drops,
            bonds: Bonds::Row(bridges),
            within: None,
        }
    }

    /// `drops` of which any two can hold on to each other, whatever their
    /// order.
    pub fn pooled(drops: Vec<Drop>, bridges: Vec<(usize, usize, Bridge)>) -> Fluid {
        let few = drops.len() <= MOST;
        Fluid {
            drops,
            bonds: Bonds::Pairs(if few { bridges } else { Vec::new() }),
            within: None,
        }
    }

    /// Keep the outline inside the rectangle around the drops: a row of
    /// boxes with one straight edge keeps it straight.
    pub fn boxed(mut self) -> Fluid {
        self.within = Rect::around(self.drops.iter().map(|d| d.rect));
        self
    }

    /// Whether any two drops are close enough to touch or be bridged. While
    /// they are not, each is just its own rounded rectangle.
    pub fn joined(&self) -> bool {
        let meet = |a: &Drop, b: &Drop, reach: f32| {
            let (a, c) = (a.rect, b.rect);
            let gap_x = c.x.max(a.x) - c.right().min(a.right());
            let gap_y = c.y.max(a.y) - c.bottom().min(a.bottom());
            // two edges a gap apart meet once the blend reaches twice as far
            gap_x.max(gap_y) < reach * 0.5 + 0.5
        };
        let drops = &self.drops;
        match &self.bonds {
            Bonds::Row(bridges) => {
                let pairs = drops.windows(2).zip(bridges);
                pairs.into_iter().any(|(p, b)| meet(&p[0], &p[1], b.reach))
            }
            // a blend draws a drop out before it reaches the other
            Bonds::Pairs(bridges) => {
                bridges
                    .iter()
                    .any(|(i, j, b)| meet(&drops[*i], &drops[*j], b.reach * 2.0))
                    || (1..drops.len()).any(|i| drops[..i].iter().any(|d| meet(d, &drops[i], 0.0)))
            }
        }
    }

    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let Some(first) = self.drops.first() else {
            return f32::INFINITY;
        };
        let d = match &self.bonds {
            Bonds::Row(bridges) => {
                let mut d = first.distance(x, y);
                for (drop, bridge) in self.drops[1..].iter().zip(bridges) {
                    d = smooth_min(d, drop.distance(x, y), bridge.reach_at(x, y));
                }
                d
            }
            Bonds::Pairs(bridges) if !bridges.is_empty() => {
                let mut each = [0.0f32; MOST];
                let mut d = f32::INFINITY;
                for (each, drop) in each.iter_mut().zip(&self.drops) {
                    *each = drop.distance(x, y);
                    d = d.min(*each);
                }
                // for two drops this is `smooth_min`; a pair that is farther
                // off than a third drop counts for less, so no order of them
                // matters and nothing jumps when another comes near
                let mut blend = 0.0;
                for (i, j, bridge) in bridges {
                    let past = (each[*i] - d) + (each[*j] - d);
                    if past < bridge.reach {
                        let k = bridge.reach_at(x, y);
                        let h = (k - past).max(0.0);
                        if h > 0.0 {
                            blend += h * h / (4.0 * k);
                        }
                    }
                }
                d - blend
            }
            Bonds::Pairs(_) => {
                let all = self.drops.iter().map(|drop| drop.distance(x, y));
                all.fold(f32::INFINITY, f32::min)
            }
        };
        match self.within {
            Some(rect) => d.max(Drop { rect, radius: 0.0 }.distance(x, y)),
            None => d,
        }
    }

    /// The longest reach of a blend, and how many can add up in one place.
    fn swell(&self) -> f32 {
        match &self.bonds {
            Bonds::Row(bridges) => bridges.iter().map(|b| b.reach).fold(0.0, f32::max),
            Bonds::Pairs(bridges) => {
                let longest = bridges.iter().map(|(.., b)| b.reach).fold(0.0, f32::max);
                longest * bridges.len().min(3) as f32
            }
        }
    }

    /// `p` moved onto the line where the distance is `level`, if that is
    /// near by.
    fn settled(&self, p: [f32; 2], level: f32, room: f32) -> [f32; 2] {
        const E: f32 = 0.05;
        let [x, y] = p;
        let d = self.distance(x, y) - level;
        if d.abs() < 0.01 {
            return p;
        }
        let gx = (self.distance(x + E, y) - level - d) / E;
        let gy = (self.distance(x, y + E) - level - d) / E;
        let steep = gx * gx + gy * gy;
        // in a crease or on a ridge there is no telling which way it is
        if steep < 0.2 {
            return p;
        }
        let (dx, dy) = (gx * d / steep, gy * d / steep);
        if dx.hypot(dy) > room {
            return p;
        }
        [x - dx, y - dy]
    }

    /// The outline, and the line `inset` points inside it (for an edge
    /// drawn along the inside), as loops. The inside is on one hand of
    /// every loop, so holes run the other way round.
    pub fn outline(&self, inset: f32) -> (Vec<Loop>, Vec<Loop>) {
        let Some(area) = Rect::around(self.drops.iter().map(|d| d.rect)) else {
            return (Vec::new(), Vec::new());
        };
        let reach = self.swell();
        let thin = self
            .drops
            .iter()
            .map(|d| d.rect.short())
            .fold(16.0, f32::min);
        // three cells across the thinnest drop, and never finer than half a
        // point or coarser than three
        let cell = (thin * 0.3).clamp(0.5, 3.0);
        let area = area.grown(reach * 0.25 + 2.0 * cell);
        if !area.is_finite() || area.w > MAX_SIDE || area.h > MAX_SIDE {
            return (Vec::new(), Vec::new());
        }
        SCRATCH.with_borrow_mut(|scratch| {
            let mut field = Field::sample(self, area, cell, inset, scratch);
            let inner = if inset > 0.0 {
                field.loops(-inset)
            } else {
                Vec::new()
            };
            (field.loops(0.0), inner)
        })
    }
}

/// What tracing needs room for, kept from one outline to the next.
#[derive(Default)]
struct Scratch {
    values: Vec<f32>,
    /// All `NONE` between two traces.
    next: Vec<u32>,
    /// The first corner of each block the line can pass through.
    near: Vec<[usize; 2]>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

/// A sane limit on what is traced, in points: far past any window.
const MAX_SIDE: f32 = 16_384.0;

/// Cells to a side of the blocks that are skipped whole.
const BLOCK: usize = 8;

/// The distance at every corner of a grid.
struct Field<'a> {
    fluid: &'a Fluid,
    scratch: &'a mut Scratch,
    nx: usize,
    ny: usize,
    origin: [f32; 2],
    cell: f32,
}

const NONE: u32 = u32::MAX;

impl<'a> Field<'a> {
    fn sample(
        fluid: &'a Fluid,
        area: Rect,
        cell: f32,
        inset: f32,
        scratch: &'a mut Scratch,
    ) -> Field<'a> {
        let nx = (area.w / cell).ceil() as usize + 1;
        let ny = (area.h / cell).ceil() as usize + 1;
        let Scratch { values, next, near } = &mut *scratch;
        // every corner is written below, so what was there does not matter
        values.resize(nx * ny, 0.0);
        if next.len() < nx * ny * 2 {
            next.resize(nx * ny * 2, NONE);
        }
        near.clear();
        // a distance changes by at most a point a point; the blend's own
        // slope is what the margin is for
        let reach = BLOCK as f32 * cell * std::f32::consts::FRAC_1_SQRT_2 * 1.25 + inset;
        for by in (0..ny).step_by(BLOCK) {
            for bx in (0..nx).step_by(BLOCK) {
                let mid = |b: usize, o: f32| o + (b as f32 + BLOCK as f32 * 0.5) * cell;
                let d = fluid.distance(mid(bx, area.x), mid(by, area.y));
                let far = d.abs() > reach;
                if !far {
                    near.push([bx, by]);
                }
                for y in by..(by + BLOCK).min(ny) {
                    for x in bx..(bx + BLOCK).min(nx) {
                        values[y * nx + x] = if far {
                            d
                        } else {
                            fluid.distance(area.x + x as f32 * cell, area.y + y as f32 * cell)
                        };
                    }
                }
            }
        }
        Field {
            fluid,
            scratch,
            nx,
            ny,
            origin: [area.x, area.y],
            cell,
        }
    }

    /// Where the field crosses `level` on edge `e`: even numbers are the
    /// edges that run right from a corner, odd ones those that run down.
    fn crossing(&self, e: u32, level: f32) -> [f32; 2] {
        let (corner, down) = ((e / 2) as usize, e % 2 == 1);
        let (x, y) = (corner % self.nx, corner / self.nx);
        let values = &self.scratch.values;
        let a = values[corner] - level;
        let b = values[corner + if down { self.nx } else { 1 }] - level;
        let t = if a == b {
            0.5
        } else {
            (a / (a - b)).clamp(0.0, 1.0)
        };
        let at = |i: usize, o: f32, t: f32| o + (i as f32 + t) * self.cell;
        if down {
            [at(x, self.origin[0], 0.0), at(y, self.origin[1], t)]
        } else {
            [at(x, self.origin[0], t), at(y, self.origin[1], 0.0)]
        }
    }

    /// The closed lines along which the field is `level`.
    fn loops(&mut self, level: f32) -> Vec<Loop> {
        // each edge a line leaves by, and the one it goes on to
        let mut next = std::mem::take(&mut self.scratch.next);
        let values = &self.scratch.values;
        let mut starts = Vec::new();
        for &[bx, by] in &self.scratch.near {
            let xs = bx..(bx + BLOCK).min(self.nx - 1);
            let ys = by..(by + BLOCK).min(self.ny - 1);
            for (x, y) in ys.flat_map(|y| xs.clone().map(move |x| (x, y))) {
                let c = y * self.nx + x;
                let inside = |i: usize| values[i] < level;
                let [tl, tr, br, bl] = [
                    inside(c),
                    inside(c + 1),
                    inside(c + self.nx + 1),
                    inside(c + self.nx),
                ];
                if tl == tr && tr == br && br == bl {
                    continue;
                }
                let top = (c * 2) as u32;
                let left = top + 1;
                let right = ((c + 1) * 2 + 1) as u32;
                let bottom = ((c + self.nx) * 2) as u32;
                let sides = [
                    // edge, and whether its two corners (clockwise) go from
                    // outside to inside, inside to outside, or neither
                    (top, tl, tr),
                    (right, tr, br),
                    (bottom, br, bl),
                    (left, bl, tl),
                ];
                let saddle = tl == br && tr == bl;
                let middle = saddle && {
                    let sum =
                        values[c] + values[c + 1] + values[c + self.nx] + values[c + self.nx + 1];
                    sum * 0.25 < level
                };
                // a line runs from where the inside ends (going clockwise
                // round the cell) to where it began
                for i in 0..4 {
                    let (from, a, b) = sides[i];
                    if !(a && !b) {
                        continue;
                    }
                    // back to the start of this corner's inside, or on past
                    // the outside corner when a saddle's middle is inside
                    let to = if saddle {
                        if middle {
                            sides[(i + 1) % 4].0
                        } else {
                            sides[(i + 3) % 4].0
                        }
                    } else {
                        (1..4)
                            .map(|n| sides[(i + n) % 4])
                            .find(|&(_, a, b)| !a && b)
                            .map_or(from, |(e, ..)| e)
                    };
                    next[from as usize] = to;
                    starts.push(from);
                }
            }
        }
        let mut loops = Vec::new();
        for start in starts {
            let mut line = Vec::new();
            let mut e = start;
            while next[e as usize] != NONE {
                line.push(self.crossing(e, level));
                e = std::mem::replace(&mut next[e as usize], NONE);
            }
            if line.len() >= 3 {
                loops.push(thin_out(self.refined(line, level)));
            }
        }
        // every line was followed to its end, which put its edges back
        self.scratch.next = next;
        loops
    }
}

impl Field<'_> {
    /// The line with its points moved onto the curve, and one more between
    /// two where it bends.
    fn refined(&self, mut line: Loop, level: f32) -> Loop {
        for p in &mut line {
            *p = self.fluid.settled(*p, level, self.cell);
        }
        let mut fine = Vec::with_capacity(line.len() * 2);
        for (i, &a) in line.iter().enumerate() {
            fine.push(a);
            let (b, c) = (line[(i + 1) % line.len()], line[(i + 2) % line.len()]);
            let z = line[(i + line.len() - 1) % line.len()];
            let bend = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
                let (ux, uy) = (q[0] - p[0], q[1] - p[1]);
                let (vx, vy) = (r[0] - q[0], r[1] - q[1]);
                (ux * vy - uy * vx).abs() > 0.06 * ux.hypot(uy) * vx.hypot(vy)
            };
            if bend(z, a, b) || bend(a, b, c) {
                let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                fine.push(self.fluid.settled(mid, level, self.cell));
            }
        }
        fine
    }
}

/// How far a dropped point may be from the line that replaces it, in
/// points: a thirtieth of a pixel on a Retina screen.
const STRAIGHT: f32 = 0.015;

/// The loop without the points that lie on the straight between others.
fn thin_out(line: Loop) -> Loop {
    let mut kept: Loop = vec![line[0]];
    let mut from = 0;
    for i in 1..line.len() {
        let end = line[(i + 1) % line.len()];
        let a = line[from];
        let (dx, dy) = (end[0] - a[0], end[1] - a[1]);
        let length = dx.hypot(dy);
        // a long straight is checked in full, so that a slow bend is seen
        let straight = length > 0.0
            && line[from + 1..=i]
                .iter()
                .all(|p| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() <= STRAIGHT * length);
        if !straight {
            kept.push(line[i]);
            from = i;
        }
    }
    kept
}

/// Whether `p` is inside the closed `line`.
pub(super) fn contains(line: &Loop, p: [f32; 2]) -> bool {
    let mut inside = false;
    let mut b = line[line.len() - 1];
    for &a in line {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        b = a;
    }
    inside
}

/// One of the shapes an outline holds: its own lines, and which drops it
/// is made of.
pub(super) struct Blob {
    pub outer: Vec<Loop>,
    pub inner: Vec<Loop>,
    pub drops: Vec<usize>,
}

impl Blob {
    /// Grow or shrink it until it holds `want` square points, or `by` of
    /// the way there. Each stretch of the outline moves about the middle of
    /// the one of `drops` it is on, so that the far ends stay where they
    /// are when a neck breaks.
    pub fn hold(&mut self, want: f32, by: f32, drops: &[Drop]) {
        if by <= 0.0 {
            return;
        }
        let holds = |blob: &Blob| blob.outer.iter().map(area).sum::<f32>().abs() * 0.5;
        let want = {
            let have = holds(self);
            have + (want - have) * by
        };
        // what lies between two middles does not grow with the rest, so one
        // round comes close and another closer
        for _ in 0..4 {
            let have = holds(self);
            if have <= 1.0 || want <= 1.0 || (want / have - 1.0).abs() < 0.005 {
                return;
            }
            self.scale((want / have).sqrt().clamp(0.7, 1.4), drops);
        }
    }

    fn scale(&mut self, scale: f32, drops: &[Drop]) {
        for p in self.outer.iter_mut().chain(&mut self.inner).flatten() {
            let (mut sum, mut middle) = (0.0, [0.0; 2]);
            for drop in self.drops.iter().map(|&i| &drops[i]) {
                let near = drop.distance(p[0], p[1]).max(0.0) + 2.0;
                let weight = 1.0 / (near * near);
                let [x, y] = drop.rect.center();
                sum += weight;
                middle = [middle[0] + x * weight, middle[1] + y * weight];
            }
            if sum > 0.0 {
                p[0] = p[0] * scale + middle[0] / sum * (1.0 - scale);
                p[1] = p[1] * scale + middle[1] / sum * (1.0 - scale);
            }
        }
    }
}

/// Sort an outline's loops into the separate shapes they are, each with its
/// holes and with the drops of `rects` that ran into it.
pub(super) fn blobs(outer: Vec<Loop>, inner: Vec<Loop>, rects: &[Rect]) -> Vec<Blob> {
    // the longest way round is a shape, and the holes run against it
    let sign = outer
        .iter()
        .map(area)
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0)
        .signum();
    let (solid, holes): (Vec<Loop>, Vec<Loop>) =
        outer.into_iter().partition(|line| area(line) * sign > 0.0);
    let mut blobs: Vec<Blob> = solid
        .into_iter()
        .map(|line| {
            let mut drops: Vec<usize> = (0..rects.len())
                .filter(|&i| contains(&line, rects[i].center()))
                .collect();
            if drops.is_empty() {
                // a bead between two drops belongs to them all
                drops = (0..rects.len()).collect();
            }
            Blob {
                outer: vec![line],
                inner: Vec::new(),
                drops,
            }
        })
        .collect();
    let home =
        |blobs: &[Blob], line: &Loop| blobs.iter().position(|b| contains(&b.outer[0], line[0]));
    for line in holes {
        if let Some(i) = home(&blobs, &line) {
            blobs[i].outer.push(line);
        }
    }
    for line in inner {
        if let Some(i) = home(&blobs, &line) {
            blobs[i].inner.push(line);
        }
    }
    blobs
}

/// Twice the area inside a loop, with a sign for the way it runs.
pub(super) fn area(line: &Loop) -> f32 {
    (0..line.len())
        .map(|i| {
            let (a, b) = (line[i], line[(i + 1) % line.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Drop {
        Drop {
            rect: Rect::new(x, y, w, h),
            radius,
        }
    }

    #[test]
    fn a_rounded_rectangle_knows_how_far_its_edge_is() {
        let d = drop(0.0, 0.0, 40.0, 20.0, 10.0);
        assert_eq!(d.distance(20.0, 10.0), -10.0);
        assert_eq!(d.distance(20.0, 25.0), 5.0);
        assert_eq!(d.distance(-3.0, 10.0), 3.0);
        // the corner is cut round: its tip is outside
        assert!((d.distance(0.0, 0.0) - (200f32.sqrt() - 10.0)).abs() < 1e-4);
        // a radius past half the height is held to it
        assert_eq!(drop(0.0, 0.0, 40.0, 20.0, 99.0).distance(20.0, 0.0), 0.0);
    }

    #[test]
    fn a_smooth_minimum_bends_only_where_the_two_are_close() {
        assert_eq!(smooth_min(1.0, 20.0, 10.0), 1.0);
        assert_eq!(smooth_min(4.0, 4.0, 8.0), 2.0);
        assert_eq!(smooth_min(3.0, 1.0, 0.0), 1.0);
        assert_eq!(smooth_min(3.0, 5.0, 8.0), smooth_min(5.0, 3.0, 8.0));
    }

    #[test]
    fn one_drop_is_traced_as_itself() {
        let r = 8.0f32;
        let fluid = Fluid::new(vec![drop(10.0, 10.0, 80.0, 26.0, r)], 24.0);
        let (outer, inner) = fluid.outline(1.0);
        assert_eq!((outer.len(), inner.len()), (1, 1));
        let exact = |w: f32, h: f32, r: f32| w * h - (4.0 - std::f32::consts::PI) * r * r;
        let traced = area(&outer[0]).abs() * 0.5;
        assert!((traced - exact(80.0, 26.0, r)).abs() < 4.0, "{traced}");
        let inside = area(&inner[0]).abs() * 0.5;
        assert!(
            (inside - exact(78.0, 24.0, r - 1.0)).abs() < 4.0,
            "{inside}"
        );
        // every point is on the edge, and the straights are thinned out
        let d = drop(10.0, 10.0, 80.0, 26.0, r);
        assert!(outer[0].iter().all(|p| d.distance(p[0], p[1]).abs() < 0.15));
        assert!(outer[0].len() < 60, "{} points", outer[0].len());
    }

    #[test]
    fn drops_far_apart_stay_apart_and_close_ones_run_together() {
        let pair = |gap: f32| {
            Fluid::new(
                vec![
                    drop(0.0, 0.0, 60.0, 26.0, 13.0),
                    drop(60.0 + gap, 0.0, 60.0, 26.0, 13.0),
                ],
                24.0,
            )
        };
        let far = pair(30.0);
        assert!(!far.joined());
        assert_eq!(far.outline(0.0).0.len(), 2);
        let near = pair(6.0);
        assert!(near.joined());
        let (outer, inner) = near.outline(0.0);
        assert_eq!(outer.len(), 1, "one outline round both");
        assert!(inner.is_empty(), "no inner line unless asked for");
        // the neck is inside, and the notch above it is not
        assert!(contains(&outer[0], [63.0, 13.0]));
        assert!(!contains(&outer[0], [63.0, 1.0]));
    }

    #[test]
    fn a_long_pair_parts_from_its_ends() {
        // two rails, one above the other, at the reach where they let go
        let two = |gap: f32| {
            Fluid::new(
                vec![
                    drop(0.0, 0.0, 200.0, 8.0, 4.0),
                    drop(0.0, 8.0 + gap, 200.0, 8.0, 4.0),
                ],
                30.0,
            )
        };
        let fluid = two(12.0);
        assert!(fluid.distance(100.0, 14.0) < 0.0, "held in the middle");
        assert!(fluid.distance(8.0, 14.0) > 0.0, "open at the end");
        assert_eq!(fluid.outline(0.0).0.len(), 1);
        assert_eq!(two(20.0).outline(0.0).0.len(), 2);
    }

    #[test]
    fn drops_in_the_same_place_do_not_swell() {
        let d = drop(0.0, 0.0, 100.0, 26.0, 13.0);
        let fluid = Fluid::new(vec![d, d, d], 40.0);
        for (x, y) in [(50.0, -1.0), (50.0, 0.0), (-2.0, 13.0), (50.0, 13.0)] {
            assert_eq!(fluid.distance(x, y), d.distance(x, y));
        }
    }

    #[test]
    fn a_row_of_boxes_keeps_its_straight_edge() {
        let row = || {
            Fluid::new(
                vec![
                    drop(0.0, 0.0, 60.0, 30.0, 6.0),
                    drop(61.0, 0.0, 60.0, 30.0, 6.0),
                ],
                30.0,
            )
        };
        let lowest = |fluid: Fluid| {
            let points = fluid.outline(0.0).0.into_iter().flatten();
            points.map(|p| p[1]).fold(0.0, f32::max)
        };
        assert!(lowest(row()) > 31.0, "the blend swells the seam");
        assert!((lowest(row().boxed()) - 30.0).abs() < 0.1);
    }

    #[test]
    fn a_hole_runs_the_other_way_round() {
        // four bars round an empty middle, in the order they touch
        let fluid = Fluid::new(
            vec![
                drop(0.0, 0.0, 100.0, 12.0, 2.0),
                drop(88.0, 0.0, 12.0, 100.0, 2.0),
                drop(0.0, 88.0, 100.0, 12.0, 2.0),
                drop(0.0, 0.0, 12.0, 100.0, 2.0),
            ],
            0.0,
        );
        let mut areas: Vec<f32> = fluid.outline(0.0).0.iter().map(area).collect();
        areas.sort_by(f32::total_cmp);
        assert_eq!(areas.len(), 2);
        assert!(areas[0] * areas[1] < 0.0, "{areas:?}");
    }

    #[test]
    fn an_outline_falls_into_its_shapes() {
        let rects = [
            Rect::new(0.0, 0.0, 40.0, 20.0),
            Rect::new(44.0, 0.0, 40.0, 20.0),
            Rect::new(200.0, 0.0, 40.0, 20.0),
        ];
        let drops = rects.map(|rect| Drop { rect, radius: 6.0 }).to_vec();
        let (outer, inner) = Fluid::new(drops, 24.0).outline(1.0);
        let mut found = blobs(outer, inner, &rects);
        found.sort_by_key(|b| b.drops[0]);
        assert_eq!(found.len(), 2);
        assert_eq!((&found[0].drops, &found[1].drops), (&vec![0, 1], &vec![2]));
        assert!(found
            .iter()
            .all(|b| b.outer.len() == 1 && b.inner.len() == 1));
        assert!(blobs(Vec::new(), Vec::new(), &rects).is_empty());
    }

    #[test]
    fn nothing_and_nonsense_have_no_outline() {
        assert!(Fluid::new(Vec::new(), 10.0).outline(1.0).0.is_empty());
        let mad = Fluid::new(vec![drop(f32::NAN, 0.0, 10.0, 10.0, 2.0)], 10.0);
        assert!(mad.outline(1.0).0.is_empty());
        let huge = Fluid::new(vec![drop(0.0, 0.0, 1e9, 10.0, 2.0)], 10.0);
        assert!(huge.outline(1.0).0.is_empty());
    }
}
