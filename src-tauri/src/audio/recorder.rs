//! Writes PCM audio to a meeting-scoped WAV on a background thread.

use hound::{SampleFormat, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::mpsc as std_mpsc;

/// Sample rate for recorded audio (matches our pipeline target)
const RECORDING_SAMPLE_RATE: u32 = 16000;
/// Number of bits per sample
const BITS_PER_SAMPLE: u16 = 16;
/// Number of channels (mono)
const NUM_CHANNELS: u16 = 1;

/// Handle to an active recording session.
/// Dropping the handle will stop the recording.
pub struct RecorderHandle {
    /// Channel to send audio samples to the writer thread
    sample_tx: Option<std_mpsc::Sender<RecorderMessage>>,
    /// Writer thread join handle
    writer_thread: Option<std::thread::JoinHandle<Option<PathBuf>>>,
    /// Path where the recording will be saved
    output_path: PathBuf,
}

enum RecorderMessage {
    /// Write these PCM samples to the WAV file
    Samples {
        samples: Vec<i16>,
        end_ms: i64,
        reopened: bool,
    },
    /// Stop recording and finalize the file
    Stop,
}

impl RecorderHandle {
    /// Write PCM samples to the recording.
    /// Samples should be 16kHz mono 16-bit PCM.
    pub fn write_samples(&self, samples: &[i16], end_ms: i64, reopened: bool) {
        if samples.is_empty() {
            return;
        }
        if let Some(ref tx) = self.sample_tx {
            if tx
                .send(RecorderMessage::Samples {
                    samples: samples.to_vec(),
                    end_ms,
                    reopened,
                })
                .is_err()
            {
                log::warn!("Recorder channel closed, samples dropped");
            }
        }
    }

    /// Stop the recording and finalize the WAV file.
    /// Returns the path to the saved recording.
    pub fn stop(mut self) -> Result<PathBuf, String> {
        // Send stop message
        if let Some(tx) = self.sample_tx.take() {
            let _ = tx.send(RecorderMessage::Stop);
        }

        // Wait for writer thread to finish
        if let Some(thread) = self.writer_thread.take() {
            match thread.join() {
                Ok(Some(path)) => {
                    log::info!("Recording saved to: {}", path.display());
                    Ok(path)
                }
                Ok(None) => Err("Recording failed: writer returned no path".to_string()),
                Err(_) => Err("Recording writer thread panicked".to_string()),
            }
        } else {
            Ok(self.output_path.clone())
        }
    }
}

/// One contiguous region in a single WAV. Device disconnects do not insert
/// silent samples into the original recording, so a byte offset alone is
/// insufficient to locate a transcript timestamp.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Span {
    pub start_ms: i64,
    pub first_sample: u32,
}

fn append_position(spans: &mut Vec<Span>, first_sample: u32, start_ms: i64, reopened: bool) {
    if let Some(span) = spans.last() {
        let expected = span.start_ms + i64::from(first_sample - span.first_sample) / 16;
        // Ignore small variations in the callback clock.
        if !reopened && expected.abs_diff(start_ms) <= 100 {
            return;
        }
    }
    spans.push(Span {
        start_ms,
        first_sample,
    });
}

impl Drop for RecorderHandle {
    fn drop(&mut self) {
        // If not explicitly stopped, signal the writer to stop
        if let Some(tx) = self.sample_tx.take() {
            let _ = tx.send(RecorderMessage::Stop);
        }
        // We don't join here to avoid blocking on drop
    }
}

/// Start recording to `output_path`.
pub fn start_recording_at(output_path: PathBuf) -> Result<RecorderHandle, String> {
    log::info!("Starting recording to: {}", output_path.display());

    let spec = WavSpec {
        channels: NUM_CHANNELS,
        sample_rate: RECORDING_SAMPLE_RATE,
        bits_per_sample: BITS_PER_SAMPLE,
        sample_format: SampleFormat::Int,
    };

    let path_for_thread = output_path.clone();
    let (tx, rx) = std_mpsc::channel::<RecorderMessage>();

    let writer_thread = std::thread::Builder::new()
        .name("audio-recorder".into())
        .spawn(move || recorder_thread_fn(path_for_thread, spec, rx))
        .map_err(|e| format!("Failed to spawn recorder thread: {}", e))?;

    Ok(RecorderHandle {
        sample_tx: Some(tx),
        writer_thread: Some(writer_thread),
        output_path,
    })
}

/// The background writer thread function.
fn recorder_thread_fn(
    path: PathBuf,
    spec: WavSpec,
    rx: std_mpsc::Receiver<RecorderMessage>,
) -> Option<PathBuf> {
    let file = match fs::File::create_new(&path) {
        Ok(f) => f,
        Err(e) => {
            log::error!("Failed to create WAV file: {}", e);
            return None;
        }
    };

    let buf_writer = BufWriter::new(file);
    let mut writer = match WavWriter::new(buf_writer, spec) {
        Ok(w) => w,
        Err(e) => {
            log::error!("Failed to create WAV writer: {}", e);
            return None;
        }
    };

    let mut total_samples: u32 = 0;
    let mut spans = Vec::new();

    loop {
        match rx.recv() {
            Ok(RecorderMessage::Samples {
                samples,
                end_ms,
                reopened,
            }) => {
                let start_ms = (end_ms - samples.len() as i64 / 16).max(0);
                append_position(&mut spans, total_samples, start_ms, reopened);
                for &sample in &samples {
                    if let Err(e) = writer.write_sample(sample) {
                        log::error!("Failed to write sample: {}", e);
                        // Try to finalize what we have
                        let _ = writer.finalize();
                        return Some(path);
                    }
                }
                total_samples += samples.len() as u32;
            }
            Ok(RecorderMessage::Stop) => {
                break;
            }
            Err(_) => {
                // Channel closed — sender dropped
                log::info!("Recorder channel closed, finalizing");
                break;
            }
        }
    }

    match writer.finalize() {
        Ok(()) => {
            if !spans.is_empty() {
                let timing = path.with_extension("timing.json");
                if let Err(error) = fs::File::create_new(timing).and_then(|file| {
                    serde_json::to_writer(file, &spans).map_err(std::io::Error::other)
                }) {
                    // The WAV is still valid. Playback can use the same path
                    // as recordings from versions without a timing index.
                    log::warn!("Failed to save recording positions: {error}");
                }
            }
            let duration_secs = total_samples as f64 / RECORDING_SAMPLE_RATE as f64;
            log::info!(
                "Recording finalized: {} samples ({:.1}s) at {}",
                total_samples,
                duration_secs,
                path.display()
            );
            Some(path)
        }
        Err(e) => {
            log::error!("Failed to finalize WAV file: {}", e);
            Some(path)
        }
    }
}
