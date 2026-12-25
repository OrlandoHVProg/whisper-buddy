//! Durable, meeting-scoped transcript and evidence for the WhisperBuddy workspace.

use crate::whisperbuddy::localization::{tr, tr_format};
use chrono::Utc;
use rusqlite::{
    named_params, params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use super::local_context::{self, ContextHit, Kind, SearchScope};
use super::providers::{response_model, Provider, Requests, NOTES_MODELS};

pub(crate) mod agenda;
pub(crate) mod library;
mod answers;
pub(crate) mod attachments;
mod exports;
mod lifecycle;
mod pdf_search;
pub(super) mod private_choices;
pub(super) use pdf_search::{FEWEST_CHARS, MOST_CHARS};
pub(super) use pdf_search::interview_fact_request;
pub(super) use pdf_search::pieces as note_pieces;
mod review_state;
pub(crate) mod screenshots;
mod technical;
pub use answers::SavedAnswer;
pub(super) use answers::{save_answer, unanswered_retry_origin};
pub use exports::Exports;
pub use lifecycle::resume_pending_deletions;
pub(super) use review_state::conflicting_figures;
pub(super) use screenshots::capture_context;
pub(super) use technical::{evidence_scope, EvidenceScope, edit_command, select_technical_sources, technical_context};
pub(super) use lifecycle::{authorized_previous_meeting, with_meeting_write};
use exports::{render, save_snapshot};

const SCHEMA: &str = "
CREATE TABLE meetings (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    profile TEXT NOT NULL CHECK(profile IN ('meeting', 'interview')),
    created_at TEXT NOT NULL,
    calendar_event TEXT,
    brief TEXT,
    ended_at TEXT,
    capture_started_ms INTEGER
);
CREATE TABLE segments (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    channel TEXT NOT NULL CHECK(channel IN ('mic', 'system')),
    speaker TEXT,
    language TEXT,
    text TEXT NOT NULL,
    original_text TEXT NOT NULL,
    original_speaker TEXT,
    status TEXT NOT NULL DEFAULT 'unreviewed',
    summary TEXT,
    owner TEXT,
    due TEXT,
    supersedes_id TEXT,
    reviewed INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(meeting_id, id)
);
CREATE INDEX segments_timeline ON segments(meeting_id, start_ms, id);
CREATE INDEX segments_status ON segments(meeting_id, status, start_ms);
CREATE TABLE gaps (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER,
    channel TEXT NOT NULL CHECK(channel IN ('mic', 'system')),
    reason TEXT NOT NULL,
    PRIMARY KEY(meeting_id, id)
);
CREATE TABLE capture_checkpoints (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK(channel IN ('mic', 'system')),
    observed_ms INTEGER NOT NULL,
    PRIMARY KEY(meeting_id, channel)
);
CREATE TABLE documents (
    id TEXT PRIMARY KEY,
    meeting_id TEXT REFERENCES meetings(id) ON DELETE CASCADE,
    profile TEXT CHECK(profile IN ('meeting', 'interview')),
    name TEXT NOT NULL,
    CHECK((meeting_id IS NULL) <> (profile IS NULL))
);
CREATE INDEX documents_scope ON documents(meeting_id, profile);
CREATE TABLE pages (
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK(page > 0),
    text TEXT NOT NULL,
    ocr INTEGER NOT NULL,
    PRIMARY KEY(document_id, page)
);
CREATE VIRTUAL TABLE segment_fts USING fts5(
    text, summary, speaker, content='segments', content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER segments_insert AFTER INSERT ON segments BEGIN
    INSERT INTO segment_fts(rowid, text, summary, speaker)
    VALUES (new.rowid, new.text, new.summary, new.speaker);
END;
CREATE TRIGGER segments_update AFTER UPDATE OF text, summary, speaker ON segments BEGIN
    INSERT INTO segment_fts(segment_fts, rowid, text, summary, speaker)
    VALUES ('delete', old.rowid, old.text, old.summary, old.speaker);
    INSERT INTO segment_fts(rowid, text, summary, speaker)
    VALUES (new.rowid, new.text, new.summary, new.speaker);
END;
CREATE TRIGGER segments_delete AFTER DELETE ON segments BEGIN
    INSERT INTO segment_fts(segment_fts, rowid, text, summary, speaker)
    VALUES ('delete', old.rowid, old.text, old.summary, old.speaker);
END;
CREATE VIRTUAL TABLE page_fts USING fts5(
    text, content='pages', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER pages_insert AFTER INSERT ON pages BEGIN
    INSERT INTO page_fts(rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER pages_delete AFTER DELETE ON pages BEGIN
    INSERT INTO page_fts(page_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
";

const SCHEMA_VERSION: i64 = 16;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Meeting,
    Interview,
}

impl Profile {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Meeting => "meeting",
            Self::Interview => "interview",
        }
    }

    fn from_db(value: &str) -> Self {
        match value {
            "interview" => Self::Interview,
            _ => Self::Meeting,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptionLanguage {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "en")]
    English,
}

impl TranscriptionLanguage {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    fn from_db(value: &str) -> Self {
        match value {
            "es" => Self::Spanish,
            "en" => Self::English,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Mic,
    System,
}

impl Channel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Mic => "mic",
            Self::System => "system",
        }
    }

    fn from_db(value: &str) -> Self {
        match value {
            "system" => Self::System,
            _ => Self::Mic,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Unreviewed,
    Requirement,
    Agreed,
    Proposed,
    Superseded,
    Action,
    Question,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Unreviewed => "unreviewed",
            Self::Requirement => "requirement",
            Self::Agreed => "agreed",
            Self::Proposed => "proposed",
            Self::Superseded => "superseded",
            Self::Action => "action",
            Self::Question => "question",
        }
    }

    fn from_db(value: &str) -> Self {
        match value {
            "requirement" => Self::Requirement,
            "agreed" => Self::Agreed,
            "proposed" => Self::Proposed,
            "superseded" => Self::Superseded,
            "action" => Self::Action,
            "question" => Self::Question,
            _ => Self::Unreviewed,
        }
    }
}

/// Choices made while preparing a meeting. They are restored whenever it is reopened.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct MeetingOptions {
    pub auto_answer: bool,
    pub retain_audio: bool,
    pub audio_consent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<Provider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_model: Option<String>,
    /// Before an interview, Gemini can read the authorized notes and the previous session in
    /// full. Without it, only the excerpts of an answer go out.
    #[serde(default)]
    pub read_ahead: bool,
    /// Which model reads the material of an interview to set aside what is private. Without one,
    /// the first of `NOTES_MODELS`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_model: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub profile: Profile,
    pub created_at: String,
    pub calendar_event: Option<String>,
    pub brief: Option<String>,
    pub ended_at: Option<String>,
    pub capture_started_ms: Option<i64>,
    #[serde(default)]
    pub language: TranscriptionLanguage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_meeting_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar_series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar_occurrence: Option<String>,
    #[serde(default)]
    pub use_previous_context: bool,
    #[serde(default)]
    pub allow_previous_context_in_gemini: bool,
    #[serde(default)]
    pub options: MeetingOptions,
}

impl Meeting {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            title: row.get(1)?,
            profile: Profile::from_db(&row.get::<_, String>(2)?),
            created_at: row.get(3)?,
            calendar_event: row.get(4)?,
            brief: row.get(5)?,
            ended_at: row.get(6)?,
            capture_started_ms: row.get(7)?,
            language: TranscriptionLanguage::from_db(&row.get::<_, String>(8)?),
            previous_meeting_id: row.get(9)?,
            use_previous_context: row.get(10)?,
            allow_previous_context_in_gemini: row.get(11)?,
            options: MeetingOptions {
                auto_answer: row.get(12)?,
                retain_audio: row.get(13)?,
                audio_consent: row.get(14)?,
                capture_model: row.get(16)?,
                provider: row.get::<_, Option<String>>(17)?.as_deref().and_then(Provider::from_db),
                response_model: row.get(18)?,
                read_ahead: row.get(22)?,
                notes_model: row.get(23)?,
            },
            series_id: row.get(15)?,
            series_title: row.get(19)?,
            calendar_series: row.get(20)?,
            calendar_occurrence: row.get(21)?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SegmentInput {
    pub id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub channel: Channel,
    pub speaker: Option<String>,
    pub language: Option<String>,
    pub text: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    #[serde(flatten)]
    pub capture: SegmentInput,
    pub original_text: String,
    pub original_speaker: Option<String>,
    pub status: Status,
    pub summary: Option<String>,
    pub owner: Option<String>,
    pub due: Option<String>,
    pub supersedes_id: Option<String>,
    pub reviewed: bool,
    #[serde(default)]
    pub legacy_review: bool,
    #[serde(default)]
    pub include_in_tickets: bool,
    pub topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub possible_reply_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<review_state::Claim>,
}

impl Segment {
    fn pending_review(&self) -> bool {
        self.status != Status::Unreviewed && (!self.reviewed || self.legacy_review)
    }

    fn selected(&self) -> bool {
        self.include_in_tickets && self.reviewed && !self.legacy_review &&
            matches!(self.status, Status::Agreed | Status::Requirement)
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let text: String = row.get(6)?;
        let reviewed: bool = row.get(14)?;
        let edited: bool = row.get(18)?;
        let saved_status = Status::from_db(&row.get::<_, String>(9)?);
        // Earlier versions inferred agreement from unqualified mentions of a decision.
        // Re-evaluate those automatic labels without changing a human review or the stored row.
        let status = if !edited && !reviewed && saved_status == Status::Agreed {
            initial_status(&text)
        } else {
            saved_status
        };
        Ok(Self {
            legacy_review: row.get(15)?,
            include_in_tickets: row.get(16)?,
            topic: row.get(17)?,
            possible_reply_id: None,
            claims: vec![],
            capture: SegmentInput {
                id: row.get(0)?,
                start_ms: row.get(1)?,
                end_ms: row.get(2)?,
                channel: Channel::from_db(&row.get::<_, String>(3)?),
                speaker: row.get(4)?,
                language: row.get(5)?,
                text,
            },
            original_text: row.get(7)?,
            original_speaker: row.get(8)?,
            status,
            summary: row.get(10)?,
            owner: row.get(11)?,
            due: row.get(12)?,
            supersedes_id: row.get(13)?,
            reviewed,
        })
    }

    fn source(self) -> Source {
        Source {
            id: self.capture.id,
            kind: SourceKind::Transcript,
            text: self.capture.text,
            start_ms: Some(self.capture.start_ms),
            speaker: self.capture.speaker,
            status: Some(self.status),
            verified: self.reviewed && !self.legacy_review,
            own: self.capture.channel == Channel::Mic,
            summary: self.summary.filter(|_| self.reviewed && !self.legacy_review),
            document_id: None,
            document_name: None,
            page: None,
            local: None,
            meeting_id: None,
            meeting_title: None,
            citation_number: None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub text: String,
    pub speaker: Option<String>,
    pub status: Status,
    pub summary: Option<String>,
    pub owner: Option<String>,
    pub due: Option<String>,
    pub supersedes_id: Option<String>,
    pub topic: Option<String>,
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub include_in_tickets: bool,
    #[serde(default)]
    pub undo_supersession: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: String,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
    pub channel: Channel,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub name: String,
    pub page_count: i64,
    pub ocr_pages: i64,
    #[serde(default)]
    pub allow_gemini: bool,
    pub meeting_id: Option<String>,
    pub profile: Option<Profile>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub page: i64,
    pub text: String,
    pub ocr: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Transcript,
    Pdf,
    Screenshot,
    Obsidian,
    Git,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocalCitation {
    pub source_id: String,
    pub label: String,
    pub title: String,
    pub path: PathBuf,
    /// The file on this Mac, the same with every permission. Never saved or shown.
    #[serde(skip)]
    pub file: PathBuf,
    pub heading: Option<String>,
    pub block: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub revision: String,
    pub commit: Option<String>,
    pub dirty: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub kind: SourceKind,
    pub text: String,
    pub start_ms: Option<i64>,
    pub speaker: Option<String>,
    pub status: Option<Status>,
    // Internal only. Reconstructed from the authorized segment on every read.
    #[serde(skip)]
    pub(super) verified: bool,
    /// Said into the microphone by the person who uses the app, whatever name the turn has.
    #[serde(skip)]
    pub(super) own: bool,
    pub summary: Option<String>,
    pub document_id: Option<String>,
    pub document_name: Option<String>,
    pub page: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation_number: Option<usize>,
    #[serde(flatten)]
    pub local: Option<LocalCitation>,
}

impl Source {
    pub(super) fn is_decision(&self) -> bool {
        matches!(self.status, Some(Status::Agreed | Status::Requirement))
    }

    pub(super) fn evidence_status(&self) -> Option<Status> {
        if !self.verified && (self.is_decision() || self.status == Some(Status::Action)) {
            Some(Status::Unreviewed)
        } else {
            self.status
        }
    }

    fn decision_priority(&self) -> u8 {
        if self.is_decision() { 1 + u8::from(self.verified) } else { 0 }
    }
}

impl From<ContextHit> for Source {
    fn from(hit: ContextHit) -> Self {
        Self {
            id: hit.id,
            kind: match hit.kind {
                local_context::Kind::Obsidian => SourceKind::Obsidian,
                local_context::Kind::Git => SourceKind::Git,
            },
            text: hit.text,
            start_ms: None,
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
            local: Some(LocalCitation {
                source_id: hit.source_id,
                label: hit.label,
                title: hit.title,
                path: hit.relative_path,
                file: hit.path,
                heading: hit.heading,
                block: hit.block,
                start_line: hit.start_line,
                end_line: hit.end_line,
                revision: hit.revision,
                commit: hit.commit,
                dirty: hit.dirty,
            }),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingRecord {
    #[serde(default)]
    pub revision: String,
    pub meeting: Meeting,
    pub segments: Vec<Segment>,
    pub gaps: Vec<Gap>,
    pub documents: Vec<Document>,
}

const MEETING_COLUMNS: &str =
    "id, title, profile, created_at, calendar_event, brief, ended_at, capture_started_ms, language,
     previous_meeting_id, use_previous_context, allow_previous_context_in_gemini,
     auto_answer, retain_audio, audio_consent, series_id, capture_model, response_provider, response_model,
     series_title, calendar_series, calendar_occurrence, read_ahead, notes_model";
const SEGMENT_COLUMNS: &str = "s.id, s.start_ms, s.end_ms, s.channel, s.speaker, s.language, s.text,
    s.original_text, s.original_speaker, s.status, s.summary, s.owner, s.due, s.supersedes_id, s.reviewed,
    s.legacy_review, s.include_in_tickets, s.review_topic, s.review_edited";

type Result<T> = std::result::Result<T, String>;

fn db_error(error: rusqlite::Error) -> String {
    tr_format!("No se pudo acceder al historial: {error}", "Could not access meeting history: {error}")
}

fn init(connection: &mut Connection) -> Result<()> {
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(db_error)?;
    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(db_error)?;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(db_error)?;
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    // Serialize initialization across simultaneous first-use commands.
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let version: i64 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(db_error)?;
    match version {
        0 => {
            tx.execute_batch(SCHEMA).map_err(db_error)?;
        }
        1 => migrate_capture_clock(&tx)?,
        2..=SCHEMA_VERSION => {}
        _ => return Err(tr("Este historial pertenece a una versión posterior de WhisperBuddy", "This history was created by a newer version of WhisperBuddy").into()),
    }
    if version < 3 {
        tx.execute_batch(
            "ALTER TABLE meetings ADD COLUMN language TEXT NOT NULL DEFAULT 'auto'
             CHECK(language IN ('auto', 'es', 'en'));",
        )
        .map_err(db_error)?;
    }
    if version < 4 {
        lifecycle::migrate(&tx)?;
    }
    if version < 5 {
        tx.execute_batch(
            "CREATE TABLE meeting_summary_drafts (
                meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
                markdown TEXT NOT NULL
            );",
        )
        .map_err(db_error)?;
    }
    if version < 6 {
        tx.execute_batch(
            "ALTER TABLE meetings ADD COLUMN auto_answer INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE meetings ADD COLUMN retain_audio INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE meetings ADD COLUMN audio_consent INTEGER NOT NULL DEFAULT 0;",
        )
        .map_err(db_error)?;
    }
    if version < 7 {
        answers::migrate(&tx)?;
    }
    if version < 8 {
        lifecycle::migrate_series(&tx)?;
    }
    if version < 9 {
        tx.execute_batch(
            "ALTER TABLE meetings ADD COLUMN capture_model TEXT
                 CHECK(capture_model IN ('parakeet-ultra', 'whisper-turbo'));
             ALTER TABLE meetings ADD COLUMN response_provider TEXT
                 CHECK(response_provider IN ('ollama', 'gemini_flash', 'gemini_live', 'demo'));
             ALTER TABLE meetings ADD COLUMN response_model TEXT;
             UPDATE meetings SET audio_consent=0 WHERE audio_consent<>0;",
        ).map_err(db_error)?;
    }
    if version < 10 {
        lifecycle::migrate_calendar(&tx)?;
    }
    if version < 11 {
        screenshots::migrate(&tx)?;
    }
    if version < 12 {
        tx.execute_batch("ALTER TABLE meeting_summary_drafts ADD COLUMN previous_markdown TEXT;")
            .map_err(db_error)?;
    }
    if version < 13 {
        attachments::migrate(&tx)?;
        screenshots::migrate_multiple(&tx)?;
        review_state::migrate(&tx)?;
        agenda::migrate(&tx)?;
        library::migrate(&tx)?;
    }
    if version < 14 {
        tx.execute_batch("ALTER TABLE meetings ADD COLUMN read_ahead INTEGER NOT NULL DEFAULT 0;")
            .map_err(db_error)?;
        attachments::ask_again_about_long_documents(&tx)?;
    }
    if version < 15 {
        private_choices::migrate(&tx)?;
    }
    if version < 16 {
        tx.execute_batch("ALTER TABLE meetings ADD COLUMN notes_model TEXT;").map_err(db_error)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

fn migrate_capture_clock(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch("ALTER TABLE meetings ADD COLUMN capture_started_ms INTEGER;")
        .map_err(db_error)?;
    let mut legacy = tx
        .prepare(
            "SELECT id,created_at FROM meetings
         WHERE EXISTS (SELECT 1 FROM segments s WHERE s.meeting_id=meetings.id)
            OR EXISTS (SELECT 1 FROM gaps g WHERE g.meeting_id=meetings.id)
            OR EXISTS (SELECT 1 FROM capture_checkpoints c WHERE c.meeting_id=meetings.id)",
        )
        .map_err(db_error)?;
    let rows = legacy
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(db_error)?;
    let mut update = tx
        .prepare("UPDATE meetings SET capture_started_ms=?2 WHERE id=?1")
        .map_err(db_error)?;
    for row in rows {
        let (id, created_at) = row.map_err(db_error)?;
        let legacy_origin = chrono::DateTime::parse_from_rfc3339(&created_at)
            .map_err(|error| error.to_string())?
            .timestamp_millis();
        update
            .execute(params![id, legacy_origin])
            .map_err(db_error)?;
    }
    Ok(())
}

fn open(path: &Path) -> Result<Connection> {
    let mut connection = Connection::open(path).map_err(db_error)?;
    init(&mut connection)?;
    Ok(connection)
}

fn connect(app: &AppHandle) -> Result<Connection> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    open(&dir.join("meetings.sqlite3"))
}

fn clean(value: String) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn require_text(value: String, name: &str) -> Result<String> {
    clean(value).ok_or_else(|| format!("Falta {name}"))
}

fn validate_id(id: &str) -> Result<()> {
    if !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        Ok(())
    } else {
        Err(tr("Identificador de transcripción inválido", "Invalid transcript identifier").into())
    }
}

fn create_meeting(
    connection: &Connection,
    title: String,
    profile: Profile,
    calendar_event: Option<String>,
    brief: Option<String>,
    language: TranscriptionLanguage,
) -> Result<Meeting> {
    let meeting = Meeting {
        id: Uuid::new_v4().to_string(),
        title: require_text(title, "el título")?,
        profile,
        created_at: Utc::now().to_rfc3339(),
        calendar_event: calendar_event.and_then(clean),
        brief: brief.and_then(clean),
        ended_at: None,
        capture_started_ms: None,
        language,
        previous_meeting_id: None,
        series_id: None,
        series_title: None,
        calendar_series: None,
        calendar_occurrence: None,
        use_previous_context: false,
        allow_previous_context_in_gemini: false,
        options: MeetingOptions::default(),
    };
    connection
        .execute(
            "INSERT INTO meetings(id, title, profile, created_at, calendar_event, brief, language)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                meeting.id,
                meeting.title,
                meeting.profile.as_str(),
                meeting.created_at,
                meeting.calendar_event,
                meeting.brief,
                meeting.language.as_str(),
            ],
        )
        .map_err(db_error)?;
    Ok(meeting)
}

fn meeting_by_id(connection: &Connection, meeting_id: &str) -> Result<Meeting> {
    find_meeting(connection, meeting_id)?.ok_or_else(|| tr("No se encuentra la reunión", "Meeting not found").into())
}

fn find_meeting(connection: &Connection, meeting_id: &str) -> Result<Option<Meeting>> {
    connection
        .query_row(
            &format!("SELECT {MEETING_COLUMNS} FROM meetings WHERE id=?1"),
            [meeting_id],
            Meeting::from_row,
        )
        .optional()
        .map_err(db_error)
}

fn list_meetings(connection: &Connection) -> Result<Vec<Meeting>> {
    let mut stmt = connection
        .prepare(&format!(
            "SELECT {MEETING_COLUMNS} FROM meetings ORDER BY created_at DESC, id"
        ))
        .map_err(db_error)?;
    let rows = stmt.query_map([], Meeting::from_row).map_err(db_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)
}

fn documents(connection: &Connection, meeting: &Meeting) -> Result<Vec<Document>> {
    list_documents(connection, Some(&meeting.id), meeting.profile)
}

fn list_documents(connection: &Connection, meeting_id: Option<&str>, profile: Profile) -> Result<Vec<Document>> {
    let mut stmt = connection
        .prepare(
            "SELECT d.id, d.name, count(p.page), coalesce(sum(p.ocr), 0), d.meeting_id, d.profile,
                coalesce(g.allow_gemini,0)
             FROM documents d JOIN pages p ON p.document_id=d.id
             LEFT JOIN meeting_document_permissions g ON g.meeting_id=?1 AND g.document_id=d.id
             WHERE (d.meeting_id=?1 OR d.profile=?2) AND coalesce(g.excluded,0)=0
             GROUP BY d.id ORDER BY d.name, d.id",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![meeting_id, profile.as_str()], |row| {
            Ok(Document {
                id: row.get(0)?,
                name: row.get(1)?,
                page_count: row.get(2)?,
                ocr_pages: row.get(3)?,
                allow_gemini: row.get(6)?,
                meeting_id: row.get(4)?,
                profile: row
                    .get::<_, Option<String>>(5)?
                    .as_deref()
                    .map(Profile::from_db),
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)
}

pub(super) fn vocabulary_document_names(app: &AppHandle, meeting: &Meeting) -> Result<Vec<String>> {
    let connection = connect(app)?;
    connection.busy_timeout(Duration::from_millis(50)).map_err(db_error)?;
    let mut statement = connection
        .prepare(
            // The vocabulary may influence text sent to a provider. Require
            // the same explicit permission as for note and repository aliases.
            "SELECT name FROM accessible_documents WHERE target_id=?1 AND allow_gemini=1
             ORDER BY meeting_id=?1 DESC,name,id LIMIT 4",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([&meeting.id], |row| row.get(0))
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

fn meeting_gaps(connection: &Connection, meeting_id: &str) -> Result<Vec<Gap>> {
    let mut stmt = connection.prepare(
        "SELECT id, start_ms, end_ms, channel, reason FROM gaps WHERE meeting_id=?1 ORDER BY start_ms, id"
    ).map_err(db_error)?;
    let rows = stmt
        .query_map([meeting_id], |row| {
            Ok(Gap {
                id: row.get(0)?,
                start_ms: row.get(1)?,
                end_ms: row.get(2)?,
                channel: Channel::from_db(&row.get::<_, String>(3)?),
                reason: row.get(4)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)
}

/// Playback needs only one saved turn and the gaps for older WAV files.
/// Do not reload and reclassify a whole meeting for every click on Play.
pub(super) fn recording_turn(
    app: &AppHandle,
    meeting_id: &str,
    segment_id: &str,
) -> Result<Option<(SegmentInput, Vec<Gap>)>> {
    let mut connection = connect(app)?;
    let tx = connection.transaction().map_err(db_error)?;
    let turn = tx.query_row(
        &format!("SELECT {SEGMENT_COLUMNS} FROM segments s WHERE s.meeting_id=?1 AND s.id=?2"),
        params![meeting_id, segment_id],
        Segment::from_row,
    ).optional().map_err(db_error)?;
    let Some(turn) = turn else { return Ok(None) };
    let gaps = meeting_gaps(&tx, meeting_id)?;
    tx.commit().map_err(db_error)?;
    Ok(Some((turn.capture, gaps)))
}

fn load_meeting(connection: &mut Connection, meeting_id: &str) -> Result<MeetingRecord> {
    let tx = connection.transaction().map_err(db_error)?;
    let meeting = meeting_by_id(&tx, meeting_id)?;
    let documents = documents(&tx, &meeting)?;
    let revision = review_state::revision(&tx, meeting_id)?;
    let mut segments = {
        let mut stmt = tx.prepare(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segments s WHERE s.meeting_id=?1 ORDER BY s.start_ms, s.rowid"
        )).map_err(db_error)?;
        let rows = stmt
            .query_map([meeting_id], Segment::from_row)
            .map_err(db_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_error)?
    };
    let gaps = meeting_gaps(&tx, meeting_id)?;
    tx.commit().map_err(db_error)?;
    review_state::suggest_replies(&mut segments);
    for segment in &mut segments {
        if matches!(segment.status, Status::Agreed | Status::Proposed | Status::Requirement | Status::Action) {
            segment.claims = review_state::mixed_claims(&segment.capture.text);
        }
    }
    Ok(MeetingRecord {
        revision,
        meeting,
        segments,
        gaps,
        documents,
    })
}

pub(super) fn fold(text: &str) -> String {
    text.to_lowercase()
        .replace(['á', 'à', 'ä'], "a")
        .replace(['é', 'è', 'ë'], "e")
        .replace(['í', 'ì', 'ï'], "i")
        .replace(['ó', 'ò', 'ö'], "o")
        .replace(['ú', 'ù', 'ü'], "u")
        .replace('ñ', "n")
        .replace('’', "'")
}

/// Statements left after removing questions. A closing tag such as «¿vale?» or
/// «right?» asks for confirmation of the statement it follows, so that statement stays.
fn statements(folded: &str) -> (Vec<String>, bool) {
    const TAGS: &[&str] = &[
        "vale", "no", "verdad", "cierto", "de acuerdo", "ok", "okay", "si", "correcto", "te parece",
        "les parece", "right", "correct", "yes", "yeah", "isn't it", "aren't they", "doesn't it",
        "don't you think", "agreed", "sounds good", "makes sense",
    ];
    let tag = |question: &str| {
        let body = question
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .trim();
        TAGS.contains(&body)
    };
    let mut plain = String::new();
    let mut asks = false;
    let mut rest = folded;
    // Spanish marks where a question starts, so the clause before it is kept.
    while let Some(open) = rest.find('¿') {
        plain.push_str(&rest[..open]);
        let after = &rest[open + '¿'.len_utf8()..];
        let close = after.find('?').map_or(after.len(), |index| index + 1);
        asks |= !tag(&after[..close]);
        plain.push_str(". ");
        rest = &after[close..];
    }
    plain.push_str(rest);
    let mut kept = Vec::new();
    let mut sentence = String::new();
    for ch in plain.chars() {
        match ch {
            '.' | '!' | '\n' | ';' => {
                kept.push(std::mem::take(&mut sentence));
            }
            '?' => {
                // English has no opening mark: keep the clause before a closing tag.
                let question = std::mem::take(&mut sentence);
                match question.rsplit_once(',') {
                    Some((statement, last)) if tag(last) => kept.push(statement.to_owned()),
                    _ => asks = true,
                }
            }
            _ => sentence.push(ch),
        }
    }
    kept.push(sentence);
    kept.retain(|sentence| sentence.chars().any(char::is_alphanumeric));
    (kept, asks)
}

fn reported_problem(text: &str) -> bool {
    [
        " never works for us", " never worked for us", " doesn't work for us",
        " does not work for us", " not working for us", " no nos funciona",
    ].iter().any(|cue| text.contains(cue))
}

fn denial(text: &str) -> bool {
    if (text.contains(" keep ") || text.contains(" leave "))
        && text.split(" pending").skip(1).any(|rest| {
            rest.trim_start().chars().next().is_none_or(|ch| matches!(ch, '.' | ',' | ';' | '!'))
        })
    {
        return true;
    }
    [
        " we never said we agreed", " we never said we approved",
        " no me parece bien", " no nos parece bien", " no queda aprobado", " no queda aprobada",
        " no queda decidido", " no queda acordado", " no vamos con ", " no nos quedamos con ",
        " no lo dejamos en ", " no hemos decidido ", " no decidimos ", " no se decide ",
        " no se acuerda ", " no aprobamos", " no aprobado", " no aprobada",
        " no hemos aprobado", " no lo hemos aprobado", " no se aprobo", " no se aprobaron",
        " no fue aprobado", " no fue aprobada", " no es un requisito",
        " no estamos de acuerdo", " no estoy de acuerdo",
        " no esta acordado", " no esta aprobada", " no esta decidida", " nunca acordamos ",
        " nunca decidimos ", " never decided", " never approved", " not going with ",
        " aren't going with ", " have not agreed", " have not approved", " have not decided",
        " don't approve", " do not approve", " not yet approved", " not yet decided",
        " didn't approve", " did not approve",
        " not been approved", " wasn't approved", " isn't approved", " is not a requirement",
        " approval is pending", " approval is still pending",
        " not yet agreed", " pending approval", " hasn't been approved", " hasn't been agreed",
        " no se ha acordado", " no se ha aprobado", " no se ha decidido",
        "sin aprobar",
        "pendiente de aprobar", "pendiente de aprobacion", "pendiente de decidir",
        "not agreed",
        "not approved",
        "never agreed",
        "haven't approved",
        "haven't agreed",
        "don't agree",
        "do not agree",
        "didn't agree",
        "did not agree",
        "don't think we agreed",
        "no acordamos",
        "no se acordo",
        "no hemos acordado",
        "no lo hemos acordado",
        "no esta aprobado",
        "no esta decidido",
        "sin acuerdo",
        "not decided",
        "haven't decided",
    ].iter().any(|cue| text.contains(cue))
}

pub(super) fn denies_decision(statement: &str) -> bool {
    let text = format!(" {} ", fold(statement));
    reported_problem(&text) || denial(&text)
}

// Decision cues give local providers useful evidence before review. A cue only counts
// in a statement. Ambiguous language remains unreviewed until a person or the summary
// model classifies it from the original utterance.
pub(super) fn initial_status(text: &str) -> Status {
    let folded = fold(text);
    let (statements, asks) = statements(&folded);
    let text = format!(" {} ", statements.join(" . "));
    let has = |cues: &[&str]| cues.iter().any(|cue| text.contains(cue));
    if has(&[
        "did we agree",
        "have we agreed",
        "if we agreed",
        "whether we agreed",
        "if we agree",
        "whether we agree",
        "if we approve",
        "if we confirmed",
        "si acordamos",
        "si hemos acordado",
        "si se acuerda",
        "no se si ",
        "no sabemos si ",
        "no creo que se haya decidido",
        "no creo que hayamos acordado",
        "no creo que ya este decidido",
        "no parece que se haya decidido",
        "don't think we decided",
        "i don't know if ",
        "i am not sure if ",
        "i'm not sure if ",
        "we may have agreed",
        "we might have agreed",
    ]) {
        return Status::Unreviewed;
    }
    // A negative *decision* ("we agreed not to…") is an agreement. A denial of
    // the agreement itself ("we never agreed…") or of its suitability is not.
    if reported_problem(&text) {
        return Status::Unreviewed;
    }
    if denial(&text) {
        return Status::Proposed;
    }
    // A standalone assent needs an actual object. Acknowledging a question or
    // introducing a condition does not confirm the rest of the turn.
    if !asks && !has(&[" si ", " if ", " pero ", " but ", " falta ", " quizas ", " podriamos ", " pending "]) {
        let explicit = statements.iter().any(|statement| {
            ["de acuerdo,", "decidido,", "acordado,", "aprobado,"].iter().any(|cue| {
                statement.trim_start().strip_prefix(cue).is_some_and(|rest| {
                    rest.split_whitespace().count() >= 2 && !rest.trim_start().starts_with("gracias")
                })
            })
        });
        if explicit {
            return Status::Agreed;
        }
        if has(&[" debe poder ", " deben poder ", " must be able to "])
            && !has(&[" no debe", " no deben", " creo que ", " tal vez ", " wonder ", " maybe "])
        {
            return Status::Requirement;
        }
    }
    let asserts_agreement = |cue: &str| {
        text.match_indices(cue).any(|(offset, _)| {
            let prefix = text[..offset].trim_end();
            // A reference to a past decision does not state a new one.
            ![" lo que", " lo que ya", " what", " what we", " what we already"]
                .iter()
                .any(|relative| prefix.ends_with(relative))
        })
    };
    if [
        " acordamos ",
        " hemos acordado ",
        " se acuerda ",
        " queda acordado ",
        " acordado:",
        " we agreed ",
        " we agree ",
        " we decided ",
        " decision:",
        " agreed:",
        " we approve ",
        " we confirmed ",
        " decidimos ",
        " hemos decidido ",
        " se decide ",
        " decidido:",
        " ya esta decidido",
        " queda decidido",
        " queda aprobado",
        " vamos con ",
        " nos quedamos con ",
        " lo dejamos en ",
        " la dejamos en ",
        " queda en ",
        " quedamos en ",
        " queda fuera ",
        " quedan fuera ",
        " queda como ",
        " me parece bien",
        " nos parece bien",
        " we've decided ",
        " we have decided ",
        " let's go with ",
        " we'll go with ",
        " we will go with ",
        " we're going with ",
        " let's leave ",
        " let's keep ",
        " let's use ",
        " agreed,",
        " agreed ",
        " that's decided",
        " works for us",
    ].into_iter().any(asserts_agreement) {
        return Status::Agreed;
    }
    if has(&[
        "requisito:",
        "es un requisito ",
        "como requisito ",
        "requirement:",
        "is required to ",
        "is a confirmed requirement",
        "requisito aprobado",
    ]) {
        return Status::Requirement;
    }
    // A commitment needs who and when. One without a date stays for review.
    let commits = has(&[
        " i'll ", " i will ", " we'll ", " we will ", " i'm going to ", " i am going to ",
        " yo ", " me encargo ", " nos encargamos ", " voy a ", " vamos a ", " te mando ",
        " les mando ", " te envio ", " les envio ", " lo envio ", " lo mando ", " lo reviso ",
        " lo preparo ",
    ]) && !has(&[
        " i'll be ", " i will be ", " we'll be ", " we will be ", " we'll see", " we will see",
        " i'll see", " yo creo ", " yo pienso ", " yo diria ", " yo no ", " yo tampoco ",
        " vamos a ver",
    ]);
    let dated = has(&[
        " manana", " tomorrow", " lunes", " martes", " miercoles", " jueves", " viernes",
        " sabado", " domingo", " monday", " tuesday", " wednesday", " thursday", " friday",
        " saturday", " sunday", " esta semana", " this week", " next week", " proxima semana",
        " semana que viene", " hoy mismo", " end of day", " end of the day", " fin de mes",
        " end of the month", " antes del ", " para el ",
    ]);
    if (commits && dated)
        || has(&[" me encargo de ", " accion:", " action item", " i'll take care of ", " tarea:"])
    {
        return Status::Action;
    }
    if has(&[
        "propon",
        "propuest",
        "podriamos",
        "suggest",
        "propos",
        "could we",
        "could consider",
        " we could ",
        " what if we ",
    ]) {
        return Status::Proposed;
    }
    if asks {
        return Status::Question;
    }
    Status::Unreviewed
}

fn save_segments(
    connection: &mut Connection,
    meeting_id: &str,
    segments: Vec<SegmentInput>,
) -> Result<()> {
    write_segments(connection, meeting_id, segments.into_iter().map(|segment| (segment, None)))
}

fn write_segments<'a>(
    connection: &mut Connection,
    meeting_id: &str,
    segments: impl IntoIterator<Item = (SegmentInput, Option<&'a str>)>,
) -> Result<()> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    meeting_by_id(&tx, meeting_id)?;
    {
        let mut insert = tx.prepare_cached(
            "INSERT INTO segments(meeting_id,id,start_ms,end_ms,channel,speaker,language,text,original_text,original_speaker,status)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,coalesce(?10,?8),?6,?9)
             ON CONFLICT(meeting_id,id) DO UPDATE SET
               end_ms=max(segments.end_ms, excluded.end_ms),
               original_text=CASE WHEN segments.reviewed OR segments.review_edited THEN segments.original_text ELSE excluded.original_text END,
               original_speaker=CASE WHEN segments.reviewed OR segments.review_edited THEN segments.original_speaker ELSE excluded.original_speaker END,
               language=coalesce(excluded.language,segments.language),
               text=CASE WHEN segments.reviewed OR segments.review_edited THEN segments.text ELSE excluded.text END,
               speaker=CASE WHEN segments.reviewed OR segments.review_edited THEN segments.speaker ELSE coalesce(excluded.speaker,segments.speaker) END,
               status=CASE WHEN segments.reviewed OR segments.review_edited THEN segments.status ELSE excluded.status END
             WHERE segments.channel=excluded.channel AND excluded.end_ms>=segments.end_ms"
        ).map_err(db_error)?;
        for (segment, original_text) in segments {
            validate_id(&segment.id)?;
            if segment.start_ms < 0 || segment.end_ms < segment.start_ms {
                return Err(tr("Intervalo de transcripción inválido", "Invalid transcript range").into());
            }
            let text = require_text(segment.text, "la transcripción")?;
            insert
                .execute(params![
                    meeting_id,
                    segment.id,
                    segment.start_ms,
                    segment.end_ms,
                    segment.channel.as_str(),
                    segment.speaker.and_then(clean),
                    segment.language.and_then(clean),
                    text,
                    initial_status(&text).as_str(),
                    original_text.map(str::trim),
                ])
                .map_err(db_error)?;
        }
    }
    tx.commit().map_err(db_error)
}

fn record_gap(connection: &Connection, meeting_id: &str, gap: Gap) -> Result<()> {
    validate_id(&gap.id)?;
    if gap.start_ms < 0 || gap.end_ms.is_some_and(|end| end < gap.start_ms) {
        return Err(tr("Intervalo de interrupción inválido", "Invalid interruption range").into());
    }
    connection
        .execute(
            "INSERT INTO gaps(meeting_id,id,start_ms,end_ms,channel,reason)
         VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(meeting_id,id) DO UPDATE SET
         end_ms=coalesce(gaps.end_ms,excluded.end_ms)
         WHERE gaps.channel=excluded.channel AND gaps.start_ms=excluded.start_ms",
            params![
                meeting_id,
                gap.id,
                gap.start_ms,
                gap.end_ms,
                gap.channel.as_str(),
                require_text(gap.reason, "el motivo del hueco")?
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

fn review_segment(
    connection: &mut Connection,
    meeting_id: &str,
    segment_id: &str,
    review: Review,
) -> Result<()> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let (current, replaced): (Segment, bool) = tx
        .query_row(
            &format!(
                "SELECT {SEGMENT_COLUMNS}, EXISTS(SELECT 1 FROM segments replacement
                WHERE replacement.meeting_id=?1 AND replacement.supersedes_id=?2) AS replaced
             FROM segments s WHERE s.meeting_id=?1 AND s.id=?2"
            ),
            params![meeting_id, segment_id],
            |row| Ok((Segment::from_row(row)?, row.get("replaced")?)),
        )
        .optional()
        .map_err(db_error)?
        .ok_or(tr(
            "No se encuentra la intervención",
            "Transcript entry not found",
        ))?;

    let text = require_text(review.text, "el texto revisado")?;
    let summary = review.summary.and_then(clean);
    let owner = review.owner.and_then(clean);
    let due = review.due.and_then(clean);
    let topic = review
        .topic
        .and_then(clean)
        .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "));
    let previous = current.supersedes_id.as_deref();
    let requested = review.supersedes_id.and_then(clean);
    let supersedes = if review.undo_supersession {
        None
    } else {
        requested.as_deref().or(previous)
    };
    if supersedes != previous && !review.confirm {
        return Err(tr(
            "Confirma el cambio de decisión",
            "Confirm the change of decision",
        )
        .into());
    }
    if replaced && review.status != Status::Superseded {
        return Err(tr(
            "Deshaz la sustitución en la decisión posterior",
            "Undo the replacement in the later decision",
        )
        .into());
    }
    let actionable = matches!(review.status, Status::Agreed | Status::Requirement);
    if supersedes.is_some() && !actionable && review.status != Status::Superseded {
        return Err(tr(
            "Solo un acuerdo o requisito vigente puede sustituir una decisión",
            "Only a current agreement or requirement can replace a decision",
        )
        .into());
    }
    if supersedes != previous {
        if let Some(old) = previous {
            review_state::restore(&tx, meeting_id, old)?;
        }
        if let Some(target) = supersedes {
            review_state::displace(&tx, meeting_id, target, segment_id)?;
        }
    }

    // A name change retains (but never grants) a review. Any substantive edit
    // invalidates prior consent to implement, including a change to the ticket topic.
    let changed = text != current.capture.text
        || summary != current.summary
        || owner != current.owner
        || due != current.due
        || topic != current.topic
        || review.status != current.status;
    let reviewed = review.confirm || (!changed && current.reviewed);
    let legacy = !review.confirm && !changed && current.legacy_review;
    let include = actionable
        && reviewed
        && !legacy
        && if review.confirm {
            review.include_in_tickets
        } else {
            current.include_in_tickets
        };
    if review.confirm && actionable {
        review_state::validate_decision(&text, summary.as_deref())?;
    }

    tx.execute(
        "UPDATE segments SET text=?3, speaker=?4, status=?5, summary=?6, owner=?7, due=?8,
         supersedes_id=?9, reviewed=?10, legacy_review=?11, include_in_tickets=?12,
         review_topic=?13, review_edited=1,
         supersession_backup=CASE WHEN ?14 THEN NULL ELSE supersession_backup END
         WHERE meeting_id=?1 AND id=?2",
        params![
            meeting_id,
            segment_id,
            text,
            review.speaker.and_then(clean),
            review.status.as_str(),
            summary,
            owner,
            due,
            supersedes,
            reviewed,
            legacy,
            include,
            topic,
            changed,
        ],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE meetings SET review_revision=review_revision+1 WHERE id=?1",
        [meeting_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

fn add_document(
    connection: &mut Connection,
    meeting_id: Option<String>,
    profile: Option<Profile>,
    name: String,
    pages: Vec<Page>,
    current_meeting_id: Option<&str>,
) -> Result<Document> {
    if meeting_id.is_some() == profile.is_some() {
        return Err(tr("Selecciona una reunión o un perfil para autorizar el documento", "Choose a meeting or profile to authorize the document").into());
    }
    if pages.is_empty()
        || pages.len() > 1_000
        || !pages.iter().any(|page| !page.text.trim().is_empty())
    {
        return Err(tr("El PDF no contiene texto utilizable o supera 1.000 páginas", "The PDF has no usable text or exceeds 1,000 pages").into());
    }
    let document = Document {
        id: Uuid::new_v4().to_string(),
        name: require_text(name, "el nombre del PDF")?,
        page_count: pages.len() as i64,
        ocr_pages: pages.iter().filter(|page| page.ocr).count() as i64,
        allow_gemini: false,
        meeting_id,
        profile,
    };
    let tx = connection.transaction().map_err(db_error)?;
    tx.execute(
        "INSERT INTO documents(id,meeting_id,profile,name) VALUES (?1,?2,?3,?4)",
        params![
            document.id,
            document.meeting_id,
            document.profile.map(Profile::as_str),
            document.name
        ],
    )
    .map_err(db_error)?;
    {
        let mut insert = tx
            .prepare_cached("INSERT INTO pages(document_id,page,text,ocr) VALUES (?1,?2,?3,?4)")
            .map_err(db_error)?;
        for page in pages {
            insert
                .execute(params![document.id, page.page, page.text.trim(), page.ocr])
                .map_err(db_error)?;
        }
    }
    if let Some(profile) = document.profile {
        attachments::keep_out_of_other_meetings(&tx, &document.id, profile, current_meeting_id)?;
    }
    tx.commit().map_err(db_error)?;
    Ok(document)
}

fn remove_document(connection: &Connection, meeting_id: &str, document_id: &str) -> Result<()> {
    let changed = connection
        .execute(
            "DELETE FROM documents WHERE id=?1 AND EXISTS(
                 SELECT 1 FROM accessible_documents WHERE id=?1 AND target_id=?2)",
            params![document_id, meeting_id],
        )
        .map_err(db_error)?;
    if changed == 0 {
        return Err(tr("El documento no está autorizado para esta reunión", "The document has not been authorized for this meeting").into());
    }
    Ok(())
}

fn phrase_query(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(32)
        .map(|word| format!("\"{word}\""))
        .collect();
    (!words.is_empty()).then(|| words.join(" AND "))
}

// Shared vocabulary of the two supported languages. A term of up to three letters
// matches a whole word and a longer one matches as a prefix.
const EQUIVALENTS: &[&[&str]] = &[
    &["retenc", "reten", "retain", "conserv", "guard", "keep", "kept"],
    &["acord", "agree", "decid", "approv", "aprob"],
    &[
        "sugges", "propos", "propon", "propuest", "pendient", "pending",
    ],
    &["factur", "invoice", "billing"],
    &["correo", "email", "mail"],
    &["budget", "presupuest"],
    &["reintento", "retry", "retries", "attempt", "intent"],
    &["inciden", "issue"],
    &["accessibil", "accesibil"],
    &["requisit", "requirement", "requer", "require"],
    &["exporta", "export"],
    &["checklist", "lista"],
    &["encarg", "owner", "owns", "responsab"],
    &["fecha", "deadline", "due", "plazo", "date"],
    &["dato", "data"],
    &["informe", "report"],
    &["auditor", "audit"],
    &["integra", "integrat"],
    &["identif", "identificador", "identifier"],
    &["tiempo", "time", "long", "durac", "duration"],
    &["precio", "price", "cost", "cuest", "tarifa", "fee"],
    &["descuento", "discount"],
    &["usuario", "user"],
    &["cuenta", "account"],
    &["sincroniz", "sync"],
    &["calendario", "calendar"],
    &["invitacion", "invitation", "invite"],
    &["reservar", "reserva", "booking", "book", "appointment"],
    &["suscrip", "subscription"],
    &["cancelacion", "cancellation", "cancelar"],
    &["restaurar", "restore"],
    &["disponibil", "availabil"],
    &["cliente", "customer", "client"],
    &["pago", "pagar", "pay", "payment", "paid", "cobr", "charge"],
    &["entreg", "deliver"],
    &["lanzamiento", "lanzar", "launch", "release"],
    &["desplieg", "deploy"],
    &["prueba", "test"],
    &["seguridad", "security"],
    &["permiso", "permission"],
    &["rol", "roles", "role"],
    &["login", "sesion", "signin", "sso", "autentic", "authent"],
    &["contrasen", "password"],
    &["servidor", "server"],
    &["nube", "cloud"],
    &["idioma", "language", "lengua"],
    &["ingles", "english"],
    &["espanol", "spanish"],
    &["notific", "alert", "aviso"],
    &["registro", "record", "log", "logs", "bitacora"],
    &["retras", "delay"],
    &["riesgo", "risk"],
    &["equipo", "team"],
    &["reunion", "meeting"],
    &["diseno", "design"],
    &["revis", "review"],
    &["contact"],
    &["semana", "week"],
    &["mes", "meses", "month"],
    &["ano", "anos", "year"],
    &["dia", "dias", "day", "days"],
    &["lunes", "monday"],
    &["martes", "tuesday"],
    &["miercoles", "wednesday"],
    &["jueves", "thursday"],
    &["viernes", "friday"],
    &["contrat", "contract"],
    &["proveedor", "vendor", "supplier", "provider"],
    &["alcance", "scope"],
    &["priorid", "priorit"],
    &["error", "bug", "fallo", "falla", "fail"],
    &["rendimiento", "performance"],
    &["archivo", "file", "fichero"],
    &["pantalla", "screen"],
    &["panel", "dashboard", "tablero"],
    &["busqueda", "buscar", "search"],
    &["copia", "backup", "respaldo"],
    &["cifr", "encrypt"],
    &["licencia", "license"],
    &["soporte", "support"],
    &["hito", "milestone"],
    &["tarea", "task"],
    &["cambio", "cambiar", "change"],
    &["formato", "format"],
    &["telefono", "phone"],
    &["movil", "mobile"],
    &["plantilla", "template"],
    &["flujo", "flow", "workflow"],
    &["limite", "limit", "maxim"],
    &["volumen", "volume"],
    &["version", "release"],
    &["politica", "policy"],
    &["ambiente", "entorno", "environment", "staging"],
];
const FOLLOWING_TURNS: usize = 5;
/// Turns compared by meaning as well as by words. People rarely repeat the wording of a meeting.
const RELATED_TURNS: usize = 10;
const FOLLOWING_WINDOW_MS: i64 = 30_000;
const FOCUS_PRECEDING_TURNS: usize = 4;
const FOCUS_PRECEDING_MS: i64 = 40_000;
const RETRY_FOLLOWING_TURNS: i64 = 2;
const CUE_WEIGHT: i64 = 1;
const TOPIC_WEIGHT: i64 = 4;

/// Whole-word match for short terms such as «QA» or «mes», prefix match for the rest.
fn term_matches(word: &str, term: &str) -> bool {
    if term.chars().count() <= 3 {
        word == term
    } else {
        word.starts_with(term)
    }
}

/// Trim the inflection of a Spanish or English word so its other forms match.
fn stem(word: &str) -> &str {
    const SUFFIXES: &[&str] = &[
        "amos", "emos", "imos", "aron", "ieron", "ando", "iendo", "aban", "ados", "idos", "adas",
        "idas", "ado", "ido", "ada", "ida", "ing", "ar", "er", "ir", "an", "en", "es", "os", "as",
        "ed", "s", "a", "e", "o",
    ];
    if !word.is_ascii() || word.len() < 5 {
        return word;
    }
    SUFFIXES
        .iter()
        .find_map(|suffix| {
            word.strip_suffix(suffix)
                .filter(|root| root.len() >= 4 && (suffix.len() > 1 || root.len() >= 5 || *suffix == "s"))
        })
        .unwrap_or(word)
}

struct ContextQuery {
    terms: Vec<(Vec<String>, i64)>,
    total_topic_weight: i64,
}

impl ContextQuery {
    fn expression(&self) -> String {
        self.terms
            .iter()
            .flat_map(|(terms, _)| terms)
            .map(|word| {
                if word.chars().count() <= 3 {
                    format!("\"{word}\"")
                } else {
                    format!("\"{word}\"*")
                }
            })
            .collect::<Vec<_>>()
            .join(" OR ")
    }

    fn scores(&self, source: &Source) -> (i64, i64) {
        self.score_text(&format!(
            "{} {} {}",
            source.summary.as_deref().unwrap_or(""),
            source.speaker.as_deref().unwrap_or(""),
            source.text
        ))
    }

    fn score_text(&self, text: &str) -> (i64, i64) {
        let evidence = fold(text);
        let words: Vec<_> = evidence.split(|ch: char| !ch.is_alphanumeric()).collect();
        self.terms
            .iter()
            .filter(|(terms, _)| {
                terms
                    .iter()
                    .any(|term| words.iter().any(|word| term_matches(word, term)))
            })
            .fold((0, 0), |(topics, cues), (_, weight)| {
                if *weight == TOPIC_WEIGHT {
                    (topics + weight, cues)
                } else {
                    (topics, cues + weight)
                }
            })
    }
}

pub(super) struct FocusTopic(ContextQuery);

impl FocusTopic {
    pub(super) fn from_turn(text: &str) -> Option<Self> {
        // Common action and quantity words cannot establish relevance on their own.
        const GENERIC: &[&str] = &[
            "apply", "aplic", "cambi", "change", "cinco", "correct", "cuatro", "deber", "diez",
            "do", "dos", "eight", "ejecut", "explain", "explic", "five", "fix", "four", "hac",
            "hace", "haci", "hag", "har", "hara", "hare", "hari", "implement", "import", "mejor",
            "necesit", "need", "nine", "nueve", "ocho", "one", "only", "podr", "prefer", "resolv",
            "run", "seis", "seven", "siete", "six", "solve", "ten", "tend", "tenem", "three", "tres",
            "two", "usar", "usari", "used", "using", "versu", "want",
        ];
        let mut query = context_query(text);
        query.terms.retain(|(words, weight)| {
            *weight == TOPIC_WEIGHT && words.iter().any(|word| {
                word.chars().any(char::is_alphabetic)
                    && !GENERIC.iter().any(|generic| term_matches(word, generic))
            })
        });
        (!query.terms.is_empty()).then_some(Self(query))
    }

    pub(super) fn search_query(&self, text: &str) -> String {
        // A spoken introduction may use up the compact topic budget before
        // the actual symbol. Preserve paths, qualification and identifier case.
        if text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| {
            word.len() >= 3 && (word.contains('_') || word.as_bytes().windows(2)
                .any(|p| p[0].is_ascii_lowercase() && p[1].is_ascii_uppercase()))
        }) || text.contains("::") || text.contains('/') {
            return text.to_owned();
        }
        let mut seen = HashSet::new();
        text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .filter(|word| self.0.score_text(word).0 > 0 && seen.insert(fold(word)))
            .take(12)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub(super) fn matches(&self, source: &Source) -> bool {
        self.relevance(source) > 0
    }

    pub(super) fn relevance(&self, source: &Source) -> i64 {
        let local = source.local.as_ref();
        let heading = local.and_then(|citation| citation.heading.as_deref());
        let path = local.and_then(|citation| citation.path.to_str());
        [Some(source.text.as_str()), source.summary.as_deref(), heading, path]
            .into_iter().flatten().map(|text| self.0.score_text(text).0).max().unwrap_or(0)
    }
}

const STOP_WORDS: &[&str] = &[
    "about", "after", "antes", "actually", "before", "can", "como", "con", "cual", "cuales",
    "cuando", "cuanto", "cuanta", "cuantos", "cuantas", "del", "did", "does", "donde", "for",
    "from", "have", "how", "later", "las", "los", "mean", "our", "para", "podemos", "por",
    "puedes", "que", "should", "sobre", "that", "the", "this", "una", "was", "were", "what",
    "when", "which", "who", "will", "with", "would", "and", "are", "all", "any", "also", "been",
    "but", "could", "had", "has", "her", "here", "his", "into", "its", "just", "more", "most",
    "not", "only", "over", "said", "say", "says", "some", "such", "than", "their", "them", "then",
    "there", "these", "they", "those", "very", "where", "why", "you", "your", "must", "being",
    "algo", "cada", "dice", "dicen", "dijo", "dijeron", "entre", "era", "eran", "esa", "esas",
    "ese", "eso", "esos", "esta", "estaba", "estamos", "estan", "estas", "este", "esto", "estos",
    "fue", "fueron", "hace", "hacen", "han", "hasta", "hay", "hemos", "hoy", "les", "mas", "mis",
    "muy", "nos", "pero", "porque", "quien", "quienes", "ser", "sin", "solo", "son", "sus",
    "tambien", "tenemos", "tiene", "tienen", "toda", "todas", "todo", "todos", "tus", "uno",
    "unos", "unas", "usted", "ustedes", "ellos", "ellas", "desde", "segun", "happens", "pasa",
];

fn context_query(query: &str) -> ContextQuery {
    // Expand the vocabulary shared by the two supported languages without
    // requiring a remote embedding service or generating invented evidence.
    let mut seen = HashSet::new();
    let mut terms = Vec::new();
    let spoken = query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|original| (original, fold(original)))
        .collect::<Vec<_>>();
    let words = spoken
        .iter()
        .enumerate()
        .filter_map(|(index, (original, word))| {
            let next = spoken.get(index + 1).map(|(_, next)| next.as_str());
            // «log in» and «sign in» name the session, while «log» alone is a record.
            if matches!(word.as_str(), "log" | "sign") && matches!(next, Some("in" | "on")) {
                return Some("login".to_owned());
            }
            let letters = word.chars().count();
            // Acronyms and figures such as «QA», «Q3», «v2» or «30» are topics too.
            let short_topic = letters == 2
                && (original.chars().any(|ch| ch.is_ascii_digit())
                    || original.chars().all(char::is_uppercase));
            ((letters >= 3 || short_topic) && !STOP_WORDS.contains(&word.as_str()))
                .then(|| word.clone())
        })
        .take(32)
        .collect::<Vec<_>>();
    for word in &words {
        let equivalent = EQUIVALENTS
            .iter()
            .find(|group| group.iter().any(|term| term_matches(word, term)));
        let alternatives: Vec<String> = match equivalent {
            Some(group) => group.iter().map(|term| term.to_string()).collect(),
            None => vec![stem(word).to_owned()],
        };
        if !seen.insert(alternatives[0].clone()) {
            continue;
        }
        let weight = if matches!(alternatives[0].as_str(), "acord" | "sugges" | "requisit") {
            CUE_WEIGHT
        } else {
            TOPIC_WEIGHT
        };
        terms.push((alternatives, weight));
    }
    let total_topic_weight = terms
        .iter()
        .filter(|(_, weight)| *weight == TOPIC_WEIGHT)
        .map(|(_, weight)| weight)
        .sum();
    ContextQuery {
        terms,
        total_topic_weight,
    }
}

struct ContextFocus {
    segment: Segment,
    rowid: i64,
}

impl ContextFocus {
    fn load(tx: &Transaction<'_>, meeting_id: &str, segment_id: &str) -> Result<Self> {
        validate_id(segment_id)?;
        tx.query_row(
            &format!(
                "SELECT {SEGMENT_COLUMNS}, s.rowid AS focus_row FROM segments s WHERE s.meeting_id=?1 AND s.id=?2"
            ),
            params![meeting_id, segment_id],
            |row| {
                Ok(Self {
                    segment: Segment::from_row(row)?,
                    rowid: row.get("focus_row")?,
                })
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| tr("No se encuentra la intervención confirmada en esta reunión", "The confirmed entry was not found in this meeting").into())
    }
}

// The selected turn is added explicitly. Other turns must precede it and
// contain no speech from after it ended, including when the tracks overlap.
const BEFORE_FOCUS: &str = "(:focus_start IS NULL OR (
    (s.start_ms, s.rowid) < (:focus_start, :focus_row) AND s.end_ms <= :focus_end
))";

// A couple of recent actions or proposals must not crowd the last approved rule
// out of a generic question. Use the existing per-meeting status index, and honor the
// exact same time boundary as a focused lookup. Already matched passages stay first.
fn decision_fallback(
    db: &Connection,
    meeting_id: &str,
    focus: Option<&ContextFocus>,
    matched: &[Source],
) -> Result<Vec<Segment>> {
    let mut result = Vec::new();
    let has_decision = matched.iter().any(Source::is_decision);
    let has_verified = matched.iter().any(|source| source.is_decision() && source.verified);
    let has_proposal = matched.iter().any(|source| source.status == Some(Status::Proposed));
    for (present, clause, only_if_empty) in [
        (has_verified, "s.status IN ('agreed','requirement') AND s.reviewed=1 AND s.legacy_review=0", false),
        // Keep the wording when no decision was reviewed, but never upgrade its status.
        (has_decision, "s.status IN ('agreed','requirement')", true),
        (has_proposal, "s.status='proposed'", false),
    ] {
        if present || (only_if_empty && !result.is_empty()) { continue; }
        let row = db.prepare_cached(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segments s
             WHERE s.meeting_id=:meeting AND {clause} AND {BEFORE_FOCUS}
             ORDER BY s.start_ms DESC, s.rowid DESC LIMIT 1"
        )).map_err(db_error)?.query_row(
            named_params!{
                ":meeting": meeting_id,
                ":focus_start": focus.map(|f| f.segment.capture.start_ms),
                ":focus_row": focus.map(|f| f.rowid),
                ":focus_end": focus.map(|f| f.segment.capture.end_ms),
            }, Segment::from_row,
        ).optional().map_err(db_error)?;
        if let Some(row) = row {
            if !matched.iter().any(|source| source.id == row.capture.id) {
                result.push(row);
            }
        }
    }
    Ok(result)
}

/// Merges the keyword ranking in `sources` with the local multilingual model's ranking of every
/// turn, so a question in other words or another language still reaches its answer. Turns found
/// only by meaning are added to `sources`. Returns nothing when the model is unavailable.
fn turn_order(query: &str, turns: Vec<Source>, sources: &mut Vec<Source>) -> Option<HashMap<String, usize>> {
    let texts = turns.iter().map(|turn| turn.text.as_str()).collect::<Vec<_>>();
    let scores = pdf_search::encoder::scores(&[query], &texts)?;
    let mut related = turns.into_iter().zip(scores).collect::<Vec<_>>();
    related.sort_by(|(_, a), (_, b)| b[0].total_cmp(&a[0]));
    related.truncate(RELATED_TURNS);
    // The two scores are not comparable, their positions are. Past the best few, a shared
    // everyday word only adds noise.
    let mut merged = HashMap::<String, f32>::new();
    let words = sources.iter().filter(|source| source.kind == SourceKind::Transcript).take(RELATED_TURNS);
    for (position, id) in words.map(|source| &source.id).enumerate()
        .chain(related.iter().map(|(turn, _)| &turn.id).enumerate())
    {
        *merged.entry(id.clone()).or_default() += 1.0 / (60.0 + position as f32);
    }
    for (turn, _) in related {
        if !sources.iter().any(|source| source.kind == SourceKind::Transcript && source.id == turn.id) {
            sources.push(turn);
        }
    }
    let mut order = merged.into_iter().collect::<Vec<_>>();
    order.sort_by(|(a, x), (b, y)| y.total_cmp(x).then_with(|| a.cmp(b)));
    Some(order.into_iter().enumerate().map(|(position, (id, _))| (id, position)).collect())
}

fn matched(
    tx: &Transaction<'_>,
    meeting: &Meeting,
    query: &str,
    include_context: bool,
    focus: Option<&ContextFocus>,
    cloud: bool,
) -> Result<Vec<Source>> {
    let order = if include_context {
        "CASE WHEN s.status='question' THEN 1 ELSE 0 END, bm25(segment_fts, 1.0, 2.0, 0.2), s.start_ms"
    } else {
        "bm25(segment_fts, 1.0, 2.0, 0.2), s.start_ms"
    };
    let (turn_limit, page_limit) = if include_context { (32, 3) } else { (50, 50) };
    let mut transcript = tx
        .prepare(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segment_fts JOIN segments s ON s.rowid=segment_fts.rowid
         WHERE segment_fts MATCH :query AND s.meeting_id=:meeting AND {BEFORE_FOCUS}
         ORDER BY {order} LIMIT :limit"
        ))
        .map_err(db_error)?;
    let mut sources = transcript
        .query_map(
            named_params! {
                ":query": query,
                ":meeting": meeting.id,
                ":limit": turn_limit,
                ":focus_start": focus.map(|focus| focus.segment.capture.start_ms),
                ":focus_row": focus.map(|focus| focus.rowid),
                ":focus_end": focus.map(|focus| focus.segment.capture.end_ms),
            },
            Segment::from_row,
        )
        .map_err(db_error)?
        .map(|row| row.map(Segment::source))
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)?;
    // Interview context is ranked separately. Keep ordinary in-meeting
    // search exact, with the original page text available for inspection.
    if include_context && meeting.profile == Profile::Interview {
        return Ok(sources);
    }
    let page_text = if include_context {
        "snippet(page_fts, 0, '', '', ' … ', 48)"
    } else {
        "p.text"
    };
    let mut pages = tx
        .prepare(&format!(
            "SELECT d.id,d.name,p.page,{page_text} FROM page_fts
         JOIN pages p ON p.rowid=page_fts.rowid JOIN accessible_documents d ON d.id=p.document_id
         WHERE page_fts MATCH ?1 AND d.target_id=?2 AND (NOT ?3 OR d.allow_gemini=1)
         ORDER BY bm25(page_fts),d.id,p.page LIMIT ?4",
        ))
        .map_err(db_error)?;
    let page_sources = pages
        .query_map(
            params![query, meeting.id, cloud, page_limit],
            |row| {
                let document_id: String = row.get(0)?;
                let page: i64 = row.get(2)?;
                Ok(Source {
                    id: format!("pdf-{document_id}-{page}"),
                    kind: SourceKind::Pdf,
                    text: row.get(3)?,
                    start_ms: None,
                    speaker: None,
                    status: None,
                    verified: false,
                    own: false,
                    summary: None,
                    document_id: Some(document_id),
                    document_name: Some(row.get(1)?),
                    page: Some(page),
                    local: None,
                    meeting_id: None,
                    meeting_title: None,
                    citation_number: None,
                })
            },
        )
        .map_err(db_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)?;
    sources.extend(page_sources);
    Ok(sources)
}

fn retrieve(
    connection: &mut Connection,
    meeting_id: &str,
    query: &str,
    include_context: bool,
) -> Result<Vec<Source>> {
    retrieve_with_focus(connection, meeting_id, query, include_context, None, false, false)
        .map(|(sources, _)| sources)
}

fn retrieve_with_focus(
    connection: &mut Connection,
    meeting_id: &str,
    query: &str,
    include_context: bool,
    focus_segment_id: Option<&str>,
    include_following: bool,
    cloud: bool,
) -> Result<(Vec<Source>, Option<String>)> {
    let tx = connection.transaction().map_err(db_error)?;
    let meeting = meeting_by_id(&tx, meeting_id)?;
    let focus = focus_segment_id
        .map(|id| ContextFocus::load(&tx, meeting_id, id))
        .transpose()?;
    let query = focus
        .as_ref()
        .map_or(query, |focus| &focus.segment.capture.text);
    let mut nearby = Vec::new();
    let focus_query = if let Some(focus) = &focus {
        let mut prior = tx.prepare_cached(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM segments s
             WHERE s.meeting_id=:meeting AND s.end_ms >= :recent_start AND {BEFORE_FOCUS}
             ORDER BY s.start_ms DESC,s.rowid DESC LIMIT :limit"
        )).map_err(db_error)?;
        nearby = prior.query_map(
            named_params! {
                ":meeting": meeting_id,
                ":recent_start": focus.segment.capture.start_ms.saturating_sub(FOCUS_PRECEDING_MS),
                ":focus_start": focus.segment.capture.start_ms,
                ":focus_row": focus.rowid,
                ":focus_end": focus.segment.capture.end_ms,
                ":limit": FOCUS_PRECEDING_TURNS as i64,
            },
            Segment::from_row,
        ).map_err(db_error)?
            .map(|row| row.map(Segment::source))
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_error)?;

        Some(std::iter::once(query).chain(nearby.iter().map(|turn| turn.text.as_str()))
            .map(|text| text.split_whitespace().take(16).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>().join(" "))
    } else {
        None
    };
    let expanded = context_query(focus_query.as_deref().unwrap_or(query));
    let fts = if include_context {
        (!expanded.terms.is_empty()).then(|| expanded.expression())
    } else {
        phrase_query(query)
    };
    let mut sources = match fts {
        Some(fts) => matched(&tx, &meeting, &fts, include_context, focus.as_ref(), cloud)?,
        None => Vec::new(),
    };
    if include_context {
        let normalized_question = fold(query);
        let normalize = |text: &str| {
            text.chars()
                .filter(|ch| ch.is_alphanumeric())
                .collect::<String>()
        };
        let question_key = normalize(&normalized_question);
        // A bare «and that?» has no topic of its own. Leave it to the recent turns below.
        let order = if expanded.terms.is_empty() {
            None
        } else {
            let turns = tx.prepare_cached(&format!(
                "SELECT {SEGMENT_COLUMNS} FROM segments s
                 WHERE s.meeting_id=:meeting AND {BEFORE_FOCUS} ORDER BY s.start_ms,s.rowid"
            )).map_err(db_error)?.query_map(
                named_params! {
                    ":meeting": meeting_id,
                    ":focus_start": focus.as_ref().map(|focus| focus.segment.capture.start_ms),
                    ":focus_row": focus.as_ref().map(|focus| focus.rowid),
                    ":focus_end": focus.as_ref().map(|focus| focus.segment.capture.end_ms),
                },
                Segment::from_row,
            ).map_err(db_error)?
                .map(|row| row.map(Segment::source))
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db_error)?;
            turn_order(query, turns, &mut sources)
        };
        let mut ranked: Vec<_> = sources
            .drain(..)
            // An earlier question stays as the anchor of the reply that follows it.
            .filter(|source| {
                source.kind == SourceKind::Pdf || normalize(&fold(&source.text)) != question_key
            })
            .map(|source| {
                let (topics, cues) = expanded.scores(&source);
                let priority = source.decision_priority();
                (topics, priority, cues, source)
            })
            .collect();
        ranked.sort_by_key(|(topics, priority, cues, _)| {
            std::cmp::Reverse((*topics, *priority, *cues))
        });
        let best = ranked.first().map_or(0, |(topics, _, _, _)| *topics);
        let threshold = if order.is_none() && expanded.total_topic_weight > 0 {
            TOPIC_WEIGHT.max(best - TOPIC_WEIGHT)
        } else {
            0
        };
        if let Some(order) = &order {
            ranked.sort_by_key(|(_, _, _, source)| order.get(&source.id).copied().unwrap_or(usize::MAX));
        }
        let limit = if order.is_some() { RELATED_TURNS } else { 5 };
        let mut selected = 0;
        let mut anchors = Vec::new();
        for (topics, _, _, source) in ranked {
            if topics < threshold || (source.kind == SourceKind::Transcript && selected == limit) {
                continue;
            }
            if source.kind == SourceKind::Transcript {
                selected += 1;
                anchors.push((source.id.clone(), source.status == Some(Status::Question)));
            }
            sources.push(source);
        }
        if meeting.profile == Profile::Interview {
            // Search the entire selected question, even if its key term falls
            // after a long spoken preamble. Only borrow previous topics for a
            // short follow-up. A question is not evidence about the candidate.
            let pdf_question = if query.split_whitespace().count() <= 5 && context_query(query).terms.len() < 2 {
                focus_query.as_deref().unwrap_or(query)
            } else {
                query
            };
            let pages = pdf_search::interview(&tx, &meeting, pdf_question, cloud)?;
            sources.splice(0..0, pages);
        }
        // The reply to a question, or the confirmation or correction of a statement,
        // rarely repeats its words. Bring the turns that follow each match.
        let mut following = tx
            .prepare_cached(&format!(
                "SELECT {SEGMENT_COLUMNS} FROM segments s,
                    (SELECT start_ms AS hit_start, rowid AS hit_row, end_ms AS hit_end
                     FROM segments WHERE meeting_id=:meeting AND id=:id) hit
                 WHERE s.meeting_id=:meeting AND (s.start_ms, s.rowid) > (hit_start, hit_row)
                   AND s.start_ms <= hit_end + :window AND {BEFORE_FOCUS}
                 ORDER BY s.start_ms, s.rowid LIMIT :limit"
            ))
            .map_err(db_error)?;
        let mut added = 0;
        for (id, question) in anchors {
            if added >= if order.is_some() { RELATED_TURNS } else { FOLLOWING_TURNS } {
                break;
            }
            let rows = following
                .query_map(
                    named_params! {
                        ":meeting": meeting_id,
                        ":id": id,
                        ":window": FOLLOWING_WINDOW_MS,
                        ":limit": if question { 2 } else { 1 },
                        ":focus_start": focus.as_ref().map(|focus| focus.segment.capture.start_ms),
                        ":focus_row": focus.as_ref().map(|focus| focus.rowid),
                        ":focus_end": focus.as_ref().map(|focus| focus.segment.capture.end_ms),
                    },
                    Segment::from_row,
                )
                .map_err(db_error)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db_error)?;
            let mut position = sources
                .iter()
                .position(|source| source.kind == SourceKind::Transcript && source.id == id)
                .map_or(sources.len(), |index| index + 1);
            for row in rows {
                if normalize(&fold(&row.capture.text)) == question_key {
                    continue;
                }
                let known = sources.iter().position(|source| {
                    source.kind == SourceKind::Transcript && source.id == row.capture.id
                });
                if let Some(index) = known {
                    // Read a reply right after its question, even if both matched.
                    if index > position {
                        sources[position..=index].rotate_right(1);
                        position += 1;
                    }
                    continue;
                }
                sources.insert(position, row.source());
                position += 1;
                added += 1;
            }
        }
        drop(following);
        // Fallback retains prior decisions and recent speech for context-dependent
        // questions whose own words give the index too little to work with.
        let strong_match = best >= TOPIC_WEIGHT && best * 3 >= expanded.total_topic_weight * 2;
        if strong_match && focus.is_none() {
            tx.commit().map_err(db_error)?;
            return Ok((sources, None));
        }
        for row in decision_fallback(&tx, meeting_id, focus.as_ref(), &sources)? {
            if normalize(&fold(&row.capture.text)) != question_key {
                sources.push(row.source());
            }
        }
        for (clause, limit) in [
            (
                "s.status IN ('agreed','requirement','proposed','action')",
                2,
            ),
            ("s.status<>'question'", 2),
        ] {
            let mut stmt = tx
                .prepare(&format!(
                    "SELECT {SEGMENT_COLUMNS} FROM segments s
                 WHERE s.meeting_id=:meeting AND {clause} AND {BEFORE_FOCUS}
                 ORDER BY s.start_ms DESC,s.rowid DESC LIMIT :limit"
                ))
                .map_err(db_error)?;
            let rows = stmt
                .query_map(
                    named_params! {
                        ":meeting": meeting_id,
                        ":limit": limit,
                        ":focus_start": focus.as_ref().map(|focus| focus.segment.capture.start_ms),
                        ":focus_row": focus.as_ref().map(|focus| focus.rowid),
                        ":focus_end": focus.as_ref().map(|focus| focus.segment.capture.end_ms),
                    },
                    Segment::from_row,
                )
                .map_err(db_error)?;
            for row in rows {
                let row = row.map_err(db_error)?;
                if normalize(&fold(&row.capture.text)) == question_key {
                    continue;
                }
                if !sources.iter().any(|source| {
                    source.kind == SourceKind::Transcript && source.id == row.capture.id
                }) {
                    sources.push(row.source());
                }
            }
        }
    }
    if let Some(focus) = focus {
        let focus_start = focus.segment.capture.start_ms;
        let focus_end = focus.segment.capture.end_ms;
        for source in nearby.into_iter().rev() {
            sources.retain(|existing| existing.kind != SourceKind::Transcript || existing.id != source.id);
            sources.insert(0, source);
        }
        if meeting.profile == Profile::Interview && sources.iter().any(|s| s.kind == SourceKind::Pdf) {
            // Reserve evidence slots before blending previous meetings or
            // repositories. The selected speaker stays citation number one.
            sources.sort_by_key(|s| s.kind != SourceKind::Pdf);
        }
        sources.insert(0, focus.segment.source());
        if include_following {
            let mut statement = tx.prepare_cached(&format!(
                "SELECT {SEGMENT_COLUMNS} FROM segments s
                 WHERE s.meeting_id=?1 AND s.start_ms BETWEEN ?2 AND ?3
                   AND (s.start_ms,s.rowid)>(?4,?5)
                 ORDER BY s.start_ms,s.rowid LIMIT ?6"
            )).map_err(db_error)?;
            let following = statement.query_map(
                params![meeting_id, focus_end, focus_end.saturating_add(FOLLOWING_WINDOW_MS),
                    focus_start, focus.rowid, RETRY_FOLLOWING_TURNS],
                Segment::from_row,
            ).map_err(db_error)?
                .map(|row| row.map(Segment::source))
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db_error)?;
            sources.splice(1..1, following);
        }
        let mut superseded = sources
            .iter_mut()
            .filter(|source| source.status == Some(Status::Superseded))
            .peekable();
        if superseded.peek().is_some() {
            let mut replacement = tx.prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM segments s WHERE s.meeting_id=?1
                 AND s.supersedes_id=?2 AND ((s.start_ms,s.rowid) > (?3,?4) OR s.end_ms>?5))",
            ).map_err(db_error)?;
            for source in superseded {
                let later: bool = replacement
                    .query_row(
                        params![meeting_id, source.id, focus_start, focus.rowid, focus_end],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if later {
                    source.status = None;
                }
            }
        }
    }
    tx.commit().map_err(db_error)?;
    Ok((sources, focus_query))
}

pub fn context_for(app: &AppHandle, meeting_id: &str, query: &str, cloud: bool) -> Result<Vec<Source>> {
    retrieve_with_focus(&mut connect(app)?, meeting_id, query, true, None, false, cloud)
        .map(|(sources, _)| sources)
}

pub(super) fn context_for_turn(app: &AppHandle, meeting_id: &str, segment_id: &str, include_following: bool, cloud: bool) -> Result<(Vec<Source>, String)> {
    let (sources, query) = retrieve_with_focus(&mut connect(app)?, meeting_id, "", true, Some(segment_id), include_following, cloud)?;
    Ok((sources, query.unwrap_or_default()))
}

pub(super) fn interview_pages(
    app: &AppHandle, record: &Meeting, query: &str, cloud: bool, found: Vec<Source>, room: usize,
) -> Result<Vec<Source>> {
    let mut connection = connect(app)?;
    let tx = connection.transaction().map_err(db_error)?;
    pdf_search::complete(&tx, record, query, cloud, found, room)
}

/// The previous session and the notes of the small folders in full, with permission to read ahead.
pub(super) fn read_ahead(app: &AppHandle, record: &Meeting) -> Result<Vec<Source>> {
    if !record.options.read_ahead {
        return Ok(Vec::new());
    }
    // Without the index, only what a search finds.
    let notes = app.try_state::<local_context::Index>()
        .and_then(|index| index.notes(local_scope(record)).ok()).unwrap_or_default();
    // It takes a while to check the notes. The rest goes with the permissions of this moment.
    let connection = connect(app)?;
    let mut material = lifecycle::previous_turns(&connection, &meeting_by_id(&connection, &record.id)?, true)?;
    material.extend(notes.into_iter().map(Source::from));
    Ok(material)
}

/// What the candidate wrote or said before this interview and Gemini can read now: the
/// documents, what an answer already `used` and what can be read ahead.
pub(super) fn interview_material(app: &AppHandle, record: &Meeting, used: Vec<Source>) -> Result<Vec<Source>> {
    let index = app.try_state::<local_context::Index>();
    let scope = local_scope(record);
    let (notes, turns): (Vec<_>, Vec<_>) = used.into_iter().partition(|source| source.local.is_some());
    let mut material = read_ahead(app, record)?;
    material.extend(notes.into_iter().filter(|source| source.local.as_ref().zip(index.as_ref()).is_some_and(|(local, index)| {
        index.revisions_current(scope, std::slice::from_ref(&source.id)).unwrap_or(false)
            && index.authorized(scope, std::slice::from_ref(&local.source_id), true).unwrap_or(false)
    })));
    let connection = connect(app)?;
    let record = meeting_by_id(&connection, &record.id)?;
    let previous = lifecycle::previous_meeting_id(&record, true);
    material.extend(turns.into_iter().filter(|turn| previous.is_some() && turn.meeting_id.as_deref() == previous));
    material.extend(pdf_search::authorized_pages(&connection, &record, true)?);
    Ok(material)
}

/// Load the vectors of the long documents, so that the first question does not wait for them.
pub(super) fn prepare_interview_pages(app: &AppHandle, meeting_id: &str) {
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let pieces = connect(&app).and_then(|db| {
            let meeting = meeting_by_id(&db, &id)?;
            if meeting.profile != Profile::Interview {
                return Ok(Vec::new());
            }
            pdf_search::meanings_to_prepare(&db, &meeting)
        });
        for piece in pieces.unwrap_or_default() {
            pdf_search::encoder::prepare(&piece);
            // Give way to the turns of the meeting, which wait for the same model.
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
}

pub(super) fn previous_context_for(
    app: &AppHandle,
    meeting_id: &str,
    query: &str,
    cloud: bool,
) -> Result<Vec<Source>> {
    previous_sources_for(app, meeting_id, query, true, cloud)
}

fn previous_sources_for(
    app: &AppHandle,
    meeting_id: &str,
    query: &str,
    include_context: bool,
    cloud: bool,
) -> Result<Vec<Source>> {
    let mut connection = connect(app)?;
    let tx = connection.transaction().map_err(db_error)?;
    let record = meeting_by_id(&tx, meeting_id)?;
    let sources = lifecycle::previous_sources(&tx, &record, query, include_context, cloud)?;
    tx.commit().map_err(db_error)?;
    Ok(sources)
}

pub fn meeting_for(app: &AppHandle, meeting_id: &str) -> Result<Meeting> {
    meeting_by_id(&connect(app)?, meeting_id)
}

pub(super) fn local_scope(record: &Meeting) -> SearchScope<'_> {
    SearchScope {
        meeting_id: &record.id,
        profile: record.profile.as_str(),
        project: None,
    }
}

/// Longest wait for notes and repositories. The provider takes far longer than this,
/// so an answer with its evidence is worth the wait.
const LOCAL_SEARCH_BUDGET: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum LocalSearchIssue {
    PartialTimeout,
    IndexUnavailable,
}

#[derive(Default)]
pub(super) struct LocalSearch {
    pub sources: Vec<Source>,
    /// The passages behind `sources`, if the question describes code of a large
    /// repository without naming it and a second search is worth trying.
    pub described: Vec<ContextHit>,
    pub timed_out: bool,
    pub failed: bool,
}

impl LocalSearch {
    fn issue(&self) -> Option<LocalSearchIssue> {
        if self.failed {
            Some(LocalSearchIssue::IndexUnavailable)
        } else if self.timed_out {
            Some(LocalSearchIssue::PartialTimeout)
        } else {
            None
        }
    }
}

/// Keep verified passages from either index when the other one is incomplete.
pub(super) async fn local_search(
    app: &AppHandle,
    meeting: &Meeting,
    query: &str,
    cloud: bool,
    limit: usize,
) -> LocalSearch {
    let Some(index) = app.try_state::<local_context::Index>() else {
        return LocalSearch { failed: true, ..Default::default() };
    };
    let index = index.inner().clone();
    let scope = local_scope(meeting);
    let (hits, issues) = local_hits(&index, scope, query, cloud, limit).await;
    let described = if (5..=8).contains(&limit) && issues.iter().all(Option::is_none) && index.describes_code(scope, query, cloud, &hits) {
        hits.clone()
    } else {
        Vec::new()
    };
    LocalSearch {
        described,
        sources: hits.into_iter().map(Source::from).collect(),
        timed_out: issues.contains(&Some(LocalSearchIssue::PartialTimeout)),
        failed: issues.contains(&Some(LocalSearchIssue::IndexUnavailable)),
    }
}

/// Search again with the words proposed for the question. None if they add nothing.
/// Next to the chosen sources goes what the search ranked after them.
pub(super) async fn search_described(
    app: &AppHandle, meeting: &Meeting, question: &str, terms: &[String], found: Vec<ContextHit>,
) -> Option<(Vec<Source>, local_context::Ranked)> {
    if terms.is_empty() {
        return None;
    }
    let index = app.try_state::<local_context::Index>()?.inner().clone();
    let (meeting_id, profile) = (meeting.id.clone(), meeting.profile.as_str());
    let (question, terms) = (question.to_owned(), terms.to_vec());
    let deadline = Instant::now() + LOCAL_SEARCH_BUDGET;
    let search = tokio::task::spawn_blocking(move || {
        let scope = SearchScope { meeting_id: &meeting_id, profile, project: None };
        index.described(scope, &question, &terms, true, found, deadline)
    });
    let (hits, next) = tokio::time::timeout_at(deadline.into(), search).await.ok()?.ok()??;
    Some((hits.into_iter().map(Source::from).collect(), next))
}

/// Notes in another language than the question, which its words do not find, by their meaning.
/// `language` is the one of the question.
pub(super) async fn foreign_notes(app: &AppHandle, meeting: &Meeting, question: &str, language: &'static str, chosen: &[Source]) -> Vec<Source> {
    let Some(index) = app.try_state::<local_context::Index>() else { return Vec::new() };
    let index = index.inner().clone();
    let (meeting_id, profile) = (meeting.id.clone(), meeting.profile.as_str());
    let (question, chosen) = (question.to_owned(), chosen.to_vec());
    let deadline = Instant::now() + LOCAL_SEARCH_BUDGET;
    let search = tokio::task::spawn_blocking(move || {
        let scope = SearchScope { meeting_id: &meeting_id, profile, project: None };
        index.foreign_notes(scope, language, &chosen, deadline, || pdf_search::encoder::question(&question, deadline))
    });
    let notes = tokio::time::timeout_at(deadline.into(), search).await;
    // The next question finds what this one could not wait for.
    prepare_foreign_notes(app, &meeting.id, Some(language));
    match notes {
        Ok(Ok(Ok(notes))) => notes.into_iter().map(Source::from).collect(),
        Ok(Ok(Err(error))) => {
            log::warn!("The notes in another language were not searched: {error}");
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// The preparation of notes in progress, if any, and the one that comes after it.
struct Preparing {
    running: bool,
    next: Option<(String, Option<&'static str>)>,
}

static PREPARING: std::sync::Mutex<Preparing> = std::sync::Mutex::new(Preparing { running: false, next: None });

fn preparing() -> std::sync::MutexGuard<'static, Preparing> {
    PREPARING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Prepare the notes in other languages than this one, or than the one of the session. The model
/// is not loaded if there are none. The last session that asks goes first: what was ready of the
/// others is kept, and they go on the next time that they ask.
pub(super) fn prepare_foreign_notes(app: &AppHandle, meeting_id: &str, language: Option<&'static str>) {
    let Some(index) = app.try_state::<local_context::Index>() else { return };
    let (app, index) = (app.clone(), index.inner().clone());
    {
        let mut preparing = preparing();
        preparing.next = Some((meeting_id.to_owned(), language));
        if std::mem::replace(&mut preparing.running, true) {
            return;
        }
    }
    tauri::async_runtime::spawn_blocking(move || loop {
        let (id, language) = {
            let mut preparing = preparing();
            let Some(next) = preparing.next.take() else {
                preparing.running = false;
                return;
            };
            next
        };
        let prepared = meeting_for(&app, &id).and_then(|meeting| {
            let language = language.unwrap_or(match meeting.language {
                TranscriptionLanguage::Spanish => "spa",
                TranscriptionLanguage::English => "eng",
                TranscriptionLanguage::Auto => tr("spa", "eng"),
            });
            index.prepare_foreign_notes(local_scope(&meeting), language, |piece| {
                if preparing().next.is_some() {
                    return None;
                }
                // Give way to the turns of the meeting, which wait for the same model.
                std::thread::sleep(Duration::from_millis(1));
                pdf_search::encoder::passage(piece)
            })
        });
        match prepared {
            Ok(true) => pdf_search::encoder::load(),
            Ok(false) => {}
            Err(error) => log::warn!("The notes in another language were not prepared: {error}"),
        }
    });
}

/// Entire files and further passages to send after the chosen sources, with the sources that
/// send entire files.
pub(super) async fn more_sources(
    app: &AppHandle, meeting: &Meeting, question: &str, chosen: &[Source], next: local_context::Ranked, excluded: Vec<PathBuf>, room: usize,
) -> (Vec<Source>, Vec<String>) {
    let Some(index) = app.try_state::<local_context::Index>().filter(|_| chosen.iter().any(|source| source.local.is_some())) else {
        return Default::default();
    };
    let index = index.inner().clone();
    let (meeting_id, profile) = (meeting.id.clone(), meeting.profile.as_str());
    let (question, chosen) = (question.to_owned(), chosen.to_vec());
    let deadline = Instant::now() + LOCAL_SEARCH_BUDGET;
    let (ready, parts) = std::sync::mpsc::channel();
    let search = tokio::task::spawn_blocking(move || {
        let scope = SearchScope { meeting_id: &meeting_id, profile, project: None };
        index.more(scope, &question, &chosen, next, &excluded, room, deadline, |part| _ = ready.send(part));
    });
    // Without time for the rest, what is ready goes.
    let _ = tokio::time::timeout_at(deadline.into(), search).await;
    let mut more = local_context::More::default();
    more.extend(parts.try_iter());
    (more.hits.into_iter().map(Source::from).collect(), more.whole)
}

// One path for live searches and replay. Each worker verifies its own grants
// and revisions before the candidates can be combined.
async fn local_hits(
    index: &local_context::Index,
    scope: SearchScope<'_>,
    query: &str,
    cloud: bool,
    limit: usize,
) -> (Vec<ContextHit>, [Option<LocalSearchIssue>; 2]) {
    let profile = Profile::from_db(scope.profile).as_str();
    let deadline = Instant::now() + LOCAL_SEARCH_BUDGET;
    let manual_request = limit == 8;
    let limit = if manual_request && !local_context::manual_enabled(query) { 5 } else { limit };
    let search = |kind| {
        search_local_kind(
            index.clone(), scope.meeting_id.to_owned(), profile, query.to_owned(),
            cloud, kind, limit, deadline,
        )
    };
    let ((mut notes, notes_issue), (code, code_issue)) =
        tokio::join!(search(Kind::Obsidian), search(Kind::Git));
    notes.extend(code);
    let hits = if limit == 8 {
        local_context::manual_hits(query, notes)
    } else {
        local_context::merge_verified_hits(query, notes, limit)
    };
    let issues = [notes_issue, code_issue];
    // The search screen lists more passages and shows each one as it was found.
    if !(5..=8).contains(&limit) || hits.is_empty() || Instant::now() >= deadline {
        return (hits, issues);
    }
    let supplement = manual_request && issues.iter().all(Option::is_none)
        && query.split_whitespace().take(4).count() == 4;
    let index = index.clone();
    let meeting = scope.meeting_id.to_owned();
    let question = query.to_owned();
    let original = hits.clone();
    let search = tokio::task::spawn_blocking(move || {
        let scope = SearchScope { meeting_id: &meeting, profile, project: None };
        index.complete(scope, &question, cloud, original, supplement, deadline)
    });
    match tokio::time::timeout_at(deadline.into(), search).await {
        Ok(Ok(completed)) => (completed, issues),
        _ => (hits, issues),
    }
}

/// Exercise the meeting workers without creating a meeting or sending data to a provider.
#[cfg(test)]
pub(super) async fn pilot_meeting_hits(
    index: &local_context::Index,
    scope: SearchScope<'_>,
    query: &str,
    cloud: bool,
    limit: usize,
) -> Vec<ContextHit> {
    assert_eq!(Profile::from_db(scope.profile).as_str(), scope.profile);
    assert!(scope.project.is_none());
    let (hits, issues) = local_hits(index, scope, query, cloud, limit).await;
    assert!(issues.iter().all(Option::is_none), "incomplete meeting search");
    hits
}

async fn search_local_kind(
    index: local_context::Index,
    meeting_id: String,
    profile: &'static str,
    query: String,
    cloud: bool,
    kind: Kind,
    limit: usize,
    deadline: Instant,
) -> (Vec<ContextHit>, Option<LocalSearchIssue>) {
    let (progress, partial) = tokio::sync::watch::channel(Vec::new());
    let search = tokio::task::spawn_blocking(move || {
        let mut published = 0;
        let mut timed_out = false;
        let hits = index.search_with_progress(
            SearchScope {
                meeting_id: &meeting_id,
                profile,
                project: None,
            },
            &query,
            cloud,
            Some(kind),
            limit,
            Some(deadline),
            |hits| {
                if hits.len() > published {
                    progress.send_replace(hits.to_vec());
                    published = hits.len();
                }
                timed_out = Instant::now() >= deadline;
                !timed_out && !progress.is_closed()
            },
        )?;
        Ok::<_, String>((hits, timed_out))
    });
    let (hits, issue) = match tokio::time::timeout_at(deadline.into(), search).await {
        Ok(Ok(Ok((hits, timed_out)))) => (hits, timed_out.then_some(LocalSearchIssue::PartialTimeout)),
        Ok(Ok(Err(_))) if Instant::now() >= deadline => (partial.borrow().clone(), Some(LocalSearchIssue::PartialTimeout)),
        Ok(Ok(Err(error))) => {
            log::warn!("Local context {kind:?} search failed: {error}");
            (partial.borrow().clone(), Some(LocalSearchIssue::IndexUnavailable))
        }
        Ok(Err(error)) => {
            log::warn!("Local context {kind:?} search worker failed: {error}");
            (partial.borrow().clone(), Some(LocalSearchIssue::IndexUnavailable))
        }
        Err(_) => (partial.borrow().clone(), Some(LocalSearchIssue::PartialTimeout)),
    };
    if issue == Some(LocalSearchIssue::PartialTimeout) {
        log::warn!(
            "Local context {kind:?} search exceeded {} ms with {} verified hits",
            LOCAL_SEARCH_BUDGET.as_millis(),
            hits.len()
        );
    }
    (hits, issue)
}

pub(super) fn blend_context(
    mut meeting: Vec<Source>,
    mut local: Vec<Source>,
    previous: Vec<Source>,
    focused: bool,
) -> Vec<Source> {
    if local.is_empty() && previous.is_empty() {
        return meeting;
    }
    let priority = if focused { 1 + FOCUS_PRECEDING_TURNS } else { 3 };
    let meeting_tail = meeting.split_off(meeting.len().min(priority));
    // Keep both the requested behaviour and its implementation even if an
    // earlier meeting or a selected turn leaves fewer than five slots.
    let alternate = local.first().and_then(|best| {
        local.iter().position(|source| source.kind != best.kind)
    });
    let reserve = if alternate.is_some() { 2 } else { 0 };
    let previous_limit = if local.is_empty() { 4 } else { 2 };
    let available = (8 - meeting.len()).saturating_sub(reserve);
    meeting.extend(previous.into_iter().take(previous_limit.min(available)));
    let slots = (if focused { 3 } else { 8 }).min(8 - meeting.len());
    if let Some(index) = alternate.filter(|&index| slots >= 2 && index >= slots) {
        local.swap(slots - 1, index);
    }
    meeting.extend(local.into_iter().take(slots));
    meeting.extend(meeting_tail.into_iter().take(8 - meeting.len()));
    meeting
}

pub fn set_capture_origin(app: &AppHandle, meeting_id: &str, origin: i64) -> Result<()> {
    let changed = connect(app)?.execute(
        "UPDATE meetings SET capture_started_ms=coalesce(capture_started_ms,?2) WHERE id=?1 AND ended_at IS NULL",
        params![meeting_id, origin],
    ).map_err(db_error)?;
    if changed == 0 {
        return Err(tr("La reunión ya terminó o no existe", "The meeting has ended or no longer exists").into());
    }
    Ok(())
}

pub(super) fn save_confirmed(
    app: &AppHandle,
    meeting_id: &str,
    segment: SegmentInput,
    original_text: Option<&str>,
) -> Result<Segment> {
    let mut connection = connect(app)?;
    let id = segment.id.clone();
    // Prepare each live turn for `turn_order` as it arrives, so a question does not wait for them
    // all. Opening a finished meeting does not load the model, which takes about 450 MB.
    let text = segment.text.clone();
    tauri::async_runtime::spawn_blocking(move || pdf_search::encoder::prepare(&text));
    write_segments(&mut connection, meeting_id, [(segment, original_text)])?;
    connection.query_row(
        &format!("SELECT {SEGMENT_COLUMNS} FROM segments s WHERE s.meeting_id=?1 AND s.id=?2"),
        params![meeting_id, id],
        Segment::from_row,
    ).map_err(db_error)
}

pub fn save_gap(app: &AppHandle, meeting_id: &str, gap: Gap) -> Result<()> {
    record_gap(&connect(app)?, meeting_id, gap)
}

fn pause_meeting(connection: &mut Connection, meeting_id: &str, at_ms: i64) -> Result<()> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    for channel in [Channel::Mic, Channel::System] {
        tx.execute(
            "INSERT INTO gaps(meeting_id,id,start_ms,channel,reason)
             SELECT ?1,?2,max(?4,coalesce(max(end_ms),?4)),?3,'Captura en pausa' FROM gaps
             WHERE meeting_id=?1 AND channel=?3
             HAVING count(CASE WHEN end_ms IS NULL THEN 1 END)=0",
            params![
                meeting_id,
                Uuid::new_v4().to_string(),
                channel.as_str(),
                at_ms
            ],
        )
        .map_err(db_error)?;
    }
    tx.commit().map_err(db_error)
}

pub fn save_pause(app: &AppHandle, meeting_id: &str, at_ms: i64) -> Result<()> {
    pause_meeting(&mut connect(app)?, meeting_id, at_ms)
}

pub fn checkpoint_capture(
    app: &AppHandle,
    meeting_id: &str,
    channel: Channel,
    observed_ms: i64,
) -> Result<()> {
    connect(app)?.execute(
        "INSERT INTO capture_checkpoints(meeting_id,channel,observed_ms) VALUES (?1,?2,?3)
         ON CONFLICT(meeting_id,channel) DO UPDATE SET observed_ms=max(capture_checkpoints.observed_ms,excluded.observed_ms)",
        params![meeting_id,channel.as_str(),observed_ms],
    ).map_err(db_error)?;
    Ok(())
}

pub fn clear_capture_checkpoint(app: &AppHandle, meeting_id: &str, channel: Channel) -> Result<()> {
    connect(app)?
        .execute(
            "DELETE FROM capture_checkpoints WHERE meeting_id=?1 AND channel=?2",
            params![meeting_id, channel.as_str()],
        )
        .map_err(db_error)?;
    Ok(())
}

fn recover_checkpoints(connection: &mut Connection) -> Result<usize> {
    let tx = connection.transaction().map_err(db_error)?;
    let changed = tx
        .execute(
            "INSERT INTO gaps(meeting_id,id,start_ms,channel,reason)
         SELECT c.meeting_id,'unclean-' || c.channel || '-' || c.observed_ms,
                max(c.observed_ms, coalesce((SELECT max(s.end_ms) FROM segments s
                    WHERE s.meeting_id=c.meeting_id AND s.channel=c.channel), 0)),
                c.channel,'Cierre inesperado desde el último punto de captura registrado'
         FROM capture_checkpoints c JOIN meetings m ON m.id=c.meeting_id
         WHERE m.ended_at IS NULL
         ON CONFLICT(meeting_id,id) DO NOTHING",
            [],
        )
        .map_err(db_error)?;
    tx.execute("DELETE FROM capture_checkpoints", [])
        .map_err(db_error)?;
    tx.commit().map_err(db_error)?;
    Ok(changed)
}

pub fn recover_capture_checkpoints(app: &AppHandle) -> Result<usize> {
    recover_checkpoints(&mut connect(app)?)
}

#[tauri::command]
pub fn wb_create_meeting(
    app: AppHandle,
    title: String,
    profile: Profile,
    calendar_event: Option<String>,
    brief: Option<String>,
    language: Option<TranscriptionLanguage>,
    source_meeting_id: Option<String>,
    reuse_document_ids: Option<Vec<String>>,
    gemini_document_ids: Option<Vec<String>>,
    excluded_document_ids: Option<Vec<String>>,
    excluded_source_ids: Option<Vec<String>>,
    reminders: Option<Vec<agenda::Reference>>,
    use_previous_context: Option<bool>,
    allow_previous_context_in_gemini: Option<bool>,
    options: Option<MeetingOptions>,
) -> Result<Meeting> {
    let mut connection = connect(&app)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut meeting = create_meeting(&tx, title, profile, calendar_event, brief, language.unwrap_or_default())?;
    let copies = lifecycle::reuse_preparation(
        &tx,
        &mut meeting,
        source_meeting_id.as_deref(),
        &reuse_document_ids.unwrap_or_default(),
        use_previous_context.unwrap_or(false),
        allow_previous_context_in_gemini.unwrap_or(false),
    )?;
    attachments::apply_setup(
        &tx,
        &meeting,
        &copies,
        gemini_document_ids.as_deref().unwrap_or_default(),
        excluded_document_ids.as_deref().unwrap_or_default(),
    )?;
    lifecycle::link_calendar_occurrence(&tx, &mut meeting)?;
    agenda::attach(&tx, &meeting.id, reminders.as_deref().unwrap_or_default())?;
    if let Some(options) = options {
        meeting.options = set_meeting_options(&tx, &meeting.id, options)?;
    }
    if let Some(excluded) = excluded_source_ids.filter(|ids| !ids.is_empty()) {
        // Publish the meeting only after the private index accepts its exclusions.
        // On failed commit the generated UUID is never reused.
        let index = app.try_state::<local_context::Index>()
            .ok_or(tr("Índice de fuentes no disponible", "Source index unavailable"))?;
        index.exclude_profile_sources(local_scope(&meeting), &excluded)?;
        if let Err(error) = tx.commit() {
            let _ = index.revoke_meeting(&meeting.id);
            return Err(db_error(error));
        }
    } else {
        tx.commit().map_err(db_error)?;
    }
    Ok(meeting)
}

fn set_meeting_options(
    connection: &Connection,
    meeting_id: &str,
    mut options: MeetingOptions,
) -> Result<MeetingOptions> {
    if options.capture_model.as_deref().is_some_and(|model| !matches!(model, "parakeet-ultra" | "whisper-turbo")) {
        return Err(tr("Elige un modelo de transcripción disponible", "Choose an available transcription model").into());
    }
    if options.notes_model.as_deref().is_some_and(|model| !NOTES_MODELS.contains(&model)) {
        return Err(tr("Elige un modelo disponible para leer las notas", "Choose an available model to read the notes").into());
    }
    if let Some(provider) = options.provider {
        options.response_model = Some(response_model(provider, options.response_model.as_deref())?);
    } else {
        options.response_model = None;
    }
    options.audio_consent &= options.provider == Some(Provider::GeminiLive);
    let changed = connection
        .execute(
            "UPDATE meetings SET auto_answer=?2, retain_audio=?3, audio_consent=?4,
             capture_model=?5, response_provider=?6, response_model=?7, read_ahead=?8, notes_model=?9 WHERE id=?1",
            params![
                meeting_id,
                options.auto_answer,
                options.retain_audio,
                options.audio_consent,
                options.capture_model,
                options.provider.map(Provider::as_str),
                options.response_model,
                options.read_ahead,
                options.notes_model
            ],
        )
        .map_err(db_error)?;
    if changed == 0 {
        return Err(tr("No se encuentra la reunión", "Meeting not found").into());
    }
    Ok(options)
}

#[tauri::command]
pub async fn wb_set_meeting_options(
    app: AppHandle,
    state: tauri::State<'_, Requests>,
    meeting_id: String,
    options: MeetingOptions,
) -> Result<MeetingOptions> {
    state.update_meeting_options(&meeting_id, &app.state::<super::capture::Capture>(), || {
        let connection = connect(&app)?;
        let previous = meeting_by_id(&connection, &meeting_id)?.options;
        let saved = set_meeting_options(&connection, &meeting_id, options)?;
        Ok((previous, saved))
    }).await
}

#[tauri::command]
pub async fn wb_delete_meeting(app: AppHandle, meeting_id: String) -> Result<()> {
    lifecycle::delete_meeting(app, meeting_id).await
}

#[tauri::command]
pub fn wb_list_meetings(app: AppHandle) -> Result<Vec<Meeting>> {
    list_meetings(&connect(&app)?)
}

#[tauri::command]
pub fn wb_meeting(app: AppHandle, meeting_id: String) -> Result<MeetingRecord> {
    load_meeting(&mut connect(&app)?, &meeting_id)
}

#[tauri::command]
pub async fn wb_answers(app: AppHandle, meeting_id: String) -> Result<Vec<SavedAnswer>> {
    let index = app.try_state::<local_context::Index>().map(|state| state.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        answers::load_authorized(&mut connect(&app)?, index.as_ref(), &meeting_id)
    })
    .await
    .map_err(|_| "No se pudo cargar el historial de respuestas")?
}

#[tauri::command]
pub fn wb_pin_answer(
    app: AppHandle,
    meeting_id: String,
    answer_id: String,
    pinned: bool,
) -> Result<()> {
    answers::pin(&connect(&app)?, &meeting_id, &answer_id, pinned)
}

#[tauri::command]
pub fn wb_save_segments(
    app: AppHandle,
    meeting_id: String,
    segments: Vec<SegmentInput>,
) -> Result<()> {
    save_segments(&mut connect(&app)?, &meeting_id, segments)
}

#[tauri::command]
pub fn wb_record_gap(app: AppHandle, meeting_id: String, gap: Gap) -> Result<()> {
    record_gap(&connect(&app)?, &meeting_id, gap)
}

#[tauri::command]
pub fn wb_end_meeting(app: AppHandle, meeting_id: String) -> Result<()> {
    app.state::<super::capture::Capture>().with_inactive_meeting(&meeting_id, || {
        end_meeting(&mut connect(&app)?, &meeting_id, Utc::now())
    })
}

fn end_meeting(
    connection: &mut Connection,
    meeting_id: &str,
    now: chrono::DateTime<Utc>,
) -> Result<()> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let meeting = meeting_by_id(&tx, meeting_id)?;
    let ended_at = meeting.ended_at.unwrap_or_else(|| now.to_rfc3339());
    let origin = match meeting.capture_started_ms {
        Some(origin) => origin,
        None => chrono::DateTime::parse_from_rfc3339(&meeting.created_at)
            .map_err(|error| error.to_string())?
            .timestamp_millis(),
    };
    let end_ms = (chrono::DateTime::parse_from_rfc3339(&ended_at)
        .map_err(|error| error.to_string())?
        .timestamp_millis()
        - origin)
        .max(0);
    tx.execute(
        "UPDATE gaps SET end_ms=max(start_ms,?2) WHERE meeting_id=?1 AND end_ms IS NULL",
        params![meeting_id, end_ms],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE meetings SET ended_at=?2 WHERE id=?1",
        params![meeting_id, ended_at],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)
}

#[tauri::command]
pub fn wb_review_segment(
    app: AppHandle,
    meeting_id: String,
    segment_id: String,
    review: Review,
) -> Result<()> {
    review_segment(&mut connect(&app)?, &meeting_id, &segment_id, review)
}

#[derive(Serialize)]
pub struct SearchResult {
    sources: Vec<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issue: Option<LocalSearchIssue>,
}

#[tauri::command]
pub async fn wb_search(app: AppHandle, meeting_id: String, query: String) -> Result<SearchResult> {
    let record = meeting_for(&app, &meeting_id)?;
    let mut results = retrieve(&mut connect(&app)?, &meeting_id, &query, false)?;
    let local = local_search(&app, &record, &query, false, 12).await;
    let issue = local.issue();
    results.extend(local.sources);
    results.extend(previous_sources_for(&app, &meeting_id, &query, false, false)?);
    results.extend(capture_context(&app, &meeting_id, &query, false)?);
    Ok(SearchResult { sources: results, issue })
}

#[tauri::command]
pub async fn wb_context(app: AppHandle, meeting_id: String, query: String) -> Result<Vec<Source>> {
    let record = meeting_for(&app, &meeting_id)?;
    let sources = context_for(&app, &meeting_id, &query, false)?;
    let locals = local_search(&app, &record, &query, false, 5).await.sources;
    let previous = previous_context_for(&app, &meeting_id, &query, false)?;
    let mut sources = blend_context(sources, locals, previous, false);
    sources.extend(capture_context(&app, &meeting_id, &query, false)?);
    Ok(sources)
}

#[tauri::command]
pub fn wb_add_document(
    app: AppHandle,
    meeting_id: Option<String>,
    profile: Option<Profile>,
    name: String,
    pages: Vec<Page>,
    current_meeting_id: Option<String>,
) -> Result<Document> {
    add_document(&mut connect(&app)?, meeting_id, profile, name, pages, current_meeting_id.as_deref())
}

pub(super) fn other_meetings(app: &AppHandle, profile: Profile, current: Option<&str>) -> Result<Vec<String>> {
    let connection = connect(app)?;
    let mut statement = connection
        .prepare("SELECT id FROM meetings WHERE profile=?1 AND id IS NOT ?2")
        .map_err(db_error)?;
    let rows = statement.query_map(params![profile.as_str(), current], |row| row.get(0)).map_err(db_error)?;
    rows.collect::<rusqlite::Result<_>>().map_err(db_error)
}

#[tauri::command]
pub fn wb_remove_document(app: AppHandle, meeting_id: String, document_id: String) -> Result<()> {
    remove_document(&connect(&app)?, &meeting_id, &document_id)
}

#[tauri::command]
pub fn wb_document_page(
    app: AppHandle,
    meeting_id: String,
    document_id: String,
    page: i64,
) -> Result<Page> {
    let connection = connect(&app)?;
    connection
        .query_row(
            "SELECT p.page,p.text,p.ocr FROM pages p JOIN accessible_documents d ON d.id=p.document_id
         WHERE p.document_id=?1 AND p.page=?2 AND d.target_id=?3",
            params![document_id, page, meeting_id],
            |row| {
                Ok(Page {
                    page: row.get(0)?,
                    text: row.get(1)?,
                    ocr: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| tr("No se encuentra una página autorizada", "No authorized page found").into())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSnapshot {
    meeting_id: String,
    revision: String,
    pending_reviews: usize,
    cutoff_ms: i64,
    documents: Exports,
}

pub(super) fn snapshot_documents(
    app: &AppHandle,
    meeting_id: &str,
    snapshot: ExportSnapshot,
) -> Result<Exports> {
    validate_snapshot(&connect(app)?, meeting_id, snapshot)
}

fn validate_snapshot(
    connection: &Connection,
    meeting_id: &str,
    snapshot: ExportSnapshot,
) -> Result<Exports> {
    if snapshot.meeting_id != meeting_id
        || snapshot.revision != review_state::revision(connection, meeting_id)?
    {
        return Err(tr(
            "Vuelve a preparar los entregables de esta reunión",
            "Prepare this meeting's deliverables again",
        )
        .into());
    }
    Ok(snapshot.documents)
}

#[tauri::command]
pub fn wb_preview_exports(app: AppHandle, meeting_id: String) -> Result<ExportSnapshot> {
    let record = load_meeting(&mut connect(&app)?, &meeting_id)?;
    Ok(preview_snapshot(&record))
}

fn preview_snapshot(record: &MeetingRecord) -> ExportSnapshot {
    let cutoff_ms = record
        .segments
        .iter()
        .map(|segment| segment.capture.end_ms)
        .max()
        .unwrap_or(0);
    ExportSnapshot {
        meeting_id: record.meeting.id.clone(),
        revision: record.revision.clone(),
        pending_reviews: record
            .segments
            .iter()
            .filter(|row| row.pending_review())
            .count(),
        cutoff_ms,
        documents: render(record),
    }
}

#[tauri::command]
pub async fn wb_export(app: AppHandle, meeting_id: String, directory: PathBuf, snapshot: ExportSnapshot) -> Result<Vec<String>> {
    let meeting = meeting_for(&app, &meeting_id)?;
    let documents = snapshot_documents(&app, &meeting.id, snapshot)?;
    tokio::task::spawn_blocking(move || save_snapshot(&directory, &meeting.id, &documents))
        .await.map_err(|_| tr("No se pudo guardar la exportación", "Could not save the export").to_owned())?
}

#[tauri::command]
pub async fn wb_reveal_export(path: PathBuf) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let is_export = path.file_name().is_some_and(|name| name == "transcripcion.md")
            && path.parent().and_then(Path::file_name).and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("WhisperBuddy-"));
        if is_export && path.is_file()
            && tokio::process::Command::new("/usr/bin/open").args(["-R", "--"]).arg(&path).status()
                .await.is_ok_and(|status| status.success())
        {
            return Ok(());
        }
    }
    Err(tr("No se pudo mostrar la exportación. Comprueba que siga en la carpeta elegida.", "Could not show the export. Check that it is still in the selected folder.").into())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryDraft {
    revision: String,
    needs_review: bool,
    markdown: Option<String>,
    previous: Option<String>,
}

fn load_summary_draft(connection: &Connection, meeting_id: &str) -> Result<SummaryDraft> {
    connection
        .query_row(
            "SELECT d.markdown, d.previous_markdown, 'r' || m.review_revision,
                (d.markdown IS NOT NULL AND d.markdown <> '' AND d.review_revision IS NOT ('r' || m.review_revision))
             FROM meetings m LEFT JOIN meeting_summary_drafts d ON d.meeting_id=m.id
             WHERE m.id=?1 AND m.ended_at IS NOT NULL",
            [meeting_id],
            |row| Ok(SummaryDraft {
                markdown: row.get(0)?, previous: row.get(1)?,
                revision: row.get(2)?, needs_review: row.get(3)?,
            }),
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| tr("Termina la reunión para revisar su resumen", "End the meeting to review its summary").into())
}

#[cfg(test)]
fn save_summary_draft(
    connection: &Connection,
    meeting_id: &str,
    markdown: &str,
    preserve_previous: bool,
) -> Result<()> {
    write_summary_draft(connection, meeting_id, markdown, preserve_previous, None)
}

fn write_summary_draft(
    connection: &Connection,
    meeting_id: &str,
    markdown: &str,
    preserve_previous: bool,
    review_revision: Option<&str>,
) -> Result<()> {
    if markdown.len() > 512 * 1024 {
        return Err(tr(
            "El borrador supera el tamaño máximo de 512 KB",
            "The draft exceeds the 512 KB limit",
        )
        .into());
    }
    let saved = connection
        .execute(
            "INSERT INTO meeting_summary_drafts(meeting_id, markdown, review_revision)
             SELECT id, ?2, ?4 FROM meetings WHERE id=?1 AND ended_at IS NOT NULL
               AND (?4 IS NULL OR ?4 = 'r' || review_revision)
             ON CONFLICT(meeting_id) DO UPDATE SET
                previous_markdown=CASE WHEN ?3 AND markdown<>excluded.markdown THEN markdown ELSE previous_markdown END,
                review_revision=CASE WHEN ?4 IS NOT NULL OR markdown<>excluded.markdown THEN ?4 ELSE review_revision END,
                markdown=excluded.markdown",
            params![meeting_id, markdown, preserve_previous, review_revision],
        )
        .map_err(db_error)?;
    if saved == 0 && review_revision.is_some() {
        return Err(tr(
            "La revisión ha cambiado. Comprueba las decisiones antes de validar el resumen.",
            "The review has changed. Check the decisions before confirming the summary.",
        )
        .into());
    }
    if saved == 0 {
        return Err(tr(
            "Termina la reunión para guardar su resumen",
            "End the meeting to save its summary",
        )
        .into());
    }
    Ok(())
}

#[tauri::command]
pub fn wb_summary_draft(app: AppHandle, meeting_id: String) -> Result<SummaryDraft> {
    load_summary_draft(&connect(&app)?, &meeting_id)
}

#[tauri::command]
pub fn wb_save_summary_draft(
    app: AppHandle,
    meeting_id: String,
    markdown: String,
    preserve_previous: Option<bool>,
    review_revision: Option<String>,
) -> Result<()> {
    write_summary_draft(
        &connect(&app)?,
        &meeting_id,
        &markdown,
        preserve_previous.unwrap_or_default(),
        review_revision.as_deref(),
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod eval;

#[cfg(all(test, target_os = "macos"))]
mod pilot;

#[cfg(test)]
mod real_meetings;
