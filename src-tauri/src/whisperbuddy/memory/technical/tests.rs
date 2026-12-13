use super::{technical_context, Source, SourceKind};
use crate::whisperbuddy::local_context::{ContextHit, Kind};
use crate::whisperbuddy::memory::{blend_context, FocusTopic};
use serde_json::json;

fn source(kind: Kind, id: &str, path: &str, heading: &str, text: &str) -> Source {
    Source::from(ContextHit {
        id: id.into(),
        source_id: format!("{kind:?}"),
        kind,
        label: "synthetic-project".into(),
        title: "internal-title".into(),
        path: std::path::Path::new("/synthetic/root").join(path),
        relative_path: path.into(),
        heading: Some(heading.into()),
        block: None,
        start_line: 2,
        end_line: 5,
        revision: "internal-revision".into(),
        commit: None,
        dirty: false,
        text: text.into(),
        allow_cloud: true,
    })
}

fn turn() -> Source {
    let mut s = source(
        Kind::Obsidian,
        "turn",
        "unused",
        "Approved",
        "What applies?",
    );
    s.local = None;
    s.kind = SourceKind::Transcript;
    s
}

fn caller() -> Source {
    source(
        Kind::Git,
        "main",
        "src/publish.ts",
        "publish",
        "export function publish() { return sendNotice(); }",
    )
}

fn helper() -> Source {
    source(
        Kind::Git,
        "helper",
        "src/notice.ts",
        "sendNotice",
        "export function sendNotice() { return true; }",
    )
}

fn policy() -> Source {
    source(
        Kind::Obsidian,
        "policy",
        "acuerdos/avisos.md",
        "Entrega",
        "Se aprueba enviar el aviso al terminar con sendNotice.",
    )
}

#[test]
fn navigation_hints_use_current_positions_without_project_text() {
    let pending = source(
        Kind::Obsidian,
        "draft",
        "ideas.md",
        "Pending",
        "The earlier sendNotice reminder was not approved.",
    );
    let mut sources = vec![turn(), helper(), pending, caller(), policy()];
    let q = "¿Qué hace sendNotice al publicar?";
    let guide = technical_context(q, &sources).unwrap();
    assert_eq!(
        guide,
        json!({
            "named_code": [2], "check_calls": [[4,2]],
            "check_policy": [5], "check_proposals": [3]
        })
    );
    // The next query has fewer authorized excerpts. The relative positions
    // change and no previous hint is available to the model.
    sources.remove(1);
    sources.remove(1);
    assert_eq!(
        technical_context(q, &sources),
        Some(json!({"check_policy": [3]}))
    );
    sources.pop();
    assert_eq!(technical_context(q, &sources), None);
    assert_eq!(
        technical_context("How does publish.ts work?", &sources),
        Some(json!({"named_code":[2]}))
    );
    assert_eq!(technical_context("Policy?", &[policy()]), None);
}

#[test]
fn note_hints_require_the_same_subject_in_turn_code_and_note() {
    let routine = source(
        Kind::Git,
        "due",
        "src/orders.ts",
        "invoiceDue",
        "export function invoiceDue() { return 7; }",
    );
    let rule = source(
        Kind::Obsidian,
        "billing",
        "rules.md",
        "Approved",
        "The invoice is payable in 10 days.",
    );
    let draft = source(
        Kind::Obsidian,
        "draft",
        "propuestas/pagos.md",
        "Propuesta",
        "Pagar las facturas a los 15 días.",
    );
    let unrelated = source(
        Kind::Obsidian,
        "pending",
        "facturas/propuestas.md",
        "Pending",
        "Introduce a discount for customers.",
    );
    let sources = vec![routine, unrelated, rule, draft];
    let guide = technical_context(
        "¿Qué dicen el acuerdo y la propuesta sobre los plazos de las facturas de clientes?",
        &sources,
    );
    assert_eq!(
        guide,
        Some(json!({"check_policy": [3], "check_proposals": [4]}))
    );
    assert_eq!(
        technical_context("What is the approved discount for customers?", &sources),
        None
    );
    assert_eq!(technical_context("¿Qué indica el código?", &sources), None);
}

#[test]
fn unrelated_policies_do_not_distract_from_geometry_or_page_counts() {
    let policy = source(
        Kind::Obsidian,
        "policy",
        "acuerdos/shop.md",
        "Acuerdos del taller",
        "El taller no ha medido el abandono de clientes al cerrar la recogida.",
    );
    let pending = source(
        Kind::Obsidian,
        "draft",
        "propuestas/pendientes.md",
        "Pendiente",
        "Ampliar el horario del taller hasta las 18:00.",
    );
    let layout = source(
        Kind::Git,
        "layout",
        "taller/layout.ts",
        "columns",
        "export function columns(width: number) { return Math.floor(width / 20); }",
    );
    let query = "¿Cuántas piezas caben en una fila del taller si el ancho es 200?";
    assert_eq!(
        technical_context(query, &[layout, policy.clone(), pending]),
        None
    );
    let pages = source(
        Kind::Git,
        "pages",
        "src/pages.ts",
        "countPages",
        "export function countPages(pages: number) { return Math.ceil(pages / 2); }",
    );
    assert_eq!(
        technical_context("Can the workshop print fractional pages?", &[policy, pages]),
        Some(json!({"named_code":[2]}))
    );
}

#[test]
fn hints_never_resolve_an_ambiguous_or_unavailable_function() {
    let mut other = helper();
    other.local.as_mut().unwrap().source_id = "other-project".into();
    let mut stale = policy();
    stale.meeting_id = Some("previous".into());
    let mut cut = policy();
    cut.text = "x".repeat(1600) + "Approved.";
    assert_eq!(
        technical_context("Question", &[caller(), other, stale, cut]),
        None
    );
    let mut overload = helper();
    overload.local.as_mut().unwrap().path = "src/other.ts".into();
    assert_eq!(
        technical_context("Question", &[caller(), helper(), overload]),
        None
    );
    let mut example = caller();
    example.text = "// sendNotice() would be an alternative".into();
    assert_eq!(technical_context("Question", &[example, helper()]), None);
}

#[test]
fn focused_selection_reserves_code_and_notes_and_keeps_the_anchor() {
    let local = vec![caller(), helper(), caller(), helper(), policy()];
    let mut old = turn();
    old.meeting_id = Some("previous".into());
    let ids = |sources: &[Source]| sources.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    for previous in [vec![], vec![old.clone(), old.clone()]] {
        let short = blend_context(vec![turn()], local.clone(), previous.clone(), true);
        assert_eq!(ids(&short[short.len() - 3..]), ["main", "helper", "policy"]);
        let full = blend_context(vec![turn(); 5], local.clone(), previous, true);
        assert_eq!(full.len(), 8);
        assert_eq!(full[0].id, "turn");
        assert_eq!(full[7].id, "policy");
        assert!(full.iter().any(|s| s.id == "main"));
    }
    let manual = blend_context(vec![], local, vec![], false);
    assert_eq!(manual.len(), 5);
}

#[test]
fn selected_turn_can_follow_one_local_call_without_broadening_scope() {
    let topic = FocusTopic::from_turn("What does publish do?").unwrap();
    let mut next = helper();
    next.text = "export function sendNotice() { return dispatch(); }".into();
    let deeper = source(
        Kind::Git,
        "deeper",
        "src/mail.ts",
        "dispatch",
        "export function dispatch() { return true; }",
    );
    let mut denied = next.clone();
    denied.id = "different".into();
    denied.local.as_mut().unwrap().source_id = "other-project".into();
    let note = source(
        Kind::Obsidian,
        "manual",
        "workflow.md",
        "Release",
        "Approved publish conditions.",
    );
    assert!(!topic.matches(&next));
    let mut sources = vec![next, denied.clone(), note, caller(), deeper];
    topic.retain_related(&mut sources);
    assert_eq!(
        sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["manual", "main", "helper"]
    );
    assert_eq!(
        technical_context("publish", &sources).unwrap()["check_calls"],
        json!([[2, 3]])
    );

    let mut sources = vec![caller(), denied];
    topic.retain_related(&mut sources);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, "main");
}
