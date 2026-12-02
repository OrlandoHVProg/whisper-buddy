use super::{local_technical_reply, prompt_test_meeting};
use crate::whisperbuddy::local_context::{Index, Kind, NewSource, Scope, SearchScope};
use std::path::{Path, PathBuf};

use super::super::{
    citation_indices, ollama_lookup_prompt, render_factual_lookup, ResponseLength, Source,
};

#[tokio::test]
#[ignore = "requires the synthetic local-context fixture and a loopback Ollama model"]
async fn real_ollama_cites_the_note_and_working_checkout() {
    let fixture = PathBuf::from(
        std::env::var_os("WB_MIXED_CONTEXT_FIXTURE").expect("set WB_MIXED_CONTEXT_FIXTURE"),
    );
    let index = Index::at(&fixture);
    let record = prompt_test_meeting();
    let scope = SearchScope {
        meeting_id: &record.id,
        profile: "meeting",
        project: None,
    };
    for (kind, path) in [
        (
            Kind::Obsidian,
            "Vault ficticio/Proyectos/Política de retención.md",
        ),
        (Kind::Git, "wb-aster-service"),
    ] {
        let source = index
            .add(NewSource {
                kind,
                path: fixture.join(path),
                scope: Scope::Meeting(record.id.clone()),
                allow_cloud: false,
            })
            .unwrap();
        index.refresh(&source.id).unwrap();
    }

    let question = "Según la nota y el checkout, ¿cuántos días está documentado conservar recibos y cuántos intentos configura retryInvoice en src/invoice.ts? Cita los dos datos por separado.";
    let hits = index.search(scope, question, false, 5).unwrap();
    assert!(index.search(scope, question, true, 5).unwrap().is_empty());
    let sources: Vec<Source> = hits.iter().cloned().map(Source::from).collect();
    let length = ResponseLength::Brief;
    let prompt = ollama_lookup_prompt(question, &sources, false)
        .expect("local note and code should route to factual evidence");
    let model = std::env::var("WB_TECHNICAL_OLLAMA_MODEL").unwrap_or_else(|_| "gemma3:4b".into());
    let selection = local_technical_reply(&model, &prompt, length).await;
    let answer = render_factual_lookup(&prompt, &selection.text, &sources, false);
    let mut cited_note = false;
    let mut cited_code = false;
    for number in citation_indices(&answer, hits.len()) {
        let hit = &hits[number - 1];
        let open = index.resolve(scope, &hit.id).unwrap();
        assert!(!open.changed);
        cited_note |= hit.kind == Kind::Obsidian && open.hit.text.contains("37 días");
        cited_code |= hit.relative_path == Path::new("src/invoice.ts")
            && (open.hit.start_line..=open.hit.end_line).contains(&1)
            && open.hit.text.contains("attempts: 3");
    }
    assert!(answer.contains("37") && answer.contains('3'));
    assert!(
        cited_note && cited_code,
        "the answer must cite both verified facts"
    );
}
