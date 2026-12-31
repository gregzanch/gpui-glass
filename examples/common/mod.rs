//! What the examples share: opening the window, a picture to put behind
//! the glass and the screenshot hook.
//!
//! With the `test-support` feature, `GLASS_SCREENSHOT=<file.png>` makes an
//! example save a picture of its window after a few frames and quit, for a
//! check without looking at the screen. The window then opens without
//! taking the keyboard from whatever is in front:
//!
//! ```text
//! GLASS_SCREENSHOT=shot.png cargo run --features test-support --example minimal
//! ```
//!
//! With the `driver` feature an example can also be pressed, typed into
//! and read while it runs (`gpui_glass::debug`):
//!
//! ```text
//! printf 'click label:Muted\nkey ctrl-alt-shift-d\nscreenshot /tmp/shot.png\n' \
//!   | GPUI_KIT_DRIVER=stdin GLASS_DEBUG_DUMP=/tmp/state.json \
//!     cargo run --features driver --example minimal
//! ```
//!
//! `GLASS_SETTINGS=<saved line>` starts any example at that scale, density
//! and those colors (the line `InterfaceSettings::to_pref` writes):
//!
//! ```text
//! GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run --example widgets
//! ```
//!
//! `GLASS_CORNERS=squircle` starts any example with squircle corners, and
//! `GLASS_CORNERS=<smoothing>,<scale>` with a [`CornerStyle`] of your own:
//!
//! ```text
//! GLASS_CORNERS=0.6,1 cargo run --example workspace
//! ```
//!
//! `GLASS_BACKDROP=hopf` puts the moving picture of the `frost` example
//! behind the panels of any other:
//!
//! ```text
//! GLASS_BACKDROP=hopf cargo run --release --example workspace
//! ```

// each example uses its own part of this module
#![allow(dead_code)]

mod backdrop;

use std::sync::Arc;
use std::time::Duration;

use gpui_glass::app::GlassApp;
use gpui_glass::frost::{self, Picture};
use gpui_glass::icons::Assets;
use gpui_glass::live::{Hopf, LivePicture};
use gpui_glass::settings::InterfaceSettings;
use gpui_glass::theme::{self, CornerStyle};
use gpui_kit::*;

pub use backdrop::PICTURE;

/// The quiet 3D scene of [`backdrop`](mod@backdrop), as a picture to put
/// behind the glass. It is [`PICTURE`] pixels.
pub fn backdrop() -> Arc<RenderImage> {
    let [w, h] = PICTURE;
    frost::image_from_bgra(w, h, backdrop::pixels())
}

/// Where a picture of `size` pixels goes to cover `view` with its shape
/// kept: centered, with what does not fit cut off at the sides or at the
/// top and bottom.
fn cover(view: Bounds<Pixels>, size: [u32; 2]) -> Bounds<Pixels> {
    let [w, h] = size.map(|side| side.max(1) as f32);
    let scale = (f32::from(view.size.width) / w).max(f32::from(view.size.height) / h);
    Bounds::centered_at(view.center(), gpui_kit::size(px(w * scale), px(h * scale)))
}

/// The scene: `picture` (of `size` pixels) covering the window, and offered
/// to the frosted glass every frame. With `GLASS_BACKDROP=hopf` it is a
/// moving one.
pub fn scene(picture: Arc<RenderImage>, size: [u32; 2]) -> impl IntoElement {
    Scene { picture, size }
}

#[derive(IntoElement)]
struct Scene {
    picture: Arc<RenderImage>,
    size: [u32; 2],
}

impl RenderOnce for Scene {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Scene { picture, size } = self;
        if std::env::var("GLASS_BACKDROP").is_ok_and(|name| name == "hopf") {
            let live =
                window.use_keyed_state("moving scene", cx, |_, _| LivePicture::new(Hopf::new()));
            return div().absolute().inset_0().child(live).into_any_element();
        }
        canvas(
            |_, _, _| {},
            move |view, _, window, cx| {
                let bounds = cover(view, size);
                // the window's corners, where the app draws its frame
                let corners = gpui_glass::window_frame::corners(window, cx);
                let _ = window.paint_image(view, bounds, corners, picture.clone(), 0, false);
                frost::offer(
                    window,
                    cx,
                    Some(Picture {
                        image: &picture,
                        size,
                    }),
                    bounds,
                );
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

/// The root of an example's window: `gpui_glass::app::root`.
pub fn root(cx: &App) -> Div {
    gpui_glass::app::root(cx)
}

/// `element` with its top left corner at `x`, `y` in the window.
pub fn place(x: f32, y: f32, element: impl IntoElement) -> Div {
    div().absolute().left(px(x)).top(px(y)).child(element)
}

/// The corners `GLASS_CORNERS` asks for: `round`, `squircle`, or a
/// smoothing and a scale.
fn corners(text: &str) -> Option<CornerStyle> {
    match text.trim() {
        "round" => Some(CornerStyle::ROUND),
        "squircle" => Some(CornerStyle::SQUIRCLE),
        numbers => {
            let (smoothing, scale) = numbers.split_once(',')?;
            Some(CornerStyle {
                smoothing: smoothing.trim().parse().ok()?,
                scale: scale.trim().parse().ok()?,
            })
        }
    }
}

/// The file `GLASS_SCREENSHOT` names, if it is set.
fn screenshot_path() -> Option<std::ffi::OsString> {
    std::env::var_os("GLASS_SCREENSHOT").filter(|p| !p.is_empty())
}

/// The screenshot hook: call [`Shot::frame`] at the top of the root view's
/// `render`.
#[derive(Default)]
pub struct Shot {
    started: bool,
}

impl Shot {
    /// Frames drawn before the picture is taken: the fonts are in and the
    /// backdrop is blurred by then.
    const FRAMES: u32 = 20;
    /// The pause between those frames, which gives the blur thread time.
    const PAUSE: Duration = Duration::from_millis(50);

    /// With `GLASS_SCREENSHOT` set, draw a few frames, save the window and
    /// quit. Otherwise nothing.
    ///
    /// The frames are drawn on a timer and not as the display asks for
    /// them: the window opens behind whatever has the keyboard, and a
    /// covered window is not asked for frames.
    pub fn frame(&mut self, window: &mut Window, cx: &mut App) {
        let Some(path) = screenshot_path().filter(|_| !self.started) else {
            return;
        };
        self.started = true;
        window
            .spawn(cx, async move |cx| {
                for _ in 0..Self::FRAMES {
                    cx.background_executor().timer(Self::PAUSE).await;
                    cx.update(|window, cx| {
                        window.refresh();
                        window.draw(cx).clear(cx);
                    })?;
                }
                cx.update(|window, cx| {
                    save(window, &path);
                    cx.quit();
                })
            })
            .detach();
    }
}

/// Write the window's last frame to `path` as an image.
fn save(window: &Window, path: &std::ffi::OsStr) {
    #[cfg(feature = "test-support")]
    {
        let saved = window
            .render_to_image()
            .map_err(|e| e.to_string())
            .and_then(|image| image.save(path).map_err(|e| e.to_string()));
        if let Err(e) = saved {
            eprintln!("cannot write {}: {e}", path.to_string_lossy());
        }
    }
    #[cfg(not(feature = "test-support"))]
    {
        let _ = window;
        eprintln!(
            "GLASS_SCREENSHOT needs --features test-support; {} was not written",
            path.to_string_lossy()
        );
    }
}

/// Start the app and open one window titled `title`, `size` points wide
/// and tall, whose root view `build` makes: `GlassApp`, with the
/// screenshot run's quiet window. `setup` runs first, after gpui-kit and
/// gpui-glass are initialized: the place for app-wide state.
pub fn run<V: Render + 'static>(
    title: &'static str,
    size: [f32; 2],
    assets: Assets,
    setup: impl FnOnce(&mut App) + 'static,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    let [width, height] = size;
    GlassApp::new(title)
        .size(width, height)
        .assets(assets)
        // a screenshot run leaves the keyboard where it is
        .focus(screenshot_path().is_none())
        .setup(move |cx| {
            setup(cx);
            // any example starts at the scale, density and colors of a
            // saved settings line, if `GLASS_SETTINGS` holds one
            let saved = std::env::var("GLASS_SETTINGS")
                .ok()
                .and_then(|line| InterfaceSettings::from_pref(&line));
            if let Some(saved) = saved {
                saved.apply(cx);
            }
            let corners = std::env::var("GLASS_CORNERS")
                .ok()
                .and_then(|text| corners(&text));
            if let Some(corners) = corners {
                theme::update(cx, |t| t.corners = corners);
            }
        })
        .run(build);
}
