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

// each example uses its own part of this module
#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use gpui_glass::app::GlassApp;
use gpui_glass::frost::{self, Picture};
use gpui_glass::icons::Assets;
use gpui_glass::settings::InterfaceSettings;
use gpui_kit::*;

/// Size of the [`rings`] picture, in pixels.
pub const PICTURE: [u32; 2] = [640, 400];

/// Rings in two colors over a dark ground, as BGRA rows: something with
/// enough contrast to show through frosted glass.
pub fn rings() -> Arc<RenderImage> {
    let [w, h] = PICTURE;
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - w as f32 * 0.38;
            let dy = y as f32 - h as f32 * 0.55;
            let wave = ((dx * dx + dy * dy).sqrt() * 0.11).sin();
            // blue crests and rose troughs, kept dim so the panels lead
            let (r, g, b) = if wave > 0.0 {
                (0.20 * wave, 0.32 * wave, 0.62 * wave)
            } else {
                (-0.58 * wave, -0.24 * wave, -0.38 * wave)
            };
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            bgra.extend_from_slice(&[byte(b), byte(g), byte(r), 255]);
        }
    }
    frost::image_from_bgra(w, h, bgra)
}

/// The scene: `picture` (of `size` pixels) filling the window, and offered
/// to the frosted glass every frame.
pub fn scene(picture: Arc<RenderImage>, size: [u32; 2]) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let _ = window.paint_image(
                bounds,
                bounds,
                Corners::default(),
                picture.clone(),
                0,
                false,
            );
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
}

/// The root of an example's window: `gpui_glass::app::root`.
pub fn root(cx: &App) -> Div {
    gpui_glass::app::root(cx)
}

/// `element` with its top left corner at `x`, `y` in the window.
pub fn place(x: f32, y: f32, element: impl IntoElement) -> Div {
    div().absolute().left(px(x)).top(px(y)).child(element)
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
        })
        .run(build);
}
