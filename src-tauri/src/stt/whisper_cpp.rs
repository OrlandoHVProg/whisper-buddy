//! Local Whisper.cpp recognition. Decode overlapping views of one utterance
//! for provisional captions, then decode its full audio for the final caption.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{mpsc, oneshot, watch};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

use crate::audio::AudioChunk;
use crate::stt::provider::{DualPassConfig, STTProvider, TranscriptResult};

use super::speech::{AudioFramer, Speech, SpeechVerifier, Utterance};

type Error = Box<dyn std::error::Error + Send + Sync>;
const MAX_TURN_MS: u64 = 16_000;
const LONG_TURN_PAUSE_MS: u64 = 200;
pub(crate) const MAX_CONTEXT_BYTES: usize = 256;
const MAX_CONTEXT_TOKENS: usize = 64;

/// A hint is valid only for the permission revision that produced it.
#[derive(Clone)]
pub(crate) struct ContextPrompt {
    text: Arc<str>,
    permission: Option<(Arc<AtomicU64>, u64)>,
}

impl ContextPrompt {
    pub(crate) fn scoped(text: Arc<str>, revision: Arc<AtomicU64>, version: u64) -> Self {
        Self {
            text,
            permission: Some((revision, version)),
        }
    }

    fn allowed(&self) -> bool {
        self.permission.as_ref().is_none_or(|(revision, version)| {
            version % 2 == 0 && revision.load(Ordering::Acquire) == *version
        })
    }
}

#[derive(Default)]
struct ContextTokens {
    text: Option<Arc<str>>,
    tokens: Vec<i32>,
}

impl ContextTokens {
    fn for_prompt(&mut self, context: &WhisperContext, prompt: &ContextPrompt) -> &[i32] {
        if self.text.as_ref() != Some(&prompt.text) {
            self.text = Some(prompt.text.clone());
            // The tokenizer can emit one token per byte. Reserve that much before
            // enforcing the smaller decoder budget. whisper-rs 0.16 does not
            // handle every negative length returned for insufficient capacity.
            self.tokens = if (1..=MAX_CONTEXT_BYTES).contains(&prompt.text.len()) {
                context
                    .tokenize(&prompt.text, prompt.text.len())
                    .ok()
                    .filter(|tokens| tokens.len() <= MAX_CONTEXT_TOKENS)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
        }
        &self.tokens
    }
}

struct Decode {
    audio: Utterance,
    segment: u64,
    final_caption: bool,
}

pub struct WhisperCppSTT {
    model_path: PathBuf,
    language: String,
    config: Arc<RwLock<DualPassConfig>>,
    context_prompt: Option<watch::Receiver<Option<ContextPrompt>>>,
    context_on_previews: bool,
    framer: AudioFramer,
    speech: Speech,
    segment: u64,
    previous_preview: usize,
    jobs: Option<std::sync::mpsc::Sender<Decode>>,
    done: Option<oneshot::Receiver<Result<(), String>>>,
    preview_in_flight: Arc<AtomicBool>,
}

impl WhisperCppSTT {
    pub fn new(model_path: PathBuf, config: Arc<RwLock<DualPassConfig>>) -> Self {
        Self {
            model_path,
            language: "en".into(),
            config,
            context_prompt: None,
            context_on_previews: false,
            framer: AudioFramer::default(),
            speech: Speech::default(),
            segment: 0,
            previous_preview: 0,
            jobs: None,
            done: None,
            preview_in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn set_context_source(&mut self, source: watch::Receiver<Option<ContextPrompt>>) {
        self.context_prompt = Some(source);
    }

    #[cfg(test)]
    pub(crate) fn set_context_prompt(&mut self, prompt: Option<Arc<str>>, apply_to_previews: bool) {
        self.context_prompt = prompt.map(|text| {
            watch::channel(Some(ContextPrompt {
                text,
                permission: None,
            })).1
        });
        self.context_on_previews = apply_to_previews;
    }
}

fn submit_final(
    speech: &mut Speech,
    segment: &mut u64,
    jobs: &std::sync::mpsc::Sender<Decode>,
) -> Result<(), std::sync::mpsc::SendError<Decode>> {
    if let Some(audio) = speech.take() {
        jobs.send(Decode {
            audio,
            segment: *segment,
            final_caption: true,
        })?;
        *segment += 1;
    }
    Ok(())
}

#[derive(Default)]
struct Hypothesis {
    text: String,
    confidence: f32,
}

fn repeats_phrase(words: &[String]) -> bool {
    (3..=6).any(|width| words.windows(width * 3).any(|tripled| {
        let (first, remaining) = tripled.split_at(width);
        remaining.chunks_exact(width).all(|phrase| phrase == first)
    }))
}

fn accepts_hypothesis(text: &str, confidence: f32, no_speech: f32) -> bool {
    if !(confidence >= 0.23 && (no_speech < 0.65 || confidence >= 0.52)) {
        return false;
    }
    let words: Vec<String> = text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return false;
    }
    // Probability rises in a decoder loop. Reject an extreme run even at
    // high confidence, while retaining ordinary repeated acknowledgements.
    let max_run = 12.max((words.len() * 4).div_ceil(5));
    let mut run = 1;
    for pair in words.windows(2) {
        run = if pair[0] == pair[1] { run + 1 } else { 1 };
        if run >= max_run {
            return false;
        }
    }
    confidence >= 0.70 || !repeats_phrase(&words)
}

fn decode(
    state: &mut WhisperState,
    audio: &[f32],
    language: &str,
    end_of_text: i32,
    context_tokens: &[i32],
) -> Result<Hypothesis, Error> {
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(language));
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_n_threads(4);
    params.set_no_context(true);
    if !context_tokens.is_empty() {
        params.set_tokens(context_tokens);
    }
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    // A low-confidence decode must not retry at higher temperatures and sample a different line.
    params.set_temperature_inc(0.0);
    state.full(params, audio)?;
    let mut chosen = Hypothesis::default();
    let mut total_tokens = 0;
    let mut total_log_probability = 0.0;
    for segment in state.as_iter() {
        let Ok(text) = segment.to_str() else { continue };
        let (tokens, sum) = (0..segment.n_tokens())
            .filter_map(|index| segment.get_token(index))
            .filter(|token| token.token_id() < end_of_text)
            .map(|token| token.token_probability().clamp(f32::MIN_POSITIVE, 1.0).ln())
            .fold((0, 0.0), |(count, sum), log_probability| (count + 1, sum + log_probability));
        if tokens == 0 || !accepts_hypothesis(text, (sum / tokens as f32).exp(), segment.no_speech_probability()) {
            continue;
        }
        if !chosen.text.is_empty() {
            chosen.text.push(' ');
        }
        chosen.text.push_str(text.trim());
        total_tokens += tokens;
        total_log_probability += sum;
    }
    if total_tokens > 0 {
        chosen.confidence = (total_log_probability / total_tokens as f32).exp();
    }
    Ok(chosen)
}

fn recognize(
    path: &Path,
    language: &str,
    jobs: std::sync::mpsc::Receiver<Decode>,
    results: mpsc::Sender<TranscriptResult>,
    preview_in_flight: &AtomicBool,
    context_prompt: Option<watch::Receiver<Option<ContextPrompt>>>,
    context_on_previews: bool,
) -> Result<(), Error> {
    let context = WhisperContext::new_with_params(path, WhisperContextParameters::default())?;
    let end_of_text = context.token_eot();
    let mut state = context.create_state()?;
    let mut verifier = SpeechVerifier::load()?;
    let mut context_cache = ContextTokens::default();
    let mut preview_emitted = false;
    for job in jobs {
        let hypothesis = if verifier.contains_speech(&job.audio.samples)? {
            let hint = context_prompt
                .as_ref()
                .filter(|_| job.final_caption || context_on_previews)
                .and_then(|source| source.borrow().clone())
                .filter(ContextPrompt::allowed);
            let tokens = hint
                .as_ref()
                .map(|prompt| context_cache.for_prompt(&context, prompt))
                .unwrap_or_default();
            let decoded = decode(&mut state, &job.audio.samples, language, end_of_text, tokens);
            if !tokens.is_empty() && hint.as_ref().is_some_and(|prompt| !prompt.allowed()) {
                // A source was revoked during inference. Confirm from the audio alone.
                decode(&mut state, &job.audio.samples, language, end_of_text, &[])?
            } else {
                decoded?
            }
        } else {
            Hypothesis::default()
        };
        let recognized_language = if language == "auto" {
            whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(str::to_owned)
        } else {
            Some(language.to_owned())
        };
        if !hypothesis.text.is_empty() || (job.final_caption && preview_emitted) {
            if results
                .blocking_send(TranscriptResult {
                    text: hypothesis.text,
                    is_final: job.final_caption,
                    confidence: hypothesis.confidence,
                    timestamp_ms: job.audio.timestamp_ms,
                    speaker: None,
                    language: recognized_language,
                    segment_id: Some(format!("line_{}", job.segment)),
                    duration_ms: Some(job.audio.duration_ms),
                })
                .is_err()
            {
                return Ok(());
            }
            preview_emitted = !job.final_caption;
        }
        if !job.final_caption {
            preview_in_flight.store(false, Ordering::Release);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{accepts_hypothesis, Arc, AtomicU64, ContextPrompt, Ordering};

    #[test]
    fn a_permission_change_invalidates_a_prepared_context() {
        let revision = Arc::new(AtomicU64::new(0));
        let previous = ContextPrompt::scoped("The Vektaro project.".into(), revision.clone(), 0);
        assert!(previous.allowed());
        revision.store(1, Ordering::Release);
        assert!(!previous.allowed());
        let during_write = ContextPrompt::scoped("The Vektaro project.".into(), revision.clone(), 1);
        assert!(!during_write.allowed());
        revision.store(2, Ordering::Release);
        assert!(!previous.allowed());
    }

    #[test]
    fn keeps_short_replies_and_code_terms_and_rejects_weak_noise_and_loops() {
        assert!(accepts_hypothesis("Sí.", 0.88, 0.99));
        assert!(accepts_hypothesis("No, no, no.", 0.45, 0.38));
        assert!(accepts_hypothesis("Long polling en PostgreSQL", 0.49, 0.42));
        assert!(!accepts_hypothesis("...", 0.9, 0.02));
        assert!(!accepts_hypothesis("Más allá", 0.31, 0.94));
        assert!(!accepts_hypothesis("texto de poca evidencia", 0.12, 0.21));
        assert!(!accepts_hypothesis("Gracias por ver. Gracias por ver. Gracias por ver.", 0.59, 0.22));
    }

    #[test]
    fn rejects_a_dominant_repeated_word_at_high_confidence() {
        let looped = "Sí, ".repeat(90);
        assert!(!accepts_hypothesis(&looped, 0.91, 0.03));
        let legitimate = "Sí, sí, sí, claro. Hay dos pruebas que quiero comentar antes de decidir.";
        assert!(accepts_hypothesis(legitimate, 0.91, 0.03));
    }
}

#[async_trait]
impl STTProvider for WhisperCppSTT {
    async fn start_stream(&mut self, results: mpsc::Sender<TranscriptResult>) -> Result<(), Error> {
        if self.jobs.is_some() {
            return Err("Stream already active".into());
        }
        if !self.model_path.is_file() {
            return Err(format!("Whisper model not found at {}", self.model_path.display()).into());
        }
        self.framer = AudioFramer::default();
        self.speech = Speech::default();
        self.segment = 0;
        self.previous_preview = 0;
        self.preview_in_flight = Arc::new(AtomicBool::new(false));

        let (jobs, incoming) = std::sync::mpsc::channel();
        let (finished, done) = oneshot::channel();
        let path = self.model_path.clone();
        let language = self.language.clone();
        let preview_in_flight = Arc::clone(&self.preview_in_flight);
        let context_prompt = self.context_prompt.clone();
        let context_on_previews = self.context_on_previews;
        std::thread::Builder::new()
            .name("whisper-cpp".into())
            .spawn(move || {
                let outcome = recognize(
                    &path,
                    &language,
                    incoming,
                    results,
                    &preview_in_flight,
                    context_prompt,
                    context_on_previews,
                ).map_err(|error| error.to_string());
                if let Err(error) = &outcome {
                    log::error!("WhisperCppSTT: {error}");
                }
                let _ = finished.send(outcome);
            })?;
        self.jobs = Some(jobs);
        self.done = Some(done);
        Ok(())
    }

    async fn feed_audio(&mut self, chunk: AudioChunk) -> Result<(), Error> {
        let Some(jobs) = self.jobs.as_ref() else {
            return Ok(());
        };
        let config = self
            .config
            .read()
            .map_err(|_| "Whisper configuration unavailable")?
            .clone();
        let initial_preview = (config.short_chunk_secs * 1000.0) as u64;
        let correction_interval = (config.long_chunk_secs * 1000.0) as u64;
        let pause = (config.pause_secs * 1000.0) as u64;
        let mut disconnected = false;
        if chunk.reopened {
            disconnected = submit_final(&mut self.speech, &mut self.segment, jobs).is_err();
            self.speech = Speech::default();
            self.framer = AudioFramer::default();
            self.previous_preview = 0;
        }
        self.framer
            .push(&chunk.pcm_data, chunk.timestamp_ms, |pcm, timestamp| {
                self.speech.push(pcm, timestamp);
                if self
                    .speech
                    .endpoint(pause, MAX_TURN_MS, LONG_TURN_PAUSE_MS)
                {
                    disconnected |=
                        submit_final(&mut self.speech, &mut self.segment, jobs).is_err();
                    self.previous_preview = 0;
                }
            });
        let interval = if self.previous_preview == 0 {
            initial_preview
        } else {
            correction_interval
        };
        if self.speech.partial_ready(self.previous_preview, interval)
            && !self.preview_in_flight.swap(true, Ordering::AcqRel)
        {
            let audio = self.speech.partial();
            self.previous_preview = self.speech.voiced_samples();
            disconnected |= jobs
                .send(Decode {
                    audio,
                    segment: self.segment,
                    final_caption: false,
                })
                .is_err();
        }
        if disconnected || self.done.as_ref().is_some_and(|done| !done.is_empty()) {
            return Err("Local Whisper transcription worker stopped".into());
        }
        Ok(())
    }

    async fn stop_stream(&mut self) -> Result<(), Error> {
        if let Some(jobs) = self.jobs.take() {
            let _ = submit_final(&mut self.speech, &mut self.segment, &jobs);
        }
        if let Some(done) = self.done.take() {
            tokio::time::timeout(Duration::from_secs(5), done)
                .await
                .map_err(|_| "Whisper took too long to confirm the last turn")???;
        }
        Ok(())
    }

    fn set_language(&mut self, language: &str) {
        self.language = language.split('-').next().unwrap_or(language).to_string();
    }
}
