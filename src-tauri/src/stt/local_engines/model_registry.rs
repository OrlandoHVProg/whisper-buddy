// Static metadata for WhisperBuddy's downloadable capture models.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ModelDefinition {
    pub engine: &'static str,
    pub model_id: &'static str,
    pub display_name: &'static str,
    pub size_bytes: u64,
    pub download_url: &'static str,
    pub sha256: &'static str,
    pub accuracy_rating: u8,
    pub speed_rating: u8,
    pub is_streaming: bool,
    pub filename: &'static str,
    /// Whether the download is a .tar.bz2 archive that needs extraction.
    pub is_archive: bool,
}

pub(crate) const WHISPER_TURBO_ID: &str = "large-v3-turbo-q5_0";
pub(crate) const PARAKEET_ULTRA_ID: &str = "parakeet-ultra-int8";

static WHISPER_CPP_MODELS: &[ModelDefinition] = &[
    ModelDefinition {
        engine: "whisper_cpp",
        model_id: WHISPER_TURBO_ID,
        display_name: "Whisper Turbo (574 MB)",
        size_bytes: 574_041_195,
        download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin",
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        accuracy_rating: 5,
        speed_rating: 3,
        is_streaming: false,
        filename: "ggml-large-v3-turbo-q5_0.bin",
        is_archive: false,
    },
];

static PARAKEET_TDT_MODELS: &[ModelDefinition] = &[
    ModelDefinition {
        engine: "parakeet_tdt",
        model_id: PARAKEET_ULTRA_ID,
        display_name: "Parakeet Ultra (487 MB)",
        size_bytes: 486_611_746,
        download_url: "https://huggingface.co/dmk500/parakeet-ultra-sherpa-onnx-int8/resolve/4c3075af4dfee7dbd06a6a28d2f61f2d86382148/sherpa-onnx-parakeet-ultra-int8.tar.bz2",
        sha256: "cc4f1cb2df74634515e2ae7ce2bc7a41fd91090b5a7e5f6634bf1f292fcd5587",
        accuracy_rating: 5,
        speed_rating: 3,
        is_streaming: false,
        filename: "sherpa-onnx-parakeet-ultra-int8",
        is_archive: true,
    },
];

/// Get all model definitions for a given engine.
pub fn get_models_for_engine(engine: &str) -> &'static [ModelDefinition] {
    match engine {
        "whisper_cpp" => WHISPER_CPP_MODELS,
        "parakeet_tdt" => PARAKEET_TDT_MODELS,
        _ => &[],
    }
}

/// Get a specific model definition by engine and model_id.
pub fn get_model(engine: &str, model_id: &str) -> Option<&'static ModelDefinition> {
    get_models_for_engine(engine)
        .iter()
        .find(|m| m.model_id == model_id)
}

/// Engine metadata for the frontend.
#[derive(Debug, Clone, Serialize)]
pub struct EngineInfo {
    pub engine: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Get all available engine metadata.
pub fn get_engines() -> Vec<EngineInfo> {
    vec![
        EngineInfo {
            engine: "whisper_cpp",
            name: "Whisper.cpp",
            description: "Whisper Turbo running locally via whisper.cpp.",
        },
        EngineInfo {
            engine: "parakeet_tdt",
            name: "Parakeet TDT",
            description: "Parakeet Ultra running locally via ONNX Runtime.",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_catalog_offers_only_the_two_capture_models() {
        let models: Vec<_> = get_engines()
            .into_iter()
            .flat_map(|engine| get_models_for_engine(engine.engine))
            .map(|model| (model.engine, model.model_id))
            .collect();
        assert_eq!(
            models,
            [
                ("whisper_cpp", WHISPER_TURBO_ID),
                ("parakeet_tdt", PARAKEET_ULTRA_ID),
            ]
        );
        assert!(get_model("whisper_cpp", "base").is_none());
        assert!(get_model("whisper_cpp", "small").is_none());
        assert!(get_model("parakeet_tdt", "parakeet-tdt-0.6b-v3-int8").is_none());
    }
}
