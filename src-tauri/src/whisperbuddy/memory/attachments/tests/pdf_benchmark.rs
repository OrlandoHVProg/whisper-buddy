//! Optional offline benchmark. Only synthetic PDF files belong here.
use super::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore = "requires generated PDF fixtures on macOS, see docs/pdf-retrieval.md"]
fn pdf_interview_benchmark() {
    let roots = std::env::var_os("WB_PDF_FIXTURES").unwrap();
    for (index, dir) in std::env::split_paths(&roots).enumerate() {
        println!("WB_DATASET {index}");
        benchmark_dataset(dir);
    }
}

fn benchmark_dataset(dir: PathBuf) {
    let data: Value =
        serde_json::from_slice(&std::fs::read(dir.join("set.json")).unwrap()).unwrap();
    let mut db = database();
    let interview = session(&db, Profile::Interview);
    for entry in data["documents"].as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        assert_eq!(std::path::Path::new(name).file_name().unwrap(), name);
        let path = dir.join(name);
        let start = Instant::now();
        // Long documents can be given as text only.
        let pages = if path.exists() {
            let pages = tauri::async_runtime::block_on(
                crate::whisperbuddy::integrations::wb_pdf_pages(path.to_str().unwrap().into()),
            );
            serde_json::to_value(pages.unwrap()).unwrap()
        } else {
            entry["pages"].as_array().unwrap().iter().enumerate()
                .map(|(i, text)| json!({"page":i + 1,"text":text,"ocr":false})).collect()
        };
        let pages: Vec<Page> = serde_json::from_value(pages).unwrap();
        println!(
            "WB_PAGES {}",
            json!({"file":name,"pages":pages,"us":start.elapsed().as_micros()})
        );
        let doc = memory::add_document(
            &mut db,
            Some(interview.id.clone()),
            None,
            name.into(),
            pages,
            None,
        )
        .unwrap();
        set_consent(&db, &interview.id, &doc.id, true).unwrap();
    }
    let start = Instant::now();
    let pieces = memory::pdf_search::meanings_to_prepare(&db, &interview).unwrap();
    pieces.iter().for_each(|piece| memory::pdf_search::encoder::prepare(piece));
    println!("WB_PREPARED {} {:?}", pieces.len(), start.elapsed());
    for case in data["cases"].as_array().unwrap() {
        let q = case["question"].as_str().unwrap();
        for focused in [false, true] {
            if focused {
                memory::save_segments(
                    &mut db,
                    &interview.id,
                    vec![memory::SegmentInput {
                        id: "selected".into(),
                        start_ms: 2000,
                        end_ms: 3100,
                        channel: memory::Channel::System,
                        speaker: None,
                        language: None,
                        text: q.into(),
                    }],
                )
                .unwrap();
            }
            let start = Instant::now();
            let (sources, _) = memory::retrieve_with_focus(
                &mut db,
                &interview.id,
                if focused { "" } else { q },
                true,
                focused.then_some("selected"),
                false,
                true,
            )
            .unwrap();
            let elapsed = start.elapsed().as_micros();
            let shown = |sources: &[memory::Source]| sources.iter().filter(|s|s.kind==SourceKind::Pdf).map(|s|json!({
                "name":s.document_name,"page":s.page,"text":s.text
            })).collect::<Vec<_>>();
            let pages = shown(&sources);
            let start = Instant::now();
            let found = sources.iter().filter(|s| s.kind == SourceKind::Pdf).cloned().collect();
            let complete = {
                let tx = db.transaction().unwrap();
                shown(&memory::pdf_search::complete(&tx, &interview, q, true, found, memory::MOST_CHARS).unwrap())
            };
            let complete_us = start.elapsed().as_micros();
            println!(
                "WB_CASE {}",
                json!({"id":case["id"],"focused":focused,"us":elapsed,"hits":pages,"complete":complete,"complete_us":complete_us})
            );
            if focused {
                db.execute("DELETE FROM segments WHERE meeting_id=?1", [&interview.id])
                    .unwrap();
            }
        }
    }
}
