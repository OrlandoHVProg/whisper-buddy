//! Offline retrieval check on public meeting transcripts prepared outside the repository.
//! See `docs/DEVELOPMENT.md`.
use super::*;
use serde_json::{json, Value};

#[test]
#[ignore = "requires a question bank in WB_MEETING_BANK"]
fn meeting_question_bank() {
    let data: Value =
        serde_json::from_slice(&std::fs::read(std::env::var_os("WB_MEETING_BANK").unwrap()).unwrap())
            .unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    init(&mut db).unwrap();
    let mut ids = std::collections::HashMap::new();
    for (name, blocks) in data["meetings"].as_object().unwrap() {
        let record = create_meeting(&db, name.clone(), Profile::Meeting, None, None, TranscriptionLanguage::Auto).unwrap();
        let blocks: Vec<SegmentInput> = blocks.as_array().unwrap().iter().map(|b| SegmentInput {
            id: format!("{name}-{}", b["id"].as_str().unwrap()),
            start_ms: b["startMs"].as_i64().unwrap(),
            end_ms: b["endMs"].as_i64().unwrap(),
            channel: Channel::System,
            speaker: None,
            language: None,
            text: b["text"].as_str().unwrap().into(),
        }).collect();
        for part in blocks.chunks(50) {
            let part = part.iter().map(|s| SegmentInput { id: s.id.clone(), speaker: None, language: None, text: s.text.clone(), ..*s }).collect();
            save_segments(&mut db, &record.id, part).unwrap();
        }
        ids.insert(name.clone(), record.id);
    }
    for case in data["cases"].as_array().unwrap() {
        let meeting = &ids[case["meeting"].as_str().unwrap()];
        let start = std::time::Instant::now();
        let (sources, _) = retrieve_with_focus(&mut db, meeting, case["question"].as_str().unwrap(), true, None, false, true).unwrap();
        println!("WB_CASE {}", json!({"id":case["id"],"us":start.elapsed().as_micros(),
            "sources":sources.iter().map(|s|s.id.clone()).collect::<Vec<_>>()}));
    }
}

#[test]
#[ignore = "requires staged multilingual model and ONNX Runtime"]
fn a_question_in_another_language_finds_its_turn() {
    let mut db = Connection::open_in_memory().unwrap();
    init(&mut db).unwrap();
    let record = create_meeting(&db, "Synthetic".into(), Profile::Meeting, None, None, TranscriptionLanguage::Auto).unwrap();
    let turns = [
        "We should rent the smaller warehouse near the harbour.",
        "The courier keeps losing parcels, so we will switch to another company in March.",
        "Nobody has tested the new badge reader yet.",
        "Lunch is booked for half past one.",
    ];
    let segments = turns.iter().enumerate().map(|(index, text)| SegmentInput {
        id: index.to_string(),
        start_ms: index as i64 * 60_000,
        end_ms: index as i64 * 60_000 + 5_000,
        channel: Channel::System,
        speaker: None,
        language: None,
        text: (*text).into(),
    }).collect();
    save_segments(&mut db, &record.id, segments).unwrap();
    let sources = retrieve(&mut db, &record.id, "¿Por qué cambiamos de mensajería?", true).unwrap();
    assert_eq!(sources[0].id, "1");
}
