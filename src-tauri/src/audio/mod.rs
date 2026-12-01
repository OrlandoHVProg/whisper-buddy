pub mod device_manager;
pub mod mic_capture;
pub mod recorder;
pub mod resampler;
pub mod system_capture;
pub mod vad;

use serde::{Deserialize, Serialize};

/// Resampled microphone or remote audio passed to the transcriber.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioChunk {
    pub pcm_data: Vec<i16>,
    pub source: AudioSource,
    pub timestamp_ms: u64,
    pub is_speech: bool,
    #[serde(default)]
    pub reopened: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AudioSource {
    Mic,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_input: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub inputs: Vec<AudioDevice>,
    pub outputs: Vec<AudioDevice>,
}
