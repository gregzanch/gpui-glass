//! How a block of text is bent by the drop it is seen through.
//!
//! Letters are not moved one by one by rules of their own. For each frame
//! there is one field that says where a point of the resting text is seen
//! now, worked out on a coarse grid ([`Bent`]) and read between its corners.
//! Three things add up in it: the block is pressed into the shape as it is
//! now, the curved edge of the drop bends what is behind it, and a ring of
//! waves runs out from where the drops met. As with the shapes, nothing is
//! simulated: it is a function of how far the change has come, and at both
//! ends every point is exactly where it rests.

use super::fluid::{Drop, Fluid, Rect};
use super::plan::{smooth, swell};
use super::style::{MorphStyle, MorphText};
use crate::motion::lerp;

/// The water in front of one part of a view, at one point of the way.
pub(super) struct Water {
    drops: Vec<Drop>,
    fluid: Fluid,
    pub style: MorphStyle,
    /// How far the change has come.
    pub t: f32,
    /// Where the part rests, and where it is now.
    rest: Rect,
    pub now: Rect,
    /// Where the ring sets off, and how far out it is.
    source: [f32; 2],
    front: f32,
    /// How much of the ring there is: none at both ends.
    ring: f32,
    /// Whether the part is the same one in both views.
    pub same: bool,
    /// Whether several parts become one here, or one becomes several.
    pub crowded: bool,
}

/// How far a point of the text is from where it rests, in points, and how
/// much of that the water's surface does: colors come apart by that share.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Shift {
    pub all: [f32; 2],
    pub bent: [f32; 2],
}

/// How far from the edge text is held back, in points.
const MARGIN: f32 = 10.0;

/// The most a block of text is drawn out: letters any wider are no longer
/// read as letters.
const MOST: f32 = 1.6;

/// `scale` held below [`MOST`], without a corner in its way there.
fn drawn_out(scale: f32) -> f32 {
    if scale <= 1.0 {
        return scale.max(0.02);
    }
    let room = MOST - 1.0;
    1.0 + room * (1.0 - (-(scale - 1.0) / room).exp())
}

/// How far the edge of a drop moves what is `depth` points in from it
/// outward, when it is curved over `lens` points: nothing at the edge
/// itself, 1 at most, and gently nothing again where the drop is flat.
fn bend(depth: f32, lens: f32) -> f32 {
    let a = (depth / lens).clamp(0.0, 1.0);
    6.75 * a * (1.0 - a) * (1.0 - a)
}

impl Water {
    /// `[crowded, waits]`: whether there are several parts on a side, and
    /// whether they merge, so that the ring waits until they have met.
    /// `[rest, now]` is where the part rests and where it is.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        drops: Vec<Drop>,
        fluid: Fluid,
        style: MorphStyle,
        t: f32,
        [rest, now]: [Rect; 2],
        from: [f32; 2],
        [crowded, waits]: [bool; 2],
        same: bool,
    ) -> Water {
        // the ring sets off inside the shape, even when that has left
        let source = [
            from[0].clamp(now.x, now.right().max(now.x)),
            from[1].clamp(now.y, now.bottom().max(now.y)),
        ];
        let all = drops.iter().map(|d| d.rect).fold(now, Rect::union);
        let far = [
            [all.x, all.y],
            [all.right(), all.y],
            [all.x, all.bottom()],
            [all.right(), all.bottom()],
        ]
        .into_iter()
        .map(|[x, y]| (x - source[0]).hypot(y - source[1]))
        .fold(0.0, f32::max);
        let (starts, ends) = if waits {
            ((style.meet * 0.9).min(0.8), 0.96)
        } else {
            (0.06, 0.92)
        };
        let run = ((t - starts) / (ends - starts)).clamp(0.0, 1.0);
        Water {
            // it has to be past the last word at the end
            front: run * (far + 2.0 * band(&style)) - band(&style),
            ring: smooth(starts, starts + 0.1, t) * (1.0 - smooth(0.8, ends, t)),
            drops,
            fluid,
            style,
            t,
            rest,
            now,
            source,
            same,
            crowded,
        }
    }

    /// How much smaller the block is than at rest, along the side where
    /// that is most.
    pub fn pressed(&self) -> f32 {
        let [x, y] = self.scale();
        x.min(y).min(1.0)
    }

    /// How well a letter seen at `p` can be read: not at all once its block
    /// is pressed to a third, or where it hangs out of the drop. A small
    /// button would else wear the scraps of a paragraph.
    pub fn legible(&self, p: [f32; 2]) -> f32 {
        let moving = smooth(0.0, 0.12, self.t) * (1.0 - smooth(0.88, 1.0, self.t));
        let inside = 1.0 - smooth(-3.0, 2.0, self.fluid.distance(p[0], p[1]));
        smooth(0.35, 0.65, self.pressed()) * lerp(1.0, inside, moving)
    }

    fn scale(&self) -> [f32; 2] {
        let by =
            |now: f32, rest: f32| lerp(1.0, drawn_out(now / rest.max(1.0)), self.style.squeeze);
        [by(self.now.w, self.rest.w), by(self.now.h, self.rest.h)]
    }

    /// Where the point `p` of the resting text is seen.
    pub fn shift(&self, p: [f32; 2]) -> Shift {
        let s = &self.style;
        let ([sx, sy], [cx, cy], [rx, ry]) = (self.scale(), self.now.center(), self.rest.center());
        let at = [cx + (p[0] - rx) * sx, cy + (p[1] - ry) * sy];
        let mut q = at;

        // the edge holds it in, where the shape is round or has a neck
        let held = s.squeeze * smooth(0.0, 0.12, self.t) * (1.0 - smooth(0.88, 1.0, self.t));
        if held > 0.0 {
            const E: f32 = 0.5;
            let d = self.fluid.distance(q[0], q[1]);
            if d > -MARGIN {
                let gx = self.fluid.distance(q[0] + E, q[1]) - self.fluid.distance(q[0] - E, q[1]);
                let gy = self.fluid.distance(q[0], q[1] + E) - self.fluid.distance(q[0], q[1] - E);
                let steep = gx.hypot(gy);
                if steep > 1e-3 {
                    let to = -MARGIN * (-(d + MARGIN) / MARGIN).exp();
                    let by = (to - d) * held / steep;
                    q = [q[0] + gx * by, q[1] + gy * by];
                }
            }
        }
        let flat = q;

        // the curved edge, for each drop along its two sides: the drops
        // near by have the most say
        let strength = s.refraction * swell(self.t);
        if strength != 0.0 {
            let (mut sum, mut by) = (0.0, [0.0; 2]);
            for drop in &self.drops {
                let near = drop.distance(flat[0], flat[1]).max(0.0) + 2.0;
                let weight = 1.0 / (near * near);
                let c = drop.rect.center();
                let half = [drop.rect.w * 0.5, drop.rect.h * 0.5];
                for axis in 0..2 {
                    let off = flat[axis] - c[axis];
                    let lens = s.lens.min(half[axis]).max(1.0);
                    // any more and the text would fold over itself
                    let most = strength.clamp(-0.4 * lens, 0.09 * lens);
                    by[axis] += weight * most * bend(half[axis] - off.abs(), lens) * off.signum();
                }
                sum += weight;
            }
            if sum > 0.0 {
                q = [q[0] + by[0] / sum, q[1] + by[1] / sum];
            }
        }

        // the ring: steep in front, and it dies down behind. It moves what
        // the edge has bent already: neither folds the text by itself, and
        // so they do not one after the other, as they would added up
        let high = s.ripple.min(0.11 * s.ripple_length) * self.ring;
        if high > 0.0 {
            let away = [q[0] - self.source[0], q[1] - self.source[1]];
            let r = away[0].hypot(away[1]);
            let ahead = (r - self.front) / s.ripple_length;
            let left = if ahead > 0.0 {
                (-(ahead / 0.4).powi(2)).exp()
            } else {
                (ahead / 1.4).exp()
            };
            let wave = high * left * (std::f32::consts::TAU * ahead).sin();
            let by = wave / r.max(s.ripple_length * 0.25);
            q = [q[0] + away[0] * by, q[1] + away[1] * by];
        }
        Shift {
            all: [q[0] - p[0], q[1] - p[1]],
            bent: [q[0] - flat[0], q[1] - flat[1]],
        }
    }

    /// How much of the text around `p`, where it is seen, the ring leaves:
    /// of the text it uncovers if `second`, else of that it covers. The old
    /// words have gone before the new ones come, so that no two letters lie
    /// over each other.
    pub fn shown(&self, p: [f32; 2], second: bool) -> f32 {
        let r = (p[0] - self.source[0]).hypot(p[1] - self.source[1]);
        let (half, past) = (0.5 * band(&self.style), self.front - r);
        if second {
            smooth(0.0, half, past)
        } else {
            1.0 - smooth(-half, 0.0, past)
        }
    }

    /// Whether old and new text change places where the ring is.
    pub fn sweeps(&self) -> bool {
        self.style.text == MorphText::Wave
    }

    /// The field over `area` of the resting text.
    pub fn over(&self, area: Rect) -> Bent {
        // fine enough for the shortest wave, and never more than so many
        // corners however long the text is
        let cell = 5.0f32
            .min(self.style.ripple_length / 6.0)
            .max((area.w.max(1.0) * area.h.max(1.0) / CORNERS).sqrt())
            .max(area.w.max(area.h) / CORNERS * 4.0);
        let nx = (area.w / cell).ceil().max(1.0) as usize + 1;
        let ny = (area.h / cell).ceil().max(1.0) as usize + 1;
        let mut shifts = Vec::with_capacity(nx * ny);
        for y in 0..ny {
            for x in 0..nx {
                shifts.push(self.shift([area.x + x as f32 * cell, area.y + y as f32 * cell]));
            }
        }
        Bent {
            shifts,
            nx,
            ny,
            origin: [area.x, area.y],
            cell,
        }
    }
}

/// How wide the ring is in which old and new text mix, in points.
fn band(style: &MorphStyle) -> f32 {
    style.ripple_length.clamp(16.0, 80.0)
}

/// About how many corners a field has at most.
const CORNERS: f32 = 4096.0;

/// The field over a block of text, on a grid.
pub(super) struct Bent {
    shifts: Vec<Shift>,
    nx: usize,
    ny: usize,
    origin: [f32; 2],
    cell: f32,
}

impl Bent {
    /// The shift at `p`, between those of the four corners around it.
    pub fn at(&self, p: [f32; 2]) -> Shift {
        let x = ((p[0] - self.origin[0]) / self.cell).clamp(0.0, (self.nx - 1) as f32);
        let y = ((p[1] - self.origin[1]) / self.cell).clamp(0.0, (self.ny - 1) as f32);
        let (ix, iy) = ((x as usize).min(self.nx - 2), (y as usize).min(self.ny - 2));
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let i = iy * self.nx + ix;
        let (row, below) = (
            &self.shifts[i..i + 2],
            &self.shifts[i + self.nx..i + self.nx + 2],
        );
        let mix = |of: fn(&Shift) -> [f32; 2]| {
            let [a, b, c, d] = [of(&row[0]), of(&row[1]), of(&below[0]), of(&below[1])];
            [0, 1].map(|k| lerp(lerp(a[k], b[k], fx), lerp(c[k], d[k], fx), fy))
        };
        Shift {
            all: mix(|s| s.all),
            bent: mix(|s| s.bent),
        }
    }

    #[cfg(test)]
    pub fn corners(&self) -> usize {
        self.shifts.len()
    }

    /// The farthest the water's surface moves any point, in points.
    pub fn most_bent(&self) -> f32 {
        let far = self.shifts.iter().map(|s| s.bent[0].hypot(s.bent[1]));
        far.fold(0.0, f32::max)
    }
}
