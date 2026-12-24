//! The density and the interface scale, measured on the crate's rows in
//! gpui's headless windows: every control is as tall as the metrics say,
//! at either density and at any scale.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test density
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use gpui_glass::controls;
use gpui_glass::feedback::{self, Tone};
use gpui_glass::focus::RING_W;
use gpui_glass::gradient::{gradient_bar, Gradient, GradientPreset};
use gpui_glass::icons::Glyph;
use gpui_glass::player::{Peaks, Player, PLAYER_PLAY, PLAYER_STOP, PLAYER_WAVE};
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel, DENSITY_SWITCH};
use gpui_glass::theme::{self, Density, Metrics, Sizes};
use gpui_glass::toolbar::{self, ToolButton, Toolbar, TOOLBAR_HEIGHT};
use gpui_glass::widgets::{self, NumberField, Segmented, SliderRow, SliderSpec};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        settings::init(cx, InterfaceSettings::default());
    });
}

/// `element` under a name the test can measure.
fn named(name: &'static str, element: impl IntoElement) -> Div {
    div()
        .debug_selector(move || name.to_string())
        .child(element)
}

/// One of each row, each under its own name.
struct Rows;

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = ["Low".to_string(), "High".to_string()];
        div()
            .w(px(320.0))
            .flex()
            .flex_col()
            .child(named(
                "switch",
                widgets::switch_row("switch", "Enabled", true, |_, _, _| {}, cx),
            ))
            .child(named(
                "checkbox",
                controls::checkbox_row("checkbox", "Grid", true, |_, _, _| {}, cx),
            ))
            .child(named(
                "slider",
                SliderRow::new(
                    "slider",
                    "Level",
                    0.5,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
                ),
            ))
            .child(named(
                "chip",
                NumberField::new("chip", "x", 1.5, |v| format!("{v:.1}")),
            ))
            .child(named(
                "segments",
                Segmented::new("segments", 0, &[(0, "A"), (1, "B")]),
            ))
            .child(named(
                "tall-segments",
                Segmented::new("tall-segments", 0, &[(0, "A"), (1, "B")]).height(36.0),
            ))
            .child(named(
                "dropdown",
                widgets::dropdown("dropdown", 0, &options, |_, _, _| {}, cx),
            ))
            .child(named(
                "button",
                div()
                    .flex()
                    .child(widgets::chip_button("button", "Apply", |_, _| {}, cx)),
            ))
            .child(named(
                "tool",
                div().flex().child(widgets::tool_button(
                    "tool",
                    Glyph::Pointer,
                    false,
                    |_, _| {},
                    cx,
                )),
            ))
            .child(named(
                "round",
                div().flex().child(widgets::icon_button(
                    "round",
                    Glyph::Plus,
                    44.0,
                    widgets::ButtonLook::Chip,
                    |_, _| {},
                    cx,
                )),
            ))
    }
}

/// The height the row named `name` was drawn at.
fn height(cx: &mut VisualTestContext, name: &'static str) -> Pixels {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was drawn"))
        .size
        .height
}

/// Every row's height against the sizes it should be drawn from.
fn check_rows(cx: &mut VisualTestContext, s: Sizes, scale: f32, what: &str) {
    assert_eq!(height(cx, "switch"), s.row_h, "{what}: switch row");
    assert_eq!(height(cx, "checkbox"), s.row_h, "{what}: checkbox row");
    assert_eq!(
        height(cx, "slider"),
        s.label_h + s.space_xxs + s.rail_h,
        "{what}: slider row"
    );
    assert_eq!(height(cx, "chip"), s.field_h, "{what}: number chip");
    // the segments sit inside the focus ring's border, as wide at any size
    assert_eq!(
        height(cx, "segments"),
        s.segment_h + px(2.0 * RING_W),
        "{what}: segmented control"
    );
    // a height the caller names follows the scale, not the density
    assert_eq!(
        height(cx, "tall-segments"),
        px((36.0 * scale).round()) + px(2.0 * RING_W),
        "{what}: segmented control with its own height"
    );
    assert_eq!(height(cx, "dropdown"), s.control_h, "{what}: dropdown");
    assert_eq!(height(cx, "button"), s.button_h, "{what}: text button");
    assert_eq!(height(cx, "tool"), s.control_h, "{what}: tool button");
    assert_eq!(
        height(cx, "round"),
        px((44.0 * scale).round()),
        "{what}: round button"
    );
}

#[gpui_kit::test]
fn rows_are_as_tall_as_the_metrics_at_every_density_and_scale(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Rows);
    cx.run_until_parked();
    // the design, to the point
    check_rows(cx, Metrics::COMFORTABLE.at(1.0), 1.0, "comfortable 100%");
    assert_eq!(height(cx, "switch"), px(30.0));
    assert_eq!(height(cx, "chip"), px(26.0));
    assert_eq!(height(cx, "dropdown"), px(34.0));

    for density in Density::ALL {
        for scale in [0.75, 1.0, 1.1, 1.5, 2.0] {
            cx.update(|_, cx| {
                settings::change(cx, |s| {
                    s.density = density;
                    s.scale = scale;
                })
            });
            cx.run_until_parked();
            let what = format!("{} {:.0}%", density.label(), scale * 100.0);
            let sizes = cx.update(|_, cx| theme::sizes(cx));
            assert_eq!(sizes, density.metrics().at(scale), "{what}");
            check_rows(cx, sizes, scale, &what);
        }
    }
    // compact rows are shorter, and a larger scale makes them taller
    assert!(Metrics::COMPACT.at(1.0).row_h < Metrics::COMFORTABLE.at(1.0).row_h);
    assert!(Metrics::COMPACT.at(2.0).row_h > Metrics::COMFORTABLE.at(1.0).row_h);
}

/// A window whose whole content is the settings rows.
struct SettingsWindow;

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.0))
            .child(named("panel", InterfaceSettingsPanel::new("interface")))
    }
}

#[gpui_kit::test]
fn the_panel_switches_the_density_and_observers_hear_it(cx: &mut TestAppContext) {
    start(cx);
    let heard: Rc<RefCell<Vec<Density>>> = Rc::default();
    cx.update(|cx| {
        let heard = heard.clone();
        settings::observe(cx, move |s, _| heard.borrow_mut().push(s.density)).detach();
    });
    let (_, cx) = cx.add_window_view(|_, _| SettingsWindow);
    cx.run_until_parked();
    let density = |cx: &mut VisualTestContext| cx.update(|_, cx| settings::get(cx).density);
    let click = |cx: &mut VisualTestContext, at: Point<Pixels>| {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_click(at, Modifiers::none());
    };
    let roomy = height(cx, "panel");

    // the switch's right half is Compact, its left half Comfortable
    let switch = cx.debug_bounds(DENSITY_SWITCH).expect("drawn");
    click(
        cx,
        point(switch.right() - switch.size.width / 4.0, switch.center().y),
    );
    assert_eq!(density(cx), Density::Compact);
    assert_eq!(
        cx.update(|_, cx| theme::tokens(cx).metrics),
        Metrics::COMPACT,
        "the windows draw with it"
    );
    cx.run_until_parked();
    let tight = height(cx, "panel");
    assert!(
        tight < roomy * 0.85,
        "the same rows take less room: {tight:?} of {roomy:?}"
    );
    // the chosen item again changes nothing, so nobody is told
    let switch = cx.debug_bounds(DENSITY_SWITCH).expect("drawn");
    click(
        cx,
        point(switch.right() - switch.size.width / 4.0, switch.center().y),
    );
    assert_eq!(*heard.borrow(), [Density::Compact]);

    click(
        cx,
        point(switch.left() + switch.size.width / 4.0, switch.center().y),
    );
    assert_eq!(density(cx), Density::Comfortable);
    assert_eq!(*heard.borrow(), [Density::Compact, Density::Comfortable]);
    cx.run_until_parked();
    assert_eq!(height(cx, "panel"), roomy);
}

/// A toolbar with a mode switch and one tool.
struct Bar {
    bounds: Rc<RefCell<[f32; 4]>>,
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        div().size_full().relative().child(
            Toolbar::new("bar")
                .modes("mode", 0, &[(0, "Design"), (1, "Preview")], |_, _, _| {})
                .divider()
                .tool(ToolButton::new("select", Glyph::Pointer).label("Select"))
                .readout("100%")
                .on_bounds(move |b, _| *bounds.borrow_mut() = b),
        )
    }
}

#[gpui_kit::test]
fn the_toolbar_follows_the_density_and_not_the_scale(cx: &mut TestAppContext) {
    start(cx);
    let bounds: Rc<RefCell<[f32; 4]>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let bounds = bounds.clone();
        |_, _| Bar { bounds }
    });
    cx.run_until_parked();
    let bar_h = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        bounds.borrow()[3]
    };
    let tool_h = |cx: &mut VisualTestContext| {
        let selector: &'static str = Box::leak(ToolButton::selector("Select").into_boxed_str());
        f32::from(cx.debug_bounds(selector).expect("drawn").size.height)
    };
    assert_eq!(bar_h(cx), TOOLBAR_HEIGHT);
    assert_eq!(tool_h(cx), Metrics::COMFORTABLE.control_h);
    assert_eq!(cx.update(|_, cx| toolbar::height(cx)), TOOLBAR_HEIGHT);

    // a larger scale leaves the bar where the panel layout expects it
    cx.update(|_, cx| settings::change(cx, |s| s.scale = 2.0));
    assert_eq!(bar_h(cx), TOOLBAR_HEIGHT);
    assert_eq!(tool_h(cx), Metrics::COMFORTABLE.control_h);
    assert!(theme::EDGE + bar_h(cx) <= theme::PANEL_TOP);

    cx.update(|_, cx| settings::change(cx, |s| s.density = Density::Compact));
    assert_eq!(bar_h(cx), Metrics::COMPACT.toolbar_h);
    assert_eq!(tool_h(cx), Metrics::COMPACT.control_h);
    assert_eq!(
        cx.update(|_, cx| toolbar::height(cx)),
        Metrics::COMPACT.toolbar_h
    );
}

#[gpui_kit::test]
fn an_app_can_set_metrics_of_its_own(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Rows);
    cx.run_until_parked();
    cx.update(|_, cx| {
        theme::update(cx, |t| {
            t.metrics.row_h = 40.0;
            t.metrics.field_h = f32::NAN;
        })
    });
    cx.run_until_parked();
    assert_eq!(height(cx, "switch"), px(40.0));
    assert_eq!(
        height(cx, "chip"),
        px(26.0),
        "a size that is none is the design's"
    );
    // a change of scale keeps them
    cx.update(|_, cx| settings::change(cx, |s| s.scale = 1.5));
    cx.run_until_parked();
    assert_eq!(height(cx, "switch"), px(60.0));
    assert_eq!(cx.update(|_, cx| theme::tokens(cx).metrics.row_h), 40.0);
}

/// What the feedback, the player and the gradient modules draw, at their
/// own sizes and at sizes the app gives.
struct Feedback;

impl Render for Feedback {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let peaks = Rc::new(Peaks::of(&[0.2, 1.0, 0.4]));
        let gradient = Gradient::preset(GradientPreset::Thermal);
        // a flex row keeps an element at its own size
        let own = |name, element: AnyElement| div().flex().child(named(name, element));
        div()
            .w(px(320.0))
            .flex()
            .flex_col()
            .child(own(
                "badge",
                feedback::badge("Ready", Tone::Good, cx).into_any_element(),
            ))
            .child(own(
                "live",
                feedback::live_badge("live", "Live", Tone::Good, cx).into_any_element(),
            ))
            .child(named(
                "loading",
                feedback::loading_row("row", "Reading", cx),
            ))
            .child(own(
                "spinner",
                feedback::spinner("spinner").size(24.0).into_any_element(),
            ))
            .child(own(
                "avatar",
                feedback::skeleton("avatar").round(32.0).into_any_element(),
            ))
            .child(named("lines", feedback::skeleton_lines("lines", 2)))
            .child(named("bar", gradient_bar(&gradient)))
            .child(named("tall-bar", gradient_bar(&gradient).height(14.0)))
            .child(named(
                "short-wave",
                // before the other player, whose waveform the test finds by
                // its selector; no buttons or times: the wave, a gap and the clock's line
                Player::new("short", &peaks, 20.0)
                    .wave_height(40.0)
                    .no_marks(),
            ))
            .child(
                Player::new("clip", &peaks, 20.0)
                    .on_toggle(|_, _| {})
                    .on_stop(|_, _| {}),
            )
    }
}

#[gpui_kit::test]
fn feedback_the_player_and_gradients_follow_the_density_and_the_scale(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Feedback);
    // room for every row at 200%, so none is pressed short
    cx.simulate_resize(size(px(800.0), px(2400.0)));
    let width = |cx: &mut VisualTestContext, name: &'static str| {
        cx.debug_bounds(name).expect("drawn").size.width
    };
    let mut short_waves = Vec::new();
    for density in Density::ALL {
        for scale in [0.75, 1.0, 1.25, 1.5, 2.0] {
            cx.update(|_, cx| {
                settings::change(cx, |s| {
                    s.density = density;
                    s.scale = scale;
                })
            });
            cx.run_until_parked();
            let what = format!("{} {:.0}%", density.label(), scale * 100.0);
            let s = cx.update(|_, cx| theme::sizes(cx));
            let given = |v: f32| px((v * scale).round());

            // their own sizes come from the metrics
            assert_eq!(height(cx, "badge"), s.label_h + s.space_xxs, "{what}");
            assert_eq!(height(cx, "live"), s.label_h + s.space_xxs, "{what}");
            assert_eq!(height(cx, "loading"), s.row_h, "{what}");
            assert_eq!(height(cx, "lines"), given(12.0) * 2.0 + s.space_m, "{what}");
            assert_eq!(height(cx, "bar"), s.space_l, "{what}");
            let wave = s.control_h * 2.0 + s.space_m;
            assert_eq!(height(cx, PLAYER_WAVE), wave, "{what}");
            assert_eq!(height(cx, PLAYER_PLAY), s.control_h, "{what}");
            assert_eq!(height(cx, PLAYER_STOP), s.button_h, "{what}");

            // sizes the app gives follow the scale and not the density
            assert_eq!(height(cx, "spinner"), given(24.0), "{what}");
            assert_eq!(width(cx, "spinner"), given(24.0), "{what}");
            assert_eq!(height(cx, "avatar"), given(32.0), "{what}");
            assert_eq!(width(cx, "avatar"), given(32.0), "{what}");
            assert_eq!(height(cx, "tall-bar"), given(14.0), "{what}");
            short_waves.push((density, scale, height(cx, "short-wave") - s.space_s));
        }
    }
    let (comfortable, compact) = short_waves.split_at(short_waves.len() / 2);
    for (a, b) in comfortable.iter().zip(compact) {
        assert_eq!((a.1, a.2), (b.1, b.2), "a wave height the app gives");
    }

    // the design, to the point
    cx.update(|_, cx| settings::change(cx, |s| *s = InterfaceSettings::default()));
    cx.run_until_parked();
    for (name, design) in [
        ("badge", 20.0),
        ("loading", 30.0),
        ("lines", 32.0),
        ("bar", 10.0),
        (PLAYER_WAVE, 76.0),
        (PLAYER_PLAY, 34.0),
        (PLAYER_STOP, 28.0),
    ] {
        assert_eq!(height(cx, name), px(design), "{name}");
    }
}
