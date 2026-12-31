//! One moment of the app's backdrop as a picture, for its icon. It writes a
//! PPM to standard output; `scripts/make_icon.sh` makes the rest of it.
//!
//! ```sh
//! cargo run --release -p morph-lab --example icon -- 1400 20 0 > icon.ppm
//! ```
//!
//! The numbers are the side in pixels, the moment in seconds and where the
//! colors start, in turns of the color circle.

use std::io::Write;

use gpui_glass::live::{Canvas, Hopf, Painter};

fn main() -> std::io::Result<()> {
    let mut numbers = std::env::args().skip(1).map(|a| a.parse::<f32>().ok());
    let mut next = |or: f32| numbers.next().flatten().unwrap_or(or);
    let side = next(1400.0).clamp(16.0, 8192.0) as usize;
    let (time, hue) = (next(20.0), next(0.0));

    let mut bgra = [0, 0, 0, 255].repeat(side * side);
    Hopf::new().hue(hue).light(1.15).paint(
        time,
        Canvas {
            size: [side, side],
            bgra: &mut bgra,
        },
    );
    let rgb: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let mut out = std::io::stdout().lock();
    write!(out, "P6\n{side} {side}\n255\n")?;
    out.write_all(&rgb)
}
