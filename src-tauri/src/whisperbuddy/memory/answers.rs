use super::{
    connect, db_error, find_meeting, lifecycle, local_scope, meeting_by_id, validate_id, Meeting,
    Result, Segment, Source, SourceKind, SEGMENT_COLUMNS,
};
use crate::whisperbuddy::{local_context::Index, providers::Answer};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine as _};
use std::collections::HashMap;
use tauri::AppHandle;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAnswer {
    pub id: String,
    pub question: String,
    pub created_at: String,
    pub automatic: bool,
    pub focus_segment_id: Option<String>,
    pub source_changed: bool,
    pub review_pinned: bool,
    pub answer: Answer,
}

pub(super) fn migrate(connection: &Connection) -> Result<()> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS meeting_answers (
                meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
                id TEXT NOT NULL,
                created_at TEXT NOT NULL,
                question TEXT NOT NULL,
                automatic INTEGER NOT NULL CHECK(automatic IN (0,1)),
                focus_segment_id TEXT,
                payload TEXT NOT NULL,
                PRIMARY KEY(meeting_id,id)
            );
            CREATE INDEX IF NOT EXISTS meeting_answers_timeline
                ON meeting_answers(meeting_id,created_at DESC);",
        )
        .map_err(db_error)
}

pub(in crate::whisperbuddy) fn save_answer(
    app: &AppHandle,
    meeting_id: &str,
    saved: &SavedAnswer,
) -> Result<()> {
    save(&connect(app)?, meeting_id, saved)
}

pub(in crate::whisperbuddy) fn unanswered_retry_origin(
    app: &AppHandle,
    meeting_id: &str,
    id: &str,
    question: &str,
    focus_segment_id: Option<&str>,
) -> Result<bool> {
    has_unanswered_retry_origin(&connect(app)?, meeting_id, id, question, focus_segment_id)
}

fn has_unanswered_retry_origin(
    connection: &Connection,
    meeting_id: &str,
    id: &str,
    question: &str,
    focus_segment_id: Option<&str>,
) -> Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM meeting_answers
         WHERE meeting_id=?1 AND id=?2 AND question=?3 AND focus_segment_id IS ?4
           AND automatic=1 AND json_extract(payload,'$.automaticOutcome')='unanswered')",
        params![meeting_id, id, question, focus_segment_id],
        |row| row.get(0),
    ).map_err(db_error)
}

// Keep only a digest of what the answer actually saw. Re-reading the segment at save
// time could miss an edit made while the provider was working. No transcript copy is kept.
fn transcript_revision(source: &Source) -> String {
    let serialized = serde_json::to_vec(&(
        &source.text,
        &source.speaker,
        source.status,
        source.verified,
        &source.summary,
        source.start_ms,
    ))
    .expect("serializable transcript fields");
    STANDARD_NO_PAD.encode(Sha256::digest(serialized))
}

fn save(connection: &Connection, meeting_id: &str, saved: &SavedAnswer) -> Result<()> {
    validate_id(&saved.id).map_err(|_| "Identificador de respuesta no válido")?;
    let mut answer = saved.answer.clone();
    let revisions: Vec<_> = answer.sources.iter()
        .filter(|source| source.kind == SourceKind::Transcript)
        .map(transcript_revision).collect();
    let revisions = serde_json::to_string(&revisions).map_err(|_| "No se pudo guardar la revisión")?;
    for source in &mut answer.sources {
        // Keep the original reference and revision for the link. Content always
        // comes from its authorized source when reading or opening the citation.
        source.text.clear();
        source.summary = None;
    }
    let payload = serde_json::to_string(&answer).map_err(|_| "No se pudo guardar la respuesta")?;
    connection
        .execute(
            "INSERT INTO meeting_answers(meeting_id,id,created_at,question,automatic,focus_segment_id,payload,source_revisions)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(meeting_id,id) DO NOTHING",
            params![meeting_id, saved.id, saved.created_at, saved.question, saved.automatic,
                saved.focus_segment_id, payload, revisions],
        )
        .map_err(db_error)?;
    Ok(())
}

// Keep the bookmark with the local answer. It is not a transcript turn and
// must never enter retrieval, exports, or generated requirements.
pub(super) fn pin(
    connection: &Connection,
    meeting_id: &str,
    answer_id: &str,
    pinned: bool,
) -> Result<()> {
    let updated = connection.execute(
        "UPDATE meeting_answers SET payload=json_set(payload,'$.reviewPinned',?3)
         WHERE meeting_id=?1 AND id=?2 AND length(trim(json_extract(payload,'$.text')))>0",
        params![meeting_id, answer_id, pinned],
    ).map_err(db_error)?;
    if updated != 1 {
        return Err(super::tr("No se encuentra la respuesta", "Answer not found").into());
    }
    Ok(())
}

pub(super) fn load_authorized(
    connection: &mut Connection,
    index: Option<&Index>,
    meeting_id: &str,
) -> Result<Vec<SavedAnswer>> {
    let transaction = connection.transaction().map_err(db_error)?;
    let meeting = meeting_by_id(&transaction, meeting_id)?;
    let previous = lifecycle::previous_meeting_id(&meeting, false)
        .map(|id| find_meeting(&transaction, id))
        .transpose()?
        .flatten();
    let scope = local_scope(&meeting);
    let mut grants = HashMap::new();
    let mut history = Vec::new();
    {
        let mut statement = transaction
            .prepare(
                "SELECT id,question,created_at,automatic,focus_segment_id,payload,source_revisions,
                        coalesce(json_extract(payload,'$.reviewPinned'),0)
                 FROM meeting_answers WHERE meeting_id=?1 ORDER BY created_at DESC,rowid DESC",
            )
            .map_err(db_error)?;
        let mut rows = statement.query([meeting_id]).map_err(db_error)?;
        while let Some(row) = rows.next().map_err(db_error)? {
            let payload: String = row.get(5).map_err(db_error)?;
            let mut answer: Answer = serde_json::from_str(&payload)
                .map_err(|_| "No se pudo leer una respuesta guardada")?;
            answer.restore_legacy_citation_numbers();
            let had_citations = !answer.sources.is_empty();
            let revisions: Option<String> = row.get(6).map_err(db_error)?;
            let mut revisions = revisions.as_deref()
                .and_then(|value| serde_json::from_str::<Vec<String>>(value).ok())
                .unwrap_or_default().into_iter();
            let mut source_changed = false;
            let mut available = Vec::new();
            for source in std::mem::take(&mut answer.sources) {
                match source.kind {
                    SourceKind::Transcript => {
                        let revision = revisions.next();
                        if let Some((source, edited)) =
                            transcript(&transaction, &meeting, previous.as_ref(), source)?
                        {
                            // Legacy answers lack a hash. Only flag those bound to an edited turn.
                            source_changed |= revision.map_or(edited, |saved| saved != transcript_revision(&source));
                            available.push(source);
                        } else {
                            source_changed = true;
                        }
                    }
                    SourceKind::Pdf => {
                        if let Some(source) = document(&transaction, &meeting, source)? {
                            available.push(source);
                        }
                    }
                    SourceKind::Screenshot => {
                        if let Some(source) = super::screenshots::restore(&transaction, meeting_id, source)? {
                            available.push(source);
                        }
                    }
                    SourceKind::Obsidian | SourceKind::Git => {
                        if source.local.as_ref().is_some_and(|citation| {
                            *grants.entry(citation.source_id.clone()).or_insert_with(|| {
                                index.is_some_and(|index| {
                                    index
                                        .authorized(
                                            scope,
                                            std::slice::from_ref(&citation.source_id),
                                            false,
                                        )
                                        .unwrap_or(false)
                                })
                            })
                        }) {
                            available.push(source);
                        }
                    }
                }
            }
            answer.restore_sources(available, had_citations);
            history.push(SavedAnswer {
                id: row.get(0).map_err(db_error)?,
                question: row.get(1).map_err(db_error)?,
                created_at: row.get(2).map_err(db_error)?,
                automatic: row.get(3).map_err(db_error)?,
                focus_segment_id: row.get(4).map_err(db_error)?,
                source_changed,
                review_pinned: row.get(7).map_err(db_error)?,
                answer,
            });
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(history)
}

fn transcript(
    connection: &Connection,
    meeting: &Meeting,
    previous: Option<&Meeting>,
    source: Source,
) -> Result<Option<(Source, bool)>> {
    let origin = match source.meeting_id.as_deref() {
        None => meeting,
        Some(id) if id == meeting.id => meeting,
        Some(id) => match previous.filter(|prior| prior.id == id) {
            Some(prior) => prior,
            None => return Ok(None),
        },
    };
    let segment = connection
        .prepare_cached(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segments s WHERE s.meeting_id=?1 AND s.id=?2"
        ))
        .map_err(db_error)?
        .query_row(params![origin.id, source.id], Segment::from_row)
        .optional()
        .map_err(db_error)?;
    Ok(segment.map(|segment| {
        let edited = segment.capture.text != segment.original_text
            || segment.capture.speaker != source.speaker
            || Some(segment.status) != source.status;
        let mut current = if origin.id == meeting.id {
            segment.source()
        } else {
            lifecycle::prior_source(segment, origin)
        };
        current.citation_number = source.citation_number;
        (current, edited)
    }))
}

fn document(
    connection: &Connection,
    meeting: &Meeting,
    mut source: Source,
) -> Result<Option<Source>> {
    let (Some(id), Some(page)) = (&source.document_id, source.page) else {
        return Ok(None);
    };
    let name = connection
        .prepare_cached(
            "SELECT d.name FROM accessible_documents d JOIN pages p ON p.document_id=d.id
             WHERE d.id=?1 AND p.page=?2 AND d.target_id=?3",
        )
        .map_err(db_error)?
        .query_row(
            params![id, page, meeting.id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    Ok(name.map(|name| {
        source.document_name = Some(name);
        source
    }))
}

#[cfg(test)]
mod tests;
