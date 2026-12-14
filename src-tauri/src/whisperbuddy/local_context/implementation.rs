//! Bridge a natural-language match at a call site to its implementation.
//! Hints only affect selection. They never become citations or provider input.
use super::{files, graphify, graphify_evidence, Candidate, Kind, SearchScope};
use super::{index_error, read_candidate, Result, CANDIDATE_COLUMNS, GRANT, INDEX_READ_TIMEOUT};
use rusqlite::{params, Connection};
use std::time::Instant;

const MAX_CALLS: usize = 12;
const MAX_DEFINITIONS: i64 = 32;

fn production(hit: &super::ContextHit) -> bool {
    hit.kind == Kind::Git && files::is_code(&hit.relative_path) && !graphify::is_test_path(&hit.relative_path)
}

fn js(hit: &super::ContextHit) -> bool {
    matches!(hit.relative_path.extension().and_then(|s| s.to_str()), Some("ts" | "tsx" | "js" | "jsx" | "mjs"))
}

fn sibling(entry: &super::ContextHit, hit: &super::ContextHit) -> bool {
    hit.source_id == entry.source_id && hit.path != entry.path
        && hit.relative_path.parent() == entry.relative_path.parent()
        && js(hit) && production(hit) && hit.text.starts_with("export function ")
}

fn named_import(line: &str) -> Option<(&str, &str)> {
    let source = line.trim_start().strip_prefix("import ")?.trim_start().strip_prefix('{')?;
    let (names, from) = source.split_once('}')?;
    let specifier = from.trim_start().strip_prefix("from")?.trim().trim_end_matches(';').trim();
    let module = specifier.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
        .or_else(|| specifier.strip_prefix('"')?.strip_suffix('"'))?;
    Some((names, module.strip_prefix("./")?))
}

// Only an explicit named import and a direct call in a compact JS/TS file
// justify fetching an extra simple name. Compare indexed paths only.
pub(super) fn imported_call<'a>(anchor: &super::ContextHit, passages: &'a [Candidate]) -> Option<&'a Candidate> {
    if !production(anchor) || !js(anchor) {
        return None;
    }
    let mut peers: Vec<_> = passages.iter().map(|p| &p.hit)
        .filter(|h| h.source_id == anchor.source_id && h.path == anchor.path)
        .take(5).collect();
    if peers.len() > 4 || peers.iter().map(|h| h.text.len()).sum::<usize>() > files::MAX_FRAGMENT_CHARS {
        return None;
    }
    peers.sort_by_key(|h| h.start_line);
    if peers.first()?.start_line != 1 {
        return None;
    }
    let text = peers.iter().map(|h| h.text.as_str()).collect::<Vec<_>>().join("\n");
    let path = &anchor.relative_path;
    let lines: Vec<_> = graphify_evidence::code_lines(path, &text).collect();
    let imports = lines.iter().filter(|(_, code)| code.trim_start().starts_with("import "))
        .filter_map(|(line, _)| named_import(line))
        .flat_map(|(names, module)| names.split(',').map(move |name| (name.trim(), module)));
    for (name, module) in imports.take(MAX_CALLS) {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !lines.iter().any(|(_, code)| graphify_evidence::direct_call(path, code, name)) {
            continue;
        }
        let mut found = passages.iter().filter(|p| {
            p.hit.heading.as_deref() == Some(name) && sibling(anchor, &p.hit)
                && p.hit.relative_path.file_stem().and_then(|s| s.to_str()) == Some(module)
        });
        if let Some(hit) = found.next() {
            if found.next().is_none() {
                return Some(hit);
            }
        }
    }
    None
}

// Re-sorting with notes can evict a definition that never repeats the
// question. Preserve one unambiguous direct call among already verified
// hits, replacing only another code file, never a note or the entry point.
pub(super) fn keep_called_sibling(hits: &mut [super::ContextHit], limit: usize) {
    let top = &hits[..limit];
    let Some(entry) = top.iter().find(|h| h.kind == Kind::Git) else { return };
    if !js(entry) || !production(entry) {
        return;
    }
    let Some(slot) = top.iter().rposition(|h| {
        h.kind == Kind::Git && h.source_id == entry.source_id && h.path != entry.path
    }) else { return };
    let Some(helper) = hits[limit..].iter().position(|h| {
        let Some(name) = h.heading.as_deref().filter(|_| sibling(entry, h)) else { return false };
        !hits.iter().any(|p| p.source_id == h.source_id && p.heading == h.heading && p.id != h.id)
            && top.iter().any(|caller| caller.path == entry.path && caller.source_id == entry.source_id
                && graphify_evidence::code_lines(&caller.relative_path, &caller.text)
                    .any(|(_, code)| graphify_evidence::direct_call(&caller.relative_path, &code, name)))
    }) else { return };
    hits.swap(slot, limit + helper);
}

struct Call<'a> {
    root: &'a str,
    name: &'a str,
    score: u32,
    local: Option<&'a std::path::Path>,
}

impl Call<'_> {
    fn matches(&self, candidate: &Candidate) -> bool {
        self.root == candidate.source.root_id
            && candidate.hit.heading.as_deref() == Some(self.name)
            && self.local.is_none_or(|path| path == candidate.hit.relative_path)
    }
}

fn anchors<'a>(terms: &files::SearchTerms, candidates: &'a [Candidate], second: bool) -> Vec<Call<'a>> {
    let mut calls = Vec::new();
    for (rank, candidate) in candidates.iter().take(32).enumerate() {
        let hit = &candidate.hit;
        if !production(hit) {
            continue;
        }
        let context = terms.concepts(&hit.text);
        if !second && context.count_ones() < 2 {
            continue;
        }
        let jsx = matches!(hit.relative_path.extension().and_then(|s| s.to_str()), Some("jsx" | "tsx"));
        for (line, code) in graphify_evidence::code_lines(&hit.relative_path, &hit.text) {
            for (offset, marker) in code.match_indices(['(', '<']).take(8) {
                let before = &line[..offset];
                let ident = |ch: char| !ch.is_ascii_alphanumeric() && ch != '_';
                let component = marker == "<";
                let name = if component && jsx {
                    line[offset + 1..].split(ident).next().unwrap_or("")
                } else if component {
                    continue;
                } else {
                    before.trim_end().rsplit(ident).next().unwrap_or("")
                };
                if !(5..=72).contains(&name.len())
                    || name.starts_with('_')
                    || hit.heading.as_deref() == Some(name)
                {
                    continue;
                }
                let matches = terms.concepts(name).count_ones();
                let compound =
                    name.contains('_') || name.as_bytes().iter().skip(1).any(u8::is_ascii_uppercase);
                // A wrapper may delegate to a generic name. Only follow a
                // simple or unrelated name in the same file, and only from
                // strong seeds. Skip method chains and common constructors.
                let local = !compound || matches == 0;
                if local
                    && (rank >= 5
                        || component
                        || !before.trim_end().strip_suffix(name).is_some_and(|s| {
                            !s.ends_with(['.', ':'])
                                && (second || matches > 0 || line.contains("return ") || line.contains("=>"))
                        }))
                {
                    continue;
                }
                if !graphify_evidence::calls_in_code(&hit.relative_path, &code, name) {
                    continue;
                }
                let score = matches * 8
                    + terms.concepts(line).count_ones().min(4) * 3
                    + u32::from(rank < 5) * 3
                    + u32::from(second) * 5;
                calls.push(Call {
                    root: &candidate.source.root_id,
                    name,
                    score,
                    local: local.then_some(hit.relative_path.as_path()),
                });
            }
        }
    }
    calls.sort_by_key(|call| std::cmp::Reverse(call.score));
    let mut seen = std::collections::HashSet::new();
    calls.retain(|call| seen.insert((call.root, call.name, call.local)));
    calls.truncate(MAX_CALLS);
    calls
}

pub(super) fn follow_calls(
    connection: &Connection,
    scope: SearchScope<'_>,
    cloud: bool,
    terms: &files::SearchTerms,
    candidates: &mut Vec<Candidate>,
    deadline: Option<Instant>,
    scoped: Option<&[Candidate]>,
) -> Result<()> {
    let mut best = None;
    let mut frontier = Vec::new();
    for depth in 0..2 {
        if deadline.is_some_and(|end| end.saturating_duration_since(Instant::now()) <= INDEX_READ_TIMEOUT) {
            break;
        }
        let seeds: &[Candidate] = if depth == 0 { candidates } else { &frontier };
        let calls = anchors(terms, seeds, depth == 1);
        if calls.is_empty() {
            break;
        }
        let mut next = Vec::new();
        let definitions = if let Some(passages) = scoped {
            passages
                .iter()
                .filter(|row| calls.iter().any(|call| call.matches(row)))
                .take(MAX_DEFINITIONS as usize)
                .cloned()
                .collect()
        } else {
            definitions(connection, scope, cloud, &calls)?
        };
        for row in definitions {
            let hit = &row.hit;
            let Some(call) = calls.iter().find(|call| call.matches(&row)) else {
                continue;
            };
            if !production(hit)
                || !hit.text.lines().next().is_some_and(|line| {
                    line.contains(call.name) && (line.contains('(') || line.contains("=>"))
                })
            {
                continue;
            }
            let body = terms.concepts(&hit.text);
            let name = terms.concepts(call.name);
            let decision = ["return ", "if ", "match ", "filter(", "=>", "unwrap_or", " ? "]
                .iter()
                .any(|op| hit.text.contains(op));
            let effect = terms.operation_score(hit);
            // Require independent evidence in the body. Prefer compact
            // implementations over handlers with many unrelated branches.
            if body.count_ones() >= 2
                && body & !name != 0
                && decision
                && (call.local.is_none() || depth == 1 || effect > 0)
                && (call.score >= 14 || effect > 0 || depth == 1 && body.count_ones() >= 3)
                && (effect > 0 || hit.text.len() <= if name.count_ones() == 1 { 400 } else { 720 })
                && !candidates.iter().take(5).any(|c| c.fragment_id == row.fragment_id)
            {
                let score = terms.relevance(hit) + call.score as i32;
                if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
                    best = Some((score, row.clone()));
                }
            }
            if depth == 0 && next.len() < 6 {
                next.push(row);
            }
        }
        frontier = next;
    }
    if let Some((_, candidate)) = best {
        candidates.retain(|c| c.fragment_id != candidate.fragment_id);
        candidates.insert(3.min(candidates.len()), candidate);
    }
    Ok(())
}

fn definitions(
    connection: &Connection,
    scope: SearchScope<'_>,
    cloud: bool,
    calls: &[Call<'_>],
) -> Result<Vec<Candidate>> {
    // Names are single ASCII identifiers. FTS may split an underscore, so
    // require the complete case-sensitive heading and repository below.
    let expression =
        calls.iter().map(|call| format!("heading : \"{}\"", call.name)).collect::<Vec<_>>().join(" OR ");
    let mut stmt = connection
        .prepare(&format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_fts
         JOIN local_fragments g ON local_fts.rowid=g.rowid
         JOIN local_files f ON f.id=g.file_id
         JOIN local_sources s ON s.id={GRANT}
         WHERE local_fts MATCH ?5 AND s.kind='git'
         ORDER BY bm25(local_fts),g.id LIMIT ?6"
        ))
        .map_err(index_error)?;
    let rows = stmt
        .query_map(
            params![scope.meeting_id, scope.profile, scope.project, cloud, expression, MAX_DEFINITIONS],
            read_candidate,
        )
        .map_err(index_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(index_error)
}
