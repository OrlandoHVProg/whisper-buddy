use crate::whisperbuddy::localization::{tr, tr_format, OWN_TRACK};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpal::traits::DeviceTrait;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, oneshot, watch, Mutex};
use uuid::Uuid;
use zeroize::Zeroize;

use super::echo::RemoteSpeech;
use super::memory::{self, Channel, Gap, SegmentInput, TranscriptionLanguage};
use super::transcript_context::{TranscriptContext, RECENT_TURNS};
use crate::audio::{self, AudioChunk, AudioSource};
use crate::stt::local_engines::{
    model_registry::{PARAKEET_ULTRA_ID, WHISPER_TURBO_ID},
    ModelManager,
};
use crate::stt::provider::{DualPassConfig, STTProvider, TranscriptResult};
use crate::stt::whisper_cpp::{ContextPrompt, WhisperCppSTT};

pub mod probe;
pub mod recordings;

const WATCH_INTERVAL: Duration = Duration::from_millis(500);
const MISSING_AFTER: Duration = Duration::from_secs(3);
const CHECKPOINT_EVERY: Duration = Duration::from_secs(5);
const SOURCE_SWITCH_TIMEOUT: Duration = Duration::from_secs(30);
const AUDIO_QUEUE: usize = 512;
// Audio chunks use callback timestamps, which can differ slightly across devices.
const SOURCE_SWITCH_GAP_MS: i64 = 100;
// A transcriber that stops is started again after these waits. One that keeps failing
// stays stopped, with its gap in the transcript, until explicitly retried.
const RESTART_DELAYS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
const RESTART_HEALTHY_AFTER: Duration = Duration::from_secs(60);
const RECOVERY_FEED_WINDOW: Duration = Duration::from_millis(500);
const INACTIVE_GENERATION: u32 = u32::MAX;
// Time given to the remote caption of the same moment to arrive before a microphone
// turn is compared with it.
const ECHO_WAIT: Duration = Duration::from_millis(350);

type Echo = Arc<std::sync::Mutex<RemoteSpeech>>;

#[derive(Default)]
pub struct Capture {
    run: Mutex<Option<Run>>,
    audio: std::sync::Mutex<Option<RecentAudio>>,
    stop_probe: tokio::sync::Notify,
}

impl Capture {
    /// Set only while starting/stopping a run, under the provider send lock.
    /// An inactive run has no buffer. An unauthorized run keeps no samples.
    pub(super) fn set_live_run(&self, id: &str, allowed: Option<bool>) {
        if let Ok(mut audio) = self.audio.lock() {
            if let Some(allowed) = allowed {
                *audio = Some(RecentAudio::new(id, allowed, epoch_ms()));
            } else if audio.as_ref().is_some_and(|buffer| buffer.meeting_id == id) {
                *audio = None;
            }
        }
    }

    pub(super) fn reset_live_consent(&self, id: &str, allowed: bool) {
        if let Ok(mut audio) = self.audio.lock() {
            if audio.as_ref().is_some_and(|buffer| buffer.meeting_id == id) {
                *audio = Some(RecentAudio::new(id, allowed, epoch_ms()));
            }
        }
    }

    pub(super) fn recent_pcm(&self, id: &str) -> Vec<i16> {
        // Never block a provider send on a capture transition. Start, stop and
        // source switches take the run lock before the provider send lock.
        let Ok(run) = self.run.try_lock() else { return Vec::new() };
        if run.as_ref().is_none_or(|run| run.meeting_id != id || run.task.is_finished()) {
            return Vec::new();
        }
        self.audio.lock().ok()
            .and_then(|audio| audio.as_ref().filter(|buffer| buffer.meeting_id == id)
                .map(|buffer| buffer.mix(epoch_ms() as u64)))
            .unwrap_or_default()
    }

    pub(super) fn with_inactive_meeting<T>(
        &self,
        meeting_id: &str,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let run = self.run.try_lock().map_err(|_| tr("Espera a que termine el cambio de captura", "Wait for the capture change to finish"))?;
        if run.as_ref().is_some_and(|run| run.meeting_id == meeting_id) {
            return Err(tr("Pausa o termina la captura primero", "Pause or stop capture first").into());
        }
        let result = operation()?;
        self.set_live_run(meeting_id, None);
        Ok(result)
    }
}

struct Run {
    meeting_id: String,
    origin: i64,
    sources: [DeviceSource; 2],
    devices: [Option<DeviceWorker>; 2],
    changes: mpsc::Sender<CaptureChange>,
    task: tokio::task::JoinHandle<Result<(), String>>,
}

struct DeviceWorker {
    stop: Arc<AtomicBool>,
    missing_samples: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

type OpenDevice = (DeviceWorker, DeviceAudio);

struct DeviceAudio {
    receiver: mpsc::Receiver<AudioChunk>,
    first: Option<AudioChunk>,
    missing_samples: Arc<AtomicBool>,
}

impl DeviceAudio {
    fn peek_start(&mut self) -> Option<i64> {
        if self.first.is_none() {
            self.first = self.receiver.try_recv().ok();
        }
        self.first.as_ref().map(chunk_start)
    }

    fn discard_old_candidate_audio(&mut self, now: i64) {
        // The other replacement may have taken longer to open. Leave a small
        // overlap for the handoff without replaying its startup backlog.
        let recent = |chunk: &AudioChunk| chunk.timestamp_ms as i64 >= now - 250;
        for _ in 0..AUDIO_QUEUE {
            if self.first.as_ref().is_some_and(recent) {
                break;
            }
            self.first = self.receiver.try_recv().ok();
            if self.first.is_none() {
                break;
            }
        }
    }
}

struct SourceChange {
    receivers: [Option<DeviceAudio>; 2],
    retired: [Option<DeviceWorker>; 2],
    applied: oneshot::Sender<()>,
}

enum CaptureChange {
    Sources(SourceChange),
    RetryDecoder(Channel),
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureOptions {
    mic_device: String,
    system_device: String,
    system_is_input: bool,
    process_id: Option<u32>,
    model: String,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStart {
    global_shortcut: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    shortcut_error: Option<String>,
    screenshot_shortcut: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    screenshot_shortcut_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DeviceSource {
    Input(String),
    Output {
        device: Option<String>,
        process: Option<u32>,
    },
}

impl CaptureOptions {
    fn sources(&self) -> Result<[DeviceSource; 2], String> {
        let mic_device = if self.mic_device.is_empty() || self.mic_device == "default" {
            audio::device_manager::find_input_device("default")
                .ok()
                .and_then(|device| device.name().ok())
                .unwrap_or_else(|| "default".into())
        } else {
            self.mic_device.clone()
        };
        if self.system_is_input
            && (self.system_device.is_empty()
                || self.system_device == "default"
                || self.system_device == mic_device)
        {
            return Err(tr("Elige dos fuentes diferentes", "Choose two different audio sources").into());
        }
        let mic = DeviceSource::Input(mic_device);
        let remote = if self.system_is_input {
            DeviceSource::Input(self.system_device.clone())
        } else {
            DeviceSource::Output {
                device: if self.system_device.is_empty() || self.system_device == "default" {
                    audio::device_manager::find_output_device("default")
                        .ok()
                        .and_then(|device| device.name().ok())
                } else {
                    Some(self.system_device.clone())
                },
                process: self.process_id,
            }
        };
        Ok([mic, remote])
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureStatus {
    meeting_id: String,
    channel: Channel,
    state: &'static str,
    detail: Option<String>,
    level: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    transcription: Option<DecoderStatus>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DecoderStatus {
    state: &'static str,
    detail: String,
    retry_available: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Caption {
    meeting_id: String,
    segment: SegmentInput,
    is_final: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    confirmed: Option<memory::Segment>,
}

struct CaptionIdentity {
    id: String,
    start_ms: i64,
    provisional: bool,
    preview: Option<String>,
}

fn caption_identity<'a>(
    captions: &'a mut HashMap<String, CaptionIdentity>,
    result: &TranscriptResult,
    time: i64,
) -> Option<&'a mut CaptionIdentity> {
    if result.text.trim().is_empty() {
        if !result.is_final {
            return None;
        }
        return captions
            .get_mut(result.segment_id.as_deref()?)
            .filter(|caption| caption.provisional);
    }
    let upstream = result
        .segment_id
        .clone()
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    Some(captions.entry(upstream).or_insert_with(|| CaptionIdentity {
        id: Uuid::new_v4().to_string(),
        start_ms: time,
        provisional: false,
        preview: None,
    }))
}

struct Track {
    channel: Channel,
    provider: Option<Box<dyn STTProvider>>,
    listener: tokio::task::JoinHandle<Result<(), String>>,
    recorder: Option<audio::recorder::RecorderHandle>,
    last: Option<(Instant, i64)>,
    gap: Option<Gap>,
    decoder_gap: Option<Gap>,
    decoder_error: Option<String>,
    recovery_feed: Option<(Instant, i64)>,
    level_at: Instant,
    peak_level: f32,
    checkpoint_at: Option<Instant>,
    source_boundary: Option<i64>,
    /// Where a restarted transcriber sends its captions. Dropped to let the listener end.
    results: Option<mpsc::Sender<(u32, TranscriptResult)>>,
    generation: u32,
    active_generation: Arc<AtomicU32>,
    restarts: usize,
    restart_at: Option<Instant>,
    restarted_at: Option<Instant>,
    restarting: Option<tokio::task::JoinHandle<Result<Box<dyn STTProvider>, String>>>,
}

impl Track {
    fn accept_pcm(&mut self, audio: Option<&mut RecentAudio>, index: usize, chunk: &AudioChunk, end_ms: i64) -> bool {
        self.peak_level = self.peak_level.max(audio::vad::calculate_rms(&chunk.pcm_data));
        if let Some(recorder) = &self.recorder {
            recorder.write_samples(&chunk.pcm_data, end_ms, chunk.reopened);
        }
        if let Some(audio) = audio {
            audio.remember(index, chunk);
        }
        self.active_generation.load(Ordering::Acquire) != INACTIVE_GENERATION
    }

    fn decoder_status(&self) -> Option<DecoderStatus> {
        self.decoder_error.as_ref().map(|detail| DecoderStatus {
            state: if self.restarting.is_some()
                || self.active_generation.load(Ordering::Acquire) != INACTIVE_GENERATION {
                "recovering"
            } else {
                "failed"
            },
            detail: detail.clone(),
            retry_available: self.active_generation.load(Ordering::Acquire) == INACTIVE_GENERATION
                && self.restarting.is_none()
                && self.restart_at.is_none(),
        })
    }
}

/// Captions of one run of a transcriber. A restarted one numbers its turns from zero
/// again, so each run prefixes its identifiers and never rewrites a saved turn.
fn forward(
    results: mpsc::Sender<(u32, TranscriptResult)>,
    generation: u32,
) -> mpsc::Sender<TranscriptResult> {
    let (tx, mut rx) = mpsc::channel::<TranscriptResult>(128);
    tokio::spawn(async move {
        while let Some(mut result) = rx.recv().await {
            result.segment_id = result
                .segment_id
                .map(|id| format!("r{generation}:{id}"));
            if results.send((generation, result)).await.is_err() {
                break;
            }
        }
    });
    tx
}

fn restart_transcription(app: &AppHandle, track: &mut Track, transcriber: &Transcriber) {
    let Some(results) = track.results.clone() else { return };
    let mut previous = track.provider.take();
    let mut provider = transcriber.provider(app);
    track.generation += 1;
    let generation = track.generation;
    track.restarting = Some(tokio::spawn(async move {
        if let Some(previous) = &mut previous {
            let _ = previous.stop_stream().await;
        }
        provider.start_stream(forward(results, generation)).await.map_err(|err| err.to_string())?;
        Ok(provider)
    }));
}

struct RecentAudio {
    meeting_id: String,
    allowed_since_ms: Option<i64>,
    chunks: [std::collections::VecDeque<AudioChunk>; 2],
}

impl Drop for RecentAudio {
    fn drop(&mut self) {
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.pcm_data.zeroize();
        }
    }
}

impl RecentAudio {
    fn new(id: &str, allowed: bool, now: i64) -> Self {
        Self {
            meeting_id: id.to_owned(),
            allowed_since_ms: allowed.then_some(now),
            chunks: Default::default(),
        }
    }

    fn remember(&mut self, index: usize, chunk: &AudioChunk) {
        // Device queues can still contain chunks captured before authorization.
        // Drop the whole boundary chunk, including any fractional millisecond.
        let first = chunk.timestamp_ms as i64 - (chunk.pcm_data.len().div_ceil(16) as i64);
        if self.allowed_since_ms.is_none_or(|since| first < since) {
            return;
        }
        self.expire(chunk.timestamp_ms);
        self.chunks[index].push_back(chunk.clone());
    }

    fn expire(&mut self, now: u64) {
        for queue in &mut self.chunks {
            while queue.len() >= 4096 || queue.front().is_some_and(|sample| sample.timestamp_ms <= now.saturating_sub(12_000)) {
                if let Some(mut stale) = queue.pop_front() {
                    stale.pcm_data.zeroize();
                }
            }
        }
    }

    fn mix(&self, now: u64) -> Vec<i16> {
        let Some(since) = self.allowed_since_ms else { return Vec::new() };
        let Some(end) = self.chunks.iter().flat_map(|track| track.back())
            .map(|chunk| chunk.timestamp_ms).max()
        else { return Vec::new() };
        // Measure from now as well as the callback clock, so a dropped input
        // cannot keep its last utterance available indefinitely.
        let start = now.max(end).saturating_sub(12_000).max(since as u64);
        let mut mixed = zeroize::Zeroizing::new(vec![0i32; (end.saturating_sub(start) * 16) as usize]);
        for chunk in self.chunks.iter().flatten() {
            let first = (chunk.timestamp_ms as i64 - start as i64) * 16 - chunk.pcm_data.len() as i64;
            for (i, &sample) in chunk.pcm_data.iter().enumerate() {
                if let Some(output) = mixed.get_mut((first + i as i64) as usize) {
                    *output += i32::from(sample);
                }
            }
        }
        mixed.iter()
            .map(|&sample| sample.clamp(i16::MIN as i32, i16::MAX as i32) as i16)
            .collect()
    }
}

fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn elapsed(origin: i64) -> i64 {
    (epoch_ms() - origin).max(0)
}

fn chunk_start(chunk: &AudioChunk) -> i64 {
    chunk.timestamp_ms as i64 - chunk.pcm_data.len() as i64 / 16
}

fn emit_status(
    app: &AppHandle,
    id: &str,
    channel: Channel,
    state: &'static str,
    detail: Option<String>,
    level: f32,
) {
    emit_track_status(app, id, channel, state, detail, level, None);
}

fn emit_track_status(
    app: &AppHandle,
    id: &str,
    channel: Channel,
    state: &'static str,
    detail: Option<String>,
    level: f32,
    transcription: Option<DecoderStatus>,
) {
    let _ = app.emit(
        "wb-capture",
        CaptureStatus {
            meeting_id: id.into(),
            channel,
            state,
            detail,
            level,
            transcription,
        },
    );
}

fn error(app: &AppHandle, id: &str, message: &str) {
    log::error!("Capture persistence: {message}");
    let _ = app.emit(
        "wb-capture-error",
        serde_json::json!({"meetingId":id,"message":message}),
    );
}

fn new_gap(channel: Channel, start_ms: i64, reason: impl Into<String>) -> Gap {
    Gap {
        id: Uuid::new_v4().to_string(),
        channel,
        start_ms,
        end_ms: None,
        reason: reason.into(),
    }
}

fn save_gap(app: &AppHandle, id: &str, gap: &Gap) -> Result<(), String> {
    memory::save_gap(app, id, gap.clone())?;
    let _ = app.emit("wb-gap", serde_json::json!({ "meetingId": id }));
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum CaptureModel {
    Parakeet(&'static str),
    Whisper(&'static str),
}

impl CaptureModel {
    fn select(preferred: &str, language: TranscriptionLanguage) -> Result<Self, String> {
        match preferred {
            "parakeet-ultra" => Ok(Self::Parakeet(PARAKEET_ULTRA_ID)),
            "whisper-turbo" => Ok(Self::Whisper(WHISPER_TURBO_ID)),
            "parakeet" | "whisper" | "whisper-small" => Ok(match language {
                TranscriptionLanguage::Auto => Self::Parakeet(PARAKEET_ULTRA_ID),
                TranscriptionLanguage::English | TranscriptionLanguage::Spanish => {
                    Self::Whisper(WHISPER_TURBO_ID)
                }
            }),
            _ => Err(tr("Selecciona un modelo local válido", "Choose a valid local transcription model").into()),
        }
    }

    fn decoder_language(&self, language: TranscriptionLanguage) -> TranscriptionLanguage {
        match self {
            // Parakeet infers the language from audio. Setting it here would only label the result.
            Self::Parakeet(_) => TranscriptionLanguage::Auto,
            Self::Whisper(_) => language,
        }
    }
}

struct Transcriber {
    model: CaptureModel,
    path: PathBuf,
    language: TranscriptionLanguage,
    context: Option<watch::Receiver<Option<ContextPrompt>>>,
    transcript_context: Arc<std::sync::Mutex<TranscriptContext>>,
}

impl Transcriber {
    fn resolve(
        app: &AppHandle,
        preferred: &str,
        language: TranscriptionLanguage,
    ) -> Result<Self, String> {
        let model = CaptureModel::select(preferred, language)?;
        let (engine, model_id) = match model {
            CaptureModel::Parakeet(model_id) => ("parakeet_tdt", model_id),
            CaptureModel::Whisper(model_id) => ("whisper_cpp", model_id),
        };
        let path = app
            .state::<std::sync::Mutex<ModelManager>>()
            .lock()
            .map_err(|_| "Modelos no disponibles")?
            .get_model_path(engine, model_id)
            .ok_or(tr("Descarga el modelo de transcripción seleccionado en Ajustes", "Download the selected transcription model in Settings"))?;
        if matches!(model, CaptureModel::Parakeet(_)) {
            crate::ort_runtime::ensure_loaded()?;
        }
        Ok(Self {
            model,
            path,
            language,
            context: None,
            transcript_context: Arc::default(),
        })
    }

    fn provider(&self, app: &AppHandle) -> Box<dyn STTProvider> {
        let mut provider: Box<dyn STTProvider> = match self.model {
            CaptureModel::Parakeet(_) => {
                let mut stt = crate::stt::ort_streaming::OrtStreamingSTT::new(self.path.clone());
                stt.set_app_handle(app.clone());
                Box::new(stt)
            }
            CaptureModel::Whisper(_) => {
                let mut stt = WhisperCppSTT::new(
                    self.path.clone(),
                    Arc::new(RwLock::new(DualPassConfig::default())),
                );
                if let Some(context) = self.context.clone() {
                    stt.set_context_source(context);
                }
                Box::new(stt)
            }
        };
        provider.set_language(self.model.decoder_language(self.language).as_str());
        provider
    }
}

async fn start_track(
    app: &AppHandle,
    id: &str,
    channel: Channel,
    origin: i64,
    transcriber: &Transcriber,
    recording: Option<PathBuf>,
    echo: Echo,
) -> Result<Track, String> {
    let mut provider = transcriber.provider(app);
    let (tx, mut rx) = mpsc::channel::<(u32, TranscriptResult)>(128);
    let recorder = recording
        .map(audio::recorder::start_recording_at)
        .transpose()?;
    let decoder_error = provider.start_stream(forward(tx.clone(), 0)).await.err().map(|err| err.to_string());
    let restart_at = decoder_error.as_ref().map(|_| Instant::now() + RESTART_DELAYS[0]);
    let active_generation = Arc::new(AtomicU32::new(if decoder_error.is_some() { INACTIVE_GENERATION } else { 0 }));
    let accepted_generation = active_generation.clone();
    let app = app.clone();
    let id = id.to_owned();
    let output_channel = channel;
    let started = elapsed(origin);
    let transcript_context = transcriber.transcript_context.clone();
    let listener = tokio::spawn(async move {
        let mut captions = HashMap::new();
        let mut persistence_error = None;
        while let Some((generation, result)) = rx.recv().await {
            if !result.is_final && accepted_generation.load(Ordering::Acquire) != generation {
                continue;
            }
            let duration = result.duration_ms.unwrap_or(0) as i64;
            let time = if result.timestamp_ms > 1_000_000_000_000 {
                result.timestamp_ms as i64 - origin
            } else {
                started + result.timestamp_ms as i64 - duration.max(1_000)
            }
            .max(0);
            let upstream = result.segment_id.clone();
            let Some(identity) = caption_identity(&mut captions, &result, time) else {
                continue;
            };
            let preview = if result.is_final { identity.preview.take() } else { None };
            let discarded = result.text.trim().is_empty();
            let mut segment = SegmentInput {
                id: identity.id.clone(),
                start_ms: identity.start_ms,
                end_ms: (time + duration).max(identity.start_ms),
                channel: output_channel.clone(),
                speaker: result.speaker.or_else(|| {
                    Some(
                        if matches!(output_channel, Channel::Mic) {
                            OWN_TRACK
                        } else {
                            "Audio remoto"
                        }
                        .into(),
                    )
                }),
                language: result
                    .language
                    .filter(|language| language != "auto")
                    .or_else(|| {
                        whatlang::detect(&result.text)
                            .filter(|info| info.confidence() >= 0.55)
                            .and_then(|info| match info.lang() {
                                whatlang::Lang::Eng => Some("en".into()),
                                whatlang::Lang::Spa => Some("es".into()),
                                _ => None,
                            })
                    }),
                text: if discarded {
                    String::new()
                } else {
                    result.text
                },
            };
            if !discarded {
                let heard = |check: &dyn Fn(&RemoteSpeech) -> bool| {
                    echo.lock().is_ok_and(|remote| check(&remote))
                };
                let (start, end) = (segment.start_ms, segment.end_ms);
                if matches!(output_channel, Channel::System) {
                    if let Ok(mut remote) = echo.lock() {
                        let key = upstream.as_deref().unwrap_or(&segment.id);
                        remote.heard(key, start, end, &segment.text, result.is_final);
                    }
                } else {
                    // Without headphones the microphone hears the remote side. Its final
                    // caption may still be on its way, so give it a moment to arrive.
                    if result.is_final && heard(&|remote| remote.unfinished(start, end)) {
                        tokio::time::sleep(ECHO_WAIT).await;
                    }
                    if heard(&|remote| remote.echoes(start, end, &segment.text)) {
                        if result.is_final {
                            log::info!("Dropped a microphone turn that repeats remote speech");
                            if std::mem::take(&mut identity.provisional) {
                                let mut cleared = segment;
                                cleared.text = String::new();
                                let _ = app.emit(
                                    "wb-caption",
                                    Caption { meeting_id: id.clone(), segment: cleared, is_final: true, confirmed: None },
                                );
                            }
                        }
                        continue;
                    }
                }
            }
            let mut confirmed = None;
            if result.is_final && !discarded {
                let restored = transcript_context
                    .lock()
                    .ok()
                    .and_then(|context| context.restore_with_preview(&segment.text, preview.as_deref()));
                let original = restored.map(|text| std::mem::replace(&mut segment.text, text));
                let save = || memory::save_confirmed(&app, &id, segment.clone(), original.as_deref());
                let mut saved = save();
                for _ in 0..2 {
                    if saved.is_ok() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    saved = save();
                }
                match saved {
                    Ok(saved) => confirmed = Some(saved),
                    Err(message) => {
                        error(&app, &id, &message);
                        persistence_error = Some(message);
                        continue;
                    }
                }
                if let Ok(mut context) = transcript_context.lock() {
                    // A restored turn can contain a decoding error in its raw text.
                    let evidence = if original.is_none() && result.confidence >= 0.70 {
                        &segment.text
                    } else {
                        ""
                    };
                    context.observe(evidence);
                }
            }
            if !result.is_final && !discarded {
                identity.preview = Some(segment.text.clone());
            }
            identity.provisional = !result.is_final;
            let _ = app.emit(
                "wb-caption",
                Caption {
                    meeting_id: id.clone(),
                    segment: confirmed.as_ref().map_or(segment, |saved| saved.capture.clone()),
                    is_final: result.is_final,
                    confirmed,
                },
            );
        }
        persistence_error.map_or(Ok(()), Err)
    });
    Ok(Track {
        channel,
        provider: Some(provider),
        listener,
        recorder,
        last: None,
        gap: None,
        decoder_gap: None,
        decoder_error,
        recovery_feed: None,
        level_at: Instant::now(),
        peak_level: 0.0,
        checkpoint_at: None,
        source_boundary: None,
        results: Some(tx),
        generation: 0,
        active_generation,
        restarts: 0,
        restart_at,
        restarted_at: None,
        restarting: None,
    })
}

async fn capture_loop(
    app: AppHandle,
    id: String,
    origin: i64,
    mut receivers: [Option<DeviceAudio>; 2],
    mut changes: mpsc::Receiver<CaptureChange>,
    mut tracks: [Track; 2],
    transcriber: Transcriber,
) -> Result<(), String> {
    let mut watch = tokio::time::interval(WATCH_INTERVAL);
    let started = Instant::now();
    let start_ms = elapsed(origin);
    let mut failure = None;
    let mut ending = false;
    loop {
        if ending && receivers.iter().all(Option::is_none) {
            break;
        }
        tokio::select! {
            next = next_audio(&mut receivers) => {
                let (index, chunk) = next;
                let Some(mut chunk) = chunk else {
                    receivers[index] = None;
                    if !changes.is_closed() {
                        let track = &mut tracks[index];
                        let time = track.last.map_or(start_ms, |(_, time)| time);
                        mark_missing_device(&app, &id, track, time);
                    }
                    continue;
                };
                let track = &mut tracks[index];
                if let Some(audio) = &receivers[index] {
                    audio.missing_samples.store(false, Ordering::Release);
                }
                let gap_start = if let Some(boundary) = track.source_boundary {
                    let Some(gap) = trim_source_overlap(&mut chunk, origin, boundary) else { continue; };
                    track.source_boundary = None;
                    // Finish any old utterance before decoding the new physical source.
                    chunk.reopened = true;
                    gap
                } else {
                    None
                };
                let end = (chunk.timestamp_ms as i64 - origin).max(0);
                let at = end.saturating_sub((chunk.pcm_data.len() as i64) / 16);
                if track.gap.is_some() {
                    if let Err(message) = close_gap(&app, &id, &mut track.gap, at) {
                        error(&app, &id, &message);
                    }
                } else if let Some((boundary, reason)) = gap_start
                    .map(|start| (start, "Interrupción al cambiar la fuente de audio"))
                    .or_else(|| {
                        track.last.map(|(_, last)| last)
                            .filter(|&last| chunk.reopened && at.saturating_sub(last) > SOURCE_SWITCH_GAP_MS)
                            .map(|start| (start, "Interrupción al recuperar el audio remoto"))
                    })
                {
                    let mut gap = new_gap(track.channel, boundary, reason);
                    gap.end_ms = Some(at);
                    if let Err(message) = save_gap(&app, &id, &gap) { error(&app, &id, &message); }
                }
                let now = Instant::now();
                track.last = Some((now, end));
                if track.decoder_error.is_none()
                    && track.checkpoint_at.is_none_or(|last| now.duration_since(last) >= CHECKPOINT_EVERY) {
                    track.checkpoint_at = Some(now);
                    if let Err(message) = memory::checkpoint_capture(&app, &id, track.channel, end) {
                        error(&app, &id, &message);
                    }
                }
                let can_transcribe = {
                    let state = app.state::<Capture>();
                    let mut recent = state.audio.lock().ok();
                    let audio = recent.as_deref_mut().and_then(Option::as_mut).filter(|audio| audio.meeting_id == id);
                    track.accept_pcm(audio, index, &chunk, end)
                };
                if now.duration_since(track.level_at) >= Duration::from_millis(150) {
                    let level = std::mem::take(&mut track.peak_level);
                    emit_track_status(&app, &id, track.channel, "live", None, level, track.decoder_status());
                    track.level_at = now;
                }
                if track.decoder_error.is_some() && track.decoder_gap.is_none() {
                    open_decoder_gap(&app, &id, track, at);
                }
                if can_transcribe {
                    let Some(decoder) = &mut track.provider else { continue };
                    match decoder.feed_audio(chunk).await {
                        Ok(()) if track.decoder_error.is_some() => {
                            let (ready_at, start) = *track.recovery_feed.get_or_insert((now, at));
                            if now.duration_since(ready_at) >= RECOVERY_FEED_WINDOW {
                                track.decoder_error = None;
                                track.recovery_feed = None;
                                track.restarted_at = Some(now);
                                if let Err(message) = close_gap(&app, &id, &mut track.decoder_gap, start) {
                                    error(&app, &id, &message);
                                }
                                emit_track_status(&app, &id, track.channel, "live", None, track.peak_level, None);
                            }
                        }
                        Ok(()) => {
                            if let Err(message) = close_gap(&app, &id, &mut track.decoder_gap, at) {
                                error(&app, &id, &message);
                            }
                        }
                        Err(err) => {
                            track.active_generation.store(INACTIVE_GENERATION, Ordering::Release);
                            track.recovery_feed = None;
                            track.restarted_at = None;
                            track.decoder_error = Some(err.to_string());
                            track.restart_at = RESTART_DELAYS.get(track.restarts).map(|delay| now + *delay);
                            open_decoder_gap(&app, &id, track, at);
                            emit_track_status(&app, &id, track.channel, "live", None, track.peak_level, track.decoder_status());
                        }
                    }
                }
            }
            change = changes.recv(), if !ending => {
                let Some(change) = change else {
                    ending = true;
                    continue;
                };
                match change {
                    CaptureChange::Sources(change) => {
                        for (index, receiver) in change.receivers.into_iter().enumerate() {
                            if let Some(receiver) = receiver {
                                let track = &mut tracks[index];
                                // Commit the handoff where the last accepted audio ended.
                                track.source_boundary = track.last.map(|(_, end)| end);
                                track.level_at = Instant::now() - Duration::from_millis(150);
                                track.peak_level = 0.0;
                                receivers[index] = Some(receiver);
                            }
                        }
                        drop(change.retired);
                        let _ = change.applied.send(());
                    }
                    CaptureChange::RetryDecoder(channel) => {
                        if let Some(track) = tracks.iter_mut().find(|track| track.channel == channel) {
                            if track.decoder_status().is_some_and(|status| status.retry_available) {
                                track.restarts = 0;
                                track.restart_at = Some(Instant::now());
                            }
                        }
                    }
                }
            }
            _ = watch.tick() => {
                if let Ok(mut recent) = app.state::<Capture>().audio.lock() {
                    if let Some(buffer) = recent.as_mut().filter(|buffer| buffer.meeting_id == id) {
                        buffer.expire(epoch_ms() as u64);
                    }
                }
                for (track, audio) in tracks.iter_mut().zip(&receivers) {
                    let (last, time) = track.last.unwrap_or((started, start_ms));
                    if last.elapsed() >= MISSING_AFTER {
                        if let Some(audio) = audio {
                            audio.missing_samples.store(true, Ordering::Release);
                        }
                        mark_missing_device(&app, &id, track, time);
                    }
                }
                for track in tracks.iter_mut() {
                    if track.restarting.as_ref().is_some_and(|work| work.is_finished()) {
                        let Some(work) = track.restarting.take() else { continue };
                        match work.await.map_err(|error| error.to_string()).and_then(|result| result) {
                            Ok(provider) => {
                                track.provider = Some(provider);
                                track.active_generation.store(track.generation, Ordering::Release);
                                log::warn!("Restarted the local transcriber, attempt {}", track.restarts);
                            }
                            Err(reason) => {
                                log::error!("Could not restart the local transcriber: {reason}");
                                track.decoder_error = Some(reason);
                                track.restart_at = RESTART_DELAYS.get(track.restarts).map(|delay| Instant::now() + *delay);
                            }
                        }
                    }
                    if !ending && track.restart_at.is_some_and(|at| Instant::now() >= at) {
                        track.restart_at = None;
                        track.restarts += 1;
                        restart_transcription(&app, track, &transcriber);
                    } else if track.decoder_error.is_none()
                        && track.restarted_at.is_some_and(|at| at.elapsed() >= RESTART_HEALTHY_AFTER)
                    {
                        track.restarts = 0;
                        track.restarted_at = None;
                    }
                }
            }
        }
    }
    for mut track in tracks {
        if track.last.is_none() && track.gap.is_none() {
            track.gap = Some(new_gap(
                track.channel.clone(),
                start_ms,
                "Sin señal del dispositivo",
            ));
        }
        if let Err(message) = close_gap(&app, &id, &mut track.gap, elapsed(origin)) {
            failure = Some(message);
        }
        let last_audio = track.last.map_or(start_ms, |(_, end)| end);
        if let Err(message) = close_gap(&app, &id, &mut track.decoder_gap, last_audio) {
            failure = Some(message);
        }
        if let Some(work) = track.restarting.take() {
            if let Ok(Ok(provider)) = work.await {
                track.provider = Some(provider);
            }
        }
        if let Some(mut decoder) = track.provider.take() {
            if let Err(err) = decoder.stop_stream().await {
                if track.decoder_error.is_none() { failure = Some(err.to_string()); }
            }
        }
        drop(track.results.take());
        if let Some(recorder) = track.recorder {
            if let Err(message) = recorder.stop() {
                failure = Some(message);
            }
        }
        match track.listener.await {
            Ok(Ok(())) => {}
            Ok(Err(message)) => failure = Some(message),
            Err(err) => failure = Some(err.to_string()),
        }
        if let Err(message) = memory::clear_capture_checkpoint(&app, &id, track.channel) {
            failure = Some(message);
        }
        emit_status(&app, &id, track.channel, "idle", None, 0.0);
    }
    failure.map_or(Ok(()), Err)
}

fn mark_missing_device(app: &AppHandle, id: &str, track: &mut Track, time: i64) {
    if track.gap.is_some() {
        return;
    }
    if let Err(message) = close_gap(app, id, &mut track.decoder_gap, time) {
        error(app, id, &message);
    }
    track.recovery_feed = None;
    let reason = "Sin señal del dispositivo";
    let gap = new_gap(track.channel, time, reason);
    if let Err(message) = save_gap(app, id, &gap) {
        error(app, id, &message);
    } else if let Err(message) = memory::clear_capture_checkpoint(app, id, track.channel) {
        error(app, id, &message);
    }
    track.checkpoint_at = None;
    track.gap = Some(gap);
    emit_status(app, id, track.channel, "gap", Some(reason.into()), 0.0);
}

fn open_decoder_gap(app: &AppHandle, id: &str, track: &mut Track, start: i64) {
    if track.decoder_gap.is_some() { return; }
    let gap = new_gap(track.channel, start, "Transcripción local interrumpida");
    track.checkpoint_at = None;
    if let Err(message) = save_gap(app, id, &gap) {
        error(app, id, &message);
    } else if let Err(message) = memory::clear_capture_checkpoint(app, id, track.channel) {
        error(app, id, &message);
    }
    track.decoder_gap = Some(gap);
}

fn close_gap(app: &AppHandle, id: &str, current: &mut Option<Gap>, at: i64) -> Result<(), String> {
    if let Some(gap) = current {
        gap.end_ms.get_or_insert(at.max(gap.start_ms));
        save_gap(app, id, gap)?;
        *current = None;
    }
    Ok(())
}

async fn receive_audio(receiver: &mut Option<DeviceAudio>) -> Option<AudioChunk> {
    match receiver {
        Some(audio) => match audio.first.take() {
            Some(first) => Some(first),
            None => audio.receiver.recv().await,
        },
        None => std::future::pending().await,
    }
}

async fn next_audio(receivers: &mut [Option<DeviceAudio>; 2]) -> (usize, Option<AudioChunk>) {
    let [mic, system] = receivers;
    tokio::select! {
        chunk = receive_audio(mic) => (0, chunk),
        chunk = receive_audio(system) => (1, chunk),
    }
}

/// Returns None while a staged chunk is wholly inside the audio already processed.
/// A retained chunk may also reveal an actual gap after the last old sample.
fn trim_source_overlap(chunk: &mut AudioChunk, origin: i64, boundary: i64) -> Option<Option<i64>> {
    let end = chunk.timestamp_ms as i64 - origin;
    if end <= boundary {
        return None;
    }
    let keep_samples = (end - boundary) as usize * 16;
    if keep_samples < chunk.pcm_data.len() {
        let overlap = chunk.pcm_data.len() - keep_samples;
        chunk.pcm_data.drain(..overlap);
    }
    let start = end - chunk.pcm_data.len() as i64 / 16;
    Some((start - boundary > SOURCE_SWITCH_GAP_MS).then_some(boundary))
}

fn run_device(
    device: DeviceSource,
    source: AudioSource,
    tx: mpsc::Sender<AudioChunk>,
    stop: Arc<AtomicBool>,
    ready: oneshot::Sender<Result<(), String>>,
) {
    match device {
        DeviceSource::Input(device) => {
            let on_disconnect = stop_device_callback(stop.clone(), std::thread::current());
            match audio::mic_capture::start_mic_capture_with_disconnect(
                &device,
                tx,
                source,
                on_disconnect,
            ) {
                Ok(_stream) => {
                    if ready.send(Ok(())).is_ok() {
                        wait_for_device_stop(&stop);
                    }
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        }
        DeviceSource::Output { device, process } => {
            let output = match process {
                #[cfg(target_os = "macos")]
                Some(pid) => {
                    audio::system_capture::start_selected_process(tx, stop.clone(), device, pid)
                }
                #[cfg(not(target_os = "macos"))]
                Some(_) => Err(tr("La selección por aplicación requiere macOS", "Per-app audio capture requires macOS").into()),
                None => {
                    audio::system_capture::start_system_capture_device(tx, stop.clone(), device)
                }
            };
            match output {
                Ok(thread) => {
                    if ready.send(Ok(())).is_err() {
                        stop.store(true, Ordering::Release);
                    }
                    let _ = thread.join();
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        }
    }
}

fn stop_device_callback(
    stop: Arc<AtomicBool>,
    worker: std::thread::Thread,
) -> impl Fn() + Send + 'static {
    move || {
        stop.store(true, Ordering::Release);
        worker.unpark();
    }
}

fn wait_for_device_stop(stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        std::thread::park();
    }
}

impl DeviceWorker {
    async fn open(device: DeviceSource, source: AudioSource) -> Result<OpenDevice, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let (ready, response) = oneshot::channel();
        let (tx, receiver) = mpsc::channel(AUDIO_QUEUE);
        let thread = std::thread::Builder::new()
            .name("whisperbuddy-audio".into())
            .spawn(move || run_device(device, source, tx, worker_stop, ready))
            .map_err(|err| tr_format!("No se pudo abrir el dispositivo de audio: {err}", "Could not open the audio device: {err}"))?;
        let worker = Self {
            stop,
            missing_samples: Arc::new(AtomicBool::new(false)),
            thread: Some(thread),
        };
        response
            .await
            .map_err(|_| tr("El dispositivo de audio se cerró al iniciar", "The audio device closed during startup"))??;
        let audio = DeviceAudio {
            receiver,
            first: None,
            missing_samples: worker.missing_samples.clone(),
        };
        Ok((worker, audio))
    }

    async fn replacement(
        worker: &Option<Self>,
        current: &DeviceSource,
        requested: &DeviceSource,
        source: AudioSource,
    ) -> Result<Option<OpenDevice>, String> {
        if current == requested && worker.as_ref().is_some_and(Self::is_receiving) {
            return Ok(None);
        }
        tokio::time::timeout(SOURCE_SWITCH_TIMEOUT, async {
            let (worker, mut audio) = Self::open(requested.clone(), source).await?;
            audio.first = Some(
                audio
                    .receiver
                    .recv()
                    .await
                    .ok_or(tr("La fuente de audio se cerró antes de entregar datos", "The audio source closed before sending data"))?,
            );
            Ok(Some((worker, audio)))
        })
        .await
        .map_err(|_| tr("La nueva fuente de audio no entregó datos a tiempo", "The new audio source did not send data in time"))?
    }

    fn is_receiving(&self) -> bool {
        !self.stop.load(Ordering::Acquire)
            && !self.missing_samples.load(Ordering::Acquire)
            && self
                .thread
                .as_ref()
                .is_some_and(|thread| !thread.is_finished())
    }

    fn signal_stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    async fn finish(mut self) -> Result<(), String> {
        self.signal_stop();
        if let Some(thread) = self.thread.take() {
            tokio::task::spawn_blocking(move || thread.join())
                .await
                .map_err(|err| err.to_string())?
                .map_err(|_| tr("El dispositivo de audio se cerró inesperadamente", "The audio device closed unexpectedly"))?;
        }
        Ok(())
    }
}

impl Drop for DeviceWorker {
    fn drop(&mut self) {
        self.signal_stop();
    }
}

#[tauri::command]
pub fn wb_output_processes() -> Result<serde_json::Value, String> {
    #[cfg(target_os = "macos")]
    {
        return serde_json::to_value(audio::system_capture::output_processes()?)
            .map_err(|error| error.to_string());
    }
    #[cfg(not(target_os = "macos"))]
    Ok(serde_json::json!([]))
}

#[tauri::command]
pub async fn wb_start_capture(
    app: AppHandle,
    state: State<'_, Capture>,
    meeting_id: String,
    options: CaptureOptions,
) -> Result<CaptureStart, String> {
    let mut run = state.run.lock().await;
    if run.is_some() {
        return Err(tr("Ya hay una reunión en captura", "Another meeting is already capturing audio").into());
    }
    let record = memory::wb_meeting(app.clone(), meeting_id.clone())?;
    if record.meeting.ended_at.is_some() {
        return Err(tr("La reunión ya terminó", "The meeting has already ended").into());
    }
    let sources = options.sources()?;
    let preferred = record.meeting.options.capture_model.as_deref().unwrap_or(&options.model);
    let mut transcriber = Transcriber::resolve(&app, preferred, record.meeting.language)?;
    if let Ok(mut context) = transcriber.transcript_context.lock() {
        let start = record.segments.len().saturating_sub(RECENT_TURNS as usize);
        for segment in &record.segments[start..] {
            if segment.reviewed {
                context.observe_reviewed(&segment.capture.text);
            } else if segment.capture.text == segment.original_text {
                context.observe_history(&segment.capture.text);
            } else {
                context.observe("");
            }
        }
    }
    if matches!(transcriber.model, CaptureModel::Whisper(_)) {
        transcriber.context = super::vocabulary::prepare(&app, &record.meeting);
    }
    log::info!("Local transcription: {:?}, language {}", transcriber.model, record.meeting.language.as_str());
    let dir = record.meeting.options.retain_audio
        .then(|| recordings::directory(&app, &meeting_id))
        .transpose()?;
    if let Some(dir) = &dir {
        std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    }
    let (mic, system) = tokio::join!(
        DeviceWorker::open(sources[0].clone(), AudioSource::Mic),
        DeviceWorker::open(sources[1].clone(), AudioSource::System),
    );
    let errors = [mic.as_ref().err().cloned(), system.as_ref().err().cloned()];
    if let [Some(mic), Some(system)] = &errors {
        return Err(tr_format!("Micrófono: {mic}. Audio remoto: {system}", "Microphone: {mic}. Call audio: {system}"));
    }
    let [(mic_device, mic_rx), (system_device, system_rx)] =
        [mic, system].map(|device| match device {
            Ok((worker, audio)) => (Some(worker), Some(audio)),
            Err(_) => (None, None),
        });
    let devices = [mic_device, system_device];
    let mut receivers = [mic_rx, system_rx];
    // Preserve the first callback and use its first sample as the timeline
    // origin. Core Audio may prompt for consent or initialize slowly.
    let origin = if let Some(origin) = record.meeting.capture_started_ms {
        origin
    } else {
        let earliest = receivers
            .iter_mut()
            .flatten()
            .filter_map(DeviceAudio::peek_start)
            .min();
        if let Some(start) = earliest {
            start
        } else if let Ok((index, Some(chunk))) =
            tokio::time::timeout(Duration::from_millis(300), next_audio(&mut receivers)).await
        {
            let start = chunk_start(&chunk);
            if let Some(audio) = &mut receivers[index] {
                audio.first = Some(chunk);
            }
            start
        } else {
            epoch_ms()
        }
    };
    let part = elapsed(origin);
    let recording_id = Uuid::new_v4();
    let recording = |name| {
        dir.as_ref()
            .map(|path| path.join(format!("{part:09}-{recording_id}-{name}.wav")))
    };
    let echo = Echo::default();
    let mic = start_track(
        &app,
        &meeting_id,
        Channel::Mic,
        origin,
        &transcriber,
        recording("mic"),
        echo.clone(),
    )
    .await;
    let system = start_track(
        &app,
        &meeting_id,
        Channel::System,
        origin,
        &transcriber,
        recording("system"),
        echo,
    )
    .await;
    let mut tracks = match (mic, system) {
        (Ok(mic), Ok(system)) => [mic, system],
        (mic, system) => {
            let message = mic
                .as_ref()
                .err()
                .or(system.as_ref().err())
                .cloned()
                .unwrap_or_default();
            for track in [mic, system].into_iter().flatten() {
                stop_unstarted_track(track).await;
            }
            let _ = finish_devices(devices).await;
            return Err(message);
        }
    };
    if let Err(message) = memory::set_capture_origin(&app, &meeting_id, origin) {
        let _ = finish_devices(devices).await;
        for track in tracks {
            stop_unstarted_track(track).await;
        }
        return Err(message);
    }
    // Every track closes any prior pause when its first real callback arrives.
    for (track, problem) in tracks.iter_mut().zip(errors) {
        track.gap = record
            .gaps
            .iter()
            .find(|gap| gap.end_ms.is_none() && gap.channel == track.channel)
            .cloned();
        if let Some(reason) = problem {
            if track.gap.is_none() {
                let gap = new_gap(track.channel.clone(), part, reason.clone());
                if let Err(message) = save_gap(&app, &meeting_id, &gap) {
                    error(&app, &meeting_id, &message);
                }
                track.gap = Some(gap);
            }
            emit_status(
                &app,
                &meeting_id,
                track.channel.clone(),
                "gap",
                Some(reason),
                0.0,
            );
        } else {
            emit_status(
                &app,
                &meeting_id,
                track.channel.clone(),
                "starting",
                None,
                0.0,
            );
        }
    }
    app.state::<super::providers::Requests>().begin_live_run(&app, &state, &meeting_id).await;
    let (changes, pending) = mpsc::channel(1);
    let task = tokio::spawn(capture_loop(
        app.clone(),
        meeting_id.clone(),
        origin,
        receivers,
        pending,
        tracks,
        transcriber,
    ));
    #[cfg(target_os = "macos")]
    let shortcut_meeting = meeting_id.clone();
    *run = Some(Run {
        meeting_id,
        origin,
        sources,
        devices,
        changes,
        task,
    });
    #[cfg(target_os = "macos")]
    {
        use super::answer_shortcut::Availability;

        let registration = match super::answer_shortcut::register(&app, shortcut_meeting) {
            Ok(completion) => completion.await.unwrap_or_else(|_| {
                Availability::unavailable(tr("No se pudieron activar los atajos globales.", "Could not enable the global shortcuts.").into())
            }),
            Err(error) => Availability::unavailable(error),
        };
        let shortcut_error = registration.answer.err();
        let screenshot_shortcut_error = registration.screenshot.err();
        if let Some(error) = &shortcut_error {
            log::warn!("Global answer shortcut unavailable: {error}");
        }
        if let Some(error) = &screenshot_shortcut_error {
            log::warn!("Global screenshot shortcut unavailable: {error}");
        }
        return Ok(CaptureStart {
            global_shortcut: shortcut_error.is_none(),
            shortcut_error,
            screenshot_shortcut: screenshot_shortcut_error.is_none(),
            screenshot_shortcut_error,
        });
    }
    #[cfg(not(target_os = "macos"))]
    Ok(CaptureStart::default())
}

#[tauri::command]
pub async fn wb_change_capture_sources(
    app: AppHandle,
    state: State<'_, Capture>,
    meeting_id: String,
    options: CaptureOptions,
) -> Result<(), String> {
    let mut active = state.run.lock().await;
    let run = active
        .as_mut()
        .filter(|run| run.meeting_id == meeting_id && !run.task.is_finished())
        .ok_or(tr("La reunión no está capturando audio", "The meeting is not capturing audio"))?;
    let sources = options.sources()?;
    let (mic, system) = tokio::try_join!(
        async {
            DeviceWorker::replacement(
                &run.devices[0],
                &run.sources[0],
                &sources[0],
                AudioSource::Mic,
            )
            .await
            .map_err(|error| tr_format!("Micrófono: {error}", "Microphone: {error}"))
        },
        async {
            DeviceWorker::replacement(
                &run.devices[1],
                &run.sources[1],
                &sources[1],
                AudioSource::System,
            )
            .await
            .map_err(|error| tr_format!("Audio remoto: {error}", "Call audio: {error}"))
        },
    )?;
    if mic.is_none() && system.is_none() {
        return Ok(());
    }

    let mut candidates = [mic, system];
    let now = epoch_ms();
    for (worker, audio) in candidates.iter_mut().flatten() {
        if !worker.is_receiving() || audio.receiver.is_closed() {
            return Err(tr("La nueva fuente de audio se desconectó antes del cambio", "The new audio source disconnected before the switch").into());
        }
        audio.discard_old_candidate_audio(now);
    }
    let slot = run
        .changes
        .reserve()
        .await
        .map_err(|_| tr("La captura se cerró durante el cambio de fuentes", "Capture stopped while changing audio sources"))?;
    // Both replacement inputs are ready. Keep the local tracks running but
    // don't append audio from the old application to a new Live request.
    let requests = app.state::<super::providers::Requests>();
    requests.stop_live_run(&state, &meeting_id).await;
    let (applied, confirmed) = oneshot::channel();
    let mut change = SourceChange {
        receivers: [None, None],
        retired: [None, None],
        applied,
    };
    for (index, candidate) in candidates.into_iter().enumerate() {
        if let Some((worker, receiver)) = candidate {
            change.retired[index] = run.devices[index].replace(worker);
            change.receivers[index] = Some(receiver);
        }
    }
    run.sources = sources;
    slot.send(CaptureChange::Sources(change));
    confirmed
        .await
        .map_err(|_| tr("La captura se cerró durante el cambio de fuentes", "Capture stopped while changing audio sources"))?;
    requests.begin_live_run(&app, &state, &meeting_id).await;
    Ok(())
}

#[tauri::command]
pub async fn wb_retry_transcription(
    state: State<'_, Capture>,
    meeting_id: String,
    channel: Channel,
) -> Result<(), String> {
    let active = state.run.lock().await;
    let run = active.as_ref().filter(|run| run.meeting_id == meeting_id && !run.task.is_finished())
        .ok_or(tr("La reunión no está capturando audio", "The meeting is not capturing audio"))?;
    run.changes.send(CaptureChange::RetryDecoder(channel)).await
        .map_err(|_| tr("La captura se cerró antes de reiniciar la transcripción", "Capture stopped before transcription could restart").into())
}

async fn finish_devices(devices: [Option<DeviceWorker>; 2]) -> Result<(), String> {
    for device in devices.iter().flatten() {
        device.signal_stop();
    }
    let mut result = Ok(());
    for device in devices.into_iter().flatten() {
        result = result.and(device.finish().await);
    }
    result
}

async fn stop_unstarted_track(mut track: Track) {
    if let Some(mut decoder) = track.provider.take() {
        let _ = decoder.stop_stream().await;
    }
    drop(track.results.take());
    if let Some(recorder) = track.recorder {
        let _ = recorder.stop();
    }
    let _ = track.listener.await;
}

async fn stop_run(app: &AppHandle, state: &Capture, id: &str, pause: bool) -> Result<(), String> {
    let mut active = state.run.lock().await;
    if active.as_ref().is_some_and(|run| run.meeting_id != id) {
        return Err(tr("Otra reunión está capturando audio", "Another meeting is capturing audio").into());
    }
    // Close the send gate before draining the devices and transcription queues.
    app.state::<super::providers::Requests>().stop_live_run(state, id).await;
    if let Some(run) = active.take() {
        #[cfg(target_os = "macos")]
        super::answer_shortcut::unregister(app);
        let stopped_at = epoch_ms();
        drop(run.changes);
        let device_result = finish_devices(run.devices).await;
        let result = run.task.await.map_err(|err| err.to_string())?;
        if pause {
            memory::save_pause(app, id, (stopped_at - run.origin).max(0))?;
            let _ = app.emit("wb-gap", serde_json::json!({ "meetingId": id }));
        }
        device_result?;
        result?;
    }
    Ok(())
}

#[tauri::command]
pub async fn wb_pause_capture(
    app: AppHandle,
    state: State<'_, Capture>,
    meeting_id: String,
) -> Result<(), String> {
    stop_run(&app, &state, &meeting_id, true).await
}

#[tauri::command]
pub async fn wb_end_capture(
    app: AppHandle,
    state: State<'_, Capture>,
    meeting_id: String,
) -> Result<(), String> {
    stop_run(&app, &state, &meeting_id, false).await?;
    memory::wb_end_meeting(app, meeting_id)
}

pub async fn shutdown(app: &AppHandle) {
    let state = app.state::<Capture>();
    let id = state
        .run
        .lock()
        .await
        .as_ref()
        .map(|run| run.meeting_id.clone());
    if let Some(id) = id {
        let _ = stop_run(app, &state, &id, true).await;
    }
}

impl Capture {
    /// Keep a new capture from starting between the final check and the bundle swap.
    pub(super) fn with_idle_audio<T>(
        &self,
        action: impl FnOnce() -> Result<T, &'static str>,
    ) -> Result<T, &'static str> {
        let guard = self.run.try_lock().map_err(|_| "busy")?;
        if guard.is_some() {
            return Err("busy");
        }
        action()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        caption_identity, next_audio, stop_device_callback, trim_source_overlap,
        wait_for_device_stop, Arc, AtomicBool, AudioChunk, AudioSource, Capture, CaptureModel,
        DeviceAudio, DeviceSource, DeviceWorker, Duration, HashMap, Ordering, RecentAudio, Run,
        TranscriptResult, TranscriptionLanguage,
    };
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn a_restarted_transcriber_never_reuses_the_identity_of_a_saved_turn() {
        let (results, mut received) = mpsc::channel(8);
        let caption = |id: &str| TranscriptResult {
            text: "hola".into(), is_final: true, confidence: 0.9, timestamp_ms: 0,
            speaker: None, language: None, segment_id: Some(id.into()), duration_ms: None,
        };
        let first = super::forward(results.clone(), 0);
        let second = super::forward(results, 1);
        // Both runs call their first turn «ort_0».
        first.send(caption("ort_0")).await.unwrap();
        let (before_gen, before) = received.recv().await.unwrap();
        second.send(caption("ort_0")).await.unwrap();
        let (after_gen, after) = received.recv().await.unwrap();
        assert_eq!((before_gen, after_gen), (0, 1));
        assert_eq!(before.segment_id.as_deref(), Some("r0:ort_0"));
        assert_eq!(after.segment_id.as_deref(), Some("r1:ort_0"));
        let mut captions = HashMap::new();
        let saved = caption_identity(&mut captions, &before, 1_000).unwrap().id.clone();
        assert_ne!(caption_identity(&mut captions, &after, 9_000).unwrap().id, saved);
        // The listener ends once every run has closed its side.
        drop((first, second));
        assert!(received.recv().await.is_none());
    }

    #[tokio::test]
    async fn lifecycle_blocks_active_capture_deletion_and_clears_only_its_recent_audio() {
        let capture = Capture::default();
        capture.with_idle_audio(|| {
            assert!(capture.run.try_lock().is_err());
            Ok(())
        }).unwrap();
        let (changes, _) = mpsc::channel(1);
        let mut guard = capture.run.lock().await;
        *guard = Some(Run {
            meeting_id: "active".into(),
            origin: 0,
            sources: [DeviceSource::Input("unopened".into()), DeviceSource::Output { device: None, process: None }],
            devices: [None, None],
            changes,
            task: tokio::spawn(async { Ok(()) }),
        });
        assert!(capture.with_inactive_meeting::<()>("active", || panic!("capture is transitioning")).is_err());
        assert_eq!(capture.with_idle_audio::<()>(|| panic!("update during capture")), Err("busy"));
        drop(guard);
        assert!(capture.with_inactive_meeting::<()>("active", || panic!("capture is active")).is_err());
        assert_eq!(capture.with_idle_audio::<()>(|| panic!("update during capture")), Err("busy"));

        *capture.audio.lock().unwrap() = Some(RecentAudio::new("active", true, 0));
        capture.with_inactive_meeting("unrelated", || Ok(())).unwrap();
        assert!(capture.audio.lock().unwrap().is_some());
        let run = capture.run.lock().await.take().unwrap();
        run.task.await.unwrap().unwrap();
        capture.with_inactive_meeting("active", || Ok(())).unwrap();
        assert!(capture.audio.lock().unwrap().is_none());
    }

    fn audio_chunk(source: AudioSource, end_ms: u64, length_ms: usize) -> AudioChunk {
        AudioChunk {
            source,
            timestamp_ms: end_ms,
            pcm_data: vec![1; 16 * length_ms],
            is_speech: true,
            reopened: false,
        }
    }

    #[test]
    fn live_audio_excludes_queued_preconsent_samples_and_expires_when_devices_are_silent() {
        let mut audio = RecentAudio::new("meeting", false, 0);
        audio.remember(0, &audio_chunk(AudioSource::Mic, 50, 20));
        assert!(audio.chunks[0].is_empty());
        let mut audio = RecentAudio::new("meeting", true, 100);
        for end in [90, 110] {
            audio.remember(0, &audio_chunk(AudioSource::Mic, end, 20));
        }
        assert!(audio.mix(130).is_empty());
        let mut remote = audio_chunk(AudioSource::System, 120, 20);
        remote.pcm_data.fill(9);
        audio.remember(1, &remote);
        assert_eq!(audio.mix(130), vec![9; 320]);
        assert_eq!(audio.mix(12_110), vec![9; 160]);
        assert!(audio.mix(12_120).is_empty());
        audio.expire(12_120);
        assert!(audio.chunks.iter().all(|track| track.is_empty()));
    }

    #[tokio::test]
    async fn live_audio_requires_a_running_capture_and_never_crosses_consent_or_session_boundaries() {
        let state = Capture::default();
        let requests = super::super::providers::Requests::default();
        let meeting = "meeting";
        let record = |sample: i16| {
            let mut recent = state.audio.lock().unwrap();
            let Some(recent) = recent.as_mut() else { return };
            let end = recent.allowed_since_ms.unwrap_or_default() as u64 + 20;
            let mut chunk = audio_chunk(AudioSource::System, end, 20);
            chunk.pcm_data.fill(sample);
            recent.remember(1, &chunk);
        };
        state.set_live_run(meeting, Some(true));
        record(1);
        assert!(state.recent_pcm(meeting).is_empty());
        let (changes, _) = mpsc::channel(1);
        *state.run.lock().await = Some(Run {
            meeting_id: meeting.into(), origin: 0,
            sources: [DeviceSource::Input("test".into()), DeviceSource::Output { device: None, process: None }],
            devices: [None, None], changes,
            task: tokio::spawn(std::future::pending()),
        });
        assert_eq!(state.recent_pcm(meeting), vec![1; 320]);
        assert!(state.recent_pcm("other").is_empty());
        state.reset_live_consent("other", false);
        assert_eq!(state.recent_pcm(meeting), vec![1; 320]);
        use super::super::{memory::MeetingOptions, providers::Provider};
        let live = MeetingOptions {
            provider: Some(Provider::GeminiLive), audio_consent: true, ..Default::default()
        };
        let flash = MeetingOptions { provider: Some(Provider::GeminiFlash), ..Default::default() };
        requests.update_meeting_options(meeting, &state, || Ok((live.clone(), flash.clone()))).await.unwrap();
        record(2);
        requests.update_meeting_options(meeting, &state, || Ok((flash, live.clone()))).await.unwrap();
        assert!(state.recent_pcm(meeting).is_empty());
        record(3);
        assert_eq!(state.recent_pcm(meeting), vec![3; 320]);
        let changed = MeetingOptions { response_model: Some("new-live".into()), ..live.clone() };
        requests.update_meeting_options(meeting, &state, || Ok((live, changed))).await.unwrap();
        assert!(state.recent_pcm(meeting).is_empty());
        record(3);
        requests.stop_live_run(&state, meeting).await;
        // The local transcription and recording queues can still be draining.
        record(4);
        state.reset_live_consent(meeting, true);
        assert!(state.audio.lock().unwrap().is_none());
        assert!(state.recent_pcm(meeting).is_empty());
        state.set_live_run(meeting, Some(true));
        assert!(state.recent_pcm(meeting).is_empty());
        record(5);
        assert_eq!(state.recent_pcm(meeting), vec![5; 320]);
        state.run.lock().await.take().unwrap().task.abort();
        assert!(state.recent_pcm(meeting).is_empty());
    }

    #[tokio::test]
    async fn a_failed_decoder_keeps_recording_its_audio_and_the_other_track() {
        use super::{audio, Channel, Instant, Track, INACTIVE_GENERATION};
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&directory).unwrap();
        let make_track = |channel, name: &str| Track {
            channel,
            provider: None,
            listener: tokio::spawn(async { Ok(()) }),
            recorder: Some(audio::recorder::start_recording_at(directory.join(name)).unwrap()),
            last: None,
            gap: None,
            decoder_gap: None,
            decoder_error: None,
            recovery_feed: None,
            level_at: Instant::now(),
            peak_level: 0.0,
            checkpoint_at: None,
            source_boundary: None,
            results: None,
            generation: 0,
            active_generation: Default::default(),
            restarts: 0,
            restart_at: None,
            restarted_at: None,
            restarting: None,
        };
        let mut mic = make_track(Channel::Mic, "mic.wav");
        let mut remote = make_track(Channel::System, "remote.wav");
        let mut audio = RecentAudio::new("continuity", true, 0);
        for (index, time) in [20, 40, 60].into_iter().enumerate() {
            if index == 1 {
                remote.decoder_error = Some("Transcriber closed".into());
                remote.active_generation.store(INACTIVE_GENERATION, Ordering::Release);
                let status = remote.decoder_status().unwrap();
                assert_eq!(status.state, "failed");
                assert!(status.retry_available);
            }
            if index == 2 {
                remote.active_generation.store(1, Ordering::Release);
                assert_eq!(remote.decoder_status().unwrap().state, "recovering");
            }
            let mic_pcm = audio_chunk(AudioSource::Mic, time, 20);
            let mut remote_pcm = audio_chunk(AudioSource::System, time, 20);
            remote_pcm.pcm_data.fill((index + 2) as i16);
            assert!(mic.accept_pcm(Some(&mut audio), 0, &mic_pcm, time as i64));
            assert_eq!(remote.accept_pcm(Some(&mut audio), 1, &remote_pcm, time as i64), index != 1);
            assert!(mic.peak_level > 0.0 && remote.peak_level > 0.0);
        }
        let wav = |track: Track| {
            let path = track.recorder.unwrap().stop().unwrap();
            hound::WavReader::open(path).unwrap().samples::<i16>()
                .collect::<Result<Vec<_>, _>>().unwrap()
        };
        assert_eq!(wav(mic), vec![1; 16 * 60]);
        let expected = [vec![2; 320], vec![3; 320], vec![4; 320]].concat();
        assert_eq!(wav(remote), expected);
        assert_eq!(audio.chunks[1].iter().flat_map(|chunk| chunk.pcm_data.iter().copied()).collect::<Vec<_>>(), expected);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn empty_final_only_withdraws_an_existing_provisional_caption() {
        let mut captions = HashMap::new();
        let mut result = TranscriptResult {
            text: String::new(),
            is_final: true,
            confidence: 0.0,
            timestamp_ms: 0,
            speaker: None,
            language: None,
            segment_id: Some("provider-turn".into()),
            duration_ms: None,
        };
        assert!(caption_identity(&mut captions, &result, 500).is_none());
        result.text = "Provisional".into();
        result.is_final = false;
        let interim = caption_identity(&mut captions, &result, 750).unwrap();
        let stable_id = interim.id.clone();
        interim.provisional = true;

        result.text = " \n".into();
        assert!(caption_identity(&mut captions, &result, 800).is_none());
        result.is_final = true;
        let withdrawal = caption_identity(&mut captions, &result, 900).unwrap();
        assert_eq!(withdrawal.id, stable_id);
        assert_eq!(withdrawal.start_ms, 750);
        withdrawal.provisional = false;
        assert!(caption_identity(&mut captions, &result, 950).is_none());
        result.segment_id = None;
        assert!(caption_identity(&mut captions, &result, 950).is_none());
    }

    #[test]
    fn handoff_trims_overlapping_samples_and_marks_a_real_gap() {
        let mut stale = audio_chunk(AudioSource::System, 1_200, 20);
        assert_eq!(trim_source_overlap(&mut stale, 1_000, 200), None);

        let mut overlapping = audio_chunk(AudioSource::System, 1_210, 20);
        assert_eq!(
            trim_source_overlap(&mut overlapping, 1_000, 200),
            Some(None)
        );
        assert_eq!(overlapping.pcm_data.len(), 160);

        let mut delayed = audio_chunk(AudioSource::System, 1_370, 20);
        assert_eq!(
            trim_source_overlap(&mut delayed, 1_000, 200),
            Some(Some(200))
        );
        assert_eq!(delayed.pcm_data.len(), 320);
    }

    #[tokio::test]
    async fn replacing_remote_discards_startup_backlog_and_keeps_mic_queue() {
        let (mic_sender, mic) = mpsc::channel(4);
        let (remote_sender, remote) = mpsc::channel(4);
        let mut sources = [
            Some(DeviceAudio {
                receiver: mic,
                first: None,
                missing_samples: Arc::new(AtomicBool::new(false)),
            }),
            None,
        ];
        mic_sender
            .send(audio_chunk(AudioSource::Mic, 1_140, 20))
            .await
            .unwrap();
        remote_sender
            .send(audio_chunk(AudioSource::System, 850, 20))
            .await
            .unwrap();
        remote_sender
            .send(audio_chunk(AudioSource::System, 1_120, 20))
            .await
            .unwrap();
        let mut staged = DeviceAudio {
            receiver: remote,
            first: Some(audio_chunk(AudioSource::System, 600, 20)),
            missing_samples: Arc::new(AtomicBool::new(false)),
        };
        staged.discard_old_candidate_audio(1_140);
        sources[1] = Some(staged);

        let mut chunks = Vec::new();
        for _ in 0..2 {
            let (channel, chunk) = next_audio(&mut sources).await;
            chunks.push((channel, chunk.unwrap().timestamp_ms));
        }
        chunks.sort_unstable();
        assert_eq!(chunks, [(0, 1_140), (1, 1_120)]);
    }

    #[tokio::test]
    async fn unavailable_input_can_reopen_same_route_without_stopping_other_worker() {
        fn fixture_worker() -> (DeviceWorker, std::sync::mpsc::Receiver<()>) {
            let stop = Arc::new(AtomicBool::new(false));
            let worker_stop = stop.clone();
            let (exit, exited) = std::sync::mpsc::channel();
            let thread = std::thread::spawn(move || {
                wait_for_device_stop(&worker_stop);
                let _ = exit.send(());
            });
            (
                DeviceWorker {
                    stop,
                    missing_samples: Arc::new(AtomicBool::new(false)),
                    thread: Some(thread),
                },
                exited,
            )
        }

        let (mic, mic_exit) = fixture_worker();
        let (remote, remote_exit) = fixture_worker();
        let route = DeviceSource::Input("Unavailable WhisperBuddy fixture input".into());
        assert!(mic.is_receiving() && remote.is_receiving());
        let mic = Some(mic);
        assert!(
            DeviceWorker::replacement(&mic, &route, &route, AudioSource::Mic)
                .await
                .unwrap()
                .is_none()
        );
        let worker = mic.as_ref().unwrap();
        let disconnect = stop_device_callback(
            worker.stop.clone(),
            worker.thread.as_ref().unwrap().thread().clone(),
        );
        disconnect();
        mic_exit.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(!worker.is_receiving() && remote.is_receiving());
        // The named test input does not exist. Reaching its open error confirms
        // an unchanged disconnected route is retried instead of returning no-op.
        assert!(
            DeviceWorker::replacement(&mic, &route, &route, AudioSource::Mic)
                .await
                .is_err()
        );
        assert!(remote_exit.try_recv().is_err());
        remote.missing_samples.store(true, Ordering::Release);
        assert!(!remote.is_receiving());
    }

    #[test]
    fn capture_engine_selection_is_independent_of_meeting_language() {
        use TranscriptionLanguage::{Auto, English, Spanish};

        for language in [Auto, English, Spanish] {
            let ultra = CaptureModel::select("parakeet-ultra", language).unwrap();
            let turbo = CaptureModel::select("whisper-turbo", language).unwrap();
            assert_eq!(ultra, CaptureModel::Parakeet("parakeet-ultra-int8"));
            assert_eq!(turbo, CaptureModel::Whisper("large-v3-turbo-q5_0"));
            assert_eq!(ultra.decoder_language(language), Auto);
            assert_eq!(turbo.decoder_language(language), language);
        }
        assert!(CaptureModel::select("unknown", Auto).is_err());
    }

    #[test]
    fn retired_capture_models_resolve_to_the_meeting_language_recommendation() {
        use TranscriptionLanguage::{Auto, English, Spanish};

        for retired in ["parakeet", "whisper", "whisper-small"] {
            for (language, recommended) in [
                (Auto, "parakeet-ultra"),
                (English, "whisper-turbo"),
                (Spanish, "whisper-turbo"),
            ] {
                assert_eq!(
                    CaptureModel::select(retired, language).unwrap(),
                    CaptureModel::select(recommended, language).unwrap()
                );
            }
        }
    }
}
