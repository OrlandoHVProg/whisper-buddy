use super::*;

fn one(connection: &mut Connection, text: &str) -> Meeting {
    let m = meeting(connection, Profile::Meeting);
    save_segments(
        connection,
        &m.id,
        vec![turn("rule", 2_000, Channel::Mic, "es", text)],
    )
    .unwrap();
    m
}

#[test]
fn negative_cues_are_not_agreements_and_inferences_are_never_ticketed() {
    let mut db = database();
    for text in [
        "No me parece bien guardar los datos 90 días.",
        "No nos parece bien ampliar a 90 días.",
        "Todavía no queda aprobado el presupuesto.",
        "No vamos con la opción B.",
        "This never works for us.",
        "We never decided to release this.",
        "We are not going with the plan.",
        "We have not agreed to release.",
    ] {
        let session = one(&mut db, text);
        let record = load_meeting(&mut db, &session.id).unwrap();
        assert!(
            !matches!(
                record.segments[0].status,
                Status::Agreed | Status::Requirement
            ),
            "{text}"
        );
        let docs = render(&record);
        assert!(!docs.tickets.contains("#segment-rule"), "{text}");
        assert!(!docs.brief.contains("- [ ]"), "{text}");
        assert!(review_segment(&mut db, &session.id, "rule", patch(text, Status::Agreed)).is_err());
    }

    for text in [
        "Acordamos no enviar la factura por correo.",
        "We agreed not to email the invoice.",
    ] {
        let session = one(&mut db, text);
        let record = load_meeting(&mut db, &session.id).unwrap();
        assert_eq!(record.segments[0].status, Status::Agreed);
        let pending = preview_snapshot(&record);
        assert_eq!(pending.pending_reviews, 1);
        assert!(!pending.documents.tickets.contains(text));
        assert!(!pending.documents.brief.contains("- [ ]"));
        assert!(pending.documents.minutes.contains("Por revisar"));
        let mut edit = patch(text, Status::Agreed);
        edit.include_in_tickets = false;
        review_segment(&mut db, &session.id, "rule", edit).unwrap();
        let approved = load_meeting(&mut db, &session.id).unwrap();
        assert!(approved.segments[0].reviewed && !approved.segments[0].selected());
        assert!(!render(&approved).tickets.contains(text));
        review_segment(&mut db, &session.id, "rule", patch(text, Status::Agreed)).unwrap();
        let selected = render(&load_meeting(&mut db, &session.id).unwrap());
        assert!(selected.tickets.contains(text));
        assert!(selected.brief.contains(text));
    }
}

#[test]
fn rejected_changes_cannot_be_approved_through_freeform_rewording() {
    let mut db = database();
    for text in [
        "No hemos aprobado ampliar el plazo a 90 días.",
        "No se aprobó cambiar el plazo a 90 días.",
        "No es un requisito guardar los datos 90 días.",
        "We didn't approve storing the records for 90 days.",
        "Keeping records for 90 days has not been approved.",
        "Let's keep that change pending. We haven't approved the proposal.",
    ] {
        let session = one(&mut db, text);
        let record = load_meeting(&mut db, &session.id).unwrap();
        assert_eq!(record.segments[0].status, Status::Proposed, "{text}");
        for selected in [true, false] {
            let mut edit = patch(text, Status::Requirement);
            edit.summary = Some("Store records for 90 days.".into());
            edit.include_in_tickets = selected;
            assert!(
                review_segment(&mut db, &session.id, "rule", edit).is_err(),
                "{text}"
            );
        }
        let unchanged = load_meeting(&mut db, &session.id).unwrap();
        assert_eq!(record.revision, unchanged.revision);
        assert!(!unchanged.segments[0].reviewed);
    }
}

#[test]
fn bilingual_retention_review_reopens_with_only_the_agreed_duration_in_scope() {
    let scratch = Scratch::new();
    let path = scratch.0.join("retention.sqlite3");
    let mut db = open(&path).unwrap();
    let session = meeting(&db, Profile::Meeting);
    let agreed = "We agree to retain customer data for 30 days.";
    let proposed = "Propongo ampliar la retención de datos a 90 días.";
    let refused = "Let's keep that change pending. We haven't approved it.";
    save_segments(
        &mut db,
        &session.id,
        vec![
            turn("policy", 180_000, Channel::Mic, "en", agreed),
            turn("change", 1_365_000, Channel::System, "es", proposed),
            turn("denial", 1_380_000, Channel::Mic, "en", refused),
        ],
    )
    .unwrap();
    for (id, text) in [("change", proposed), ("denial", refused)] {
        let mut edit = patch(text, Status::Proposed);
        edit.topic = Some("Retention".into());
        review_segment(&mut db, &session.id, id, edit).unwrap();
    }
    let mut approval = patch(agreed, Status::Agreed);
    approval.topic = Some("Retention".into());
    approval.summary = Some("Conservar datos de clientes durante 30 días.".into());
    review_segment(&mut db, &session.id, "policy", approval).unwrap();
    drop(db);
    let mut db = open(&path).unwrap();
    let record = load_meeting(&mut db, &session.id).unwrap();
    let snapshot = preview_snapshot(&record);
    let docs = &snapshot.documents;
    let inside = docs
        .brief
        .split_once("## Preguntas y propuestas pendientes")
        .unwrap();
    assert!(inside.0.contains("30 días") && !inside.0.contains("90 días"));
    assert!(inside.1.contains(proposed) && inside.1.contains(refused));
    assert!(docs.minutes.contains("22:45") && docs.minutes.contains("23:00"));
    assert_eq!(docs.tickets.matches("**AC").count(), 1);
    assert!(docs.tickets.contains("30 días") && docs.tickets.contains("#segment-policy"));
    assert!(!docs.tickets.contains("90"));
    let files = save_snapshot(&scratch.0, &session.id, docs).unwrap();
    assert_eq!(fs::read_to_string(&files[2]).unwrap(), docs.tickets);
    let mut correction = patch(
        "We agree to retain customer data for 15 days.",
        Status::Agreed,
    );
    correction.summary.clone_from(&record.segments[0].summary);
    correction.confirm = false;
    review_segment(&mut db, &session.id, "policy", correction).unwrap();
    assert!(validate_snapshot(&db, &session.id, snapshot).is_err());
    let corrected = load_meeting(&mut db, &session.id).unwrap();
    assert_eq!(corrected.segments[0].summary, record.segments[0].summary);
    let revised = render(&corrected);
    assert!(revised.minutes.contains("15 days") && !revised.minutes.contains("30 días"));
    assert!(!revised.tickets.contains("**AC") && !revised.brief.contains("- [ ]"));
    assert!(fs::read_to_string(&files[2]).unwrap().contains("30 días"));
    let mut stale = patch(&corrected.segments[0].capture.text, Status::Agreed);
    stale.summary.clone_from(&record.segments[0].summary);
    assert!(review_segment(&mut db, &session.id, "policy", stale).is_err());
    assert!(conflicting_figures("99.95%", "99.99%"));
    assert!(!conflicting_figures("99,95%", "99.95%"));
    assert!(!conflicting_figures("thirty days", "30 días"));
}

#[test]
fn spoken_durations_survive_translation_without_approving_a_different_period() {
    let mut db = database();
    for (text, same, other) in [
        (
            "We agreed to keep records for thirty days.",
            "Retener 30 días.",
            "Retener 90 días.",
        ),
        (
            "Acordamos conservar los datos 90 días.",
            "Keep for ninety days.",
            "Keep for thirty days.",
        ),
        (
            "Acordamos conservar los datos noventa días.",
            "Keep for 90 days.",
            "Keep for 30 days.",
        ),
        (
            "We agreed to a thirty-one-day limit.",
            "Treinta y un días.",
            "Treinta y dos días.",
        ),
        (
            "Acordamos 24 horas y veintidós días.",
            "24 hours and 22 days.",
            "24 days.",
        ),
        (
            "We agreed to one hundred weeks.",
            "Cien semanas.",
            "Noventa semanas.",
        ),
    ] {
        let session = one(&mut db, text);
        let mut edit = patch(text, Status::Agreed);
        edit.summary = Some(other.into());
        assert!(
            review_segment(&mut db, &session.id, "rule", edit).is_err(),
            "{other}"
        );
        let mut edit = patch(text, Status::Agreed);
        edit.summary = Some(same.into());
        review_segment(&mut db, &session.id, "rule", edit).unwrap();
        let docs = render(&load_meeting(&mut db, &session.id).unwrap());
        assert!(docs.tickets.contains(same) && !docs.tickets.contains(other));
    }
}

#[test]
fn correction_is_not_confirmation_and_late_captions_cannot_undo_it() {
    let fixture = Scratch::new();
    let path = fixture.0.join("history.sqlite3");
    let mut db = open(&path).unwrap();
    let text = "Acordamos conservar los datos 30 días.";
    let session = one(&mut db, text);
    let mut rename = patch(text, Status::Agreed);
    rename.confirm = false;
    review_segment(&mut db, &session.id, "rule", rename).unwrap();
    save_segments(
        &mut db,
        &session.id,
        vec![turn("rule", 2_000, Channel::Mic, "es", text)],
    )
    .unwrap();
    drop(db);
    let mut db = open(&path).unwrap();
    let record = load_meeting(&mut db, &session.id).unwrap();
    let row = &record.segments[0];
    assert!(!row.reviewed && !row.include_in_tickets);
    assert_eq!(row.capture.speaker.as_deref(), Some("Lucía"));
    assert_eq!(row.original_speaker.as_deref(), Some("Alex"));
    assert!(!render(&record).tickets.contains("30 días"));

    review_segment(&mut db, &session.id, "rule", patch(text, Status::Agreed)).unwrap();
    let mut speaker = patch(text, Status::Agreed);
    speaker.confirm = false;
    speaker.speaker = Some("Luz".into());
    review_segment(&mut db, &session.id, "rule", speaker).unwrap();
    assert!(load_meeting(&mut db, &session.id).unwrap().segments[0].selected());
    let mut correction = patch("Acordamos conservar los datos 15 días.", Status::Agreed);
    correction.confirm = false;
    review_segment(&mut db, &session.id, "rule", correction).unwrap();
    let corrected = load_meeting(&mut db, &session.id).unwrap();
    assert_eq!(corrected.segments[0].original_text, text);
    assert!(!corrected.segments[0].reviewed);
    assert!(!render(&corrected).tickets.contains("15 días"));
    assert!(!render(&corrected).brief.contains("30 días"));
}

#[test]
fn mixed_turn_needs_a_disambiguated_decision_and_preserves_its_evidence() {
    let mut db = database();
    for text in [
        "Acordamos mantener 30 días. No hemos acordado pasar a 90.",
        "We agreed to keep 30 days. We haven't approved 90 days.",
        "Acordamos mantener 30 días, pero no hemos aprobado pasar a 90.",
        "We agreed to keep 30 days but haven't approved 90 days.",
    ] {
        let session = one(&mut db, text);
        let record = load_meeting(&mut db, &session.id).unwrap();
        let claims = &record.segments[0].claims;
        assert_eq!(claims.len(), 2);
        assert_eq!(claims[0].status, Status::Agreed);
        assert_eq!(claims[1].status, Status::Proposed);
        assert!(review_segment(&mut db, &session.id, "rule", patch(text, Status::Agreed)).is_err());
        let mut wrong = patch(text, Status::Agreed);
        wrong.summary = Some("Keep 90 days.".into());
        assert!(review_segment(&mut db, &session.id, "rule", wrong).is_err());
        let mut edit = patch(text, Status::Agreed);
        edit.summary = Some(claims[0].text.clone());
        review_segment(&mut db, &session.id, "rule", edit).unwrap();
        let docs = render(&load_meeting(&mut db, &session.id).unwrap());
        assert!(docs.transcript.contains(text));
        assert!(docs.tickets.contains("30"));
        assert!(!docs.tickets.contains("90"));
        assert!(docs.minutes.contains(&claims[1].text));
        assert!(docs.brief.contains(&claims[1].text));
        assert!(!docs
            .brief
            .lines()
            .any(|line| line.starts_with("- [ ]") && line.contains("90")));
    }
}

#[test]
fn questions_stay_open_and_only_possible_answers_get_a_link() {
    let mut db = database();
    for (reply, possible) in [
        ("No sé.", false),
        ("Se corta.", false),
        ("I don't know.", false),
        ("¿Qué plazo?", false),
        ("El lunes.", true),
        ("Next Friday.", true),
    ] {
        let session = one(&mut db, "¿Cuándo vence el plazo?");
        save_segments(
            &mut db,
            &session.id,
            vec![turn("reply", 5_000, Channel::System, "es", reply)],
        )
        .unwrap();
        let record = load_meeting(&mut db, &session.id).unwrap();
        assert_eq!(
            record.segments[0].possible_reply_id.as_deref(),
            possible.then_some("reply"),
            "{reply}"
        );
        let docs = render(&record);
        assert!(docs.minutes.contains("vence el plazo") && docs.brief.contains("vence el plazo"));
        assert_eq!(docs.minutes.contains("posible respuesta"), possible);
    }
}

#[test]
fn related_decisions_share_a_ticket_and_revision_changes_protect_manual_drafts() {
    let mut db = database();
    let text = "Acordamos conservar los datos 30 días.";
    let session = one(&mut db, text);
    let second = "Acordamos no almacenar copias sin cifrar.";
    save_segments(
        &mut db,
        &session.id,
        vec![turn("privacy", 5_000, Channel::System, "es", second)],
    )
    .unwrap();
    for (id, statement, topic) in [
        ("rule", text, "Customer data"),
        ("privacy", second, " customer   Data "),
    ] {
        let mut edit = patch(statement, Status::Agreed);
        edit.topic = Some(topic.into());
        review_segment(&mut db, &session.id, id, edit).unwrap();
    }
    db.execute(
        "UPDATE meetings SET ended_at=created_at WHERE id=?1",
        [&session.id],
    )
    .unwrap();
    let record = load_meeting(&mut db, &session.id).unwrap();
    let snapshot = preview_snapshot(&record);
    let tickets = &snapshot.documents.tickets;
    assert_eq!(tickets.matches("\n## ").count(), 1);
    assert!(tickets.contains("## Customer data") && tickets.contains("AC2"));
    for body in [
        &snapshot.documents.minutes,
        &snapshot.documents.transcript,
        tickets,
        &snapshot.documents.brief,
    ] {
        assert!(body.contains(&snapshot.revision));
    }
    let markdown = "Mi redacción libre sobre los 30 días.";
    write_summary_draft(&db, &session.id, markdown, false, Some(&snapshot.revision)).unwrap();
    assert!(!load_summary_draft(&db, &session.id).unwrap().needs_review);
    let edit = patch("Acordamos conservar los datos 15 días.", Status::Agreed);
    review_segment(&mut db, &session.id, "rule", edit).unwrap();
    let draft = load_summary_draft(&db, &session.id).unwrap();
    assert!(draft.needs_review);
    assert!(
        write_summary_draft(&db, &session.id, "Stale", false, Some(&snapshot.revision)).is_err()
    );
    assert_eq!(
        load_summary_draft(&db, &session.id)
            .unwrap()
            .markdown
            .as_deref(),
        Some(markdown)
    );
    assert!(validate_snapshot(&db, &session.id, snapshot).is_err());
    let record = load_meeting(&mut db, &session.id).unwrap();
    let snapshot = preview_snapshot(&record);
    assert_eq!(draft.revision, snapshot.revision);
    let docs = validate_snapshot(&db, &session.id, snapshot).unwrap();
    for body in [docs.minutes, docs.transcript, docs.tickets, docs.brief] {
        assert!(body.contains("15 días") && !body.contains("30 días"));
    }
}

#[test]
fn undo_replacement_restores_status_selection_and_scope_atomically() {
    let mut db = database();
    let first = "Se requieren 30 días.";
    let second = "Acordamos conservar los datos 60 días.";
    let session = one(&mut db, first);
    review_segment(
        &mut db,
        &session.id,
        "rule",
        patch(first, Status::Requirement),
    )
    .unwrap();
    save_segments(
        &mut db,
        &session.id,
        vec![turn("next", 5_000, Channel::System, "es", second)],
    )
    .unwrap();
    let mut edit = patch(second, Status::Agreed);
    edit.supersedes_id = Some("rule".into());
    review_segment(&mut db, &session.id, "next", edit).unwrap();
    let mut invalid = patch(second, Status::Agreed);
    invalid.supersedes_id = Some("missing".into());
    assert!(review_segment(&mut db, &session.id, "next", invalid).is_err());
    let record = load_meeting(&mut db, &session.id).unwrap();
    assert_eq!(record.segments[0].status, Status::Superseded);
    assert!(!record.segments[0].selected());
    let mut undo = patch(second, Status::Proposed);
    undo.undo_supersession = true;
    review_segment(&mut db, &session.id, "next", undo).unwrap();
    let record = load_meeting(&mut db, &session.id).unwrap();
    assert_eq!(record.segments[0].status, Status::Requirement);
    assert!(record.segments[0].selected());
    assert_eq!(record.segments[1].supersedes_id, None);
    assert!(render(&record).tickets.contains("30 días"));
    assert!(!render(&record).tickets.contains("60 días"));
}

#[test]
fn old_reviews_reopen_as_previous_work_without_automatic_authorization() {
    let mut db = database();
    let text = "Acordamos conservar los datos 30 días.";
    let session = one(&mut db, text);
    db.execute(
        "UPDATE segments SET reviewed=1, summary='Manual' WHERE meeting_id=?1",
        [&session.id],
    )
    .unwrap();
    // Simulate the original schema, then run the production migration.
    db.execute_batch(
        "ALTER TABLE segments DROP COLUMN legacy_review;
        ALTER TABLE segments DROP COLUMN include_in_tickets;
        ALTER TABLE segments DROP COLUMN review_topic;
        ALTER TABLE segments DROP COLUMN review_edited;
        ALTER TABLE segments DROP COLUMN supersession_backup;
        ALTER TABLE meetings DROP COLUMN review_revision;
        ALTER TABLE meetings DROP COLUMN read_ahead;
        ALTER TABLE meetings DROP COLUMN notes_model;
        ALTER TABLE meeting_answers DROP COLUMN source_revisions;
        ALTER TABLE meeting_summary_drafts DROP COLUMN review_revision;
        PRAGMA user_version=12;",
    )
    .unwrap();
    init(&mut db).unwrap();
    let old = load_meeting(&mut db, &session.id).unwrap();
    let segment = &old.segments[0];
    assert!(segment.legacy_review && segment.reviewed && segment.pending_review());
    assert_eq!(segment.summary.as_deref(), Some("Manual"));
    let docs = render(&old);
    assert!(docs.minutes.contains("revisión previa") && !docs.tickets.contains("Manual"));
    review_segment(&mut db, &session.id, "rule", patch(text, Status::Agreed)).unwrap();
    let new = load_meeting(&mut db, &session.id).unwrap();
    assert!(new.segments[0].selected());
    assert!(!new.segments[0].legacy_review);
}

#[test]
fn interview_brief_links_nearby_microphone_evidence_without_creating_tasks() {
    let mut db = database();
    let session = meeting(&db, Profile::Interview);
    save_segments(
        &mut db,
        &session.id,
        vec![
            turn(
                "q",
                3_000,
                Channel::System,
                "es",
                "¿Cómo redujiste los tiempos?",
            ),
            turn("first", 6_000, Channel::Mic, "es", "Medí la latencia."),
            turn(
                "second",
                22_000,
                Channel::Mic,
                "es",
                "Optimicé la consulta SQL.",
            ),
            turn("late", 130_000, Channel::Mic, "es", "Nos vemos."),
            turn("end", 150_000, Channel::System, "en", "What did you learn?"),
        ],
    )
    .unwrap();
    let docs = render(&load_meeting(&mut db, &session.id).unwrap());
    assert!(docs.brief.contains("#segment-q") && docs.brief.contains("#segment-first"));
    assert!(docs.brief.contains("#segment-second") && docs.brief.contains("#segment-end"));
    assert!(!docs.brief.contains("#segment-late"));
    assert!(!docs.brief.contains("Implementa") && !docs.tickets.contains("AC1"));
}

#[test]
fn fallback_keeps_the_decision_and_proposal_in_the_authorized_session_only() {
    let mut db = database();
    let text = "Acordamos conservar los datos 30 días.";
    let prior = one(&mut db, text);
    let mut next = meeting(&db, Profile::Meeting);
    lifecycle::reuse_preparation(&db, &mut next, Some(&prior.id), &[], true, false).unwrap();
    save_segments(
        &mut db,
        &prior.id,
        vec![
            turn(
                "proposal",
                30_000,
                Channel::Mic,
                "es",
                "Propongo ampliar el plazo a 90 días.",
            ),
            turn(
                "a",
                46_000,
                Channel::System,
                "es",
                "Me encargo de enviar el acta.",
            ),
            turn(
                "b",
                50_000,
                Channel::Mic,
                "es",
                "Me encargo de avisar a Marta.",
            ),
        ],
    )
    .unwrap();
    for reviewed in [false, true] {
        if reviewed {
            review_segment(&mut db, &prior.id, "rule", patch(text, Status::Agreed)).unwrap();
        }
        let status = if reviewed {
            Status::Agreed
        } else {
            Status::Unreviewed
        };
        let current = retrieve(&mut db, &prior.id, "¿Y eso?", true).unwrap();
        let previous = lifecycle::previous_sources(&db, &next, "¿Y eso?", true, false).unwrap();
        assert!(
            lifecycle::previous_sources(&db, &next, "¿Y eso?", true, true)
                .unwrap()
                .is_empty()
        );
        for rows in [&current, &previous] {
            let rule = rows.iter().find(|source| source.id == "rule").unwrap();
            assert_eq!(rule.evidence_status(), Some(status));
            assert_eq!(rule.verified, reviewed);
            assert!(rows.iter().any(|source| source.id == "proposal"
                && source.evidence_status() == Some(Status::Proposed)));
        }
        assert!(previous
            .iter()
            .all(|s| s.meeting_id.as_deref() == Some(prior.id.as_str())));
    }
}

#[test]
fn explicit_capability_requirements_and_short_assent_still_need_confirmation() {
    for (statement, expected) in [
        (
            "El administrador debe poder recuperar una cuenta.",
            Status::Requirement,
        ),
        (
            "Editors must be able to restore a snapshot.",
            Status::Requirement,
        ),
        ("De acuerdo, solo en lectura.", Status::Agreed),
        ("Decidido, el despliegue será el viernes.", Status::Agreed),
        ("¿Deben poder exportar las facturas?", Status::Question),
        (
            "Si los usuarios deben poder exportar, revisemos los permisos.",
            Status::Unreviewed,
        ),
        (
            "Los clientes no deben poder ver estos datos.",
            Status::Unreviewed,
        ),
        (
            "De acuerdo, pero falta comprobar la cuota.",
            Status::Unreviewed,
        ),
        ("De acuerdo, ¿quién puede revisarlo?", Status::Question),
    ] {
        assert_eq!(initial_status(statement), expected, "{statement}");
    }
    let mut db = database();
    let meeting = one(&mut db, "El administrador debe poder recuperar una cuenta.");
    let record = load_meeting(&mut db, &meeting.id).unwrap();
    assert!(!record.segments[0].reviewed);
    assert!(!render(&record).tickets.contains("recuperar una cuenta"));
}
