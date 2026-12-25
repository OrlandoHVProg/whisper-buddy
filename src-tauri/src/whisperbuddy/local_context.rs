//! Authorized, rebuildable local evidence. This database is independent of meeting capture.

use crate::whisperbuddy::localization::tr;
mod api_passage;
mod content_policy;
mod files;
mod graphify;
mod graphify_evidence;
mod completion;
mod definitions;
pub(super) use completion::{declarations, names_routine, More, Ranked};
pub(super) use definitions::cases_of;
mod implementation;
mod manual;
pub(super) use manual::{manual_enabled, manual_hits, operations as technical_operations};
mod routine_passage;
pub(super) use routine_passage::MAX_DECLARATION_CHARS;
mod semantic;
mod supplement;
mod bilingual;
pub(super) use bilingual::Query as EvidenceQuery;
#[cfg(test)]
mod tests;
mod vocabulary;

use super::memory::{self, Profile};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

// A row of `local_sources` authorises one path for one meeting or profile. Rows for the
// same path and kind share `root_id`, and `local_files.source_id` holds that root, so a
// note folder or repository is indexed once however many meetings use it.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS local_sources (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, label TEXT NOT NULL, path TEXT NOT NULL,
    scope_kind TEXT NOT NULL, scope_id TEXT NOT NULL, allow_cloud INTEGER NOT NULL,
    single_file INTEGER NOT NULL, updated_at TEXT, error TEXT, root_id TEXT,
    whole_files INTEGER NOT NULL DEFAULT 0, ask_whole_files INTEGER NOT NULL DEFAULT 0,
    UNIQUE(path, kind, scope_kind, scope_id)
);
CREATE INDEX IF NOT EXISTS local_sources_scope ON local_sources(scope_kind, scope_id);
CREATE INDEX IF NOT EXISTS local_sources_root ON local_sources(root_id);
CREATE TABLE IF NOT EXISTS local_files (
    id INTEGER PRIMARY KEY, source_id TEXT NOT NULL,
    path TEXT NOT NULL, revision TEXT NOT NULL, commit_id TEXT, stamp TEXT,
    UNIQUE (source_id, path)
);
CREATE TABLE IF NOT EXISTS local_fragments (
    id TEXT NOT NULL UNIQUE, file_id INTEGER NOT NULL REFERENCES local_files(id) ON DELETE CASCADE,
    title TEXT NOT NULL, heading TEXT, block TEXT, start_line INTEGER NOT NULL, end_line INTEGER NOT NULL,
    metadata TEXT NOT NULL, text TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS local_fragments_file ON local_fragments(file_id);
CREATE VIRTUAL TABLE IF NOT EXISTS local_fts USING fts5(
    title, heading, metadata, text, content='local_fragments', content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS local_fragment_insert AFTER INSERT ON local_fragments BEGIN
    INSERT INTO local_fts(rowid,title,heading,metadata,text)
    VALUES(new.rowid,new.title,new.heading,new.metadata,new.text);
END;
CREATE TRIGGER IF NOT EXISTS local_fragment_delete AFTER DELETE ON local_fragments BEGIN
    INSERT INTO local_fts(local_fts,rowid,title,heading,metadata,text)
    VALUES('delete',old.rowid,old.title,old.heading,old.metadata,old.text);
END;";

// Copy of the trigger in SCHEMA. A bulk clean-up drops it and creates it again.
const DELETE_TRIGGER: &str = "CREATE TRIGGER IF NOT EXISTS local_fragment_delete AFTER DELETE ON local_fragments BEGIN
    INSERT INTO local_fts(local_fts,rowid,title,heading,metadata,text)
    VALUES('delete',old.rowid,old.title,old.heading,old.metadata,old.text);
END;";
/// From this many passages on, rebuilding the text index beats deleting one by one.
const BULK_SWEEP: i64 = 5_000;
const SCHEMA_VERSION: i32 = 4;
const EXCLUSIONS: &str = "
    CREATE TABLE IF NOT EXISTS local_exclusions (
        meeting_id TEXT NOT NULL,
        source_id TEXT NOT NULL REFERENCES local_sources(id) ON DELETE CASCADE,
        PRIMARY KEY(meeting_id, source_id)
    );";
/// Whoever allowed excerpts before version 4 has not allowed whole files, and is asked once.
const WHOLE_FILES: &str = "ALTER TABLE local_sources ADD COLUMN whole_files INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE local_sources ADD COLUMN ask_whole_files INTEGER NOT NULL DEFAULT 0;
    UPDATE local_sources SET ask_whole_files=allow_cloud;";
/// Distinct note folders and repositories that can be indexed.
const MAX_SOURCES: i64 = 24;
/// Meetings and profiles that can be authorised to read them.
const MAX_GRANTS: i64 = 400;
/// Notes prepared for one meeting, not a whole vault.
const SMALL_FOLDER: i64 = 40;
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const INDEX_READ_TIMEOUT: Duration = Duration::from_millis(70);
const INDEX_WRITE_TIMEOUT: Duration = Duration::from_secs(1);
const MAX_SEARCH_CANDIDATES_PER_KIND: i64 = 32;
// OR over bilingual alternatives needs room for short implementations that
// would otherwise be displaced by longer documentation and UI labels.
const MAX_DESCRIPTIVE_CANDIDATES: i64 = 128;

fn candidate_limit(descriptive: bool) -> i64 {
    if descriptive { MAX_DESCRIPTIVE_CANDIDATES } else { MAX_SEARCH_CANDIDATES_PER_KIND }
}
const MAX_SCOPED_SEARCH_FRAGMENTS: usize = 128;
const MAX_SCOPED_SEARCH_BYTES: usize = 512 * 1024;
const MAX_GRAPH_SOURCES_PER_QUERY: usize = 2;
const MAX_GRAPH_FRAGMENTS: usize = 3;
const SOURCE_COLUMNS: &str =
    "s.id,s.kind,s.label,s.path,s.scope_kind,s.scope_id,s.allow_cloud,s.updated_at,s.error,
    (SELECT count(*) FROM local_files counted WHERE counted.source_id=s.root_id),s.single_file,s.root_id,s.whole_files";
const CANDIDATE_COLUMNS: &str = "s.id,s.kind,s.label,s.path,s.scope_kind,s.scope_id,s.allow_cloud,
    s.updated_at,s.error,0,s.single_file,s.root_id,s.whole_files,f.path,f.revision,f.commit_id,g.id,g.title,g.heading,g.block,g.start_line,g.end_line,g.text,g.metadata";
// One authorisation per indexed file for the scope in ?1 to ?3, preferring the one that
// allows most to the cloud. ?4 limits the choice to those when the request goes to the cloud.
const GRANT: &str = "(SELECT pick.id FROM local_sources pick WHERE pick.root_id=f.source_id
    AND ((pick.scope_kind='meeting' AND pick.scope_id=?1) OR (pick.scope_kind='profile' AND pick.scope_id=?2)
        OR (pick.scope_kind='project' AND pick.scope_id=?3))
    AND NOT EXISTS(SELECT 1 FROM local_exclusions e WHERE e.meeting_id=?1 AND e.source_id=pick.id)
    AND (?4=0 OR pick.allow_cloud=1) ORDER BY pick.allow_cloud DESC,pick.whole_files DESC,pick.id LIMIT 1)";
// The same choice for each root, in a query that groups `local_sources` by it.
const ROOT_GRANT: &str = "COALESCE(MIN(id) FILTER (WHERE whole_files=1),MIN(id) FILTER (WHERE allow_cloud=1),MIN(id))";
const SCOPE_FILTER: &str = "((s.scope_kind='meeting' AND s.scope_id=?1)
    OR (s.scope_kind='profile' AND s.scope_id=?2) OR (s.scope_kind='project' AND s.scope_id=?3))
    AND NOT EXISTS(SELECT 1 FROM local_exclusions e WHERE e.meeting_id=?1 AND e.source_id=s.id)";

type Result<T> = std::result::Result<T, String>;

fn rebuild_after_bulk_delete(
    tx: &Transaction<'_>,
    delete: impl FnOnce() -> rusqlite::Result<usize>,
) -> rusqlite::Result<usize> {
    tx.execute_batch("DROP TRIGGER IF EXISTS local_fragment_delete;")?;
    let removed = delete()?;
    tx.execute_batch(DELETE_TRIGGER)?;
    tx.execute("INSERT INTO local_fts(local_fts) VALUES('rebuild')", [])?;
    Ok(removed)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Obsidian,
    Git,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Git => "git",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Scope {
    Meeting(String),
    Profile(String),
    Project(String),
}

impl Scope {
    fn parts(&self) -> (&'static str, &str) {
        match self {
            Self::Meeting(id) => ("meeting", id),
            Self::Profile(id) => ("profile", id),
            Self::Project(id) => ("project", id),
        }
    }

    fn authorized(&self, search: SearchScope<'_>) -> bool {
        match self {
            Self::Meeting(id) => id == search.meeting_id,
            Self::Profile(id) => id == search.profile,
            Self::Project(id) => search.project == Some(id),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SearchScope<'a> {
    pub meeting_id: &'a str,
    pub profile: &'a str,
    pub project: Option<&'a str>,
}

pub(super) struct VocabularyCandidate {
    pub term: String,
    pub source_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSource {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub path: PathBuf,
    pub scope: Scope,
    pub allow_gemini: bool,
    /// The cloud can get entire files of this source, not only excerpts.
    pub whole_files: bool,
    pub files: i64,
    pub updated_at: Option<String>,
    pub error: Option<String>,
    pub indexing: bool,
    #[serde(skip)]
    single_file: bool,
    /// Identifies the index shared by every authorisation of the same path.
    #[serde(skip)]
    root_id: String,
}

/// A linked folder that waits for an answer about whole files, however many sessions use it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndecidedSource {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WholeFilesChoice {
    pub id: String,
    pub whole_files: bool,
}

pub struct NewSource {
    pub kind: Kind,
    pub path: PathBuf,
    pub scope: Scope,
    pub allow_cloud: bool,
    pub whole_files: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextHit {
    pub id: String,
    pub source_id: String,
    pub kind: Kind,
    pub label: String,
    pub title: String,
    pub text: String,
    pub path: PathBuf,
    pub relative_path: PathBuf,
    pub heading: Option<String>,
    pub block: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub revision: String,
    pub commit: Option<String>,
    pub dirty: bool,
    pub allow_cloud: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedCitation {
    #[serde(flatten)]
    pub hit: ContextHit,
    pub changed: bool,
}

#[derive(Clone)]
struct Candidate {
    source: LocalSource,
    fragment_id: String,
    metadata: String,
    hit: ContextHit,
}

// Preserve the original range for existing citations. A new API citation
// records that the verified declaration was shown with its own docs.
const API_CITATION: &str = ":api1";
const ROUTINE_CITATION: &str = ":routine1";
const DOCUMENTED_ROUTINE_CITATION: &str = ":routine2";
const COMPLETE_BODY_CITATION: &str = ":body1";
const FILE_CITATION: &str = ":file1";
const DECLARATION_CITATION: &str = ":whole1";
/// Followed by the last line of a block of an entire file.
const BLOCK_CITATION: &str = ":to";

fn block_end(citation_id: &str) -> Option<usize> {
    citation_id.rsplit_once(BLOCK_CITATION)?.1.parse().ok()
}

impl Candidate {
    fn complete_body(&mut self, text: &str, declaration: usize) -> bool {
        if !routine_passage::complete_body(&mut self.hit, text, declaration) {
            return false;
        }
        self.hit.id = citation(&self.fragment_id, &self.hit.revision);
        self.hit.id.push_str(COMPLETE_BODY_CITATION);
        true
    }

    fn align_routine(&mut self, text: &str, include_docs: bool) -> bool {
        if routine_passage::align(&mut self.hit, text, include_docs) {
            self.hit.id.push_str(if self.hit.text.starts_with("// ") {
                DOCUMENTED_ROUTINE_CITATION
            } else {
                ROUTINE_CITATION
            });
            return true;
        }
        false
    }

    /// A small file is shorter than the pieces, gaps and labels that replace it.
    /// If `several` of its pieces were found, it can be as long as a declaration.
    fn align_file(&mut self, text: &str, several: bool) -> bool {
        let (max_lines, max_chars) = if several { (160, MAX_DECLARATION_CHARS) } else { (60, files::MAX_FRAGMENT_CHARS) };
        if self.hit.kind != Kind::Git || text.len() > 4 * max_chars {
            return false;
        }
        let body = text.trim_end();
        let (lines, chars) = (body.lines().count(), body.chars().count());
        if body.trim().is_empty() || lines > max_lines || chars > max_chars {
            return false;
        }
        self.hit.id = citation(&self.fragment_id, &self.hit.revision);
        self.hit.id.push_str(FILE_CITATION);
        self.hit.start_line = 1;
        self.hit.end_line = lines;
        self.hit.text = body.into();
        true
    }

    /// Join what follows this passage up to a line, as part of an entire file. The sections of a
    /// note stay apart, because people know them by their heading.
    fn extend(&mut self, lines: &[&str], end: usize) -> bool {
        let end = end.max(self.hit.end_line);
        let Some(block) = lines.get(self.hit.start_line - 1..end).filter(|_| self.hit.kind == Kind::Git) else { return false };
        if block.iter().map(|line| line.chars().count() + 1).sum::<usize>() > MAX_DECLARATION_CHARS {
            return false;
        }
        self.hit.id = format!("{}{BLOCK_CITATION}{end}", citation(&self.fragment_id, &self.hit.revision));
        self.hit.heading = None;
        self.hit.block = None;
        self.hit.end_line = end;
        self.hit.text = block.join("\n");
        true
    }

    fn align_declaration(&mut self, text: &str) -> bool {
        if !routine_passage::whole(&mut self.hit, text) {
            return false;
        }
        self.hit.id = citation(&self.fragment_id, &self.hit.revision);
        self.hit.id.push_str(DECLARATION_CITATION);
        true
    }

    fn align_api(&mut self, text: &str) -> bool {
        if self.hit.kind == Kind::Git
            && self.metadata.contains("\n@doc ")
            && api_passage::align(&mut self.hit, text)
        {
            self.hit.id.push_str(API_CITATION);
            return true;
        }
        false
    }
}

/// Use the same language-aware call check for selection and the session context.
pub(super) fn mentions_call(path: &Path, passage: &str, symbol: &str) -> bool {
    graphify_evidence::mentions_call(path, passage, symbol)
}

// Fragment IDs include the grant root. Re-authorising identical files must
// not reshuffle tied passages or change which helper survives the shortlist.
fn passage_order(candidate: &Candidate) -> (&Path, usize, usize, &str, &Path) {
    let hit = &candidate.hit;
    (&hit.relative_path, hit.start_line, hit.end_line, &hit.text, &hit.path)
}

fn order_candidates(mut ranked: Vec<(Candidate, f64)>) -> Vec<Candidate> {
    ranked.sort_by(|(left, left_rank), (right, right_rank)| {
        left_rank
            .total_cmp(right_rank)
            .then_with(|| passage_order(left).cmp(&passage_order(right)))
    });
    ranked.into_iter().map(|(candidate, _)| candidate).collect()
}

fn linked_note_queries(candidates: &[Candidate]) -> Vec<String> {
    // A link is only a search term, never authorization for a new file.
    candidates
        .iter()
        .filter(|candidate| candidate.hit.kind == Kind::Obsidian)
        .take(3)
        .flat_map(|candidate| {
            files::wiki_links(&candidate.hit.text).chain(files::wiki_links(&candidate.metadata))
        })
        .take(5)
        .filter_map(|note| files::SearchTerms::title_expression(&note))
        .collect()
}

/// More code than the search can read in full for each question.
fn large_repository(connection: &Connection, scope: SearchScope<'_>, cloud: bool) -> Result<bool> {
    connection.query_row(&format!(
        "SELECT EXISTS(SELECT 1 FROM
            (SELECT DISTINCT root_id FROM local_sources s WHERE {SCOPE_FILTER} AND (?4=0 OR allow_cloud=1) AND kind='git') AS roots
         CROSS JOIN local_files f ON f.source_id=roots.root_id
         CROSS JOIN local_fragments g ON g.file_id=f.id LIMIT 1 OFFSET ?5)"
    ), params![scope.meeting_id, scope.profile, scope.project, cloud, MAX_SCOPED_SEARCH_FRAGMENTS as i64],
        |row| row.get(0)).map_err(index_error)
}

#[derive(Default)]
struct ScopedCandidates {
    matched: Vec<Candidate>,
    // At most MAX_SCOPED_SEARCH_FRAGMENTS, already filtered by the grant.
    // Reuse these rows to resolve calls without consulting the global FTS.
    passages: Vec<Candidate>,
}

fn scoped_passages(
    connection: &Connection,
    scope: SearchScope<'_>,
    cloud: bool,
    kinds: &[String],
) -> Result<Option<Vec<Candidate>>> {
    // Prefix expansions over the global FTS index can dominate even a two-file
    // search. Start from permitted roots and load a bounded number of passages.
    // Probe with covering indexes before materialising source text. For a
    // large repository almost all of the first 129 passages would be wasted.
    let only_kind = (kinds.len() == 1).then(|| kinds[0].as_str());
    let large: bool = connection.query_row(&format!(
        "SELECT EXISTS(SELECT 1 FROM
            (SELECT DISTINCT root_id FROM local_sources s WHERE {SCOPE_FILTER}
             AND (?4=0 OR allow_cloud=1) AND (?6 IS NULL OR kind=?6)) AS roots
         CROSS JOIN local_files f ON f.source_id=roots.root_id
         CROSS JOIN local_fragments g ON g.file_id=f.id LIMIT 1 OFFSET ?5)"
    ), params![scope.meeting_id, scope.profile, scope.project, cloud,
        MAX_SCOPED_SEARCH_FRAGMENTS as i64, only_kind], |row| row.get(0)).map_err(index_error)?;
    if large {
        return Ok(None);
    }
    let mut fragments = connection.prepare(&format!(
        "WITH grants AS MATERIALIZED (
            SELECT root_id,{ROOT_GRANT} AS source_id
            FROM local_sources s WHERE {SCOPE_FILTER} AND (?4=0 OR allow_cloud=1)
            AND (?6 IS NULL OR kind=?6)
            GROUP BY root_id
        ) SELECT {CANDIDATE_COLUMNS} FROM grants
        CROSS JOIN local_files f ON f.source_id=grants.root_id
        CROSS JOIN local_fragments g ON g.file_id=f.id
        JOIN local_sources s ON s.id=grants.source_id LIMIT ?5"
    )).map_err(index_error)?;
    let rows = fragments
        .query_map(
            params![
                scope.meeting_id,
                scope.profile,
                scope.project,
                cloud,
                MAX_SCOPED_SEARCH_FRAGMENTS as i64 + 1,
                only_kind,
            ],
            read_candidate,
        )
        .map_err(index_error)?;
    let mut passages = Vec::new();
    let mut passage_bytes = 0;
    for row in rows {
        let candidate = row.map_err(index_error)?;
        passage_bytes += candidate.hit.title.len()
            + candidate.hit.heading.as_deref().map_or(0, str::len)
            + candidate.hit.text.len()
            + candidate.metadata.len();
        if passages.len() == MAX_SCOPED_SEARCH_FRAGMENTS || passage_bytes > MAX_SCOPED_SEARCH_BYTES {
            return Ok(None);
        }
        passages.push(candidate);
    }
    // Row IDs in the transient FTS table follow this stable order.
    passages.sort_by(|a, b| passage_order(a).cmp(&passage_order(b)));
    Ok(Some(passages))
}

fn scoped_in_memory_candidates(
    connection: &Connection,
    scope: SearchScope<'_>,
    terms: &files::SearchTerms,
    cloud: bool,
    kinds: &[String],
    keep_searching: &mut impl FnMut() -> bool,
) -> Result<Option<ScopedCandidates>> {
    let Some(passages) = scoped_passages(connection, scope, cloud, kinds)? else {
        return Ok(None);
    };
    if passages.is_empty() || !keep_searching() {
        return Ok(Some(ScopedCandidates::default()));
    }

    let mut memory = Connection::open_in_memory().map_err(index_error)?;
    memory.execute_batch(
        "CREATE VIRTUAL TABLE scoped_fts USING fts5(
            kind UNINDEXED,fragment_id UNINDEXED,title,heading,metadata,text,
            tokenize='unicode61 remove_diacritics 2'
        )",
    ).map_err(index_error)?;
    let transaction = memory.transaction().map_err(index_error)?;
    {
        let mut insert = transaction.prepare("INSERT INTO scoped_fts(rowid,kind,fragment_id,title,heading,metadata,text)
             VALUES (?1,?2,?3,?4,?5,?6,?7)").map_err(index_error)?;
        for (index, candidate) in passages.iter().enumerate() {
            insert.execute(params![
                index as i64 + 1,
                candidate.hit.kind.as_str(),
                candidate.fragment_id,
                candidate.hit.title,
                candidate.hit.heading,
                candidate.metadata,
                candidate.hit.text,
            ]).map_err(index_error)?;
        }
    }
    transaction.commit().map_err(index_error)?;

    let mut matched = memory.prepare(
        "SELECT rowid,bm25(scoped_fts,0.0,0.0,?4,?5,?6,?7) AS rank
         FROM scoped_fts WHERE kind=?1 AND scoped_fts MATCH ?2
         ORDER BY rank,rowid LIMIT ?3",
    ).map_err(index_error)?;
    let mut search = |kind: &str, query: &str, limit, [title, heading, metadata, body]: [f64; 4]| {
        matched
            .query_map(params![kind, query, limit, title, heading, metadata, body], |row| {
                // The in-memory rowids are the one-based offsets assigned above.
                let offset = row.get::<_, i64>(0)? as usize - 1;
                Ok((passages[offset].clone(), row.get::<_, f64>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
    };
    let mut ranked = Vec::new();
    for kind in kinds {
        if !keep_searching() {
            break;
        }
        let limit = candidate_limit(terms.descriptive);
        ranked.extend(search(kind, &terms.expression, limit, [5.0, 5.0, 4.0, 1.0]).map_err(index_error)?);
    }
    let mut candidates = order_candidates(ranked);
    let link_queries = linked_note_queries(&candidates);
    let mut candidate_ids: HashSet<String> = candidates
        .iter()
        .map(|candidate| candidate.fragment_id.clone())
        .collect();
    for query in link_queries {
        if !keep_searching() {
            break;
        }
        for (candidate, _) in search(Kind::Obsidian.as_str(), &query, 2, [6.0, 3.0, 3.0, 0.0]).map_err(index_error)? {
            if candidate_ids.insert(candidate.fragment_id.clone()) {
                candidates.push(candidate);
            }
        }
    }
    Ok(Some(ScopedCandidates { matched: candidates, passages }))
}

// A comparison can require three distinct pieces of evidence: executable
// behavior, an approved decision and a pending alternative. Reuse only the
// authorized, revision-checked candidates already returned by each search.
fn include_comparison_note(query: &str, terms: &files::SearchTerms, hits: &mut [ContextHit], limit: usize) {
    if limit < 3 || hits.len() <= limit { return; }
    let mut notes = hits[..limit].iter().filter(|hit| hit.kind == Kind::Obsidian);
    let Some(note) = notes.next() else { return };
    if notes.next().is_some() { return; }

    let roles = |text: &str, heading: bool| {
        let mut decision = false;
        let mut proposal = false;
        for word in text.split(|c: char| !c.is_alphabetic()) {
            decision |= ["acuerd", "acord", "aprob", "aprueb", "decisi", "approv", "agree", "decid"]
                .iter().any(|stem| word.starts_with(stem));
            // In prose, an ordinary item awaiting work need not be a proposal.
            proposal |= ["propuest", "propon", "propos", "suggest"]
                .iter().any(|stem| word.starts_with(stem))
                || (heading && (word.starts_with("pendient") || word == "pending"));
        }
        (decision, proposal)
    };
    let lower = query.to_lowercase();
    let (decision, proposal) = roles(&lower, true);
    if !decision || !(proposal || lower.split(|c: char| !c.is_alphabetic()).any(|word| matches!(word,
        "app" | "application" | "aplicación" | "aplicacion" | "program" | "programa" |
        "código" | "codigo" | "code" | "implementación" | "implementacion" | "implementation"))) {
        return;
    }
    let note_roles = |hit: &ContextHit| {
        let heading = format!("{} {}", hit.title, hit.heading.as_deref().unwrap_or_default());
        let label = roles(&heading.to_lowercase(), true);
        if label == (false, false) { roles(&hit.text.to_lowercase(), false) } else { label }
    };
    let (agreed, suggested) = note_roles(note);
    if !agreed && !suggested { return; }
    // Status vocabulary alone never establishes that two notes are about
    // the same thing. Require a query concept shared with the selected
    // note and with one of the visible code excerpts.
    let status = terms.concepts("acuerdo aprobado decisión propuesta pendiente suggested pending decision approved agreement proposed");
    let code = hits[..limit].iter().filter(|hit| hit.kind == Kind::Git)
        .fold(0, |mask, hit| mask | terms.concepts(&hit.text));
    let topic = terms.concepts(&note.text) & code & !status;
    if topic == 0 { return; }
    let alternate = hits.iter().enumerate().skip(limit).filter(|(_, other)| {
        if other.kind != Kind::Obsidian || other.path == note.path { return false; }
        let (confirmed, candidate) = note_roles(other);
        if suggested { confirmed && !candidate } else { candidate }
    }).map(|(i, hit)| (i, (terms.concepts(&hit.text) & topic).count_ones()))
        .filter(|(_, support)| *support > 0)
        .max_by_key(|(i, support)| (*support, std::cmp::Reverse(*i)));
    if let Some((alternate, _)) = alternate {
        if let Some(replace) = (1..limit).rev().find(|&i| {
            hits[i].kind == Kind::Git && terms.exact_score(&hits[i]) == 0
        }) {
            hits.swap(replace, alternate);
        }
    }
}

pub(super) fn merge_verified_hits(query: &str, mut hits: Vec<ContextHit>, limit: usize) -> Vec<ContextHit> {
    let Some(terms) = files::SearchTerms::new(query) else {
        return Vec::new();
    };
    if limit == 0 {
        return Vec::new();
    }
    let mixed = hits.first().is_some_and(|first| hits.iter().any(|hit| hit.kind != first.kind));
    if mixed {
        // A decision about the symbol we just retrieved is more useful than
        // an unrelated note with a matching verb in its title. Only reward
        // concepts present in the question, the code and the note itself.
        let subject = hits.iter().find(|h| h.kind == Kind::Git && files::is_code(&h.relative_path))
            .map_or(0, |h| {
                (terms.concepts(&h.title) | terms.concepts(h.heading.as_deref().unwrap_or_default()))
                    & terms.concepts(&h.text)
            });
        hits.sort_by_cached_key(|hit| {
            let support = if subject != 0 && hit.kind == Kind::Obsidian {
                (subject & terms.concepts(&hit.text)).count_ones().min(2) as i32
            } else {
                0
            };
            std::cmp::Reverse((terms.exact_score(hit), terms.relevance(hit) + 6 * support))
        });
        let kind = hits[0].kind;
        if limit > 1 && hits.iter().take(limit).all(|hit| hit.kind == kind) {
            if let Some(alternate) = hits.iter().enumerate().skip(limit).find_map(|(index, hit)| {
                (hit.kind != kind && (terms.body_score(hit) >= 2 || terms.exact_score(hit) >= 5)).then_some(index)
            }) {
                hits.swap(limit - 1, alternate);
            }
        }
        include_comparison_note(query, &terms, &mut hits, limit);
    }
    hits.truncate(limit);
    hits
}

struct GraphCandidate {
    graph: Arc<graphify::Graph>,
    location: graphify::Location,
    candidate: Candidate,
}

struct CachedGraph {
    graph: Arc<graphify::Graph>,
    checkout: Option<files::CheckoutStamp>,
}

#[derive(Clone)]
pub struct Index {
    path: PathBuf,
    writer: Arc<Mutex<()>>,
    active: Arc<Mutex<HashMap<String, bool>>>,
    graphs: Arc<Mutex<HashMap<String, Arc<CachedGraph>>>>,
    vocabulary_revision: Arc<AtomicU64>,
    /// Git HEAD seen by the last complete pass over each index in this process.
    heads: Arc<Mutex<HashMap<String, Option<String>>>>,
}

impl Index {
    pub fn at(app_data: &Path) -> Self {
        Self {
            path: app_data.join("local-context.sqlite3"),
            writer: Arc::default(),
            active: Arc::default(),
            graphs: Arc::default(),
            vocabulary_revision: Arc::default(),
            heads: Arc::default(),
        }
    }

    fn open(&self) -> Result<Connection> {
        self.open_with_timeout(INDEX_READ_TIMEOUT)
    }

    fn open_write(&self) -> Result<Connection> {
        self.open_with_timeout(INDEX_WRITE_TIMEOUT)
    }

    fn open_with_timeout(&self, timeout: Duration) -> Result<Connection> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&self.path)
            {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => {
                    return Err(tr("No se pudo preparar el índice privado de fuentes locales", "Could not prepare the private local sources index").into())
                }
            }
        }
        if !std::fs::symlink_metadata(&self.path)
            .map(|file| file.is_file() && !file.file_type().is_symlink())
            .unwrap_or(cfg!(not(unix)))
        {
            return Err(tr("No se pudo abrir el índice privado de fuentes locales", "Could not open the private local sources index").into());
        }
        let mut connection = Connection::open(&self.path).map_err(index_error)?;
        connection.busy_timeout(timeout).map_err(index_error)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(index_error)?;
        connection
            .pragma_update(None, "secure_delete", true)
            .map_err(index_error)?;
        let mut initialized: i32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(index_error)?;
        if initialized == 0 {
            let _writer = self.lock_writer();
            connection
                .busy_timeout(INDEX_WRITE_TIMEOUT)
                .map_err(index_error)?;
            connection
                .pragma_update(None, "journal_mode", "WAL")
                .map_err(index_error)?;
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(index_error)?;
            initialized = tx
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(index_error)?;
            if initialized == 0 {
                tx.execute_batch(SCHEMA).map_err(index_error)?;
                tx.execute_batch(EXCLUSIONS).map_err(index_error)?;
                tx.execute(
                    "INSERT INTO local_fts(local_fts,rank) VALUES ('secure-delete',1)",
                    [],
                )
                .map_err(index_error)?;
                tx.pragma_update(None, "user_version", SCHEMA_VERSION)
                    .map_err(index_error)?;
                initialized = SCHEMA_VERSION;
            }
            tx.commit().map_err(index_error)?;
            connection.busy_timeout(timeout).map_err(index_error)?;
        }
        if initialized == 1 {
            initialized = self.share_roots(&mut connection, timeout)?;
        }
        if initialized == 2 {
            initialized = self.upgrade(&mut connection, timeout, 2, EXCLUSIONS)?;
        }
        if initialized == 3 {
            initialized = self.upgrade(&mut connection, timeout, 3, WHOLE_FILES)?;
        }
        if initialized != SCHEMA_VERSION {
            return Err(tr("El índice local requiere una versión más reciente de WhisperBuddy", "The local index requires a newer version of WhisperBuddy").into());
        }
        Ok(connection)
    }

    /// Take the index from this version to the next one, unless another connection already did.
    fn upgrade(&self, connection: &mut Connection, timeout: Duration, from: i32, change: &str) -> Result<i32> {
        let _writer = self.lock_writer();
        connection.busy_timeout(INDEX_WRITE_TIMEOUT).map_err(index_error)?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(index_error)?;
        let mut version = tx.pragma_query_value(None, "user_version", |row| row.get(0)).map_err(index_error)?;
        if version == from {
            tx.execute_batch(change).map_err(index_error)?;
            version = from + 1;
            tx.pragma_update(None, "user_version", version).map_err(index_error)?;
        }
        tx.commit().map_err(index_error)?;
        connection.busy_timeout(timeout).map_err(index_error)?;
        Ok(version)
    }

    /// Version 1 indexed a path once per meeting. Keep the most complete copy of each
    /// path as the shared index and leave the other copies to `sweep_orphans`.
    fn share_roots(&self, connection: &mut Connection, timeout: Duration) -> Result<i32> {
        let _writer = self.lock_writer();
        connection
            .busy_timeout(INDEX_WRITE_TIMEOUT)
            .map_err(index_error)?;
        // Rebuilding `local_files` must not cascade into the fragments that are kept.
        connection
            .pragma_update(None, "foreign_keys", false)
            .map_err(index_error)?;
        let migrate = |connection: &mut Connection| -> Result<()> {
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(index_error)?;
            let version: i32 = tx
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(index_error)?;
            if version == 1 {
                tx.execute_batch(
                    "ALTER TABLE local_sources ADD COLUMN root_id TEXT;
                     UPDATE local_sources SET root_id=(
                        SELECT copy.id FROM local_sources copy
                        WHERE copy.path=local_sources.path AND copy.kind=local_sources.kind
                        ORDER BY (SELECT count(*) FROM local_files f WHERE f.source_id=copy.id) DESC,
                            copy.updated_at IS NULL, copy.id LIMIT 1);
                     CREATE INDEX local_sources_root ON local_sources(root_id);
                     CREATE TABLE local_files_shared (
                        id INTEGER PRIMARY KEY, source_id TEXT NOT NULL,
                        path TEXT NOT NULL, revision TEXT NOT NULL, commit_id TEXT, stamp TEXT,
                        UNIQUE (source_id, path)
                     );
                     INSERT INTO local_files_shared(id,source_id,path,revision,commit_id)
                        SELECT id,source_id,path,revision,commit_id FROM local_files
                        WHERE source_id IN (SELECT root_id FROM local_sources);
                     DROP TABLE local_files;
                     ALTER TABLE local_files_shared RENAME TO local_files;
                     UPDATE local_sources SET
                        updated_at=(SELECT root.updated_at FROM local_sources root WHERE root.id=local_sources.root_id),
                        error=(SELECT root.error FROM local_sources root WHERE root.id=local_sources.root_id);",
                )
                .map_err(index_error)?;
                tx.pragma_update(None, "user_version", 2)
                    .map_err(index_error)?;
            }
            tx.commit().map_err(index_error)
        };
        let migrated = migrate(connection);
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(index_error)?;
        connection.busy_timeout(timeout).map_err(index_error)?;
        migrated?;
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(index_error)
    }

    /// Remove passages whose file is no longer indexed, in short transactions so that
    /// searches keep running, and return the space to the system.
    pub(super) fn sweep_orphans(&self) -> Result<usize> {
        if !self.path.exists() {
            return Ok(0);
        }
        let mut connection = self.open_write()?;
        let orphans: i64 = connection
            .query_row(
                "SELECT count(*) FROM local_fragments g
                 LEFT JOIN local_files f ON f.id=g.file_id WHERE f.id IS NULL",
                [],
                |row| row.get(0),
            )
            .map_err(index_error)?;
        let mut removed = 0;
        if orphans >= BULK_SWEEP {
            // Removing each passage from the text index takes minutes for a large
            // index. Delete the rows alone and rebuild the text index from what is left.
            let _writer = self.lock_writer();
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(index_error)?;
            removed = rebuild_after_bulk_delete(&tx, || {
                tx.execute(
                    "DELETE FROM local_fragments WHERE file_id NOT IN (SELECT id FROM local_files)",
                    [],
                )
            }).map_err(index_error)?;
            tx.commit().map_err(index_error)?;
        }
        loop {
            let _writer = self.lock_writer();
            let batch = connection
                .execute(
                    "DELETE FROM local_fragments WHERE rowid IN (
                        SELECT g.rowid FROM local_fragments g
                        LEFT JOIN local_files f ON f.id=g.file_id WHERE f.id IS NULL LIMIT 2000)",
                    [],
                )
                .map_err(index_error)?;
            removed += batch;
            if batch == 0 {
                break;
            }
        }
        if removed > 0 {
            let _writer = self.lock_writer();
            let _ = connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;");
        }
        Ok(removed)
    }

    fn heads(&self) -> MutexGuard<'_, HashMap<String, Option<String>>> {
        self.heads.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    fn lock_writer(&self) -> MutexGuard<'_, ()> {
        self.writer.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn active(&self) -> MutexGuard<'_, HashMap<String, bool>> {
        self.active
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn graphs(&self) -> MutexGuard<'_, HashMap<String, Arc<CachedGraph>>> {
        self.graphs
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    pub fn sources(&self, scope: SearchScope<'_>) -> Result<Vec<LocalSource>> {
        let connection = self.open()?;
        let mut stmt = connection.prepare(&format!(
            "SELECT {SOURCE_COLUMNS} FROM local_sources s WHERE {SCOPE_FILTER} ORDER BY s.scope_kind,s.label,s.id"
        )).map_err(index_error)?;
        let active = self.active();
        let sources = stmt
            .query_map(
                params![scope.meeting_id, scope.profile, scope.project],
                |row| {
                    let mut source = read_source(row)?;
                    source.indexing = active.contains_key(&source.root_id);
                    Ok(source)
                },
            )
            .map_err(index_error)?
            .collect::<rusqlite::Result<_>>()
            .map_err(index_error)?;
        Ok(sources)
    }

    /// Folders and files linked as notes, in any session or profile.
    fn note_places(&self) -> Result<Vec<PathBuf>> {
        self.open()?.prepare("SELECT DISTINCT path FROM local_sources WHERE kind='obsidian'")
            .and_then(|mut rows| rows.query_map([], |row| row.get::<_, String>(0).map(PathBuf::from))?.collect())
            .map_err(index_error)
    }

    /// Where a file of a source is on this Mac, the same with every permission.
    pub fn file(&self, scope: SearchScope<'_>, source_id: &str, path: &Path) -> Option<PathBuf> {
        self.sources(scope).ok()?.iter().find(|source| source.id == source_id).map(|source| files::absolute_path(source, path))
    }

    #[cfg(test)]
    pub fn add(&self, source: NewSource) -> Result<LocalSource> {
        self.link(source, None, &[])
    }

    /// A profile source starts in the session that adds it. Other sessions
    /// that already exist keep the sources they were prepared with.
    pub(super) fn link(&self, source: NewSource, current: Option<&str>, others: &[String]) -> Result<LocalSource> {
        let path = files::registration_path(source.kind, &source.path)?;
        let path_text = path_text(&path)?;
        let single_file = path.is_file();
        let label = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Fuente local");
        let (scope, id) = source.scope.parts();
        let mut connection = self.open_write()?;
        let _writer = self.lock_writer();
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(index_error)?;
        let duplicate = tx.query_row(
            "SELECT id FROM local_sources WHERE path=?1 AND kind=?2 AND scope_kind=?3 AND scope_id=?4",
            params![path_text, source.kind.as_str(), scope, id], |row| row.get::<_, String>(0),
        ).optional().map_err(index_error)?;
        if let Some(linked) = duplicate {
            // Adding a source that this session left out brings it back.
            let restored = tx.execute(
                "DELETE FROM local_exclusions WHERE meeting_id=?1 AND source_id=?2",
                params![current, linked],
            ).map_err(index_error)?;
            if restored > 0 {
                let linked = source_by_id(&tx, &linked)?;
                tx.commit().map_err(index_error)?;
                self.vocabulary_revision.fetch_add(2, Ordering::AcqRel);
                return Ok(linked);
            }
            return Err(tr("Esta fuente ya está vinculada a ese alcance", "This source is already linked to that scope").into());
        }
        let new_id = Uuid::new_v4().to_string();
        // A path already indexed for another meeting or profile is ready at once.
        let shared = tx
            .query_row(
                "SELECT root_id,updated_at,error FROM local_sources WHERE path=?1 AND kind=?2
                 ORDER BY updated_at IS NULL,id LIMIT 1",
                params![path_text, source.kind.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(index_error)?;
        let (roots, grants): (i64, i64) = tx
            .query_row(
                "SELECT count(DISTINCT root_id),count(*) FROM local_sources",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(index_error)?;
        if grants >= MAX_GRANTS || (shared.is_none() && roots >= MAX_SOURCES) {
            return Err(tr("Se alcanzó el límite de fuentes locales vinculadas", "The limit for linked local sources has been reached").into());
        }
        let (root_id, updated_at, error) = shared.unwrap_or_else(|| (new_id.clone(), None, None));
        tx.execute(
            "INSERT INTO local_sources(id,kind,label,path,scope_kind,scope_id,allow_cloud,whole_files,single_file,root_id,updated_at,error)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![new_id, source.kind.as_str(), label, path_text, scope, id, source.allow_cloud,
                source.allow_cloud && source.whole_files, single_file, root_id, updated_at, error],
        ).map_err(index_error)?;
        for meeting in others {
            tx.execute("INSERT INTO local_exclusions(meeting_id,source_id) VALUES (?1,?2)", params![meeting, new_id])
                .map_err(index_error)?;
        }
        let linked = source_by_id(&tx, &new_id)?;
        tx.commit().map_err(index_error)?;
        self.vocabulary_revision.fetch_add(2, Ordering::AcqRel);
        Ok(linked)
    }

    /// Without the cloud there are no whole files either.
    pub fn configure(&self, source_id: &str, allow_cloud: bool, whole_files: bool) -> Result<LocalSource> {
        let connection = self.open_write()?;
        let writer = self.lock_writer();
        let change = self.vocabulary_permission_change();
        if connection
            .execute(
                "UPDATE local_sources SET allow_cloud=?2,whole_files=?3,ask_whole_files=0 WHERE id=?1",
                params![source_id, allow_cloud, allow_cloud && whole_files],
            )
            .map_err(index_error)?
            == 0
        {
            return Err(tr("La fuente local ya no está vinculada", "The local source is no longer linked").into());
        }
        let mut source = source_by_id(&connection, source_id)?;
        drop(change);
        drop(writer);
        source.indexing = self.active().contains_key(&source.root_id);
        Ok(source)
    }

    /// Permissions given before whole files had their own, without an answer yet. The notes of an
    /// interview never go whole, so there is nothing to ask about them. A session that is not in
    /// the history is being deleted.
    fn awaiting_choice(connection: &Connection, sessions: &HashMap<String, Profile>) -> Result<Vec<(String, UndecidedSource)>> {
        let mut stmt = connection.prepare(&format!(
            "SELECT {SOURCE_COLUMNS} FROM local_sources s WHERE s.ask_whole_files=1 AND s.allow_cloud=1
             ORDER BY s.kind,s.label COLLATE NOCASE,s.path,s.id"
        )).map_err(index_error)?;
        let sources = stmt.query_map([], read_source).map_err(index_error)?
            .collect::<rusqlite::Result<Vec<_>>>().map_err(index_error)?;
        let interview = profile_name(Profile::Interview);
        Ok(sources.into_iter().filter(|source| {
            let profile = match &source.scope {
                Scope::Meeting(id) => sessions.get(id).copied().map(profile_name),
                Scope::Profile(profile) => Some(profile.as_str()),
                Scope::Project(_) => Some(""),
            };
            profile.is_some_and(|profile| source.kind == Kind::Git || profile != interview)
        }).map(|LocalSource { id, kind, label, path, root_id, .. }| (id, UndecidedSource { id: root_id, kind, label, path })).collect())
    }

    /// The folders to ask about, each one once.
    pub(super) fn undecided(&self, sessions: &HashMap<String, Profile>) -> Result<Vec<UndecidedSource>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let mut seen = HashSet::new();
        Ok(Self::awaiting_choice(&self.open()?, sessions)?.into_iter()
            .map(|(_, source)| source).filter(|source| seen.insert(source.id.clone())).collect())
    }

    /// Record the answers together. One that arrived first by another way stays as it is.
    pub(super) fn decide(&self, sessions: &HashMap<String, Profile>, choices: &[WholeFilesChoice]) -> Result<()> {
        let mut connection = self.open_write()?;
        let _writer = self.lock_writer();
        let _change = self.vocabulary_permission_change();
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(index_error)?;
        for (id, source) in Self::awaiting_choice(&tx, sessions)? {
            if let Some(choice) = choices.iter().find(|choice| choice.id == source.id) {
                tx.execute("UPDATE local_sources SET whole_files=?2,ask_whole_files=0 WHERE id=?1",
                    params![id, choice.whole_files]).map_err(index_error)?;
            }
        }
        tx.commit().map_err(index_error)
    }

    /// Delete grants and the index of any root that becomes unshared in the same transaction.
    fn withdraw(tx: &Transaction<'_>, filter: &str, value: &str) -> Result<Vec<String>> {
        let roots = {
            let mut stmt = tx
                .prepare(&format!("SELECT DISTINCT root_id FROM local_sources WHERE {filter}"))
                .map_err(index_error)?;
            let rows = stmt
                .query_map([value], |row| row.get::<_, String>(0))
                .map_err(index_error)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(index_error)?
        };
        tx.execute(&format!("DELETE FROM local_sources WHERE {filter}"), [value])
            .map_err(index_error)?;
        let mut unshared = Vec::new();
        for root in roots {
            let shared: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM local_sources WHERE root_id=?1)",
                    [&root],
                    |row| row.get(0),
                )
                .map_err(index_error)?;
            if !shared {
                unshared.push(root);
            }
        }

        let mut fragments = 0;
        for root in &unshared {
            fragments += tx
                .query_row(
                    "SELECT count(*) FROM (
                        SELECT 1 FROM local_files f JOIN local_fragments g ON g.file_id=f.id
                        WHERE f.source_id=?1 LIMIT ?2
                    )",
                    params![root, BULK_SWEEP - fragments],
                    |row| row.get::<_, i64>(0),
                )
                .map_err(index_error)?;
            if fragments >= BULK_SWEEP {
                break;
            }
        }
        let delete_files = || {
            let mut statement = tx.prepare("DELETE FROM local_files WHERE source_id=?1")?;
            unshared.iter().try_fold(0, |removed, root| {
                statement.execute([root]).map(|count| removed + count)
            })
        };
        if fragments >= BULK_SWEEP {
            rebuild_after_bulk_delete(tx, delete_files).map_err(index_error)?;
        } else {
            delete_files().map_err(index_error)?;
        }
        Ok(unshared)
    }

    /// Exclusions belong to one meeting and remove the selected profile
    /// grants before ranking. A separately added meeting grant remains valid.
    pub(super) fn exclude_profile_sources(&self, scope: SearchScope<'_>, ids: &[String]) -> Result<()> {
        let mut connection = self.open_write()?;
        let _writer = self.lock_writer();
        let _change = self.vocabulary_permission_change();
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(index_error)?;
        for id in ids.iter().collect::<HashSet<_>>() {
            let changed = tx.execute(
                "INSERT INTO local_exclusions(meeting_id,source_id)
                 SELECT ?1,id FROM local_sources WHERE scope_kind='profile' AND scope_id=?2 AND id=?3",
                params![scope.meeting_id, scope.profile, id],
            ).map_err(index_error)?;
            if changed == 0 {
                return Err(tr("Las fuentes del perfil cambiaron. Revisa la preparación.", "Profile sources changed. Check the setup.").into());
            }
        }
        tx.commit().map_err(index_error)
    }

    fn revoke_matching(&self, filter: &str, value: &str, meeting: bool) -> Result<()> {
        let mut connection = self.open_write()?;
        let writer = self.lock_writer();
        let change = self.vocabulary_permission_change();
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(index_error)?;
        if meeting {
            tx.execute("DELETE FROM local_exclusions WHERE meeting_id=?1", [value]).map_err(index_error)?;
        }
        let unshared = Self::withdraw(&tx, filter, value)?;
        tx.commit().map_err(index_error)?;
        {
            let mut active = self.active();
            let mut graphs = self.graphs();
            let mut heads = self.heads();
            for root in unshared {
                if let Some(revoked) = active.get_mut(&root) {
                    *revoked = true;
                }
                graphs.remove(&root);
                heads.remove(&root);
            }
        }
        drop(change);
        drop(writer);
        let _ = connection.busy_timeout(INDEX_READ_TIMEOUT);
        let _ = connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }

    pub fn revoke(&self, source_id: &str) -> Result<()> {
        self.revoke_matching("id=?1", source_id, false)
    }

    pub(super) fn revoke_meeting(&self, meeting_id: &str) -> Result<()> {
        if !self.path.exists() {
            return Ok(());
        }
        self.revoke_matching("scope_kind='meeting' AND scope_id=?1", meeting_id, true)
    }

    pub fn authorized(
        &self,
        scope: SearchScope<'_>,
        source_ids: &[String],
        cloud: bool,
    ) -> Result<bool> {
        if source_ids.is_empty() {
            return Ok(true);
        }
        if !self.path.exists() {
            return Ok(false);
        }
        let connection = self.open()?;
        for id in source_ids {
            if still_allowed(&connection, id, scope, cloud)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    #[cfg(test)]
    pub fn search(
        &self,
        scope: SearchScope<'_>,
        query: &str,
        cloud: bool,
        limit: usize,
    ) -> Result<Vec<ContextHit>> {
        self.search_with_progress(scope, query, cloud, None, limit, None, |_| true)
    }

    pub(super) fn search_with_progress(
        &self,
        scope: SearchScope<'_>,
        query: &str,
        cloud: bool,
        kind: Option<Kind>,
        limit: usize,
        deadline: Option<Instant>,
        mut keep_searching: impl FnMut(&[ContextHit]) -> bool,
    ) -> Result<Vec<ContextHit>> {
        if !self.path.exists() || limit == 0 {
            return Ok(Vec::new());
        }
        let mut connection = self.open()?;
        if let Some(deadline) = deadline {
            connection
                .progress_handler(500, Some(move || Instant::now() >= deadline))
                .map_err(index_error)?;
        }
        // SQLite maps only existing pages and may decline the hint. Avoid
        // copying the same hot index pages into each short-lived reader.
        connection.pragma_update(None, "mmap_size", 256 * 1024 * 1024).map_err(index_error)?;
        let mut grants = connection
            .prepare(&format!(
                "SELECT DISTINCT s.kind FROM local_sources s WHERE {SCOPE_FILTER}
                 AND (?4=0 OR s.allow_cloud=1) AND (?5 IS NULL OR s.kind=?5) ORDER BY s.kind"
            ))
            .map_err(index_error)?;
        let kinds = grants
            .query_map(
                params![scope.meeting_id, scope.profile, scope.project, cloud, kind.map(Kind::as_str)],
                |row| row.get::<_, String>(0),
            )
            .map_err(index_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(index_error)?;
        if kinds.is_empty() || !keep_searching(&[]) {
            return Ok(Vec::new());
        }
        let Some(terms) = files::SearchTerms::new(query) else {
            return Ok(Vec::new());
        };
        let scoped = scoped_in_memory_candidates(&connection, scope, &terms, cloud, &kinds, &mut || {
            keep_searching(&[])
        })?;
        let graph_query = graph_direction(query);
        let leading = graph_query.map_or(1, |(_, leading)| leading);
        let caller = terms.caller_expression();
        let precise = if scoped.is_none() && caller.is_some() && kinds.len() == 1 && kinds[0] == Kind::Git.as_str() {
            caller.as_deref()
        } else if scoped.is_none() && kind == Some(Kind::Git) && graph_query.is_none() && !terms.descriptive {
            terms.precise_expression.as_deref()
        } else {
            None
        };
        // Verify a repository only when ranking reaches one of its passages.
        let mut git_checks = HashMap::new();
        let mut seen = HashSet::new();
        let mut file_counts = HashMap::new();
        let mut hits: Vec<ContextHit> = Vec::new();
        let manual = limit == 8 && kind.is_some() && graph_query.is_none()
            && manual::allow_expansion(query, &terms);
        let limit = limit.min(8);
        let large_index = scoped.is_none();
        let mut scoped = scoped;
        // Check a few exact terms first. Broader prefix and bilingual expansion
        // can still fill missing slots if the exact terms are scarce.
        for expression in precise.into_iter().chain(std::iter::once(terms.expression.as_str())) {
            if !keep_searching(&hits) {
                return Ok(hits);
            }
            let mut candidates = match scoped.as_mut() {
                Some(local) => std::mem::take(&mut local.matched),
                None => self.candidates(&connection, scope, (expression, candidate_limit(terms.descriptive)), cloud, &kinds, || {
                    keep_searching(&hits)
                })?,
            };
            if Some(expression) == precise {
                candidates.retain(|candidate| terms.qualifies_for_precise_search(&candidate.hit));
            }
            let mut candidates = terms.rank(candidates, deadline);
            if manual {
                if let Some(local) = scoped.as_ref() {
                    manual::expand(query, &terms, &local.passages, &mut candidates, deadline);
                }
            }
            // A plain-language description may rank a definition highly but
            // miss its caller. Follow one compound symbol in the same granted
            // repository. Keep the two leading passages and verify the extra
            // candidate just like every lexical result below.
            let spare_time = deadline.is_none_or(|end| end.saturating_duration_since(Instant::now()) > INDEX_READ_TIMEOUT);
            if large_index && spare_time && graph_query.is_none() && limit > 2 && keep_searching(&hits) {
                if let Some((root, name)) = terms.implementation_anchor(&candidates) {
                    let calls = self.candidates(
                        &connection, scope, (&format!("text : \"{name}\""), MAX_SEARCH_CANDIDATES_PER_KIND),
                        cloud, &[Kind::Git.as_str().to_owned()], || keep_searching(&hits),
                    )?;
                    let best = calls.into_iter().filter(|candidate| {
                        let hit = &candidate.hit;
                        candidate.source.root_id == root
                            && !graphify::is_test_path(&hit.relative_path)
                            && terms.body_score(hit) >= 2
                            && graphify_evidence::mentions_call(&hit.relative_path, &hit.text, name)
                    }).max_by_key(|candidate| terms.relevance(&candidate.hit));
                    if let Some(call) = best {
                        if !candidates.iter().take(2).any(|c| c.fragment_id == call.fragment_id) {
                            candidates.insert(2.min(candidates.len()), call);
                        }
                    }
                }
            }
            if limit >= 4 && graph_query.is_none() && terms.wants_implementation()
                && kinds.iter().any(|s| s == Kind::Git.as_str()) && keep_searching(&hits)
            {
                implementation::follow_calls(
                    &connection, scope, cloud, &terms, &mut candidates, deadline,
                    scoped.as_ref().map(|local| local.passages.as_slice()),
                )?;
            }
            // Preserve a named declaration and matching lexical calls when
            // graph neighbours include imports or test-only references.
            let leading = if caller.is_some() && limit > 2 {
                candidates.iter().take(3.min(limit - 1))
                    .take_while(|candidate| terms.exact_score(&candidate.hit) >= 8)
                    .count().max(leading)
            } else {
                leading
            };
            let related = graph_query
                .filter(|_| limit > leading)
                .map_or_else(Vec::new, |(direction, _)| {
                    self.graph_candidates(&connection, &candidates, &terms, direction, leading)
                });
            // A broad question about a flow may request graph context even
            // when a repository has none. Keep graph anchors and neighbours
            // at their indexed ranges, independently for each repository.
            let graph_roots: Vec<_> = related.iter()
                .map(|edge| edge.candidate.source.root_id.clone())
                .collect();
            let descriptive_flow = terms.descriptive
                && matches!(graph_query, Some((graphify::Direction::Both, _)));
            let mut alternate = None;
            // Keep the lexical anchor, plus its nearby context on broad queries.
            // Lexical candidates remain available if the graph checks fail.
            let tail = candidates.split_off(candidates.len().min(leading));
            let ranked = candidates
                .into_iter()
                .map(|candidate| (candidate, None))
                .chain(related.into_iter().map(|related| {
                    (related.candidate, Some((related.graph, related.location)))
                }))
                .chain(tail.into_iter().map(|candidate| (candidate, None)));
            for (mut candidate, graph) in ranked {
                if !keep_searching(&hits) {
                    return Ok(hits);
                }
                let need_alternate = kinds.len() > 1
                    && hits.len() == limit
                    && limit > 1
                    && alternate.is_none()
                    && hits.iter().all(|hit| hit.kind == hits[0].kind);
                if hits.len() == limit && !need_alternate {
                    break;
                }
                if need_alternate
                    && (candidate.hit.kind == hits[0].kind || terms.body_score(&candidate.hit) < 2)
                {
                    continue;
                }
                let key = (
                    candidate.hit.path.clone(),
                    candidate.hit.start_line,
                    candidate.hit.end_line,
                    // A long physical line may contain several distinct passages.
                    candidate.hit.text.clone(),
                );
                let count = file_counts.entry(candidate.hit.path.clone()).or_insert(0);
                if *count >= 3 || (*count == 2 && !terms.supporting_code(&candidate.hit))
                    || seen.contains(&key) {
                    continue;
                }
                let Some(file) = files::verify(
                    &candidate.source,
                    &candidate.hit.relative_path,
                    &mut git_checks,
                ) else {
                    continue;
                };
                if file.revision != candidate.hit.revision {
                    continue;
                }
                if let Some((graph, location)) = graph {
                    if file.commit.as_deref() != Some(graph.commit())
                        || !graph.unchanged(&candidate.source.path)
                        || !graphify_evidence::matches(&file.text, &location)
                    {
                        continue;
                    }
                }
                let Some(allow_cloud) = still_allowed(&connection, &candidate.source.id, scope, cloud)?
                else {
                    continue;
                };
                candidate.hit.allow_cloud = allow_cloud;
                candidate.hit.commit = file.commit;
                candidate.hit.dirty = candidate.hit.kind == Kind::Git && candidate.hit.commit.is_none();
                let declaration = candidate.hit.start_line;
                let api = candidate.align_api(&file.text);
                if graph_query.is_none()
                    || (descriptive_flow && !graph_roots.contains(&candidate.source.root_id))
                {
                    let expanded = !api && kind == Some(Kind::Git)
                        && candidate.align_routine(&file.text, true);
                    if !expanded && candidate.hit.kind == Kind::Git {
                        candidate.complete_body(&file.text, declaration);
                    }
                }
                // Several local declarations may now point to the same body.
                // Do not spend another slot on a passage fully covered above.
                if kind == Some(Kind::Git) && hits.iter().any(|old| {
                    old.path == candidate.hit.path
                        && old.start_line <= candidate.hit.start_line
                        && old.end_line >= candidate.hit.end_line
                        && old.text.contains(&candidate.hit.text)
                }) {
                    continue;
                }
                seen.insert(key);
                *count += 1;
                if need_alternate {
                    alternate = Some(candidate.hit);
                } else {
                    hits.push(candidate.hit);
                }
            }
            if let Some(alternate) = alternate {
                hits[limit - 1] = alternate;
            }
            if hits.len() == limit {
                break;
            }
        }
        keep_searching(&hits);
        Ok(hits)
    }

    fn graph_candidates(
        &self,
        connection: &Connection,
        lexical: &[Candidate],
        terms: &files::SearchTerms,
        direction: graphify::Direction,
        leading: usize,
    ) -> Vec<GraphCandidate> {
        let eligible = {
            let graphs = self.graphs();
            lexical
                .iter()
                .filter_map(|candidate| {
                    let cached = graphs.get(&candidate.source.root_id)?;
                    (cached.checkout.is_some()
                        && candidate.hit.commit.as_deref() == Some(cached.graph.commit())
                        && terms.exact_score(&candidate.hit) > 0)
                        .then_some((candidate, Arc::clone(cached)))
                })
                .collect::<Vec<_>>()
        };
        let mut seen_sources = HashSet::new();
        let mut related = Vec::new();
        let mut seen_fragments: HashSet<_> = lexical
            .iter()
            .take(leading)
            .map(|candidate| candidate.fragment_id.clone())
            .collect();
        let Ok(mut statement) = connection.prepare(&format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_fragments g
             JOIN local_files f ON g.file_id=f.id JOIN local_sources s ON s.root_id=f.source_id
             WHERE s.id=?1 AND f.path=?2 AND g.start_line<=?3 AND g.end_line>=?3
             ORDER BY g.start_line DESC LIMIT 1"
        )) else {
            return related;
        };
        for (seed, cached) in &eligible {
            if related.len() >= MAX_GRAPH_FRAGMENTS
                || seen_sources.len() >= MAX_GRAPH_SOURCES_PER_QUERY
            {
                break;
            }
            let source = &seed.source;
            let graph = &cached.graph;
            if !seen_sources.insert(&source.root_id) || !graph.unchanged(&source.path) {
                continue;
            }
            let seeds: Vec<_> = eligible
                .iter()
                .filter(|(candidate, _)| candidate.source.root_id == source.root_id)
                .take(4)
                .map(|(candidate, _)| graphify::Seed {
                    path: &candidate.hit.relative_path,
                    start_line: candidate.hit.start_line,
                    end_line: candidate.hit.end_line,
                    heading: candidate.hit.heading.as_deref(),
                })
                .collect();
            let neighbors = graph.neighbors(&seeds, direction, terms.prefers_tests());
            if neighbors.is_empty()
                || !cached.checkout.as_ref().is_some_and(|stamp| stamp.unchanged(&source.path))
                || !files::checkout_matches(&source.path, graph.commit())
            {
                continue;
            }
            for location in neighbors {
                let (Some(path), Ok(line)) = (location.path.to_str(), i64::try_from(location.line)) else {
                    continue;
                };
                if let Ok(candidate) =
                    statement.query_row(params![source.id, path, line], read_candidate)
                {
                    if !seen_fragments.insert(candidate.fragment_id.clone()) {
                        continue;
                    }
                    related.push(GraphCandidate {
                        graph: Arc::clone(graph),
                        location,
                        candidate,
                    });
                    if related.len() == MAX_GRAPH_FRAGMENTS {
                        break;
                    }
                }
            }
        }
        related
    }

    fn candidates(
        &self,
        connection: &Connection,
        scope: SearchScope<'_>,
        (expression, limit): (&str, i64),
        cloud: bool,
        kinds: &[String],
        mut keep_searching: impl FnMut() -> bool,
    ) -> Result<Vec<Candidate>> {
        // Select the same grant as GRANT, once per root before matching FTS rows.
        let grants = format!(
            "grants AS MATERIALIZED (
                SELECT root_id, {ROOT_GRANT} AS source_id
                FROM local_sources s WHERE {SCOPE_FILTER} AND (?4=0 OR allow_cloud=1)
                AND s.kind=?6 GROUP BY root_id
            )"
        );
        // Sort only permitted row IDs and ranks. Fetch the passage, metadata
        // and grant details once the bounded shortlist is known.
        let mut stmt = connection.prepare(&format!(
            "WITH {grants}, shortlist AS MATERIALIZED (
                SELECT g.rowid AS fragment, grants.source_id, bm25(local_fts,5.0,5.0,4.0,1.0) AS fts_rank
                FROM local_fts JOIN local_fragments g ON local_fts.rowid=g.rowid
                JOIN local_files f ON f.id=g.file_id JOIN grants ON grants.root_id=f.source_id
                WHERE local_fts MATCH ?5
                ORDER BY fts_rank,f.path,g.start_line,g.end_line,g.rowid LIMIT ?7
            )
            SELECT {CANDIDATE_COLUMNS}, shortlist.fts_rank FROM shortlist
            JOIN local_fragments g ON g.rowid=shortlist.fragment
            JOIN local_files f ON f.id=g.file_id JOIN local_sources s ON s.id=shortlist.source_id"
        )).map_err(index_error)?;
        // A large Git repository can fill the mixed FTS shortlist before any
        // matching Obsidian note reaches the shared relevance ranking.
        let mut ranked = Vec::new();
        for kind in kinds {
            if !keep_searching() {
                break;
            }
            let rows = stmt
                .query_map(
                    params![
                        scope.meeting_id,
                        scope.profile,
                        scope.project,
                        cloud,
                        expression,
                        kind,
                        limit,
                    ],
                    |row| Ok((read_candidate(row)?, row.get::<_, f64>("fts_rank")?)),
                )
                .map_err(index_error)?;
            for row in rows {
                ranked.push(row.map_err(index_error)?);
            }
        }
        // The outer SELECT need not preserve CTE order. Sort all granted
        // kinds together by rank, then fragment ID for deterministic ties.
        let mut candidates = order_candidates(ranked);
        let link_queries = linked_note_queries(&candidates);
        if link_queries.is_empty() {
            return Ok(candidates);
        }
        let mut candidate_ids: HashSet<String> = candidates
            .iter()
            .map(|result| result.fragment_id.clone())
            .collect();
        let mut linked = connection.prepare(&format!(
            "WITH {grants} SELECT {CANDIDATE_COLUMNS} FROM local_fts JOIN local_fragments g ON local_fts.rowid=g.rowid
             JOIN local_files f ON f.id=g.file_id JOIN grants ON grants.root_id=f.source_id
             JOIN local_sources s ON s.id=grants.source_id
             WHERE local_fts MATCH ?5
             ORDER BY bm25(local_fts,6.0,3.0,3.0,0.0),f.path,g.start_line,g.end_line,g.rowid LIMIT 2"
        )).map_err(index_error)?;
        for query in link_queries {
            if !keep_searching() {
                break;
            }
            let rows = linked
                .query_map(
                    params![
                        scope.meeting_id,
                        scope.profile,
                        scope.project,
                        cloud,
                        query,
                        Kind::Obsidian.as_str(),
                    ],
                    read_candidate,
                )
                .map_err(index_error)?;
            for row in rows {
                let candidate = row.map_err(index_error)?;
                if candidate_ids.insert(candidate.fragment_id.clone()) {
                    candidates.push(candidate);
                }
            }
        }
        Ok(candidates)
    }

    fn citation_candidate(
        connection: &Connection,
        scope: SearchScope<'_>,
        id: &str,
    ) -> Result<Option<Candidate>> {
        let mut lookup = connection
            .prepare_cached(&format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_fragments g JOIN local_files f ON f.id=g.file_id
            JOIN local_sources s ON s.id={GRANT} WHERE g.id=?5"
        ))
            .map_err(index_error)?;
        lookup
            .query_row(
                params![scope.meeting_id, scope.profile, scope.project, false, id],
                read_candidate,
            )
            .optional()
            .map_err(index_error)
    }

    /// Verify everything a prior reply could have read. Batch Git path checks
    /// per source, then compare the current bytes with each saved revision.
    pub fn revisions_current(
        &self,
        scope: SearchScope<'_>,
        citation_ids: &[String],
    ) -> Result<bool> {
        if citation_ids.is_empty() {
            return Ok(true);
        }
        if !self.path.exists() {
            return Ok(false);
        }
        let connection = self.open()?;
        let mut candidates = Vec::with_capacity(citation_ids.len());
        for citation_id in citation_ids {
            let (id, revision) = parse_citation(citation_id)?;
            let Some(candidate) = Self::citation_candidate(&connection, scope, id)? else {
                return Ok(false);
            };
            if candidate.hit.revision != revision {
                return Ok(false);
            }
            candidates.push(candidate);
        }
        let mut git_checks = files::prepare_git_checks(candidates.iter().map(|candidate| {
            (
                candidate.source.clone(),
                candidate.hit.relative_path.clone(),
            )
        }));
        for candidate in candidates {
            let current = files::verify(
                &candidate.source,
                &candidate.hit.relative_path,
                &mut git_checks,
            );
            if !current.is_some_and(|file| file.revision == candidate.hit.revision)
                || still_allowed(&connection, &candidate.source.id, scope, false)?.is_none()
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The notes of the small folders that can go to the cloud, in full. As in a search, none
    /// that changed after it was indexed.
    pub(super) fn notes(&self, scope: SearchScope<'_>) -> Result<Vec<ContextHit>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let mut sources = self.sources(scope)?;
        sources.retain(|source| source.kind == Kind::Obsidian && source.allow_gemini && source.files <= SMALL_FOLDER);
        // Two authorizations of one folder count once, with the one that a search uses.
        sources.sort_by(|a, b| (&a.root_id, b.whole_files, &a.id).cmp(&(&b.root_id, a.whole_files, &b.id)));
        sources.dedup_by(|next, first| next.root_id == first.root_id);
        let connection = self.open()?;
        let mut notes = Vec::new();
        for source in sources {
            let paths: Vec<PathBuf> = connection.prepare_cached("SELECT path FROM local_files WHERE source_id=?1 ORDER BY path")
                .map_err(index_error)?
                .query_map([&source.root_id], |row| row.get::<_, String>(0).map(PathBuf::from))
                .map_err(index_error)?
                .collect::<rusqlite::Result<_>>()
                .map_err(index_error)?;
            let mut read = Vec::new();
            for path in paths {
                let passages = completion::passages(&connection, &source.id, &path)?;
                if files::verify(&source, &path, &mut HashMap::new())
                    .is_some_and(|file| passages.iter().all(|passage| passage.hit.revision == file.revision))
                {
                    read.extend(passages.into_iter().map(|passage| passage.hit));
                }
            }
            // The permission can go while the files are checked.
            if still_allowed(&connection, &source.id, scope, true)?.is_some() {
                notes.extend(read);
            }
        }
        Ok(notes)
    }

    pub fn resolve(&self, scope: SearchScope<'_>, citation_id: &str) -> Result<ResolvedCitation> {
        let (id, revision) = parse_citation(citation_id)?;
        let connection = self.open()?;
        let mut candidate = Self::citation_candidate(&connection, scope, id)?
            .ok_or(tr("El pasaje ya no está disponible en las fuentes autorizadas", "The passage is no longer available in the authorized sources"))?;
        let file = files::verify(
            &candidate.source,
            &candidate.hit.relative_path,
            &mut HashMap::new(),
        )
        .ok_or(tr("La fuente cambió de ubicación o ya no está disponible", "The source has moved or is no longer available"))?;
        if file.revision != candidate.hit.revision {
            let chunks =
                files::fragments(&candidate.source, &candidate.hit.relative_path, &file.text);
            let chunk = chunks
                .into_iter()
                .find(|chunk| {
                    fragment_id(
                        &candidate.source.root_id,
                        &candidate.hit.relative_path,
                        &chunk.key,
                    ) == id
                })
                .ok_or(tr("El pasaje cambió y ya no se encuentra en la fuente", "The passage changed and is no longer in the source"))?;
            candidate.hit.title = chunk.title;
            candidate.hit.heading = chunk.heading;
            candidate.hit.block = chunk.block;
            candidate.hit.text = chunk.text;
            candidate.hit.start_line = chunk.start_line;
            candidate.hit.end_line = chunk.end_line;
        }
        let Some(allow_cloud) = still_allowed(&connection, &candidate.source.id, scope, false)?
        else {
            return Err(tr("La fuente local ya no está vinculada", "The local source is no longer linked").into());
        };
        candidate.hit.allow_cloud = allow_cloud;
        candidate.hit.revision = file.revision;
        candidate.hit.commit = file.commit;
        candidate.hit.dirty = candidate.hit.kind == Kind::Git && candidate.hit.commit.is_none();
        candidate.hit.id = citation(&candidate.fragment_id, &candidate.hit.revision);
        let changed = revision != candidate.hit.revision;
        if citation_id.ends_with(COMPLETE_BODY_CITATION) {
            let declaration = candidate.hit.start_line;
            candidate.align_api(&file.text);
            if !candidate.complete_body(&file.text, declaration) && !changed {
                return Err(tr("La función ya no está disponible", "The function is no longer available").into());
            }
        }
        if citation_id.ends_with(FILE_CITATION) && !candidate.align_file(&file.text, true) && !changed {
            return Err(tr("El archivo ya no está disponible", "The file is no longer available").into());
        }
        if let Some(end) = block_end(citation_id).filter(|_| !changed) {
            if !candidate.extend(&file.text.lines().collect::<Vec<_>>(), end) {
                return Err(tr("El pasaje ya no está disponible", "The passage is no longer available").into());
            }
        }
        if citation_id.ends_with(DECLARATION_CITATION) && !candidate.align_declaration(&file.text) && !changed {
            return Err(tr("La función ya no está disponible", "The function is no longer available").into());
        }
        if citation_id.ends_with(API_CITATION) && !candidate.align_api(&file.text) && !changed {
            return Err(tr("El pasaje de la API ya no está disponible", "The API passage is no longer available").into());
        }
        let documented = citation_id.ends_with(DOCUMENTED_ROUTINE_CITATION);
        if documented || citation_id.ends_with(ROUTINE_CITATION) {
            let aligned = candidate.align_routine(&file.text, documented);
            if !changed && (!aligned || candidate.hit.id != citation_id) {
                return Err(tr("La función ya no está disponible", "The function is no longer available").into());
            }
        }
        Ok(ResolvedCitation {
            changed,
            hit: candidate.hit,
        })
    }

    /// Bring the index behind an authorisation up to date.
    pub fn refresh(&self, source_id: &str) -> Result<()> {
        let root = source_by_id(&self.open()?, source_id)?.root_id;
        self.refresh_root(&root)
    }

    fn refresh_root(&self, root_id: &str) -> Result<()> {
        {
            let mut active = self.active();
            if active.contains_key(root_id) {
                return Ok(());
            }
            active.insert(root_id.to_owned(), false);
        }
        let result = self.reconcile(root_id);
        if let Err(error) = &result {
            if let Ok(connection) = self.open_write() {
                let _writer = self.lock_writer();
                let _ = connection.execute(
                    "UPDATE local_sources SET error=?2 WHERE root_id=?1",
                    params![root_id, error],
                );
            }
        }
        self.active().remove(root_id);
        result
    }

    fn reconcile(&self, root_id: &str) -> Result<()> {
        let mut connection = self.open_write()?;
        let Some(source) = connection
            .query_row(
                &format!("SELECT {SOURCE_COLUMNS} FROM local_sources s WHERE s.root_id=?1 ORDER BY s.id LIMIT 1"),
                [root_id],
                read_source,
            )
            .optional()
            .map_err(index_error)?
        else {
            return Ok(());
        };
        let scanned = files::enumerate(&source)?;
        let graph = (source.kind == Kind::Git).then(|| self.read_graph(&source)).flatten();
        let graph_commit = graph.as_ref().map(|graph| graph.commit());
        let mut checkout = graph_commit
            .filter(|commit| scanned.is_at(commit))
            .map(|_| files::CheckoutStamp::default());
        let old = {
            let mut stmt = connection
                .prepare("SELECT path,revision,commit_id,stamp FROM local_files WHERE source_id=?1")
                .map_err(index_error)?;
            let rows = stmt
                .query_map([root_id], |row| {
                    Ok((
                        PathBuf::from(row.get::<_, String>(0)?),
                        (
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                        ),
                    ))
                })
                .map_err(index_error)?;
            rows.collect::<rusqlite::Result<HashMap<_, _>>>()
                .map_err(index_error)?
        };
        // The first pass of each run reads every file, so a change in the rules that
        // exclude or split a file takes effect. Later passes only read files whose
        // size or dates changed, unless Git moved to another commit.
        let head = scanned.head();
        let trust_stamps = self.heads().get(root_id) == Some(&head);
        let mut present = HashSet::new();
        let mut restamp = Vec::new();
        // Replacing many unchanged files one fragment at a time forces a
        // secure FTS delete for each row. Stage metadata only for a large
        // tokenizer upgrade. Small edits keep the incremental path.
        let bulk = old.iter().filter(|(path, (_, _, stamp))| {
            files::needs_reindex(path, stamp.as_deref(), "")
        }).take(64).count() == 64;
        let mut upgrades = Vec::new();
        let mut source_bytes = 0usize;
        for path in &scanned.paths {
            if self.active().get(root_id) == Some(&true) {
                return Ok(());
            }
            let absolute = files::absolute_path(&source, path);
            let before = files::FileStamp::read(&absolute);
            let token = before.as_ref().map(|stamp| stamp.token(path));
            if let (true, Some(stamp), Some((_, commit, stored))) = (trust_stamps, &before, old.get(path)) {
                if token.is_some() && &token == stored {
                    if checkout.is_some() && commit.as_deref() != graph_commit {
                        checkout = None;
                    }
                    source_bytes = source_bytes.saturating_add(stamp.len());
                    if source_bytes > files::source_byte_limit() {
                        return Err(tr("La fuente supera el límite total de texto indexable", "The source exceeds the indexable text limit").into());
                    }
                    present.insert(path.clone());
                    if let (Some(checkout), Some(stamp)) = (&mut checkout, before) {
                        checkout.insert(path, stamp);
                    }
                    continue;
                }
            }
            let file = scanned.load(&source, path);
            let stable = before
                .filter(|before| files::FileStamp::read(&absolute).as_ref() == Some(before));
            let token = stable.as_ref().map(|stamp| stamp.token(path));
            if let Some(stamp) = &mut checkout {
                let unchanged = stable.filter(|_| {
                    file.as_ref().is_none_or(|file| file.commit.as_deref() == graph_commit)
                });
                match unchanged {
                    Some(before) => stamp.insert(path, before),
                    None => checkout = None,
                }
            }
            let Some(file) = file else {
                continue;
            };
            source_bytes = source_bytes.saturating_add(file.text.len());
            if source_bytes > files::source_byte_limit() {
                return Err(tr("La fuente supera el límite total de texto indexable", "The source exceeds the indexable text limit").into());
            }
            present.insert(path.clone());
            if let Some((revision, commit, stored)) = old.get(path) {
                // A commit moves every file of its repository. The ones with the same text keep their passages.
                if *revision == file.revision && !files::needs_reindex(path, stored.as_deref(), &file.text) {
                    if *stored != token || *commit != file.commit {
                        restamp.push((path.clone(), file.commit, token));
                    }
                    continue;
                }
            }
            let chunks = files::fragments(&source, path, &file.text);
            if chunks.is_empty() {
                present.remove(path);
                continue;
            }
            if bulk && old.get(path).is_some_and(|(revision, ..)| revision == &file.revision) {
                if let Some(update) = metadata_upgrade(&connection, root_id, path, &file, &chunks, token.as_deref())? {
                    upgrades.push(update);
                    continue;
                }
            }
            let _writer = self.lock_writer();
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(index_error)?;
            let exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM local_sources WHERE root_id=?1)",
                    [root_id],
                    |row| row.get(0),
                )
                .map_err(index_error)?;
            if !exists {
                return Ok(());
            }
            replace_file(&tx, root_id, path, &file, &chunks, token.as_deref())?;
            tx.commit().map_err(index_error)?;
        }
        let writer = self.lock_writer();
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(index_error)?;
        if !upgrades.is_empty() {
            if self.active().get(root_id) != Some(&false) || !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM local_sources WHERE root_id=?1)",
                [root_id], |row| row.get::<_, bool>(0),
            ).map_err(index_error)? {
                return Ok(());
            }
            apply_metadata_upgrades(&tx, root_id, &upgrades).map_err(index_error)?;
        }
        {
            let mut remove = tx
                .prepare("DELETE FROM local_files WHERE source_id=?1 AND path=?2")
                .map_err(index_error)?;
            for path in old.keys().filter(|path| !present.contains(*path)) {
                remove
                    .execute(params![root_id, path_text(path)?])
                    .map_err(index_error)?;
            }
            let mut stamp = tx
                .prepare("UPDATE local_files SET commit_id=?3,stamp=?4 WHERE source_id=?1 AND path=?2")
                .map_err(index_error)?;
            for (path, commit, token) in &restamp {
                stamp
                    .execute(params![root_id, path_text(path)?, commit, token])
                    .map_err(index_error)?;
            }
        }
        tx.execute(
            "UPDATE local_sources SET updated_at=?2,error=NULL WHERE root_id=?1",
            params![root_id, Utc::now().to_rfc3339()],
        )
        .map_err(index_error)?;
        tx.commit().map_err(index_error)?;
        drop(writer);
        if self.active().get(root_id) == Some(&false) {
            self.heads().insert(root_id.to_owned(), head);
        }
        if source.kind == Kind::Git {
            self.publish_graph(&source, graph, checkout);
        }
        Ok(())
    }

    fn read_graph(&self, source: &LocalSource) -> Option<Arc<graphify::Graph>> {
        let cached = self.graphs().get(&source.root_id).map(|cached| Arc::clone(&cached.graph));
        cached.filter(|graph| graph.unchanged(&source.path))
            .or_else(|| graphify::Graph::load(&source.path).map(Arc::new))
    }

    fn publish_graph(
        &self,
        source: &LocalSource,
        graph: Option<Arc<graphify::Graph>>,
        checkout: Option<files::CheckoutStamp>,
    ) {
        // Revocation can happen during parsing. Keep it serialized with cache publication.
        let active = self.active();
        if active.get(&source.root_id) != Some(&false) {
            return;
        }
        let mut graphs = self.graphs();
        if let Some(graph) = graph {
            graphs.insert(source.root_id.clone(), Arc::new(CachedGraph { graph, checkout }));
        } else {
            graphs.remove(&source.root_id);
        }
    }
}

pub(super) fn requests_graph(query: &str) -> bool {
    graph_direction(query).is_some()
}

fn graph_direction(query: &str) -> Option<(graphify::Direction, usize)> {
    use graphify::Direction;

    let query = query.to_lowercase();
    // "Trace" can ask for evaluating a function on concrete input. Do
    // not trade the source definition and helpers for graph neighbours
    // unless the question also asks about structure or dependencies.
    let concrete_trace = (query.starts_with("trace ") || query.contains(" trace "))
        && (query.contains(['[', '(', '\'']) || query.bytes().any(|b| b.is_ascii_digit()))
        && [" for ", " with ", " on ", " input", " value", " output", " return"]
            .iter().any(|cue| query.contains(cue))
        && !["stack trace", "trace id", "request id", " span", "service", " request", " path"]
            .iter().any(|cue| query.contains(cue));

    // Match graph vocabulary as words. A caller in a proposed edit, an
    // invoice amount ("importe") or an identifier such as "callbackFlow"
    // should not switch off the extra evidence slots for a manual question.
    let structural = query.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| {
        matches!(word,
            "arquitectura" | "architecture" | "flujo" | "flujos" | "flow" | "flows" |
            "recorrido" | "recorridos" | "llama" | "llaman" | "llamada" | "llamadas" |
            "llamar" | "llamando" | "llamado" | "llamados" | "importar" | "importado" |
            "calls" | "import" | "imports" | "importa" | "importan" | "imported" |
            "importación" | "importacion" | "importaciones" | "importing" | "dependency" | "dependencies" |
            "dependencia" | "dependencias" | "depends" | "depende" | "dependen")
            || word.starts_with("interact")
    });

    if ["quién llama", "quien llama", "quiénes llaman", "quien invoca", "quién invoca", "quién usa", "quien usa", "who calls", "callers", "called by", "llamadores de", "es el llamador de"]
        .iter().any(|phrase| query.contains(phrase))
    {
        Some((Direction::Incoming, 1))
    } else if ["what depends on", "qué depende de", "impact", "afect", "affect"]
        .iter().any(|phrase| query.contains(phrase))
    {
        Some((Direction::Incoming, 2))
    } else if ["a qué llama", "a que llama", "sus dependencias", "its dependencies", "callees", "dependencies of"]
        .iter().any(|phrase| query.contains(phrase))
    {
        Some((Direction::Outgoing, 2))
    } else if (query.contains("trace") && !concrete_trace)
        || structural || query.contains("call graph")
    {
        Some((Direction::Both, 2))
    } else {
        None
    }
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| tr("La ruta contiene caracteres que no se pueden indexar", "The path contains characters that cannot be indexed").into())
}

fn index_error(error: rusqlite::Error) -> String {
    if matches!(error, rusqlite::Error::SqliteFailure(failure, _)
        if failure.code == rusqlite::ErrorCode::OperationInterrupted)
    {
        return tr("La búsqueda en fuentes locales superó el tiempo de espera", "Searching local sources timed out").into();
    }
    log::warn!("Local context SQLite operation failed: {error}");
    if matches!(error, rusqlite::Error::SqliteFailure(failure, _)
        if matches!(failure.code, rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked))
    {
        return tr("El índice de fuentes locales está ocupado. Vuelve a intentarlo en unos segundos.", "The local sources index is busy. Try again in a few seconds.")
            .into();
    }
    tr("No se pudo acceder al índice de fuentes locales", "Could not access the local sources index").into()
}

fn read_source(row: &Row<'_>) -> rusqlite::Result<LocalSource> {
    let kind: String = row.get(1)?;
    let scope_kind: String = row.get(4)?;
    let scope_id = row.get(5)?;
    Ok(LocalSource {
        id: row.get(0)?,
        kind: if kind == "git" {
            Kind::Git
        } else {
            Kind::Obsidian
        },
        label: row.get(2)?,
        path: PathBuf::from(row.get::<_, String>(3)?),
        scope: match scope_kind.as_str() {
            "profile" => Scope::Profile(scope_id),
            "project" => Scope::Project(scope_id),
            _ => Scope::Meeting(scope_id),
        },
        allow_gemini: row.get(6)?,
        updated_at: row.get(7)?,
        error: row.get(8)?,
        files: row.get(9)?,
        indexing: false,
        single_file: row.get(10)?,
        root_id: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
        whole_files: row.get(12)?,
    })
}

fn read_candidate(row: &Row<'_>) -> rusqlite::Result<Candidate> {
    let source = read_source(row)?;
    let relative_path = PathBuf::from(row.get::<_, String>(13)?);
    let fragment_id: String = row.get(16)?;
    let revision: String = row.get(14)?;
    let commit: Option<String> = row.get(15)?;
    let path = files::absolute_path(&source, &relative_path);
    let hit = ContextHit {
        id: citation(&fragment_id, &revision),
        source_id: source.id.clone(),
        kind: source.kind,
        label: source.label.clone(),
        title: row.get(17)?,
        text: row.get(22)?,
        path,
        relative_path,
        heading: row.get(18)?,
        block: row.get(19)?,
        start_line: row.get::<_, u32>(20)? as usize,
        end_line: row.get::<_, u32>(21)? as usize,
        revision,
        dirty: source.kind == Kind::Git && commit.is_none(),
        commit,
        allow_cloud: source.allow_gemini,
    };
    Ok(Candidate {
        source,
        fragment_id,
        metadata: row.get(23)?,
        hit,
    })
}

fn source_by_id(connection: &Connection, id: &str) -> Result<LocalSource> {
    connection
        .query_row(
            &format!("SELECT {SOURCE_COLUMNS} FROM local_sources s WHERE s.id=?1"),
            [id],
            read_source,
        )
        .optional()
        .map_err(index_error)?
        .ok_or_else(|| tr("La fuente local ya no está vinculada", "The local source is no longer linked").into())
}

fn still_allowed(
    connection: &Connection,
    id: &str,
    scope: SearchScope<'_>,
    cloud: bool,
) -> Result<Option<bool>> {
    let source = connection
        .query_row(
            &format!("SELECT {SOURCE_COLUMNS} FROM local_sources s WHERE s.id=?1
                AND NOT EXISTS(SELECT 1 FROM local_exclusions e WHERE e.meeting_id=?2 AND e.source_id=s.id)"),
            params![id,scope.meeting_id],
            read_source,
        )
        .optional()
        .map_err(index_error)?;
    Ok(source
        .filter(|source| source.scope.authorized(scope) && (!cloud || source.allow_gemini))
        .map(|source| source.allow_gemini))
}

fn hexadecimal(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        result.push(DIGITS[(byte >> 4) as usize] as char);
        result.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    result
}

fn fragment_id(source_id: &str, path: &Path, chunk_key: &str) -> String {
    hexadecimal(&Sha256::digest(format!(
        "{source_id}\0{}\0{chunk_key}",
        path.to_string_lossy()
    )))
}

fn citation(id: &str, revision: &str) -> String {
    format!("{id}:{revision}")
}

fn parse_citation(id: &str) -> Result<(&str, &str)> {
    let id = id.strip_suffix(API_CITATION)
        .or_else(|| id.strip_suffix(ROUTINE_CITATION))
        .or_else(|| id.strip_suffix(DOCUMENTED_ROUTINE_CITATION))
        .or_else(|| id.strip_suffix(COMPLETE_BODY_CITATION))
        .or_else(|| id.strip_suffix(FILE_CITATION))
        .or_else(|| id.strip_suffix(DECLARATION_CITATION))
        .or_else(|| block_end(id).and_then(|_| Some(id.rsplit_once(BLOCK_CITATION)?.0)))
        .unwrap_or(id);
    let (fragment, revision) = id.split_once(':').ok_or(tr("Cita local inválida", "Invalid local citation"))?;
    if ![fragment, revision]
        .into_iter()
        .all(|part| part.len() == 64 && part.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(tr("Cita local inválida", "Invalid local citation").into());
    }
    Ok((fragment, revision))
}

struct MetadataUpgrade {
    file_id: i64,
    path: String,
    revision: String,
    stamp: Option<String>,
    commit: Option<String>,
    changes: Vec<(i64, String, String)>,
}

/// A metadata upgrade need not replace unchanged passages. Check every
/// citation against its indexed passage before touching the external FTS
/// index. An older splitter or any different content uses the normal rebuild.
fn metadata_upgrade(
    tx: &Connection,
    source: &str,
    path: &Path,
    file: &files::IndexedFile,
    chunks: &[files::Fragment],
    stamp: Option<&str>,
) -> Result<Option<MetadataUpgrade>> {
    let Some(file_id) = tx
        .query_row(
            "SELECT id FROM local_files WHERE source_id=?1 AND path=?2 AND revision=?3",
            params![source, path_text(path)?, file.revision],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(index_error)?
    else {
        return Ok(None);
    };
    let mut changes = Vec::new();
    {
        let mut read = tx
            .prepare(
                "SELECT rowid,id,title,heading,block,start_line,end_line,text,metadata
             FROM local_fragments WHERE file_id=?1 ORDER BY rowid",
            )
            .map_err(index_error)?;
        let mut rows = read.query([file_id]).map_err(index_error)?;
        for chunk in chunks {
            let Some(row) = rows.next().map_err(index_error)? else {
                return Ok(None);
            };
            if row.get::<_, String>(1).map_err(index_error)?
                != fragment_id(source, path, &chunk.key)
                || row.get::<_, String>(2).map_err(index_error)? != chunk.title
                || row.get::<_, Option<String>>(3).map_err(index_error)? != chunk.heading
                || row.get::<_, Option<String>>(4).map_err(index_error)? != chunk.block
                || row.get::<_, i64>(5).map_err(index_error)? != chunk.start_line as i64
                || row.get::<_, i64>(6).map_err(index_error)? != chunk.end_line as i64
                || row.get::<_, String>(7).map_err(index_error)? != chunk.text
            {
                return Ok(None);
            }
            if row.get::<_, String>(8).map_err(index_error)? != chunk.metadata {
                changes.push((row.get::<_, i64>(0).map_err(index_error)?, row.get::<_, String>(1).map_err(index_error)?, chunk.metadata.clone()));
            }
        }
        if rows.next().map_err(index_error)?.is_some() {
            return Ok(None);
        }
    }
    Ok(Some(MetadataUpgrade {
        file_id,
        path: path_text(path)?.to_owned(),
        revision: file.revision.clone(),
        stamp: stamp.map(str::to_owned),
        commit: file.commit.clone(),
        changes,
    }))
}

// The scan runs outside the writer lock. Recheck the file and fragment
// identities in the transaction. A concurrent replacement aborts the whole
// upgrade, including the version stamps, so the next refresh can retry.
fn apply_metadata_upgrades(
    tx: &Transaction<'_>,
    root: &str,
    updates: &[MetadataUpgrade],
) -> rusqlite::Result<()> {
    let mut stamp = tx.prepare(
        "UPDATE local_files SET stamp=?1,commit_id=?2
         WHERE id=?3 AND source_id=?4 AND path=?5 AND revision=?6",
    )?;
    let mut write = tx.prepare(
        "UPDATE local_fragments SET metadata=?1 WHERE rowid=?2 AND file_id=?3 AND id=?4",
    )?;
    for update in updates {
        if stamp.execute(params![update.stamp, update.commit, update.file_id, root, update.path, update.revision])? != 1 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        for (row, id, metadata) in &update.changes {
            if write.execute(params![metadata, row, update.file_id, id])? != 1 {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
        }
    }
    // Only INSERT and DELETE have triggers. Rebuild once with the same
    // secure-delete settings before making changed metadata visible.
    if updates.iter().any(|update| !update.changes.is_empty()) {
        tx.execute("INSERT INTO local_fts(local_fts) VALUES('rebuild')", [])?;
    }
    Ok(())
}

fn replace_file(
    tx: &Transaction<'_>,
    source: &str,
    path: &Path,
    file: &files::IndexedFile,
    chunks: &[files::Fragment],
    stamp: Option<&str>,
) -> Result<()> {
    let relative = path_text(path)?;
    tx.execute(
        "DELETE FROM local_files WHERE source_id=?1 AND path=?2",
        params![source, relative],
    )
    .map_err(index_error)?;
    tx.execute(
        "INSERT INTO local_files(source_id,path,revision,commit_id,stamp) VALUES (?1,?2,?3,?4,?5)",
        params![source, relative, file.revision, file.commit, stamp],
    )
    .map_err(index_error)?;
    let file_id = tx.last_insert_rowid();
    let mut insert = tx.prepare("INSERT INTO local_fragments(id,file_id,title,heading,block,start_line,end_line,metadata,text)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)").map_err(index_error)?;
    for chunk in chunks {
        insert
            .execute(params![
                fragment_id(source, path, &chunk.key),
                file_id,
                chunk.title,
                chunk.heading,
                chunk.block,
                chunk.start_line as i64,
                chunk.end_line as i64,
                chunk.metadata,
                chunk.text
            ])
            .map_err(index_error)?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSourceRequest {
    meeting_id: Option<String>,
    profile: Option<Profile>,
    /// The session that adds a profile source.
    current_meeting_id: Option<String>,
    kind: Kind,
    path: PathBuf,
    #[serde(default)]
    allow_gemini: bool,
    #[serde(default)]
    whole_files: bool,
}

fn profile_name(profile: Profile) -> &'static str {
    match profile {
        Profile::Meeting => "meeting",
        Profile::Interview => "interview",
    }
}

fn background_refresh(index: Index, ids: Vec<String>) {
    tauri::async_runtime::spawn_blocking(move || {
        for id in ids {
            let _ = index.refresh(&id);
        }
    });
}

pub fn start_refresh(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let index = app.state::<Index>().inner().clone();
        match tauri::async_runtime::spawn_blocking(move || index.sweep_orphans()).await {
            Ok(Ok(removed)) if removed > 0 => {
                log::info!("Local context released {removed} passages left by removed copies")
            }
            Ok(Err(error)) => log::warn!("{error}"),
            _ => {}
        }
        let mut timer = tokio::time::interval(REFRESH_INTERVAL);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            timer.tick().await;
            let index = app.state::<Index>().inner().clone();
            let result = tauri::async_runtime::spawn_blocking(move || -> Result<()> {
                if !index.path.exists() {
                    return Ok(());
                }
                let connection = index.open()?;
                let mut stmt = connection
                    .prepare(
                        "SELECT root_id FROM local_sources WHERE root_id IS NOT NULL
                         GROUP BY root_id ORDER BY min(updated_at) NULLS FIRST,root_id",
                    )
                    .map_err(index_error)?;
                let ids = stmt
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(index_error)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(index_error)?;
                drop(stmt);
                drop(connection);
                for id in ids {
                    let _ = index.refresh_root(&id);
                }
                Ok(())
            })
            .await;
            if let Ok(Err(error)) = result {
                log::warn!("{error}");
            }
        }
    });
}

#[tauri::command]
pub fn wb_local_context_list(
    app: AppHandle,
    index: State<'_, Index>,
    meeting_id: Option<String>,
    profile: Option<Profile>,
) -> Result<Vec<LocalSource>> {
    let actual_profile = if let Some(id) = meeting_id.as_deref() {
        Some(memory::meeting_for(&app, id)?.profile)
    } else {
        profile
    };
    index.sources(SearchScope {
        meeting_id: meeting_id.as_deref().unwrap_or(""),
        profile: actual_profile.map(profile_name).unwrap_or(""),
        project: None,
    })
}

#[tauri::command]
pub async fn wb_local_context_link(
    app: AppHandle,
    index: State<'_, Index>,
    source: LocalSourceRequest,
) -> Result<LocalSource> {
    let scope = match (source.meeting_id, source.profile) {
        (Some(id), None) => Scope::Meeting(id),
        (None, Some(profile)) => Scope::Profile(profile_name(profile).into()),
        _ => return Err(tr("Elige una reunión o un perfil para la fuente", "Choose a meeting or profile for the source").into()),
    };
    let index = index.inner().clone();
    let worker = index.clone();
    let mut linked = tauri::async_runtime::spawn_blocking(move || {
        let (meeting_id, others) = match &scope {
            Scope::Meeting(id) => (Some(id.clone()), vec![]),
            _ => {
                let current = source.current_meeting_id;
                let profile = source.profile.ok_or_else(|| tr("Elige un perfil", "Choose a profile"))?;
                let others = memory::other_meetings(&app, profile, current.as_deref())?;
                (current, others)
            }
        };
        let add = || index.link(NewSource {
            kind: source.kind,
            path: source.path,
            scope,
            allow_cloud: source.allow_gemini,
            whole_files: source.whole_files,
        }, meeting_id.as_deref(), &others);
        if let Some(id) = &meeting_id {
            memory::with_meeting_write(&app, id, add)
        } else {
            add()
        }
    })
    .await
    .map_err(|_| tr("No se pudo vincular la fuente local", "Could not link the local source"))??;
    linked.indexing = true;
    background_refresh(worker, vec![linked.id.clone()]);
    Ok(linked)
}

#[tauri::command]
pub async fn wb_local_context_update(
    index: State<'_, Index>,
    source_id: String,
    allow_gemini: bool,
    whole_files: bool,
) -> Result<LocalSource> {
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || index.configure(&source_id, allow_gemini, whole_files))
        .await
        .map_err(|_| tr("No se pudo actualizar la fuente local", "Could not update the local source"))?
}

fn sessions(app: &AppHandle) -> Result<HashMap<String, Profile>> {
    let mut sessions = HashMap::new();
    for profile in [Profile::Meeting, Profile::Interview] {
        sessions.extend(memory::other_meetings(app, profile, None)?.into_iter().map(|id| (id, profile)));
    }
    Ok(sessions)
}

#[tauri::command]
pub async fn wb_local_context_undecided(app: AppHandle, index: State<'_, Index>) -> Result<Vec<UndecidedSource>> {
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || index.undecided(&sessions(&app)?))
        .await
        .map_err(|_| tr("No se pudieron consultar las fuentes locales", "Could not check the local sources"))?
}

#[tauri::command]
pub async fn wb_local_context_decide(app: AppHandle, index: State<'_, Index>, choices: Vec<WholeFilesChoice>) -> Result<()> {
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || index.decide(&sessions(&app)?, &choices))
        .await
        .map_err(|_| tr("No se pudieron actualizar las fuentes locales", "Could not update the local sources"))?
}

#[tauri::command]
pub fn wb_local_context_reindex(index: State<'_, Index>, source_id: String) -> Result<()> {
    source_by_id(&index.open()?, &source_id)?;
    background_refresh(index.inner().clone(), vec![source_id]);
    Ok(())
}

#[tauri::command]
pub async fn wb_local_context_unlink(index: State<'_, Index>, source_id: String) -> Result<()> {
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || index.revoke(&source_id))
        .await
        .map_err(|_| tr("No se pudo retirar la fuente local", "Could not remove the local source"))?
}

#[tauri::command]
pub async fn wb_local_context_resolve(
    app: AppHandle,
    index: State<'_, Index>,
    meeting_id: String,
    citation_id: String,
) -> Result<ResolvedCitation> {
    let profile = profile_name(memory::meeting_for(&app, &meeting_id)?.profile);
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        index.resolve(
            SearchScope {
                meeting_id: &meeting_id,
                profile,
                project: None,
            },
            &citation_id,
        )
    })
    .await
    .map_err(|_| tr("No se pudo abrir el pasaje local", "Could not open the local passage"))?
}

#[tauri::command]
pub async fn wb_local_context_open(
    app: AppHandle,
    index: State<'_, Index>,
    meeting_id: String,
    citation_id: String,
) -> Result<()> {
    let profile = profile_name(memory::meeting_for(&app, &meeting_id)?.profile);
    let index = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let resolved = index.resolve(
            SearchScope {
                meeting_id: &meeting_id,
                profile,
                project: None,
            },
            &citation_id,
        )?;
        files::open_target(&resolved.hit)
    })
    .await
    .map_err(|_| tr("No se pudo abrir la fuente local", "Could not open the local source"))?
}

#[derive(Serialize)]
pub struct RepoHint {
    path: PathBuf,
    label: String,
}

#[tauri::command]
pub async fn wb_local_context_suggest_repo(path: PathBuf) -> Result<Option<RepoHint>> {
    tauri::async_runtime::spawn_blocking(move || files::suggest_repo(&path))
        .await
        .map_err(|_| "No se pudo comprobar la ruta del repositorio")?
}
