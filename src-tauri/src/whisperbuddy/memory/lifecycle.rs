use super::{
    connect, context_query, db_error, meeting_by_id, phrase_query, Meeting, Result, Segment,
    Source, Status, SEGMENT_COLUMNS,
};
use crate::whisperbuddy::{capture::Capture, local_context::Index, providers::Requests};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::HashSet;
use std::path::Path;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

pub(super) fn migrate(connection: &Connection) -> Result<()> {
    connection
        .execute_batch(
            "ALTER TABLE meetings ADD COLUMN previous_meeting_id TEXT REFERENCES meetings(id) ON DELETE SET NULL;
             ALTER TABLE meetings ADD COLUMN use_previous_context INTEGER NOT NULL DEFAULT 0 CHECK(use_previous_context IN (0, 1));
             ALTER TABLE meetings ADD COLUMN allow_previous_context_in_gemini INTEGER NOT NULL DEFAULT 0 CHECK(allow_previous_context_in_gemini IN (0, 1));
             CREATE INDEX meetings_previous_id ON meetings(previous_meeting_id);
             CREATE TABLE pending_meeting_deletions (id TEXT PRIMARY KEY);",
        )
        .map_err(db_error)
}

pub(super) fn migrate_series(connection: &Connection) -> Result<()> {
    connection.execute_batch(
        "ALTER TABLE meetings ADD COLUMN series_id TEXT;
         WITH RECURSIVE series(id, root_id) AS (
            SELECT child.id, child.id FROM meetings child
            WHERE NOT EXISTS (SELECT 1 FROM meetings parent WHERE parent.id=child.previous_meeting_id)
            UNION ALL
            SELECT child.id, series.root_id FROM meetings child
            JOIN series ON child.previous_meeting_id=series.id
         )
         UPDATE meetings SET series_id=(
            SELECT root_id FROM series WHERE series.id=meetings.id AND root_id<>meetings.id
         );",
    ).map_err(db_error)
}

pub(super) fn reuse_preparation(
    connection: &Connection,
    meeting: &mut Meeting,
    source_meeting_id: Option<&str>,
    documents: &[String],
    use_previous_context: bool,
    cloud: bool,
) -> Result<()> {
    let Some(source_id) = source_meeting_id else {
        if use_previous_context || cloud || !documents.is_empty() {
            return Err("Elige la reunión cuya preparación quieres reutilizar".into());
        }
        return Ok(());
    };
    let source = meeting_by_id(connection, source_id)?;
    let mut seen = HashSet::new();
    for document in documents.iter().filter(|id| seen.insert(id.as_str())) {
        let id = Uuid::new_v4().to_string();
        let copied = connection
            .execute(
                "INSERT INTO documents(id,meeting_id,name)
                 SELECT ?1,?2,name FROM documents WHERE id=?3 AND meeting_id=?4",
                params![id, meeting.id, document, source.id],
            )
            .map_err(db_error)?;
        if copied == 0 {
            return Err("Un PDF seleccionado ya no está en la reunión anterior".into());
        }
        connection
            .execute(
                "INSERT INTO pages(document_id,page,text,ocr)
                 SELECT ?1,page,text,ocr FROM pages WHERE document_id=?2",
                params![id, document],
            )
            .map_err(db_error)?;
    }
    // A series survives deletion of its original session. Previous context
    // retains its separate foreign key and authorization.
    meeting.series_id = Some(source.series_id.unwrap_or_else(|| source.id.clone()));
    meeting.previous_meeting_id = Some(source.id);
    meeting.use_previous_context = use_previous_context;
    meeting.allow_previous_context_in_gemini = use_previous_context && cloud;
    connection
        .execute(
            "UPDATE meetings SET previous_meeting_id=?2, use_previous_context=?3,
             allow_previous_context_in_gemini=?4, series_id=?5 WHERE id=?1",
            params![
                meeting.id,
                meeting.previous_meeting_id,
                meeting.use_previous_context,
                meeting.allow_previous_context_in_gemini,
                meeting.series_id,
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub(super) fn previous_meeting_id(current: &Meeting, cloud: bool) -> Option<&str> {
    current.previous_meeting_id.as_deref().filter(|id| {
        *id != current.id
            && current.use_previous_context
            && (!cloud || current.allow_previous_context_in_gemini)
    })
}

pub(in crate::whisperbuddy) fn authorized_previous_meeting(
    app: &AppHandle,
    meeting_id: &str,
    cloud: bool,
) -> Result<Option<String>> {
    let current = meeting_by_id(&connect(app)?, meeting_id)?;
    Ok(previous_meeting_id(&current, cloud).map(str::to_owned))
}

pub(super) fn previous_sources(
    connection: &Connection,
    current: &Meeting,
    query: &str,
    include_context: bool,
    cloud: bool,
) -> Result<Vec<Source>> {
    let Some(id) = previous_meeting_id(current, cloud) else {
        return Ok(Vec::new());
    };
    let origin = meeting_by_id(connection, id)?;
    let limit = if include_context { 4 } else { 25 };
    let expanded = context_query(query);
    let expression = if include_context {
        (!expanded.terms.is_empty()).then(|| expanded.expression())
    } else {
        phrase_query(query)
    };
    let mut sources = Vec::new();
    if let Some(expression) = expression {
        let mut matched = connection
            .prepare(&format!(
                "SELECT {SEGMENT_COLUMNS} FROM segment_fts JOIN segments s ON s.rowid=segment_fts.rowid
                 WHERE segment_fts MATCH ?1 AND s.meeting_id=?2 AND (?3=0 OR s.status<>'question')
                 ORDER BY bm25(segment_fts,1.0,2.0,0.2),s.start_ms LIMIT ?4"
            ))
            .map_err(db_error)?;
        let rows = matched
            .query_map(
                params![expression, origin.id, include_context, limit as i64],
                Segment::from_row,
            )
            .map_err(db_error)?;
        for row in rows {
            sources.push(prior_source(row.map_err(db_error)?, &origin));
        }
    }
    if include_context {
        sources.sort_by_key(|source| {
            let (topics, cues) = expanded.scores(source);
            let priority = matches!(source.status, Some(Status::Agreed | Status::Requirement));
            std::cmp::Reverse((topics, priority, cues))
        });
        sources.truncate(limit);
        // A generic follow-up should still find the latest explicitly reviewed decisions.
        if sources.len() < 2 {
            let mut recent = connection
                .prepare(&format!(
                    "SELECT {SEGMENT_COLUMNS} FROM segments s WHERE s.meeting_id=?1
                     AND s.status IN ('agreed','requirement','action','proposed')
                     ORDER BY s.start_ms DESC,s.rowid DESC LIMIT 2"
                ))
                .map_err(db_error)?;
            let rows = recent
                .query_map([&origin.id], Segment::from_row)
                .map_err(db_error)?;
            for row in rows {
                let source = prior_source(row.map_err(db_error)?, &origin);
                if !sources.iter().any(|hit| hit.id == source.id) {
                    sources.push(source);
                }
            }
        }
    }
    sources.truncate(limit);
    Ok(sources)
}

pub(super) fn prior_source(segment: Segment, origin: &Meeting) -> Source {
    let mut source = segment.source();
    source.meeting_id = Some(origin.id.clone());
    source.meeting_title = Some(origin.title.clone());
    source
}

/// Serializes work that can create meeting-owned files or grants with meeting deletion.
pub(in crate::whisperbuddy) fn with_meeting_write<T>(
    app: &AppHandle,
    meeting_id: &str,
    write: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let mut connection = connect(app)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    meeting_by_id(&tx, meeting_id)?;
    let result = write()?;
    tx.commit().map_err(db_error)?;
    Ok(result)
}

pub(super) async fn delete_meeting(app: AppHandle, meeting_id: String) -> Result<()> {
    Uuid::parse_str(&meeting_id).map_err(|_| "Identificador de reunión no válido")?;
    let handle = app.clone();
    let id = meeting_id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        handle.state::<Capture>().with_inactive_meeting(&id, || {
            let mut connection = connect(&handle)?;
            record_deletion(&mut connection, &id)?;
            Ok(())
        })
    })
    .await
    .map_err(|_| "No se pudo borrar la reunión")??;

    app.state::<Requests>().forget_meeting(&meeting_id).await;
    tauri::async_runtime::spawn_blocking(move || finish_deletion(&app, &meeting_id))
        .await
        .map_err(|_| {
            "La reunión ya se borró del historial. Sus archivos se limpiarán al abrir la app."
        })?
        .map_err(|error| {
            log::warn!("WhisperBuddy pending deletion: {error}");
            "La reunión ya se borró del historial. Sus archivos se limpiarán al abrir la app."
                .into()
        })
}

pub(super) fn record_deletion(connection: &mut Connection, id: &str) -> Result<()> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    // A retry must also finish a previously committed cleanup.
    let exists = tx
        .query_row(
            "SELECT 1 FROM pending_meeting_deletions WHERE id=?1",
            [id],
            |_| Ok(()),
        )
        .optional()
        .map_err(db_error)?
        .is_some();
    if !exists {
        tx.execute(
            "UPDATE meetings SET previous_meeting_id=NULL, use_previous_context=0,
             allow_previous_context_in_gemini=0 WHERE previous_meeting_id=?1",
            [id],
        )
        .map_err(db_error)?;
        if tx
            .execute("DELETE FROM meetings WHERE id=?1", [id])
            .map_err(db_error)?
            == 0
        {
            return Err("No se encuentra la reunión".into());
        }
        tx.execute(
            "INSERT INTO pending_meeting_deletions(id) VALUES (?1)",
            [id],
        )
        .map_err(db_error)?;
    }
    tx.commit().map_err(db_error)
}

fn finish_deletion(app: &AppHandle, id: &str) -> Result<()> {
    Uuid::parse_str(id).map_err(|_| "Identificador de reunión no válido")?;
    app.state::<Index>().revoke_meeting(id)?;
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    remove_meeting_files(&app_data, id)?;
    connect(app)?
        .execute("DELETE FROM pending_meeting_deletions WHERE id=?1", [id])
        .map_err(db_error)?;
    Ok(())
}

pub(super) fn remove_meeting_files(app_data: &Path, id: &str) -> Result<()> {
    Uuid::parse_str(id).map_err(|_| "Identificador de reunión no válido")?;
    for folder in ["meeting-files", "recordings"] {
        let base = app_data.join(folder);
        match std::fs::symlink_metadata(&base) {
            Ok(metadata) if !metadata.is_dir() => {
                return Err(format!(
                    "La carpeta {folder} no es un directorio de WhisperBuddy"
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
            Ok(_) => {}
        }
        match std::fs::remove_dir_all(base.join(id)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

pub fn resume_pending_deletions(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ids = (|| -> Result<Vec<String>> {
            let connection = connect(&app)?;
            let mut stmt = connection
                .prepare("SELECT id FROM pending_meeting_deletions")
                .map_err(db_error)?;
            let rows = stmt.query_map([], |row| row.get(0)).map_err(db_error)?;
            rows.collect::<rusqlite::Result<_>>().map_err(db_error)
        })();
        match ids {
            Ok(ids) => {
                for id in ids {
                    if let Err(error) = finish_deletion(&app, &id) {
                        log::warn!("WhisperBuddy pending deletion: {error}");
                    }
                }
            }
            Err(error) => log::warn!("WhisperBuddy pending deletions: {error}"),
        }
    });
}
