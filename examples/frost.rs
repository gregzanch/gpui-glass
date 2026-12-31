//! Frosted glass over a moving picture, and hold-to-hide.
//!
//! ```text
//! cargo run --release --example frost
//! ```
//!
//! gpui cannot blur what lies under an element. The view behind the
//! panels hands its picture to `frost::offer` every frame; the glass
//! paints a blurred copy made on a worker thread. Here that view is a
//! `live::LivePicture`, which paints the Hopf fibration on a thread of its
//! own (use `--release`). Every window has a backdrop of its own: **New
//! window** opens another one in other colors.
//!
//! Hold `\` to see the scene alone; hold Shift+`\` to keep the status
//! pill (`hide::Chrome`). `GLASS_CHROME=scene` or `status` starts that way.

mod common;

use gpui_glass::glass::{frosted_glass, GlassPanel};
use gpui_glass::hide::Chrome;
use gpui_glass::icons::Assets;
use gpui_glass::live::{Hopf, LivePicture};
use gpui_glass::settings;
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, SliderRow, SliderSpec};
use gpui_glass::window_frame;
use gpui_kit::*;

const TITLE: &str = "gpui-glass: frost";
const SIZE: [f32; 2] = [960.0, 600.0];

struct FrostDemo {
    picture: Entity<LivePicture>,
    /// Where its colors start, in turns of the color circle.
    hue: f32,
    chrome: Chrome,
    focus: FocusHandle,
    shot: common::Shot,
}

impl FrostDemo {
    fn new(hue: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let picture =
            cx.new(|_| LivePicture::new(Hopf::new().hue(hue)).starting_at(20.0 + 90.0 * hue));
        // the readout counts its pictures
        cx.observe(&picture, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // a key let go while another app is in front is never reported
        cx.observe_window_activation(window, |demo, window, cx| {
            if !window.is_window_active() && demo.chrome.restore() {
                cx.notify();
            }
        })
        .detach();
        FrostDemo {
            picture,
            hue,
            chrome: Chrome::from_env("GLASS_CHROME"),
            focus,
            shot: common::Shot::default(),
        }
    }

    /// Another window like this one, in the next colors.
    fn open_another(&self, window: &Window, cx: &mut App) {
        let hue = (self.hue + 0.3).fract();
        // beside this one if the screen has room, or a little lower
        let here = window.bounds();
        let beside = here.right() + px(theme::EDGE);
        let room = window.display(cx).map(|d| d.bounds().right());
        let at = match room {
            Some(right) if beside + px(SIZE[0]) <= right => point(beside, here.top()),
            Some(_) if here.left() >= px(SIZE[0] + theme::EDGE) => {
                point(here.left() - px(SIZE[0] + theme::EDGE), here.top())
            }
            _ => here.origin + point(px(48.0), px(48.0)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                at,
                size(px(SIZE[0]), px(SIZE[1])),
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some(TITLE.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        window_frame::open(options, cx, move |window, cx| {
            cx.new(|cx| FrostDemo::new(hue, window, cx))
        })
        .detach_and_log_err(cx);
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let look = settings::get(cx);
        let me = cx.weak_entity();
        let (held, faster) = (self.picture.clone(), self.picture.clone());
        let (running, speed) = {
            let live = self.picture.read(cx);
            (live.running(), live.speed())
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::eyebrow("Glass", cx))
            .child(
                SliderRow::new(
                    "blur",
                    "Blur",
                    f64::from(look.blur_radius),
                    SliderSpec::new(0.0, 40.0, |v| format!("{v:.0} pt"))
                        .with_default(f64::from(theme::DEFAULT_BLUR_RADIUS)),
                )
                .on_change(|e, _, cx| settings::change(cx, |s| s.blur_radius = e.value as f32)),
            )
            .child(
                SliderRow::new(
                    "opacity",
                    "Opacity",
                    f64::from(look.glass_opacity),
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0))
                        .with_default(f64::from(theme::DEFAULT_GLASS_OPACITY))
                        .strict(),
                )
                .on_change(|e, _, cx| settings::change(cx, |s| s.glass_opacity = e.value as f32)),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Picture", cx))
            .child(widgets::switch_row(
                "running",
                "Moving",
                running,
                move |on, _, cx| {
                    held.update(cx, |live, cx| {
                        live.set_running(on);
                        cx.notify();
                    });
                },
                cx,
            ))
            .child(
                SliderRow::new(
                    "speed",
                    "Speed",
                    f64::from(speed),
                    SliderSpec::new(0.1, 10.0, |v| format!("{v:.1}x"))
                        .log()
                        .with_default(1.0),
                )
                .on_change(move |e, _, cx| {
                    faster.update(cx, |live, _| live.set_speed(e.value as f32))
                }),
            )
            .child(widgets::note(
                "At 0 pt the blur is off and the glass is a plain tint. \
                 Double click a rail to put its default back.",
                cx,
            ))
            .child(div().flex().child(widgets::chip_button(
                "new-window",
                "New window",
                move |window, cx| {
                    let _ = me.update(cx, |demo, cx| demo.open_another(window, cx));
                },
                cx,
            )))
    }

    /// The status pill: frosted glass outside any panel.
    fn status(&self, cx: &mut App) -> Div {
        let (pictures, took) = self.picture.read(cx).painted();
        let text = format!(
            "picture {pictures}, painted in {:.1} ms   \u{b7}   hold \\ to hide, Shift+\\ to keep this",
            took.as_secs_f64() * 1e3
        );
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(theme::EDGE))
            .flex()
            .justify_center()
            .child(
                frosted_glass(15.0, cx)
                    .h(px(30.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .font_family(theme::FONT_MONO)
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .text_color(pal(cx).ink_2)
                    .child(text),
            )
    }
}

impl Render for FrostDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let panels = self.chrome.panels();
        let status = panels || self.chrome.status_only();
        common::root(cx)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|demo, e: &KeyDownEvent, _, cx| {
                if demo
                    .chrome
                    .press(&e.keystroke.key, e.keystroke.modifiers.shift)
                {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_key_up(cx.listener(|demo, e: &KeyUpEvent, _, cx| {
                if demo.chrome.release(&e.keystroke.key) {
                    cx.notify();
                }
            }))
            .child(self.picture.clone())
            .children(panels.then(|| {
                common::place(
                    theme::EDGE,
                    theme::EDGE,
                    GlassPanel::<()>::new("frost", 280.0, "Frost").body(self.controls(cx)),
                )
            }))
            .children(status.then(|| self.status(cx)))
    }
}

fn main() {
    common::run(
        TITLE,
        SIZE,
        Assets::new(),
        |_| {},
        |window, cx| FrostDemo::new(0.0, window, cx),
    );
}
