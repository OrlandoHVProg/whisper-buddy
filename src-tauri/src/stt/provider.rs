//! Shared contract for the local transcribers.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::audio::AudioChunk;

/// Result emitted by an STT provider for each recognition event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptResult {
    pub text: String,
    pub is_final: bool,
    pub confidence: f32,
    pub timestamp_ms: u64,
    pub speaker: Option<String>,
    pub language: Option<String>,
    /// Optional segment ID — when set, the IPC layer uses this directly
    /// instead of generating one from a counter. Used by dual-pass whisper.cpp.
    #[serde(skip)]
    pub segment_id: Option<String>,
    /// How long the recognized speech lasts, in milliseconds.
    pub duration_ms: Option<u64>,
}

/// Runtime configuration for whisper.cpp dual-pass transcription.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DualPassConfig {
    /// Fast-pass chunk duration in seconds (default 1.0)
    pub short_chunk_secs: f32,
    /// Correction-pass chunk duration in seconds (default 3.0)
    pub long_chunk_secs: f32,
    /// Silence duration before finalizing a line (default 1.5)
    pub pause_secs: f32,
}

impl Default for DualPassConfig {
    fn default() -> Self {
        Self {
            short_chunk_secs: 0.7,
            long_chunk_secs: 1.0,
            pause_secs: 1.5,
        }
    }
}

/// Trait that all STT providers implement.
/// Each provider receives audio chunks and emits transcript results.
#[async_trait]
pub trait STTProvider: Send + Sync {
    /// Start the recognition stream.
    /// `result_tx` is the channel where TranscriptResults will be sent.
    async fn start_stream(
        &mut self,
        result_tx: mpsc::Sender<TranscriptResult>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Feed an audio chunk to the provider for recognition.
    async fn feed_audio(
        &mut self,
        chunk: AudioChunk,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Stop the recognition stream and clean up resources.
    async fn stop_stream(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Set the recognition language (e.g., "en-US", "es-ES").
    fn set_language(&mut self, language: &str);
}
