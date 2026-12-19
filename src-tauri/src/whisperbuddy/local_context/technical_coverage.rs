//! Offline replay of published synthetic data. Run with
//! cargo test --lib offline_technical_coverage -- --ignored --nocapture
//! Inputs, expected anchors and the frozen CSV stay outside the indexed roots.
//! If the Summit CSV is present, also report a separate replay of sent cases
//! under the current retriever. The recorded build labels each original cohort.
//! To inspect the final structured requests for one frozen synthetic suite:
//! WB_TECHNICAL_SUITE=crosscheck cargo test --lib offline_technical_requests -- --ignored --nocapture
//! Check the 0.1.66 evidence and route baseline without calling a provider:
//! cargo test --lib offline_technical_regressions -- --ignored --nocapture
use super::{add, Fixture};
use crate::whisperbuddy::{
    local_context::{Index, Kind, Scope, SearchScope},
    memory::{self, Source, SourceKind},
    providers::{question_request, verify_passage_contract},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Deserialize)]
struct Bank {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    question: String,
    kind: String,
    sources: Vec<Anchor>,
}

#[derive(Deserialize)]
struct Anchor {
    path: PathBuf,
    contains: String,
}

fn contains(source: &Source, anchor: &Anchor) -> bool {
    source
        .local
        .as_ref()
        .is_some_and(|file| file.path == anchor.path)
        && source.text.contains(&anchor.contains)
}

#[derive(Debug, Default)]
struct Coverage {
    complete: usize,
    cases: usize,
    anchors: usize,
    passages: usize,
    off_topic_files: usize,
    policy_hints: usize,
    policy_hits: usize,
    first_code_hits: usize,
    code_only_with_notes: usize,
}

impl Coverage {
    fn record(&mut self, case: &Case, sources: &[Source]) -> usize {
        let expected = &case.sources;
        let found = expected
            .iter()
            .filter(|a| sources.iter().any(|s| contains(s, a)))
            .count();
        self.complete += usize::from(found == expected.len());
        self.cases += 1;
        self.anchors += found;
        self.passages += sources.len();
        self.off_topic_files += sources
            .iter()
            .filter(|source| {
                !expected
                    .iter()
                    .any(|a| source.local.as_ref().unwrap().path == a.path)
            })
            .count();
        if sources
            .iter()
            .find(|s| s.kind == SourceKind::Git)
            .is_some_and(|s| expected.iter().any(|a| contains(s, a)))
        {
            self.first_code_hits += 1;
        }
        if !expected
            .iter()
            .any(|a| a.path.extension().is_some_and(|ext| ext == "md"))
            && sources.iter().any(|s| s.kind == SourceKind::Obsidian)
        {
            self.code_only_with_notes += 1;
        }
        if let Some(guide) = memory::technical_context(&case.question, sources) {
            if let Some(hints) = guide["check_policy"].as_array() {
                for hint in hints {
                    let source = &sources[hint.as_u64().unwrap() as usize - 1];
                    assert_eq!(source.kind, SourceKind::Obsidian);
                    self.policy_hints += 1;
                    self.policy_hits += usize::from(expected.iter().any(|a| contains(source, a)));
                }
            }
        }
        found
    }
}

fn index_pair(fixture: &Fixture, pair: &Path) -> Index {
    let index = fixture.index();
    for (kind, path) in [(Kind::Git, "repo"), (Kind::Obsidian, "notes")] {
        add(
            &index,
            kind,
            pair.join(path),
            Scope::Meeting("fixture".into()),
            true,
        );
    }
    index
}

async fn retrieve(index: &Index, case: &Case) -> Vec<Source> {
    let scope = SearchScope {
        meeting_id: "fixture",
        profile: "interview",
        project: None,
    };
    let hits = memory::pilot_meeting_hits(index, scope, &case.question, true, 8).await;
    if std::env::var_os("WB_VERIFY_SYNTHETIC_CITATIONS").is_some() {
        for hit in &hits {
            let resolved = index.resolve(scope, &hit.id).expect("reopen synthetic citation");
            assert!(!resolved.changed && hit.allow_cloud);
            assert_eq!(resolved.hit.text, hit.text);
            assert_eq!(resolved.hit.relative_path, hit.relative_path);
            assert_eq!(resolved.hit.start_line, hit.start_line);
            assert_eq!(resolved.hit.end_line, hit.end_line);
        }
    }
    let mut sources: Vec<_> = hits.into_iter().map(Source::from).collect();
    let audit = std::env::var_os("WB_AUDIT_SYNTHETIC").is_some();
    let matches = |rows: &[Source]| -> String {
        case.sources
            .iter()
            .map(|anchor| {
                if rows.iter().any(|s| contains(s, anchor)) {
                    '1'
                } else {
                    '-'
                }
            })
            .collect()
    };
    let retrieved = audit.then(|| matches(&sources));
    crate::whisperbuddy::providers::select_technical_sources(&case.question, &mut sources);
    if let Some(retrieved) = retrieved {
        let terms = super::files::SearchTerms::new(&case.question);
        eprintln!(
            "synthetic_hits {} manual={} tests={} retrieved={} selected={}",
            case.id,
            super::manual_enabled(&case.question),
            terms.is_some_and(|t| t.prefers_tests()),
            retrieved,
            matches(&sources),
        );
    }
    assert!(sources.len() <= 8);
    sources
}

async fn summit_replay(root: &Path, pairs: &Path) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/technical-recorded/gemini-summit-0.1.54.csv");
    if !path.try_exists().unwrap() {
        return;
    }
    let csv = fs::read_to_string(path).unwrap();
    let mut lines = csv.lines();
    let header = lines.next().unwrap();
    assert!(header.starts_with("revision,suite,domain,repeat,case,"));
    // The exported first five fields and the metadata after grading_es are
    // comma-free. Count from the right to skip quoted commas in the grade.
    let revision = header
        .rsplit(',')
        .position(|key| key == "source_revision")
        .or_else(|| header.rsplit(',').position(|key| key == "build"));
    let mut sent = BTreeMap::<_, BTreeMap<_, _>>::new();
    for row in lines {
        let mut fields = row.splitn(6, ',');
        if fields.nth(1) != Some("summit") {
            continue;
        }
        let domain = fields.next().unwrap();
        let id = fields.nth(1).unwrap();
        if id == "T08" {
            continue; // Sent with altered whitespace.
        }
        assert!(matches!(domain, "a" | "b" | "c"));
        let cohort = revision
            .and_then(|i| row.rsplit(',').nth(i))
            .filter(|value| !value.is_empty())
            .unwrap_or(domain);
        assert!(sent.entry(domain).or_default().insert(id, cohort).is_none());
    }
    let mut groups = BTreeMap::<_, (Coverage, usize, Vec<String>)>::new();
    let mut checked = 0;
    for (domain, mut ids) in sent {
        let fixture = Fixture::new();
        let index = index_pair(&fixture, &pairs.join("summit").join(domain));
        let bank: Bank = serde_json::from_slice(
            &fs::read(root.join("summit").join(format!("{domain}.json"))).unwrap(),
        )
        .unwrap();
        for case in bank.cases {
            let Some(cohort) = ids.remove(case.id.as_str()) else {
                continue;
            };
            let sources = retrieve(&index, &case).await;
            let (keys, body, _) = verify_passage_contract(&case.question, &sources, None)
                .expect("structured Summit request");
            checked += keys;
            if std::env::var_os("WB_AUDIT_SYNTHETIC").is_some() {
                eprintln!("synthetic_body={body}");
            }
            let (coverage, total, missing) = groups.entry(cohort).or_default();
            coverage.record(&case, &sources);
            *total += case.sources.len();
            for (i, anchor) in case.sources.iter().enumerate() {
                if !sources.iter().any(|s| contains(s, anchor)) {
                    missing.push(format!("{}#{}", case.id, i + 1));
                }
            }
        }
        assert!(ids.is_empty(), "unrecognized Summit IDs: {ids:?}");
    }
    eprintln!("summit eligible passage keys checked={checked}");
    for (cohort, (coverage, total, missing)) in groups {
        eprintln!(
            "summit cohort={cohort} anchors={}/{total} off_reference_passages={}/{} missing={missing:?} {coverage:?}",
            coverage.anchors, coverage.off_topic_files, coverage.passages
        );
    }
}

// A replay measures the new request builder. It does not reconstruct historical
// requests from logs, or infer that the model used the available evidence.
#[derive(Default)]
struct Requests {
    losses: Vec<String>,
    counts: BTreeMap<&'static str, Vec<usize>>,
    anchors: usize,
    complete: usize,
    single_anchors: usize,
    single_cases: usize,
    function_keys: BTreeMap<usize, usize>,
    anchored_function_keys: BTreeMap<usize, usize>,
}

// Count keys spanning each complete top-level TypeScript function visible
// in the fixtures. Only count the conventional multiline form ending with
// a left-aligned brace. A split before the declaration is not a split inside it.
fn function_widths(passages: &[&str]) -> Vec<usize> {
    let mut widths = Vec::new();
    let mut start = None;
    for (i, passage) in passages.iter().enumerate() {
        for line in passage.lines() {
            if line.starts_with("export function ") || line.starts_with("function ") {
                start = Some(i);
            } else if line == "}" {
                if let Some(first) = start.take() {
                    widths.push(i + 1 - first);
                }
            }
        }
    }
    widths
}

#[test]
fn function_key_counts_exclude_imports_and_partial_definitions() {
    let passages = [
        "import { x } from './x'\n",
        "export function read() {\n  if (x) {\n    return 1\n  }\n",
        "  return 0\n}\nfunction next() {\n  return 2\n}\n",
        "export function cut() {\n",
    ];
    assert_eq!(function_widths(&passages), [2, 1]);
}

impl Requests {
    fn record(&mut self, case: &Case, sources: &[Source]) {
        let model =
            std::env::var("WB_TECHNICAL_MODEL").unwrap_or_else(|_| "gemini-3.1-flash-lite".into());
        assert!(matches!(
            model.as_str(),
            "gemini-3.1-flash-lite" | "gemini-3.5-flash-lite"
        ));
        let Some((keys, body, design)) =
            verify_passage_contract(&case.question, sources, Some(&model))
        else {
            // Count a different route as a miss, never as structured evidence.
            eprintln!("request {} outside_structured_route", case.id);
            self.losses.push(format!("{} unstructured", case.id));
            return;
        };
        let parts = &body["contents"][0]["parts"];
        let context = parts[0]["text"].as_str().unwrap();
        let evidence: Value = serde_json::from_str(context).unwrap();
        let rows = evidence["sources"].as_array().unwrap();
        let schema = &body["generationConfig"]["responseJsonSchema"];
        // Count the contract the provider actually receives, independently
        // of retrieval success or the task label in the synthetic fixture.
        let route =
            if (schema.is_null() && design) || schema["properties"].get("proposal").is_some() {
                "engineering"
            } else {
                "code_trace"
            };
        let level = body["generationConfig"]["thinkingConfig"]["thinkingLevel"]
            .as_str()
            .unwrap_or("unset");
        eprintln!("contract {} route={route} level={level}", case.id);
        if (case.kind == "solution") != (route == "engineering") {
            self.losses
                .push(format!("{} task={} route={route}", case.id, case.kind));
        }
        let system = body["systemInstruction"]["parts"][0]["text"]
            .as_str()
            .unwrap();
        // Only available in this test, whose sources come exclusively
        // from the hash-checked synthetic corpus.
        if std::env::var_os("WB_AUDIT_SYNTHETIC").is_some() {
            eprintln!("synthetic_body {} {body}", case.id);
        }
        let bytes = body.to_string().len();
        for (name, value) in [
            ("body_bytes", bytes),
            ("system_bytes", system.len()),
            (
                "schema_bytes",
                if schema.is_null() {
                    0
                } else {
                    schema.to_string().len()
                },
            ),
            ("context_bytes", context.len()),
            ("question_bytes", parts[1]["text"].as_str().unwrap().len()),
            ("sources", rows.len()),
            ("keys", keys),
        ] {
            self.counts.entry(name).or_default().push(value);
        }
        // Never join across files or distinct source excerpts. A check hint,
        // worked example or a question that quotes the anchor cannot earn a hit.
        let mut hits = vec!['-'; case.sources.len()];
        let mut widths = Vec::new();
        for row in rows {
            let path = Path::new(row["file"]["path"].as_str().unwrap());
            let passages: Vec<_> = if let Some(text) = row["text"].as_str() {
                vec![text]
            } else {
                row["passages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["text"].as_str().unwrap())
                    .collect()
            };
            let literal = passages.concat();
            let mut anchored = false;
            for (hit, anchor) in hits.iter_mut().zip(&case.sources) {
                if path == anchor.path && literal.contains(&anchor.contains) {
                    anchored = true;
                    if passages.iter().any(|t| t.contains(&anchor.contains)) {
                        *hit = '1';
                    } else if *hit == '-' {
                        *hit = '+';
                    }
                }
            }
            if row["kind"] == "git" {
                for width in function_widths(&passages) {
                    *self.function_keys.entry(width).or_default() += 1;
                    if anchored {
                        *self.anchored_function_keys.entry(width).or_default() += 1;
                    }
                    widths.push(width);
                }
            }
        }
        let hits: String = hits.into_iter().collect();
        if !hits.bytes().all(|c| c == b'1') {
            self.losses.push(format!("{} anchors={hits}", case.id));
        }
        self.anchors += hits.len() - hits.matches('-').count();
        self.complete += usize::from(!hits.contains('-'));
        self.single_anchors += hits.matches('1').count();
        self.single_cases += usize::from(hits.bytes().all(|c| c == b'1'));
        eprintln!(
            "request {} anchors={hits} body_bytes={bytes} keys={keys} function_keys={widths:?}",
            case.id
        );
    }

    fn report(&mut self, cases: usize, total: usize) {
        eprintln!(
            "structured anchors={}/{total} complete={}/{cases} single_key_anchors={}/{total} single_key_complete={}/{cases}",
            self.anchors, self.complete, self.single_anchors, self.single_cases
        );
        eprintln!(
            "function_key_histogram all={:?} in_excerpts_with_anchor={:?}",
            self.function_keys, self.anchored_function_keys
        );
        for (name, values) in &mut self.counts {
            values.sort_unstable();
            let n = values.len();
            let percentile = |p: usize| values[(n * p).div_ceil(100) - 1];
            eprintln!(
                "{name} n={n} min={} p50={} p95={} max={}",
                values[0],
                percentile(50),
                percentile(95),
                values[n - 1]
            );
        }
    }
}

async fn replay(root: &Path, pairs: &Path, suite: &str, audit: bool) -> Vec<String> {
    let mut coverage = Coverage::default();
    let mut total = 0;
    let mut missing = Vec::new();
    let mut requests = Requests::default();
    for domain in ["a", "b", "c"] {
        let fixture = Fixture::new();
        let index = index_pair(&fixture, &pairs.join(suite).join(domain));
        let bank: Bank = serde_json::from_slice(
            &fs::read(root.join(suite).join(format!("{domain}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(bank.cases.len(), 10);
        for case in bank.cases {
            let sources = retrieve(&index, &case).await;
            coverage.record(&case, &sources);
            if audit {
                requests.record(&case, &sources);
            }
            total += case.sources.len();
            for (i, anchor) in case.sources.iter().enumerate() {
                if !sources.iter().any(|s| contains(s, anchor)) {
                    missing.push(format!("{}#{}", case.id, i + 1));
                }
            }
        }
    }
    eprintln!(
        "{suite} anchors={}/{total} missing={missing:?} {coverage:?}",
        coverage.anchors
    );
    assert_eq!(coverage.cases, 30);
    assert_eq!(coverage.anchors + missing.len(), total);
    if audit {
        assert!(requests.anchors <= coverage.anchors);
        requests.report(coverage.cases, total);
    }
    requests.losses
}

fn prepare(work: &Fixture) -> (PathBuf, PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/technical-qa");
    let pairs = work.0.join("pairs");
    let prepared = Command::new("python3")
        .arg("-B")
        .arg(root.join("prepare.py"))
        .arg("--prepare")
        .arg(&pairs)
        .output()
        .unwrap();
    assert!(
        prepared.status.success(),
        "fixture preparation failed: {}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    (root, pairs)
}

#[tokio::test]
#[ignore = "offline replay of one frozen synthetic suite with Git and Python 3"]
async fn offline_technical_requests() {
    let suite = std::env::var("WB_TECHNICAL_SUITE").unwrap_or_else(|_| "crosscheck".into());
    let work = Fixture::new();
    let (root, pairs) = prepare(&work);
    // Materialize the sandbox once per batch. Only prepared suite names are legal.
    for name in suite.split(',') {
        assert!(name.starts_with(|c: char| c.is_ascii_lowercase())
            && name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()
                || matches!(c, b'_' | b'-')));
        assert!(pairs.join(name).is_dir(), "unknown synthetic suite");
        eprintln!("synthetic_suite {name}");
        replay(&root, &pairs, name, true).await;
    }
}

// Questions written by someone who does not know how the app works. Every file
// an answer must cite has to reach the model, however the question is worded.
#[tokio::test]
#[ignore = "offline requests for an independent question bank with Git and Python 3"]
async fn offline_question_bank() {
    #[derive(Deserialize)]
    struct Question {
        id: String,
        question: String,
        required_paths: Vec<String>,
    }
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let root = std::env::var_os("WB_QUESTION_BANK").map_or_else(|| fixtures.join("question-bank"), PathBuf::from);
    let work = Fixture::new();
    let pairs = work.0.join("pairs");
    let built = Command::new("python3")
        .args(["-B", "-c", "import json,sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); import prepare; \
            prepare.materialize(Path(sys.argv[3]), {c['id']: c['files'] for c in json.loads(Path(sys.argv[2]).read_text())})"])
        .args([fixtures.join("technical-qa"), root.join("cases.json"), pairs.clone()])
        .output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let mut lost = Vec::new();
    let cases: Vec<Question> = serde_json::from_slice(&fs::read(root.join("cases.json")).unwrap()).unwrap();
    for case in cases {
        let fixture = Fixture::new();
        let index = index_pair(&fixture, &pairs.join(&case.id));
        let query = Case { id: case.id.clone(), question: case.question.clone(), kind: String::new(),
            sources: case.required_paths.iter().map(|p| Anchor { path: p.split_once('/').unwrap().1.into(), contains: String::new() }).collect() };
        let sources = retrieve(&index, &query).await;
        let sent: Vec<_> = sources.iter().map(|s| {
            let root = if s.kind == SourceKind::Git { "repo" } else { "notes" };
            format!("{root}/{}", s.local.as_ref().unwrap().path.display())
        }).collect();
        let missing: Vec<_> = case.required_paths.iter().filter(|p| !sent.contains(p)).collect();
        let mut row = question_request(&case.question, &sources);
        row["id"] = case.id.clone().into();
        row["sent"] = sent.clone().into();
        row["missing"] = serde_json::json!(missing);
        if !missing.is_empty() { lost.push(case.id); }
        eprintln!("question_bank {row}");
    }
    assert!(lost.is_empty(), "questions without a necessary source: {lost:?}");
}

/// Compare code with a request that carries it inside one or two levels of JSON.
fn strip(text: &str) -> String {
    let mut text = text.to_owned();
    for _ in 0..3 {
        text = text.replace("\\\\", "\\").replace("\\\"", "\"").replace("\\n", " ").replace("\\t", " ");
    }
    text.chars().filter(|c| !c.is_whitespace() && *c != '\\').collect()
}

// Questions about a real checkout. Prints identifiers and counts, never its text.
#[tokio::test]
#[ignore = "offline retrieval over a local repository, with WB_REPO and WB_REPO_CASES"]
async fn offline_repository() {
    let repo = PathBuf::from(std::env::var_os("WB_REPO").unwrap());
    let cases: Vec<Case> = serde_json::from_slice(&fs::read(std::env::var_os("WB_REPO_CASES").unwrap()).unwrap()).unwrap();
    let fixture = Fixture::new();
    let index = fixture.index();
    let start = std::time::Instant::now();
    add(&index, Kind::Git, repo, Scope::Meeting("fixture".into()), true);
    eprintln!("repository_indexed ms={}", start.elapsed().as_millis());
    // Words that a model proposed for each question, to measure the second search.
    let terms: Option<std::collections::HashMap<String, Vec<String>>> = std::env::var_os("WB_TERMS")
        .map(|path| serde_json::from_slice(&fs::read(path).unwrap()).unwrap());
    for case in cases {
        let start = std::time::Instant::now();
        let sources = match &terms {
            None => retrieve(&index, &case).await,
            Some(terms) => {
                let scope = SearchScope { meeting_id: "fixture", profile: "interview", project: None };
                let found = memory::pilot_meeting_hits(&index, scope, &case.question, true, 8).await;
                let asks = index.describes_code(scope, &case.question, true, &found);
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
                let words = terms.get(&case.id).map_or(&[][..], Vec::as_slice);
                let hits = if asks { index.described(scope, &case.question, words, true, found, deadline) } else { found };
                eprintln!("described {} {asks}", case.id);
                let mut sources: Vec<Source> = hits.into_iter().map(Source::from).collect();
                // As `wb_ask` does: the other candidates are added after the selection.
                let candidates = sources.split_off(sources.len().min(super::MAX_HITS));
                crate::whisperbuddy::providers::select_technical_sources(&case.question, &mut sources);
                sources.extend(candidates);
                sources
            }
        };
        let ms = start.elapsed().as_millis();
        let sent = question_request(&case.question, &sources)["body"].to_string();
        let sent = strip(&sent);
        let hits: String = case.sources.iter()
            .map(|anchor| if sent.contains(&strip(&anchor.contains)) { '1' } else { '-' }).collect();
        eprintln!("repository_case {} {} {hits} {ms} {}", case.id, case.kind, sources.len());
        if std::env::var("WB_SHOW").is_ok_and(|id| id.split(',').any(|i| i == case.id)) {
            let mut kept = sources.clone();
            crate::whisperbuddy::providers::select_technical_sources(&case.question, &mut kept);
            for h in &sources {
                let first = h.text.lines().next().unwrap_or_default();
                eprintln!("SHOW {} {} chars sent={} {first}", case.id, h.text.len(), kept.iter().any(|k| k.id == h.id));
            }
        }
    }
}

#[tokio::test]
#[ignore = "offline regression check of 210 frozen requests with Git and Python 3"]
async fn offline_technical_regressions() {
    let work = Fixture::new();
    let (root, pairs) = prepare(&work);
    let mut losses = Vec::new();
    // All seven suites had the intended schema and one citable passage per
    // anchor in 0.1.66. Never let unrelated gains conceal a lost entry.
    for suite in [
        "atlas", "boreal", "delta", "estela", "faro", "hiedra", "iris",
    ] {
        let failures = replay(&root, &pairs, suite, true).await;
        losses.extend(failures.into_iter().map(|f| format!("{suite}/{f}")));
    }
    assert!(losses.is_empty(), "request regressions: {losses:?}");
}

#[tokio::test]
#[ignore = "extended offline checks for 240 synthetic questions"]
async fn offline_technical_extended() {
    let work = Fixture::new();
    let (root, pairs) = prepare(&work);
    // Each baseline letter is a particular source excerpt. An improvement
    // elsewhere cannot offset losing one that already reached the model.
    let mut regressions = Vec::new();
    for (suite, gaps) in [
        (
            "transfer",
            &[("A04", "1--"), ("B05", "1-"), ("C10", "111-")][..],
        ),
        ("jade", &[("T10", "-11")][..]),
        ("lumen", &[("U09", "111---")][..]),
        ("marea", &[][..]),
        ("norte", &[][..]),
        ("olmo", &[][..]),
        ("prisma", &[][..]),
        ("pino", &[][..]),
    ] {
        for failure in replay(&root, &pairs, suite, true).await {
            let known = failure.split_once(" anchors=").is_some_and(|(id, hits)| {
                gaps.iter().any(|&(case, previous)| {
                    id == case
                        && hits.len() == previous.len()
                        && previous
                            .bytes()
                            .zip(hits.bytes())
                            .all(|(was, now)| was == b'-' || now == b'1')
                })
            });
            if !known {
                regressions.push(format!("{suite}/{failure}"));
            }
        }
    }
    assert!(regressions.is_empty(), "additional losses: {regressions:?}");
}

#[tokio::test]
#[ignore = "requires Git, Python 3 and local FTS indexes for synthetic pairs"]
async fn offline_technical_coverage() {
    let work = Fixture::new();
    let (root, pairs) = prepare(&work);

    // The frozen control CSV contains only unquoted, comma-free
    // columns. Use named columns so changes to their order do not affect us.
    let mut baseline = include_str!("../../../tests/fixtures/technical-recorded/diagnostico-gemini-0.1.52.csv").lines();
    let columns: Vec<_> = baseline.next().unwrap().split(',').collect();
    let col = |key: &str| columns.iter().position(|v| *v == key).unwrap();
    let mut domains = BTreeMap::<_, BTreeMap<_, usize>>::new();
    for row in baseline {
        let fields: Vec<_> = row.split(',').collect();
        assert_eq!(fields.len(), columns.len());
        let pair = (fields[col("suite")], fields[col("domain")]);
        assert!(domains
            .entry(pair)
            .or_default()
            .insert(fields[col("case")], fields[col("hits_8")].parse().unwrap())
            .is_none());
    }
    let mut field = Coverage::default();
    let mut controls = Coverage::default();
    let mut losses = Vec::new();
    for ((suite, domain), mut expected) in domains {
        let fixture = Fixture::new();
        let index = index_pair(&fixture, &pairs.join(suite).join(domain));
        let bank: Bank = serde_json::from_slice(
            &fs::read(root.join(suite).join(format!("{domain}.json"))).unwrap(),
        )
        .unwrap();
        let coverage = if suite == "field" {
            &mut field
        } else {
            &mut controls
        };
        for case in bank.cases {
            let Some(before) = expected.remove(case.id.as_str()) else {
                continue;
            };
            let sources = retrieve(&index, &case).await;
            let found = coverage.record(&case, &sources);
            if found < before {
                losses.push(format!("{suite}/{domain}/{} {before} -> {found}", case.id));
            }
        }
        assert!(expected.is_empty());
    }
    eprintln!("field {field:?}\ncontrols {controls:?}");
    summit_replay(&root, &pairs).await;
    replay(&root, &pairs, "crosscheck", false).await;
    assert_eq!((field.cases, controls.cases), (29, 210));
    assert!(losses.is_empty(), "regressions: {losses:?}");
    assert!(field.complete == 29 && controls.complete >= 192);
}
