//! The quiet 3D scene behind the examples' panels: a ground grid, the three
//! axes, a box and a ball, drawn once into a picture.
//!
//! It is a picture and not a `viewport::Viewport` because the glass blurs a
//! picture. The view is a `Camera` all the same, so it looks like one.

use gpui_glass::theme::{self, Palette};
use gpui_glass::viewport::{Camera, Up};
use gpui_kit::Rgba;

/// Size of the scene in pixels: twice the size of most examples' windows,
/// so that its lines stay sharp on a high density display.
pub const PICTURE: [u32; 2] = [2200, 1400];

/// The view, in pixels of the picture.
const CAMERA: Camera = Camera::new(300.0)
    .with_up(Up::Z)
    .turned(0.7, 0.55)
    .looking_at([0.0, 0.0, 0.35]);

/// Cells of the ground grid either way from the origin, and their side in
/// scene units.
const CELLS: i32 = 12;
const CELL: f32 = 0.5;
/// How strong the grid is at the origin, and how far from it, in scene
/// units, it has faded away.
const GRID_ALPHA: f32 = 0.13;
const GRID_REACH: f32 = 6.0;
/// Length of the axes, in scene units, and how strong they are.
const AXIS: f32 = 1.9;
const AXIS_ALPHA: f32 = 0.75;

/// The box, by its two corners: it stands on the ground.
const BOX: [[f32; 3]; 2] = [[-1.6, -0.7, 0.0], [-0.75, 0.15, 0.85]];
const BOX_COLOR: Rgba = theme::rgb8(0x5A, 0x67, 0x86);
/// The ball, by its center and radius: it rests on the ground.
const BALL: ([f32; 3], f32) = ([0.6, -1.35, 0.42], 0.42);
const BALL_COLOR: Rgba = theme::rgb8(0x6E, 0x66, 0x92);

/// Toward the light, not yet a unit vector: up, and from the viewer's left.
const LIGHT: [f32; 3] = [-0.55, -0.35, 1.0];
/// The light that reaches a side turned away from it.
const AMBIENT: f32 = 0.30;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How bright a surface facing `normal` (a unit vector) is, 0..1.
fn lit(normal: [f32; 3]) -> f32 {
    let toward = dot(normal, LIGHT) / dot(LIGHT, LIGHT).sqrt();
    AMBIENT + (1.0 - AMBIENT) * toward.max(0.0)
}

/// `color` at a brightness of `by`.
fn shade(color: Rgba, by: f32) -> Rgba {
    Rgba {
        r: color.r * by,
        g: color.g * by,
        b: color.b * by,
        a: color.a,
    }
}

/// BGRA rows being painted, over an opaque ground.
struct Sheet {
    width: usize,
    height: usize,
    bgra: Vec<u8>,
}

impl Sheet {
    fn new([width, height]: [u32; 2], ground: Rgba) -> Self {
        let [r, g, b] = [ground.r, ground.g, ground.b].map(|v| (v * 255.0).round() as u8);
        let (width, height) = (width as usize, height as usize);
        Sheet {
            width,
            height,
            bgra: [b, g, r, 255].repeat(width * height),
        }
    }

    /// The middle of the sheet, where the camera's target is drawn.
    fn center(&self) -> [f32; 2] {
        [self.width as f32 * 0.5, self.height as f32 * 0.5]
    }

    /// Lay `color` over the pixel at `x`, `y`, `alpha` strong. Outside the
    /// sheet it does nothing.
    fn blend(&mut self, x: i32, y: i32, color: Rgba, alpha: f32) {
        let inside = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        if !inside || alpha <= 0.0 {
            return;
        }
        let at = (y as usize * self.width + x as usize) * 4;
        for (byte, over) in self.bgra[at..at + 3]
            .iter_mut()
            .zip([color.b, color.g, color.r])
        {
            let under = f32::from(*byte);
            *byte = (under + (over * 255.0 - under) * alpha.min(1.0)).round() as u8;
        }
    }

    /// A smooth stroke `width` pixels wide. `alpha` is how strong it is, by
    /// how far along it is: 0 at `from`, 1 at `to`.
    fn line(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        color: Rgba,
        alpha: impl Fn(f32) -> f32,
    ) {
        // walk the axis the line covers more of, a pixel at a time, and
        // paint the few pixels across it
        let steep = (to[1] - from[1]).abs() > (to[0] - from[0]).abs();
        let turn = |[x, y]: [f32; 2]| if steep { [y, x] } else { [x, y] };
        let (from, to) = (turn(from), turn(to));
        let run = to[0] - from[0];
        if run == 0.0 {
            return;
        }
        let slope = (to[1] - from[1]) / run;
        // the stroke cut along the other axis is wider than it is thick
        let half = width * 0.5 * slope.hypot(1.0);
        let last = if steep { self.height } else { self.width } as f32 - 1.0;
        let first = from[0].min(to[0]).max(0.0).ceil() as i32;
        let end = from[0].max(to[0]).min(last).floor() as i32;
        for along in first..=end {
            let t = (along as f32 - from[0]) / run;
            let middle = from[1] + t * (to[1] - from[1]);
            let strength = alpha(t);
            for across in (middle - half).floor() as i32..=(middle + half).ceil() as i32 {
                let cover = (half + 0.5 - (across as f32 - middle).abs()).clamp(0.0, 1.0);
                let (x, y) = if steep {
                    (across, along)
                } else {
                    (along, across)
                };
                self.blend(x, y, color, cover * strength);
            }
        }
    }

    /// A filled four sided shape with smooth edges, its corners in order
    /// either way around.
    fn quad(&mut self, corners: [[f32; 2]; 4], color: Rgba) {
        let mut area = 0.0;
        let edges = [0, 1, 2, 3].map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            area += a[0] * b[1] - b[0] * a[1];
            (a, [b[0] - a[0], b[1] - a[1]])
        });
        let around = if area < 0.0 { -1.0 } else { 1.0 };
        let low = corners
            .into_iter()
            .fold([f32::MAX; 2], |l, c| [l[0].min(c[0]), l[1].min(c[1])]);
        let high = corners
            .into_iter()
            .fold([f32::MIN; 2], |h, c| [h[0].max(c[0]), h[1].max(c[1])]);
        for y in low[1].floor() as i32..=high[1].ceil() as i32 {
            for x in low[0].floor() as i32..=high[0].ceil() as i32 {
                // how far inside the nearest edge the pixel is
                let inside = edges.iter().fold(f32::MAX, |near, (a, along)| {
                    let from = [x as f32 - a[0], y as f32 - a[1]];
                    let across = along[0] * from[1] - along[1] * from[0];
                    near.min(across * around / along[0].hypot(along[1]))
                });
                // half a pixel over, so that no gap shows between two sides
                self.blend(x, y, color, (inside + 1.0).clamp(0.0, 1.0));
            }
        }
    }
}

fn draw_ground(sheet: &mut Sheet) {
    let center = sheet.center();
    let far = CELLS as f32 * CELL;
    for i in -CELLS..=CELLS {
        let off = i as f32 * CELL;
        let fade = move |t: f32| {
            let along = (t * 2.0 - 1.0) * far;
            GRID_ALPHA * (1.0 - off.hypot(along) / GRID_REACH).max(0.0)
        };
        for ends in [
            [[-far, off, 0.0], [far, off, 0.0]],
            [[off, -far, 0.0], [off, far, 0.0]],
        ] {
            let [from, to] = ends.map(|p| CAMERA.project(p, center));
            sheet.line(from, to, 2.0, Palette::DARK.pure_white, fade);
        }
    }
}

fn draw_axes(sheet: &mut Sheet) {
    let center = sheet.center();
    for (i, color) in theme::AXIS_COLORS.into_iter().enumerate() {
        let mut end = [0.0; 3];
        end[i] = AXIS;
        let [from, to] = [[0.0; 3], end].map(|p| CAMERA.project(p, center));
        sheet.line(from, to, 3.5, color, |_| AXIS_ALPHA);
    }
}

fn draw_box(sheet: &mut Sheet) {
    let center = sheet.center();
    let [_, _, toward] = CAMERA.axes();
    for axis in 0..3 {
        // of each pair of sides one faces the viewer
        let side = usize::from(toward[axis] > 0.0);
        let mut normal = [0.0; 3];
        normal[axis] = if side == 1 { 1.0 } else { -1.0 };
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[on_u, on_v]| {
            let mut p = [0.0; 3];
            p[axis] = BOX[side][axis];
            p[u] = BOX[on_u][u];
            p[v] = BOX[on_v][v];
            CAMERA.project(p, center)
        });
        sheet.quad(corners, shade(BOX_COLOR, lit(normal)));
    }
}

fn draw_ball(sheet: &mut Sheet) {
    let (middle, radius) = BALL;
    let [right, up, toward] = CAMERA.axes();
    let at = CAMERA.project(middle, sheet.center());
    let radius = radius * CAMERA.scale;
    for y in (at[1] - radius).floor() as i32..=(at[1] + radius).ceil() as i32 {
        for x in (at[0] - radius).floor() as i32..=(at[0] + radius).ceil() as i32 {
            let (dx, dy) = ((x as f32 - at[0]) / radius, (at[1] - y as f32) / radius);
            let out = dx.hypot(dy);
            let cover = ((1.0 - out) * radius + 0.5).clamp(0.0, 1.0);
            if cover == 0.0 {
                continue;
            }
            // the ball's surface under this pixel, toward the viewer
            let near = (1.0 - out * out).max(0.0).sqrt();
            let normal = [0, 1, 2].map(|i| right[i] * dx + up[i] * dy + toward[i] * near);
            sheet.blend(x, y, shade(BALL_COLOR, lit(normal)), cover);
        }
    }
}

/// The scene as BGRA rows, [`PICTURE`] pixels: mostly the window's own dark
/// ground, so that what is in front of it leads.
pub fn pixels() -> Vec<u8> {
    let mut sheet = Sheet::new(PICTURE, Palette::DARK.ground);
    draw_ground(&mut sheet);
    draw_axes(&mut sheet);
    // neither hides the other, so the order is free
    draw_ball(&mut sheet);
    draw_box(&mut sheet);
    sheet.bgra
}
