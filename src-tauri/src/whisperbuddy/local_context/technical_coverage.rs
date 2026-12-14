//! Offline replay of published synthetic data. Run with
//! cargo test --lib offline_technical_coverage -- --ignored --nocapture
//! Inputs, expected anchors and the frozen CSV stay outside the indexed roots.
use super::{add, Fixture};
use crate::whisperbuddy::{
    local_context::{Kind, Scope, SearchScope},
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

#[tokio::test]
#[ignore = "requires Git, Python 3 and local FTS indexes for 24 synthetic pairs"]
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
        let index = fixture.index();
        let pair = pairs.join(suite).join(domain);
        for (kind, path) in [(Kind::Git, "repo"), (Kind::Obsidian, "notes")] {
            add(
                &index,
                kind,
                pair.join(path),
                Scope::Meeting("fixture".into()),
                true,
            );
        }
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
            let scope = SearchScope {
                meeting_id: "fixture",
                profile: "interview",
                project: None,
            };
            let hits = memory::pilot_meeting_hits(&index, scope, &case.question, true, 8).await;
            let mut sources: Vec<_> = hits.into_iter().map(Source::from).collect();
            memory::select_technical_sources(&case.question, &mut sources);
            assert!(sources.len() <= 8);
            let found = coverage.record(&case, &sources);
            if found < before {
                losses.push(format!("{suite}/{domain}/{} {before} -> {found}", case.id));
            }
        }
        assert!(expected.is_empty());
    }
    eprintln!("field {field:?}\ncontrols {controls:?}");
    assert_eq!((field.cases, controls.cases), (29, 210));
    assert!(losses.is_empty(), "regressions: {losses:?}");
    assert!(field.complete == 29 && controls.complete >= 192);
}
