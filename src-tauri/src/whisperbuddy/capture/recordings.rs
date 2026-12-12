//! Meeting-local playback. The UI can request one saved turn, never a path,
//! an arbitrary time range, or an entire recording. No temporary clips on disk.

use super::{memory, tr, AppHandle, Capture, Channel, Gap, Manager, SegmentInput, Uuid};
use crate::audio::recorder::Span;
use base64::Engine;
use hound::{SampleFormat, WavReader, WavWriter};
use serde::Serialize;
use std::fs;
use std::io::{Cursor, ErrorKind};
use std::path::{Path, PathBuf};

const CONTEXT_MS: i64 = 1_000;
const MAX_TURN_MS: i64 = 20_000;

#[derive(Default, Serialize)]
pub struct RecordingInfo {
    files: usize,
    bytes: u64,
}

fn io_error(error: impl std::fmt::Display) -> String {
    format!(
        "{} · {error}",
        tr(
            "No se pudo acceder al audio local",
            "Could not access local audio"
        )
    )
}

fn checked_directory(root: &Path, id: &str) -> Result<PathBuf, String> {
    Uuid::parse_str(id).map_err(|_| {
        tr(
            "Identificador de reunión no válido",
            "Invalid meeting identifier",
        )
    })?;
    let recordings = root.join("recordings");
    let directory = recordings.join(id);
    for folder in [&recordings, &directory] {
        match fs::symlink_metadata(folder) {
            Ok(meta) if meta.is_dir() => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(io_error(err)),
            _ => return Err(tr("Carpeta de audio no válida", "Invalid recording folder").into()),
        }
    }
    Ok(directory)
}

pub(super) fn directory(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    checked_directory(&app.path().app_data_dir().map_err(io_error)?, id)
}

struct Part {
    path: PathBuf,
    channel: Channel,
    start_ms: i64,
    bytes: u64,
}

fn parts(folder: &Path) -> Result<Vec<Part>, String> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(io_error(err)),
    };
    let mut result = Vec::new();
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        if !entry.file_type().map_err(io_error)?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(stem) = name.to_str().and_then(|name| name.strip_suffix(".wav")) else {
            continue;
        };
        let Some((number, rest)) = stem.split_once('-') else {
            continue;
        };
        let Some((uuid, channel)) = rest.rsplit_once('-') else {
            continue;
        };
        let Ok(start_ms) = number.parse::<i64>() else {
            continue;
        };
        if start_ms < 0 || Uuid::parse_str(uuid).is_err() {
            continue;
        }
        let channel = match channel {
            "mic" => Channel::Mic,
            "system" => Channel::System,
            _ => continue,
        };
        result.push(Part {
            path: entry.path(),
            channel,
            start_ms,
            bytes: entry.metadata().map_err(io_error)?.len(),
        });
    }
    result.sort_unstable_by_key(|part| std::cmp::Reverse(part.start_ms));
    Ok(result)
}

// Pre-index recordings used one file per uninterrupted capture, per channel.
// Account for missing inputs without removing time when only STT had failed.
fn legacy_spans(part: &Part, gaps: &[Gap], samples: u32) -> Vec<Span> {
    let mut spans = vec![Span {
        start_ms: part.start_ms,
        first_sample: 0,
    }];
    let mut gaps: Vec<_> = gaps
        .iter()
        .filter(|gap| {
            gap.channel == part.channel && gap.reason != "Transcripción local interrumpida"
        })
        .filter_map(|gap| Some((gap.start_ms, gap.end_ms?)))
        .collect();
    gaps.sort_unstable();
    for (start, end) in gaps {
        let last = spans.last().unwrap();
        if end <= last.start_ms || end <= start {
            continue;
        }
        let first = i64::from(last.first_sample)
            .saturating_add((start - last.start_ms).max(0).saturating_mul(16));
        if first >= i64::from(samples) {
            break;
        }
        if first == i64::from(last.first_sample) {
            spans.pop();
        }
        spans.push(Span {
            start_ms: end,
            first_sample: first as u32,
        });
    }
    spans
}

fn read_spans(part: &Part, gaps: &[Gap], samples: u32) -> Result<Vec<Span>, String> {
    let path = part.path.with_extension("timing.json");
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() && meta.len() <= 4 * 1024 * 1024 => {
            let bytes = fs::read(path).map_err(io_error)?;
            if let Ok(spans) = serde_json::from_slice::<Vec<Span>>(&bytes) {
                if spans.first().is_some_and(|span| span.first_sample == 0)
                    && spans
                        .iter()
                        .all(|span| span.start_ms >= 0 && span.first_sample < samples)
                    && spans
                        .windows(2)
                        .all(|pair| pair[0].first_sample < pair[1].first_sample)
                {
                    return Ok(spans);
                }
            }
        }
        Ok(_) => return Err(tr("Índice de audio no válido", "Invalid audio index").into()),
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(io_error(err)),
    }
    Ok(legacy_spans(part, gaps, samples))
}

fn clip_range(spans: &[Span], samples: u32, turn: &SegmentInput) -> Option<(u32, u32)> {
    let from = turn.start_ms.max(0);
    let to = turn
        .end_ms
        .max(from.saturating_add(1))
        .min(from.saturating_add(MAX_TURN_MS));
    // Stay in a single uninterrupted region. Do not play the other side of a
    // pause, switch or disconnection as padding around the selected sentence.
    spans
        .iter()
        .enumerate()
        .filter_map(|(index, span)| {
            let limit = spans
                .get(index + 1)
                .map_or(samples, |next| next.first_sample);
            let sample_at = |ms: i64| {
                let offset = ms.saturating_sub(span.start_ms).max(0).saturating_mul(16);
                offset
                    .saturating_add(i64::from(span.first_sample))
                    .min(i64::from(limit)) as u32
            };
            let overlap = sample_at(to) - sample_at(from);
            (overlap > 0).then(|| {
                (
                    overlap,
                    sample_at(from - CONTEXT_MS),
                    sample_at(to.saturating_add(CONTEXT_MS)),
                )
            })
        })
        .max_by_key(|(overlap, _, _)| *overlap)
        .map(|(_, start, end)| (start, end))
}

fn audio_for(
    parts: Vec<Part>,
    turn: &SegmentInput,
    gaps: &[Gap],
) -> Result<Option<String>, String> {
    for part in parts
        .into_iter()
        .filter(|part| part.channel == turn.channel && part.bytes > 44)
    {
        let mut reader = WavReader::open(&part.path).map_err(io_error)?;
        let spec = reader.spec();
        if spec.channels != 1
            || spec.sample_rate != 16_000
            || spec.bits_per_sample != 16
            || spec.sample_format != SampleFormat::Int
        {
            continue;
        }
        let spans = read_spans(&part, gaps, reader.duration())?;
        let Some((start, end)) = clip_range(&spans, reader.duration(), turn) else {
            continue;
        };
        reader.seek(start).map_err(io_error)?;
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = WavWriter::new(&mut bytes, spec).map_err(io_error)?;
        for sample in reader.samples::<i16>().take((end - start) as usize) {
            writer
                .write_sample(sample.map_err(io_error)?)
                .map_err(io_error)?;
        }
        writer.finalize().map_err(io_error)?;
        return Ok(Some(
            base64::engine::general_purpose::STANDARD.encode(bytes.into_inner()),
        ));
    }
    Ok(None)
}

fn delete_audio(folder: &Path) -> Result<(), String> {
    for part in parts(folder)? {
        let timing = part.path.with_extension("timing.json");
        match fs::remove_file(&timing) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(io_error(err)),
        }
        fs::remove_file(part.path).map_err(io_error)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn wb_recording_info(
    app: AppHandle,
    meeting_id: String,
) -> Result<RecordingInfo, String> {
    memory::meeting_for(&app, &meeting_id)?;
    let recordings = parts(&directory(&app, &meeting_id)?)?;
    Ok(RecordingInfo {
        files: recordings.len(),
        bytes: recordings.iter().map(|part| part.bytes).sum(),
    })
}

#[tauri::command]
pub async fn wb_segment_audio(
    app: AppHandle,
    meeting_id: String,
    segment_id: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Capture>()
            .with_inactive_meeting(&meeting_id, || {
                let Some((turn, gaps)) = memory::recording_turn(&app, &meeting_id, &segment_id)?
                else {
                    return Ok(None);
                };
                let recordings = parts(&directory(&app, &meeting_id)?)?;
                audio_for(recordings, &turn, &gaps)
            })
    })
    .await
    .map_err(io_error)?
}

#[tauri::command]
pub async fn wb_delete_recordings(app: AppHandle, meeting_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Capture>()
            .with_inactive_meeting(&meeting_id, || {
                memory::meeting_for(&app, &meeting_id)?;
                delete_audio(&directory(&app, &meeting_id)?)
            })
    })
    .await
    .map_err(io_error)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::recorder::start_recording_at;

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn meeting(&self) -> PathBuf {
            let path = checked_directory(&self.0, &Uuid::new_v4().to_string()).unwrap();
            fs::create_dir_all(&path).unwrap();
            path
        }
    }

    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn wav(folder: &Path, channel: &str, part: i64, chunks: &[(i64, i16)]) -> PathBuf {
        let path = folder.join(format!("{part:09}-{}-{channel}.wav", Uuid::new_v4()));
        let recorder = start_recording_at(path).unwrap();
        for &(end_ms, value) in chunks {
            recorder.write_samples(&vec![value; 16_000], end_ms, false);
        }
        recorder.stop().unwrap()
    }

    fn turn(start: i64) -> SegmentInput {
        SegmentInput {
            id: "turn".into(),
            start_ms: start,
            end_ms: start + 500,
            channel: Channel::System,
            language: None,
            speaker: None,
            text: "Why?".into(),
        }
    }

    fn clip(folder: &Path, start: i64, gaps: &[Gap]) -> Option<Vec<i16>> {
        let audio = audio_for(parts(folder).unwrap(), &turn(start), gaps).unwrap()?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(audio)
            .unwrap();
        Some(
            WavReader::new(Cursor::new(bytes))
                .unwrap()
                .samples::<i16>()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        )
    }

    #[test]
    fn one_turn_plays_only_its_channel_and_contiguous_capture_even_after_a_pause() {
        let root = Directory::new();
        let folder = root.meeting();
        wav(&folder, "mic", 0, &[(1_000, 99), (6_000, 99)]);
        wav(&folder, "system", 0, &[(1_000, 1), (6_000, 2)]);
        wav(&folder, "system", 18_000, &[(19_000, 3)]);
        assert_eq!(clip(&folder, 200, &[]), Some(vec![1; 16_000]));
        assert_eq!(clip(&folder, 5_200, &[]), Some(vec![2; 16_000]));
        assert_eq!(clip(&folder, 18_200, &[]), Some(vec![3; 16_000]));
        assert_eq!(clip(&folder, 2_500, &[]), None);
        assert_eq!(clip(&folder, 12_000, &[]), None);
        assert_eq!(clip(&folder, 25_000, &[]), None);
    }

    #[test]
    fn clip_padding_stops_at_a_device_switch_even_when_there_was_no_silence() {
        let root = Directory::new();
        let folder = root.meeting();
        let path = folder.join(format!("000000000-{}-system.wav", Uuid::new_v4()));
        let recorder = start_recording_at(path).unwrap();
        recorder.write_samples(&vec![1; 16_000], 1_000, false);
        recorder.write_samples(&vec![2; 16_000], 2_000, true);
        recorder.stop().unwrap();
        assert_eq!(clip(&folder, 200, &[]), Some(vec![1; 16_000]));
        assert_eq!(clip(&folder, 1_100, &[]), Some(vec![2; 16_000]));
    }

    #[test]
    fn legacy_recordings_subtract_only_real_gaps_on_the_selected_track() {
        let root = Directory::new();
        let folder = root.meeting();
        let path = wav(&folder, "system", 5_000, &[(6_000, 1), (10_000, 2)]);
        fs::remove_file(path.with_extension("timing.json")).unwrap();
        let gap = |channel, start_ms, end_ms, reason: &str| Gap {
            id: Uuid::new_v4().to_string(),
            start_ms,
            end_ms: Some(end_ms),
            channel,
            reason: reason.into(),
        };
        let gaps = [
            gap(Channel::System, 0, 5_000, "Captura en pausa"),
            gap(
                Channel::System,
                5_100,
                5_700,
                "Transcripción local interrumpida",
            ),
            gap(Channel::Mic, 5_200, 5_900, "Sin señal del dispositivo"),
            gap(Channel::System, 6_000, 9_000, "Sin señal del dispositivo"),
        ];
        assert_eq!(clip(&folder, 5_200, &gaps), Some(vec![1; 16_000]));
        assert_eq!(clip(&folder, 7_000, &gaps), None);
        assert_eq!(clip(&folder, 9_200, &gaps), Some(vec![2; 16_000]));
    }

    #[test]
    fn audio_deletion_keeps_other_meetings_and_unrelated_files() {
        let root = Directory::new();
        let a = root.meeting();
        let b = root.meeting();
        let path = wav(&a, "system", 0, &[(1_000, 42)]);
        wav(&a, "mic", 0, &[(1_000, 2)]);
        wav(&b, "system", 0, &[(1_000, 7)]);
        fs::write(a.join("other.wav"), "unrelated").unwrap();
        assert_eq!(parts(&a).unwrap().len(), 2);
        delete_audio(&a).unwrap();
        delete_audio(&a).unwrap();
        assert!(!path.exists());
        assert!(!path.with_extension("timing.json").exists());
        assert_eq!(parts(&a).unwrap().len(), 0);
        assert_eq!(clip(&a, 250, &[]), None);
        assert_eq!(clip(&b, 250, &[]), Some(vec![7; 16_000]));
        assert_eq!(
            fs::read_to_string(a.join("other.wav")).unwrap(),
            "unrelated"
        );
    }

    #[cfg(unix)]
    #[test]
    fn playback_and_deletion_cannot_follow_a_path_outside_the_meeting() {
        use std::os::unix::fs::symlink;
        let root = Directory::new();
        let a = root.meeting();
        let b = root.meeting();
        let id = Uuid::new_v4().to_string();
        let path = wav(&b, "system", 0, &[(1_000, 7)]);
        symlink(&b, a.parent().unwrap().join(&id)).unwrap();
        assert!(checked_directory(&root.0, &id).is_err());
        assert!(checked_directory(&root.0, "../other").is_err());
        symlink(&path, a.join(path.file_name().unwrap())).unwrap();
        assert_eq!(clip(&a, 250, &[]), None);
        delete_audio(&a).unwrap();
        assert_eq!(clip(&b, 250, &[]), Some(vec![7; 16_000]));
    }

    #[test]
    fn clip_sizing_never_returns_a_whole_meeting_for_a_malformed_timestamp() {
        let span = Span {
            start_ms: 0,
            first_sample: 0,
        };
        let mut segment = turn(10_000);
        segment.end_ms = i64::MAX;
        assert_eq!(
            clip_range(&[span], 16_000 * 3_600, &segment),
            Some((9 * 16_000, 31 * 16_000))
        );
    }
}
