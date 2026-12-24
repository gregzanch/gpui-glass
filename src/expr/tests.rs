use super::*;

fn none(_: &str) -> Option<Result<Quantity, String>> {
    None
}

/// The value of `text`, in coherent SI units.
fn v(text: &str) -> f64 {
    eval(text, &[], &none)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .value()
}

fn shown(text: &str) -> String {
    eval(text, &[], &none)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .to_string()
}

fn error(text: &str) -> ErrorKind {
    match eval(text, &[], &none) {
        Ok(value) => panic!("{text} gave {value}"),
        Err(e) => e.kind,
    }
}

fn close(text: &str, want: f64) {
    let got = v(text);
    assert!(
        (got - want).abs() <= 1e-12 * want.abs().max(1.0),
        "{text}: {got}, not {want}"
    );
}

#[test]
fn arithmetic_follows_the_usual_order() {
    for (text, want) in [
        ("=5+2*6", 17.0),
        (" = 5 + 2 * 6 ", 17.0),
        ("(5+2)*6", 42.0),
        ("10-4-3", 3.0),
        ("24/4/2", 3.0),
        ("2*-3", -6.0),
        ("--4", 4.0),
        ("+4", 4.0),
        ("-2^2", -4.0),
        ("(-2)^2", 4.0),
        ("2^3^2", 512.0),
        ("2^-1", 0.5),
        ("2*3^2", 18.0),
        ("1.5e3", 1500.0),
        (".5", 0.5),
        ("7 \u{2212} 2 \u{d7} 3", 1.0),
    ] {
        assert_eq!(v(text), want, "{text}");
    }
}

#[test]
fn percent_is_a_part_after_a_number_and_a_remainder_between_two() {
    assert_eq!(v("50%"), 0.5);
    assert_eq!(v("200*50%"), 100.0);
    assert_eq!(v("50% + 25%"), 0.75);
    assert_eq!(v("17 % 5"), 2.0);
    assert_eq!(v("17%5"), 2.0);
    assert_eq!(v("17 % (2+3)"), 2.0);
    // the sign of the divisor, as a spreadsheet has it
    assert_eq!(v("mod(-1, 5)"), 4.0);
    assert_eq!(v("mod(1, -5)"), -4.0);
    assert_eq!(shown("50% * 2"), "100%");
    assert_eq!(shown("200 * 50%"), "100");
}

#[test]
fn every_function_gives_its_value() {
    use std::f64::consts::{E, PI};
    for (text, want) in [
        ("abs(-3)", 3.0),
        ("acos(0)", PI / 2.0),
        ("asin(1)", PI / 2.0),
        ("atan(1)", PI / 4.0),
        ("avg(1, 2, 6)", 3.0),
        ("ceil(1.2)", 2.0),
        ("cos(pi)", -1.0),
        ("cos(90 deg)", 0.0),
        ("cosh(1)", 1f64.cosh()),
        ("exp(1)", E),
        ("floor(-1.2)", -2.0),
        ("ln(e)", 1.0),
        ("log(1000)", 3.0),
        ("log(8, 2)", 3.0),
        ("max(1, 7, 3)", 7.0),
        ("mean(2, 4)", 3.0),
        ("min(4, -7, 3)", -7.0),
        ("mod(17, 5)", 2.0),
        ("round(2.5)", 3.0),
        ("round(2.345, 1)", 2.3),
        ("round(1234, -2)", 1200.0),
        ("sign(-9)", -1.0),
        ("sign(0)", 0.0),
        ("sin(30 deg)", 0.5),
        ("sin(pi)", 0.0),
        ("sinc(0)", 1.0),
        ("sinc(0.5)", 2.0 / PI),
        ("sinc(2)", 0.0),
        ("sinh(1)", 1f64.sinh()),
        ("sqrt(16)", 4.0),
        ("sum(1, 2, 3)", 6.0),
        ("tan(45 deg)", 1.0),
        ("tanh(1)", 1f64.tanh()),
        ("tau / 2", PI),
    ] {
        close(text, want);
    }
    // none is left out of the list above but `random`
    for f in FUNCTIONS {
        assert!(check_name(f.name).is_err());
    }
}

#[test]
fn units_combine() {
    for (text, want) in [
        ("32hz * 1000", "32000 Hz"),
        ("1 / 2 ms", "500 Hz"),
        ("12 V * 2 A", "24 W"),
        ("3 m + 20 cm", "3.2 m"),
        ("20 cm + 3 m", "320 cm"),
        ("(3 m)^2", "9 m\u{b2}"),
        ("3 m^2", "3 m\u{b2}"),
        ("sqrt(9 m^2)", "3 m"),
        ("9.81 m/s^2 * 2 s", "19.62 m/s"),
        ("2 kg * 3 m/s^2", "6 N"),
        ("6 m / 2 m", "3"),
        ("30 deg * 2", "60\u{b0}"),
        ("atan(1) + pi/4", "1.5708 rad"),
        ("2 m * 0.5 rad", "1 m"),
        ("6 dB + 3 dB", "9 dB"),
        ("max(3 mm, 1 cm)", "1 cm"),
        ("avg(1 cm, 3 cm)", "2 cm"),
        ("floor(12.7 mm)", "12 mm"),
        ("floor(29 mm)", "29 mm"),
        ("round(1.26 kHz, 1)", "1.3 kHz"),
        ("7 mm % 4 mm", "3 mm"),
        ("0.1 + 0.2", "0.3"),
        ("4.7 kohm * 100 nF", "470 \u{b5}s"),
        ("2^80", "1.20893e24"),
    ] {
        assert_eq!(shown(text), want, "{text}");
    }
}

#[test]
fn units_that_do_not_go_together_are_refused() {
    for text in [
        "3 m + 2 s",
        "3 m + 2",
        "30 deg + 5",
        "2 ^ (3 m)",
        "exp(2 m)",
        "max(1 m, 2 s)",
        "3 dB + 1",
        "7 m % 2",
        "(2 m) ^ 0.1234",
    ] {
        assert!(
            matches!(error(text), ErrorKind::Units(_)),
            "{text}: {:?}",
            error(text)
        );
    }
}

#[test]
fn a_word_after_a_number_has_to_be_a_unit() {
    assert_eq!(error("32 hzz"), ErrorKind::UnknownUnit("hzz".into()));
    assert_eq!(error("2pi"), ErrorKind::UnknownUnit("pi".into()));
    assert_eq!(error("5 m2"), ErrorKind::UnknownUnit("m2".into()));
    // a unit of the app's own is known once it is given
    let px = [Unit::new("px")];
    let half = eval("5 px / 2", &px, &none).unwrap();
    assert_eq!(half.to_string(), "2.5 px");
    assert_eq!(half.in_unit(&px[0]), Ok(2.5));
    assert!(half.in_unit(&Unit::METER).is_err());
}

#[test]
fn a_spaced_slash_divides_by_a_variable_named_as_a_unit() {
    let s = |name: &str| (name == "s").then(|| Ok(Quantity::number(2.0)));
    let text = |t: &str| eval(t, &[], &s).unwrap().to_string();
    assert_eq!(text("6 m / s"), "3 m");
    assert_eq!(text("6 m/s"), "6 m/s");
    assert_eq!(text("s * 3"), "6");
}

#[test]
fn what_does_not_read_says_so_and_where() {
    for text in [
        "", "=", "5+", "5 5", "(5", "5)", "*5", "sin", "max(1,)", "1.2.3", "5 $ 3", "f(",
    ] {
        assert!(eval(text, &[], &none).is_err(), "{text:?}");
    }
    let at = |text: &str| eval(text, &[], &none).unwrap_err().at;
    assert_eq!(at("1 + foo*2"), 4..7);
    assert_eq!(at("3 + 4 m"), 0..7);
    assert_eq!(error("1 + foo"), ErrorKind::UnknownName("foo".into()));
    assert!(matches!(error("sin()"), ErrorKind::Arguments(_)));
    assert!(matches!(error("mod(1)"), ErrorKind::Arguments(_)));
}

#[test]
fn a_value_that_does_not_exist_is_an_error_and_not_a_nan() {
    for text in [
        "1/0",
        "0^-1",
        "5 % 0",
        "sqrt(-1)",
        "(-8)^(1/3)",
        "ln(0)",
        "log(-1)",
        "log(5, 1)",
        "asin(2)",
        "acos(-1.1)",
        "tan(90 deg)",
        "10^400",
        "exp(1000)",
        "round(1, 0.5)",
    ] {
        assert!(
            matches!(error(text), ErrorKind::Domain(_)),
            "{text}: {:?}",
            error(text)
        );
    }
}

#[test]
fn text_made_to_run_out_of_stack_is_refused() {
    assert!(eval(&"(".repeat(900), &[], &none).is_err());
    assert!(eval(&"-".repeat(900), &[], &none).is_err());
    assert!(eval(&"2^".repeat(400), &[], &none).is_err());
    assert!(eval(&"1+".repeat(5000), &[], &none).is_err());
    // the longest chain that fits is worked out
    let chain = format!("1{}", "+1".repeat(499));
    assert_eq!(v(&chain), 500.0);
}

#[test]
fn a_field_takes_a_result_in_its_own_unit() {
    let field = |text: &str, unit: Unit| eval(text, &[unit], &none).unwrap().in_unit(&unit);
    assert_eq!(field("2 cm * 3", Unit::METER.milli()), Ok(60.0));
    // a plain number is in the unit shown
    assert_eq!(field("2*6", Unit::METER.milli()), Ok(12.0));
    // whatever an automatic unit shows now, so that it does not run away
    assert_eq!(field("2*6", Unit::METER.auto()), Ok(12.0));
    assert_eq!(field("180 deg", Unit::RADIAN), Ok(std::f64::consts::PI));
    assert_eq!(field("pi * 1 rad", Unit::DEGREE), Ok(180.0));
    assert_eq!(
        field("90 deg", Unit::RADIANS_AS_DEGREES),
        Ok(std::f64::consts::FRAC_PI_2)
    );
    assert_eq!(field("60 rpm", Unit::HERTZ), Ok(1.0));
    assert_eq!(field("36 km/h", Unit::new("m/s")), Ok(10.0));
    assert_eq!(
        field("2*pi*10 Hz", Unit::new("rad/s")).map(f64::round),
        Ok(63.0)
    );
    // turns a second are not radians a second
    assert!(field("10 rad / 1 s", Unit::HERTZ).is_err());
    assert!(field("3 s", Unit::METER).is_err());

    // percent: what holds 50 for "50%", and what holds a half
    assert_eq!(field("25 * 2", Unit::PERCENT), Ok(50.0));
    assert_eq!(field("25% * 2", Unit::PERCENT), Ok(50.0));
    assert_eq!(field("1 - 25%", Unit::PERCENT), Ok(75.0));
    assert_eq!(field("25% * 2", Unit::FRACTION_AS_PERCENT), Ok(0.5));
    assert_eq!(field("50", Unit::FRACTION_AS_PERCENT), Ok(0.5));

    let plain = |text: &str| eval(text, &[], &none).unwrap().plain();
    assert_eq!(plain("50%"), Ok(0.5));
    assert_eq!(plain("atan(0)"), Ok(0.0));
    assert!(plain("5 m").is_err());
}

#[test]
fn a_literal_is_a_number_with_its_sign_and_unit() {
    let literal = |t: &str| {
        Expr::parse(t, &[])
            .unwrap()
            .literal()
            .map(|q| q.edit_text())
    };
    assert_eq!(literal("32hz").as_deref(), Some("32 Hz"));
    assert_eq!(literal("-12.5 mm").as_deref(), Some("-12.5 mm"));
    assert_eq!(literal("(5)").as_deref(), Some("5"));
    assert_eq!(literal("5*2"), None);
    assert_eq!(literal("f"), None);
    // what is written reads back the same
    for text in [
        "32 Hz",
        "0.1 \u{b5}m",
        "9.81 m/s\u{b2}",
        "3 N\u{b7}m",
        "50%",
        "45\u{b0}",
        "1 cm^-1",
    ] {
        let q = eval(text, &[], &none).unwrap();
        assert_eq!(q.edit_text(), text);
        assert_eq!(eval(&q.edit_text(), &[], &none).unwrap(), q);
    }
}

#[test]
fn a_rename_reaches_whole_names_only() {
    assert_eq!(rename("=f*ff + f(2", &[], "f", "g"), "=f*ff + f(2");
    assert_eq!(
        rename("=f*ff - 2 F/f", &[], "f", "freq"),
        "=freq*ff - 2 F/freq"
    );
}

#[test]
fn a_random_number_stays_once_it_is_seeded() {
    let mut seed = 40;
    let mut draw = || {
        seed += 2;
        seed
    };
    let kept = freeze("=random() + random(1, 5)", &[], &mut draw);
    assert_eq!(kept, "=random(0, 1, 42) + random(1, 5, 44)");
    assert_eq!(freeze(&kept, &[], &mut draw), kept);
    assert_eq!(v(&kept), v(&kept));
    for seed in 0..200 {
        let x = v(&format!("random(2, 3, {seed})"));
        assert!((2.0..3.0).contains(&x), "{x}");
    }
    assert_ne!(v("random(0, 1, 1)"), v("random(0, 1, 2)"));
    assert!(shown("random(1 cm, 2 cm, 7)").ends_with(" cm"));
}

#[test]
fn names_follow_the_rules_of_programming_languages() {
    for name in ["f", "_x", "speed_2", "Q"] {
        assert_eq!(check_name(name), Ok(()));
    }
    for name in ["", "2f", "a b", "a-b", "\u{3b1}", "sin", "pi"] {
        assert!(check_name(name).is_err(), "{name:?}");
    }
}

#[test]
fn a_name_is_offered_where_a_name_can_go() {
    let word = |text: &str| word_at(text, text.len()).map(|at| text[at].to_string());
    assert_eq!(word("=fr").as_deref(), Some("fr"));
    assert_eq!(word("=2*fr").as_deref(), Some("fr"));
    assert_eq!(word("=f2").as_deref(), Some("f2"));
    assert_eq!(word("=x2 * f").as_deref(), Some("f"));
    // the unit of a number, or nothing
    for text in ["=32 h", "=32h", "=1.5 m", "=", "=2", "=f+", "=f "] {
        assert_eq!(word(text), None, "{text:?}");
    }
    // in the middle of a word, all of it
    assert_eq!(word_at("=freq*2", 3), Some(1..5));

    let variable = |name: &str| Suggestion {
        kind: SuggestionKind::Variable,
        name: name.into(),
        detail: String::new(),
        note: String::new(),
    };
    let names = |typed: &str| {
        suggestions(typed, ["offset", "depth", "s", "Speed"].map(variable))
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names("sp"), ["Speed"]);
    assert_eq!(names("s")[..4], ["s", "Speed", "offset", "sign"]);
    assert_eq!(names("pi"), ["pi"]);
    assert!(names("").is_empty());
}
