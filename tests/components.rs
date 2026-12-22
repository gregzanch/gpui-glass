//! The interface settings and the toolbar, driven through the crate's
//! public API with simulated keys and presses in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test components
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_glass::icons::Glyph;
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel, SCALE_READOUT};
use gpui_glass::theme::{self, ThemePreset};
use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge, TOOLBAR_HEIGHT};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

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
    start(cx);
    let heard = Rc::new(Cell::new(0));
    let last = Rc::new(Cell::new(1.0));
    cx.update(|cx| {
        settings::init(cx, InterfaceSettings::default());
        let (heard, last) = (heard.clone(), last.clone());
        settings::observe(cx, move |s, _| {
            heard.set(heard.get() + 1);
            last.set(s.scale);
        })
        .detach();
    });
    let (_, cx) = cx.add_window_view(|_, _| SettingsWindow);
    cx.run_until_parked();
    let scale = |cx: &mut VisualTestContext| cx.update(|_, cx| settings::get(cx).scale);

    zoom_key(cx, '=');
    assert_eq!(scale(cx), 1.1);
    let drawn = cx.update(|_, cx| theme::tokens(cx).text_scale);
    assert_eq!(drawn, 1.1, "the windows draw with it");
    assert_eq!(last.get(), 1.1, "the observer is handed the settings");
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
    assert_eq!(heard.get(), 6, "the defaults again: still nothing to hear");
    let tokens = cx.update(|_, cx| theme::tokens(cx));
    assert_eq!(tokens, theme::Tokens::default());
}

#[gpui_kit::test]
fn the_panel_steps_and_resets_the_scale(cx: &mut TestAppContext) {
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
}

#[gpui_kit::test]
fn changed_settings_reach_the_tokens_clamped(cx: &mut TestAppContext) {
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
    let t = cx.update(|cx| theme::tokens(cx));
    assert_eq!((t.glass_opacity, t.blur_radius), (1.0, 0.0));
    let (palette, accent) = ThemePreset::Ember.colors().palette();
    assert_eq!((t.palette, t.accent), (palette, accent));
    cx.update(|cx| settings::change(cx, |s| *s = InterfaceSettings::default()));
    assert_eq!(cx.update(|cx| theme::tokens(cx)), theme::Tokens::default());
}

#[gpui_kit::test]
fn the_look_is_kept_per_app_in_one_global(cx: &mut TestAppContext) {
    use gpui_kit::component::theme::ActiveTheme;
    // before anything is set, a read gives the design's look
    assert_eq!(cx.update(|cx| theme::tokens(cx)), theme::Tokens::default());
    start(cx);
    let heard = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let heard = heard.clone();
        cx.observe_global::<theme::Tokens>(move |_| heard.set(heard.get() + 1))
            .detach();
    });
    // one call changes the tokens and gpui-component's theme with them
    let red = theme::rgb8(255, 0, 0);
    cx.update(|cx| theme::update(cx, |t| t.accent = red));
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(theme::accent(cx), red);
        assert_eq!(cx.theme().colors.caret, Hsla::from(red));
        // the settings are read from the same tokens
        assert_eq!(
            settings::get(cx).colors.get(theme::UiRole::Accent),
            [255, 0, 0]
        );
    });
    assert_eq!(heard.get(), 1);
    // out of range values are clamped on the way in
    cx.update(|cx| theme::update(cx, |t| t.text_scale = 9.0));
    cx.run_until_parked();
    let scale = cx.update(|cx| theme::tokens(cx).text_scale);
    assert_eq!(scale, theme::TEXT_SCALE_MAX);
    assert_eq!(heard.get(), 2);
    // a change that changes nothing tells nobody
    cx.update(|cx| theme::update(cx, |t| t.accent = red));
    cx.run_until_parked();
    assert_eq!(heard.get(), 2);
}

#[gpui_kit::test]
fn a_palette_the_app_set_outlives_a_change_of_scale(cx: &mut TestAppContext) {
    start(cx);
    // a token no setting reaches, as an app's own palette would set
    let own = theme::rgb8(1, 2, 3);
    cx.update(|cx| {
        theme::update(cx, |t| t.palette.plot_bg = own);
        settings::change(cx, |s| s.scale = 1.25);
        let t = theme::tokens(cx);
        assert_eq!((t.palette.plot_bg, t.text_scale), (own, 1.25));
        // a theme is laid over the design's palette again
        settings::change(cx, |s| s.colors = ThemePreset::Kelp.colors());
        assert_eq!(
            theme::pal(cx).plot_bg,
            theme::Palette::DARK.plot_bg,
            "choosing colors starts from the design"
        );
        assert_eq!(settings::get(cx).theme(), Some(ThemePreset::Kelp));
    });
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

/// A window tiled as a left panel, a middle split in two, and a right panel.
struct Tiled;

impl Render for Tiled {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_glass::app_layout::{Layout, Section};
        gpui_glass::app::root(cx).child(
            Layout::row("app")
                .child(Section::new("left").title("Left").size(200.0))
                .child(
                    Layout::column("middle")
                        .child(Section::new("top").plain())
                        .child(Section::new("bottom").size(120.0)),
                )
                .child(Section::new("right").size(240.0).max(300.0)),
        )
    }
}

/// Where the section named `key` was drawn, `[x, y, w, h]`.
fn section(cx: &mut VisualTestContext, key: &str) -> [f32; 4] {
    let selector: &'static str =
        Box::leak(gpui_glass::app_layout::Section::selector(key).into_boxed_str());
    let b = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{key} was drawn"));
    [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from)
}

/// Press at `from`, move to `to` with the button held, and let go.
fn drag_between(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
}

#[gpui_kit::test]
fn a_layout_tiles_the_window_and_its_dividers_drag(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Tiled);
    cx.run_until_parked();
    let viewport = cx.update(|window, _| window.viewport_size());
    let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
    let (edge, gap) = (theme::EDGE, theme::GAP);
    let inner_h = vh - 2.0 * edge;

    // the sections fill the window inside its margin, a gap apart
    let middle_w = vw - 2.0 * edge - 200.0 - 240.0 - 2.0 * gap;
    assert_eq!(section(cx, "left"), [edge, edge, 200.0, inner_h]);
    assert_eq!(
        section(cx, "top"),
        [edge + 200.0 + gap, edge, middle_w, inner_h - 120.0 - gap]
    );
    assert_eq!(
        section(cx, "bottom"),
        [edge + 200.0 + gap, vh - edge - 120.0, middle_w, 120.0]
    );
    assert_eq!(
        section(cx, "right"),
        [vw - edge - 240.0, edge, 240.0, inner_h]
    );

    // the gap right of the left panel: 50 points to the right widens it
    let grip = point(px(edge + 200.0 + gap / 2.0), px(vh / 2.0));
    drag_between(cx, grip, point(grip.x + px(50.0), grip.y));
    assert_eq!(section(cx, "left")[2], 250.0);
    assert_eq!(
        section(cx, "top")[2],
        middle_w - 50.0,
        "the middle gives it up"
    );
    assert_eq!(section(cx, "right")[2], 240.0, "the far side is untouched");
    // the pointer moving without the button no longer drags
    cx.simulate_mouse_move(point(px(40.0), grip.y), None, Modifiers::none());
    assert_eq!(section(cx, "left")[2], 250.0);

    // the gap over the bottom section, in the nested column
    let top = section(cx, "top");
    let grip = point(px(top[0] + top[2] / 2.0), px(top[1] + top[3] + gap / 2.0));
    drag_between(cx, grip, point(grip.x, grip.y - px(30.0)));
    assert_eq!(section(cx, "bottom")[3], 150.0);
    assert_eq!(section(cx, "left")[2], 250.0, "the row kept its own sizes");

    // the right panel stops at its maximum however far the drag goes
    let right = section(cx, "right");
    let grip = point(px(right[0] - gap / 2.0), px(vh / 2.0));
    drag_between(cx, grip, point(grip.x - px(400.0), grip.y));
    assert_eq!(section(cx, "right")[2], 300.0);

    // a double click on a gap puts that layout's sizes back
    let left = section(cx, "left");
    let grip = point(px(left[0] + left[2] + gap / 2.0), px(vh / 2.0));
    cx.simulate_mouse_move(grip, None, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: grip,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(grip, MouseButton::Left, Modifiers::none());
    assert_eq!(section(cx, "left")[2], 200.0);
    assert_eq!(section(cx, "right")[2], 240.0);
    assert_eq!(section(cx, "bottom")[3], 150.0, "the column was not reset");
}
