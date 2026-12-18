//! Compact typed lines keep references on the facts they support. Values
//! inside code never become references. The client owns the visible labels.
use super::super::citation_indices;
use super::{contracts, flash_code, imports_only, language, ProviderPrompt, Rejection, Value};
#[cfg(test)]
use super::Mode;

fn entry(p: &ProviderPrompt) -> Option<&Value> {
    contracts::entry(p).filter(|s| s["text"].as_str().is_some_and(|t| !imports_only(t)))
}

// Only enforce the named policy when both its selection and the scope of
// the local trace are unambiguous. Other notes may be incidental matches.
fn requires_policy(p: &ProviderPrompt, source: &Value, goals: &flash_code::Objectives) -> bool {
    if p.evidence.get("prior_exchange").is_some()
        || p.evidence["guide"]["check_calls"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
        || p.evidence["sources"]
            .as_array()
            .is_none_or(|rows| rows.iter().filter(|s| s["kind"] == "obsidian").count() != 1)
        || p.evidence["guide"]["check_policy"]
            .as_array()
            .is_none_or(|ids| ids.len() != 1)
    {
        return false;
    }
    p.evidence.get("calendar_hint").is_some()
        || (source["array_cases"].is_array() && goals.change && !goals.measure)
}

pub(super) fn instruct(p: &mut ProviderPrompt, displays_trace: bool, goals: &flash_code::Objectives) {
    let Some(source) = entry(p) else { return };
    let literals = source["literal_cases"].is_array();
    let arrays = source["array_cases"].is_array();
    let collection = arrays || source["text"].as_str().is_some_and(|s| s.contains("[]"));
    if goals.measure {
        if let Some(window) = super::measurement::period(p) {
            p.evidence["calendar_hint"] = window;
        }
    }
    let helpers = p.evidence["guide"]["check_calls"].is_array();
    let layout = Field::layout(goals, super::has_notes(p));
    let mut format = String::from("Exact keys, one line each. Omit instructions and hint names. ");
    if literals {
        format.push_str("literal_cases are current outputs. Quote each string as JSON with exact spaces and case. ");
    }
    if arrays {
        format.push_str("array_cases describes current behavior only. ");
    }
    if collection {
        format.push_str("Show return and final input in NOW and CHECK, including earlier results after any later mutation. ");
    }
    if displays_trace {
        format.push_str("Client shows checked values for current code only. ");
    }
    for field in &layout {
        format.push_str(field.key());
        format.push_str(": ");
        let directive = match field {
            Field::Now => {
                let content = if goals.measurement_only() {
                    "current formula"
                } else if displays_trace {
                    "explain the exact current expression"
                } else {
                    "every `input` → `actual result` and cause"
                };
                format.push_str(content);
                if helpers {
                    " citing caller and helper together. Use actual helper arguments. "
                } else if displays_trace {
                    " [cite N]. "
                } else {
                    " citing Git. "
                }
            }
            Field::Rule => "if a note applies, what it requires in full with its exact bounds [cite M]. ",
            Field::Fix => "exact replacement implementing the requirement. Keep unrelated behavior. ",
            Field::Check => "pair each `input` → `new result` after the fix, in order. Include unchanged results. ",
            Field::Measure => "time filter, population, complete calculation in target units, empty case. ",
            Field::Gap => "actual value or unknown. Never invent field names. ",
        };
        format.push_str(directive);
    }
    format.push_str(if layout.contains(&Field::Rule) {
        "Git facts and citations in NOW. Never cite a note in NOW. Notes only in RULE. No citations elsewhere. "
    } else {
        "Cite Git only in NOW. "
    });
    p.instructions.push_str(&format);
    // The keys and their directives are in English. Restate the language
    // after them, or short fields tend to follow the directives instead.
    if language(p) == Some(whatlang::Lang::Spa) {
        p.instructions.push_str("Redacta en español las explicaciones de cada campo. ");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Now,
    Rule,
    Fix,
    Check,
    Measure,
    Gap,
}

impl Field {
    // The request and the reader share one schema. A note can be unrelated,
    // so the reader makes RULE mandatory only when its scope is established.
    fn layout(goals: &flash_code::Objectives, rule: bool) -> Vec<Self> {
        use Field::*;
        let mut fields = vec![Now];
        if rule {
            fields.push(Rule);
        }
        if !goals.measurement_only() {
            fields.extend([Fix, Check]);
        }
        if goals.measure {
            fields.extend([Measure, Gap]);
        }
        fields
    }

    fn key(self) -> &'static str {
        match self {
            Self::Now => "NOW",
            Self::Rule => "RULE",
            Self::Fix => "FIX",
            Self::Check => "CHECK",
            Self::Measure => "MEASURE",
            Self::Gap => "GAP",
        }
    }

    fn parse(label: &str) -> Option<Self> {
        let key = label.trim_matches(['*', ' ']);
        let key = key.strip_prefix('`').and_then(|s| s.strip_suffix('`')).unwrap_or(key);
        Some(
            match key.to_uppercase().as_str() {
                "NOW" | "HOY" | "ACTUAL" => Self::Now,
                "RULE" | "REGLA" | "NORMA" => Self::Rule,
                "FIX" | "CAMBIO" | "SOLUCIÓN" | "SOLUCION" => Self::Fix,
                "CHECK" | "PRUEBA" | "VERIFICACIÓN" | "VERIFICACION" => Self::Check,
                "MEASURE" | "MEDICIÓN" | "MEDICION" => Self::Measure,
                "GAP" | "FALTA" => Self::Gap,
                _ => return None,
            },
        )
    }

    // A translated label can introduce prose describing a concrete check.
    // Keep it in the same field so its text and citations are still validated.
    // Repeated protocol keys and extra example pairs must pass group_examples.
    fn header<'a>(line: &'a str, last: Option<&(Self, String)>) -> Option<(Self, &'a str)> {
        let (label, body) = line.split_once(':')?;
        let field = Self::parse(label)?;
        if let (Self::Check, Some((Self::Check, previous))) = (field, last) {
            let has_pair = |text: &str| text.contains('→') || text.contains("->");
            if !label.trim_matches(['*', '`', ' ']).eq_ignore_ascii_case(field.key())
                && has_pair(previous)
                && body.trim_start().starts_with(char::is_alphabetic)
                && !has_pair(body)
            {
                return None;
            }
        }
        Some((field, body))
    }

    fn label(self, spanish: bool) -> &'static str {
        let (en, es) = match self {
            Self::Now => ("Current", "Actual"),
            Self::Rule => ("Rule", "Regla"),
            Self::Fix => ("Change", "Cambio"),
            Self::Check => ("Expected", "Resultado esperado"),
            Self::Measure => ("Measurement", "Medición"),
            Self::Gap => ("Observed value", "Valor observado"),
        };
        if spanish {
            es
        } else {
            en
        }
    }
}

// Keep citations on the verified facts. A duplicate reference at a
// sentence boundary in a proposed step must not make it look like the
// patch itself is documented. Never strip an inline example or a new ID.
fn without_echo<'a>(body: &'a str, facts: &[usize], sources: &[Value]) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    let Some((before, tail)) = body.split_once(" [cite ") else {
        return Cow::Borrowed(body);
    };
    let Some((_, after)) = tail.split_once(']') else {
        return Cow::Borrowed(body);
    };
    if before.is_empty()
        || body.matches("[cite ").count() != 1
        || body.contains("```")
        || body.contains("~~~")
    {
        return Cow::Borrowed(body);
    }
    let ids = citation_indices(body, sources.len());
    if ids.is_empty() || !ids.iter().all(|id| facts.contains(id)) {
        return Cow::Borrowed(body);
    }
    // A cited edit location is valid. Do not silently remove a citation
    // that attributes a literal replacement to a note without that code.
    if let Some((prefix, code)) = before.strip_suffix('`').and_then(|s| s.rsplit_once('`')) {
        let quoted = code.trim().trim_end_matches(';');
        if !prefix.trim().is_empty() && quoted.starts_with("return ")
            && ids.iter().all(|id| sources[id - 1]["kind"] == "obsidian")
            && !ids.iter().any(|id| sources[id - 1]["text"].as_str().is_some_and(|s|
                s.split([';', '\n', '`', '{', '}']).any(|line| line.trim() == quoted)))
        {
            return Cow::Borrowed(body);
        }
    }
    if matches!(after, "" | ".") {
        return Cow::Borrowed(before.trim_end());
    }
    // A reference attached to an exact quoted path can describe the
    // location of a proposed edit. Require the same numbered Git excerpt
    // on the current behavior, never a similar name or a new source.
    let path_ref = matches!(ids.as_slice(), [id] if sources[*id - 1]["kind"] == "git"
        && sources[*id - 1]["file"]["path"].as_str().is_some_and(|path|
            !path.is_empty() && before.ends_with(&format!("`{path}`"))));
    // A repeated citation may close a clause or a parenthetical example.
    // Keep the punctuation and continue validating the rest of the text.
    let clause = after.starts_with(", ")
        || (matches!(after, ")" | ").") && before.contains('('));
    if clause || after.starts_with(". ") || after.starts_with(".\n") || (path_ref && after.starts_with(' ')) {
        Cow::Owned(format!("{before}{after}"))
    } else {
        Cow::Borrowed(body)
    }
}

// A comparison may end with the same rule already identified in RULE.
// Keep both clauses and their citations visible. Only validate the second
// as policy when the boundary, prior Git citation and rule ID are explicit.
fn implementation_clause<'a>(p: &ProviderPrompt, body: &'a str, rule: &str, sources: &[Value]) -> Option<&'a str> {
    let ids = citation_indices(rule, sources.len());
    let [id] = ids.as_slice() else { return None };
    let note = sources.get(id.checked_sub(1)?)?;
    if note["kind"] != "obsidian"
        || p.evidence["guide"]["check_policy"].as_array()?.as_slice() != [*id]
    {
        return None;
    }
    let end = body.trim_end_matches('.').strip_suffix(&format!(" [cite {id}]"))?;
    // A separate omission claim may quote the selected policy after
    // an independently cited implementation. Preserve both in the display.
    if let Some((fact, rest)) = end.rsplit_once(". ") {
        let omitted = ["Omits ", "It omits ", "Omite "].iter()
            .find_map(|prefix| rest.strip_prefix(prefix));
        if let Some(item) = omitted {
            let item = ["the ", "el ", "la "].iter()
                .find_map(|article| item.strip_prefix(article)).unwrap_or(item);
            let policy = flash_code::words(note["text"].as_str()?);
            if fact.ends_with(']') && fact.matches('`').count() % 2 == 0
                && !item.contains(['[', ']', '`', '\n', ';'])
                && item.chars().any(char::is_alphanumeric)
                && format!(" {policy} ").contains(&format!(" {} ", flash_code::words(item)))
            {
                return Some(fact);
            }
            return None;
        }
    }
    let (fact, contrast) = [" instead of ", " rather than ", " en lugar de ", " en vez de "]
        .iter().find_map(|sep| end.rsplit_once(sep))?;
    if !fact.ends_with(']') || fact.matches('`').count() % 2 != 0
        || contrast.contains(['[', ']', '\n', ';']) || contrast.contains(". ")
        || !["per rule", "per the rule", "as required", "según la regla", "según el acuerdo"]
            .iter().any(|cue| contrast.ends_with(cue))
    {
        return None;
    }
    Some(fact)
}

// A clause may restate the selected rule to explain why a result is wrong.
// It needs an explicit cue and every other word must come from that note,
// so it cannot introduce an amount, a result or an unrelated claim.
fn restates_rule(clause: &str, note: &str) -> bool {
    const CUES: &[&str] = &[
        "ignoring", "ignores", "ignored", "omits", "omitting", "lacks", "lacking", "missing",
        "violates", "violating", "contradicts", "contradicting", "breaks", "requires", "required",
        "requirement", "requirements", "rule", "policy", "decision", "documented", "must",
        "ignora", "ignorando", "omite", "omitiendo", "falta", "incumple", "incumpliendo",
        "contradice", "exige", "requiere", "requisito", "regla", "norma", "politica",
        "documentado", "documentada", "debe", "requerido", "requerida", "exigido", "exigida",
        "without", "sin",
    ];
    const LINKS: &[&str] = &[
        "the", "a", "an", "of", "to", "for", "in", "on", "and", "by", "per", "with", "which", "that",
        "this", "it", "is", "are", "be", "el", "la", "los", "las", "un", "una", "de", "del", "al",
        "en", "y", "por", "con", "que", "lo", "se", "es", "son", "segun", "decisions",
        // What the code does not do with the amount the note names.
        "add", "adding", "include", "including", "apply", "applying",
        "sumar", "anadir", "incluir", "aplicar", "contar",
    ];
    // "una sola vez" and "única" state the same thing.
    const ONCE: &[&str] = &["single", "unica", "unico"];
    if clause.contains(['`', '→', '=', '*', '<', '>', '+', '/']) || clause.contains("->") {
        return false;
    }
    let note = flash_code::words(note);
    let known: Vec<_> = note.split(' ').collect();
    // A bare "once" is also the number eleven in Spanish.
    let once = ["una sola vez", "una vez", "once per", "only once", "just once", "one time"].iter()
        .any(|phrase| format!(" {note} ").contains(&format!(" {phrase} ")));
    let matches = |word: &str| (once && ONCE.contains(&word)) || known.iter().any(|k| *k == word || {
        // Allow an inflection ("mean", "means"), not a different word.
        let (short, long) = if k.len() < word.len() { (*k, word) } else { (word, *k) };
        short.len() >= 4 && long.len() - short.len() <= 2 && long.starts_with(short)
    });
    let clause = flash_code::words(clause);
    let (mut cue, mut shared) = (false, 0);
    for word in clause.split(' ').filter(|w| !w.is_empty()) {
        if CUES.contains(&word) {
            cue = true;
        } else if LINKS.contains(&word) {
        } else if matches(word) {
            shared += 1;
        } else {
            return false;
        }
    }
    cue && shared >= 2
}

// Separate what the code establishes from a restatement of the rule that
// RULE already cites. Returns the text to check as implementation and the
// text to show. A result or a piece of code never rests on the note.
fn separate_policy(p: &ProviderPrompt, body: &str, rule: &str, sources: &[Value]) -> Option<(String, String)> {
    let ids = citation_indices(rule, sources.len());
    let [policy] = ids.as_slice() else { return None };
    let note = sources.get(policy.checked_sub(1)?)?;
    if note["kind"] != "obsidian" || body.contains("```") || body.contains("~~~")
        || p.evidence["guide"]["check_policy"].as_array()?.as_slice() != [*policy]
    {
        return None;
    }
    let (mut claim, mut shown) = (String::new(), String::new());
    let mut rest = body;
    let mut changed = false;
    while let Some((text, tail)) = rest.split_once("[cite ") {
        let (group, after) = tail.split_once(']')?;
        let cited = group.split(',').map(|n| n.trim().parse::<usize>().ok()).collect::<Option<Vec<_>>>()?;
        if text.matches('`').count() % 2 != 0 {
            return None;
        }
        if cited == [*policy] {
            if !restates_rule(text, note["text"].as_str()?) {
                return None;
            }
            shown.push_str(&format!("{text}[cite {group}]"));
            changed = true;
        } else if cited.contains(policy) {
            if text.contains(['`', '→']) || text.contains("->") || text.contains(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let code = cited.iter().filter(|n| *n != policy).map(usize::to_string).collect::<Vec<_>>().join(", ");
            let kept = format!("{text}[cite {code}]");
            claim.push_str(&kept);
            shown.push_str(&kept);
            changed = true;
        } else {
            let kept = format!("{text}[cite {group}]");
            claim.push_str(&kept);
            shown.push_str(&kept);
        }
        rest = after;
    }
    claim.push_str(rest);
    shown.push_str(rest);
    changed.then_some((claim, shown))
}

fn check_fact(
    p: &ProviderPrompt,
    field: Field,
    body: &str,
    sources: &[Value],
    rule_ids: &[usize],
) -> Result<(), Rejection> {
    let ids = citation_indices(body, sources.len());
    if !matches!(field, Field::Now | Field::Rule) {
        // The empty-set definition can be repeated after the method, but a
        // policy citation cannot establish an observation or a proposed fix.
        if !ids.is_empty() {
            let Some((claim, cite)) = body
                .trim_end_matches(['.', ' '])
                .strip_suffix(']')
                .and_then(|line| line.rsplit_once("[cite "))
            else {
                return Err(Rejection::WrongKind);
            };
            let text = claim.to_lowercase();
            let missing = [
                "unknown",
                "unavailable",
                "missing observations",
                "sin dato",
                "se desconoce",
                "faltan datos",
                "no consta",
            ]
            .iter()
            .any(|phrase| text.contains(phrase));
            if field != Field::Gap
                || cite.trim().parse::<usize>().is_err()
                || !missing
                || text.contains(|c: char| c.is_ascii_digit())
                || !ids.iter().all(|id| rule_ids.contains(id))
            {
                return Err(Rejection::WrongKind);
            }
        }
        if field == Field::Fix {
            contracts::check_change(p, body)?;
        }
        return Ok(());
    }
    if ids.is_empty() {
        return Err(Rejection::MissingRefs);
    }
    let implementation = field == Field::Now;
    let kind = if implementation { "git" } else { "obsidian" };
    if ids.iter().any(|&id| sources[id - 1]["kind"] != kind) {
        return Err(Rejection::WrongKind);
    }
    // A selected policy can be accompanied by incidental notes. A rule
    // attributed exclusively to another note must not override that policy.
    if !implementation && p.evidence.get("prior_exchange").is_none() {
        if let Some([policy]) = p.evidence["guide"]["check_policy"].as_array().map(Vec::as_slice) {
            if !ids.iter().any(|id| policy == *id) {
                return Err(Rejection::Scope);
            }
        }
    }
    if implementation {
        let root = &contracts::entry(p).ok_or(Rejection::Scope)?["cite"];
        if !ids.iter().any(|n| root == *n) || super::wrong_symbol(body, sources, &ids) {
            return Err(Rejection::Scope);
        }
        let source = contracts::entry(p).ok_or(Rejection::Scope)?;
        if dependency(p, source).is_some_and(|def| super::arithmetic::wrong_helper_calls(source, def, body)) {
            return Err(Rejection::Calculation);
        }
        if contracts::wrong_duration(p, source, body) == Some(true) {
            return Err(Rejection::Calculation);
        }
        let current = format!("Current: {body}");
        if super::arithmetic::contradiction(&current, &ids, sources) {
            return Err(Rejection::Calculation);
        }
    }
    Ok(())
}

/// Show only transformations computed here from the authorized declarations.
/// These citations belong to the local trace, never to the model's proposal.
// Only a single outgoing dependency with matching source IDs can
// support both the original trace and a check of the proposed change.
fn dependency<'a>(p: &'a ProviderPrompt, source: &Value) -> Option<&'a Value> {
    let root = source["cite"].as_u64()?;
    let edges = p.evidence["guide"]["check_calls"].as_array()?;
    let mut helpers = edges
        .iter()
        .filter(|edge| edge[0] == root)
        .filter_map(|edge| edge[1].as_u64());
    let helper = helpers.next()?;
    if helpers.next().is_some() || helper == root {
        return None;
    }
    let def = p.evidence["sources"].get(usize::try_from(helper.checked_sub(1)?).ok()?)?;
    (def["kind"] == "git" && def["cite"] == helper).then_some(def)
}

// Only delegate values the renderer will actually supply. A link in
// check_calls alone is not a calculation of the intermediate arguments.
fn helper_rows<'a>(p: &'a ProviderPrompt, source: &'a Value) -> Option<(u64, &'a [Value], &'a [Value])> {
    let rows = source["input_series"].as_array()?;
    let def = dependency(p, source)?;
    let calls = def["input_series"].as_array()?;
    if rows.is_empty() || calls.len() != rows.len() || !rows.iter().chain(calls).all(|row| {
        row["call"].is_string() && row["result"].is_string()
    }) {
        return None;
    }
    Some((def["cite"].as_u64()?, rows, calls))
}

pub(super) fn displays_helper_trace(p: &ProviderPrompt) -> bool {
    entry(p).and_then(|source| helper_rows(p, source)).is_some()
}

fn local_trace(p: &ProviderPrompt, es: bool, current: &str) -> Option<String> {
    let source = contracts::entry(p)?;
    let root = source["cite"].as_u64()?;
    if let Some(rows) = source["array_cases"].as_array() {
        let changes: Vec<_> = rows
            .iter()
            .filter(|row| row["input"] != row["input_after"])
            .map(|row| format!("`{}` → `{}`", row["input"], row["input_after"]))
            .collect();
        let mut blocks = Vec::new();
        let claim = current.split_once(" · `").map_or(current, |(pairs, _)| pairs);
        if super::arithmetic::check_list(source, claim, None) != Some(true) {
            // Complete a prose-only explanation with the local return values.
            // Avoid repeating a trace when the cited sentence already lists them.
            let mut trace = Vec::new();
            for row in rows {
                let result = super::arithmetic::trace_result(row)?;
                trace.push(format!("`{}` → `{}`", row["input"], result));
            }
            let label = if es {
                "Resultados locales del código actual"
            } else {
                "Local results of current code"
            };
            blocks.push(format!("**{label}** [cite {root}]\n\n{}", trace.join("  \n")));
        }
        if !changes.is_empty() {
            let label = if es {
                "Mutación actual de la entrada"
            } else {
                "Current input mutation"
            };
            blocks.push(format!("**{label}** [cite {root}]\n\n{}", changes.join("  \n")));
        }
        return (!blocks.is_empty()).then(|| blocks.join("\n\n"));
    }
    let (helper, rows, calls) = helper_rows(p, source)?;
    let mut trace = Vec::new();
    for (row, call) in rows.iter().zip(calls) {
        if row["result"] != call["result"] {
            trace.push(format!(
                "`{}` → `{}` = `{}` → `{}` = `{}`",
                row["call"].as_str()?, call["call"].as_str()?, call["result"].as_str()?,
                row["call"].as_str()?, row["result"].as_str()?
            ));
            continue;
        }
        trace.push(format!(
            "`{}` → `{}` → `{}`",
            row["call"].as_str()?,
            call["call"].as_str()?,
            call["result"].as_str()?
        ));
    }
    let label = if es {
        "Cálculo local del código actual"
    } else {
        "Local calculation of current code"
    };
    Some(format!(
        "**{label}** [cite {root}, {helper}]\n\n{}",
        trace.join("  \n")
    ))
}

// Several valid fields can share a physical line. Split only explicit
// protocol keys outside inline code, leaving fenced examples untouched.
pub(super) fn field_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut fence = None;
    for line in text.lines() {
        let marker = line.trim_start();
        if let Some(token) = ["```", "~~~"].into_iter().find(|t| marker.starts_with(t)) {
            if fence.is_none() {
                fence = Some(token);
            } else if fence == Some(token) {
                fence = None;
            }
            lines.push(line);
            continue;
        }
        let mut start = 0;
        if fence.is_none() {
            let mut inline = false;
            for (i, c) in line.char_indices() {
                if c == '`' {
                    inline = !inline;
                }
                if !inline
                    && c == ' '
                    && line[start..i].trim_end().ends_with(['.', ']', '!', '?', '`'])
                    && line[i + 1..].split_once(':').is_some_and(|(key, _)| {
                        key.len() <= 16 && !key.starts_with(' ') && Field::parse(key).is_some()
                    })
                {
                    lines.push(&line[start..i]);
                    start = i + 1;
                }
            }
        }
        lines.push(&line[start..]);
    }
    lines
}

// Group adjacent numeric example rows without turning free-form duplicate
// sections into answers. An input may appear only once per field. Each
// current result must already carry its own implementation reference.
fn group_examples(
    p: &ProviderPrompt,
    fields: &mut Vec<(Field, String)>,
    sources: &[Value],
) -> Result<(), Rejection> {
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i].0;
        let count = fields[i..].iter().take_while(|(k, _)| *k == field).count();
        if count > 1 && matches!(field, Field::Now | Field::Check) {
            let mut seen = std::collections::HashSet::new();
            for (_, body) in &fields[i..i + count] {
                let (input, rest) = body.strip_prefix('`').and_then(|s| s.split_once('`'))
                    .ok_or(Rejection::Shape)?;
                let root = contracts::entry(p).ok_or(Rejection::Scope)?;
                let input = super::arithmetic::example_input(root, input).ok_or(Rejection::Shape)?;
                let rest = rest.trim_start();
                let result = rest.strip_prefix('→').or_else(|| rest.strip_prefix("->"))
                    .and_then(|s| s.trim_start().strip_prefix('`'))
                    .and_then(|s| s.split_once('`'));
                if !seen.insert(input) || !result.is_some_and(|(v, _)| !v.trim().is_empty()) {
                    return Err(Rejection::Shape);
                }
                check_fact(p, field, body, sources, &[])?;
            }
            let joined = fields[i..i + count].iter()
                .map(|(_, body)| body.as_str()).collect::<Vec<_>>().join("  \n");
            fields.splice(i..i + count, [(field, joined)]);
        }
        i += 1;
    }
    Ok(())
}

// A free-form proposal can omit the original values even when it cites
// both definitions. Only add the verified trace when the cited caller and
// callee are unique and the proposed change can also be evaluated.
fn traced_proposal(p: &ProviderPrompt, text: &str, es: bool, sources: &[Value]) -> Option<String> {
    let guide = &p.evidence["guide"];
    let [_, _] = guide["named_code"].as_array()?.as_slice() else { return None };
    let source = contracts::entry(p)?;
    let def = dependency(p, source)?;
    let root = usize::try_from(source["cite"].as_u64()?).ok()?;
    let helper = usize::try_from(def["cite"].as_u64()?).ok()?;
    let ids = citation_indices(text, sources.len());
    if !ids.contains(&root) || !ids.contains(&helper)
        || guide["check_policy"].as_array().is_some_and(|notes| {
            notes.iter().any(|id| !ids.iter().any(|n| id == *n))
        })
        || text.lines().any(|line| line.split_once(':').is_some_and(|(key,_)| Field::parse(key).is_some()))
    {
        return None;
    }
    let changed = super::arithmetic::helper_change(&p.evidence, source, def, text, None)?;
    if super::arithmetic::wrong_helper_calls(source, def, text) {
        return None;
    }
    if super::arithmetic::check_list(&changed, text, None) == Some(false) {
        return None;
    }
    let trace = local_trace(p, es, text)?;
    Some(format!("{trace}\n\n{text}"))
}

// A regression test may express both the change and its expected result
// in one assertion. Keep this prose only for collections without a local
// trace. Never bypass a checkable result or repair a partial set of keys.
fn prose_test(p: &ProviderPrompt, text: &str, sources: &[Value]) -> bool {
    let Some(root) = contracts::entry(p) else { return false };
    if !root["text"].as_str().is_some_and(|s| s.contains("[]"))
        || ["array_cases", "checked_examples", "input_series"].iter().any(|&k| root[k].is_array())
        || p.evidence["guide"]["check_calls"].is_array()
    {
        return false;
    }
    let mut lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
    let Some(assertion) = lines.next_back() else { return false };
    let mut code = assertion.split('`').skip(1).step_by(2);
    let Some(expr) = code.next() else { return false };
    if !expr.contains(['(', '[']) || code.next().is_none_or(|v| v.trim().is_empty())
        || assertion.split_once(':').is_some_and(|(key,_)| Field::parse(key).is_some())
        || check_fact(p, Field::Fix, assertion, sources, &[]).is_err()
    {
        return false;
    }
    let mut now = false;
    let mut rule = false;
    for line in lines {
        if line.split_once(':').is_some_and(|(key,_)| Field::parse(key).is_some()) {
            return false;
        }
        if !rule && check_fact(p, Field::Now, line, sources, &[]).is_ok() {
            now = true;
        } else if now && check_fact(p, Field::Rule, line, sources, &[]).is_ok() {
            rule = true;
        } else {
            return false;
        }
    }
    now && (rule || !super::has_notes(p))
}

// Tests and prose-only designs cannot be replaced with a FIX, even
// when the model put several labeled fields on the same physical line.
pub(super) fn contains_patch(text: &str) -> bool {
    let mut fix = false;
    for line in field_lines(text) {
        if let Some(field) = line.trim().split_once(':').and_then(|(key, _)| Field::parse(key)) {
            fix = field == Field::Fix;
        }
        if fix && line.contains("return ") {
            return true;
        }
    }
    false
}

pub(super) struct Rendered {
    pub text: String,
    pub local_trace: bool,
}

impl From<String> for Rendered {
    fn from(text: String) -> Self {
        Self { text, local_trace: false }
    }
}

// A long paraphrase in the wrong language can substitute an unrelated
// instruction for the cited decision. When the original is already in
// the requested language, quote that one short note instead.
fn original_rule(p: &ProviderPrompt, body: &str, ids: &[usize]) -> Option<String> {
    let [id] = ids else { return None };
    let [selected] = p.evidence["guide"]["check_policy"].as_array()?.as_slice() else { return None };
    if selected != *id || p.evidence.get("prior_exchange").is_some() {
        return None;
    }
    let note = p.evidence["sources"].get(id.checked_sub(1)?)?;
    if note["kind"] != "obsidian" || note["cite"] != *id {
        return None;
    }
    let rule = super::arithmetic::quoted_rule(note)?;
    // A label copied from the format says nothing about the rule.
    let label = body.replace(&format!("[cite {id}]"), " ");
    if flash_code::words(&label).split(' ').all(|w| matches!(w, "" | "documented" | "requirement"
        | "rule" | "note" | "if" | "any" | "the" | "requisito" | "documentado" | "regla" | "nota"))
    {
        return Some(format!("«{rule}» [cite {id}]"));
    }
    let target = language(p)?;
    let prose = body.split('`').step_by(2).collect::<Vec<_>>().join(" ");
    (prose.split_whitespace().count() >= 10 && flash_code::answer_language(&prose)? != target
        && flash_code::answer_language(rule)? == target)
        .then(|| format!("«{rule}» [cite {id}]"))
}

fn verified_current(
    p: &ProviderPrompt, fields: &[(Field, String)], current: &str,
) -> Option<String> {
    if p.evidence.get("prior_exchange").is_some() || p.evidence["guide"]["check_calls"].is_array() {
        return None;
    }
    let sources = p.evidence["sources"].as_array()?;
    let get = |field| fields.iter().find(|(k, _)| *k == field).map(|(_, v)| v.trim());
    let facts = [current, get(Field::Rule).unwrap_or_default()].join("\n");
    let ids = citation_indices(&facts, sources.len());
    let fix = without_echo(get(Field::Fix)?, &ids, sources);
    super::arithmetic::corrected_trace(entry(p)?, current, &fix, get(Field::Check)?)
}

// The results of the caller are known here. If the model states others but
// its change and every new result check out, show the local trace instead.
fn verified_helper_current(p: &ProviderPrompt, source: &Value, fields: &[(Field, String)], es: bool) -> Option<String> {
    if p.evidence.get("prior_exchange").is_some() {
        return None;
    }
    let sources = p.evidence["sources"].as_array()?;
    let get = |field| fields.iter().find(|(k, _)| *k == field).map(|(_, v)| v.trim());
    let current = get(Field::Now)?;
    let ids = citation_indices(current, sources.len());
    if !ids.iter().any(|id| source["cite"] == *id) || ids.iter().any(|&id| sources[id - 1]["kind"] != "git") {
        return None;
    }
    let facts = [current, get(Field::Rule).unwrap_or_default()].join("\n");
    let fix = without_echo(get(Field::Fix)?, &citation_indices(&facts, sources.len()), sources);
    let check = get(Field::Check)?;
    let changed = super::arithmetic::helper_change(&p.evidence, source, dependency(p, source)?, &fix, Some(check))?;
    (super::arithmetic::check_list(&changed, check, None) == Some(true)).then(|| local_trace(p, es, "")).flatten()
}

pub(super) fn render(
    p: &ProviderPrompt,
    text: &str,
    complete: bool,
    goals: &flash_code::Objectives,
) -> Result<Rendered, Rejection> {
    let Some(source) = entry(p) else { return Ok(text.to_owned().into()) };
    let sources = p.evidence["sources"].as_array().ok_or(Rejection::Shape)?;
    let es = language(p) == Some(whatlang::Lang::Spa);
    let metric = goals.measurement_only();
    let policy = requires_policy(p, source, goals);
    let mut fields: Vec<(Field, String)> = Vec::new();
    let mut unlabeled_opening = false;
    let mut fence = None;
    for line in field_lines(text) {
        let trimmed = line.trim();
        if fence.is_none() {
            if let Some((field, body)) = Field::header(trimmed, fields.last()) {
                fields.push((field, body.trim_start_matches("**").trim().to_string()));
                continue;
            }
        }
        if let Some(marker) = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m)) {
            if fence.is_none() {
                fence = Some(marker)
            } else if fence == Some(marker) {
                fence = None;
            }
        }
        if trimmed.is_empty() && fields.is_empty() {
            continue;
        }
        // A cited opening can stand alone without the NOW label. It still
        // has to pass the same root, type, calculation and completeness checks.
        if fields.is_empty() {
            if citation_indices(trimmed, sources.len()).is_empty() {
                return Err(Rejection::MissingRefs);
            }
            unlabeled_opening = true;
            fields.push((Field::Now, String::new()));
        }
        let (_, body) = fields.last_mut().ok_or(Rejection::Shape)?;
        body.push('\n');
        body.push_str(line);
    }
    if complete && !goals.measure && matches!(fields.as_slice(), [(Field::Now, _)]) {
        if let Some(answer) = traced_proposal(p, text, es, sources) {
            return Ok(answer.into());
        }
        if goals.change && goals.verify && prose_test(p, text, sources) {
            return Ok(text.to_owned().into());
        }
    }
    // A verified, unlabelled result list may precede the explanation.
    // Never collapse duplicate keys or hide a conflicting second result.
    if unlabeled_opening {
        if let [(Field::Now, first), (Field::Now, next), ..] = fields.as_slice() {
            check_fact(p, Field::Now, first, sources, &[])?;
            check_fact(p, Field::Now, next, sources, &[])?;
            if super::arithmetic::check_list(source, first, None) != Some(true)
                || super::arithmetic::check_list(source, next, None) == Some(false)
            {
                return Err(Rejection::Calculation);
            }
            let (_, trace) = fields.remove(0);
            let body = &mut fields[0].1;
            if trace.trim().trim_end_matches('.') != body.trim().trim_end_matches('.') {
                body.push_str(&trace);
            }
        }
    }
    if complete && !goals.measure && policy {
        if let [(Field::Now, now), (Field::Fix, fix), (Field::Check, check)] = fields.as_slice() {
            if let Some((rule, change)) = super::recovery::split_rule(p, now, fix, check) {
                fields[1].1 = change;
                fields.insert(1, (Field::Rule, rule));
            }
        }
    }
    let rule = policy || fields.iter().any(|(key, _)| *key == Field::Rule);
    let order = Field::layout(goals, rule);
    // A completed keyed answer has no positional semantics. Canonicalize
    // whole fields only, never individual claims or references. The exact
    // sequence check below still rejects duplicates and wrong schemas.
    if complete {
        fields.sort_by_key(|(key, _)| order.iter().position(|k| k == key));
        if goals.change && !goals.measure && fields.len() + 1 == order.len()
            && order.last() == Some(&Field::Check)
            && p.evidence.get("prior_exchange").is_none()
            && !p.evidence["guide"]["check_calls"].is_array()
        {
            if let Some((Field::Fix, body)) = fields.last_mut() {
                if let Some((fix, examples)) = body.trim().split_once('\n') {
                    if super::arithmetic::verified_examples(source, fix, examples) {
                        let check = examples.to_owned();
                        *body = fix.to_owned();
                        fields.push((Field::Check, check));
                    }
                }
            }
        }
        // The layout is keyed, not positional. Stable sorting also places
        // interleaved rows together without changing their order or citations.
        if !metric {
            group_examples(p, &mut fields, sources)?;
        }
    }
    if fields.is_empty()
        || (complete && fields.len() != order.len())
        || !order.starts_with(&fields.iter().map(|(key, _)| *key).collect::<Vec<_>>())
    {
        return Err(Rejection::Shape);
    }
    let mut output = Vec::new();
    let mut computed = false;
    let change = fields
        .iter()
        .find(|(key, _)| *key == Field::Fix)
        .map(|(_, body)| body.as_str());
    if complete {
        let value = |key| fields.iter().find(|(k,_)| *k == key).map(|(_,body)| body.as_str());
        if let (Some(fix),Some(check)) = (change, value(Field::Check)) {
            contracts::check_claims(p, value(Field::Rule).unwrap_or_default(), fix, check)?;
        }
    }
    let mut rule_ids = Vec::new();
    let mut fact_ids = Vec::new();
    for &(field, ref body) in &fields {
        let body = body.trim();
        let clean;
        let body = if matches!(field, Field::Fix | Field::Check | Field::Measure)
            && !fact_ids.is_empty()
        {
            clean = without_echo(body, &fact_ids, sources);
            clean.as_ref()
        } else {
            body
        };
        if !body.chars().any(char::is_alphanumeric)
            || body.starts_with("[cite ")
                && body
                    .split_once(']')
                    .is_some_and(|(_, s)| !s.chars().any(char::is_alphanumeric))
        {
            return Err(Rejection::Empty);
        }
        let rule = fields.iter().find(|(k, _)| *k == Field::Rule).filter(|_| field == Field::Now)
            .map(|(_, rule)| rule.as_str());
        let separated = rule.and_then(|rule| separate_policy(p, body, rule, sources));
        let (claim, body) = match &separated {
            Some((claim, shown)) => (claim.trim(), shown.as_str()),
            None => (rule.and_then(|rule| implementation_clause(p, body, rule, sources)).unwrap_or(body), body),
        };
        if let Err(reason) = check_fact(p, field, claim, sources, &rule_ids) {
            if reason != Rejection::Calculation || !complete || field != Field::Now || !goals.change || goals.measure {
                return Err(reason);
            }
            let trace = verified_helper_current(p, source, &fields, es).ok_or(reason)?;
            fact_ids = citation_indices(claim, sources.len());
            computed = true;
            output.push(trace);
            continue;
        }
        if field == Field::Now {
            fact_ids = citation_indices(claim, sources.len());
        } else if field == Field::Rule {
            rule_ids = citation_indices(body, sources.len());
            fact_ids.extend_from_slice(&rule_ids);
            if complete {
                if let Some(quoted) = original_rule(p, body, &rule_ids) {
                    output.push(format!("**{}** {quoted}", field.label(es)));
                    continue;
                }
            }
        }
        if matches!(field, Field::Now | Field::Check) {
            if complete && field == Field::Check
                && super::arithmetic::covers_inputs(source, body) == Some(false)
            {
                return Err(Rejection::Shape);
            }
            // Evaluate the same change shown to the reader, without an
            // optional repetition of the already validated fact citations.
            let cleaned = change.filter(|_| field == Field::Check)
                .map(|fix| without_echo(fix.trim(), &fact_ids, sources));
            let proposal = cleaned.as_deref();
            let changed = proposal.and_then(|fix| {
                if source["array_cases"].is_array() {
                    return super::arithmetic::proposed_array(source, fix);
                }
                let def = dependency(p, source)?;
                super::arithmetic::helper_change(&p.evidence, source, def, fix, Some(body))
            });
            let valid = match changed {
                Some(ref caller) => super::arithmetic::check_list(caller, body, None),
                None => super::arithmetic::check_list(source, body, proposal),
            };
            if valid == Some(false) {
                if !complete || field != Field::Now || !goals.change || goals.measure {
                    return Err(Rejection::Calculation);
                }
                if let Some(trace) = verified_helper_current(p, source, &fields, es) {
                    computed = true;
                    output.push(trace);
                    continue;
                }
                let trace = verified_current(p, &fields, body).ok_or(Rejection::Calculation)?;
                let label = if es { "Cálculo local del código actual" } else { "Local calculation of current code" };
                computed = true;
                output.push(format!("**{label}** {trace}"));
                continue;
            }
            if complete && valid == Some(true) && field == Field::Check {
                if let Some(rows) = changed.as_ref().and_then(|s| s["array_cases"].as_array()) {
                    if body.matches('[').count() == rows.len()
                        && rows.iter().all(|r| r["input"] == r["input_after"])
                        && source["array_cases"].as_array().is_some_and(|original| original.iter()
                            .any(|r| r["input"] != r["input_after"]))
                        && !["unchanged", "intact"].iter().any(|w| body.contains(w))
                    {
                        let after = if es { "Con el cambio la entrada queda intacta." }
                            else { "The proposed change leaves the input unchanged." };
                        output.push(format!("**{}** {body}  \n{after}", field.label(es)));
                        continue;
                    }
                }
            }
        }
        let sep = if body.starts_with("```") || body.starts_with("~~~") {
            "\n"
        } else {
            " "
        };
        output.push(format!("**{}**{sep}{body}", field.label(es)));
        if complete && field == Field::Measure {
            contracts::check_population(p, body)?;
            if let Some(hint) = super::measurement::window_label(p, body, es) {
                output.push(hint);
            }
            if let Some(alias) = super::measurement::clarify(p, body, es) {
                output.push(alias);
            }
        }
        if complete && field == Field::Now {
            if let Some(trace) = local_trace(p, es, body) {
                output.push(trace);
            }
        }
    }
    Ok(Rendered { text: output.join("\n\n"), local_trace: computed })
}

#[cfg(test)]
mod tests {
    use super::super::compact;
    use super::*;
    use serde_json::json;

    #[test]
    fn a_clause_may_say_which_part_of_the_note_the_code_lacks() {
        let es = "Cada caja pesa doce kilos. El palé suma veinte kilos, una sola vez por envío.";
        let en = "Each box weighs twelve kilos. The pallet adds twenty kilos, once per shipment.";
        for (clause, note) in [
            (", sin sumar el palé único de veinte kilos requerido ", es),
            (" sin incluir los veinte kilos del palé ", es),
            (" without adding the single pallet of twenty kilos ", en),
        ] {
            assert!(restates_rule(clause, note), "{clause}");
        }
        for (clause, note) in [
            // Another amount, an unrelated claim, a result, or no omission.
            (" sin sumar el palé único de treinta kilos ", es),
            (" sin sumar el seguro del palé ", es),
            (" sin sumar los 20 kilos del palé: 32 ", es),
            (" el palé de veinte kilos por envío ", es),
            // "Once" is eleven here and nothing says it happens one time.
            (" sin sumar la caja única de once kilos ", "Cada caja pesa once kilos."),
        ] {
            assert!(!restates_rule(clause, note), "{clause}");
        }
    }

    #[test]
    fn localized_keys_work_inline_and_leave_code_intact() {
        for label in ["Medición", "medicion", "MEDICIÓN"] {
            assert_eq!(Field::parse(label), Some(Field::Measure));
        }
        let raw = "Hoy: `x. Cambio: z` [cite 1] Regla: Suma [cite 2] Solución: resta. Verificación: 2.";
        let fields = field_lines(raw);
        assert_eq!(fields[0], "Hoy: `x. Cambio: z` [cite 1]");
        assert_eq!(fields.iter().map(|line| Field::parse(line.split_once(':').unwrap().0).unwrap())
            .collect::<Vec<_>>(), Field::layout(&flash_code::Objectives::default(), true));
    }

    #[test]
    fn each_contract_round_trips_without_repeated_fields() {
        for (change, measure, count) in [(true, false, 3), (false, true, 3), (true, true, 5)] {
            let goals = flash_code::Objectives { change, measure, ..Default::default() };
            for rule in [true, false] {
                let fields = Field::layout(&goals, rule);
                assert_eq!(fields.len(), count + usize::from(rule));
                for (i, &field) in fields.iter().enumerate() {
                    assert_eq!(Field::parse(field.key()), Some(field));
                    assert!(!fields[..i].contains(&field));
                }
            }
        }
    }

    #[test]
    fn distinct_numeric_examples_remain_cited_and_unambiguous() {
        let p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Correct the function.",
            "guide":{"named_code":[1]},
            "sources":[{"kind":"git","cite":1,"text":"function total(n){return n-1;}","file":{"path":"total.js"}},
            {"kind":"obsidian","cite":2,"text":"Double the amount."}]}),
        };
        let raw = "NOW: `3` → `2` [cite 1]\nNOW: `5` → `4` [cite 1]\nRULE: Double [cite 2]\nFIX: `return 2*n;`\nCHECK: `3` → `6`\nCHECK: `5` → `10`";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let answer = show(raw).unwrap();
        let es = raw.replace("NOW:", "Actual:").replace("RULE:", "Regla:")
            .replace("FIX:", "Solución:").replace("CHECK:", "Verificación:");
        assert_eq!(show(&es).unwrap(), answer);
        assert!(show(&es.replace("[cite 2]", "[cite 1]")).is_err());
        assert_eq!(answer.matches("[cite 1]").count(), 2);
        assert!(answer.contains("`5` → `10`"));
        for sep in [" ", "\n"] {
            let caption = format!("{raw}{sep}Prueba: repetir con el mismo valor.");
            assert!(show(&caption).unwrap().contains("repetir con el mismo valor"));
            assert!(show(&format!("{caption} [cite 99]")).is_err());
            assert!(show(&format!("{raw}{sep}Prueba: `5` → `11`")).is_err());
            assert!(show(&format!("{raw}{sep}CHECK: repeat")).is_err());
        }
        assert!(show(&raw.replace("CHECK: `5`", "CHECK: `3`")).is_err());
        assert!(show(&raw.replace("`4` [cite 1]", "`4`")).is_err());
        assert!(show(&raw.replace("`4` [cite 1]", "`4` [cite 2]")).is_err());
        assert!(show(&raw.replace("CHECK: `3`", "CHECK: text")).is_err());
        assert!(show(&raw.replace("RULE:", "RULE: More [cite 2]\nRULE:")).is_err());
    }

    #[test]
    fn interleaved_examples_keep_distinct_inputs_and_matching_policy() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Correct total for 4 and 9.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function total(n){return n+1;}","file":{"path":"total.js"}},
            {"kind":"obsidian","cite":2,"text":"Triple each quantity."},
            {"kind":"obsidian","cite":3,"text":"Catalog updated weekly."}]}),
        };
        compact::prepare(&mut p);
        let rows = [
            "NOW: `4` → `5` [cite 1]", "NOW: `9` → `10` [cite 1]",
            "RULE: Triple [cite 2]", "FIX: `return n*3;`",
            "CHECK: `4` → `12`", "CHECK: `9` → `27`",
        ];
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let normal = show(&rows.join("\n")).unwrap();
        let mixed = [0,4,1,5,2,3].map(|i| rows[i]).join("\n");
        assert_eq!(show(&mixed).unwrap(), normal);
        assert!(show(&mixed.replace("cite 2", "cite 3")).is_err());
        assert!(show(&mixed.replace("`27`", "`28`")).is_err());
        assert!(show(&mixed.replace(rows[5], rows[4])).is_err());
        assert!(show(&mixed.replace(rows[5], "")).is_err());
    }

    #[test]
    fn patches_are_detected_across_fields_but_not_in_examples() {
        assert!(contains_patch("NOW: read [cite 1]. FIX: `return x;` CHECK: repeat"));
        assert!(!contains_patch("NOW: `return x;` [cite 1]. CHECK: verify output"));
        assert!(!contains_patch("Use the input `text. FIX: return x;` in a test."));
    }

    #[test]
    fn explicit_scalar_repair_needs_a_change_or_an_explanation() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Correct slope for 3 and 7.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function slope(k){return k-2;}","file":{"path":"slope.js"}},
            {"kind":"obsidian","cite":2,"text":"Add two steps."}]}),
        };
        compact::prepare(&mut p);
        for fix in ["`return k - 2;`.", "`function slope(k){return k-2;}`"] {
            assert_eq!(contracts::check_change(&p, fix), Err(Rejection::Constraint));
        }
        for fix in ["`return k + 2;`", "Already valid: `return k-2;`",
                    "Replace `return k-2;` with `return k+2;`.", "`function other(k){return k-2;}`"] {
            assert!(contracts::check_change(&p, fix).is_ok(), "{fix}");
        }
        p.evidence["question"] = json!("Fix slope if needed.");
        assert!(contracts::check_change(&p, "`return k-2;`").is_ok());
    }

    #[test]
    fn prose_proposals_need_complete_verified_calls_before_and_after() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":"Correct pace for 3 and 8 units and verify both.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function pace(n){return n+2;}","file":{"path":"pace.js"}},
            {"kind":"obsidian","cite":2,"text":"Each unit adds two."}]}),
        };
        compact::prepare(&mut p);
        let answer = "pace(3) returns 5 and pace(8) returns 10 [cite 1]. Each unit adds two [cite 2].\nSuggestion: return n*2;\npace(3): 6\npace(8): 16";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let rendered = show(answer).unwrap();
        assert!(rendered.contains("`return n*2;`") && rendered.contains("`pace(8)` → `16`"));
        let spanish = answer.replace("returns", "da").replace(" and ", " y ")
            .replace("Suggestion:", "[cite 1] [cite 2]\nRecomendación:");
        assert_eq!(show(&spanish).unwrap(), rendered);
        for bad in [
            answer.replace("returns 10", "returns 12"), answer.replace("8): 16", "8): 14"),
            answer.replace("n*2", "n*3"), answer.replace("n*2", "run(n)"),
            answer.replace("[cite 2]", "[cite 1]"), answer.replace("pace(8): 16", ""),
            answer.replace("pace(8): 16", "pace(3): 6"), answer.replace("pace(8):", "cost(8):"),
            format!("{answer}\npace(9): 99"),
        ] {
            assert!(show(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_local_repair_is_cited_once_and_does_not_replace_a_failing_test() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix the gain for 4 and 12 samples and verify the outputs.",
                "guide":{"named_code":[1],"check_policy":[2]},
                "sources":[
                    {"kind":"git","cite":1,"text":"function gain(x){return x*0.25+1;}","file":{"path":"gain.js"}},
                    {"kind":"obsidian","cite":2,"text":"The output is half of the number of samples plus one."}
                ]}),
        };
        compact::prepare(&mut p);
        let raw = "NOW: `4` → `1`, `12` → `4` [cite 1]\nRULE: Half the sample count plus one [cite 2]\nFIX: `return x*0.5+1;`\nCHECK: `4` → `3`, `12` → `7`";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let text = show(raw).unwrap();
        assert!(text.contains("`gain(4)` → `2`"));
        assert_eq!(text.matches("gain(12)").count(), 1);
        assert_eq!(citation_indices(&text, 2), vec![1, 2]);
        assert!(show(&raw.replace("`7`", "`8`")).is_err());
        assert!(show(&raw.replace("[cite 1]", "[cite 2]")).is_err());
        assert!(compact::render(&p, raw, Some("MAX_TOKENS")).is_err());
    }

    #[test]
    fn unlabeled_checks_need_a_complete_ordered_proof() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix the offset for 3 and 9 samples and verify both outputs.",
                "guide":{"named_code":[1],"check_policy":[2]},
                "sources":[
                    {"kind":"git","cite":1,"text":"function offset(x){return x+1;}","file":{"path":"offset.js"}},
                    {"kind":"obsidian","cite":2,"text":"Subtract two."}
                ]}),
        };
        compact::prepare(&mut p);
        let raw = "NOW: `return x+1;` [cite 1]\nRULE: Subtract two [cite 2]\nFIX: `return x-2;`\n";
        let show = |s: &str| compact::render(&p, &format!("{raw}{s}"), Some("STOP"));
        let pairs = "`3` → `1`\n`9` → `7`";
        assert_eq!(show(pairs).unwrap(), show(&format!("CHECK: {pairs}")).unwrap());
        for invalid in ["`3` → `1`", "`3` → `1`\n`9` → `8`", "`9` → `7`\n`3` → `1`",
            "`3` → `1`\n`3` → `1`", "`3` → `1`\n`9` → `7` extra"] {
            assert!(show(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn quoted_rules_keep_the_selected_source_and_language() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"¿Qué se pide para el informe?",
                "guide":{"check_policy":[1]},
                "sources":[{"kind":"obsidian","cite":1,"text":"# Informe\n\nLa tabla del informe conserva todos los valores de la semana."}]}),
        };
        let foreign = "The report must include all records for the week in the table [cite 1]";
        assert!(original_rule(&p, foreign, &[1]).unwrap().starts_with("«La tabla"));
        assert!(original_rule(&p, foreign, &[2]).is_none());
        assert!(original_rule(&p, "El informe incluye todos los valores de la semana en la tabla [cite 1]", &[1]).is_none());
        p.evidence["sources"][0]["text"] = json!("La tabla incluye todos los valores [cite 9].");
        assert!(original_rule(&p, foreign, &[1]).is_none());
    }

    #[test]
    fn named_examples_can_repeat_fields_but_not_inputs_or_symbols() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix charge for 2 and 4 cases.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function charge(x){return x*3;}","file":{"path":"charge.js"}},
            {"kind":"obsidian","cite":2,"text":"Bill at twice the count."}]}),
        };
        compact::prepare(&mut p);
        assert!(p.instructions.contains("exact current expression [cite N]"));
        assert!(p.instructions.contains("FIX: exact replacement"));
        assert!(p.instructions.contains("Include unchanged results"));
        assert!(p.instructions.contains("exact bounds [cite M]"));
        assert!(!p.instructions.contains("substitute inputs"));
        let raw = "NOW: `charge(2)` → `6` [cite 1]\nNOW: `charge(4)` → `12` [cite 1]\nRULE: Double [cite 2]\nFIX: `return 2*x;`\nCHECK: `charge(2)` → `4`\nCHECK: `charge(4)` → `8`";
        let show = |v: &str| compact::render(&p, v, Some("STOP"));
        assert!(show(raw).is_ok());
        assert!(show(&raw.replace("charge(4)", "other(4)")).is_err());
        assert!(show(&raw.replace("charge(4)", "2")).is_err());
        assert!(show(&raw.replace("`12` [cite 1]", "`12`")).is_err());
        assert_eq!(show(&raw.replace("`8`", "`9`")), Err(Rejection::Calculation));
        let flat = raw.replace("\nCHECK: `charge(4)`", ", `4`");
        assert_eq!(show(&flat.replace("`8`", "`9`")), Err(Rejection::Calculation));
    }

    #[test]
    fn distinguishes_a_location_from_a_quote_of_the_change() {
        let sources = [json!({"kind":"git","text":"function cost(x){return x;}"}),
                       json!({"kind":"obsidian","text":"Use `return x + 1;`."})];
        let keep = |s: &str| without_echo(s, &[1, 2], &sources).into_owned();
        assert_eq!(keep("Replace with `return x+2;` [cite 1, 2]."), "Replace with `return x+2;`");
        assert_eq!(keep("The note says `return x + 1;` [cite 2]."), "The note says `return x + 1;`");
        let bad = "The note says `return x` [cite 2].";
        assert_eq!(keep(bad), bad);
    }

    #[test]
    fn grounded_omissions_keep_both_citations_without_authorizing_the_patch() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":"Fix charge for 2 and 4 cases.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function charge(n){return n;}","file":{"path":"fee.js"}},
            {"kind":"obsidian","cite":2,"text":"Each bill includes a fixed fee of five units."},
            {"kind":"obsidian","cite":3,"text":"Draft: lower the fee."}]}),
        };
        compact::prepare(&mut p);
        let raw = "NOW: Copies n [cite 1]. Omits the fixed fee of five units [cite 2].\nRULE: Add a fixed fee of five units [cite 2].\nFIX: `return n+5;`\nCHECK: `2` → `7`, `4` → `9`";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        assert!(show(raw).unwrap().contains("Omits the fixed fee of five units [cite 2]"));
        for bad in [
            raw.replacen("five", "ten", 1),
            raw.replacen("cite 2", "cite 3", 1),
            raw.replace("Omits", "Returns"),
            raw.replace(" [cite 1]", ""),
            raw.replace("FIX: ", "FIX: The note specifies `return n+5;` [cite 2]. "),
        ] {
            assert!(show(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn comparison_needs_separate_implementation_and_confirmed_policy_citations() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":"Fix bill for 2 and 4 cases.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function bill(n){return n;}","file":{"path":"bill.js"}},
            {"kind":"obsidian","cite":2,"text":"Double the amount."},
            {"kind":"obsidian","cite":3,"text":"Draft: triple the amount."}]}),
        };
        compact::prepare(&mut p);
        let raw = "NOW: Copies n [cite 1] instead of doubling per rule [cite 2].\nRULE: Double [cite 2].\nFIX: `return 2*n;`\nCHECK: `2` → `4`, `4` → `8`";
        let show = |v: &str| compact::render(&p, v, Some("STOP"));
        assert!(show(raw).unwrap().contains("per rule [cite 2]"));
        assert!(show(&raw.replace("instead of doubling per rule","en vez de duplicar según la regla")).is_ok());
        assert!(show(&raw.replace("[cite 1] ", "")).is_err());
        assert!(show(&raw.replace("rule [cite 2]", "rule [cite 3]")).is_err());
        assert!(show(&raw.replace("cite 2","cite 3")).is_err());
        assert!(show(&raw.replace(" [cite 1] instead of", " instead of")).is_err());
        assert!(show(&raw.replace("instead of doubling per rule", "and copies n")).is_err());
    }

    #[test]
    fn named_nested_helper_preserves_current_results_even_when_the_model_omits_them() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":"Calculate fee for 1 and 5 items. Correct fee without changing price.",
            "guide":{"named_code":[2,1],"check_calls":[[1,2]]},
            "sources":[{"kind":"git","cite":1,"text":"function fee(k){return Math.max(0,price(k)-4);}","file":{"path":"fee.js"}},
            {"kind":"git","cite":2,"text":"function price(x){return 6*x;}","file":{"path":"price.js"}}]}),
        };
        let original = p.evidence.clone();
        compact::prepare(&mut p);
        assert!(p.instructions.contains("NOW:"));
        assert!(p.instructions.contains("Client shows checked values"));
        assert!(p.instructions.contains("citing caller and helper together"));
        assert!(!p.instructions.contains("substitute inputs"));
        let mut partial = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None,
            instructions: String::new(), evidence: p.evidence.clone(),
        };
        partial.evidence["sources"][1]["input_series"].as_array_mut().unwrap().pop();
        assert!(!displays_helper_trace(&partial));
        let answer = "NOW: Subtracts credits after pricing [cite 1, 2].\nFIX: Deduct the allowance before pricing.\nCHECK: `1` → `0`, `5` → `6`";
        let shown = compact::render(&p, answer, Some("STOP")).unwrap();
        assert!(shown.contains("`fee(1)` = `2`") && shown.contains("`fee(5)` = `26`"));
        assert!(shown.contains("[cite 1, 2]"));
        let prose = "Discount the count before pricing [cite 1, 2].\nUse `return Math.max(0,price(k-4));`. For 1 expect 0, for 5 expect 6.";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let keyed = answer.replace("Deduct the allowance before pricing.", "`return Math.max(0,price(k-4));`");
        assert!(show(&keyed).is_ok());
        assert_eq!(show(&keyed.replace("`5` → `6`", "`5` → `26`")), Err(Rejection::Calculation));
        assert_eq!(show(&keyed.replace("price(k-4)", "price(k-3)")), Err(Rejection::Calculation));
        assert!(show(&keyed.replace(", `5` → `6`", "")).is_err());
        assert!(show(&keyed.replace("[cite 1, 2]", "[cite 2]")).is_err());
        let recovered = show(prose).unwrap();
        assert!(recovered.contains("`fee(5)` = `26`") && recovered.contains(prose));
        assert!(show(&prose.replace("1, 2", "1")).is_err());
        assert!(show(&prose.replace("price(k-4)", "other(k-4)")).is_err());
        assert!(show(&prose.replace("price(k-4)", "price(k)-4")).is_err());
        assert!(show(&format!("NOW: {prose}")).is_err());
        for expr in ["Math.max(0,price(k))+unknown()", "price(k)+price(k)", "k>0?price(k):0",
            "other.price(k)", "price(k)/0", "Math.abs(price(k)"] {
            p.evidence = original.clone();
            p.evidence["sources"][0]["text"] = json!(format!("function fee(k){{return {expr};}}"));
            compact::prepare(&mut p);
            assert!(contracts::entry(&p).is_none(), "{expr}");
        }
    }

    #[test]
    fn regression_in_prose_requires_separate_facts_and_a_concrete_check() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":"Avoid mutating the input of head. Write a regression test.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function head(xs:string[]){return xs.shift();}","file":{"path":"head.ts"}},
            {"kind":"obsidian","cite":2,"text":"Preserve every element."}]}),
        };
        compact::prepare(&mut p);
        let response = "The call removes the first item [cite 1].\nKeep all elements [cite 2].\nTest: read `xs[0]` and expect `'A'` with `['A']` intact.";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        assert!(show(response).is_ok());
        assert!(show(&response.replace("cite 2", "cite 1")).is_err());
        assert!(show(&response.replace("Test:", "FIX:")).is_err());
        assert!(show(response.split("Test:").next().unwrap()).is_err());
        assert!(show(&response.replace("`xs[0]`", "it")).is_err());
    }

    #[test]
    fn caller_and_helper_share_only_a_locally_proven_trace() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix cost for 2, 4 and 7 units.",
            "guide":{"named_code":[1],"check_calls":[[1,2]]},
            "sources":[{"kind":"git","cite":1,"text":"function cost(k) {return scale(k+1);}","file":{"path":"cost.js"}},
            {"kind":"git","cite":2,"text":"function scale(x){return x*4;}","file":{"path":"scale.js"}}]}),
        };
        compact::prepare(&mut p);
        let text="Returns a scaled amount [cite 1].\nFIX: Change multiplier.\nCHECK: Verify each amount.";
        let output = compact::render(&p, text, Some("STOP")).unwrap();
        assert!(output.contains("`cost(4)` → `scale(5)` → `20`"));
        assert_eq!(citation_indices(&output, 2), vec![1, 2]);
        assert!(compact::render(&p, &text.replace("cite 1", "cite 2"), Some("STOP")).is_err());
        p.evidence["guide"]["named_code"] = json!([2, 1]);
        assert_eq!(compact::render(&p, text, Some("STOP")).unwrap(), output);
        p.evidence["guide"]["check_calls"] = json!([[2,1],[1,2]]);
        assert!(contracts::entry(&p).is_none());
        p.evidence["guide"]["check_calls"] = json!([]);
        assert!(local_trace(&p, false, "").is_none());
    }

    #[test]
    fn helper_outputs_and_final_returns_do_not_share_a_result_after_arithmetic() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix charge for 2, 4 and 7 units, keeping scale.",
            "guide":{"named_code":[1,2],"check_calls":[[1,2]]},
            "sources":[{"kind":"git","cite":1,"text":"function charge(k){return scale(k+1)*3-1;}","file":{"path":"charge.js"}},
            {"kind":"git","cite":2,"text":"function scale(x){return x*4;}","file":{"path":"scale.js"}}]}),
        };
        let original = p.evidence.clone();
        compact::prepare(&mut p);
        let trace = local_trace(&p, false, "").unwrap();
        assert!(trace.contains("`scale(5)` = `20` → `charge(4)` = `59`"));
        for expr in ["scale(k)+other()", "scale(k)/0", "scale(k)/7", "scale(k)++"] {
            p.evidence = original.clone();
            p.evidence["sources"][0]["text"] = json!(format!("function charge(k){{return {expr};}}"));
            compact::prepare(&mut p);
            assert!(contracts::entry(&p).is_none());
        }
    }

    #[test]
    fn spoken_inputs_do_not_disable_checks_on_proposed_examples() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Fix charge for five containers and none. Verify the change.",
                "guide":{"named_code":[1],"check_calls":[[1,2]],"check_policy":[3]},
                "sources":[
                    {"kind":"git","cite":1,"text":"function charge(k){return base(k)+4;}","file":{"path":"charge.js"}},
                    {"kind":"git","cite":2,"text":"function base(x){return x*6;}","file":{"path":"base.js"}},
                    {"kind":"obsidian","cite":3,"text":"Four extra credits per container."}]}),
        };
        compact::prepare(&mut p);
        let source = &p.evidence["sources"][0];
        let helper = dependency(&p, source).unwrap();
        let change = "`function charge(k){return base(k)+4*k;}`";
        let check = |body| {
            let proposed = super::super::arithmetic::helper_change(
                &p.evidence, source, helper, change, Some(body),
            )?;
            super::super::arithmetic::check_list(&proposed, body, None)
        };
        assert_eq!(check("`5` → `50`, `0` → `0`"), Some(true));
        assert_eq!(check("`5` → `34`, `0` → `0`"), Some(false));
        assert_eq!(check("`5` → `50`, `0` → `1`"), Some(false));
        assert_eq!(check("Possibly five"), None);
        assert!(source.get("input_series").is_none());
        assert!(local_trace(&p, false, "").is_none());
    }

    #[test]
    fn assertions_keep_their_own_source_and_reject_swaps() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Correct weave for [7,2] in one pass without mutating the input.",
            "guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":"function weave(xs:number[]) {return xs.reverse();}","file":{"path":"weave.ts"}},
            {"kind":"obsidian","cite":2,"text":"Approved: reverse a copy."},
            {"kind":"git","cite":3,"text":"function other() {return 1;}","file":{"path":"other.ts"}}]}),
        };
        compact::prepare(&mut p);
        let raw="NOW: Changes the original [cite 1].\nRULE: Copy first [cite 2].\nFIX: `return xs.toReversed();`\nCHECK: `[2,7]`; input intact.";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let answer = show(raw).unwrap();
        let reordered = raw.lines().rev().collect::<Vec<_>>().join("\n");
        assert_eq!(show(&reordered).unwrap(), answer);
        let goals = flash_code::design_objectives(&p).unwrap();
        assert!(render(&p, &reordered, false, &goals).is_err());
        assert!(show(&reordered.replace("CHECK:", "FIX:")).is_err());
        assert!(show(&reordered.replace("RULE:", "MEASURE:")).is_err());
        assert!(show(&reordered.replace("Copy first ", "")).is_err());
        assert!(show(&reordered.replace("cite 2", "cite 1")).is_err());
        assert_eq!(show(&raw.replace("\nRULE:", " RULE:")).unwrap(), answer);
        assert!(show(&raw.replace("\nRULE:", " RULE:").replace("cite 1", "cite 2")).is_err());
        assert_eq!(
            field_lines("`foo. FIX: text`\n```\nx. RULE: y\n```").len(),
            4
        );
        assert_eq!(show(raw.trim_start_matches("NOW: ")).unwrap(), answer);
        assert!(show("Intro [cite 2].\nFIX: Return a copy\nCHECK: ok [cite 1]").is_err());
        let simple = "NOW: `[2,7]` [cite 1].\nRULE: Copy [cite 2].\nFIX: `return xs.toReversed();`\nCHECK: `[2,7]`";
        assert!(show(simple).is_ok());
        let inline = simple.replace('\n', " ");
        assert_eq!(show(&inline), show(simple));
        let labeled = simple.lines().map(|line| {
            let (key, value) = line.split_once(':').unwrap();
            format!("`{}`:{value}", key.to_lowercase())
        }).collect::<Vec<_>>().join("\n");
        assert_eq!(show(&labeled), show(simple));
        assert!(show(&labeled.replace("cite 1", "cite 2")).is_err());
        assert_eq!(Field::parse("`CHECK"), None);
        let location = simple.replace("FIX: ", "FIX: In `weave.ts` [cite 1] use ");
        assert_eq!(show(&location), show(&location.replace("` [cite 1] use", "` use")));
        assert!(show(&location).is_ok());
        assert!(show(&location.replace("weave.ts", "other.ts")).is_err());
        assert!(show(&location.replace("` [cite 1] use", "` [cite 3] use")).is_err());
        let repeated = simple.replace(";`", ";` [cite 1]") + " [cite 1, 2].";
        assert_eq!(show(&repeated), show(simple));
        assert!(show(&format!("{simple} [cite 3]")).is_err());
        assert!(show(&format!("{simple} [cite 1] then change")).is_err());
        assert!(show(&repeated.replace("toReversed", "reverse")).is_err());
        let clause = simple.replace("FIX: ", "FIX: Following the rule [cite 2], use ");
        assert_eq!(show(&clause).unwrap(), show(&clause.replace(" [cite 2],", ",")).unwrap());
        assert!(show(&clause.replace(" [cite 2],", " [cite 3],")).is_err());
        assert!(show(&clause.replace("toReversed", "reverse")).is_err());
        let example = format!("{simple} (input preserved [cite 1]).");
        assert_eq!(show(&example).unwrap(), show(&example.replace(" [cite 1])", ")")).unwrap());
        assert!(show(&example.replace(" [cite 1])", " [cite 3])")).is_err());
        assert!(show(&example.replace(" [cite 1])", " [cite 99])")).is_err());
        assert_eq!(
            show(&simple.replacen("[2,7]", "[7,2]", 1)),
            Err(Rejection::Calculation)
        );
        assert_eq!(
            show(&simple.replace("CHECK: `[2,7]`", "CHECK: `[7,2]`")),
            Err(Rejection::Calculation)
        );
        assert_eq!(citation_indices(&answer, 3), vec![1, 2]);
        assert!(answer.contains("Current input mutation"));
        assert!(answer.contains("**Current**") && !answer.contains("NOW:"));
        assert_eq!(
            show(&raw.replace("cite 1", "cite 3")),
            Err(Rejection::Scope)
        );
        assert_eq!(
            show(
                &raw.replace("cite 1", "cite 2")
                    .replace("first [cite 2]", "first [cite 1]")
            ),
            Err(Rejection::WrongKind)
        );
        assert_eq!(
            show(&raw.replace("cite 2", "cite 1")),
            Err(Rejection::WrongKind)
        );
        assert_eq!(
            show(&raw.replace("toReversed", "reverse")),
            Err(Rejection::Constraint)
        );
        assert!(show(&raw.replace("CHECK:", "")).is_err());
        assert!(show(&raw.replace("cite 2", "cite 9")).is_err());
        assert!(show(&raw.replace(" [cite 1]", "")).is_err());
    }

    fn two_sources(question: &str, code: &str, note: &str) -> ProviderPrompt {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":question,"guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"text":code,"file":{"path":"src/unit.ts"}},
            {"kind":"obsidian","cite":2,"text":note},
            {"kind":"obsidian","cite":3,"text":"Draft: keep an empty delay for ten seconds."}]}),
        };
        compact::prepare(&mut p);
        p
    }

    #[test]
    fn the_selected_rule_can_explain_the_current_behavior_but_not_establish_it() {
        let p = two_sources("What does pause return for 0 and for no value? Explain the cause and propose a fix.",
            "function pause(ms?:number){return ms || 40;}",
            "# pause\n\nWithout a value the wait is forty seconds. Zero means no wait and must be kept.");
        let show = |now: &str| compact::render(&p, &format!(
            "NOW: {now}\nRULE: Zero means no wait and must be kept [cite 2].\nFIX: `return ms ?? 40;`\nCHECK: `pause(0)` → `0`, `pause(undefined)` → `40`"), Some("STOP"));
        for now in [
            "`pause(0)` → `40` [cite 1] since OR treats `0` as falsy [cite 1], ignoring the documented zero wait requirement [cite 2].",
            "`pause(0)` gives `40` [cite 1] since OR treats zero as falsy [cite 1]. Decision policy requires zero to mean no wait and be kept [cite 2].",
        ] {
            assert!(show(now).unwrap().contains(" [cite 2]"), "{now}");
        }
        // A shared reference on a cause keeps only the implementation it describes.
        let shared = show("`pause(undefined)` → `40` [cite 1] due to the default fallback [cite 1, 2].").unwrap();
        assert!(shared.contains("default fallback [cite 1]."));
        for bad in [
            // Results, code, new amounts or unrelated claims never rest on the rule.
            "`pause(0)` → `40` [cite 1, 2].",
            "Copies ms [cite 1]. The rule requires `return ms ?? 40` [cite 2].",
            "Copies ms [cite 1]. The rule requires a wait of ninety seconds [cite 2].",
            "Copies ms [cite 1], which lacks concurrency control [cite 2].",
            "Copies ms [cite 1]. The wait is kept [cite 2].",
            "Copies ms [cite 1], ignoring the documented zero wait requirement [cite 3].",
            "Copies ms, ignoring the documented zero wait requirement [cite 2].",
            "Copies ms and divides by 1000 [cite 1, 2].",
            "Copies ms [cite 1]. It returns nothing, ignoring the documented zero wait requirement [cite 2].",
        ] {
            assert!(show(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_empty_rule_label_is_replaced_by_the_selected_note() {
        let p = two_sources("¿Qué devuelve pausa con 0? Corrige el fallo.",
            "function pausa(ms?:number){return ms || 40;}",
            "# pausa\n\nCero significa sin espera y debe conservarse.");
        let show = |rule: &str| compact::render(&p, &format!(
            "NOW: `0` pasa a `40` [cite 1].\nRULE: {rule}\nFIX: `return ms ?? 40;`\nCHECK: `pausa(0)` → `0`"), Some("STOP")).unwrap();
        for empty in ["requirement [cite 2].", "documented requirement [cite 2] if any.", "requisito documentado [cite 2]"] {
            assert!(show(empty).contains("«Cero significa sin espera y debe conservarse.» [cite 2]"), "{empty}");
        }
        assert!(show("Conservar cero [cite 2].").contains("Conservar cero [cite 2]"));
    }

    #[test]
    fn spanish_fields_are_explained_in_spanish_and_rules_are_spelled_out() {
        let code = "function pausa(ms?:number){return ms || 40;}";
        let es = two_sources("¿Qué devuelve pausa con 0? Corrige el fallo.", code, "Cero se conserva.");
        assert!(es.instructions.trim_end().ends_with("Redacta en español las explicaciones de cada campo."));
        let en = two_sources("What does pausa return for 0? Fix the bug.", code, "Zero is kept.");
        assert!(!en.instructions.contains("Redacta"));
        for p in [es, en] {
            assert!(p.instructions.contains("RULE: if a note applies, what it requires in full"));
            assert!(p.instructions.contains("Never cite a note in NOW."));
        }
    }

    fn both_ends(question: &str) -> ProviderPrompt {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design), lookup: None, instructions: String::new(),
            evidence: json!({"question":question,"guide":{"named_code":[1,2],"check_calls":[[2,1]],"check_policy":[3]},
            "sources":[{"kind":"git","cite":1,"text":"function crateCount(jars:number){return Math.ceil(jars/8);}","file":{"path":"a.ts"}},
            {"kind":"git","cite":2,"text":"function packMinutes(jars:number){return crateCount(jars) * 5;}","file":{"path":"b.ts"}},
            {"kind":"obsidian","cite":3,"text":"Each crate takes five minutes. Setup adds two minutes once."}]}),
        };
        compact::prepare(&mut p);
        p
    }

    #[test]
    fn a_change_limited_to_the_caller_uses_its_keyed_answer_and_local_trace() {
        for q in ["What does crateCount return and what does packMinutes give for 9 and 21 jars? Fix only the caller.",
                  "¿Qué calcula crateCount y qué da packMinutes para 9 y 21 botes? Cambia solo la función que llama.",
                  "What do crateCount and packMinutes give for 9 and 21? Fix packMinutes without changing crateCount."] {
            let p = both_ends(q);
            assert!(p.evidence["guide"]["current_calls"].is_null(), "{q}");
            assert_eq!(entry(&p).unwrap()["cite"], 2);
            assert!(p.instructions.contains("NOW:") && p.instructions.contains("Client shows checked values"));
        }
        for q in ["What do crateCount and packMinutes give for 9 and 21? Fix only crateCount.",
                  "What do crateCount and packMinutes give for 9 and 21? Fix crateCount without changing packMinutes.",
                  "What do crateCount and packMinutes give for 9 and 21? How would you fix it?"] {
            assert!(both_ends(q).evidence["guide"]["current_calls"].is_array(), "{q}");
        }
    }

    #[test]
    fn wrong_current_values_give_way_to_the_local_trace_only_when_the_change_checks_out() {
        let p = both_ends("What does crateCount return and what does packMinutes give for 9 and 21 jars? Fix only the caller.");
        let raw = "NOW: `crateCount(9)` → `2` (cause: `crateCount(9)` [cite 1]); `packMinutes(9)` → `25` (cause: `packMinutes(9)` [cite 2]); `crateCount(21)` → `3` [cite 1]; `packMinutes(21)` → `40` [cite 2].\nRULE: Each crate takes five minutes and setup adds two once [cite 3].\nFIX: `function packMinutes(jars:number){return crateCount(jars) * 5 + 2;}`\nCHECK: `packMinutes(9)` → `12`; `packMinutes(21)` → `17`.";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
        let text = show(raw).unwrap();
        assert!(!text.contains("25") && !text.contains("40"), "{text}");
        assert!(text.contains("`packMinutes(9)` → `crateCount(9)` = `2` → `packMinutes(9)` = `10`"), "{text}");
        assert!(text.contains("[cite 2, 1]") && text.contains("[cite 3]"));
        // Correct values stay in the model's own words.
        assert!(show(&raw.replace("`25`", "`10`").replace("`40`", "`15`")).unwrap().contains("cause"));
        for bad in [raw.replace("→ `12`", "→ `13`"), raw.replace("* 5 + 2", "* 5 + 3"),
            raw.replace("CHECK: `packMinutes(9)` → `12`; `packMinutes(21)` → `17`.", "CHECK: both rise by two."),
            raw.replace("[cite 2]", "[cite 3]")] {
            assert!(show(&bad).is_err(), "{bad}");
        }
    }
}
