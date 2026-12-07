use crate::whisperbuddy::localization::{tr, tr_format};
use super::{connect, db_error, fold, meeting_by_id, Result, Source, SourceKind};
use crate::whisperbuddy::integrations;
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const LEGACY_ID: &str = "legacy";
const PNG_PREFIX: &str = "data:image/png;base64,";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    id: String,
    start_ms: Option<i64>,
    preview: String,
    text: String,
    ocr_error: Option<String>,
    allow_gemini: bool,
    legacy: bool,
}

pub(super) fn migrate(connection: &Connection) -> Result<()> {
    connection
        .execute_batch(
            "CREATE TABLE meeting_screenshots (
            meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
            id TEXT NOT NULL UNIQUE,
            start_ms INTEGER NOT NULL,
            png BLOB NOT NULL,
            text TEXT NOT NULL,
            ocr_error TEXT,
            allow_gemini INTEGER NOT NULL DEFAULT 0 CHECK(allow_gemini IN (0, 1))
        );",
        )
        .map_err(db_error)
}

fn legacy_path(app: &AppHandle, meeting_id: &str) -> Result<PathBuf> {
    Uuid::parse_str(meeting_id).map_err(|_| tr("Identificador de reunión no válido", "Invalid meeting identifier"))?;
    app.path()
        .app_data_dir()
        .map(|dir| {
            dir.join("meeting-files")
                .join(meeting_id)
                .join("screenshot.png")
        })
        .map_err(|error| error.to_string())
}

fn saved_id(connection: &Connection, meeting_id: &str) -> Result<Option<String>> {
    connection
        .query_row(
            "SELECT id FROM meeting_screenshots WHERE meeting_id=?1",
            [meeting_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)
}

fn remove_legacy(path: &std::path::Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(tr_format!("No se pudo retirar la captura anterior: {error}", "Could not remove the previous screenshot: {error}")),
    }
}

#[tauri::command]
pub async fn wb_attach_screenshot(
    app: AppHandle,
    meeting_id: String,
    preview: String,
    replace_id: Option<String>,
    observed_at: Option<i64>,
) -> Result<Screenshot> {
    let encoded = preview
        .strip_prefix(PNG_PREFIX)
        .filter(|data| data.len() < 8_000_000)
        .ok_or(tr("Vista previa no válida", "Invalid screenshot preview"))?;
    let png = STANDARD
        .decode(encoded)
        .map_err(|_| tr("Vista previa no válida", "Invalid screenshot preview"))?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(tr("Vista previa no válida", "Invalid screenshot preview").into());
    }
    let now = chrono::Utc::now().timestamp_millis();
    let observed = observed_at.unwrap_or(now).min(now);
    tokio::task::spawn_blocking(move || {
        let (text, ocr_error) = match integrations::screenshot_text(&png) {
            Ok(text) => (text.trim().chars().take(16_000).collect::<String>(), None),
            Err(error) => (String::new(), Some(error)),
        };
        let path = legacy_path(&app, &meeting_id)?;
        let mut connection = connect(&app)?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;
        let meeting = meeting_by_id(&tx, &meeting_id)?;
        let current = saved_id(&tx, &meeting_id)?.or_else(|| path.is_file().then(|| LEGACY_ID.to_owned()));
        if current != replace_id { return Err(tr("La captura adjunta cambió. Vuelve a abrir la vista previa.", "The attached screenshot changed. Reopen the preview.").into()); }
        let end = meeting.ended_at.as_deref().and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
            .map_or(observed, |time| time.timestamp_millis().min(observed));
        let start_ms = end.saturating_sub(meeting.capture_started_ms.unwrap_or(end)).max(0);
        let id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO meeting_screenshots(meeting_id, id, start_ms, png, text, ocr_error)
             VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(meeting_id) DO UPDATE SET id=excluded.id, start_ms=excluded.start_ms,
                 png=excluded.png, text=excluded.text, ocr_error=excluded.ocr_error, allow_gemini=0",
            params![meeting_id, id, start_ms, png, text, ocr_error],
        ).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        if let Err(error) = remove_legacy(&path) { log::warn!("{error}"); }
        Ok(Screenshot { id, start_ms: Some(start_ms), preview, text, ocr_error, allow_gemini: false, legacy: false })
    }).await.map_err(|_| tr("Se interrumpió el reconocimiento de la captura", "Screenshot text recognition was interrupted"))?
}

#[tauri::command]
pub fn wb_screenshot(
    app: AppHandle,
    meeting_id: String,
    screenshot_id: Option<String>,
) -> Result<Option<Screenshot>> {
    let connection = connect(&app)?;
    meeting_by_id(&connection, &meeting_id)?;
    let screenshot = connection.query_row(
        "SELECT id, start_ms, png, text, ocr_error, allow_gemini FROM meeting_screenshots WHERE meeting_id=?1",
        [&meeting_id],
        |row| {
            let png: Vec<u8> = row.get(2)?;
            Ok(Screenshot { id: row.get(0)?, start_ms: Some(row.get(1)?), preview: format!("{PNG_PREFIX}{}", STANDARD.encode(png)),
                text: row.get(3)?, ocr_error: row.get(4)?, allow_gemini: row.get(5)?, legacy: false })
        },
    ).optional().map_err(db_error)?;
    if let Some(screenshot) = screenshot {
        return Ok(screenshot_id
            .as_deref()
            .is_none_or(|id| id == screenshot.id)
            .then_some(screenshot));
    }
    if screenshot_id.as_deref().is_some_and(|id| id != LEGACY_ID) {
        return Ok(None);
    }
    match std::fs::read(legacy_path(&app, &meeting_id)?) {
        Ok(png) => Ok(Some(Screenshot {
            id: LEGACY_ID.into(),
            start_ms: None,
            preview: format!("{PNG_PREFIX}{}", STANDARD.encode(png)),
            text: String::new(),
            ocr_error: None,
            allow_gemini: false,
            legacy: true,
        })),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub fn wb_remove_screenshot(
    app: AppHandle,
    meeting_id: String,
    screenshot_id: String,
) -> Result<()> {
    let path = legacy_path(&app, &meeting_id)?;
    let mut connection = connect(&app)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    meeting_by_id(&tx, &meeting_id)?;
    let current =
        saved_id(&tx, &meeting_id)?.or_else(|| path.is_file().then(|| LEGACY_ID.to_owned()));
    if current.as_deref() != Some(&screenshot_id) {
        return Err(tr("La captura adjunta cambió", "The attached screenshot changed").into());
    }
    remove_legacy(&path)?;
    tx.execute(
        "DELETE FROM meeting_screenshots WHERE meeting_id=?1",
        [&meeting_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

#[tauri::command]
pub fn wb_set_screenshot_consent(
    app: AppHandle,
    meeting_id: String,
    screenshot_id: String,
    allow: bool,
) -> Result<()> {
    let changed = connect(&app)?.execute(
        "UPDATE meeting_screenshots SET allow_gemini=?3 WHERE meeting_id=?1 AND id=?2 AND text<>'' AND ocr_error IS NULL",
        params![meeting_id, screenshot_id, allow],
    ).map_err(db_error)?;
    if changed == 0 {
        return Err(tr("Esta captura no tiene texto disponible", "No text is available for this screenshot").into());
    }
    Ok(())
}

pub(in crate::whisperbuddy) fn screenshot_allowed(
    app: &AppHandle,
    meeting_id: &str,
    id: &str,
    cloud: bool,
) -> bool {
    connect(app).and_then(|db| db.query_row(
        "SELECT EXISTS(SELECT 1 FROM meeting_screenshots
            WHERE meeting_id=?1 AND id=?2 AND (NOT ?3 OR allow_gemini=1) AND text<>'' AND ocr_error IS NULL)",
        params![meeting_id, id, cloud], |row| row.get(0),
    ).map_err(db_error)).unwrap_or(false)
}

fn lookup(
    connection: &Connection,
    meeting_id: &str,
    id: Option<&str>,
    cloud: bool,
) -> Result<Option<Source>> {
    connection.query_row(
        "SELECT id, start_ms, text FROM meeting_screenshots
         WHERE meeting_id=?1 AND (?2 IS NULL OR id=?2) AND (NOT ?3 OR allow_gemini=1) AND text<>'' AND ocr_error IS NULL",
        params![meeting_id, id, cloud],
        |row| Ok(Source { id: row.get(0)?, kind: SourceKind::Screenshot, text: row.get(2)?,
            start_ms: Some(row.get(1)?), speaker: None, status: None, summary: None, document_id: None,
            document_name: None, page: None, meeting_id: None, meeting_title: None, citation_number: None, local: None }),
    ).optional().map_err(db_error)
}

fn excerpt(text: &str, query: &str) -> Option<String> {
    let query = fold(query);
    let words = query.split(|c: char| !c.is_alphanumeric()).filter(|word| {
        word.len() >= 4
            && !matches!(
                *word,
                "para"
                    | "como"
                    | "esta"
                    | "este"
                    | "sobre"
                    | "tiene"
                    | "dime"
                    | "dice"
                    | "which"
                    | "does"
                    | "what"
                    | "with"
                    | "from"
                    | "that"
                    | "have"
            )
    });
    let words: Vec<_> = words.collect();
    let exact = query.contains("captura")
        || query.contains("screenshot")
        || query.contains("imagen adjunta");
    let matched = text
        .lines()
        .filter(|line| {
            let folded = fold(line);
            words.iter().any(|term| {
                folded
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == *term)
            })
        })
        .take(8)
        .collect::<Vec<_>>()
        .join("\n");
    if matched.is_empty() && !exact {
        return None;
    }
    let selected = if matched.is_empty() { text } else { &matched };
    Some(selected.chars().take(1400).collect())
}

pub(in crate::whisperbuddy) fn capture_context(
    app: &AppHandle,
    meeting_id: &str,
    query: &str,
    cloud: bool,
) -> Result<Option<Source>> {
    let Some(mut source) = lookup(&connect(app)?, meeting_id, None, cloud)? else {
        return Ok(None);
    };
    let Some(text) = excerpt(&source.text, query) else {
        return Ok(None);
    };
    source.text = text;
    Ok(Some(source))
}

pub(super) fn restore(
    connection: &Connection,
    meeting_id: &str,
    citation: Source,
) -> Result<Option<Source>> {
    Ok(
        lookup(connection, meeting_id, Some(&citation.id), false)?.map(|mut source| {
            source.citation_number = citation.citation_number;
            source.text = source.text.chars().take(1400).collect();
            source
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_is_relevant_and_same_capture_must_still_exist() {
        let mut connection = Connection::open_in_memory().unwrap();
        super::super::init(&mut connection).unwrap();
        connection.execute("INSERT INTO meetings(id,title,profile,created_at) VALUES ('m','Aster','meeting','2026-01-01')", []).unwrap();
        connection.execute("INSERT INTO meeting_screenshots(meeting_id,id,start_ms,png,text) VALUES ('m','capture-1',72000,x'01','Factura OCR-74\nRetención 37 días')", []).unwrap();
        assert!(lookup(&connection, "m", None, true).unwrap().is_none());
        let mut local = lookup(&connection, "m", None, false).unwrap().unwrap();
        assert_eq!(local.start_ms, Some(72000));
        assert_eq!(
            excerpt(&local.text, "¿Qué retención aplicamos?"),
            Some("Retención 37 días".into())
        );
        assert!(excerpt(&local.text, "¿Qué sabemos de soporte?").is_none());
        assert!(excerpt(&local.text, "¿Qué dice la captura?")
            .unwrap()
            .contains("OCR-74"));
        connection
            .execute("UPDATE meeting_screenshots SET allow_gemini=1", [])
            .unwrap();
        assert!(lookup(&connection, "m", None, true).unwrap().is_some());
        connection
            .execute("UPDATE meeting_screenshots SET allow_gemini=0", [])
            .unwrap();
        assert!(lookup(&connection, "m", None, true).unwrap().is_none());
        local.citation_number = Some(2);
        assert_eq!(
            restore(&connection, "m", local.clone())
                .unwrap()
                .unwrap()
                .citation_number,
            Some(2)
        );
        connection
            .execute("UPDATE meeting_screenshots SET id='capture-2'", [])
            .unwrap();
        assert!(restore(&connection, "m", local).unwrap().is_none());
        connection
            .execute("DELETE FROM meetings WHERE id='m'", [])
            .unwrap();
        assert!(lookup(&connection, "m", None, false).unwrap().is_none());
    }
}
