//! What is asked of raindrops: they start and end on the controls, touch
//! once and part once, never jump, keep their area, and take any number.

use super::fluid::Drop;
use super::plan::{groups, Course, Kind, Look, Outline, Painted, Rest};
use super::style::{MorphAlone, MorphEase, MorphStyle};
use super::*;
use core::prelude::v1::test;

fn part(id: &'static str, x: f32, y: f32, w: f32, h: f32) -> Rest {
    let frame = Rect::new(x, y, w, h);
    Rest {
        id: id.into(),
        frame,
        looks: vec![Look {
            rect: frame,
            ..Look::new(
                Kind::Body,
                8.0,
                Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.5,
                },
            )
        }],
    }
}

fn course(from: &[Rest], to: &[Rest], style: MorphStyle) -> Course {
    let ids = |side: &[Rest]| side.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    let morphs = Morphs::new().morph(ids(from), ids(to)).style(style);
    let found = groups(&morphs.pairs, &morphs.style, from, to);
    assert_eq!(found.len(), 1);
    Course::new(found[0].clone(), from, to)
}

fn sides() -> Vec<(Vec<Rest>, Vec<Rest>)> {
    let chips = |n: usize| -> Vec<Rest> {
        (0..n)
            .map(|i| part(["a", "b", "c"][i], i as f32 * 70.0, 0.0, 60.0, 26.0))
            .collect()
    };
    let wide = vec![part("x", 0.0, 60.0, 210.0, 36.0)];
    let ball = vec![part("x", 80.0, 90.0, 40.0, 40.0)];
    let stack = vec![
        part("x", 0.0, 60.0, 210.0, 30.0),
        part("y", 0.0, 110.0, 210.0, 30.0),
    ];
    vec![
        (chips(2), wide.clone()),
        (chips(3), wide),
        (chips(3), ball.clone()),
        (ball, stack.clone()),
        (chips(3), stack),
        (chips(1), vec![part("x", 100.0, 90.0, 180.0, 120.0)]),
    ]
}

fn styles() -> [MorphStyle; 3] {
    [
        MorphStyle::rain(),
        MorphStyle::syrup(),
        MorphStyle::snappy(),
    ]
    .map(|style| MorphStyle {
        shine: 0.0,
        ..style
    })
}

/// Every way of every pair of sides.
fn each(mut f: impl FnMut(&[Rest], &[Rest], MorphStyle)) {
    for style in styles() {
        for (a, b) in sides() {
            f(&a, &b, style);
            f(&b, &a, style);
        }
    }
}

fn outer(shape: &Painted) -> Vec<fluid::Loop> {
    match &shape.outline {
        Outline::Lines(outer, _) => outer.clone(),
        Outline::Box(d) => fluid::Fluid::new(vec![*d], 0.0).outline(0.0).0,
    }
}

/// The square points `shapes` cover, and the box around them.
fn extent(shapes: &[Painted]) -> (f32, [f32; 4]) {
    let mut area = 0.0;
    let mut hull = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for line in shapes.iter().flat_map(outer) {
        let mut twice = 0.0;
        for (i, p) in line.iter().enumerate() {
            let q = line[(i + 1) % line.len()];
            twice += p[0] * q[1] - q[0] * p[1];
            hull[0] = hull[0].min(p[0]);
            hull[1] = hull[1].min(p[1]);
            hull[2] = hull[2].max(p[0]);
            hull[3] = hull[3].max(p[1]);
        }
        area += twice * 0.5;
    }
    (area.abs(), hull)
}

#[test]
fn drops_start_and_end_on_the_controls() {
    each(|from, to, style| {
        let course = course(from, to, style);
        for (t, rests) in [(0.0, from), (1.0, to)] {
            let shapes = course.paint(t);
            let on_one = |p: &[f32; 2]| {
                rests.iter().any(|r| {
                    let edge = Drop {
                        rect: r.frame,
                        radius: 8.0,
                    };
                    edge.distance(p[0], p[1]).abs() < 0.2
                })
            };
            assert_eq!(shapes.len(), rests.len(), "{style:?}");
            for line in shapes.iter().flat_map(outer) {
                assert!(line.iter().all(on_one), "at {t}: {line:?}");
            }
            for leaving in [true, false] {
                let side = if leaving { from } else { to };
                for i in 0..side.len() {
                    let pose = course.pose(leaving, i, t).unwrap();
                    if leaving == (t == 0.0) {
                        let [x, y] = pose.offset;
                        assert!(x.hypot(y) < 0.01 && pose.alpha == 1.0, "{pose:?}");
                    } else {
                        assert_eq!(pose.alpha, 0.0);
                    }
                }
            }
        }
    });
}

#[test]
fn drops_touch_once_and_part_once() {
    let (chips, ball) = sides().swap_remove(2);
    for style in styles().map(|s| MorphStyle { bead: 0.0, ..s }) {
        let count = |course: &Course| -> Vec<usize> {
            (0..=400)
                .map(|i| course.paint(i as f32 / 400.0).len())
                .collect()
        };
        let merging = count(&course(&chips, &ball, style));
        assert!(merging.windows(2).all(|w| w[1] <= w[0]), "{merging:?}");
        assert_eq!((merging[0], merging[400]), (3, 1));
        let splitting = count(&course(&ball, &chips, style));
        assert!(splitting.windows(2).all(|w| w[1] >= w[0]), "{splitting:?}");
        assert_eq!((splitting[0], splitting[400]), (1, 3));
        // near the times that were asked for
        let met = merging.iter().position(|&n| n == 1).unwrap() as f32 / 400.0;
        assert!((met - style.meet).abs() < style.snap + 0.02, "{met}");
        let parted = splitting.iter().position(|&n| n == 3).unwrap() as f32 / 400.0;
        assert!((parted - style.pinch).abs() < style.snap + 0.02, "{parted}");
    }
}

#[test]
fn nothing_jumps_from_one_frame_to_the_next() {
    each(|from, to, style| {
        let course = course(from, to, style);
        let steps = 1000;
        let whole = extent(&course.paint(0.0))
            .0
            .max(extent(&course.paint(1.0)).0);
        let mut last: Option<(f32, [f32; 4])> = None;
        for i in 0..=steps {
            let (area, hull) = extent(&course.paint(i as f32 / steps as f32));
            if let Some((before, was)) = last {
                let moved = (0..4).map(|k| (hull[k] - was[k]).abs()).fold(0.0, f32::max);
                assert!(moved < 6.0, "{moved} at {i} with {style:?}");
                let grown = (area - before).abs() / whole;
                assert!(
                    grown < 0.05,
                    "{grown} at {i}: {before} to {area}, {style:?}"
                );
            }
            last = Some((area, hull));
        }
    });
}

#[test]
fn a_change_does_not_stop_half_way() {
    // how far the edges of what is drawn move in each hundredth of the time
    let pace = |from: &[Rest], to: &[Rest], style: MorphStyle| -> Vec<f32> {
        let course = course(from, to, style);
        let hulls: Vec<[f32; 4]> = (0..=100)
            .map(|i| extent(&course.paint(i as f32 / 100.0)).1)
            .collect();
        let moved = |w: &[[f32; 4]]| (0..4).map(|k| (w[1][k] - w[0][k]).abs()).sum();
        hulls.windows(2).map(moved).collect()
    };
    // the wobble hides a stop, and is no way out of one
    let even = |style| MorphStyle {
        wobble: 0.0,
        bead: 0.0,
        ..style
    };
    for style in styles().map(even) {
        for (many, one) in sides().into_iter().take(3) {
            for (from, to, event) in [(&many, &one, style.meet), (&one, &many, style.pinch)] {
                let pace = pace(from, to, style);
                let mean = pace.iter().sum::<f32>() / 100.0;
                let at = (event * 100.0) as usize;
                // any three hundredths in a row around the middle
                let least = pace[at - 12..at + 12]
                    .windows(3)
                    .map(|w| w.iter().sum::<f32>() / 3.0)
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    least > mean * 0.35,
                    "{least} of {mean}, {style:?}: {pace:?}"
                );
            }
        }
    }
}

#[test]
fn drops_keep_their_area() {
    // two of 60 by 26 into one that holds as much
    let from = [
        part("a", 0.0, 0.0, 60.0, 26.0),
        part("b", 120.0, 0.0, 60.0, 26.0),
    ];
    let to = [part("x", 38.0, 60.0, 104.0, 30.0)];
    for (from, to) in [(&from[..], &to[..]), (&to[..], &from[..])] {
        let style = MorphStyle {
            bead: 0.0,
            shine: 0.0,
            ..MorphStyle::rain()
        };
        let course = course(from, to, style);
        let (full, _) = extent(&course.paint(0.0));
        for i in 0..=100 {
            let (area, _) = extent(&course.paint(i as f32 / 100.0));
            assert!((area / full - 1.0).abs() < 0.12, "{} at {i}", area / full);
        }
    }
}

#[test]
fn a_neck_opens_faster_than_it_breaks() {
    // the narrowest place between the two, across the line they are on
    let style = MorphStyle {
        shine: 0.0,
        bead: 0.0,
        ..MorphStyle::rain()
    };
    assert!(style.release > style.join);
    let from = [
        part("a", 0.0, 0.0, 40.0, 40.0),
        part("b", 160.0, 0.0, 40.0, 40.0),
    ];
    let to = [part("x", 60.0, 0.0, 80.0, 40.0)];
    let mut wide = Vec::new();
    for (from, to, event) in [
        (&from[..], &to[..], style.meet),
        (&to[..], &from[..], style.pinch),
    ] {
        let course = course(from, to, style);
        let after = if from.len() == 2 { 0.04 } else { -0.04 };
        let shapes = course.paint(event + after);
        assert_eq!(shapes.len(), 1);
        let line = &outer(&shapes[0])[0];
        let middle = |p: &&[f32; 2]| (p[0] - 100.0).abs() < 6.0;
        let ys = line.iter().filter(middle).map(|p| p[1]);
        wide.push(ys.clone().fold(0.0, f32::max) - ys.fold(100.0, f32::min));
    }
    assert!(wide[0] > wide[1] * 0.9 && wide[1] > 1.0, "{wide:?}");
}

#[test]
fn any_number_makes_a_change_that_can_be_drawn() {
    let odd = [f32::NAN, f32::INFINITY, -1e9, 1e9, 0.0, 1.0];
    let (chips, stack) = sides().swap_remove(4);
    let set: [fn(&mut MorphStyle, f32); 19] = [
        |s, v| s.meet = v,
        |s, v| s.pinch = v,
        |s, v| s.settle = v,
        |s, v| s.stagger = v,
        |s, v| s.lag = v,
        |s, v| s.arc = v,
        |s, v| s.join = v,
        |s, v| s.release = v,
        |s, v| s.neck = v,
        |s, v| s.snap = v,
        |s, v| s.roundness = v,
        |s, v| s.volume = v,
        |s, v| s.bead = v,
        |s, v| s.wobble = v,
        |s, v| s.bounces = v,
        |s, v| s.damping = v,
        |s, v| s.fade = v,
        |s, v| s.shine = v,
        // all of them at once
        |s, v| {
            *s = MorphStyle {
                meet: v,
                settle: v,
                stagger: v,
                lag: v,
                neck: v,
                wobble: v,
                snap: v,
                roundness: v,
                ..*s
            }
        },
    ];
    for set in set {
        for v in odd {
            let mut style = MorphStyle::rain();
            set(&mut style, v);
            for (from, to) in [(&chips, &stack), (&stack, &chips)] {
                let course = course(from, to, style);
                for t in [0.0, 0.2, 0.42, 0.46, 0.5, 0.8, 1.0] {
                    let shapes = course.paint(t);
                    assert!(!shapes.is_empty(), "{style:?} at {t}");
                    let (area, hull) = extent(&shapes);
                    assert!(area > 0.0 && hull.iter().all(|v| v.is_finite()));
                    for i in 0..from.len() {
                        let pose = course.pose(true, i, t).unwrap();
                        assert!(pose.offset.iter().all(|v| v.is_finite()), "{style:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_part_with_no_partner_does_as_it_is_told() {
    let old = [part("a", 0.0, 0.0, 60.0, 26.0)];
    let new = [
        part("x", 0.0, 60.0, 60.0, 26.0),
        part("more", 80.0, 60.0, 60.0, 26.0),
    ];
    let found = |alone| {
        let style = MorphStyle {
            alone,
            ..MorphStyle::rain()
        };
        let morphs = Morphs::new().morph(["a"], ["x"]).style(style);
        groups(&morphs.pairs, &morphs.style, &old, &new)
    };
    assert_eq!(found(MorphAlone::Fade).len(), 1, "it fades with its view");
    let bud = found(MorphAlone::Bud);
    assert_eq!((bud.len(), &bud[0].to), (1, &vec![0, 1]), "a splits in two");
    for (alone, rise) in [(MorphAlone::Slide, 16.0), (MorphAlone::Scale, 0.0)] {
        let groups = found(alone);
        assert_eq!(groups.len(), 2);
        let course = Course::new(groups[1].clone(), &old, &new);
        let pose = course.pose(false, 1, 0.0).unwrap();
        assert_eq!((pose.offset, pose.alpha), ([0.0, rise], 0.0));
        let end = course.pose(false, 1, 1.0).unwrap();
        assert_eq!((end.offset, end.alpha), ([0.0, 0.0], 1.0));
        assert_eq!(course.pose(true, 0, 0.5), None);
        let shape = course.paint(1.0);
        assert!(matches!(&shape[0].outline, Outline::Box(d) if d.rect == new[1].frame));
    }
}

#[test]
fn a_part_in_both_views_is_not_alone_as_well() {
    let old = [
        part("a", 0.0, 0.0, 40.0, 40.0),
        part("b", 60.0, 0.0, 40.0, 40.0),
    ];
    let new = [
        part("b", 0.0, 60.0, 40.0, 40.0),
        part("a", 60.0, 60.0, 40.0, 40.0),
    ];
    for alone in [
        MorphAlone::Fade,
        MorphAlone::Slide,
        MorphAlone::Scale,
        MorphAlone::Bud,
    ] {
        let style = MorphStyle {
            alone,
            ..MorphStyle::rain()
        };
        let found = groups(&[], &style, &old, &new);
        assert_eq!(found.len(), 2, "{alone:?}: {found:?}");
        assert!(found.iter().all(|g| g.same));
    }
}

#[test]
fn a_pair_can_have_a_style_of_its_own() {
    let own = MorphStyle::syrup();
    let morphs = Morphs::new()
        .morph_with(["a"], ["x"], own)
        .morph(["b"], ["y"])
        .style(MorphStyle::snappy());
    let old = [
        part("a", 0.0, 0.0, 9.0, 9.0),
        part("b", 20.0, 0.0, 9.0, 9.0),
    ];
    let new = [
        part("x", 0.0, 0.0, 9.0, 9.0),
        part("y", 20.0, 0.0, 9.0, 9.0),
    ];
    let found = groups(&morphs.pairs, &morphs.style, &old, &new);
    assert_eq!(found[0].style, own);
    assert_eq!(found[1].style, MorphStyle::snappy());
}

#[test]
fn a_change_caught_on_its_way_is_where_it_was_drawn() {
    let (chips, wide) = sides().swap_remove(1);
    let style = MorphStyle {
        shine: 0.0,
        ..MorphStyle::rain()
    };
    let course = course(&chips, &wide, style);
    // before they touch, the button that arrives is three drops
    let (frame, looks) = course.now(false, 0, 0.3).unwrap();
    let drawn = course.paint(0.3);
    assert_eq!((looks.len(), drawn.len()), (3, 3));
    for (look, shape) in looks.iter().zip(&drawn) {
        assert!(matches!(&shape.outline, Outline::Box(d) if d.rect == look.rect));
        assert!((look.fill.a - shape.fill.a).abs() < 0.01);
    }
    assert!(frame.w > 100.0);
    assert!(course.now(false, 7, 0.3).is_none());
}

#[test]
fn an_ease_starts_and_stops_where_it_should() {
    for ease in [MorphEase::Linear, MorphEase::Gentle, MorphEase::Quick] {
        assert_eq!((ease.at(-1.0), ease.at(0.0)), (0.0, 0.0));
        assert_eq!((ease.at(1.0), ease.at(2.0)), (1.0, 1.0));
        assert!((1..100).all(|i| ease.at(i as f32 / 100.0) >= ease.at((i - 1) as f32 / 100.0)));
    }
}
