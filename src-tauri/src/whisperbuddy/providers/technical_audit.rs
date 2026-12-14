//! Offline diagnostics for changes to Gemini technical answers. These are
//! sensitivity checks, not independent samples of model performance.
use super::*;
use code_answer::{
    compact::{local_preview, prepare, render, Preview},
    Rejection,
};
use flash_code::Mode;

// Keep the evidence fixed while varying a single word, then hold the
// question fixed and vary incidental context. Inspect the final JSON.
#[test]
#[ignore = "prints synthetic prompt sensitivity diagnostics"]
fn offline_technical_intent() {
    fn source(kind: SourceKind, id: &str, text: &str) -> Source {
        let mut s = transcript(id, text, 0);
        s.kind = kind;
        s.start_ms = None;
        s.speaker = None;
        s.status = None;
        s.local = Some(memory::LocalCitation {
            source_id: if id == "note" { "notes" } else { "repo" }.into(),
            label: id.into(),
            title: id.into(),
            path: if id == "note" {
                "rule.md".into()
            } else {
                format!("{id}.js").into()
            },
            heading: (id == "helper").then(|| "cost".into()),
            block: None,
            start_line: 1,
            end_line: 1,
            revision: "example".into(),
            commit: None,
            dirty: false,
        });
        s.citation_number = Some(if id == "code" { 1 } else { 2 });
        s
    }
    let code = source(SourceKind::Git, "code", "function cost(n) { return n+1; }");
    let note = source(SourceKind::Obsidian, "note", "Approved: double the input.");
    let other = source(
        SourceKind::Git,
        "other",
        "function buckets(x) { return Math.ceil(x/9); }",
    );
    for (name, question) in [
        (
            "limit",
            "Fix cost for a limit of 20 and show the corrected output.",
        ),
        (
            "estimate",
            "Fix cost for an estimate of 20 and show the corrected output.",
        ),
        (
            "limit_es",
            "Corrige cost para un límite de 20 y muestra el resultado corregido.",
        ),
        (
            "estimate_es",
            "Corrige cost para una estimación de 20 y muestra el resultado corregido.",
        ),
        (
            "test",
            "Write a regression test for cost with the expected result.",
        ),
        (
            "mixed",
            "Implement the approved rule in cost and write a regression test.",
        ),
        (
            "mixed_es",
            "Aplica la regla en cost proponiendo un cambio y verifica los resultados.",
        ),
        (
            "observed",
            "How would you measure the actual total cost last month from records?",
        ),
        (
            "rate",
            "How would you calculate the approved cost for 3 and 7?",
        ),
        (
            "fix",
            "How would you fix cost for 3 and 7 and calculate both results?",
        ),
    ] {
        for (context, sources) in [
            ("code", std::slice::from_ref(&code)),
            ("rule", &[code.clone(), note.clone()][..]),
            ("other", &[code.clone(), other.clone()][..]),
        ] {
            let (_, body, design) = verify_passage_contract(question, sources, None)
                .unwrap_or_else(|| panic!("{name} {context}: missing transport body"));
            let system = body["systemInstruction"]["parts"][0]["text"]
                .as_str()
                .unwrap();
            let task = if !design {
                "trace"
            } else if system.contains("Do not prescribe a patch") {
                "tests"
            } else if system.contains("reproducible procedure") {
                "measure"
            } else if system.contains("precise fix") {
                "patch"
            } else {
                "other"
            };
            match name {
                "test" => assert_eq!(task, "tests"),
                "observed" => assert_eq!(task, "measure"),
                "fix" | "mixed" | "mixed_es" | "estimate" | "limit" | "estimate_es"
                | "limit_es" => assert_eq!(task, "patch"),
                _ => {}
            }
            assert!(!system.contains("before rounding"));
            assert!(!system.contains("ENTIRE response"));
            if name == "fix" {
                assert!(system.contains("replacement expression"));
            }
            match task {
                "other" => panic!("unexpected contract for {name}"),
                _ => {}
            }
            eprintln!(
                "intent {name} {context}={task} round={} replay={}",
                system.contains("before rounding"),
                system.contains("replacement expression")
            );
        }
    }

    // A numeric list for a caller does not necessarily describe its callee.
    for (argument, expected) in [("n", "cost(3)"), ("n+2", "cost(5)"), ("n*2", "cost(6)")] {
        let caller = source(
            SourceKind::Git,
            "code",
            &format!("function bill(n) {{ return cost({argument}); }}"),
        );
        let helper = source(
            SourceKind::Git,
            "helper",
            "function cost(n) { return n+1; }",
        );
        let (_, body, _) = verify_passage_contract(
            "Trace bill for 3 and 7. Which arguments reach cost?",
            &[caller, helper],
            None,
        )
        .unwrap();
        let data: Value =
            serde_json::from_str(body["contents"][0]["parts"][0]["text"].as_str().unwrap())
                .unwrap();
        let hint = data["sources"][1]["input_series"][0]["call"]
            .as_str()
            .unwrap_or("absent");
        assert_eq!(hint, expected, "{argument}");
        eprintln!("argument {argument} expected={expected} hint={hint}");
    }
}

// Characterization, not a quality score. A rejected correct answer and an
// accepted contradiction are both important. Exercise the real preview and
// final renderer; never execute the sample code or contact a provider.
#[test]
#[ignore = "prints a synthetic diagnostic matrix"]
fn offline_technical_verification() {
    for (origin, question) in [
        (
            "checked_examples",
            "How would you fix fee(3) and fee(7) under the approved rule?",
        ),
        (
            "input_series",
            "How would you fix fee for 3 and 7 under the approved rule?",
        ),
    ] {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":question,"sources":[
                {"kind":"git","cite":1,"text":"function fee(t) { return t+1; }","file":{"path":"fee.js","heading":"fee"}},
                {"kind":"obsidian","cite":2,"text":"Approved: double the input.","file":{"path":"rule.md"}}
            ]}),
        };
        prepare(&mut p);
        assert_eq!(
            p.evidence["sources"][0][origin][0],
            json!({"call":"fee(3)","result":"4"})
        );
        assert!(local_preview(&p).is_some());
        let mut caught = 0;
        let mut total = 0;
        for (result, wrong) in [(4, false), (5, true)] {
            let forms = [
                ("equation", format!("`fee(3) = {result}` [cite 1].")),
                ("tight", format!("`fee(3)={result}` [cite 1].")),
                ("label_es", format!("Ahora `fee(3) = {result}` [cite 1].")),
                (
                    "label_en",
                    format!("Currently `fee(3) = {result}` [cite 1]."),
                ),
                ("prose", format!("`fee(3)` returns `{result}` [cite 1].")),
                (
                    "same_line",
                    format!("Currently `fee(3) = {result}` [cite 1]. Use `return t*2;` [cite 2]."),
                ),
                (
                    "paragraph",
                    format!(
                        "Actualmente `fee(3) = {result}` [cite 1].\n\nUsa `return t*2;` [cite 2]."
                    ),
                ),
                ("sum", format!("`3 + 1 = {result}` [cite 1].")),
            ];
            for (form, text) in forms {
                let preview = Preview::default().update(&p, &format!("{text} ")).is_some();
                let answer = render(&p, &text, Some("STOP"));
                let replay = answer.as_ref().is_ok_and(|s| s.contains("`4` → `6`"));
                let rejection = answer
                    .as_ref()
                    .err()
                    .map(|e| e.code())
                    .unwrap_or("accepted");
                eprintln!("verification {origin} {form} wrong={wrong} preview={preview} final={rejection} replay={replay}");
                if wrong {
                    assert!(!preview, "{origin} {form}");
                    assert_eq!(answer, Err(Rejection::Calculation), "{origin} {form}");
                    total += 1;
                    caught += usize::from(answer == Err(Rejection::Calculation));
                } else {
                    assert!(answer.is_ok(), "{form}");
                }
            }
        }
        eprintln!("contradictions {origin} detected={caught}/{total}");
        for valid in [
            "It is incorrect to claim `fee(3) = 5` [cite 1].",
            "Contraejemplo rechazado:\n`fee(3) = 5` [cite 1].",
            "After changing `return t*2;`, expect `fee(3) = 6` [cite 1, 2].",
        ] {
            assert!(render(&p, valid, Some("STOP")).is_ok());
        }
        for bad in ["Returns 4.", "Returns 4 [cite 2].", "Returns 4 [cite 9]."] {
            assert!(render(&p, bad, Some("STOP")).is_err());
        }
        assert!(render(&p, "Returns 4 [cite 1].", None).is_err());
    }
}
