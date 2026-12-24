//! Expressions in the value fields and the variables panel, driven with
//! simulated keys and the pointer in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test variables
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use gpui_glass::bind::Bind;
use gpui_glass::units::Unit;
use gpui_glass::variables::{self, VariablesPanel};
use gpui_glass::widgets::{NumberField, SliderEdit, SliderRow, SliderSpec};
use gpui_kit::component::Root;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

/// The key that selects all the text of a box, as each platform has it.
const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

/// A frequency slider and a length chip that keep expressions, a gain
/// that does not, and the variables.
struct Form {
    frequency: f64,
    frequency_text: Option<String>,
    length: f64,
    length_text: Option<String>,
    gain: f64,
    edits: usize,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div().w(px(300.0)).child(
                    SliderRow::new(
                        "frequency",
                        "Frequency",
                        self.frequency,
                        SliderSpec::with_unit(0.0, 100_000.0, Unit::HERTZ),
                    )
                    .formula(self.frequency_text.clone())
                    .on_change(cx.bind(|f, e: SliderEdit| {
                        f.edits += 1;
                        e.store(&mut f.frequency, &mut f.frequency_text);
                    })),
                ),
            )
            .child(
                div().w(px(300.0)).child(
                    NumberField::with_unit("length", "", self.length, Unit::METER.milli())
                        .formula(self.length_text.clone())
                        .on_change(cx.bind(|f, e: SliderEdit| {
                            f.edits += 1;
                            e.store(&mut f.length, &mut f.length_text);
                        })),
                ),
            )
            .child(
                div().w(px(300.0)).child(
                    SliderRow::new(
                        "gain",
                        "Gain",
                        self.gain,
                        SliderSpec::new(0.0, 100.0, |v| format!("{v:.1}")),
                    )
                    .on_change(cx.bind_value(|f, v| f.gain = v)),
                ),
            )
            .child(div().w(px(600.0)).child(VariablesPanel::new("variables")))
    }
}

fn form<'a>(
    list: &[(&str, &str, &str)],
    cx: &'a mut TestAppContext,
) -> (Entity<Form>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        variables::change(cx, |v| {
            for (name, value, note) in list {
                v.add(name, value, note).expect(name);
            }
        });
    });
    let kept = Rc::new(RefCell::new(None));
    let keep = kept.clone();
    // gpui-component's root, which binds Tab as it does in an app
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| Form {
            frequency: 100.0,
            frequency_text: None,
            length: 5.0,
            length_text: None,
            gain: 10.0,
            edits: 0,
        });
        *keep.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let view = kept.borrow().clone().expect("the form");
    (view, cx)
}

/// The middle of the element called `label`.
fn center(cx: &mut VisualTestContext, label: &str) -> Point<Pixels> {
    cx.update(|window, _| window.find_by_label(label).bounds().center())
}

fn shown(cx: &mut VisualTestContext, label: &str) -> String {
    cx.update(|window, _| {
        window
            .find_by_label(label)
            .value()
            .unwrap_or_default()
            .to_string()
    })
}

fn press_at(cx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    for click_count in 1..=clicks {
        cx.simulate_event(MouseDownEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count,
        });
    }
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, dx: f32, modifiers: Modifiers) {
    let to = point(from.x + px(dx), from.y);
    cx.simulate_mouse_move(from, None, modifiers);
    cx.simulate_mouse_down(from, MouseButton::Left, modifiers);
    cx.simulate_mouse_move(to, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

/// The slider's readout, at the right end of its label's row.
fn frequency_readout() -> Point<Pixels> {
    point(px(294.0), px(9.0))
}

fn type_into_frequency(cx: &mut VisualTestContext, text: &str) {
    press_at(cx, frequency_readout(), 1);
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn value_of(cx: &mut VisualTestContext, name: &str) -> String {
    cx.update(|_, cx| {
        let all = variables::get(cx);
        all.find(name).expect(name).expression().to_string()
    })
}

fn offered(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::ListBoxOption)
            .iter()
            .filter_map(|e| Some(format!("{} {}", e.label()?, e.value()?)))
            .collect()
    })
}

#[gpui_kit::test]
fn an_expression_sets_a_field_and_locks_its_slider(cx: &mut TestAppContext) {
    let (form, cx) = form(&[], cx);
    type_into_frequency(cx, "=5+2*6");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    form.read_with(cx, |f, _| {
        assert_eq!(f.frequency, 17.0);
        assert_eq!(f.frequency_text.as_deref(), Some("=5+2*6"));
    });
    assert_eq!(shown(cx, "Frequency"), "= 17 Hz");
    let locked = cx.update(|window, _| window.find_by_label("Frequency").disabled());
    assert_eq!(locked, Some(true));

    // neither the rail nor the value drags, and the arrows do not nudge
    let rail = center(cx, "Frequency");
    press_at(cx, rail, 1);
    drag(cx, rail, 40.0, Modifiers::none());
    drag(cx, frequency_readout(), -60.0, Modifiers::none());
    cx.simulate_keystrokes("up");
    assert_eq!(form.read_with(cx, |f, _| (f.frequency, f.edits)), (17.0, 1));

    // a plain number in its place gives the slider back
    type_into_frequency(cx, "2 kHz");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    form.read_with(cx, |f, _| {
        assert_eq!((f.frequency, &f.frequency_text), (2000.0, &None))
    });
    drag(cx, frequency_readout(), 30.0, Modifiers::none());
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 12_000.0);
}

#[gpui_kit::test]
fn a_field_follows_the_variables_it_uses(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("f", "32hz", ""), ("d", "2 cm", "")], cx);
    type_into_frequency(cx, "=f*1000");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 32_000.0);
    let edits = form.read_with(cx, |f, _| f.edits);

    cx.update(|_, cx| {
        let id = variables::get(cx).find("f").unwrap().id();
        variables::change(cx, |v| v.set_expression(id, "0.05 kHz")).unwrap();
    });
    cx.run_until_parked();
    form.read_with(cx, |f, _| {
        assert_eq!(f.frequency, 50_000.0);
        assert_eq!(f.edits, edits + 1, "each change is reported once");
        assert_eq!(f.frequency_text.as_deref(), Some("=f*1000"));
    });

    // a new name reaches the text the app keeps
    cx.update(|_, cx| {
        let id = variables::get(cx).find("f").unwrap().id();
        variables::change(cx, |v| v.rename(id, "drive")).unwrap();
    });
    cx.run_until_parked();
    form.read_with(cx, |f, _| {
        assert_eq!(f.frequency_text.as_deref(), Some("=drive*1000"));
        assert_eq!(f.frequency, 50_000.0);
    });

    // without the variable the field keeps its last value
    cx.update(|_, cx| {
        let id = variables::get(cx).find("drive").unwrap().id();
        variables::change(cx, |v| v.remove(id));
    });
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 50_000.0);
}

#[gpui_kit::test]
fn an_app_that_holds_another_value_is_told_once(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("f", "32 Hz", "")], cx);
    form.update(cx, |f, cx| {
        f.frequency_text = Some("=f".into());
        cx.notify();
    });
    cx.run_until_parked();
    // text the app loaded is worked out when it is drawn
    assert_eq!(form.read_with(cx, |f, _| (f.frequency, f.edits)), (32.0, 1));
    // an undo that puts an old value back beside the same text
    form.update(cx, |f, cx| {
        f.frequency = 7.0;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| (f.frequency, f.edits)), (32.0, 2));
    for _ in 0..3 {
        form.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(form.read_with(cx, |f, _| f.edits), 2);
}

#[gpui_kit::test]
fn a_result_of_another_kind_is_refused_and_the_box_stays(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("d", "2 cm", "")], cx);
    for (text, why) in [
        ("=d", "the result is in cm, and this takes Hz"),
        ("=nothing*2", "nothing is called \"nothing\""),
        ("=2*", "the expression is not finished"),
    ] {
        type_into_frequency(cx, text);
        cx.simulate_keystrokes("escape");
        cx.simulate_keystrokes("escape");
        type_into_frequency(cx, text);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let said = cx.update(|window, _| {
            let alerts = window.find_all_by_role(Role::Alert);
            alerts
                .iter()
                .filter_map(|e| e.label().map(String::from))
                .collect::<Vec<_>>()
        });
        assert_eq!(said, [why]);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
    assert_eq!(
        form.read_with(cx, |f, _| (f.frequency, f.edits)),
        (100.0, 0)
    );
}

#[gpui_kit::test]
fn a_field_that_keeps_no_expression_takes_its_value(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("k", "4", "")], cx);
    let at = center(cx, "Gain");
    // the readout is above the rail, at the right end
    press_at(cx, point(px(294.0), at.y - px(20.0)), 1);
    cx.simulate_input("=k*2.5 + 1");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.gain), 11.0);
    assert_eq!(shown(cx, "Gain"), "11.0");
    let locked = cx.update(|window, _| window.find_by_label("Gain").disabled());
    assert_ne!(locked, Some(true));
}

#[gpui_kit::test]
fn a_chip_takes_an_expression_in_its_own_unit(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("d", "2 cm", "")], cx);
    let at = center(cx, "length");
    press_at(cx, at, 1);
    cx.simulate_input("=d*3");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.length), 60.0);
    assert_eq!(shown(cx, "length"), "= 60 mm");
    drag(cx, at, 50.0, Modifiers::none());
    assert_eq!(form.read_with(cx, |f, _| f.length), 60.0);
}

#[gpui_kit::test]
fn names_are_offered_and_tab_takes_the_first(cx: &mut TestAppContext) {
    let list = [
        ("offset", "1 Hz", ""),
        ("freq", "32 Hz", "Drive"),
        ("free", "5", "Unused"),
    ];
    let (form, cx) = form(&list, cx);
    type_into_frequency(cx, "=2*fr");
    assert_eq!(offered(cx), ["freq 32 Hz", "free 5"]);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(offered(cx).is_empty(), "taking one closes the list");
    // the box is still open and goes on from there
    cx.simulate_input("+offs");
    assert_eq!(offered(cx), ["offset 1 Hz"]);
    cx.simulate_keystrokes("tab enter");
    cx.run_until_parked();
    form.read_with(cx, |f, _| {
        assert_eq!(f.frequency_text.as_deref(), Some("=2*freq+offset"));
        assert_eq!(f.frequency, 65.0);
    });
}

#[gpui_kit::test]
fn the_arrows_move_through_the_offers(cx: &mut TestAppContext) {
    let list = [("freq", "32 Hz", "Drive"), ("free", "5 Hz", "Unused")];
    let (form, cx) = form(&list, cx);
    let chosen = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let all = window.find_all_by_role(Role::ListBoxOption);
            let on = all.iter().find(|e| e.selected() == Some(true));
            on.and_then(|e| e.label().map(String::from))
        })
    };
    type_into_frequency(cx, "=fr");
    assert_eq!(chosen(cx).as_deref(), Some("freq"));
    cx.simulate_keystrokes("down");
    assert_eq!(chosen(cx).as_deref(), Some("free"));
    cx.simulate_keystrokes("down");
    assert_eq!(chosen(cx).as_deref(), Some("freq"), "it goes round");
    cx.simulate_keystrokes("up");
    // once moved, Enter takes it and leaves the box open
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.edits), 0);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 5.0);

    // Escape closes the list first and the box second
    type_into_frequency(cx, "=fr");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(offered(cx).is_empty());
    cx.simulate_input("e");
    assert_eq!(offered(cx).len(), 2, "typing on offers again");
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 5.0);
}

#[gpui_kit::test]
fn a_press_on_an_offer_takes_it(cx: &mut TestAppContext) {
    let list = [("freq", "32 Hz", ""), ("free", "5 Hz", "")];
    let (form, cx) = form(&list, cx);
    type_into_frequency(cx, "=fr");
    let at = center(cx, "free");
    press_at(cx, at, 1);
    assert_eq!(
        form.read_with(cx, |f, _| f.edits),
        0,
        "the box is still open"
    );
    cx.simulate_input("*2");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 10.0);
}

#[gpui_kit::test]
fn a_function_is_offered_with_its_parenthesis(cx: &mut TestAppContext) {
    let (form, cx) = form(&[], cx);
    type_into_frequency(cx, "=sq");
    assert_eq!(offered(cx), ["sqrt sqrt(x)"]);
    cx.simulate_keystrokes("tab");
    cx.simulate_input("81)");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(form.read_with(cx, |f, _| f.frequency), 9.0);
}

#[gpui_kit::test]
fn a_random_value_is_drawn_once(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("k", "1", "")], cx);
    type_into_frequency(cx, "=random(10, 20)*k");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let first = form.read_with(cx, |f, _| f.frequency);
    assert!((10.0..20.0).contains(&first), "{first}");
    cx.update(|_, cx| {
        let id = variables::get(cx).find("k").unwrap().id();
        variables::change(cx, |v| v.set_expression(id, "2")).unwrap();
    });
    cx.run_until_parked();
    assert!((form.read_with(cx, |f, _| f.frequency) - first * 2.0).abs() < 1e-9);
}

#[gpui_kit::test]
fn a_number_in_the_list_drags_like_a_slider(cx: &mut TestAppContext) {
    let (form, cx) = form(&[("f", "32hz", ""), ("g", "f*2", "")], cx);
    form.update(cx, |f, cx| {
        f.frequency_text = Some("=f".into());
        cx.notify();
    });
    cx.run_until_parked();
    let at = center(cx, "f value");
    drag(cx, at, 25.0, Modifiers::none());
    assert_eq!(value_of(cx, "f"), "34.5 Hz");
    assert_eq!(
        form.read_with(cx, |f, _| f.frequency),
        34.5,
        "fields follow"
    );
    assert_eq!(shown(cx, "g value"), "= 69 Hz");
    drag(cx, at, 30.0, Modifiers::shift());
    assert_eq!(value_of(cx, "f"), "34.8 Hz");
    // Option stops at whole numbers here
    drag(cx, at, 21.0, Modifiers::alt());
    assert_eq!(value_of(cx, "f"), "37 Hz");
    drag(cx, at, 5.0, Modifiers::control());
    assert_eq!(value_of(cx, "f"), "42 Hz");

    // the speed is the one the press began with, over a power of ten
    cx.update(|_, cx| {
        let id = variables::get(cx).find("f").unwrap().id();
        variables::change(cx, |v| v.set_expression(id, "95 Hz")).unwrap();
    });
    cx.run_until_parked();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    for dx in [60.0, 100.0, 110.0] {
        let to = point(at.x + px(dx), at.y);
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    }
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(value_of(cx, "f"), "106 Hz");

    // an expression does not drag
    let at = center(cx, "g value");
    drag(cx, at, 40.0, Modifiers::none());
    assert_eq!(value_of(cx, "g"), "f*2");
}

#[gpui_kit::test]
fn a_double_click_opens_a_cell(cx: &mut TestAppContext) {
    let (_, cx) = form(&[("f", "32 Hz", ""), ("g", "f*2", "Twice")], cx);
    let at = center(cx, "f value");
    press_at(cx, at, 1);
    cx.simulate_input("9");
    assert_eq!(value_of(cx, "f"), "32 Hz", "one click opens nothing");
    press_at(cx, at, 2);
    cx.simulate_input("48 Hz");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(value_of(cx, "f"), "48 Hz");
    assert_eq!(shown(cx, "g value"), "= 96 Hz");

    let at = center(cx, "f name");
    press_at(cx, at, 2);
    cx.simulate_input("drive");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(value_of(cx, "g"), "drive*2");

    let at = center(cx, "drive note");
    press_at(cx, at, 2);
    cx.simulate_input("Of the source");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(shown(cx, "drive note"), "Of the source");
}

#[gpui_kit::test]
fn the_list_refuses_circles_and_bad_names(cx: &mut TestAppContext) {
    let (_, cx) = form(&[("a", "1", ""), ("b", "a*2", "")], cx);
    let at = center(cx, "a value");
    press_at(cx, at, 2);
    // without a `=`, names are offered all the same, but not its own
    cx.simulate_input("a");
    assert!(!offered(cx).iter().any(|o| o.starts_with("a ")));
    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input("b+1");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let said = cx.update(|window, _| {
        let alerts = window.find_all_by_role(Role::Alert);
        alerts
            .iter()
            .filter_map(|e| e.label().map(String::from))
            .collect::<Vec<_>>()
    });
    assert_eq!(said, ["circular: a \u{2192} b \u{2192} a"]);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(value_of(cx, "a"), "1");

    let at = center(cx, "a name");
    for bad in ["b", "2x", "a-b", "sin"] {
        press_at(cx, at, 2);
        cx.simulate_input(bad);
        cx.simulate_keystrokes("enter escape");
        cx.run_until_parked();
    }
    assert_eq!(value_of(cx, "a"), "1");
}

#[gpui_kit::test]
fn rows_are_added_and_removed(cx: &mut TestAppContext) {
    let (_, cx) = form(&[], cx);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hear = heard.clone();
    let _kept =
        cx.update(|_, cx| variables::observe(cx, move |v, _| hear.borrow_mut().push(v.to_pref())));
    let at = center(cx, "Add variable");
    press_at(cx, at, 1);
    // its name is open for typing
    cx.simulate_input("depth");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(value_of(cx, "depth"), "0");
    assert_eq!(*heard.borrow(), ["var1=0#", "depth=0#"]);
    let remove = ElementId::NamedChild(std::sync::Arc::new("variables".into()), "remove-0".into());
    cx.update(|window, cx| window.click(remove, cx));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| variables::get(cx).is_empty()));
}

#[gpui_kit::test]
fn the_list_opens_upwards_where_there_is_no_room_below(cx: &mut TestAppContext) {
    let list: Vec<(String, &str, &str)> = (0..24).map(|i| (format!("v{i}"), "1", "")).collect();
    let list: Vec<_> = list.iter().map(|(n, v, d)| (n.as_str(), *v, *d)).collect();
    let (_, cx) = form(&list, cx);
    let row = |cx: &mut VisualTestContext, name: &str| {
        cx.update(|window, _| window.find_by_label(name).bounds())
    };
    // a window that ends just under the last row
    let last = row(cx, "v23 value");
    cx.simulate_resize(size(px(700.0), last.bottom() + px(20.0)));
    cx.run_until_parked();
    let at = center(cx, "v23 value");
    press_at(cx, at, 2);
    cx.simulate_input("v1");
    let rows = cx.update(|window, _| window.find_all_by_role(Role::ListBoxOption));
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().all(|r| r.bounds().bottom() <= last.top()));

    // and under the first one
    cx.simulate_keystrokes("escape escape");
    let first = row(cx, "v0 value");
    press_at(cx, first.center(), 2);
    cx.simulate_input("v1");
    let rows = cx.update(|window, _| window.find_all_by_role(Role::ListBoxOption));
    assert!(rows.iter().all(|r| r.bounds().top() >= first.bottom()));
}
