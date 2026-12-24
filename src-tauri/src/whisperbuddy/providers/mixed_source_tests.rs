use super::{local_technical_reply, prompt_test_meeting};
use crate::whisperbuddy::local_context::{Index, Kind, NewSource, Scope, SearchScope};
use std::path::{Path, PathBuf};

use super::super::{
    citation_indices, ollama_lookup_prompt, render_factual_lookup, ResponseLength, Source,
};

#[test]
fn local_evidence_survives_a_full_turn_and_previous_session() {
    use super::super::{
        factual_lookup_prompt, memory, response_model, response_prompt_for, PromptTarget,
        Provider, SourceKind,
    };
    use super::transcript;
    use crate::whisperbuddy::local_context::ContextHit;

    let turns = vec![
        transcript("selected", "¿Qué garantizan los reintentos de facturas?", 40_000),
        transcript("one", "Contrastemos la política y el código.", 32_000),
        transcript("two", "¿Qué pasa si no llega la respuesta?", 22_000),
        transcript("three", "Queremos revisar los fallos.", 18_000),
        transcript("four", "Empecemos por las facturas.", 11_000),
    ];
    let previous = ["earlier", "older"].map(|id| {
        let mut source = transcript(id, "We discussed five retries.", 2_000);
        source.meeting_id = Some("previous".into());
        source.meeting_title = Some("Earlier planning".into());
        source
    });
    let local = |kind, id: &str, path: &str, text: &str| Source::from(ContextHit {
        id: id.into(),
        source_id: format!("{kind:?}"),
        kind,
        label: "Fictitious project".into(),
        title: path.into(),
        text: text.into(),
        path: Path::new("/synthetic/root").join(path),
        relative_path: path.into(),
        heading: None,
        block: None,
        start_line: 2,
        end_line: 4,
        revision: format!("revision-{id}"),
        commit: None,
        dirty: kind == Kind::Git,
        allow_cloud: true,
    });
    let note = local(Kind::Obsidian, "policy", "Notas/Facturas.md", "El contrato exige cinco intentos.");
    let code = local(Kind::Git, "code", "src/invoice.ts", "retryInvoice({ attempts: 3 });");
    let question = "According to the policy and checkout, how many invoice attempts are documented and how many implemented?";
    for (first, second) in [(&code, &note), (&note, &code)] {
        let mut lower_ranked = first.clone();
        lower_ranked.id = "secondary".into();
        lower_ranked.text = "More retry details.".into();
        let sources = memory::blend_context(
            turns.clone(),
            vec![first.clone(), lower_ranked, second.clone()],
            previous.to_vec(),
            true,
        );
        assert!(sources.len() <= 8);
        assert_eq!(sources[0].id, "selected");
        assert!(sources.iter().any(|source| source.meeting_id.as_deref() == Some("previous")));
        for provider in [Provider::Ollama, Provider::GeminiFlash, Provider::GeminiLive] {
            let model = response_model(provider, None).unwrap();
            let prompt = factual_lookup_prompt(provider, &model, question, &sources, false)
                .unwrap_or_else(|| response_prompt_for(question, &prompt_test_meeting(), &sources,
                    PromptTarget::QuestionInTurn { include_following: true }));
            let (field, citation) = if prompt.lookup.is_some() {
                ("source_passages", "number")
            } else {
                ("sources", "cite")
            };
            let passages = prompt.evidence[field].as_array().unwrap();
            let mut numbers = Vec::new();
            for source in [&code, &note] {
                let passage = passages.iter().find(|p| p["text"] == source.text)
                    .expect("both the contract and implementation must reach the provider");
                let number = passage[citation].as_u64().unwrap() as usize;
                numbers.push(number);
                assert_eq!(sources[number - 1].id, source.id);
                if prompt.lookup.is_none() {
                    assert_eq!(passage["file"]["working_tree_changed"], source.kind == SourceKind::Git);
                }
            }
            if prompt.lookup.is_some() {
                let selection = serde_json::json!({"sources":numbers}).to_string();
                let answer = render_factual_lookup(&prompt, &selection, &sources, false);
                assert!(answer.contains("cinco intentos") && answer.contains("attempts: 3"));
                assert_eq!(citation_indices(&answer, sources.len()), numbers);
            }
            assert!(!prompt.evidence.to_string().contains("/synthetic/root"));
        }
    }
}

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
                whole_files: false,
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
