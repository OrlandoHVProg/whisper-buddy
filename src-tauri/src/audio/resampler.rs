//! Stateful conversion of capture PCM to the mono 16 kHz used by the recognizers.

use std::f64::consts::PI;

const OUTPUT_RATE: u32 = 16_000;
const PHASES: usize = 128;

/// A windowed-sinc low-pass filter and a sample clock shared by all callbacks of one
/// device stream. Its fixed delay is about 1 ms at common native rates. Streams
/// that already deliver 16 kHz bypass the filter.
pub(crate) struct CaptureResampler {
    input_rate: u32,
    phase: u64,
    next: usize,
    history: Vec<f32>,
    kernels: Vec<Vec<f32>>,
}

impl CaptureResampler {
    pub(crate) fn new(input_rate: u32) -> Self {
        let taps = if input_rate > 0 && input_rate != OUTPUT_RATE {
            // Keep the filter's time span roughly constant on 44.1–192 kHz devices.
            (input_rate as usize / 500).clamp(32, 384).div_ceil(2) * 2
        } else {
            0
        };
        let kernels = if taps == 0 {
            Vec::new()
        } else {
            let cutoff = 0.44 * f64::from(input_rate.min(OUTPUT_RATE)) / f64::from(input_rate);
            (0..PHASES)
                .map(|phase| kernel(taps, cutoff, phase))
                .collect()
        };
        Self {
            input_rate,
            phase: 0,
            next: 0,
            history: vec![0.0; taps * 2],
            kernels,
        }
    }

    pub(crate) fn process(&mut self, input: &[i16], channels: u16) -> Vec<i16> {
        let channels = usize::from(channels);
        if channels == 0 || self.input_rate == 0 {
            return Vec::new();
        }
        let mono = input.chunks_exact(channels).map(|frame| {
            frame.iter().map(|&sample| i32::from(sample)).sum::<i32>() / channels as i32
        });
        if self.input_rate == OUTPUT_RATE {
            return mono.map(|sample| sample as i16).collect();
        }

        let input_rate = u64::from(self.input_rate);
        let output_rate = u64::from(OUTPUT_RATE);
        let capacity = ((mono.len() as u64 * output_rate + self.phase) / input_rate) as usize;
        let mut output = Vec::with_capacity(capacity);
        let taps = self.history.len() / 2;
        for sample in mono {
            let sample = sample as f32;
            self.history[self.next] = sample;
            self.history[self.next + taps] = sample;
            self.next = (self.next + 1) % taps;

            // Retain the rational clock remainder. Rounding each callback's length
            // independently would slowly stretch both the audio and its timestamps.
            self.phase += output_rate;
            while self.phase >= input_rate {
                self.phase -= input_rate;
                let phase = (self.phase as usize * PHASES) / OUTPUT_RATE as usize;
                let samples = &self.history[self.next..self.next + taps];
                let filtered = samples
                    .iter()
                    .zip(&self.kernels[phase])
                    .map(|(sample, weight)| sample * weight)
                    .sum::<f32>();
                output.push(filtered.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16);
            }
        }
        output
    }
}

fn kernel(taps: usize, cutoff: f64, phase: usize) -> Vec<f32> {
    let width = (taps - 1) as f64;
    let center = width / 2.0 - phase as f64 / PHASES as f64;
    let mut weights: Vec<_> = (0..taps)
        .map(|index| {
            let index = index as f64;
            let angle = 2.0 * PI * index / width;
            let blackman = 0.42 - 0.5 * angle.cos() + 0.08 * (2.0 * angle).cos();
            let position = 2.0 * cutoff * (index - center);
            let sinc = if position.abs() < f64::EPSILON {
                1.0
            } else {
                (PI * position).sin() / (PI * position)
            };
            blackman * sinc
        })
        .collect();
    let sum = weights.iter().sum::<f64>();
    weights.iter_mut().for_each(|weight| *weight /= sum);
    weights.into_iter().map(|weight| weight as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frequency: f64) -> Vec<i16> {
        (0..rate)
            .map(|n| {
                (12_000.0 * (2.0 * PI * frequency * f64::from(n) / f64::from(rate)).sin()) as i16
            })
            .collect()
    }

    fn rms(samples: &[i16]) -> f64 {
        let power = samples
            .iter()
            .map(|&sample| f64::from(sample).powi(2))
            .sum::<f64>();
        (power / samples.len() as f64).sqrt()
    }

    #[test]
    fn native_asr_rate_preserves_mono_and_downmix() {
        let mut resampler = CaptureResampler::new(16_000);
        assert_eq!(resampler.process(&[100, 200, 300], 1), [100, 200, 300]);
        assert_eq!(resampler.process(&[100, 200, 300, 400], 2), [150, 350]);
        assert!(resampler.process(&[], 1).is_empty());
    }

    #[test]
    fn exact_second_and_samples_are_independent_of_callback_boundaries() {
        for rate in [8_000, 44_100, 48_000, 96_000] {
            let input = tone(rate, 1_701.0);
            let expected = CaptureResampler::new(rate).process(&input, 1);
            let mut resampler = CaptureResampler::new(rate);
            let captured: Vec<_> = input
                .chunks(127)
                .flat_map(|callback| resampler.process(callback, 1))
                .collect();
            assert_eq!(captured.len(), OUTPUT_RATE as usize, "input rate {rate}");
            assert_eq!(captured, expected, "input rate {rate}");
        }
    }

    #[test]
    fn downsampling_keeps_speech_band_and_rejects_aliases() {
        for rate in [44_100, 48_000, 96_000] {
            let speech = CaptureResampler::new(rate).process(&tone(rate, 3_800.0), 1);
            let noise = CaptureResampler::new(rate).process(&tone(rate, 11_300.0), 1);
            // Ignore the filter's startup transient before comparing steady-state RMS.
            assert!(rms(&speech[160..]) > 8_300.0, "input rate {rate}");
            assert!(rms(&noise[160..]) < 35.0, "input rate {rate}");
        }
    }
}
