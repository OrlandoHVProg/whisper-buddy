use super::{SAMPLE_RATE, TIMESTAMP_ORIGIN};
use crate::audio::{AudioChunk, AudioSource};
use crate::stt::ort_streaming::OrtStreamingSTT;
use crate::stt::provider::{DualPassConfig, STTProvider, TranscriptResult};
use crate::stt::whisper_cpp::WhisperCppSTT;
use crate::whisperbuddy::transcript_context::TranscriptContext;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{sleep_until, Instant};

const PACKET_SAMPLES: usize = SAMPLE_RATE as usize / 10;

#[derive(Clone, Copy)]
enum Engine {
    WhisperSmall,
    WhisperTurbo,
    WhisperLarge,
    Parakeet,
    ParakeetUltra,
}

impl Engine {
    fn name(self, context: &WhisperComparisonContext) -> &'static str {
        match self {
            Self::WhisperSmall => "whisper-small",
            Self::WhisperTurbo if context.prompt.is_some() && context.previews => {
                "whisper-turbo-context-previews"
            }
            Self::WhisperTurbo if context.prompt.is_some() => "whisper-turbo-context",
            Self::WhisperTurbo => "whisper-turbo",
            Self::WhisperLarge => "whisper-large-v3",
            Self::Parakeet => "parakeet-v3",
            Self::ParakeetUltra => "parakeet-ultra-int8",
        }
    }

    fn provider(
        self,
        model: &Path,
        language: &str,
        context: &WhisperComparisonContext,
    ) -> Box<dyn STTProvider> {
        match self {
            Self::WhisperSmall | Self::WhisperTurbo | Self::WhisperLarge => {
                let mut provider = WhisperCppSTT::new(
                    model.to_owned(),
                    Arc::new(RwLock::new(DualPassConfig::default())),
                );
                provider.set_language(language);
                if context.prompt.is_some() {
                    provider.set_context_prompt(context.prompt.clone(), context.previews);
                }
                Box::new(provider)
            }
            Self::Parakeet | Self::ParakeetUltra => {
                let mut provider = OrtStreamingSTT::new(model.to_owned());
                provider.set_language("auto");
                Box::new(provider)
            }
        }
    }
}

struct WhisperComparisonContext {
    prompt: Option<Arc<str>>,
    previews: bool,
}

fn comparison_prompt(variable: &str) -> Option<Arc<str>> {
    env::var(variable)
        .ok()
        .map(|prompt| prompt.trim().to_owned())
        .filter(|prompt| !prompt.is_empty())
        .map(Arc::from)
}

#[derive(Deserialize, Serialize)]
struct Event {
    engine: String,
    lang: String,
    track: String,
    kind: String,
    text: String,
    start_ms: u64,
    end_ms: u64,
    observed_ms: f64,
    segment_id: Option<String>,
    confidence: Option<f32>,
}

fn read_wav(path: &Path) -> Vec<i16> {
    let wav = hound::WavReader::open(path).expect("open benchmark WAV");
    let spec = wav.spec();
    assert_eq!(spec.sample_rate, SAMPLE_RATE, "{}", path.display());
    assert_eq!(spec.channels, 1, "{}", path.display());
    assert_eq!(spec.bits_per_sample, 16, "{}", path.display());
    assert_eq!(spec.sample_format, hound::SampleFormat::Int);
    wav.into_samples().collect::<hound::Result<_>>().unwrap()
}

async fn observe(
    mut rx: mpsc::Receiver<TranscriptResult>,
    engine: &'static str,
    language: &'static str,
    track: &'static str,
    playback_start: Instant,
    speed: f64,
) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(result) = rx.recv().await {
        // Use the same timeline as the audio. Only 1× observations measure live latency.
        let observed_ms = milliseconds(playback_start.elapsed()) * speed;
        let start_ms = result
            .timestamp_ms
            .checked_sub(TIMESTAMP_ORIGIN)
            .expect("benchmark-relative audio timestamp");
        events.push(Event {
            engine: engine.to_owned(),
            lang: language.to_owned(),
            track: track.to_owned(),
            kind: if result.is_final { "final" } else { "partial" }.to_owned(),
            text: result.text,
            start_ms,
            end_ms: start_ms + result.duration_ms.expect("audio duration"),
            observed_ms,
            segment_id: result.segment_id,
            confidence: Some(result.confidence),
        });
    }
    events
}

#[test]
#[ignore = "requires a saved stream of events from the local ASR comparison"]
fn replay_transcript_context_on_saved_events() {
    #[derive(Default)]
    struct ReplayMeeting {
        context: TranscriptContext,
        previews: HashMap<String, (String, String)>,
    }

    let input = env::var_os("WB_TRANSCRIPT_CONTEXT_INPUT").expect("set WB_TRANSCRIPT_CONTEXT_INPUT");
    let output =
        env::var_os("WB_TRANSCRIPT_CONTEXT_OUTPUT").expect("set WB_TRANSCRIPT_CONTEXT_OUTPUT");
    let mut events: Vec<Event> = BufReader::new(File::open(input).unwrap())
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).expect("parse an ASR event"))
        .collect();
    assert!(!events.is_empty(), "the saved stream must contain events");
    events.sort_by(|left, right| left.observed_ms.total_cmp(&right.observed_ms));
    let mut trace = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .unwrap(),
    );
    // Each language fixture is a new meeting. Its two tracks share one history.
    // The fixture uses distinct turns on each track, with no acoustic echo.
    let mut meetings: HashMap<(String, String), ReplayMeeting> = HashMap::new();
    let mut changed = 0;
    for mut event in events {
        let meeting = meetings
            .entry((event.engine.clone(), event.lang.clone()))
            .or_default();
        if event.kind == "partial" {
            if let Some(id) = &event.segment_id {
                meeting
                    .previews
                    .insert(event.track.clone(), (id.clone(), event.text.clone()));
            }
        } else if event.kind == "final" {
            let prior = meeting.previews.remove(&event.track);
            let preview = prior
                .as_ref()
                .filter(|(id, _)| event.segment_id.as_ref() == Some(id))
                .map(|(_, text)| text.as_str());
            if !event.text.trim().is_empty() {
                // Older Ultra traces did not save confidence. That engine reports
                // 0.90 on ordinary finals and 0.85 on the last flush, both accepted.
                let confidence = event.confidence.unwrap_or_else(|| {
                    assert_eq!(
                        event.engine, "parakeet-ultra-int8",
                        "re-record this engine with confidence"
                    );
                    0.85
                });
                let restored = meeting.context.restore_with_preview(&event.text, preview);
                meeting
                    .context
                    .observe(if confidence >= 0.70 && restored.is_none() {
                        &event.text
                    } else {
                        ""
                    });
                if let Some(restored) = restored {
                    changed += 1;
                    event.text = restored;
                }
            }
        }
        serde_json::to_writer(&mut trace, &event).unwrap();
        writeln!(trace).unwrap();
    }
    trace.flush().unwrap();
    println!("Finales con grafía restaurada: {changed}");
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

async fn run_pair(
    engine: Engine,
    model: &Path,
    directory: &Path,
    language: &'static str,
    speed: f64,
    context: &WhisperComparisonContext,
) -> Vec<Event> {
    let mic_samples = read_wav(&directory.join(format!("{language}-mic.wav")));
    let remote_samples = read_wav(&directory.join(format!("{language}-remote.wav")));
    assert!(!mic_samples.is_empty());
    assert_eq!(mic_samples.len(), remote_samples.len());
    let mut mic = engine.provider(model, language, context);
    let mut remote = engine.provider(model, language, context);
    let engine_name = engine.name(context);
    let (mic_tx, mic_rx) = mpsc::channel(64);
    let (remote_tx, remote_rx) = mpsc::channel(64);
    let start_calls = Instant::now();
    mic.start_stream(mic_tx)
        .await
        .expect("launch microphone worker");
    remote
        .start_stream(remote_tx)
        .await
        .expect("launch remote worker");
    let playback_start = Instant::now();
    let mic_events = tokio::spawn(observe(mic_rx, engine_name, language, "mic", playback_start, speed));
    let remote_events = tokio::spawn(observe(
        remote_rx,
        engine_name,
        language,
        "remote",
        playback_start,
        speed,
    ));
    let mut sent = 0;
    let mut pacing_ms = Vec::new();
    for (mic_chunk, remote_chunk) in mic_samples
        .chunks(PACKET_SAMPLES)
        .zip(remote_samples.chunks(PACKET_SAMPLES))
    {
        sent += mic_chunk.len();
        let chunk_end_ms = sent as u64 * 1000 / u64::from(SAMPLE_RATE);
        let planned = playback_start + Duration::from_millis(chunk_end_ms).div_f64(speed);
        sleep_until(planned).await;
        pacing_ms.push(milliseconds(
            Instant::now().saturating_duration_since(planned),
        ));
        let timestamp_ms = TIMESTAMP_ORIGIN + chunk_end_ms;
        mic.feed_audio(AudioChunk {
            pcm_data: mic_chunk.to_vec(),
            source: AudioSource::Mic,
            timestamp_ms,
            is_speech: false,
            reopened: false,
        })
        .await
        .expect("feed microphone PCM");
        remote
            .feed_audio(AudioChunk {
                pcm_data: remote_chunk.to_vec(),
                source: AudioSource::System,
                timestamp_ms,
                is_speech: false,
                reopened: false,
            })
            .await
            .expect("feed remote PCM");
    }
    mic.stop_stream().await.expect("finalize microphone stream");
    remote.stop_stream().await.expect("finalize remote stream");
    let (mut mic_events, remote_events) = tokio::try_join!(mic_events, remote_events).unwrap();
    mic_events.extend(remote_events);
    mic_events.sort_by(|a, b| a.observed_ms.total_cmp(&b.observed_ms));
    pacing_ms.sort_by(f64::total_cmp);
    let p95 = pacing_ms[(pacing_ms.len() * 95).div_ceil(100) - 1];
    println!(
        "{engine_name} {language} speed={speed} audio_ms={} start_calls_ms={:.2} pacing_p95_ms={p95:.2} pacing_max_ms={:.2} events={}",
        sent as u64 * 1000 / u64::from(SAMPLE_RATE),
        milliseconds(playback_start - start_calls),
        pacing_ms.last().unwrap(),
        mic_events.len()
    );
    mic_events
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires generated two-track WAV pairs and a locally installed model"]
async fn compare_local_transcribers_in_real_time() {
    let engine = match env::var("WB_COMPARE_ENGINE").as_deref() {
        Ok("whisper-small") => Engine::WhisperSmall,
        Ok("whisper-turbo") => Engine::WhisperTurbo,
        Ok("whisper-large-v3") => Engine::WhisperLarge,
        Ok("parakeet-v3") => Engine::Parakeet,
        Ok("parakeet-ultra-int8") => Engine::ParakeetUltra,
        _ => panic!("set WB_COMPARE_ENGINE to whisper-small, whisper-turbo, whisper-large-v3, parakeet-v3, or parakeet-ultra-int8"),
    };
    let model = PathBuf::from(env::var_os("WB_COMPARE_MODEL").expect("set WB_COMPARE_MODEL"));
    let directory =
        PathBuf::from(env::var_os("WB_COMPARE_FIXTURES").expect("set WB_COMPARE_FIXTURES"));
    let previews = match env::var("WB_COMPARE_WHISPER_CONTEXT_PREVIEWS").as_deref() {
        Ok("0") | Err(_) => false,
        Ok("1") => true,
        Ok(_) => panic!("WB_COMPARE_WHISPER_CONTEXT_PREVIEWS must be 0 or 1"),
    };
    let selection = env::var("WB_COMPARE_LANGUAGES").unwrap_or_else(|_| "es,en".into());
    let generic_prompt = comparison_prompt("WB_COMPARE_WHISPER_CONTEXT");
    let cases: Vec<_> = selection
        .split(',')
        .map(|language| {
            let (language, variable) = match language {
                "es" => ("es", "WB_COMPARE_WHISPER_CONTEXT_ES"),
                "en" => ("en", "WB_COMPARE_WHISPER_CONTEXT_EN"),
                "auto" => ("auto", "WB_COMPARE_WHISPER_CONTEXT_AUTO"),
                _ => panic!("unsupported fixture language: {language}"),
            };
            let prompt = comparison_prompt(variable).or_else(|| generic_prompt.clone());
            (language, WhisperComparisonContext { prompt, previews })
        })
        .collect();
    let has_prompt = cases[0].1.prompt.is_some();
    assert!(
        cases.iter().all(|(_, context)| context.prompt.is_some() == has_prompt),
        "configure contextual vocabulary for all selected languages or none"
    );
    assert!(
        !has_prompt || matches!(engine, Engine::WhisperTurbo),
        "context A/B requires Whisper Turbo"
    );
    crate::ort_runtime::ensure_loaded().expect("load bundled ONNX Runtime");
    let output = File::create(directory.join(format!("{}.jsonl", engine.name(&cases[0].1)))).unwrap();
    let mut trace = BufWriter::new(output);
    let speed: f64 = env::var("WB_COMPARE_SPEED")
        .unwrap_or_else(|_| "1".into()).parse().expect("numeric benchmark speed");
    assert!((1.0..=8.0).contains(&speed), "benchmark speed must be between 1 and 8");
    for (language, context) in cases {
        let events = run_pair(engine, &model, &directory, language, speed, &context).await;
        for event in events {
            serde_json::to_writer(&mut trace, &event).unwrap();
            writeln!(trace).unwrap();
        }
        trace.flush().unwrap();
    }
}
