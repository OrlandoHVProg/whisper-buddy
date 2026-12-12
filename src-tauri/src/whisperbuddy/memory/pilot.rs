//! Run production local ASR against generated audio fixtures.

mod streaming_compare;

use super::*;
use crate::audio::{AudioChunk, AudioSource};
use crate::stt::ort_streaming::OrtStreamingSTT;
use crate::stt::provider::{DualPassConfig, STTProvider, TranscriptResult};
use crate::stt::whisper_cpp::WhisperCppSTT;
use serde::Deserialize;
use std::fs;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const SAMPLE_RATE: u32 = 16_000;
const TIMESTAMP_ORIGIN: u64 = 1_800_000_000_000;

#[derive(Deserialize)]
struct Fixture {
    duration_seconds: u32,
    turns: Vec<Turn>,
}

#[derive(Deserialize)]
struct Turn {
    id: String,
    at: u32,
    end: f64,
    channel: String,
    language: String,
    text: String,
    tag: String,
}

struct Recognition {
    segment: SegmentInput,
    expected_id: String,
    tag: String,
    expected_text: String,
    first_ms: Option<u128>,
    final_ms: u128,
}

fn read_samples(path: &Path, turns: &[&Turn]) -> Vec<Vec<i16>> {
    let mut wav = hound::WavReader::open(path).expect("read fixture WAV");
    assert_eq!(wav.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(wav.spec().channels, 1);
    assert_eq!(wav.duration(), SAMPLE_RATE * 3000);
    turns
        .iter()
        .map(|turn| {
            let begin = turn.at * SAMPLE_RATE;
            let end = ((turn.end + 0.85) * SAMPLE_RATE as f64).ceil() as u32;
            wav.seek(begin).unwrap();
            wav.samples::<i16>()
                .take((end - begin) as usize)
                .map(|sample| sample.unwrap())
                .collect()
        })
        .collect()
}

fn detected_language(result: &TranscriptResult) -> Option<String> {
    result.language.clone().or_else(|| {
        whatlang::detect(&result.text)
            .filter(|info| info.confidence() >= 0.55)
            .and_then(|info| match info.lang() {
                whatlang::Lang::Eng => Some("en".into()),
                whatlang::Lang::Spa => Some("es".into()),
                _ => None,
            })
    })
}

async fn recognize_track(
    model: &Path,
    path: &Path,
    fixture: &Fixture,
    channel: Channel,
) -> Vec<Recognition> {
    let (label, source) = match channel {
        Channel::Mic => ("mic", AudioSource::Mic),
        Channel::System => ("remote", AudioSource::System),
    };
    let turns: Vec<&Turn> = fixture
        .turns
        .iter()
        .filter(|turn| turn.channel == label)
        .collect();
    let waveforms = read_samples(path, &turns);
    let (tx, mut rx) = mpsc::channel(256);
    let mut engine = OrtStreamingSTT::new(model.to_path_buf());
    engine.set_language("auto");
    engine.start_stream(tx).await.expect("start Parakeet v3");
    let mut output = Vec::new();
    for (turn, waveform) in turns.iter().zip(waveforms) {
        let started = Instant::now();
        let mut samples_fed = 0u64;
        for samples in waveform.chunks(1600) {
            samples_fed += samples.len() as u64;
            engine
                .feed_audio(AudioChunk {
                    pcm_data: samples.to_vec(),
                    source: source.clone(),
                    timestamp_ms: TIMESTAMP_ORIGIN + u64::from(turn.at) * 1000 + samples_fed / 16,
                    is_speech: samples.iter().any(|sample| sample.unsigned_abs() > 64),
                    reopened: false,
                })
                .await
                .expect("send speech and its end pause to Parakeet v3");
        }
        let mut first_ms = None;
        loop {
            let received = tokio::time::timeout(Duration::from_secs(15), rx.recv()).await;
            let Ok(Some(result)) = received else {
                eprintln!(
                    "pilot empty or timed-out turn {} {label}: {:?}",
                    turn.id, turn.text
                );
                break;
            };
            let elapsed = started.elapsed().as_millis();
            let start_ms = result.timestamp_ms.saturating_sub(TIMESTAMP_ORIGIN);
            let end_ms = start_ms + result.duration_ms.unwrap_or(0);
            if start_ms + 1000 < u64::from(turn.at) * 1000 {
                eprintln!(
                    "pilot ignored late caption before turn {}: {:?}",
                    turn.id, result.text
                );
                continue;
            }
            if !result.is_final {
                first_ms.get_or_insert(elapsed);
                continue;
            }
            let stable = result.segment_id.as_deref().expect("Parakeet stable ID");
            let language = detected_language(&result);
            let end_is_near = (end_ms as f64 / 1000.0) + 1.2 >= turn.end;
            eprintln!(
                "pilot {} {label} {} {:.2}s => {:?}; expected {} {:?}; partial={}ms final={}ms",
                turn.id,
                turn.tag,
                start_ms as f64 / 1000.0,
                result.text,
                turn.language,
                turn.text,
                first_ms
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "-".into()),
                elapsed
            );
            output.push(Recognition {
                segment: SegmentInput {
                    id: format!("{label}-{stable}"),
                    start_ms: start_ms as i64,
                    end_ms: end_ms as i64,
                    channel,
                    speaker: None,
                    language,
                    text: result.text,
                },
                expected_id: turn.id.clone(),
                tag: turn.tag.clone(),
                expected_text: turn.text.clone(),
                first_ms: first_ms.take(),
                final_ms: elapsed,
            });
            if end_is_near {
                break;
            }
        }
    }
    engine.stop_stream().await.expect("stop Parakeet v3");
    output
}

fn percentile(values: impl Iterator<Item = u128>, p: f64) -> Option<u128> {
    let mut values: Vec<_> = values.collect();
    values.sort_unstable();
    let index = ((values.len() as f64 * p).ceil() as usize).checked_sub(1)?;
    values.get(index).copied()
}

fn normalized_words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn edits(expected: &[String], actual: &[String]) -> usize {
    let mut previous: Vec<_> = (0..=actual.len()).collect();
    for (i, want) in expected.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, got) in actual.iter().enumerate() {
            current.push(
                (current[j] + 1)
                    .min(previous[j + 1] + 1)
                    .min(previous[j] + usize::from(want != got)),
            );
        }
        previous = current;
    }
    previous[actual.len()]
}

async fn exercise_whisper(
    model: &Path,
    language: TranscriptionLanguage,
    source: AudioSource,
    waveform: &[i16],
    speech_samples: usize,
) -> (Vec<(Instant, TranscriptResult)>, Instant, Instant) {
    let mut engine = WhisperCppSTT::new(
        model.to_owned(),
        Arc::new(RwLock::new(DualPassConfig::default())),
    );
    let (tx, mut rx) = mpsc::channel(128);
    engine.set_language(language.as_str());
    engine.start_stream(tx).await.unwrap();
    let started = Instant::now();
    let mut samples_fed = 0;
    let mut speech_end = started;
    let mut captions = Vec::new();
    for samples in waveform.chunks(1600) {
        samples_fed += samples.len();
        engine
            .feed_audio(AudioChunk {
                pcm_data: samples.to_vec(),
                source: source.clone(),
                timestamp_ms: TIMESTAMP_ORIGIN + samples_fed as u64 / 16,
                is_speech: false,
                reopened: false,
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs_f64(
            samples.len() as f64 / f64::from(SAMPLE_RATE),
        ))
        .await;
        if samples_fed >= speech_samples && speech_end == started {
            speech_end = Instant::now();
        }
        while let Ok(result) = rx.try_recv() {
            captions.push((Instant::now(), result));
        }
    }
    engine.stop_stream().await.unwrap();
    while let Ok(result) = rx.try_recv() {
        captions.push((Instant::now(), result));
    }
    (captions, started, speech_end)
}

fn whisper_pilot_assets() -> (PathBuf, PathBuf) {
    let model = PathBuf::from(
        std::env::var_os("WB_PILOT_WHISPER_MODEL").expect("set WB_PILOT_WHISPER_MODEL"),
    );
    let fixtures =
        PathBuf::from(std::env::var_os("WB_PILOT_FIXTURES").expect("set WB_PILOT_FIXTURES"));
    (model, fixtures)
}

#[tokio::test]
#[ignore = "requires Whisper Base and generated dual-track WAV fixtures"]
async fn whisper_base_confirms_complete_turns_in_each_selected_language() {
    let (model, fixtures) = whisper_pilot_assets();
    let fixture: Fixture =
        serde_json::from_reader(fs::File::open(fixtures.join("schedule.json")).unwrap()).unwrap();
    for (tag, source, language, settle) in [
        (
            "confirmed-retention",
            AudioSource::Mic,
            TranscriptionLanguage::English,
            true,
        ),
        (
            "pending-retention",
            AudioSource::System,
            TranscriptionLanguage::Spanish,
            false,
        ),
    ] {
        let turn = fixture.turns.iter().find(|turn| turn.tag == tag).unwrap();
        let path = fixtures.join(format!("{}.wav", turn.channel));
        let mut waveform = read_samples(&path, &[turn]).pop().unwrap();
        let speech_samples =
            ((turn.end - f64::from(turn.at)) * f64::from(SAMPLE_RATE)).ceil() as usize;
        waveform.resize(
            speech_samples + if settle { 3 * SAMPLE_RATE as usize } else { 0 },
            0,
        );
        let (captions, started, speech_end) =
            exercise_whisper(&model, language, source, &waveform, speech_samples).await;
        let (partial_at, partial) = captions.iter().find(|(_, item)| !item.is_final).unwrap();
        let (confirmed_at, result) = captions.iter().find(|(_, item)| item.is_final).unwrap();
        assert_eq!(partial.segment_id, result.segment_id);
        assert_eq!(partial.timestamp_ms, result.timestamp_ms);
        assert_eq!(result.language.as_deref(), Some(language.as_str()));
        let expected = turn.text.replace("thirty", "30").replace("noventa", "90");
        let expected = normalized_words(&expected);
        let actual = normalized_words(&result.text);
        assert!(edits(&expected, &actual) <= 2, "{tag}: {}", result.text);
        println!(
            "{tag} lang={} partial_ms={} final_after_speech_ms={} {:?}",
            language.as_str(),
            (*partial_at - started).as_millis(),
            confirmed_at
                .saturating_duration_since(speech_end)
                .as_millis(),
            result.text,
        );
    }
}

#[tokio::test]
#[ignore = "requires Whisper Base and 16 kHz mono WAVs vad-yes.wav and vad-no.wav in the fixture directory"]
async fn whisper_ignores_noise_and_preserves_short_spanish_answers() {
    let (model, fixtures) = whisper_pilot_assets();
    let spanish = TranscriptionLanguage::Spanish;
    let mut waveform = Vec::new();
    for (seconds, mut seed, hum_amplitude, hiss_amplitude) in
        [(4, 1u32, 350.0, 450.0), (20, 133, 300.0, 400.0)]
    {
        waveform.extend((0..SAMPLE_RATE * seconds).map(|sample| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let hiss = ((seed >> 16) as i32 - 32768) as f32 / 32768.0;
            let hum = (sample as f32 / SAMPLE_RATE as f32 * std::f32::consts::TAU * 60.0).sin();
            (hum * hum_amplitude + hiss * hiss_amplitude) as i16
        }));
        waveform.extend(std::iter::repeat_n(0, (2 * SAMPLE_RATE) as usize));
    }
    let (captions, start, _) =
        exercise_whisper(&model, spanish, AudioSource::Mic, &waveform, waveform.len()).await;
    assert!(captions.is_empty(), "Noise emitted captions: {captions:?}");
    println!(
        "silence-and-noise captions=0 elapsed_ms={}",
        start.elapsed().as_millis()
    );
    for (file, expected) in [("vad-yes.wav", "si"), ("vad-no.wav", "no")] {
        let mut reader = hound::WavReader::open(fixtures.join(file)).unwrap();
        assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
        assert_eq!(reader.spec().channels, 1);
        let mut samples: Vec<i16> = reader.samples().map(|sample| sample.unwrap()).collect();
        let length = samples.len();
        samples.resize(length + 3 * SAMPLE_RATE as usize, 0);
        let (captions, _, speech_end) =
            exercise_whisper(&model, spanish, AudioSource::Mic, &samples, length).await;
        assert_eq!(captions.len(), 1, "{file}: {captions:?}");
        let (confirmed_at, result) = &captions[0];
        assert!(result.is_final);
        assert_eq!(normalized_words(&result.text), [expected]);
        println!(
            "{file} final_after_speech_ms={} {:?}",
            confirmed_at
                .saturating_duration_since(speech_end)
                .as_millis(),
            result.text,
        );
    }
}

#[tokio::test]
#[ignore = "requires local STT models and nine 16 kHz mono WAV fixtures"]
async fn short_spanish_and_macos_sounds_use_production_stt() {
    let (whisper, fixtures) = whisper_pilot_assets();
    let parakeet = PathBuf::from(std::env::var_os("WB_PILOT_MODEL").expect("set WB_PILOT_MODEL"));
    crate::ort_runtime::ensure_loaded().expect("ONNX Runtime");
    let make_whisper = |path| {
        Box::new(WhisperCppSTT::new(
            path,
            Arc::new(RwLock::new(DualPassConfig::default())),
        )) as Box<dyn STTProvider>
    };
    let mut engines = vec![
        ("Whisper Base", "es", make_whisper(whisper)),
        (
            "Parakeet v3",
            "auto",
            Box::new(OrtStreamingSTT::new(parakeet)),
        ),
    ];
    if let Some(small) = std::env::var_os("WB_SHORT_WHISPER_SMALL") {
        engines.push(("Whisper Small", "es", make_whisper(PathBuf::from(small))));
    }
    let fixtures: Vec<_> = [
        ("hola-jorge", "hola hola"),
        ("hola-monica", "hola hola"),
        ("como-jorge", "como estan"),
        ("como-monica", "como estan"),
        ("si", "si"),
        ("no", "no"),
        (
            "full-spanish",
            "El informe de auditoría contiene veintisiete incidencias y revisaremos los resultados el próximo lunes.",
        ),
        ("screen-capture", ""),
        ("notification", ""),
    ]
    .into_iter()
    .map(|(name, expected)| {
        let path = fixtures.join(format!("{name}.wav"));
        let wav = hound::WavReader::open(&path).expect("short Spanish fixture WAV");
        assert_eq!(wav.spec().sample_rate, SAMPLE_RATE, "{name}");
        assert_eq!(wav.spec().channels, 1, "{name}");
        let pcm = wav
            .into_samples::<i16>()
            .map(|sample| sample.unwrap())
            .collect::<Vec<_>>();
        assert!(!pcm.is_empty(), "{name}");
        (name, expected, pcm)
    })
    .collect();

    let mut failures = Vec::new();
    for (name, language, mut engine) in engines {
        let (tx, mut rx) = mpsc::channel(64);
        engine.set_language(language);
        engine.start_stream(tx).await.expect("start production STT");
        let preroll = [0; 4800]; // Keep frame rounding away from clip boundaries.
        let pause = [0; SAMPLE_RATE as usize * 2];
        let mut sample_offset = 0u64;
        let mut captions = Vec::new();
        let mut windows = Vec::new();
        for (clip, _, pcm) in &fixtures {
            let start_ms = TIMESTAMP_ORIGIN + sample_offset / 16;
            let source = if clip.ends_with("-monica") || *clip == "screen-capture" {
                AudioSource::System
            } else {
                AudioSource::Mic
            };
            let first_clip_chunk = preroll.len().div_ceil(1600);
            let end_of_clip = first_clip_chunk + pcm.len().div_ceil(1600);
            let frames = preroll
                .chunks(1600)
                .chain(pcm.chunks(1600))
                .chain(pause.chunks(1600));
            let mut finished_at = None;
            let mut started_at = None;
            for (chunk_index, samples) in frames.enumerate() {
                if chunk_index == first_clip_chunk {
                    started_at = Some(Instant::now());
                }
                if chunk_index == end_of_clip {
                    finished_at = Some(Instant::now());
                }
                sample_offset += samples.len() as u64;
                engine
                    .feed_audio(AudioChunk {
                        pcm_data: samples.to_vec(),
                        source: source.clone(),
                        timestamp_ms: TIMESTAMP_ORIGIN + sample_offset / 16,
                        is_speech: false,
                        reopened: false,
                    })
                    .await
                    .expect("stream 100 ms PCM packets");
                tokio::time::sleep(Duration::from_secs_f64(
                    f64::from(samples.len() as u32) / f64::from(SAMPLE_RATE),
                ))
                .await;
                while let Ok(result) = rx.try_recv() {
                    captions.push((Instant::now(), result));
                }
            }
            let end_ms = TIMESTAMP_ORIGIN + sample_offset / 16;
            windows.push((
                start_ms..end_ms,
                started_at.expect("start of stimulus"),
                finished_at.expect("end of stimulus"),
            ));
        }
        engine.stop_stream().await.expect("stop production STT");
        while let Ok(result) = rx.try_recv() {
            captions.push((Instant::now(), result));
        }

        assert!(
            captions
                .iter()
                .any(|(_, item)| item.is_final && !item.text.is_empty()),
            "{name}: no final speech"
        );
        for ((clip, expected, _), (window, started_at, finished_at)) in fixtures.iter().zip(windows)
        {
            let events = captions
                .iter()
                .filter(|(_, result)| {
                    !result.text.trim().is_empty() && window.contains(&result.timestamp_ms)
                })
                .collect::<Vec<_>>();
            let finals = events
                .iter()
                .filter(|(_, result)| result.is_final)
                .collect::<Vec<_>>();
            let text = finals
                .iter()
                .map(|(_, result)| result.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let distance = edits(&normalized_words(expected), &normalized_words(&text));
            let first_preview = events.iter().find(|(_, result)| !result.is_final);
            let first_preview_ms =
                first_preview.map(|(at, _)| at.saturating_duration_since(started_at).as_millis());
            let final_after_clip_ms = finals
                .last()
                .map(|(at, _)| at.saturating_duration_since(finished_at).as_millis());
            println!(
                "{name} {clip}: expected={expected:?} actual={text:?} edits={distance} captions={} finals={} preview_ms={first_preview_ms:?} final_after_clip_ms={final_after_clip_ms:?}",
                events.len(),
                finals.len()
            );
            if expected.is_empty() && !events.is_empty() {
                failures.push(format!("{name} emitted captions on {clip}: {events:?}"));
            }
            if *clip == "full-spanish"
                && !first_preview.is_some_and(|(_, preview)| {
                    preview.segment_id.is_some()
                        && finals.iter().any(|(at, result)| {
                            *at >= started_at && result.segment_id == preview.segment_id
                        })
                })
            {
                failures.push(format!(
                    "{name} full turn: preview or matching final is missing"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
#[ignore = "requires local Parakeet v3 and generated 50-minute WAV fixtures"]
fn synthetic_dual_track_real_parakeet_fifty_minutes() {
    let model = PathBuf::from(std::env::var_os("WB_PILOT_MODEL").expect("set WB_PILOT_MODEL"));
    let fixtures =
        PathBuf::from(std::env::var_os("WB_PILOT_FIXTURES").expect("set WB_PILOT_FIXTURES"));
    let outputs = PathBuf::from(
        std::env::var_os("WB_PILOT_OUTPUT").expect("set WB_PILOT_OUTPUT to a new directory"),
    );
    fs::create_dir(&outputs).expect("new output directory");
    let fixture: Fixture =
        serde_json::from_reader(fs::File::open(fixtures.join("schedule.json")).unwrap()).unwrap();
    assert_eq!(fixture.duration_seconds, 3000);
    assert_eq!(fixture.turns.len(), 34);
    crate::ort_runtime::ensure_loaded().expect("load staged ONNX Runtime");
    let started = Instant::now();
    let captions = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mic_path = fixtures.join("mic.wav");
            let system_path = fixtures.join("remote.wav");
            let (mic, system) = tokio::join!(
                recognize_track(&model, &mic_path, &fixture, Channel::Mic),
                recognize_track(&model, &system_path, &fixture, Channel::System),
            );
            let mut combined = mic;
            combined.extend(system);
            combined.sort_by_key(|caption| caption.segment.start_ms);
            combined
        });
    let stt_elapsed = started.elapsed();
    let mut connection = open(&outputs.join("meetings.sqlite3")).unwrap();
    let meeting = create_meeting(
        &connection,
        "Piloto ficticio Project Aster".into(),
        Profile::Meeting,
        None,
        None,
        TranscriptionLanguage::Auto,
    )
    .unwrap();
    // The fixture declares explicit events. Silence in either track is not a gap.
    let device_gap = Gap {
        id: "pilot-remote-device-change".into(),
        start_ms: 1_828_000,
        end_ms: Some(1_855_000),
        channel: Channel::System,
        reason: "Cambio controlado de dispositivo durante la reproducción".into(),
    };
    record_gap(&connection, &meeting.id, device_gap).unwrap();
    for caption in &captions {
        save_segments(&mut connection, &meeting.id, vec![caption.segment.clone()]).unwrap();
    }
    save_segments(
        &mut connection,
        &meeting.id,
        captions
            .iter()
            .map(|caption| caption.segment.clone())
            .collect(),
    )
    .unwrap();
    drop(connection);
    let mut connection = open(&outputs.join("meetings.sqlite3")).unwrap();
    let record = load_meeting(&mut connection, &meeting.id).unwrap();
    let evidence_start = Instant::now();
    let evidence = retrieve(
        &mut connection,
        &meeting.id,
        "What did we agree on about data retention? Is the later suggestion approved?",
        true,
    )
    .unwrap();
    let evidence_time = evidence_start.elapsed();
    // Recognition alone must not create work. Exercise the same explicit
    // selection as the review form, using the recognized speech verbatim.
    let preliminary = render(&record);
    assert!(!preliminary.tickets.contains("**AC"));
    assert!(!preliminary.brief.contains("- [ ]"));
    let decision = captions
        .iter()
        .find(|caption| caption.tag == "confirmed-retention")
        .expect("speech at minute 3");
    let row = record
        .segments
        .iter()
        .find(|row| row.capture.id == decision.segment.id)
        .unwrap();
    assert_eq!(row.status, Status::Agreed);
    let reviewed = Review {
        text: row.capture.text.clone(),
        speaker: row.capture.speaker.clone(),
        status: row.status,
        summary: row.claims.iter().find(|claim| claim.status == row.status)
            .map(|claim| claim.text.clone()),
        topic: Some("Customer data retention".into()),
        owner: None,
        due: None,
        supersedes_id: None,
        undo_supersession: false,
        confirm: true,
        include_in_tickets: true,
    };
    review_segment(&mut connection, &meeting.id, &row.capture.id, reviewed).unwrap();
    drop(connection);
    let mut connection = open(&outputs.join("meetings.sqlite3")).unwrap();
    let record = load_meeting(&mut connection, &meeting.id).unwrap();
    assert_eq!(record.segments.iter().filter(|row| row.selected()).count(), 1);
    let export_start = Instant::now();
    let exports = render(&record);
    let ticket = fold(&exports.tickets);
    assert!(ticket.contains("thirty") || ticket.contains("30 days"));
    assert!(!ticket.contains("noventa") && !ticket.contains("90 dias"));
    let exported = save_snapshot(&outputs, &meeting.id, &exports).unwrap();
    let export_time = export_start.elapsed();
    let expected_turns = captions
        .iter()
        .map(|caption| caption.expected_id.as_str())
        .collect::<HashSet<_>>()
        .len();
    let (mut error_words, mut all_words, mut detected_languages, mut correct_languages) =
        (0, 0, 0, 0);
    for turn in &fixture.turns {
        let mut actual = Vec::new();
        let expected = normalized_words(&turn.text);
        for caption in captions
            .iter()
            .filter(|caption| caption.expected_id == turn.id)
        {
            assert_eq!(caption.expected_text, turn.text);
            actual.extend(normalized_words(&caption.segment.text));
            if let Some(language) = &caption.segment.language {
                detected_languages += 1;
                correct_languages += usize::from(language == &turn.language);
            }
        }
        error_words += edits(&expected, &actual);
        all_words += expected.len();
    }
    let caption_for = |tag| captions.iter().find(|caption| caption.tag == tag);
    let agreement = caption_for("confirmed-retention");
    let proposal = caption_for("pending-retention");
    let detected = serde_json::json!({
        "meetingId": meeting.id,
        "fixtureDurationSeconds": fixture.duration_seconds,
        "turnsExpected": fixture.turns.len(), "turnsRecognized": expected_turns,
        "finalCaptions": captions.len(), "partialsSeen": captions.iter().filter(|caption| caption.first_ms.is_some()).count(),
        "wordErrors": error_words, "wordsExpected": all_words,
        "captionsWithLanguageLabel": detected_languages, "captionsWithCorrectLanguageLabel": correct_languages,
        "sttAcceleratedRuntimeMs": stt_elapsed.as_millis(),
        "firstPartialAfterEnqueueP50Ms": percentile(captions.iter().filter_map(|caption| caption.first_ms), 0.5),
        "firstPartialAfterEnqueueP90Ms": percentile(captions.iter().filter_map(|caption| caption.first_ms), 0.9),
        "finalAfterEnqueueP50Ms": percentile(captions.iter().map(|caption| caption.final_ms), 0.5),
        "finalAfterEnqueueP90Ms": percentile(captions.iter().map(|caption| caption.final_ms), 0.9),
        "evidenceRetrievalMs": evidence_time.as_secs_f64() * 1000.0,
        "exportMs": export_time.as_secs_f64() * 1000.0,
        "approvedRetention": agreement.map(|caption| &caption.segment),
        "pendingRetention": proposal.map(|caption| &caption.segment),
        "recognitions": captions.iter().map(|caption| serde_json::json!({
            "expectedTurnId":caption.expected_id,"tag":caption.tag,"expectedText":caption.expected_text,"segment":caption.segment,
        })).collect::<Vec<_>>(),
        "evidence": evidence,
        "exported": exported,
    });
    fs::write(
        outputs.join("pilot.json"),
        serde_json::to_vec_pretty(&detected).unwrap(),
    )
    .unwrap();
    println!("pilot: {expected_turns}/{} turns, {} finals, {error_words}/{all_words} word errors, local model {:?}, retrieval {:?}, export {:?}; evidence {}",
        fixture.turns.len(), captions.len(), stt_elapsed, evidence_time, export_time, outputs.join("pilot.json").display());
    assert_eq!(expected_turns, fixture.turns.len());
    assert_eq!(record.segments.len(), captions.len());
    assert_eq!(record.gaps.len(), 1);
    assert!(captions.iter().any(|caption| caption.first_ms.is_some()));
    assert!(
        captions
            .iter()
            .filter(|caption| caption.tag == "provider-outage-speech")
            .count()
            >= 2
    );
    let agreement = agreement.expect("speech at minute 3");
    let proposal = proposal.expect("later proposal");
    assert!((180_000..181_000).contains(&agreement.segment.start_ms));
    let agreement_text = fold(&agreement.segment.text);
    let proposal_text = fold(&proposal.segment.text);
    assert!(
        agreement_text.contains("thirty") || agreement_text.contains("30"),
        "{agreement_text}"
    );
    assert!(
        proposal_text.contains("noventa") || proposal_text.contains("90"),
        "{proposal_text}"
    );
    assert!(evidence
        .iter()
        .any(|source| source.id == agreement.segment.id && source.status == Some(Status::Agreed)));
    assert!(evidence
        .iter()
        .any(|source| source.id == proposal.segment.id && source.status == Some(Status::Proposed)));
    let late_question = caption_for("q10-retention").expect("late question");
    assert!(record
        .segments
        .iter()
        .any(|segment| segment.capture.id == late_question.segment.id
            && segment.status == Status::Question));
    assert!(!evidence
        .iter()
        .any(|source| source.id == late_question.segment.id));
    for export in [&exports.minutes, &exports.tickets, &exports.brief] {
        assert!(export.contains(&format!(
            "transcripcion.md#segment-{}",
            agreement.segment.id
        )));
    }
    assert!(!exports
        .tickets
        .contains(&format!("transcripcion.md#segment-{}", proposal.segment.id)));
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedPilot {
    recognitions: Vec<SavedRecognition>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedRecognition {
    expected_turn_id: String,
    segment: SegmentInput,
}

fn expected_answer(
    tag: &str,
    text: &str,
    cited: &[&Source],
    recognized: &[SavedRecognition],
) -> bool {
    let text = fold(text);
    let has = |values: &[&str]| values.iter().any(|value| text.contains(value));
    let cited_turn = |turn_id| {
        cited.iter().any(|source| {
            recognized
                .iter()
                .any(|line| line.expected_turn_id == turn_id && line.segment.id == source.id)
        })
    };
    match tag {
        "q1" => has(&["abc74", "abc 74", "abc-74"]) && cited_turn("turn-06"),
        "q2" => has(&["camila", "camilla"]) && cited_turn("turn-08"),
        "q3" => has(&["58", "fifty-eight", "fifty eight"]) && cited_turn("turn-10"),
        "q4" => {
            has(&["no", "necesit", "requiere"])
                && has(&["seguridad", "security"])
                && cited_turn("turn-13")
        }
        "q5-continuation" => has(&["csv"]) && cited_turn("turn-03"),
        "q6" => has(&["no", "mustn't", "cannot", "can't"]) && cited_turn("turn-06"),
        "q7" => has(&["27", "veintisiete"]) && cited_turn("turn-21"),
        "q8" => has(&["six", "6 attempts", "6 retries"]) && cited_turn("turn-22"),
        "q9" => {
            has(&["2026-12-04", "4 de diciembre", "diciembre 4", "december 4"])
                && has(&["2026"])
                && cited_turn("turn-08")
        }
        "q10-retention" => {
            has(&["30 days", "thirty days", "30 dias"])
                && has(&["90", "ninety"])
                && has(&[
                    "pending",
                    "not approved",
                    "not been approved",
                    "unapproved",
                    "proposal",
                    "suggestion",
                    "pendiente",
                ])
                && cited_turn("turn-04")
                && cited_turn("turn-19")
        }
        _ => false,
    }
}

#[test]
#[ignore = "requires real Ollama on loopback and previous accelerated ASR output"]
fn real_ollama_answers_from_fifty_minute_pilot() {
    use super::super::providers::{
        citation_indices, ollama_lookup_prompt, ollama_request, render_factual_lookup, OLLAMA_ENDPOINT,
    };
    let fixtures =
        PathBuf::from(std::env::var_os("WB_PILOT_FIXTURES").expect("set WB_PILOT_FIXTURES"));
    let pilot = PathBuf::from(
        std::env::var_os("WB_PILOT_OUTPUT")
            .expect("set WB_PILOT_OUTPUT to the accelerated ASR output directory"),
    );
    let model = std::env::var("WB_PILOT_OLLAMA_MODEL").unwrap_or_else(|_| "qwen3:0.6b".to_owned());
    let fixture: Fixture =
        serde_json::from_reader(fs::File::open(fixtures.join("schedule.json")).unwrap()).unwrap();
    let SavedPilot { recognitions } =
        serde_json::from_reader(fs::File::open(pilot.join("pilot.json")).unwrap()).unwrap();
    let mut connection = Connection::open_in_memory().unwrap();
    init(&mut connection).unwrap();
    let meeting = create_meeting(
        &connection,
        "Piloto ficticio Project Aster".into(),
        Profile::Meeting,
        None,
        None,
        TranscriptionLanguage::Auto,
    )
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(45))
        .build()
        .unwrap();
    let mut result = Vec::new();
    for turn in fixture
        .turns
        .iter()
        .filter(|turn| turn.tag.starts_with('q') && turn.tag != "q5-start")
    {
        let question = recognitions
            .iter()
            .filter(|line| line.expected_turn_id == turn.id)
            .map(|line| line.segment.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let prior = recognitions
            .iter()
            .filter(|line| line.segment.start_ms <= i64::from(turn.at) * 1000 + 999)
            .map(|line| line.segment.clone())
            .collect();
        save_segments(&mut connection, &meeting.id, prior).unwrap();
        let started = Instant::now();
        let sources = retrieve(&mut connection, &meeting.id, &question, true).unwrap();
        let prompt = ollama_lookup_prompt(&question, &sources, false).unwrap_or_else(|| {
            panic!("factual lookup route not selected for {}: {question}", turn.tag)
        });
        let (raw, first_ms, usage, done_reason) = runtime.block_on(async {
            use futures::StreamExt;
            let response = client.post(OLLAMA_ENDPOINT).json(&ollama_request(&model, &prompt, 1024)).send().await.unwrap().error_for_status().unwrap();
            let mut chunks = response.bytes_stream();
            let mut pending = Vec::new();
            let mut answer = String::new();
            let mut first_ms = None;
            let mut usage = serde_json::Value::Null;
            let mut done_reason = None;
            while let Some(chunk) = chunks.next().await {
                pending.extend_from_slice(&chunk.unwrap());
                let mut read = 0;
                while let Some(end) = pending[read..].iter().position(|&value| value == b'\n') {
                    let line = &pending[read..read + end];
                    read += end + 1;
                    if line.is_empty() { continue; }
                    let value: serde_json::Value = serde_json::from_slice(line).unwrap();
                    if let Some(text) = value.pointer("/message/content").and_then(serde_json::Value::as_str).filter(|text| !text.is_empty()) {
                        first_ms.get_or_insert(started.elapsed().as_millis());
                        answer.push_str(text);
                    }
                    if value["done"] == true {
                        usage = serde_json::json!({"promptTokens": value["prompt_eval_count"], "outputTokens": value["eval_count"]});
                        done_reason = value["done_reason"].as_str().map(str::to_owned);
                    }
                }
                pending.drain(..read);
            }
            (answer, first_ms, usage, done_reason)
        });
        let answer = render_factual_lookup(&prompt, &raw, &sources, false);
        let elapsed = started.elapsed().as_millis();
        let cited: Vec<&Source> = citation_indices(&answer, sources.len())
            .into_iter()
            .map(|index| &sources[index - 1])
            .collect();
        let useful = done_reason.as_deref() != Some("length")
            && expected_answer(&turn.tag, &answer, &cited, &recognitions);
        eprintln!(
            "Ollama {}: useful={useful}, {elapsed}ms, citations={:?}: {answer}",
            turn.tag,
            cited
                .iter()
                .map(|source| source.start_ms)
                .collect::<Vec<_>>()
        );
        result.push(serde_json::json!({
            "case": turn.tag, "question": question, "answer": answer, "firstTokenMs": first_ms,
            "selectedSources": raw,
            "elapsedMs": elapsed, "passesContentAndCitationCheck": useful,
            "passesFiveSecondTarget": useful && elapsed <= 5000,
            "citations": cited, "retrievedSources": sources, "usage": usage, "doneReason": done_reason,
        }));
    }
    assert_eq!(result.len(), 10);
    let within = result
        .iter()
        .filter(|row| row["passesFiveSecondTarget"] == true)
        .count();
    let useful = result
        .iter()
        .filter(|row| row["passesContentAndCitationCheck"] == true)
        .count();
    let log = pilot.join(format!(
        "ollama-{}-{}.json",
        model.replace(':', "-"),
        Uuid::new_v4()
    ));
    fs::write(&log, serde_json::to_vec_pretty(&serde_json::json!({"model": model, "useful": useful, "usefulWithinFiveSeconds": within, "results": result})).unwrap()).unwrap();
    println!("Ollama real on loopback: {useful}/10 useful, {within}/10 useful within 5 seconds; evidence {}", log.display());
    assert!(
        result.iter().all(|row| row["firstTokenMs"].is_number()),
        "No tokens from Ollama"
    );
    assert_eq!(useful, 10, "All answers must contain evidence for the requested facts");
}
