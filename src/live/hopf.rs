//! The Hopf fibration, turning.
//!
//! The points at distance 1 from the middle of four dimensional space
//! are a sphere with three dimensions, and circles fill it: one for every
//! point of an ordinary sphere, no two of them touching and any two of
//! them linked like the rings of a chain. Projected into three dimensions
//! the circles stay circles, and those of a ring of points make a torus.
//!
//! Here a few rings of points drift over the ordinary sphere, which turns
//! as well. Every circle is drawn as a thin tube, lit and hidden by those
//! in front of it. A circle that would reach to infinity is bent back
//! into a ball, so nothing leaves the picture.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Mutex;

use super::{Canvas, Painter};

type V3 = [f32; 3];

/// The rings of points, and how many circles each one makes.
const RINGS: usize = 3;
const CIRCLES: usize = 58;
/// How far from the middle a point can get, in the radius of a circle over
/// the ordinary sphere's equator.
const REACH: f32 = 3.3;
/// The radius of a tube at the middle, in the same unit.
const TUBE: f32 = 0.021;
/// The distance of the eye, and how much it magnifies.
const EYE: f32 = 7.2;
const ZOOM: f32 = 1.5;
/// The most threads that paint.
const THREADS: usize = 8;
/// The rows one of them paints at a time.
const BAND: usize = 24;
/// The glow is made at one pixel for so many a side.
const GLOW: usize = 8;

/// The turning Hopf fibration, a [`Painter`] for a
/// [`LivePicture`](super::LivePicture). It never repeats.
///
/// ```no_run
/// use gpui_glass::live::{Hopf, LivePicture};
/// # use gpui_kit::*;
/// # fn f(cx: &mut App) -> Entity<LivePicture> {
/// cx.new(|_| LivePicture::new(Hopf::new()))
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Hopf {
    hue: f32,
    light: f32,
    /// Kept from frame to frame.
    pieces: Vec<Piece>,
    touching: Vec<Vec<u32>>,
    sheet: Vec<Dot>,
}

/// What has been painted at a pixel: its light, and how near it is.
#[derive(Clone, Copy, Debug)]
struct Dot {
    rgb: V3,
    near: f32,
}

/// A short straight piece of a tube, in pixels.
#[derive(Clone, Copy, Debug)]
struct Piece {
    from: [f32; 2],
    to: [f32; 2],
    radius: f32,
    /// One over the distance from the eye, at both ends.
    near: [f32; 2],
    color: V3,
    /// The light on the tube's face, on its side, and its glint.
    face: f32,
    side: f32,
    glint: f32,
}

impl Default for Hopf {
    fn default() -> Self {
        Self::new()
    }
}

impl Hopf {
    /// In violet, blue and rose.
    pub fn new() -> Self {
        Hopf {
            hue: 0.0,
            light: 1.0,
            pieces: Vec::new(),
            touching: Vec::new(),
            sheet: Vec::new(),
        }
    }

    /// Turn the colors by `turns` of the color circle, 0 to 1.
    pub fn hue(mut self, turns: f32) -> Self {
        self.hue = if turns.is_finite() { turns } else { 0.0 };
        self
    }

    /// How bright it is; 1 unless told.
    pub fn light(mut self, light: f32) -> Self {
        self.light = if light.is_finite() {
            light.max(0.0)
        } else {
            1.0
        };
        self
    }

    /// The tubes at `time`, as pieces on a canvas of `w` by `h` pixels.
    fn lay_out(&mut self, time: f32, [w, h]: [f32; 2]) {
        self.pieces.clear();
        let scale = ZOOM * h.min(w * 0.75);
        // the ordinary sphere turns about an axis that turns too, which is a
        // turn in four dimensions for the circles
        let turn = turned(time * 0.11, 0.9 * (time * 0.071).sin() + 0.5);
        let look = turned(time * 0.06, 1.15 + 0.35 * (time * 0.045).sin());
        let on_screen = |p: V3| {
            let [x, y, z] = p;
            let near = 1.0 / (EYE - z);
            let at = [w * 0.5 + x * near * scale, h * 0.5 - y * near * scale];
            (at, near)
        };
        for ring in 0..RINGS {
            let k = ring as f32 / RINGS as f32;
            // how far the ring is up the sphere, and how much of it there is
            let height = 0.78 * (time * 0.083 + k * TAU).sin();
            let part = 0.80 + 0.17 * (time * 0.13 + k * 5.0).sin();
            for circle in 0..CIRCLES {
                let u = circle as f32 / CIRCLES as f32;
                let along = TAU * (u * part + k) + time * 0.05 * (1.0 + k);
                let lift = height + 0.12 * (3.0 * along + time * 0.4).sin();
                let level = (1.0 - lift * lift).max(0.0).sqrt();
                let base = apply(&turn, [level * along.cos(), level * along.sin(), lift]);
                let color = self.color(k * 0.42 + u * 0.24 + time * 0.007);
                self.circle(base, color, time, u, &look, &on_screen, scale);
            }
        }
    }

    /// The circle over the point `base` of the ordinary sphere.
    #[allow(clippy::too_many_arguments)]
    fn circle(
        &mut self,
        [a, b, c]: V3,
        color: V3,
        time: f32,
        u: f32,
        look: &[V3; 3],
        on_screen: &impl Fn(V3) -> ([f32; 2], f32),
        scale: f32,
    ) {
        let c = c.max(-0.9999);
        let root = 1.0 / (2.0 * (1.0 + c)).sqrt();
        let point = |angle: f32| {
            let (sin, cos) = angle.sin_cos();
            let w = (1.0 + c) * sin * root;
            let flat = root / (1.0 - w).max(1e-4);
            let p = [
                (1.0 + c) * cos * flat,
                (a * sin - b * cos) * flat,
                (a * cos + b * sin) * flat,
            ];
            let far = dot(p, p);
            let bent = 1.0 / (1.0 + far / (REACH * REACH)).sqrt();
            (apply(look, p.map(|v| v * bent)), w)
        };
        // from the point farthest out all the way round, in steps that are
        // about as long on the screen wherever they are
        let mut angle = FRAC_PI_2;
        let end = FRAC_PI_2 + TAU;
        let (mut last, mut w) = point(angle);
        while angle < end {
            let step = (0.075 * (1.0 - w) + 0.012).min(0.11);
            angle = (angle + step).min(end);
            let (next, next_w) = point(angle);
            // light runs along the tubes
            let wave = (2.0 * angle - time * 0.9 + u * TAU * 2.0).sin() * 0.5 + 0.5;
            self.piece(last, next, color, wave * wave * wave, on_screen, scale);
            (last, w) = (next, next_w);
        }
    }

    fn piece(
        &mut self,
        a: V3,
        b: V3,
        color: V3,
        wave: f32,
        on_screen: &impl Fn(V3) -> ([f32; 2], f32),
        scale: f32,
    ) {
        let ((from, near_a), (to, near_b)) = (on_screen(a), on_screen(b));
        let way = unit(sub(b, a));
        // a tube shows the light it has square to its own way
        let across = |v: V3| {
            let along = dot(v, way);
            (1.0 - along * along).max(0.0).sqrt()
        };
        const LAMP: V3 = [-0.42, 0.72, 0.55];
        let half = unit([LAMP[0], LAMP[1], LAMP[2] + 1.0]);
        let lit = across(LAMP);
        let glint = across(half).powi(24);
        // what is far is dim, as in a mist
        let near = (near_a + near_b) * 0.5;
        let depth = (1.0 / near - (EYE - REACH)) / (2.0 * REACH);
        let clear = (1.12 - depth).clamp(0.0, 1.0).powi(2);
        self.pieces.push(Piece {
            from,
            to,
            radius: (TUBE * near * scale).max(0.55),
            near: [near_a, near_b],
            color,
            face: clear * (0.30 + 0.55 * lit + 1.1 * wave),
            side: clear * 0.10,
            glint: clear * glint * 0.55,
        });
    }

    /// A color of the round of them that is used here, `at` turns along.
    fn color(&self, at: f32) -> V3 {
        // violet, blue, teal, rose, as light and not as bytes
        const ROUND: [V3; 4] = [
            [0.34, 0.12, 1.00],
            [0.06, 0.30, 1.00],
            [0.02, 0.62, 0.66],
            [0.95, 0.10, 0.46],
        ];
        let at = (at + self.hue).rem_euclid(1.0) * ROUND.len() as f32;
        let (i, t) = (at as usize % ROUND.len(), at.fract());
        let t = t * t * (3.0 - 2.0 * t);
        let (a, b) = (ROUND[i], ROUND[(i + 1) % ROUND.len()]);
        std::array::from_fn(|c| self.light * (a[c] + (b[c] - a[c]) * t))
    }
}

impl Painter for Hopf {
    fn paint(&mut self, time: f32, canvas: Canvas<'_>) {
        let [w, h] = canvas.size;
        self.lay_out(time, [w as f32, h as f32]);
        let empty = Dot {
            rgb: [0.0; 3],
            near: 0.0,
        };
        self.sheet.resize(w * h, empty);
        // the pieces that touch each band of rows, in their order
        let bands = h.div_ceil(BAND);
        self.touching.resize_with(bands, Vec::new);
        self.touching.iter_mut().for_each(Vec::clear);
        for (i, piece) in self.pieces.iter().enumerate() {
            let [top, bottom] = piece.rows();
            if bottom < 0.0 || top >= h as f32 {
                continue;
            }
            let last = (bottom as usize / BAND).min(bands - 1);
            for band in &mut self.touching[top.max(0.0) as usize / BAND..=last] {
                band.push(i as u32);
            }
        }
        let (pieces, touching) = (&self.pieces, &self.touching);
        share_out(self.sheet.chunks_mut(w * BAND).enumerate(), |(i, band)| {
            band.fill(empty);
            for &piece in &touching[i] {
                pieces[piece as usize].paint(band, w, i * BAND);
            }
        });
        let glow = Glow::of(&self.sheet, w, h);
        let (sheet, light) = (&self.sheet, self.light);
        let rows = canvas.bgra.chunks_mut(w * BAND * 4);
        share_out(
            rows.zip(sheet.chunks(w * BAND)).enumerate(),
            |(i, (out, dots))| develop(out, dots, &glow, light, [w, h], i * BAND),
        );
    }
}

/// Do `work` for every one of `jobs`, on a few threads that each take the
/// next as they are done with one.
fn share_out<J: Send>(jobs: impl Iterator<Item = J> + Send, work: impl Fn(J) + Sync) {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get() * 2 / 3)
        .clamp(1, THREADS);
    let jobs = Mutex::new(jobs);
    let next = || jobs.lock().ok()?.next();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(job) = next() {
                    work(job);
                }
            });
        }
    });
}

impl Piece {
    /// The highest and the lowest row it can touch.
    fn rows(&self) -> [f32; 2] {
        let (a, b) = (self.from[1], self.to[1]);
        let reach = self.radius + 1.7;
        [a.min(b) - reach, a.max(b) + reach]
    }

    /// Paint it on `band`, rows of `w` pixels from the row `top` on.
    fn paint(&self, band: &mut [Dot], w: usize, top: usize) {
        let reach = self.radius + 0.7;
        let bottom = top + band.len() / w;
        let ([ax, ay], [bx, by]) = (self.from, self.to);
        // the rows and columns it can touch, as far as they are here
        let span = |a: f32, b: f32, lo: usize, hi: usize| {
            let from = (a.min(b) - reach).max(lo as f32) as usize;
            let to = (a.max(b) + reach + 1.0).clamp(0.0, hi as f32) as usize;
            from.max(lo)..to
        };
        let rows = span(ay, by, top, bottom);
        if rows.is_empty() {
            return;
        }
        let columns = span(ax, bx, 0, w);
        let (dx, dy) = (bx - ax, by - ay);
        let per = 1.0 / (dx * dx + dy * dy).max(1e-6);
        let over = per.sqrt();
        // columns for a row, held to what a piece that lies flat needs
        let lean = 1.0 / if dy.abs() < 1e-3 { 1e-3 } else { dy };
        // over the seam, wider where the tube is and could show a gap
        let spare = (0.6 + 0.12 * self.radius) * over;
        for y in rows {
            let line = &mut band[(y - top) * w..(y - top + 1) * w];
            let py = y as f32 + 0.5 - ay;
            // only what is near the line, which is little of a slanted one's box
            let (middle, half) = (py * dx * lean + ax, (self.radius + 0.5) * lean.abs() / over);
            let first = (middle - half).max(columns.start as f32) as usize;
            let last = ((middle + half).max(0.0) as usize + 1).min(columns.end);
            for (x, dot) in line.iter_mut().enumerate().take(last).skip(first) {
                let px = x as f32 + 0.5 - ax;
                // the next piece goes on where this one ends
                let t = (px * dx + py * dy) * per;
                if t < -spare || t > 1.0 + spare {
                    continue;
                }
                let off = (px * dy - py * dx).abs() * over;
                let cover = (self.radius + 0.5 - off).min(1.0);
                if cover <= 0.0 {
                    continue;
                }
                let near = self.near[0] + (self.near[1] - self.near[0]) * t;
                if near < dot.near {
                    continue;
                }
                let n = (off / self.radius).min(1.0);
                let toward = (1.0 - n * n).sqrt();
                let light = self.side + (self.face - self.side) * toward;
                let glint = self.glint * toward * toward * toward;
                for (dot, color) in dot.rgb.iter_mut().zip(self.color) {
                    *dot += (color * light + glint - *dot) * cover;
                }
                if cover > 0.5 {
                    dot.near = near;
                }
            }
        }
    }
}

/// The light of a sheet, spread wide.
struct Glow {
    rgb: Vec<V3>,
    size: [usize; 2],
}

impl Glow {
    fn of(sheet: &[Dot], w: usize, h: usize) -> Glow {
        let size = [w.div_ceil(GLOW), h.div_ceil(GLOW)];
        let mut rgb = vec![[0.0; 3]; size[0] * size[1]];
        // every other pixel either way is plenty for something so soft
        share_out(
            rgb.chunks_mut(size[0]).zip(sheet.chunks(w * GLOW)),
            |(line, dots)| {
                for dots in dots.chunks(w).step_by(2) {
                    for (to, dots) in line.iter_mut().zip(dots.chunks(GLOW)) {
                        for dot in dots.iter().step_by(2) {
                            (0..3).for_each(|c| to[c] += dot.rgb[c]);
                        }
                    }
                }
            },
        );
        let share = 4.0 / (GLOW * GLOW) as f32;
        rgb.iter_mut().flatten().for_each(|v| *v *= share);
        let mut spare = rgb.clone();
        for _ in 0..2 {
            blur(&rgb, &mut spare, size, [1, 0]);
            blur(&spare, &mut rgb, size, [0, 1]);
        }
        Glow { rgb, size }
    }

    /// The glow along the row `y` of a picture of `w` pixels a row, even
    /// between the points it was made at.
    fn row(&self, y: usize, w: usize, line: &mut Vec<V3>) {
        let [gw, gh] = self.size;
        let part = |v: usize, most: usize| {
            let v = ((v as f32 + 0.5) / GLOW as f32 - 0.5).max(0.0);
            let i = (v as usize).min(most - 1);
            (i, (i + 1).min(most - 1), v - i as f32)
        };
        let mix =
            |a: V3, b: V3, t: f32| -> V3 { std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t) };
        let (y0, y1, fy) = part(y, gh);
        let at = |x: usize| mix(self.rgb[y0 * gw + x], self.rgb[y1 * gw + x], fy);
        line.clear();
        let (mut left, mut a, mut b) = (usize::MAX, [0.0; 3], [0.0; 3]);
        line.extend((0..w).map(|x| {
            let (x0, x1, fx) = part(x, gw);
            if x0 != left {
                (left, a, b) = (x0, at(x0), at(x1));
            }
            mix(a, b, fx)
        }));
    }
}

/// A soft blur of `from` along one axis.
fn blur(from: &[V3], to: &mut [V3], [w, h]: [usize; 2], [dx, dy]: [usize; 2]) {
    const WEIGHTS: [f32; 5] = [0.20, 0.17, 0.12, 0.07, 0.04];
    for y in 0..h {
        for x in 0..w {
            let mut sum = from[y * w + x].map(|v| v * WEIGHTS[0]);
            for (i, weight) in WEIGHTS.iter().enumerate().skip(1) {
                let before = [x.saturating_sub(i * dx), y.saturating_sub(i * dy)];
                let after = [(x + i * dx).min(w - 1), (y + i * dy).min(h - 1)];
                for [x, y] in [before, after] {
                    (0..3).for_each(|c| sum[c] += from[y * w + x][c] * weight);
                }
            }
            to[y * w + x] = sum;
        }
    }
}

/// Light to bytes: the ground, the tubes and their glow, for the rows from
/// `top` on.
fn develop(out: &mut [u8], dots: &[Dot], glow: &Glow, light: f32, [w, h]: [usize; 2], top: usize) {
    // night blue, lighter toward the middle
    const GROUND: V3 = [0.010, 0.011, 0.026];
    let shape = [2.0 / w as f32, 2.0 / h as f32];
    let mut line = Vec::with_capacity(w);
    for (row, (out, dots)) in out.chunks_mut(w * 4).zip(dots.chunks(w)).enumerate() {
        let y = top + row;
        let v = y as f32 * shape[1] - 1.0;
        glow.row(y, w, &mut line);
        for (x, (out, dot)) in out.as_chunks_mut::<4>().0.iter_mut().zip(dots).enumerate() {
            let u = x as f32 * shape[0] - 1.0;
            let ground = (1.0 - 0.38 * (u * u + v * v)) * light;
            let glow = line[x];
            // a grain too fine to see, so that dark slopes have no steps
            let grain = ((x * 13 + y * 57 + (x * y) % 31 * 7) % 64) as f32 / 64.0 - 0.5;
            let byte = |c: usize| {
                let v = GROUND[c] * ground + dot.rgb[c] + glow[c] * 0.55;
                // bright light bends to white and is never cut off
                let v = v * (1.0 + v * 0.12) / (1.0 + v * 0.72);
                (v.sqrt() * 255.0 + 0.5 + grain) as u8
            };
            *out = [byte(2), byte(1), byte(0), 255];
        }
    }
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn unit(v: V3) -> V3 {
    let length = dot(v, v).sqrt().max(1e-9);
    v.map(|v| v / length)
}

/// The turn by `z` about the third axis and then by `x` about the first.
fn turned(z: f32, x: f32) -> [V3; 3] {
    let ((sz, cz), (sx, cx)) = (z.sin_cos(), x.sin_cos());
    [
        [cz, -sz, 0.0],
        [sz * cx, cz * cx, -sx],
        [sz * sx, cz * sx, cx],
    ]
}

fn apply(turn: &[V3; 3], p: V3) -> V3 {
    turn.map(|row| dot(row, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use std::time::Instant;

    fn frame(hopf: &mut Hopf, time: f32, size: [usize; 2]) -> Vec<u8> {
        let mut bgra = vec![0; size[0] * size[1] * 4];
        let canvas = Canvas {
            size,
            bgra: &mut bgra,
        };
        hopf.paint(time, canvas);
        bgra
    }

    #[test]
    fn it_is_the_same_at_the_same_moment_and_fills_the_middle() {
        let mut hopf = Hopf::new();
        for time in [0.0, 17.3, 400.0, 1e5] {
            let one = frame(&mut hopf, time, [240, 150]);
            let bright = |x: usize, y: usize| one[(y * 240 + x) * 4..][..3].iter().max().copied();
            let lit = (0..240 * 150).filter(|i| bright(i % 240, i / 240) > Some(70));
            assert!(lit.count() > 1000, "at {time}");
            assert!(one.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            assert_eq!(one, frame(&mut Hopf::new(), time, [240, 150]));
        }
    }

    #[test]
    fn it_moves_and_does_not_jump() {
        let mut hopf = Hopf::new();
        let mut last = frame(&mut hopf, 30.0, [240, 150]);
        for i in 1..8 {
            let next = frame(&mut hopf, 30.0 + i as f32 / 60.0, [240, 150]);
            let moved: f32 = last
                .iter()
                .zip(&next)
                .map(|(a, b)| f32::from(a.abs_diff(*b)))
                .sum::<f32>()
                / last.len() as f32;
            assert!(moved > 0.05 && moved < 9.0, "{moved}");
            last = next;
        }
    }

    #[test]
    fn any_size_can_be_painted() {
        for size in [[1, 1], [1, 90], [300, 2], [7, 7]] {
            frame(&mut Hopf::new().hue(0.4).light(0.5), 5.0, size);
        }
    }

    #[test]
    #[ignore = "pictures and timing: HOPF=dir cargo test --release --lib hopf_frames -- --ignored --nocapture"]
    fn hopf_frames() {
        let Some(dir) = std::env::var_os("HOPF").map(std::path::PathBuf::from) else {
            return;
        };
        let size = [1500, 933];
        let mut hopf = Hopf::new();
        for (i, time) in [0.0, 9.0, 20.0, 34.0, 52.0, 75.0].into_iter().enumerate() {
            let bgra = frame(&mut hopf, time, size);
            let mut ppm = format!("P6\n{} {}\n255\n", size[0], size[1]).into_bytes();
            ppm.extend(
                bgra.as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[2], p[1], p[0]]),
            );
            std::fs::write(dir.join(format!("hopf{i}.ppm")), ppm).unwrap();
        }
        let begun = Instant::now();
        for i in 0..120 {
            std::hint::black_box(frame(&mut hopf, i as f32 / 2.0, size));
        }
        let each = begun.elapsed().as_secs_f64() * 1e3 / 120.0;
        let begun = Instant::now();
        (0..100).for_each(|i| hopf.lay_out(i as f32, size.map(|v| v as f32)));
        let laid = begun.elapsed().as_secs_f64() * 10.0;
        let (sheet, mut out) = (hopf.sheet.clone(), vec![0; size[0] * size[1] * 4]);
        let glow = Glow::of(&sheet, size[0], size[1]);
        let begun = Instant::now();
        (0..20).for_each(|_| develop(&mut out, &sheet, &glow, 1.0, size, 0));
        let one = begun.elapsed().as_secs_f64() * 50.0;
        eprintln!("developing on one thread {one:.2} ms");
        let begun = Instant::now();
        (0..100).for_each(|_| drop(Glow::of(&hopf.sheet, size[0], size[1])));
        let glow = begun.elapsed().as_secs_f64() * 10.0;
        eprintln!("laying out {laid:.2} ms, glow {glow:.2} ms");
        eprintln!(
            "{size:?}: {each:.2} ms a frame, {} pieces",
            hopf.pieces.len()
        );
    }
}
