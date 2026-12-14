//! Offline replay of published synthetic data. Run with
//! cargo test --lib offline_technical_coverage -- --ignored --nocapture
//! Inputs, expected anchors and the frozen CSV stay outside the indexed roots.
//! If the Summit CSV is present, also report a separate replay of sent cases
//! under the current retriever. The recorded build labels each original cohort.
use super::{add, Fixture};
use crate::whisperbuddy::{
    local_context::{Index, Kind, Scope, SearchScope},
    memory::{self, Source, SourceKind},
};
use serde::Deserialize;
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
    let mut sources: Vec<_> = hits.into_iter().map(Source::from).collect();
    memory::select_technical_sources(&case.question, &mut sources);
    assert!(sources.len() <= 8);
    sources
}

async fn summit_replay(root: &Path, pairs: &Path) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/gemini-summit-0.1.54.csv");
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
            checked +=
                crate::whisperbuddy::providers::verify_passage_contract(&case.question, &sources);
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

async fn crosscheck_replay(root: &Path, pairs: &Path) {
    let mut coverage = Coverage::default();
    let mut total = 0;
    let mut missing = Vec::new();
    for domain in ["a", "b", "c"] {
        let fixture = Fixture::new();
        let index = index_pair(&fixture, &pairs.join("crosscheck").join(domain));
        let bank: Bank = serde_json::from_slice(
            &fs::read(root.join("crosscheck").join(format!("{domain}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(bank.cases.len(), 10);
        for case in bank.cases {
            let sources = retrieve(&index, &case).await;
            coverage.record(&case, &sources);
            total += case.sources.len();
            for (i, anchor) in case.sources.iter().enumerate() {
                if !sources.iter().any(|s| contains(s, anchor)) {
                    missing.push(format!("{}#{}", case.id, i + 1));
                }
            }
        }
    }
    eprintln!(
        "crosscheck anchors={}/{total} missing={missing:?} {coverage:?}",
        coverage.anchors
    );
    assert_eq!(coverage.cases, 30);
    assert_eq!(coverage.anchors + missing.len(), total);
}

#[tokio::test]
#[ignore = "requires Git, Python 3 and local FTS indexes for synthetic pairs"]
async fn offline_technical_coverage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/technical-qa");
    let work = Fixture::new();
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

    // The frozen control CSV contains only unquoted, comma-free
    // columns. Use named columns so changes to their order do not affect us.
    let mut baseline = include_str!("../../../../docs/diagnostico-gemini-0.1.52.csv").lines();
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
    crosscheck_replay(&root, &pairs).await;
    assert_eq!((field.cases, controls.cases), (29, 210));
    assert!(losses.is_empty(), "regressions: {losses:?}");
    assert!(field.complete == 29 && controls.complete >= 192);
}
