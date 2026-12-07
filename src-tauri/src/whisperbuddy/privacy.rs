use crate::whisperbuddy::localization::{tr, tr_format};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, State, WebviewWindow};

const CAPTURE_OPT_OUT: &str = "allow-window-capture";

pub(crate) struct WindowPrivacy {
    opt_out: PathBuf,
    enabled: AtomicBool,
}

fn saved_privacy(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.len() == 0 => Ok(false),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
}

fn save_privacy(path: &Path, enabled: bool) -> io::Result<()> {
    // The empty file is an explicit opt-out. Creating or removing it needs no
    // partial write, and an absent or malformed preference keeps protection on.
    if enabled {
        match fs::remove_file(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            result => result,
        }
    } else {
        let staged = path.with_extension(uuid::Uuid::new_v4().to_string());
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)?;
        let result = fs::rename(&staged, path);
        if result.is_err() {
            let _ = fs::remove_file(staged);
        }
        result
    }
}

impl WindowPrivacy {
    pub(crate) fn restore(window: &WebviewWindow, data_dir: &Path) -> Self {
        let opt_out = data_dir.join(CAPTURE_OPT_OUT);
        let saved = saved_privacy(&opt_out).unwrap_or_else(|error| {
            log::warn!("Using default window privacy: {error}");
            true
        });
        // The launcher is already protected by tauri.conf.json when created.
        let enabled = if saved {
            true
        } else {
            match window.set_content_protected(false) {
                Ok(()) => false,
                Err(error) => {
                    log::warn!("Could not restore window capture preference: {error}");
                    true
                }
            }
        };
        Self {
            opt_out,
            enabled: AtomicBool::new(enabled),
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    fn set(&self, window: &WebviewWindow, enabled: bool) -> Result<(), String> {
        let previous = self.enabled();
        if previous == enabled {
            return Ok(());
        }
        window
            .set_content_protected(enabled)
            .map_err(|error| tr_format!("No se pudo cambiar la privacidad de la ventana: {error}", "Could not change window privacy: {error}"))?;
        if let Err(error) = save_privacy(&self.opt_out, enabled) {
            if let Err(restore_error) = window.set_content_protected(previous) {
                log::error!("Could not restore window privacy: {restore_error}");
            }
            return Err(format!(
                "No se pudo guardar la privacidad de la ventana: {error}"
            ));
        }
        self.enabled.store(enabled, Ordering::Relaxed);
        Ok(())
    }
}

#[tauri::command]
pub(crate) fn wb_get_window_privacy(privacy: State<'_, WindowPrivacy>) -> bool {
    privacy.enabled()
}

#[tauri::command]
pub(crate) async fn wb_set_window_privacy(
    window: WebviewWindow,
    enabled: bool,
) -> Result<(), String> {
    if window.label() != "launcher" {
        return Err(tr("Solo se puede cambiar la privacidad desde WhisperBuddy", "Window privacy can only be changed from WhisperBuddy").into());
    }
    let target = window.clone();
    let (done, result) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = done.send(target.state::<WindowPrivacy>().set(&target, enabled));
        })
        .map_err(|error| error.to_string())?;
    result.await.map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_protection_and_persistent_explicit_opt_out() {
        let dir = std::env::temp_dir().join(format!("wb-privacy-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join(CAPTURE_OPT_OUT);
        assert!(saved_privacy(&path).unwrap());

        save_privacy(&path, false).unwrap();
        assert!(!saved_privacy(&path).unwrap());

        save_privacy(&path, true).unwrap();
        assert!(saved_privacy(&path).unwrap());
        save_privacy(&path, true).unwrap();
        fs::write(&path, "malformed preference").unwrap();
        assert!(saved_privacy(&path).unwrap());
        save_privacy(&path, false).unwrap();
        assert!(!saved_privacy(&path).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
}
