//! Access to an attachment is scoped to the current session, even when the file
//! itself is shared across a profile. No remote grants are inferred on upgrade.
use super::{connect, db_error, Document, Meeting, Profile, Result, Source, SourceKind};
use crate::whisperbuddy::localization::tr;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS meeting_document_permissions (
             meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
             document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
             excluded INTEGER NOT NULL DEFAULT 0 CHECK(excluded IN (0,1)),
             allow_gemini INTEGER NOT NULL DEFAULT 0 CHECK(allow_gemini IN (0,1)),
             CHECK(NOT (excluded AND allow_gemini)),
             PRIMARY KEY(meeting_id, document_id)
         );
         CREATE INDEX IF NOT EXISTS document_permissions_by_file
             ON meeting_document_permissions(document_id);
         CREATE VIEW IF NOT EXISTS accessible_documents AS
             SELECT m.id AS target_id, d.*, coalesce(g.allow_gemini,0) AS allow_gemini
             FROM meetings m JOIN documents d ON d.meeting_id=m.id OR d.profile=m.profile
             LEFT JOIN meeting_document_permissions g ON g.meeting_id=m.id AND g.document_id=d.id
             WHERE coalesce(g.excluded,0)=0;",
    )
    .map_err(db_error)
}

/// Interviews used to send excerpts of a PDF this long, and that is what its permission said.
/// Now it goes in full, so it needs a new one.
pub(super) fn ask_again_about_long_documents(db: &Connection) -> Result<()> {
    db.execute_batch(
        "UPDATE meeting_document_permissions SET allow_gemini=0
         WHERE meeting_id IN (SELECT id FROM meetings WHERE profile='interview')
           AND document_id IN (SELECT document_id FROM pages GROUP BY document_id HAVING sum(length(text))>60000);",
    )
    .map_err(db_error)
}

fn changed_source() -> String {
    tr(
        "El PDF ya no está disponible en esta sesión. Revisa las fuentes.",
        "This PDF is no longer available for this session. Check the sources.",
    )
    .into()
}

fn set_consent(db: &Connection, meeting_id: &str, document_id: &str, allow: bool) -> Result<()> {
    let count = db
        .execute(
            "INSERT INTO meeting_document_permissions(meeting_id,document_id,allow_gemini)
         SELECT target_id,id,?3 FROM accessible_documents WHERE target_id=?1 AND id=?2
         ON CONFLICT(meeting_id,document_id) DO UPDATE SET allow_gemini=excluded.allow_gemini",
            params![meeting_id, document_id, allow],
        )
        .map_err(db_error)?;
    if count == 0 {
        return Err(changed_source());
    }
    Ok(())
}

/// A profile PDF starts in the session that adds it. Other sessions that
/// already exist keep the documents they were prepared with.
pub(super) fn keep_out_of_other_meetings(
    db: &Connection, document_id: &str, profile: Profile, current: Option<&str>,
) -> Result<()> {
    db.execute(
        "INSERT INTO meeting_document_permissions(meeting_id,document_id,excluded)
         SELECT id,?1,1 FROM meetings WHERE profile=?2 AND id IS NOT ?3",
        params![document_id, profile.as_str(), current],
    )
    .map_err(db_error)?;
    Ok(())
}

pub(super) fn apply_setup(
    db: &Connection,
    meeting: &Meeting,
    copies: &HashMap<String, String>,
    cloud: &[String],
    excluded: &[String],
) -> Result<()> {
    for id in excluded {
        let count = db
            .execute(
                "INSERT INTO meeting_document_permissions(meeting_id,document_id,excluded)
             SELECT ?1,id,1 FROM documents WHERE id=?2 AND profile=?3
             ON CONFLICT(meeting_id,document_id) DO UPDATE SET excluded=1,allow_gemini=0",
                params![meeting.id, id, meeting.profile.as_str()],
            )
            .map_err(db_error)?;
        if count == 0 {
            return Err(changed_source());
        }
    }
    for id in cloud {
        // Copies deliberately do not inherit their parent's permission.
        set_consent(db, &meeting.id, copies.get(id).unwrap_or(id), true)?;
    }
    Ok(())
}

#[tauri::command]
pub fn wb_set_document_consent(
    app: AppHandle,
    meeting_id: String,
    document_id: String,
    allow: bool,
) -> Result<()> {
    set_consent(&connect(&app)?, &meeting_id, &document_id, allow)
}

#[tauri::command]
pub fn wb_profile_documents(app: AppHandle, profile: Profile) -> Result<Vec<Document>> {
    super::list_documents(&connect(&app)?, None, profile)
}

#[derive(Clone, Default)]
pub(in crate::whisperbuddy) struct Attachments {
    documents: HashSet<String>,
    screenshots: HashSet<String>,
}

impl Attachments {
    pub(in crate::whisperbuddy) fn include(&mut self, sources: &[Source]) {
        for source in sources {
            match source.kind {
                SourceKind::Pdf => {
                    // A missing identifier must fail revalidation.
                    self.documents
                        .insert(source.document_id.clone().unwrap_or_default());
                }
                SourceKind::Screenshot => {
                    self.screenshots.insert(source.id.clone());
                }
                _ => {}
            }
        }
    }

    fn check(&self, db: &Connection, meeting: &str, cloud: bool) -> Result<bool> {
        for id in &self.documents {
            let allowed: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM accessible_documents
                 WHERE target_id=?1 AND id=?2 AND (NOT ?3 OR allow_gemini=1))",
                    params![meeting, id, cloud],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if !allowed {
                return Ok(false);
            }
        }
        for id in &self.screenshots {
            if !super::screenshots::allowed(db, meeting, id, cloud)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(in crate::whisperbuddy) fn authorized(
        &self,
        app: &AppHandle,
        meeting: &str,
        cloud: bool,
    ) -> bool {
        if self.documents.is_empty() && self.screenshots.is_empty() {
            return true;
        }
        connect(app)
            .and_then(|db| self.check(&db, meeting, cloud))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
