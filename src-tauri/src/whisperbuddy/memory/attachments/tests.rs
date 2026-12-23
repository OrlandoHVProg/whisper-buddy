use super::*;
use crate::whisperbuddy::{
    memory::{self, Page, TranscriptionLanguage},
    providers,
};

fn database() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    memory::init(&mut db).unwrap();
    db
}

fn session(db: &Connection, profile: Profile) -> Meeting {
    memory::create_meeting(
        db,
        "Aster".into(),
        profile,
        None,
        None,
        TranscriptionLanguage::Auto,
    )
    .unwrap()
}

fn pdf(db: &mut Connection, meeting: Option<&Meeting>, name: &str) -> Document {
    memory::add_document(
        db,
        meeting.map(|m| m.id.clone()),
        meeting.is_none().then_some(Profile::Meeting),
        format!("{name}.pdf"),
        vec![Page {
            page: 1,
            text: format!("El proyecto Jacaranda usa {name}."),
            ocr: false,
        }],
        None,
    )
    .unwrap()
}

fn cloud_sources(db: &mut Connection, meeting: &Meeting) -> Vec<Source> {
    let (hits, _) = memory::retrieve_with_focus(
        db,
        &meeting.id,
        "¿Qué usa Jacaranda?",
        true,
        None,
        false,
        true,
    )
    .unwrap();
    memory::blend_context(hits, vec![], vec![], false)
}

fn assert_payloads(db: &mut Connection, meeting: &Meeting, shared: bool, single: bool) {
    let sources = cloud_sources(db, meeting);
    for payload in providers::attachment_payloads(meeting, "¿Qué usa Jacaranda?", &sources) {
        assert_eq!(payload.contains("ProfileMarker738"), shared);
        assert_eq!(payload.contains("SessionMarker172"), single);
    }
}

#[test]
fn cloud_opt_in_is_per_pdf_per_session_and_rechecked_for_followups() {
    let mut db = database();
    let shared = pdf(&mut db, None, "ProfileMarker738");
    let a = session(&db, Profile::Meeting);
    let b = session(&db, Profile::Meeting);
    let c = session(&db, Profile::Interview);
    let single = pdf(&mut db, Some(&a), "SessionMarker172");
    assert_payloads(&mut db, &a, false, false);
    assert_eq!(
        memory::retrieve(&mut db, &a.id, "Jacaranda", true)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        memory::retrieve(&mut db, &b.id, "Jacaranda", true)
            .unwrap()
            .len(),
        1
    );
    set_consent(&db, &a.id, &shared.id, true).unwrap();
    assert_payloads(&mut db, &a, true, false);
    set_consent(&db, &a.id, &single.id, true).unwrap();
    assert_payloads(&mut db, &a, true, true);
    assert_payloads(&mut db, &b, false, false);
    assert_payloads(&mut db, &c, false, false);
    assert!(set_consent(&db, &b.id, &single.id, true).is_err());
    assert!(set_consent(&db, &c.id, &shared.id, true).is_err());
    let inventory = memory::list_documents(&db, None, Profile::Meeting).unwrap();
    assert_eq!(inventory.len(), 1);
    assert_eq!(inventory[0].id, shared.id);
    assert!(!inventory[0].allow_gemini);
    let mut previous = Attachments::default();
    previous.include(&cloud_sources(&mut db, &a));
    assert!(previous.check(&db, &a.id, true).unwrap());
    assert!(!previous.check(&db, &b.id, true).unwrap());
    set_consent(&db, &a.id, &shared.id, false).unwrap();
    assert!(!previous.check(&db, &a.id, true).unwrap());
    assert!(previous.check(&db, &a.id, false).unwrap());
    assert_payloads(&mut db, &a, false, true);
    memory::remove_document(&db, &a.id, &single.id).unwrap();
    assert!(!previous.check(&db, &a.id, false).unwrap());
    db.execute("DELETE FROM meetings WHERE id=?1", [&a.id])
        .unwrap();
    let leftovers: i64 = db
        .query_row(
            "SELECT count(*) FROM meeting_document_permissions",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(leftovers, 0);
}

#[test]
fn a_new_profile_pdf_joins_the_session_that_adds_it_and_not_the_others() {
    let mut db = database();
    let current = session(&db, Profile::Meeting);
    let earlier = session(&db, Profile::Meeting);
    let other = session(&db, Profile::Interview);
    let page = || vec![Page { page: 1, text: "Jacaranda".into(), ocr: false }];
    let added = memory::add_document(
        &mut db, None, Some(Profile::Meeting), "Perfil.pdf".into(), page(), Some(&current.id),
    ).unwrap();
    let later = session(&db, Profile::Meeting);
    let visible = |m: &Meeting| memory::documents(&db, m).unwrap().iter().any(|d| d.id == added.id);
    assert!(visible(&current) && visible(&later));
    assert!(!visible(&earlier) && !visible(&other));
    assert!(set_consent(&db, &earlier.id, &added.id, true).is_err());
    // The profile still lists it, so a new session can choose it.
    assert_eq!(memory::list_documents(&db, None, Profile::Meeting).unwrap().len(), 1);
}

#[test]
fn copied_pdf_has_a_fresh_identity_and_profile_exclusion_applies_locally() {
    let mut db = database();
    let shared = pdf(&mut db, None, "ProfileMarker738");
    let a = session(&db, Profile::Meeting);
    let mut b = session(&db, Profile::Meeting);
    let single = pdf(&mut db, Some(&a), "SessionMarker172");
    set_consent(&db, &a.id, &single.id, true).unwrap();
    let copies = memory::lifecycle::reuse_preparation(
        &db,
        &mut b,
        Some(&a.id),
        std::slice::from_ref(&single.id),
        true,
        true,
    )
    .unwrap();
    assert_payloads(&mut db, &b, false, false);
    apply_setup(
        &db,
        &b,
        &copies,
        std::slice::from_ref(&single.id),
        std::slice::from_ref(&shared.id),
    )
    .unwrap();
    assert_payloads(&mut db, &b, false, true);
    let documents = memory::documents(&db, &b).unwrap();
    assert_eq!(documents.len(), 1);
    assert_ne!(documents[0].id, single.id);
    assert!(documents[0].allow_gemini);
    let hits = memory::retrieve(&mut db, &b.id, "Jacaranda", false).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].document_id.as_ref(), Some(&documents[0].id));
    assert!(set_consent(&db, &b.id, &shared.id, true).is_err());
    assert!(memory::remove_document(&db, &b.id, &shared.id).is_err());
    assert_eq!(memory::documents(&db, &a).unwrap().len(), 2);
}

#[test]
fn filtering_precedes_page_limit_and_applies_to_anchored_questions() {
    let mut db = database();
    let a = session(&db, Profile::Meeting);
    for n in 0..5 {
        pdf(&mut db, None, &format!("Private{n}"));
    }
    let approved = pdf(&mut db, Some(&a), "SessionMarker172");
    set_consent(&db, &a.id, &approved.id, true).unwrap();
    memory::save_segments(
        &mut db,
        &a.id,
        vec![memory::SegmentInput {
            id: "question".into(),
            start_ms: 2000,
            end_ms: 3100,
            channel: memory::Channel::System,
            speaker: None,
            language: Some("es".into()),
            text: "¿Qué usa Jacaranda?".into(),
        }],
    )
    .unwrap();
    let (sources, _) =
        memory::retrieve_with_focus(&mut db, &a.id, "", true, Some("question"), false, true)
            .unwrap();
    let pdf_ids = sources
        .iter()
        .filter_map(|s| s.document_id.as_ref())
        .collect::<Vec<_>>();
    assert_eq!(pdf_ids, vec![&approved.id]);
}

#[test]
fn a_permission_for_excerpts_does_not_cover_a_long_document_in_full() {
    let mut db = database();
    let (interview, call) = (session(&db, Profile::Interview), session(&db, Profile::Meeting));
    let mut add = |meeting: &Meeting, chars: usize| {
        let pages = vec![Page { page: 1, text: "a".repeat(chars), ocr: false }, Page { page: 2, text: "b".into(), ocr: false }];
        let id = memory::add_document(&mut db, Some(meeting.id.clone()), None, format!("{chars}.pdf"), pages, None).unwrap().id;
        set_consent(&db, &meeting.id, &id, true).unwrap();
        id
    };
    let ids = [add(&interview, 59_999), add(&interview, 60_000), add(&call, 60_000)];
    db.execute_batch("ALTER TABLE meetings DROP COLUMN read_ahead; ALTER TABLE meetings DROP COLUMN notes_model; PRAGMA user_version=13;").unwrap();
    memory::init(&mut db).unwrap();
    let allowed = |id: &String| db.query_row("SELECT allow_gemini FROM accessible_documents WHERE id=?1", [id], |row| row.get::<_, bool>(0)).unwrap();
    assert_eq!(ids.each_ref().map(allowed), [true, false, true]);
    // The new permission stays.
    set_consent(&db, &interview.id, &ids[1], true).unwrap();
    memory::init(&mut db).unwrap();
    assert!(db.query_row("SELECT allow_gemini FROM accessible_documents WHERE id=?1", [&ids[1]], |row| row.get::<_, bool>(0)).unwrap());
}

#[test]
fn existing_profile_documents_upgrade_as_local_and_authorizations_survive_reopening() {
    let path = std::env::temp_dir().join(format!("wb-pdf-grants-{}.sqlite3", uuid::Uuid::new_v4()));
    let mut db = memory::open(&path).unwrap();
    let a = session(&db, Profile::Meeting);
    let b = session(&db, Profile::Meeting);
    let shared = pdf(&mut db, None, "ProfileMarker738");
    let single = pdf(&mut db, Some(&a), "SessionMarker172");
    // Restore the document and screenshot layouts from the previous release.
    db.execute_batch(
        "DROP VIEW accessible_documents;
        DROP TABLE meeting_document_permissions;
        DROP TABLE meeting_screenshots;
        ALTER TABLE meetings DROP COLUMN read_ahead;
        ALTER TABLE meetings DROP COLUMN notes_model;
        PRAGMA user_version=12;",
    )
    .unwrap();
    memory::screenshots::migrate(&db).unwrap();
    db.execute(
        "INSERT INTO meeting_screenshots(meeting_id,id,start_ms,png,text,allow_gemini)
        VALUES (?1,'saved',4500,x'0123','Jacaranda screenshot',1)",
        [&a.id],
    )
    .unwrap();
    drop(db);

    let mut db = memory::open(&path).unwrap();
    assert!(memory::screenshots::allowed(&db, &a.id, "saved", true).unwrap());
    assert_eq!(memory::documents(&db, &a).unwrap().len(), 2);
    assert_eq!(memory::documents(&db, &b).unwrap().len(), 1);
    assert_payloads(&mut db, &a, false, false);
    assert_payloads(&mut db, &b, false, false);
    set_consent(&db, &a.id, &shared.id, true).unwrap();
    set_consent(&db, &a.id, &single.id, true).unwrap();
    drop(db);

    let mut db = memory::open(&path).unwrap();
    assert_payloads(&mut db, &a, true, true);
    assert_payloads(&mut db, &b, false, false);
    let count: i64 = db
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[cfg(target_os = "macos")]
mod pdf_benchmark;

mod interview;
