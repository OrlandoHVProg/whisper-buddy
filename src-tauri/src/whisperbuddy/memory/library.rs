//! Local library navigation. These commands do not call the assistant, load documents,
//! or add conversations to a session's question context.
use super::{connect, db_error, phrase_query, tr, Connection, Result};
use rusqlite::params;
use serde::Serialize;
use tauri::AppHandle;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS marked_turns (
         meeting_id TEXT NOT NULL, segment_id TEXT NOT NULL,
         PRIMARY KEY(meeting_id,segment_id),
         FOREIGN KEY(meeting_id,segment_id) REFERENCES segments(meeting_id,id) ON DELETE CASCADE
         );",
    )
    .map_err(db_error)
}

fn mark(db: &Connection, meeting: &str, segment: &str, marked: bool) -> Result<()> {
    let sql = if marked {
        "INSERT INTO marked_turns(meeting_id,segment_id) VALUES(?1,?2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM marked_turns WHERE meeting_id=?1 AND segment_id=?2"
    };
    db.execute(sql, params![meeting, segment])
        .map_err(db_error)?;
    Ok(())
}

#[tauri::command]
pub fn wb_mark_turn(
    app: AppHandle,
    meeting_id: String,
    segment_id: String,
    marked: bool,
) -> Result<()> {
    mark(&connect(&app)?, &meeting_id, &segment_id, marked)
}

fn marks(db: &Connection, id: &str) -> Result<Vec<String>> {
    let mut statement = db
        .prepare("SELECT segment_id FROM marked_turns WHERE meeting_id=?1 ORDER BY rowid")
        .map_err(db_error)?;
    let rows = statement.query_map([id], |r| r.get(0)).map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub fn wb_marked_turns(app: AppHandle, meeting_id: String) -> Result<Vec<String>> {
    marks(&connect(&app)?, &meeting_id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    meeting_id: String,
    segment_id: String,
    start_ms: i64,
    text: String,
    confirmed: bool,
    topic: Option<String>,
}

fn search(
    db: &Connection,
    query: &str,
    series: Option<&str>,
    decisions: bool,
) -> Result<Vec<Evidence>> {
    let Some(phrase) = phrase_query(query) else {
        return Ok(vec![]);
    };
    let mut statement=db.prepare(
        "SELECT s.meeting_id,s.id,s.start_ms,snippet(segment_fts,-1,'','',' … ',32),
         s.reviewed AND NOT s.legacy_review AND s.status IN ('agreed','requirement') AS confirmed,s.review_topic
         FROM segment_fts JOIN segments s ON s.rowid=segment_fts.rowid JOIN meetings m ON s.meeting_id=m.id
         WHERE segment_fts MATCH ?1 AND (?2 IS NULL OR coalesce(m.series_id,m.id)=?2)
         AND (NOT ?3 OR confirmed)
         ORDER BY bm25(segment_fts,1,2,0.2), m.created_at DESC, s.start_ms LIMIT 60"
    ).map_err(db_error)?;
    let rows = statement
        .query_map(params![phrase, series, decisions], |r| {
            Ok(Evidence {
                meeting_id: r.get(0)?,
                segment_id: r.get(1)?,
                start_ms: r.get(2)?,
                text: r.get(3)?,
                confirmed: r.get(4)?,
                topic: r.get(5)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub async fn wb_library_search(
    app: AppHandle,
    query: String,
    series: Option<String>,
    decisions: bool,
) -> Result<Vec<Evidence>> {
    tauri::async_runtime::spawn_blocking(move || {
        search(&connect(&app)?, &query, series.as_deref(), decisions)
    })
    .await
    .map_err(|_| tr("Se interrumpió la búsqueda", "Search was interrupted").to_string())?
}

#[cfg(test)]
mod tests {
    use super::super::{create_meeting, init, Profile, TranscriptionLanguage};
    use super::*;
    #[test]
    fn search_keeps_inferences_out_of_decisions_and_marks_are_private_and_reversible() {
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
        let b = create();
        for m in [&a, &b] {
            db.execute("INSERT INTO segments(meeting_id,id,start_ms,end_ms,channel,text,original_text,status,reviewed)
                VALUES(?1,'s',1,2,'system','Retención 30 días','Retención 30 días','agreed',?2)",params![m.id,m.id==a.id]).unwrap();
        }
        assert_eq!(search(&db, "retencion", None, false).unwrap().len(), 2);
        let confirmed = search(&db, "retención", None, true).unwrap();
        assert_eq!(confirmed.len(), 1);
        assert_eq!(confirmed[0].meeting_id, a.id);
        assert!(search(&db, "retención", Some(&b.id), true)
            .unwrap()
            .is_empty());
        assert_eq!(search(&db, "30", Some(&b.id), false).unwrap().len(), 1);
        assert!(search(&db, "***", None, false).unwrap().is_empty());
        mark(&db, &b.id, "s", true).unwrap();
        assert_eq!(marks(&db, &b.id).unwrap(), ["s"]);
        assert!(marks(&db, &a.id).unwrap().is_empty());
        assert!(search(&db, "retención", Some(&b.id), true)
            .unwrap()
            .is_empty());
        mark(&db, &b.id, "s", false).unwrap();
        assert!(marks(&db, &b.id).unwrap().is_empty());
        mark(&db, &b.id, "s", true).unwrap();
        db.execute("DELETE FROM meetings WHERE id=?1", [&b.id])
            .unwrap();
        assert!(marks(&db, &b.id).unwrap().is_empty());
    }
}
