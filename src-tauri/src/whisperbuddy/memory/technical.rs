//! Ephemeral navigation hints for a technical question. Only cite positions
//! leave this module, never a second copy of the brief or of a source.
use super::{
    denial, fold, local_context, term_matches, FocusTopic, LocalCitation, Source, SourceKind,
};
use serde_json::{json, Map, Value};

/// Labels point to places to check. They never assign a status to Markdown.
fn note_topics(file: &LocalCitation, text: &str) -> (bool, bool) {
    let topic = fold(&format!(
        " {} {} {} ",
        file.path.display(),
        file.heading.as_deref().unwrap_or_default(),
        text
    ));
    let mut policy = false;
    let mut proposal = false;
    for word in topic.split(|c: char| !c.is_alphabetic()) {
        policy |= matches!(
            word,
            "acuerdo"
                | "acuerdos"
                | "decision"
                | "decisiones"
                | "acordamos"
                | "acordado"
                | "acordada"
                | "aprobado"
                | "aprobada"
                | "aprueba"
                | "agreement"
                | "agreed"
                | "decisions"
                | "approved"
                | "requirement"
                | "requirements"
                | "policy"
                | "requisitos"
                | "politica"
        );
        proposal |= matches!(
            word,
            "propuesta"
                | "propuestas"
                | "pendiente"
                | "pendientes"
                | "proponemos"
                | "proposal"
                | "proposals"
                | "proposed"
                | "pending"
                | "draft"
                | "borrador"
        );
    }
    (policy && !proposal && !denial(&topic), proposal)
}

// Retrieval and task routing must agree when a trace is followed by
// an explicit edit. Only the task parser decides if the verb is a command.
pub(in crate::whisperbuddy) fn edit_command(verb: &str) -> bool {
    matches!(
        verb,
        "fix"
            | "patch"
            | "implement"
            | "correct"
            | "refactor"
            | "replace"
            | "rewrite"
            | "modify"
            | "adjust"
            | "corrige"
            | "corrigelo"
            | "corrigela"
            | "arregla"
            | "arreglalo"
            | "arreglala"
            | "modifica"
            | "implementa"
            | "sustituye"
            | "sustituyelo"
            | "sustituyela"
            | "reemplaza"
            | "reemplazalo"
            | "reemplazala"
            | "reescribe"
            | "cambialo"
            | "cambiala"
            | "ajusta"
            | "enforce"
            | "repair"
            | "adapt"
            | "revise"
            | "adapta"
            | "adaptalo"
            | "adaptala"
            | "repara"
            | "reparalo"
            | "reparala"
    )
}

mod selection;
pub(in crate::whisperbuddy) use selection::{evidence_scope, EvidenceScope};
pub(in crate::whisperbuddy) use selection::select_technical_sources;

type Excerpt<'a> = (usize, &'a Source, &'a LocalCitation);

fn excerpts(sources: &[Source]) -> Vec<Excerpt<'_>> {
    sources
        .iter()
        .enumerate()
        .filter_map(|(i, source)| {
            let file = source.local.as_ref()?;
            // Never derive hints from content beyond the provider's excerpt.
            if source.meeting_id.is_some()
                || source.text.is_empty()
                || source.text.chars().nth(crate::whisperbuddy::providers::sent_chars(source)).is_some()
            {
                return None;
            }
            Some((i + 1, source, file))
        })
        .collect()
}

fn git_excerpts<'a>(local: &[Excerpt<'a>]) -> Vec<Excerpt<'a>> {
    local
        .iter()
        .copied()
        .filter(|(_, s, _)| s.kind == SourceKind::Git)
        .collect()
}

fn call_hints(code: &[Excerpt<'_>]) -> Vec<[usize; 2]> {
    let mut links = Vec::new();
    for &(number, target, file) in code {
        let Some(symbol) = file.heading.as_deref().filter(|s| {
            s.chars().count() > 2
                && target.text.contains(*s)
                && s.chars()
                    .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '$'))
        }) else {
            continue;
        };
        // A lexical match cannot distinguish overloads or resolve imports
        // across independent repositories. Never imply a cross-project call.
        if code.iter().any(|&(n, _, peer)| {
            n != number && file.source_id == peer.source_id && peer.heading == file.heading
        }) {
            continue;
        }
        for &(from, caller, peer) in code {
            if from != number
                && file.source_id == peer.source_id
                && local_context::mentions_call(&peer.path, &caller.text, symbol)
            {
                links.push([from, number]);
            }
        }
    }

    links
}

impl FocusTopic {
    /// A called helper need not repeat the words of the selected turn.
    /// Keep a single direct edge from the highest-ranked matching code.
    /// Only the already authorized shortlist is eligible.
    pub(in crate::whisperbuddy) fn retain_related(&self, sources: &mut Vec<Source>) {
        let caller = sources
            .iter()
            .position(|s| s.kind == SourceKind::Git && self.matches(s));
        let helper = caller.and_then(|i| {
            let code = git_excerpts(&excerpts(sources));
            call_hints(&code)
                .into_iter()
                .find(|&[from, to]| from == i + 1 && !self.matches(&sources[to - 1]))
                .map(|[_, to]| to - 1)
        });
        let dependency = helper.map(|i| sources.remove(i));
        sources.retain(|source| self.matches(source));
        if let Some(source) = dependency {
            if let Some(i) = sources.iter().position(|s| s.kind == SourceKind::Git) {
                sources.insert(i + 1, source);
            }
        }
    }
}

/// Build *after* permissions, revision checks and the final turn-specific
/// selection. Reusing the index across turns would reintroduce revoked
/// sources and stale citation numbers.
pub(in crate::whisperbuddy) fn technical_context(
    question: &str,
    sources: &[Source],
) -> Option<Value> {
    let local = excerpts(sources);
    let code = git_excerpts(&local);
    if code.is_empty() {
        return None;
    }

    let mut links = call_hints(&code);
    let subject = selection::Subject::new(question);
    let lead = subject.lead(&code)?;
    // A real call in a neighbouring module does not make it part of this trace.
    // Keep reachable helpers and direct callers of the entry point. This only
    // scopes hints. All authorized excerpts keep their original cite numbers.
    let mut reachable = vec![lead.0];
    for _ in 0..links.len() {
        let n = reachable.len();
        for &[from, to] in &links {
            if reachable.contains(&from) && !reachable.contains(&to) {
                reachable.push(to)
            }
        }
        if n == reachable.len() {
            break;
        }
    }
    links.retain(|[from, to]| reachable.contains(from) || *to == lead.0);
    let question = fold(question);
    let named = |name: &str| {
        let name = fold(name);
        name.chars().count() > 2
            && question
                .split(|ch: char| !ch.is_alphanumeric() && !matches!(ch, '_' | '$'))
                .any(|token| token == name)
    };
    // The helper can be the strongest match while the question also names the
    // function that calls it. Keep that caller as an entry point of its own.
    for &[from, to] in &links {
        if to == lead.0 && !reachable.contains(&from) && code.iter().any(|&entry| {
            entry.0 == from && entry.2.heading.as_deref().is_some_and(named)
                && subject.unambiguous_name(entry)
        }) {
            reachable.push(from);
        }
    }
    let mut matched = Vec::new();
    for &entry @ (number, _, file) in &code {
        let heading = file.heading.as_deref();
        if !reachable.contains(&number) || (code.len() > 1
            && !subject.unambiguous_name(entry)) {
            continue;
        }
        if heading.is_some_and(named)
            || file
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(named)
        {
            matched.push(number);
        }
    }

    // When several notes share broad vocabulary, prefer direct references
    // to the entry point or its dependencies. Never drop the other notes.
    let direct = |(_, note, meta): Excerpt<'_>| {
        code.iter().any(|&(n, _, file)| {
            if !reachable.contains(&n) {
                return false;
            }
            let stem = file
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            (stem.len() >= 4
                && meta
                    .path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|v| {
                        v.eq_ignore_ascii_case(stem)
                            || (v.len() >= 4
                                && stem.char_indices().any(|(i, c)| {
                                    c.is_uppercase() && stem[i..].eq_ignore_ascii_case(v)
                                }))
                    }))
                || file.heading.as_deref().is_some_and(|symbol| {
                    symbol.len() >= 3
                        && note
                            .text
                            .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
                            .any(|w| w.eq_ignore_ascii_case(symbol))
                })
        })
    };
    let relevant = |item: Excerpt<'_>| {
        item.1.kind == SourceKind::Obsidian
            && code
                .iter()
                .any(|&entry| reachable.contains(&entry.0) && subject.related(entry, item))
    };
    let prefer_direct = local.iter().any(|&item| relevant(item) && direct(item));
    let mut policies = Vec::new();
    let mut proposals = Vec::new();
    let mut related = Vec::new();
    for item @ (number, source, file) in local {
        if !relevant(item) || (prefer_direct && !direct(item)) {
            continue;
        }
        let (policy, proposal) = note_topics(file, &source.text);
        if policy {
            policies.push(number);
        }
        if proposal {
            proposals.push(number);
        }
        if !proposal && !policy {
            related.push(number);
        }
    }
    let mut guide = Map::new();
    if !matched.is_empty() {
        guide.insert("named_code".into(), json!(matched));
    }
    if !links.is_empty() {
        guide.insert("check_calls".into(), json!(links));
    }
    if !policies.is_empty() {
        guide.insert("check_policy".into(), json!(policies));
    }
    if !proposals.is_empty() {
        guide.insert("check_proposals".into(), json!(proposals));
    }
    if !related.is_empty() {
        guide.insert("check_related".into(), json!(related));
    }
    (!guide.is_empty()).then_some(Value::Object(guide))
}

#[cfg(test)]
mod tests;
