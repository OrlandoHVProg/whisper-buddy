//! Use spare room in a manual meeting request to follow a short definition,
//! its callers or a reference in a note. Never open a path supplied by text.
use super::{
    files::{self, SearchTerms},
    graph_direction, merge_verified_hits, Candidate, ContextHit, Kind,
};
use std::{collections::HashSet, time::Instant};

pub(in crate::whisperbuddy) fn manual_enabled(query: &str) -> bool {
    graph_direction(query).is_none()
        && SearchTerms::new(query).is_some_and(|terms| allow_expansion(query, &terms))
}

pub(super) fn allow_expansion(query: &str, terms: &SearchTerms) -> bool {
    // A named entry point makes the lexical search precise, but a full
    // question may still need a helper whose name the user never said.
    let named_question = query.split_whitespace().count() >= 4
        && !query.contains('/')
        && identifiers(query).next().is_some();
    ((terms.descriptive || named_question) && !terms.prefers_tests()) || asks_policy(query)
}

const CUES: &[&str] = &[
    "note",
    "notes",
    "nota",
    "notas",
    "policy",
    "policies",
    "politica",
    "pauta",
    "pautas",
    "directriz",
    "directrices",
    "lineamiento",
    "lineamientos",
    "regla",
    "reglamento",
    "rules",
    "rule",
    "decision",
    "acuerdo",
    "agreement",
    "borrador",
    "draft",
    "vigente",
    "approved",
    "aprobado",
    "aprobada",
    "criterio",
    "criteria",
    "propuesta",
    "proposal",
];
fn asks_policy(query: &str) -> bool {
    query.split_whitespace().count() >= 4
        && super::memory::fold(query)
            .split(|c: char| !c.is_alphabetic())
            .any(|w| CUES.contains(&w))
}

// Keep the subject separate from the status. A draft and an approved rule
// can both matter, but a status alone cannot link a note to a query.
type PolicyTerms = (HashSet<String>, u32);
fn policy_terms(text: &str) -> PolicyTerms {
    let mut expanded = String::new();
    let mut lower = false;
    for c in text.chars() {
        if lower && c.is_uppercase() {
            expanded.push(' ');
        }
        expanded.push(c);
        lower = c.is_lowercase();
    }
    let text = super::memory::fold(&expanded);
    let mut status = 0;
    if text.contains("in force") || text.contains("en vigor") {
        status |= 1;
    }
    let mut subject = HashSet::new();
    for word in text.split(|c: char| !c.is_alphabetic()) {
        let role = match word {
            "current" | "vigente" | "effective" => 1,
            "acuerdo" | "agreement" | "agreed" | "ratificado" | "ratified" => 2,
            "approved" | "aprobado" | "aprobada" | "decision" => 4,
            "draft" | "proposal" | "borrador" | "propuesta" | "idea" => 8,
            _ => 0,
        };
        if role != 0 {
            status |= role;
            continue;
        }
        // A shared root may survive changes of language, inflection and
        // identifier casing. Suppress the status words themselves.
        if word.len() >= 5 && word.is_ascii() && !CUES.contains(&word) {
            subject.insert(word[..5].to_owned());
            let stem: String = word
                .trim_end_matches('s')
                .chars()
                .filter(|c| !"aeiou".contains(*c))
                .collect();
            if stem.len() >= 3 {
                subject.insert(stem);
            }
        }
    }
    (subject, status)
}

fn policy_score(query: Option<&PolicyTerms>, hit: &ContextHit) -> u32 {
    let Some((subject, status)) = query.filter(|_| hit.kind == Kind::Obsidian) else {
        return 0;
    };
    let label = format!(
        "{} {}",
        hit.relative_path.display(),
        hit.heading.as_deref().unwrap_or_default()
    );
    let (title, state) = policy_terms(&label);
    let (body, body_state) = policy_terms(&hit.text);
    let overlap = subject
        .iter()
        .filter(|s| title.contains(*s) || body.contains(*s))
        .count() as u32;
    if overlap == 0 {
        return 0;
    }
    overlap
        + u32::from(!subject.is_disjoint(&title))
        + u32::from(status & (state | body_state) != 0)
}

// Compound identifiers survive translation. Require a whole token, so a
// common suffix like "Record" cannot join unrelated projects.
fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| {
            s.len() >= 6
                && (s.contains('_')
                    || s.as_bytes()
                        .windows(2)
                        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase()))
        })
}

fn symbols(hit: &ContextHit) -> HashSet<&str> {
    identifiers(&hit.text).collect()
}

fn link(anchor: &ContextHit, names: &HashSet<&str>, hit: &ContextHit) -> bool {
    if anchor.kind == hit.kind && anchor.source_id != hit.source_id {
        return false;
    }
    if anchor.kind != hit.kind {
        let (note, code) = if anchor.kind == Kind::Git {
            (hit, anchor)
        } else {
            (anchor, hit)
        };
        if code
            .relative_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|file| {
                file.len() >= 6
                    && note
                        .text
                        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '.' | '-'))
                        .any(|part| part == file)
            })
        {
            return true;
        }
    }
    if anchor.kind == Kind::Git
        && hit.kind == Kind::Git
        && anchor.relative_path.parent() == hit.relative_path.parent()
    {
        if let Some(stem) = hit.relative_path.file_stem().and_then(|v| v.to_str()) {
            if anchor.text.lines().any(|line| {
                line.trim_start().starts_with("import ")
                    && line
                        .split(['\'', '"'])
                        .nth(1)
                        .and_then(|s| s.strip_prefix("./"))
                        == Some(stem)
            }) {
                return true;
            }
        }
    }
    !names.is_empty() && !names.is_disjoint(&symbols(hit))
}

// Operation stems supplement the existing search concepts for mixed-language
// questions. Distinct operations count once, including repeated identifiers.
pub(in crate::whisperbuddy) fn operations(text: &str) -> u32 {
    const GROUPS: &[&[&str]] = &[
        &["adapt", "ajust", "fit"],
        &["rang", "interval", "registro"],
        &["alto", "altura", "height", "high"],
        &["limite", "bound"],
        &["frase", "phrase"],
        &["repart", "distribut"],
        &["letra", "lyric"],
        &["orden", "sort", "order"],
        &["agrup", "group"],
        &["lista", "list"],
        &["empez", "inicio", "salida", "start"],
        &["semilla", "seed"],
        &["mezcl", "fusion", "merge"],
        &["duplic", "dedup"],
        &["sincroniz", "sync"],
        &["secuenc", "sequenc"],
        &["intento", "attempt"],
        &["elimin", "remove", "delete"],
        &["clave", "key"],
        &["capa", "layer"],
        &["edicion", "edition"],
        &["etiquet", "rotulo", "label"],
        &["linea", "line"],
        &["filtro", "filtr", "filter"],
        &["simplif"],
        &["paso", "step", "stride"],
        &["ocult", "hidden", "hide"],
        &["vaci", "empty", "blank"],
        &["corte", "recort", "clip", "trim"],
        &["duracion", "duration"],
        &["ventana", "window"],
        &["period", "vigenc", "valid"],
    ];
    let mut expanded = String::new();
    let mut lower = false;
    for c in text.chars() {
        if lower && c.is_uppercase() {
            expanded.push(' ');
        }
        expanded.push(c);
        lower = c.is_lowercase();
    }
    let folded = super::memory::fold(&expanded);
    let mut signals = 0;
    for word in folded
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.len() >= 3)
    {
        for (i, group) in GROUPS.iter().enumerate() {
            if group.iter().any(|stem| {
                if stem.len() == 3 {
                    word == *stem
                } else {
                    word.starts_with(stem)
                }
            }) {
                signals |= 1 << i;
            }
        }
    }
    signals
}

fn support(terms: &SearchTerms, signals: u32, hit: &ContextHit) -> u32 {
    let labels = terms.concepts(&hit.relative_path.to_string_lossy())
        | terms.concepts(hit.heading.as_deref().unwrap_or_default());
    let body = terms.concepts(&hit.text);
    let lexical =
        (labels | body).count_ones() + u32::from(body != 0 && terms.operation_score(hit) > 0);
    if signals.count_ones() < 2 {
        return lexical;
    }
    lexical.max(
        (signals & operations(&format!("{} {}", hit.relative_path.display(), hit.text)))
            .count_ones(),
    )
}

// Only the bounded, already scoped in-memory index may supply neighbours.
// Preserve the five original candidates. The usual revision, file and grant
// checks still run on every extra candidate before it becomes a hit.
pub(super) fn expand(
    query: &str,
    terms: &SearchTerms,
    passages: &[Candidate],
    ranked: &mut Vec<Candidate>,
    deadline: Option<Instant>,
) {
    let Some(first) = ranked.first() else { return };
    let anchor = &first.hit;
    let names = symbols(anchor);
    let signals = operations(query);
    let policy = asks_policy(query).then(|| policy_terms(query));
    let peers: Vec<_> = passages
        .iter()
        .filter(|p| p.hit.path == anchor.path && p.hit.source_id == anchor.source_id)
        .collect();
    let compact = anchor.kind == Kind::Git
        && peers.len() <= 4
        && peers.iter().map(|p| p.hit.text.len()).sum::<usize>() <= files::MAX_FRAGMENT_CHARS;
    let mut extra = Vec::new();
    for candidate in passages {
        if deadline.is_some_and(|end| Instant::now() >= end) {
            return;
        }
        let h = &candidate.hit;
        if h.source_id != anchor.source_id
            || h.text.len() > files::MAX_FRAGMENT_CHARS
            || ranked
                .iter()
                .take(5)
                .any(|c| c.fragment_id == candidate.fragment_id)
            || (h.kind == Kind::Git && !files::is_code(&h.relative_path))
        {
            continue;
        }
        let linked = (compact
            && (h.path == anchor.path || peers.iter().any(|p| link(&p.hit, &names, h))))
            || link(anchor, &names, h);
        let score = support(terms, signals, h).max(policy_score(policy.as_ref(), h));
        if linked || score >= 2 {
            extra.push(((linked, score), candidate));
        }
    }
    // A translated operation can discover a compact file that the original
    // ranking missed. Keep its input type or helper available for verification.
    if let Some(((_, score), best)) = extra.iter().max_by_key(|(score, _)| *score).copied() {
        let peers: Vec<_> = passages
            .iter()
            .filter(|p| {
                p.hit.kind == Kind::Git
                    && p.hit.source_id == best.hit.source_id
                    && p.hit.path == best.hit.path
            })
            .collect();
        if peers.len() <= 4
            && peers.iter().map(|p| p.hit.text.len()).sum::<usize>() <= files::MAX_FRAGMENT_CHARS
        {
            for peer in peers {
                if !ranked
                    .iter()
                    .take(5)
                    .any(|p| p.fragment_id == peer.fragment_id)
                    && !extra.iter().any(|(_, p)| p.fragment_id == peer.fragment_id)
                {
                    extra.push(((false, score), peer));
                }
            }
        }
    }
    extra.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let extra: Vec<_> = extra.into_iter().take(3).map(|(_, c)| c.clone()).collect();
    ranked.retain(|c| !extra.iter().any(|e| e.fragment_id == c.fragment_id));
    let at = ranked.len().min(5);
    ranked.splice(at..at, extra);
}

pub(in crate::whisperbuddy) fn manual_hits(query: &str, hits: Vec<ContextHit>) -> Vec<ContextHit> {
    let mut selected = merge_verified_hits(query, hits.clone(), 5);
    let Some(terms) = SearchTerms::new(query) else {
        return selected;
    };
    let mut bytes = selected.iter().map(|h| h.text.len()).sum::<usize>();
    // A single short symbol can score below five long policy notes. Keep
    // its verified definition in a spare slot before looking for helpers.
    if selected.iter().all(|h| h.kind == Kind::Obsidian) && asks_policy(query) {
        let mut definitions = hits.iter().filter(|h| {
            let Some(name) = h.relative_path.file_stem().and_then(|v| v.to_str()) else {
                return false;
            };
            h.kind == Kind::Git
                && files::is_code(&h.relative_path)
                && (name.len() >= 4 || terms.exact_score(h) >= 6)
                && h.heading.as_deref() == Some(name)
                && query.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|token| token.eq_ignore_ascii_case(name))
        });
        if let Some(hit) = definitions.next() {
            if definitions.next().is_none() && bytes + hit.text.len() <= 5 * files::MAX_FRAGMENT_CHARS {
                bytes += hit.text.len();
                selected.push(hit.clone());
            }
        }
    }
    let anchors: Vec<_> = [Kind::Git, Kind::Obsidian]
        .iter()
        .filter_map(|&kind| selected.iter().find(|h| h.kind == kind))
        .map(|h| (h, symbols(h)))
        .collect();
    let signals = operations(query);
    let policy = asks_policy(query).then(|| policy_terms(query));
    let mut remaining = Vec::new();
    for h in &hits {
        if selected.iter().any(|s| s.id == h.id)
            || (h.kind == Kind::Git && !files::is_code(&h.relative_path))
        {
            continue;
        }
        let linked = anchors.iter().any(|(s, n)| {
            link(s, n, h)
                || (s.kind == Kind::Git
                    && hits
                        .iter()
                        .any(|p| p.path == s.path && p.source_id == s.source_id && link(p, n, h)))
        }) || (h.kind == Kind::Git
            && selected.iter().any(|s| {
                s.source_id == h.source_id
                    && s.path == h.path
                    && s.text.len() + h.text.len() <= files::MAX_FRAGMENT_CHARS
            }));
        let score = support(&terms, signals, h).max(policy_score(policy.as_ref(), h));
        let same_source = anchors.iter().any(|(s, _)| s.source_id == h.source_id);
        if linked || (same_source && score >= 2) {
            remaining.push(((linked, score), h.clone()));
        }
    }
    remaining.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    for (_, h) in remaining {
        if selected.len() >= 8 {
            break;
        }
        if !selected.iter().any(|s| s.id == h.id)
            && bytes + h.text.len() <= 5 * files::MAX_FRAGMENT_CHARS
        {
            bytes += h.text.len();
            let peer = hits.iter().find(|p| {
                h.kind == Kind::Git
                    && h.path == p.path
                    && h.source_id == p.source_id
                    && h.id != p.id
                    && h.text.len() + p.text.len() <= files::MAX_FRAGMENT_CHARS
                    && !selected.iter().any(|s| s.id == p.id)
            });
            selected.push(h);
            if let Some(peer) = peer.filter(|p| {
                selected.len() < 8 && bytes + p.text.len() <= 5 * files::MAX_FRAGMENT_CHARS
            }) {
                bytes += peer.text.len();
                selected.push(peer.clone());
            }
        }
    }
    selected
}
