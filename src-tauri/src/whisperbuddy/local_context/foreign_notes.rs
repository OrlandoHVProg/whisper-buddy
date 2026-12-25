//! Notes in another language than the question. The search by words does not find them, and
//! the model that compares meanings puts first any note in the language of the question. So it
//! only orders the ones in other languages. Their vectors stay in the local index.
use super::{files, index_error, still_allowed, ContextHit, Index, Result, SearchScope, SCOPE_FILTER};
use crate::whisperbuddy::memory::{note_pieces, Source};
use rusqlite::{params, Connection, Row};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

pub(super) const MEANINGS: &str = "
    CREATE TABLE IF NOT EXISTS local_meanings (
        root_id TEXT NOT NULL,
        fragment TEXT NOT NULL UNIQUE REFERENCES local_fragments(id) ON DELETE CASCADE,
        language TEXT NOT NULL,
        vectors BLOB NOT NULL, -- Empty until a session in another language needs them.
        PRIMARY KEY(root_id, fragment)
    ) WITHOUT ROWID;";
/// Passages that an answer gets besides the ones that share its words.
const MOST_NOTES: usize = 4;
/// A larger folder would keep the processor busy for too long. It is only searched by words.
const MOST_FRAGMENTS: i64 = 8_000;
const DIMENSIONS: usize = 384;

/// One byte for each dimension. Only the direction matters, so the scale is not kept.
fn stored(vector: &[f32]) -> impl Iterator<Item = u8> + '_ {
    let most = vector.iter().fold(f32::MIN_POSITIVE, |most, x| most.max(x.abs()));
    vector.iter().map(move |x| (x / most * 127.0).round() as i8 as u8)
}

/// How close the closest part of a passage is to the question.
fn closeness(question: &[f32], vectors: &[u8]) -> f32 {
    vectors.chunks_exact(DIMENSIONS).map(|part| {
        let (mut product, mut length) = (0.0, 0.0);
        for (x, y) in question.iter().zip(part) {
            let y = f32::from(*y as i8);
            product += x * y;
            length += y * y;
        }
        product / length.sqrt().max(1.0)
    }).fold(f32::MIN, f32::max)
}

/// Empty if it cannot be told. Those passages are only found by their words.
fn note_language(text: &str) -> &'static str {
    whatlang::detect(text).filter(whatlang::Info::is_reliable).map_or("", |found| found.lang().code())
}

/// The folders of notes that a search of this scope can send to the cloud.
fn folders() -> String {
    format!(
        "SELECT s.root_id FROM local_sources s WHERE {SCOPE_FILTER} AND s.kind='obsidian' AND s.allow_cloud=1
         AND (SELECT count(*) FROM local_files f JOIN local_fragments g ON g.file_id=f.id WHERE f.source_id=s.root_id)<={MOST_FRAGMENTS}"
    )
}

fn rows<T, const N: usize>(connection: &Connection, query: &str, values: [&str; N], read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>) -> Result<Vec<T>> {
    connection.prepare(query).map_err(index_error)?
        .query_map(rusqlite::params_from_iter(values), read).map_err(index_error)?
        .collect::<rusqlite::Result<_>>().map_err(index_error)
}

fn any_prepared(connection: &Connection, values: [&str; 4]) -> Result<bool> {
    connection.query_row(&format!("SELECT EXISTS(SELECT 1 {})", prepared()), values, |row| row.get(0)).map_err(index_error)
}

/// The notes in other languages than the fourth value that a question can use.
fn prepared() -> String {
    format!("FROM local_meanings m WHERE m.root_id IN ({}) AND m.language NOT IN ('',?4) AND m.vectors<>x''", folders())
}

impl Index {
    /// Prepare the notes in other languages than this one, and tell whether there are any. What
    /// changes later is prepared again.
    pub(in crate::whisperbuddy) fn prepare_foreign_notes(
        &self, scope: SearchScope<'_>, language: &str, embed: impl Fn(&str) -> Option<Vec<f32>>,
    ) -> Result<bool> {
        if !self.path.exists() {
            return Ok(false);
        }
        let connection = self.open()?;
        let project = scope.project.unwrap_or_default();
        let found = rows(&connection, &format!(
            "SELECT f.source_id,g.id,g.text FROM local_files f JOIN local_fragments g ON g.file_id=f.id
             WHERE f.source_id IN ({}) AND NOT EXISTS(SELECT 1 FROM local_meanings m WHERE m.fragment=g.id)", folders()
        ), [scope.meeting_id, scope.profile, project], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?;
        // A note can change after it was read here, and its passages keep their names.
        for part in found.chunks(500) {
            let part: Vec<([&str; 3], &str)> = part.iter()
                .map(|[root, id, text]: &[String; 3]| ([root.as_str(), id, text], note_language(text))).collect();
            let _writer = self.lock_writer();
            let mut connection = self.open_write()?;
            let tx = connection.transaction().map_err(index_error)?;
            for ([root, id, text], language) in part {
                tx.prepare_cached(
                    "INSERT OR IGNORE INTO local_meanings(root_id,fragment,language,vectors)
                     SELECT ?1,id,?3,x'' FROM local_fragments WHERE id=?2 AND text=?4",
                ).map_err(index_error)?.execute([root, id, language, text]).map_err(index_error)?;
            }
            tx.commit().map_err(index_error)?;
        }
        let pending = rows(&connection, &format!(
            "SELECT g.id,g.title,coalesce(g.heading,''),g.text FROM local_meanings m JOIN local_fragments g ON g.id=m.fragment
             WHERE m.root_id IN ({}) AND m.language NOT IN ('',?4) AND m.vectors=x''", folders()
        ), [scope.meeting_id, scope.profile, project, language], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?]))?;
        for [id, title, heading, text] in pending {
            let text: String = text;
            let mut vectors = Vec::new();
            for piece in note_pieces(&format!("{title}. {heading}. {text}")) {
                // Without the model there is nothing else to prepare.
                let Some(vector) = embed(&piece).filter(|vector| vector.len() == DIMENSIONS) else { return Ok(false) };
                vectors.extend(stored(&vector));
            }
            let _writer = self.lock_writer();
            self.open_write()?.execute(
                "UPDATE local_meanings SET vectors=?2 WHERE fragment=?1 AND vectors=x''
                 AND EXISTS(SELECT 1 FROM local_fragments WHERE id=?1 AND text=?3 AND title=?4 AND coalesce(heading,'')=?5)",
                params![id, vectors, text, title, heading],
            ).map_err(index_error)?;
        }
        any_prepared(&connection, [scope.meeting_id, scope.profile, project, language])
    }

    /// Passages of notes in other languages than this one, by how close they are to the
    /// question, without the ones that it already has. `embed` runs only if there is any.
    pub(in crate::whisperbuddy) fn foreign_notes(
        &self, scope: SearchScope<'_>, language: &str, chosen: &[Source], deadline: Instant, embed: impl FnOnce() -> Option<Vec<f32>>,
    ) -> Result<Vec<ContextHit>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let mut connection = self.open()?;
        connection.progress_handler(500, Some(move || Instant::now() >= deadline)).map_err(index_error)?;
        let values = [scope.meeting_id, scope.profile, scope.project.unwrap_or_default(), language];
        if !any_prepared(&connection, values)? {
            return Ok(Vec::new());
        }
        let Some(question) = embed() else { return Ok(Vec::new()) };
        // A note can change meanwhile. From here on, its vectors and its text are of the same moment.
        let connection = connection.transaction().map_err(index_error)?;
        let prepared: Vec<(String, Vec<u8>)> = rows(&connection, &format!("SELECT m.fragment,m.vectors {}", prepared()),
            values, |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut order: Vec<_> = prepared.iter().map(|(id, vectors)| (closeness(&question, vectors), id)).collect();
        order.sort_by(|(a, first), (b, second)| b.total_cmp(a).then_with(|| first.cmp(second)));
        let mut notes = Vec::new();
        for (_, fragment) in order {
            if notes.len() == MOST_NOTES || Instant::now() >= deadline {
                break;
            }
            let Some(candidate) = Self::citation_candidate(&connection, scope, fragment)? else { continue };
            let hit = candidate.hit;
            // A folder and a note of it can be linked apart.
            let overlaps = |file: &Path, first, last| files::same(file, &hit.path) && first <= hit.end_line && hit.start_line <= last;
            let known = chosen.iter().filter_map(|source| source.local.as_ref()).any(|note| overlaps(&note.file, note.start_line, note.end_line))
                || notes.iter().any(|note: &ContextHit| overlaps(&note.path, note.start_line, note.end_line));
            if !known && still_allowed(&connection, &candidate.source.id, scope, true)?.is_some()
                && files::verify(&candidate.source, &hit.relative_path, &mut HashMap::new()).is_some_and(|file| file.revision == hit.revision)
            {
                notes.push(hit);
            }
        }
        Ok(notes)
    }
}
