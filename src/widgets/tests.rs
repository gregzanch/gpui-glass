//! Unit tests of the rows' arithmetic: paces, scrubs, parsing and formatting.

use std::rc::Rc;

use gpui_kit::Modifiers;

use super::*;
use crate::pointer::PointerLock;
// the gpui glob import brings its own `test` macro; use the built-in one
use core::prelude::v1::test;

#[test]
fn modifiers_choose_the_scrub_pace() {
    assert_eq!(
        ScrubPace::from_modifiers(&Modifiers::none()),
        ScrubPace::Normal
    );
    assert_eq!(
        ScrubPace::from_modifiers(&Modifiers::shift()),
        ScrubPace::Fine
    );
    assert_eq!(
        ScrubPace::from_modifiers(&Modifiers::command()),
        ScrubPace::Coarse
    );
    assert_eq!(
        ScrubPace::from_modifiers(&Modifiers::control()),
        ScrubPace::Coarse
    );
}

#[test]
fn option_snaps_and_gives_way_to_the_other_keys() {
    let pace = |m: Modifiers| ScrubPace::from_modifiers(&m);
    assert_eq!(pace(Modifiers::alt()), ScrubPace::Snap);
    let with_shift = Modifiers {
        shift: true,
        ..Modifiers::alt()
    };
    assert_eq!(pace(with_shift), ScrubPace::Fine);
    let with_control = Modifiers {
        control: true,
        ..Modifiers::alt()
    };
    assert_eq!(pace(with_control), ScrubPace::Coarse);
}

#[test]
fn a_snapping_scrub_stops_at_a_grid() {
    let snap = ScrubPace::Snap;
    // the field's own snap, then its step, then a round number
    let angle = Scrub::linear(1.0, -360.0, 360.0)
        .with_step(Some(0.5))
        .with_coarse_snap(Some(45.0));
    assert_eq!(angle.value_at(10.0, 60.0, snap), 90.0);
    let stepped = Scrub::linear(1.0, 0.0, 100.0).with_step(Some(4.0));
    assert_eq!(stepped.value_at(0.0, 9.0, snap), 8.0);
    // 0 to 1 over 200 points: ten points are worth 0.05
    let gain = Scrub::for_slider(&SliderSpec::new(0.0, 1.0, |v| v.to_string()));
    assert!((gain.value_at(0.31, 20.0, snap) - 0.4).abs() < 1e-12);
    assert_eq!(gain.value_at(0.9, 1e4, snap), 1.0, "the range still holds");
}

#[test]
fn a_snapping_scrub_on_a_log_scale_stops_at_one_two_and_five() {
    let hz = Scrub::for_slider(&SliderSpec::new(20.0, 20_000.0, |v| v.to_string()).log());
    let snap = ScrubPace::Snap;
    assert_eq!(hz.value_at(440.0, 0.0, snap), 500.0);
    assert_eq!(hz.value_at(130.0, 0.0, snap), 100.0);
    assert_eq!(hz.nudged(440.0, 1.0, snap, 1.0), 500.0);
    assert_eq!(hz.nudged(500.0, 1.0, snap, 1.0), 1000.0);
    assert_eq!(hz.nudged(500.0, -1.0, snap, 1.0), 200.0);
}

#[test]
fn an_edit_is_stored_in_a_value_and_its_expression() {
    let (mut value, mut text) = (1.0, Some("=1".to_string()));
    let edit = |value, expression| SliderEdit { value, expression };
    edit(2.0, None).store(&mut value, &mut text);
    assert_eq!((value, text.as_deref()), (2.0, Some("=1")));
    edit(3.0, Some(None)).store(&mut value, &mut text);
    assert_eq!((value, text), (3.0, None));
}

#[test]
fn a_linear_slider_scrubs_its_range_in_a_fixed_travel() {
    let spec = SliderSpec::new(0.0, 30.0, |v| v.to_string());
    let scrub = Scrub::for_slider(&spec);
    let n = ScrubPace::Normal;
    assert!((scrub.value_at(0.0, SCRUB_SPAN_PT, n) - 30.0).abs() < 1e-9);
    assert!((scrub.value_at(15.0, -SCRUB_SPAN_PT / 2.0, n)).abs() < 1e-9);
    // clamped to the range
    assert_eq!(scrub.value_at(10.0, 10.0 * SCRUB_SPAN_PT, n), 30.0);
    // a typed value past a bound is not pulled back by a small scrub
    assert_eq!(scrub.value_at(50.0, 1.0, n), 50.0);
    assert!((scrub.value_at(50.0, -10.0, n) - 49.0).abs() < 1e-9);
}

#[test]
fn a_log_slider_scrubs_evenly_in_decades() {
    let spec = SliderSpec::new(1.0, 1000.0, |v| v.to_string()).log();
    let scrub = Scrub::for_slider(&spec);
    let third = SCRUB_SPAN_PT / 3.0;
    let n = ScrubPace::Normal;
    assert!((scrub.value_at(1.0, third, n) - 10.0).abs() < 1e-9);
    assert!((scrub.value_at(10.0, third, n) - 100.0).abs() < 1e-9);
    assert!((scrub.value_at(100.0, -2.0 * third, n) - 1.0).abs() < 1e-9);
}

#[test]
fn scrubs_round_to_the_step_and_coarse_to_the_snap() {
    let scrub = Scrub::linear(0.5, -360.0, 360.0)
        .with_step(Some(1.0))
        .with_coarse_snap(Some(45.0));
    assert_eq!(scrub.value_at(10.0, 3.0, ScrubPace::Normal), 12.0);
    assert_eq!(scrub.value_at(10.0, 70.0, ScrubPace::Coarse), 45.0);
    // an unbounded chip has no clamp to speak of
    let free = Scrub::linear(1.0, f64::MIN, f64::MAX);
    assert_eq!(free.value_at(-1e6, -5.0, ScrubPace::Normal), -1e6 - 5.0);
}

#[test]
fn a_press_becomes_a_scrub_past_the_threshold_and_paces_its_travel() {
    let scrub = Scrub::linear(1.0, -1000.0, 1000.0);
    let mut press = ScrubPress::new(0.0, 100.0, PointerLock::default());
    assert_eq!(press.advance(101.0, ScrubPace::Normal, &scrub), None);
    assert!(!press.moved);
    // crossing the threshold counts all the travel so far
    assert_eq!(press.advance(104.0, ScrubPace::Normal, &scrub), Some(4.0));
    // a replayed event at the same place adds nothing
    assert_eq!(press.advance(104.0, ScrubPace::Normal, &scrub), Some(4.0));
    // a change of pace mid-drag does not jump
    let v = press
        .advance(114.0, ScrubPace::Fine, &scrub)
        .expect("dragging");
    assert!((v - 5.0).abs() < 1e-9, "{v}");
    assert_eq!(press.advance(115.0, ScrubPace::Coarse, &scrub), Some(15.0));
}

#[test]
fn sliders_keep_only_a_finite_default() {
    let spec = SliderSpec::new(0.0, 1.0, |v| v.to_string());
    assert_eq!(spec.default, None);
    assert_eq!(spec.clone().with_default(0.25).default, Some(0.25));
    assert_eq!(spec.with_default(f64::NAN).default, None);
}

#[test]
fn lengths_take_si_prefixes() {
    assert_eq!(parse_si_meters("12.5 mm"), Some(0.0125));
    assert_eq!(parse_si_meters("2"), Some(2.0));
    let micro = parse_si_meters("\u{2212}40 um").expect("a length");
    assert!((micro + 40e-6).abs() < 1e-18);
    assert_eq!(parse_si_meters("3 km"), Some(3000.0));
    assert_eq!(parse_si_meters("3 cm"), None);
}

#[test]
fn degrees_drop_a_zero_decimal() {
    assert_eq!(degrees_text(90.0), "90\u{b0}");
    assert_eq!(degrees_text(12.25), "12.2\u{b0}");
    assert_eq!(degrees_text(-0.01), "0\u{b0}");
}

#[test]
fn typed_slider_values_can_override_both_bounds_by_default() {
    let spec = SliderSpec::new(0.0, 10.0, |v| v.to_string()).step(0.5);
    assert_eq!(spec.typed_value(-3.5), -3.5, "below the rail");
    assert_eq!(spec.typed_value(10.8), 10.8, "above it");
    assert_eq!(spec.typed_value(1.75), 1.75, "between steps");
    assert_eq!(spec.fraction_of(-2.0), 0.0);
    assert_eq!(spec.fraction_of(11.0), 1.0);
    // the rail itself still moves in steps
    assert_eq!(spec.value_at(0.176), 2.0);
}

#[test]
fn strict_slider_fields_clamp_typed_values_to_their_limits() {
    let spec = SliderSpec::new(1.0, 10.0, |v| v.to_string())
        .step(0.5)
        .strict();
    assert_eq!(spec.typed_value(-2.2), 1.0);
    assert_eq!(spec.typed_value(10.8), 10.0);
    assert_eq!(spec.typed_value(1.75), 2.0, "and snapped to the step");
}

#[test]
fn limits_let_typed_values_past_the_rail_but_no_further() {
    let spec = SliderSpec::new(1.0, 40.0, |v| v.to_string())
        .step(1.0)
        .limits(1.0, 1000.0);
    assert_eq!(spec.typed_value(250.0), 250.0, "past the rail");
    assert_eq!(spec.typed_value(5000.0), 1000.0, "not past the limit");
    assert_eq!(spec.typed_value(-3.0), 1.0);
    assert_eq!(spec.fraction_of(250.0), 1.0, "the handle sits at the end");

    let open = SliderSpec::new(0.0, 4.0, |v| v.to_string()).limits(f64::INFINITY, 0.0);
    assert_eq!(open.typed_value(12.0), 12.0, "an infinite end is open");
    assert_eq!(open.typed_value(-1.0), 0.0, "ends in either order");
    let nan = SliderSpec::new(0.0, 4.0, |v| v.to_string()).limits(f64::NAN, 1.0);
    assert_eq!(nan.limits, None, "a NaN limit is ignored");
}

#[test]
fn log_sliders_map_decades_evenly() {
    let spec = SliderSpec::new(1.0, 100.0, |v| v.to_string()).log();
    assert!((spec.fraction_of(10.0) - 0.5).abs() < 1e-6);
    assert!((spec.value_at(0.5) - 10.0).abs() < 1e-9);
    let linear = SliderSpec::new(0.0, 100.0, |v| v.to_string()).log();
    assert!(!linear.logarithmic, "log needs a positive minimum");
}

#[test]
fn numbers_parse_with_units_and_true_minus() {
    assert_eq!(parse_number("27 mm"), Some(27.0));
    assert_eq!(parse_number("\u{2212}90\u{b0}"), Some(-90.0));
    assert_eq!(parse_number("abc"), None);
    assert_eq!(trim_number(1.5), "1.5");
    assert_eq!(trim_number(-0.0000001), "0");
}

#[test]
fn typed_text_becomes_an_edit() {
    let spec = SliderSpec::new(0.0, 10.0, |v| v.to_string());
    // a stand-in for an app's expression language: a product of numbers
    let parse: ExprParser = Rc::new(|s: &str| {
        s.trim_start_matches('=')
            .split('*')
            .map(|f| f.trim().parse::<f64>().map_err(|e| e.to_string()))
            .product()
    });
    let e = commit_text("= 2 * 3", &spec, None, Some(&parse)).unwrap();
    assert_eq!(e.value, 6.0);
    assert_eq!(e.expression, Some(Some("= 2 * 3".into())));
    // a plain number drops a kept expression
    let e = commit_text("4", &spec, Some("= 1"), Some(&parse)).unwrap();
    assert_eq!(
        e,
        SliderEdit {
            value: 4.0,
            expression: Some(None)
        }
    );
    let e = commit_text("4", &spec, None, None).unwrap();
    assert_eq!(e.expression, None);
    assert!(commit_text("=1", &spec, None, None).is_err());
    assert!(commit_text("x", &spec, None, Some(&parse)).is_err());
}
