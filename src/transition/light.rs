//! The lights and shadows on a moving shape. Each is a band along the
//! outline, as wide at a point as the light falls on it there, so they
//! thin out round the shape by themselves and follow every neck and wobble.
//! gpui cannot blur a path: what is soft is a few bands over each other.

use gpui_kit::*;

use super::fluid::{area, Loop};
use super::style::Lights;

/// How many bands a soft shadow is made of.
const SOFT: usize = 7;
/// How many the glint and the light on the far side are.
const LAYERS: usize = 5;
/// How wide those two are at most, in points.
const GLINT: f32 = 4.5;
const BACK: f32 = 6.0;

/// The outline of a shape and which way is out at each of its points.
pub(super) struct Rim<'a> {
    lines: &'a [Loop],
    normals: Vec<Vec<[f32; 2]>>,
    /// The most a band may reach in, so that it does not come out on the
    /// other side.
    room: f32,
}

impl<'a> Rim<'a> {
    pub fn new(lines: &'a [Loop]) -> Rim<'a> {
        // the longest way round is the shape, and holes run against it: the
        // same turn points out of the shape on both
        let longest = lines.iter().map(area);
        let sign = longest
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(1.0)
            .signum();
        let normals = lines.iter().map(|line| normals(line, sign)).collect();
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in lines.iter().flatten() {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let short = (hi[0] - lo[0]).min(hi[1] - lo[1]);
        Rim {
            lines,
            normals,
            room: if short.is_finite() { short * 0.35 } else { 0.0 },
        }
    }

    /// The outline moved in by `inward` of the way out at each point; a
    /// width below 0 moves it out.
    fn moved(&self, inward: impl Fn([f32; 2]) -> f32) -> Vec<Loop> {
        let lines = self.lines.iter().zip(&self.normals);
        lines
            .map(|(line, normals)| {
                let points = line.iter().zip(normals);
                points
                    .map(|(p, n)| {
                        let by = inward(*n).min(self.room);
                        [p[0] - n[0] * by, p[1] - n[1] * by]
                    })
                    .collect()
            })
            .collect()
    }
}

/// Which way is out at each point of a closed line: between the two sides
/// that meet there.
fn normals(line: &Loop, sign: f32) -> Vec<[f32; 2]> {
    let n = line.len();
    let side = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy).max(1e-6);
        [dy / length * sign, -dx / length * sign]
    };
    (0..n)
        .map(|i| {
            let before = side(line[(i + n - 1) % n], line[i]);
            let after = side(line[i], line[(i + 1) % n]);
            let (x, y) = (before[0] + after[0], before[1] + after[1]);
            let length = x.hypot(y);
            if length < 1e-3 {
                after
            } else {
                [x / length, y / length]
            }
        })
        .collect()
}

/// The path of what lies between the lines of `a` and those of `b`, which
/// have as many points each. Where the two are in one place there is no
/// path: its edges would show as a hair.
fn between(a: &[Loop], b: &[Loop], origin: Point<Pixels>) -> Option<Path> {
    let at = |p: &[f32; 2]| origin + point(px(p[0]), px(p[1]));
    let mut path = PathBuilder::fill();
    let mut any = false;
    let mut add = |points: &mut dyn Iterator<Item = &[f32; 2]>| {
        let Some(first) = points.next() else {
            return;
        };
        path.move_to(at(first));
        points.for_each(|p| path.line_to(at(p)));
        path.close();
        any = true;
    };
    for (a, b) in a.iter().zip(b) {
        let n = a.len().min(b.len());
        let open = |i: usize| (a[i % n][0] - b[i % n][0]).hypot(a[i % n][1] - b[i % n][1]) > 0.05;
        // a place to start from where the band is shut
        let Some(shut) = (0..n).find(|&i| !open(i)) else {
            add(&mut a.iter());
            add(&mut b.iter());
            continue;
        };
        let mut i = shut;
        while i < shut + n {
            if !open(i + 1) {
                i += 1;
                continue;
            }
            // from the shut point before it to the shut one after it
            let mut end = i + 1;
            while open(end) {
                end += 1;
            }
            let there = (i..=end).map(|k| &a[k % n]);
            let back = (i..=end).rev().map(|k| &b[k % n]);
            add(&mut there.chain(back));
            i = end;
        }
    }
    any.then(|| path.build().ok()).flatten()
}

/// The path of the whole shape.
fn whole(lines: &[Loop], origin: Point<Pixels>) -> Option<Path> {
    let mut path = PathBuilder::fill();
    for line in lines {
        let points: Vec<_> = line
            .iter()
            .map(|p| origin + point(px(p[0]), px(p[1])))
            .collect();
        path.add_polygon(&points, true);
    }
    path.build().ok()
}

fn gray(l: f32, a: f32) -> Hsla {
    hsla(0.0, 0.0, l, a)
}

/// The shadow, which lies under the shape and is left out where that is:
/// glass would show it.
pub(super) fn paint_shadow(rim: &Rim, l: &Lights, origin: Point<Pixels>, window: &mut Window) {
    if l.shadow <= 0.0 {
        return;
    }
    let way = l.way();
    for i in 0..SOFT {
        let out = l.soft * ((i as f32 + 0.5) / SOFT as f32 - 0.35);
        let wide = |n: [f32; 2]| {
            let away = -(n[0] * way[0] + n[1] * way[1]);
            -(l.far * away + out).max(0.0)
        };
        if let Some(path) = between(rim.lines, &rim.moved(wide), origin) {
            window.paint_path(path, gray(0.0, l.shadow / SOFT as f32));
        }
    }
}

/// The lights and the shade, which lie on the shape.
pub(super) fn paint_lights(rim: &Rim, l: &Lights, origin: Point<Pixels>, window: &mut Window) {
    let way = l.way();
    let along = |from: f32| (180.0 + from).rem_euclid(360.0);
    if l.shade > 0.0 {
        if let Some(path) = whole(rim.lines, origin) {
            let gradient = linear_gradient(
                along(l.from),
                linear_color_stop(gray(0.0, 0.0), 0.35),
                linear_color_stop(gray(0.0, l.shade * 0.8), 1.0),
            );
            window.paint_path(path, gradient);
        }
    }
    let facing = |n: [f32; 2]| n[0] * way[0] + n[1] * way[1];
    // bands `start` points in, `wide` at most where `side` faces them
    let mut bands = |light: f32, strength: f32, start: f32, wide: f32, side: f32, sharp: i32| {
        if strength <= 0.0 {
            return;
        }
        let outer = rim.moved(|_| start);
        for i in 0..LAYERS {
            let wide = wide * (i + 1) as f32 / LAYERS as f32;
            let inner = rim.moved(|n| start + wide * (facing(n) * side).max(0.0).powi(sharp));
            if let Some(path) = between(&outer, &inner, origin) {
                window.paint_path(path, gray(light, strength / LAYERS as f32));
            }
        }
    };
    bands(1.0, l.backlight, l.rim * 0.5, BACK, -1.0, 4);
    bands(1.0, l.glint, l.rim * 0.5, GLINT, 1.0, 2);
    if l.shine > 0.0 {
        if let Some(path) = between(rim.lines, &rim.moved(|_| l.rim), origin) {
            // from the light on, gone part of the way across
            let gradient = linear_gradient(
                along(l.from),
                linear_color_stop(gray(1.0, l.shine), 0.0),
                linear_color_stop(gray(1.0, 0.0), l.reach),
            );
            window.paint_path(path, gradient);
        }
    }
}

#[cfg(test)]
mod tests {
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    use super::*;

    fn square(from: f32, to: f32) -> Loop {
        vec![[from, from], [to, from], [to, to], [from, to]]
    }

    #[test]
    fn out_is_out_of_the_shape_whichever_way_the_line_runs() {
        let mut hole = square(40.0, 60.0);
        hole.reverse();
        let lines = vec![square(0.0, 100.0), hole];
        let turned: Vec<Loop> = lines
            .iter()
            .map(|line| line.iter().rev().copied().collect())
            .collect();
        for lines in [&lines, &turned] {
            let rim = Rim::new(lines);
            let inner = rim.moved(|_| 5.0);
            // the shape shrinks and its hole grows
            assert!(area(&inner[0]).abs() < area(&lines[0]).abs());
            assert!(area(&inner[1]).abs() > area(&lines[1]).abs());
        }
    }

    #[test]
    fn the_way_to_the_light_goes_round_like_a_clock() {
        let way = |from| {
            Lights {
                from,
                ..Lights::default()
            }
            .way()
        };
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-5;
        assert!(near(way(0.0), [0.0, -1.0]));
        assert!(near(way(90.0), [1.0, 0.0]));
        assert!(near(way(-90.0), [-1.0, 0.0]));
    }
}
