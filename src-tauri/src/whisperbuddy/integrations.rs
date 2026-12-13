use serde::{Deserialize, Serialize};
use super::localization::tr;

#[derive(Debug, Deserialize, Serialize)]
pub struct PdfPage {
    page: u32,
    text: String,
    ocr: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    id: String,
    title: String,
    start_ms: i64,
    end_ms: i64,
    calendar: String,
    all_day: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    occurrence_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    series_key: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum CalendarAccess {
    NotDetermined,
    Granted,
    Denied,
    Restricted,
    WriteOnly,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CalendarResult {
    access: CalendarAccess,
    events: Vec<CalendarEvent>,
}

#[tauri::command]
pub async fn wb_pdf_pages(path: String) -> Result<Vec<PdfPage>, String> {
    tauri::async_runtime::spawn_blocking(move || platform::pdf_pages(path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn wb_calendar_events(
    from_ms: i64,
    to_ms: i64,
    request_access: Option<bool>,
) -> Result<CalendarResult, String> {
    const MAX_RANGE_MS: i64 = 366 * 24 * 60 * 60 * 1000;
    if !matches!(to_ms.checked_sub(from_ms), Some(1..=MAX_RANGE_MS))
        || chrono::DateTime::from_timestamp_millis(from_ms).is_none()
        || chrono::DateTime::from_timestamp_millis(to_ms).is_none()
    {
        return Err(tr("Elige un intervalo de calendario de hasta un año.", "Choose a calendar range of up to one year.").into());
    }
    platform::calendar_events(from_ms, to_ms, request_access.unwrap_or(true)).await
}

#[tauri::command]
pub async fn wb_open_calendar_settings() -> Result<(), String> {
    platform::open_calendar_settings().await
}

#[tauri::command]
pub(crate) async fn wb_screenshot_preview(
    privacy: tauri::State<'_, super::privacy::WindowPrivacy>,
) -> Result<Option<String>, String> {
    platform::screenshot_preview(privacy.enabled()).await
}

#[cfg(target_os = "macos")]
pub(super) fn set_native_ui_english(english: bool) {
    platform::set_native_ui_english(english);
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{tr, CalendarResult, PdfPage};
    use serde::de::DeserializeOwned;
    use serde::Deserialize;
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::path::Path;
    use tokio::sync::oneshot;

    type NativeCompletion = extern "C" fn(*mut c_void, *mut c_char);

    extern "C" {
        fn wb_native_set_ui_english(english: bool);
        fn wb_native_word_classes(query: *const c_char) -> *mut c_char;
        fn wb_native_pdf_pages(path: *const c_char) -> *mut c_char;
        fn wb_native_screenshot_text(bytes: *const u8, len: usize) -> *mut c_char;
        fn wb_native_calendar_events(
            from_ms: i64,
            to_ms: i64,
            request_access: bool,
            complete: NativeCompletion,
            context: *mut c_void,
        );
        fn wb_native_open_calendar_settings(complete: NativeCompletion, context: *mut c_void);
        fn wb_native_screenshot_preview(
            privacy_enabled: bool,
            complete: NativeCompletion,
            context: *mut c_void,
        );
        fn wb_native_free(json: *mut c_char);
    }

    pub(super) fn set_native_ui_english(english: bool) {
        unsafe { wb_native_set_ui_english(english) };
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum NativeReply<T> {
        Value(T),
        Error(String),
    }

    fn decode<T: DeserializeOwned>(reply: String) -> Result<T, String> {
        match serde_json::from_str(&reply).map_err(|error| error.to_string())? {
            NativeReply::Value(value) => Ok(value),
            NativeReply::Error(error) => Err(error),
        }
    }

    // The native bridge sends an owned C string and a one-shot context.
    fn take_reply(json: *mut c_char) -> Result<String, String> {
        if json.is_null() {
            return Err(tr("macOS no devolvió un resultado.", "macOS did not return a result.").into());
        }
        let result = unsafe { CStr::from_ptr(json) }
            .to_str()
            .map(str::to_owned)
            .map_err(|error| error.to_string());
        unsafe { wb_native_free(json) };
        result
    }

    pub(super) fn word_classes(query: &str) -> Option<Vec<(String, String)>> {
        let q = CString::new(query).ok()?;
        // The native call borrows the query for the duration of this call only.
        decode(take_reply(unsafe { wb_native_word_classes(q.as_ptr()) }).ok()?).ok()
    }

    pub(super) fn screenshot_text(bytes: &[u8]) -> Result<String, String> {
        // The native bridge borrows the slice synchronously and returns an owned JSON buffer.
        decode(take_reply(unsafe { wb_native_screenshot_text(bytes.as_ptr(), bytes.len()) })?)
    }

    extern "C" fn native_complete(context: *mut c_void, json: *mut c_char) {
        let sender =
            unsafe { Box::from_raw(context.cast::<oneshot::Sender<Result<String, String>>>()) };
        let _ = sender.send(take_reply(json));
    }

    async fn native_request<T: DeserializeOwned>(
        start: impl FnOnce(NativeCompletion, *mut c_void),
    ) -> Result<T, String> {
        let (sender, receiver) = oneshot::channel::<Result<String, String>>();
        start(native_complete, Box::into_raw(Box::new(sender)).cast());
        let reply = receiver
            .await
            .map_err(|_| tr("Se interrumpió la solicitud a macOS.", "The macOS request was interrupted.").to_string())??;
        decode(reply)
    }

    pub(super) fn pdf_pages(path: String) -> Result<Vec<PdfPage>, String> {
        let source = Path::new(&path);
        if !source.is_absolute()
            || !source
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            return Err(tr("Elige un archivo PDF local.", "Choose a local PDF file.").into());
        }
        let metadata = source.metadata().map_err(|error| error.to_string())?;
        if !metadata.is_file() || metadata.len() > 50 * 1024 * 1024 {
            return Err(tr("Elige un PDF de hasta 50 MiB.", "Choose a PDF file of at most 50 MiB.").into());
        }
        let path = CString::new(path).map_err(|_| tr("Ruta de PDF no válida.", "Invalid PDF path."))?;
        let reply = take_reply(unsafe { wb_native_pdf_pages(path.as_ptr()) })?;
        decode(reply)
    }

    pub(super) async fn calendar_events(
        from_ms: i64,
        to_ms: i64,
        request_access: bool,
    ) -> Result<CalendarResult, String> {
        native_request(|complete, context| unsafe {
            wb_native_calendar_events(from_ms, to_ms, request_access, complete, context)
        })
        .await
    }

    pub(super) async fn open_calendar_settings() -> Result<(), String> {
        native_request(|complete, context| unsafe {
            wb_native_open_calendar_settings(complete, context)
        })
        .await
    }

    pub(super) async fn screenshot_preview(privacy_enabled: bool) -> Result<Option<String>, String> {
        native_request(|complete, context| unsafe {
            wb_native_screenshot_preview(privacy_enabled, complete, context)
        })
        .await
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn decodes_native_values_errors_and_screenshot_cancellation() {
            let page = decode::<Vec<PdfPage>>(
                r#"{"value":[{"page":2,"text":"Retención","ocr":true}]}"#.into(),
            )
            .unwrap()
            .remove(0);
            assert_eq!(page.page, 2);
            assert_eq!(page.text, "Retención");
            assert!(page.ocr);
            assert_eq!(
                decode::<Option<String>>(r#"{"value":null}"#.into()).unwrap(),
                None
            );
            assert_eq!(
                decode::<CalendarResult>(r#"{"error":"Error de lectura"}"#.into()).unwrap_err(),
                "Error de lectura"
            );
        }

        #[test]
        fn calendar_permissions_have_a_distinct_result_even_without_events() {
            use super::super::CalendarAccess;

            for (raw, access) in [
                ("notDetermined", CalendarAccess::NotDetermined),
                ("granted", CalendarAccess::Granted),
                ("denied", CalendarAccess::Denied),
                ("restricted", CalendarAccess::Restricted),
                ("writeOnly", CalendarAccess::WriteOnly),
            ] {
                let result = decode::<CalendarResult>(format!(
                    r#"{{"value":{{"access":"{raw}","events":[]}}}}"#
                ))
                .unwrap();
                assert_eq!(result.access, access);
                assert!(result.events.is_empty());
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::{tr, CalendarResult, PdfPage};

    pub(super) fn pdf_pages(_path: String) -> Result<Vec<PdfPage>, String> {
        Err(tr("El OCR local de PDF requiere macOS.", "Local PDF OCR requires macOS.").into())
    }

    pub(super) fn screenshot_text(_bytes: &[u8]) -> Result<String, String> {
        Err(tr("El OCR de capturas requiere macOS.", "Screenshot OCR requires macOS.").into())
    }

    pub(super) async fn calendar_events(
        _from_ms: i64,
        _to_ms: i64,
        _request_access: bool,
    ) -> Result<CalendarResult, String> {
        Err(tr("El calendario de WhisperBuddy requiere macOS.", "WhisperBuddy's calendar requires macOS.").into())
    }

    pub(super) async fn open_calendar_settings() -> Result<(), String> {
        Err(tr("Los ajustes de Calendario requieren macOS.", "Calendar settings require macOS.").into())
    }

    pub(super) async fn screenshot_preview(_privacy_enabled: bool) -> Result<Option<String>, String> {
        Err(tr("El selector de capturas requiere macOS.", "The system screenshot picker requires macOS.").into())
    }
}

pub(super) fn screenshot_text(bytes: &[u8]) -> Result<String, String> {
    platform::screenshot_text(bytes)
}

pub(super) fn word_classes(query: &str) -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    if let Some(words) = platform::word_classes(query) {
        return words;
    }
    let _ = query;
    Vec::new()
}
