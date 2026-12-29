//! The frequency analysis behind the player's views and a waveform's
//! spectrogram: one windowed transform, its levels and their colors.

use std::sync::{Arc, OnceLock};

use gpui_kit::Rgba;
use realfft::{num_complex::Complex32, RealFftPlanner, RealToComplex};

/// Samples in one transform.
pub(crate) const N: usize = 4096;
/// Frequencies in one transform, from DC to half the sample rate.
pub(crate) const BINS: usize = N / 2 + 1;
/// The level that draws as nothing, in dB under full scale.
pub(crate) const FLOOR_DB: f32 = -96.0;

#[derive(Clone)]
struct Plan {
    fft: Arc<dyn RealToComplex<f32>>,
    hann: Arc<[f32]>,
}

/// A Hann-windowed transform and its buffers, for reuse from frame to frame.
pub(crate) struct Analyzer {
    plan: Plan,
    input: Vec<f32>,
    output: Vec<Complex32>,
    scratch: Vec<Complex32>,
}

impl Analyzer {
    pub fn new() -> Self {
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

    /// Transform the window centered on sample `center`, with silence past
    /// the ends of `samples` and in place of samples that are not finite.
    pub fn analyze(&mut self, samples: &[f32], center: usize) {
        let center = center.min(samples.len());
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

    /// The amplitude of the sine at `bin`, 1 for full scale.
    // A periodic Hann sums to N/2. Double only bins with a negative-frequency partner.
    pub fn amplitude(&self, bin: usize) -> f32 {
        let scale = if bin == 0 || bin == N / 2 { 2.0 } else { 4.0 };
        self.output[bin].norm() * (scale / N as f32)
    }
}

/// `amplitude` in dB under full scale.
pub(crate) fn decibels(amplitude: f32) -> f32 {
    20.0 * amplitude.log10()
}

/// How strongly `amplitude` shows, from 0 at the floor to 1 at full scale.
pub(crate) fn level(amplitude: f32, gain: f32) -> f32 {
    (1.0 - decibels(amplitude * gain) / FLOOR_DB).clamp(0.0, 1.0)
}

/// The pixel of a spectrogram at `level` (BGRA): from clear through `color`
/// to white.
pub(crate) fn heat(level: f32, color: Rgba) -> [u8; 4] {
    let hot = ((level - 0.65) / 0.35).max(0.0);
    let tint = |channel: f32| (255.0 * (channel + hot * (1.0 - channel))) as u8;
    [
        tint(color.b),
        tint(color.g),
        tint(color.r),
        (255.0 * level.sqrt()) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_reads_its_own_amplitude_at_every_kind_of_bin() {
        let tone = |bin: usize| -> Vec<f32> {
            (0..N)
                .map(|i| 0.5 * (std::f32::consts::TAU * (bin * i) as f32 / N as f32).cos())
                .collect()
        };
        let mut analyzer = Analyzer::new();
        for bin in [0, 85, N / 2] {
            analyzer.analyze(&tone(bin), N / 2);
            assert!((analyzer.amplitude(bin) - 0.5).abs() < 1e-5);
        }
        analyzer.analyze(&tone(85), N / 2);
        assert!((analyzer.amplitude(84) - 0.25).abs() < 1e-5);
        assert!(analyzer.amplitude(83) < 1e-5);
    }

    #[test]
    fn levels_run_from_the_floor_to_full_scale() {
        assert_eq!(level(0.0, 1.0), 0.0);
        assert_eq!(level(1.0, 1.0), 1.0);
        assert!((level(0.5, 1.0) - (1.0 - 6.02 / 96.0)).abs() < 1e-3);
        let ink = gpui_kit::rgb(0x336699);
        assert_eq!(heat(0.0, ink)[3], 0);
        assert_eq!(heat(1.0, ink), [255; 4]);
    }
}
