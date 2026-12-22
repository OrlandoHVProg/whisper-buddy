use super::*;

fn attach(
    db: &mut Connection,
    meeting: &Meeting,
    name: &str,
    text: &[&str],
    allow: bool,
) -> Document {
    let doc = memory::add_document(
        db,
        Some(meeting.id.clone()),
        None,
        name.into(),
        text.iter()
            .enumerate()
            .map(|(i, s)| Page {
                page: i as i64 + 1,
                text: s.to_string(),
                ocr: false,
            })
            .collect(),
        None,
    )
    .unwrap();
    if allow {
        set_consent(db, &meeting.id, &doc.id, true).unwrap();
    }
    doc
}

fn ask(db: &mut Connection, meeting: &Meeting, query: &str) -> Vec<Source> {
    memory::retrieve_with_focus(db, &meeting.id, query, true, None, false, true)
        .unwrap()
        .0
}

#[test]
fn introduction_only_uses_the_authorized_resume_not_a_rehearsal_script() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "CV interview prep.pdf",
        &["Mock interview script. I have six years of experience."],
        true,
    );
    let cv = attach(
        &mut db,
        &m,
        "CV.pdf",
        &["", "Managed museum collections for three years."],
        false,
    );
    let q = "Tell me about yourself.";
    assert!(ask(&mut db, &m, q).is_empty());
    set_consent(&db, &m.id, &cv.id, true).unwrap();
    for q in [q, "Háblame de ti", "Walk me through your CV"] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].page, Some(2));
        assert_eq!(pages[0].document_id.as_ref(), Some(&cv.id));
    }
    set_consent(&db, &m.id, &cv.id, false).unwrap();
    assert!(ask(&mut db, &m, q).is_empty());
}

#[test]
fn related_document_cannot_lend_a_salary_or_date_to_another_employer() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(&mut db,&m,"listing.pdf",&["Maple Archive is hiring. The annual budget is 250,000 euros. Office hours start at 11:15."],true);
    attach(
        &mut db,
        &m,
        "other.pdf",
        &["Solar Archive has a start date of March 4. Salary is 35,000 euros."],
        true,
    );
    for q in [
        "What is the salary at Maple Archive?",
        "What is the start date at Maple Archive?",
        "¿Cuánto es el sueldo en Empresa Ausente?",
    ] {
        assert!(ask(&mut db, &m, q).is_empty(), "{q}");
    }
    for q in [
        "What is the salary at Solar Archive?",
        "¿Qué fecha de incorporación da Solar Archive?",
    ] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].document_name.as_deref(), Some("other.pdf"));
    }
}

#[test]
fn selected_question_after_a_long_preamble_keeps_its_anchor_and_late_pdf_evidence() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let q = format!(
        "{} ¿Cuál es la certificación de Coralina?",
        "Antes de pasar al siguiente tema quisiera volver un momento a lo que hablamos ayer. "
            .repeat(4)
    );
    let body = format!(
        "{}Coralina certification in ceramics: level eight. {}",
        "Introduction. ".repeat(180),
        "Text. ".repeat(130)
    );
    let cv = attach(&mut db, &m, "CV.pdf", &["Earlier career", &body], true);
    let segments = (0..5)
        .map(|i| memory::SegmentInput {
            id: format!("turn{i}"),
            start_ms: i * 2000,
            end_ms: i * 2000 + 1600,
            channel: memory::Channel::System,
            speaker: None,
            language: None,
            text: if i == 4 {
                q.clone()
            } else {
                format!("Previous topic {i}")
            },
        })
        .collect();
    memory::save_segments(&mut db, &m.id, segments).unwrap();
    let (hits, _) =
        memory::retrieve_with_focus(&mut db, &m.id, "", true, Some("turn4"), false, true).unwrap();
    assert_eq!(hits[0].id, "turn4");
    assert_eq!(hits[1].document_id.as_ref(), Some(&cv.id));
    assert_eq!(hits[1].page, Some(2));
    assert!(hits[1].text.contains("level eight"));
    assert!(hits[1].text.chars().count() <= 764);
    let full = memory::retrieve(&mut db, &m.id, "Coralina", false).unwrap();
    assert!(full
        .iter()
        .any(|s| s.kind == SourceKind::Pdf && s.text == body.trim()));
}

#[test]
fn compare_keeps_the_implementation_and_the_requirement_separate() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let posting = attach(
        &mut db,
        &m,
        "vacancy.pdf",
        &["Required English level C2 and technical certification."; 26],
        true,
    );
    let cv = attach(&mut db, &m, "resume.pdf", &["Nivel de inglés B2."], true);
    let q = "Compare my CV and the job posting for English and certification.";
    let pages = ask(&mut db, &m, q);
    assert!(pages.len() <= 3);
    for id in [&cv.id, &posting.id] {
        assert!(pages
            .iter()
            .take(2)
            .any(|s| s.document_id.as_ref() == Some(id)));
    }
    set_consent(&db, &m.id, &cv.id, false).unwrap();
    assert!(ask(&mut db, &m, q)
        .iter()
        .all(|s| s.document_id.as_ref() == Some(&posting.id)));
}

#[test]
fn oversized_pdf_pages_keep_the_matching_position_with_bounded_output() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let body = format!(
        "{} Embarcadero: 43 proyectos de transporte.",
        "Texto sin relación. ".repeat(1100)
    );
    attach(&mut db, &m, "CV.pdf", &[&body], true);
    let hits = ask(&mut db, &m, "¿Qué proyectos hay en Embarcadero?");
    assert_eq!(hits.len(), 1);
    assert!(hits[0].text.contains("Embarcadero: 43"));
    assert!(hits[0].text.chars().count() <= 764);
}

#[test]
fn three_roles_outrank_repeated_job_pages_but_respect_revocation() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    for f in ["job.pdf", "vacancy.pdf"] {
        attach(
            &mut db,
            &m,
            f,
            &["A public presentation must last at most 18 minutes. Minimum English level B2."; 4],
            true,
        );
    }
    let cv = attach(
        &mut db,
        &m,
        "CV.pdf",
        &["I gave a 21 minute presentation."],
        true,
    );
    let prep = attach(
        &mut db,
        &m,
        "guide.pdf",
        &["Practice session: rehearse for 15 minutes."],
        true,
    );
    let q="Compare the minutes in my CV, the practice guide and the job posting for the public presentation in English.";
    let pages = ask(&mut db, &m, q);
    assert_eq!(pages.len(), 3);
    for id in [&cv.id, &prep.id] {
        assert!(pages.iter().any(|s| s.document_id.as_ref() == Some(id)));
    }
    assert!(pages.iter().any(|s| s.text.contains("18 minutes")));
    set_consent(&db, &m.id, &cv.id, false).unwrap();
    assert!(ask(&mut db, &m, q)
        .iter()
        .all(|s| s.document_id.as_ref() != Some(&cv.id)));
}

#[test]
fn an_event_year_or_a_project_schedule_cannot_supply_a_contract_term_or_exact_date() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "role.pdf",
        &["Vivero Bosque firmó el contrato en 2025. El proyecto dura 7 meses. Horario 9-17."],
        true,
    );
    for q in [
        "¿Cuántos meses dura el contrato de Vivero Bosque?",
        "What was the exact date of the contract with Vivero Bosque?",
        "¿Cuál es el correo de Vivero Bosque?",
    ] {
        assert!(ask(&mut db, &m, q).is_empty(), "{q}");
    }
    attach(&mut db,&m,"oferta.pdf",&["Vivero Bosque. Contrato de 14 meses con fecha de inicio 15/01/2027. El correo aún no se ha asignado."],true);
    for q in [
        "How long is the Vivero Bosque contract?",
        "What is the start date at Vivero Bosque?",
        "¿Cuál es el correo de Vivero Bosque?",
    ] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(pages.len(), 1, "{q}");
        assert_eq!(pages[0].document_name.as_deref(), Some("oferta.pdf"));
    }
}

#[test]
fn measured_values_are_bound_to_the_requested_event_unit_and_employer() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(&mut db,&m,"posting.pdf",&[
        "Instituto del Lago. Applications open on April 20. Production targets are reviewed every 20 minutes. The interview covers the product launch. In the first month you visit 4 sites.",
        "Instituto del Lago. The team has a budget of 25000 euros. Lunch takes 25 minutes."
    ],true);
    attach(
        &mut db,
        &m,
        "second.pdf",
        &["Instituto del Parque. The interview lasts 35 minutes. Salario anual de 33000 euros."],
        true,
    );
    for q in [
        "How many minutes is the interview at Instituto del Lago?",
        "What is the start date at Instituto del Lago?",
        "¿Qué sueldo ofrece Instituto del Lago?",
    ] {
        assert!(ask(&mut db, &m, q).is_empty(), "{q}");
    }
    for q in [
        "How many minutes is the interview at Instituto del Parque?",
        "¿Qué sueldo ofrece Instituto del Parque?",
    ] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(pages.len(), 1, "{q}");
        assert_eq!(pages[0].document_name.as_deref(), Some("second.pdf"));
    }
}

#[test]
fn preserve_documented_denials_and_partial_coverage() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "CV.pdf",
        &["Experiencia con equipos pequeños. No info on compensation."],
        false,
    );
    attach(
        &mut db,
        &m,
        "job.pdf",
        &["The company does not sponsor visas. The company requires 3 years of experience."],
        true,
    );
    let sources = ask(
        &mut db,
        &m,
        "Compare the visa sponsorship in my CV and in the job posting.",
    );
    assert_eq!(sources.len(), 1);
    assert!(sources[0].text.contains("does not sponsor"));
}

#[test]
fn single_units_and_gross_figures_are_valid_but_belong_to_their_source() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "job.pdf",
        &["Blue Meadow offers extra training."],
        true,
    );
    attach(
        &mut db,
        &m,
        "role.pdf",
        &["Blue Coast. 42.000 euros brutos anuales."],
        true,
    );
    attach(
        &mut db,
        &m,
        "CV.pdf",
        &["One year of experience in product management."],
        true,
    );
    assert!(ask(&mut db, &m, "What salary does employer Blue Meadow offer?").is_empty());
    for q in [
        "¿Cuál es el salario en Blue Coast?",
        "How many years of experience does my CV list?",
    ] {
        assert_eq!(ask(&mut db, &m, q).len(), 1, "{q}");
    }
}

#[test]
fn managing_a_budget_is_not_proof_of_the_amount() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Blue Ridge manages a budget for its team. Applications close in 2027."],
        true,
    );
    attach(
        &mut db,
        &m,
        "archive.pdf",
        &["Gold Ridge has a budget of 25000 euros."],
        true,
    );
    assert!(ask(&mut db, &m, "What budget does Blue Ridge have?").is_empty());
    assert_eq!(
        ask(&mut db, &m, "What budget does Gold Ridge have?").len(),
        1
    );
    assert!(!ask(&mut db, &m, "Who manages the budget at Blue Ridge?").is_empty());
}

#[test]
fn technical_specification_must_be_in_the_requested_document() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "vacancy.pdf",
        &["Cobalt Grove requires one audio file."],
        true,
    );
    attach(
        &mut db,
        &m,
        "job.pdf",
        &["Violet Park requires audio at 192 kbps."],
        true,
    );
    assert!(ask(&mut db, &m, "What audio bitrate does Cobalt Grove require?").is_empty());
    assert_eq!(
        ask(&mut db, &m, "What audio bitrate does Violet Park require?").len(),
        1
    );
}

#[test]
fn a_total_does_not_determine_the_size_of_a_subset() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "site.pdf",
        &["Blue Cove has 105 seats in the main hall."],
        true,
    );
    attach(
        &mut db,
        &m,
        "rooms.pdf",
        &["Crystal Cove has 90 seats. Of these, 24 are accessible."],
        true,
    );
    assert!(ask(
        &mut db,
        &m,
        "How many of the seats at Blue Cove are accessible?"
    )
    .is_empty());
    let pages = ask(
        &mut db,
        &m,
        "How many of the seats at Crystal Cove are accessible?",
    );
    assert_eq!(pages.len(), 1);
    assert!(pages[0].text.contains("24 are accessible"));
}

#[test]
fn direct_lookups_require_more_than_the_organization_or_an_unrelated_date() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "listing.pdf",
        &[
            "Luna Studio. Public launch in May 2023. The license can be renewed.",
            "Luna Studio. The annual budget is pending approval. We employ 42 staff.",
        ],
        true,
    );
    for q in [
        "What is the mascot of Luna Studio?",
        "¿Cuál fue el lema de Luna Studio?",
        "What is the license expiry date at Luna Studio?",
        "¿Cuántos clientes tiene Luna Studio?",
    ] {
        assert!(ask(&mut db, &m, q).is_empty(), "{q}");
    }
    for q in [
        "¿Cuál es el presupuesto anual de Luna Studio?",
        "How many employees does Luna Studio have?",
    ] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(pages.first().and_then(|s| s.page), Some(2), "{q}");
    }
}

#[test]
#[ignore = "requires staged multilingual model and ONNX Runtime"]
fn a_translation_without_keyword_overlap_still_obeys_live_pdf_consent() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let cv = attach(
        &mut db,
        &m,
        "CV.pdf",
        &[
            "Organised an art exhibition for a group of painters.",
            "Built an early warning system to predict flooding in rivers after heavy rainfall.",
        ],
        true,
    );
    attach(
        &mut db,
        &m,
        "role.pdf",
        &["Oferta para un especialista en hidrología. Necesitamos alertas de crecidas."],
        true,
    );
    let q = "¿Cómo encaja mi CV con la oferta para avisar de inundaciones?";
    let pages = ask(&mut db, &m, q);
    assert!(pages
        .iter()
        .any(|s| s.document_id.as_ref() == Some(&cv.id) && s.page == Some(2)));
    set_consent(&db, &m.id, &cv.id, false).unwrap();
    assert!(ask(&mut db, &m, q)
        .iter()
        .all(|s| s.document_id.as_ref() != Some(&cv.id)));
}

#[test]
fn a_label_or_neighboring_number_is_not_a_value_but_a_denial_can_be_cited() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(&mut db,&m,"posting.pdf",&[
        "Lake Loom. Annual salary review in 2024. The launch budget is 20000 EUR. Contact email. Telephone number 555 017 1234.",
        "Lake Loom. No bonus is offered. Base salary is 32000 EUR per year."
    ],true);
    for q in [
        "What is the salary at Lake Loom?",
        "¿Cuál es el bono de Lake Loom?",
    ] {
        let pages = ask(&mut db, &m, q);
        assert_eq!(
            pages.iter().map(|p| p.page).collect::<Vec<_>>(),
            [Some(2)],
            "{q}"
        );
    }
    assert!(ask(&mut db, &m, "What is the contact email at Lake Loom?").is_empty());
}

#[test]
fn compound_comparisons_can_keep_distinct_evidence_without_duplicate_or_private_pages() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let duty = "Job description. Documentation is mandatory.";
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &[duty, duty, "Required training in inspection and reporting."],
        true,
    );
    let cv = attach(
        &mut db,
        &m,
        "cv.pdf",
        &[
            "Prepared documentation for grants.",
            "Delivered training on inspection and reporting.",
        ],
        true,
    );
    let prep = attach(
        &mut db,
        &m,
        "guide.pdf",
        &["Rehearse the inspection story and name the grants."],
        true,
    );
    let q="Compare my CV and job posting for documentation, training, inspection and reporting with the rehearsal guide.";
    let pages = ask(&mut db, &m, q);
    assert!(
        (4..=5).contains(&pages.len()),
        "{:?}",
        pages.iter().map(|p| &p.text).collect::<Vec<_>>()
    );
    assert!(pages.iter().map(|p| p.text.chars().count()).sum::<usize>() <= 4200);
    assert_eq!(pages.iter().filter(|p| p.text == duty).count(), 1);
    set_consent(&db, &m.id, &prep.id, false).unwrap();
    set_consent(&db, &m.id, &cv.id, false).unwrap();
    let remaining = ask(&mut db, &m, q);
    assert!(remaining
        .iter()
        .all(|p| p.document_name.as_deref() == Some("posting.pdf")));
}

#[test]
fn mentioning_several_documents_does_not_establish_a_missing_field() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "cv.pdf",
        &["I presented the annual budget in 2024."],
        true,
    );
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Salary review after training. The training budget is 1000 EUR."],
        true,
    );
    let task = "According to my CV and the job posting, what is the exact salary?";
    assert!(ask(&mut db, &m, task).is_empty());
    let offer = attach(
        &mut db,
        &m,
        "offer.pdf",
        &["El salario anual es de 38500 euros."],
        true,
    );
    assert!(ask(&mut db, &m, task)
        .iter()
        .any(|s| s.document_id.as_ref() == Some(&offer.id)));
    set_consent(&db, &m.id, &offer.id, false).unwrap();
    assert!(ask(&mut db, &m, task).is_empty());
}

#[test]
fn an_unrelated_percentage_cannot_be_attributed_to_a_nearby_event() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "cv.pdf",
        &["The annual inspection took place in June. Product orders grew by 21%."],
        true,
    );
    let query = "What percentage passed the inspection?";
    assert!(ask(&mut db, &m, query).is_empty());
    let record = attach(
        &mut db,
        &m,
        "results.pdf",
        &["El 86% superó la inspección."],
        true,
    );
    let pages = ask(&mut db, &m, query);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].document_id.as_ref(), Some(&record.id));
}

#[test]
fn a_duration_in_another_sentence_does_not_quantify_a_benefit() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Vacation days follow company policy. Training lasts 14 days."],
        true,
    );
    let query = "How many vacation days does the job offer?";
    assert!(ask(&mut db, &m, query).is_empty());
    let record = attach(
        &mut db,
        &m,
        "offer.pdf",
        &["La oferta incluye 25 días de vacaciones."],
        true,
    );
    let pages = ask(&mut db, &m, query);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].document_id.as_ref(), Some(&record.id));
}

#[test]
fn a_date_label_is_not_a_calendar_value() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let query = "What is the start date?";
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Start date: ______. Training includes 20 exercises."],
        true,
    );
    assert!(ask(&mut db, &m, query).is_empty());
    attach(
        &mut db,
        &m,
        "offer.pdf",
        &["Fecha de inicio: 2027-01-12."],
        true,
    );
    assert_eq!(ask(&mut db, &m, query).len(), 1);
}

#[test]
fn empty_currency_fields_are_not_pay_figures() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let query = "What salary is on the form?";
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Annual salary (€) _____. Department 4."],
        true,
    );
    assert!(ask(&mut db, &m, query).is_empty());
    attach(&mut db, &m, "offer.pdf", &["Salario: 26000 euros."], true);
    assert_eq!(ask(&mut db, &m, query).len(), 1);
}

#[test]
#[ignore = "requires staged E5 assets and ONNX Runtime"]
fn interview_encoder_single_page_translation_requires_consent() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let doc = attach(
        &mut db,
        &m,
        "CV.pdf",
        &["Built an early warning system to predict flooding in rivers after heavy rainfall."],
        true,
    );
    let query = "Busca en mi CV la prevención de inundaciones.";
    assert_eq!(ask(&mut db, &m, query).len(), 1);
    set_consent(&db, &m.id, &doc.id, false).unwrap();
    assert!(ask(&mut db, &m, query).is_empty());
}

#[test]
fn spending_responsibility_does_not_state_the_spend() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let query = "How much did I spend on research?";
    attach(
        &mut db,
        &m,
        "CV.pdf",
        &["Responsible for research spending. Delivered 16 training sessions."],
        true,
    );
    assert!(ask(&mut db, &m, query).is_empty());
    attach(
        &mut db,
        &m,
        "resume.pdf",
        &["I spent 230 euros on research."],
        true,
    );
    assert_eq!(ask(&mut db, &m, query).len(), 1);
}

#[test]
fn the_employer_and_role_do_not_identify_the_recruiter() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let query = "What is the name of the recruiter at Luna Studio?";
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Luna Studio. The recruiter will contact you on Monday."],
        true,
    );
    assert!(ask(&mut db, &m, query).is_empty());
    attach(
        &mut db,
        &m,
        "offer.pdf",
        &["Luna Studio. La reclutadora es Eva Loma."],
        true,
    );
    assert_eq!(ask(&mut db, &m, query).len(), 1);
}

#[test]
fn a_shared_exact_field_still_needs_a_value_in_the_returned_material() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let query = "What is the exact salary for the night shift in both offers?";
    attach(
        &mut db,
        &m,
        "posting.pdf",
        &["Night shift starts at 22:00. Salary review after onboarding."],
        true,
    );
    attach(
        &mut db,
        &m,
        "offer.pdf",
        &["The night shift begins at 23:00. Annual salary review."],
        true,
    );
    assert!(ask(&mut db, &m, query).is_empty());
    attach(
        &mut db,
        &m,
        "role.pdf",
        &["Salario del turno de noche: 24000 euros anuales."],
        true,
    );
    assert!(ask(&mut db, &m, query)
        .iter()
        .any(|r| r.text.contains("24000")));
}

#[test]
fn benefits_and_shift_hours_are_not_salary_amounts() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(&mut db,&m,"posting.pdf",&["Salario bruto según convenio, jornada de 35 horas por semana. Salario neto: 27000 EUR."],true);
    let query = "¿Cuál es el salario bruto de la vacante?";
    assert!(ask(&mut db, &m, query).is_empty());
    attach(
        &mut db,
        &m,
        "offer.pdf",
        &["Gross salary £34000, with 36 working hours per week."],
        true,
    );
    let hits = ask(&mut db, &m, query);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].text.contains("34000"));
}

#[test]
fn comparing_sources_still_requires_evidence_of_the_requested_benefit() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    attach(
        &mut db,
        &m,
        "CV.pdf",
        &["I managed the garden centre and trained six apprentices."],
        true,
    );
    attach(
        &mut db,
        &m,
        "job.pdf",
        &["A garden centre manager must train five apprentices."],
        true,
    );
    let task =
        "Compare the health insurance I had as a garden centre manager with what the job offers.";
    assert!(ask(&mut db, &m, task).is_empty());
}

#[test]
fn a_small_set_of_documents_arrives_whole_and_only_with_consent() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let long = format!("{} The last line names the porter.", "Seedlings are watered before nine. ".repeat(60));
    let shared = attach(&mut db, &m, "handbook.pdf", &[&long, "The kiosk closes late."], true);
    attach(&mut db, &m, "private.pdf", &["Give the keys back at the private gate."], false);
    let complete = |db: &mut Connection, cloud| {
        let tx = db.transaction().unwrap();
        memory::pdf_search::complete(&tx, &m, "¿Quién guarda las llaves?", cloud, Vec::new()).unwrap()
    };
    let pages = complete(&mut db, true);
    assert_eq!(pages.iter().map(|s| s.page.unwrap()).collect::<Vec<_>>(), [1, 2]);
    assert!(pages[0].text.ends_with("names the porter."));
    assert_eq!(complete(&mut db, false).len(), 3);
    set_consent(&db, &m.id, &shared.id, false).unwrap();
    assert!(complete(&mut db, true).is_empty());
}

#[test]
fn a_large_set_keeps_short_documents_whole_and_the_best_pages_of_the_long_one() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let rota = "Seedlings are watered before nine. ".repeat(120);
    let mut pages: Vec<String> = (0..80).map(|i| format!("Greenhouse rota {i}. {rota}")).collect();
    pages[70].push_str("Volunteers hand in their keys at the porter's desk.");
    let pages: Vec<_> = pages.iter().map(String::as_str).collect();
    attach(&mut db, &m, "handbook.pdf", &pages, true);
    attach(&mut db, &m, "notes.pdf", &["Ask about the pension.", "Arrive by tram."], true);
    attach(&mut db, &m, "private.pdf", &["The porter keeps the spare keys."], false);
    let tx = db.transaction().unwrap();
    let complete = |found| {
        memory::pdf_search::complete(&tx, &m, "Where do volunteers leave the porter keys?", true, found).unwrap()
    };
    let whole = memory::pdf_search::complete(&tx, &m, "", true, Vec::new()).unwrap();
    assert_eq!(whole.iter().map(|s| s.document_name.as_deref().unwrap()).collect::<Vec<_>>(), ["notes.pdf"; 2]);
    let sent = complete(Vec::new());
    let has = |sent: &[memory::Source], name: &str, page| sent.iter()
        .any(|s| s.document_name.as_deref() == Some(name) && s.page == Some(page));
    assert!(has(&sent, "handbook.pdf", 71) && has(&sent, "notes.pdf", 1) && has(&sent, "notes.pdf", 2));
    assert!(!sent.iter().any(|s| s.document_name.as_deref() == Some("private.pdf")));
    assert!(sent.iter().map(|s| s.text.chars().count()).sum::<usize>() <= 200_000);
    // What the search already chose stays, as a whole page.
    let mut chosen = sent[0].clone();
    chosen.id = chosen.id.rsplit_once('-').unwrap().0.to_owned() + "-40";
    chosen.text = "Greenhouse rota 39.".into();
    let again = complete(vec![chosen]);
    assert!(again.iter().any(|s| s.page == Some(40) && s.text.len() > 4_000));
}

#[test]
fn a_long_document_goes_whole_with_a_question_but_is_not_read_as_notes() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let page = "Seedlings are watered before nine. ".repeat(60);
    attach(&mut db, &m, "handbook.pdf", &vec![page.as_str(); 90], true);
    attach(&mut db, &m, "notes.pdf", &["Ask about the pension."], true);
    let tx = db.transaction().unwrap();
    let pages = |question| memory::pdf_search::complete(&tx, &m, question, true, Vec::new()).unwrap().len();
    assert_eq!((pages("Who prunes the orchard?"), pages("")), (91, 1));
}

#[test]
fn notes_can_use_all_the_room_that_is_read_beforehand() {
    let mut db = database();
    let m = session(&db, Profile::Interview);
    let page = "Seedlings are watered before nine. ".repeat(60);
    attach(&mut db, &m, "handbook.pdf", &vec![page.as_str(); 90], true);
    for name in ["cv.pdf", "answers.pdf", "questions.pdf"] {
        attach(&mut db, &m, name, &[page.as_str(); 9], true);
    }
    let tx = db.transaction().unwrap();
    let read = memory::pdf_search::complete(&tx, &m, "", true, Vec::new()).unwrap();
    assert_eq!(read.len(), 27);
}
