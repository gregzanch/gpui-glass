//! What is asked of text in a drop: it rests exactly where it does without
//! one, never jumps or folds over itself, stays in the shape, and is drawn
//! once.

// the gpui glob brings its own `test` macro
use core::prelude::v1::test;

use super::fluid::{Drop, Fluid};
use super::plan::{groups, Course, Kind, Look, Rest};
use super::style::{MorphStyle, MorphText};
use super::water::Water;
use super::*;

fn part(id: &'static str, x: f32, y: f32, w: f32, h: f32) -> Rest {
    let frame = Rect::new(x, y, w, h);
    let white = Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.5,
    };
    Rest {
        id: id.into(),
        frame,
        looks: vec![Look {
            rect: frame,
            ..Look::new(Kind::Body, 10.0, white)
        }],
    }
}

/// Changes between blocks of text: a wide one to a tall one, a button to a
/// card, two to one and one to two.
fn changes() -> Vec<(Vec<Rest>, Vec<Rest>)> {
    let wide = || vec![part("a", 0.0, 0.0, 260.0, 70.0)];
    let tall = || vec![part("x", 40.0, 30.0, 170.0, 130.0)];
    let two = || {
        vec![
            part("a", 0.0, 0.0, 120.0, 60.0),
            part("b", 140.0, 0.0, 120.0, 60.0),
        ]
    };
    vec![
        (wide(), tall()),
        (vec![part("a", 0.0, 0.0, 70.0, 28.0)], tall()),
        (two(), vec![part("x", 0.0, 20.0, 260.0, 100.0)]),
        (
            wide(),
            vec![
                part("x", 0.0, 90.0, 120.0, 60.0),
                part("y", 140.0, 90.0, 120.0, 60.0),
            ],
        ),
    ]
}

fn course(from: &[Rest], to: &[Rest], style: MorphStyle) -> Course {
    let ids = |rests: &[Rest]| rests.iter().map(|r| r.id.clone()).collect();
    let pair = Pair {
        from: ids(from),
        to: ids(to),
        style: None,
    };
    let mut groups = groups(&[pair], &style.sound(), from, to);
    Course::new(groups.remove(0), from, to)
}

/// Where text sits in a part: inside its padding.
fn words(rest: &Rest) -> Vec<[f32; 2]> {
    let area = rest.frame.grown(-9.0);
    let step = |i: usize, n: usize| i as f32 / (n - 1) as f32;
    let row = |y: usize| {
        (0..12).map(move |x| [area.x + area.w * step(x, 12), area.y + area.h * step(y, 5)])
    };
    (0..5).flat_map(row).collect()
}

const STYLES: [MorphStyle; 3] = [
    MorphStyle::rain(),
    MorphStyle::syrup(),
    MorphStyle::snappy(),
];

/// Every part of every change, in every style, with its view.
fn each(mut f: impl FnMut(&Course, bool, usize, &Rest, MorphStyle)) {
    for style in STYLES {
        for (from, to) in changes() {
            let course = course(&from, &to, style);
            for (leaving, rests) in [(true, &from), (false, &to)] {
                for (i, rest) in rests.iter().enumerate() {
                    f(&course, leaving, i, rest, style);
                }
            }
        }
    }
}

fn water(course: &Course, leaving: bool, i: usize, rest: &Rest, t: f32) -> Water {
    course.water(leaving, i, rest.frame, t).expect("text bends")
}

fn seen(water: &Water, p: [f32; 2]) -> [f32; 2] {
    let by = water.shift(p).all;
    [p[0] + by[0], p[1] + by[1]]
}

fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn text_sets_off_from_and_comes_to_rest_in_its_place() {
    each(|course, leaving, i, rest, style| {
        let water = water(course, leaving, i, rest, if leaving { 0.0 } else { 1.0 });
        for p in words(rest) {
            assert!(far(seen(&water, p), p) < 0.02, "{style:?} {p:?}");
        }
    });
}

#[test]
fn no_scraps_of_text_are_left_on_a_shape_too_small_for_it() {
    let article = Rect {
        x: 20.0,
        y: 20.0,
        w: 200.0,
        h: 84.0,
    };
    let button = Rect {
        x: 88.0,
        y: 50.0,
        w: 64.0,
        h: 24.0,
    };
    each(|course, leaving, i, rest, _| {
        // at rest all of it is there
        let water = water(course, leaving, i, rest, if leaving { 0.0 } else { 1.0 });
        for p in words(rest) {
            assert_eq!(water.legible(seen(&water, p)), 1.0, "{p:?}");
        }
    });
    for squeeze in [0.0, 0.5, 1.0] {
        let style = MorphStyle {
            squeeze,
            ..MorphStyle::rain()
        };
        let drop = Drop {
            rect: button,
            radius: 12.0,
        };
        let fluid = Fluid::new(vec![drop], 0.0);
        let water = Water::new(
            vec![drop],
            fluid,
            style,
            0.5,
            [article, button],
            button.center(),
            [false; 2],
            false,
        );
        for x in 0..=20 {
            let p = [article.x + 10.0 * x as f32, article.center()[1]];
            let at = seen(&water, p);
            let out = drop.distance(at[0], at[1]) > 2.0;
            if out || squeeze == 1.0 {
                assert_eq!(water.legible(at), 0.0, "{squeeze} {p:?} at {at:?}");
            }
        }
    }
}

#[test]
fn text_never_jumps() {
    const FRAMES: usize = 400;
    each(|course, leaving, i, rest, style| {
        let mut before: Option<Vec<[f32; 2]>> = None;
        for frame in 0..=FRAMES {
            let water = water(course, leaving, i, rest, frame as f32 / FRAMES as f32);
            let now: Vec<_> = words(rest).into_iter().map(|p| seen(&water, p)).collect();
            if let Some(before) = before {
                let step = before.iter().zip(&now).map(|(a, b)| far(*a, *b));
                let most = step.fold(0.0, f32::max);
                assert!(most < 9.0, "{most} at frame {frame} of {style:?}");
            }
            before = Some(now);
        }
    });
}

#[test]
fn words_keep_their_order_on_a_line() {
    // on its own drop the text may not fold over itself
    for refraction in [-40.0, -8.0, 5.0, 40.0] {
        let style = MorphStyle {
            refraction,
            ripple: 40.0,
            ripple_length: 30.0,
            ..MorphStyle::rain()
        };
        let (from, to) = changes().swap_remove(0);
        let course = course(&from, &to, style);
        for frame in 1..20 {
            let water = water(&course, true, 0, &from[0], frame as f32 / 20.0);
            let y = from[0].frame.center()[1];
            let across: Vec<f32> = (0..200)
                .map(|x| seen(&water, [10.0 + x as f32 * 1.2, y])[0])
                .collect();
            let folds = across.windows(2).filter(|w| w[1] < w[0] - 0.02).count();
            assert_eq!(folds, 0, "{refraction} at {frame}");
        }
    }
}

#[test]
fn text_stays_in_the_shape_it_is_in() {
    let style = MorphStyle {
        squeeze: 1.0,
        ripple: 0.0,
        refraction: 0.0,
        ..MorphStyle::rain()
    };
    let (from, to) = changes().swap_remove(0);
    let course = course(&from, &to, style);
    for frame in 3..=17 {
        let t = frame as f32 / 20.0;
        let water = water(&course, true, 0, &from[0], t);
        let shape = water.now.grown(1.0);
        for p in words(&from[0]) {
            let [x, y] = seen(&water, p);
            let inside = x > shape.x && x < shape.right() && y > shape.y && y < shape.bottom();
            assert!(inside, "[{x}, {y}] is out of {shape:?} at {t}");
        }
    }
}

#[test]
fn the_ring_uncovers_everything_by_the_end() {
    each(|course, leaving, i, rest, _| {
        for (t, old, new) in [(0.0, 1.0, 0.0), (1.0, 0.0, 1.0)] {
            let water = water(course, leaving, i, rest, t);
            for p in words(rest).into_iter().map(|p| seen(&water, p)) {
                let shown = [false, true].map(|second| water.shown(p, second));
                assert_eq!(shown, [old, new], "{p:?} at {t}");
            }
        }
        // and never both in one place
        for frame in 0..=40 {
            let water = water(course, leaving, i, rest, frame as f32 / 40.0);
            for p in words(rest).into_iter().map(|p| seen(&water, p)) {
                assert_eq!(water.shown(p, false) * water.shown(p, true), 0.0);
            }
        }
    });
}

#[test]
fn the_grid_is_close_to_what_it_stands_for_and_never_large() {
    each(|course, leaving, i, rest, style| {
        let water = water(course, leaving, i, rest, 0.5);
        let bent = water.over(rest.frame);
        for p in words(rest) {
            let off = far(bent.at(p).all, water.shift(p).all);
            assert!(off < 0.6, "{off} at {p:?} of {style:?}");
        }
    });
    let (from, to) = changes().swap_remove(0);
    let water = water(
        &course(&from, &to, MorphStyle::rain()),
        true,
        0,
        &from[0],
        0.5,
    );
    for (w, h) in [(0.0, 0.0), (2000.0, 60_000.0), (90_000.0, 1.0)] {
        let area = Rect::new(0.0, 0.0, w, h);
        assert!(water.over(area).corners() < 6000, "{w} by {h}");
    }
}

#[test]
fn any_number_gives_text_a_place() {
    let set: [fn(&mut MorphStyle, f32); 7] = [
        |s, v| s.squeeze = v,
        |s, v| s.refraction = v,
        |s, v| s.lens = v,
        |s, v| s.ripple = v,
        |s, v| s.ripple_length = v,
        |s, v| s.dispersion = v,
        |s, v| (s.light, s.rim, s.shadow, s.shadow_far, s.shadow_soft) = (v, v, v, v, v),
    ];
    for set in set {
        for v in [f32::NAN, f32::INFINITY, -1e9, 1e9, 0.0, 1.0] {
            let mut style = MorphStyle::rain();
            set(&mut style, v);
            for (from, to) in changes() {
                let course = course(&from, &to, style);
                for t in [0.0, 0.3, 0.5, 0.9, 1.0] {
                    let water = water(&course, true, 0, &from[0], t);
                    for p in words(&from[0]) {
                        assert!(seen(&water, p).iter().all(|v| v.is_finite()), "{style:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn text_that_fades_asks_for_no_water() {
    let (from, to) = changes().swap_remove(0);
    let course = course(&from, &to, MorphStyle::classic());
    assert!(course.water(true, 0, from[0].frame, 0.5).is_none());
}

#[test]
fn a_file_that_is_no_font_is_refused() {
    assert!(!add_text_outlines(&b"not a font"[..]));
    assert!(!add_text_outlines(Vec::new()));
}

/// gpui's headless windows, for what is laid out and drawn.
#[cfg(feature = "test-support")]
mod windows {
    use super::*;

    const LONG: &str = "Water keeps to its edge, and what lies behind it bends.\n\
                        A second paragraph, long enough to wrap onto more than one line.";

    struct Page {
        second: bool,
        style: MorphStyle,
        words: [&'static str; 2],
        names: [&'static str; 2],
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (words, names) = (self.words, self.names);
            let view = ViewTransition::new("page", self.second)
                .morph([names[0]], [names[1]])
                .morph_style(self.style)
                .progress(false, if self.second { 0.5 } else { 0.0 })
                .view(move |second, _, _| {
                    let i = usize::from(second);
                    div()
                        .p(px(12.0))
                        .rounded(px(10.0))
                        .bg(gpui_kit::white())
                        .text_color(gpui_kit::black())
                        .morph_box()
                        .child(LiquidText::new(words[i]))
                        .morph_part(names[i])
                });
            div().w(px(240.0)).child(view)
        }
    }

    /// Draw a page at rest and half way, and count its letters.
    fn drawn(page: Page, cx: &mut TestAppContext) -> [text::Drawn; 2] {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            cx.set_reduce_motion(false);
        });
        let (page, cx) = cx.add_window_view(|_, _| page);
        cx.run_until_parked();
        let rest = text::DRAWN.take();
        page.update(cx, |page, cx| {
            page.second = true;
            cx.notify();
        });
        cx.run_until_parked();
        text::DRAWN.take();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        [rest, text::DRAWN.take()]
    }

    fn page(style: MorphStyle) -> Page {
        Page {
            second: false,
            style,
            words: [LONG, "Other words."],
            names: ["a", "b"],
        }
    }

    #[gpui_kit::test]
    fn the_transition_draws_text_only_on_its_way(cx: &mut TestAppContext) {
        let [rest, way] = drawn(page(MorphStyle::rain()), cx);
        assert_eq!(rest.blocks, 0, "at rest it is gpui's own");
        assert_eq!(way.blocks, 2);
    }

    #[gpui_kit::test]
    fn text_fades_as_before_in_the_classic_style(cx: &mut TestAppContext) {
        let [_, way] = drawn(page(MorphStyle::classic()), cx);
        assert_eq!(way.blocks, 0);
    }

    #[gpui_kit::test]
    fn the_same_words_in_the_same_part_are_drawn_once(cx: &mut TestAppContext) {
        let same = Page {
            words: [LONG, LONG],
            names: ["a", "a"],
            ..page(MorphStyle::rain())
        };
        let [_, way] = drawn(same, cx);
        assert_eq!(way.blocks, 1);
    }

    #[gpui_kit::test]
    fn other_words_in_the_same_part_turn_into_each_other(cx: &mut TestAppContext) {
        let other = Page {
            names: ["a", "a"],
            ..page(MorphStyle::rain())
        };
        let [_, way] = drawn(other, cx);
        assert_eq!(way.blocks, 2);
    }
}

#[test]
#[ignore = "timing only: cargo test --release text_timing -- --ignored --nocapture"]
fn text_timing() {
    let (from, to) = changes().swap_remove(0);
    for (name, style) in [("rain", MorphStyle::rain()), ("syrup", MorphStyle::syrup())] {
        let style = MorphStyle {
            text: MorphText::Lens,
            ..style
        };
        let course = course(&from, &to, style);
        let (mut worst, mut total) = (0.0f64, 0.0);
        for frame in 0..30 {
            let t = (frame as f32 + 0.5) / 30.0;
            let start = std::time::Instant::now();
            for _ in 0..20 {
                let water = water(&course, true, 0, &from[0], t);
                std::hint::black_box(water.over(from[0].frame));
            }
            let ms = start.elapsed().as_secs_f64() * 1e3 / 20.0;
            worst = worst.max(ms);
            total += ms / 30.0;
        }
        eprintln!("{name}: the field takes {total:.3} ms a frame, {worst:.3} ms at worst");
    }
}
