//! Debug mode: the marks on the controls as gpui-kit's tests and driver
//! find them, the dump and the overlay, in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test debug
//! ```

use gpui_glass::debug::{self, Mark, Marked};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

/// The dump, read from outside the window: gpui lends a window out while
/// it updates it, and a lent window is not in the dump.
fn dump(cx: &mut VisualTestContext) -> String {
    cx.cx.update(debug::dump_json)
}

/// A control of an app's own: a box that counts its presses.
struct Counter {
    presses: u32,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        debug::record(cx, "presses", self.presses);
        gpui_glass::app::root(cx).child(
            div()
                .id("count")
                .absolute()
                .left(px(40.0))
                .top(px(30.0))
                .w(px(120.0))
                .h(px(40.0))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.presses += 1;
                    cx.notify();
                }))
                .mark(
                    Mark::button("Count")
                        .value(self.presses.to_string())
                        .numeric(self.presses as f64),
                ),
        )
    }
}

#[gpui_kit::test]
fn a_mark_is_found_by_label_and_a_press_on_it_reaches_the_element(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Counter { presses: 0 });
    cx.run_until_parked();

    let found = cx.update(|window, _| window.find_by_label("Count"));
    assert_eq!(found.role(), Some(Role::Button));
    assert_eq!(found.value(), Some("0"));
    assert_eq!(
        found.bounds(),
        Bounds::new(point(px(40.0), px(30.0)), size(px(120.0), px(40.0))),
        "the mark covers the element it is attached to"
    );
    assert!(found.visible());
    assert_eq!(found.disabled(), None);

    // the mark takes the id of its element, and a press at its center is
    // a press on the element under it
    cx.update(|window, cx| window.click("count", cx));
    cx.update(|window, cx| window.click("count", cx));
    assert_eq!(view.read_with(cx, |v, _| v.presses), 2);
    let found = cx.update(|window, _| window.find_by_label("Count"));
    assert_eq!(found.value(), Some("2"));
    assert_eq!(found.numeric_value(), Some(2.0));
}

#[gpui_kit::test]
fn the_dump_lists_the_marked_elements_and_the_recorded_state(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        assert!(!debug::enabled(cx));
        // off: nothing is kept
        debug::record(cx, "early", 1);
        debug::enable(cx, None);
        assert!(debug::enabled(cx));
        debug::record(cx, "note", "a \"quoted\" word");
    });
    let (_, cx) = cx.add_window_view(|_, _| Counter { presses: 3 });
    cx.run_until_parked();

    let json = dump(cx);
    assert!(
        json.contains(r#""state": {"note": "a \"quoted\" word", "presses": "3"}"#),
        "{json}"
    );
    assert!(!json.contains("early"), "{json}");
    let line = json
        .lines()
        .find(|line| line.contains(r#""label": "Count""#))
        .unwrap_or_else(|| panic!("no element line in {json}"));
    for part in [
        r#""n": 0"#,
        r#""id": "count""#,
        r#""role": "button""#,
        r#""value": "3""#,
        r#""numeric": 3"#,
        r#""bounds": {"x": 40, "y": 30, "width": 120, "height": 40}"#,
        r#""visible": true"#,
    ] {
        assert!(line.contains(part), "{part} is not in {line}");
    }

    cx.update(|_, cx| debug::forget(cx, "note"));
    let json = dump(cx);
    assert!(json.contains(r#""state": {"presses": "3"}"#), "{json}");
}

#[gpui_kit::test]
fn the_dump_key_writes_the_file_and_the_overlay_key_toggles(cx: &mut TestAppContext) {
    start(cx);
    let dir = std::env::temp_dir().join(format!("glass-debug-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("state.json");
    cx.update(|cx| debug::enable(cx, Some(file.clone())));
    let (_, cx) = cx.add_window_view(|_, _| Counter { presses: 7 });
    cx.run_until_parked();

    cx.simulate_keystrokes(debug::DUMP_KEY);
    let written = std::fs::read_to_string(&file).expect("the dump key writes the file");
    assert!(written.contains(r#""presses": "7""#), "{written}");
    assert!(written.contains(r#""label": "Count""#), "{written}");
    assert!(!dir.join("state.json.part").exists());

    assert!(!cx.update(|_, cx| debug::overlay_shown(cx)));
    cx.simulate_keystrokes(debug::OVERLAY_KEY);
    assert!(cx.update(|_, cx| debug::overlay_shown(cx)));
    // a frame with the overlay in it draws, and the element is still there
    cx.run_until_parked();
    cx.update(|window, cx| window.click("count", cx));
    assert!(dump(cx).contains(r#""presses": "8""#));
    cx.simulate_keystrokes(debug::OVERLAY_KEY);
    assert!(!cx.update(|_, cx| debug::overlay_shown(cx)));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[gpui_kit::test]
fn without_a_file_the_dump_is_an_error_and_off_is_quiet(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        assert!(debug::dump(cx).is_err(), "debug mode is off");
        debug::set_overlay(cx, true);
        assert!(!debug::overlay_shown(cx), "off: no overlay");
        assert!(debug::overlay(cx).is_none());
        debug::enable(cx, None);
        let e = debug::dump(cx).expect_err("no file was given");
        assert!(e.to_string().contains(debug::DUMP_ENV), "{e}");
    });
}

/// The crate's own controls in one panel, with the values they change.
struct Controls {
    presses: u32,
    muted: bool,
    volume: f64,
    side: u8,
    x: f64,
    blend: usize,
    open: bool,
    tool: u8,
}

impl Controls {
    fn new() -> Self {
        Controls {
            presses: 0,
            muted: false,
            volume: 0.25,
            side: 0,
            x: 12.5,
            blend: 1,
            open: true,
            tool: 0,
        }
    }
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_glass::prelude::{
            Bind, GlassPanel, NumberField, Pressable, Segmented, SliderRow, SliderSpec, ToolButton,
            Toolbar,
        };
        use gpui_glass::{controls, widgets};

        let blends = ["Normal".to_string(), "Multiply".to_string()];
        let body = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::chip_button(
                "apply",
                "Apply",
                cx.press(|view: &mut Self| view.presses += 1),
                cx,
            ))
            .child(widgets::chip_button("locked", "Locked", |_, _| {}, cx).disabled(true))
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                cx.bind(|view: &mut Self, on| view.muted = on),
                cx,
            ))
            .child(
                SliderRow::new(
                    "volume",
                    "Volume",
                    self.volume,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|view: &mut Self, v| view.volume = v)),
            )
            .child(
                Segmented::new("side", self.side, &[(0, "Left"), (1, "Right")])
                    .on_change(cx.bind(|view: &mut Self, side| view.side = side)),
            )
            .child(NumberField::new("x", "x", self.x, |v| format!("{v:.1}")))
            .child(widgets::choice_row(
                "blend",
                "Blend",
                self.blend,
                &blends,
                cx.bind(|view: &mut Self, i| view.blend = i),
                cx,
            ))
            .child(
                controls::Collapsing::new("more", "More")
                    .open(self.open)
                    .on_toggle(cx.bind(|view: &mut Self, open| view.open = open))
                    .child(controls::progress_row("load", "Loading", 0.4)),
            );
        gpui_glass::app::root(cx)
            .child(
                div()
                    .absolute()
                    .left(px(20.0))
                    .top(px(60.0))
                    .child(GlassPanel::<()>::new("sound", 260.0, "Sound").body(body)),
            )
            .child(
                Toolbar::new("tools")
                    .tool(
                        ToolButton::new("select", gpui_kit::component::IconName::Plus)
                            .label("Select")
                            .selected(self.tool == 0)
                            .on_click(cx.press(|view: &mut Self| view.tool = 0)),
                    )
                    .tool(
                        ToolButton::new("move", gpui_kit::component::IconName::Minus)
                            .selected(self.tool == 1)
                            .on_click(cx.press(|view: &mut Self| view.tool = 1)),
                    ),
            )
    }
}

/// The one element with `label` in the window's last frame.
fn labeled(cx: &mut VisualTestContext, label: &str) -> gpui_kit::test::ElementSnapshot {
    cx.update(|window, _| window.find_by_label(label))
}

/// Press the middle of the one element with `label`.
fn press(cx: &mut VisualTestContext, label: &str) {
    let at = labeled(cx, label).bounds().center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_controls_say_what_they_are_and_what_they_show(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Controls::new());
    cx.run_until_parked();

    for (label, role) in [
        ("Sound", Role::Group),
        ("Apply", Role::Button),
        ("Locked", Role::Button),
        ("Muted", Role::Switch),
        ("Volume", Role::Slider),
        ("Left", Role::RadioButton),
        ("Right", Role::RadioButton),
        ("x", Role::SpinButton),
        ("Blend", Role::ComboBox),
        ("More", Role::Button),
        ("Loading", Role::ProgressIndicator),
        ("tools", Role::Toolbar),
        ("Select", Role::Button),
        // a tool without a label goes by its id
        ("move", Role::Button),
    ] {
        let found = labeled(cx, label);
        assert_eq!(found.role(), Some(role), "{label}");
        assert!(found.visible(), "{label} is in view");
    }

    assert_eq!(labeled(cx, "Sound").expanded(), Some(true));
    assert_eq!(labeled(cx, "Muted").checked(), Some(false));
    let volume = labeled(cx, "Volume");
    assert_eq!(volume.value(), Some("25%"));
    assert_eq!(volume.numeric_value(), Some(0.25));
    assert_eq!(labeled(cx, "Left").selected(), Some(true));
    assert_eq!(labeled(cx, "Right").selected(), Some(false));
    let x = labeled(cx, "x");
    assert_eq!((x.value(), x.numeric_value()), (Some("x 12.5"), Some(12.5)));
    assert_eq!(labeled(cx, "Blend").value(), Some("Multiply"));
    assert_eq!(labeled(cx, "More").expanded(), Some(true));
    let loading = labeled(cx, "Loading");
    assert_eq!(loading.value(), Some("40 %"));
    assert_eq!(labeled(cx, "Select").selected(), Some(true));
    assert_eq!(labeled(cx, "move").selected(), Some(false));

    // a control switched off holds an element that says so, named after it
    let off = cx.update(|window, _| {
        window.find(ElementId::NamedChild(
            std::sync::Arc::new("locked".into()),
            "disabled".into(),
        ))
    });
    assert_eq!(off.disabled(), Some(true));
    assert_eq!(
        off.path().last().map(ToString::to_string).as_deref(),
        Some("locked-disabled"),
        "as the driver's `id:` selector spells it"
    );
    let on = cx.update(|window, _| {
        window.try_find(ElementId::NamedChild(
            std::sync::Arc::new("apply".into()),
            "disabled".into(),
        ))
    });
    assert!(on.is_none(), "a control that is on holds none");
}

#[gpui_kit::test]
fn a_press_on_a_mark_works_the_control_and_the_mark_follows(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Controls::new());
    cx.run_until_parked();

    press(cx, "Apply");
    press(cx, "Apply");
    press(cx, "Locked");
    assert_eq!(view.read_with(cx, |v, _| v.presses), 2);

    press(cx, "Muted");
    assert!(view.read_with(cx, |v, _| v.muted));
    assert_eq!(labeled(cx, "Muted").checked(), Some(true));

    // the middle of the rail is the middle of the range
    press(cx, "Volume");
    let volume = view.read_with(cx, |v, _| v.volume);
    assert!((volume - 0.5).abs() < 0.02, "{volume}");
    assert_eq!(labeled(cx, "Volume").value(), Some("50%"));

    press(cx, "Right");
    assert_eq!(view.read_with(cx, |v, _| v.side), 1);
    assert_eq!(labeled(cx, "Right").selected(), Some(true));
    assert_eq!(labeled(cx, "Left").selected(), Some(false));

    press(cx, "move");
    assert_eq!(view.read_with(cx, |v, _| v.tool), 1);
    assert_eq!(labeled(cx, "move").selected(), Some(true));

    press(cx, "More");
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(labeled(cx, "More").expanded(), Some(false));
}
