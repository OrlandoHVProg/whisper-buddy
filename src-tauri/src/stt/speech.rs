//! Local 16 kHz speech detection and utterance boundaries for the ASR engines.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use ort::{session::Session, value::TensorRef};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;

const SAMPLE_RATE: usize = 16_000;
const FRAME_SAMPLES: usize = SAMPLE_RATE / 100;
const FRAME_MS: u64 = 10;
const ONSET_FRAMES: usize = 4;
// Reject brief noise bursts that the classifier mistakes for voice. Real
// single-word replies remain eligible for a final after 120 ms of voice.
const MIN_SPEECH_FRAMES: usize = 12;
const PREROLL_FRAMES: usize = 16;
const TAIL_SAMPLES: usize = 12 * FRAME_SAMPLES;
const SPEECH_PROBABILITY: f32 = 0.5;
// A turn that nears its maximum length ends at the first brief pause, between words
// or phrases. Waiting for the maximum cuts through the middle of a word.
const EARLY_END_FROM_PERCENT: u64 = 70;

/// Confirm complete windows of speech before an ASR model decodes a candidate.
/// Sonora still supplies the low-cost streaming boundaries and timestamps.
pub(super) struct SpeechVerifier {
    session: Session,
}

impl SpeechVerifier {
    pub(super) fn load() -> Result<Self, String> {
        crate::ort_runtime::ensure_loaded()?;
        let init = || -> ort::Result<Session> {
            Session::builder()?
                .with_intra_threads(1)?
                .with_inter_threads(1)?
                .commit_from_memory(include_bytes!("../../models/silero_vad_v6.onnx"))
        };
        let session =
            init().map_err(|error| format!("No se pudo iniciar la detección de voz: {error}"))?;
        Ok(Self { session })
    }

    pub(super) fn contains_speech(&mut self, audio: &[f32]) -> Result<bool, String> {
        const WINDOW: usize = 512;
        const CONTEXT: usize = 64;
        const FRAME: usize = WINDOW + CONTEXT;
        // Three consecutive 32 ms windows reject the screenshot cue while
        // retaining brief replies.
        const REQUIRED_WINDOWS: usize = 3;
        let windows = audio.len().div_ceil(WINDOW);
        if windows < REQUIRED_WINDOWS {
            return Ok(false);
        }
        let mut input = vec![0.0; windows * FRAME];
        for (index, (samples, frame)) in audio
            .chunks(WINDOW)
            .zip(input.chunks_exact_mut(FRAME))
            .enumerate()
        {
            let offset = index * WINDOW;
            if index > 0 {
                frame[..CONTEXT].copy_from_slice(&audio[offset - CONTEXT..offset]);
            }
            frame[CONTEXT..CONTEXT + samples.len()].copy_from_slice(samples);
        }
        // Each call is an independent utterance. The ONNX graph processes
        // the sequence in order and carries its recurrent state across windows.
        let initial_state = [0.0_f32; 128];
        let mut verify = || -> ort::Result<bool> {
            let samples = TensorRef::from_array_view(([windows, FRAME], input.as_slice()))?;
            let hidden = TensorRef::from_array_view(([1, 1, 128], initial_state.as_slice()))?;
            let cell = TensorRef::from_array_view(([1, 1, 128], initial_state.as_slice()))?;
            let output = self
                .session
                .run(ort::inputs!["input" => samples, "h" => hidden, "c" => cell])?;
            let (_, probabilities) = output[0].try_extract_tensor::<f32>()?;
            Ok(probabilities.windows(REQUIRED_WINDOWS).any(|frames| {
                frames
                    .iter()
                    .all(|&probability| probability >= SPEECH_PROBABILITY)
            }))
        };
        verify().map_err(|error| format!("No se pudo verificar la voz: {error}"))
    }
}

#[derive(Default)]
pub(super) struct AudioFramer {
    samples: Vec<i16>,
    next_ms: Option<u64>,
}

impl AudioFramer {
    pub(super) fn push(
        &mut self,
        samples: &[i16],
        end_ms: u64,
        mut frame: impl FnMut(&[i16], u64),
    ) {
        let end_ms = if end_ms == 0 {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
        } else {
            end_ms
        };
        // Source callbacks are rarely multiples of 10 ms. Carry the remainder
        // across callbacks and backdate each complete frame from the new end.
        self.samples.extend_from_slice(samples);
        let observed = end_ms.saturating_sub(self.samples.len() as u64 / 16);
        let start = self
            .next_ms
            .filter(|next| next.abs_diff(observed) <= 100)
            .unwrap_or(observed);
        let mut frames = self.samples.chunks_exact(FRAME_SAMPLES);
        for (index, pcm) in (&mut frames).enumerate() {
            frame(pcm, start + index as u64 * FRAME_MS);
        }
        let remaining = frames.remainder().len();
        let processed = self.samples.len() - remaining;
        self.next_ms = Some(start + processed as u64 / 16);
        self.samples.drain(..processed);
    }
}

pub(super) struct Utterance {
    pub(super) samples: Vec<f32>,
    pub(super) timestamp_ms: u64,
    pub(super) duration_ms: u64,
}

pub(super) struct Speech {
    vad: VoiceActivityDetectorWrapper,
    preroll: VecDeque<[f32; FRAME_SAMPLES]>,
    preroll_samples: usize,
    active: Vec<f32>,
    start_ms: u64,
    voiced_samples: usize,
    speech_frames: usize,
    onset: usize,
    silence: usize,
    continued: bool,
}

impl Default for Speech {
    fn default() -> Self {
        Self {
            vad: VoiceActivityDetectorWrapper::new(
                sonora_simd::detect_backend(),
                SAMPLE_RATE as i32,
            ),
            preroll: VecDeque::with_capacity(PREROLL_FRAMES),
            preroll_samples: 0,
            active: Vec::new(),
            start_ms: 0,
            voiced_samples: 0,
            speech_frames: 0,
            onset: 0,
            silence: 0,
            continued: false,
        }
    }
}

impl Speech {
    pub(super) fn push(&mut self, pcm: &[i16], start_ms: u64) {
        let mut samples = std::array::from_fn::<_, FRAME_SAMPLES, _>(|i| f32::from(pcm[i]));
        // The WebRTC model expects float values in the original PCM16 range.
        let probability = self.vad.analyze(&samples);
        let speech = probability >= SPEECH_PROBABILITY && pcm.iter().any(|&sample| sample != 0);
        for sample in &mut samples {
            *sample /= 32768.0;
        }

        if self.active.is_empty() {
            if self.preroll.len() == PREROLL_FRAMES {
                self.preroll.pop_front();
            }
            self.preroll.push_back(samples);
            if speech {
                self.onset += 1;
                if self.onset < ONSET_FRAMES && !self.continued {
                    return;
                }
            } else {
                self.onset = 0;
                self.continued = false;
                return;
            }
            self.start_ms = start_ms.saturating_sub((self.onset - 1) as u64 * FRAME_MS);
            self.speech_frames = self.onset;
            self.preroll_samples = (self.preroll.len() - self.onset) * FRAME_SAMPLES;
            self.active.extend(self.preroll.drain(..).flatten());
        } else {
            self.active.extend_from_slice(&samples);
            self.speech_frames += usize::from(speech);
        }
        self.silence = if speech { 0 } else { self.silence + 1 };
        if speech {
            self.voiced_samples = self.active.len();
        }
    }

    pub(super) fn endpoint(&self, silence_ms: u64, maximum_ms: u64, long_turn_pause_ms: u64) -> bool {
        if self.active.is_empty() {
            return false;
        }
        let length_ms = self.active.len() as u64 / 16;
        let pause_ms = self.silence as u64 * FRAME_MS;
        pause_ms >= silence_ms
            || length_ms >= maximum_ms
            || (length_ms >= maximum_ms * EARLY_END_FROM_PERCENT / 100
                && pause_ms >= long_turn_pause_ms)
    }

    pub(super) fn partial_ready(&self, previous_samples: usize, interval_ms: u64) -> bool {
        self.silence < 20
            && self.speech_frames >= MIN_SPEECH_FRAMES
            && self.voiced_samples().saturating_sub(previous_samples) as u64 / 16 >= interval_ms
    }

    pub(super) fn partial(&self) -> Utterance {
        Utterance {
            samples: self.active[..self.voiced_samples].to_vec(),
            timestamp_ms: self.start_ms,
            duration_ms: self.duration_ms(),
        }
    }

    /// Once the tail has arrived, these are the exact samples take() would
    /// return. Keep listening so speech after a short hesitation stays joined.
    pub(super) fn pending_final(&self, pause_ms: u64) -> Option<&[f32]> {
        if self.speech_frames < MIN_SPEECH_FRAMES || self.silence as u64 * FRAME_MS < pause_ms {
            return None;
        }
        self.active.get(..self.voiced_samples + TAIL_SAMPLES)
    }

    pub(super) fn take(&mut self) -> Option<Utterance> {
        if self.active.is_empty() {
            return None;
        }
        let mut samples = std::mem::take(&mut self.active);
        samples.truncate(self.voiced_samples + TAIL_SAMPLES);
        self.continued = self.silence == 0;
        self.onset = 0;
        self.silence = 0;
        let valid = std::mem::take(&mut self.speech_frames) >= MIN_SPEECH_FRAMES;
        valid.then_some(Utterance {
            samples,
            timestamp_ms: self.start_ms,
            duration_ms: self.duration_ms(),
        })
    }

    pub(super) fn voiced_samples(&self) -> usize {
        self.voiced_samples.saturating_sub(self.preroll_samples)
    }

    fn duration_ms(&self) -> u64 {
        // Audio sample count is stable even if device callbacks are jittery.
        self.voiced_samples() as u64 / 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_noise_cannot_become_a_final_caption() {
        let mut speech = Speech::default();
        speech.active = vec![0.02; 6 * FRAME_SAMPLES];
        speech.voiced_samples = speech.active.len();
        speech.speech_frames = 6;
        assert!(!speech.partial_ready(0, 0));
        assert!(speech.take().is_none());
    }

    #[test]
    fn a_long_turn_ends_at_a_brief_pause_before_the_hard_limit() {
        let talking = |seconds: usize, pause_frames: usize| {
            let mut speech = Speech::default();
            speech.active = vec![0.02; seconds * SAMPLE_RATE];
            speech.voiced_samples = speech.active.len() - pause_frames * FRAME_SAMPLES;
            speech.speech_frames = seconds * 100 - pause_frames;
            speech.silence = pause_frames;
            speech
        };
        // Early in the turn only the full pause ends it.
        assert!(!talking(5, 25).endpoint(650, 10_000, 200));
        assert!(talking(5, 65).endpoint(650, 10_000, 200));
        // From 70 % of the limit a pause of 200 ms is enough, and a shorter one is not.
        assert!(talking(8, 20).endpoint(650, 10_000, 200));
        assert!(!talking(8, 10).endpoint(650, 10_000, 200));
        // Without any pause the limit still applies.
        assert!(!talking(9, 0).endpoint(650, 10_000, 200));
        assert!(talking(10, 0).endpoint(650, 10_000, 200));
        // The cut leaves the pause out and the next turn starts with a fresh onset.
        let mut speech = talking(8, 20);
        let turn = speech.take().unwrap();
        assert!(turn.samples.len() <= 8 * SAMPLE_RATE - 20 * FRAME_SAMPLES + TAIL_SAMPLES);
        assert!(!speech.continued);
    }

    #[test]
    fn pending_final_keeps_the_tail_and_does_not_close_a_hesitation() {
        let mut speech = Speech {
            speech_frames: 100,
            voiced_samples: SAMPLE_RATE,
            active: vec![0.1; SAMPLE_RATE],
            ..Speech::default()
        };
        for _ in 0..81 { speech.push(&[0; FRAME_SAMPLES], 0); }
        assert!(speech.pending_final(820).is_none());
        speech.push(&[0; FRAME_SAMPLES], 0);
        let candidate = speech.pending_final(820).unwrap().to_vec();
        assert_eq!(candidate.len(), SAMPLE_RATE + TAIL_SAMPLES);
        assert!(!speech.endpoint(1_000, 20_000, 450));
        for _ in 0..18 { speech.push(&[0; FRAME_SAMPLES], 0); }
        assert!(speech.endpoint(1_000, 20_000, 450));
        assert_eq!(speech.take().unwrap().samples, candidate);
    }

    #[test]
    fn a_longer_pause_policy_keeps_breaths_inside_a_turn() {
        let mut speech = Speech::default();
        let mut endpoint_at = |elapsed_ms: usize, pause_ms: usize| {
            speech.active.resize(elapsed_ms * SAMPLE_RATE / 1000, 0.02);
            speech.silence = pause_ms / FRAME_MS as usize;
            speech.endpoint(1_000, 20_000, 450)
        };

        assert!(!endpoint_at(5_000, 750));
        assert!(!endpoint_at(5_000, 930));
        assert!(endpoint_at(5_000, 1_000));
        assert!(!endpoint_at(8_000, 280));
        assert!(!endpoint_at(11_000, 0));
        assert!(!endpoint_at(14_000, 440));
        assert!(endpoint_at(14_000, 450));
        assert!(!endpoint_at(19_990, 0));
        assert!(endpoint_at(20_000, 0));
    }
}
