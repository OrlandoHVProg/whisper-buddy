//! A bounded preflight on the same devices as capture. No meeting, recorder,
//! recognizer, provider or replay buffer is created.
use super::*;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Signal {
    Missing,
    Quiet,
    Audible,
}

async fn measure(mut input: DeviceAudio, until: tokio::time::Instant) -> Signal {
    let mut last = None;
    let mut peak = 0.0_f32;
    while tokio::time::Instant::now() < until {
        match tokio::time::timeout_at(until, input.receiver.recv()).await {
            Ok(Some(mut chunk)) => {
                if !chunk.pcm_data.is_empty() {
                    last = Some(tokio::time::Instant::now());
                    peak = peak.max(audio::vad::calculate_rms(&chunk.pcm_data));
                    chunk.pcm_data.zeroize();
                }
            }
            Ok(None) => return Signal::Missing,
            Err(_) => break,
        }
    }
    if last.is_none_or(|at| at.elapsed() >= MISSING_AFTER) {
        Signal::Missing
    } else if peak < 100.0 {
        // About -50 dBFS. This is a level check, not speech detection.
        Signal::Quiet
    } else {
        Signal::Audible
    }
}

#[tauri::command]
pub fn wb_stop_audio_probe(state: State<'_, Capture>) {
    state.stop_probe.notify_waiters();
}

#[tauri::command]
pub async fn wb_probe_audio(
    state: State<'_, Capture>,
    options: CaptureOptions,
) -> Result<Option<[Signal; 2]>, String> {
    let busy = tr(
        "Ya hay una captura o prueba en curso",
        "An audio test or capture is already running",
    );
    let run = state.run.try_lock().map_err(|_| busy)?;
    if run.is_some() {
        return Err(busy.into());
    }
    let [mic, remote] = options.sources()?;
    let cancel = state.stop_probe.notified();
    tokio::pin!(cancel);
    let open = async {
        tokio::try_join!(
            DeviceWorker::open(mic, AudioSource::Mic),
            DeviceWorker::open(remote, AudioSource::System)
        )
    };
    let ((mic, input), (system, output)) = tokio::select! {
        _ = &mut cancel => return Ok(None),
        result = tokio::time::timeout(SOURCE_SWITCH_TIMEOUT, open) => {
            result.map_err(|_| tr("Las fuentes de audio no se abrieron a tiempo", "Audio devices timed out"))??
        }
    };
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    let measured = tokio::select! {
        _ = &mut cancel => None,
        (a, b) = async { tokio::join!(measure(input, until), measure(output, until)) } => Some([a, b]),
    };
    finish_devices([Some(mic), Some(system)]).await?;
    Ok(measured)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn distinguishes_silence_from_signal_and_disconnection() {
        for (amplitude, connected, expected) in [
            (0, true, Signal::Quiet),
            (450, true, Signal::Audible),
            (450, false, Signal::Missing),
        ] {
            let (tx, receiver) = mpsc::channel(1);
            tx.send(AudioChunk {
                pcm_data: vec![amplitude; 320],
                source: AudioSource::Mic,
                timestamp_ms: 0,
                is_speech: false,
                reopened: false,
            })
            .await
            .unwrap();
            if !connected {
                drop(tx);
            }
            let input = DeviceAudio {
                receiver,
                first: None,
                missing_samples: Default::default(),
            };
            let until = tokio::time::Instant::now() + Duration::from_millis(50);
            assert_eq!(measure(input, until).await, expected);
        }
    }
}
