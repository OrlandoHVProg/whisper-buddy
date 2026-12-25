use super::*;
use crate::whisperbuddy::memory::Source;
use serde_json::json;
use std::fs;
use std::process::Command;
use std::time::Instant;

#[path = "technical_coverage.rs"]
mod technical_coverage;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("wb-local-context-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let full = self.0.join(relative);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, text).unwrap();
        full
    }

    fn index(&self) -> Index {
        Index::at(&self.0)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn meeting(id: &str) -> SearchScope<'_> {
    SearchScope {
        meeting_id: id,
        profile: "meeting",
        project: None,
    }
}

fn add(index: &Index, kind: Kind, path: PathBuf, scope: Scope, cloud: bool) -> LocalSource {
    let linked = index
        .add(NewSource {
            kind,
            path,
            scope,
            allow_cloud: cloud,
            whole_files: false,
        })
        .unwrap();
    index.refresh(&linked.id).unwrap();
    linked
}

#[cfg(target_os = "macos")]
#[test]
fn markdown_uses_an_obsidian_link_only_for_a_vault() {
    let fixture = Fixture::new();
    let plain = fixture.write("Project notes/Release.md", "# Release");
    let vault_note = fixture.write("Test Vault/Notes/Retention.md", "# Retención");
    fs::create_dir(fixture.0.join("Test Vault/.obsidian")).unwrap();

    assert!(files::obsidian_note_url(&plain, None, Some("Release")).is_none());
    let link = files::obsidian_note_url(&vault_note, Some("reviewed"), Some("Retención"))
        .expect("an Obsidian note keeps its block link");
    let query: Vec<_> = link.query_pairs().collect();
    assert_eq!(
        query,
        vec![
            ("vault".into(), "Test Vault".into()),
            ("file".into(), "Notes/Retention.md#^reviewed".into())
        ]
    );
}

#[test]
fn transient_writer_does_not_break_source_link_or_refresh() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let linked = add(
        &index,
        Kind::Obsidian,
        fixture.write("existing.md", "Contenido inicial."),
        Scope::Meeting("follow-up".into()),
        false,
    );
    fixture.write("existing.md", "Contenido actualizado.");
    let path = fixture.write("copied.md", "Una fuente de la sesión anterior.");
    let mut connection = index.open().unwrap();
    let blocking_writer = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let ready = std::sync::Barrier::new(3);
    let (finished_tx, finished_rx) = std::sync::mpsc::channel();

    std::thread::scope(|threads| {
        let link_index = index.clone();
        let link_ready = &ready;
        let report_link = finished_tx.clone();
        threads.spawn(move || {
            link_ready.wait();
            let result = link_index.add(NewSource {
                kind: Kind::Obsidian,
                path,
                scope: Scope::Meeting("follow-up".into()),
                allow_cloud: false,
                whole_files: false,
            });
            report_link.send(result.map(|_| ())).unwrap();
        });

        let refresh_index = index.clone();
        let refresh_ready = &ready;
        threads.spawn(move || {
            refresh_ready.wait();
            finished_tx.send(refresh_index.refresh(&linked.id)).unwrap();
        });

        ready.wait();
        let pending = finished_rx.recv_timeout(Duration::from_millis(200));
        blocking_writer.commit().unwrap();
        assert!(matches!(
            pending,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        for _ in 0..2 {
            finished_rx
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .unwrap();
        }
    });

    let sources = index.sources(meeting("follow-up")).unwrap();
    assert_eq!(sources.len(), 2);
    assert!(sources
        .iter()
        .all(|source| !source.allow_gemini && source.error.is_none()));
}

#[test]
fn the_notes_of_a_small_folder_are_read_whole() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let long = "Pide el turno de tarde. ".repeat(100);
    fixture.write("small/plan.md", &format!("# Plan\n{long}\n# Dudas\nNinguna."));
    fixture.write("small/other.md", "Llevar el carné.");
    for i in 0..=SMALL_FOLDER {
        fixture.write(&format!("vault/{i}.md"), &format!("Nota {i}."));
    }
    fixture.write("closed/hidden.md", "No sale de aquí.");
    let scope = || Scope::Meeting("cita".into());
    let small = add(&index, Kind::Obsidian, fixture.0.join("small"), scope(), true);
    // The same folder can also be authorized for the profile.
    add(&index, Kind::Obsidian, fixture.0.join("small"), Scope::Profile("meeting".into()), true);
    add(&index, Kind::Obsidian, fixture.0.join("vault"), scope(), true);
    add(&index, Kind::Obsidian, fixture.0.join("closed"), scope(), false);
    let read = || -> Vec<(String, String)> {
        index.notes(meeting("cita")).unwrap().into_iter()
            .map(|hit| (hit.relative_path.display().to_string(), hit.text)).collect()
    };
    let paths = |found: &[(String, String)]| {
        let mut paths: Vec<_> = found.iter().map(|(path, _)| path.clone()).collect();
        paths.dedup();
        paths
    };
    let found = read();
    assert_eq!(paths(&found), ["other.md", "plan.md"]);
    assert!(found.len() > 3 && found.iter().map(|(_, text)| text.matches("Pide").count()).sum::<usize>() == 100);
    // A note that changed waits for the index, like in a search.
    fixture.write("small/other.md", "Llevar el carné y el casco.");
    assert_eq!(paths(&read()), ["plan.md"]);
    assert!(index.notes(meeting("otra")).unwrap().iter().all(|hit| hit.source_id != small.id));
}

#[test]
fn concurrent_registration_initializes_a_fresh_index_once() {
    const WORKERS: usize = 8;
    let fixture = Fixture::new();
    let index = fixture.index();
    let path = fixture.write("shared.md", "Contexto compartido.");
    let ready = std::sync::Barrier::new(WORKERS);
    std::thread::scope(|threads| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|worker| {
                let index = index.clone();
                let path = path.clone();
                let ready = &ready;
                threads.spawn(move || {
                    ready.wait();
                    index.add(NewSource {
                        kind: Kind::Obsidian,
                        path,
                        scope: Scope::Meeting(format!("follow-up-{worker}")),
                        allow_cloud: false,
                        whole_files: false,
                    })
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap().unwrap();
        }
    });
    for worker in 0..WORKERS {
        let sources = index.sources(meeting(&format!("follow-up-{worker}"))).unwrap();
        assert_eq!(sources.len(), 1);
    }
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

const GRAPH_QUERY: &str = "¿Quién llama a src/invoices.ts retryInvoice?";
const GRAPH_CALLER: &str = "src/dispatch.ts";
const GRAPH_CALL_LINE: usize = 6;

fn graph_repo() -> (Fixture, PathBuf, String) {
    let fixture = Fixture::new();
    let root = fixture.0.join("repo");
    fixture.write(
        "repo/src/invoices.ts",
        "export function retryInvoice() {\n    return 3;\n}\n",
    );
    fixture.write(
        "repo/src/dispatch.ts",
        "import { retryInvoice } from './invoices';\n\nexport function dispatchQueue() {\n    const example = \"retryInvoice()\";\n    const unused = 3; // retryInvoice();\n    return retryInvoice();\n}\n",
    );
    fixture.write(
        "repo/fixtures/mock.ts",
        "export function retryInvoice() {\n    return 'fictional mock';\n}\n",
    );
    fixture.write("repo/src/other.ts", "export const cacheSize = 32;\n");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let commit = commit_graph_fixture(&root);
    (fixture, root, commit)
}

fn commit_graph_fixture(root: &Path) -> String {
    git(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=local@example.invalid",
            "commit",
            "--allow-empty",
            "-qm",
            "Graph fixture",
        ],
    );
    git(root, &["rev-parse", "HEAD"])
}

fn graph_fixture(commit: &str, caller: &str, call_line: usize) -> serde_json::Value {
    json!({
        "directed": true,
        "multigraph": false,
        "graph": {},
        "built_at_commit": commit,
        "nodes": [
            {"id": "retry", "label": "retryInvoice()", "source_file": "src/invoices.ts", "source_location": "L1", "file_type": "code"},
            {"id": "dispatch", "label": "dispatchQueue()", "source_file": caller, "source_location": "L3", "file_type": "code"},
        ],
        "links": [
            {"source": "dispatch", "target": "retry", "relation": "calls", "confidence": "EXTRACTED", "source_file": caller, "source_location": format!("L{call_line}")},
        ],
    })
}

fn graph_paths(index: &Index, cloud: bool) -> Vec<PathBuf> {
    index
        .search(meeting("graph"), GRAPH_QUERY, cloud, 2)
        .unwrap()
        .into_iter()
        .map(|hit| hit.relative_path)
        .collect()
}

#[test]
fn bilingual_implementation_lookup_retrieves_the_code_alongside_docs() {
    let (fixture, root, _) = graph_repo();
    fixture.write(
        "repo/src/access.ts",
        "export function deleteRecording() { return removeAudioFile(); }\nexport function saveReceipt() { return false; }\n",
    );
    fixture.write(
        "repo/guide.md",
        "# Ayuda\n¿Dónde se elimina un archivo de grabación? Consulta al equipo.\n",
    );
    git(&root, &["add", "src/access.ts", "guide.md"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("lookup".into()), false);
    let query = "¿Dónde se elimina el archivo de la grabación?";
    let hits = index.search(meeting("lookup"), query, false, 5).unwrap();
    let code = hits.iter().find(|hit| hit.relative_path == Path::new("src/access.ts")).unwrap();
    assert!(code.text.contains("removeAudioFile"));
    let named = index.search(meeting("lookup"), "How does saveReceipt handle the file?", false, 5).unwrap();
    assert!(named[0].text.contains("function saveReceipt"));
    assert!(!index.resolve(meeting("lookup"), &code.id).unwrap().changed);
    assert!(index.search(meeting("lookup"), query, true, 5).unwrap().is_empty());
}

#[test]
fn open_query_finds_words_inside_a_call_even_when_the_heading_is_unrelated() {
    let (fixture, root, _) = graph_repo();
    fixture.write(
        "repo/src/gate.ts",
        "export function eligible(user) { return !isCustomerContractExpired(user); }\n",
    );
    fixture.write(
        "repo/help.md",
        "# Preguntas abiertas\n¿Dónde se comprueba la caducidad de un contrato de cliente?\n",
    );
    fixture.write("repo/tests/mock.ts", "export const isCustomerContractExpired = () => true;\n");
    git(&root, &["add", "src/gate.ts", "help.md", "tests/mock.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let source = add(&index, Kind::Git, root.clone(), Scope::Meeting("lookup".into()), true);
    let query = "¿Dónde se comprueba la caducidad de un contrato de cliente?";
    let scope = meeting("lookup");
    let hit = index.search(scope, query, true, 1).unwrap().remove(0);
    assert_eq!(hit.relative_path, Path::new("src/gate.ts"));
    assert_eq!(hit.text, fs::read_to_string(&hit.path).unwrap().trim());
    assert_eq!((hit.start_line, hit.end_line), (1, 1));
    assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
    assert!(index.search(meeting("elsewhere"), query, true, 5).unwrap().is_empty());
    index.configure(&source.id, false, false).unwrap();
    assert!(index.search(scope, query, true, 5).unwrap().is_empty());
    assert!(index.search(scope, query, false, 1).unwrap()[0].text.contains("isCustomerContractExpired"));
}

#[test]
fn interval_lookup_prefers_the_duration_over_repeated_ui_mentions() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/renewal.ts", "export const renewalIntervalMs = 45_000;\n");
    fixture.write("repo/src/control.ts", "export function setRenewal() { return enableRenewal(); }\n");
    fixture.write("repo/tests/renewal.ts", "export const renewalIntervalMs = 20;\n");
    git(&root, &["add", "src/renewal.ts", "src/control.ts", "tests/renewal.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("frequency");
    let source = add(&index, Kind::Git, root, Scope::Meeting("frequency".into()), true);
    for query in ["How often does the renewal run?", "¿Cada cuánto se ejecuta la renovación?"] {
        let hits = index.search(scope, query, true, 5).unwrap();
        assert!(hits[0].text.contains("45_000"), "{query}: {}", hits[0].text);
        assert_eq!(hits[0].start_line, 1);
        assert!(!index.resolve(scope, &hits[0].id).unwrap().changed);
    }
    index.configure(&source.id, false, false).unwrap();
    assert!(index.search(scope, "How often does the renewal run?", true, 5).unwrap().is_empty());
}

#[test]
fn behavior_lookup_resolves_related_code_but_preserves_note_diversity() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/shipment.ts", concat!(
        "export function shipmentStart() { return shipment.active; }\n",
        "export function shipmentCheck() { if (shipment.expired) return false; }\n",
        "export function shipmentDefault() { return shipment.current; }\n",
        "export function shipmentEnd() { return shipment.closed; }\n",
    ));
    git(&root, &["add", "src/shipment.ts"]);
    commit_graph_fixture(&root);
    let note = fixture.write("vault/help.md", "# Shipment\nShipment start.\n## Check\nShipment check.\n## End\nShipment closed.\n");
    let index = fixture.index();
    for (name, kind, path, limit) in [("repo", Kind::Git, root, 3), ("note", Kind::Obsidian, note, 2)] {
        let scope = meeting(name);
        add(&index, kind, path, Scope::Meeting(name.into()), false);
        let hits = index.search(scope, "What happens if the shipment is closed?", false, 5).unwrap();
        assert_eq!(hits.len(), limit, "{name}");
        for hit in hits {
            assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
        }
    }
    assert!(index.search(meeting("elsewhere"), "What happens if the shipment is closed?", false, 5).unwrap().is_empty());
}

#[test]
fn shortcut_questions_seek_the_binding_next_to_the_action() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/keys.ts",
        "export function exportInvoiceShortcut() { return exportInvoice(); }\n");
    fixture.write("repo/guide.md", "# Controls\nExport invoice | Ctrl+E\n");
    fixture.write("repo/other.md", "# Invoice shortcut\nExport invoice\nClose window | ⌘W\n");
    git(&root, &["add", "src/keys.ts", "guide.md", "other.md"]);
    commit_graph_fixture(&root);
    let note = fixture.write("vault/help.md", "# Facturas\nExportar factura | ⌘E\n");
    let index = fixture.index();
    let scope = meeting("bindings");
    add(&index, Kind::Git, root, Scope::Meeting("bindings".into()), true);
    add(&index, Kind::Obsidian, note, Scope::Meeting("bindings".into()), false);
    for (query, expected, cloud) in [
        ("Which shortcut exports an invoice?", "Ctrl+E", true),
        ("¿Qué atajo permite exportar una factura?", "⌘E", false),
    ] {
        let hits = index.search(scope, query, cloud, 5).unwrap();
        assert!(hits[0].text.contains(expected), "{query}: {}", hits[0].text);
        assert_eq!(index.resolve(scope, &hits[0].id).unwrap().hit.text, hits[0].text);
    }
    let hits = index.search(scope, "What happens if the exportInvoiceShortcut fails?", true, 5).unwrap();
    assert_eq!(hits[0].heading.as_deref(), Some("exportInvoiceShortcut"));
    assert!(hits.iter().all(|hit| hit.kind == Kind::Git));
}

#[test]
fn named_symbols_outrank_generic_inner_headings_in_a_mixed_index() {
    let (fixture, root, _) = graph_repo();
    fixture.write(
        "repo/src/order.ts",
        "export const SHIPPING_LIMIT = 12;\nexport function shippingDelay(status) {\n  const pending = status.wait;\n  return pending;\n}\n",
    );
    git(&root, &["add", "src/order.ts"]);
    commit_graph_fixture(&root);
    let note = fixture.write("vault/orders.md", "# Plazos\nEl plazo de envío comparte las reglas del perfil.\n");
    let index = fixture.index();
    let scope = meeting("shipping");
    add(&index, Kind::Git, root, Scope::Meeting("shipping".into()), false);
    add(&index, Kind::Obsidian, note, Scope::Meeting("shipping".into()), false);
    for (query, expected) in [
        ("¿Qué plazo de envío comparten las reglas en SHIPPING_LIMIT?", "SHIPPING_LIMIT"),
        ("How does shippingDelay handle the pending status?", "shippingDelay"),
    ] {
        let hits = index.search(scope, query, false, 5).unwrap();
        assert_eq!(hits[0].heading.as_deref(), Some(expected));
        assert!(index.search(scope, query, true, 5).unwrap().is_empty());
    }
}

#[test]
fn spanish_review_questions_find_the_condition_across_a_declaration_boundary() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/access.ts", concat!(
        "export function reviewAccess(account) {\n",
        "  const version = account.previousVersion;\n",
        "  if (version && account.inherited) return false;\n",
        "  return account.reviewed;\n}\n",
    ));
    git(&root, &["add", "src/access.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("review");
    add(&index, Kind::Git, root, Scope::Meeting("review".into()), false);
    let query = "¿Qué revisión necesita la cuenta si la versión es heredada?";
    let hits = index.search(scope, query, false, 5).unwrap();
    let guard = hits.iter().find(|h| h.text.contains("account.inherited")).unwrap();
    assert_eq!(index.resolve(scope, &guard.id).unwrap().hit.text, guard.text);
    assert!(index.search(scope, query, true, 5).unwrap().is_empty());
    assert!(index.search(meeting("other"), query, false, 5).unwrap().is_empty());
}

#[test]
fn filtered_results_prefer_the_sql_predicate_to_a_list_of_column_names() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/access.sql",
        "SELECT id, reviewed AND NOT inherited AS allowed FROM accounts WHERE enabled = 1;");
    fixture.write("repo/src/columns.sql",
        "SELECT id, reviewed, inherited, allowed FROM accounts WHERE enabled = 1;");
    git(&root, &["add", "src/access.sql", "src/columns.sql"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("access".into()), false);
    let query = "¿El filtro permite cuentas revisadas con acceso heredado?";
    let hits = index.search(meeting("access"), query, false, 5).unwrap();
    assert!(hits.iter().any(|h| h.text.contains("reviewed, inherited")));
    assert!(hits[0].text.contains("AND NOT inherited"));
}

#[test]
fn bilingual_expansion_is_bounded_even_for_repeated_concepts() {
    let text = "¿Qué revisión, revisiones, revision, review, revisado y revisada?";
    let terms = files::SearchTerms::new(&text.repeat(100)).unwrap();
    assert_eq!(terms.expression.matches("\"review\"*").count(), 1);
    assert_eq!(terms.expression.matches("\"revis\"*").count(), 1);
    assert_eq!(candidate_limit(terms.descriptive), 128);
}

#[test]
fn action_queries_distinguish_a_draft_from_deletion_and_literal_names() {
    let save = files::SearchTerms::new("¿Cómo guardo el borrador de una factura?").unwrap();
    let delete = files::SearchTerms::new("¿Cómo borro una factura?").unwrap();
    assert!(save.expression.contains("\"draft\"*"));
    assert!(!save.expression.contains("\"delet\"*"));
    assert!(delete.expression.contains("\"delet\"*"));
    let named = files::SearchTerms::new("fetch_invoice_draft").unwrap();
    assert!(!named.descriptive);
    assert_eq!(named.expression, "\"fetch_invoice_draft\"*");
}

#[test]
fn a_named_symbol_at_the_end_is_in_the_first_pass() {
    let question = "Which function combines approved delivery dates across different regions in plan_shipping_dates?";
    let terms = files::SearchTerms::new(question).unwrap();
    assert_eq!(terms.precise_expression.as_deref(), Some("\"plan_shipping_dates\""));
    assert!(terms.expression.contains("delivery"));
}

#[test]
fn comparing_implementation_and_decisions_preserves_an_on_topic_proposal_only_with_access() {
    let (fixture, root, _) = graph_repo();
    for number in 0..6 {
        fixture.write(&format!("repo/src/rule{number}.ts"),
            "export function widgetLimit(widget) { if (widget.enabled) return 7; return 0; }\n");
    }
    git(&root, &["add", "src"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("review");
    let grant = || Scope::Meeting("review".into());
    add(&index, Kind::Git, root, grant(), true);
    let decision = add(&index, Kind::Obsidian, fixture.write("Rule.md",
        "# Approved widget limit\nLímite aprobado de widgets. Máximo de ocho.\n"), grant(), true);
    let draft = add(&index, Kind::Obsidian, fixture.write("Trial.md",
        "# Propuesta pendiente\nPending proposal for widgets. Doce unidades.\n"), grant(), false);
    let unrelated = add(&index, Kind::Obsidian, fixture.write("Office.md",
        "# Propuesta pendiente\nPending proposal for cafeteria menus.\n"), grant(), true);
    for query in [
        "¿Qué límite de widgets usa la aplicación frente a lo aprobado?",
        "Compare the widget limit in the code, the approved rule and the pending proposal.",
    ] {
        let find = |cloud| {
            let mut notes = index.search_with_progress(scope, query, cloud, Some(Kind::Obsidian), 5, None, |_| true).unwrap();
            notes.extend(index.search_with_progress(scope, query, cloud, Some(Kind::Git), 5, None, |_| true).unwrap());
            merge_verified_hits(query, notes, 5)
        };
        let local = find(false);
        assert_eq!(local.len(), 5);
        assert!(local.iter().any(|hit| hit.source_id == decision.id));
        assert!(local.iter().any(|hit| hit.source_id == draft.id));
        assert!(local.iter().any(|hit| hit.kind == Kind::Git));
        for hit in &local {
            assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
        }
        let cloud = find(true);
        assert!(cloud.iter().all(|hit| hit.source_id != draft.id && hit.source_id != unrelated.id));
        assert!(cloud.iter().any(|hit| hit.source_id == decision.id));
    }
}

#[test]
fn inline_file_reference_survives_the_meeting_merge() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let scope = meeting("current");
    let query = "Which schema version does the orders.db file use?";
    let path = fixture.write(
        "Storage.md",
        "# Runtime\nThe `Orders.db` file uses revision 22.\n\n# Legacy\nThe `orders.db.old` file uses revision 10.",
    );
    add(&index, Kind::Obsidian, path, Scope::Meeting("current".into()), false);
    let notes = index.search(scope, query, false, 5).unwrap();
    let terms = files::SearchTerms::new(query).unwrap();
    let stored = notes.iter().find(|h| h.text.contains("revision 22")).unwrap();
    let other = notes.iter().find(|h| h.text.contains("revision 10")).unwrap();
    assert!(terms.exact_score(stored) > terms.exact_score(other));
    let mut code = other.clone();
    code.kind = Kind::Git;
    code.text = "let schema = version(orders, file);".into();
    let merged = merge_verified_hits(query, vec![code, stored.clone()], 1);
    assert_eq!(merged[0].id, stored.id);
    assert!(index.search(scope, query, true, 5).unwrap().is_empty());
}

#[test]
fn short_names_need_a_matching_declaration_and_a_request_to_execute_it() {
    let (fixture, repo, _) = graph_repo();
    let index = fixture.index();
    fixture.write("repo/src/net.ts", "export function net(x:number){ return x+1; }");
    fixture.write("repo/src/netPrice.ts", "export function netPrice(x:number){ return x-1; }");
    git(&repo, &["add", "src"]);
    commit_graph_fixture(&repo);
    add(&index, Kind::Git, repo, Scope::Meeting("trace".into()), true);
    for query in ["Trace net on 8 and 13. Explain the results.",
                  "¿Qué devuelve net con los valores 8 y 13?"] {
        let terms = files::SearchTerms::new(query).unwrap();
        let hits = index.search(meeting("trace"), query, true, 5).unwrap();
        let hit = hits.iter().find(|h| h.heading.as_deref() == Some("net")).unwrap();
        assert!(terms.exact_score(hit) >= 6);
        let mut unrelated = hit.clone();
        unrelated.text = "let total = net(3);".into();
        assert!(terms.exact_score(&unrelated) < 6);
        assert!(files::SearchTerms::new("What is the net revenue for April?").unwrap()
            .exact_score(hit) < 6);
    }
}

#[test]
fn integer_width_requires_an_explicit_bit_unit() {
    let typed = files::SearchTerms::new("¿Cómo se guarda un entero de 16 bits?").unwrap();
    let counted = files::SearchTerms::new("¿Cómo se guardan 16 enteros?").unwrap();
    for prefix in ["i16", "u16"] {
        assert!(typed.expression.contains(prefix));
        assert!(!counted.expression.contains(prefix));
    }
    assert!(!typed.expression.contains("u64"));
}

#[test]
fn spanish_data_types_find_english_code_without_broadening_literal_lookups_or_grants() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/records.ts",
        "export function readField(record, key) { return record.fields[key] ?? null; }\n");
    fixture.write("repo/src/misc.ts", "export const title = 'Records';\n");
    git(&root, &["add", "src/records.ts", "src/misc.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("records");
    add(&index, Kind::Git, root, Scope::Meeting("records".into()), false);
    let query = "¿El campo devuelve un valor nulo cuando falta una clave?";
    let hits = index.search(scope, query, false, 1).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].text.contains("record.fields[key]"));
    assert!(index.search(scope, query, true, 5).unwrap().is_empty());
    assert!(index.search(meeting("other"), query, false, 5).unwrap().is_empty());
    let named = files::SearchTerms::new("campo_nulo").unwrap();
    assert_eq!(named.expression, "\"campo_nulo\"*");
}

#[test]
fn action_order_keeps_two_adjacent_calls_as_separate_authorized_citations() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/queue.ts", concat!(
        "export async function publish(item) {\n",
        "  const saved = await saveDraft(item);\n",
        "  const sent = await sendDraft(saved);\n",
        "  return sent;\n}\n",
    ));
    fixture.write("repo/src/messages.ts", concat!(
        "const messages = ['save draft', 'send draft'];\n",
        "// await saveDraft(item)\n// await sendDraft(item)\n",
    ));
    git(&root, &["add", "src/queue.ts", "src/messages.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("queue");
    add(&index, Kind::Git, root, Scope::Meeting("queue".into()), false);
    for query in ["¿Guarda el borrador antes de enviarlo?", "Does it save the draft before sending it?"] {
        let hits = index.search(scope, query, false, 2).unwrap();
        assert_eq!(hits.len(), 2, "{query}");
        assert!(hits.iter().all(|hit| hit.relative_path.ends_with("queue.ts")));
        assert!(hits.iter().any(|hit| hit.start_line == 2));
        assert!(hits.iter().any(|hit| hit.start_line == 3));
        for hit in hits {
            assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
        }
        assert!(index.search(scope, query, true, 5).unwrap().is_empty());
        assert!(index.search(meeting("unrelated"), query, false, 5).unwrap().is_empty());
    }
}

#[test]
fn case_insensitive_match_prefers_a_real_conversion_over_a_repeated_label() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/names.ts",
        "export function compare(name) { return name.toLowerCase() === other.toLowerCase(); }\n");
    fixture.write("repo/src/labels.ts",
        "export const example = 'compare name.toLowerCase() in uppercase and lowercase';\n");
    git(&root, &["add", "src/names.ts", "src/labels.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("names");
    add(&index, Kind::Git, root, Scope::Meeting("names".into()), true);
    for query in ["¿Cómo compara el nombre sin distinguir mayúsculas?", "How does it compare a name ignoring case?"] {
        let hits = index.search(scope, query, true, 3).unwrap();
        assert!(hits[0].relative_path.ends_with("names.ts"), "{query}");
        assert!(hits.iter().any(|hit| hit.relative_path.ends_with("labels.ts")));
    }
}

#[test]
fn nested_declarations_keep_their_own_citations_and_enclosing_search_terms() {
    let (fixture, root, _) = graph_repo();
    fixture.write(
        "repo/src/order.ts",
        "export function archiveShipment(item) {\n  const allowed = account.hasPermission(item);\n  return allowed;\n}\nconst blocked = false;\n",
    );
    git(&root, &["add", "src/order.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("shipping");
    add(&index, Kind::Git, root, Scope::Meeting("shipping".into()), false);
    let hits = index.search(scope, "shipment", false, 5).unwrap();
    let inner = hits.iter().find(|hit| hit.heading.as_deref() == Some("allowed")).unwrap();
    assert_eq!(inner.start_line, 2);
    assert!(inner.text.starts_with("const allowed"));
    assert!(!inner.text.contains("archiveShipment"));
    assert!(!hits.iter().any(|hit| hit.heading.as_deref() == Some("blocked")));
    assert_eq!(index.resolve(scope, &inner.id).unwrap().hit.text, inner.text);
}

#[test]
fn behavioral_questions_prefer_a_guard_over_translation_and_release_text() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/filter.ts",
        "export function importOrder(order) { if (order.rejected) return false; return true; }\n");
    fixture.write("repo/locales/en.ts", "export const message = 'When are imported orders rejected?';\n");
    fixture.write("repo/CHANGELOG.md", "# Changes\nUpdated help on when imported orders are rejected.\n");
    git(&root, &["add", "src/filter.ts", "locales/en.ts", "CHANGELOG.md"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("orders");
    add(&index, Kind::Git, root, Scope::Meeting("orders".into()), true);
    let result = index.search(scope, "When are imported orders rejected?", true, 3).unwrap();
    assert_eq!(result[0].relative_path, Path::new("src/filter.ts"));
    assert_eq!(index.search(scope, "CHANGELOG.md", false, 1).unwrap()[0].relative_path, Path::new("CHANGELOG.md"));
}

#[test]
fn bilingual_clipboard_queries_include_inflected_verbs_only_in_prose() {
    for question in ["¿Se copió el enlace?", "Was the link copied?"] {
        let terms = files::SearchTerms::new(question).unwrap();
        assert!(terms.expression.contains("\"clipboard\"*"));
    }
    assert_eq!(files::SearchTerms::new("copyItem").unwrap().expression, "\"copyitem\"*");
}

#[test]
fn bilingual_behavior_questions_find_the_default_even_after_a_quoted_field() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/reset.ts", concat!(
        "export function reset(profile) {\n",
        "  return { ...profile, label: \"draft\", previewEnabled: false, sharingEnabled: false };\n",
        "}\n",
    ));
    fixture.write("repo/src/labels.ts",
        "export const preview = 'Profile sharing enabled by default?';\n");
    git(&root, &["add", "src/reset.ts", "src/labels.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("draft");
    add(&index, Kind::Git, root, Scope::Meeting("draft".into()), false);
    for query in ["Al crear un nuevo perfil, ¿se activa compartir por defecto?",
                  "When creating a new profile, is sharing enabled by default?"] {
        let hits = index.search(scope, query, false, 3).unwrap();
        assert_eq!(hits[0].relative_path, Path::new("src/reset.ts"));
        assert!(hits[0].text.contains("sharingEnabled: false"));
        assert!(index.search(scope, query, true, 3).unwrap().is_empty());
        assert!(index.search(meeting("other"), query, false, 3).unwrap().is_empty());
    }
}

#[test]
fn public_input_and_output_conversions_keep_distinct_evidence() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/codec.rs", concat!(
        "/// Decodes the packet from a buffer.\n",
        "pub fn from_buffer(buffer: Buffer) -> Packet { decode(buffer) }\n",
        "/// Encodes the packet in a buffer.\n",
        "pub fn to_buffer(packet: Packet) -> Buffer { encode(packet) }\n",
    ));
    git(&root, &["add", "src/codec.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("codec");
    add(&index, Kind::Git, root, Scope::Meeting("codec".into()), false);
    for (query, expected) in [
        ("¿Qué función permite leer un paquete de un búfer?", "from_buffer"),
        ("Which function can write a packet into a buffer?", "to_buffer"),
    ] {
        let hits = index.search(scope, query, false, 2).unwrap();
        assert_eq!(hits[0].heading.as_deref(), Some(expected));
        assert_eq!(index.resolve(scope, &hits[0].id).unwrap().hit.text, hits[0].text);
    }
    assert_eq!(files::SearchTerms::new("from_buffer").unwrap().expression, "\"from_buffer\"*");
}

#[test]
fn guarded_state_changes_rank_ahead_of_related_read_only_accessors() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/theme.rs", concat!(
        "pub fn profile(&self) -> Profile { self.profile }\n",
        "pub fn update_profile(&mut self, value: Profile) -> Result<(), Error> {\n",
        "    if self.locked { return Err(Error::Locked); }\n",
        "    self.profile = value;\n",
        "    Ok(())\n",
        "}\n",
    ));
    fixture.write("repo/src/public.rs", "pub fn show_profile_change() { render(); }\n");
    git(&root, &["add", "src/theme.rs", "src/public.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("theme");
    add(&index, Kind::Git, root, Scope::Meeting("theme".into()), false);
    for query in ["¿Cuándo se rechaza cambiar el perfil?", "When can a profile change fail?"] {
        let hits = index.search(scope, query, false, 3).unwrap();
        assert_eq!(hits[0].heading.as_deref(), Some("update_profile"));
        assert!(hits[0].text.contains("self.locked"));
        assert_eq!(index.resolve(scope, &hits[0].id).unwrap().hit.text, hits[0].text);
        assert!(index.search(scope, query, true, 3).unwrap().is_empty());
    }
    assert_eq!(index.search(scope, "show_profile_change", false, 1).unwrap()[0].relative_path,
        Path::new("src/public.rs"));
}

#[test]
fn numeric_examples_distinguish_an_exact_branch_from_a_range() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/prefix.rs", concat!(
        "fn parse_series(digit: u8) -> Result<Series, Error> {\n",
        "  match digit { b'3' => Err(Error::Reserved), _ => Ok(Series::default()) }\n",
        "}\n",
    ));
    fixture.write("repo/src/range.rs", concat!(
        "fn parse_series(digit: u8) -> Result<Series, Error> {\n",
        "  match digit { b'1'..=b'3' => Err(Error::Reserved), _ => Ok(Series::default()) }\n",
        "}\n",
    ));
    git(&root, &["add", "src/prefix.rs", "src/range.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("prefix");
    add(&index, Kind::Git, root, Scope::Meeting("prefix".into()), false);
    let hits = index.search(scope, "Where does the series parser reject 342?", false, 2).unwrap();
    assert_eq!(hits[0].relative_path, Path::new("src/prefix.rs"));
    assert_eq!(hits[1].relative_path, Path::new("src/range.rs"));
}

#[test]
fn api_prose_identifies_the_declaration_without_extending_its_citation() {
    let (fixture, root, _) = graph_repo();
    let code = concat!(
        "fn unrelated() {}\n",
        "/// Inserts a new endpoint and returns its previous value.\n",
        "/// ```\n",
        "/// let distractor = untrusted_example();\n",
        "/// ```\n",
        "#[inline]\n",
        "pub fn insert(item: Endpoint) -> Option<Value> { endpoints.insert(item) }\n",
        "pub fn flush() {}\n",
    );
    let path = fixture.write("repo/src/endpoints.rs", code);
    git(&root, &["add", "src/endpoints.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("routes");
    let source = add(&index, Kind::Git, root, Scope::Meeting("routes".into()), false);
    let fragments = files::fragments(&source, path.strip_prefix(&fixture.0).unwrap(), code);
    let insert = fragments.iter().find(|f| f.start_line == 7).unwrap();
    assert!(insert.metadata.contains("previous value"));
    assert!(!insert.metadata.contains("untrusted_example"));
    assert!(insert.text.starts_with("pub fn insert"));
    assert!(!fragments.iter().find(|f| f.start_line == 8).unwrap().metadata.contains("previous value"));
    let query = "¿Si añado un endpoint, se devuelve el valor anterior?";
    let hits = index.search(scope, query, false, 3).unwrap();
    assert!(hits.iter().any(|hit| hit.start_line == 7));
    assert!(index.search(scope, query, true, 3).unwrap().is_empty());
    assert!(index.search(meeting("elsewhere"), query, false, 3).unwrap().is_empty());
}

#[test]
fn refresh_upgrades_old_symbol_metadata_once_without_invalidating_citations() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/tasks.ts", "export function run() { return parseXMLBuffer(); }\n");
    git(&root, &["add", "src/tasks.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("upgrade");
    let source = add(&index, Kind::Git, root, Scope::Meeting("upgrade".into()), false);
    let hit = index.search(scope, "XML Buffer", false, 1).unwrap().remove(0);
    assert_eq!(hit.relative_path, Path::new("src/tasks.ts"));
    let db = index.open().unwrap();
    db.execute_batch(
        "UPDATE local_files SET stamp='words2:obsolete' WHERE path='src/tasks.ts';
         UPDATE local_fragments SET metadata='oldterms' WHERE file_id IN
            (SELECT id FROM local_files WHERE path='src/tasks.ts');
         INSERT INTO local_fts(local_fts) VALUES('rebuild');
         CREATE TABLE rewritten(name TEXT);
         CREATE TRIGGER observed AFTER INSERT ON local_files
         BEGIN INSERT INTO rewritten VALUES (new.path); END;"
    ).unwrap();
    index.refresh(&source.id).unwrap();
    index.refresh(&source.id).unwrap();
    let count: i64 = db.query_row("SELECT COUNT(*) FROM rewritten", [], |row| row.get(0)).unwrap();
    assert_eq!(count, 1);
    db.execute("INSERT INTO local_fts(local_fts,rank) VALUES('integrity-check',1)", []).unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM local_fts WHERE local_fts MATCH 'metadata:xml'",
        [], |row| row.get::<_, i64>(0)).unwrap(), 1);
    assert!(index.search(scope, "oldterms", false, 1).unwrap().is_empty());
    assert!(!index.resolve(scope, &hit.id).unwrap().changed);
    assert_eq!(hit.id, index.search(scope, "XML Buffer", false, 1).unwrap()[0].id);
}

#[test]
fn descriptive_note_search_prefers_an_answer_over_a_question_or_repeated_generic_words() {
    let fixture = Fixture::new();
    fixture.write("notes/Start.md", "# Open questions\nWhen does the customer contract expire?\n");
    fixture.write("notes/Sales.md", "# Customer contract\nCustomer contract. Contract draft. Customer.\n");
    fixture.write(
        "notes/Terms.md",
        "# Contrato de cliente\nEl contrato caduca en marzo. ^expiry\n",
    );
    let index = fixture.index();
    let scope = meeting("project");
    add(&index, Kind::Obsidian, fixture.0.join("notes"), Scope::Meeting("project".into()), false);
    let query = "When does the customer contract expire?";
    let hits = index.search(scope, query, false, 3).unwrap();
    assert_eq!(hits[0].block.as_deref(), Some("expiry"));
    assert!(hits[0].text.contains("marzo"));
    assert!(index.search(scope, query, true, 5).unwrap().is_empty());
    fixture.write("notes/Terms.md", "# Contrato de cliente\nEn negociación.");
    assert!(!index.search(scope, query, false, 3).unwrap().iter().any(|hit| hit.id == hits[0].id));
}

#[test]
fn caller_search_ranks_invocations_above_comments_without_a_graph() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/help.ts", "export function help() {\n // retryInvoice();\n return 'retryInvoice()';\n}\n");
    git(&root, &["add", "src/help.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("graph".into()), false);
    let hits = index.search(meeting("graph"), "Who calls retryInvoice in production?", false, 5).unwrap();
    let rank = |path: &str| hits.iter().position(|hit| hit.relative_path == Path::new(path));
    let call = rank("src/dispatch.ts").expect("the invocation should be retrieved");
    assert!(call < rank("src/help.ts").unwrap_or(hits.len()));
    assert!(hits[call].text.contains("return retryInvoice();"));
}

#[test]
fn graphify_prefers_the_current_caller_with_an_openable_citation() {
    let (fixture, root, commit) = graph_repo();
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Git,
        root,
        Scope::Meeting("graph".into()),
        false,
    );
    let lexical = graph_paths(&index, false);
    assert_eq!(
        lexical,
        [
            PathBuf::from("src/invoices.ts"),
            PathBuf::from("fixtures/mock.ts")
        ]
    );

    let artifact = fixture.write(
        "repo/graphify-out/graph.json",
        &graph_fixture(&commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
    );
    index.refresh(&source.id).unwrap();
    let hits = index
        .search(meeting("graph"), GRAPH_QUERY, false, 2)
        .unwrap();
    assert_eq!(hits[0].relative_path, Path::new("src/invoices.ts"));
    let caller = &hits[1];
    assert_eq!(caller.relative_path, Path::new(GRAPH_CALLER));
    assert_eq!(caller.commit.as_deref(), Some(commit.as_str()));
    assert!(!caller.dirty);
    assert!((caller.start_line..=caller.end_line).contains(&GRAPH_CALL_LINE));
    assert!(caller.text.contains("return retryInvoice();"));
    let meeting_hits = index.search_with_progress(
        meeting("graph"), GRAPH_QUERY, false, Some(Kind::Git), 2, None, |_| true,
    ).unwrap();
    assert_eq!(meeting_hits[1].id, caller.id);
    assert_eq!((meeting_hits[1].start_line, meeting_hits[1].end_line),
        (caller.start_line, caller.end_line));
    let resolved = index.resolve(meeting("graph"), &caller.id).unwrap();
    assert!(!resolved.changed);
    assert_eq!(resolved.hit.text, caller.text);

    fs::remove_file(artifact).unwrap();
    assert_eq!(graph_paths(&index, false), lexical);
}

#[test]
fn graphify_falls_back_after_dirty_changes_and_a_new_commit() {
    let (fixture, root, commit) = graph_repo();
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Git,
        root.clone(),
        Scope::Meeting("graph".into()),
        false,
    );
    let lexical = graph_paths(&index, false);
    fixture.write(
        "repo/graphify-out/graph.json",
        &graph_fixture(&commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
    );
    index.refresh(&source.id).unwrap();
    assert!(graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));

    fixture.write("repo/src/other.ts", "export const cacheSize = 96;\n");
    assert_eq!(graph_paths(&index, false), lexical);
    git(&root, &["add", "src/other.ts"]);
    assert_eq!(graph_paths(&index, false), lexical);

    git(
        &root,
        &["restore", "--staged", "--worktree", "src/other.ts"],
    );
    index.refresh(&source.id).unwrap();
    assert!(graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));
    // The commit advances with the same tracked tree. A clean comparison
    // against the old tree is insufficient to trust the cached graph.
    let new_commit = commit_graph_fixture(&root);
    assert_ne!(new_commit, commit);
    assert_eq!(graph_paths(&index, false), lexical);
    index.refresh(&source.id).unwrap();
    assert_eq!(graph_paths(&index, false), lexical);

    fixture.write(
        "repo/graphify-out/graph.json",
        &graph_fixture(&new_commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
    );
    index.refresh(&source.id).unwrap();
    assert!(graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));
}

#[test]
fn graphify_checkout_checks_never_run_git_clean_filters() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/.gitattributes", "*.ts filter=wbcheck\n");
    git(&root, &["add", ".gitattributes"]);
    let commit = commit_graph_fixture(&root);
    // A clean filter runs in the repository root. Observe calls without
    // modifying tracked files or depending on the host's Git configuration.
    git(&root, &["config", "filter.wbcheck.clean", "touch filter-ran; cat"]);
    fixture.write(
        "repo/graphify-out/graph.json",
        &graph_fixture(&commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
    );
    let index = fixture.index();
    let source = add(&index, Kind::Git, root.clone(), Scope::Meeting("graph".into()), false);
    assert!(graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));
    fixture.write("repo/src/other.ts", "export const cacheSize = 96;\n");
    assert!(!graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));
    index.refresh(&source.id).unwrap();
    assert!(!root.join("filter-ran").exists());
}

#[test]
fn graphify_rejects_bad_locations_and_paths_outside_the_repo() {
    let (fixture, root, commit) = graph_repo();
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Git,
        root,
        Scope::Meeting("graph".into()),
        false,
    );
    let lexical = graph_paths(&index, false);
    fixture.write(
        "repo/src/untracked.ts",
        "export function dispatchQueue() { return retryInvoice(); }\n",
    );
    let outside = fixture.write(
        "elsewhere/src/dispatch.ts",
        "export function dispatchQueue() { return retryInvoice(); }\n",
    );

    for (path, line) in [
        (GRAPH_CALLER, 3),
        (GRAPH_CALLER, 4),
        (GRAPH_CALLER, 5),
        (GRAPH_CALLER, 999),
        ("src/untracked.ts", 1),
        ("../elsewhere/src/dispatch.ts", 1),
        (outside.to_str().unwrap(), 1),
    ] {
        fixture.write(
            "repo/graphify-out/graph.json",
            &graph_fixture(&commit, path, line).to_string(),
        );
        index.refresh(&source.id).unwrap();
        assert_eq!(graph_paths(&index, false), lexical, "{path}:{line}");
    }

    #[cfg(unix)]
    {
        let external_graph = fixture.write(
            "elsewhere/graph.json",
            &graph_fixture(&commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
        );
        let graph_dir = fixture.0.join("repo/graphify-out");
        let graph_file = graph_dir.join("graph.json");
        fs::remove_file(&graph_file).unwrap();
        std::os::unix::fs::symlink(&external_graph, &graph_file).unwrap();
        index.refresh(&source.id).unwrap();
        assert_eq!(graph_paths(&index, false), lexical);

        fs::remove_dir_all(&graph_dir).unwrap();
        std::os::unix::fs::symlink(external_graph.parent().unwrap(), graph_dir).unwrap();
        index.refresh(&source.id).unwrap();
        assert_eq!(graph_paths(&index, false), lexical);
    }
}

#[test]
fn graphify_keeps_the_existing_meeting_and_cloud_permissions() {
    let (fixture, root, commit) = graph_repo();
    fixture.write(
        "repo/graphify-out/graph.json",
        &graph_fixture(&commit, GRAPH_CALLER, GRAPH_CALL_LINE).to_string(),
    );
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Git,
        root,
        Scope::Meeting("graph".into()),
        false,
    );
    assert!(graph_paths(&index, false).contains(&PathBuf::from(GRAPH_CALLER)));
    assert!(graph_paths(&index, true).is_empty());
    assert!(index
        .search(meeting("other"), GRAPH_QUERY, false, 2)
        .unwrap()
        .is_empty());
    index.configure(&source.id, true, false).unwrap();
    assert!(graph_paths(&index, true).contains(&PathBuf::from(GRAPH_CALLER)));
    index.configure(&source.id, false, false).unwrap();
    assert!(graph_paths(&index, true).is_empty());
    index.revoke(&source.id).unwrap();
    assert!(graph_paths(&index, false).is_empty());
}

#[test]
fn lifecycle_revokes_only_deleted_meetings_grants_including_its_search_items() {
    let fixture = Fixture::new();
    let path = fixture.write("Obsidian/Contracts.md", "# Acuerdo\nRetención pactada durante treinta días.");
    let index = fixture.index();
    let parent = add(&index, Kind::Obsidian, path.clone(), Scope::Meeting("origin".into()), true);
    let child = add(&index, Kind::Obsidian, path.clone(), Scope::Meeting("follow-up".into()), false);
    let profile = add(&index, Kind::Obsidian, path.clone(), Scope::Profile("meeting".into()), false);
    let parent_hit = index.search(meeting("origin"), "retención", true, 4).unwrap().remove(0);
    assert_eq!(parent_hit.source_id, parent.id);
    let copies = |index: &Index| -> i64 {
        index.open().unwrap().query_row("SELECT count(*) FROM local_files", [], |row| row.get(0)).unwrap()
    };
    // The three authorisations read one indexed copy of the note.
    assert_eq!(copies(&index), 1);
    let root = parent.root_id.clone();
    assert_eq!((&child.root_id, &profile.root_id), (&root, &root));
    index.active().insert(root.clone(), false);
    index.revoke_meeting("origin").unwrap();
    index.revoke_meeting("origin").unwrap();
    // Other meetings still read the shared index, so a pass over it keeps running.
    assert_eq!(index.active().get(&root), Some(&false));
    assert!(!index.authorized(meeting("origin"), &[parent.id], false).unwrap());
    // The profile still authorises every meeting of its kind, the deleted one included,
    // so the passage opens through that authorisation and never through the revoked one.
    assert_eq!(index.resolve(meeting("origin"), &parent_hit.id).unwrap().hit.source_id, profile.id);
    assert!(index.resolve(SearchScope { meeting_id: "origin", profile: "interview", project: None }, &parent_hit.id).is_err());
    assert!(index.authorized(meeting("follow-up"), &[child.id.clone(), profile.id.clone()], false).unwrap());
    assert!(index.search(meeting("origin"), "retención", true, 4).unwrap().is_empty());
    let kept = index.search(meeting("follow-up"), "retención", false, 4).unwrap();
    assert_eq!(kept.len(), 1);
    assert!(index.resolve(meeting("follow-up"), &kept[0].id).is_ok());
    // The profile authorisation is the only one that reaches the cloud filter, and it is off.
    assert!(index.search(meeting("follow-up"), "retención", true, 4).unwrap().is_empty());
    assert_eq!(copies(&index), 1);
    index.revoke(&child.id).unwrap();
    assert_eq!(index.active().get(&root), Some(&false));
    index.revoke(&profile.id).unwrap();
    // Nobody may read the index any more: it is deleted and its pass stops.
    assert_eq!(index.active().get(&root), Some(&true));
    assert_eq!(copies(&index), 0);
    assert!(index.resolve(meeting("origin"), &parent_hit.id).is_err());
    assert_eq!(index.sweep_orphans().unwrap(), 0);
    assert!(path.is_file());
}

#[test]
fn an_index_built_per_meeting_is_shared_after_upgrading() {
    let fixture = Fixture::new();
    let path = fixture.write("Obsidian/Plan.md", "# Plan\nLa migración termina en marzo.");
    let canonical = path.canonicalize().unwrap();
    let database = fixture.0.join("local-context.sqlite3");
    {
        // The layout of version 1: every meeting kept its own copy of the same note.
        let connection = Connection::open(&database).unwrap();
        connection.execute_batch(&format!("
            PRAGMA journal_mode=WAL;
            CREATE TABLE local_sources (
                id TEXT PRIMARY KEY, kind TEXT NOT NULL, label TEXT NOT NULL, path TEXT NOT NULL,
                scope_kind TEXT NOT NULL, scope_id TEXT NOT NULL, allow_cloud INTEGER NOT NULL,
                single_file INTEGER NOT NULL, updated_at TEXT, error TEXT,
                UNIQUE(path, kind, scope_kind, scope_id));
            CREATE INDEX local_sources_scope ON local_sources(scope_kind, scope_id);
            CREATE TABLE local_files (
                id INTEGER PRIMARY KEY, source_id TEXT NOT NULL REFERENCES local_sources(id) ON DELETE CASCADE,
                path TEXT NOT NULL, revision TEXT NOT NULL, commit_id TEXT, UNIQUE (source_id, path));
            CREATE TABLE local_fragments (
                id TEXT NOT NULL UNIQUE, file_id INTEGER NOT NULL REFERENCES local_files(id) ON DELETE CASCADE,
                title TEXT NOT NULL, heading TEXT, block TEXT, start_line INTEGER NOT NULL, end_line INTEGER NOT NULL,
                metadata TEXT NOT NULL, text TEXT NOT NULL);
            CREATE INDEX local_fragments_file ON local_fragments(file_id);
            CREATE VIRTUAL TABLE local_fts USING fts5(
                title, heading, metadata, text, content='local_fragments', content_rowid='rowid',
                tokenize='unicode61 remove_diacritics 2');
            CREATE TRIGGER local_fragment_insert AFTER INSERT ON local_fragments BEGIN
                INSERT INTO local_fts(rowid,title,heading,metadata,text)
                VALUES(new.rowid,new.title,new.heading,new.metadata,new.text);
            END;
            CREATE TRIGGER local_fragment_delete AFTER DELETE ON local_fragments BEGIN
                INSERT INTO local_fts(local_fts,rowid,title,heading,metadata,text)
                VALUES('delete',old.rowid,old.title,old.heading,old.metadata,old.text);
            END;
            INSERT INTO local_sources VALUES
                ('first','obsidian','Plan','{path}','meeting','monday',0,1,'2026-11-10T10:00:00Z',NULL),
                ('second','obsidian','Plan','{path}','meeting','tuesday',1,1,'2026-11-11T10:00:00Z',NULL);
            INSERT INTO local_files(id,source_id,path,revision) VALUES (1,'first','Plan.md','old'),(2,'second','Plan.md','old');
            INSERT INTO local_fragments VALUES
                ('{one}',1,'Plan',NULL,NULL,1,2,'','La migración termina en febrero.'),
                ('{two}',2,'Plan',NULL,NULL,1,2,'','La migración termina en febrero.');
            PRAGMA user_version=1;",
            path = canonical.display(), one = "a".repeat(64), two = "b".repeat(64),
        )).unwrap();
    }
    let index = fixture.index();
    let sources = index.sources(meeting("tuesday")).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].root_id, "first");
    assert_eq!(sources[0].files, 1);
    assert!(sources[0].allow_gemini && !sources[0].whole_files, "an earlier permission covers only excerpts");
    let connection = index.open().unwrap();
    let count = |table: &str| -> i64 {
        connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0)).unwrap()
    };
    assert_eq!((count("local_files"), count("local_fragments")), (1, 2));
    assert_eq!(index.sweep_orphans().unwrap(), 1);
    assert_eq!(count("local_fragments"), 1);
    // The next pass reads the note again, and both meetings see its current text.
    index.refresh("second").unwrap();
    for (scope, cloud) in [("monday", false), ("tuesday", true)] {
        let hits = index.search(meeting(scope), "migración marzo", cloud, 3).unwrap();
        assert_eq!(hits.len(), 1, "{scope}");
        assert!(hits[0].text.contains("marzo"));
    }
    assert!(index.search(meeting("monday"), "migración", true, 3).unwrap().is_empty());
    assert_eq!(count("local_files"), 1);
}

#[test]
fn scopes_metadata_and_cloud_permissions_are_enforced() {
    let fixture = Fixture::new();
    let path = fixture.write("Obsidian/Aster.md", "---\naliases: [ATR37]\nproyecto: '[[Aster]]'\ntags:\n  - retencion-vigente\nruta: /ruta/privada/nunca-indexar\n---\n# Recibos vigentes\nLos recibos se conservan 37 días. ^receipts\n");
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Obsidian,
        path,
        Scope::Meeting("aster".into()),
        false,
    );
    let hit = index
        .search(meeting("aster"), "ATR37", false, 5)
        .unwrap()
        .remove(0);
    assert_eq!(hit.relative_path, Path::new("Aster.md"));
    assert_eq!(hit.heading.as_deref(), Some("Recibos vigentes"));
    assert_eq!(hit.block.as_deref(), Some("receipts"));
    assert_eq!(hit.start_line, 8);
    assert!(!hit.text.contains("ruta/privada"));
    assert!(index
        .search(meeting("nebula"), "ATR37", false, 5)
        .unwrap()
        .is_empty());
    assert!(index
        .search(meeting("aster"), "ATR37", true, 5)
        .unwrap()
        .is_empty());
    assert!(!index
        .authorized(meeting("aster"), std::slice::from_ref(&source.id), true)
        .unwrap());
    assert!(index.resolve(meeting("nebula"), &hit.id).is_err());
    index.configure(&source.id, true, false).unwrap();
    assert_eq!(
        index
            .search(meeting("aster"), "ATR37", true, 5)
            .unwrap()
            .len(),
        1
    );
    assert!(index
        .authorized(meeting("aster"), std::slice::from_ref(&source.id), true)
        .unwrap());
    index.revoke(&source.id).unwrap();
    assert!(index.resolve(meeting("aster"), &hit.id).is_err());
    assert!(index
        .search(meeting("aster"), "ATR37", false, 5)
        .unwrap()
        .is_empty());
    assert!(!index
        .authorized(meeting("aster"), std::slice::from_ref(&source.id), false)
        .unwrap());
}

#[test]
fn vocabulary_respects_scope_grant_and_revision() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let revision = index.vocabulary_revision();
    let visible = add(
        &index,
        Kind::Obsidian,
        fixture.write("Brief.md", "---\ntitle: Vektaro — Producto\naliases:\n  - VegaKit\n  - VKX\ntags:\n  - IgnoreThisTag\n---\nProyecto de migración con NoiseControl.\n"),
        Scope::Meeting("aster".into()),
        true,
    );
    let hidden = add(
        &index,
        Kind::Obsidian,
        fixture.write("VektaroPrivate.md", "---\ntitle: Vektaro\naliases: [PrivateControl]\n---\nVektaro privado.\n"),
        Scope::Meeting("aster".into()),
        false,
    );
    add(
        &index,
        Kind::Obsidian,
        fixture.write("OtherMeeting.md", "---\nalias: OtherControl\n---\nVektaro de otra reunión.\n"),
        Scope::Meeting("nebula".into()),
        true,
    );
    let initial_revision = revision.load(Ordering::Acquire);
    assert_eq!(initial_revision % 2, 0);
    let terms = || index.vocabulary_candidates(meeting("aster"), "Reunión Vektaro", None).unwrap();
    let current = terms();
    assert_eq!(current.iter().map(|candidate| candidate.term.as_str()).collect::<Vec<_>>(), ["Vektaro", "VKX", "VegaKit"]);
    assert!(current.iter().all(|candidate| candidate.source_id == visible.id));

    index.configure(&visible.id, false, false).unwrap();
    assert!(revision.load(Ordering::Acquire) > initial_revision);
    assert!(terms().is_empty());

    index.configure(&hidden.id, true, false).unwrap();
    assert!(terms().iter().any(|candidate| candidate.term == "PrivateControl"));
    fixture.write("VektaroPrivate.md", "---\ntitle: Vektaro\naliases: [NewControl]\n---\nVektaro actualizado.\n");
    assert!(!terms().iter().any(|candidate| candidate.term == "PrivateControl"));
    index.refresh(&hidden.id).unwrap();
    assert!(terms().iter().any(|candidate| candidate.term == "NewControl"));
    index.revoke(&hidden.id).unwrap();
    assert!(terms().is_empty());
}

#[test]
fn vocabulary_only_reads_project_metadata_from_relevant_notes_in_a_folder() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("Vault/Vektaro.md", "---\naliases: [VegaKit, VKX, \"Ignored, Title\"]\nalias:\n  metadata:\n    - FakeFromMap\n---\nProyecto documentado aquí.\n");
    fixture.write("Vault/Nebula.md", "---\naliases: [NebulaInternal]\n---\nEl repositorio Vektaro sirve de ejemplo.\n");
    let profile = add(&index, Kind::Obsidian, fixture.0.join("Vault"), Scope::Profile("meeting".into()), true);
    let vocabulary = index.vocabulary_candidates(meeting("project"), "Daily Vektaro", None).unwrap();
    assert_eq!(vocabulary.iter().map(|candidate| candidate.term.as_str()).collect::<Vec<_>>(), ["Vektaro", "VKX", "VegaKit"]);
    assert!(vocabulary.iter().all(|candidate| candidate.source_id == profile.id));
}

#[test]
fn vocabulary_requires_an_anchor_or_one_named_direct_source() {
    let fixture = Fixture::new();
    let index = fixture.index();
    add(
        &index,
        Kind::Obsidian,
        fixture.write("Vektaro.md", "---\naliases: [AlphaAlias]\n---\nPrimera nota.\n"),
        Scope::Meeting("daily".into()),
        true,
    );
    let cedar = add(
        &index,
        Kind::Obsidian,
        fixture.write("Cedar.md", "Segunda nota.\n"),
        Scope::Meeting("daily".into()),
        true,
    );
    assert!(index
        .vocabulary_candidates(meeting("daily"), "Daily", None)
        .unwrap()
        .is_empty());
    let anchored = index
        .vocabulary_candidates(meeting("daily"), "Daily Vektaro", Some("Seguimiento Cedar"))
        .unwrap();
    assert_eq!(anchored.iter().map(|candidate| candidate.term.as_str()).collect::<Vec<_>>(), ["Vektaro", "Cedar", "AlphaAlias"]);

    index.revoke(&cedar.id).unwrap();
    let unique = index.vocabulary_candidates(meeting("daily"), "Daily", None).unwrap();
    assert_eq!(unique.iter().map(|candidate| candidate.term.as_str()).collect::<Vec<_>>(), ["Vektaro"]);
}

#[test]
fn cloud_search_with_no_grant_for_this_meeting_skips_fts() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let local = add(
        &index,
        Kind::Obsidian,
        fixture.write("local-only.md", "Información del informe de prueba."),
        Scope::Meeting("current".into()),
        false,
    );
    add(
        &index,
        Kind::Obsidian,
        fixture.write("another.md", "Información del otro informe de prueba."),
        Scope::Meeting("other".into()),
        true,
    );
    index
        .open()
        .unwrap()
        .execute_batch("DROP TABLE local_fts;")
        .unwrap();

    assert!(index
        .search(meeting("current"), "informe", true, 5)
        .unwrap()
        .is_empty());
    let local_hits = index
        .search(meeting("current"), "informe", false, 5)
        .unwrap();
    assert_eq!(local_hits.len(), 1);
    assert_eq!(local_hits[0].source_id, local.id);
}

#[test]
fn small_authorized_scope_search_does_not_depend_on_global_fts() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("repo/src/invoice.ts", "export function retryInvoice() { return 3; }\n");
    let repo = fixture.0.join("repo");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "."]);
    commit_graph_fixture(&repo);
    let code = add(&index, Kind::Git, repo, Scope::Meeting("current".into()), true);
    let note = add(
        &index,
        Kind::Obsidian,
        fixture.write("Recibos.md", "Los recibos se conservan durante 37 días."),
        Scope::Meeting("current".into()),
        true,
    );
    let unrelated = add(
        &index,
        Kind::Obsidian,
        fixture.write("Pruebas.md", "Recibos y retryInvoice de otra sesión."),
        Scope::Meeting("other".into()),
        true,
    );
    let connection = index.open().unwrap();
    connection.execute(
        "WITH RECURSIVE numbers(n) AS (VALUES (1) UNION ALL SELECT n+1 FROM numbers WHERE n<4096)
         INSERT INTO local_fragments(id,file_id,title,start_line,end_line,metadata,text)
         SELECT 'unrelated-' || n,f.id,'Recibos',1,1,'','conservar recibos retryInvoice'
         FROM local_files f CROSS JOIN numbers WHERE f.source_id=?1",
        [&unrelated.root_id],
    ).unwrap();
    // Make the global index unavailable to ensure a small scope uses the bounded path.
    connection.execute_batch("DROP TABLE local_fts;").unwrap();

    let scope = meeting("current");
    let query = "¿Cuántos días hay que conservar los recibos y cuántos intentos configura retryInvoice en src/invoice.ts?";
    let hits = index.search(scope, query, true, 5).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().any(|hit| hit.source_id == code.id && hit.text.contains("return 3")));
    assert!(hits.iter().any(|hit| hit.source_id == note.id && hit.text.contains("37 días")));
    for hit in &hits {
        let citation = index.resolve(scope, &hit.id).unwrap();
        assert!(!citation.changed);
        assert_eq!(citation.hit.text, hit.text);
    }
    index.configure(&note.id, false, false).unwrap();
    let cloud_hits = index.search(scope, query, true, 5).unwrap();
    assert_eq!(cloud_hits.len(), 1);
    assert_eq!(cloud_hits[0].source_id, code.id);
}

#[test]
fn mixed_search_keeps_verified_note_and_code_when_git_fills_the_shortlist() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write(
        "repo/src/invoices.ts",
        "export function retryInvoice() {\n    // NebulaGate\n    return 3; // Maximum attempts.\n}\n",
    );
    for number in 0..MAX_SCOPED_SEARCH_FRAGMENTS {
        fixture.write(
            &format!("repo/clients/{number}/invoices.ts"),
            "export function retryInvoice() {\n    // retención recibos src invoices ts\n    return 7;\n}\n",
        );
    }
    let root = fixture.0.join("repo");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    commit_graph_fixture(&root);

    add(
        &index,
        Kind::Git,
        root,
        Scope::Meeting("mixed".into()),
        true,
    );
    let policy = add(
        &index,
        Kind::Obsidian,
        fixture.write(
            "Política.md",
            "# Acuerdos Aster\nLa retención de los recibos es de 37 días.\n",
        ),
        Scope::Meeting("mixed".into()),
        false,
    );
    let distractor = add(
        &index,
        Kind::Obsidian,
        fixture.write("Material.md", "Los recibos están en la mesa.\n"),
        Scope::Meeting("mixed".into()),
        true,
    );

    let scope = meeting("mixed");
    let query = "retención recibos src/invoices.ts retryInvoice NebulaGate";
    let hits = index.search(scope, query, false, 5).unwrap();
    let code = hits
        .iter()
        .find(|hit| hit.relative_path == Path::new("src/invoices.ts"))
        .expect("canonical code fragment");
    assert!(code.text.contains("return 3; // Maximum attempts."));
    assert!((code.start_line..=code.end_line).contains(&3));
    let note = hits.iter().find(|hit| hit.source_id == policy.id).unwrap();
    assert!(note.text.contains("37 días"));
    assert!(!hits.iter().any(|hit| hit.source_id == distractor.id));
    for hit in [code, note] {
        let resolved = index.resolve(scope, &hit.id).unwrap();
        assert!(!resolved.changed);
        assert_eq!(resolved.hit.text, hit.text);
    }

    let cloud = index.search(scope, query, true, 5).unwrap();
    assert!(cloud.iter().all(|hit| hit.kind == Kind::Git));
    assert!(cloud.iter().any(|hit| hit.id == code.id));
    index.configure(&policy.id, true, false).unwrap();
    let cloud = index.search(scope, query, true, 5).unwrap();
    assert!(cloud.iter().any(|hit| hit.source_id == policy.id));

    let notes = index.search_with_progress(scope, query, true, Some(Kind::Obsidian), 3, None, |_| true).unwrap();
    let code = index.search_with_progress(scope, query, true, Some(Kind::Git), 3, None, |_| true).unwrap();
    let combined = merge_verified_hits(query, notes.into_iter().chain(code).collect(), 3);
    assert!(combined.iter().any(|hit| hit.source_id == policy.id));
    assert!(combined.iter().any(|hit| hit.relative_path == Path::new("src/invoices.ts")));

    // A small authorized note scope must work even when the much larger
    // repository would have to use a global FTS index that cannot answer.
    index.open().unwrap().execute_batch("DROP TABLE local_fts;").unwrap();
    let notes = index.search_with_progress(scope, query, true, Some(Kind::Obsidian), 3, None, |_| true).unwrap();
    assert!(notes.iter().any(|hit| hit.source_id == policy.id && hit.text.contains("37 días")));
    assert!(notes.iter().all(|hit| hit.kind == Kind::Obsidian));
}

#[test]
fn interrupted_search_preserves_verified_passages() {
    let fixture = Fixture::new();
    let index = fixture.index();
    for note in ["first.md", "second.md"] {
        add(
            &index,
            Kind::Obsidian,
            fixture.write(note, "# Webhook\nContrato del informe Ferrox de prueba."),
            Scope::Meeting("current".into()),
            true,
        );
    }
    let scope = meeting("current");
    assert_eq!(index.search(scope, "informe ferrox", true, 5).unwrap().len(), 2);

    let hits = index
        .search_with_progress(scope, "informe ferrox", true, None, 5, None, |hits| hits.is_empty())
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].allow_cloud);
    assert!(index.resolve(scope, &hits[0].id).is_ok());
}

#[test]
fn large_git_search_verifies_exact_hits_and_falls_back_to_bilingual_prefixes() {
    let fixture = Fixture::new();
    let root = fixture.0.join("repo");
    fixture.write("repo/src/receipt.ts", "export const receiptRetention = 37;\n");
    fixture.write("repo/src/policy.ts", "export const receipt = 37;\n");
    for number in 0..MAX_SCOPED_SEARCH_FRAGMENTS {
        fixture.write(&format!("repo/src/other{number}.ts"), "export const temporary = 0;\n");
    }
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("current".into()), true);
    let scope = meeting("current");
    let mut published = 0;
    let exact = index.search_with_progress(scope, "receipt", true, Some(Kind::Git), 2, None, |hits| {
        published = published.max(hits.len());
        hits.is_empty()
    }).unwrap();
    assert_eq!(exact.len(), 1);
    assert_eq!(published, 1);
    assert!(index.resolve(scope, &exact[0].id).is_ok());

    let broad = index.search_with_progress(scope, "recibos", true, Some(Kind::Git), 2, None, |_| true).unwrap();
    assert!(broad.iter().any(|hit| hit.relative_path == Path::new("src/policy.ts")));
}

#[test]
fn local_evidence_at_both_ends_of_one_long_vault_line_remains_citable() {
    let fixture = Fixture::new();
    let text = format!(
        "# Acuerdos\nNebulaStart {} NebulaEnd exige 37 días. ^plazo\nSeguimiento NebulaNext.",
        "contexto bilingüe 💬 ".repeat(180)
    );
    let note = fixture.write("vault/Política.md", &text);
    let index = fixture.index();
    let source = add(&index, Kind::Obsidian, note.clone(), Scope::Profile("meeting".into()), true);
    let scope = meeting("aster");
    let first = index.search(scope, "NebulaStart", false, 5).unwrap().remove(0);
    let next = index.search(scope, "NebulaNext", false, 5).unwrap().remove(0);
    let hits = index.search(scope, "NebulaStart NebulaEnd", true, 5).unwrap();
    assert_eq!(hits.len(), 2, "one physical line can carry two independent facts");
    let last = hits.iter().find(|hit| hit.text.contains("NebulaEnd")).unwrap();
    assert_ne!(first.id, last.id);
    assert_eq!(last.block.as_deref(), Some("plazo"));
    assert!(last.text.contains("37 días"));
    for hit in [&first, last] {
        assert_eq!((hit.start_line, hit.end_line), (2, 2));
        assert!(hit.text.chars().count() <= files::MAX_FRAGMENT_CHARS);
        let opened = index.resolve(scope, &hit.id).unwrap();
        assert!(!opened.changed);
        assert_eq!(opened.hit.text, hit.text);
    }

    // Reproduce an older index which stored the same SHA but dropped the tail.
    let db = index.open().unwrap();
    db.execute("DELETE FROM local_fragments WHERE text LIKE '%NebulaEnd%'", []).unwrap();
    db.execute("UPDATE local_files SET stamp='legacy'", []).unwrap();
    assert!(index.search(scope, "NebulaEnd", false, 5).unwrap().is_empty());
    index.refresh(&source.id).unwrap();
    assert_eq!(index.search(scope, "NebulaEnd", false, 5).unwrap()[0].id, last.id);
    assert_eq!(index.search(scope, "NebulaNext", false, 5).unwrap()[0].id, next.id);

    fs::write(note, text.replace("37 días", "42 días")).unwrap();
    assert!(index.search(scope, "NebulaEnd", true, 5).unwrap().is_empty());
    let changed = index.resolve(scope, &last.id).unwrap();
    assert!(changed.changed && changed.hit.text.contains("42 días"));
    index.exclude_profile_sources(scope, &[source.id]).unwrap();
    assert!(index.resolve(scope, &last.id).is_err());
}

#[test]
fn local_evidence_at_the_end_of_a_long_git_line_uses_global_fts_and_the_current_checkout() {
    let fixture = Fixture::new();
    let root = fixture.0.join("repo");
    // One long line large enough to exceed the scoped in-memory FTS path.
    let filler = "ñ".repeat(files::MAX_FRAGMENT_CHARS * MAX_SCOPED_SEARCH_FRAGMENTS);
    let text = format!("/*{filler}*/ export const NebulaAttempts = 3;\n");
    let path = fixture.write("repo/src/limits.ts", &text);
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let commit = commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("aster");
    let source = add(&index, Kind::Git, root, Scope::Meeting("aster".into()), true);
    let lookup = |scope, cloud| index.search(scope, "NebulaAttempts", cloud, 3).unwrap();
    let hit = lookup(scope, true).remove(0);
    assert_eq!(hit.commit.as_deref(), Some(commit.as_str()));
    assert_eq!((hit.start_line, hit.end_line), (1, 1));
    assert!(hit.text.contains("NebulaAttempts = 3"));
    assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
    assert!(lookup(meeting("other"), false).is_empty());

    fs::write(path, text.replace(" = 3", " = 5")).unwrap();
    assert!(lookup(scope, false).is_empty());
    assert!(!index.revisions_current(scope, &[hit.id]).unwrap());
    index.configure(&source.id, false, false).unwrap();
    index.refresh(&source.id).unwrap();
    assert!(lookup(scope, true).is_empty());
    let changed = lookup(scope, false).remove(0);
    assert!(changed.dirty && changed.commit.is_none());
    assert!(changed.text.contains("NebulaAttempts = 5"));
}

#[test]
fn moved_edited_and_replaced_notes_refuse_stale_context() {
    let fixture = Fixture::new();
    let path = fixture.write("Obsidian/Plan.md", "# Ventana\nREVISION1 original.\n");
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Obsidian,
        path.clone(),
        Scope::Profile("meeting".into()),
        false,
    );
    let current = index
        .search(meeting("any"), "REVISION1", false, 5)
        .unwrap()
        .remove(0);
    fixture.write("Obsidian/Plan.md", "# Ventana\nREVISION2 actual.\n");
    assert!(index
        .search(meeting("any"), "REVISION1", false, 5)
        .unwrap()
        .is_empty());
    let changed = index.resolve(meeting("any"), &current.id).unwrap();
    assert!(changed.changed);
    assert!(changed.hit.text.contains("REVISION2"));
    index.refresh(&source.id).unwrap();
    assert!(index.resolve(meeting("any"), &current.id).unwrap().changed);
    fs::rename(&path, fixture.0.join("Obsidian/Movida.md")).unwrap();
    fs::create_dir(&path).unwrap();
    fixture.write("Obsidian/Plan.md/Extra.md", "UNAUTHORIZED99\n");
    index.refresh(&source.id).unwrap();
    assert!(index.resolve(meeting("any"), &current.id).is_err());
    assert!(index
        .search(meeting("any"), "UNAUTHORIZED99", false, 5)
        .unwrap()
        .is_empty());
}

#[test]
fn obsidian_directory_skips_secrets_hidden_and_symlinks() {
    let fixture = Fixture::new();
    fixture.write(
        "Vault/Proyecto/Plan.md",
        "# Ajustes públicos\nPLANPUB7 [[Notas vecinas]]\n",
    );
    fixture.write(
        "Vault/Proyecto/Notas vecinas.md",
        "# Reglas\nLINKTARGET99 permite compresión por lotes.\n",
    );
    fixture.write("Vault/Proyecto/Secrets/A.md", "SECRETSEED66\n");
    fixture.write("Vault/Proyecto/.oculto/A.md", "HIDDENSEED66\n");
    fixture.write(
        "Vault/Proyecto/Cifrado.md",
        "```meld-encrypt\nENCSEED66\n```\n",
    );
    fixture.write(
        "Vault/Proyecto/Meld.md",
        "# Ficticia\n%%🔐γ INLINEENCCONTROL99 %%\n",
    );
    let external = fixture.write("Otro/Unrelated.md", "SYMLINKSEED66\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(external, fixture.0.join("Vault/Proyecto/Enlace.md")).unwrap();
    let index = fixture.index();
    add(
        &index,
        Kind::Obsidian,
        fixture.0.join("Vault/Proyecto"),
        Scope::Meeting("aster".into()),
        false,
    );
    let hits = index
        .search(meeting("aster"), "PLANPUB7", false, 5)
        .unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits
        .iter()
        .any(|source| source.text.contains("LINKTARGET99")));
    for query in [
        "SECRETSEED66",
        "HIDDENSEED66",
        "ENCSEED66",
        "INLINEENCCONTROL99",
        "SYMLINKSEED66",
    ] {
        assert!(
            index
                .search(meeting("aster"), query, false, 5)
                .unwrap()
                .is_empty(),
            "{query}"
        );
    }
}

#[test]
fn git_revision_matches_only_tracked_and_committed_bytes() {
    let fixture = Fixture::new();
    let source_file = fixture.write(
        "repo/src/capture.rs",
        "pub fn switch_audio_source() {\n    let identifier = \"SOURCESEED77\";\n}\n",
    );
    fixture.write("repo/.env", "TRACKED_ENV_SECRET98\n");
    let root = fixture.0.join("repo");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=local@example.invalid",
            "commit",
            "-qm",
            "initial",
        ],
    );
    let commit = git(&root, &["rev-parse", "HEAD"]);
    fixture.write("repo/src/untracked.rs", "UNTRACKEDSEED98\n");
    let index = fixture.index();
    let linked = add(
        &index,
        Kind::Git,
        root.clone(),
        Scope::Meeting("aster".into()),
        false,
    );
    let hits = index
        .search(
            meeting("aster"),
            "src/capture.rs switch_audio_source",
            false,
            5,
        )
        .unwrap();
    assert_eq!(hits[0].relative_path, Path::new("src/capture.rs"));
    assert_eq!(hits[0].heading.as_deref(), Some("switch_audio_source"));
    assert_eq!(hits[0].commit.as_deref(), Some(commit.as_str()));
    assert!(!hits[0].dirty);
    assert!(index
        .search(meeting("aster"), "TRACKED_ENV_SECRET98", false, 5)
        .unwrap()
        .is_empty());
    assert!(index
        .search(meeting("aster"), "UNTRACKEDSEED98", false, 5)
        .unwrap()
        .is_empty());
    fs::write(
        &source_file,
        "pub fn switch_audio_source() { DIRTYSEED8(); }\n",
    )
    .unwrap();
    assert!(index
        .search(meeting("aster"), "SOURCESEED77", false, 5)
        .unwrap()
        .is_empty());
    index.refresh(&linked.id).unwrap();
    let dirty = index
        .search(meeting("aster"), "DIRTYSEED8", false, 5)
        .unwrap()
        .remove(0);
    assert!(dirty.dirty);
    assert!(dirty.commit.is_none());
    git(&root, &["rm", "--cached", "-f", "src/capture.rs"]);
    assert!(index
        .search(meeting("aster"), "DIRTYSEED8", false, 5)
        .unwrap()
        .is_empty());
    assert!(index.resolve(meeting("aster"), &dirty.id).is_err());
}

#[test]
fn prior_reply_revalidates_three_git_paths_in_one_source() {
    let fixture = Fixture::new();
    for name in ["capture", "devices", "exports"] {
        fixture.write(
            &format!("repo/src/{name}.rs"),
            &format!("pub fn {name}() {{ println!(\"BATCHREVISION25\"); }}\n"),
        );
    }
    let root = fixture.0.join("repo");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "src"]);
    git(
        &root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=local@example.invalid",
            "commit",
            "-qm",
            "initial",
        ],
    );
    let index = fixture.index();
    let source = add(
        &index,
        Kind::Git,
        root.clone(),
        Scope::Meeting("aster".into()),
        false,
    );
    let previous_revision = |index: &Index| {
        index
            .search(meeting("aster"), "BATCHREVISION25", false, 5)
            .unwrap()
            .into_iter()
            .map(|hit| hit.id)
            .collect::<Vec<_>>()
    };
    let citations = previous_revision(&index);
    assert_eq!(citations.len(), 3);
    let start = Instant::now();
    assert!(index
        .revisions_current(meeting("aster"), &citations)
        .unwrap());
    println!("Three Git revisions validated in {:?}", start.elapsed());
    assert!(!index
        .revisions_current(meeting("nebula"), &citations)
        .unwrap());

    fixture.write(
        "repo/src/devices.rs",
        "pub fn devices() { println!(\"BATCHREVISION25 updated\"); }\n",
    );
    assert!(!index
        .revisions_current(meeting("aster"), &citations)
        .unwrap());
    index.refresh(&source.id).unwrap();
    let current = previous_revision(&index);
    assert_eq!(current.len(), 3);
    assert!(index.revisions_current(meeting("aster"), &current).unwrap());

    git(&root, &["rm", "--cached", "-f", "src/capture.rs"]);
    assert!(!index.revisions_current(meeting("aster"), &current).unwrap());
    index.revoke(&source.id).unwrap();
    assert!(!index.revisions_current(meeting("aster"), &current).unwrap());
}

#[derive(Deserialize)]
struct Pilot {
    sources: Vec<PilotSource>,
    cases: Vec<PilotCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PilotSource {
    kind: Kind,
    path: PathBuf,
    scope: Scope,
    allow_gemini: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PilotCase {
    id: String,
    kind: String,
    query: String,
    meeting_id: String,
    profile: String,
    cloud: bool,
    expected: Vec<PilotExpected>,
    absent: bool,
}

#[derive(Deserialize)]
struct PilotExpected {
    path: PathBuf,
    heading: Option<String>,
    contains: Option<String>,
    dirty: Option<bool>,
    commit: Option<String>,
}

impl PilotExpected {
    fn matches(&self, found: &ContextHit) -> bool {
        self.path == found.relative_path
            && self
                .heading
                .as_ref()
                .is_none_or(|heading| found.heading.as_ref() == Some(heading))
            && self
                .contains
                .as_deref()
                .is_none_or(|text| found.text.contains(text))
            && self.dirty.is_none_or(|dirty| found.dirty == dirty)
            && self
                .commit
                .as_ref()
                .is_none_or(|commit| found.commit.as_ref() == Some(commit))
    }
}

#[tokio::test]
#[ignore = "requires the synthetic pilot manifest in WB_LOCAL_CONTEXT_PILOT"]
async fn local_context_pilot() {
    let input = std::env::var_os("WB_LOCAL_CONTEXT_PILOT").expect("set WB_LOCAL_CONTEXT_PILOT");
    let parallel = std::env::var("WB_LOCAL_CONTEXT_PARALLEL").as_deref() == Ok("1");
    let pilot: Pilot = serde_json::from_slice(&fs::read(input).unwrap()).unwrap();
    let fixture = Fixture::new();
    let index = fixture.index();
    let start = Instant::now();
    for source in pilot.sources {
        add(
            &index,
            source.kind,
            source.path,
            source.scope,
            source.allow_gemini,
        );
    }
    let index_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut rows = Vec::new();
    let mut times = Vec::new();
    let mut misses = Vec::new();
    let mut top1 = 0;
    let mut top5 = 0;
    let mut positives = 0;
    let mut negatives = 0;
    for case in pilot.cases {
        let scope = SearchScope {
            meeting_id: &case.meeting_id,
            profile: &case.profile,
            project: None,
        };
        let mut hits = Vec::new();
        let mut case_times = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            hits = if parallel {
                memory::pilot_meeting_hits(&index, scope, &case.query, case.cloud, 5).await
            } else {
                index.search(scope, &case.query, case.cloud, 5).unwrap()
            };
            case_times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let rank = hits
            .iter()
            .position(|hit| case.expected.iter().any(|answer| answer.matches(hit)))
            .map(|rank| rank + 1);
        if case.absent {
            negatives += 1;
            if !hits.is_empty() {
                misses.push(case.id.clone());
            }
        } else {
            positives += 1;
            top1 += usize::from(rank == Some(1));
            top5 += usize::from(rank.is_some());
        }
        times.extend(case_times.iter().copied());
        rows.push(json!({"id":case.id,"kind":case.kind,"rank":rank,"negative":case.absent,"retrieval_ms":case_times,"matches":hits.iter().map(|hit| json!({"path":hit.relative_path,"title":hit.title,"heading":hit.heading,"dirty":hit.dirty,"gold":case.expected.iter().any(|answer| answer.matches(hit))})).collect::<Vec<_>>() }));
    }
    times.sort_by(f64::total_cmp);
    let p95 = times[times.len() * 95 / 100];
    let report = json!({"parallel":parallel,"index_ms":index_ms,"top1":top1,"top5":top5,"positive_cases":positives,"negative_cases":negatives,"negative_failures":misses,
        "p50_ms":times[times.len()/2],"p95_ms":p95,"p99_ms":times[times.len()*99/100],"cases":rows});
    if let Some(output) = std::env::var_os("WB_LOCAL_CONTEXT_PILOT_RESULT") {
        fs::write(output, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string(&report).unwrap());
    assert!(misses.is_empty(), "scope or exclusion check failed");
    assert!(top5 >= positives * 3 / 4, "too few expected citations");
    assert!(p95 < 100.0, "p95 retrieval {p95} ms");
}

#[test]
#[ignore = "writes and indexes a synthetic 10,000-note corpus"]
fn local_context_scale() {
    let fixture = Fixture::new();
    for case in 0..10_000 {
        fixture.write(&format!("vault/project/Note {case:05}.md"),&format!("# Reglas del proyecto\nProyecto Aster: contrato identificado como CASE{case:05} con contenido de prueba.\n\n## Detalles del control\nEs un ejemplo reutilizable para auditar persistencia.\n"));
    }
    let index = fixture.index();
    let start = Instant::now();
    add(
        &index,
        Kind::Obsidian,
        fixture.0.join("vault/project"),
        Scope::Meeting("aster".into()),
        false,
    );
    let index_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut times = Vec::new();
    for index_id in (0..10_000).step_by(101) {
        let identifier = format!("CASE{index_id:05}");
        let start = Instant::now();
        let results = index
            .search(meeting("aster"), &identifier, false, 5)
            .unwrap();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        assert!(results[0].text.contains(&identifier));
    }
    times.sort_by(f64::total_cmp);
    let p95 = times[times.len() * 95 / 100];
    println!("10,000 Markdown · index {index_ms:.1} ms · query count {} · p50 {:.3} ms · p95 {p95:.3} ms",times.len(),times[times.len()/2]);
    assert!(p95 < 100.0);
}

#[test]
fn later_passes_skip_unchanged_files_and_still_notice_an_edit() {
    let fixture = Fixture::new();
    let kept = fixture.write("Obsidian/Notas/Kept.md", "# Alcance\nEl alcance incluye el portal.");
    let edited = fixture.write("Obsidian/Notas/Edited.md", "# Plazo\nLa entrega es en abril.");
    let index = fixture.index();
    let source = add(&index, Kind::Obsidian, kept.parent().unwrap().to_owned(), Scope::Meeting("m".into()), false);
    let stamps = |index: &Index| -> Vec<(String, Option<String>)> {
        let connection = index.open().unwrap();
        let mut stmt = connection.prepare("SELECT path,stamp FROM local_files ORDER BY path").unwrap();
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    };
    let first = stamps(&index);
    assert_eq!(first.len(), 2);
    assert!(first.iter().all(|(_, stamp)| stamp.is_some()));
    assert_eq!(index.heads().get(&source.root_id), Some(&None));
    fs::write(&edited, "# Plazo\nLa entrega se mueve a junio.").unwrap();
    index.refresh(&source.id).unwrap();
    let second = stamps(&index);
    assert_eq!(second[1], first[1]);
    assert_ne!(second[0], first[0]);
    assert!(index.search(meeting("m"), "entrega junio", false, 3).unwrap()[0].text.contains("junio"));
    assert_eq!(index.search(meeting("m"), "alcance portal", false, 3).unwrap().len(), 1);
    fs::remove_file(&kept).unwrap();
    index.refresh(&source.id).unwrap();
    assert!(index.search(meeting("m"), "alcance portal", false, 3).unwrap().is_empty());
}

/// Upgrade a copy of a real index. Point `WB_LOCAL_INDEX_COPY` at a folder holding a
/// copy of `local-context.sqlite3`, never at the application data folder.
#[test]
#[ignore = "needs a copy of a real index"]
fn a_copy_of_a_real_index_upgrades_and_shrinks() {
    let folder = PathBuf::from(std::env::var("WB_LOCAL_INDEX_COPY").expect("WB_LOCAL_INDEX_COPY"));
    let database = folder.join("local-context.sqlite3");
    let before = fs::metadata(&database).unwrap().len();
    let index = Index::at(&folder);
    let started = std::time::Instant::now();
    let connection = index.open().unwrap();
    let opened = started.elapsed();
    let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
    let grants = count("SELECT count(*) FROM local_sources");
    let roots = count("SELECT count(DISTINCT root_id) FROM local_sources");
    let files = count("SELECT count(*) FROM local_files");
    let started = std::time::Instant::now();
    let removed = index.sweep_orphans().unwrap();
    let swept = started.elapsed();
    let fragments = count("SELECT count(*) FROM local_fragments");
    let after = fs::metadata(&database).unwrap().len();
    println!("[eval] índice real: {grants} permisos sobre {roots} rutas, {files} archivos, {fragments} pasajes");
    println!("[eval] índice real: migración {opened:?}, limpieza de {removed} pasajes {swept:?}, {} MB -> {} MB", before >> 20, after >> 20);
    assert!(roots <= grants);
    assert_eq!(count("SELECT count(*) FROM local_sources WHERE root_id IS NULL"), 0);
    assert_eq!(
        count("SELECT count(*) FROM local_fragments g LEFT JOIN local_files f ON f.id=g.file_id WHERE f.id IS NULL"),
        0
    );
    connection.execute("INSERT INTO local_fts(local_fts) VALUES('integrity-check')", []).unwrap();
    let healthy: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0)).unwrap();
    assert_eq!(healthy, "ok");
    assert!(SCHEMA.contains(DELETE_TRIGGER));
}

#[test]
fn a_large_clean_up_rebuilds_the_text_index_without_losing_passages() {
    let fixture = Fixture::new();
    let kept = fixture.write("Obsidian/Kept.md", "# Presupuesto\nEl presupuesto aprobado es de veinte mil euros.");
    let index = fixture.index();
    add(&index, Kind::Obsidian, kept, Scope::Meeting("m".into()), false);
    assert!(SCHEMA.contains(DELETE_TRIGGER));
    {
        // Orphans can only be written with the foreign key switched off.
        let mut raw = Connection::open(fixture.0.join("local-context.sqlite3")).unwrap();
        raw.pragma_update(None, "foreign_keys", false).unwrap();
        let tx = raw.transaction().unwrap();
        {
            let mut insert = tx.prepare("INSERT INTO local_fragments VALUES (?1,987654,'Huérfano',NULL,NULL,1,2,'','presupuesto obsoleto')").unwrap();
            for number in 0..BULK_SWEEP + 10 {
                insert.execute([format!("{number:064}")]).unwrap();
            }
        }
        tx.commit().unwrap();
    }
    assert_eq!(index.sweep_orphans().unwrap() as i64, BULK_SWEEP + 10);
    let hits = index.search(meeting("m"), "presupuesto", false, 5).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].text.contains("veinte mil"));
    let connection = index.open().unwrap();
    connection.execute("INSERT INTO local_fts(local_fts) VALUES('integrity-check')", []).unwrap();
    // The trigger is back: removing the note removes its passages from the text index.
    index.revoke(&index.sources(meeting("m")).unwrap()[0].id).unwrap();
    let left: i64 = connection.query_row("SELECT count(*) FROM local_fts WHERE local_fts MATCH 'presupuesto'", [], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn deleting_a_meeting_with_a_large_index_keeps_shared_grants_and_citations() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let private = fixture.write("Obsidian/Private.md", "# Registro\nCódigo privado asternativo.");
    let shared = fixture.write("Obsidian/Shared.md", "# Calendario\nLa entrega es en noviembre.");
    let deleted = Scope::Meeting("deleted".into());
    let private_grant = add(&index, Kind::Obsidian, private.clone(), deleted.clone(), false);
    let shared_grant = add(&index, Kind::Obsidian, shared.clone(), deleted, true);
    let kept_grant = add(&index, Kind::Obsidian, shared, Scope::Meeting("kept".into()), false);
    let kept = index.search(meeting("kept"), "noviembre", false, 1).unwrap().remove(0);

    let connection = index.open().unwrap();
    connection.execute(
        "WITH RECURSIVE items(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM items WHERE n<?2)
         INSERT INTO local_fragments
         SELECT printf('fixture-%d', n), f.id, 'Registro', NULL, NULL, 1, 2, '', 'asternativo'
         FROM local_files f, items WHERE f.source_id=?1",
        params![private_grant.root_id, BULK_SWEEP + 10],
    ).unwrap();
    index.active().insert(private_grant.root_id.clone(), false);
    index.active().insert(shared_grant.root_id.clone(), false);
    index.revoke_meeting("deleted").unwrap();
    index.revoke_meeting("deleted").unwrap();

    assert!(index.sources(meeting("deleted")).unwrap().is_empty());
    assert_eq!(index.active().get(&private_grant.root_id), Some(&true));
    assert_eq!(index.active().get(&shared_grant.root_id), Some(&false));
    assert_eq!(index.resolve(meeting("kept"), &kept.id).unwrap().hit.source_id, kept_grant.id);
    assert!(!index.authorized(meeting("kept"), &[kept_grant.id], true).unwrap());
    assert!(private.is_file());
    let removed: i64 = connection.query_row(
        "SELECT count(*) FROM local_fts WHERE local_fts MATCH 'asternativo'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(removed, 0);
    let foreign_key_violations: i64 = connection.query_row(
        "SELECT count(*) FROM pragma_foreign_key_check", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(foreign_key_violations, 0);
    connection.execute("INSERT INTO local_fts(local_fts,rank) VALUES('integrity-check',1)", []).unwrap();
    let secure_delete: i64 = connection.query_row(
        "SELECT v FROM local_fts_config WHERE k='secure-delete'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(secure_delete, 1);
}

#[test]
fn profile_exclusions_follow_every_read_path_and_are_deleted_with_the_session() {
    let fixture = Fixture::new();
    let path = fixture.write("Project/Redwood.md", "# Redwood\nRetención en Jacaranda durante treinta días.");
    let index = fixture.index();
    let source = add(&index, Kind::Obsidian, path.clone(), Scope::Profile("meeting".into()), true);
    // Simulate reopening an existing version 2 cache with all its grants and fragments.
    index.open().unwrap().execute_batch(
        "DROP TABLE local_exclusions; ALTER TABLE local_sources DROP COLUMN whole_files;
         ALTER TABLE local_sources DROP COLUMN ask_whole_files; PRAGMA user_version=2;").unwrap();
    let enabled = meeting("included");
    let disabled = meeting("excluded");
    let hit = index.search(enabled,"Jacaranda",true,4).unwrap().remove(0);
    let ids = std::slice::from_ref(&source.id);
    assert!(index.exclude_profile_sources(SearchScope{profile:"interview", ..disabled}, ids).is_err());
    index.exclude_profile_sources(disabled,ids).unwrap();
    for cloud in [false,true] {
        assert!(index.search(disabled,"Jacaranda",cloud,4).unwrap().is_empty());
        assert!(!index.authorized(disabled,ids,cloud).unwrap());
        assert!(index.authorized(enabled,ids,cloud).unwrap());
        assert_eq!(index.search(enabled,"Jacaranda",cloud,4).unwrap().len(),1);
    }
    assert!(index.sources(disabled).unwrap().is_empty());
    assert!(index.resolve(disabled,&hit.id).is_err());
    assert!(index.resolve(enabled,&hit.id).is_ok());
    // Linking the same path directly is independent and can stay local.
    let specific = add(&index,Kind::Obsidian,path,Scope::Meeting("excluded".into()),false);
    assert_eq!(index.resolve(disabled,&hit.id).unwrap().hit.source_id,specific.id);
    assert!(index.search(disabled,"Jacaranda",true,4).unwrap().is_empty());
    index.revoke_meeting("excluded").unwrap();
    let remaining: i64 = index.open().unwrap().query_row(
        "SELECT count(*) FROM local_exclusions",[],|row| row.get(0),
    ).unwrap();
    assert_eq!(remaining,0);
}

#[test]
fn a_new_profile_source_joins_only_the_session_that_adds_it() {
    let fixture = Fixture::new();
    let path = fixture.write("Project/Redwood.md", "# Redwood\nRetención en Jacaranda durante treinta días.");
    let index = fixture.index();
    let new = || NewSource { kind: Kind::Obsidian, path: path.clone(), scope: Scope::Profile("meeting".into()), allow_cloud: true, whole_files: false };
    let source = index.link(new(), Some("current"), &["earlier".into()]).unwrap();
    index.refresh(&source.id).unwrap();
    for cloud in [false, true] {
        assert_eq!(index.search(meeting("current"), "Jacaranda", cloud, 4).unwrap().len(), 1);
        assert!(index.search(meeting("earlier"), "Jacaranda", cloud, 4).unwrap().is_empty());
    }
    // A session created later chooses it in its own setup.
    assert_eq!(index.sources(meeting("later")).unwrap().len(), 1);
    // Adding it again brings it into an earlier session, once.
    assert!(index.link(new(), Some("current"), &[]).is_err());
    assert_eq!(index.link(new(), Some("earlier"), &[]).unwrap().id, source.id);
    assert_eq!(index.search(meeting("earlier"), "Jacaranda", true, 4).unwrap().len(), 1);
    assert!(index.link(new(), Some("earlier"), &[]).is_err());
}

#[test]
fn bulk_refresh_preserves_anchors_and_rolls_back_a_stale_plan() {
    let (fixture, root, _) = graph_repo();
    for i in 0..65 {
        fixture.write(&format!("repo/src/task{i}.ts"), &format!("export const task{i} = verifyShipmentCode();\n"));
    }
    git(&root, &["add", "src"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("shipping");
    let source = add(&index, Kind::Git, root, Scope::Meeting("shipping".into()), false);
    let hit = index.search(scope, "task33", false, 1).unwrap().remove(0);
    let mut db = index.open().unwrap();
    db.execute_batch(
        "UPDATE local_files SET stamp='legacy';
         UPDATE local_fragments SET metadata='previousmetadata';
         INSERT INTO local_fts(local_fts) VALUES('rebuild');"
    ).unwrap();
    index.refresh(&source.id).unwrap();
    assert!(!index.resolve(scope, &hit.id).unwrap().changed);
    assert!(index.search(scope, "previousmetadata", false, 1).unwrap().is_empty());
    assert!(!index.search(scope, "shipment", false, 1).unwrap().is_empty());
    assert!(index.search(scope, "shipment", true, 1).unwrap().is_empty());
    let update = db.query_row(
        "SELECT id,path,revision,stamp FROM local_files WHERE path='src/task33.ts'", [],
        |r| Ok(MetadataUpgrade {
            file_id: r.get(0)?, path: r.get(1)?, revision: r.get(2)?, stamp: Some("invalid".into()),
            commit: None, changes: vec![(-1, "stale".into(), "unreachable".into())],
        }),
    ).unwrap();
    let tx = db.transaction().unwrap();
    assert!(apply_metadata_upgrades(&tx, &source.root_id, &[update]).is_err());
    tx.rollback().unwrap();
    let invalid: i64 = db.query_row("SELECT count(*) FROM local_files WHERE stamp='invalid'", [], |r| r.get(0)).unwrap();
    assert_eq!(invalid, 0);
    db.execute("INSERT INTO local_fts(local_fts,rank) VALUES('integrity-check',1)", []).unwrap();
}

#[test]
#[ignore = "compares metadata migration paths on synthetic indexes"]
fn metadata_migration_timing() {
    for (batch, changed) in [(false, 128), (true, 0), (true, 13), (true, 64), (true, 128)] {
        let fixture = Fixture::new();
        let mut db = fixture.index().open().unwrap();
        let file = files::IndexedFile {
            text: String::new(),
            revision: "a".repeat(64),
            commit: None,
        };
        let mut chunks: Vec<_> = (0..128).map(|i| files::Fragment {
            key: format!("part{i}"),
            title: "modules".into(),
            heading: Some(format!("handle{i}")),
            block: None,
            start_line: i + 1,
            end_line: i + 1,
            metadata: "oldterms".into(),
            text: format!("const result{i} = resolveIdentifier(value, shipping);").repeat(6),
        }).collect();
        let paths: Vec<_> = (0..16).map(|i| PathBuf::from(format!("src/{i}.ts"))).collect();
        for path in &paths {
            let tx = db.transaction().unwrap();
            replace_file(&tx, "root", path, &file, &chunks, None).unwrap();
            tx.commit().unwrap();
        }
        for chunk in chunks.iter_mut().take(changed) {
            chunk.metadata = "newterms".into();
        }
        let started = Instant::now();
        if batch {
            let mut updates = Vec::new();
            for path in &paths {
                updates.push(metadata_upgrade(&db, "root", path, &file, &chunks, Some("current")).unwrap().unwrap());
            }
            let tx = db.transaction().unwrap();
            apply_metadata_upgrades(&tx, "root", &updates).unwrap();
            tx.commit().unwrap();
        } else {
            for path in &paths {
                let tx = db.transaction().unwrap();
                replace_file(&tx, "root", path, &file, &chunks, Some("current")).unwrap();
                tx.commit().unwrap();
            }
        }
        println!("batch={batch} changed={changed}/128 elapsed={:?}", started.elapsed());
        db.execute("INSERT INTO local_fts(local_fts,rank) VALUES('integrity-check',1)", []).unwrap();
        for term in ["metadata:oldterms", "metadata:newterms"] {
            let n: i64 = db.query_row("SELECT count(*) FROM local_fts WHERE local_fts MATCH ?1", [term], |r| r.get(0)).unwrap();
            assert_eq!(n, if term == "metadata:newterms" { changed as i64 * 16 } else { (128 - changed as i64) * 16 });
        }
        let tx = db.transaction().unwrap();
        assert!(metadata_upgrade(&tx, "root", &paths[0], &file, &chunks[..127], None).unwrap().is_none());
    }
}

#[test]
fn follows_an_actual_call_only_within_the_same_authorized_checkout() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let mut allowed = None;
    for (root, decision) in [("one", "3"), ("two", "7")] {
        fixture.write(
            &format!("{root}/limit.ts"),
            &format!(
                "export function retryInvoice(limit: number) {{ return limit || {decision}; }}"
            ),
        );
        if root == "one" {
            fixture.write(
                "one/start.ts",
                "export function submit() { return retryInvoice(paymentLimit); }",
            );
            fixture.write(
                "one/comment.ts",
                "export function example() { return 'retryInvoice(paymentLimit)'; }",
            );
        }
        let dir = fixture.0.join(root);
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", "."]);
        let source = add(
            &index,
            Kind::Git,
            dir,
            Scope::Meeting("test".into()),
            root == "two",
        );
        if root == "one" {
            allowed = Some(source);
        }
    }
    let terms =
        files::SearchTerms::new("What limit is used to retry invoice payment?").unwrap();
    let conn = index.open().unwrap();
    let run = |path: &str, cloud: bool| {
        let source = allowed.as_ref().unwrap();
        let sql = format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_fragments g
            JOIN local_files f ON g.file_id=f.id JOIN local_sources s ON s.root_id=f.source_id
            WHERE s.id=?1 AND f.path=?2"
        );
        let mut candidates = vec![conn
            .query_row(&sql, params![source.id, path], read_candidate)
            .unwrap()];
        implementation::follow_calls(&conn, meeting("test"), cloud, &terms, &mut candidates, None, None).unwrap();
        candidates
    };
    let expanded = run("start.ts", false);
    assert_eq!(expanded.len(), 2);
    assert!(expanded[1].hit.text.contains("|| 3"));
    assert_eq!(run("comment.ts", false).len(), 1);
    assert_eq!(run("start.ts", true).len(), 1);
}

#[test]
fn descriptive_flow_without_graph_keeps_the_verified_routine_and_its_limit() {
    let (fixture, root, _) = graph_repo();
    let source = concat!(
        "const TOPE = 12;\n\n",
        "function admitePeso(peso: number) {\n",
        "  return peso <= TOPE;\n",
        "}\n\n",
        "export function comprobarEnvio(peso: number) {\n",
        "  const embalaje = admitePeso(peso);\n",
        "  return embalaje ? 'normal' : 'especial';\n",
        "}\n",
    );
    fixture.write("repo/src/embalaje.ts", source);
    git(&root, &["add", "src/embalaje.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("parcels");
    let grant = add(&index, Kind::Git, root, Scope::Meeting("parcels".into()), true);
    let query = "¿Cómo comprueba el flujo de embalaje el peso de cada envío?";
    assert!(requests_graph(query));
    let search = || index.search_with_progress(
        scope, query, true, Some(Kind::Git), 5, None, |_| true,
    ).unwrap();
    let results = search();
    let hit = results.iter().find(|hit| hit.text.contains("const embalaje =")).unwrap();
    assert_eq!((hit.start_line, hit.end_line), (1, 10));
    assert_eq!(hit.text, source.trim_end());
    assert!(hit.id.ends_with(ROUTINE_CITATION));
    assert_eq!(index.resolve(scope, &hit.id).unwrap().hit.text, hit.text);
    index.configure(&grant.id, false, false).unwrap();
    assert!(search().is_empty());
}

#[test]
fn a_nested_declaration_keeps_its_branch_and_preserves_old_api_citations() {
    let (fixture, root, _) = graph_repo();
    let source = concat!(
        "impl Sensor {\n",
        "    /// Clamp a temperature reading.\n",
        "    pub fn adjusted<T>(&self, raw: T) -> i32\n",
        "    where\n",
        "        T: Into<i32>,\n",
        "    {\n",
        "        let n = raw.into();\n",
        "        if n < 0 {\n",
        "            const FLOOR: i32 = -10;\n",
        "            return n.max(FLOOR); // }\n",
        "        }\n",
        "        n\n",
        "    }\n",
        "    /// A separate operation.\n",
        "    fn reset(&self) {}\n",
        "}\n",
    );
    let path = fixture.write("repo/src/sensor.rs", source);
    git(&root, &["add", "src/sensor.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("sensor");
    let grant = add(&index, Kind::Git, root, Scope::Meeting("sensor".into()), true);
    for kind in [None, Some(Kind::Git)] {
        let hits = index.search_with_progress(scope, "adjusted", true, kind, 5, None, |_| true).unwrap();
        let hit = hits.iter().find(|h| h.heading.as_deref() == Some("adjusted")).unwrap();
        let raw = hit.id.strip_suffix(COMPLETE_BODY_CITATION).unwrap();
        assert_eq!((hit.start_line, hit.end_line), (2, 13));
        assert_eq!(hit.text, source.lines().skip(1).take(12).collect::<Vec<_>>().join("\n"));
        let reopened = index.resolve(scope, &hit.id).unwrap();
        assert!(!reopened.changed);
        assert_eq!(reopened.hit.text, hit.text);
        assert_eq!(reopened.hit.id, hit.id);
        let previous = index.resolve(scope, &format!("{raw}{API_CITATION}")).unwrap().hit;
        assert_eq!((previous.start_line, previous.end_line), (2, 8));
        let original = index.resolve(scope, raw).unwrap().hit;
        assert_eq!((original.start_line, original.end_line), (3, 8));
        assert!(index.resolve(meeting("other"), &hit.id).is_err());
    }
    let id = index.search(scope, "adjusted", true, 1).unwrap()[0].id.clone();
    index.configure(&grant.id, false, false).unwrap();
    assert!(index.search(scope, "adjusted", true, 1).unwrap().is_empty());
    fs::write(path, source.replace("-10", "-11")).unwrap();
    assert!(index.resolve(scope, &id).unwrap().changed);
    index.revoke(&grant.id).unwrap();
    assert!(index.resolve(scope, &id).is_err());
}

#[test]
fn meeting_search_versions_only_attached_routine_prose_and_checks_permissions() {
    let (fixture, root, _) = graph_repo();
    let source = concat!(
        "// Duración medida en milisegundos. Una muestra por pulso.\n",
        "export function pulseDuration(count: number) {\n",
        "  const stride = 4;\n",
        "  return count * stride;\n",
        "}\n",
    );
    let path = fixture.write("repo/src/timing.ts", source);
    git(&root, &["add", "src/timing.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("timing");
    let grant = add(&index, Kind::Git, root, Scope::Meeting("timing".into()), true);
    let search = || index.search_with_progress(
        scope, "pulseDuration", true, Some(Kind::Git), 5, None, |_| true,
    ).unwrap();
    let hits = search();
    let hit = hits.iter().find(|h| h.heading.as_deref() == Some("pulseDuration")).unwrap();
    assert_eq!((hit.start_line, hit.end_line), (1, 5));
    assert_eq!(hit.text, source.trim_end());
    let raw = hit.id.strip_suffix(DOCUMENTED_ROUTINE_CITATION).unwrap();
    let original = index.resolve(scope, raw).unwrap().hit;
    assert_eq!((original.start_line, original.end_line), (2, 2));
    assert_eq!(original.text, source.lines().nth(1).unwrap());
    let old = format!("{raw}{ROUTINE_CITATION}");
    let previous = index.resolve(scope, &old).unwrap().hit;
    assert_eq!(previous.id, old);
    assert_eq!((previous.start_line, previous.end_line), (2, 5));
    assert_eq!(previous.text, source.split_once('\n').unwrap().1.trim_end());
    let reopened = index.resolve(scope, &hit.id).unwrap();
    assert!(!reopened.changed);
    assert_eq!(reopened.hit.text, hit.text);
    assert_eq!(reopened.hit.id, hit.id);
    assert!(index.revisions_current(scope, std::slice::from_ref(&hit.id)).unwrap());
    assert!(index.resolve(meeting("elsewhere"), &hit.id).is_err());
    index.configure(&grant.id, false, false).unwrap();
    assert!(search().is_empty());
    assert!(!index.resolve(scope, &hit.id).unwrap().hit.allow_cloud);
    fs::write(&path, source.replace("milisegundos", "segundos")).unwrap();
    assert!(!index.revisions_current(scope, std::slice::from_ref(&hit.id)).unwrap());
    assert!(index.resolve(scope, &hit.id).unwrap().changed);
    index.revoke(&grant.id).unwrap();
    assert!(index.resolve(scope, &hit.id).is_err());
}

#[test]
fn meeting_search_can_reopen_a_checked_helper_and_its_limit() {
    let (fixture, root, _) = graph_repo();
    let source = concat!(
        "const CAPACITY = 45;\n\n",
        "function fitsParcel(weight: number) {\n",
        "  return weight <= CAPACITY;\n",
        "}\n\n",
        "export function shipParcel(weight: number) {\n",
        "  const permitted = fitsParcel(weight);\n",
        "  return permitted ? 'send' : 'hold';\n",
        "}\n",
    );
    let path = fixture.write("repo/src/dispatch.ts", source);
    git(&root, &["add", "src/dispatch.ts"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("dispatch");
    let grant = add(&index, Kind::Git, root, Scope::Meeting("dispatch".into()), true);
    let search = || index.search_with_progress(
        scope, "shipParcel", true, Some(Kind::Git), 5, None, |_| true,
    ).unwrap();
    let found = search();
    let hit = found.iter().find(|h| h.heading.as_deref() == Some("shipParcel")).unwrap();
    assert_eq!(hit.text.trim(), source.trim());
    assert_eq!((hit.start_line, hit.end_line), (1, 10));
    let old = hit.id.strip_suffix(ROUTINE_CITATION).unwrap();
    assert!(!index.resolve(scope, old).unwrap().hit.text.contains("CAPACITY"));
    let reopened = index.resolve(scope, &hit.id).unwrap();
    assert!(!reopened.changed);
    assert_eq!(reopened.hit.text, hit.text);
    assert_eq!(reopened.hit.id, hit.id);
    assert!(index.resolve(meeting("another"), &hit.id).is_err());
    index.configure(&grant.id, false, false).unwrap();
    assert!(search().is_empty());
    fs::write(&path, source.replace("45", "32")).unwrap();
    assert!(!index.revisions_current(scope, std::slice::from_ref(&hit.id)).unwrap());
    assert!(index.resolve(scope, &hit.id).unwrap().changed);
    index.revoke(&grant.id).unwrap();
    assert!(index.resolve(scope, &hit.id).is_err());
}

#[test]
fn api_citations_reopen_the_exact_comment_and_preserve_legacy_ranges() {
    let (fixture, root, _) = graph_repo();
    let src = concat!(
        "/// Returns the previous amount when the price changes.\n",
        "#[inline]\n",
        "pub fn change_price() -> i32 {\n",
        "    12\n",
        "}\n",
        "\n",
        "/// Deletes all pending orders.\n",
        "pub fn empty_cart() {}\n",
    );
    let path = fixture.write("repo/src/prices.rs", src);
    git(&root, &["add", "src/prices.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("shop");
    add(&index, Kind::Git, root, Scope::Meeting("shop".into()), false);
    let hit = index.search(scope, "change_price", false, 3).unwrap()
        .into_iter().find(|h| h.heading.as_deref() == Some("change_price")).unwrap();
    let raw_id = hit.id.strip_suffix(API_CITATION).unwrap();
    assert_eq!((hit.start_line, hit.end_line), (1, 5));
    assert_eq!(hit.text, src.lines().take(5).collect::<Vec<_>>().join("\n"));
    let opened = index.resolve(scope, &hit.id).unwrap();
    assert_eq!(opened.hit.text, hit.text);
    assert_eq!(opened.hit.id, hit.id);
    assert!(!opened.changed);
    let original = index.resolve(scope, raw_id).unwrap().hit;
    assert_eq!((original.start_line, original.end_line), (3, 7));
    assert!(index.resolve(meeting("other"), &hit.id).is_err());
    assert!(index.revisions_current(scope, std::slice::from_ref(&hit.id)).unwrap());
    assert!(index.search(scope, "change_price", true, 3).unwrap().is_empty());
    fs::write(path, src.replace("12", "23")).unwrap();
    assert!(!index.revisions_current(scope, std::slice::from_ref(&hit.id)).unwrap());
    let updated = index.resolve(scope, &hit.id).unwrap();
    assert!(updated.changed);
    assert!(updated.hit.text.contains("23"));
}

#[test]
fn api_lookup_matches_an_operation_instead_of_a_repeated_type() {
    let (fixture, root, _) = graph_repo();
    let mut src = String::new();
    for i in 0..18 {
        src.push_str(&format!(
            "pub fn show_{i}(catalog: &Catalog) {{ render(catalog.items, catalog.list); }}\n"
        ));
    }
    src.push_str(concat!(
        "/// Returns a mutable list of catalog entries.\n",
        "pub fn entries_mut(catalog: &mut Catalog) -> &mut Vec<Item> { &mut catalog.items }\n",
    ));
    fixture.write("repo/src/catalog.rs", &src);
    git(&root, &["add", "src/catalog.rs"]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("work".into()), false);
    let question = "¿Qué método permite modificar la lista de entradas de Catalog?";
    let hits = index.search(meeting("work"), question, false, 5).unwrap();
    let definition = hits.iter().find(|h| h.heading.as_deref() == Some("entries_mut")).unwrap();
    assert!(definition.text.contains("&mut catalog.items"));
    assert!(definition.text.contains("Returns a mutable list"));
    assert!(index.search(meeting("work"), question, true, 5).unwrap().is_empty());
    assert!(index.search(meeting("other"), question, false, 5).unwrap().is_empty());
}

#[test]
fn follows_two_local_delegations_only_within_the_granted_repository() {
    let (fixture, root, _) = graph_repo();
    fixture.write("repo/src/parcel.ts", concat!(
        "export function planShipment(parcel, quota) { return project(parcel, quota); }\n",
        "function project(item, cap) { return reserve(item, cap); }\n",
        "function reserve(parcel, quota) { if (parcel.mass >= quota) return false; return true; }\n",
    ));
    fixture.write("repo/src/other.ts",
        "function reserve(parcel, quota) { if (parcel.mass >= quota) return true; return false; }\n");
    git(&root, &["add", "."]);
    commit_graph_fixture(&root);
    let index = fixture.index();
    let scope = meeting("parcels");
    let grant = add(&index, Kind::Git, root, Scope::Meeting("parcels".into()), true);
    let connection = index.open().unwrap();
    let terms = files::SearchTerms::new("Does parcel mass exceed the quota?").unwrap();
    let seeds = index.candidates(&connection, scope, ("heading : planShipment", 4), true,
        &["git".to_owned()], || true).unwrap();
    assert_eq!(seeds.len(), 1);
    let lookup = |scope, deadline| {
        let mut candidates = seeds.clone();
        implementation::follow_calls(&connection, scope, true, &terms, &mut candidates, deadline, None).unwrap();
        candidates
    };
    let found = lookup(scope, None);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].hit.heading.as_deref(), Some("reserve"));
    assert_eq!(found[1].hit.relative_path, Path::new("src/parcel.ts"));
    assert_eq!(found[1].hit.start_line, 3);
    let resolved = index.resolve(scope, &found[1].hit.id).unwrap();
    assert_eq!(resolved.hit.text, found[1].hit.text);
    assert_eq!(lookup(meeting("unrelated"), None).len(), 1);
    assert_eq!(lookup(scope, Some(Instant::now())).len(), 1);
    index.configure(&grant.id, false, false).unwrap();
    assert_eq!(lookup(scope, None).len(), 1);

    // Re-enable this scope, then exercise the entire lookup without global FTS.
    index.configure(&grant.id, true, false).unwrap();
    connection.execute_batch("DROP TABLE local_fts;").unwrap();
    let hits = index.search(scope, "Does parcel mass exceed the quota?", true, 5).unwrap();
    assert!(hits.iter().any(|hit| hit.text.contains("parcel.mass >= quota")));
}

#[test]
fn component_invocations_require_an_actual_opening_tag() {
    let path = Path::new("view.tsx");
    for code in ["return <CardPrice amount={fee} />;", "const x = <CardPrice/>;", "<CardPrice>"] {
        assert!(mentions_call(path, code, "CardPrice"), "{code}");
    }
    for code in [
        "// return <CardPrice amount={fee} />;",
        "const label = '<CardPrice />';",
        "return <CardPriceLine />;",
        "list.map<CardPrice>(item => item)",
        "</CardPrice>",
    ] {
        assert!(!mentions_call(path, code, "CardPrice"), "{code}");
    }
    assert!(!mentions_call(Path::new("types.ts"), "const a = <CardPrice>value;", "CardPrice"));
}

#[test]
fn bilingual_operation_vectors_use_code_and_ignore_labels() {
    let (fixture, root, _) = graph_repo();
    let index = fixture.index();
    let scope = meeting("proofs");
    add(&index, Kind::Git, root, Scope::Meeting("proofs".into()), true);
    let mut hit = index.search(scope, "retryInvoice", true, 1).unwrap().remove(0);
    for (query, code) in [
        ("¿Qué zona horaria toma la factura?", "return stamp.astimezone(offset);"),
        ("Which file extension is used for the map?", "return name.with_suffix('.svg');"),
        ("¿Cómo se oculta el precio del menú?", "if (!showAmount) return null;"),
        ("How long does the slider debounce take?", "setTimeout(paint, 450);"),
        ("¿Qué divisa usa por defecto la tienda?", "return currency ?? 'EUR';"),
        ("How does it compare sports scores?", "return left.points === right.points;"),
        ("¿Qué pasa si falla el sensor?", "if (!ready) throw error;"),
        ("Do all items in the list qualify?", "return rows.every(valid);"),
        ("¿Qué límite de cupos admite la clase?", "return seats.slice(0, max);"),
        ("How is a sample converted to bytes?", "return bits.encode(value);"),
        ("¿Se excluyen los elementos no válidos?", "return values.filter(approved);"),
    ] {
        let terms = files::SearchTerms::new(query).unwrap();
        hit.text = code.to_owned();
        assert!(terms.operation_score(&hit) > 0, "{query}");
        hit.text = format!("// {code}");
        assert_eq!(terms.operation_score(&hit), 0);
        hit.text = format!("const help = \"{code}\";");
        assert_eq!(terms.operation_score(&hit), 0);
    }
    hit.text = "if (!showAmount) return null;".into();
    assert_eq!(files::SearchTerms::new("hideAmount").unwrap().operation_score(&hit), 0);
}

#[test]
fn writing_a_new_test_does_not_redirect_a_code_question_to_test_files() {
    for q in ["Propose a patch for taxRate and a unit test.",
              "Propón una solución para taxRate y una prueba.",
              "Adjust taxRate and provide a failing unit test.",
              "Explain shippingCost and give a concrete regression test.",
              "Write a positive test for shippingCost."] {
        assert!(!files::SearchTerms::new(q).unwrap().prefers_tests(), "{q}");
    }
    for q in ["Which tests cover shippingCost?", "Show the failing unit test.", "¿Qué pruebas usan taxRate?"] {
        assert!(files::SearchTerms::new(q).unwrap().prefers_tests(), "{q}");
    }
}

#[test]
fn tracing_values_preserves_code_search_and_explicit_graph_requests() {
    assert!(!requests_graph("Trace shippingFee with 4 parcels and show the result."));
    assert!(!requests_graph("Please trace parseName on 'A B'."));
    assert!(requests_graph("Trace the request path for order 17."));
    assert!(requests_graph("Show a stack trace for exception 404."));
    assert!(requests_graph("Trace the call graph for shippingFee(4)."));
    assert!(requests_graph("Trace dependencies of shippingFee for 4 parcels."));
}

#[test]
fn manual_search_preserves_symbol_and_graph_queries() {
    for question in [
        "¿Cómo ajustarías el llamador de tarifa para convertir las unidades?",
        "Verifica el importe para dos cajas en el cálculo de tarifa.",
        "Check callbackFlow with a negative input.",
        "What is important when adjusting this formula?",
    ] {
        assert!(!requests_graph(question), "{question}");
    }
    for question in [
        "¿Qué funciones llaman al agregador?",
        "Lista los llamadores de calcularPrecio.",
        "¿Cuál es el llamador de calcularPrecio?",
        "¿Cuáles son las dependencias de tarifa?",
        "Show the flow of a request.",
        "How does the parser interact with the reader?",
        "Which files import this function?",
    ] {
        assert!(requests_graph(question), "{question}");
    }
    assert!(!manual_enabled("retryInvoice"));
    assert!(!manual_enabled("src/invoices.ts"));
    assert!(!manual_enabled("Who calls retryInvoice?"));
    assert!(manual_enabled("¿Cómo funciona la cola de facturas pendientes?"));
}

#[tokio::test]
async fn named_question_follows_a_helper_before_merging_with_notes() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let query = "What does shippingFee return for two parcels on the express route?";
    assert!(manual_enabled(query));
    assert!(manual_enabled(
        "¿Qué devuelve shippingFee al enviar dos paquetes?"
    ));
    assert!(!manual_enabled("Who calls shippingFee from other modules?"));
    assert!(!manual_enabled("How is src/shippingFee.ts used?"));

    fixture.write(
        "service/orders.ts",
        "import { roundUp } from './calc';\nexport function shippingFee(parcels: number) {\n  return roundUp(parcels * 3);\n}",
    );
    fixture.write(
        "service/calc.ts",
        "export function roundUp(x: number) { return Math.ceil(x / 4) * 4; }",
    );
    fixture.write(
        "other/calc.ts",
        "export function roundUp(x: number) { return 99; }",
    );
    let scope = Scope::Meeting("manual".into());
    for (name, cloud) in [("service", true), ("other", false)] {
        let root = fixture.0.join(name);
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        add(&index, Kind::Git, root, scope.clone(), cloud);
    }
    for i in 0..6 {
        fixture.write(
            &format!("notes/{i}.md"),
            &format!("# Express route shippingFee {i}\nTwo parcels on the express route."),
        );
    }
    add(&index, Kind::Obsidian, fixture.0.join("notes"), scope, true);
    for question in [
        query,
        "¿Qué importe da shippingFee para dos paquetes express si cambio solo el llamador?",
    ] {
        assert!(manual_enabled(question), "{question}");
        let hits = memory::pilot_meeting_hits(&index, meeting("manual"), question, true, 8).await;
        assert!(hits.len() <= 8);
        assert!(hits.iter().any(|h| h.kind == Kind::Obsidian));
        assert!(hits.iter().any(|h| h.text.contains("return roundUp")));
        let definition = hits.iter().find(|h| h.text.contains("Math.ceil")).unwrap();
        assert!(hits.iter().all(|h| !h.text.contains("return 99")));
        let citation = index.resolve(meeting("manual"), &definition.id).unwrap();
        assert!(!citation.changed);
        assert_eq!(citation.hit.text, definition.text);
    }
}

#[tokio::test]
async fn requested_test_case_keeps_the_implementation_under_test() {
    let fixture = Fixture::new();
    fixture.write(
        "shop/postage.ts",
        "import { tier } from './bands';\nexport function postage(grams: number) {\n  return tier(grams) * 2;\n}",
    );
    fixture.write(
        "shop/bands.ts",
        "export function tier(n: number) {\n  return Math.ceil(n / 50);\n}",
    );
    fixture.write("shop/boxes.ts", "export function box(grams: number) { return grams * 2; }");
    for i in 0..4 {
        fixture.write(
            &format!("notes/{i}.md"),
            &format!("# Postage {i}\nRate for 120 grams. Tarifa para 120 gramos."),
        );
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let index = fixture.index();
    let scope = Scope::Meeting("examples".into());
    add(&index, Kind::Git, root, scope.clone(), true);
    add(&index, Kind::Obsidian, fixture.0.join("notes"), scope, true);
    for query in [
        "What does postage return for 120 grams? Write a unit test for that value.",
        "¿Qué devuelve postage con 120 gramos? Añade una prueba de regresión.",
    ] {
        let hits = memory::pilot_meeting_hits(&index, meeting("examples"), query, true, 8).await;
        assert!(hits.iter().any(|h| h.text.contains("return tier(grams)")), "{query}");
        assert!(hits.iter().any(|h| h.text.contains("Math.ceil(n / 50)")), "{query}");
    }
}

#[test]
fn test_authoring_and_test_lookup_have_different_targets() {
    for (query, existing) in [
        ("Give a regression test for a new rate.", false),
        ("Crea una prueba unitaria de tarifas.", false),
        ("What does the regression test for postage assert?", true),
        ("¿En qué pruebas se usa postage?", true),
        ("Write a test based on the existing tests.", true),
        ("Add a test for this mock.", true),
    ] {
        assert_eq!(files::SearchTerms::new(query).unwrap().prefers_tests(), existing, "{query}");
    }
}

#[tokio::test]
async fn impact_question_keeps_only_the_called_sibling_without_a_graph() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write(
        "shop/core/quote.ts",
        r#"import { skip } from './legacy';
import { round } from "./money";
export function parcelCost(grams: number) {
  // skip(grams)
  console.log("skip(grams)");
  const fee = round(grams);
  return fee;
}"#,
    );
    let helper = fixture.write(
        "shop/core/money.ts",
        "export function round(n: number) {\n  const step = 25;\n  return Math.ceil(n / step) * step;\n}",
    );
    fixture.write("shop/boxes.ts", "export function boxes(grams: number) { return grams * 2; }");
    fixture.write("shop/bags.ts", "export function bags(grams: number) { return grams * 3; }");
    for (path, name) in [
        ("shop/core/legacy.ts", "skip"),
        ("shop/other/money.ts", "round"),
        ("shop/core/irrelevant.ts", "round"),
        ("private/core/money.ts", "round"),
    ] {
        fixture.write(path, &format!("export function {name}(n: number) {{ return 999; }}"));
    }
    let scope = Scope::Meeting("delegate".into());
    for (name, cloud) in [("shop", true), ("private", false)] {
        let root = fixture.0.join(name);
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        add(&index, Kind::Git, root, scope.clone(), cloud);
    }
    fixture.write("notes/units.md", "# Parcel weights\nA small package weighs 61 grams.");
    add(&index, Kind::Obsidian, fixture.0.join("notes"), scope, true);
    let question = "How do extra grams affect parcelCost for a package weighing 61 grams?";
    assert!(requests_graph(question));
    let hits = memory::pilot_meeting_hits(&index, meeting("delegate"), question, true, 8).await;
    assert!(hits.len() <= 6);
    assert!(hits.iter().any(|h| h.text.contains("round(grams)")));
    assert!(hits.iter().all(|h| !h.text.contains("999")));
    let found = hits.iter().find(|h| h.path == helper).unwrap();
    assert!(found.text.contains("Math.ceil(n / step)"));
    let citation = index.resolve(meeting("delegate"), &found.id).unwrap();
    assert!(!citation.changed);
    assert_eq!(citation.hit.text, found.text);

    fs::write(&helper, "export function round() { return 100; }").unwrap();
    let hits = memory::pilot_meeting_hits(&index, meeting("delegate"), question, true, 8).await;
    assert!(hits.iter().all(|h| h.path != helper));
}

// Neither the limit, the shared store nor the draft repeats a word of the
// question. They must arrive from a large repository too, where passages are
// not all in memory, and only with the permission of their own source.
#[tokio::test]
async fn selected_code_arrives_whole_with_what_it_uses() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let entry = "import { claims, CEILING as TOP } from '../store/ledger.js';\n\
        import type { Seat } from './seat';\n\n\
        export async function reserveSeat(id: string, seat?: Seat) {\n  if (claims.size >= TOP) return false;\n\
        \x20 claims.add(id);\n  return true;\n}";
    fixture.write("shop/desk/reserve.ts", entry);
    fixture.write("shop/desk/seat.ts", "export type Seat = { row: number };");
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    let ledger = fixture.write("shop/store/ledger.ts",
        &format!("{padding}export const CEILING = 40;\n{padding}export const claims = new Set<string>();\n{padding}"));
    for i in 0..90 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("export function paint{i}() {{ return {i}; }}\nexport function sand{i}() {{ return {i}; }}"));
    }
    fixture.write("notes/desk/limits.md", "# Limits\nreserveSeat stops at forty claims.\n\n## Draft\nGroups may go above that.");
    let scope = Scope::Meeting("desk".into());
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let shop = add(&index, Kind::Git, root, scope.clone(), true);
    add(&index, Kind::Obsidian, fixture.0.join("notes"), scope, true);
    let question = "What does reserveSeat return when two people book at once?";
    for limit in [5, 8] {
        let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, limit).await;
        assert!(hits.len() <= 8);
        let whole = hits.iter().find(|h| h.text.contains("claims.add(id)")).unwrap();
        assert_eq!(whole.text, entry);
        assert!(whole.id.ends_with(FILE_CITATION));
        assert_eq!(whole.heading.as_deref(), Some("reserveSeat"));
        assert_eq!(hits.iter().filter(|h| h.path == whole.path).count(), 1);
        for text in ["const CEILING = 40;", "const claims = new Set", "type Seat =", "stops at forty", "Groups may go"] {
            assert!(hits.iter().any(|h| h.text.contains(text)), "{limit}: {text}");
        }
        for hit in &hits {
            let resolved = index.resolve(meeting("desk"), &hit.id).unwrap();
            assert!(!resolved.changed);
            assert_eq!((&resolved.hit.text, resolved.hit.start_line), (&hit.text, hit.start_line));
        }
        assert!(memory::pilot_meeting_hits(&index, meeting("other"), question, true, limit).await.is_empty());
    }
    fs::write(&ledger, "export const CEILING = 99;").unwrap();
    let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, 8).await;
    assert!(hits.iter().all(|h| h.path != ledger));
    index.configure(&shop.id, false, false).unwrap();
    let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, 8).await;
    assert!(hits.iter().all(|h| h.kind == Kind::Obsidian));
}

// A real repository fills every place with matches, names its folders with
// aliases and passes names on through index files.
#[tokio::test]
async fn a_full_shortlist_makes_room_for_what_the_routine_uses() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let routine = "// Seats left at a table.\nexport async function freeSeats(\n  table: string,\n  guests: number,\n): Promise<number> {\n\
        \x20 const taken = await countGuests(table);\n  const label = `${taken ? `<b>${taken}</b>` : ''}`;\n  report(label);\n\
        \x20 return Math.max(0, TABLE_SIZE - taken - guests);\n}";
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    fixture.write("shop/tsconfig.json", "{\n  /* Folders */\n  \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], } }\n}");
    fixture.write("shop/src/desk/seats.ts", &format!(
        "import {{ TABLE_SIZE, type Table }} from '@/store';\nimport {{ countGuests }} from '@/store/guests';\n\n{padding}\n{routine}\n\n{padding}"));
    fixture.write("shop/src/store/index.ts", "export * from './guests';\nexport { SIZE as TABLE_SIZE } from './sizes';\n");
    fixture.write("shop/src/store/sizes.ts", &format!("{padding}export const SIZE = 12;\n{padding}"));
    fixture.write("shop/src/store/guests.ts", &format!(
        "{padding}\nexport async function countGuests(\n  table: string,\n) {{\n  return read(table).length;\n}}\n{padding}"));
    for i in 0..90 {
        fixture.write(&format!("shop/src/filler/part{i}.ts"),
            &format!("{padding}export function table{i}(seats: number) {{ return seats + {i}; }}\n{padding}"));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("desk".into()), true);
    let question = "What does freeSeats return for a table, and what does it depend on?";
    let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, 8).await;
    assert!(hits.len() <= 8 && hits.iter().any(|h| h.relative_path.starts_with("src/filler")));
    let whole = hits.iter().find(|h| h.heading.as_deref() == Some("freeSeats")).unwrap();
    assert!(whole.text.ends_with(routine), "{}", whole.text);
    for text in ["const SIZE = 12;", "return read(table).length;"] {
        assert!(hits.iter().any(|h| h.text.contains(text)), "{text}");
    }
    for hit in &hits {
        let resolved = index.resolve(meeting("desk"), &hit.id).unwrap();
        assert_eq!((resolved.changed, &resolved.hit.text, resolved.hit.start_line), (false, &hit.text, hit.start_line));
    }
}

// What a routine uses is in other files and other languages, and an import of
// another package names no path.
#[tokio::test]
async fn follows_definitions_in_other_languages_and_packages() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let padding = |mark: &str| format!("{mark} Kept for the yearly inventory of the building.\n").repeat(40);
    let (slashes, hashes) = (padding("//"), padding("#"));
    fixture.write("shop/kotlin/Desk.kt", &format!(
        "package shop\n\nclass Desk(private val log: Log) {{\n    private val spare = 2\n{slashes}\n\
         \x20   fun backoff(tries: Int): Long {{\n        val wait = baseWait(tries) + spare\n        return minOf(wait, MAX_WAIT_MS)\n    }}\n}}"));
    fixture.write("shop/kotlin/Waits.kt", &format!(
        "package shop\n{slashes}\nconst val MAX_WAIT_MS = 30_000L\n{slashes}\nfun baseWait(tries: Int): Long = 500L * tries\n"));
    fixture.write("shop/lib/quota.dart", &format!(
        "import 'limits.dart';\n{slashes}\nint placesLeft(int used) {{\n  return kMaxPlaces - used;\n}}\n"));
    fixture.write("shop/lib/limits.dart", &format!("{slashes}\nconst kMaxPlaces = 12;\n{slashes}"));
    fixture.write("shop/py/tax.py", &format!(
        "from .rates import NIGHT_RATE\n{hashes}\ndef night_total(hours):\n    return hours * NIGHT_RATE\n"));
    fixture.write("shop/py/rates.py", &format!("{hashes}\nNIGHT_RATE = 1.35\n{hashes}"));
    fixture.write("shop/old/rates.py", "NIGHT_RATE = 9.99\n");
    fixture.write("shop/packages/core/package.json", "{\n  \"name\": \"@shop/core\",\n  \"main\": \"dist/index.js\"\n}");
    fixture.write("shop/packages/core/src/index.ts", "export * from './round';\n");
    fixture.write("shop/packages/core/src/round.ts", &format!("{slashes}export const ROUND_STEP = 5;\n{slashes}"));
    fixture.write("shop/packages/web/price.ts", &format!(
        "import {{ ROUND_STEP }} from '@shop/core';\n{slashes}\nexport function shownPrice(n: number) {{\n  return Math.ceil(n / ROUND_STEP) * ROUND_STEP;\n}}\n"));
    for i in 0..60 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("{slashes}export function table{i}(seats: number) {{ return seats + {i}; }}\n{slashes}"));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("desk".into()), true);
    for (question, texts) in [
        ("What does backoff return and what does it depend on?",
            &["return minOf(wait, MAX_WAIT_MS)", "private val spare = 2", "const val MAX_WAIT_MS = 30_000L", "= 500L * tries"][..]),
        ("¿Qué hace placesLeft y con qué límite?", &["return kMaxPlaces - used;", "const kMaxPlaces = 12;"]),
        ("How does night_total work?", &["return hours * NIGHT_RATE", "NIGHT_RATE = 1.35"]),
        ("How does shownPrice round?", &["Math.ceil(n / ROUND_STEP)", "ROUND_STEP = 5;"]),
    ] {
        let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, 8).await;
        for text in texts {
            assert!(hits.iter().any(|h| h.text.contains(text)), "{question} lacks {text}");
        }
        assert!(!hits.iter().any(|h| h.text.contains("9.99")), "{question} took a rate that nothing imports");
        for hit in &hits {
            let resolved = index.resolve(meeting("desk"), &hit.id).unwrap();
            assert_eq!((resolved.changed, &resolved.hit.text), (false, &hit.text));
        }
    }
}

#[tokio::test]
async fn a_question_about_tests_gets_the_tests_that_call_the_routine() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    fixture.write("shop/src/seats.ts", &format!("{padding}export function freeSeats(total: number, taken: number) {{\n  return total - taken;\n}}\n"));
    fixture.write("shop/src/seats.test.ts", &format!(
        "import {{ freeSeats }} from './seats';\n{padding}describe('seats', () => {{\n  it('subtracts the guests', () => {{\n\
         \x20   const taken = 3;\n    expect(freeSeats(10, taken)).toBe(7);\n  }});\n}});\n"));
    for i in 0..60 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("{padding}export function table{i}(seats: number) {{ return seats + {i}; }}\n{padding}"));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("desk".into()), true);
    let hits = memory::pilot_meeting_hits(&index, meeting("desk"), "¿Qué casos cubren las pruebas de freeSeats?", true, 8).await;
    let block = "it('subtracts the guests', () => {\n    const taken = 3;\n    expect(freeSeats(10, taken)).toBe(7);\n  });";
    assert!(hits.iter().any(|h| h.text.contains(block)), "{hits:#?}");
    assert!(hits.iter().any(|h| h.text.contains("return total - taken;")));
}

#[tokio::test]
async fn a_plain_word_finds_the_routines_called_like_that() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    for (path, name, value) in [("src/a.ts", "streams", 1), ("src/b.ts", "test", 2), ("src/c.ts", "decide", 5), ("lib/c.ts", "decide", 6), ("build/pack.ts", "focusable", 3), ("src/d.ts", "focusable", 4)] {
        fixture.write(&format!("shop/{path}"), &format!("{padding}export function {name}(n: number) {{\n  return n + {value};\n}}\n{padding}"));
    }
    for i in 0..60 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("{padding}export function table{i}(seats: number) {{ return seats + {i}; }}\n{padding}"));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("desk".into()), true);
    for (question, texts) in [
        ("How would you test streams?", &["return n + 1;"][..]),
        ("How does streams decide its result?", &["return n + 1;"]),
        // Both namesakes, one of them in a tracked folder of build scripts.
        ("Why was focusable written this way?", &["return n + 3;", "return n + 4;"]),
    ] {
        let hits = memory::pilot_meeting_hits(&index, meeting("desk"), question, true, 8).await;
        for text in texts {
            assert!(hits.iter().any(|h| h.text.contains(text)), "{question} lacks {text}");
        }
    }
}

// The words for the second search come from a model. Nothing it proposes can
// reach a source that the meeting may not read.
#[tokio::test]
async fn a_description_is_searched_again_with_the_words_of_the_code() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    for (repo, extra) in [("shop", ""), ("hidden", "Secretly")] {
        fixture.write(&format!("{repo}/src/mail.ts"), &format!(
            "{padding}export function dedupeNotices{extra}(sent: Set<string>, id: string) {{\n  if (sent.has(id)) return false;\n  sent.add(id);\n  return true;\n}}\n"));
    }
    for i in 0..90 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("{padding}export function table{i}(seats: number) {{ return seats + {i}; }}\n{padding}"));
    }
    for repo in ["shop", "hidden"] {
        let root = fixture.0.join(repo);
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        add(&index, Kind::Git, root, Scope::Meeting(repo.into()), true);
    }
    let question = "¿Cómo evitamos que a un cliente le llegue dos veces la misma cosa del inventory?";
    let found = memory::pilot_meeting_hits(&index, meeting("shop"), question, true, 8).await;
    assert!(index.describes_code(meeting("shop"), question, true, &found));
    assert!(!index.describes_code(meeting("shop"), "How does dedupeNotices work with seats?", true,
        &memory::pilot_meeting_hits(&index, meeting("shop"), "How does dedupeNotices work with seats?", true, 8).await));
    let small = memory::pilot_meeting_hits(&index, meeting("hidden"), question, true, 8).await;
    assert!(!index.describes_code(meeting("hidden"), question, true, &small));
    let terms = ["dedupeNotices", "sent", "notifying"].map(str::to_owned);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let (hits, _) = index.described(meeting("shop"), question, &terms, true, found.clone(), deadline).unwrap();
    assert_eq!(hits[0].heading.as_deref(), Some("dedupeNotices"));
    assert!(hits[0].text.contains("return true;") && hits.len() <= 8);
    assert!(!hits.iter().any(|h| h.text.contains("Secretly")));
    assert!(index.described(meeting("shop"), question, &["zzzz".to_owned()], true, found, deadline).is_none());
}

#[tokio::test]
async fn several_pieces_of_a_described_file_bring_all_of_it() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let padding = "// Kept for the yearly inventory of the building.\n".repeat(40);
    let source = format!("const SMALLEST_LOAD = 3;\n{}\nexport function planTrip(bikes: number) {{\n  return worthMoving(bikes) ? bikes : 0;\n}}\n\n\
        export function worthMoving(bikes: number) {{\n  return bikes >= SMALLEST_LOAD;\n}}", "// One van for the whole network.\n".repeat(50));
    fixture.write("shop/src/van.ts", &source);
    for i in 0..90 {
        fixture.write(&format!("shop/filler/part{i}.ts"),
            &format!("{padding}export function table{i}(seats: number) {{ return seats + {i}; }}\n{padding}"));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("shop".into()), true);
    let terms = ["trip", "worth", "moving"].map(str::to_owned);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let (hits, _) = index.described(meeting("shop"), "¿A partir de cuántas compensa salir?", &terms, true, Vec::new(), deadline).unwrap();
    assert_eq!(hits[0].text, source);
    let resolved = index.resolve(meeting("shop"), &hits[0].id).unwrap();
    assert_eq!((resolved.changed, &resolved.hit.text), (false, &source));
}

#[tokio::test]
async fn a_description_also_brings_the_next_candidates_up_to_a_size() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let body = "  // Weigh the parcel once more before the van leaves the yard.\n".repeat(50);
    for i in 0..90 {
        fixture.write(&format!("shop/src/part{i}.ts"),
            &format!("export function weighParcel{i}(grams: number) {{\n{body}  return grams + {i};\n}}\n{}", "// Yard.\n".repeat(200)));
    }
    fixture.write("shop/src/part1.test.ts", &format!("export function weighParcelTwice() {{\n{body}}}\n"));
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("shop".into()), true);
    let terms = ["weigh", "parcel"].map(str::to_owned);
    let later = |ms| std::time::Instant::now() + Duration::from_millis(ms);
    let question = "¿Qué se suma al peso?";
    let search = || {
        let (hits, next) = index.described(meeting("shop"), question, &terms, true, Vec::new(), later(5_000)).unwrap();
        (cited(hits), next)
    };
    let (chosen, next) = search();
    let more = files_for(&index, meeting("shop"), question, &chosen, next, &[], 300_000, later(5_000));
    assert!(chosen.len() <= 8 && more.whole.is_empty());
    let texts: Vec<_> = chosen.iter().map(|s| &s.text).chain(more.hits.iter().map(|h| &h.text)).collect();
    let chars: usize = texts.iter().map(|text| text.chars().count()).sum();
    assert!((40_000..50_000).contains(&chars), "{} {chars}", texts.len());
    assert!(texts.iter().all(|text| text.contains("return grams + ") && !text.contains("Twice")));
    for hit in &more.hits {
        assert!(!index.resolve(meeting("shop"), &hit.id).unwrap().changed);
    }
    // Without room or time for more, the first ones still arrive.
    let (_, next) = search();
    assert!(files_for(&index, meeting("shop"), question, &chosen, next, &[], 0, later(5_000)).hits.is_empty());
    let (_, next) = search();
    assert!(files_for(&index, meeting("shop"), question, &chosen, next, &[], 300_000, later(70)).hits.is_empty());
}

#[tokio::test]
async fn short_passages_for_a_description_count_by_their_text() {
    let fixture = Fixture::new();
    let index = fixture.index();
    for i in 0..120 {
        fixture.write(&format!("shop/src/crate{i}.ts"), &format!("export const parcelWeight{i} = {i}; // {}\n", "yard ".repeat(40)));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("shop".into()), true);
    let later = || std::time::Instant::now() + Duration::from_secs(5);
    let question = "¿Qué se suma al peso?";
    let search = || {
        let (hits, next) = index.described(meeting("shop"), question, &["parcel".to_owned(), "weight".to_owned()], true, Vec::new(), later()).unwrap();
        (cited(hits), next)
    };
    let (chosen, next) = search();
    let all = files_for(&index, meeting("shop"), question, &chosen, next, &[], 300_000, later()).hits;
    // They are far from the most text, so their references leave none of them out.
    assert_eq!(chosen.len() + all.len(), 120);
    // The size of the request still counts the references.
    let (_, next) = search();
    let some = files_for(&index, meeting("shop"), question, &chosen, next, &[], 20_000, later()).hits;
    assert!((40..55).contains(&some.len()), "{}", some.len());
}

fn cited(hits: Vec<ContextHit>) -> Vec<Source> {
    hits.into_iter().map(Source::from).collect()
}

/// Everything that follows the chosen sources, once all of it is ready.
fn files_for(
    index: &Index, scope: SearchScope<'_>, question: &str, chosen: &[Source], next: Ranked, excluded: &[PathBuf],
    room: usize, deadline: std::time::Instant,
) -> More {
    let mut more = More::default();
    index.more(scope, question, chosen, next, excluded, room, deadline, |part| more.extend([part]));
    more
}

/// Files in the order they are sent, each with its text.
fn files_of(hits: &[ContextHit]) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();
    for hit in hits {
        let path = hit.relative_path.display().to_string();
        match files.last_mut().filter(|(last, _)| *last == path) {
            Some((_, text)) => *text += &format!("\n{}", hit.text),
            None => files.push((path, hit.text.clone())),
        }
    }
    files
}

struct Shop {
    fixture: Fixture,
    index: Index,
    source: LocalSource,
}

/// A repository where `quote` uses `rates`, which uses `zones`. Nothing uses `labels`.
fn shop(filler: usize) -> Shop {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("shop/src/quote.ts", "import { rateFor } from './rates';\n\nexport function quoteParcel(grams: number) {\n  return grams * rateFor(grams);\n}\n\nexport const CURRENCY = 'EUR';\n");
    fixture.write("shop/src/rates.ts", "import { ZONES } from './zones';\n\nexport function rateFor(grams: number) {\n  return ZONES.near + grams;\n}\n\nexport const HEAVY = 900;\n");
    fixture.write("shop/src/zones.ts", "export const ZONES = { near: 4, far: 9 };\n\nexport const ISLANDS = 17;\n");
    fixture.write("shop/src/labels.ts", "export const LABEL_INK = 'violet';\n");
    for i in 0..filler {
        fixture.write(&format!("shop/filler/part{i}.ts"), &format!("export const part{i} = {i};\n{}", "// Kept for the yearly inventory.\n".repeat(100)));
    }
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let source = add(&index, Kind::Git, root, Scope::Meeting("shop".into()), true);
    Shop { fixture, index, source }
}

impl Shop {
    fn ask(&self, room: usize) -> (Vec<Source>, More) {
        let question = "What does quoteParcel return?";
        let hits = self.index.search(meeting("shop"), question, true, 1).unwrap();
        assert_eq!(hits[0].relative_path, Path::new("src/quote.ts"));
        let chosen = cited(hits);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let more = files_for(&self.index, meeting("shop"), question, &chosen, Default::default(), &[], room, deadline);
        (chosen, more)
    }

    fn names(&self, room: usize) -> Vec<String> {
        files_of(&self.ask(room).1.hits).into_iter().map(|(path, _)| path.trim_start_matches("src/").to_owned()).collect()
    }
}

#[test]
fn entire_files_need_their_own_permission() {
    let shop = shop(0);
    assert!(shop.names(300_000).is_empty());
    assert!(!shop.index.configure(&shop.source.id, false, true).unwrap().whole_files, "nothing goes whole without the cloud");
    assert!(shop.index.configure(&shop.source.id, true, true).unwrap().whole_files);
    let (_, more) = shop.ask(300_000);
    assert_eq!(more.whole, [shop.source.id.clone()]);
    assert!(shop.index.sends_files(meeting("shop"), &more.whole));
    // The permission can go while the answer is on its way.
    shop.index.configure(&shop.source.id, true, false).unwrap();
    assert!(!shop.index.sends_files(meeting("shop"), &more.whole) && !shop.index.sends_files(meeting("other"), &more.whole));
    assert!(shop.names(300_000).is_empty());
}

/// Take the index back to the version that only knew about excerpts.
fn forget_whole_files(index: &Index) {
    index.open().unwrap().execute_batch(
        "ALTER TABLE local_sources DROP COLUMN whole_files; ALTER TABLE local_sources DROP COLUMN ask_whole_files;
         PRAGMA user_version=3;").unwrap();
}

#[test]
fn folders_linked_before_whole_files_existed_are_asked_about_once() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let sessions = HashMap::from([("weekly", Profile::Meeting), ("closed", Profile::Meeting), ("interview", Profile::Interview)]
        .map(|(id, profile)| (id.to_owned(), profile)));
    assert!(index.undecided(&sessions).unwrap().is_empty());
    let notes = fixture.write("Shared/Harbor.md", "# Harbor\nThe crane opens at seven.").parent().unwrap().to_path_buf();
    let kept = fixture.write("Kept/Local.md", "# Local\nIt stays here.");
    let private = fixture.write("Interview/Prep.md", "# Prep\nOnly for me.");
    let profile = add(&index, Kind::Obsidian, notes.clone(), Scope::Profile("meeting".into()), true);
    let session = add(&index, Kind::Obsidian, notes.clone(), Scope::Meeting("weekly".into()), true);
    let closed = add(&index, Kind::Obsidian, notes.clone(), Scope::Meeting("closed".into()), false);
    let interview = add(&index, Kind::Obsidian, notes.clone(), Scope::Meeting("interview".into()), true);
    add(&index, Kind::Obsidian, kept, Scope::Profile("meeting".into()), false);
    add(&index, Kind::Obsidian, private.clone(), Scope::Profile("interview".into()), true);
    add(&index, Kind::Obsidian, private.clone(), Scope::Meeting("interview".into()), true);
    // A session that already left the history, while its sources are being removed.
    let deleted = add(&index, Kind::Obsidian, private, Scope::Meeting("deleted".into()), true);
    // What is linked with the choice in front of the person has nothing to ask.
    assert!(index.undecided(&sessions).unwrap().is_empty());

    forget_whole_files(&index);
    let asked = index.undecided(&sessions).unwrap();
    // One folder, however many sessions use it. Notes of an interview never go whole.
    assert_eq!(asked.iter().map(|source| (&source.path, source.kind)).collect::<Vec<_>>(), [(&profile.path, Kind::Obsidian)]);
    let whole = |id: &str| source_by_id(&index.open().unwrap(), id).unwrap().whole_files;
    assert!(!whole(&profile.id) && !whole(&session.id), "nothing changes until the person answers");

    index.decide(&sessions, &[&asked[0].id, &deleted.root_id].map(|id| WholeFilesChoice { id: id.clone(), whole_files: true })).unwrap();
    assert!(whole(&profile.id) && whole(&session.id));
    for source in [&closed, &interview, &deleted] {
        assert!(!whole(&source.id), "it only widens a permission that covers whole files");
    }
    assert!(index.undecided(&sessions).unwrap().is_empty());
}

#[test]
fn an_answer_about_whole_files_is_not_asked_again_nor_changed() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let [north, south, west] = ["North", "South", "West"].map(|name| {
        let path = fixture.write(&format!("{name}/Note.md"), "# Note\nThe crane opens at seven.");
        add(&index, Kind::Obsidian, path.parent().unwrap().into(), Scope::Profile("meeting".into()), true)
    });
    forget_whole_files(&index);
    let none = HashMap::new();
    assert_eq!(index.undecided(&none).unwrap().len(), 3);
    // Choosing in the sources of a session is an answer too.
    index.configure(&west.id, true, true).unwrap();
    let asked: Vec<_> = index.undecided(&none).unwrap().into_iter().map(|source| source.id).collect();
    assert_eq!(asked.len(), 2);
    let answer = |whole_files| -> Vec<_> {
        [&north, &south, &west].map(|source| WholeFilesChoice { id: source.root_id.clone(), whole_files }).into()
    };
    index.decide(&none, &answer(false)).unwrap();
    assert!(index.undecided(&none).unwrap().is_empty());
    index.decide(&none, &answer(true)).unwrap();
    let whole = [&north, &south, &west].map(|source| source_by_id(&index.open().unwrap(), &source.id).unwrap().whole_files);
    assert_eq!(whole, [false, false, true]);
}

#[test]
fn the_widest_permission_of_a_repository_is_the_one_used() {
    let shop = shop(0);
    let wide = shop.index.add(NewSource {
        kind: Kind::Git, path: shop.fixture.0.join("shop"), scope: Scope::Profile("meeting".into()), allow_cloud: true, whole_files: true,
    }).unwrap();
    assert_eq!(shop.index.search(meeting("shop"), "quoteParcel", true, 1).unwrap()[0].source_id, wide.id);
    assert_eq!(shop.names(300_000).len(), 4);
    // With two equal ones, no file goes twice.
    shop.index.configure(&shop.source.id, true, true).unwrap();
    assert_eq!(shop.names(300_000), ["quote.ts", "labels.ts", "rates.ts", "zones.ts"]);
    assert_eq!(shop.ask(300_000).1.whole.len(), 1);
}

#[test]
fn a_small_project_goes_in_full_without_repeating_what_was_chosen() {
    let shop = shop(0);
    shop.index.configure(&shop.source.id, true, true).unwrap();
    let (chosen, more) = shop.ask(300_000);
    let files = files_of(&more.hits);
    assert_eq!(files.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["src/quote.ts", "src/labels.ts", "src/rates.ts", "src/zones.ts"]);
    assert!(files[0].1.contains("CURRENCY") && !files[0].1.contains("grams * rateFor") && chosen[0].text.contains("grams * rateFor"));
    assert!(files[2].1.contains("ZONES.near") && files[2].1.contains("HEAVY"));
    // The passages that follow one another go together, and the citation opens the same lines.
    let rates = more.hits.iter().find(|hit| hit.relative_path.ends_with("rates.ts")).unwrap();
    assert_eq!((rates.start_line, rates.end_line, &rates.text), (1, 7, &fs::read_to_string(&rates.path).unwrap().trim_end().to_owned()));
    for hit in &more.hits {
        let opened = shop.index.resolve(meeting("shop"), &hit.id).unwrap();
        assert_eq!((opened.changed, &opened.hit.text, opened.hit.end_line, &opened.hit.id), (false, &hit.text, hit.end_line, &hit.id));
        assert!(shop.index.revisions_current(meeting("shop"), std::slice::from_ref(&hit.id)).unwrap());
    }
    // A file that changed after it was indexed stays out.
    shop.fixture.write("shop/src/labels.ts", "export const LABEL_INK = 'black';\n");
    assert_eq!(shop.names(300_000), ["quote.ts", "rates.ts", "zones.ts"]);
}

#[test]
fn a_large_project_sends_the_chosen_files_and_the_ones_they_use() {
    let shop = shop(60);
    shop.index.configure(&shop.source.id, true, true).unwrap();
    assert_eq!(shop.names(300_000), ["quote.ts", "rates.ts", "zones.ts"]);
    // Each one is handed over on its own, so running out of time keeps those that were ready.
    let mut parts = Vec::new();
    let (chosen, _) = shop.ask(0);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    shop.index.more(meeting("shop"), "What does quoteParcel return?", &chosen, Default::default(), &[], 300_000, deadline, |part| parts.push(part));
    let parts: Vec<_> = parts.iter().filter(|part| !part.hits.is_empty()).map(|part| (files_of(&part.hits).len(), part.whole.len())).collect();
    assert_eq!(parts, [(1, 1); 3]);
    // A file goes entire or not at all.
    let size = |hits: &[ContextHit]| hits.iter().map(|hit| hit.text.chars().count() + 200).sum::<usize>();
    let all = size(&shop.ask(300_000).1.hits);
    assert_eq!(shop.names(all), ["quote.ts", "rates.ts", "zones.ts"]);
    assert_eq!(shop.names(all - 1), ["quote.ts", "rates.ts"]);
    assert!(shop.names(100).is_empty());
}

#[test]
fn a_description_sends_the_files_that_the_search_ranked() {
    let shop = shop(60);
    shop.index.configure(&shop.source.id, true, true).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let question = "¿Con qué se escriben las etiquetas?";
    let terms = ["label", "ink", "islands"].map(str::to_owned);
    let (hits, next) = shop.index.described(meeting("shop"), question, &terms, true, Vec::new(), deadline).unwrap();
    let chosen = cited(hits.into_iter().take(1).collect());
    let more = files_for(&shop.index, meeting("shop"), question, &chosen, next, &[], 300_000, deadline);
    let sent: Vec<String> = chosen.iter().map(|s| s.local.as_ref().unwrap().path.display().to_string())
        .chain(files_of(&more.hits).into_iter().map(|(path, _)| path)).collect();
    assert!(sent.contains(&"src/labels.ts".into()) && !sent.iter().any(|path| path.contains("filler")), "{sent:?}");
}

#[test]
fn a_question_that_only_finds_a_note_also_brings_the_small_project() {
    let shop = shop(0);
    let notes = shop.fixture.write("notes/Pricing.md", "# Pricing\nIslands pay the far price, as agreed in May.");
    let notes = add(&shop.index, Kind::Obsidian, notes.parent().unwrap().into(), Scope::Meeting("shop".into()), true);
    let question = "What did we agree about islands in May?";
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let chosen: Vec<_> = cited(shop.index.search(meeting("shop"), question, true, 5).unwrap()).into_iter()
        .filter(|source| source.local.as_ref().unwrap().source_id == notes.id).collect();
    assert_eq!(chosen.len(), 1);
    let ask = || files_for(&shop.index, meeting("shop"), question, &chosen, Default::default(), &[], 300_000, deadline);
    // The permission of the repository does nothing for a question about another source.
    shop.index.configure(&shop.source.id, true, true).unwrap();
    assert!(ask().hits.is_empty());
    shop.index.configure(&notes.id, true, true).unwrap();
    let more = ask();
    assert_eq!((files_of(&more.hits).len(), more.whole), (4, vec![shop.source.id.clone()]));
}

/// A large repository and a folder with these many short notes about the van.
fn shop_with_notes(notes: usize) -> (Shop, LocalSource) {
    let shop = shop(60);
    for i in 0..notes {
        shop.fixture.write(&format!("notes/Van {i}.md"), &format!("# Van {i}\nLa furgoneta {i} sale con las etiquetas puestas, como se habló en mayo."));
    }
    let notes = add(&shop.index, Kind::Obsidian, shop.fixture.0.join("notes"), Scope::Meeting("shop".into()), true);
    (shop, notes)
}

#[test]
fn a_description_keeps_the_notes_that_the_question_found() {
    let (shop, notes) = shop_with_notes(4);
    let deadline = || std::time::Instant::now() + Duration::from_secs(5);
    let question = "¿Con qué etiquetas sale la furgoneta desde mayo?";
    let found: Vec<_> = shop.index.search(meeting("shop"), question, true, 8).unwrap().into_iter()
        .filter(|hit| hit.source_id == notes.id).collect();
    assert_eq!(found.len(), 4);
    let terms = ["part", "inventory"].map(str::to_owned);
    let (hits, next) = shop.index.described(meeting("shop"), question, &terms, true, found.clone(), deadline()).unwrap();
    // The best code goes first and two notes are always among the chosen sources.
    assert!(hits.len() <= 8 && hits[0].kind == Kind::Git);
    let chosen_notes: Vec<_> = hits.iter().filter(|hit| hit.kind == Kind::Obsidian).map(|hit| hit.id.clone()).collect();
    assert_eq!(chosen_notes[..2], [found[0].id.clone(), found[1].id.clone()]);
    // The turns of the meeting can leave only five places. The other notes follow before any more
    // code, and none is sent twice.
    let chosen = cited(hits.into_iter().take(5).collect());
    let more = files_for(&shop.index, meeting("shop"), question, &chosen, next, &[], 300_000, deadline());
    let left = 4 - chosen.iter().filter(|source| source.local.as_ref().unwrap().source_id == notes.id).count();
    assert!(left > 0 && more.hits.len() > left);
    assert!(more.hits[..left].iter().all(|hit| hit.kind == Kind::Obsidian && !hit.dirty));
    let sent: Vec<_> = chosen.iter().map(|source| source.local.as_ref().unwrap().path.clone())
        .chain(more.hits.iter().map(|hit| hit.relative_path.clone())).collect();
    for i in 0..4 {
        assert_eq!(sent.iter().filter(|path| **path == Path::new(&format!("Van {i}.md"))).count(), 1, "{sent:?}");
    }
    assert!(more.whole.is_empty());
}

#[test]
fn the_notes_of_an_interview_never_follow_the_chosen_sources() {
    let (shop, notes) = shop_with_notes(7);
    let scope = SearchScope { profile: "interview", ..meeting("shop") };
    let deadline = || std::time::Instant::now() + Duration::from_secs(5);
    let question = "¿Con qué etiquetas sale la furgoneta desde mayo?";
    let found: Vec<_> = shop.index.search(scope, question, true, 8).unwrap().into_iter()
        .filter(|hit| hit.source_id == notes.id).collect();
    assert_eq!(found.len(), 7);
    let terms = ["part", "inventory"].map(str::to_owned);
    let (hits, next) = shop.index.described(scope, question, &terms, true, found, deadline()).unwrap();
    // What is private is taken out of the chosen sources, not of what follows them.
    let more = files_for(&shop.index, scope, question, &cited(hits.into_iter().take(1).collect()), next, &[], 300_000, deadline());
    assert!(!more.hits.is_empty() && more.hits.iter().all(|hit| hit.kind == Kind::Git));
}

#[test]
fn a_small_folder_goes_in_full_next_to_a_repository_that_does_not_fit() {
    let (shop, notes) = shop_with_notes(3);
    shop.index.configure(&shop.source.id, true, true).unwrap();
    assert_eq!(shop.names(300_000), ["quote.ts", "rates.ts", "zones.ts"]);
    // The question is in another language, so the search finds none of these notes.
    shop.index.configure(&notes.id, true, true).unwrap();
    assert_eq!(shop.names(300_000), ["quote.ts", "Van 0.md", "Van 1.md", "Van 2.md", "rates.ts", "zones.ts"]);
    assert_eq!(shop.ask(300_000).1.whole.len(), 2);
    // A folder that would take the room of the code only sends what the question finds.
    shop.fixture.write("notes/Archive.md", &format!("# Archive\n{}", "Un párrafo antiguo sobre la nave.\n".repeat(1_500)));
    shop.index.refresh(&notes.id).unwrap();
    assert_eq!(shop.names(300_000), ["quote.ts", "rates.ts", "zones.ts"]);
}

#[test]
fn the_order_of_the_files_does_not_depend_on_when_a_source_was_added() {
    let shop = shop(0);
    let notes = shop.fixture.write("notes/Pricing.md", "# Pricing\nIslands pay the far price, as agreed in May.");
    shop.index.configure(&shop.source.id, true, true).unwrap();
    let (mut earlier, mut later) = (None, None);
    while earlier.is_none() || later.is_none() {
        let notes = shop.index.add(NewSource {
            kind: Kind::Obsidian, path: notes.parent().unwrap().into(), scope: Scope::Meeting("shop".into()), allow_cloud: true, whole_files: true,
        }).unwrap();
        shop.index.refresh(&notes.id).unwrap();
        let sent = files_of(&shop.ask(300_000).1.hits);
        assert_eq!(sent.len(), 5, "{sent:?}");
        *if notes.id < shop.source.id { &mut earlier } else { &mut later } = Some(sent);
        shop.index.revoke(&notes.id).unwrap();
    }
    assert_eq!(earlier, later);
}

#[test]
fn a_file_goes_once_and_never_if_it_was_set_aside() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let plan = fixture.write("Notes/Plan.md", "# Launch\nThe launch is in May.\n\n# Budget\nIt costs 40.");
    fixture.write("Notes/Team.md", "# Team\nFour people.");
    for path in [plan.clone(), plan.parent().unwrap().into()] {
        let source = index.add(NewSource {
            kind: Kind::Obsidian, path, scope: Scope::Meeting("launch".into()), allow_cloud: true, whole_files: true,
        }).unwrap();
        index.refresh(&source.id).unwrap();
    }
    let question = "When is the launch?";
    let chosen = cited(index.search(meeting("launch"), question, true, 1).unwrap());
    let ask = |excluded: &[PathBuf]| {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        files_for(&index, meeting("launch"), question, &chosen, Default::default(), excluded, 300_000, deadline).hits
    };
    let count = |hits: &[ContextHit], text: &str| hits.iter().filter(|hit| hit.text.contains(text)).count();
    let hits = ask(&[]);
    assert_eq!([count(&hits, "in May"), count(&hits, "costs 40"), count(&hits, "Four people")], [0, 1, 1]);
    let excluded: Vec<_> = index.sources(meeting("launch")).unwrap().iter()
        .filter_map(|source| index.file(meeting("launch"), &source.id, Path::new("Plan.md"))).collect();
    assert_eq!(excluded, [plan.clone(), plan]);
    let hits = ask(&excluded[..1]);
    assert_eq!([count(&hits, "costs 40"), count(&hits, "Four people")], [0, 1]);
}

#[test]
fn every_piece_of_a_very_long_line_is_sent() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let words: Vec<_> = (0..700).map(|i| format!("word{i}")).collect();
    fixture.write("shop/src/words.ts", &format!("export const WORDS = '{}';\n", words.join(" ")));
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let source = add(&index, Kind::Git, root, Scope::Meeting("shop".into()), true);
    index.configure(&source.id, true, true).unwrap();
    let hits = index.search(meeting("shop"), "Where is word350 in WORDS?", true, 1).unwrap();
    assert_eq!((hits.len(), hits[0].start_line, hits[0].end_line), (1, 1, 1));
    let chosen = cited(hits);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let more = files_for(&index, meeting("shop"), "Where is word350 in WORDS?", &chosen, Default::default(), &[], 300_000, deadline);
    let sent = |word: &String| chosen.iter().map(|source| &source.text).chain(more.hits.iter().map(|hit| &hit.text))
        .any(|text| text.split(|c: char| !c.is_alphanumeric()).any(|other| other == word));
    let missing: Vec<_> = words.iter().filter(|word| !sent(word)).collect();
    // The line is cut by size, so a word can be divided between two pieces.
    assert!(missing.len() < 5, "{missing:?}");
}

#[test]
fn an_interview_never_sends_entire_notes() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let path = fixture.write("Notes/Story.md", "# Outage\nThe outage lasted two hours.\n\n# Salary\nI would accept 40.");
    for profile in ["meeting", "interview"] {
        let source = index.add(NewSource {
            kind: Kind::Obsidian, path: path.parent().unwrap().into(), scope: Scope::Profile(profile.into()), allow_cloud: true, whole_files: true,
        }).unwrap();
        index.refresh(&source.id).unwrap();
        let scope = SearchScope { meeting_id: "any", profile, project: None };
        let chosen = cited(index.search(scope, "How long did the outage last?", true, 1).unwrap());
        assert!(chosen[0].text.contains("two hours") && !chosen[0].text.contains("40"));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let more = files_for(&index, scope, "How long did the outage last?", &chosen, Default::default(), &[], 300_000, deadline);
        assert_eq!(more.hits.iter().any(|hit| hit.text.contains("40")), profile == "meeting");
        assert_eq!(more.whole.is_empty(), profile == "interview");
    }
}

#[test]
fn an_interview_gets_the_code_of_a_repository_and_not_what_was_written_in_it() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("shop/src/queue.ts", "export function drainQueue(items: string[]) {\n  return items.splice(0, BATCH);\n}\n");
    fixture.write("shop/src/batch.ts", "export const BATCH = 25;\n");
    fixture.write("shop/settings.toml", "[queue]\nnight = true\n");
    fixture.write("shop/README", "The queue is drained at night.");
    fixture.write("shop/prep/Story.md", "# Salary\nI would accept 40.");
    fixture.write("shop/prep/offer.TXT", "The other offer is 45.");
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    for profile in ["meeting", "interview"] {
        let source = index.add(NewSource {
            kind: Kind::Git, path: root.clone(), scope: Scope::Profile(profile.into()), allow_cloud: true, whole_files: true,
        }).unwrap();
        index.refresh(&source.id).unwrap();
        let scope = SearchScope { meeting_id: "any", profile, project: None };
        let question = "What does drainQueue return?";
        let chosen = cited(index.search(scope, question, true, 1).unwrap());
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let more = files_for(&index, scope, question, &chosen, Default::default(), &[], 300_000, deadline);
        let sent = |text: &str| more.hits.iter().any(|hit| hit.text.contains(text));
        assert!(sent("BATCH = 25") && sent("night = true"), "{profile}");
        assert_eq!(["drained at night", "accept 40", "offer is 45"].map(sent), [profile == "meeting"; 3]);
    }
}

/// The name before a parenthesis can follow any symbol, or be apart from it.
#[test]
fn symbols_before_a_parenthesis_do_not_stop_the_index() {
    let fixture = Fixture::new();
    let index = fixture.index();
    // The text of a string or of a long comment is read as any other line.
    let lines = "'Orders —ask(sku)',\n¿cuántos(sku)?\n注文、数(sku)\n“total”(sku)\nun ñu (sku)\n";
    for extension in ["dart", "java", "cs", "cpp", "go", "kt", "swift", "ts", "py", "rb"] {
        fixture.write(&format!("shop/a.{extension}"), &format!("{lines}func (—ñ) (sku)\nfun —ñ<é>.(sku)\n"));
    }
    fixture.write("shop/last.dart", &format!("{lines}Duration restPause(int tries) {{\n  return Duration(seconds: tries * 7);\n}}\n"));
    let root = fixture.0.join("shop");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, Scope::Meeting("desk".into()), true);
    assert_eq!(index.sources(meeting("desk")).unwrap()[0].files, 11);
    let hits = index.search(meeting("desk"), "What does restPause return?", true, 1).unwrap();
    assert_eq!(hits[0].heading.as_deref(), Some("restPause"));
}

#[test]
fn another_commit_keeps_the_passages_of_the_files_that_did_not_change() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("shop/queue.ts", "export function drainQueue() {\n  return 25;\n}\n");
    fixture.write("shop/price.ts", "export function basePrice() {\n  return 40;\n}\n");
    let root = fixture.0.join("shop");
    let commit = || {
        git(&root, &["add", "."]);
        git(&root, &["-c", "user.name=Fixture", "-c", "user.email=local@example.invalid", "commit", "-qm", "step"]);
        git(&root, &["rev-parse", "HEAD"])
    };
    git(&root, &["init", "-q"]);
    commit();
    let source = add(&index, Kind::Git, root.clone(), Scope::Meeting("desk".into()), true);
    let passages = |path: &str| -> (Vec<i64>, Option<String>) {
        let db = index.open().unwrap();
        let mut rows = db.prepare(
            "SELECT g.rowid,f.commit_id FROM local_files f JOIN local_fragments g ON g.file_id=f.id WHERE f.path=?1 ORDER BY g.rowid").unwrap();
        let found: Vec<(i64, Option<String>)> = rows.query_map([path], |row| Ok((row.get(0)?, row.get(1)?))).unwrap().map(|row| row.unwrap()).collect();
        (found.iter().map(|row| row.0).collect(), found[0].1.clone())
    };
    let kept = passages("price.ts").0;
    fixture.write("shop/queue.ts", "export function drainQueue() {\n  return 50;\n}\n");
    let head = commit();
    index.refresh(&source.id).unwrap();
    assert_eq!(passages("price.ts"), (kept, Some(head.clone())));
    for (question, text) in [("What does basePrice return?", "return 40"), ("What does drainQueue return?", "return 50")] {
        let hits = index.search(meeting("desk"), question, true, 1).unwrap();
        assert!(hits[0].text.contains(text) && hits[0].commit.as_ref() == Some(&head) && !hits[0].dirty, "{hits:?}");
    }
}

#[test]
fn manual_search_follows_compound_identifiers_within_grants_and_budget() {
    let (fixture, root, _) = graph_repo();
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("manual".into()), true);
    let anchor = index.search(meeting("manual"), "retryInvoice", true, 1).unwrap().remove(0);
    let query = "¿Cómo funciona la cola de facturas pendientes?";
    let mut hits = vec![anchor.clone()];
    for i in 1..=4 {
        let mut h = anchor.clone();
        h.id = format!("existing-{i}");
        h.path = format!("entry-{i}.ts").into();
        h.text = "const limit = 1;".into();
        hits.push(h);
    }
    let mut other = anchor.clone();
    other.path = "unrelated.ts".into();
    other.id = "unrelated".into();
    other.text = "export function retryInvoiceTemplate() {}".into();
    hits.push(other.clone());
    other.id = "another-root".into();
    other.source_id = "another-root".into();
    other.text = "retryInvoice()".into();
    hits.push(other);
    let mut peer = anchor.clone();
    peer.id = "dispatch".into();
    peer.path = "dispatch.ts".into();
    peer.text = "return retryInvoice();".into();
    hits.push(peer.clone());
    let selected = manual_hits(query, hits.clone());
    assert_eq!(selected.len(), 6);
    assert_eq!(selected[5].id, peer.id);
    for hit in hits.iter_mut().take(5) {
        hit.text = format!("retryInvoice {}", "x".repeat(files::MAX_FRAGMENT_CHARS));
    }
    assert_eq!(manual_hits(query, hits).len(), 5);
}

#[test]
fn manual_search_finds_translated_policy_next_to_draft() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("notes/idea.md", "# Borrador de auditoría\nCambiar verifyCertificate a siete días.");
    fixture.write("notes/checks.md", "# Certificate renewal in force\nAudit every five days.");
    let scope = Scope::Meeting("manual".into());
    add(&index, Kind::Obsidian, fixture.write("rules/idea.md", "# Borrador\nRestricted."), scope.clone(), false);
    add(&index, Kind::Obsidian, fixture.0.join("notes"), scope, true);
    let query = "Compara verifyCertificate con el borrador y la regla vigente de auditoría";
    assert!(manual_enabled(query));
    let hits = index.search_with_progress(meeting("manual"), query, true, Some(Kind::Obsidian), 8, None, |_| true).unwrap();
    assert!(hits.iter().any(|h| h.text.contains("five days")));
    assert!(hits.iter().any(|h| h.text.contains("siete días")));
    assert!(hits.iter().all(|h| !h.text.contains("Restricted")));
}

#[test]
fn manual_search_preserves_a_named_definition_when_policy_notes_fill_the_shortlist() {
    let (fixture, root, _) = graph_repo();
    let index = fixture.index();
    add(&index, Kind::Git, root, Scope::Meeting("manual".into()), true);
    let mut definition = index.search(meeting("manual"), "retryInvoice", true, 1).unwrap().remove(0);
    definition.relative_path = "lib/yielding.ts".into();
    definition.heading = Some("yielding".into());
    definition.text = "export function yielding(){return 2;}".into();
    definition.title = "yielding".into();
    let query = "Compare the approved policy on reported inventory trends with yielding.";
    let mut notes: Vec<_> = (0..5).map(|i| {
        let mut h = definition.clone();
        h.id = format!("policy-{i}");
        h.kind = Kind::Obsidian;
        h.heading = None;
        h.relative_path = format!("policy-{i}.md").into();
        h.text = "Approved policy on reported inventory trends.".into();
        h.title = h.text.clone();
        h.source_id = "notes".into();
        h
    }).collect();
    notes.push(definition.clone());
    let selected = manual_hits(query,notes);
    assert!(selected.iter().any(|h| h.id == definition.id));
    assert!(selected.len() <= 8);
}

#[tokio::test]
async fn second_pass_respects_grants_changed_files_and_deadline() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let scope = Scope::Meeting("workshop".into());
    let root = fixture.0.join("lib");
    fixture.write(
        "lib/service.ts",
        "export function storageFee(n: number) { return n * 2; }\n",
    );
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, scope.clone(), true);

    let note = "# Leather shoes\n\nA leather shoe costs seven units per month.\n";
    for (folder, grant, cloud) in [
        ("mine", scope.clone(), false),
        ("elsewhere", Scope::Meeting("elsewhere".into()), true),
        ("allowed", scope.clone(), true),
    ] {
        fixture.write(&format!("{folder}/rules.md"), note);
        add(&index, Kind::Obsidian, fixture.0.join(folder), grant, cloud);
    }
    let scope = meeting("workshop");
    let question = "¿Respeta storageFee el acuerdo sobre los zapatos de cuero?";
    let hits = memory::pilot_meeting_hits(&index, scope, question, true, 8).await;
    assert!(hits.iter().any(|h| h.kind == Kind::Git));
    let notes: Vec<_> = hits.iter().filter(|h| h.kind == Kind::Obsidian).collect();
    assert_eq!(notes.len(), 1);
    let at = &fixture.0.join("allowed/rules.md");
    assert_eq!(&notes[0].path, at);
    let resolved = index.resolve(scope, &notes[0].id).unwrap();
    assert!(!resolved.changed && resolved.hit.text == notes[0].text);
    assert!(index.resolve(meeting("elsewhere"), &notes[0].id).is_err());
    let code: Vec<_> = hits.into_iter().filter(|h| h.kind == Kind::Git).collect();
    let expired = index.supplement(scope, question, true, code.clone(), Instant::now());
    assert!(matches!(expired, Ok(None)));
    fs::write(at, "# Price list\n\nA different subject.").unwrap();
    let hits = memory::pilot_meeting_hits(&index, scope, question, true, 8).await;
    assert!(hits.iter().all(|h| h.kind != Kind::Obsidian));
}

#[tokio::test]
async fn translated_lookup_in_a_large_grant_uses_current_rows() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let scope = Scope::Meeting("retail".into());
    let root = fixture.0.join("lib");
    fixture.write("lib/menu.ts", "export function dailyMenu() { return 7; }\n");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    add(&index, Kind::Git, root, scope.clone(), true);
    for i in 0..=MAX_SCOPED_SEARCH_FRAGMENTS {
        fixture.write(&format!("public/other{i}.md"), "# Agenda\n\nDiscuss the budget.\n");
    }
    fixture.write("public/rule.md", "# Bread and milk\n\nBread and milk cost five.\n");
    add(&index, Kind::Obsidian, fixture.0.join("public"), scope, true);
    let query = "¿Se ajusta dailyMenu a la regla sobre leche y pan?";
    let hits = memory::pilot_meeting_hits(&index, meeting("retail"), query, true, 8).await;
    assert!(hits.iter().any(|h| h.kind == Kind::Obsidian && h.text.contains("Bread and milk")));
    assert!(!hits.iter().any(|h| h.text.contains("Discuss the budget")));
}

#[test]
fn equal_rank_uses_source_location_before_random_fragment_ids() {
    let fixture = Fixture::new();
    let index = fixture.index();
    for file in ["zinc", "aluminum"] {
        fixture.write(&format!("book/{file}.md"), "# Material\n\nThermal conductivity.\n");
    }
    add(&index, Kind::Obsidian, fixture.0.join("book"), Scope::Meeting("metals".into()), true);
    let mut passages = scoped_passages(
        &index.open().unwrap(), meeting("metals"), true, &["obsidian".to_owned()],
    ).unwrap().unwrap();
    assert_eq!(passages.len(), 2);
    assert_eq!(passages[0].hit.relative_path, Path::new("aluminum.md"));
    passages[0].fragment_id = "z".into();
    passages[1].fragment_id = "a".into();
    let sorted = order_candidates(passages.into_iter().rev().map(|p| (p, -1.0)).collect());
    assert_eq!(sorted[0].hit.relative_path, Path::new("aluminum.md"));
}

#[test]
fn identifiers_do_not_choose_a_search_scope() {
    for q in ["How does mockupTestScore calculate a rate?",
              "¿Cuánto devuelve fixturePrice para tres lámparas?",
              "Explain test_pressure for this reading.",
              "Which units are used in mockVoltage?"] {
        assert!(!files::SearchTerms::new(q).unwrap().prefers_tests(), "{q}");
    }
    for q in ["Which tests cover productionRate?",
              "Show me the mock for test_pressure.",
              "¿Qué fixture utiliza mockVoltage?",
              "Read tests/productionRate.ts",
              "Read `test_delivery.py`.",
              "Describe shipping_test.go"] {
        assert!(files::SearchTerms::new(q).unwrap().prefers_tests(), "{q}");
    }
}

/// A vector that says which of these words a text has, in either language.
fn subject(text: &str) -> Option<Vec<f32>> {
    let text = text.to_lowercase();
    let mut vector = vec![0.01; 384];
    for (i, words) in [["fianza", "deposit"], ["llave", "key"], ["ruido", "noise"]].iter().enumerate() {
        vector[i] += words.iter().map(|word| text.matches(word).count() as f32).sum::<f32>();
    }
    Some(vector)
}

#[test]
fn notes_in_another_language_are_found_by_their_meaning() {
    let fixture = Fixture::new();
    let index = fixture.index();
    let spanish = |about: &str| format!("# Acuerdo\nEn la reunión de enero todos los vecinos decidieron por mayoría que {about} se revisa cada año.");
    let deposit = fixture.write("notes/fianza.md", &spanish("la fianza"));
    fixture.write("notes/llaves.md", &spanish("la llave del portal"));
    fixture.write("notes/deposit.md", "# Deposit\nWe agreed with the neighbours that the deposit is always returned within a month.");
    fixture.write("private/fianza.md", &spanish("la fianza secreta"));
    let scope = meeting("flat");
    let notes = add(&index, Kind::Obsidian, fixture.0.join("notes"), Scope::Meeting("flat".into()), true);
    add(&index, Kind::Obsidian, fixture.0.join("private"), Scope::Meeting("flat".into()), false);
    let soon = || Instant::now() + Duration::from_secs(5);
    let ask = |scope, language: &str, chosen: &[Source]| -> Vec<String> {
        index.foreign_notes(scope, language, chosen, soon(), || subject("How much is the deposit?")).unwrap()
            .into_iter().map(|hit| hit.relative_path.display().to_string()).collect()
    };
    assert!(ask(scope, "eng", &[]).is_empty());
    assert!(index.prepare_foreign_notes(scope, "eng", subject).unwrap());
    assert!(!index.prepare_foreign_notes(meeting("other"), "eng", subject).unwrap());
    // The ones in the language of the question are left to the words, and nothing leaves without permission.
    assert_eq!(ask(scope, "eng", &[]), ["fianza.md", "llaves.md"]);
    assert!(ask(meeting("other"), "eng", &[]).is_empty());
    // Only what a language needs is prepared, and only once.
    assert!(ask(scope, "spa", &[]).is_empty());
    index.prepare_foreign_notes(scope, "eng", |_| panic!("prepared twice")).unwrap();
    let read = std::cell::RefCell::new(Vec::new());
    index.prepare_foreign_notes(scope, "spa", |text| { read.borrow_mut().push(text.to_owned()); subject(text) }).unwrap();
    assert!(matches!(read.borrow().as_slice(), [only] if only.contains("deposit is always returned")), "{read:?}");
    assert_eq!(ask(scope, "spa", &[]), ["deposit.md"]);
    // What the answer already has does not go twice.
    let found: Vec<Source> = index.search(scope, "fianza vecinos", true, 4).unwrap().into_iter()
        .filter(|hit| hit.path == deposit).map(Source::from).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(ask(scope, "eng", &found), ["llaves.md"]);
    // The same note linked on its own is still one, and a change during the search leaves it out.
    let alone = add(&index, Kind::Obsidian, deposit.clone(), Scope::Meeting("flat".into()), true);
    index.prepare_foreign_notes(scope, "eng", subject).unwrap();
    assert_eq!(ask(scope, "eng", &[]), ["fianza.md", "llaves.md"]);
    index.revoke(&alone.id).unwrap();
    let during = index.foreign_notes(scope, "eng", &[], soon(), || {
        fs::write(&deposit, spanish("el jardín")).unwrap();
        index.refresh(&notes.id).unwrap();
        subject("How much is the deposit?")
    }).unwrap();
    assert_eq!(during.iter().map(|hit| hit.relative_path.as_path()).collect::<Vec<_>>(), [Path::new("llaves.md")]);
    // A note that changed waits to be prepared again, and its permission can go.
    fs::write(&deposit, spanish("el ruido")).unwrap();
    assert_eq!(ask(scope, "eng", &[]), ["llaves.md"]);
    index.refresh(&notes.id).unwrap();
    assert_eq!(ask(scope, "eng", &[]), ["llaves.md"]);
    index.prepare_foreign_notes(scope, "eng", subject).unwrap();
    assert_eq!(ask(scope, "eng", &[]).len(), 2);
    // A note that changes while it is prepared does not keep the meaning that it had.
    fs::write(&deposit, spanish("la fianza")).unwrap();
    index.refresh(&notes.id).unwrap();
    let changed = std::cell::Cell::new(false);
    index.prepare_foreign_notes(scope, "eng", |text| {
        if text.contains("fianza") && !changed.replace(true) {
            fs::write(&deposit, spanish("el tejado")).unwrap();
            index.refresh(&notes.id).unwrap();
        }
        subject(text)
    }).unwrap();
    assert!(changed.get());
    assert_eq!(ask(scope, "eng", &[]), ["llaves.md"]);
    index.configure(&notes.id, false, false).unwrap();
    assert!(ask(scope, "eng", &[]).is_empty());
}

#[test]
fn a_file_is_the_same_one_with_any_way_to_write_its_name() {
    let fixture = Fixture::new();
    let guide = fixture.write("notes/Guía.md", "# Guía");
    let other = fixture.write("notes/Otra.md", "# Guía");
    assert!(files::same(&guide, &guide) && !files::same(&guide, &other));
    assert!(files::same(Path::new("/gone/a.md"), Path::new("/gone/a.md")) && !files::same(Path::new("/gone/a.md"), Path::new("/gone/b.md")));
    // The disk decides if these are one file. Most Macs say so.
    for name in ["notes/GUÍA.md", "notes/Gui\u{301}a.md"] {
        let path = fixture.0.join(name);
        assert_eq!(files::same(&guide, &path), path.exists(), "{name}");
    }
}

#[test]
fn an_index_without_meanings_is_brought_up_to_date() {
    let fixture = Fixture::new();
    let index = fixture.index();
    fixture.write("notes/plan.md", "# Plan\nLa reunión de los vecinos decidió que la llave se entrega cada lunes por la mañana.");
    add(&index, Kind::Obsidian, fixture.0.join("notes"), Scope::Meeting("flat".into()), true);
    index.open().unwrap().execute_batch("DROP TABLE local_meanings; PRAGMA user_version=4;").unwrap();
    index.prepare_foreign_notes(meeting("flat"), "eng", subject).unwrap();
    let hits = index.foreign_notes(meeting("flat"), "eng", &[], Instant::now() + Duration::from_secs(5), || subject("The key?")).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(index.search(meeting("flat"), "llave", true, 4).unwrap().len(), 1);
}
