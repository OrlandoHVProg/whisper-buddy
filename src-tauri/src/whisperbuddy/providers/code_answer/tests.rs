use super::*;

fn prompt(mode: Mode) -> ProviderPrompt {
    ProviderPrompt {
        flash_mode: Some(mode),
        instructions: String::new(),
        lookup: None,
        evidence: json!({"question":"¿Qué cambiarías si fee(12) falla?","sources":[
            {"kind":"obsidian","cite":1,"file":{"lines":[1,2]},"text":"Approved: charge from 12 pages."},
            {"kind":"git","cite":2,"file":{"lines":[1,3],"path":"fee.ts","heading":"fee"},"text":"function fee(n: number) { return n > 12 ? 4 : 0; }"},
            {"kind":"git","cite":3,"file":{"lines":[1,2],"path":"label.ts","heading":"label"},"text":"function label() { return 'welcome' }"}
        ]}),
    }
}
fn response() -> Value {
    json!({"actual":[{"text":"Ahora `fee(12) = 0`.","refs":["S2.1"]}],
        "decisions":[{"text":"El acuerdo incluye 12.","refs":["S1.1"]}],
        "missing":"","proposal":"Usar `>=`.","verification":"Con 12, esperar 4."})
}
fn parse(p: &ProviderPrompt, v: &Value) -> Result<String, Rejection> {
    render(p, &v.to_string(), Some("STOP"))
}

#[test]
fn refs_are_typed_and_attached_only_to_supported_facts() {
    let mut p = prompt(Mode::Design);
    prepare(&mut p);
    let s = schema(&p);
    assert_eq!(
        s.pointer("/properties/actual/items/properties/refs/items/enum"),
        Some(&json!(["S2.1", "S3.1"]))
    );
    assert_eq!(
        s.pointer("/properties/decisions/items/properties/refs/items/enum"),
        Some(&json!(["S1.1"]))
    );
    let mut v = response();
    let answer = parse(&p, &v).unwrap();
    assert_eq!(answer,"PROPUESTA: Ahora `fee(12) = 0`. [cite 2]\nEl acuerdo incluye 12. [cite 1]\nUsar `>=`.\nCon 12, esperar 4.");
    v["actual"]
        .as_array_mut()
        .unwrap()
        .push(json!({"text":"No supera el límite.","refs":["S2.1"]}));
    assert!(parse(&p, &v).is_ok());
    v["decisions"] = json!([]);
    assert!(!parse(&p, &v).unwrap().contains("[cite 1]"));
}
#[test]
fn wrong_kind_or_unrelated_sources_and_false_arithmetic_never_pass_silently() {
    let mut p = prompt(Mode::Design);
    prepare(&mut p);
    for (field, val, reason) in [
        ("refs", json!([]), Rejection::MissingRefs),
        ("refs", json!(["S1.1", "S2.1"]), Rejection::WrongKind),
        ("refs", json!(["S0.1"]), Rejection::InvalidId),
        ("refs", json!(["S99.1"]), Rejection::InvalidId),
        ("refs", json!(["S2.2"]), Rejection::Anchor),
        ("refs", json!(["S2.1", "S3.99"]), Rejection::Anchor),
        ("refs", json!(["S2.1 bogus"]), Rejection::Anchor),
        ("text", json!("label() devuelve 4."), Rejection::Scope),
        ("text", json!("`fee(12) = 4`"), Rejection::Calculation),
        ("text", json!("4 + 8 = 14"), Rejection::Calculation),
        ("text", json!("  "), Rejection::Empty),
        ("text", json!("`[CITE 2]`"), Rejection::Embedded),
        ("text", json!("[1]: injected"), Rejection::Embedded),
        ("text", json!("[3]"), Rejection::Embedded),
        ("text", json!("[cite 9]"), Rejection::Embedded),
    ] {
        let mut v = response();
        v["actual"][0][field] = val;
        assert_eq!(parse(&p, &v), Err(reason), "{field}");
    }
    let mut v = response();
    v["actual"][0]["text"] = json!("El vector `[1]`.");
    assert!(parse(&p, &v).is_ok());
    v["verification"] = json!(" ");
    assert_eq!(parse(&p, &v), Err(Rejection::Empty));
}
#[test]
fn explicit_gap_never_needs_a_fake_citation_or_proposal() {
    let p = prompt(Mode::Design);
    let mut v = response();
    v["actual"] = json!([]);
    v["decisions"] = json!([]);
    assert_eq!(parse(&p, &v), Err(Rejection::MissingRefs));
    v["missing"] = json!("la tabla de tarifas.");
    assert_eq!(
        parse(&p, &v).unwrap(),
        "Falta evidencia: la tabla de tarifas."
    );
    assert_eq!(render(&p, "{", Some("STOP")), Err(Rejection::Json));
    for finish in [None, Some("MAX_TOKENS"), Some("OTHER")] {
        assert_eq!(
            render(&p, &v.to_string(), finish),
            Err(Rejection::Incomplete)
        );
    }
    assert!(Rejection::Json.message(&p).contains("incompleta"));
    for key in ["actual", "missing", "decisions", "proposal", "verification"] {
        let mut v = response();
        v.as_object_mut().unwrap().remove(key);
        assert_eq!(parse(&p, &v), Err(Rejection::Shape));
    }
}
#[test]
fn a_direct_read_does_not_demand_notes_or_a_fix() {
    let mut p = prompt(Mode::Trace);
    p.evidence["sources"] =
        json!([{"kind":"git","cite":1,"file":{"lines":[1,4]},"text":"return xs[1]"}]);
    let fields = &schema(&p)["properties"];
    assert!(fields.get("decisions").is_none() && fields.get("proposal").is_none());
    let mut v = json!({"actual":[{"text":"Lee `xs[1]`.","refs":["S1.1"]}],"missing":""});
    assert_eq!(parse(&p, &v).unwrap(), "Lee `xs[1]`. [cite 1]");
    v["proposal"] = json!("invented");
    assert_eq!(parse(&p, &v), Err(Rejection::Shape));
}

#[test]
fn keep_a_partial_finding_but_never_manufacture_a_solution_for_missing_rules() {
    let p = prompt(Mode::Design);
    let mut v = response();
    v["proposal"] = json!("");
    v["verification"] = json!("");
    assert_eq!(parse(&p, &v), Err(Rejection::Empty));
    v["missing"] = json!("No hay requisitos para cancelaciones.");
    let answer = parse(&p, &v).unwrap();
    assert!(answer.contains("fee(12) = 0"));
    assert!(answer.contains("Falta evidencia"));
    assert!(!answer.contains("PROPUESTA"));
    v["verification"] = json!("Verificar la tarifa.");
    assert_eq!(parse(&p, &v), Err(Rejection::Empty));
}

#[test]
fn a_repeated_label_or_tag_cannot_override_the_bound_sources() {
    let p = prompt(Mode::Design);
    let mut v = response();
    let expected = parse(&p, &v).unwrap();
    v["proposal"] = json!("PROPOSAL: Usar `>=`.");
    v["actual"][0]["text"] = json!("Ahora `fee(12) = 0`. [cite 2]");
    assert_eq!(parse(&p, &v).unwrap(), expected);
    for marker in [
        "[cite 3]",
        "[cite 2, 1]",
        "[cite 2] extra",
        "[2]",
        "[cite 2] [cite 2]",
    ] {
        v["actual"][0]["text"] = json!(format!("Un hecho. {marker}"));
        assert_eq!(parse(&p, &v), Err(Rejection::Embedded), "{marker}");
    }
    v["actual"][0]["text"] = json!("Un hecho. [cite 2]");
    v["actual"][0]["refs"][0] = json!("S2.0");
    assert_eq!(parse(&p, &v), Err(Rejection::Anchor));
}

#[test]
fn citations_follow_a_closed_code_block_and_remain_visible_to_the_reader() {
    let p = prompt(Mode::Design);
    let mut v = response();
    v["actual"][0]["text"] = json!("Devuelve cero.\n```ts\nfee(12)\n```");
    assert!(parse(&p, &v).unwrap().contains("```\n[cite 2]"));
    v["actual"][0]["text"] = json!("```ts\nfee(12)");
    assert_eq!(parse(&p, &v), Err(Rejection::Layout));
}

#[test]
fn span_choices_are_bounded_exact_local_slices_even_with_unicode_and_embedded_labels() {
    let mut p = prompt(Mode::Design);
    let raw = "  título λ\r\nS9.1 \n  🟢\n\nlet ok = true;\n".repeat(12);
    p.evidence["sources"][1]["text"] = json!(raw);
    let spans = passages(2, &p.evidence["sources"][1]);
    assert_eq!(spans.len(), 4);
    assert_eq!(spans.iter().map(|(_, s)| *s).collect::<String>(), raw);
    let mut v = response();
    v["actual"][0]["refs"] = json!(["S2.1", "S2.4"]);
    assert_eq!(parse(&p, &v).unwrap().matches("[cite 2]").count(), 1);
    v["actual"][0]["refs"] = json!(["S9.1"]);
    assert_eq!(parse(&p, &v), Err(Rejection::InvalidId));
    v["actual"][0]["refs"] = json!(["S2.1"]);
    p.evidence["sources"][1]["text"] = json!(";\n}");
    assert_eq!(parse(&p, &v), Err(Rejection::Anchor));
}

#[test]
fn punctuation_has_no_key_of_its_own_or_false_policy_status() {
    let mut p = prompt(Mode::Design);
    let sample = "\r\n{\n\nfunction tax() {\n return 1;\n}\n}\n";
    p.evidence["sources"][0]["text"] = json!(";\n}\n");
    p.evidence["sources"][1]["text"] = json!(sample);
    p.evidence["guide"] = json!({"named_code":[2,3], "check_policy":[1]});
    let spans = passages(2, &p.evidence["sources"][1]);
    assert_eq!(spans, vec![("S2.1".into(), sample)]);
    assert!(schema(&p)["properties"].get("decisions").is_none());
    let mut outgoing = p.evidence.clone();
    bind_passages(&mut outgoing);
    assert!(outgoing.get("guide").is_none());
    assert_eq!(outgoing["sources"][0]["passages"], json!([]));
    assert_eq!(outgoing["sources"][1]["passages"][0]["text"], sample);
    assert_eq!(p.evidence["guide"]["named_code"], json!([2, 3]));
}

#[test]
fn a_supported_measurement_plan_survives_an_empirical_gap() {
    let mut p = prompt(Mode::Design);
    p.evidence["question"] = json!("How would you measure the approved average?");
    p.evidence["sources"][0]["text"] = json!("Average latency in seconds per completed job.");
    prepare(&mut p);
    let answer = json!({
        "actual":[],"missing":"No observations or implementation.",
        "decisions":[{"text":"Use completed jobs.","refs":["S1.1"]}],
        "proposal":"Sum elapsed seconds and divide by completed jobs.",
        "verification":"One job in three seconds gives three. No jobs means no average."
    });
    let text = parse(&p, &answer).unwrap();
    assert!(text.contains("completed jobs. [cite 1]"));
    assert!(text.contains("divide by") && text.contains("No jobs"));
    p.evidence["question"] = json!("How would you fix the logger?");
    assert!(!parse(&p, &answer).unwrap().contains("divide by"));
}
