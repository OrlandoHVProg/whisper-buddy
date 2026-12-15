//! Second-pass evidence for manual questions. All rows come from the same
//! grant as an ordinary search. Keep text, citation ranges and revisions intact.
use super::{
    bilingual::Query, files, manual, memory::Source, scoped_passages, still_allowed, Candidate,
    ContextHit, Index, Kind, Result, SearchScope,
};
use crate::whisperbuddy::providers;
use std::{cmp::Reverse, collections::HashMap, time::Instant};

fn same_file(a: &ContextHit, b: &ContextHit) -> bool {
    a.source_id == b.source_id && a.path == b.path && a.revision == b.revision
}

fn covered(hits: &[ContextHit], h: &ContextHit) -> bool {
    hits.iter().any(|old| {
        same_file(old, h)
            && old.start_line <= h.start_line
            && h.end_line <= old.end_line
            && old.text.contains(&h.text)
    })
}

fn body(hit: &ContextHit) -> bool {
    hit.kind == Kind::Git
        && ["function ", " fn ", "def ", "=>", "return ", "func "]
            .iter()
            .any(|s| hit.text.contains(s))
}

fn mentions(text: &str, hit: &ContextHit) -> bool {
    hit.heading.as_deref().is_some_and(|name| {
        name.len() >= 3
            && text
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|w| w == name)
    })
}

#[derive(Default)]
struct Evidence {
    tokens: u64,
    literal: u64,
    labels: u64,
    operations: u32,
    bytes: usize,
}

fn rank(
    query: &Query,
    question: &str,
    passages: &[Candidate],
    hits: &[ContextHit],
    scope: &super::memory::EvidenceScope,
    deadline: Instant,
) -> Vec<((bool, u32), usize)> {
    let actions = manual::operations(question);

    // Let a type and the routine that consumes it contribute to the same
    // topic only when their entire candidate file fits in one passage.
    let mut files = HashMap::new();
    let mut fragments = Vec::new();
    for candidate in passages {
        if Instant::now() >= deadline {
            return vec![];
        }
        let h = &candidate.hit;
        let f: &mut Evidence = files
            .entry((&h.source_id, &h.path, h.kind == Kind::Git))
            .or_default();
        let label = format!(
            "{} {}",
            h.relative_path.display(),
            h.heading.as_deref().unwrap_or_default()
        );
        let title = query.signals(&label);
        let text = query.signals(&h.text);
        let tokens = title.all() | text.all();
        let ops = actions & manual::operations(&format!("{} {}", label, h.text));
        f.tokens |= tokens;
        f.literal |= text.direct | title.direct;
        f.labels |= title.all();
        f.operations |= ops;
        f.bytes += h.text.len();
        fragments.push((tokens, ops));
    }
    // Count each concept once per file. A common identifier in code
    // should not drown out an uncommon word in a separate note.
    let mut frequency = [[0u32; 64]; 2];
    let mut headings = 0;
    for h in hits.iter().filter(|h| h.kind == Kind::Git) {
        headings |= query
            .signals(h.heading.as_deref().unwrap_or_default())
            .direct;
    }
    let mut present = [0u64; 2];
    for h in hits {
        present[usize::from(h.kind == Kind::Git)] |= query.signals(&h.text).direct;
    }
    for ((_, _, code), f) in &files {
        let frequency = &mut frequency[usize::from(*code)];
        for (i, n) in frequency.iter_mut().enumerate() {
            if f.tokens & (1u64 << i) != 0 {
                *n += 1;
            }
        }
    }
    let lead = hits.iter().find(|h| h.kind == Kind::Git);
    let mut scored = Vec::new();
    for (i, candidate) in passages.iter().enumerate() {
        let h = &candidate.hit;
        if covered(hits, h) || (h.kind == Kind::Git && !files::is_code(&h.relative_path)) {
            continue;
        }
        let f = &files[&(&h.source_id, &h.path, h.kind == Kind::Git)];
        let compact = f.bytes <= files::MAX_FRAGMENT_CHARS;
        let siblings: Vec<_> = hits.iter().filter(|old| same_file(h, old)).collect();
        let consumer = siblings
            .iter()
            .any(|old| !body(old) && mentions(&h.text, old));
        let split = compact
            && siblings
                .iter()
                .any(|a| body(a) && a.end_line < h.start_line)
            && siblings.iter().any(|a| a.start_line > h.end_line);
        let (tokens, ops) = if compact {
            (f.tokens, f.operations)
        } else {
            fragments[i]
        };
        let count = tokens.count_ones();
        let index = usize::from(h.kind == Kind::Git);
        let opposite = present[1 - index];
        let shared = (tokens & opposite).count_ones();
        let rare = frequency[index]
            .iter()
            .enumerate()
            .filter(|(i, n)| tokens & (1u64 << i) != 0 && **n <= 2)
            .count() as u32;
        let labels = (tokens & f.labels).count_ones();
        let direct = (tokens & f.literal).count_ones();
        let named = h
            .relative_path
            .file_stem()
            .and_then(|v| v.to_str())
            .is_some_and(|name| {
                name.len() >= 4
                    && question
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|w| w.eq_ignore_ascii_case(name))
            });
        let distinct = (tokens & !present[index]).count_ones();
        let translated = (tokens & !f.literal).count_ones();
        let topic = tokens & headings != 0;
        // Literal support, rarity and corroboration across sources
        // outweigh extra occurrences. Structural links beat word overlap.
        let score = count * 3
            + rare * 3
            + labels * 2
            + direct * 3
            + ops.count_ones() * 4
            + fragments[i].0.count_ones()
            + shared * 5
            + distinct * 2;
        let strength = match h.kind {
            Kind::Git => {
                if super::graphify::is_test_path(&h.relative_path) {
                    continue;
                }
                let callback =
                    lead.is_some_and(|s| same_file(h, s) && body(s) && mentions(&s.text, h));
                if split || (callback && body(h)) {
                    score + 60
                } else if !body(h) {
                    continue;
                } else if compact && consumer {
                    score + 20
                } else if compact && direct > 0 && siblings.len() >= 2 {
                    score + 5
                } else if siblings.is_empty()
                    && !scope.named
                    && (named
                        || (direct >= 2 && (shared >= 2 || labels > 0))
                        || (translated > 0 && ops != 0)
                        || (rare >= 1 && count >= 2 && distinct != 0 && direct > 0))
                {
                    score + u32::from(named) * 20
                } else {
                    continue;
                }
            }
            Kind::Obsidian => {
                if !scope.notes {
                    continue;
                }
                if translated >= 2 && (rare > 0 || shared > 0) {
                    score + 40
                } else if translated >= 1 && topic {
                    score + 25
                } else if translated >= 1 && labels > 0 && rare > 0 {
                    score + 10
                } else if direct >= 2 && distinct >= 2 && rare > 0 {
                    score
                } else {
                    continue;
                }
            }
        };
        scored.push(((h.kind == Kind::Git, strength), i));
    }
    scored.sort_by_key(|&(score, i)| {
        (
            Reverse(score),
            &passages[i].hit.relative_path,
            passages[i].hit.start_line,
        )
    });
    scored
}

impl Index {
    pub(in crate::whisperbuddy) fn supplement(
        &self,
        scope: SearchScope<'_>,
        question: &str,
        cloud: bool,
        mut hits: Vec<ContextHit>,
        deadline: Instant,
    ) -> Result<Option<Vec<ContextHit>>> {
        if Instant::now() >= deadline {
            return Ok(None);
        }
        let mut keep: Vec<Source> = hits.iter().cloned().map(Into::into).collect();
        providers::select_technical_sources(question, &mut keep);
        let needs = super::memory::evidence_scope(question, &keep);
        let query = Query::new(question);
        let mut connection = self.open()?;
        connection
            .progress_handler(500, Some(move || Instant::now() >= deadline))
            .map_err(super::index_error)?;
        let mut passages = Vec::new();
        for kind in [Kind::Git, Kind::Obsidian] {
            if Instant::now() >= deadline {
                return Ok(None);
            }
            if kind == Kind::Obsidian && !needs.notes {
                continue;
            }
            let kinds = [kind.as_str().to_owned()];
            if let Some(local) = scoped_passages(&connection, scope, cloud, &kinds)? {
                passages.extend(local);
            } else {
                let expression = query.expression();
                if !expression.is_empty() {
                    passages.extend(self.candidates(
                        &connection,
                        scope,
                        (&expression, 48),
                        cloud,
                        &kinds,
                        || Instant::now() < deadline,
                    )?);
                }
            }
        }
        let ranked = rank(&query, question, &passages, &hits, &needs, deadline);
        if ranked.is_empty() {
            return Ok(None);
        }
        let mut git_checks = HashMap::new();
        let mut kinds = Vec::new();
        let mut bytes = hits.iter().map(|h| h.text.len()).sum::<usize>();
        let mut original = hits.len();
        // At most one addition per kind. First reuse a position that would
        // already be filtered out. Only strong implementation evidence can
        // displace an optional note with no literal match past the first five.
        let mut attempts = [0; 2];
        for ((code, score), i) in ranked {
            if Instant::now() >= deadline || kinds.len() >= 2 {
                break;
            }
            let tries = &mut attempts[usize::from(code)];
            if kinds.contains(&passages[i].hit.kind) || *tries >= 6 {
                continue;
            }
            *tries += 1;
            let mut candidate = passages[i].clone();
            let h = &candidate.hit;
            let replace = if hits.len() == 8 {
                let dropped = (0..original)
                    .rev()
                    .find(|&j| !keep.iter().any(|s| s.id == hits[j].id));
                let Some(slot) = dropped.or_else(|| {
                    if !code || score < 35 {
                        return None;
                    }
                    (5..original).rev().find(|&j| {
                        let old = &hits[j];
                        old.kind == Kind::Obsidian
                            && query.signals(&old.text).direct == 0
                            && !same_file(h, old)
                    })
                }) else {
                    continue;
                };
                Some(slot)
            } else {
                None
            };
            let Some(file) = files::verify(&candidate.source, &h.relative_path, &mut git_checks)
            else {
                continue;
            };
            if file.revision != h.revision {
                continue;
            }
            let Some(allow) = still_allowed(&connection, &candidate.source.id, scope, cloud)?
            else {
                continue;
            };
            candidate.hit.allow_cloud = allow;
            candidate.hit.commit = file.commit;
            candidate.hit.dirty = candidate.hit.kind == Kind::Git && candidate.hit.commit.is_none();
            let start = candidate.hit.start_line;
            if candidate.hit.kind == Kind::Git
                && !candidate.align_api(&file.text)
                && !candidate.align_routine(&file.text, true)
            {
                candidate.complete_body(&file.text, start);
            }
            let h = candidate.hit;
            let size = bytes + h.text.len() - replace.map_or(0, |j| hits[j].text.len());
            if size > 5 * files::MAX_FRAGMENT_CHARS || covered(&hits, &h) {
                continue;
            }
            if let Some(j) = replace {
                hits.remove(j);
                original -= 1;
            }
            bytes = size;
            kinds.push(h.kind);
            hits.push(h);
        }
        Ok((!kinds.is_empty() && Instant::now() < deadline).then_some(hits))
    }
}
