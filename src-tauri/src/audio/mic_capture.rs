// Sub-PRD 3: Microphone capture via cpal
// 16kHz, 16-bit mono PCM, sends via tokio::sync::mpsc

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

use super::resampler::CaptureResampler;
use super::{AudioChunk, AudioSource};

/// Start capturing audio from the specified input device.
/// Returns a cpal::Stream handle — dropping it will stop the stream.
///
/// Audio is resampled to 16kHz mono 16-bit PCM and sent as AudioChunk
/// through the provided mpsc channel. The `source` tag determines whether
/// chunks are labeled as Mic or System (for input devices used as "Them").
pub(crate) fn start_mic_capture_with_disconnect(
    device_id: &str,
    tx: mpsc::Sender<AudioChunk>,
    source: AudioSource,
    on_disconnect: impl Fn() + Send + 'static,
) -> Result<Stream, String> {
    let device = super::device_manager::find_input_device(device_id)?;

    let device_name = device.name().unwrap_or_else(|_| "unknown".into());
    log::info!("Starting mic capture on device: {}", device_name);

    let config = device
        .default_input_config()
        .map_err(|e| format!("Failed to get default input config: {}", e))?;

    let sample_rate = config.sample_rate().0;
    let channels = config.channels();
    let sample_format = config.sample_format();

    log::info!(
        "Mic capture config: {}Hz, {} channels, {:?}",
        sample_rate,
        channels,
        sample_format
    );

    let err_fn = move |err: cpal::StreamError| {
        log::error!("Mic capture stream error: {}", err);
        if matches!(err, cpal::StreamError::DeviceNotAvailable) {
            on_disconnect();
        }
    };

    let mut resampler = CaptureResampler::new(sample_rate);
    let stream = match sample_format {
        SampleFormat::I16 => {
            let tx = tx.clone();
            let src = source.clone();
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        send_mic_chunk(resampler.process(data, channels), &tx, &src);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build i16 input stream: {}", e))?
        }
        SampleFormat::F32 => {
            let tx = tx.clone();
            let src = source.clone();
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        let pcm: Vec<i16> = data
                            .iter()
                            .map(|&sample| (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
                            .collect();
                        send_mic_chunk(resampler.process(&pcm, channels), &tx, &src);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build f32 input stream: {}", e))?
        }
        SampleFormat::U16 => {
            let tx = tx.clone();
            let src = source;
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        let pcm: Vec<i16> = data
                            .iter()
                            .map(|&sample| (sample as i32 - 32768) as i16)
                            .collect();
                        send_mic_chunk(resampler.process(&pcm, channels), &tx, &src);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build u16 input stream: {}", e))?
        }
        _ => {
            return Err(format!("Unsupported sample format: {:?}", sample_format));
        }
    };

    stream
        .play()
        .map_err(|e| format!("Failed to start mic stream: {}", e))?;

    log::info!("Mic capture started successfully");
    Ok(stream)
}

fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn send_mic_chunk(
    pcm_data: Vec<i16>,
    tx: &mpsc::Sender<AudioChunk>,
    source: &AudioSource,
) {
    if pcm_data.is_empty() {
        return;
    }

    let chunk = AudioChunk {
        pcm_data,
        source: source.clone(),
        timestamp_ms: current_timestamp_ms(),
        is_speech: false,
        reopened: false,
    };

    // Non-blocking send — drop chunk if channel is full
    if tx.try_send(chunk).is_err() {
        log::trace!("Mic audio channel full, dropping chunk");
    }
}
