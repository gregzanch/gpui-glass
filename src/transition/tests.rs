//! View transitions in a headless window with a clock the tests move: what
//! is drawn, where the parts are, who hears a press, and that every
//! control of the crate can take part.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

use super::plan::Rest;
use super::shell::{scope, Scope, View};
use super::*;
use crate::controls::{checkbox_row, progress_row};
use crate::theme::pal;
use crate::widgets::{self, SliderRow, SliderSpec};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tab {
    Edit,
    Share,
    Third,
}

/// What a frame drew and what was pressed.
#[derive(Default)]
struct Log {
    drawn: Vec<Tab>,
    pressed: Vec<&'static str>,
}

struct Bench {
    tab: Tab,
    seconds: f32,
    style: Option<MorphStyle>,
    held: Option<(Tab, f32)>,
    heard: Rc<RefCell<Vec<MorphFrame>>>,
    log: Rc<RefCell<Log>>,
}

const W: f32 = 300.0;

/// A box of the test's own that is named, pressed and measured.
fn block(name: &'static str, h: f32, log: &Rc<RefCell<Log>>) -> Stateful<Div> {
    let log = log.clone();
    div()
        .id(name)
        .debug_selector(move || name.into())
        .h(px(h))
        .on_click(move |_, _, _| log.borrow_mut().pressed.push(name))
}

fn view(tab: Tab, log: &Rc<RefCell<Log>>, cx: &App) -> Div {
    log.borrow_mut().drawn.push(tab);
    let chip = |name: &'static str| {
        let log = log.clone();
        widgets::chip_button(
            name,
            name,
            move |_, _| log.borrow_mut().pressed.push(name),
            cx,
        )
        .debug_selector(move || name.into())
        .morph_part(name)
    };
    let page = div().flex().flex_col().gap(px(10.0));
    match tab {
        // 24 and 40 and 20 tall, 10 apart
        Tab::Edit => page
            .child(
                div()
                    .h(px(24.0))
                    .flex()
                    .gap(px(8.0))
                    .children(["copy", "paste", "clear"].map(chip)),
            )
            .child(block("title", 40.0, log).morph_part("title"))
            .child(block("only-edit", 20.0, log)),
        Tab::Share => page
            .child(block("title", 40.0, log).morph_part("title"))
            .child(block("only-share", 60.0, log))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(chip("send").into_any_element()),
            ),
        Tab::Third => page.child(block("third", 30.0, log)),
    }
}

impl Render for Bench {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.log.borrow_mut().drawn.clear();
        let log = self.log.clone();
        let after = block("after", 10.0, &log);
        let heard = self.heard.clone();
        let mut transition = ViewTransition::new("bench", self.tab)
            .morph(["copy", "paste", "clear"], ["send"])
            .on_frame(move |frame, _, _| heard.borrow_mut().push(frame));
        if let Some(style) = self.style {
            transition = transition.morph_style(style);
        }
        if let Some((from, t)) = self.held {
            transition = transition.progress(from, t);
        }
        let transition = transition
            .seconds(self.seconds)
            .view(move |tab, _, cx| view(tab, &log, cx));
        div()
            .size_full()
            // clear of the pointer, which starts in the corner
            .pl(px(10.0))
            .child(div().w(px(W)).child(transition).child(after))
    }
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx);
        cx.set_reduce_motion(false);
    });
}

fn bench(cx: &mut TestAppContext) -> (Entity<Bench>, &mut VisualTestContext) {
    start(cx);
    let (bench, cx) = cx.add_window_view(|_, _| Bench {
        tab: Tab::Edit,
        seconds: 1.0,
        style: None,
        held: None,
        heard: Rc::default(),
        log: Rc::default(),
    });
    cx.run_until_parked();
    (bench, cx)
}

/// Let `seconds` pass and draw a frame.
fn wait(seconds: f32, cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Choose a tab, and draw the frame that measures it and the one that sets
/// it off.
fn choose(bench: &Entity<Bench>, tab: Tab, cx: &mut VisualTestContext) {
    bench.update(cx, |bench, cx| {
        bench.tab = tab;
        cx.notify();
    });
    cx.run_until_parked();
    // however long this one took, it would count as a short step
    wait(0.001, cx);
}

fn drawn(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> Vec<Tab> {
    bench.read_with(cx, |bench, _| bench.log.borrow().drawn.clone())
}

fn pressed(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    bench.read_with(cx, |bench, _| {
        std::mem::take(&mut bench.log.borrow_mut().pressed)
    })
}

fn top(name: &'static str, cx: &mut VisualTestContext) -> f32 {
    let bounds = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} is drawn"));
    f32::from(bounds.origin.y)
}

fn click(name: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(name).expect("it is drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
}

#[gpui_kit::test]
fn both_views_are_drawn_only_while_the_change_runs(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit]);
    choose(&bench, Tab::Share, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit, Tab::Share]);
    wait(0.5, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit, Tab::Share]);
    wait(0.6, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share]);
    assert!(
        cx.debug_bounds("only-edit").is_none(),
        "the old view is gone"
    );
}

#[gpui_kit::test]
fn a_part_goes_from_its_old_place_to_its_new_one(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    assert_eq!(top("title", cx), 34.0);
    choose(&bench, Tab::Share, cx);
    assert!(
        (top("title", cx) - 34.0).abs() < 1.0,
        "it sets off from there"
    );
    wait(0.5, cx);
    // half way in time is half way there
    let (mid, send) = (top("title", cx), top("send", cx));
    assert!((mid - 17.0).abs() < 2.0, "{mid}");
    assert!(
        send > 10.0 && send < 110.0,
        "the new button is on its way: {send}"
    );
    wait(0.6, cx);
    assert_eq!((top("title", cx), top("send", cx)), (0.0, 120.0));
}

#[gpui_kit::test]
fn the_height_eases_between_the_two(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    assert_eq!(top("after", cx), 104.0);
    choose(&bench, Tab::Share, cx);
    assert!((top("after", cx) - 104.0).abs() < 1.0);
    wait(0.5, cx);
    let mid = top("after", cx);
    wait(0.6, cx);
    let end = top("after", cx);
    assert!(end > 140.0, "the next view is taller: {end}");
    assert!((mid - (104.0 + end) * 0.5).abs() < 3.0, "{mid}");
}

#[gpui_kit::test]
fn naming_a_part_moves_nothing(cx: &mut TestAppContext) {
    struct Two;
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = |named: bool| {
                let cell = |name: &'static str| {
                    let cell = div()
                        .flex_1()
                        .h(px(20.0))
                        .debug_selector(move || name.into());
                    if named {
                        cell.morph_part(name).into_any_element()
                    } else {
                        cell.into_any_element()
                    }
                };
                let names = if named { ["a", "b"] } else { ["c", "d"] };
                div()
                    .flex()
                    .w(px(200.0))
                    .gap(px(10.0))
                    .children(names.map(cell))
            };
            div().child(row(true)).child(row(false))
        }
    }
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Two);
    cx.run_until_parked();
    for (named, plain) in [("a", "c"), ("b", "d")] {
        let (x, y) = (
            cx.debug_bounds(named).unwrap(),
            cx.debug_bounds(plain).unwrap(),
        );
        assert_eq!((x.origin.x, x.size), (y.origin.x, y.size));
    }
}

#[gpui_kit::test]
fn only_the_next_view_takes_presses(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    click("only-edit", cx);
    assert_eq!(pressed(&bench, cx), ["only-edit"]);
    choose(&bench, Tab::Third, cx);
    // the old block is still there to see, below the new one
    click("only-edit", cx);
    assert!(pressed(&bench, cx).is_empty());
    click("third", cx);
    assert_eq!(pressed(&bench, cx), ["third"]);
}

#[gpui_kit::test]
fn a_change_of_mind_turns_round_where_it_is(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    choose(&bench, Tab::Share, cx);
    wait(0.4, cx);
    let before = top("title", cx);
    assert!(before < 30.0 && before > 10.0, "{before}");
    bench.update(cx, |bench, cx| {
        bench.tab = Tab::Edit;
        cx.notify();
    });
    cx.run_until_parked();
    assert!((top("title", cx) - before).abs() < 0.6, "no jump");
    // and it takes as long back as it took there
    wait(0.35, cx);
    assert_eq!(drawn(&bench, cx).len(), 2);
    wait(0.1, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit]);
    assert_eq!(top("title", cx), 34.0);
}

#[gpui_kit::test]
fn a_third_view_finishes_the_change_under_way(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    choose(&bench, Tab::Share, cx);
    wait(0.4, cx);
    choose(&bench, Tab::Third, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share, Tab::Third]);
    wait(1.1, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Third]);
}

#[gpui_kit::test]
fn less_motion_and_no_time_land_at_once(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    choose(&bench, Tab::Share, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share]);
    assert_eq!(top("title", cx), 0.0);
    // asked for in the middle of a change, it ends it
    cx.update(|_, cx| cx.set_reduce_motion(false));
    choose(&bench, Tab::Edit, cx);
    wait(0.3, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    wait(0.0, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit]);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    for seconds in [0.0, -1.0, f32::NAN] {
        bench.update(cx, |bench, _| bench.seconds = seconds);
        choose(&bench, Tab::Share, cx);
        assert_eq!(drawn(&bench, cx), [Tab::Share], "{seconds}");
        choose(&bench, Tab::Edit, cx);
    }
}

#[gpui_kit::test]
fn a_slow_first_frame_does_not_skip_the_start(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    bench.update(cx, |bench, cx| {
        bench.tab = Tab::Share;
        cx.notify();
    });
    cx.run_until_parked();
    // the first frame took half the change's time to draw
    wait(0.5, cx);
    assert!(top("title", cx) > 33.0, "{}", top("title", cx));
}

#[gpui_kit::test]
fn a_change_can_be_held_and_let_go(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    let hold = |held, tab, cx: &mut VisualTestContext| {
        bench.update(cx, |bench, cx| {
            (bench.held, bench.tab) = (held, tab);
            cx.notify();
        });
        cx.run_until_parked();
        wait(0.0, cx);
    };
    hold(Some((Tab::Edit, 0.5)), Tab::Share, cx);
    let mid = top("title", cx);
    assert!((mid - 17.0).abs() < 1.0, "{mid}");
    // time does not move it, and it is not worked out again
    wait(5.0, cx);
    assert_eq!(top("title", cx), mid);
    let last = bench.read_with(cx, |b, _| *b.heard.borrow().last().unwrap());
    assert_eq!((last.progress, last.took), (0.5, Duration::ZERO));
    // the ends are the views at rest
    hold(Some((Tab::Edit, 0.0)), Tab::Share, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Edit]);
    hold(Some((Tab::Edit, 1.0)), Tab::Share, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share]);
    // let go, it runs on from there
    hold(Some((Tab::Edit, 0.6)), Tab::Share, cx);
    hold(None, Tab::Share, cx);
    assert_eq!(drawn(&bench, cx).len(), 2);
    wait(0.45, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share]);
    // or back, if the key says so
    hold(Some((Tab::Share, 0.3)), Tab::Edit, cx);
    hold(None, Tab::Share, cx);
    assert_eq!(drawn(&bench, cx).len(), 2);
    wait(0.35, cx);
    assert_eq!(drawn(&bench, cx), [Tab::Share]);
}

#[gpui_kit::test]
fn a_third_view_sets_off_from_what_is_on_screen(cx: &mut TestAppContext) {
    for style in [MorphStyle::classic(), MorphStyle::rain()] {
        let (bench, cx) = bench(cx);
        bench.update(cx, |bench, _| bench.style = Some(style));
        choose(&bench, Tab::Share, cx);
        wait(0.3, cx);
        // the title of the view that arrives is on its way up
        let before = top("title", cx);
        assert!(before > 2.0, "{before}");
        bench.update(cx, |bench, cx| {
            bench.tab = Tab::Third;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(drawn(&bench, cx), [Tab::Share, Tab::Third]);
        assert!((top("title", cx) - before).abs() < 1.0, "no jump");
        wait(0.001, cx);
        wait(1.1, cx);
        assert_eq!(drawn(&bench, cx), [Tab::Third]);
    }
}

#[gpui_kit::test]
fn raindrops_turn_round_without_a_jump(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    bench.update(cx, |bench, _| bench.style = Some(MorphStyle::rain()));
    for at in [0.2, 0.43, 0.5, 0.7] {
        choose(&bench, Tab::Share, cx);
        wait(at, cx);
        let before = (top("send", cx), top("title", cx), top("copy", cx));
        bench.update(cx, |bench, cx| {
            bench.tab = Tab::Edit;
            cx.notify();
        });
        cx.run_until_parked();
        let after = (top("send", cx), top("title", cx), top("copy", cx));
        assert!(
            (before.0 - after.0).abs() < 1.0
                && (before.1 - after.1).abs() < 1.0
                && (before.2 - after.2).abs() < 1.0,
            "{before:?} {after:?} at {at}"
        );
        wait(1.1, cx);
        assert_eq!(drawn(&bench, cx), [Tab::Edit]);
    }
}

#[gpui_kit::test]
fn a_box_of_the_apps_own_is_taken_over(cx: &mut TestAppContext) {
    struct Card {
        second: bool,
    }
    const FILL: Rgba = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    impl Render for Card {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let view = ViewTransition::new("card", self.second)
                .seconds(1.0)
                .morph_style(MorphStyle {
                    seconds: 1.0,
                    shine: 0.0,
                    ..MorphStyle::rain()
                })
                .morph([("card", 0usize)], [("card", 1usize)])
                .view(|second, _, _| {
                    let h = if second { 90.0 } else { 30.0 };
                    div()
                        .h(px(h))
                        .bg(FILL)
                        .rounded(px(6.0))
                        .morph_box()
                        .child("Card")
                        .morph_part(("card", usize::from(second)))
                });
            div().w(px(W)).child(view)
        }
    }
    start(cx);
    let (card, cx) = cx.add_window_view(|_, _| Card { second: false });
    cx.run_until_parked();
    // gpui paints a round box in pieces, all of them with its bounds
    let count = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let quads = window.painted_quads().into_iter();
            let mut found: Vec<_> = quads
                .filter(|q| q.background.as_solid().map(Rgba::from) == Some(FILL))
                .map(|q| q.bounds)
                .collect();
            found.dedup();
            found.len()
        })
    };
    assert_eq!(count(cx), 1);
    card.update(cx, |card, cx| {
        card.second = true;
        cx.notify();
    });
    cx.run_until_parked();
    wait(0.001, cx);
    // at every moment there is one box, and it is all there
    for _ in 0..12 {
        assert_eq!(count(cx), 1);
        wait(0.1, cx);
    }
    assert_eq!(count(cx), 1);
}

#[gpui_kit::test]
fn droplets_join_near_and_let_go_far(cx: &mut TestAppContext) {
    struct Two {
        gap: f32,
        style: MorphStyle,
    }
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let drop = |x: f32| Droplet {
                bounds: Bounds::new(point(px(x), px(20.0)), size(px(40.0), px(40.0))),
                radius: 20.0,
                fill: Rgba {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            };
            let drops = [drop(20.0), drop(60.0 + self.gap)];
            div()
                .relative()
                .size_full()
                .child(Droplets::new("two", drops).style(self.style))
        }
    }
    start(cx);
    let style = MorphStyle {
        shine: 0.0,
        wobble: 0.0,
        ..MorphStyle::rain()
    };
    let gap = style.release + 10.0;
    let (two, cx) = cx.add_window_view(|_, _| Two { gap, style });
    cx.run_until_parked();
    // each on its own is a box; run together they are one path
    let mut apart = |gap: f32| {
        two.update(cx, |two, cx| {
            two.gap = gap;
            cx.notify();
        });
        cx.run_until_parked();
        wait(1.0, cx);
        wait(1.0, cx);
        cx.update(|window, _| !window.painted_quads().is_empty())
    };
    let between = (style.join + style.release) * 0.5;
    assert!(apart(style.release + 10.0));
    assert!(apart(between), "not near enough to join");
    assert!(!apart(style.join - 1.0));
    assert!(!apart(between), "it holds on");
    assert!(apart(style.release + 5.0));
    assert!(apart(between), "and has let go");
}

/// The boxes painted in the last frame with `color`, by left edge.
fn boxes(color: Rgba, cx: &mut VisualTestContext) -> Vec<f32> {
    let quads = cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads().into_iter();
        quads
            .filter(|q| q.background.as_solid().map(Rgba::from) == Some(color))
            .map(|q| (q.bounds.origin.x.as_f32() / scale).round())
            .collect::<Vec<_>>()
    });
    let mut left = quads;
    left.sort_by(f32::total_cmp);
    left.dedup();
    left
}

#[gpui_kit::test]
fn the_transition_takes_over_the_boxes_and_gives_them_back(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    let chip = cx.update(|_, cx| pal(cx).chip);
    let at_rest = boxes(chip, cx);
    assert_eq!(at_rest.len(), 3, "three chips: {at_rest:?}");
    choose(&bench, Tab::Share, cx);
    wait(0.5, cx);
    // run together they are one path, and none of the controls draws a box
    assert!(boxes(chip, cx).is_empty());
    choose(&bench, Tab::Edit, cx);
    wait(1.1, cx);
    assert_eq!(boxes(chip, cx), at_rest);
}

/// Every control of the crate that has a shape, under the name of its part.
fn controls(cx: &App) -> Vec<(&'static str, usize, AnyElement)> {
    let spec = || SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}"));
    let names = || ["One", "Two"].map(String::from);
    // name, the shapes it is made of, and the control
    vec![
        (
            "chip",
            1,
            widgets::chip_button("chip", "Chip", |_, _| {}, cx).into_any_element(),
        ),
        (
            "primary",
            1,
            widgets::primary_button("primary", "Go", |_, _| {}, cx).into_any_element(),
        ),
        (
            "split-button",
            1,
            widgets::SplitButton::new("split-button", "Save", |_, _| {})
                .item("Save as", |_, _| {})
                .into_any_element(),
        ),
        (
            "icon",
            1,
            widgets::icon_button(
                "icon",
                crate::icons::Glyph::Pin,
                34.0,
                widgets::ButtonLook::Chip,
                |_, _| {},
                cx,
            )
            .into_any_element(),
        ),
        (
            "tool",
            1,
            crate::toolbar::ToolButton::new("tool", crate::icons::Glyph::Move)
                .selected(true)
                .into_any_element(),
        ),
        (
            "slider",
            4,
            SliderRow::new("slider", "Gain", 0.4, spec()).into_any_element(),
        ),
        (
            "range",
            4,
            widgets::RangeSlider::new("range", "Band", [0.2, 0.7], spec()).into_any_element(),
        ),
        (
            "number",
            1,
            widgets::NumberField::new("number", "x", 1.0, |v| format!("{v:.1}")).into_any_element(),
        ),
        (
            "switch",
            2,
            widgets::switch_row("switch", "Mute", true, |_, _, _| {}, cx).into_any_element(),
        ),
        (
            "checkbox",
            1,
            checkbox_row("checkbox", "Loop", true, |_, _, _| {}, cx).into_any_element(),
        ),
        (
            "segmented",
            2,
            widgets::Segmented::new("segmented", 1, &[(1, "One"), (2, "Two")]).into_any_element(),
        ),
        (
            "dropdown",
            1,
            widgets::choice_row("dropdown", "Kind", 0, &names(), |_, _, _| {}, cx)
                .into_any_element(),
        ),
        (
            "multi",
            1,
            widgets::MultiSelect::new("multi", "Tags", ["a", "b"], &[], |_, _, _| {})
                .into_any_element(),
        ),
        (
            "text",
            1,
            widgets::text_row("text", "Name", "Take", |_, _, _| {}).into_any_element(),
        ),
        (
            "area",
            1,
            widgets::text_area_row("area", "Note", "Take", 2, |_, _, _| {}).into_any_element(),
        ),
        (
            "swatch",
            1,
            widgets::color_swatch("swatch", [200, 80, 40], |_, _, _| {}).into_any_element(),
        ),
        (
            "progress",
            2,
            progress_row("progress", "Export", 0.4).into_any_element(),
        ),
        (
            "tile",
            1,
            widgets::MetricTile::new("Peak", "-3 dB").into_any_element(),
        ),
        ("rule", 1, widgets::hairline(cx).into_any_element()),
        // an element of the app's own that says its shape, and one that does not
        (
            "own",
            1,
            div().h(px(20.0)).morph_shape(MorphShape {
                fill: pal(cx).chip,
                edge: pal(cx).hairline,
                radius: 6.0,
            }),
        ),
        ("words", 0, div().child("Words").into_any_element()),
    ]
}

struct Everything {
    turned: bool,
}

impl Render for Everything {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // each control turns into its neighbor in the list
        let mut transition = ViewTransition::new("all", self.turned).seconds(1.0);
        for i in 0..32usize {
            transition = transition.morph([("a", i)], [("b", i + 1)]);
        }
        div().w(px(W)).child(transition.view(|turned, _, cx| {
            let side = if turned { "b" } else { "a" };
            div().flex().flex_col().gap(px(4.0)).children(
                controls(cx)
                    .into_iter()
                    .enumerate()
                    .map(|(i, (_, _, control))| control.morph_part((side, i))),
            )
        }))
    }
}

#[gpui_kit::test]
fn every_control_can_become_another(cx: &mut TestAppContext) {
    start(cx);
    let (all, cx) = cx.add_window_view(|_, _| Everything { turned: false });
    cx.run_until_parked();
    for turned in [true, false] {
        all.update(cx, |all, cx| {
            all.turned = turned;
            cx.notify();
        });
        cx.run_until_parked();
        for _ in 0..12 {
            wait(0.1, cx);
        }
    }
}

/// A view measured on its own: what each part said of its shape.
fn measured(cx: &mut TestAppContext, corners: crate::corners::CornerStyle) -> Vec<Rest> {
    struct Probed {
        view: Rc<View>,
    }
    impl Render for Probed {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.view.found.borrow_mut().clear();
            let view = self.view.clone();
            let page = scope(Scope::View(view.clone()), || {
                div()
                    .w(px(W))
                    .flex()
                    .flex_col()
                    .children(controls(cx).into_iter().map(|(n, _, c)| c.morph_part(n)))
            });
            let ends = [&view; 2].map(Rc::clone);
            Stage {
                pages: vec![page.into_any_element()],
                views: ends,
                shapes: Rc::default(),
                outlines: false,
                bleed: BLEED,
                alphas: [1.0; 2],
                turned: false,
                words: [1.0; 2],
                measured: None,
            }
        }
    }
    start(cx);
    cx.update(|cx| crate::theme::update(cx, |theme| theme.corners = corners));
    let view = Rc::new(View::new(Vec::new()));
    let kept = view.clone();
    let (_, cx) = cx.add_window_view(|_, _| Probed { view });
    cx.run_until_parked();
    kept.found.take()
}

#[gpui_kit::test]
fn every_control_says_what_it_is_made_of(cx: &mut TestAppContext) {
    check_shapes(cx, crate::corners::CornerStyle::ROUND);
}

#[gpui_kit::test]
fn squircle_controls_keep_their_fills_during_a_transition(cx: &mut TestAppContext) {
    check_shapes(cx, crate::corners::CornerStyle::SQUIRCLE);
}

fn check_shapes(cx: &mut TestAppContext, corners: crate::corners::CornerStyle) {
    let found = measured(cx, corners);
    let expected: Vec<(&str, usize)> =
        cx.update(|cx| controls(cx).into_iter().map(|(n, s, _)| (n, s)).collect());
    assert_eq!(found.len(), expected.len());
    for (rest, (name, shapes)) in found.iter().zip(expected) {
        assert_eq!(rest.id, name.into());
        assert_eq!(rest.looks.len(), shapes, "{name}: {:?}", rest.looks);
        for look in &rest.looks {
            // a halo may reach past its row, everything else is inside
            let room = rest.frame.grown(8.0);
            assert!(
                look.rect.w > 0.0
                    && look.rect.h > 0.0
                    && look.rect.x >= room.x
                    && look.rect.right() <= room.right()
                    && look.rect.y >= room.y
                    && look.rect.bottom() <= room.bottom(),
                "{name}: {look:?} in {:?}",
                rest.frame
            );
            assert!(look.fill.a > 0.0, "{name} has a color");
        }
    }
}

#[test]
fn a_list_of_morphs_is_the_same_said_either_way() {
    let morphs = Morphs::new()
        .morph(["a"], ["b", "c"])
        .seconds(0.3)
        .stretch(40.0);
    let said = ViewTransition::new("t", 0)
        .morph(["a"], ["b", "c"])
        .seconds(0.3)
        .stretch(40.0);
    assert_eq!(said.morphs, morphs);
    assert_eq!(
        ViewTransition::new("t", 0).morphs(morphs.clone()).morphs,
        morphs
    );
    // nonsense falls back, and a stretch stays within reason
    assert_eq!(Morphs::new().stretch(f32::NAN), Morphs::new());
    assert_eq!(Morphs::new().stretch(1e9).style.neck, 200.0);
}
