//! The interface settings and the toolbar, driven through the crate's
//! public API with simulated keys and presses in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test components
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gpui_glass::icons::Glyph;
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel, SCALE_READOUT};
use gpui_glass::theme::{self, ThemePreset};
use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge, TOOLBAR_HEIGHT};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

/// The live tokens are one per process: tests that change them take turns.
static TOKENS: Mutex<()> = Mutex::new(());

fn tokens_lock() -> MutexGuard<'static, ()> {
    TOKENS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Press one of the bound zoom keystrokes: `=`, `+`, `-` or `0` with the
/// platform's key held.
fn zoom_key(cx: &mut VisualTestContext, key: char) {
    let keystroke = settings::ZOOM_KEYS
        .into_iter()
        .find(|k| k.ends_with(key))
        .expect("a zoom key");
    cx.simulate_keystrokes(keystroke);
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
}

/// A window whose whole content is the settings rows.
struct SettingsWindow;

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.0))
            .child(InterfaceSettingsPanel::new("interface"))
    }
}

#[gpui_kit::test]
fn the_zoom_keys_step_the_scale_and_observers_hear_it(cx: &mut TestAppContext) {
    let _tokens = tokens_lock();
    start(cx);
    let heard = Rc::new(Cell::new(0));
    cx.update(|cx| {
        settings::init(cx, InterfaceSettings::default());
        let heard = heard.clone();
        cx.observe_global::<InterfaceSettings>(move |_| heard.set(heard.get() + 1))
            .detach();
    });
    let (_, cx) = cx.add_window_view(|_, _| SettingsWindow);
    cx.run_until_parked();
    let scale = |cx: &mut VisualTestContext| cx.update(|_, cx| settings::get(cx).scale);

    zoom_key(cx, '=');
    assert_eq!(scale(cx), 1.1);
    assert_eq!(theme::tokens().text_scale, 1.1, "the windows draw with it");
    zoom_key(cx, '+');
    assert_eq!(scale(cx), 1.25);
    for _ in 0..3 {
        zoom_key(cx, '-');
    }
    assert_eq!(scale(cx), 0.9);
    zoom_key(cx, '0');
    assert_eq!(scale(cx), 1.0);
    assert_eq!(heard.get(), 6);

    // at 100% already: nothing changed, so nobody is told
    zoom_key(cx, '0');
    assert_eq!(heard.get(), 6);
    cx.update(|_, cx| settings::change(cx, |s| *s = InterfaceSettings::default()));
    assert_eq!(theme::tokens(), theme::Tokens::default());
}

#[gpui_kit::test]
fn the_panel_steps_and_resets_the_scale(cx: &mut TestAppContext) {
    let _tokens = tokens_lock();
    start(cx);
    cx.update(|cx| settings::init(cx, InterfaceSettings::default()));
    let (_, cx) = cx.add_window_view(|_, _| SettingsWindow);
    cx.run_until_parked();
    let scale = |cx: &mut VisualTestContext| cx.update(|_, cx| settings::get(cx).scale);
    let readout = |cx: &mut VisualTestContext| cx.debug_bounds(SCALE_READOUT).expect("drawn");

    // the round buttons sit a 4 pt gap either side of the readout
    let r = readout(cx);
    click(cx, point(r.right() + px(18.0), r.center().y));
    assert_eq!(scale(cx), 1.1);
    let r = readout(cx);
    click(cx, point(r.left() - px(18.0), r.center().y));
    click(cx, point(r.left() - px(18.0), r.center().y));
    assert_eq!(scale(cx), 0.9);
    // a click on the percentage itself resets it
    let r = readout(cx);
    click(cx, r.center());
    assert_eq!(scale(cx), 1.0);
    cx.update(|_, cx| settings::change(cx, |s| *s = InterfaceSettings::default()));
}

#[gpui_kit::test]
fn changed_settings_reach_the_tokens_clamped(cx: &mut TestAppContext) {
    let _tokens = tokens_lock();
    start(cx);
    cx.update(|cx| {
        // before `init` the settings are the defaults, and a change starts them
        assert_eq!(settings::get(cx), InterfaceSettings::default());
        settings::change(cx, |s| {
            s.colors = ThemePreset::Ember.colors();
            s.glass_opacity = 4.0;
            s.blur_radius = -3.0;
        });
        let s = settings::get(cx);
        assert_eq!((s.glass_opacity, s.blur_radius), (1.0, 0.0));
        assert_eq!(s.theme(), Some(ThemePreset::Ember));
    });
    let t = theme::tokens();
    assert_eq!((t.glass_opacity, t.blur_radius), (1.0, 0.0));
    let (palette, accent) = ThemePreset::Ember.colors().palette();
    assert_eq!((t.palette, t.accent), (palette, accent));
    cx.update(|cx| settings::change(cx, |s| *s = InterfaceSettings::default()));
    assert_eq!(theme::tokens(), theme::Tokens::default());
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Select,
    Move,
}

/// A window with a toolbar along `edge`.
struct Bar {
    edge: ToolbarEdge,
    tool: Tool,
    fits: u32,
    bounds: Rc<RefCell<[f32; 4]>>,
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = |tool: Tool| {
            let this = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |bar, cx| {
                    bar.tool = tool;
                    cx.notify();
                })
            }
        };
        let fit = cx.entity();
        let bounds = self.bounds.clone();
        div().size_full().relative().child(
            Toolbar::new("bar")
                .edge(self.edge)
                .tool(
                    ToolButton::new("select", Glyph::Pointer)
                        .label("Select")
                        .selected(self.tool == Tool::Select)
                        .on_click(choose(Tool::Select)),
                )
                .tool(
                    ToolButton::new("move", Glyph::Move)
                        .label("Move")
                        .selected(self.tool == Tool::Move)
                        .on_click(choose(Tool::Move)),
                )
                .divider()
                .tool(
                    ToolButton::new("fit", Glyph::Frame)
                        .label("Fit")
                        .on_click(move |_, cx| fit.update(cx, |bar, _| bar.fits += 1)),
                )
                .tool(
                    ToolButton::new("off", Glyph::Trash)
                        .label("Delete")
                        .disabled(true)
                        .on_click(|_, _| panic!("a disabled button was pressed")),
                )
                .readout("100%")
                .on_bounds(move |b, _| *bounds.borrow_mut() = b),
        )
    }
}

fn bar(edge: ToolbarEdge, cx: &mut TestAppContext) -> (Entity<Bar>, &mut VisualTestContext) {
    start(cx);
    let (bar, cx) = cx.add_window_view(|_, _| Bar {
        edge,
        tool: Tool::Select,
        fits: 0,
        bounds: Rc::default(),
    });
    cx.run_until_parked();
    (bar, cx)
}

/// Where the button labeled `label` was drawn.
fn tool_bounds(cx: &mut VisualTestContext, label: &str) -> Bounds<Pixels> {
    // gpui looks selectors up by `&'static str`; a test may leak one
    let selector: &'static str = Box::leak(ToolButton::selector(label).into_boxed_str());
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{label} was drawn"))
}

fn tool_center(cx: &mut VisualTestContext, label: &str) -> Point<Pixels> {
    tool_bounds(cx, label).center()
}

#[gpui_kit::test]
fn toolbar_buttons_report_presses_unless_disabled(cx: &mut TestAppContext) {
    let (bar, cx) = bar(ToolbarEdge::Top, cx);
    let at = tool_center(cx, "Move");
    click(cx, at);
    assert_eq!(bar.read_with(cx, |b, _| b.tool), Tool::Move);
    let at = tool_center(cx, "Fit");
    click(cx, at);
    click(cx, at);
    assert_eq!(bar.read_with(cx, |b, _| b.fits), 2);
    // the disabled button panics if its handler runs
    let at = tool_center(cx, "Delete");
    click(cx, at);
    assert_eq!(bar.read_with(cx, |b, _| b.tool), Tool::Move);
}

#[gpui_kit::test]
fn the_bar_is_centered_on_its_edge_and_reports_where(cx: &mut TestAppContext) {
    for edge in [ToolbarEdge::Top, ToolbarEdge::Bottom] {
        let (bar, cx) = bar(edge, cx);
        let viewport = cx.update(|window, _| window.viewport_size());
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        let [x, y, w, h] = *bar.read_with(cx, |b, _| b.bounds.clone()).borrow();
        assert_eq!(h, TOOLBAR_HEIGHT, "{edge:?}");
        assert!(w > 4.0 * 34.0, "it holds its four buttons: {w}");
        assert!((x + w / 2.0 - vw / 2.0).abs() <= 0.5, "{edge:?}: centered");
        match edge {
            ToolbarEdge::Top => assert_eq!(y, theme::EDGE),
            ToolbarEdge::Bottom => assert_eq!(y + h, vh - theme::EDGE),
        }
        // every button lies inside the reported bounds
        let select = tool_bounds(cx, "Select");
        assert!(f32::from(select.left()) >= x && f32::from(select.bottom()) <= y + h);
    }
}

#[test]
fn a_saved_line_survives_a_round_trip_through_the_public_api() {
    let s = InterfaceSettings {
        colors: ThemePreset::DeepSea.colors(),
        scale: 1.25,
        ..Default::default()
    };
    assert_eq!(InterfaceSettings::from_pref(&s.to_pref()), Some(s));
}
