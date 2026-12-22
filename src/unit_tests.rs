//! Fields with a [`Unit`], typed into in a headless window: a typed unit
//! converts into the field's own, an unknown one is refused, and a number
//! typed alone is in the unit on show.

use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

use super::units::Unit;
use super::widgets::{commit_text, commit_text_beside, NumberField, SliderRow, SliderSpec};

/// Width of the slider row; its readout ends at the right edge.
const ROW_W: f32 = 300.0;
/// Top of the number chip.
const CHIP_TOP: f32 = 100.0;
const CHIP_W: f32 = 200.0;

/// A slider in millimeters and a chip that holds meters and picks the
/// prefix it shows.
struct Bench {
    width_mm: f64,
    length_m: f64,
}

impl Render for Bench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (to_slider, to_chip) = (cx.entity(), cx.entity());
        div()
            .size_full()
            .relative()
            .child(
                div().absolute().top_0().left_0().w(px(ROW_W)).child(
                    SliderRow::new(
                        "bench-slider",
                        "Width",
                        self.width_mm,
                        SliderSpec::with_unit(0.0, 300.0, Unit::METER.milli()),
                    )
                    .on_change(move |e, _, cx| {
                        to_slider.update(cx, |b, cx| {
                            b.width_mm = e.value;
                            cx.notify();
                        })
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
                        NumberField::with_unit("bench-chip", "", self.length_m, Unit::METER.auto())
                            .on_change(move |e, _, cx| {
                                to_chip.update(cx, |b, cx| {
                                    b.length_m = e.value;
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
        width_mm: 100.0,
        length_m: 0.0125,
    });
    vcx.run_until_parked();
    (bench, vcx)
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// A click without a drag: it opens a field's text box with the value
/// selected, so typing replaces it.
fn click(cx: &mut VisualTestContext, p: Point<Pixels>) {
    cx.simulate_mouse_move(p, None, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: p,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
}

fn readout() -> Point<Pixels> {
    at(ROW_W - 6.0, 9.0)
}
fn chip() -> Point<Pixels> {
    at(CHIP_W / 2.0, CHIP_TOP + 13.0)
}

fn width(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> f64 {
    bench.read_with(cx, |b, _| b.width_mm)
}
fn length(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> f64 {
    bench.read_with(cx, |b, _| b.length_m)
}

#[gpui_kit::test]
fn centimeters_typed_into_a_millimeter_slider_convert(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    click(cx, readout());
    cx.simulate_input("12 cm");
    cx.simulate_keystrokes("enter");
    assert_eq!(width(&bench, cx), 120.0, "not 12");

    // a number alone is in the field's unit
    click(cx, readout());
    cx.simulate_input("45");
    cx.simulate_keystrokes("enter");
    assert_eq!(width(&bench, cx), 45.0);

    // a unit the field does not read keeps the box open and changes nothing
    click(cx, readout());
    cx.simulate_input("12 kg");
    cx.simulate_keystrokes("enter");
    assert_eq!(width(&bench, cx), 45.0);
    let open = cx.update(|window, cx| window.focused(cx));
    assert!(open.is_some(), "the box is still open to be fixed");
    // Escape gives the box up; a unit the field reads goes through
    cx.simulate_keystrokes("escape");
    click(cx, readout());
    cx.simulate_input("12 m");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        width(&bench, cx),
        12_000.0,
        "typed values may pass the rail"
    );
}

#[gpui_kit::test]
fn a_number_typed_alone_is_in_the_unit_on_show(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // the chip holds 0.0125 m and shows "12.5 mm"
    click(cx, chip());
    cx.simulate_input("13");
    cx.simulate_keystrokes("enter");
    assert_eq!(length(&bench, cx), 0.013, "13 mm, not 13 m");

    click(cx, chip());
    cx.simulate_input("2 km");
    cx.simulate_keystrokes("enter");
    assert_eq!(length(&bench, cx), 2000.0);

    // it shows "2 km" now, so a bare number is kilometers
    click(cx, chip());
    cx.simulate_input("3.5");
    cx.simulate_keystrokes("enter");
    assert_eq!(length(&bench, cx), 3500.0);
}

#[gpui_kit::test]
fn a_field_opens_with_its_unit_so_editing_keeps_it(cx: &mut TestAppContext) {
    let (bench, cx) = bench(cx);
    // open and commit without typing: the text on show reads back as the
    // same value
    click(cx, chip());
    cx.simulate_keystrokes("enter");
    assert_eq!(length(&bench, cx), 0.0125);
    click(cx, readout());
    cx.simulate_keystrokes("enter");
    assert_eq!(width(&bench, cx), 100.0);
}

#[test]
fn typed_text_is_read_with_the_specs_unit() {
    let mm = SliderSpec::with_unit(0.0, 300.0, Unit::METER.milli());
    assert_eq!((mm.format)(12.5), "12.5 mm");
    assert_eq!(mm.edit_text(12.5), "12.5 mm");
    assert_eq!(commit_text("12 cm", &mm, None, None).unwrap().value, 120.0);
    assert_eq!(commit_text("12", &mm, None, None).unwrap().value, 12.0);
    assert_eq!(
        commit_text("12 kg", &mm, None, None).unwrap_err(),
        "\"kg\" is not a unit here; try mm"
    );
    assert_eq!(
        commit_text("x", &mm, None, None).unwrap_err(),
        "expected a number"
    );
    // limits hold in the model's unit after the conversion
    let strict = SliderSpec::with_unit(0.0, 300.0, Unit::METER.milli()).strict();
    assert_eq!(
        commit_text("1 m", &strict, None, None).unwrap().value,
        300.0
    );

    // without a unit a typed one is still ignored, as before
    let plain = SliderSpec::new(0.0, 300.0, |v| format!("{v:.0} Hz"));
    assert_eq!(
        commit_text("440 Hz", &plain, None, None).unwrap().value,
        440.0
    );
    assert_eq!(plain.edit_text(440.0), "440");

    // an auto unit takes a bare number in the unit on show
    let auto = SliderSpec::with_unit(0.0, 10.0, Unit::METER.auto());
    let edit = commit_text_beside("13", &auto, 0.0125, None, None).unwrap();
    assert_eq!(edit.value, 0.013);
    let edit = commit_text("13", &auto, None, None).unwrap();
    assert_eq!(edit.value, 13.0, "nothing on show: the unit itself");
}
