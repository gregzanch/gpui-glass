//! Pointer and keyboard behavior of the number widgets, driven with
//! simulated events in a headless window: double click resets a slider,
//! dragging a readout or chip scrubs it, a click types, and a press
//! outside an open box commits it.

use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

use super::widgets::{NumberField, SliderEdit, SliderRow, SliderSpec};

/// Width of the slider row; its readout ends at the right edge.
const ROW_W: f32 = 300.0;
/// Top of the number chip.
const CHIP_TOP: f32 = 100.0;
const CHIP_W: f32 = 200.0;

/// Slider default, in its own units.
const SLIDER_DEFAULT: f64 = 50.0;

/// One slider (0..300, one unit per point of scrub) and one free chip.
struct Bench {
    slider: f64,
    chip: f64,
    edits: Vec<SliderEdit>,
    /// Each finished change of the slider, with how many `edits` there were.
    ends: Vec<(f64, usize)>,
}

impl Render for Bench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (to_slider, to_end, to_chip) = (cx.entity(), cx.entity(), cx.entity());
        div()
            .size_full()
            .relative()
            .child(
                div().absolute().top_0().left_0().w(px(ROW_W)).child(
                    SliderRow::new(
                        "bench-slider",
                        "Level",
                        self.slider,
                        SliderSpec::new(0.0, 300.0, |v| format!("{v:.0}"))
                            .with_default(SLIDER_DEFAULT),
                    )
                    .on_change(move |e, _, cx| {
                        to_slider.update(cx, |b, cx| {
                            b.slider = e.value;
                            b.edits.push(e);
                            cx.notify();
                        })
                    })
                    .on_change_end(move |e, _, cx| {
                        to_end.update(cx, |b, _| b.ends.push((e.value, b.edits.len())))
                    }),
                ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(CHIP_TOP))
                    .left_0()
                    .w(px(CHIP_W))
                    .child(
                        NumberField::new("bench-chip", "x", self.chip, |v| format!("{v:.1}"))
                            .step(0.5)
                            .on_change(move |e, _, cx| {
                                to_chip.update(cx, |b, cx| {
                                    b.chip = e.value;
                                    cx.notify();
                                })
                            }),
                    ),
            )
    }
}

fn bench(cx: &mut TestAppContext) -> (Entity<Bench>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx);
    });
    let (bench, vcx) = cx.add_window_view(|_, _| Bench {
        slider: 100.0,
        chip: 10.0,
        edits: Vec::new(),
        ends: Vec::new(),
    });
    vcx.run_until_parked();
    (bench, vcx)
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// The rail's center line and the readout's middle.
fn rail(x: f32) -> Point<Pixels> {
    at(x, 30.0)
}
fn readout() -> Point<Pixels> {
    at(ROW_W - 6.0, 9.0)
}
fn chip() -> Point<Pixels> {
    at(CHIP_W / 2.0, CHIP_TOP + 13.0)
}

fn press(cx: &mut VisualTestContext, p: Point<Pixels>, clicks: usize) {
    cx.simulate_mouse_move(p, None, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: p,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: clicks,
        first_mouse: false,
    });
}

fn release(cx: &mut VisualTestContext, p: Point<Pixels>) {
    cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
}

/// Press at `from`, drag to `from + dx` in one move holding `modifiers`,
/// and let go.
fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, dx: f32, modifiers: Modifiers) {
    press(cx, from, 1);
    let to = point(from.x + px(dx), from.y);
    cx.simulate_mouse_move(to, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
}

fn value<T>(bench: &Entity<Bench>, cx: &mut VisualTestContext, f: impl FnOnce(&Bench) -> T) -> T {
    bench.read_with(cx, |b, _| f(b))
}

#[gpui_kit::test]
fn double_clicking_the_rail_restores_the_default(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    press(cx, rail(250.0), 1);
    release(cx, rail(250.0));
    let jumped = value(&bench, cx, |b| b.slider);
    assert!(jumped > 200.0, "a press jumps to the pointer: {jumped}");

    press(cx, rail(250.0), 2);
    release(cx, rail(250.0));
    assert_eq!(value(&bench, cx, |b| b.slider), SLIDER_DEFAULT);
    // and a move afterwards does not drag it away again
    cx.simulate_mouse_move(rail(10.0), None, Modifiers::none());
    assert_eq!(value(&bench, cx, |b| b.slider), SLIDER_DEFAULT);
}

#[gpui_kit::test]
fn dragging_a_readout_scrubs_with_fine_and_coarse_paces(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // 300 units over 300 points: one unit per point
    drag(cx, readout(), 30.0, Modifiers::none());
    assert_eq!(value(&bench, cx, |b| b.slider), 130.0);

    drag(cx, readout(), -40.0, Modifiers::shift());
    let fine = value(&bench, cx, |b| b.slider);
    assert!((fine - 126.0).abs() < 1e-9, "shift is a tenth: {fine}");

    drag(cx, readout(), 10.0, Modifiers::command());
    let coarse = value(&bench, cx, |b| b.slider);
    assert!((coarse - 226.0).abs() < 1e-9, "cmd is ten times: {coarse}");

    // past the end it stops at the bound
    drag(cx, readout(), 200.0, Modifiers::none());
    assert_eq!(value(&bench, cx, |b| b.slider), 300.0);
    // a scrub never opened the text box
    assert!(value(&bench, cx, |b| b
        .edits
        .iter()
        .all(|e| e.expression.is_none())));
}

/// The finished changes since the last call.
fn ends(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> Vec<(f64, usize)> {
    bench.update(cx, |b, _| {
        b.edits.clear();
        std::mem::take(&mut b.ends)
    })
}

#[gpui_kit::test]
fn a_drag_ends_once_with_its_last_value(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    for from in [rail(100.0), readout()] {
        press(cx, from, 1);
        for step in 1..=5 {
            let to = point(from.x - px(8.0 * step as f32), from.y);
            cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        }
        assert_eq!(value(&bench, cx, |b| b.ends.len()), 0, "still held");
        // let go outside the window
        release(cx, at(-40.0, -40.0));
        let (last, moves) = value(&bench, cx, |b| (b.slider, b.edits.len()));
        assert!(moves >= 5);
        assert_eq!(ends(&bench, cx), [(last, moves)], "after the last change");
        // and nothing more comes of moving on
        cx.simulate_mouse_move(at(20.0, 30.0), None, Modifiers::none());
        assert_eq!(ends(&bench, cx), []);
    }
}

#[gpui_kit::test]
fn a_release_that_was_not_seen_ends_the_drag_too(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    for from in [rail(200.0), readout()] {
        press(cx, from, 1);
        let to = point(from.x - px(30.0), from.y);
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, None, Modifiers::none());
        assert_eq!(ends(&bench, cx).len(), 1);
        release(cx, to);
        assert_eq!(ends(&bench, cx), []);
    }
}

#[gpui_kit::test]
fn a_change_without_a_drag_ends_at_once(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // a click on the rail
    press(cx, rail(250.0), 1);
    assert_eq!(value(&bench, cx, |b| b.ends.len()), 0);
    release(cx, rail(250.0));
    let clicked = value(&bench, cx, |b| b.slider);
    assert_eq!(ends(&bench, cx), [(clicked, 1)]);
    // where the handle already is
    press(cx, rail(250.0), 1);
    release(cx, rail(250.0));
    assert_eq!(ends(&bench, cx), [], "nothing changed");
    // the default put back
    press(cx, rail(250.0), 2);
    release(cx, rail(250.0));
    assert_eq!(ends(&bench, cx), [(SLIDER_DEFAULT, 1)]);

    // a click that opens the box, a typed value, and two arrow presses
    press(cx, readout(), 1);
    release(cx, readout());
    assert_eq!(ends(&bench, cx), []);
    cx.simulate_input("12");
    assert_eq!(ends(&bench, cx), []);
    cx.simulate_keystrokes("enter");
    assert_eq!(ends(&bench, cx), [(12.0, 1)]);
    cx.simulate_keystrokes("up up");
    let up = ends(&bench, cx);
    assert_eq!(
        up.iter().map(|(_, edits)| *edits).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(up[1].0, value(&bench, cx, |b| b.slider));
}

#[gpui_kit::test]
fn a_tiny_wobble_is_a_click_not_a_scrub(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    drag(cx, chip(), 2.0, Modifiers::none());
    assert_eq!(value(&bench, cx, |b| b.chip), 10.0);
}

#[gpui_kit::test]
fn dragging_a_chip_scrubs_by_its_step(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // the step (0.5) per point, rounded to the step
    drag(cx, chip(), 9.0, Modifiers::none());
    assert_eq!(value(&bench, cx, |b| b.chip), 14.5);
    drag(cx, chip(), -9.0, Modifiers::shift());
    assert_eq!(value(&bench, cx, |b| b.chip), 14.0);
}

#[gpui_kit::test]
fn a_press_outside_an_open_box_commits_it(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // a click without a drag opens the text box with the value selected
    press(cx, chip(), 1);
    release(cx, chip());
    cx.simulate_input("42");
    assert_eq!(
        value(&bench, cx, |b| b.chip),
        10.0,
        "typing alone applies nothing"
    );

    let outside = at(600.0, 400.0);
    press(cx, outside, 1);
    release(cx, outside);
    assert_eq!(value(&bench, cx, |b| b.chip), 42.0);
    // the box let go of the keyboard
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused);

    // the slider readout behaves the same, and Enter also commits
    press(cx, readout(), 1);
    release(cx, readout());
    cx.simulate_input("12");
    cx.simulate_keystrokes("enter");
    assert_eq!(value(&bench, cx, |b| b.slider), 12.0);
}

#[gpui_kit::test]
fn tab_commits_a_field_and_opens_the_next(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // open the slider's readout (the first field) and type
    press(cx, readout(), 1);
    release(cx, readout());
    cx.simulate_input("42");
    // Tab, as the window's root runs it: on to the next stop
    cx.simulate_keystrokes("tab");
    assert_eq!(
        value(&bench, cx, |b| b.slider),
        42.0,
        "leaving commits like Enter"
    );
    // the chip is open with its value selected: typing replaces it
    cx.simulate_input("7");
    cx.simulate_keystrokes("enter");
    assert_eq!(value(&bench, cx, |b| b.chip), 7.0);

    // Shift-Tab from the open chip goes back to the slider
    press(cx, chip(), 1);
    release(cx, chip());
    cx.simulate_keystrokes("shift-tab");
    cx.simulate_input("5");
    cx.simulate_keystrokes("enter");
    assert_eq!(value(&bench, cx, |b| b.slider), 5.0);
    assert_eq!(
        value(&bench, cx, |b| b.chip),
        7.0,
        "the chip kept its value"
    );

    // a value that will not parse keeps its box and the keyboard
    press(cx, chip(), 1);
    release(cx, chip());
    cx.simulate_input("abc");
    cx.simulate_keystrokes("tab");
    let open = cx.update(|window, cx| window.focused(cx));
    cx.simulate_input("1");
    cx.simulate_keystrokes("enter");
    assert!(open.is_some());
    assert_eq!(value(&bench, cx, |b| b.slider), 5.0);
}

/// A hex box beside a color swatch.
struct HexBox;

impl Render for HexBox {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.0)).child(
            div().debug_selector(|| "hex-box".into()).child(
                super::widgets::text_row("hex", "", "#FF8A4C", |_, _, _| {})
                    .box_height(super::widgets::SWATCH),
            ),
        )
    }
}

#[gpui_kit::test]
fn a_hex_box_is_as_tall_as_its_swatch(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| HexBox);
    cx.run_until_parked();
    let bounds = cx.debug_bounds("hex-box").expect("the box was drawn");
    assert_eq!(bounds.size.height, px(super::widgets::SWATCH));
}
