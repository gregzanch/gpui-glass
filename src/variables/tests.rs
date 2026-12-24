use super::*;

fn with(list: &[(&str, &str)]) -> Variables {
    let mut v = Variables::new();
    for (name, expression) in list {
        v.add(name, expression, "").expect(name);
    }
    v
}

fn text(v: &Variables, name: &str) -> String {
    match v.value(v.find(name).expect(name).id()) {
        Ok(value) => value.to_string(),
        Err(e) => e,
    }
}

fn id(v: &Variables, name: &str) -> VariableId {
    v.find(name).expect(name).id()
}

#[test]
fn variables_use_each_other_in_any_order() {
    // `b` names `a` before it is there
    let mut v = with(&[("b", "a * 2"), ("c", "=b + a")]);
    assert_eq!(text(&v, "b"), "nothing is called \"a\"");
    assert_eq!(text(&v, "c"), "b has an error");
    v.add("a", "32hz", "").unwrap();
    assert_eq!(text(&v, "b"), "64 Hz");
    assert_eq!(text(&v, "c"), "96 Hz");
    assert_eq!(v.eval_in("=a*1000", Some(&Unit::HERTZ)), Ok(32000.0));
    assert_eq!(v.eval_in("=a*1000", Some(&Unit::HERTZ.kilo())), Ok(32.0));
    assert!(v.eval_in("=a", Some(&Unit::METER)).is_err());
    assert!(v.eval_in("=a", None).is_err());
}

#[test]
fn a_circle_is_refused_and_names_the_way_round() {
    let mut v = with(&[("a", "1"), ("b", "a + 1"), ("c", "b * 2"), ("d", "c")]);
    let error = v.set_expression(id(&v, "a"), "c - 1").unwrap_err();
    assert_eq!(
        error.to_string(),
        "circular: a \u{2192} c \u{2192} b \u{2192} a"
    );
    assert_eq!(v.find("a").unwrap().expression(), "1");
    let error = v.set_expression(id(&v, "a"), "a + 1").unwrap_err();
    assert_eq!(error.to_string(), "circular: a \u{2192} a");
    // a variable added into a gap that others left
    let mut v = with(&[("x", "y")]);
    assert!(matches!(
        v.add("y", "x", ""),
        Err(VariableError::Circular(_))
    ));
    // using one twice is no circle
    assert_eq!(
        text(&with(&[("a", "2"), ("b", "a*a"), ("c", "a*b")]), "c"),
        "8"
    );
}

#[test]
fn a_saved_circle_is_marked_and_the_rest_has_values() {
    let v = Variables::from_pref("a=b#;b=a+1#;c=a*2#;ok=5#").unwrap();
    assert_eq!(text(&v, "a"), "circular: a \u{2192} b \u{2192} a");
    assert_eq!(text(&v, "b"), "circular: b \u{2192} a \u{2192} b");
    assert_eq!(text(&v, "c"), "it uses a variable that is circular");
    assert_eq!(text(&v, "ok"), "5");
}

#[test]
fn a_long_chain_is_worked_out() {
    let mut line = "v0=1#".to_string();
    for i in 1..5000 {
        line += &format!(";v{i}=v{}+1#", i - 1);
    }
    let v = Variables::from_pref(&line).unwrap();
    assert_eq!(text(&v, "v4999"), "5000");
}

#[test]
fn a_rename_reaches_everything_that_uses_it() {
    let mut v = with(&[("f", "32 Hz"), ("ff", "f*2"), ("g", "f + ff")]);
    v.rename(id(&v, "f"), "freq").unwrap();
    assert_eq!(v.find("ff").unwrap().expression(), "freq*2");
    assert_eq!(v.find("g").unwrap().expression(), "freq + ff");
    assert_eq!(text(&v, "g"), "96 Hz");
    // an expression kept by a field follows, over several renames
    v.rename(id(&v, "freq"), "drive").unwrap();
    assert_eq!(v.follow_renames("=f*1000 + ff"), "=drive*1000 + ff");
    // unless the name is in use again
    v.add("f", "1 Hz", "").unwrap();
    assert_eq!(v.follow_renames("=f"), "=f");
    // there and back is where it was
    v.rename(id(&v, "drive"), "speed").unwrap();
    v.rename(id(&v, "speed"), "drive").unwrap();
    assert_eq!(v.follow_renames("=drive + speed"), "=drive + drive");

    for bad in ["ff", "2x", "a-b", "a b", "sin", ""] {
        assert!(v.rename(id(&v, "g"), bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_number_can_be_set_in_its_own_unit() {
    let mut v = with(&[("f", "32hz"), ("n", "-4"), ("p", "50%"), ("x", "f*2")]);
    for (name, number, want) in [
        ("f", 33.5, "33.5 Hz"),
        ("n", 0.1 + 0.2, "0.3"),
        ("p", 60.0, "60%"),
    ] {
        v.set_number(id(&v, name), number);
        assert_eq!(v.find(name).unwrap().expression(), want);
    }
    assert_eq!(text(&v, "x"), "67 Hz");
    v.set_number(id(&v, "x"), 5.0);
    assert_eq!(v.find("x").unwrap().expression(), "f*2");
    assert!(v.literal(id(&v, "x")).is_none());
}

#[test]
fn a_removed_variable_leaves_an_error_until_the_name_is_back() {
    let mut v = with(&[("a", "2"), ("b", "a*3")]);
    v.remove(id(&v, "a"));
    assert_eq!(text(&v, "b"), "nothing is called \"a\"");
    v.add("a", "5", "").unwrap();
    assert_eq!(text(&v, "b"), "15");
    let new = v.add_new();
    assert_eq!(v.variable(new).unwrap().name(), "var1");
    let next = v.add_new();
    assert_eq!(v.variable(next).unwrap().name(), "var2");
}

#[test]
fn the_list_is_saved_as_one_line() {
    let mut v = with(&[("f", "32 Hz"), ("p", "50%"), ("x", "f*(1 - p) % 7 Hz")]);
    v.set_note(id(&v, "f"), "100%; two\nlines = #1 \u{3bc}");
    let line = v.to_pref();
    assert!(!line.contains('\n'));
    assert_eq!(Variables::from_pref(&line), Some(v));
    assert_eq!(Variables::from_pref(""), Some(Variables::new()));
    for bad in [
        "f",
        "f=1",
        "=1#",
        "f=1#;f=2#",
        "2f=1#",
        "f=%zz#",
        "f=1#;",
        "f=%#",
    ] {
        assert_eq!(Variables::from_pref(bad), None, "{bad:?}");
    }
}

#[test]
fn an_app_can_bring_units() {
    let mut v = Variables::new().with_units([Unit::new("px")]);
    v.add("w", "10 px", "").unwrap();
    v.add("area", "w^2", "").unwrap();
    assert_eq!(text(&v, "area"), "100 px\u{b2}");
    assert_eq!(v.eval_in("w*2", Some(&Unit::new("px"))), Ok(20.0));
}
