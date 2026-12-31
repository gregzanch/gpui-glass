//! Frosted glass. gpui cannot blur what lies under an element, so the
//! view behind the panels (2D field or 3D volume) hands its latest
//! picture here; a small, blurred copy is kept with where the picture sits
//! on screen, and each glass panel paints the part under itself.
//!
//! The blur runs on the CPU at about four points per texel, on a worker
//! thread: shrinking and blurring a full-window picture takes several
//! milliseconds in a release build (tens in a debug one), which used to
//! land on the UI thread and set the frame rate of the 3D
//! view, whose picture has the same size whatever the cell count. The UI
//! thread only hands the picture over (an `Arc`, no copy) and picks the
//! result up on a later frame, so the backdrop trails the scene by a frame
//! or two.
//!
//! Every window has a backdrop of its own, so two windows can have
//! different pictures behind their glass.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::theme;

/// Screen points per texel of the blurred copy.
const POINTS_PER_TEXEL: f32 = 4.0;
/// Brightness lift on the blurred copy, so the averaged-out stripes still
/// read as color through the glass.
const BLUR_GAIN: f32 = 1.6;
/// The copy is remade at most this often: a new one every few frames, so
/// that what moves behind the glass does not move in steps.
const REFRESH: Duration = Duration::from_millis(16);

/// The blurred pictures behind the panels of every window.
#[derive(Default)]
pub struct Frost {
    windows: HashMap<WindowId, Behind>,
    /// The window that offered a picture last.
    latest: Option<WindowId>,
    /// The blur thread, started on first use; None until then or if it
    /// could not start (the blur then runs inline).
    worker: Option<Worker>,
    worker_failed: bool,
    tickets: u64,
    /// Forgets the windows that close.
    closed: Option<Subscription>,
}

/// What is behind the panels of one window.
#[derive(Default)]
struct Behind {
    /// The picture the blur was made from.
    source: Option<ImageId>,
    made: Option<Instant>,
    image: Option<Arc<RenderImage>>,
    /// Where the source picture is drawn, in window coordinates.
    at: Bounds<Pixels>,
    /// Images replaced since the last paint, for `drop_image`.
    retired: Vec<Arc<RenderImage>>,
    /// When a panel last asked for the backdrop; no panel, no blur.
    wanted: Option<Instant>,
    /// The job in flight: its ticket and source. One at a time, so a slow
    /// blur skips pictures instead of queueing them.
    pending: Option<(u64, ImageId)>,
}

impl Global for Frost {}

impl Behind {
    fn retire(&mut self) {
        self.retired.extend(self.image.take());
        self.source = None;
        // a result still on its way is for a picture no longer wanted
        self.pending = None;
    }

    fn install(&mut self, (pixels, w, h): Blurred, source: ImageId) {
        let image = image_from_bgra(w as u32, h as u32, pixels);
        self.retired.extend(self.image.replace(image));
        self.source = Some(source);
        self.made = Some(Instant::now());
    }

    /// The blurred picture and where it is. Asking keeps the blur running.
    fn shown(&mut self) -> Option<(Arc<RenderImage>, Bounds<Pixels>)> {
        self.wanted = Some(Instant::now());
        Some((self.image.clone()?, self.at))
    }
}

impl Frost {
    /// The app's, which forgets a window when it closes.
    fn of(cx: &mut App) -> &mut Frost {
        if cx.default_global::<Frost>().closed.is_none() {
            let closed = cx.on_window_closed(|cx, id| {
                cx.global_mut::<Frost>().windows.remove(&id);
            });
            cx.global_mut::<Frost>().closed = Some(closed);
        }
        cx.global_mut::<Frost>()
    }

    /// Take the finished blurs, each to the window that waits for it.
    fn collect(&mut self) {
        loop {
            let Some(worker) = &self.worker else {
                return;
            };
            match worker.done.try_recv() {
                Ok(done) => {
                    // none waits for a picture given up on
                    let waiting = self
                        .windows
                        .values_mut()
                        .find_map(|b| Some((b.pending.filter(|(t, _)| *t == done.ticket)?.1, b)));
                    if let Some((source, behind)) = waiting {
                        behind.pending = None;
                        if let Some(blurred) = done.result {
                            behind.install(blurred, source);
                        }
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    eprintln!("frosted glass: blur thread stopped; blurring inline");
                    self.worker = None;
                    self.worker_failed = true;
                    self.windows.values_mut().for_each(|b| b.pending = None);
                    return;
                }
            }
        }
    }

    /// The worker, started on first use.
    fn worker(&mut self) -> Option<&Worker> {
        if self.worker.is_none() && !self.worker_failed {
            match Worker::spawn() {
                Ok(w) => self.worker = Some(w),
                Err(e) => {
                    eprintln!("frosted glass: no blur thread ({e}); blurring inline");
                    self.worker_failed = true;
                }
            }
        }
        self.worker.as_ref()
    }
}

/// Pixel rows, their width and their height.
type Blurred = (Vec<u8>, usize, usize);

/// One picture to blur.
struct Job {
    ticket: u64,
    image: Arc<RenderImage>,
    size: [usize; 2],
    factor: usize,
    radius: f32,
    gain: f32,
}

impl Job {
    fn run(&self) -> Option<Blurred> {
        let bytes = self.image.as_bytes(0)?;
        let [w, h] = self.size;
        frost_bgra(bytes, w, h, self.factor, self.radius, self.gain)
    }
}

/// A finished job.
struct Done {
    ticket: u64,
    result: Option<Blurred>,
}

/// The blur thread and its two channels. Dropping it closes the job
/// channel, which ends the thread.
struct Worker {
    jobs: SyncSender<Job>,
    done: Receiver<Done>,
}

impl Worker {
    fn spawn() -> std::io::Result<Worker> {
        // each window has one job in flight at most; more windows than this
        // try again on their next frame
        let (jobs, job_rx) = mpsc::sync_channel::<Job>(8);
        let (done_tx, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("frost".into())
            .spawn(move || {
                for job in job_rx {
                    let result = job.run();
                    if done_tx
                        .send(Done {
                            ticket: job.ticket,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Worker { jobs, done })
    }
}

/// A picture drawn behind the panels: what the glass blurs.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    /// The picture as gpui draws it (4 bytes a pixel).
    pub image: &'a Arc<RenderImage>,
    /// Its size in pixels.
    pub size: [u32; 2],
}

/// A gpui image from 4-byte pixel rows, in the channel order gpui paints
/// (BGRA).
pub fn image_from_bgra(width: u32, height: u32, bgra: Vec<u8>) -> Arc<RenderImage> {
    let buffer = image::RgbaImage::from_raw(width, height, bgra)
        .unwrap_or_else(|| image::RgbaImage::new(width.max(1), height.max(1)));
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// The view behind the panels offers its `picture`, drawn at `at` in
/// window coordinates. Call from the view's paint, every frame; `None`
/// says there is nothing to blur behind the panels this frame.
///
/// # Returns
///
/// Whether a new blur was started on the worker thread this call, for a
/// caller that counts them.
pub fn offer(
    window: &mut Window,
    cx: &mut App,
    picture: Option<Picture<'_>>,
    at: Bounds<Pixels>,
) -> bool {
    let radius = theme::tokens(cx).blur_radius;
    let id = window.window_handle().window_id();
    let frost = Frost::of(cx);
    frost.collect();
    frost.latest = Some(id);
    let behind = frost.windows.entry(id).or_default();
    for old in std::mem::take(&mut behind.retired) {
        let _ = window.drop_image(old);
    }
    let wanted = behind
        .wanted
        .is_some_and(|t| t.elapsed() < Duration::from_millis(500));
    let (Some(frame), true) = (picture, radius >= 0.5 && wanted) else {
        behind.retire();
        return false;
    };
    // a pan or zoom moves the picture without a new image
    behind.at = at;
    if behind.pending.is_some() {
        return false;
    }
    let source = frame.image.id;
    let fresh = behind.made.is_some_and(|t| t.elapsed() < REFRESH);
    if behind.source == Some(source) || (fresh && behind.image.is_some()) {
        return false;
    }
    let [w, h] = frame.size.map(|v| v as usize);
    let screen_w = f32::from(at.size.width).max(1.0);
    let small_w = (screen_w / POINTS_PER_TEXEL).ceil().max(1.0);
    let factor = ((w as f32 / small_w).floor() as usize).max(1);
    // texels of the copy per screen point, to turn the radius into texels
    let per_point = (w / factor) as f32 / screen_w;
    frost.tickets += 1;
    let ticket = frost.tickets;
    let job = Job {
        ticket,
        image: frame.image.clone(),
        size: [w, h],
        factor,
        radius: radius * per_point,
        gain: BLUR_GAIN,
    };
    let sent = match frost.worker() {
        Some(worker) => worker.jobs.try_send(job),
        None => Err(mpsc::TrySendError::Disconnected(job)),
    };
    let blurred = match sent {
        Ok(()) => None,
        // more windows than fit in the queue; try again next frame
        Err(mpsc::TrySendError::Full(_)) => return false,
        Err(mpsc::TrySendError::Disconnected(job)) => {
            frost.worker = None;
            frost.worker_failed = true;
            Some(job.run())
        }
    };
    let behind = frost.windows.entry(id).or_default();
    match blurred {
        None => {
            behind.pending = Some((ticket, source));
            true
        }
        Some(blurred) => {
            if let Some(blurred) = blurred {
                behind.install(blurred, source);
            }
            false
        }
    }
}

/// The blurred picture behind the panels of `window` and where it is
/// drawn, if there is one. Asking keeps the blur running.
pub fn backdrop_in(window: &Window, cx: &mut App) -> Option<(Arc<RenderImage>, Bounds<Pixels>)> {
    let id = window.window_handle().window_id();
    Frost::of(cx).windows.entry(id).or_default().shown()
}

/// [`backdrop_in`] for the window that offered a picture last, which in an
/// app with one window is that window. With several, name the window.
pub fn backdrop(cx: &mut App) -> Option<(Arc<RenderImage>, Bounds<Pixels>)> {
    let frost = cx.default_global::<Frost>();
    let id = frost.latest?;
    frost.windows.get_mut(&id)?.shown()
}

/// Shrink a `w` x `h` 4-byte image by `factor` (box average), blur it by
/// about `radius` texels of the result (three box passes, close to a
/// Gaussian) and brighten it by `gain`. Channel order is kept; alpha
/// comes out opaque. None for an empty or short buffer.
pub fn frost_bgra(
    src: &[u8],
    w: usize,
    h: usize,
    factor: usize,
    radius: f32,
    gain: f32,
) -> Option<(Vec<u8>, usize, usize)> {
    let factor = factor.max(1);
    if w == 0 || h == 0 || src.len() < w * h * 4 {
        return None;
    }
    let (sw, sh) = ((w / factor).max(1), (h / factor).max(1));
    let mut small = shrink(src, w, h, factor, sw, sh);
    // three box passes of radius r approximate a Gaussian of sigma ~ r
    let r = (radius.max(0.0) * 0.6).round() as usize;
    if r > 0 {
        let mut scratch = vec![0.0f32; small.len()];
        for _ in 0..3 {
            box_rows(&small, &mut scratch, sw, sh, r);
            box_columns(&scratch, &mut small, sw, sh, r);
        }
    }
    let gain = if gain.is_finite() { gain.max(0.0) } else { 1.0 };
    let mut out = Vec::with_capacity(sw * sh * 4);
    for px in small.as_chunks::<3>().0 {
        for &v in px {
            out.push((v * gain).round().clamp(0.0, 255.0) as u8);
        }
        out.push(255);
    }
    Some((out, sw, sh))
}

/// Box-average `src` (`w` x `h`, 4 bytes a pixel) down to `sw` x `sh`
/// three-channel floats, `factor` source pixels a side (fewer at the right
/// and bottom edges when the size does not divide).
fn shrink(src: &[u8], w: usize, h: usize, factor: usize, sw: usize, sh: usize) -> Vec<f32> {
    let mut small = vec![0.0f32; sw * sh * 3];
    // per-texel sums of one band of source rows, then divided once
    let mut sums = vec![0u32; sw * 3];
    let mut counts = vec![0u32; sw];
    for y in 0..sh {
        sums.fill(0);
        counts.fill(0);
        for yy in (y * factor)..((y + 1) * factor).min(h) {
            let row = &src[yy * w * 4..(yy + 1) * w * 4];
            for x in 0..sw {
                let x1 = ((x + 1) * factor).min(w);
                let s = &mut sums[x * 3..x * 3 + 3];
                for px in row[x * factor * 4..x1 * 4].as_chunks::<4>().0 {
                    s[0] += px[0] as u32;
                    s[1] += px[1] as u32;
                    s[2] += px[2] as u32;
                }
                counts[x] += (x1 - x * factor) as u32;
            }
        }
        let out = &mut small[y * sw * 3..(y + 1) * sw * 3];
        for x in 0..sw {
            let n = counts[x].max(1) as f32;
            for c in 0..3 {
                out[x * 3 + c] = sums[x * 3 + c] as f32 / n;
            }
        }
    }
    small
}

/// One running-sum box blur of radius `r` along each row of a `w` x `h`
/// three-channel image, with edges clamped.
fn box_rows(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let span = (2 * r + 1) as f32;
    let last = w - 1;
    for y in 0..h {
        let s = &src[y * w * 3..(y + 1) * w * 3];
        let d = &mut dst[y * w * 3..(y + 1) * w * 3];
        let mut sum = [0.0f32; 3];
        for k in 0..=2 * r {
            let x = k.saturating_sub(r).min(last);
            for c in 0..3 {
                sum[c] += s[x * 3 + c];
            }
        }
        for x in 0..w {
            let add = (x + r + 1).min(last);
            let sub = x.saturating_sub(r);
            for c in 0..3 {
                d[x * 3 + c] = sum[c] / span;
                sum[c] += s[add * 3 + c] - s[sub * 3 + c];
            }
        }
    }
}

/// [`box_rows`] down the columns: one running sum per column, moved a
/// row at a time so every read is a whole contiguous row.
fn box_columns(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let span = (2 * r + 1) as f32;
    let last = h - 1;
    let stride = w * 3;
    let row = |y: usize| &src[y * stride..(y + 1) * stride];
    let mut sum = vec![0.0f32; stride];
    for k in 0..=2 * r {
        let y = k.saturating_sub(r).min(last);
        for (s, v) in sum.iter_mut().zip(row(y)) {
            *s += v;
        }
    }
    for y in 0..h {
        let d = &mut dst[y * stride..(y + 1) * stride];
        for (d, s) in d.iter_mut().zip(&sum) {
            *d = s / span;
        }
        let (add, sub) = (row((y + r + 1).min(last)), row(y.saturating_sub(r)));
        for ((s, a), b) in sum.iter_mut().zip(add).zip(sub) {
            *s += a - b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let [a, b, c] = f(x, y);
                v.extend_from_slice(&[a, b, c, 255]);
            }
        }
        v
    }

    #[test]
    fn a_flat_picture_stays_flat_and_shrinks() {
        let src = image(40, 20, |_, _| [10, 20, 30]);
        let (out, w, h) = frost_bgra(&src, 40, 20, 4, 3.0, 1.0).unwrap();
        assert_eq!((w, h), (10, 5));
        assert_eq!(out.len(), 10 * 5 * 4);
        for px in out.as_chunks::<4>().0 {
            assert_eq!(px, &[10, 20, 30, 255]);
        }
    }

    #[test]
    fn a_hard_edge_is_softened_and_gain_brightens() {
        let src = image(32, 4, |x, _| if x < 16 { [0; 3] } else { [200; 3] });
        let (out, w, _) = frost_bgra(&src, 32, 4, 1, 4.0, 1.0).unwrap();
        let at = |x: usize| out[x * 4];
        assert!(at(15) > 0 && at(16) < 200, "the edge blurs");
        assert!(at(0) < at(15) && at(16) < at(w - 1), "and stays ordered");
        let (bright, ..) = frost_bgra(&src, 32, 4, 1, 0.0, 1.6).unwrap();
        assert_eq!(bright[31 * 4], 255, "gain clamps");
    }

    #[test]
    fn empty_or_short_buffers_give_nothing() {
        assert!(frost_bgra(&[], 0, 0, 2, 1.0, 1.0).is_none());
        assert!(frost_bgra(&[0; 8], 4, 4, 2, 1.0, 1.0).is_none());
    }

    /// The blur as first written (per-texel closures, columns read across
    /// rows), kept to check the faster passes give the same picture.
    fn reference(
        src: &[u8],
        w: usize,
        h: usize,
        factor: usize,
        radius: f32,
        gain: f32,
    ) -> (Vec<u8>, usize, usize) {
        let (sw, sh) = ((w / factor).max(1), (h / factor).max(1));
        let mut small = vec![0.0f32; sw * sh * 3];
        for y in 0..sh {
            for x in 0..sw {
                let mut sum = [0.0f32; 3];
                let mut n = 0.0f32;
                for yy in (y * factor)..((y + 1) * factor).min(h) {
                    for xx in (x * factor)..((x + 1) * factor).min(w) {
                        let i = yy * w * 4 + xx * 4;
                        for c in 0..3 {
                            sum[c] += src[i + c] as f32;
                        }
                        n += 1.0;
                    }
                }
                for c in 0..3 {
                    small[(y * sw + x) * 3 + c] = sum[c] / n.max(1.0);
                }
            }
        }
        let pass = |src: &[f32], dst: &mut [f32], r: usize, rows: bool| {
            let (lines, len) = if rows { (sh, sw) } else { (sw, sh) };
            let at = |line: usize, k: usize| if rows { line * sw + k } else { k * sw + line };
            let span = (2 * r + 1) as f32;
            for line in 0..lines {
                for c in 0..3 {
                    let get =
                        |k: isize| src[at(line, k.clamp(0, len as isize - 1) as usize) * 3 + c];
                    let mut sum: f32 = (-(r as isize)..=r as isize).map(get).sum();
                    for k in 0..len {
                        dst[at(line, k) * 3 + c] = sum / span;
                        sum += get(k as isize + r as isize + 1) - get(k as isize - r as isize);
                    }
                }
            }
        };
        let r = (radius.max(0.0) * 0.6).round() as usize;
        if r > 0 {
            let mut scratch = vec![0.0f32; small.len()];
            for _ in 0..3 {
                pass(&small, &mut scratch, r, true);
                pass(&scratch, &mut small, r, false);
            }
        }
        let out = small
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|px| {
                let v = |c: usize| (px[c] * gain).round().clamp(0.0, 255.0) as u8;
                [v(0), v(1), v(2), 255]
            })
            .collect();
        (out, sw, sh)
    }

    #[test]
    fn the_fast_passes_match_the_reference_blur() {
        // a busy picture, sizes that do not divide by the factor, and
        // radii past the copy's own size
        let src = image(53, 37, |x, y| {
            [
                (x * 7 + y * 3) as u8,
                ((x * y) % 251) as u8,
                if (x / 5 + y / 3) % 2 == 0 { 240 } else { 10 },
            ]
        });
        for (factor, radius) in [(1, 0.0), (1, 2.0), (2, 4.0), (3, 7.0), (4, 40.0), (60, 3.0)] {
            let got = frost_bgra(&src, 53, 37, factor, radius, 1.6).unwrap();
            let want = reference(&src, 53, 37, factor, radius, 1.6);
            assert_eq!((got.1, got.2), (want.1, want.2), "size, factor {factor}");
            // the same sums in another order: equal to within a step
            let worst = got
                .0
                .iter()
                .zip(&want.0)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(
                worst <= 1,
                "factor {factor} radius {radius}: off by {worst}"
            );
        }
    }

    #[test]
    fn the_worker_returns_what_the_inline_blur_gives() {
        let src = image(48, 30, |x, y| [(x * 5) as u8, (y * 8) as u8, 99]);
        let frame = image::RgbaImage::from_raw(48, 30, src.clone()).unwrap();
        let picture = Arc::new(RenderImage::new(vec![image::Frame::new(frame)]));
        let worker = Worker::spawn().unwrap();
        let job = Job {
            ticket: 7,
            image: picture,
            size: [48, 30],
            factor: 2,
            radius: 3.0,
            gain: 1.2,
        };
        let inline = job.run();
        worker.jobs.send(job).unwrap();
        let done = worker
            .done
            .recv_timeout(Duration::from_secs(10))
            .expect("the worker answers");
        assert_eq!(done.ticket, 7);
        assert_eq!(done.result, inline);
        assert_eq!(inline, frost_bgra(&src, 48, 30, 2, 3.0, 1.2));
    }

    /// A picture of one color.
    #[cfg(feature = "test-support")]
    fn plain(color: [u8; 3]) -> Arc<RenderImage> {
        image_from_bgra(64, 40, image(64, 40, |_, _| color))
    }

    /// Offers `picture` from a frame of `window` until its blur is there.
    #[cfg(feature = "test-support")]
    fn blurred(
        window: AnyWindowHandle,
        picture: &Arc<RenderImage>,
        at: Bounds<Pixels>,
        cx: &mut TestAppContext,
    ) {
        for _ in 0..500 {
            let there = window
                .update(cx, |_, window, cx| {
                    backdrop_in(window, cx);
                    let size = [64, 40];
                    let picture = Picture {
                        image: picture,
                        size,
                    };
                    offer(window, cx, Some(picture), at);
                    let id = window.window_handle().window_id();
                    cx.global::<Frost>().windows[&id].source == Some(picture.image.id)
                })
                .unwrap();
            if there {
                return;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        panic!("no blur after two seconds");
    }

    #[cfg(feature = "test-support")]
    #[gpui_kit::test]
    fn each_window_has_a_backdrop_of_its_own(cx: &mut TestAppContext) {
        struct Empty;
        impl Render for Empty {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
        });
        let windows: [AnyWindowHandle; 2] =
            std::array::from_fn(|_| cx.add_window(|_, _| Empty).into());
        let pictures = [plain([200, 0, 0]), plain([0, 0, 90])];
        let at = [40.0, 80.0].map(|w| Bounds::new(point(px(0.0), px(0.0)), size(px(w), px(w))));
        for i in [0, 1] {
            blurred(windows[i], &pictures[i], at[i], cx);
        }
        let seen = |i: usize, cx: &mut TestAppContext| {
            windows[i]
                .update(cx, |_, window, cx| backdrop_in(window, cx))
                .unwrap()
                .expect("it has a backdrop")
        };
        let [(red, red_at), (blue, blue_at)] = [seen(0, cx), seen(1, cx)];
        assert_eq!([red_at, blue_at], at);
        assert_eq!(red.as_bytes(0).unwrap()[..3], [255, 0, 0]);
        assert_eq!(blue.as_bytes(0).unwrap()[..3], [0, 0, 144]);
        // the other window's frames cost this one no new blur
        for i in [0, 1, 0, 1] {
            let started = windows[i]
                .update(cx, |_, window, cx| {
                    let picture = Picture {
                        image: &pictures[i],
                        size: [64, 40],
                    };
                    offer(window, cx, Some(picture), at[i])
                })
                .unwrap();
            assert!(!started);
        }
        // and a window that closes takes its own along
        windows[0]
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| cx.global::<Frost>().windows.len()), 1);
        assert_eq!(seen(1, cx).0.id, blue.id);
    }

    #[test]
    #[ignore = "timing only: cargo test --release -p gpui-glass frost_timing -- --ignored --nocapture"]
    fn frost_timing() {
        // the 3D view's picture (0.9 Mpx at most) and a large 2D field
        for (w, h, f, r) in [(1270usize, 794usize, 3usize, 3.0f32), (2048, 1024, 4, 3.0)] {
            let src = image(w, h, |x, y| [(x % 256) as u8, (y % 256) as u8, 128]);
            let t = Instant::now();
            for _ in 0..10 {
                std::hint::black_box(frost_bgra(&src, w, h, f, r, 1.6));
            }
            let new = t.elapsed().as_secs_f64() * 100.0;
            let t = Instant::now();
            for _ in 0..10 {
                std::hint::black_box(reference(&src, w, h, f, r, 1.6));
            }
            let old = t.elapsed().as_secs_f64() * 100.0;
            eprintln!("{w}x{h} factor {f}: {new:.2} ms (first version {old:.2} ms)");
        }
    }
}
