//! Starting an app in one call: [`GlassApp`] starts gpui with the crate's
//! assets, initializes gpui-kit and this crate, opens one window on the
//! app's root view and quits when the last window closes. [`root`] is the
//! element that root view returns.
//!
//! ```no_run
//! use gpui_glass::app::{self, GlassApp};
//! use gpui_glass::app_layout::{Layout, Section};
//! use gpui_kit::*;
//!
//! struct Main;
//!
//! impl Render for Main {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app::root(cx).child(
//!             Layout::row("main")
//!                 .child(Section::new("side").title("Files").size(240.0))
//!                 .child(Section::new("body").title("Editor")),
//!         )
//!     }
//! }
//!
//! fn main() {
//!     GlassApp::new("My app").size(1100.0, 700.0).run(|_, _| Main);
//! }
//! ```
//!
//! Nothing here is required: an app that needs more than one window, its
//! own window options or another start order does the same few steps
//! itself (see the [crate] documentation).

use gpui_kit::*;

use super::icons::Assets;
use super::theme::{self, pal};
use super::window_frame;

type Setup = Box<dyn FnOnce(&mut App)>;

/// An app with one window, about to start.
pub struct GlassApp {
    title: SharedString,
    size: [f32; 2],
    min_size: Option<[f32; 2]>,
    assets: Assets,
    focus: bool,
    setup: Option<Setup>,
    menus: Vec<Menu>,
}

impl GlassApp {
    /// An app whose window is titled `title`, 1100 by 700 points.
    pub fn new(title: impl Into<SharedString>) -> Self {
        GlassApp {
            title: title.into(),
            size: [1100.0, 700.0],
            min_size: None,
            assets: Assets::new(),
            focus: true,
            setup: None,
            menus: Vec::new(),
        }
    }

    /// The size of the window's content when it opens, in points: a title
    /// bar comes on top of it. The window opens centered.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }

    /// The smallest the user can make the window, in points.
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some([width, height]);
        self
    }

    /// The asset source, when the app has icon sets of its own:
    /// `Assets::new().with::<MyIcons>()`.
    pub fn assets(mut self, assets: Assets) -> Self {
        self.assets = assets;
        self
    }

    /// Whether the window takes the keyboard when it opens (it does by
    /// default). Off, it opens behind the window in front.
    pub fn focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    /// Run `setup` once gpui-kit and gpui-glass are initialized and before
    /// the window opens: the place for the app's globals, key bindings,
    /// [`settings::init`](crate::settings::init) and
    /// [`help::set_docs_base`](crate::help::set_docs_base).
    pub fn setup(mut self, setup: impl FnOnce(&mut App) + 'static) -> Self {
        self.setup = Some(Box::new(setup));
        self
    }

    /// The app's menus, the first being the app's own (About, Settings,
    /// Quit). macOS shows them in the system's menu bar; on the other
    /// platforms a [`MenuBar`](crate::menu_bar::MenuBar) in the root view
    /// does.
    ///
    /// They are set after [`setup`](Self::setup) has run, whatever the
    /// order of the calls, so a Mac's menus find the key bindings made
    /// there. To change them later (a check mark), call `cx.set_menus(..)`
    /// with all of them again.
    pub fn menus(mut self, menus: impl IntoIterator<Item = Menu>) -> Self {
        self.menus = menus.into_iter().collect();
        self
    }

    /// Start the app and open the window on the view `build` makes. This
    /// returns when the app quits, which it does when its last window
    /// closes. If the window cannot be opened, the reason is written to
    /// standard error and the app quits.
    pub fn run<V: Render + 'static>(
        self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    ) {
        let GlassApp {
            title,
            size,
            min_size,
            assets,
            focus,
            setup,
            menus,
        } = self;
        gpui_kit::application().with_assets(assets).run(move |cx| {
            gpui_kit::init(cx);
            crate::init(cx);
            if let Some(setup) = setup {
                setup(cx);
            }
            if !menus.is_empty() {
                cx.set_menus(menus);
            }
            let points = |[w, h]: [f32; 2]| gpui_kit::size(px(w), px(h));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    points(size),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(title),
                    ..Default::default()
                }),
                window_min_size: min_size.map(points),
                focus,
                ..Default::default()
            };
            if focus {
                // GPUI's window focus makes the window key, but an app
                // launched from a terminal or an IDE may still be inactive
                // on macOS. Activate the application separately so the new
                // window can actually come in front.
                cx.activate(true);
            }
            open_main_window(options, cx, build);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
        });
    }
}

/// Ask gpui for the app's window on the view `build` makes.
///
/// gpui opens a window on a later turn of its loop and hands back a task
/// that is done when the window is open. gpui documents that dropping the
/// task before then cancels the window, so it is awaited in a detached
/// task of its own, which is also where a failure shows: the reason is
/// written to standard error and the app quits.
fn open_main_window<V: Render + 'static>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    let opened = window_frame::open(options, cx, |window, cx| cx.new(|cx| build(window, cx)));
    cx.spawn(async move |cx| {
        if let Err(e) = opened.await {
            eprintln!("cannot open the window: {e}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// The root of a window drawn with this crate: it fills the window with
/// the ground color and sets the Geist face and the ink, and its children
/// can be placed absolutely over each other (the scene, then a
/// [`Layout`](crate::app_layout::Layout) or the panels, then a toolbar).
/// While [debug mode](crate::debug)'s overlay is on, it is drawn here.
pub fn root(cx: &App) -> Div {
    let p = pal(cx);
    window_frame::rounded(div(), cx)
        .size_full()
        .relative()
        .overflow_hidden()
        .bg(p.ground)
        .font_family(theme::FONT)
        .text_color(p.ink)
        // debug mode's outlines, drawn over everything while they are on
        .children(crate::debug::overlay(cx))
}

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests {
    use gpui_kit::*;
    // the gpui glob brings its own `test` macro; the gpui test names its in full
    use core::prelude::v1::test;

    use super::{open_main_window, root};

    /// The least root view.
    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            root(cx)
        }
    }

    /// gpui 0.3.0 opens windows on a later turn of its loop: nothing is
    /// open when the call returns, and the window is there once the loop
    /// has run.
    #[gpui_kit::test]
    fn the_window_opens_once_gpui_has_run(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
            open_main_window(WindowOptions::default(), cx, |_, _| Blank);
            assert!(cx.windows().is_empty(), "gpui opens the window later");
        });
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
    }
}
