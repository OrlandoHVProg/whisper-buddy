use super::{files, Kind};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const GRAPH_FILE: &str = "graphify-out/graph.json";
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_NODES: usize = 50_000;
const MAX_LINKS: usize = 120_000;
const MAX_SEEDS: usize = 5;
const MAX_PER_NODE: usize = 12;
const MAX_LOCATIONS: usize = 12;

pub(super) struct Graph {
    stamp: FileStamp,
    commit: String,
    nodes: Vec<Node>,
    by_path: HashMap<PathBuf, Vec<usize>>,
    incoming: Vec<Vec<Neighbor>>,
    outgoing: Vec<Vec<Neighbor>>,
}

pub(super) struct Seed<'a> {
    pub path: &'a Path,
    pub start_line: usize,
    pub end_line: usize,
    pub heading: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub(super) struct Location {
    pub path: PathBuf,
    pub line: usize,
    pub expected_symbol: Option<String>,
    pub is_callsite: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Incoming,
    Outgoing,
    Both,
}

struct Node {
    path: PathBuf,
    test_path: bool,
    line: usize,
    label: String,
}

pub(super) fn is_test_path(path: &Path) -> bool {
    path.iter().any(|component| {
        let name = component.to_string_lossy().to_ascii_lowercase();
        let stem = name.split('.').next().unwrap_or_default();
        matches!(
            stem,
            "test" | "tests" | "__tests__" | "fixture" | "fixtures" | "spec" | "specs"
                | "mock" | "mocks" | "__mocks__"
        ) || stem.starts_with("test_")
            || stem.starts_with("test-")
            || stem.ends_with("_test")
            || stem.ends_with("_tests")
            || name.contains(".test.")
            || name.contains(".spec.")
    })
}

struct Neighbor {
    node: usize,
    line: usize,
    priority: u8,
    expected_node: usize,
    anchor: Anchor,
}

enum Anchor {
    Callsite,
    Reference,
    Declaration,
}

struct Edge {
    source: usize,
    target: usize,
    callsite: usize,
    priority: u8,
    is_call: bool,
}

#[derive(PartialEq, Eq)]
struct FileStamp {
    bytes: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(not(unix))]
    created: Option<SystemTime>,
}

impl FileStamp {
    fn from_metadata(metadata: &Metadata) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        if !metadata.is_file() || metadata.len() > MAX_BYTES {
            return None;
        }
        Some(Self {
            bytes: metadata.len(),
            modified: metadata.modified().ok()?,
            #[cfg(unix)]
            identity: (
                metadata.dev(),
                metadata.ino(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            ),
            #[cfg(not(unix))]
            created: metadata.created().ok(),
        })
    }
}

#[derive(Deserialize)]
struct Manifest {
    built_at_commit: Option<String>,
    graph: Option<GraphMetadata>,
    nodes: Vec<RawNode>,
    #[serde(default)]
    links: Vec<RawLink>,
    #[serde(default)]
    edges: Vec<RawLink>,
}

#[derive(Deserialize)]
struct GraphMetadata {
    built_at_commit: Option<String>,
}

#[derive(Deserialize)]
struct RawNode {
    id: String,
    label: Option<String>,
    file_type: Option<String>,
    source_file: Option<String>,
    source_location: Option<RawLine>,
}

#[derive(Deserialize)]
struct RawLink {
    source: String,
    target: String,
    relation: Option<String>,
    confidence: Option<String>,
    source_file: Option<String>,
    source_location: Option<RawLine>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawLine {
    Text(String),
    Number(usize),
}

impl RawLine {
    fn one_based(&self) -> Option<usize> {
        let line = match self {
            Self::Text(value) => {
                if let Some((start, end)) = value.split_once('-') {
                    let start = parse_line_number(start)?;
                    (start <= parse_line_number(end)?).then_some(start)?
                } else {
                    parse_line_number(value)?
                }
            }
            Self::Number(value) => *value,
        };
        (line > 0).then_some(line)
    }
}

impl Graph {
    pub(super) fn load(root: &Path) -> Option<Self> {
        if !canonical_repo(root) {
            return None;
        }
        let file = files::safe_open(&root.join(GRAPH_FILE)).ok()?;
        let stamp = FileStamp::from_metadata(&file.metadata().ok()?)?;
        let mut bytes = Vec::with_capacity(stamp.bytes as usize);
        (&file).take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 != stamp.bytes
            || FileStamp::from_metadata(&file.metadata().ok()?)? != stamp
        {
            return None;
        }
        let manifest: Manifest = serde_json::from_slice(&bytes).ok()?;
        let graph = Self::from_manifest(manifest, stamp)?;
        graph.unchanged(root).then_some(graph)
    }

    pub(super) fn unchanged(&self, root: &Path) -> bool {
        if !canonical_repo(root) {
            return false;
        }
        let path = root.join(GRAPH_FILE);
        path.parent()
            .and_then(|parent| fs::symlink_metadata(parent).ok())
            .is_some_and(|metadata| metadata.is_dir())
            && fs::symlink_metadata(path)
                .ok()
                .and_then(|metadata| FileStamp::from_metadata(&metadata))
                .is_some_and(|current| current == self.stamp)
    }

    pub(super) fn commit(&self) -> &str {
        &self.commit
    }

    fn from_manifest(manifest: Manifest, stamp: FileStamp) -> Option<Self> {
        let Manifest {
            built_at_commit,
            graph,
            nodes: raw_nodes,
            links,
            edges,
        } = manifest;
        let nested_commit = graph.and_then(|metadata| metadata.built_at_commit);
        if let (Some(top), Some(nested)) = (&built_at_commit, &nested_commit) {
            if !top.eq_ignore_ascii_case(nested) {
                return None;
            }
        }
        let commit = built_at_commit.or(nested_commit)?;
        if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        if !links.is_empty() && !edges.is_empty() {
            return None;
        }
        let links = if links.is_empty() { edges } else { links };
        if raw_nodes.len() > MAX_NODES || links.len() > MAX_LINKS {
            return None;
        }

        let mut ids = HashMap::with_capacity(raw_nodes.len());
        let mut nodes = Vec::new();
        let mut by_path: HashMap<PathBuf, Vec<usize>> = HashMap::new();
        for raw in raw_nodes {
            let RawNode {
                id,
                label,
                file_type,
                source_file,
                source_location,
            } = raw;
            let record = (file_type.as_deref() == Some("code"))
                .then(|| {
                    let path = source_path(source_file.as_deref()?)?;
                    let node = Node {
                        test_path: is_test_path(&path),
                        path,
                        line: source_location?.one_based()?,
                        label: label.unwrap_or_default(),
                    };
                    let index = nodes.len();
                    by_path.entry(node.path.clone()).or_default().push(index);
                    nodes.push(node);
                    Some(index)
                })
                .flatten();
            if ids.insert(id, record).is_some() {
                return None;
            }
        }

        let mut incoming: Vec<Vec<Neighbor>> = (0..nodes.len()).map(|_| Vec::new()).collect();
        let mut outgoing: Vec<Vec<Neighbor>> = (0..nodes.len()).map(|_| Vec::new()).collect();
        for link in links {
            let Some(edge) = link.resolve(&ids, &nodes) else {
                continue;
            };
            incoming[edge.target].push(Neighbor {
                node: edge.source,
                line: edge.callsite,
                priority: edge.priority,
                expected_node: edge.target,
                anchor: if edge.is_call {
                    Anchor::Callsite
                } else {
                    Anchor::Reference
                },
            });
            outgoing[edge.source].push(Neighbor {
                node: edge.target,
                line: nodes[edge.target].line,
                priority: edge.priority,
                expected_node: edge.target,
                anchor: Anchor::Declaration,
            });
        }
        if incoming.iter().all(Vec::is_empty) {
            return None;
        }
        for neighbors in incoming.iter_mut().chain(&mut outgoing) {
            neighbors.sort_unstable_by_key(|edge| {
                (nodes[edge.node].test_path, edge.priority, edge.line, edge.node)
            });
        }
        Some(Self {
            stamp,
            commit: commit.to_ascii_lowercase(),
            nodes,
            by_path,
            incoming,
            outgoing,
        })
    }

    fn seed(&self, seed: &Seed<'_>) -> Option<usize> {
        let nodes = self.by_path.get(seed.path)?;
        let within = nodes
            .iter()
            .copied()
            .filter(|index| (seed.start_line..=seed.end_line).contains(&self.nodes[*index].line));
        let mut matches = within.clone().filter(|index| {
            let node = &self.nodes[*index];
            match seed.heading {
                Some(heading) => code_symbol(&node.label) == Some(bare_symbol(heading)),
                None => node.line == seed.start_line,
            }
        });
        let first = matches.next()?;
        if matches.next().is_none() {
            return Some(first);
        }
        if seed.heading.is_some() || seed.start_line != 1 {
            return None;
        }
        let mut files = within.filter(|index| self.nodes[*index].file_label().is_some());
        let file = files.next()?;
        files.next().is_none().then_some(file)
    }

    // Merge the two pre-sorted slices lazily so even a heavily referenced
    // symbol only visits the requested number of neighbors. Source preference
    // breaks ties and never promotes inferred links above extracted ones.
    fn ranked<'a>(&self, edges: &'a [Neighbor], prefer_tests: bool) -> impl Iterator<Item = &'a Neighbor> {
        let split = edges.partition_point(|edge| !self.nodes[edge.node].test_path);
        let (production, tests) = edges.split_at(split);
        let (first, second) = if prefer_tests { (tests, production) } else { (production, tests) };
        let mut preferred = first.iter().peekable();
        let mut other = second.iter().peekable();
        std::iter::from_fn(move || match (preferred.peek(), other.peek()) {
            (Some(a), Some(b)) if a.priority <= b.priority => preferred.next(),
            (_, Some(_)) => other.next(),
            _ => preferred.next(),
        })
    }

    pub(super) fn neighbors(
        &self,
        seeds: &[Seed<'_>],
        direction: Direction,
        prefer_tests: bool,
    ) -> Vec<Location> {
        let seeds: Vec<_> = seeds
            .iter()
            .take(MAX_SEEDS)
            .filter_map(|seed| self.seed(seed))
            .collect();
        let mut seen: HashSet<_> = seeds.iter().copied().collect();
        let mut locations = Vec::with_capacity(MAX_LOCATIONS);
        // Each result can be checked independently against a direct source
        // location. A multi-hop path would also need its intervening edges.
        for node in seeds {
            let incoming = match direction {
                Direction::Incoming | Direction::Both => self.incoming[node].as_slice(),
                Direction::Outgoing => &[],
            };
            let outgoing = match direction {
                Direction::Outgoing | Direction::Both => self.outgoing[node].as_slice(),
                Direction::Incoming => &[],
            };
            let mut incoming = self.ranked(incoming, prefer_tests);
            let mut outgoing = self.ranked(outgoing, prefer_tests);
            for position in 0..MAX_PER_NODE {
                let next = if position % 2 == 0 {
                    incoming.next().or_else(|| outgoing.next())
                } else {
                    outgoing.next().or_else(|| incoming.next())
                };
                let Some(neighbor) = next else { break };
                let Some(hit) = neighbor.location(&self.nodes) else {
                    continue;
                };
                if !seen.insert(neighbor.node) {
                    continue;
                }
                locations.push(hit);
                if locations.len() == MAX_LOCATIONS {
                    return locations;
                }
            }
        }
        locations
    }
}

impl Neighbor {
    fn location(&self, nodes: &[Node]) -> Option<Location> {
        let expected = &nodes[self.expected_node];
        let symbol = match self.anchor {
            Anchor::Callsite => code_symbol(&expected.label),
            Anchor::Reference => code_symbol(&expected.label).or_else(|| {
                expected
                    .file_label()
                    .and_then(|_| expected.path.file_stem()?.to_str())
            }),
            Anchor::Declaration => code_symbol(&expected.label).or_else(|| expected.file_label()),
        }?;
        Some(Location {
            path: nodes[self.node].path.clone(),
            line: self.line,
            expected_symbol: Some(symbol.to_owned()),
            is_callsite: matches!(self.anchor, Anchor::Callsite),
        })
    }
}

impl Node {
    fn file_label(&self) -> Option<&str> {
        let file = self.path.file_name()?.to_str()?;
        (self.line == 1 && self.label == file).then_some(file)
    }
}

impl RawLink {
    fn resolve(&self, ids: &HashMap<String, Option<usize>>, nodes: &[Node]) -> Option<Edge> {
        let relation = self.relation.as_deref()?;
        let priority = match (self.confidence.as_deref()?, relation) {
            ("EXTRACTED", "calls") => 0,
            ("EXTRACTED", "imports" | "imports_from" | "re_exports") => 1,
            ("EXTRACTED", "inherits" | "extends" | "implements" | "mixes_in") => 2,
            ("EXTRACTED", "references" | "uses") => 3,
            ("INFERRED", "calls") => 4,
            _ => return None,
        };
        let source = ids.get(&self.source).copied().flatten()?;
        let target = ids.get(&self.target).copied().flatten()?;
        if source == target || source_path(self.source_file.as_deref()?)? != nodes[source].path {
            return None;
        }
        let callsite = self.source_location.as_ref()?.one_based()?;
        Some(Edge {
            source,
            target,
            callsite,
            priority,
            is_call: relation == "calls",
        })
    }
}

fn canonical_repo(root: &Path) -> bool {
    root.is_absolute() && root.canonicalize().is_ok_and(|path| path == root)
}

fn parse_line_number(value: &str) -> Option<usize> {
    let number = value.strip_prefix('L').unwrap_or(value);
    if !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number.parse().ok().filter(|line| *line > 0)
}

fn source_path(value: &str) -> Option<PathBuf> {
    if value.contains(['\\', ':'])
        || value.chars().any(char::is_control)
        || value.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    let path = PathBuf::from(value);
    files::allowed_file(Kind::Git, &path).then_some(path)
}

fn bare_symbol(label: &str) -> &str {
    let label = label.trim().trim_start_matches('.');
    label.strip_suffix("()").unwrap_or(label)
}

fn code_symbol(label: &str) -> Option<&str> {
    let unqualified = bare_symbol(label).rsplit("::").next()?;
    let unqualified = if label.ends_with("()") {
        unqualified.rsplit('.').next()?
    } else {
        unqualified
    };
    let mut chars = unqualified.chars();
    let first = chars.next()?;
    ((first.is_alphabetic() || matches!(first, '_' | '$'))
        && chars.all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '$')))
    .then_some(unqualified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const COMMIT: &str = "4f1fbc7822bdc842dc60b77a879bc2e57e766683";

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("whisperbuddy-graph-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(path.join("graphify-out")).unwrap();
            Self(path.canonicalize().unwrap())
        }

        fn write(&self, manifest: &Value) {
            fs::write(
                self.0.join(GRAPH_FILE),
                serde_json::to_vec(manifest).unwrap(),
            )
            .unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn node(id: &str, label: &str, path: &str, line: impl Into<Value>) -> Value {
        json!({"id": id, "label": label, "file_type": "code", "source_file": path, "source_location": line.into()})
    }

    fn calls(source: &str, target: &str, path: &str, line: &str, confidence: &str) -> Value {
        json!({"source": source, "target": target, "relation": "calls", "confidence": confidence, "source_file": path, "source_location": line})
    }

    fn manifest() -> Value {
        json!({
            "built_at_commit": COMMIT,
            "directed": false,
            "graph": {},
            "nodes": [
                node("adapter", "Adapter.process()", "src/adapter.py", "L3"),
                node("invoice", "parseInvoice()", "src/invoice.py", "L12"),
                node("http", "handle()", "src/http.py", 1),
                node("invalid", "unsafe()", "../../sensitive.py", 1)
            ],
            "links": [
                calls("adapter", "invoice", "src/adapter.py", "L7", "INFERRED"),
                calls("http", "adapter", "src/http.py", "L5-L6", "EXTRACTED"),
                calls("http", "invoice", "src/invoice.py", "L21", "EXTRACTED"),
                calls("http", "invoice", "src/http.py", "L2", "AMBIGUOUS"),
                calls("invalid", "invoice", "../../sensitive.py", "L30", "EXTRACTED")
            ]
        })
    }

    fn seed<'a>(
        path: &'a str,
        range: std::ops::RangeInclusive<usize>,
        heading: &'a str,
    ) -> Seed<'a> {
        Seed {
            path: Path::new(path),
            start_line: *range.start(),
            end_line: *range.end(),
            heading: Some(heading),
        }
    }

    #[test]
    fn parses_real_export_shape_and_follows_checked_source_locations() {
        let fixture = Fixture::new();
        fixture.write(&manifest());
        let graph = Graph::load(&fixture.0).unwrap();
        assert_eq!(graph.commit(), COMMIT);
        assert!(graph.unchanged(&fixture.0));
        let callers = graph.neighbors(
            &[seed("src/invoice.py", 12..=20, "parseInvoice")],
            Direction::Incoming,
            false,
        );
        assert_eq!(callers.len(), 1);
        assert_eq!(callers[0].path, Path::new("src/adapter.py"));
        assert_eq!(callers[0].line, 7);
        assert_eq!(callers[0].expected_symbol.as_deref(), Some("parseInvoice"));
        assert!(callers[0].is_callsite);
        let callees = graph.neighbors(
            &[seed("src/adapter.py", 3..=8, "process")],
            Direction::Outgoing,
            false,
        );
        assert_eq!(callees.len(), 1);
        assert_eq!(callees[0].path, Path::new("src/invoice.py"));
        assert_eq!(callees[0].line, 12);
        assert!(!callees[0].is_callsite);
        assert_eq!(
            graph
                .neighbors(&[seed("src/adapter.py", 3..=8, "process")], Direction::Both, false)
                .len(),
            2
        );
    }

    #[test]
    fn caller_preference_breaks_ties_before_the_neighbor_limit() {
        let fixture = Fixture::new();
        let mut nodes = vec![node("save", "save()", "src/save.rs", 1)];
        let mut links = Vec::new();
        for index in 0..MAX_PER_NODE + 1 {
            for (group, prefix) in [("tests", "tests"), ("production", "src")] {
                let id = format!("{group}{index}");
                let path = format!("{prefix}/case{index}.rs");
                let line = if group == "tests" { "L2" } else { "L200" };
                nodes.push(node(&id, "process()", &path, 1));
                links.push(calls(&id, "save", &path, line, "INFERRED"));
            }
        }
        nodes.push(node("example", "sample()", "fixtures/demo.rs", 1));
        links.push(calls("example", "save", "fixtures/demo.rs", "L7", "EXTRACTED"));
        fixture.write(&json!({"built_at_commit": COMMIT, "nodes": nodes, "links": links}));
        let graph = Graph::load(&fixture.0).unwrap();
        for prefer_tests in [false, true] {
            let hits = graph.neighbors(
                &[seed("src/save.rs", 1..=4, "save")],
                Direction::Incoming,
                prefer_tests,
            );
            assert_eq!(hits.len(), MAX_PER_NODE.min(MAX_LOCATIONS));
            assert_eq!(hits[0].path, Path::new("fixtures/demo.rs"));
            let directory = if prefer_tests { "tests" } else { "src" };
            assert!(hits[1..].iter().all(|hit| hit.path.starts_with(directory)));
            assert!(hits.iter().all(|hit| hit.is_callsite));
        }
    }

    #[test]
    fn recognises_test_paths_by_component_or_filename_convention() {
        for path in [
            "src/memory/tests/review.rs",
            "src/memory/tests.rs",
            "src/library.test.tsx",
            "src/policy.spec.ts",
            "scripts/test-summary.py",
            "src/payments_test.go",
            "app/__tests__/summary.ts",
            "Fixtures/example.ts",
        ] {
            assert!(is_test_path(Path::new(path)), "{path}");
        }
        for path in ["src/contest.rs", "src/testingPolicy.ts", "src/fixtureStore.ts"] {
            assert!(!is_test_path(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn requires_commit_and_detects_an_on_disk_graph_replacement() {
        let fixture = Fixture::new();
        let mut manifest = manifest();
        manifest.as_object_mut().unwrap().remove("built_at_commit");
        fixture.write(&manifest);
        assert!(Graph::load(&fixture.0).is_none());

        manifest["graph"] = json!({"built_at_commit": COMMIT});
        manifest["edges"] = manifest.as_object_mut().unwrap().remove("links").unwrap();
        fixture.write(&manifest);
        let graph = Graph::load(&fixture.0).unwrap();
        assert!(graph.unchanged(&fixture.0));

        let graph_path = fixture.0.join(GRAPH_FILE);
        fs::rename(&graph_path, graph_path.with_extension("old")).unwrap();
        fixture.write(&manifest);
        assert!(!graph.unchanged(&fixture.0));

        manifest["built_at_commit"] = Value::String("b".repeat(40));
        fixture.write(&manifest);
        assert!(Graph::load(&fixture.0).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_graph_files_reached_via_symbolic_links() {
        let fixture = Fixture::new();
        fixture.write(&manifest());
        let graph = Graph::load(&fixture.0).unwrap();
        let path = fixture.0.join(GRAPH_FILE);
        let moved = path.with_extension("old");
        fs::rename(&path, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &path).unwrap();
        assert!(!graph.unchanged(&fixture.0));
        assert!(Graph::load(&fixture.0).is_none());
    }
}
