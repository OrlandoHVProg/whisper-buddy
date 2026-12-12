//! Follow-up reminders are local links, never copied into a brief or an assistant prompt.
use super::{connect, db_error, tr, Connection, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS agenda_items(
            destination TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            origin TEXT NOT NULL,
            segment TEXT NOT NULL,
            PRIMARY KEY(destination,origin,segment),
            FOREIGN KEY(origin,segment) REFERENCES segments(meeting_id,id) ON DELETE CASCADE
         );
         CREATE INDEX IF NOT EXISTS agenda_origin ON agenda_items(origin,segment);
         CREATE TABLE IF NOT EXISTS closed_reminders(
            origin TEXT NOT NULL,
            segment TEXT NOT NULL,
            PRIMARY KEY(origin,segment),
            FOREIGN KEY(origin,segment) REFERENCES segments(meeting_id,id) ON DELETE CASCADE
         );",
    )
    .map_err(db_error)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    meeting_id: String,
    segment_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    meeting_id: String,
    segment_id: String,
    title: String,
    created_at: String,
    start_ms: i64,
    text: String,
    status: String,
    reviewed: bool,
    closed: bool,
}

// Check both the series and the profile at write and read time. Neither title nor
// a calendar match alone is authority to show text from another session.
const SERIES: &str = "FROM meetings target JOIN meetings m
    ON target.profile=m.profile AND coalesce(target.series_id,target.id)=coalesce(m.series_id,m.id)
    JOIN segments s ON s.meeting_id=m.id
    LEFT JOIN closed_reminders c ON c.origin=m.id AND c.segment=s.id
    WHERE target.id=?1 AND s.status IN ('question','proposed','action')";

pub(super) fn attach(db: &Connection, target: &str, references: &[Reference]) -> Result<()> {
    if references.is_empty() {
        return Ok(());
    }
    let mut statement = db
        .prepare(&format!(
            "INSERT INTO agenda_items(destination,origin,segment)
        SELECT ?1,m.id,s.id {SERIES} AND m.id=?2 AND s.id=?3 AND m.id<>?1 AND c.origin IS NULL"
        ))
        .map_err(db_error)?;
    for item in references {
        if statement
            .execute(params![target, item.meeting_id, item.segment_id])
            .map_err(db_error)?
            != 1
        {
            return Err(tr(
                "El pendiente ya no está disponible en esta serie. Revisa la selección.",
                "This follow-up is no longer available in this series. Check your selection.",
            )
            .into());
        }
    }
    Ok(())
}

fn reminders(db: &Connection, id: &str, selected: bool) -> Result<Vec<Reminder>> {
    let mut statement=db.prepare(&format!(
        "SELECT m.id,s.id,m.title,m.created_at,s.start_ms,s.text,s.status,s.reviewed AND NOT s.legacy_review,c.origin IS NOT NULL
         {SERIES} AND (NOT ?2 OR EXISTS(SELECT 1 FROM agenda_items a
            WHERE a.destination=?1 AND a.origin=m.id AND a.segment=s.id))
         ORDER BY c.origin IS NOT NULL, m.created_at DESC, m.id, s.start_ms, s.rowid"
    )).map_err(db_error)?;
    let rows = statement
        .query_map(params![id, selected], |r| {
            Ok(Reminder {
                meeting_id: r.get(0)?,
                segment_id: r.get(1)?,
                title: r.get(2)?,
                created_at: r.get(3)?,
                start_ms: r.get(4)?,
                text: r.get(5)?,
                status: r.get(6)?,
                reviewed: r.get(7)?,
                closed: r.get(8)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub fn wb_series_agenda(
    app: AppHandle,
    meeting_id: String,
    selected: bool,
) -> Result<Vec<Reminder>> {
    reminders(&connect(&app)?, &meeting_id, selected)
}

fn set_closed(db: &Connection, reference: &Reference, closed: bool) -> Result<()> {
    let sql = if closed {
        "INSERT OR IGNORE INTO closed_reminders(origin,segment)
         SELECT meeting_id,id FROM segments WHERE meeting_id=?1 AND id=?2 AND status IN ('question','proposed','action')"
    } else {
        "DELETE FROM closed_reminders WHERE origin=?1 AND segment=?2"
    };
    db.execute(sql, params![reference.meeting_id, reference.segment_id])
        .map_err(db_error)?;
    Ok(())
}

#[tauri::command]
pub fn wb_close_reminder(app: AppHandle, reference: Reference, closed: bool) -> Result<()> {
    set_closed(&connect(&app)?, &reference, closed)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    meeting_id: String,
    open: i64,
    unverified: i64,
    decisions: i64,
}

fn counts(db: &Connection) -> Result<Vec<Counts>> {
    let mut stmt = db
        .prepare(
            "SELECT s.meeting_id,
         sum(s.status IN ('question','proposed','action') AND c.origin IS NULL),
         sum(k.segment_id IS NOT NULL OR (s.status<>'unreviewed' AND (s.reviewed=0 OR s.legacy_review=1))),
         sum(s.status IN ('agreed','requirement') AND s.reviewed=1 AND s.legacy_review=0)
         FROM segments s LEFT JOIN closed_reminders c ON c.origin=s.meeting_id AND c.segment=s.id
         LEFT JOIN marked_turns k ON k.meeting_id=s.meeting_id AND k.segment_id=s.id
         WHERE s.status<>'unreviewed' OR k.segment_id IS NOT NULL GROUP BY s.meeting_id",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Counts {
                meeting_id: r.get(0)?,
                open: r.get(1)?,
                unverified: r.get(2)?,
                decisions: r.get(3)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub async fn wb_library_counts(app: AppHandle) -> Result<Vec<Counts>> {
    tauri::async_runtime::spawn_blocking(move || counts(&connect(&app)?))
        .await
        .map_err(|_| {
            tr(
                "No se pudo leer el índice de reuniones",
                "Could not read the meeting index",
            )
            .to_string()
        })?
}

#[cfg(test)]
mod tests {
    use super::super::{create_meeting, init, lifecycle, Profile, TranscriptionLanguage};
    use super::*;
    #[test]
    fn reminders_link_only_inside_series_follow_edits_and_cascade_on_delete() {
        let mut db = Connection::open_in_memory().unwrap();
        init(&mut db).unwrap();
        let create = || {
            create_meeting(
                &db,
                "Demo".into(),
                Profile::Meeting,
                None,
                None,
                TranscriptionLanguage::Auto,
            )
            .unwrap()
        };
        let a = create();
        let mut b = create();
        let c = create();
        lifecycle::reuse_preparation(&db, &mut b, Some(&a.id), &[], false, false).unwrap();
        db.execute(
            "INSERT INTO segments(meeting_id,id,start_ms,end_ms,channel,text,original_text,status)
            VALUES(?1,'s',1,2,'system','When?','When?','question')",
            [&a.id],
        )
        .unwrap();
        let refs = [Reference {
            meeting_id: a.id.clone(),
            segment_id: "s".into(),
        }];
        assert!(attach(&db, &c.id, &refs).is_err());
        assert_eq!(reminders(&db, &a.id, false).unwrap().len(), 1);
        assert!(reminders(&db, &b.id, true).unwrap().is_empty());
        attach(&db, &b.id, &refs).unwrap();
        assert!(
            !b.use_previous_context && !b.allow_previous_context_in_gemini && b.brief.is_none()
        );
        db.execute(
            "UPDATE segments SET text='How long?' WHERE meeting_id=?1",
            [&a.id],
        )
        .unwrap();
        assert_eq!(reminders(&db, &b.id, true).unwrap()[0].text, "How long?");
        assert_eq!(counts(&db).unwrap()[0].open, 1);
        set_closed(&db, &refs[0], true).unwrap();
        assert!(reminders(&db, &b.id, true).unwrap()[0].closed);
        assert_eq!(counts(&db).unwrap()[0].open, 0);
        set_closed(&db, &refs[0], false).unwrap();
        assert!(!reminders(&db, &b.id, true).unwrap()[0].closed);
        db.execute(
            "UPDATE meetings SET profile='interview' WHERE id=?1",
            [&b.id],
        )
        .unwrap();
        assert!(reminders(&db, &b.id, true).unwrap().is_empty());
        db.execute("DELETE FROM meetings WHERE id=?1", [&a.id])
            .unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM agenda_items", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
