//! What a person decided that an interviewer may or may not hear, for one interview. It keeps the
//! words of each sentence, like the pages and the answers do, so that it still applies when the
//! rest of a note changes. They go with the interview, the document or the session they are from.
use super::{connect, db_error, Result};
use rusqlite::{params, Connection};
use std::ops::Range;
use tauri::AppHandle;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS private_choices (
             meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
             document TEXT NOT NULL,
             page INTEGER,
             sentence TEXT NOT NULL,
             hidden TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS private_choices_by_meeting ON private_choices(meeting_id);
         CREATE INDEX IF NOT EXISTS private_choices_by_document ON private_choices(document);
         CREATE TRIGGER IF NOT EXISTS private_choices_document_delete AFTER DELETE ON documents BEGIN
             DELETE FROM private_choices WHERE document=old.id;
         END;
         CREATE TRIGGER IF NOT EXISTS private_choices_meeting_delete AFTER DELETE ON meetings BEGIN
             DELETE FROM private_choices WHERE document=old.id;
         END;",
    )
    .map_err(db_error)
}

/// A decision about a sentence. It counts for every copy of it in that place of the document.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::whisperbuddy) struct Choice {
    /// The PDF, the path of the note or the earlier session. The brief has none.
    pub document: String,
    /// The number of a page, or when a turn starts. A note has none.
    pub page: Option<i64>,
    pub sentence: String,
    /// The parts that are not told, counted in characters that are not spaces. With none of them,
    /// the whole sentence can be told.
    pub hidden: Vec<Range<usize>>,
}

/// The words of a sentence without its line breaks.
pub(in crate::whisperbuddy) fn plain(sentence: &str) -> String {
    sentence.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// In the order they were made. The last one about some words is the one that counts.
fn load(db: &Connection, meeting_id: &str) -> Result<Vec<Choice>> {
    db.prepare_cached("SELECT document,page,sentence,hidden FROM private_choices WHERE meeting_id=?1 ORDER BY rowid")
        .map_err(db_error)?
        .query_map([meeting_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, String>(3)?)))
        .map_err(db_error)?
        .map(|row| {
            let (document, page, sentence, hidden) = row.map_err(db_error)?;
            let hidden = serde_json::from_str(&hidden).map_err(|error| error.to_string())?;
            Ok(Choice { document, page, sentence, hidden })
        })
        .collect()
}

/// Without a decision, the sentence goes back to what Gemini marks.
fn save(db: &Connection, meeting_id: &str, sentence: &Choice, decided: bool) -> Result<()> {
    let Choice { document, page, sentence, hidden } = sentence;
    db.execute(
        "DELETE FROM private_choices WHERE meeting_id=?1 AND document=?2 AND page IS ?3 AND sentence=?4",
        params![meeting_id, document, page, sentence],
    ).map_err(db_error)?;
    if decided {
        let hidden = serde_json::to_string(hidden).map_err(|error| error.to_string())?;
        db.execute(
            "INSERT INTO private_choices(meeting_id,document,page,sentence,hidden) VALUES(?1,?2,?3,?4,?5)",
            params![meeting_id, document, page, sentence, hidden],
        ).map_err(db_error)?;
    }
    Ok(())
}

pub(in crate::whisperbuddy) fn private_choices(app: &AppHandle, meeting_id: &str) -> Result<Vec<Choice>> {
    load(&connect(app)?, meeting_id)
}

/// Save every decision or none.
pub(in crate::whisperbuddy) fn choose(app: &AppHandle, meeting_id: &str, choices: &[(Choice, bool)]) -> Result<()> {
    let mut db = connect(app)?;
    let tx = db.transaction().map_err(db_error)?;
    for (choice, decided) in choices {
        save(&tx, meeting_id, choice, *decided)?;
    }
    tx.commit().map_err(db_error)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{database, meeting};
    use super::super::Profile;
    use super::*;

    fn choice(document: &str, page: Option<i64>, sentence: &str) -> Choice {
        Choice { document: document.into(), page, sentence: sentence.into(), hidden: vec![0..3] }
    }

    #[test]
    fn a_decision_replaces_the_one_before_and_can_be_undone() {
        let db = database();
        let (now, next) = (meeting(&db, Profile::Interview), meeting(&db, Profile::Interview));
        let (first, brief) = (choice("notes", Some(1), "Smile."), choice("", None, "Smile."));
        for saved in [&first, &brief, &choice("notes", Some(2), "Smile.")] {
            save(&db, &now.id, saved, true).unwrap();
        }
        let open = Choice { hidden: Vec::new(), ..first.clone() };
        save(&db, &now.id, &open, true).unwrap();
        // The newest goes last.
        assert_eq!(load(&db, &now.id).unwrap(), [brief.clone(), choice("notes", Some(2), "Smile."), open.clone()]);
        assert!(load(&db, &next.id).unwrap().is_empty());
        save(&db, &now.id, &open, false).unwrap();
        save(&db, &now.id, &brief, false).unwrap();
        assert_eq!(load(&db, &now.id).unwrap(), [choice("notes", Some(2), "Smile.")]);
        assert!(save(&db, "deleted", &first, true).is_err());
    }

    #[test]
    fn the_words_go_with_the_interview_the_document_or_the_earlier_session() {
        let db = database();
        let (before, now) = (meeting(&db, Profile::Interview), meeting(&db, Profile::Interview));
        db.execute("INSERT INTO documents(id,name,meeting_id) VALUES('pdf','notes.pdf',?1)", [&now.id]).unwrap();
        for document in ["pdf", before.id.as_str(), "/notes/plan.md"] {
            save(&db, &now.id, &choice(document, None, "Smile."), true).unwrap();
        }
        let left = || db.prepare("SELECT document FROM private_choices").unwrap()
            .query_map([], |row| row.get::<_, String>(0)).unwrap().map(|row| row.unwrap()).collect::<Vec<_>>();
        db.execute("DELETE FROM documents WHERE id='pdf'", []).unwrap();
        db.execute("DELETE FROM meetings WHERE id=?1", [&before.id]).unwrap();
        assert_eq!(left(), ["/notes/plan.md"]);
        db.execute("DELETE FROM meetings WHERE id=?1", [&now.id]).unwrap();
        assert!(left().is_empty());
    }
}
