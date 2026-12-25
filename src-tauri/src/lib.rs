pub mod audio;
pub mod commands;
pub mod credentials;
pub mod logging;
pub mod ort_runtime;
pub mod stt;
mod whisperbuddy;

use std::sync::Mutex;
use std::time::Duration;
use tauri::Manager;
use whisperbuddy::{capture, integrations, local_context, memory, privacy, providers, summary, summary_export, updates};

pub(crate) fn show_launcher(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("launcher") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init();

    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.append_invoke_initialization_script(";window.__WB_MAC_TITLEBAR__ = true;");
    builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_launcher(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let window = app.get_webview_window("launcher").ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "Missing WhisperBuddy window")
            })?;
            #[cfg(target_os = "macos")]
            whisperbuddy::overlay::install_main_titlebar(&window)?;
            app.manage(privacy::WindowPrivacy::restore(&window, &data));
            match app.path().app_log_dir() {
                Ok(dir) => logging::open_dir(dir, false),
                Err(error) => log::warn!("No log folder available: {error}"),
            }
            log::info!("System: {} ({})", std::env::consts::OS, std::env::consts::ARCH);
            app.manage(Mutex::new(stt::local_engines::ModelManager::new(
                data.join("models"),
            )));
            memory::recover_capture_checkpoints(app.handle()).map_err(std::io::Error::other)?;
            app.manage(capture::Capture::default());
            app.manage(providers::Requests::default());
            app.manage(providers::GeminiCredential::with_local_store(
                data.join("credentials/gemini-v1.json"),
            ));
            app.manage(local_context::Index::at(&data));
            memory::resume_pending_deletions(app.handle());
            local_context::start_refresh(app.handle().clone());
            log::info!("WhisperBuddy started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            whisperbuddy::localization::wb_set_ui_locale,
            updates::wb_open_whisperdev,
            updates::wb_open_releases,
            updates::wb_check_updates,
            updates::wb_install_update,
            commands::audio_commands::list_audio_devices,
            commands::model_commands::list_local_stt_engines,
            commands::model_commands::download_local_stt_model,
            commands::model_commands::cancel_model_download,
            capture::wb_output_processes,
            capture::probe::wb_probe_audio,
            capture::probe::wb_stop_audio_probe,
            capture::wb_start_capture,
            capture::wb_change_capture_sources,
            capture::wb_retry_transcription,
            capture::wb_pause_capture,
            capture::wb_end_capture,
            capture::recordings::wb_recording_info,
            capture::recordings::wb_segment_audio,
            capture::recordings::wb_delete_recordings,
            integrations::wb_pdf_pages,
            integrations::wb_calendar_events,
            integrations::wb_open_calendar_settings,
            integrations::wb_screenshot_preview,
            local_context::wb_local_context_list,
            local_context::wb_local_context_link,
            local_context::wb_local_context_update,
            local_context::wb_local_context_undecided,
            local_context::wb_local_context_decide,
            local_context::wb_local_context_reindex,
            local_context::wb_local_context_unlink,
            local_context::wb_local_context_resolve,
            local_context::wb_local_context_open,
            local_context::wb_local_context_suggest_repo,
            whisperbuddy::overlay::wb_set_overlay_mode,
            whisperbuddy::overlay::wb_start_overlay_resize,
            privacy::wb_get_window_privacy,
            privacy::wb_set_window_privacy,
            memory::wb_create_meeting,
            memory::wb_list_meetings,
            memory::agenda::wb_library_counts,
            memory::library::wb_library_search,
            memory::library::wb_marked_turns,
            memory::library::wb_mark_turn,
            memory::agenda::wb_series_agenda,
            memory::agenda::wb_close_reminder,
            memory::wb_meeting,
            memory::wb_answers,
            memory::wb_pin_answer,
            memory::wb_delete_meeting,
            memory::wb_save_segments,
            memory::wb_record_gap,
            memory::wb_end_meeting,
            memory::wb_set_meeting_options,
            memory::wb_review_segment,
            memory::wb_search,
            memory::wb_context,
            memory::wb_add_document,
            memory::attachments::wb_profile_documents,
            memory::attachments::wb_set_document_consent,
            memory::wb_remove_document,
            memory::wb_document_page,
            memory::wb_preview_exports,
            memory::wb_export,
            memory::wb_reveal_export,
            memory::wb_summary_draft,
            memory::wb_save_summary_draft,
            summary::wb_generate_summary,
            summary::wb_cancel_summary,
            summary_export::wb_export_summary,
            providers::wb_set_secret,
            providers::wb_has_secret,
            providers::wb_gemini_access_status,
            providers::wb_authorize_gemini,
            providers::wb_local_gemini_status,
            providers::wb_configure_local_gemini,
            providers::wb_unlock_local_gemini,
            providers::wb_lock_local_gemini,
            providers::wb_ask,
            providers::wb_prepare_provider,
            providers::wb_cancel,
            providers::private_notes::review::wb_private_notes,
            providers::private_notes::review::wb_read_private_notes,
            providers::private_notes::review::wb_choose_private,
            providers::wb_publish,
            memory::screenshots::wb_attach_screenshot,
            memory::screenshots::wb_remove_screenshot,
            memory::screenshots::wb_screenshot,
            memory::screenshots::wb_screenshots,
            memory::screenshots::wb_set_screenshot_consent,
        ])
        .build(tauri::generate_context!())
        .expect("WhisperBuddy could not open")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                #[cfg(target_os = "macos")]
                whisperbuddy::answer_shortcut::unregister_on_main();
                let (finished, completion) = std::sync::mpsc::channel();
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    capture::shutdown(&handle).await;
                    let _ = finished.send(());
                });
                // A driver or a system prompt can delay capture startup and
                // keep the capture mutex held. Recover unfinished gaps from
                // SQLite checkpoints when the app next opens.
                if completion.recv_timeout(Duration::from_secs(3)).is_err() {
                    log::warn!("Audio shutdown timed out; pending capture will be recovered");
                }
                logging::flush(Duration::from_millis(500));
            }
        });
}
