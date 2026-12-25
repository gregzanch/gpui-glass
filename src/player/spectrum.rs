//! Both views sample the same grid of centred, zero-padded Hann windows.

use std::sync::{Arc, OnceLock, Weak};

use gpui_kit::{App, Context, RenderImage, Rgba, Task};
use realfft::{num_complex::Complex32, RealFftPlanner, RealToComplex};

use super::Zoom;
use crate::frost::image_from_bgra;

const N: usize = 4096;
const BINS: usize = N / 2 + 1;
const FLOOR_DB: f32 = -96.0;

// Round absolute centres, so 409.6 samples per hop never accumulates drift.
fn frame(sample: f64) -> usize {
    (sample * 10.0 / N as f64).round() as usize
}

#[derive(Clone)]
struct Plan {
    fft: Arc<dyn RealToComplex<f32>>,
    hann: Arc<[f32]>,
}

struct Analyzer {
    plan: Plan,
    input: Vec<f32>,
    output: Vec<Complex32>,
    scratch: Vec<Complex32>,
}

impl Analyzer {
    fn new() -> Self {
        static PLAN: OnceLock<Plan> = OnceLock::new();
        let plan = PLAN.get_or_init(|| Plan {
            fft: RealFftPlanner::new().plan_fft_forward(N),
            hann: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
                .collect(),
        });
        Self {
            input: plan.fft.make_input_vec(),
            output: plan.fft.make_output_vec(),
            scratch: plan.fft.make_scratch_vec(),
            plan: plan.clone(),
        }
    }

    fn analyze(&mut self, samples: &[f32], index: usize) {
        let center = ((index * N + 5) / 10).min(samples.len());
        let left = center.saturating_sub(N / 2);
        let right = (center + N / 2).min(samples.len());
        let pad = (N / 2).saturating_sub(center);
        self.input.fill(0.0);
        for ((value, sample), weight) in self.input[pad..]
            .iter_mut()
            .zip(&samples[left..right])
            .zip(&self.plan.hann[pad..])
        {
            if sample.is_finite() {
                *value = sample * weight;
            }
        }
        self.plan
            .fft
            .process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch)
            .expect("buffers allocated by this FFT plan");
    }

    // A periodic Hann sums to N/2. Double only bins with a negative-frequency partner.
    fn amplitude(&self, bin: usize) -> f32 {
        let scale = if bin == 0 || bin == N / 2 { 2.0 } else { 4.0 };
        self.output[bin].norm() * (scale / N as f32)
    }
}

fn level(amplitude: f32, gain: f32) -> f32 {
    let db = 20.0 * (amplitude * gain).log10();
    (1.0 - db / FLOOR_DB).clamp(0.0, 1.0)
}

/// Analyze just the current frame, even after a seek or a slow draw.
pub(super) struct Live {
    analyzer: Analyzer,
    last: Option<usize>,
    samples: Weak<[f32]>,
    peak: (usize, f32),
}

impl Live {
    pub fn new(samples: &Arc<[f32]>) -> Self {
        Self {
            analyzer: Analyzer::new(),
            last: None,
            samples: Arc::downgrade(samples),
            peak: (0, 0.0),
        }
    }

    pub fn update(&mut self, samples: &Arc<[f32]>, position: f64) {
        let index = frame(position * samples.len() as f64);
        let source = Arc::downgrade(samples);
        if self.last != Some(index) || !self.samples.ptr_eq(&source) {
            self.analyzer.analyze(samples, index);
            self.peak = (0..BINS)
                .map(|i| (i, self.analyzer.amplitude(i)))
                .fold((0, 0.0), |a, b| if a.1 >= b.1 { a } else { b });
            self.last = Some(index);
            self.samples = source;
        }
    }

    pub fn caption(&self, nyquist: f64) -> String {
        let (bin, amplitude) = self.peak;
        let db = 20.0 * amplitude.log10();
        if db < FLOOR_DB || nyquist <= 0.0 {
            return "FFT".into();
        }
        let hz = bin as f64 * nyquist / (BINS - 1) as f64;
        format!("{hz:.1} Hz  {db:.1} dBFS")
    }

    pub fn bars(&self, width: usize, gain: f32) -> impl Iterator<Item = f32> + '_ {
        // Keep narrow peaks when many bins land on one pixel.
        (0..width).map(move |x| {
            let start = x * BINS / width;
            let end = ((x + 1) * BINS / width).max(start + 1);
            level(
                (start..end)
                    .map(|i| self.analyzer.amplitude(i))
                    .fold(0.0, f32::max),
                gain,
            )
        })
    }
}

const ROWS: usize = 256;
const MAX_COLUMNS: usize = 2048;

/// Max-pool in both axes, so a short transient survives a long time scale.
fn raster(
    samples: &[f32],
    zoom: Zoom,
    color: Rgba,
    cancelled: impl Fn() -> bool,
) -> Option<Arc<RenderImage>> {
    let first = frame(zoom.start * samples.len() as f64);
    let last = frame(zoom.at(1.0) * samples.len() as f64);
    let frames = last - first + 1;
    let width = frames.min(MAX_COLUMNS);
    let mut bins = vec![0.0f32; width * ROWS];
    let mut analyzer = Analyzer::new();
    for i in 0..frames {
        if cancelled() {
            return None;
        }
        analyzer.analyze(samples, first + i);
        let x = i * width / frames;
        for bin in 0..BINS {
            let y = ROWS - 1 - bin * ROWS / BINS;
            let peak = &mut bins[y * width + x];
            *peak = peak.max(analyzer.amplitude(bin));
        }
    }
    let mut pixels = Vec::with_capacity(bins.len() * 4);
    for amplitude in bins {
        let strength = level(amplitude, zoom.gain);
        let hot = ((strength - 0.65) / 0.35).max(0.0);
        for channel in [color.b, color.g, color.r] {
            pixels.push((255.0 * (channel + hot * (1.0 - channel))) as u8);
        }
        pixels.push((255.0 * strength.sqrt()) as u8);
    }
    Some(image_from_bgra(width as u32, ROWS as u32, pixels))
}

#[derive(Default)]
pub(super) struct Spectrogram {
    image: Option<Arc<RenderImage>>,
    request: Option<(Weak<[f32]>, Zoom, Rgba)>,
    task: Option<Task<()>>,
}

impl Spectrogram {
    pub fn clear(&mut self, cx: &mut App) {
        self.task = None;
        if let Some(image) = self.image.take() {
            cx.drop_image(image, None);
        }
    }

    pub fn load(
        &mut self,
        samples: &Arc<[f32]>,
        zoom: Zoom,
        color: Rgba,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let source = Arc::downgrade(samples);
        if let Some((prev, area, tint)) = &self.request {
            if prev.ptr_eq(&source) && *area == zoom && *tint == color {
                return self.image.clone();
            }
        }
        self.clear(cx);
        self.request = Some((source, zoom, color));
        let samples = samples.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            // Dropping the foreground task on a new zoom also stops its worker.
            let guard = Arc::new(());
            let ticket = Arc::downgrade(&guard);
            let result = cx
                .background_executor()
                .spawn(async move { raster(&samples, zoom, color, || ticket.strong_count() == 0) })
                .await;
            drop(guard);
            if let Some(image) = result {
                let _ = this.update(cx, |this, cx| {
                    this.image = Some(image);
                    cx.notify();
                });
            }
        }));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(bin: usize) -> Arc<[f32]> {
        (0..N)
            .map(|i| 0.5 * (std::f32::consts::TAU * (bin * i) as f32 / N as f32).cos())
            .collect()
    }

    #[test]
    fn hann_gain_hop_and_end_bins() {
        let mut analyzer = Analyzer::new();
        assert_eq!(frame(4096.0), 10);
        assert_eq!(frame(4096000.0), 10000);
        for bin in [0, 85, N / 2] {
            analyzer.analyze(&tone(bin), 5);
            assert!((analyzer.amplitude(bin) - 0.5).abs() < 1e-5);
        }
        analyzer.analyze(&tone(85), 5);
        assert!((analyzer.amplitude(84) - 0.25).abs() < 1e-5);
        assert!(analyzer.amplitude(83) < 1e-5);
    }

    #[test]
    fn live_fft_seeks_replaces_audio_and_preserves_thin_peaks() {
        let a = tone(85);
        let b = tone(254);
        let both: Arc<[f32]> = [a.as_ref(), b.as_ref()].concat().into();
        let mut live = Live::new(&both);
        live.update(&both, 0.75);
        assert_eq!(live.peak.0, 254);
        live.update(&both, 0.25);
        assert_eq!(live.peak.0, 85);
        assert_eq!(live.caption(2048.0), "85.0 Hz  -6.0 dBFS");
        assert_eq!(live.bars(100, 2.0).position(|v| v > 0.999), Some(4));
        live.update(&b, 0.5);
        assert_eq!(live.peak.0, 254);
        for samples in [Arc::from([]), Arc::from([f32::NAN, f32::INFINITY])] {
            live.update(&samples, 0.0);
            assert!(live.bars(4096, 1.0).all(|v| v == 0.0));
        }
    }

    #[test]
    fn spectrogram_places_low_bins_at_the_bottom_and_cancels() {
        let signal = tone(85);
        let render = |stop| raster(&signal, Zoom::default(), gpui_kit::rgb(0xffffff), || stop);
        assert!(render(true).is_none());
        let image = render(false).unwrap();
        let bytes = image.as_bytes(0).unwrap();
        let width = bytes.len() / (ROWS * 4);
        assert_eq!(width, 11);
        let alpha = |row| bytes[(row * width + 5) * 4 + 3];
        assert!(alpha(ROWS - 1 - 85 * ROWS / BINS) > 230);
        assert_eq!(alpha(0), 0);
    }
}
