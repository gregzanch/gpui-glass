//! Squircle corners across the crate's parts, in gpui's headless windows:
//! what is drawn with them has the same places and does the same things
//! as with round ones.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test corners
//! ```

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_glass::code::CodeBlock;
use gpui_glass::frost::Picture;
use gpui_glass::prelude::*;
use gpui_glass::{corners, debug};
use gpui_kit::test::TestWindowExt;

/// Panels of controls over a picture, with a counter for the presses.
struct Parts {
    picture: Arc<RenderImage>,
    presses: Rc<Cell<u32>>,
    minimized: bool,
}

impl Parts {
    fn new() -> Self {
        Parts {
            picture: frost::image_from_bgra(64, 40, vec![90; 64 * 40 * 4]),
            presses: Rc::default(),
            minimized: false,
        }
    }

    fn press(&self) -> impl Fn(&mut Window, &mut App) + 'static {
        let presses = self.presses.clone();
        move |_, _| presses.set(presses.get() + 1)
    }
}

impl Render for Parts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picture = self.picture.clone();
        let scene = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let picture = Picture {
                    image: &picture,
                    size: [64, 40],
                };
                frost::offer(window, cx, Some(picture), bounds);
            },
        )
        .absolute()
        .inset_0();
        let controls = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::tool_button(
                "tool",
                Glyph::Pin,
                false,
                self.press(),
                cx,
            ))
            .child(widgets::primary_button("run", "Run", self.press(), cx))
            .child(SplitButton::new("merge", "Merge", self.press()).item("Squash", |_, _| {}))
            .child(Segmented::new("segments", 0, &[(0, "A"), (1, "B")]))
            .child(NumberField::new("chip", "x", 1.5, |v| format!("{v:.1}")))
            .child(NumberField::new("off", "y", 1.5, |v| format!("{v:.1}")).disabled(true))
            .child(MetricTile::new("Level", "3.0"))
            .child(feedback::skeleton("skeleton"))
            .child(feedback::empty_state("Nothing here"))
            .child(CodeBlock::new("code", "let x = 1;"));
        let own = self.press();
        app::root(cx)
            .child(scene)
            .child(
                GlassPanel::<()>::new("panel", 300.0, "Controls")
                    .minimized(self.minimized)
                    .body(controls),
            )
            .child(
                div()
                    .absolute()
                    .left(px(500.0))
                    .top(px(20.0))
                    .child(frosted_glass(16.0, cx).p_4().child("Loose glass")),
            )
            .child(
                div()
                    .id("own")
                    .absolute()
                    .left(px(500.0))
                    .top(px(200.0))
                    .size(px(80.0))
                    .key_stop(cx)
                    .skin(
                        Skin::new(px(12.0))
                            .fill(pal(cx).chip)
                            .hover(pal(cx).chip_hover)
                            .edge(px(2.0), pal(cx).hairline),
                        cx,
                    )
                    .on_click(move |_, window, cx| own(window, cx)),
            )
    }
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        debug::enable(cx, None);
    });
}

fn turn(cx: &mut VisualTestContext, corners: CornerStyle) {
    cx.cx
        .update(|cx| theme::update(cx, |t| t.corners = corners));
    cx.run_until_parked();
}

/// Every marked element and where it is.
fn places(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.cx.update(debug::dump_json)
}

#[gpui_kit::test]
fn squircles_move_nothing(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Parts::new());
    let round = places(cx);
    assert!(round.contains(r#""label": "Run""#), "{round}");
    for corners in [
        CornerStyle::SQUIRCLE,
        CornerStyle {
            smoothing: 0.4,
            scale: 3.0,
        },
        CornerStyle::ROUND,
    ] {
        turn(cx, corners);
        assert_eq!(places(cx), round, "{corners:?}");
    }
}

#[gpui_kit::test]
fn what_is_pressed_with_round_corners_is_pressed_with_squircles(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Parts::new());
    let presses = view.read_with(cx, |v, _| v.presses.clone());
    for corners in [CornerStyle::ROUND, CornerStyle::SQUIRCLE] {
        turn(cx, corners);
        presses.set(0);
        for id in ["tool", "run"] {
            // over it first: the skin's own hover area does not take the press
            let at = cx.update(|window, _| window.find(id).bounds().center());
            cx.simulate_mouse_move(at, None, Modifiers::default());
            cx.update(|window, cx| window.click(id, cx));
        }
        cx.simulate_click(point(px(540.0), px(240.0)), Modifiers::default());
        assert_eq!(presses.get(), 3, "{corners:?}");
    }
}

#[gpui_kit::test]
fn a_panel_folds_and_unfolds_with_squircles(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Parts::new());
    turn(cx, CornerStyle::SQUIRCLE);
    let open = places(cx);
    for minimized in [true, false] {
        view.update(cx, |v, cx| {
            v.minimized = minimized;
            cx.notify();
        });
        // through the move, a frame at a time
        for _ in 0..40 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert_eq!(places(cx) == open, !minimized);
    }
}

#[gpui_kit::test]
fn the_settings_keep_the_corners_an_app_chose(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        assert_eq!(theme::tokens(cx).corners, CornerStyle::ROUND);
        theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE);
        settings::change(cx, |s| s.scale = 1.25);
        settings::change(cx, |s| *s = InterfaceSettings::default());
        assert_eq!(theme::tokens(cx).corners, CornerStyle::SQUIRCLE);
        assert_eq!(theme::corner_radius(px(12.0), cx), px(16.0));
        // out of range, they are brought back
        theme::update(cx, |t| t.corners.smoothing = 9.0);
        assert_eq!(theme::tokens(cx).corners.smoothing, 1.0);
    });
}

/// A canvas that paints each kind of quad.
struct Painted;

impl Render for Painted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            |bounds, _, window, cx| {
                let style = theme::tokens(cx).corners;
                let quad = |bounds: Bounds<Pixels>| {
                    fill(bounds, accent(cx))
                        .corner_radii(px(12.0))
                        .border_color(pal(cx).ink)
                };
                let uneven = Edges {
                    top: px(3.0),
                    ..Edges::default()
                };
                let dashed = PaintQuad {
                    border_style: BorderStyle::Dashed,
                    ..quad(bounds).border_widths(px(1.0))
                };
                for quad in [
                    quad(bounds),
                    quad(bounds).border_widths(px(1.0)),
                    quad(bounds).border_widths(uneven),
                    dashed,
                    quad(Bounds::new(bounds.origin, Size::default())),
                ] {
                    corners::paint(quad, style, window);
                }
            },
        )
        .size_full()
    }
}

#[gpui_kit::test]
fn every_kind_of_quad_can_be_painted(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Painted);
    for corners in [CornerStyle::ROUND, CornerStyle::SQUIRCLE] {
        turn(cx, corners);
    }
}

/// What a frame of [`Parts`] costs the processor with either corners. The
/// graphics card's part is not in it.
#[gpui_kit::test]
#[ignore = "timing only: cargo test --release --features test-support --test corners frame_timing -- --ignored --nocapture"]
fn frame_timing(cx: &mut TestAppContext) {
    start(cx);
    let (_, cx) = cx.add_window_view(|_, _| Parts::new());
    let mut time = |corners| {
        turn(cx, corners);
        let frames = 1500;
        let t = std::time::Instant::now();
        for _ in 0..frames {
            cx.update(|window, _| window.refresh());
        }
        t.elapsed().as_secs_f64() * 1e6 / f64::from(frames)
    };
    // both twice: the first round warms the caches
    for _ in 0..2 {
        let (round, squircle) = (time(CornerStyle::ROUND), time(CornerStyle::SQUIRCLE));
        eprintln!("a frame: {round:.0} us round, {squircle:.0} us with squircles");
    }
}
