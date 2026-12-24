//! The scene the examples put behind their panels: it stays quiet, so that
//! the panels lead, and it has something in it for the glass to blur.

#[path = "../examples/common/backdrop.rs"]
mod backdrop;

use backdrop::{pixels, PICTURE};
use gpui_glass::theme::Palette;

/// The red, green and blue of each pixel, 0..1.
fn colors() -> Vec<[f32; 3]> {
    pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[b, g, r, _]| [r, g, b].map(|v| f32::from(v) / 255.0))
        .collect()
}

#[test]
fn the_picture_is_whole_and_opaque() {
    let [w, h] = PICTURE;
    let bgra = pixels();
    assert_eq!(bgra.len(), (w * h * 4) as usize);
    assert!(bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
}

#[test]
fn most_of_it_is_the_windows_dark_ground() {
    let ground = Palette::DARK.ground;
    let ground = [ground.r, ground.g, ground.b];
    let colors = colors();
    let quiet = colors
        .iter()
        .filter(|c| (0..3).all(|i| (c[i] - ground[i]).abs() < 0.15))
        .count();
    let share = quiet as f32 / colors.len() as f32;
    assert!(share > 0.85, "{share} of it is ground");
}

#[test]
fn the_solids_are_muted_and_in_the_middle() {
    let [w, h] = PICTURE;
    let mut solid = 0;
    for (i, [r, g, b]) in colors().into_iter().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        // the axes are thin; everything else keeps under half brightness
        solid += usize::from(r.max(g).max(b) > 0.25);
        let margin = x < w / 5 || x > w * 4 / 5 || y < h / 6 || y > h * 5 / 6;
        assert!(
            !margin || r.max(g).max(b) < 0.25,
            "a bright pixel at {x}, {y}, where panels go"
        );
    }
    assert!(solid > 50_000, "a box and a ball: {solid} pixels");
}
