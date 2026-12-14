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

mod selection;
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
                || source.text.chars().nth(1600).is_some()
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

    let links = call_hints(&code);
    let subject = selection::Subject::new(question);
    let lead = subject.lead(&code);
    let question = fold(question);
    let named = |name: &str| {
        let name = fold(name);
        name.chars().count() > 2
            && question
                .split(|ch: char| !ch.is_alphanumeric() && !matches!(ch, '_' | '$'))
                .any(|token| token == name)
    };
    let mut matched = Vec::new();
    for &(number, _, file) in &code {
        let heading = file.heading.as_deref();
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

    let mut policies = Vec::new();
    let mut proposals = Vec::new();
    let mut related = Vec::new();
    for item @ (number, source, file) in local {
        if source.kind != SourceKind::Obsidian || !subject.related(lead, item) {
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
