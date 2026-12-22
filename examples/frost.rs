//! Frosted glass over a moving picture, and hold-to-hide.
//!
//! ```text
//! cargo run --example frost
//! ```
//!
//! gpui cannot blur what lies under an element. The view behind the
//! panels hands its picture to `frost::offer` every frame; the glass
//! paints a blurred copy made on a worker thread. Here the picture is
//! redrawn twenty times a second, so the blur can be seen following it.
//!
//! Hold `\` to see the scene alone; hold Shift+`\` to keep the status
//! pill (`hide::Chrome`). `GLASS_CHROME=scene` or `status` starts that way.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_glass::frost;
use gpui_glass::glass::{frosted_glass, GlassPanel};
use gpui_glass::hide::Chrome;
use gpui_glass::icons::Assets;
use gpui_glass::settings;
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, SliderRow, SliderSpec};
use gpui_kit::*;

/// Size of the picture, in pixels: small, since it is redrawn on the UI
/// thread and stretched over the window.
const PICTURE: [u32; 2] = [320, 200];
/// The picture is redrawn this often while it moves.
const REDRAW: Duration = Duration::from_millis(50);

/// Slow waves of two colors at time `t` seconds, as BGRA rows.
fn waves(t: f32) -> Arc<RenderImage> {
    let [w, h] = PICTURE;
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    for y in 0..h {
        for x in 0..w {
            let (x, y) = (x as f32, y as f32);
            let from_center = (x - w as f32 * 0.5).hypot(y - h as f32 * 0.5);
            let v = (x * 0.045 + t).sin()
                + (y * 0.06 - t * 0.7).sin()
                + ((x + y) * 0.035 + t * 0.5).sin()
                + (from_center * 0.07 - t * 1.3).sin();
            // -1..1: teal where the waves add, violet where they cancel
            let v = v * 0.25;
            let (r, g, b) = if v > 0.0 {
                (0.10 * v, 0.75 * v, 0.70 * v)
            } else {
                (-0.62 * v, -0.20 * v, -0.85 * v)
            };
            bgra.extend_from_slice(&[byte(b), byte(g), byte(r), 255]);
        }
    }
    frost::image_from_bgra(w, h, bgra)
}

struct FrostDemo {
    picture: Arc<RenderImage>,
    /// Seconds of animation shown so far.
    time: f32,
    /// Animation seconds per second.
    speed: f64,
    running: bool,
    /// When the picture was last redrawn.
    drawn: Instant,
    pictures: u64,
    chrome: Chrome,
    focus: FocusHandle,
    shot: common::Shot,
}

impl FrostDemo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            picture: waves(0.0),
            time: 0.0,
            speed: 1.0,
            running: true,
            drawn: Instant::now(),
            pictures: 1,
            chrome: Chrome::from_env("GLASS_CHROME"),
            focus,
            shot: common::Shot::default(),
        }
    }

    /// Move the animation on and, when it is time, draw the next picture.
    fn advance(&mut self, window: &mut Window) {
        if !self.running {
            return;
        }
        window.request_animation_frame();
        let since = self.drawn.elapsed();
        if since < REDRAW {
            return;
        }
        // a long pause (the window was covered) counts as one step
        self.time += since.min(4 * REDRAW).as_secs_f32() * self.speed as f32;
        self.drawn = Instant::now();
        self.pictures += 1;
        let old = std::mem::replace(&mut self.picture, waves(self.time));
        // gpui keeps a painted image in its atlas until told otherwise
        let _ = window.drop_image(old);
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let look = settings::get(cx);
        let (run, speed) = (cx.entity(), cx.entity());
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
                self.running,
                move |on, _, cx| {
                    run.update(cx, |demo, cx| {
                        demo.running = on;
                        demo.drawn = Instant::now();
                        cx.notify();
                    })
                },
                cx,
            ))
            .child(
                SliderRow::new(
                    "speed",
                    "Speed",
                    self.speed,
                    SliderSpec::new(0.1, 10.0, |v| format!("{v:.1}x"))
                        .log()
                        .with_default(1.0),
                )
                .on_change(move |e, _, cx| {
                    speed.update(cx, |demo, cx| {
                        demo.speed = e.value;
                        cx.notify();
                    })
                }),
            )
            .child(widgets::note(
                "At 0 pt the blur is off and the glass is a plain tint. \
                 Double click a rail to put its default back.",
                cx,
            ))
    }

    /// The status pill: frosted glass outside any panel.
    fn status(&self, cx: &mut App) -> Div {
        let text = format!(
            "picture {}   \u{b7}   hold \\ to hide, Shift+\\ to keep this",
            self.pictures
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
        self.advance(window);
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
            .child(common::scene(self.picture.clone(), PICTURE))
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
        "gpui-glass: frost",
        [960.0, 600.0],
        Assets::new(),
        |_| {},
        FrostDemo::new,
    );
}
