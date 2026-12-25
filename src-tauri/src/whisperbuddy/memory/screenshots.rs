use super::{connect, db_error, fold, meeting_by_id, Result, Source, SourceKind};
use crate::whisperbuddy::integrations;
use crate::whisperbuddy::localization::{tr, tr_format};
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

/// The list never serializes a PNG or OCR text until its preview is opened.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotSummary {
    id: String,
    start_ms: Option<i64>,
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

pub(super) fn migrate_multiple(connection: &Connection) -> Result<()> {
    connection
        .execute_batch(
            "ALTER TABLE meeting_screenshots RENAME TO single_screenshots;
         CREATE TABLE meeting_screenshots (
             meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
             id TEXT NOT NULL PRIMARY KEY,
             start_ms INTEGER NOT NULL,
             png BLOB NOT NULL,
             text TEXT NOT NULL,
             ocr_error TEXT,
             allow_gemini INTEGER NOT NULL DEFAULT 0 CHECK(allow_gemini IN (0,1))
         );
         INSERT INTO meeting_screenshots(meeting_id,id,start_ms,png,text,ocr_error,allow_gemini)
             SELECT meeting_id,id,start_ms,png,text,ocr_error,allow_gemini FROM single_screenshots;
         DROP TABLE single_screenshots;
         CREATE INDEX screenshots_by_meeting ON meeting_screenshots(meeting_id);",
        )
        .map_err(db_error)
}

fn legacy_path(app: &AppHandle, meeting_id: &str) -> Result<PathBuf> {
    Uuid::parse_str(meeting_id).map_err(|_| {
        tr(
            "Identificador de reunión no válido",
            "Invalid meeting identifier",
        )
    })?;
    app.path()
        .app_data_dir()
        .map(|dir| {
            dir.join("meeting-files")
                .join(meeting_id)
                .join("screenshot.png")
        })
        .map_err(|error| error.to_string())
}

fn remove_by_id(connection: &Connection, meeting: &str, id: &str) -> Result<()> {
    let count = connection
        .execute(
            "DELETE FROM meeting_screenshots WHERE meeting_id=?1 AND id=?2",
            params![meeting, id],
        )
        .map_err(db_error)?;
    if count == 0 {
        return Err(changed());
    }
    Ok(())
}

fn changed() -> String {
    tr(
        "La captura adjunta cambió. Vuelve a abrir la vista previa.",
        "The attached screenshot changed. Reopen the preview.",
    )
    .into()
}

fn remove_legacy(path: &std::path::Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(tr_format!(
            "No se pudo retirar la captura anterior: {error}",
            "Could not remove the previous screenshot: {error}"
        )),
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
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let meeting = meeting_by_id(&tx, &meeting_id)?;
        // Retrying OCR on the same bytes must not move the image to the end of
        // the meeting. A new capture has its own observation timestamp.
        let retry_start: Option<i64> =
            if observed_at.is_none() && replace_id.is_some() {
                tx.query_row(
                "SELECT start_ms FROM meeting_screenshots WHERE meeting_id=?1 AND id=?2 AND png=?3",
                params![meeting_id, replace_id, png],
                |row| row.get(0),
            ).optional().map_err(db_error)?
            } else {
                None
            };
        match replace_id.as_deref() {
            Some(LEGACY_ID) if !path.is_file() => return Err(changed()),
            Some(LEGACY_ID) | None => {}
            Some(id) => remove_by_id(&tx, &meeting_id, id)?,
        }
        let end = meeting
            .ended_at
            .as_deref()
            .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
            .map_or(observed, |time| time.timestamp_millis().min(observed));
        let start_ms = retry_start.unwrap_or_else(|| {
            end.saturating_sub(meeting.capture_started_ms.unwrap_or(end))
                .max(0)
        });
        let id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO meeting_screenshots(meeting_id, id, start_ms, png, text, ocr_error)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![meeting_id, id, start_ms, png, text, ocr_error],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        if replace_id.as_deref() == Some(LEGACY_ID) {
            if let Err(error) = remove_legacy(&path) {
                log::warn!("{error}");
            }
        }
        Ok(Screenshot {
            id,
            start_ms: Some(start_ms),
            preview,
            text,
            ocr_error,
            allow_gemini: false,
            legacy: false,
        })
    })
    .await
    .map_err(|_| {
        tr(
            "Se interrumpió el reconocimiento de la captura",
            "Screenshot text recognition was interrupted",
        )
    })?
}

fn inventory(connection: &Connection, meeting: &str) -> Result<Vec<ScreenshotSummary>> {
    let mut statement = connection.prepare(
        "SELECT id, start_ms, allow_gemini FROM meeting_screenshots WHERE meeting_id=?1 ORDER BY rowid DESC",
    ).map_err(db_error)?;
    let rows = statement
        .query_map([meeting], |row| {
            Ok(ScreenshotSummary {
                id: row.get(0)?,
                start_ms: Some(row.get(1)?),
                allow_gemini: row.get(2)?,
                legacy: false,
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub fn wb_screenshots(app: AppHandle, meeting_id: String) -> Result<Vec<ScreenshotSummary>> {
    let connection = connect(&app)?;
    meeting_by_id(&connection, &meeting_id)?;
    let mut rows = inventory(&connection, &meeting_id)?;
    if legacy_path(&app, &meeting_id)?.is_file() {
        rows.push(ScreenshotSummary {
            id: LEGACY_ID.into(),
            start_ms: None,
            allow_gemini: false,
            legacy: true,
        });
    }
    Ok(rows)
}

#[tauri::command]
pub fn wb_screenshot(
    app: AppHandle,
    meeting_id: String,
    screenshot_id: Option<String>,
) -> Result<Option<Screenshot>> {
    let connection = connect(&app)?;
    meeting_by_id(&connection, &meeting_id)?;
    let screenshot = connection
        .query_row(
            "SELECT id, start_ms, png, text, ocr_error, allow_gemini FROM meeting_screenshots
         WHERE meeting_id=?1 AND (?2 IS NULL OR id=?2) ORDER BY rowid DESC LIMIT 1",
            params![meeting_id, screenshot_id],
            |row| {
                let png: Vec<u8> = row.get(2)?;
                Ok(Screenshot {
                    id: row.get(0)?,
                    start_ms: Some(row.get(1)?),
                    preview: format!("{PNG_PREFIX}{}", STANDARD.encode(png)),
                    text: row.get(3)?,
                    ocr_error: row.get(4)?,
                    allow_gemini: row.get(5)?,
                    legacy: false,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    if let Some(screenshot) = screenshot {
        return Ok(Some(screenshot));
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
    if screenshot_id == LEGACY_ID {
        if !path.is_file() {
            return Err(changed());
        }
        remove_legacy(&path)?;
    } else {
        remove_by_id(&tx, &meeting_id, &screenshot_id)?;
    }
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
        return Err(tr(
            "Esta captura no tiene texto disponible",
            "No text is available for this screenshot",
        )
        .into());
    }
    Ok(())
}

pub(super) fn allowed(db: &Connection, meeting_id: &str, id: &str, cloud: bool) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM meeting_screenshots
            WHERE meeting_id=?1 AND id=?2 AND (NOT ?3 OR allow_gemini=1) AND text<>'' AND ocr_error IS NULL)",
        params![meeting_id, id, cloud], |row| row.get(0),
    ).map_err(db_error)
}

fn read_source(row: &rusqlite::Row<'_>) -> rusqlite::Result<Source> {
    Ok(Source {
        id: row.get(0)?,
        kind: SourceKind::Screenshot,
        text: row.get(2)?,
        start_ms: Some(row.get(1)?),
        speaker: None,
        status: None,
        verified: false,
        own: false,
        summary: None,
        document_id: None,
        document_name: None,
        page: None,
        meeting_id: None,
        meeting_title: None,
        citation_number: None,
        local: None,
    })
}

fn lookup(
    connection: &Connection,
    meeting_id: &str,
    id: Option<&str>,
    cloud: bool,
) -> Result<Option<Source>> {
    connection.query_row(
        "SELECT id, start_ms, text FROM meeting_screenshots
         WHERE meeting_id=?1 AND (?2 IS NULL OR id=?2) AND (NOT ?3 OR allow_gemini=1) AND text<>'' AND ocr_error IS NULL
         ORDER BY rowid DESC LIMIT 1",
        params![meeting_id, id, cloud],
        read_source,
    ).optional().map_err(db_error)
}

fn terms(query: &str) -> Vec<&str> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| {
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
                        | "captura"
                        | "capturas"
                        | "imagen"
                        | "adjunta"
                        | "screenshot"
                        | "screenshots"
                        | "which"
                        | "does"
                        | "what"
                        | "with"
                        | "from"
                        | "that"
                        | "have"
                )
        })
        .collect()
}

fn excerpt(text: &str, words: &[&str]) -> Option<String> {
    if words.is_empty() {
        return None;
    }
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
    (!matched.is_empty()).then(|| matched.chars().take(1400).collect())
}

pub(in crate::whisperbuddy) fn capture_context(
    app: &AppHandle,
    meeting_id: &str,
    query: &str,
    cloud: bool,
) -> Result<Vec<Source>> {
    matching(&connect(app)?, meeting_id, query, cloud)
}

fn matching(
    connection: &Connection,
    meeting_id: &str,
    query: &str,
    cloud: bool,
) -> Result<Vec<Source>> {
    let mut statement = connection
        .prepare(
            "SELECT id, start_ms, text FROM meeting_screenshots WHERE meeting_id=?1
         AND (NOT ?2 OR allow_gemini=1) AND text<>'' AND ocr_error IS NULL ORDER BY rowid DESC",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(params![meeting_id, cloud], read_source)
        .map_err(db_error)?;
    let mut sources = Vec::new();
    let query = fold(query);
    let words = terms(&query);
    let explicit = query.contains("captura")
        || query.contains("screenshot")
        || query.contains("imagen adjunta");
    if words.is_empty() && !explicit {
        return Ok(sources);
    }
    let mut latest = Vec::new();
    for row in rows {
        let mut source = row.map_err(db_error)?;
        if let Some(text) = excerpt(&source.text, &words) {
            source.text = text;
            sources.push(source);
            // Bound the context sent to either model, irrespective of how
            // many full-resolution images remain accessible in the inventory.
            if sources.len() == 3 {
                break;
            }
        } else if explicit && latest.len() < 3 {
            // A generic request can use recent screenshots. For a specific
            // question, relevant older images must win over newer ones.
            source.text = source.text.chars().take(1400).collect();
            latest.push(source);
            if words.is_empty() && latest.len() == 3 {
                break;
            }
        }
    }
    Ok(if sources.is_empty() { latest } else { sources })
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
            excerpt(&local.text, &terms(&fold("¿Qué retención aplicamos?"))),
            Some("Retención 37 días".into())
        );
        assert!(
            matching(&connection, "m", "¿Qué sabemos de soporte?", false)
                .unwrap()
                .is_empty()
        );
        assert!(
            matching(&connection, "m", "¿Qué dice la captura?", false).unwrap()[0]
                .text
                .contains("OCR-74")
        );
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

    #[test]
    fn upgrading_preserves_previous_screenshot_and_new_attachments_are_independent() {
        let mut db = Connection::open_in_memory().unwrap();
        super::super::init(&mut db).unwrap();
        db.execute_batch(
            "DROP TABLE meeting_screenshots;
            INSERT INTO meetings(id,title,profile,created_at) VALUES
            ('m','Aster','meeting','2026-01-01'),('b','B','meeting','2026-01-01');",
        )
        .unwrap();
        migrate(&db).unwrap();
        db.execute(
            "INSERT INTO meeting_screenshots(meeting_id,id,start_ms,png,text,allow_gemini)
            VALUES ('m','old',1300,x'0123','Jacaranda approved',1)",
            [],
        )
        .unwrap();
        migrate_multiple(&db).unwrap();
        db.execute(
            "INSERT INTO meeting_screenshots(meeting_id,id,start_ms,png,text) VALUES
            ('m','new',2900,x'99','Jacaranda private'),
            ('b','other',4000,x'65','Jacaranda unrelated')",
            [],
        )
        .unwrap();
        let info = inventory(&db, "m").unwrap();
        assert_eq!(info.len(), 2);
        assert_eq!(info[0].id, "new");
        assert!(!info[0].allow_gemini);
        assert_eq!(info[1].id, "old");
        assert!(info[1].allow_gemini);
        let local = matching(&db, "m", "Jacaranda", false).unwrap();
        assert_eq!(local.len(), 2);
        let specific = matching(&db, "m", "Which screenshot is approved?", false).unwrap();
        assert_eq!(specific.len(), 1);
        assert_eq!(specific[0].id, "old");
        let remote = matching(&db, "m", "Jacaranda", true).unwrap();
        assert_eq!(remote.len(), 1);
        assert_eq!(remote[0].id, "old");
        assert!(allowed(&db, "m", "old", true).unwrap());
        assert!(!allowed(&db, "m", "new", true).unwrap());
        assert!(remove_by_id(&db, "b", "old").is_err());
        remove_by_id(&db, "m", "new").unwrap();
        assert!(restore(&db, "m", local[0].clone()).unwrap().is_none());
        assert!(restore(&db, "m", local[1].clone()).unwrap().is_some());
        db.execute("DELETE FROM meetings WHERE id='m'", []).unwrap();
        assert!(inventory(&db, "m").unwrap().is_empty());
        assert_eq!(inventory(&db, "b").unwrap().len(), 1);
    }
}
