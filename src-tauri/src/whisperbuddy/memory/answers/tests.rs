use super::*;
use crate::whisperbuddy::{
    local_context::{Kind, NewSource, Scope},
    memory::{self, Channel, Page, Profile, SegmentInput, TranscriptionLanguage},
};
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("wb-answer-history-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn meeting(connection: &Connection, title: &str) -> Meeting {
    memory::create_meeting(
        connection,
        title.to_owned(),
        Profile::Meeting,
        None,
        None,
        TranscriptionLanguage::Spanish,
    )
    .unwrap()
}

fn save_turn(connection: &mut Connection, meeting: &Meeting, id: &str) -> Source {
    memory::save_segments(
        connection,
        &meeting.id,
        vec![SegmentInput {
            id: id.into(),
            start_ms: 3_000,
            end_ms: 4_000,
            channel: Channel::System,
            speaker: Some("Lucía".into()),
            language: Some("es".into()),
            text: "Marcador de prueba para una intervención.".into(),
        }],
    )
    .unwrap();
    memory::load_meeting(connection, &meeting.id)
        .unwrap()
        .segments
        .into_iter()
        .find(|turn| turn.capture.id == id)
        .unwrap()
        .source()
}

fn entry(id: &str, time: &str, focus: Option<&str>, sources: Vec<Source>) -> SavedAnswer {
    SavedAnswer {
        id: id.to_owned(),
        question: "¿Qué alternativa debemos tomar?".into(),
        created_at: time.into(),
        automatic: false,
        source_changed: false,
        review_pinned: false,
        focus_segment_id: focus.map(str::to_owned),
        answer: serde_json::from_value(json!({
            "text": "Propuesta ficticia para validar el historial.",
            "sources": sources,
            "proposal": true,
            "provider": "ollama",
            "model": "modelo-ficticio",
            "elapsedMs": 12,
            "firstTokenMs": 5,
            "retrievalMs": 1,
            "inputBytes": 50,
            "outputBytes": 52,
            "truncated": false,
            "uncited": false,
            "localSearchTimedOut": false,
        }))
        .unwrap(),
    }
}

#[test]
fn unanswered_automatic_question_survives_reopening_with_its_anchor() {
    let fixture = Scratch::new();
    let path = fixture.0.join("history.sqlite3");
    let mut connection = memory::open(&path).unwrap();
    let session = meeting(&connection, "Ensayo ficticio");
    save_turn(&mut connection, &session, "turn-1");
    let mut answer = entry("request-auto", "2026-11-25T10:00:00.000Z", Some("turn-1"), Vec::new());
    answer.question = "¿Qué aprobación falta?".into();
    answer.automatic = true;
    let mut payload = serde_json::to_value(&answer.answer).unwrap();
    payload["automaticOutcome"] = json!("unanswered");
    payload["text"] = json!("");
    payload["proposal"] = json!(false);
    answer.answer = serde_json::from_value(payload).unwrap();
    save(&connection, &session.id, &answer).unwrap();
    drop(connection);

    let mut reopened = memory::open(&path).unwrap();
    let history = load_authorized(&mut reopened, None, &session.id).unwrap();
    assert_eq!(history.len(), 1);
    assert!(history[0].automatic);
    assert_eq!(history[0].question, "¿Qué aprobación falta?");
    assert_eq!(history[0].focus_segment_id.as_deref(), Some("turn-1"));
    let restored = serde_json::to_value(&history[0].answer).unwrap();
    assert_eq!(restored["automaticOutcome"], "unanswered");
    assert_eq!(restored["text"], "");
    assert_eq!(restored["sources"], json!([]));

    let question = "¿Qué aprobación falta?";
    assert!(has_unanswered_retry_origin(&reopened, &session.id, "request-auto", question, Some("turn-1")).unwrap());
    assert!(!has_unanswered_retry_origin(&reopened, &session.id, "request-auto", question, Some("other-turn")).unwrap());
    assert!(!has_unanswered_retry_origin(&reopened, &session.id, "request-auto", "Otra pregunta", Some("turn-1")).unwrap());
    let mut retry = entry("request-manual", "2026-11-25T10:00:02.000Z", Some("turn-1"), Vec::new());
    retry.question = question.into();
    let mut payload = serde_json::to_value(&retry.answer).unwrap();
    payload["retryOf"] = json!("request-auto");
    payload["contextByKind"] = json!({"transcript":2,"git":1,"obsidian":1,"pdf":0});
    retry.answer = serde_json::from_value(payload).unwrap();
    save(&reopened, &session.id, &retry).unwrap();
    drop(reopened);

    let mut reopened = memory::open(&path).unwrap();
    let history = load_authorized(&mut reopened, None, &session.id).unwrap();
    assert_eq!(history.len(), 2);
    let retry = serde_json::to_value(&history[0].answer).unwrap();
    assert_eq!(retry["retryOf"], "request-auto");
    assert_eq!(retry["contextByKind"]["obsidian"], 1);
}

#[test]
fn all_grouped_citations_survive_reopening() {
    let fixture = Scratch::new();
    let path = fixture.0.join("history.sqlite3");
    let mut connection = memory::open(&path).unwrap();
    let session = meeting(&connection, "Acuerdos ficticios");
    let context = (1..=7).map(|number| {
        save_turn(&mut connection, &session, &format!("turn-{number}"))
    }).collect::<Vec<_>>();
    let indexes = crate::whisperbuddy::providers::citation_indices("Acuerdo [1] con el resto [4, 5, 7].", context.len());
    let references = indexes.into_iter().map(|number| {
        let mut source = context[number - 1].clone();
        source.citation_number = Some(number);
        source
    }).collect();
    let answer = entry("request-grouped", "2026-11-19T14:05:00.000Z", None, references);
    save(&connection, &session.id, &answer).unwrap();
    drop(connection);

    let mut reopened = memory::open(&path).unwrap();
    let history = load_authorized(&mut reopened, None, &session.id).unwrap();
    assert_eq!(history.len(), 1);
    assert!(!history[0].source_changed);
    let restored = history[0].answer.sources.iter().map(|source| source.id.as_str()).collect::<Vec<_>>();
    assert_eq!(restored, ["turn-1", "turn-4", "turn-5", "turn-7"]);
    reopened.execute("DELETE FROM segments WHERE meeting_id=?1 AND id=?2", params![session.id,"turn-4"]).unwrap();
    let history = load_authorized(&mut reopened, None, &session.id).unwrap();
    let remaining_numbers = history[0].answer.sources.iter().map(|source| source.citation_number).collect::<Vec<_>>();
    assert_eq!(remaining_numbers, [Some(1), Some(5), Some(7)]);
}

#[test]
fn answer_history_migrates_and_survives_reopening_and_deletion() {
    let fixture = Scratch::new();
    let path = fixture.0.join("history.sqlite3");
    let mut connection = memory::open(&path).unwrap();
    let source_meeting = meeting(&connection, "Preparación original");
    let mut turn = save_turn(&mut connection, &source_meeting, "turn-1");
    turn.meeting_id = Some(source_meeting.id.clone());
    memory::tests::remove_migrations_after_series(&connection);
    connection
        .execute_batch("DROP TABLE meeting_answers; ALTER TABLE meetings DROP COLUMN series_id; PRAGMA user_version=6;")
        .unwrap();
    drop(connection);

    let mut connection = memory::open(&path).unwrap();
    assert!(load_authorized(&mut connection, None, &source_meeting.id)
        .unwrap()
        .is_empty());
    assert_eq!(
        memory::load_meeting(&mut connection, &source_meeting.id)
            .unwrap()
            .segments
            .len(),
        1
    );
    let mut follow_up = meeting(&connection, "Seguimiento");
    lifecycle::reuse_preparation(
        &connection,
        &mut follow_up,
        Some(&source_meeting.id),
        &[],
        true,
        false,
    )
    .unwrap();

    let first = entry(
        "request-1",
        "2026-11-19T14:05:00.000Z",
        Some("turn-1"),
        vec![turn],
    );
    let second = entry("request-2", "2026-11-19T14:05:00.001Z", None, vec![]);
    save(&connection, &source_meeting.id, &first).unwrap();
    save(&connection, &source_meeting.id, &first).unwrap();
    save(&connection, &source_meeting.id, &second).unwrap();
    drop(connection);

    let mut connection = memory::open(&path).unwrap();
    let history = load_authorized(&mut connection, None, &source_meeting.id).unwrap();
    assert_eq!(
        history
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        ["request-2", "request-1"]
    );
    assert_eq!(history[1].focus_segment_id.as_deref(), Some("turn-1"));
    assert_eq!(history[1].answer.sources[0].id, "turn-1");
    assert_eq!(
        serde_json::to_value(&history[1].answer).unwrap()["model"],
        "modelo-ficticio"
    );
    assert!(load_authorized(&mut connection, None, &follow_up.id)
        .unwrap()
        .is_empty());
    lifecycle::record_deletion(&mut connection, &source_meeting.id).unwrap();
    let remaining: i64 = connection
        .query_row("SELECT count(*) FROM meeting_answers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(remaining, 0);
    assert!(save(&connection, &source_meeting.id, &first).is_err());
}

#[test]
fn answer_history_refreshes_prior_turns_and_hides_withdrawn_citations() {
    let fixture = Scratch::new();
    let mut connection = memory::open(&fixture.0.join("history.sqlite3")).unwrap();
    let prior = meeting(&connection, "Preparación previa");
    save_turn(&mut connection, &prior, "turn-1");
    let segment = memory::load_meeting(&mut connection, &prior.id)
        .unwrap()
        .segments
        .remove(0);
    let mut current = meeting(&connection, "Seguimiento actual");
    lifecycle::reuse_preparation(&connection, &mut current, Some(&prior.id), &[], true, false)
        .unwrap();

    let index = Index::at(&fixture.0);
    let path = fixture.0.join("Riesgos.md");
    fs::write(
        &path,
        "MarcaPrivadaFicticia. El documento referencia una cola.",
    )
    .unwrap();
    let grant = index
        .add(NewSource {
            kind: Kind::Obsidian,
            path,
            scope: Scope::Meeting(current.id.clone()),
            allow_cloud: false,
            whole_files: false,
        })
        .unwrap();
    index.refresh(&grant.id).unwrap();
    let hit = index
        .search(local_scope(&current), "MarcaPrivadaFicticia", false, 1)
        .unwrap()
        .remove(0);
    let note = Source::from(hit);

    let pdf = memory::add_document(
        &mut connection,
        Some(current.id.clone()),
        None,
        "Milestone.pdf".into(),
        vec![Page {
            page: 1,
            text: "TextoPrivadoFicticioPDF apoya la respuesta.".into(),
            ocr: false,
        }],
        None,
    )
    .unwrap();
    let pdf_source = memory::retrieve(
        &mut connection,
        &current.id,
        "TextoPrivadoFicticioPDF",
        false,
    )
    .unwrap()
    .remove(0);
    let prior_source = lifecycle::prior_source(segment, &prior);
    let first = entry(
        "request-1",
        "2026-11-19T14:05:00.000Z",
        None,
        vec![prior_source.clone(), note.clone(), pdf_source],
    );
    save(&connection, &current.id, &first).unwrap();
    let payload: String = connection
        .query_row("SELECT payload FROM meeting_answers", [], |row| row.get(0))
        .unwrap();
    assert!(!payload.contains("MarcaPrivadaFicticia"));
    assert!(!payload.contains("TextoPrivadoFicticioPDF"));
    assert!(!payload.contains("Marcador de prueba"));

    let mut factual = entry(
        "request-2",
        "2026-11-19T14:04:59.999Z",
        None,
        vec![prior_source],
    );
    let mut answer = serde_json::to_value(&factual.answer).unwrap();
    answer["proposal"] = json!(false);
    factual.answer = serde_json::from_value(answer).unwrap();
    save(&connection, &current.id, &factual).unwrap();

    connection
        .execute(
            "UPDATE segments SET text=?3 WHERE meeting_id=?1 AND id=?2",
            params![
                prior.id,
                "turn-1",
                "Texto revisado después de la respuesta."
            ],
        )
        .unwrap();
    let history = load_authorized(&mut connection, Some(&index), &current.id).unwrap();
    assert!(history[0].source_changed && history[1].source_changed);
    let sources = &history[0].answer.sources;
    assert_eq!(sources.len(), 3);
    assert_eq!(sources[0].text, "Texto revisado después de la respuesta.");
    assert_eq!(sources[1].id, note.id);
    assert_eq!(sources[1].text, "");
    assert_eq!(
        index
            .resolve(local_scope(&current), &note.id)
            .unwrap()
            .hit
            .id,
        note.id
    );
    assert_eq!(sources[2].document_name.as_deref(), Some("Milestone.pdf"));

    index.revoke(&grant.id).unwrap();
    memory::remove_document(&connection, &current.id, &pdf.id).unwrap();
    lifecycle::record_deletion(&mut connection, &prior.id).unwrap();
    let history = load_authorized(&mut connection, Some(&index), &current.id).unwrap();
    assert_eq!(history.len(), 2);
    assert!(history.iter().all(|row| row.answer.sources.is_empty()));
    assert_eq!(
        serde_json::to_value(&history[0].answer).unwrap()["uncited"],
        false
    );
    assert_eq!(
        serde_json::to_value(&history[1].answer).unwrap()["uncited"],
        true
    );
}

#[test]
#[ignore = "requires a SQLite snapshot of a meeting, as an input to a separate writable fixture"]
fn answer_history_on_a_copy_of_an_existing_meeting() {
    let snapshot = std::env::var_os("WB_ANSWERS_MEETINGS_COPY").expect("WB_ANSWERS_MEETINGS_COPY");
    let meeting_id = std::env::var("WB_ANSWERS_MEETING_ID").expect("WB_ANSWERS_MEETING_ID");
    let fixture = Scratch::new();
    let writable = fixture.0.join("history.sqlite3");
    fs::copy(snapshot, &writable).unwrap();
    let mut connection = memory::open(&writable).unwrap();
    let record = memory::load_meeting(&mut connection, &meeting_id).unwrap();
    let before = load_authorized(&mut connection, None, &meeting_id)
        .unwrap()
        .len();
    let source = record
        .segments
        .into_iter()
        .next()
        .expect("saved meeting turn")
        .source();
    let source_id = source.id.clone();
    let reply_id = Uuid::new_v4().to_string();
    let mut simulated = entry(
        &reply_id,
        "2026-11-19T23:59:59.999Z",
        Some(&source_id),
        vec![source],
    );
    simulated.question = "[Simulada] Comprobación de cita y reapertura en una copia.".into();
    save(&connection, &meeting_id, &simulated).unwrap();
    drop(connection);

    let mut connection = memory::open(&writable).unwrap();
    let history = load_authorized(&mut connection, None, &meeting_id).unwrap();
    assert_eq!(history.len(), before + 1);
    let restored = history.iter().find(|entry| entry.id == reply_id).unwrap();
    assert_eq!(restored.answer.sources[0].id, source_id);
    assert!(!restored.answer.sources[0].text.is_empty());
    assert_eq!(restored.question, simulated.question);
}

#[test]
fn stale_answer_survives_reopen_with_warning_and_a_live_link() {
    use crate::whisperbuddy::memory::{review_segment, Status};
    let fixture = Scratch::new();
    let path = fixture.0.join("history.sqlite3");
    let mut db = memory::open(&path).unwrap();
    let session = meeting(&db, "Retención");
    memory::save_segments(
        &mut db,
        &session.id,
        vec![SegmentInput {
            id: "rule".into(),
            start_ms: 2000,
            end_ms: 4000,
            channel: Channel::Mic,
            text: "Acordamos conservar los datos 30 días.".into(),
            speaker: None,
            language: None,
        }],
    )
    .unwrap();
    let mut source = memory::load_meeting(&mut db, &session.id)
        .unwrap()
        .segments
        .remove(0)
        .source();
    source.citation_number = Some(1);
    let response = SavedAnswer {
        id:"audit".into(), question:"¿Cuánto tiempo?".into(), created_at:"2026-12-01T10:00:00Z".into(),
        automatic:false, focus_segment_id:None, source_changed:false, review_pinned:false,
        answer:serde_json::from_value(json!({
            "text":"30 días [1].","sources":[source],"proposal":false,"provider":"gemini_flash",
            "model":"offline-fixture","elapsedMs":1,"retrievalMs":1,"inputBytes":40,"outputBytes":12,
            "truncated":false,"uncited":false,"localSearchTimedOut":false
        })).unwrap(),
    };
    // A turn can be corrected while the model is still answering.
    review_segment(
        &mut db,
        &session.id,
        "rule",
        memory::Review {
            text: "Acordamos conservar los datos 15 días.".into(),
            status: Status::Agreed,
            speaker: None,
            topic: None,
            owner: None,
            due: None,
            summary: None,
            supersedes_id: None,
            include_in_tickets: false,
            confirm: false,
            undo_supersession: false,
        },
    )
    .unwrap();
    save(&db, &session.id, &response).unwrap();
    drop(db);
    let mut db = memory::open(&path).unwrap();
    let answers = load_authorized(&mut db, None, &session.id).unwrap();
    let answer = serde_json::to_value(&answers[0]).unwrap();
    assert_eq!(answer["sourceChanged"], true);
    assert_eq!(answer["answer"]["text"], "30 días [1].");
    assert_eq!(
        answer["answer"]["sources"][0]["text"],
        "Acordamos conservar los datos 15 días."
    );
}

#[test]
fn newly_verified_evidence_invalidates_an_answer_based_on_an_inference() {
    let mut db = Connection::open_in_memory().unwrap();
    memory::init(&mut db).unwrap();
    let session = meeting(&db, "Retención");
    let input = "We agreed to keep records for 30 days.";
    memory::save_segments(&mut db, &session.id, vec![SegmentInput {
        id: "s".into(), start_ms: 1000, end_ms: 3000, channel: Channel::System,
        text: input.into(), speaker: None, language: Some("en".into()),
    }]).unwrap();
    let source = memory::load_meeting(&mut db, &session.id).unwrap().segments.remove(0).source();
    let saved = entry("a", "2026-12-01T10:00:00Z", None, vec![source]);
    save(&db, &session.id, &saved).unwrap();
    assert!(!load_authorized(&mut db, None, &session.id).unwrap()[0].source_changed);
    memory::review_segment(&mut db, &session.id, "s", memory::Review {
        text: input.into(), speaker: None, status: memory::Status::Agreed,
        summary: None, owner: None, due: None, supersedes_id: None, topic: None,
        confirm: true, include_in_tickets: false, undo_supersession: false,
    }).unwrap();
    assert!(load_authorized(&mut db, None, &session.id).unwrap()[0].source_changed);
}

#[test]
fn pins_stay_with_the_local_answer_and_never_create_meeting_turns() {
    let fixture = Scratch::new();
    let path = fixture.0.join("pins.sqlite3");
    let mut db = memory::open(&path).unwrap();
    let session = meeting(&db, "Retención");
    let other = meeting(&db, "Otra reunión");
    let saved = entry("ask-1", "2026-12-01T10:00:00Z", None, vec![]);
    save(&db, &session.id, &saved).unwrap();
    assert!(!load_authorized(&mut db, None, &session.id).unwrap()[0].review_pinned);
    assert!(pin(&db, &other.id, &saved.id, true).is_err());
    pin(&db, &session.id, &saved.id, true).unwrap();
    drop(db);

    let mut db = memory::open(&path).unwrap();
    let history = load_authorized(&mut db, None, &session.id).unwrap();
    assert!(history[0].review_pinned);
    assert_eq!(json!(history[0].answer)["text"], json!(saved.answer)["text"]);
    assert!(memory::load_meeting(&mut db, &session.id).unwrap().segments.is_empty());
    pin(&db, &session.id, &saved.id, false).unwrap();
    assert!(!load_authorized(&mut db, None, &session.id).unwrap()[0].review_pinned);
}
