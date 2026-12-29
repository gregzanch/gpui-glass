//! What a waveform's color says about its frequencies: how strong the low,
//! the middle and the high band of a [`Signal`] are along its length.
//!
//! Each band is cut out with a Linkwitz-Riley crossover (24 dB an octave).
//! The whole recording is at hand, so its two halves run one forward and
//! one backward in time: the bands then line up with the samples, where a
//! filter that only looks back would color a sound a little after it.

use std::ops::Range;
use std::sync::{Arc, Weak};

use gpui_kit::{rgb, Context, Rgba, Task};

use super::series::Signal;

const BANDS: usize = 3;
/// The colors of the low, the middle and the high band: far enough apart
/// that a mix of any two reads as neither.
const COLORS: [u32; BANDS] = [0xff4030, 0x40ff60, 0x508cff];
/// Where the bands meet unless the app says otherwise, in hertz: under the
/// voice, and above most of it.
pub(crate) const SPLITS: [f64; 2] = [300.0, 3_000.0];

/// The fewest samples summed up together.
const BLOCK: usize = 32;
/// About the most blocks kept, however long the recording.
const MOST_BLOCKS: usize = 1 << 20;
/// The samples filtered at a time.
const CHUNK: usize = 1 << 16;
/// The most workers one signal is split between.
const WORKERS: usize = 4;
/// How much either side of a chunk is filtered with it, in periods of the
/// lowest split. The filters have died down by 115 dB after three.
const SETTLE: f64 = 3.0;

/// The color of band `index`, for the key beside the lanes.
pub(crate) fn band_color(index: usize) -> Rgba {
    rgb(COLORS[index])
}

/// The low-pass and the high-pass, second order Butterworths both, that
/// meet at one split. They run side by side, `[low, high]` in every pair:
/// each filter waits for its own last output, so two take the time of one.
#[derive(Clone, Copy)]
struct Crossover {
    /// The outer and the middle coefficient of each filter's input side.
    b: [[f64; 2]; 2],
    a: [f64; 2],
}

impl Crossover {
    /// The filters that meet at `split` cycles a sample.
    fn at(split: f64) -> Crossover {
        let (sin, cos) = (std::f64::consts::TAU * split).sin_cos();
        let alpha = sin * std::f64::consts::FRAC_1_SQRT_2;
        let scale = 1.0 / (1.0 + alpha);
        let (low, high) = ((1.0 - cos) * scale, (1.0 + cos) * scale);
        Crossover {
            b: [[low * 0.5, high * 0.5], [low, -high]],
            a: [-2.0 * cos * scale, (1.0 - alpha) * scale],
        }
    }

    fn pass<'a>(&self, pairs: impl Iterator<Item = &'a mut [f64; 2]>) {
        let ([outer, middle], [a1, a2]) = (self.b, self.a);
        let (mut s1, mut s2) = ([0.0; 2], [0.0; 2]);
        for pair in pairs {
            let x = *pair;
            for k in 0..2 {
                let y = outer[k] * x[k] + s1[k];
                s1[k] = middle[k] * x[k] - a1 * y + s2[k];
                s2[k] = outer[k] * x[k] - a2 * y;
                pair[k] = y;
            }
        }
    }

    /// Filter there and back: the fourth order response, with no delay.
    fn apply(&self, pairs: &mut [[f64; 2]]) {
        self.pass(pairs.iter_mut());
        self.pass(pairs.iter_mut().rev());
    }
}

/// How a signal is cut up: into bands, into blocks, and for the filters.
#[derive(Clone)]
struct Plan {
    len: usize,
    block: usize,
    chunk: usize,
    settle: usize,
    /// A period of the lowest split, in samples.
    period: f64,
    crossovers: Vec<Crossover>,
}

impl Plan {
    /// For `len` samples and `splits` in cycles a sample. A split past half
    /// the rate has nothing above it.
    fn new(len: usize, splits: [f64; 2]) -> Plan {
        let block = (len / MOST_BLOCKS).next_power_of_two().max(BLOCK);
        let period = 1.0 / splits[0];
        // no more than the recording, for a split lower than it is long
        let settle = ((SETTLE * period).ceil() as usize).min(len);
        Plan {
            len,
            block,
            chunk: CHUNK.max(settle.next_power_of_two()).max(block),
            settle,
            period,
            crossovers: splits
                .into_iter()
                .take_while(|split| *split < 0.49)
                .map(Crossover::at)
                .collect(),
        }
    }

    /// The signal in up to `most` stretches of whole chunks, for as many
    /// workers.
    fn stretches(&self, most: usize) -> Vec<Range<usize>> {
        let chunks = self.len.div_ceil(self.chunk);
        let each = chunks.div_ceil(most.max(1)).max(1) * self.chunk;
        (0..self.len)
            .step_by(each)
            .map(|start| start..(start + each).min(self.len))
            .collect()
    }

    /// The energy of each band in every block of `stretch`, one of
    /// [`stretches`](Self::stretches). `None` once `cancelled`.
    fn energy(
        &self,
        samples: &[f32],
        stretch: Range<usize>,
        cancelled: impl Fn() -> bool,
    ) -> Option<Vec<[f64; BANDS]>> {
        let mut energy = Vec::with_capacity(stretch.len().div_ceil(self.block));
        let mut pairs: Vec<[f64; 2]> = Vec::new();
        for start in stretch.clone().step_by(self.chunk) {
            let end = (start + self.chunk).min(stretch.end);
            let from = start.saturating_sub(self.settle);
            let to = (end + self.settle).min(self.len);
            pairs.clear();
            pairs.extend(samples[from..to].iter().map(|v| {
                let v = if v.is_finite() { f64::from(*v) } else { 0.0 };
                [v, v]
            }));
            let first = energy.len();
            energy.resize(first + (end - start).div_ceil(self.block), [0.0; BANDS]);
            // what `side` of the pairs holds is band `band`
            let mut keep = |band: usize, side: usize, pairs: &[[f64; 2]]| {
                let blocks = pairs[start - from..end - from].chunks(self.block);
                for (sums, block) in energy[first..].iter_mut().zip(blocks) {
                    sums[band] = block.iter().map(|pair| pair[side] * pair[side]).sum();
                }
            };
            for (band, crossover) in self.crossovers.iter().enumerate() {
                if cancelled() {
                    return None;
                }
                crossover.apply(&mut pairs);
                keep(band, 0, &pairs);
                // what is over this split goes on to the next
                pairs.iter_mut().for_each(|pair| pair[0] = pair[1]);
            }
            keep(self.crossovers.len(), 1, &pairs);
        }
        Some(energy)
    }
}

/// The energy of each band along a signal, as running sums: any stretch is
/// read in two lookups.
pub(crate) struct Bands {
    len: usize,
    block: usize,
    /// The least a color is averaged over, in samples: a period of the
    /// lowest split, so that it holds still from one swing to the next.
    window: f64,
    /// `sums[i]` is the energy of the first `i` blocks.
    sums: Vec<[f64; BANDS]>,
}

impl Bands {
    /// From the energy of every block of the signal `plan` is for, in order.
    fn new(plan: &Plan, energy: impl IntoIterator<Item = [f64; BANDS]>) -> Bands {
        let mut total = [0.0; BANDS];
        let mut sums = Vec::with_capacity(plan.len.div_ceil(plan.block) + 1);
        sums.push(total);
        for part in energy {
            for (total, part) in total.iter_mut().zip(part) {
                *total += part;
            }
            sums.push(total);
        }
        Bands {
            len: plan.len,
            block: plan.block,
            window: plan.period.max(plan.block as f64),
            sums,
        }
    }

    /// The energy before sample `at`, which may be between two.
    fn before(&self, at: f64) -> [f64; BANDS] {
        let at = at.clamp(0.0, self.len as f64);
        let index = (at as usize / self.block).min(self.sums.len() - 1);
        let from = self.sums[index];
        let Some(to) = self.sums.get(index + 1) else {
            return from;
        };
        let start = index * self.block;
        // the last block may be short
        let length = self.block.min(self.len - start) as f64;
        let along = (at - start as f64) / length;
        std::array::from_fn(|k| from[k] + along * (to[k] - from[k]))
    }

    /// The color of samples `from..to`: the bands' colors mixed by their
    /// RMS levels, as bright as the screen has it whatever the level. By
    /// level and not by energy, since the bass of most sounds holds nearly
    /// all of the energy and would hide the rest. `None` for silence.
    pub fn color(&self, from: f64, to: f64) -> Option<Rgba> {
        let half = (to - from).max(self.window) * 0.5;
        let middle = (from + to) * 0.5;
        let (a, b) = (self.before(middle - half), self.before(middle + half));
        let mut mix = [0.0f64; 3];
        for band in 0..BANDS {
            let level = (b[band] - a[band]).max(0.0).sqrt();
            let c = band_color(band);
            for (sum, channel) in mix.iter_mut().zip([c.r, c.g, c.b]) {
                *sum += level * f64::from(channel);
            }
        }
        let peak = mix.into_iter().fold(0.0, f64::max);
        (peak > 0.0).then(|| {
            let [r, g, b] = mix.map(|v| (v / peak) as f32);
            Rgba { r, g, b, a: 1.0 }
        })
    }
}

/// What a set of bands is of.
struct Job {
    samples: Weak<Vec<f32>>,
    splits: [f64; 2],
}

impl Job {
    fn is(&self, signal: &Signal, splits: [f64; 2]) -> bool {
        self.splits == splits && self.samples.ptr_eq(&Arc::downgrade(signal.shared()))
    }
}

/// One lane's bands, worked out in the background once for a signal.
#[derive(Default)]
pub(crate) struct Tint {
    done: Option<(Job, Arc<Bands>)>,
    running: Option<(Job, Task<()>)>,
}

impl Tint {
    /// The bands of `signal`, split at `splits` in cycles per unit of x; or
    /// `None` while they are on their way.
    pub fn bands(
        &mut self,
        signal: &Signal,
        splits: [f64; 2],
        cx: &mut Context<Self>,
    ) -> Option<Arc<Bands>> {
        if let Some((job, bands)) = &self.done {
            if job.is(signal, splits) {
                return Some(bands.clone());
            }
        }
        if self
            .running
            .as_ref()
            .is_some_and(|(j, _)| j.is(signal, splits))
        {
            return None;
        }
        self.done = None;
        let samples = signal.shared().clone();
        let job = Job {
            samples: Arc::downgrade(&samples),
            splits,
        };
        let dx = signal.dx();
        let task = cx.spawn(async move |this, cx| {
            // dropping this task, with the lane or for another signal, also
            // stops its worker
            let guard = Arc::new(());
            let ticket = Arc::downgrade(&guard);
            let plan = Plan::new(samples.len(), splits.map(|split| split * dx));
            let workers: Vec<_> = plan
                .stretches(WORKERS)
                .into_iter()
                .map(|stretch| {
                    let (plan, samples, ticket) = (plan.clone(), samples.clone(), ticket.clone());
                    cx.background_executor().spawn(async move {
                        plan.energy(&samples, stretch, || ticket.strong_count() == 0)
                    })
                })
                .collect();
            let mut energy = Vec::new();
            for worker in workers {
                energy.extend(worker.await.unwrap_or_default());
            }
            let bands = Bands::new(&plan, energy);
            drop(guard);
            let _ = this.update(cx, |this, cx| {
                if let Some((job, _)) = this.running.take() {
                    this.done = Some((job, Arc::new(bands)));
                }
                cx.notify();
            });
        });
        self.running = Some((job, task));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn split(samples: &[f32], splits: [f64; 2], workers: usize) -> Bands {
        let plan = Plan::new(samples.len(), splits);
        let parts = plan.stretches(workers).into_iter().flat_map(|stretch| {
            plan.energy(samples, stretch, || false)
                .expect("not cancelled")
        });
        Bands::new(&plan, parts)
    }

    fn bands(samples: &[f32]) -> Bands {
        split(samples, SPLITS.map(|hz| hz / RATE), 1)
    }

    fn tone(hz: f64, count: usize) -> Vec<f32> {
        (0..count)
            .map(|i| 0.5 * (std::f64::consts::TAU * hz * i as f64 / RATE).sin() as f32)
            .collect()
    }

    /// The energy of each band in samples `from..to`.
    fn energy(bands: &Bands, from: usize, to: usize) -> [f64; BANDS] {
        let (a, b) = (bands.before(from as f64), bands.before(to as f64));
        std::array::from_fn(|k| b[k] - a[k])
    }

    fn close(a: Rgba, b: Rgba) -> bool {
        [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
            .iter()
            .all(|(a, b)| (a - b).abs() < 0.06)
    }

    #[test]
    fn a_tone_takes_the_color_of_its_band() {
        for (hz, band) in [(60.0, 0), (1_000.0, 1), (12_000.0, 2)] {
            let bands = bands(&tone(hz, 48_000));
            let color = bands.color(20_000.0, 21_000.0).expect("a sound");
            assert!(close(color, band_color(band)), "{hz} Hz is {color:?}");
            // it holds from sample to sample, through every zero crossing
            for i in 20_000..20_800 {
                let near = bands.color(i as f64, i as f64 + 1.0).expect("a sound");
                assert!(close(near, color), "{hz} Hz at {i}");
            }
        }
        // however loud
        let quiet: Vec<f32> = tone(60.0, 48_000).iter().map(|v| v * 1e-4).collect();
        let color = bands(&quiet).color(20_000.0, 21_000.0).expect("a sound");
        assert!(close(color, band_color(0)));
    }

    #[test]
    fn the_bands_meet_at_half_and_keep_the_energy_of_the_rest() {
        // at the split each side has a quarter of the energy (-6 dB)
        let at_split = bands(&tone(300.0, 96_000));
        let whole = 0.125 * 48_000.0;
        let [low, middle, _] = energy(&at_split, 24_000, 72_000);
        for part in [low, middle] {
            assert!((part / whole - 0.25).abs() < 0.01, "{}", part / whole);
        }
        // well inside a band all of it is there
        let inside = bands(&tone(60.0, 96_000));
        let [low, ..] = energy(&inside, 24_000, 72_000);
        assert!((low / whole - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_click_is_colored_where_it_is_and_not_after() {
        let mut samples = vec![0.0f32; 200_000];
        // on the seam of two chunks
        samples[CHUNK] = 1.0;
        let bands = bands(&samples);
        let before = energy(&bands, CHUNK - 512, CHUNK);
        let after = energy(&bands, CHUNK, CHUNK + 512);
        // the same on both sides, but for the one sample in the middle
        assert!(
            (before[0] / after[0] - 1.0).abs() < 0.05,
            "{before:?} {after:?}"
        );
        // a click is high; long after it there is nothing
        assert!(energy(&bands, CHUNK - 32, CHUNK + 32)[2] > 0.5);
        assert_eq!(bands.color(190_000.0, 191_000.0), None);
    }

    #[test]
    fn chunks_leave_no_seam() {
        let samples = tone(200.0, 3 * CHUNK + 777);
        let bands = bands(&samples);
        let reference = energy(&bands, CHUNK / 2, CHUNK / 2 + 960);
        for seam in [CHUNK, 2 * CHUNK] {
            // four whole periods across it
            let across = energy(&bands, seam - 480, seam + 480);
            for (a, b) in across.iter().zip(reference) {
                assert!(
                    (a - b).abs() < 1e-3 * reference[0],
                    "{across:?} {reference:?}"
                );
            }
        }
    }

    #[test]
    fn workers_change_nothing() {
        let samples = tone(700.0, 5 * CHUNK + 999);
        let alone = bands(&samples);
        for workers in [2, 4, 50] {
            let shared = split(&samples, SPLITS.map(|hz| hz / RATE), workers);
            assert_eq!(shared.sums, alone.sums, "{workers} workers");
        }
    }

    #[test]
    fn odd_signals_and_splits_are_no_trouble() {
        assert_eq!(bands(&[]).color(0.0, 1.0), None);
        assert_eq!(bands(&[f32::NAN, f32::INFINITY]).color(0.0, 2.0), None);
        assert!(bands(&[1.0]).color(-5.0, 9.0).is_some());
        assert_eq!(bands(&tone(60.0, 999)).color(5_000.0, 6_000.0), None);
        // splits past half the rate: all of it is low
        let slow = split(&tone(9_000.0, 5_000), [3.0, 30.0], 1);
        assert!(close(
            slow.color(0.0, 5_000.0).expect("a sound"),
            band_color(0)
        ));
        // and one longer than the recording
        assert!(split(&tone(60.0, 5_000), [1e-9, 1e-3], 4)
            .color(0.0, 5_000.0)
            .is_some());
        let plan = Plan::new(100, [0.01, 0.1]);
        assert!(plan.energy(&[1.0; 100], 0..100, || true).is_none());
    }
}
