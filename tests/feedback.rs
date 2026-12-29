//! The player, the loaders and the motion of panels and folding rows,
//! driven through the crate's public API with a simulated pointer and a
//! clock the test moves, in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test feedback
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_glass::feedback::{self, LoaderKind};
use gpui_glass::glass::GlassPanel;
use gpui_glass::motion::{self, Reveal};
use gpui_glass::player::{Peaks, Player, PLAYER_PLAY, PLAYER_STOP, PLAYER_WAVE};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

/// Let `seconds` pass on the test's clock and draw again.
fn wait(cx: &mut VisualTestContext, seconds: f32) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    redraw(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("nothing drawn as {selector}"))
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    redraw(cx);
}

/// What a player told its app.
#[derive(Default)]
struct Heard {
    looping: Cell<bool>,
    seeks: RefCell<Vec<f64>>,
    toggles: Cell<u32>,
    stops: Cell<u32>,
}

/// A 20 second clip in a 400 point player, with the playhead where the
/// test puts it.
struct Deck {
    peaks: Rc<Peaks>,
    position_s: f64,
    playing: bool,
    heard: Rc<Heard>,
}

const CLIP_S: f64 = 20.0;

impl Render for Deck {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (seeks, toggles, stops) = (self.heard.clone(), self.heard.clone(), self.heard.clone());
        let repeat = self.heard.clone();
        div().w(px(400.0)).child(
            Player::new("clip", &self.peaks, CLIP_S)
                .position(self.position_s)
                .playing(self.playing)
                .looping(repeat.looping.get())
                .on_loop(move |value, window, _| {
                    repeat.looping.set(value);
                    window.refresh();
                })
                .on_seek(move |seconds, _, _| seeks.seeks.borrow_mut().push(seconds))
                .on_toggle(move |_, _| toggles.toggles.set(toggles.toggles.get() + 1))
                .on_stop(move |_, _| stops.stops.set(stops.stops.get() + 1)),
        )
    }
}

fn deck(cx: &mut TestAppContext) -> (Entity<Deck>, &mut VisualTestContext, Rc<Heard>) {
    start(cx);
    let heard = Rc::new(Heard::default());
    let (view, cx) = cx.add_window_view({
        let heard = heard.clone();
        move |_, _| Deck {
            peaks: Rc::new(Peaks::of(&[0.1, 0.9, -0.4, 0.2])),
            position_s: 0.0,
            playing: false,
            heard,
        }
    });
    redraw(cx);
    (view, cx, heard)
}

#[gpui_kit::test]
fn player_menu_loops_and_switches_between_time_and_frequency(cx: &mut TestAppContext) {
    let (_, cx, heard) = deck(cx);
    let at = bounds(cx, PLAYER_WAVE).center();
    let menu = |cx: &mut VisualTestContext, keys: &str| {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        redraw(cx);
        cx.simulate_keystrokes(keys);
        redraw(cx);
    };
    menu(cx, "down enter");
    assert!(heard.looping.get());
    menu(cx, "down enter");
    assert!(!heard.looping.get());
    menu(cx, "down down down down enter");
    click(cx, at);
    assert!(heard.seeks.borrow().is_empty(), "FFT x is frequency");
    menu(cx, "down down down enter");
    click(cx, at);
    assert_eq!(*heard.seeks.borrow(), [10.0]);
    menu(cx, "down down enter");
    click(cx, at);
    assert_eq!(*heard.seeks.borrow(), [10.0, 10.0]);
}

#[gpui_kit::test]
fn player_lock_preserves_the_time_scale_and_seeking(cx: &mut TestAppContext) {
    let (_, cx, heard) = deck(cx);
    let at = bounds(cx, PLAYER_WAVE).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    redraw(cx);
    let lock = bounds(cx, gpui_glass::plot::PLOT_LOCK).center();
    for _ in 0..2 {
        click(cx, lock);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(120.))),
            ..Default::default()
        });
        redraw(cx);
        click(cx, point(at.x + px(100.), at.y));
    }
    assert_eq!(*heard.seeks.borrow(), [15., 12.5]);
}

#[gpui_kit::test]
fn wheel_zooms_time_around_the_pointer_and_alt_only_changes_gain(cx: &mut TestAppContext) {
    let (_, cx, heard) = deck(cx);
    let at = bounds(cx, PLAYER_WAVE).center();
    for alt in [true, false] {
        let modifiers = Modifiers {
            alt,
            ..Modifiers::none()
        };
        cx.simulate_mouse_move(at, None, modifiers);
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.0), px(120.0))),
            modifiers,
            ..Default::default()
        });
        redraw(cx);
        click(cx, point(at.x + px(100.0), at.y));
    }
    assert_eq!(*heard.seeks.borrow(), [15.0, 12.5]);
}

#[gpui_kit::test]
fn a_press_in_the_waveform_seeks_to_the_time_under_it(cx: &mut TestAppContext) {
    let (_, cx, heard) = deck(cx);
    let wave = bounds(cx, PLAYER_WAVE);
    assert_eq!(wave.size.width, px(400.0), "the waveform fills the player");
    // a quarter of the way along a 20 second clip
    click(cx, point(wave.left() + px(100.0), wave.center().y));
    assert_eq!(heard.seeks.borrow().as_slice(), [5.0]);
    // the very end
    click(cx, point(wave.right() - px(0.5), wave.center().y));
    let last = *heard.seeks.borrow().last().expect("a seek");
    assert!((last - CLIP_S).abs() < 0.05, "{last}");
}

#[gpui_kit::test]
fn a_drag_scrubs_and_stays_inside_the_clip(cx: &mut TestAppContext) {
    let (_, cx, heard) = deck(cx);
    let wave = bounds(cx, PLAYER_WAVE);
    let y = wave.center().y;
    let at = |x: f32| point(wave.left() + px(x), y);
    cx.simulate_mouse_move(at(40.0), None, Modifiers::none());
    cx.simulate_mouse_down(at(40.0), MouseButton::Left, Modifiers::none());
    redraw(cx);
    cx.simulate_mouse_move(at(200.0), MouseButton::Left, Modifiers::none());
    redraw(cx);
    // past the right end, and outside the waveform: held at the end
    cx.simulate_mouse_move(at(900.0), MouseButton::Left, Modifiers::none());
    redraw(cx);
    cx.simulate_mouse_up(at(900.0), MouseButton::Left, Modifiers::none());
    redraw(cx);
    let seeks = heard.seeks.borrow().clone();
    assert_eq!(seeks.len(), 3, "the press and two moves: {seeks:?}");
    for (seek, expected) in seeks.iter().zip([2.0, 10.0, CLIP_S]) {
        assert!((seek - expected).abs() < 1e-6, "{seek} for {expected}");
    }
    // once the button is up, a move over the waveform seeks nothing
    cx.simulate_mouse_move(at(300.0), None, Modifiers::none());
    redraw(cx);
    assert_eq!(heard.seeks.borrow().len(), 3);
}

#[gpui_kit::test]
fn the_buttons_report_play_and_stop(cx: &mut TestAppContext) {
    let (view, cx, heard) = deck(cx);
    let play = bounds(cx, PLAYER_PLAY).center();
    click(cx, play);
    assert_eq!(heard.toggles.get(), 1);
    let stop = bounds(cx, PLAYER_STOP).center();
    click(cx, stop);
    assert_eq!(heard.stops.get(), 1);
    assert!(heard.seeks.borrow().is_empty(), "a button is not a seek");
    // a playing clip keeps drawing, and the buttons still answer
    view.update(cx, |deck, cx| {
        deck.playing = true;
        deck.position_s = 3.0;
        cx.notify();
    });
    redraw(cx);
    click(cx, play);
    assert_eq!(heard.toggles.get(), 2);
}

/// A panel of the test's own: a header and a 200 point body.
struct Folding {
    minimized: bool,
    tab: u8,
}

const PANEL: &str = "folding-panel";
const BODY: &str = "folding-body";

impl Render for Folding {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            div().debug_selector(|| PANEL.into()).child(
                GlassPanel::<u8>::new("panel", 240.0, "Panel")
                    .minimized(self.minimized)
                    .tabs(
                        vec![(0, "One".into()), (1, "Two".into())],
                        Some(self.tab),
                        |_, _, _| {},
                    )
                    .body(div().debug_selector(|| BODY.into()).h(px(200.0))),
            ),
        )
    }
}

#[gpui_kit::test]
fn a_panel_folds_to_its_header_over_the_fold_time(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Folding {
        minimized: false,
        tab: 0,
    });
    redraw(cx);
    let height = |cx: &mut VisualTestContext| f32::from(bounds(cx, PANEL).size.height);
    let open = height(cx);
    assert!(open > 200.0, "the body shows: {open}");

    view.update(cx, |panel, cx| {
        panel.minimized = true;
        cx.notify();
    });
    redraw(cx);
    assert_eq!(height(cx), open, "the fold begins where the panel was");
    wait(cx, motion::FOLD_S * 0.5);
    let mid = height(cx);
    assert!(mid < open && mid > 60.0, "on its way: {mid}");
    assert!(
        cx.debug_bounds(BODY).is_some(),
        "the body stays for the fold"
    );
    wait(cx, motion::FOLD_S * 0.6);
    let folded = height(cx);
    assert!(folded < 70.0, "only the header is left: {folded}");
    assert!(cx.debug_bounds(BODY).is_none());

    // and back, to the height it had
    view.update(cx, |panel, cx| {
        panel.minimized = false;
        cx.notify();
    });
    redraw(cx);
    wait(cx, motion::FOLD_S * 0.5);
    let mid = height(cx);
    assert!(mid > folded && mid < open, "on its way back: {mid}");
    wait(cx, motion::FOLD_S * 0.6);
    redraw(cx);
    assert_eq!(height(cx), open);
}

#[gpui_kit::test]
fn with_less_motion_a_panel_folds_at_once(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = cx.add_window_view(|_, _| Folding {
        minimized: false,
        tab: 0,
    });
    redraw(cx);
    view.update(cx, |panel, cx| {
        panel.minimized = true;
        cx.notify();
    });
    redraw(cx);
    assert!(cx.debug_bounds(BODY).is_none());
    assert!(f32::from(bounds(cx, PANEL).size.height) < 70.0);
}

/// Rows that fold, with something under them.
struct Rows {
    open: bool,
}

const UNDER: &str = "under-the-rows";

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.0))
            .flex()
            .flex_col()
            .child(Reveal::new("rows", self.open).child(div().h(px(100.0))))
            .child(div().debug_selector(|| UNDER.into()).h(px(10.0)))
    }
}

#[gpui_kit::test]
fn revealed_rows_slide_open_and_move_what_is_under_them(cx: &mut TestAppContext) {
    start(cx);
    let (view, cx) = cx.add_window_view(|_, _| Rows { open: false });
    redraw(cx);
    let top = |cx: &mut VisualTestContext| f32::from(bounds(cx, UNDER).top());
    assert_eq!(top(cx), 0.0, "closed rows take no room");

    view.update(cx, |rows, cx| {
        rows.open = true;
        cx.notify();
    });
    // the first frame measures the rows; the move runs from the next
    redraw(cx);
    wait(cx, motion::FOLD_S * 0.5);
    let mid = top(cx);
    assert!(mid > 0.0 && mid < 100.0, "on its way: {mid}");
    wait(cx, motion::FOLD_S * 0.6);
    assert_eq!(top(cx), 100.0);

    view.update(cx, |rows, cx| {
        rows.open = false;
        cx.notify();
    });
    redraw(cx);
    wait(cx, motion::FOLD_S * 0.5);
    let mid = top(cx);
    assert!(mid > 0.0 && mid < 100.0, "on its way back: {mid}");
    wait(cx, motion::FOLD_S * 0.6);
    assert_eq!(top(cx), 0.0);
}

/// Draws the numbers the motion helpers give and keeps them.
struct Numbers {
    key: u32,
    switched: Rc<Cell<f32>>,
    phase: Rc<Cell<f32>>,
}

impl Render for Numbers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.switched
            .set(motion::switched("swap", self.key, window, cx));
        self.phase
            .set(motion::phase("turn", Duration::from_secs(1), window, cx));
        div()
            .flex()
            .children(LoaderKind::ALL.map(|kind| feedback::Loader::new(kind.label(), kind)))
            .child(feedback::skeleton("block").width(80.0))
            .child(feedback::skeleton_lines("lines", 3))
    }
}

#[gpui_kit::test]
fn swapped_content_comes_in_and_a_phase_runs_with_the_clock(cx: &mut TestAppContext) {
    start(cx);
    let (switched, phase) = (Rc::new(Cell::new(-1.0)), Rc::new(Cell::new(-1.0)));
    let (view, cx) = cx.add_window_view({
        let (switched, phase) = (switched.clone(), phase.clone());
        |_, _| Numbers {
            key: 0,
            switched,
            phase,
        }
    });
    redraw(cx);
    assert_eq!(switched.get(), 1.0, "nothing comes in when first drawn");
    assert_eq!(phase.get(), 0.0);

    // the loaders and skeletons draw, and the phase follows the clock
    wait(cx, 0.25);
    assert!((phase.get() - 0.25).abs() < 1e-3, "{}", phase.get());
    wait(cx, 1.0);
    assert!((phase.get() - 0.25).abs() < 1e-3, "a whole turn later");

    view.update(cx, |numbers, cx| {
        numbers.key = 1;
        cx.notify();
    });
    redraw(cx);
    assert_eq!(switched.get(), 0.0, "a new key starts over");
    wait(cx, motion::SWITCH_S * 0.5);
    let mid = switched.get();
    assert!(mid > 0.0 && mid < 1.0, "{mid}");
    wait(cx, motion::SWITCH_S * 0.6);
    assert_eq!(switched.get(), 1.0);

    // with less motion asked for, a swap lands at once and a phase stands still
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |numbers, cx| {
        numbers.key = 2;
        cx.notify();
    });
    wait(cx, 0.4);
    assert_eq!(switched.get(), 1.0);
    assert_eq!(phase.get(), 0.0);
}
