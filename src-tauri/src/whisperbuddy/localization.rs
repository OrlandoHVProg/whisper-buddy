use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};

use super::memory::Channel;

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UiLocale {
    Es,
    En,
}

#[tauri::command]
pub(crate) fn wb_set_ui_locale(locale: UiLocale) {
    let english = matches!(locale, UiLocale::En);
    ENGLISH.store(english, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    super::integrations::set_native_ui_english(english);
}

pub(crate) fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub(crate) fn tr<'a>(spanish: &'a str, english_text: &'a str) -> &'a str {
    if english() {
        english_text
    } else {
        spanish
    }
}

pub(super) fn channel_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Mic => tr("Micrófono", "Microphone"),
        Channel::System => tr("Audio remoto", "Call audio"),
    }
}

/// The track of the microphone, which is the person who uses the app.
pub(super) const OWN_TRACK: &str = "Tú";

// The recorder stores the original Spanish track labels. Confirming a
// classification does not turn a track label into a person's name.
pub(super) fn speaker_label(channel: Channel, speaker: Option<&str>) -> &str {
    match (channel, speaker) {
        (Channel::Mic, None | Some(OWN_TRACK)) => tr(OWN_TRACK, "You"),
        (Channel::System, None | Some("Audio remoto")) => channel_label(channel),
        (_, Some(name)) => name,
    }
}

pub(super) fn gap_reason(reason: &str) -> &str {
    match reason {
        "Sin señal del dispositivo" => tr(reason, "No signal from the device"),
        "Interrupción al cambiar la fuente de audio" => {
            tr(reason, "Interruption while changing the audio source")
        }
        "Interrupción al recuperar el audio remoto" => {
            tr(reason, "Interruption while restoring call audio")
        }
        "Transcripción local interrumpida" => tr(reason, "Local transcription interrupted"),
        "Captura en pausa" => tr(reason, "Capture paused"),
        "Cierre inesperado desde el último punto de captura registrado" => {
            tr(reason, "Unexpected shutdown after the last capture checkpoint")
        }
        _ => reason,
    }
}

macro_rules! tr_format {
    ($spanish:literal, $english:literal $(, $arg:expr)* $(,)?) => {
        if $crate::whisperbuddy::localization::english() {
            format!($english $(, $arg)*)
        } else {
            format!($spanish $(, $arg)*)
        }
    };
}

pub(crate) use tr_format;
