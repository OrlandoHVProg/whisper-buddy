// Tauri commands for managing local STT model downloads.

use std::sync::Mutex;

use tauri::{command, AppHandle, Manager};

use crate::stt::local_engines::ModelManager;

/// List all local STT engines with their models and download status.
#[command]
pub async fn list_local_stt_engines(app: AppHandle) -> Result<String, String> {
    let model_mgr = app.state::<Mutex<ModelManager>>();
    let mgr = model_mgr
        .lock()
        .map_err(|_| "Model manager lock poisoned".to_string())?;

    let engines = mgr.list_engines_with_status();
    serde_json::to_string(&engines)
        .map_err(|e| format!("Failed to serialize engine list: {}", e))
}

/// Start downloading a local STT model. Progress emitted via `model_download_progress` events.
#[command]
pub async fn download_local_stt_model(
    app: AppHandle,
    engine: String,
    model_id: String,
) -> Result<(), String> {
    let model_mgr = app.state::<Mutex<ModelManager>>();

    let mut mgr = model_mgr
        .lock()
        .map_err(|_| "Model manager lock poisoned".to_string())?;

    mgr.download_model(&engine, &model_id, app.clone())
}

/// Cancel an active model download.
#[command]
pub async fn cancel_model_download(
    app: AppHandle,
    engine: String,
    model_id: String,
) -> Result<(), String> {
    let model_mgr = app.state::<Mutex<ModelManager>>();

    let mut mgr = model_mgr
        .lock()
        .map_err(|_| "Model manager lock poisoned".to_string())?;

    mgr.cancel_download(&engine, &model_id);
    Ok(())
}
