use super::{technical_context, Source, SourceKind};
use crate::whisperbuddy::providers::select_technical_sources;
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

#[test]
fn manual_selection_prioritizes_the_named_operation_and_its_dependency() {
    let extra = source(
        Kind::Git,
        "timer",
        "src/timer.ts",
        "timer",
        "export function timer(wait: number) { return wait; }",
    );
    let noise = source(
        Kind::Obsidian,
        "calendar",
        "calendar.md",
        "Approved",
        "Store calendar reminders in local time.",
    );
    let mut list = vec![extra, noise, helper(), caller()];
    let question = "Which call does publish.ts make when publishing a notice?";
    select_technical_sources(question, &mut list);
    let ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
    // No note is tied to this code, so the one found stays last in the list.
    assert_eq!(ids, ["main", "helper", "timer", "calendar"]);
    assert_eq!(
        technical_context(question, &list).unwrap()["check_calls"],
        json!([[1, 2]])
    );
}

#[test]
fn draft_in_decisions_directory_does_not_count_as_approved() {
    let draft = source(
        Kind::Obsidian,
        "draft",
        "decisions/plans.md",
        "Borrador",
        "Se propone integrar sendNotice con el calendario.",
    );
    let unknown = source(
        Kind::Obsidian,
        "unknown",
        "faq.md",
        "API",
        "El método sendNotice publica un aviso.",
    );
    let mut list = vec![caller(), unknown, helper(), draft, policy()];
    let question = "¿Qué se aprobó sobre sendNotice y qué propone el borrador?";
    select_technical_sources(question, &mut list);
    let guide = technical_context(question, &list).unwrap();
    assert_eq!(list[0].id, "helper");
    for (key, id) in [
        ("check_policy", "policy"),
        ("check_proposals", "draft"),
        ("check_related", "unknown"),
    ] {
        assert_eq!(guide[key].as_array().unwrap().len(), 1);
        let ordinal = guide[key][0].as_u64().unwrap() as usize;
        assert_eq!(list[ordinal - 1].id, id);
    }
}

#[test]
fn cross_language_operation_selects_code_before_a_matching_project_name() {
    let queue = source(
        Kind::Git,
        "queue",
        "queue.ts",
        "mergeQueues",
        "export function mergeQueues(a: Row[], b: Row[]) { return a.concat(b); }",
    );
    let other = source(
        Kind::Git,
        "area",
        "region.ts",
        "project",
        "export function project() { return 'central'; }",
    );
    let agreement = source(
        Kind::Obsidian,
        "order",
        "decisions/queue.md",
        "Approved",
        "Preserve the relative order on merge.",
    );
    let mut list = vec![other, agreement, queue];
    let question = "¿Qué hacemos al fusionar las colas del proyecto?";
    select_technical_sources(question, &mut list);
    assert_eq!(list[0].id, "queue");
    assert_eq!(
        technical_context(question, &list).unwrap()["check_policy"],
        json!([2])
    );
}

#[test]
fn manual_selection_does_not_reorder_mixed_old_or_numbered_context() {
    let mut numbered = caller();
    numbered.citation_number = Some(3);
    let mut old = caller();
    old.meeting_id = Some("old".into());
    for first in [old, numbered, turn()] {
        let mut list = vec![first, helper()];
        select_technical_sources("What does sendNotice return?", &mut list);
        assert_eq!(list[1].id, "helper");
    }
}

#[test]
fn same_range_different_text_or_grant_stays_citable() {
    let a = caller();
    let mut b = a.clone();
    b.text = "return 10;".into();
    let mut c = a.clone();
    c.local.as_mut().unwrap().source_id = "another".into();
    let mut list = vec![a.clone(), b, c, a];
    select_technical_sources("What does publish() do?", &mut list);
    assert_eq!(list.len(), 3);
}

#[test]
fn a_note_is_left_out_on_request_or_for_a_better_one_never_for_the_wording() {
    let select = |q: &str, exclude: bool, extra: Vec<Source>| {
        let mut rows = vec![helper(), policy()];
        rows.extend(extra);
        super::select_technical_sources(q, &mut rows, exclude);
        rows.into_iter().map(|s| s.id).collect::<Vec<_>>()
    };
    let note = policy().id;
    for q in [
        "What does sendNotice return today?",
        "¿Qué devuelve sendNotice ahora?",
        "¿Qué devuelve hoy sendNotice y dónde discrepa del protocolo vigente?",
        "What does sendNotice return today and how would you change it?",
    ] {
        assert!(select(q, false, vec![]).contains(&note), "{q}");
        assert!(!select(q, true, vec![]).contains(&note), "{q}");
    }
    let linked = source(Kind::Obsidian, "linked", "send.md", "sendNotice", "sendNotice waits for approval.");
    let unrelated = source(Kind::Obsidian, "unrelated", "garden.md", "Garden", "Water the beds at dawn.");
    let ids = select("What does sendNotice return today?", false, vec![linked, unrelated]);
    assert!(ids.contains(&"linked".to_string()) && !ids.contains(&"unrelated".to_string()), "{ids:?}");
    // Also when the search found nothing but notes.
    let mut notes = vec![policy()];
    super::select_technical_sources("What does sendNotice return? Ignore the notes.", &mut notes, true);
    assert!(notes.is_empty());
}

#[test]
fn prioritize_the_function_using_a_matched_type_without_losing_its_fields() {
    let model = source(
        Kind::Git,
        "type",
        "src/rentals.ts",
        "Rental",
        "type Rental = { deposit: number; premium: boolean; cycle: number; rentals: number }",
    );
    let body = source(
        Kind::Git,
        "body",
        "src/rentals.ts",
        "fee",
        "export function fee(r: Rental) { return r.premium ? 0 : r.deposit; }",
    );
    let other = source(
        Kind::Git,
        "elsewhere",
        "src/reports.ts",
        "report",
        "export function report(r: Rental) { return r.cycle; }",
    );
    let mut list = vec![model, other, body];
    select_technical_sources(
        "What happens to the deposit for a premium Rental during the current cycle?",
        &mut list,
    );
    assert_eq!(list[0].id, "body");
    assert_eq!(list[1].id, "type");
    assert_eq!(list[2].id, "elsewhere");
}

#[test]
fn strong_topic_match_keeps_helpers_and_constants_but_skips_unrelated_files() {
    let caller = source(
        Kind::Git, "caller", "src/vouchers.ts", "eligibleVoucher",
        "export function eligibleVoucher(voucher: Voucher, premium: boolean) { return premium && count(voucher) >= MINIMUM; }",
    );
    let helper = source(
        Kind::Git,
        "count",
        "src/helpers.ts",
        "count",
        "export function count(item: Item) { return item.total; }",
    );
    let constant = source(
        Kind::Git,
        "bound",
        "src/limits.ts",
        "MINIMUM",
        "export const MINIMUM = 4;",
    );
    let noise = source(
        Kind::Git,
        "noise",
        "src/calendar.ts",
        "days",
        "export function days(date: Date) { return date.getDay(); }",
    );
    let mut list = vec![noise, helper, constant, caller];
    select_technical_sources(
        "What does eligibleVoucher return for a premium voucher with a count of six?",
        &mut list,
    );
    assert_eq!(
        list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["caller", "count", "bound"]
    );
}

#[test]
fn cases_named_after_the_code_and_imported_contracts_stay_available() {
    let code = |id: &str, name: &str, text: &str| source(Kind::Git, id, &format!("src/{id}.ts"), name, text);
    let mut list = vec![
        code("refund", "refundFor", "export function refundFor(desk: Desk, days: number) { return desk.open && days < 3 ? 20 : 0; }"),
        code("refundCases", "refundCases", "export function refundCases() { return [{ days: 1, expected: 20 }]; }"),
        code("counter", "createDesk", "export interface Desk { open: boolean }\nexport function createDesk() { return { open: true }; }"),
        code("lamps", "dimLamps", "export function dimLamps() { return 0; }"),
        source(Kind::Git, "twin", "garden/refund.ts", "waterBeds", "export function waterBeds() { return 0; }"),
    ];
    select_technical_sources("Which cases does refundFor return a refund for after two days?", &mut list);
    let ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
    assert!(ids.contains(&"refundCases") && ids.contains(&"counter"), "{ids:?}");
    assert!(!ids.contains(&"lamps") && !ids.contains(&"twin"), "{ids:?}");
}

#[test]
fn weak_question_keeps_alternate_implementations() {
    let mut list = vec![
        helper(),
        caller(),
        source(
            Kind::Git,
            "timer",
            "src/timer.ts",
            "clock",
            "export function clock() { return 100; }",
        ),
    ];
    select_technical_sources("What does this return?", &mut list);
    assert_eq!(list.len(), 3);
}

#[test]
fn prefer_a_single_implementation_over_an_isolated_header_comment() {
    let mut header = source(
        Kind::Git,
        "header",
        "src/notice.ts",
        "",
        "// Publish a notice when a warning becomes critical.",
    );
    header.local.as_mut().unwrap().heading = None;
    let mut list = vec![header, helper()];
    select_technical_sources(
        "When does the warning publish a critical notice?",
        &mut list,
    );
    assert_eq!(list[0].id, "helper");
    assert_eq!(list[1].id, "header");
}

#[test]
fn a_plain_declared_symbol_outranks_an_incidental_operation_but_not_a_path() {
    let pick = |question: &str| {
        let mut rows = vec![
            source(Kind::Git, "other", "src/cart.ts", "cart", "function cart(charge) { return charge * 2; }"),
            source(Kind::Git, "entry", "src/toll.ts", "toll", "function toll(n) { return n; }"),
            source(Kind::Obsidian, "rule", "rules/toll.md", "Rule", "Only crossings on weekdays qualify."),
        ];
        select_technical_sources(question, &mut rows);
        rows.into_iter().map(|s| s.id).collect::<Vec<_>>()
    };
    let ids = pick("How should toll calculate the charge?");
    assert_eq!(ids[0], "entry");
    assert!(ids.iter().any(|id| id == "rule"));
    assert_eq!(pick("Read src/cart.ts and compare it to toll.")[0], "other");
}

#[test]
fn a_linked_note_travels_with_measurements_and_plain_results() {
    let select = |question: &str| {
        let mut rows = vec![
            source(Kind::Git, "code", "src/rating.ts", "rating", "export function rating(n) { return n; }"),
            source(Kind::Obsidian, "note", "rules/rating.md", "Accepted", "Rating is the monthly mean for active readers."),
        ];
        select_technical_sources(question, &mut rows);
        rows.len()
    };
    assert_eq!(select("What is the actual rating? Describe a procedure for measuring it from logs."), 2);
    assert_eq!(select("¿Qué valor produce rating con el argumento cero?"), 2);
}

#[test]
fn corrections_are_not_pure_execution_traces() {
    for verb in ["Corrige", "Corrijan", "Adáptalo", "Repair", "Rewrite"] {
        let mut list=vec![
            source(Kind::Git,"entry","src/postage.ts","postage","export function postage(n) { return n * 2; }"),
            source(Kind::Obsidian,"rule","rules/postage.md","Approved","Postage includes the first unit for free."),
        ];
        select_technical_sources(&format!("¿Cuánto devuelve postage para dos unidades? {verb} el cálculo."),&mut list);
        assert_eq!(list.len(),2,"{verb}");
    }
}

#[test]
fn named_routine_keeps_its_helper_and_both_rules_without_unrelated_files() {
    let entry = source(
        Kind::Git,
        "entry",
        "src/notice.ts",
        "scheduleNotice",
        "export function scheduleNotice() { return sendNotice(); }",
    );
    let other = source(
        Kind::Git,
        "other",
        "src/archive.ts",
        "archiveNotice",
        "export function archiveNotice() { return true; }",
    );
    let rule = source(
        Kind::Obsidian,
        "rule",
        "rules/notice.md",
        "Approved",
        "Only deliver once per day.",
    );
    let draft = source(
        Kind::Obsidian,
        "draft",
        "ideas/notice.md",
        "Proposed",
        "Allow a second delivery on weekends.",
    );
    let unrelated = source(
        Kind::Obsidian,
        "unrelated",
        "rules/archive.md",
        "Approved",
        "Retain delivery logs for a month.",
    );
    let mut list = vec![other, entry, helper(), rule, draft, policy(), unrelated];
    select_technical_sources(
        "Which rule and draft apply to scheduleNotice and how should we fix it?",
        &mut list,
    );
    let ids = list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>();
    assert_eq!(&ids[..2], ["entry", "helper"]);
    assert_eq!(ids.len(), 5);
    for id in ["rule", "draft", "policy"] {
        assert!(ids.contains(&id));
    }
}

#[test]
fn named_routine_retains_unresolved_policies_across_languages() {
    let rule = source(
        Kind::Obsidian,
        "rule",
        "reglas/avisos.md",
        "Aprobado",
        "Solo se admite un envío al día.",
    );
    let mut list = vec![helper(), rule];
    select_technical_sources(
        "Does sendNotice meet the approved policy on delivery?",
        &mut list,
    );
    assert_eq!(list.len(), 2);
}

#[test]
fn request_object_beats_an_incidental_declaration_but_not_an_explicit_path() {
    let extra = source(Kind::Git, "data", "src/balance.ts", "balance",
        "export function balance() { return 1; }");
    let mut list = vec![extra, caller(), helper()];
    for q in ["Explain publish with zero balance", "¿Qué devuelve publish con balance cero?"] {
        let guide = technical_context(q, &list).unwrap();
        assert_eq!(guide["named_code"], json!([2]));
        assert_eq!(guide["check_calls"], json!([[2,3]]));
    }
    let mut duplicate = caller();
    duplicate.local.as_mut().unwrap().path = "alt/schedule.ts".into();
    list.push(duplicate);
    assert_eq!(technical_context("Explain publish", &list), None);
    assert_eq!(technical_context("Explain publish in schedule.ts", &list).unwrap()["named_code"], json!([4]));
}

#[test]
fn the_entry_point_owns_the_policy_even_when_the_edited_helper_is_camel_case() {
    let note = source(Kind::Obsidian, "policy", "rules/publish.md", "Approved",
        "publish must never send a notice twice.");
    for q in [
        "¿Qué devuelve publish para un mensaje? Conserva el flujo y modifica solo sendNotice para evitar duplicados.",
        "Trace publish with one message. Keep its flow but change only sendNotice to avoid duplicates.",
    ] {
        let mut sources = vec![helper(), caller(), note.clone()];
        select_technical_sources(q, &mut sources);
        assert!(sources[0].text.contains("function publish"));
        let guide = technical_context(q, &sources).unwrap();
        assert_eq!(guide["check_calls"], json!([[1, 2]]));
        assert_eq!(guide["check_policy"], json!([3]));
    }
}

// The question may name the helper first, but the requested edit belongs to
// its caller. The note about a named caller is evidence, whichever leads.
#[test]
fn a_named_caller_keeps_its_note_when_its_helper_leads() {
    let code = |name: &str, text: &str| source(Kind::Git, name, &format!("src/{name}.ts"), name, text);
    let note = |name: &str, text: &str| source(Kind::Obsidian, &format!("{name}-note"), &format!("decisions/{name}.md"), name, text);
    for question in [
        "¿Cuántos tramos calcula tramos y cuánto da costeRuta para 4 y 9 paradas? Cambia solo la función que llama y muestra los dos importes corregidos.",
        "How many legs does tramos give and what does costeRuta return for 4 and 9 stops? Change only the caller and show both corrected totals.",
    ] {
        let mut list = vec![
            code("tramos", "export function tramos(paradas:number){return Math.ceil(paradas/4)}"),
            code("costeRuta", "export function costeRuta(paradas:number){return tramos(paradas) * 6;}"),
            note("costeRuta", "# costeRuta\n\nCada uno cuesta seis euros. La salida suma tres, una sola vez."),
            note("pesoCaja", "# pesoCaja\n\nLa caja vacía pesa dos kilos."),
        ];
        select_technical_sources(question, &mut list);
        let ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"costeRuta-note"), "{question}: {ids:?}");
        assert!(!ids.contains(&"pesoCaja-note"), "{question}: {ids:?}");
    }
}

// Neither the draft nor the replaced rule names the code. The shared folder
// alone does not relate a note about something else.
#[test]
fn notes_filed_with_the_rule_about_the_same_matter_stay_available() {
    let note = |id: &str, path: &str, text: &str| source(Kind::Obsidian, id, path, "Status", text);
    let mut list = vec![
        source(Kind::Git, "code", "src/lendKayak.ts", "lendKayak", "export function lendKayak(age: number) { return age >= 12; }"),
        note("rule", "rental/ages.md", "lendKayak accepts renters from fourteen. Younger renters need a guardian."),
        note("draft", "rental/summer.md", "Draft. Younger renters might go without a guardian in summer."),
        note("paint", "rental/paint.md", "Boats are painted in March."),
        note("elsewhere", "office/summer.md", "Younger renters need a guardian."),
    ];
    select_technical_sources("What does lendKayak return for a twelve year old, and is that what we agreed?", &mut list);
    let ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
    assert!(ids.contains(&"rule") && ids.contains(&"draft"), "{ids:?}");
    assert!(!ids.contains(&"paint") && !ids.contains(&"elsewhere"), "{ids:?}");
}

// A caller nobody asked about must not bring its own policy along.
#[test]
fn an_unnamed_caller_does_not_add_its_note() {
    let mut list = vec![
        source(Kind::Git, "tramos", "src/tramos.ts", "tramos", "export function tramos(paradas:number){return Math.ceil(paradas/4)}"),
        source(Kind::Git, "costeRuta", "src/costeRuta.ts", "costeRuta", "export function costeRuta(paradas:number){return tramos(paradas) * 6;}"),
        source(Kind::Obsidian, "tramos-note", "decisions/tramos.md", "tramos", "# tramos\n\nUn tramo admite cinco."),
        source(Kind::Obsidian, "costeRuta-note", "decisions/costeRuta.md", "costeRuta", "# costeRuta\n\nLa salida suma tres euros."),
    ];
    select_technical_sources("¿Qué da tramos para 4 y 9? Corrige tramos y muestra ambos.", &mut list);
    let ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
    assert!(ids.contains(&"tramos-note"), "{ids:?}");
    assert!(!ids.contains(&"costeRuta-note"), "{ids:?}");
}

#[test]
fn naming_a_helper_first_keeps_the_caller_that_the_question_also_names() {
    let helper = source(Kind::Git, "a", "src/crateCount.ts", "crateCount",
        "export function crateCount(jars:number){return Math.ceil(jars/8);}");
    let caller = source(Kind::Git, "a", "src/packMinutes.ts", "packMinutes",
        "export function packMinutes(jars:number){return crateCount(jars) * 5;}");
    let sources = [helper, caller];
    for q in ["¿Cuántas cajas calcula crateCount y qué minutos da packMinutes para 9 y 21? Cambia solo la función que llama.",
              "What does packMinutes charge for 9 and 21, and what does crateCount return? Fix only the caller."] {
        let guide = technical_context(q, &sources).unwrap();
        assert_eq!(guide["named_code"], json!([1, 2]), "{q}");
        assert_eq!(guide["check_calls"], json!([[2, 1]]), "{q}");
    }
    // A caller that the question does not name stays out.
    let guide = technical_context("¿Qué devuelve crateCount para 9 y 21?", &sources).unwrap();
    assert_eq!(guide["named_code"], json!([1]));
}
