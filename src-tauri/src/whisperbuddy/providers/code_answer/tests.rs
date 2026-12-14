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
        "missing":"","goal":"Conservar el importe por encima del umbral.","proposal":"Usar `>=`.","verification":"Con 12, esperar 4."})
}
fn parse(p: &ProviderPrompt, v: &Value) -> Result<String, Rejection> {
    render(p, &v.to_string(), Some("STOP"))
}

#[test]
fn trace_before_fixes_and_keep_notes_in_scope() {
    let mut p = prompt(Mode::Design);
    prepare(&mut p);
    assert!(p
        .instructions
        .contains("Trace Git with bugs before rules or fixes"));
    assert!(p.instructions.contains("Drafts never bind"));
    assert!(p.instructions.contains("Imports alone prove nothing"));
    let sc = schema(&p);
    assert!(sc["properties"]["actual"]["description"]
        .as_str()
        .unwrap()
        .contains("original outputs"));
    assert!(sc["properties"]["verification"]["description"]
        .as_str()
        .unwrap()
        .contains("corrected results only"));
    p.flash_mode = Some(Mode::Trace);
    p.evidence["question"] = json!("What does fee(12) return?");
    prepare(&mut p);
    assert!(p.instructions.contains("code alone omit decisions"));
    let mut trace = json!({"actual":[{"fact":"It returns zero.","refs":["S2.1"]}]});
    assert!(!schema(&p)["required"]
        .as_array()
        .unwrap()
        .contains(&json!("decisions")));
    assert!(parse(&p, &trace).is_ok());
    trace["decisions"] = json!([{"fact":"A rule","refs":["S2.1"],"outcomes":"4"}]);
    assert_eq!(parse(&p, &trace), Err(Rejection::WrongKind));
    trace.as_object_mut().unwrap().remove("decisions");
    p.evidence["question"] = json!("¿Cuánto devuelve fee(12) según el acuerdo aprobado?");
    prepare(&mut p);
    assert!(p.instructions.contains("Apply each rule separately"));
    assert!(schema(&p)["required"]
        .as_array()
        .unwrap()
        .contains(&json!("decisions")));
    assert_eq!(parse(&p, &trace), Err(Rejection::Shape));
}

#[test]
fn empty_gap_labels_do_not_hide_limits_or_replace_code_evidence() {
    let p = prompt(Mode::Design);
    let mut v = response();
    for msg in [
        "No missing evidence.",
        "  NONE ",
        "N/A",
        "No falta información.",
    ] {
        v["missing"] = json!(msg);
        assert_eq!(parse(&p, &v), parse(&p, &response()));
    }
    v["missing"] = json!("No falta información de tarifas. Falta el registro de cobros.");
    assert!(parse(&p, &v).unwrap().contains("Falta el registro"));
    v["actual"] = json!([]);
    v["missing"] = json!("No missing evidence.");
    assert_eq!(parse(&p, &v), Err(Rejection::MissingRefs));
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
    assert_eq!(answer,"PROPUESTA: Ahora `fee(12) = 0`. [cite 2]\nEl acuerdo incluye 12. [cite 1]\nConservar el importe por encima del umbral.\nUsar `>=`.\nCon 12, esperar 4.");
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
    for key in ["actual", "decisions", "goal", "proposal", "verification"] {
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
    v["goal"] = json!("");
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
        "goal":"Exclude unfinished jobs.",
        "proposal":"Sum elapsed seconds and divide by completed jobs.",
        "verification":"One job in three seconds gives three. No jobs means no average."
    });
    let text = parse(&p, &answer).unwrap();
    assert!(text.contains("completed jobs. [cite 1]"));
    assert!(text.contains("divide by") && text.contains("No jobs"));
    p.evidence["question"] = json!("How would you fix the logger?");
    assert!(!parse(&p, &answer).unwrap().contains("divide by"));
}

#[test]
fn raw_numeric_groups_are_still_rejected_even_when_their_numbers_look_like_data() {
    let p = prompt(Mode::Design);
    let mut v = response();
    for text in [
        "Input [2, 3].",
        "Lista [8, 8, 0].",
        "[0, 40] y [40, 0].",
        "Resultado [500,600].",
    ] {
        v["actual"][0]["text"] = json!(text);
        let reason = parse(&p, &v).unwrap_err();
        assert_eq!(reason, Rejection::InlineNumericGroup, "{text}");
        assert_eq!(reason.code(), "inline_numeric_group");
    }
    for field in ["missing", "goal", "proposal", "verification", "witness"] {
        let mut v = response();
        v[field] = json!("Valores [4, 5].");
        assert_eq!(parse(&p, &v), Err(Rejection::InlineNumericGroup), "{field}");
    }
    let mut v = response();
    v["decisions"][0]["text"] = json!("Valores [4, 5].");
    assert_eq!(parse(&p, &v), Err(Rejection::InlineNumericGroup));
}

#[test]
fn mixed_or_tagged_references_keep_the_generic_diagnostic() {
    let p = prompt(Mode::Design);
    let mut v = response();
    for text in [
        "Valor [2].",
        "Valores [2] y [3].",
        "Values [4, 5] [2].",
        "Values [4, 5] [cite 99].",
        "Values [4, 5] [CiTe X].",
        "Values [4, 5] [cite 2, 1]",
        "Values [4, 5] and `xs[1]`.",
        "Values `[4, 5]` [3].",
        "PROPUESTA: [4, 5].",
    ] {
        v["actual"][0]["text"] = json!(text);
        let reason = parse(&p, &v).unwrap_err();
        assert_eq!(reason, Rejection::Embedded, "{text}");
        assert_eq!(reason.code(), "inline_reference");
    }
    v["actual"][0]["text"] = json!("Values `[4, 5]`. [cite 2]");
    let shown = parse(&p, &v).unwrap();
    assert!(shown.contains("Values `[4, 5]`. [cite 2]"));
    assert_eq!(shown.matches("[cite 2]").count(), 1);
    v["actual"][0]["refs"] = json!(["S99.1"]);
    assert_eq!(parse(&p, &v), Err(Rejection::InvalidId));
}

#[test]
fn comparison_cites_the_rule_and_its_application_together() {
    let mut p = prompt(Mode::Trace);
    p.evidence["question"] =
        json!("¿Son iguales las tarifas del código y del acuerdo para 11 y 12?");
    prepare(&mut p);
    let sc = schema(&p);
    assert_eq!(
        sc["properties"]["decisions"]["items"]["required"],
        json!(["fact", "outcomes", "refs"])
    );
    let mut reply = json!({
        "actual":[{"refs":["S2.1"],"text":"11 y 12 dan cero."}],
        "decisions":[{"refs":["S1.1"],"text":"Se cobra desde 12.","outcomes":"11 sin cargo, 12 con cargo."}],
        "missing":""
    });
    let text = parse(&p, &reply).unwrap();
    assert!(text.contains("Se cobra desde 12. 11 sin cargo, 12 con cargo. [cite 1]"));
    reply["decisions"][0]["outcomes"] = json!("Ajeno [cite 2]");
    assert_eq!(parse(&p, &reply), Err(Rejection::Embedded));
    reply["decisions"][0]
        .as_object_mut()
        .unwrap()
        .remove("outcomes");
    assert_eq!(parse(&p, &reply), Err(Rejection::Shape));
    reply["decisions"] = json!([]);
    reply["actual"][0]["outcomes"] = json!("No cabe.");
    assert_eq!(parse(&p, &reply), Err(Rejection::Shape));
}

#[test]
fn outgoing_dependency_hints_only_target_visible_code_passages() {
    let mut p = prompt(Mode::Design);
    p.evidence["sources"][1]["text"] = json!("function title() { return label().trim() }");
    p.evidence["sources"][2]["text"] =
        json!("// Heading\n// Public\n// docs\nfunction label() { return 'welcome' }");
    p.evidence["sources"].as_array_mut().unwrap().push(json!({
        "kind":"git", "cite":4, "text":"import { label } from './label';\n",
        "file":{"path":"title.ts","lines":[1,1]}
    }));
    p.evidence["guide"] =
        json!({"check_calls":[[2,3],[2,3],[2,1],[2,0],[2,2],[9,3],[2,8],[3,2],["2",3]]});
    let mut outgoing = p.evidence.clone();
    bind_passages(&mut outgoing);
    let sources = &outgoing["sources"];
    assert_eq!(sources[1]["check_helper_definitions"], json!(["S3.1"]));
    assert_eq!(sources[2]["passages"][0]["key"], "S3.1");
    assert_eq!(sources[3]["imports_only"], true);
    assert!(sources[2].get("check_helper_definitions").is_none());
    assert!(sources[0].get("check_helper_definitions").is_none());
    assert!(sources[1].get("imports_only").is_none());
    assert!(outgoing.get("guide").is_none());
    assert!(p.evidence["sources"][1]
        .get("check_helper_definitions")
        .is_none());
    assert!(imports_only("from .ui import format_label\nimport re"));
    assert!(!imports_only("import x; run()"));
    assert!(!imports_only("import x\nrun()"));
    assert!(!imports_only(" "));
    p.evidence["sources"][2]["cite"] = json!(2);
    assert!(helper_candidates(&p.evidence).is_empty());
}

#[test]
fn short_bodies_are_whole_and_evidence_gaps_are_conditional() {
    let mut p = prompt(Mode::Design);
    let code = "function keep(name) {\n if (!name) {\n  return false;\n }\n return true;\n}\n";
    p.evidence["sources"][1]["text"] = json!(code);
    let contract = schema(&p);
    assert_eq!(
        passages(2, &p.evidence["sources"][1]),
        vec![("S2.1".into(), code)]
    );
    assert!(!contract["required"]
        .as_array()
        .unwrap()
        .contains(&json!("missing")));
    let mut v = response();
    v.as_object_mut().unwrap().remove("missing");
    v["actual"] = json!([{"fact":"Devuelve false para el nombre vacío.","refs":["S2.1"]}]);
    assert!(parse(&p, &v).unwrap().contains("nombre vacío. [cite 2]"));
    v["actual"][0]["refs"] = json!(["S2.2"]);
    assert_eq!(parse(&p, &v), Err(Rejection::Anchor));
    v["actual"] = json!([]);
    assert_eq!(parse(&p, &v), Err(Rejection::MissingRefs));
}

#[test]
fn empirical_methods_need_filtering_criteria_without_fabricated_observations() {
    for q in [
        "¿Cómo podríamos calcular los indicadores de calidad con telemetría?",
        "How would you derive the service indicator from production records?",
    ] {
        let mut p = prompt(Mode::Design);
        p.evidence["question"] = json!(q);
        prepare(&mut p);
        assert!(flash_code::measurement(&p), "{q}");
        assert!(p.instructions.contains("observations"));
        let sc = schema(&p);
        assert!(sc["required"]
            .as_array()
            .unwrap()
            .contains(&json!("missing")));
        assert!(!sc["required"]
            .as_array()
            .unwrap()
            .contains(&json!("witness")));
        assert!(sc["properties"]["missing"]["description"]
            .as_str()
            .unwrap()
            .contains("observations"));
        assert!(!p.instructions.contains("Example only"));
        assert!(schema(&p)["properties"]["proposal"]["description"]
            .as_str()
            .unwrap()
            .contains("filters"));
    }
}

#[test]
fn acceptance_precedes_the_change_and_an_extra_test_never_replaces_replay() {
    let p = prompt(Mode::Design);
    let sc = schema(&p);
    let keys = sc["required"].as_array().unwrap();
    assert!(keys.contains(&json!("goal")) && !keys.contains(&json!("witness")));
    assert!(sc["properties"].get("witness").is_none());
    let mut v = response();
    let main = parse(&p, &v).unwrap();
    v["witness"] = json!("Con 11, esperar 0.");
    assert_eq!(
        parse(&p, &v).unwrap(),
        format!("{main}\nCon 11, esperar 0.")
    );
    for field in ["goal", "witness"] {
        for (text, reason) in [
            ("Condición. [cite 1]", Rejection::Embedded),
            ("4 + 8 = 14", Rejection::Calculation),
            ("~~~ts", Rejection::Layout),
        ] {
            let mut bad = v.clone();
            bad[field] = json!(text);
            assert_eq!(parse(&p, &bad), Err(reason), "{field}");
        }
    }
    for field in ["goal", "verification"] {
        let mut bad = v.clone();
        bad[field] = json!("");
        assert_eq!(parse(&p, &bad), Err(Rejection::Empty));
    }
}

#[test]
fn test_plans_and_traces_reject_design_fields() {
    for mode in [Mode::Trace, Mode::Design] {
        let mut p = prompt(mode);
        p.evidence["question"] = json!("Escribe una prueba de regresión para el comparador.");
        let fields = &schema(&p)["properties"];
        assert!(fields.get("goal").is_none() && fields.get("witness").is_none());
        let mut v = response();
        v.as_object_mut().unwrap().remove("goal");
        if mode == Mode::Trace {
            v.as_object_mut().unwrap().remove("proposal");
            v.as_object_mut().unwrap().remove("verification");
            v["decisions"] = json!([]);
        }
        assert!(parse(&p, &v).is_ok());
        for field in ["goal", "witness"] {
            let mut bad = v.clone();
            bad[field] = json!("Extra");
            assert_eq!(parse(&p, &bad), Err(Rejection::Shape));
        }
    }
}

#[test]
fn quote_only_numeric_subscripts_attested_in_the_claims_own_code() {
    let mut p = prompt(Mode::Trace);
    p.evidence["sources"] = json!([
        {"kind":"git","cite":1,"text":"function head(xs) { return xs[i % count]; }"},
        {"kind":"git","cite":2,"text":"function helper(ys) { return ys[0]; }"}
    ]);
    let check = |text| parse(&p, &json!({"actual":[{"fact":text,"refs":["S1.1"]}]}));
    assert_eq!(
        check("Leer xs[1] y xs[0].").unwrap(),
        "Leer `xs[1]` y `xs[0]`. [cite 1]"
    );
    assert_eq!(check("Leer `xs[1]`.").unwrap(), "Leer `xs[1]`. [cite 1]");
    for raw in [
        "xs [1]",
        "ys[1]",
        "s[1]",
        "other.xs[1]",
        "xs[1,2]",
        "xs[1] [9]",
        "xs[1] [cite 9]",
        "xs[1] `other`",
        "xs[1]\n[2]",
    ] {
        assert!(check(raw).is_err(), "{raw}");
    }
    for raw in ["xs[1](url)", "xs[1][2]"] {
        assert!(quote_subscripts(raw, &["xs[i]"]).is_none());
    }
    let mut long = vec!["const seq = 0;"; 16];
    long[15] = "return seq[i];";
    p.evidence["sources"][0]["text"] = json!(long.join("\n"));
    let v = json!({"actual":[{"fact":"seq[4]","refs":["S1.1"]}]});
    assert_eq!(parse(&p, &v), Err(Rejection::Embedded));
}
