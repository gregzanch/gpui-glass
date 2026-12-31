//! A picture that moves behind the glass.
//!
//! [`LivePicture`] is a view that fills its parent with an animation and
//! offers every frame of it to the frosted panels over it ([`frost`]).
//! The animation is a [`Painter`]: something that can fill a buffer of
//! pixels for a moment in time. It runs on a thread of its own, so a frame
//! that takes long to paint slows the picture down and not the app.
//!
//! [`Hopf`] is one to start with. A closure does as well:
//!
//! ```no_run
//! use gpui_glass::live::{Canvas, LivePicture};
//! use gpui_glass::prelude::*;
//!
//! struct Main {
//!     backdrop: Entity<LivePicture>,
//! }
//!
//! impl Main {
//!     fn new(cx: &mut Context<Self>) -> Self {
//!         // a glow that breathes
//!         let glow = |time: f32, canvas: Canvas<'_>| {
//!             let [w, h] = canvas.size;
//!             for (i, pixel) in canvas.bgra.chunks_exact_mut(4).enumerate() {
//!                 let [x, y] = [i % w, i / w].map(|v| v as f32);
//!                 let far = (x / w as f32 - 0.5).hypot(y / h as f32 - 0.5);
//!                 let light = (1.0 - far * (1.6 + 0.4 * time.sin())).max(0.0);
//!                 pixel.copy_from_slice(&[(light * 160.0) as u8, 40, 30, 255]);
//!             }
//!         };
//!         Main { backdrop: cx.new(|_| LivePicture::new(glow)) }
//!     }
//! }
//!
//! impl Render for Main {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app::root(cx)
//!             .child(self.backdrop.clone())
//!             .child(frosted_glass(15.0, cx).m(px(80.0)).p(px(20.0)).child("Over it"))
//!     }
//! }
//! ```
//!
//! With less motion asked for (`App::reduce_motion`) the picture stands
//! still. While its window is covered it is not painted at all.

mod hopf;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::frost::{self, Picture};
use crate::window_frame;

pub use hopf::Hopf;

/// The pixels of one frame, for a [`Painter`] to fill.
pub struct Canvas<'a> {
    /// Its width and height in pixels; neither is 0.
    pub size: [usize; 2],
    /// The rows from the top, 4 bytes a pixel: blue, green, red and an
    /// alpha to leave at 255. It comes in black.
    pub bgra: &'a mut [u8],
}

/// Something that paints an animation, a moment at a time, on a thread of
/// its own.
pub trait Painter: Send + 'static {
    /// Fill `canvas` with the picture at `time`, in seconds from the
    /// start. The size may differ from the last one.
    fn paint(&mut self, time: f32, canvas: Canvas<'_>);
}

impl<F: FnMut(f32, Canvas<'_>) + Send + 'static> Painter for F {
    fn paint(&mut self, time: f32, canvas: Canvas<'_>) {
        self(time, canvas);
    }
}

/// The most pixels a frame has unless told otherwise: about the size of a
/// laptop's window in points. A larger window shows the frame enlarged.
pub const MOST_PIXELS: usize = 1_400_000;

/// The longest step the animation takes from one frame to the next, in
/// seconds: a window that was covered goes on from where it was.
const LONGEST_STEP: f32 = 0.1;

/// The least time between two frames that are ordered: 60 of them a second
/// are smooth, and a screen that shows twice as many would only have the
/// processor work twice as hard. A little less, for screens whose own
/// frames come a little early.
const PACE: Duration = Duration::from_micros(15_500);

/// A frame to paint.
struct Order {
    time: f32,
    size: [usize; 2],
}

/// A painted one.
struct Frame {
    bgra: Vec<u8>,
    size: [usize; 2],
    took: Duration,
}

/// The painter's thread and the ways to it and back. It ends when this is
/// dropped.
struct Studio {
    orders: Sender<Order>,
    frames: Receiver<Frame>,
}

impl Studio {
    fn open(mut painter: impl Painter) -> std::io::Result<Studio> {
        let (orders, inbox) = mpsc::channel::<Order>();
        let (outbox, frames) = mpsc::channel();
        std::thread::Builder::new()
            .name("live picture".into())
            .spawn(move || {
                for Order { time, size } in inbox {
                    let begun = Instant::now();
                    let mut bgra = [0, 0, 0, 255].repeat(size[0] * size[1]);
                    let canvas = Canvas {
                        size,
                        bgra: &mut bgra,
                    };
                    painter.paint(time, canvas);
                    let took = begun.elapsed();
                    if outbox.send(Frame { bgra, size, took }).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Studio { orders, frames })
    }
}

/// An animation that fills its parent, seen through the glass over it. See
/// the [module](self).
pub struct LivePicture {
    /// None once the thread is gone: what was painted last stays.
    studio: Option<Studio>,
    /// Whether a frame is being painted. One at a time, so that a slow
    /// painter skips frames and does not fall behind.
    ordered: bool,
    shown: Option<(Arc<RenderImage>, [usize; 2])>,
    /// Where it was drawn last.
    place: Rc<Cell<Option<Size<Pixels>>>>,
    time: f32,
    speed: f32,
    running: bool,
    most_pixels: usize,
    last: Option<Instant>,
    /// When the last frame was ordered.
    asked: Option<Instant>,
    frames: u64,
    took: Duration,
}

impl LivePicture {
    /// The animation of `painter`, running from its start.
    pub fn new(painter: impl Painter) -> Self {
        let studio = Studio::open(painter)
            .inspect_err(|e| eprintln!("live picture: no thread to paint on ({e})"))
            .ok();
        LivePicture {
            studio,
            ordered: false,
            shown: None,
            place: Rc::default(),
            time: 0.0,
            speed: 1.0,
            running: true,
            most_pixels: MOST_PIXELS,
            last: None,
            asked: None,
            frames: 0,
            took: Duration::ZERO,
        }
    }

    /// Start `seconds` into the animation.
    pub fn starting_at(mut self, seconds: f32) -> Self {
        self.time = seconds;
        self
    }

    /// Paint at most `pixels` a frame ([`MOST_PIXELS`] unless told): fewer
    /// for a painter that cannot keep up, more for a sharper picture.
    pub fn most_pixels(mut self, pixels: usize) -> Self {
        self.most_pixels = pixels.max(1);
        self
    }

    /// Whether it moves. It keeps its place while it does not.
    pub fn running(&self) -> bool {
        self.running
    }

    /// Let it move or hold it. Call `cx.notify()` after it.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
        self.last = None;
    }

    /// Seconds of the animation that pass in a second.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Change how fast it goes; below 0 it runs backward.
    pub fn set_speed(&mut self, speed: f32) {
        if speed.is_finite() {
            self.speed = speed;
        }
    }

    /// How many frames have been shown, and how long the last one took to
    /// paint: for a readout.
    pub fn painted(&self) -> (u64, Duration) {
        (self.frames, self.took)
    }

    /// Show the frame that was painted since the last draw, if one was.
    fn collect(&mut self, window: &mut Window) {
        let Some(studio) = &self.studio else {
            return;
        };
        match studio.frames.try_recv() {
            Ok(frame) => {
                self.ordered = false;
                self.frames += 1;
                self.took = frame.took;
                let [w, h] = frame.size;
                let image = frost::image_from_bgra(w as u32, h as u32, frame.bgra);
                if let Some((old, _)) = self.shown.replace((image, frame.size)) {
                    // gpui keeps a painted image until told otherwise
                    let _ = window.drop_image(old);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                eprintln!("live picture: the painter stopped");
                self.studio = None;
                self.ordered = false;
            }
        }
    }

    /// Order the next frame, unless one is being painted.
    fn order(&mut self, size: [usize; 2], now: Instant) {
        let Some(studio) = self.studio.as_ref().filter(|_| !self.ordered) else {
            return;
        };
        let time = self.time;
        self.asked = Some(now);
        // a thread that is gone is noticed when its frame is collected
        self.ordered = studio.orders.send(Order { time, size }).is_ok();
    }
}

/// The pixels of a frame that is `points` large on a screen with `scale`
/// pixels a point, at most `most` of them.
fn pixels(points: Size<Pixels>, scale: f32, most: usize) -> [usize; 2] {
    let [w, h] = [points.width, points.height].map(|v| (f32::from(v) * scale).max(1.0));
    let fit = (most as f32 / (w * h)).sqrt().min(1.0);
    [w, h].map(|v| ((v * fit) as usize).max(1))
}

/// Where a picture of `size` goes to cover `place` in its own shape.
fn cover(place: Bounds<Pixels>, [w, h]: [usize; 2]) -> Bounds<Pixels> {
    let [w, h] = [w, h].map(|v| v.max(1) as f32);
    let scale = (f32::from(place.size.width) / w).max(f32::from(place.size.height) / h);
    Bounds::centered_at(place.center(), size(px(w * scale), px(h * scale)))
}

impl Render for LivePicture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.collect(window);
        let moving = self.running && !cx.reduce_motion();
        let now = Instant::now();
        if moving {
            let step = self.last.map_or(0.0, |last| (now - last).as_secs_f32());
            self.time += step.min(LONGEST_STEP) * self.speed;
            self.last = Some(now);
        } else {
            self.last = None;
        }
        let place = self.place.get().unwrap_or(window.viewport_size());
        let wanted = pixels(place, window.scale_factor(), self.most_pixels);
        let due = moving && self.asked.is_none_or(|at| now - at >= PACE);
        if due || self.shown.as_ref().is_none_or(|(_, size)| *size != wanted) {
            self.order(wanted, now);
        }
        if self.studio.is_some() && (moving || self.ordered) {
            window.request_animation_frame();
        }
        let (shown, drawn, me) = (self.shown.clone(), self.place.clone(), cx.entity_id());
        canvas(
            |_, _, _| {},
            move |view, _, window, cx| {
                if drawn.replace(Some(view.size)) != Some(view.size) {
                    // a new size needs a new frame, moving or not
                    cx.defer(move |cx| cx.notify(me));
                }
                let Some((image, size)) = shown else {
                    return;
                };
                let at = cover(view, size);
                let corners = window_frame::corners(window, cx);
                let _ = window.paint_image(view, at, corners, image.clone(), 0, false);
                let size = size.map(|v| v as u32);
                let picture = Picture {
                    image: &image,
                    size,
                };
                frost::offer(window, cx, Some(picture), at);
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_frame_has_the_shape_of_its_window_and_no_more_pixels_than_told() {
        let window = size(px(1400.0), px(900.0));
        assert_eq!(pixels(window, 1.0, 9_000_000), [1400, 900]);
        assert_eq!(pixels(window, 2.0, 9_000_000), [2800, 1800]);
        let [w, h] = pixels(window, 2.0, 1_000_000);
        assert!(w * h <= 1_000_000 && w * h > 990_000);
        assert!((w as f32 / h as f32 - 14.0 / 9.0).abs() < 0.01);
        assert_eq!(pixels(size(px(0.0), px(0.0)), 2.0, 10), [1, 1]);
    }

    #[cfg(feature = "test-support")]
    #[gpui_kit::test]
    fn it_paints_the_moment_it_is_at_and_stands_still_when_told(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
        });
        let (asked, times) = mpsc::channel();
        let painter = move |time: f32, canvas: Canvas<'_>| {
            canvas.bgra[0] = 77;
            let _ = asked.send(time);
        };
        let (live, cx) = cx.add_window_view(|_, _| {
            let mut live = LivePicture::new(painter).starting_at(3.0);
            live.set_running(false);
            live
        });
        let wait = |frames: u64, cx: &mut VisualTestContext| {
            for _ in 0..500 {
                live.update(cx, |_, cx| cx.notify());
                cx.run_until_parked();
                if live.read_with(cx, |l, _| l.painted().0 >= frames) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            false
        };
        assert!(wait(1, cx), "no frame");
        assert!(times.try_iter().all(|t| t == 3.0));
        live.read_with(cx, |l, _| {
            let (image, _) = l.shown.as_ref().unwrap();
            assert_eq!(image.as_bytes(0).unwrap()[..4], [77, 0, 0, 255]);
        });
        live.update(cx, |l, _| {
            l.set_running(true);
            l.set_speed(-2.0);
        });
        assert!(wait(6, cx), "it does not move");
        let last = times.try_iter().last().unwrap();
        assert!(last < 3.0, "{last}");
    }

    #[cfg(feature = "test-support")]
    #[gpui_kit::test]
    fn a_painter_that_fails_leaves_the_app_running(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
        });
        let painter = |_: f32, canvas: Canvas<'_>| canvas.bgra[usize::MAX] = 0;
        let (live, cx) = cx.add_window_view(|_, _| LivePicture::new(painter));
        for _ in 0..500 {
            live.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            if live.read_with(cx, |l, _| l.studio.is_none()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("it still waits for a frame");
    }
}
