use crate::whisperbuddy::localization::tr;
use super::{
    connect, context_query, db_error, meeting_by_id, phrase_query, Meeting, Result, Segment,
    Source, SEGMENT_COLUMNS,
};
use crate::whisperbuddy::{capture::Capture, local_context::Index, providers::Requests};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use std::collections::HashMap;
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

pub(super) fn migrate_calendar(connection: &Connection) -> Result<()> {
    connection.execute_batch(
        "ALTER TABLE meetings ADD COLUMN series_title TEXT;
         ALTER TABLE meetings ADD COLUMN calendar_series TEXT;
         ALTER TABLE meetings ADD COLUMN calendar_occurrence TEXT;
         CREATE UNIQUE INDEX meetings_calendar_occurrence ON meetings(calendar_occurrence)
             WHERE calendar_occurrence IS NOT NULL;
         CREATE INDEX meetings_calendar_series ON meetings(calendar_series)
             WHERE calendar_series IS NOT NULL;
         UPDATE meetings SET series_title=COALESCE(
            (SELECT title FROM meetings origin WHERE origin.id=meetings.series_id),
            (SELECT title FROM meetings peer WHERE peer.series_id=meetings.series_id
             ORDER BY peer.created_at, peer.id LIMIT 1)
         ) WHERE series_id IS NOT NULL;",
    ).map_err(db_error)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CalendarIdentity {
    title: String,
    occurrence_key: String,
    series_key: Option<String>,
}

pub(super) fn link_calendar_occurrence(connection: &Connection, meeting: &mut Meeting) -> Result<()> {
    let Some(event) = meeting.calendar_event.as_deref().and_then(|event| serde_json::from_str::<CalendarIdentity>(event).ok()) else {
        return Ok(());
    };
    let valid_key = |key: &str| !key.trim().is_empty() && key.len() <= 4096;
    if !valid_key(&event.occurrence_key) || event.series_key.as_deref().is_some_and(|key| !valid_key(key)) {
        return Err(tr("Identificador de Calendario inválido", "Invalid Calendar identifier").into());
    }
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM meetings WHERE calendar_occurrence=?1)",
        [&event.occurrence_key],
        |row| row.get(0),
    ).map_err(db_error)?;
    if exists {
        return Err(tr("Ya hay una sesión para este evento. Ábrela desde Calendario", "A session already exists for this event. Open it from Calendar").into());
    }
    if let Some(key) = &event.series_key {
        let group = connection.query_row(
            "SELECT series_id, series_title FROM meetings WHERE calendar_series=?1
             ORDER BY created_at, id LIMIT 1",
            [key],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        ).optional().map_err(db_error)?;
        if let Some((id, title)) = group {
            meeting.series_id = Some(id);
            meeting.series_title = Some(title);
        } else {
            let group_is_linked: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM meetings WHERE series_id=?1 AND calendar_series IS NOT NULL)",
                [&meeting.series_id],
                |row| row.get(0),
            ).map_err(db_error)?;
            // Explicitly reusing a formerly manual group can link it to a recurrence once.
            if meeting.series_id.is_none() || group_is_linked {
                meeting.series_id = Some(Uuid::new_v4().to_string());
                meeting.series_title = super::clean(event.title).or_else(|| Some(meeting.title.clone()));
            }
        }
    }
    meeting.calendar_series = event.series_key;
    meeting.calendar_occurrence = Some(event.occurrence_key);
    connection.execute(
        "UPDATE meetings SET series_id=?2,series_title=?3,calendar_series=?4,calendar_occurrence=?5 WHERE id=?1",
        params![meeting.id, meeting.series_id, meeting.series_title, meeting.calendar_series, meeting.calendar_occurrence],
    ).map_err(db_error)?;
    Ok(())
}

pub(super) fn reuse_preparation(
    connection: &Connection,
    meeting: &mut Meeting,
    source_meeting_id: Option<&str>,
    documents: &[String],
    use_previous_context: bool,
    cloud: bool,
) -> Result<HashMap<String, String>> {
    let mut copies = HashMap::new();
    let Some(source_id) = source_meeting_id else {
        if use_previous_context || cloud || !documents.is_empty() {
            return Err(tr("Elige la reunión cuya preparación quieres reutilizar", "Choose the meeting whose setup you want to reuse").into());
        }
        return Ok(copies);
    };
    let source = meeting_by_id(connection, source_id)?;
    for document in documents {
        if copies.contains_key(document) {
            continue;
        }
        let id = Uuid::new_v4().to_string();
        let copied = connection
            .execute(
                "INSERT INTO documents(id,meeting_id,name)
                 SELECT ?1,?2,name FROM documents WHERE id=?3 AND meeting_id=?4",
                params![id, meeting.id, document, source.id],
            )
            .map_err(db_error)?;
        if copied == 0 {
            return Err(tr("Un PDF seleccionado ya no está en la reunión anterior", "A selected PDF is no longer in the previous meeting").into());
        }
        connection
            .execute(
                "INSERT INTO pages(document_id,page,text,ocr)
                 SELECT ?1,page,text,ocr FROM pages WHERE document_id=?2",
                params![id, document],
            )
            .map_err(db_error)?;
        copies.insert(document.clone(), id);
    }
    // A series survives deletion of its original session. Previous context
    // retains its separate foreign key and authorization.
    meeting.series_id = Some(source.series_id.unwrap_or_else(|| source.id.clone()));
    meeting.series_title = Some(source.series_title.unwrap_or(source.title));
    meeting.previous_meeting_id = Some(source.id);
    meeting.use_previous_context = use_previous_context;
    meeting.allow_previous_context_in_gemini = use_previous_context && cloud;
    connection
        .execute(
            "UPDATE meetings SET previous_meeting_id=?2, use_previous_context=?3,
             allow_previous_context_in_gemini=?4, series_id=?5, series_title=?6 WHERE id=?1",
            params![
                meeting.id,
                meeting.previous_meeting_id,
                meeting.use_previous_context,
                meeting.allow_previous_context_in_gemini,
                meeting.series_id,
                meeting.series_title,
            ],
        )
        .map_err(db_error)?;
    Ok(copies)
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
            let priority = source.decision_priority();
            std::cmp::Reverse((topics, priority, cues))
        });
        if !expanded.terms.is_empty() {
            let mut turns = previous_turns(connection, current, cloud)?;
            turns.retain(|turn| turn.status != Some(super::Status::Question));
            if let Some(order) = super::turn_order(query, turns, &mut sources) {
                sources.sort_by_key(|source| order.get(&source.id).copied().unwrap_or(usize::MAX));
            }
        }
        sources.truncate(limit);
        // A generic follow-up should still find the latest explicitly reviewed decisions.
        if sources.len() < 2 {
            for segment in super::decision_fallback(connection, &origin.id, None, &sources)? {
                sources.push(prior_source(segment, &origin));
            }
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

/// Every turn of the previous session, in order.
pub(super) fn previous_turns(connection: &Connection, current: &Meeting, cloud: bool) -> Result<Vec<Source>> {
    let Some(id) = previous_meeting_id(current, cloud) else {
        return Ok(Vec::new());
    };
    let origin = meeting_by_id(connection, id)?;
    connection
        .prepare(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segments s
             WHERE s.meeting_id=?1 ORDER BY s.start_ms,s.rowid"
        ))
        .map_err(db_error)?
        .query_map([&origin.id], Segment::from_row)
        .map_err(db_error)?
        .map(|row| row.map(|segment| prior_source(segment, &origin)))
        .collect::<rusqlite::Result<_>>()
        .map_err(db_error)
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
    Uuid::parse_str(&meeting_id).map_err(|_| tr("Identificador de reunión no válido", "Invalid meeting identifier"))?;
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
    .map_err(|_| tr("No se pudo borrar la reunión", "Could not delete the meeting"))??;

    app.state::<Requests>().forget_meeting(&meeting_id).await;
    tauri::async_runtime::spawn_blocking(move || finish_deletion(&app, &meeting_id))
        .await
        .map_err(|_| {
            tr("La reunión ya se borró del historial. Sus archivos se limpiarán al abrir la app.", "The meeting was removed from history. Its files will be cleaned up when the app opens.")
        })?
        .map_err(|error| {
            log::warn!("WhisperBuddy pending deletion: {error}");
            tr("La reunión ya se borró del historial. Sus archivos se limpiarán al abrir la app.", "The meeting was removed from history. Its files will be cleaned up when the app opens.")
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
            return Err(tr("No se encuentra la reunión", "Meeting not found").into());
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
    Uuid::parse_str(id).map_err(|_| tr("Identificador de reunión no válido", "Invalid meeting identifier"))?;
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
    Uuid::parse_str(id).map_err(|_| tr("Identificador de reunión no válido", "Invalid meeting identifier"))?;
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

#[cfg(test)]
mod calendar_tests {
    use super::*;
    use crate::whisperbuddy::memory::{create_meeting, init, Profile, TranscriptionLanguage};

    fn create_linked(
        connection: &mut Connection,
        title: &str,
        occurrence: &str,
        series: &str,
        previous: Option<&str>,
    ) -> Result<Meeting> {
        let tx = connection.transaction().map_err(db_error)?;
        let calendar_event = serde_json::json!({"title": "Diaria", "occurrenceKey": occurrence, "seriesKey": series});
        let mut meeting = create_meeting(
            &tx,
            title.into(),
            Profile::Meeting,
            Some(calendar_event.to_string()),
            None,
            TranscriptionLanguage::default(),
        )?;
        reuse_preparation(&tx, &mut meeting, previous, &[], false, false)?;
        link_calendar_occurrence(&tx, &mut meeting)?;
        tx.commit().map_err(db_error)?;
        Ok(meeting)
    }

    #[test]
    fn recurring_calendar_link_is_unique_per_occurrence_and_groups_by_identity() {
        let mut connection = Connection::open_in_memory().unwrap();
        init(&mut connection).unwrap();
        let first = create_linked(&mut connection, "Título editado", "a/1", "a", None).unwrap();
        let second = create_linked(&mut connection, "Diaria", "a/2", "a", Some(&first.id)).unwrap();
        let other = create_linked(&mut connection, "Diaria", "b/1", "b", Some(&first.id)).unwrap();
        assert_eq!(first.series_id, second.series_id);
        assert_ne!(first.series_id, other.series_id);
        assert_eq!(second.series_title.as_deref(), Some("Diaria"));
        assert_eq!(second.previous_meeting_id.as_deref(), Some(first.id.as_str()));
        assert!(!second.use_previous_context);
        assert!(!second.allow_previous_context_in_gemini);
        assert!(create_linked(&mut connection, "Cambio horario", "a/1", "a", None).is_err());
        let count = connection.query_row("SELECT count(*) FROM meetings", [], |row| row.get::<_, i64>(0)).unwrap();
        assert_eq!(count, 3);

        connection.execute("DELETE FROM meetings WHERE id=?1", [&first.id]).unwrap();
        let survivor = meeting_by_id(&connection, &second.id).unwrap();
        assert_eq!(survivor.series_title.as_deref(), Some("Diaria"));
        assert_eq!(survivor.calendar_occurrence.as_deref(), Some("a/2"));
        assert!(survivor.previous_meeting_id.is_none());
    }
}
