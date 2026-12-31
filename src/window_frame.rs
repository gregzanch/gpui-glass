//! The frame of a window the desktop does not frame itself.
//!
//! macOS, Windows, KDE and X11 desktops draw a title bar around an app's
//! window. GNOME on Wayland leaves it to the app. There a window opened by
//! [`GlassApp`](crate::app::GlassApp) or [`open`] draws its own: a title
//! bar to move the window by, buttons to minimize, maximize and close it,
//! rounded corners, a shadow and edges to resize it by. Everywhere else
//! this module draws nothing and [`content`] is the whole window.
//!
//! The title bar shows all three buttons that the compositor can carry
//! out, also where GNOME is set to show only Close (as it comes). They are
//! on the side the desktop has its Close button. A double click on the bar
//! maximizes, and a right click opens the window's menu.
//!
//! # What an app has to know
//!
//! - The root view fills the part of the window inside the frame. Its size
//!   is [`content`]`(window, cx).size`, which is less than
//!   `window.viewport_size()`: that counts the shadow and the title bar.
//!   Positions of the pointer are still measured from the corner of the
//!   whole window, so subtract [`content`]'s `origin` from them to compare
//!   them with something placed in the root view.
//! - gpui cuts children off at a rectangle, not at a round corner. What is
//!   drawn into a corner of the window has to be rounded by [`corners`].
//!   [`app::root`](crate::app::root) does that for the ground color.
//! - Change the title with [`set_title`] and ask before closing with
//!   [`on_should_close`]. gpui's own calls do not reach a title bar that is
//!   drawn here.
//!
//! ```no_run
//! use gpui_glass::prelude::*;
//! use gpui_glass::window_frame;
//!
//! struct Main;
//!
//! impl Render for Main {
//!     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let room = window_frame::content(window, cx).size;
//!         app::root(cx).child(format!("{} by {}", room.width, room.height))
//!     }
//! }
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::{
    window_corner_radii, window_paddings, Icon, IconName, Sizable, TitleBar,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::debug::{Mark, Marked};
use super::theme::{self, pal};

/// Corner radius of a window that is framed here, in points: what GNOME's
/// own apps have.
pub const RADIUS: f32 = 12.0;

/// Height of the title bar, in points. Like the title bars desktops draw,
/// it does not follow the interface scale.
pub const TITLE_BAR_H: f32 = 36.0;

/// The shadow's room around the window, which gpui-component's border
/// keeps, in points.
const SHADOW: f32 = 20.0;
/// The line gpui-component draws around the window, in points.
const LINE: f32 = 1.0;
/// Side of a window button and the gap between two, in points.
const BUTTON: f32 = 24.0;
const BUTTON_GAP: f32 = 8.0;
/// From the buttons to the window's side, in points.
const BUTTON_INSET: f32 = 8.0;
/// Text size of the title, in points.
const TITLE_PT: f32 = 13.0;

type ShouldClose = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// What is said about one framed window from outside of its frame.
#[derive(Default)]
struct Framed {
    title: RefCell<SharedString>,
    should_close: RefCell<Option<ShouldClose>>,
}

/// The windows with a [`Frame`].
#[derive(Default)]
struct Frames {
    windows: HashMap<WindowId, Rc<Framed>>,
    /// The corners of the window being drawn, for [`rounded`].
    drawing: Corners<Pixels>,
}

impl Global for Frames {}

fn framed(window: &Window, cx: &App) -> Option<Rc<Framed>> {
    let id = window.window_handle().window_id();
    cx.try_global::<Frames>()?.windows.get(&id).cloned()
}

/// Whether the app has to draw the title bar of `window` now.
fn has_bar(window: &Window) -> bool {
    matches!(window.window_decorations(), Decorations::Client { .. }) && !window.is_fullscreen()
}

/// The part of the window the root view fills, in points from the corner
/// of the whole window: inside the shadow and under the title bar where
/// they are drawn by the app, and the whole window elsewhere.
pub fn content(window: &Window, cx: &App) -> Bounds<Pixels> {
    let mut edges = Edges::default();
    if let Decorations::Client { tiling } = window.window_decorations() {
        let line = |tiled: bool| if tiled { px(0.0) } else { px(LINE) };
        edges = window_paddings(window);
        edges.top += line(tiling.top);
        edges.right += line(tiling.right);
        edges.bottom += line(tiling.bottom);
        edges.left += line(tiling.left);
        if has_bar(window) && framed(window, cx).is_some() {
            edges.top += px(TITLE_BAR_H);
        }
    }
    let whole = window.viewport_size();
    Bounds::new(
        point(edges.left, edges.top),
        size(
            (whole.width - edges.left - edges.right).max(px(0.0)),
            (whole.height - edges.top - edges.bottom).max(px(0.0)),
        ),
    )
}

/// The corners of [`content`], for a picture or a fill that reaches them.
/// They are square under a title bar, at a side the window is tiled or
/// maximized against, and wherever the desktop frames the window.
pub fn corners(window: &Window, cx: &App) -> Corners<Pixels> {
    // the content is inside the line, so its corners are that much tighter
    let mut corners = window_corner_radii(window, cx).map(|r| (*r - px(LINE)).max(px(0.0)));
    if has_bar(window) && framed(window, cx).is_some() {
        corners.top_left = px(0.0);
        corners.top_right = px(0.0);
    }
    corners
}

/// `root` with the corners of the framed window being drawn.
pub(crate) fn rounded(root: Div, cx: &App) -> Div {
    let Some(frames) = cx.try_global::<Frames>() else {
        return root;
    };
    let r = frames.drawing;
    root.rounded_tl(r.top_left)
        .rounded_tr(r.top_right)
        .rounded_bl(r.bottom_left)
        .rounded_br(r.bottom_right)
}

/// Name the window `title`, in the title bar and in the desktop's lists of
/// windows.
pub fn set_title(title: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let title = title.into();
    window.set_window_title(&title);
    if let Some(framed) = framed(window, cx) {
        framed.title.replace(title);
        window.refresh();
    }
}

/// Ask `f` whenever the user closes the window, by its button or in any
/// other way the desktop has. The window stays open if it returns false.
/// This is gpui's `on_window_should_close` for the framed window too; it
/// replaces what was asked before.
pub fn on_should_close(
    window: &mut Window,
    cx: &mut App,
    f: impl Fn(&mut Window, &mut App) -> bool + 'static,
) {
    let f: ShouldClose = Rc::new(f);
    if let Some(framed) = framed(window, cx) {
        framed.should_close.replace(Some(f.clone()));
    }
    window.on_window_should_close(cx, move |window, cx| f(window, cx));
}

/// How often a window that is not the active one may draw. gpui holds it
/// to 30 frames a second, so of two windows side by side one always moves
/// in steps. An interval the app chose is kept.
fn full_rate_unless_asked(asked: Option<Duration>) -> Option<Duration> {
    asked.filter(|_| asked != WindowOptions::default().inactive_frame_interval)
}

/// Open a window on the view `build` makes, framed where the desktop does
/// not do it. [`GlassApp`](crate::app::GlassApp) opens its window with
/// this; use it in place of `gpui_kit::open_window` for the others.
///
/// The window draws at the full rate of its screen while another window is
/// the active one: gpui's own limit for that,
/// `WindowOptions::inactive_frame_interval`, is lifted unless `options` has
/// an interval other than gpui's default. A window in which nothing moves
/// draws nothing either way.
///
/// The size in `options` is that of [`content`]: the frame is added around
/// it. As with gpui, dropping the task before the window is open cancels
/// it, so await or detach it.
///
/// # Errors
///
/// The task fails when the platform cannot open the window.
pub fn open<V: Render + 'static>(
    mut options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<(AnyWindowHandle, Entity<V>)>> {
    options.inactive_frame_interval = full_rate_unless_asked(options.inactive_frame_interval);
    let title = options
        .titlebar
        .as_ref()
        .and_then(|bar| bar.title.clone())
        .unwrap_or_default();
    // who frames the window is known once it is open, and its least size
    // cannot be changed then
    if cfg!(target_os = "linux") {
        options.window_min_size = options
            .window_min_size
            .map(|least| least + size(px(2.0 * LINE), px(2.0 * LINE + TITLE_BAR_H)));
    }
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        let framed = register(title, window, cx);
        make_room(window);
        let view = build(window, cx);
        cx.new(|cx| Frame::new(view, framed, window, cx))
    });
    cx.spawn(async move |cx| {
        let (window, frame) = opened.await?;
        let view = cx.update(|cx| frame.read(cx).view.clone());
        Ok((window, view))
    })
}

/// Note that `window` has a [`Frame`].
fn register(title: SharedString, window: &Window, cx: &mut App) -> Rc<Framed> {
    let framed = Rc::new(Framed {
        title: RefCell::new(title),
        should_close: RefCell::default(),
    });
    let id = window.window_handle().window_id();
    cx.default_global::<Frames>()
        .windows
        .insert(id, framed.clone());
    framed
}

/// Make a new window larger by what its frame takes, so that the content
/// has the size that was asked for.
fn make_room(window: &mut Window) {
    let windowed = matches!(window.window_bounds(), WindowBounds::Windowed(_));
    if !has_bar(window) || !windowed {
        return;
    }
    let around = 2.0 * (SHADOW + LINE);
    let asked = window.viewport_size();
    // the border says the same when it is drawn; the platform needs it now
    // to tell the compositor which part is the window
    window.set_client_inset(px(SHADOW));
    window.resize(asked + size(px(around), px(around + TITLE_BAR_H)));
}

/// The view a framed window opens on: the title bar, then the app's view.
struct Frame<V> {
    view: Entity<V>,
    framed: Rc<Framed>,
}

impl<V: Render + 'static> Frame<V> {
    fn new(
        view: Entity<V>,
        framed: Rc<Framed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = window.window_handle().window_id();
        cx.on_release(move |_, cx| {
            cx.default_global::<Frames>().windows.remove(&id);
        })
        .detach();
        // the title is dimmed while another window is in front
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        Frame { view, framed }
    }
}

impl<V: Render + 'static> Render for Frame<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let corners = corners(window, cx);
        cx.default_global::<Frames>().drawing = corners;
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(has_bar(window), |frame| {
                frame.child(title_bar(&self.framed, window, cx))
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(self.view.clone()),
            )
    }
}

fn title_bar(framed: &Rc<Framed>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let p = pal(cx);
    let active = window.is_window_active();
    let layout = cx.button_layout();
    let on_left = layout.is_some_and(|l| l.left.contains(&Some(WindowButton::Close)));
    let buttons = buttons(on_left, window.window_controls())
        .into_iter()
        .map(|button| window_button(button, framed.clone(), window, cx))
        .collect::<Vec<_>>();
    let room = BUTTON_INSET + 3.0 * (BUTTON + BUTTON_GAP);
    // moves the window, maximizes it and opens its menu; its own buttons
    // would follow GNOME's setting, which leaves out all but Close
    TitleBar::new()
        .window_controls(false)
        .h(px(TITLE_BAR_H))
        .pl(px(0.0))
        .bg(p.ground)
        .border_b(px(0.0))
        .font_family(theme::FONT)
        .child(
            div()
                .absolute()
                .inset_0()
                .px(px(room))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(TITLE_PT))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if active { p.ink } else { p.muted })
                        .child(framed.title.borrow().clone()),
                ),
        )
        .child(
            div()
                .w_full()
                .h_full()
                .px(px(BUTTON_INSET))
                .flex()
                .items_center()
                .gap(px(BUTTON_GAP))
                .when(!on_left, |row| row.justify_end())
                .children(buttons),
        )
}

/// The buttons from left to right, without what the compositor cannot do.
fn buttons(on_left: bool, can: WindowControls) -> Vec<WindowButton> {
    let order = if on_left {
        [
            WindowButton::Close,
            WindowButton::Minimize,
            WindowButton::Maximize,
        ]
    } else {
        [
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ]
    };
    order
        .into_iter()
        .filter(|button| match button {
            WindowButton::Minimize => can.minimize,
            WindowButton::Maximize => can.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

fn window_button(
    button: WindowButton,
    framed: Rc<Framed>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let p = pal(cx);
    let (id, name, icon) = match button {
        WindowButton::Minimize => ("minimize-window", "Minimize", IconName::WindowMinimize),
        WindowButton::Maximize if window.is_maximized() => {
            ("maximize-window", "Restore", IconName::WindowRestore)
        }
        WindowButton::Maximize => ("maximize-window", "Maximize", IconName::WindowMaximize),
        WindowButton::Close => ("close-window", "Close", IconName::WindowClose),
    };
    let ink = if window.is_window_active() {
        p.ink
    } else {
        p.muted
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .size(px(BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(p.chip)
        .text_color(ink)
        .hover(|s| s.bg(p.chip_hover))
        .active(|s| s.opacity(0.7))
        // a press here neither moves the window nor takes the keyboard
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            match button {
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
                WindowButton::Close => close(&framed, window, cx),
            }
        })
        .child(Icon::new(icon).small())
        .mark(Mark::new(Role::Button, name))
}

/// Close the window unless the app objects.
fn close(framed: &Framed, window: &mut Window, cx: &mut App) {
    // not borrowed while it runs: it may ask for another one
    let should_close = framed.should_close.borrow().clone();
    if should_close.is_none_or(|f| f(window, cx)) {
        window.remove_window();
    }
}

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests {
    use std::cell::Cell;

    use gpui_kit::test::TestQueryExt;
    // the gpui glob brings its own `test` macro; the gpui test names its in full
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn a_window_beside_the_active_one_is_not_held_back() {
        let gpui = WindowOptions::default().inactive_frame_interval;
        assert!(gpui.is_some(), "gpui has no limit to lift any more");
        assert_eq!(full_rate_unless_asked(gpui), None);
        assert_eq!(full_rate_unless_asked(None), None);
        let own = Some(Duration::from_millis(100));
        assert_eq!(full_rate_unless_asked(own), own);
    }

    /// A root view that notes where it was drawn.
    #[derive(Default)]
    struct Page {
        drawn: Rc<Cell<Bounds<Pixels>>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let drawn = self.drawn.clone();
            crate::app::root(cx).child(
                canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
        }
    }

    fn window(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
        let opened = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
            open(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| Page::default())
            })
        });
        let found = Rc::new(RefCell::new(None));
        cx.update(|cx| {
            let found = found.clone();
            cx.spawn(async move |_| {
                found.replace(opened.await.ok());
            })
            .detach();
        });
        cx.run_until_parked();
        let (window, page) = found.take().expect("the window opened");
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        (page, cx)
    }

    fn decorate(cx: &mut VisualTestContext, decorations: Decorations) {
        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_decorations_change(window, decorations);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn drawn(page: &Entity<Page>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
        cx.update(|_, cx| page.read(cx).drawn.get())
    }

    const FREE: Decorations = Decorations::Client {
        tiling: Tiling {
            top: false,
            left: false,
            right: false,
            bottom: false,
        },
    };

    #[gpui_kit::test]
    fn a_window_the_desktop_frames_is_all_content(cx: &mut TestAppContext) {
        let (page, cx) = window(cx);
        let (content, corners, whole) = cx.update(|window, cx| {
            (
                content(window, cx),
                corners(window, cx),
                window.viewport_size(),
            )
        });
        assert_eq!(content, Bounds::new(point(px(0.0), px(0.0)), whole));
        assert_eq!(corners, Corners::default());
        assert_eq!(drawn(&page, cx), content);
        let labels = cx.update(|window, _| window.elements().len());
        assert_eq!(labels, 0, "no title bar, so no buttons");
    }

    #[gpui_kit::test]
    fn the_root_view_is_drawn_where_content_says(cx: &mut TestAppContext) {
        let (page, cx) = window(cx);
        for decorations in [
            FREE,
            Decorations::Client {
                tiling: Tiling::tiled(),
            },
            Decorations::Client {
                tiling: Tiling {
                    top: true,
                    left: true,
                    ..Default::default()
                },
            },
        ] {
            decorate(cx, decorations);
            let content = cx.update(|window, cx| content(window, cx));
            assert_eq!(drawn(&page, cx), content, "{decorations:?}");
            assert!(content.top() >= px(TITLE_BAR_H));
        }
    }

    #[gpui_kit::test]
    fn only_the_free_corners_under_the_bar_are_round(cx: &mut TestAppContext) {
        let (_, cx) = window(cx);
        decorate(cx, FREE);
        let round = px(RADIUS - LINE);
        let corners_now = |cx: &mut VisualTestContext| cx.update(|w, cx| corners(w, cx));
        assert_eq!(
            corners_now(cx),
            Corners {
                bottom_left: round,
                bottom_right: round,
                ..Default::default()
            }
        );
        decorate(
            cx,
            Decorations::Client {
                tiling: Tiling::tiled(),
            },
        );
        assert_eq!(corners_now(cx), Corners::default());
    }

    #[gpui_kit::test]
    fn the_close_button_asks_first(cx: &mut TestAppContext) {
        let (_, cx) = window(cx);
        decorate(cx, FREE);
        let may = Rc::new(Cell::new(false));
        let asked = may.clone();
        cx.update(|window, cx| on_should_close(window, cx, move |_, _| asked.get()));
        let close = cx.update(|window, _| window.find_by_label("Close").bounds().center());
        cx.simulate_click(close, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1, "the app said no");
        may.set(true);
        cx.simulate_click(close, Modifiers::none());
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }

    #[test]
    fn close_is_outermost_and_what_cannot_be_done_is_left_out() {
        use WindowButton::{Close, Maximize, Minimize};
        let all = WindowControls::default();
        assert_eq!(buttons(false, all), [Minimize, Maximize, Close]);
        assert_eq!(buttons(true, all), [Close, Minimize, Maximize]);
        let none = WindowControls {
            minimize: false,
            maximize: false,
            ..all
        };
        assert_eq!(buttons(false, none), [Close]);
    }
}
