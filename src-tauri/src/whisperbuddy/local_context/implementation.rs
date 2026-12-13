//! Bridge a natural-language match at a call site to its implementation.
//! Hints only affect selection. They never become citations or provider input.
use super::{files, graphify, graphify_evidence, Candidate, Kind, SearchScope};
use super::{index_error, read_candidate, Result, CANDIDATE_COLUMNS, GRANT, INDEX_READ_TIMEOUT};
use rusqlite::{params, Connection};
use std::time::Instant;

const MAX_CALLS: usize = 12;
const MAX_DEFINITIONS: i64 = 32;

fn production(hit: &super::ContextHit) -> bool {
    hit.kind == Kind::Git
        && files::is_code(&hit.relative_path)
        && !graphify::is_test_path(&hit.relative_path)
}

struct Call<'a> {
    root: &'a str,
    name: &'a str,
    score: u32,
}

fn anchors<'a>(terms: &files::SearchTerms, candidates: &'a [Candidate]) -> Vec<Call<'a>> {
    let mut calls = Vec::new();
    for (rank, candidate) in candidates.iter().take(32).enumerate() {
        let hit = &candidate.hit;
        if !production(hit) {
            continue;
        }
        let context = terms.concepts(&hit.text);
        if context.count_ones() < 2 {
            continue;
        }
        for line in hit.text.lines() {
            for (offset, _) in line.match_indices('(').take(6) {
                let before = &line[..offset];
                let name = before
                    .trim_end()
                    .rsplit(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                    .next()
                    .unwrap_or("");
                if !(5..=72).contains(&name.len())
                    || name.starts_with('_')
                    || !(name.contains('_')
                        || name.as_bytes().iter().skip(1).any(u8::is_ascii_uppercase))
                    || hit.heading.as_deref() == Some(name)
                {
                    continue;
                }
                let matches = terms.concepts(name).count_ones();
                if matches == 0
                    || !graphify_evidence::mentions_call(&hit.relative_path, &hit.text, name)
                {
                    continue;
                }
                let score = matches * 8
                    + terms.concepts(line).count_ones().min(4) * 3
                    + u32::from(rank < 5) * 3;
                calls.push(Call {
                    root: &candidate.source.root_id,
                    name,
                    score,
                });
            }
        }
    }
    calls.sort_by_key(|call| std::cmp::Reverse(call.score));
    let mut seen = std::collections::HashSet::new();
    calls.retain(|call| seen.insert((call.root, call.name)));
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
) -> Result<()> {
    let calls = anchors(terms, candidates);
    if calls.is_empty()
        || deadline
            .is_some_and(|end| end.saturating_duration_since(Instant::now()) <= INDEX_READ_TIMEOUT)
    {
        return Ok(());
    }
    // Names are single ASCII identifiers. FTS may split an underscore, so
    // require the complete case-sensitive heading and repository below.
    let expression = calls
        .iter()
        .map(|call| format!("heading : \"{}\"", call.name))
        .collect::<Vec<_>>()
        .join(" OR ");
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
            params![
                scope.meeting_id,
                scope.profile,
                scope.project,
                cloud,
                expression,
                MAX_DEFINITIONS
            ],
            read_candidate,
        )
        .map_err(index_error)?;
    let mut best = None;
    for row in rows {
        let candidate = row.map_err(index_error)?;
        let hit = &candidate.hit;
        if !production(hit)
            || candidates
                .iter()
                .take(5)
                .any(|c| c.fragment_id == candidate.fragment_id)
        {
            continue;
        }
        let Some(call) = calls.iter().find(|call| {
            call.root == candidate.source.root_id && hit.heading.as_deref() == Some(call.name)
        }) else {
            continue;
        };
        let body = terms.concepts(&hit.text);
        let matches = terms.concepts(call.name);
        if body.count_ones() < 2 || body & !matches == 0 {
            continue;
        }
        let decision = [
            "return ",
            "if ",
            "match ",
            "filter(",
            "=>",
            "unwrap_or",
            " ? ",
        ]
        .iter()
        .any(|op| hit.text.contains(op));
        // Do not let a broad handler (or a lengthy sibling method)
        // displace specific evidence that was already highly ranked.
        if !decision
            || call.score < 14
            || hit.text.len() > 720
            || !hit
                .text
                .lines()
                .next()
                .is_some_and(|line| line.contains(call.name))
            || (matches.count_ones() == 1 && hit.text.len() > 400)
        {
            continue;
        }
        let score = terms.relevance(hit) + call.score as i32;
        if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
            best = Some((score, candidate));
        }
    }
    if let Some((_, candidate)) = best {
        candidates.retain(|c| c.fragment_id != candidate.fragment_id);
        candidates.insert(3.min(candidates.len()), candidate);
    }
    Ok(())
}
