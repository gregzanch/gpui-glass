//! Squircle corners: rounded rectangles whose corners ease into their
//! sides, in place of a quarter circle that meets a straight line.
//!
//! The corners are part of the live look ([`Tokens::corners`]) and plain
//! round until an app says otherwise. One line turns squircles on for the
//! panels, the buttons, the boxes and everything else the crate draws:
//!
//! ```no_run
//! use gpui_glass::prelude::*;
//!
//! fn main() {
//!     GlassApp::new("My app")
//!         .setup(|cx| theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE))
//!         .run(|_, _| Empty);
//! }
//! ```
//!
//! An app's own elements take the live corners with a [`Skin`], which is
//! an element's fill, edge and radius in one:
//!
//! ```no_run
//! # use gpui_glass::prelude::*;
//! fn card(cx: &App) -> Div {
//!     let p = pal(cx);
//!     div()
//!         .p_4()
//!         .skin(Skin::new(px(12.0)).fill(p.chip).edge(px(1.0), p.hairline), cx)
//!         .child("Drawn with the corners of the rest of the app")
//! }
//! ```
//!
//! Inside a canvas, [`paint`] draws a quad with them and [`path`] gives
//! the outline alone.
//!
//! # The shape
//!
//! A corner of radius `r` is an arc of that radius in its middle, and on
//! either side of it a curve that flattens until it is the side. The
//! [`smoothing`](CornerStyle::smoothing) says how much of the corner the
//! curves take: at 0 it is all arc, a plain round corner; at 1 it is all
//! curve and reaches `2 r` along each side. (It is the corner smoothing
//! of design tools such as Figma, as a fraction.) A side too short for
//! that has its corners smoothed as far as they fit, so a pill and a
//! circle stay what they are.
//!
//! # How it is drawn
//!
//! gpui's quads, shadows and images know round corners only, so a
//! squircle is one of gpui's paths, which its renderers fill on the GPU
//! like a glyph. That costs a little more than a quad: a panel of ten
//! controls takes some 0.3 ms more of the processor's time a frame. A round
//! corner is still a quad, so [`CornerStyle::ROUND`] costs what it always
//! did.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::theme;
#[cfg(doc)]
use super::theme::Tokens;
use super::transition::{self, Kind, Shelled};

/// How the corners of everything the crate draws are shaped: a part of
/// the live look, [`Tokens::corners`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerStyle {
    /// How far a corner eases into its sides, 0 (a quarter circle) to 1
    /// (no part of it is a circle).
    pub smoothing: f32,
    /// What the design's corner radii are multiplied by,
    /// `0..=`[`MAX_SCALE`](Self::MAX_SCALE). A smooth corner looks
    /// tighter than a round one of the same radius, so squircles are
    /// usually given a little more.
    pub scale: f32,
}

impl CornerStyle {
    /// Quarter circles at the design's own radii: the default.
    pub const ROUND: CornerStyle = CornerStyle {
        smoothing: 0.0,
        scale: 1.0,
    };

    /// Squircles: corners smoothed all the way, at radii a third larger.
    pub const SQUIRCLE: CornerStyle = CornerStyle {
        smoothing: 1.0,
        scale: 4.0 / 3.0,
    };

    /// The largest multiple of the design's radii.
    pub const MAX_SCALE: f32 = 4.0;

    /// Whether the corners are plain round ones.
    pub fn is_round(self) -> bool {
        self.smoothing <= 0.0
    }

    /// The style with both values in range; one that is not a number
    /// takes [`ROUND`](Self::ROUND)'s.
    pub fn clamped(self) -> Self {
        let within = |v: f32, max: f32, round: f32| {
            if v.is_finite() {
                v.clamp(0.0, max)
            } else {
                round
            }
        };
        CornerStyle {
            smoothing: within(self.smoothing, 1.0, Self::ROUND.smoothing),
            scale: within(self.scale, Self::MAX_SCALE, Self::ROUND.scale),
        }
    }

    /// The radius drawn where the design says `radius`.
    pub fn radius(self, radius: Pixels) -> Pixels {
        radius * self.scale
    }

    fn radii(self, radii: Corners<Pixels>) -> Corners<Pixels> {
        radii.map(|r| self.radius(*r))
    }
}

impl Default for CornerStyle {
    fn default() -> Self {
        CornerStyle::ROUND
    }
}

/// What was worked out for the last frames, by what it was made from.
/// Most of a window is where it was a frame ago, and building an outline
/// costs more than anything else about drawing it.
struct Kept<K, V>(HashMap<K, V>);

impl<K: Eq + Hash, V: Clone> Kept<K, V> {
    /// Past this many the lot is dropped: panels on the move leave an
    /// outline behind for every place they were in.
    const MOST: usize = 1024;

    fn new() -> Self {
        Kept(HashMap::new())
    }

    fn get(&mut self, key: K, make: impl FnOnce() -> V) -> V {
        if let Some(kept) = self.0.get(&key) {
            return kept.clone();
        }
        if self.0.len() >= Self::MOST {
            self.0.clear();
        }
        let made = make();
        self.0.insert(key, made.clone());
        made
    }
}

thread_local! {
    /// Outlines, by their shape and the width of the edge (0 for a fill).
    static PATHS: RefCell<Kept<[u32; 13], Option<Path>>> = RefCell::new(Kept::new());
    /// Slices of a corner, by its radius and reach and the size of a pixel.
    static SLICES: RefCell<Kept<[u32; 3], Rc<[Slice]>>> = RefCell::new(Kept::new());
}

/// One corner of a [`Shape`]: the radius of its arc and how far along
/// each side the whole corner reaches. A round corner reaches its radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Corner {
    radius: f32,
    reach: f32,
}

/// Below this much smoothing a corner is drawn round: the two are then
/// within a hundredth of a point of each other at any radius in use.
const LEAST_SMOOTHING: f32 = 0.02;

/// How far the round corners an image is drawn with may stray from the
/// smooth one they stand in for, in points.
const IMAGE_TOLERANCE: f32 = 0.08;

/// A stretch of a corner, measured along one side from the corner's tip,
/// and the radius of the round corner that follows it there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slice {
    from: f32,
    to: f32,
    radius: f32,
}

impl Corner {
    /// The smoothing the corner has room for.
    fn smoothing(self) -> f32 {
        if self.radius > 0.0 {
            (self.reach / self.radius - 1.0).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The curve from the incoming side to the arc, as a cubic's four
    /// points: each how far before the corner's tip and how far past it.
    /// The curve on the other side of the arc is its mirror image.
    fn easing(self) -> [[f32; 2]; 4] {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};
        let (r, p, smoothing) = (self.radius, self.reach, self.smoothing());
        // what is left of the quarter circle, and the turn before it
        let arc = FRAC_PI_2 * (1.0 - smoothing);
        let turn = FRAC_PI_4 * smoothing;
        let chord = (arc * 0.5).sin() * r * SQRT_2;
        // the last handle runs along the arc's tangent; the first two are
        // set so that the curve leaves the side without a bend
        let c = r * (turn * 0.5).tan() * turn.cos();
        let d = c * turn.tan();
        let b = (p - chord - c - d) / 3.0;
        let a = 2.0 * b;
        [[p, 0.0], [p - a, 0.0], [p - a - b, 0.0], [p - a - b - c, d]]
    }

    /// The whole corner as quadratic curves, each its handle and its end,
    /// from the incoming side to the outgoing one.
    ///
    /// gpui draws quadratics. It would turn the cubics into some itself,
    /// but a hair outside the box where they leave the sides, which shows
    /// on a bright edge. A handle where the two ends' tangents meet keeps
    /// each curve on the inside.
    fn curves(self) -> Vec<[[f32; 2]; 2]> {
        // under a fiftieth of a point off at the largest panel radius
        const EASING: usize = 4;
        const ARC: usize = 2;
        let e = self.easing();
        let smoothing = self.smoothing();
        // points of the first half and the way the outline goes there
        let mut knots: Vec<[[f32; 2]; 2]> = Vec::with_capacity(EASING + ARC + 1);
        for i in 0..=EASING {
            let t = i as f32 / EASING as f32;
            let u = 1.0 - t;
            let at = |k: usize| {
                u * u * u * e[0][k]
                    + 3.0 * u * u * t * e[1][k]
                    + 3.0 * u * t * t * e[2][k]
                    + t * t * t * e[3][k]
            };
            let way = |k: usize| {
                u * u * (e[1][k] - e[0][k])
                    + 2.0 * u * t * (e[2][k] - e[1][k])
                    + t * t * (e[3][k] - e[2][k])
            };
            knots.push([[at(0), at(1)], [way(0), way(1)]]);
        }
        if smoothing < 1.0 - LEAST_SMOOTHING {
            // on to the middle of what is left of the quarter circle
            use std::f32::consts::FRAC_PI_4;
            for i in 1..=ARC {
                let turn = FRAC_PI_4 * (smoothing + (1.0 - smoothing) * i as f32 / ARC as f32);
                let (sin, cos) = turn.sin_cos();
                knots.push([
                    [self.radius * (1.0 - sin), self.radius * (1.0 - cos)],
                    [-cos, sin],
                ]);
            }
        }
        let mirrored: Vec<_> = knots
            .iter()
            .rev()
            .skip(1)
            .map(|[at, way]| [[at[1], at[0]], [-way[1], -way[0]]])
            .collect();
        knots.extend(mirrored);
        knots
            .windows(2)
            .map(|pair| {
                let ([a, da], [b, db]) = (pair[0], pair[1]);
                let cross = da[0] * db[1] - da[1] * db[0];
                let (x, y) = (b[0] - a[0], b[1] - a[1]);
                let handle = if cross.abs() > 1e-6 {
                    let far = (x * db[1] - y * db[0]) / cross;
                    [a[0] + da[0] * far, a[1] + da[1] * far]
                } else {
                    [a[0] + x * 0.5, a[1] + y * 0.5]
                };
                [handle, b]
            })
            .collect()
    }

    /// How far along both sides the middle of the corner is.
    fn middle(self) -> f32 {
        self.radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2)
    }

    /// How far the corner is from the side `along` it from the tip, for a
    /// place between the [`middle`](Self::middle) and the reach.
    fn depth(self, along: f32) -> f32 {
        let e = self.easing();
        if along >= e[0][0] {
            return 0.0;
        }
        if along <= e[3][0] {
            // the arc
            let across = self.radius - along;
            return self.radius
                - (self.radius * self.radius - across * across)
                    .max(0.0)
                    .sqrt();
        }
        // the curve runs toward the tip all the way, so halving finds it
        let at = |t: f32, k: usize| {
            let u = 1.0 - t;
            u * u * u * e[0][k]
                + 3.0 * u * u * t * e[1][k]
                + 3.0 * u * t * t * e[2][k]
                + t * t * t * e[3][k]
        };
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..14 {
            let t = (low + high) * 0.5;
            if at(t, 0) > along {
                low = t;
            } else {
                high = t;
            }
        }
        at((low + high) * 0.5, 1)
    }

    /// The corner from its middle to its reach in stretches that a round
    /// corner of one radius each follows to [`IMAGE_TOLERANCE`]. They
    /// start and end on whole `pixel`s, and the first may start a little
    /// before the middle.
    fn slices(self, pixel: f32) -> Vec<Slice> {
        let first = (self.middle() / pixel).floor() as usize;
        let last = (self.reach / pixel).ceil() as usize;
        let depths: Vec<f32> = (first..=last)
            .map(|i| self.depth((i as f32 * pixel).max(self.middle())))
            .collect();
        // the round corner through a point of this one
        let radius = |along: f32, depth: f32| along + depth + (2.0 * along * depth).sqrt();
        let strays = |i: usize, radius: f32| {
            let across = radius - (i as f32 * pixel).max(self.middle());
            let round = if across > 0.0 {
                radius - (radius * radius - across * across).max(0.0).sqrt()
            } else {
                0.0
            };
            (round - depths[i - first]).abs() > IMAGE_TOLERANCE
        };
        let mut slices = Vec::new();
        let mut from = first;
        while from < last {
            let through = |to: usize| {
                let along = ((from + to) as f32 * 0.5 * pixel).max(self.middle());
                let (a, b) = ((from + to) / 2, (from + to).div_ceil(2));
                radius(along, (depths[a - first] + depths[b - first]) * 0.5)
            };
            let mut to = from + 1;
            while to < last {
                let r = through(to + 1);
                if strays(from, r) || strays(to + 1, r) {
                    break;
                }
                to += 1;
            }
            slices.push(Slice {
                from: from as f32 * pixel,
                to: to as f32 * pixel,
                radius: through(to),
            });
            from = to;
        }
        slices
    }
}

/// A box and its four corners, top left first and clockwise: what a quad
/// is drawn as when its corners are not plain round ones.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    bounds: Bounds<Pixels>,
    corners: [Corner; 4],
}

impl Shape {
    /// `bounds` with corners of `radii`, scaled and smoothed as `style`
    /// says and as far as the sides have room for.
    fn new(bounds: Bounds<Pixels>, radii: Corners<Pixels>, style: CornerStyle) -> Shape {
        let style = style.clamped();
        let (w, h) = (
            f32::from(bounds.size.width).max(0.0),
            f32::from(bounds.size.height).max(0.0),
        );
        let most = w.min(h) * 0.5;
        let radius = |r: Pixels| {
            let r = f32::from(style.radius(r));
            if r.is_finite() {
                r.clamp(0.0, most)
            } else {
                0.0
            }
        };
        let r = [
            radius(radii.top_left),
            radius(radii.top_right),
            radius(radii.bottom_right),
            radius(radii.bottom_left),
        ];
        // two corners share the side between them by their radii
        let share = |side: f32, own: f32, other: f32| {
            if own > 0.0 {
                side * own / (own + other)
            } else {
                0.0
            }
        };
        let corner = |i: usize, beside: usize, below: usize| Corner {
            radius: r[i],
            reach: (r[i] * (1.0 + style.smoothing))
                .min(share(w, r[i], r[beside]))
                .min(share(h, r[i], r[below]))
                .max(r[i]),
        };
        Shape {
            bounds,
            corners: [
                corner(0, 1, 3),
                corner(1, 0, 2),
                corner(2, 3, 1),
                corner(3, 2, 0),
            ],
        }
    }

    /// Whether every corner came out as a quarter circle or a square one.
    fn is_round(&self) -> bool {
        self.corners
            .iter()
            .all(|c| c.smoothing() < LEAST_SMOOTHING || c.radius <= 0.0)
    }

    /// The shape `by` further in on every side, its corners about the
    /// same centers: the inner line of an edge that wide.
    fn inset(&self, by: Pixels) -> Shape {
        let d = f32::from(by);
        Shape {
            bounds: self.bounds.inset(by),
            corners: self.corners.map(|c| {
                if c.radius > d {
                    Corner {
                        radius: c.radius - d,
                        reach: c.reach - d,
                    }
                } else {
                    Corner::default()
                }
            }),
        }
    }

    /// Adds the outline to `path`, clockwise from the top side.
    fn add_to(&self, path: &mut PathBuilder) {
        let b = self.bounds;
        let tips = [b.origin, b.top_right(), b.bottom_right(), b.bottom_left()];
        // the way along the side into each corner, and out of it
        const WAYS: [[f32; 2]; 4] = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
        for (i, (corner, tip)) in self.corners.iter().zip(tips).enumerate() {
            let (into, out) = (WAYS[i], WAYS[(i + 1) % 4]);
            let at = |[before, past]: [f32; 2]| {
                tip + point(
                    px(out[0] * past - into[0] * before),
                    px(out[1] * past - into[1] * before),
                )
            };
            let start = at([corner.reach, 0.0]);
            if i == 0 {
                path.move_to(start);
            } else {
                path.line_to(start);
            }
            if corner.radius <= 0.0 {
                continue;
            }
            for [handle, to] in corner.curves() {
                path.curve_to(at(to), at(handle));
            }
        }
        path.close();
    }

    /// The outline and all it encloses.
    fn path(&self) -> Option<Path> {
        self.kept(px(0.0))
    }

    /// The band between the outline and the one `width` further in.
    fn edge(&self, width: Pixels) -> Option<Path> {
        self.kept(width)
    }

    fn kept(&self, edge: Pixels) -> Option<Path> {
        let (b, [tl, tr, br, bl]) = (self.bounds, self.corners);
        let key = [
            b.origin.x.into(),
            b.origin.y.into(),
            b.size.width.into(),
            b.size.height.into(),
            tl.radius,
            tl.reach,
            tr.radius,
            tr.reach,
            br.radius,
            br.reach,
            bl.radius,
            bl.reach,
            edge.into(),
        ]
        .map(f32::to_bits);
        PATHS.with_borrow_mut(|kept| {
            kept.get(key, || {
                // even-odd, so an edge's inner outline cuts the hole
                let mut path = PathBuilder::fill();
                self.add_to(&mut path);
                if edge > px(0.0) {
                    self.inset(edge).add_to(&mut path);
                }
                path.build().ok()
            })
        })
    }
}

/// `bounds` on the window's own pixels, as gpui puts a quad: a side
/// between two pixels would be a blurred line.
fn on_pixels(bounds: Bounds<Pixels>, window: &Window) -> Bounds<Pixels> {
    let scale = window.scale_factor();
    // halves go toward zero, gpui's own rounding
    let snap = |v: Pixels| {
        let v = f32::from(v) * scale;
        px((v.abs() - 0.5).ceil().copysign(v) / scale)
    };
    Bounds::from_corners(
        point(snap(bounds.left()), snap(bounds.top())),
        point(snap(bounds.right()), snap(bounds.bottom())),
    )
}

/// The width of a line of `width` in whole pixels of the window, never
/// none of them.
fn line_on_pixels(width: Pixels, window: &Window) -> Pixels {
    let scale = window.scale_factor();
    px((f32::from(width) * scale).round().max(1.0) / scale)
}

/// The outline of `bounds` with corners of the design's `radii` in
/// `style`, to fill, stroke or clip by in a canvas of an app's own.
/// `None` for a box with no area.
///
/// ```no_run
/// # use gpui_glass::prelude::*;
/// use gpui_glass::corners;
/// # fn f(bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
/// let style = theme::tokens(cx).corners;
/// if let Some(outline) = corners::path(bounds, Corners::all(px(16.0)), style) {
///     window.paint_path(outline, accent(cx));
/// }
/// # }
/// ```
pub fn path(bounds: Bounds<Pixels>, radii: Corners<Pixels>, style: CornerStyle) -> Option<Path> {
    if bounds.is_empty() {
        return None;
    }
    Shape::new(bounds, radii, style).path()
}

/// Paint `quad` with its corners in `style`: what `window.paint_quad`
/// does, for a canvas that draws with the live corners. The quad's radii
/// are the design's; the style's scale is applied to them here.
///
/// ```no_run
/// # use gpui_glass::prelude::*;
/// use gpui_glass::corners;
/// # fn f(bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
/// let quad = fill(bounds, pal(cx).chip).corner_radii(px(8.0));
/// corners::paint(quad, theme::tokens(cx).corners, window);
/// # }
/// ```
///
/// A quad whose sides have edges of different widths, or a dashed edge,
/// keeps plain round corners.
pub fn paint(quad: PaintQuad, style: CornerStyle, window: &mut Window) {
    let widths = quad.border_widths;
    let even = [widths.right, widths.bottom, widths.left]
        .iter()
        .all(|w| *w == widths.top);
    let shape = Shape::new(on_pixels(quad.bounds, window), quad.corner_radii, style);
    if shape.is_round() || !even || quad.border_style != BorderStyle::Solid {
        window.paint_quad(PaintQuad {
            corner_radii: style.radii(quad.corner_radii),
            ..quad
        });
        return;
    }
    if shape.bounds.is_empty() {
        return;
    }
    if !quad.background.is_transparent() {
        if let Some(path) = shape.path() {
            window.paint_path(path, quad.background);
        }
    }
    if widths.top > px(0.0) && !quad.border_color.is_transparent() {
        if let Some(path) = shape.edge(line_on_pixels(widths.top, window)) {
            window.paint_path(path, quad.border_color);
        }
    }
}

/// Paint the frosted fill of a glass container inside its edge, 1 point
/// wide: `picture` (an opaque image and where it lies), over `ground` for
/// where it does not reach, and under `tint`. `bounds` is what the edge
/// encloses, `radius` the container's own, by the design.
pub(crate) fn paint_frosted(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    style: CornerStyle,
    picture: (&Arc<RenderImage>, Bounds<Pixels>),
    [ground, tint]: [Rgba; 2],
    window: &mut Window,
) {
    let (image, at) = picture;
    let edge = px(1.0);
    let shape = Shape::new(
        on_pixels(bounds.dilate(edge), window),
        Corners::all(radius),
        style,
    )
    .inset(line_on_pixels(edge, window));
    if shape.is_round() {
        let corners = Corners::all((style.radius(radius) - edge).max(px(0.0)));
        window.paint_quad(fill(bounds, ground).corner_radii(corners));
        let _ = window.paint_image(bounds, at, corners, image.clone(), 0, false);
        window.paint_quad(fill(bounds, tint).corner_radii(corners));
        return;
    }
    if shape.bounds.is_empty() {
        return;
    }
    let Some(path) = shape.path() else { return };
    window.paint_path(path.clone(), ground);
    paint_image(&shape, image, at, window);
    window.paint_path(path, tint);
}

/// Paint `image`, laid over `at`, inside a smooth `shape` whose corners
/// are all alike.
///
/// gpui cuts an image with round corners only, so this one is painted in
/// stretches, each let through by a mask and each with the radius that
/// follows the corner there. All of them are cut from the same box, so the
/// picture runs on from one to the next.
fn paint_image(shape: &Shape, image: &Arc<RenderImage>, at: Bounds<Pixels>, window: &mut Window) {
    let b = shape.bounds;
    let (corner, pixel) = (shape.corners[0], 1.0 / window.scale_factor());
    let key = [corner.radius, corner.reach, pixel].map(f32::to_bits);
    let slices = SLICES.with_borrow_mut(|kept| kept.get(key, || corner.slices(pixel).into()));
    let (Some(first), Some(last)) = (slices.first(), slices.last()) else {
        return;
    };
    let (middle, reach) = (px(first.from), px(last.to));
    let through = |left: Pixels, top: Pixels, right: Pixels, bottom: Pixels, radius: f32| {
        let mask = Bounds::from_corners(point(left, top), point(right, bottom));
        (mask, Corners::all(px(radius)))
    };
    let mut parts = Vec::with_capacity(6 * slices.len() + 3);
    // between the corners, from side to side and from top to bottom
    parts.push(through(
        b.left(),
        b.top() + reach,
        b.right(),
        b.bottom() - reach,
        0.0,
    ));
    for (top, bottom) in [
        (b.top(), b.top() + middle),
        (b.bottom() - middle, b.bottom()),
    ] {
        parts.push(through(
            b.left() + reach,
            top,
            b.right() - reach,
            bottom,
            0.0,
        ));
    }
    for slice in slices.iter() {
        let (from, to, r) = (px(slice.from), px(slice.to), slice.radius);
        // where a corner runs down its side: whole rows
        parts.push(through(
            b.left(),
            b.top() + from,
            b.right(),
            b.top() + to,
            r,
        ));
        parts.push(through(
            b.left(),
            b.bottom() - to,
            b.right(),
            b.bottom() - from,
            r,
        ));
        // where it runs along the top or the bottom
        for (top, bottom) in [
            (b.top(), b.top() + middle),
            (b.bottom() - middle, b.bottom()),
        ] {
            parts.push(through(b.left() + from, top, b.left() + to, bottom, r));
            parts.push(through(b.right() - to, top, b.right() - from, bottom, r));
        }
    }
    // one layer: none of the parts lies over another
    window.paint_layer(|window| {
        for (bounds, corners) in parts.into_iter().filter(|(mask, _)| !mask.is_empty()) {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let _ = window.paint_image(b, at, corners, image.clone(), 0, false);
            });
        }
    });
}

/// An element's fill, edge and corner radius, drawn with the live
/// corners. Put it on with [`Skinned::skin`].
///
/// It stands in for `.rounded(..)`, `.bg(..)`, `.border_1()`,
/// `.border_color(..)` and `.hover(|s| s.bg(..))`, and with
/// [`CornerStyle::ROUND`] is exactly those. gpui draws them with round
/// corners only, so with squircles the skin is an element of its own under
/// the content.
#[derive(Clone, Debug)]
pub struct Skin {
    radii: Corners<Pixels>,
    fill: Option<Background>,
    hover: Option<Background>,
    edge: Option<(Pixels, Hsla)>,
    shell: Option<Kind>,
}

impl Skin {
    /// Nothing drawn yet, with corners of the design's `radius` (one
    /// length, or gpui's `Corners` for one of each).
    pub fn new(radius: impl Into<Corners<Pixels>>) -> Self {
        Skin {
            radii: radius.into(),
            fill: None,
            hover: None,
            edge: None,
            shell: None,
        }
    }

    /// Let a running view transition take over this control's fill and edge.
    pub(crate) fn shell(mut self, kind: Kind) -> Self {
        self.shell = transition::flying().then_some(kind);
        self
    }

    /// Fill it with a color or a gradient.
    pub fn fill(mut self, fill: impl Into<Background>) -> Self {
        self.fill = Some(fill.into());
        self
    }

    /// The fill while the pointer is over the element. It uses up the
    /// element's own `.hover(..)`, which gpui takes once.
    pub fn hover(mut self, fill: impl Into<Background>) -> Self {
        self.hover = Some(fill.into());
        self
    }

    /// An edge `width` wide inside the element's bounds, which makes room
    /// for it as a border does.
    pub fn edge(mut self, width: Pixels, color: impl Into<Hsla>) -> Self {
        self.edge = Some((width, color.into()));
        self
    }

    /// The part that draws itself, over an element whose border is `border`
    /// wide: it reaches under it.
    fn layer(self, border: Edges<AbsoluteLength>, style: CornerStyle) -> impl IntoElement {
        let Skin {
            radii,
            fill: rest,
            hover,
            edge,
            ..
        } = self;
        let out = |width: AbsoluteLength| match width {
            AbsoluteLength::Pixels(v) => Length::from(-v),
            AbsoluteLength::Rems(v) => Length::from(rems(-v.0)),
        };
        canvas(
            move |bounds, window, _| {
                hover.map(|hover| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    (hitbox, hover)
                })
            },
            move |bounds, hover, window, cx| {
                // what gpui's own hover style asks
                let over = |hitbox: &Hitbox, window: &Window, cx: &App| {
                    !cx.has_active_drag()
                        && !window.last_input_was_touch()
                        && hitbox.is_hovered(window)
                };
                let shown = match hover {
                    Some((hitbox, hover)) if over(&hitbox, window, cx) => Some(hover),
                    _ => rest,
                };
                let (width, color) = edge.unwrap_or((px(0.0), transparent_black()));
                let quad = fill(bounds, shown.unwrap_or_else(|| transparent_black().into()))
                    .corner_radii(radii)
                    .border_widths(width)
                    .border_color(color);
                paint(quad, style, window);
            },
        )
        .absolute()
        .top(out(border.top))
        .right(out(border.right))
        .bottom(out(border.bottom))
        .left(out(border.left))
    }
}

impl FluentBuilder for Skin {}

/// Adds [`skin`](Self::skin) to elements.
pub trait Skinned: Sized {
    /// Give the element `skin`, drawn with the live corners. Call it after
    /// anything that sets a border (`.border_2()`,
    /// [`key_stop`](crate::focus::Pressable::key_stop)) and before the
    /// element's children, which are drawn over it.
    fn skin(self, skin: Skin, cx: &App) -> Self;
}

impl<E> Skinned for E
where
    E: InteractiveElement + ParentElement + Styled + FluentBuilder,
{
    fn skin(mut self, skin: Skin, cx: &App) -> Self {
        let style = theme::tokens(cx).corners;
        // the corners of the element itself: its shadow, its focus ring
        let radii = style.radii(skin.radii);
        let corners = &mut self.style().corner_radii;
        corners.top_left = Some(radii.top_left.into());
        corners.top_right = Some(radii.top_right.into());
        corners.bottom_right = Some(radii.bottom_right.into());
        corners.bottom_left = Some(radii.bottom_left.into());
        // A moving outline uses circular arcs at the theme's scaled radius.
        // Keep the fill on the element so `shell` can take it over. A separate
        // squircle layer would leave a second fill behind the moving content.
        if style.is_round() || skin.shell.is_some() {
            return self
                .when_some(skin.fill, |d, fill| d.bg(fill))
                .when_some(skin.edge, |d, (width, color)| {
                    d.border(width).border_color(color)
                })
                .when_some(skin.hover, |d, hover| d.hover(move |s| s.bg(hover)))
                .when_some(skin.shell, |d, kind| d.shell(kind, px(0.0)));
        }
        if let Some((width, _)) = skin.edge {
            // the room for it, and nothing drawn there
            self = self.border(width).border_color(transparent_black());
        }
        let widths = &self.style().border_widths;
        let none = AbsoluteLength::from(px(0.0));
        let border = Edges {
            top: widths.top.unwrap_or(none),
            right: widths.right.unwrap_or(none),
            bottom: widths.bottom.unwrap_or(none),
            left: widths.left.unwrap_or(none),
        };
        self
            // no change of its own, but the window is drawn again when the
            // pointer comes and goes
            .when(skin.hover.is_some(), |d| d.hover(|s| s))
            .child(skin.layer(border, style))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn boxed(w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(20.0)), size(px(w), px(h)))
    }

    fn style(smoothing: f32) -> CornerStyle {
        CornerStyle {
            smoothing,
            scale: 1.0,
        }
    }

    /// How far the round corner of `radius` is from the side, `along` it.
    fn round(radius: f32, along: f32) -> f32 {
        let across = (radius - along).max(0.0);
        radius - (radius * radius - across * across).max(0.0).sqrt()
    }

    #[test]
    fn the_design_is_round_and_a_style_is_kept_in_range() {
        assert_eq!(CornerStyle::default(), CornerStyle::ROUND);
        assert_eq!(theme::Tokens::default().corners, CornerStyle::ROUND);
        assert!(CornerStyle::ROUND.is_round());
        assert!(!CornerStyle::SQUIRCLE.is_round());
        for style in [CornerStyle::ROUND, CornerStyle::SQUIRCLE] {
            assert_eq!(style.clamped(), style);
        }
        let wild = CornerStyle {
            smoothing: 7.0,
            scale: -1.0,
        };
        assert_eq!(
            wild.clamped(),
            CornerStyle {
                smoothing: 1.0,
                scale: 0.0
            }
        );
        let broken = CornerStyle {
            smoothing: f32::NAN,
            scale: f32::INFINITY,
        };
        assert_eq!(broken.clamped(), CornerStyle::ROUND);
    }

    #[test]
    fn a_smooth_corner_reaches_further_and_keeps_its_middle() {
        for smoothing in [0.25, 0.6, 1.0] {
            let shape = Shape::new(
                boxed(200.0, 120.0),
                Corners::all(px(16.0)),
                style(smoothing),
            );
            assert!(!shape.is_round());
            let corner = shape.corners[0];
            assert_eq!(shape.corners, [corner; 4]);
            assert_eq!(corner.radius, 16.0);
            assert!((corner.reach - 16.0 * (1.0 + smoothing)).abs() < 1e-4);
            // the middle is the round corner's own
            let middle = corner.middle();
            assert!((corner.depth(middle) - middle).abs() < 1e-3);
            // it touches the side only where it ends
            assert_eq!(corner.depth(corner.reach), 0.0);
            assert!(corner.depth(16.0) > 0.0);
            // and lies inside the round corner by a fraction of a point,
            // coming nearer to the side all the way
            let mut before = f32::INFINITY;
            for i in 0..=100 {
                let along = middle + (corner.reach - middle) * i as f32 / 100.0;
                let depth = corner.depth(along);
                assert!(depth <= before + 1e-3, "{along}: {depth} after {before}");
                let inside = depth - round(16.0, along);
                assert!((-0.02..1.2).contains(&inside), "{along}: {inside}");
                before = depth;
            }
        }
    }

    #[test]
    fn the_curves_drawn_follow_the_corner_and_stay_in_the_box() {
        for (radius, smoothing) in [(21.3, 1.0), (28.0, 0.6), (16.0, 0.1), (7.0, 0.99)] {
            let shape = Shape::new(
                boxed(200.0, 120.0),
                Corners::all(px(radius)),
                style(smoothing),
            );
            let corner = shape.corners[0];
            let curves = corner.curves();
            let mut from = [corner.reach, 0.0];
            for [handle, to] in &curves {
                for i in 0..=20 {
                    let t = i as f32 / 20.0;
                    let u = 1.0 - t;
                    let at = |k: usize| u * u * from[k] + 2.0 * u * t * handle[k] + t * t * to[k];
                    let (x, y) = (at(0), at(1));
                    assert!(x >= -1e-3 && y >= -1e-3, "outside at {x}, {y}");
                    // past the middle the other side is the near one
                    let (along, depth) = if x > y { (x, y) } else { (y, x) };
                    let off = depth - corner.depth(along);
                    assert!(off.abs() < 0.03, "{radius}, {smoothing}, {along}: {off}");
                }
                from = *to;
            }
            assert!(from[0].abs() < 1e-3 && (from[1] - corner.reach).abs() < 1e-3);
        }
    }

    #[test]
    fn a_pill_and_a_circle_stay_what_they_are() {
        for (w, h) in [(90.0, 28.0), (28.0, 28.0), (28.0, 90.0)] {
            let shape = Shape::new(boxed(w, h), Corners::all(px(14.0)), CornerStyle::SQUIRCLE);
            assert!(shape.is_round(), "{w} by {h}");
        }
        // more radius than there is room for is a pill too
        let shape = Shape::new(boxed(90.0, 28.0), Corners::all(px(500.0)), style(1.0));
        assert_eq!(shape.corners[0].radius, 14.0);
        assert!(shape.is_round());
    }

    #[test]
    fn corners_share_a_short_side_and_never_overlap() {
        let radii = Corners {
            top_left: px(12.0),
            top_right: px(4.0),
            bottom_right: px(0.0),
            bottom_left: px(9.0),
        };
        for (w, h) in [(26.0, 26.0), (30.0, 200.0), (200.0, 25.0), (3.0, 3.0)] {
            let shape = Shape::new(boxed(w, h), radii, CornerStyle::SQUIRCLE);
            let [tl, tr, br, bl] = shape.corners.map(|c| c.reach);
            for (one, other, side) in [(tl, tr, w), (bl, br, w), (tl, bl, h), (tr, br, h)] {
                assert!(one + other <= side + 1e-3, "{one} + {other} on {side}");
            }
            assert_eq!(br, 0.0, "a square corner stays square");
            assert!(shape.path().is_some());
        }
    }

    #[test]
    fn what_is_kept_is_made_once_and_does_not_pile_up() {
        let mut kept = Kept::new();
        assert_eq!(kept.get(1, || "one"), "one");
        assert_eq!(kept.get(1, || "again"), "one");
        for i in 0..5000 {
            assert_eq!(kept.get(i + 2, || "other"), "other");
            assert!(kept.0.len() <= Kept::<i32, &str>::MOST);
        }
    }

    #[test]
    fn a_square_box_and_one_without_area_are_no_trouble() {
        let square = Shape::new(boxed(40.0, 40.0), Corners::default(), CornerStyle::SQUIRCLE);
        assert!(square.is_round());
        assert!(path(boxed(40.0, 40.0), Corners::default(), CornerStyle::SQUIRCLE).is_some());
        for (w, h) in [(0.0, 40.0), (40.0, 0.0), (-5.0, 40.0)] {
            let bounds = boxed(w, h);
            assert!(path(bounds, Corners::all(px(8.0)), CornerStyle::SQUIRCLE).is_none());
        }
        let broken = Shape::new(boxed(40.0, 40.0), Corners::all(px(f32::NAN)), style(1.0));
        assert_eq!(broken.corners[0].radius, 0.0);
        // an edge wider than the corner is square inside
        let shape = Shape::new(boxed(40.0, 40.0), Corners::all(px(6.0)), style(1.0));
        assert_eq!(shape.inset(px(6.0)).corners, [Corner::default(); 4]);
        assert!(shape.edge(px(6.0)).is_some());
    }

    #[test]
    fn an_edge_is_as_wide_around_the_corner_as_along_the_side() {
        for smoothing in [0.3, 1.0] {
            let shape = Shape::new(
                boxed(200.0, 120.0),
                Corners::all(px(20.0)),
                style(smoothing),
            );
            let (outer, inner) = (shape.corners[0], shape.inset(px(1.0)).corners[0]);
            // points of the outer line, and how far the inner line is
            let place = |c: Corner, i: usize| {
                let middle = c.middle();
                let along = middle + (c.reach - middle) * i as f32 / 400.0;
                [along, c.depth(along)]
            };
            for i in (0..=400).step_by(10) {
                let [x, y] = place(outer, i);
                let near = (0..=400)
                    .map(|j| {
                        let [u, v] = place(inner, j);
                        (u + 1.0 - x).hypot(v + 1.0 - y)
                    })
                    .fold(f32::INFINITY, f32::min);
                assert!((near - 1.0).abs() < 0.05, "{smoothing}, {i}: {near}");
            }
        }
    }

    #[test]
    fn the_slices_of_a_picture_follow_the_corner_without_a_gap() {
        for (radius, smoothing, scale) in [
            (16.0, 0.6, 1.0),
            (21.3, 1.0, 2.0),
            (9.0, 1.0, 1.5),
            (60.0, 0.4, 2.0),
        ] {
            let bounds = boxed(400.0, 300.0);
            let shape = Shape::new(bounds, Corners::all(px(radius)), style(smoothing));
            let corner = shape.corners[0];
            let pixel = 1.0 / scale;
            let slices = corner.slices(pixel);
            assert!(slices.len() < 60, "{} slices", slices.len());
            assert!(slices[0].from <= corner.middle());
            assert!(slices[0].from > corner.middle() - pixel - 1e-3);
            assert!(slices.last().unwrap().to >= corner.reach - 1e-3);
            for pair in slices.windows(2) {
                assert_eq!(pair[0].to, pair[1].from);
            }
            for slice in &slices {
                // masks fall on whole pixels
                for side in [slice.from, slice.to] {
                    let pixels = side / pixel;
                    assert!((pixels - pixels.round()).abs() < 1e-3);
                }
                for i in 0..=8 {
                    let along = slice.from + (slice.to - slice.from) * i as f32 / 8.0;
                    if along < corner.middle() {
                        continue;
                    }
                    let off = round(slice.radius, along) - corner.depth(along);
                    // a slice one pixel wide is as good as it gets
                    let least = if slice.to - slice.from < 1.5 * pixel {
                        0.15
                    } else {
                        0.1
                    };
                    assert!(off.abs() < least, "{radius}, {along}: off by {off}");
                }
            }
        }
    }
}
