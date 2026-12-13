use super::super::{ContextHit, Index, Kind, NewSource, Scope};
use super::{git, meeting, Fixture};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Deserialize)]
struct Manifest {
    repetitions: usize,
    /// Also exercise the parallel worker path used by a meeting, without
    /// loading any provider or committing these private inputs to the repo.
    #[serde(default)]
    meeting_workers: bool,
    repos: Vec<Repository>,
}

#[derive(Deserialize)]
struct Repository {
    label: String,
    root: PathBuf,
    /// Opt in locally when reviewing alternative evidence. Never dump file contents.
    #[serde(default)]
    include_ranges: bool,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    label: String,
    query: String,
    expected: Vec<Evidence>,
    #[serde(default)]
    expect_same: bool,
}

#[derive(Deserialize)]
struct Evidence {
    path: PathBuf,
    line: usize,
}

fn positions(hits: &[ContextHit], expected: &[Evidence]) -> Vec<Option<usize>> {
    expected
        .iter()
        .map(|target| {
            hits.iter()
                .position(|hit| {
                    hit.relative_path == target.path
                        && (hit.start_line..=hit.end_line).contains(&target.line)
                })
                .map(|position| position + 1)
        })
        .collect()
}

fn ranges(hits: &[ContextHit]) -> Vec<Value> {
    hits.iter()
        .map(|hit| json!({"path":hit.relative_path,"start":hit.start_line,"end":hit.end_line}))
        .collect()
}

fn stats(mut times: Vec<f64>) -> Value {
    times.sort_by(f64::total_cmp);
    let quantile = |rank: f64| times[(times.len() as f64 * rank).ceil() as usize - 1];
    let median = (times[(times.len() - 1) / 2] + times[times.len() / 2]) / 2.0;
    json!({"median": median, "p95": quantile(0.95), "max": times[times.len() - 1]})
}

fn repository_report(repo: Repository, repetitions: usize, meeting_workers: bool) -> Value {
    let runtime = meeting_workers.then(|| {
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap()
    });
    let search = |index: &Index, query: &str, cloud: bool| {
        let scope = meeting("benchmark");
        if let Some(rt) = &runtime {
            rt.block_on(super::memory::pilot_meeting_hits(index, scope, query, cloud, 5))
        } else {
            index.search(scope, query, cloud, 5).unwrap()
        }
    };
    let timed_search = |index: &Index, query: &str| {
        let start = Instant::now();
        let result = search(index, query, false);
        (start.elapsed().as_secs_f64() * 1000.0, result)
    };
    let root = repo.root.canonicalize().unwrap();
    let head = git(&root, &["rev-parse", "HEAD"]);
    let graph: Value =
        serde_json::from_slice(&fs::read(root.join("graphify-out/graph.json")).unwrap()).unwrap();
    let fresh = graph["built_at_commit"].as_str() == Some(head.as_str());
    let fixture = Fixture::new();
    let enabled = fixture.index();
    let source = enabled
        .add(NewSource {
            kind: Kind::Git,
            path: root,
            scope: Scope::Meeting("benchmark".into()),
            allow_cloud: false,
        })
        .unwrap();
    let start = Instant::now();
    enabled.refresh(&source.id).unwrap();
    let index_ms = start.elapsed().as_secs_f64() * 1000.0;
    let cached_graph = enabled.graphs.lock().unwrap().contains_key(&source.id);
    // Both runs read the same persistent index. This handle has an empty graph cache.
    let baseline = fixture.index();
    let mut reports = Vec::new();
    for case in repo.cases {
        assert!(case.expected.iter().all(|target| {
            target.line > 0 && !target.path.is_absolute() && target.path != Path::new("")
        }));
        let (_, base) = timed_search(&baseline, &case.query);
        let (_, augmented) = timed_search(&enabled, &case.query);
        let same = base
            .iter()
            .map(|hit| &hit.id)
            .eq(augmented.iter().map(|hit| &hit.id));
        let expect_same = !fresh || case.expect_same;
        if expect_same {
            assert!(
                same,
                "A graph without expected applicable relations changed the citations"
            );
        }
        let citations_current = augmented.iter().all(|hit| {
            enabled
                .resolve(meeting("benchmark"), &hit.id)
                .is_ok_and(|resolved| !resolved.changed && resolved.hit.revision == hit.revision)
        });
        let cloud_skipped = search(&enabled, &case.query, true).is_empty();
        assert!(citations_current && cloud_skipped);
        let mut baseline_ms = Vec::with_capacity(repetitions);
        let mut graph_ms = Vec::with_capacity(repetitions);
        for run in 0..repetitions {
            let order = if run % 2 == 0 {
                [(&baseline, &mut baseline_ms), (&enabled, &mut graph_ms)]
            } else {
                [(&enabled, &mut graph_ms), (&baseline, &mut baseline_ms)]
            };
            for (index, measurements) in order {
                measurements.push(timed_search(index, &case.query).0);
            }
        }
        let mut report = json!({
            "case": case.label,
            "baseline_rank_by_expected_citation": positions(&base, &case.expected),
            "graphify_rank_by_expected_citation": positions(&augmented, &case.expected),
            "same_ranked_citations": same,
            "same_ranked_citations_expected": expect_same,
            "all_citations_current": citations_current,
            "no_cloud_results_without_permission": cloud_skipped,
            "baseline_ms": stats(baseline_ms),
            "graphify_ms": stats(graph_ms),
        });
        if repo.include_ranges {
            report["baseline_ranges"] = json!(ranges(&base));
            report["graphify_ranges"] = json!(ranges(&augmented));
        }
        reports.push(report);
    }
    json!({
        "repository": repo.label,
        "graph_nodes": graph["nodes"].as_array().map(Vec::len),
        "graph_edges": graph.get("links").or_else(|| graph.get("edges")).and_then(Value::as_array).map(Vec::len),
        "graph_built_at_current_head": fresh,
        "graph_cached": cached_graph,
        "index_ms": index_ms,
        "cases": reports,
    })
}

#[test]
#[ignore = "requires a private local manifest in WB_GRAPHIFY_BENCHMARK"]
fn graphify_real_repositories() {
    let input = std::env::var_os("WB_GRAPHIFY_BENCHMARK").unwrap();
    let output = std::env::var_os("WB_GRAPHIFY_BENCHMARK_RESULT").unwrap();
    let manifest: Manifest = serde_json::from_slice(&fs::read(input).unwrap()).unwrap();
    assert!((1..=100).contains(&manifest.repetitions));
    let report = json!({
        "repetitions_per_search_path": manifest.repetitions,
        "meeting_workers": manifest.meeting_workers,
        "repositories": manifest.repos.into_iter().map(|repo| repository_report(repo, manifest.repetitions, manifest.meeting_workers)).collect::<Vec<_>>(),
    });
    fs::write(output, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
}
