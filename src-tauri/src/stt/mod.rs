pub mod fbank;
pub mod local_engines;
pub mod ort_streaming;
pub mod provider;
mod speech;
pub mod whisper_cpp;

/// Emit an STT debug event and record it in the application log.
pub fn emit_stt_debug(app_handle: &tauri::AppHandle, level: &str, source: &str, message: &str) {
    match level {
        "error" => log::error!("[{}] {}", source, message),
        "warn" => log::warn!("[{}] {}", source, message),
        _ => log::info!("[{}] {}", source, message),
    }
    let payload = serde_json::json!({
        "level": level,
        "source": source,
        "message": message,
        "timestamp_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    });
    let _ = tauri::Emitter::emit(app_handle, "stt_debug", &payload);
}
