use crate::whisperbuddy::localization::tr;

#[cfg(target_os = "macos")]
pub fn install_main_titlebar(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    extern "C" {
        fn wb_native_install_main_titlebar(window: *mut std::ffi::c_void);
    }

    let native = window.ns_window()?;
    // SAFETY: called once from Tauri setup on AppKit's main thread.
    unsafe { wb_native_install_main_titlebar(native) };
    Ok(())
}

#[tauri::command]
pub async fn wb_set_overlay_mode(
    window: tauri::WebviewWindow,
    enabled: bool,
    focus: Option<bool>,
) -> Result<(), String> {
    if window.label() != "launcher" {
        return Err(tr("La vista flotante solo está disponible en la ventana de WhisperBuddy", "The floating view is only available in the WhisperBuddy window").into());
    }
    #[cfg(target_os = "macos")]
    {
        use std::ffi::c_void;
        use tokio::sync::oneshot;

        extern "C" {
            fn wb_native_set_overlay_mode(window: *mut c_void, enabled: bool) -> bool;
        }

        let target = window.clone();
        let (done, result) = oneshot::channel();
        window
            .run_on_main_thread(move || {
                let applied = target
                    .ns_window()
                    .map_err(|error| error.to_string())
                    .and_then(|window| {
                        // SAFETY: Tauri supplies the live NSWindow on AppKit's main thread.
                        if !window.is_null()
                            && unsafe { wb_native_set_overlay_mode(window, enabled) }
                        {
                            // Tao checks this flag for both key and main window eligibility.
                            target
                                .set_focusable(!enabled)
                                .map_err(|error| error.to_string())?;
                            if !enabled && focus.unwrap_or(false) {
                                target.set_focus().map_err(|error| error.to_string())?;
                            }
                            Ok(())
                        } else {
                            Err(tr("macOS no pudo cambiar el foco de la ventana flotante", "macOS could not change focus for the floating window").into())
                        }
                    });
                let _ = done.send(applied);
            })
            .map_err(|error| error.to_string())?;
        result.await.map_err(|error| error.to_string())?
    }
    #[cfg(not(target_os = "macos"))]
    {
        if !enabled && focus.unwrap_or(false) {
            window.set_focus().map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn wb_start_overlay_resize(
    window: tauri::WebviewWindow,
    upper: bool,
    minimum_height: Option<f64>,
) -> Result<(), String> {
    if window.label() != "launcher" {
        return Err(tr("La vista flotante solo está disponible en la ventana de WhisperBuddy", "The floating view is only available in the WhisperBuddy window").into());
    }
    #[cfg(target_os = "macos")]
    {
        use std::ffi::c_void;

        extern "C" {
            fn wb_native_start_overlay_resize(
                window: *mut c_void,
                upper: bool,
                resize_height: bool,
                minimum_height: f64,
            );
        }

        let target = window.clone();
        window
            .run_on_main_thread(move || {
                if let Ok(native) = target.ns_window() {
                    if !native.is_null() {
                        // SAFETY: Tauri supplies the live NSWindow on AppKit's main thread.
                        unsafe {
                            wb_native_start_overlay_resize(
                                native,
                                upper,
                                minimum_height.is_some(),
                                minimum_height.unwrap_or(0.0),
                            )
                        };
                    }
                }
            })
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (upper, minimum_height);
        Ok(())
    }
}
