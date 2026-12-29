//! Keyboard reach, disabled states and eased motion of the controls,
//! driven with simulated keys and presses in a headless window: Tab stops
//! at the buttons and the segmented control, Enter and Space press, the
//! arrows move a choice and nudge an open value, a disabled control takes
//! nothing, and a state change takes [`theme::EASE_S`](crate::theme::EASE_S).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::IconName;
use gpui_kit::test::TestQueryExt;
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

use super::bind::Bind;
use super::focus::Pressable;
use super::motion;
use super::theme;
use super::toolbar::ToolButton;
use super::units::Unit;
use super::widgets::{
    chip_button, icon, icon_button, segment_for_key, ButtonLook, NumberField, Scrub, ScrubPace,
    Segmented, SliderRow, SliderSpec, SplitButton,
};

/// Side of the rows in the benches.
const ROW_W: f32 = 300.0;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx);
    });
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn click(cx: &mut VisualTestContext, p: Point<Pixels>) {
    cx.simulate_mouse_move(p, None, Modifiers::none());
    cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
}

/// Tab, as the window's root runs it: on to the next stop.
fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

/// A key pressed and let go; Enter and Space press on the way up.
fn key(cx: &mut VisualTestContext, name: &'static str) {
    let keystroke = Keystroke::parse(name).expect("a keystroke");
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

fn has_focus(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.focused(cx).is_some())
}

/// A row of buttons, then a segmented control: a chip, a disabled chip,
/// a round icon button, a chip that disables itself once pressed, a
/// toolbar button, and the choice.
struct Buttons {
    presses: Vec<&'static str>,
    choice: u8,
    applied: bool,
}

impl Render for Buttons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let press = |name: &'static str, cx: &mut Context<Self>| {
            let view = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                view.update(cx, |b, cx| {
                    b.presses.push(name);
                    if name == "apply" {
                        b.applied = true;
                    }
                    cx.notify();
                })
            }
        };
        let choose = cx.entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .flex()
                    .child(
                        chip_button("go", "Go", press("go", cx), cx).debug_selector(|| "go".into()),
                    )
                    .child(
                        chip_button("off", "Off", press("off", cx), cx)
                            .debug_selector(|| "off".into())
                            .disabled(true),
                    )
                    .child(
                        icon_button(
                            "round",
                            icon(IconName::Plus),
                            34.0,
                            ButtonLook::Chip,
                            press("round", cx),
                            cx,
                        )
                        .debug_selector(|| "round".into()),
                    )
                    .child(
                        chip_button("apply", "Apply", press("apply", cx), cx)
                            .debug_selector(|| "apply".into())
                            .disabled(self.applied),
                    )
                    .child(
                        ToolButton::new("tool", IconName::Plus)
                            .label("Tool")
                            .on_click(press("tool", cx)),
                    )
                    .child(
                        ToolButton::new("idle", IconName::Plus)
                            .label("Idle")
                            .disabled(true)
                            .on_click(press("idle", cx)),
                    ),
            )
            .child(div().w(px(ROW_W)).debug_selector(|| "choice".into()).child(
                Segmented::new("choice", self.choice, &[(0, "A"), (1, "B"), (2, "C")]).on_change(
                    move |v, _, cx| {
                        choose.update(cx, |b, cx| {
                            b.choice = v;
                            cx.notify();
                        })
                    },
                ),
            ))
    }
}

fn buttons(cx: &mut TestAppContext) -> (Entity<Buttons>, &mut VisualTestContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Buttons {
        presses: Vec::new(),
        choice: 1,
        applied: false,
    });
    cx.run_until_parked();
    (view, cx)
}

fn presses(view: &Entity<Buttons>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |b, _| b.presses.clone())
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
    cx.debug_bounds(selector).expect("drawn").center()
}

#[derive(Default)]
struct MergeActions {
    actions: Vec<&'static str>,
    bottom: bool,
}

impl Render for MergeActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = div().size_full().flex();
        let row = if self.bottom {
            row.items_end()
        } else {
            row.items_start()
        };
        row.child(
            SplitButton::new("off", "Off", cx.press(|v| v.actions.push("off")))
                .item("Other", cx.press(|v| v.actions.push("other")))
                .menu_icon(IconName::Plus)
                .menu_label("Disabled menu")
                .disabled(true),
        )
        .child(
            SplitButton::new("merge", "Merge", cx.press(|v| v.actions.push("merge")))
                .item("Rebase", cx.press(|v| v.actions.push("rebase")))
                .item("Squash", cx.press(|v| v.actions.push("squash"))),
        )
        .child(SplitButton::new(
            "save",
            "Save",
            cx.press(|v| v.actions.push("save")),
        ))
    }
}

fn split_buttons(cx: &mut TestAppContext) -> (Entity<MergeActions>, &mut VisualTestContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| MergeActions::default());
    cx.run_until_parked();
    (view, cx)
}

fn button(cx: &mut VisualTestContext, name: &str) -> gpui_kit::test::ElementSnapshot {
    cx.update(|window, _| window.find_by_label(name))
}

#[gpui_kit::test]
fn split_button_keeps_primary_and_menu_presses_separate(cx: &mut TestAppContext) {
    let (view, cx) = split_buttons(cx);
    let press = |cx: &mut VisualTestContext, name| {
        let at = button(cx, name).bounds().center();
        click(cx, at);
        cx.run_until_parked();
    };
    let menu = "More options for Merge";
    // Both probes sit inside the two-point focus borders.
    let edge = button(cx, "Merge").bounds().right() + px(super::focus::RING_W);
    assert_eq!(
        edge,
        button(cx, menu).bounds().left() - px(super::focus::RING_W)
    );
    press(cx, "Merge");
    assert_eq!(button(cx, menu).expanded(), Some(false));
    press(cx, menu);
    assert_eq!(button(cx, menu).expanded(), Some(true));
    assert_eq!(view.read_with(cx, |v, _| v.actions.clone()), ["merge"]);
    press(cx, "Squash");
    assert_eq!(button(cx, menu).expanded(), Some(false));
    press(cx, "Merge");
    press(cx, menu);
    click(cx, at(30.0, 250.0));
    assert_eq!(button(cx, menu).expanded(), Some(false));
    assert_eq!(
        view.read_with(cx, |v, _| v.actions.clone()),
        ["merge", "squash", "merge"]
    );
}

#[gpui_kit::test]
fn split_button_keeps_the_trigger_clear_at_the_bottom_of_a_window(cx: &mut TestAppContext) {
    let (view, cx) = split_buttons(cx);
    view.update(cx, |v, cx| {
        v.bottom = true;
        cx.notify();
    });
    cx.run_until_parked();
    let trigger = button(cx, "More options for Merge").bounds();
    click(cx, trigger.center());
    cx.run_until_parked();
    assert!(button(cx, "Squash").bounds().bottom() < trigger.top());
    click(cx, trigger.center());
    cx.run_until_parked();
    assert_eq!(button(cx, "More options for Merge").expanded(), Some(false));
    assert!(view.read_with(cx, |v, _| v.actions.is_empty()));
}

#[gpui_kit::test]
fn split_button_tab_order_and_menu_keys(cx: &mut TestAppContext) {
    let (view, cx) = split_buttons(cx);
    for name in ["Off", "Disabled menu"] {
        let half = button(cx, name);
        assert_eq!(half.disabled(), Some(true));
        click(cx, half.bounds().center());
    }
    assert_eq!(button(cx, "Disabled menu").expanded(), Some(false));
    tab(cx);
    key(cx, "space");
    tab(cx);
    key(cx, "enter");
    let menu = "More options for Merge";
    assert_eq!(button(cx, menu).expanded(), Some(true));
    key(cx, "escape");
    assert_eq!(button(cx, menu).expanded(), Some(false));
    key(cx, "space");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(button(cx, menu).expanded(), Some(false));
    tab(cx);
    key(cx, "enter");
    // Save has no alternatives, so the next stop wraps back to Merge.
    tab(cx);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.actions.clone()),
        ["merge", "rebase", "save", "merge"]
    );
}

#[gpui_kit::test]
fn tab_stops_at_each_button_and_enter_or_space_presses_it(cx: &mut TestAppContext) {
    let (view, cx) = buttons(cx);
    tab(cx);
    key(cx, "enter");
    assert_eq!(presses(&view, cx), ["go"]);
    // the disabled chip is passed by
    tab(cx);
    key(cx, "space");
    assert_eq!(presses(&view, cx), ["go", "round"]);
    // another key in between is not a press
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").expect("a keystroke"),
        is_held: false,
        prefer_character_input: false,
    });
    key(cx, "a");
    assert_eq!(presses(&view, cx), ["go", "round"]);

    tab(cx);
    key(cx, "enter");
    tab(cx);
    key(cx, "space");
    assert_eq!(presses(&view, cx), ["go", "round", "apply", "tool"]);
    // the disabled toolbar button is passed by: next is the choice, whose
    // Enter presses nothing
    tab(cx);
    key(cx, "enter");
    assert_eq!(presses(&view, cx).len(), 4);
    // and the order wraps to the first button
    tab(cx);
    key(cx, "enter");
    assert_eq!(presses(&view, cx).last(), Some(&"go"));
}

#[gpui_kit::test]
fn a_press_with_the_mouse_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (view, cx) = buttons(cx);
    for name in ["go", "round"] {
        let p = center(cx, name);
        click(cx, p);
    }
    let tool = center(cx, "tool:Tool");
    click(cx, tool);
    let choice = cx.debug_bounds("choice").expect("drawn");
    click(cx, point(choice.right() - px(20.0), choice.center().y));
    assert_eq!(presses(&view, cx), ["go", "round", "tool"]);
    assert_eq!(view.read_with(cx, |b, _| b.choice), 2);
    assert!(!has_focus(cx), "no press took the keyboard");
}

#[gpui_kit::test]
fn a_disabled_button_takes_no_press(cx: &mut TestAppContext) {
    let (view, cx) = buttons(cx);
    let off = center(cx, "off");
    click(cx, off);
    let idle = center(cx, "tool:Idle");
    click(cx, idle);
    assert!(presses(&view, cx).is_empty());

    // a button that switches itself off under the keyboard: the focus
    // is still on it, and Enter does nothing more
    tab(cx);
    tab(cx);
    tab(cx);
    key(cx, "enter");
    assert_eq!(presses(&view, cx), ["apply"]);
    key(cx, "enter");
    key(cx, "space");
    let apply = center(cx, "apply");
    click(cx, apply);
    assert_eq!(presses(&view, cx), ["apply"]);
}

#[gpui_kit::test]
fn the_arrow_keys_move_a_segmented_choice(cx: &mut TestAppContext) {
    let (view, cx) = buttons(cx);
    let choice = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.choice);
    // go, round, apply, tool, then the choice
    for _ in 0..5 {
        tab(cx);
    }
    key(cx, "right");
    assert_eq!(choice(cx), 2);
    key(cx, "right");
    assert_eq!(choice(cx), 2, "the end does not wrap");
    key(cx, "home");
    assert_eq!(choice(cx), 0);
    key(cx, "up");
    assert_eq!(choice(cx), 0);
    key(cx, "down");
    assert_eq!(choice(cx), 1);
    key(cx, "end");
    assert_eq!(choice(cx), 2);
    key(cx, "left");
    assert_eq!(choice(cx), 1);
    // a held modifier leaves the key to the app
    key(cx, "cmd-left");
    assert_eq!(choice(cx), 1);
}

#[test]
fn segment_keys_stop_at_the_ends_and_enter_from_their_own() {
    assert_eq!(segment_for_key("right", Some(0), 3), Some(1));
    assert_eq!(segment_for_key("down", Some(2), 3), None);
    assert_eq!(segment_for_key("left", Some(0), 3), None);
    assert_eq!(segment_for_key("end", Some(0), 3), Some(2));
    assert_eq!(segment_for_key("home", Some(0), 3), None);
    // nothing chosen yet
    assert_eq!(segment_for_key("right", None, 3), Some(0));
    assert_eq!(segment_for_key("left", None, 3), Some(2));
    assert_eq!(segment_for_key("x", Some(1), 3), None);
    assert_eq!(segment_for_key("right", None, 0), None);
}

#[test]
fn a_nudge_always_lands_somewhere_new() {
    let n = ScrubPace::Normal;
    // a slider's range in SCRUB_SPAN_PT points: three points are a hundredth
    let free = Scrub::for_slider(&SliderSpec::new(0.0, 300.0, |v| v.to_string()));
    assert!((free.nudged(100.0, 1.0, n, 3.0) - 103.0).abs() < 1e-9);
    assert!((free.nudged(100.0, -1.0, ScrubPace::Fine, 3.0) - 99.7).abs() < 1e-9);
    assert!((free.nudged(100.0, 1.0, ScrubPace::Coarse, 3.0) - 130.0).abs() < 1e-9);
    assert_eq!(free.nudged(299.0, 1.0, n, 3.0), 300.0, "stops at the bound");

    // stepped: one step, however fine, and ten coarse
    let stepped = Scrub::linear(0.5, 0.0, 10.0).with_step(Some(0.5));
    assert_eq!(stepped.nudged(2.0, 1.0, n, 1.0), 2.5);
    assert_eq!(stepped.nudged(2.0, 1.0, ScrubPace::Fine, 1.0), 2.5);
    assert_eq!(stepped.nudged(2.0, 1.0, ScrubPace::Coarse, 1.0), 7.0);
    // from between steps, the nearest step that way
    assert_eq!(stepped.nudged(1.75, 1.0, n, 1.0), 2.0);
    assert_eq!(stepped.nudged(1.75, -1.0, n, 1.0), 1.5);

    // a coarse press on an angle goes to the next multiple of its snap
    let angle = Scrub::linear(1.0, -360.0, 360.0)
        .with_step(Some(1.0))
        .with_coarse_snap(Some(45.0));
    assert_eq!(angle.nudged(10.0, 1.0, ScrubPace::Coarse, 1.0), 45.0);
    assert_eq!(angle.nudged(10.0, -1.0, ScrubPace::Coarse, 1.0), 0.0);
    assert_eq!(angle.nudged(45.0, 1.0, ScrubPace::Coarse, 1.0), 90.0);
    assert_eq!(angle.nudged(10.0, 1.0, n, 1.0), 11.0);
}

/// Top of the chip and of the disabled rows.
const CHIP_TOP: f32 = 100.0;
const OFF_TOP: f32 = 200.0;

/// A slider (0..300), a stepped chip, and a disabled copy of each.
struct Values {
    slider: f64,
    chip: f64,
    off: f64,
}

impl Render for Values {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (to_slider, to_chip) = (cx.entity(), cx.entity());
        let (to_off, to_off_chip) = (cx.entity(), cx.entity());
        let spec = || SliderSpec::new(0.0, 300.0, |v| format!("{v:.0}"));
        div()
            .size_full()
            .relative()
            .child(div().absolute().top_0().left_0().w(px(ROW_W)).child(
                SliderRow::new("level", "Level", self.slider, spec()).on_change(move |e, _, cx| {
                    to_slider.update(cx, |b, cx| {
                        b.slider = e.value;
                        cx.notify();
                    })
                }),
            ))
            .child(
                div()
                    .absolute()
                    .top(px(CHIP_TOP))
                    .left_0()
                    .w(px(ROW_W))
                    .child(
                        NumberField::new("chip", "x", self.chip, |v| format!("{v:.1}"))
                            .step(0.5)
                            .on_change(move |e, _, cx| {
                                to_chip.update(cx, |b, cx| {
                                    b.chip = e.value;
                                    cx.notify();
                                })
                            }),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(OFF_TOP))
                    .left_0()
                    .w(px(ROW_W))
                    .child(
                        SliderRow::new("off-level", "Off", self.off, spec())
                            .disabled(true)
                            .on_change(move |e, _, cx| {
                                to_off.update(cx, |b, cx| {
                                    b.off = e.value;
                                    cx.notify();
                                })
                            }),
                    )
                    .child(
                        NumberField::new("off-chip", "y", self.off, |v| format!("{v:.1}"))
                            .disabled(true)
                            .on_change(move |e, _, cx| {
                                to_off_chip.update(cx, |b, cx| {
                                    b.off = e.value;
                                    cx.notify();
                                })
                            }),
                    ),
            )
    }
}

fn values(cx: &mut TestAppContext) -> (Entity<Values>, &mut VisualTestContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Values {
        slider: 100.0,
        chip: 10.0,
        off: 50.0,
    });
    cx.run_until_parked();
    (view, cx)
}

/// The slider's readout ends at the row's right edge; the chip fills its row.
fn readout() -> Point<Pixels> {
    at(ROW_W - 6.0, 9.0)
}
fn chip() -> Point<Pixels> {
    at(ROW_W / 2.0, CHIP_TOP + 13.0)
}

#[gpui_kit::test]
fn up_and_down_nudge_an_open_value(cx: &mut TestAppContext) {
    let (view, cx) = values(cx);
    let slider = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.slider);
    click(cx, readout());
    cx.simulate_keystrokes("up");
    assert_eq!(slider(cx), 103.0, "a hundredth of the range");
    cx.simulate_keystrokes("down down");
    assert_eq!(slider(cx), 97.0);
    cx.simulate_keystrokes("shift-up");
    assert!((slider(cx) - 97.3).abs() < 1e-9, "shift is a tenth");
    cx.simulate_keystrokes("cmd-up");
    assert!((slider(cx) - 127.3).abs() < 1e-9, "cmd is ten times");
    cx.simulate_keystrokes("ctrl-down");
    assert!((slider(cx) - 97.3).abs() < 1e-9, "and so is ctrl");
    // a Mac's text box binds Cmd+Up and Cmd+Down and their Shift forms
    // to moving and selecting; they nudge all the same, and Shift is fine
    #[cfg(target_os = "macos")]
    {
        cx.simulate_keystrokes("cmd-shift-up");
        assert!((slider(cx) - 97.6).abs() < 1e-9, "shift wins over cmd");
        cx.simulate_keystrokes("cmd-shift-down");
        assert!((slider(cx) - 97.3).abs() < 1e-9);
        cx.simulate_keystrokes("cmd-down cmd-up");
        assert!((slider(cx) - 97.3).abs() < 1e-9, "cmd-down is coarse too");
    }

    // the box shows the nudged value, selected: typing replaces it
    cx.simulate_input("42");
    assert!(
        (slider(cx) - 97.3).abs() < 1e-9,
        "typing alone applies nothing"
    );
    // an arrow applies what was typed, then moves on from it
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert_eq!(slider(cx), 45.0);
    cx.simulate_keystrokes("up");
    assert_eq!(slider(cx), 48.0);
    // the box is still open; Enter closes it on the value it shows
    cx.simulate_keystrokes("enter");
    assert_eq!(slider(cx), 48.0);

    // text that will not parse stays to be fixed, and nothing moves
    click(cx, readout());
    cx.simulate_input("abc");
    cx.simulate_keystrokes("up");
    assert_eq!(slider(cx), 48.0);
    assert!(has_focus(cx));
    cx.simulate_keystrokes("escape");

    // a stepped chip moves by its step, ten steps coarse
    let chip_value = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.chip);
    click(cx, chip());
    cx.simulate_keystrokes("up up down");
    assert_eq!(chip_value(cx), 10.5);
    cx.simulate_keystrokes("shift-up");
    assert_eq!(chip_value(cx), 11.0);
    cx.simulate_keystrokes("cmd-down");
    assert_eq!(chip_value(cx), 6.0);
    // Tab still commits and opens the next field
    cx.simulate_keystrokes("escape");
    click(cx, readout());
    cx.simulate_keystrokes("up tab up");
    assert_eq!(slider(cx), 51.0);
    assert_eq!(chip_value(cx), 6.5);
}

#[gpui_kit::test]
fn enter_or_escape_leaves_the_keyboard_on_the_field(cx: &mut TestAppContext) {
    let (view, cx) = values(cx);
    let slider = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.slider);
    let chip_value = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.chip);
    click(cx, readout());
    cx.simulate_input("42");
    cx.simulate_keystrokes("enter");
    assert_eq!(slider(cx), 42.0);
    assert!(has_focus(cx), "the closed field kept the keyboard");
    // closed, it takes no typing, but the arrows nudge it
    cx.simulate_input("9");
    assert_eq!(slider(cx), 42.0);
    cx.simulate_keystrokes("up up");
    assert_eq!(slider(cx), 48.0);
    // Enter opens it again
    cx.simulate_keystrokes("enter");
    cx.simulate_input("7");
    cx.simulate_keystrokes("enter");
    assert_eq!(slider(cx), 7.0);

    // Tab goes on from it to the chip, which opens
    tab(cx);
    cx.simulate_input("3");
    cx.simulate_keystrokes("enter");
    assert_eq!(chip_value(cx), 3.0);
    // Escape closes the chip without applying, and Shift-Tab goes back
    cx.simulate_keystrokes("enter");
    cx.simulate_input("99");
    cx.simulate_keystrokes("escape");
    assert_eq!(chip_value(cx), 3.0);
    cx.update(|window, cx| window.focus_prev(cx));
    cx.run_until_parked();
    cx.simulate_input("8");
    cx.simulate_keystrokes("enter");
    assert_eq!(slider(cx), 8.0);
    assert_eq!(chip_value(cx), 3.0);

    // coming back to a field by Tab opens it as before
    tab(cx);
    cx.simulate_input("5");
    cx.simulate_keystrokes("enter");
    assert_eq!(chip_value(cx), 5.0);
}

#[gpui_kit::test]
fn disabled_values_take_no_drag_click_or_tab(cx: &mut TestAppContext) {
    let (view, cx) = values(cx);
    let off = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.off);
    // the rail, the readout and the chip under them
    for p in [
        at(250.0, OFF_TOP + 30.0),
        at(ROW_W - 6.0, OFF_TOP + 9.0),
        at(ROW_W / 2.0, OFF_TOP + 53.0),
    ] {
        click(cx, p);
        cx.simulate_input("7");
        cx.simulate_keystrokes("enter");
        cx.simulate_mouse_move(p, None, Modifiers::none());
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
        let to = point(p.x - px(60.0), p.y);
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    }
    assert_eq!(off(cx), 50.0);
    assert!(!has_focus(cx));

    // Tab from the chip (the last enabled field) wraps to the slider
    click(cx, chip());
    cx.simulate_keystrokes("tab");
    cx.simulate_input("5");
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |b, _| b.slider), 5.0);
    assert_eq!(off(cx), 50.0);
}

/// A slider whose model is a fraction and whose field shows percent.
struct Share {
    share: f64,
}

impl Render for Share {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div().w(px(ROW_W)).child(
            SliderRow::new(
                "share",
                "Share",
                self.share,
                SliderSpec::with_unit(0.0, 1.0, Unit::FRACTION_AS_PERCENT),
            )
            .on_change(move |e, _, cx| {
                view.update(cx, |b, cx| {
                    b.share = e.value;
                    cx.notify();
                })
            }),
        )
    }
}

#[gpui_kit::test]
fn a_nudged_value_reads_back_in_its_unit(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Share { share: 0.25 });
    cx.run_until_parked();
    let share = |cx: &mut VisualTestContext| view.read_with(cx, |b, _| b.share);
    click(cx, readout());
    cx.simulate_keystrokes("up");
    assert!((share(cx) - 0.26).abs() < 1e-9, "a hundredth of the range");
    // the box holds the nudged value as the field writes it (26 percent,
    // not the model's 0.26), so Enter keeps it
    cx.simulate_keystrokes("enter");
    assert!((share(cx) - 0.26).abs() < 1e-9, "{}", share(cx));
    // and so does typing over it without a unit
    cx.simulate_keystrokes("enter");
    cx.simulate_input("40");
    cx.simulate_keystrokes("up enter");
    assert!((share(cx) - 0.41).abs() < 1e-9, "{}", share(cx));
}

/// Draws a number eased toward `target` and keeps what it drew.
struct Eased {
    target: f32,
    drawn: Rc<Cell<f32>>,
}

impl Render for Eased {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn
            .set(motion::eased("number", self.target, window, cx));
        div().size_full()
    }
}

#[gpui_kit::test]
fn a_state_change_takes_the_ease_time(cx: &mut TestAppContext) {
    start(cx);
    let drawn = Rc::new(Cell::new(-1.0));
    let (view, cx) = cx.add_window_view({
        let drawn = drawn.clone();
        |_, _| Eased { target: 0.0, drawn }
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        drawn.get()
    };
    let wait = |cx: &mut VisualTestContext, part: f32| {
        cx.executor()
            .advance_clock(Duration::from_secs_f32(theme::EASE_S * part));
    };
    assert_eq!(draw(cx), 0.0, "it starts at its target");

    view.update(cx, |e, cx| {
        e.target = 1.0;
        cx.notify();
    });
    assert_eq!(draw(cx), 0.0, "the change begins where it was");
    wait(cx, 0.5);
    let mid = draw(cx);
    assert!(mid > 0.5 && mid < 1.0, "on its way: {mid}");
    wait(cx, 0.6);
    assert_eq!(draw(cx), 1.0);

    // with less motion asked for, a change lands at once
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |e, cx| {
        e.target = 0.0;
        cx.notify();
    });
    assert_eq!(draw(cx), 0.0);
    cx.update(|_, cx| cx.set_reduce_motion(false));
}
