//! Labelled corpus that measures transcript retrieval and decision detection.
//! Run with `cargo test --locked --tests corpus -- --nocapture` to print the figures.

use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Corpus {
    turns: Vec<Turn>,
    questions: Vec<Question>,
}

#[derive(Deserialize)]
struct Turn {
    id: String,
    channel: Channel,
    language: String,
    text: String,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Question {
    question: String,
    expect: Vec<String>,
}

/// `meeting.json` guided the vocabulary. `held-out.json` was written afterwards on another
/// subject and is never tuned against, so its figures show how the rules generalise.
fn corpora() -> [(&'static str, Corpus); 2] {
    [
        ("corpus", serde_json::from_str(include_str!("eval/meeting.json")).unwrap()),
        ("reserva", serde_json::from_str(include_str!("eval/held-out.json")).unwrap()),
    ]
}

fn recorded(corpus: &Corpus) -> (Connection, Meeting) {
    let mut connection = Connection::open_in_memory().unwrap();
    init(&mut connection).unwrap();
    let meeting = create_meeting(
        &connection,
        "Portal de facturación ficticio".into(),
        Profile::Meeting,
        None,
        None,
        TranscriptionLanguage::Auto,
    )
    .unwrap();
    let segments = corpus
        .turns
        .iter()
        .enumerate()
        .map(|(index, turn)| SegmentInput {
            id: turn.id.clone(),
            start_ms: index as i64 * 7_000,
            end_ms: index as i64 * 7_000 + 5_000,
            channel: turn.channel,
            speaker: Some(if turn.channel == Channel::Mic { "Tú" } else { "Invitado" }.into()),
            language: Some(turn.language.clone()),
            text: turn.text.clone(),
        })
        .collect();
    save_segments(&mut connection, &meeting.id, segments).unwrap();
    (connection, meeting)
}

#[test]
fn corpus_questions_retrieve_the_turn_that_answers_them() {
    for (name, corpus) in corpora() {
        let (mut connection, meeting) = recorded(&corpus);
        let mut found = 0;
        for case in &corpus.questions {
            let sources = retrieve(&mut connection, &meeting.id, &case.question, true).unwrap();
            let hit = sources.iter().any(|source| {
                source.kind == SourceKind::Transcript && case.expect.contains(&source.id)
            });
            if hit {
                found += 1;
            } else {
                println!("[eval] {name} · sin evidencia: {}", case.question);
            }
        }
        println!(
            "[eval] {name} · recuperación: {found} de {} preguntas con el turno que las responde",
            corpus.questions.len()
        );
        assert!(found * 100 >= corpus.questions.len() * RETRIEVAL_FLOOR_PERCENT);
    }
}

#[test]
fn corpus_decisions_and_actions_are_detected_without_a_model() {
    for (name, corpus) in corpora() {
        let (mut found, mut labelled, mut spurious) = (0, 0, 0);
        for turn in &corpus.turns {
            let detected = match initial_status(&turn.text) {
                Status::Agreed | Status::Requirement => Some("decision"),
                Status::Action => Some("action"),
                Status::Proposed => Some("proposal"),
                _ => None,
            };
            match (turn.kind.as_deref(), detected) {
                (Some(expected), Some(detected)) if expected == detected => {
                    labelled += 1;
                    found += 1;
                }
                (Some(expected), other) => {
                    labelled += 1;
                    println!("[eval] {name} · {expected} sin detectar ({other:?}): {}", turn.text);
                }
                (None, Some(detected)) => {
                    spurious += 1;
                    println!("[eval] {name} · {detected} de más: {}", turn.text);
                }
                (None, None) => {}
            }
        }
        println!("[eval] {name} · acuerdos, acciones y propuestas: {found} de {labelled} detectados, {spurious} de más");
        assert!(found * 100 >= labelled * CLASSIFICATION_FLOOR_PERCENT);
        assert!(spurious <= CLASSIFICATION_SPURIOUS_CEILING);
    }
}

// Below the figures measured when the rules were last changed, so that a regression
// fails the build while a rewording of one phrase does not.
const RETRIEVAL_FLOOR_PERCENT: usize = 80;
const CLASSIFICATION_FLOOR_PERCENT: usize = 50;
const CLASSIFICATION_SPURIOUS_CEILING: usize = 2;
