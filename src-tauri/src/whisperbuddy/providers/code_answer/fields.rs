//! Compact typed lines keep references on the facts they support. Values
//! inside code never become references. The client owns the visible labels.
use super::super::citation_indices;
use super::{
    contracts, flash_code, imports_only, language, Mode, ProviderPrompt, Rejection, Value,
};

fn active(p: &ProviderPrompt) -> bool {
    p.flash_mode == Some(Mode::Design)
        && !flash_code::test_plan(p)
        && contracts::entry(p).is_some_and(|s| s["text"].as_str().is_some_and(|t| !imports_only(t)))
}

// Only enforce the named policy when both its selection and the scope of
// the local trace are unambiguous. Other notes may be incidental matches.
fn requires_policy(p: &ProviderPrompt) -> bool {
    if !active(p)
        || p.evidence.get("prior_exchange").is_some()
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
        || (contracts::entry(p).is_some_and(|src| src["array_cases"].is_array())
            && flash_code::single_edit(p))
}

pub(super) fn instruct(p: &mut ProviderPrompt, displays_trace: bool) {
    if !active(p) {
        return;
    }
    let metric = flash_code::measurement(p);
    if metric {
        if let Some(window) = super::measurement::period(p) {
            p.evidence["calendar_hint"] = window;
        }
    }
    let source = contracts::entry(p).unwrap();
    let arrays = source["array_cases"].is_array();
    let collection = arrays || source["text"].as_str().is_some_and(|s| s.contains("[]"));
    let helpers = p.evidence["guide"]["check_calls"].is_array();
    let layout = Field::layout(metric, super::has_notes(p));
    let mut format = String::from("Exact keys, one line each. Use each key once. ");
    if arrays {
        format.push_str("array_cases describes current behavior only. ");
    }
    if collection {
        format.push_str("Separate return values from input mutations. ");
    }
    if displays_trace {
        format.push_str("The client displays locally checked results. Add any missing outputs. ");
    }
    for field in layout {
        format.push_str(field.key());
        format.push_str(": ");
        let directive = match field {
            Field::Now => {
                let content = if metric {
                    "current formula"
                } else if displays_trace {
                    "current operation and cause"
                } else {
                    "every `input` → `actual result` and cause"
                };
                format.push_str(content);
                if helpers {
                    " citing caller and helper together. "
                } else {
                    " citing Git. "
                }
            }
            Field::Rule => "only the applicable requirement in words citing notes, if applicable. ",
            Field::Fix => "exact logic, preserving unrelated behavior and types. ",
            Field::Check => "pair each `input` → `new result` in question order, label extras separately. ",
            Field::Measure => "time filter, population, complete calculation in target units, empty case. ",
            Field::Gap => "actual value or unknown. Never invent field names. ",
        };
        format.push_str(directive);
    }
    format.push_str(if layout.contains(&Field::Rule) {
        "Cite Git only in NOW and notes only in RULE. "
    } else {
        "Cite Git only in NOW. "
    });
    p.instructions.push_str(&format);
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
    fn layout(metric: bool, rule: bool) -> &'static [Self] {
        use Field::*;
        match (metric, rule) {
            (false, false) => &[Now, Fix, Check],
            (false, true) => &[Now, Rule, Fix, Check],
            (true, false) => &[Now, Measure, Gap],
            (true, true) => &[Now, Rule, Measure, Gap],
        }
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
    if matches!(after, "" | ".") {
        return Cow::Borrowed(before.trim_end());
    }
    // A reference attached to an exact quoted path can describe the
    // location of a proposed edit. Require the same numbered Git excerpt
    // on the current behavior, never a similar name or a new source.
    let path_ref = matches!(ids.as_slice(), [id] if sources[*id - 1]["kind"] == "git"
        && sources[*id - 1]["file"]["path"].as_str().is_some_and(|path|
            !path.is_empty() && before.ends_with(&format!("`{path}`"))));
    if after.starts_with(". ") || after.starts_with(".\n") || (path_ref && after.starts_with(' ')) {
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
    if sources.get(*id - 1)?["kind"] != "obsidian"
        || p.evidence["guide"]["check_policy"].as_array()?.as_slice() != [*id]
    {
        return None;
    }
    let end = body.trim_end_matches('.').strip_suffix(&format!(" [cite {id}]"))?;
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
    if implementation {
        let root = &contracts::entry(p).ok_or(Rejection::Scope)?["cite"];
        if !ids.iter().any(|n| root == *n) || super::wrong_symbol(body, sources, &ids) {
            return Err(Rejection::Scope);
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
        if super::arithmetic::check_list(source, current, None) != Some(true) {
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
    let rows = source["input_series"].as_array()?;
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
    let calls = def["input_series"].as_array()?;
    if def["kind"] != "git" || def["cite"] != helper || calls.len() != rows.len() || rows.is_empty()
    {
        return None;
    }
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
    let [edge] = guide["check_calls"].as_array()?.as_slice() else { return None };
    let root = contracts::entry(p)?["cite"].as_u64()? as usize;
    let helper = usize::try_from(edge[1].as_u64()?).ok()?;
    let ids = citation_indices(text, sources.len());
    if !ids.contains(&root) || !ids.contains(&helper)
        || guide["check_policy"].as_array().is_some_and(|notes| {
            notes.iter().any(|id| !ids.iter().any(|n| id == *n))
        })
        || text.lines().any(|line| line.split_once(':').is_some_and(|(key,_)| Field::parse(key).is_some()))
    {
        return None;
    }
    let changed = super::arithmetic::helper_change(&p.evidence, root.checked_sub(1)?, helper.checked_sub(1)?, text)?;
    if super::arithmetic::check_list(&changed, text, None) == Some(false) {
        return None;
    }
    let trace = local_trace(p, es, text)?;
    Some(format!("{trace}\n\n{text}"))
}

pub(super) fn render(p: &ProviderPrompt, text: &str, complete: bool) -> Result<String, Rejection> {
    if !active(p) {
        return Ok(text.to_owned());
    }
    let sources = p.evidence["sources"].as_array().ok_or(Rejection::Shape)?;
    let es = language(p) == Some(whatlang::Lang::Spa);
    let metric = flash_code::measurement(p);
    let mut fields: Vec<(Field, String)> = Vec::new();
    let mut fence = None;
    for line in field_lines(text) {
        let trimmed = line.trim();
        if fence.is_none() {
            if let Some((field, body)) = trimmed
                .split_once(':')
                .and_then(|(label, b)| Some((Field::parse(label)?, b)))
            {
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
            fields.push((Field::Now, String::new()));
        }
        let (_, body) = fields.last_mut().ok_or(Rejection::Shape)?;
        body.push('\n');
        body.push_str(line);
    }
    if complete && !metric && matches!(fields.as_slice(), [(Field::Now, _)]) {
        if let Some(answer) = traced_proposal(p, text, es, sources) {
            return Ok(answer);
        }
    }
    // A cited result list can precede the labelled explanation of the
    // same function. Prove the whole list before joining the two facts.
    if let [(Field::Now, first), (Field::Now, _), ..] = fields.as_slice() {
        let root = contracts::entry(p).ok_or(Rejection::Scope)?;
        if super::arithmetic::check_list(root, first, None) == Some(true) {
            check_fact(p, Field::Now, first, sources, &[])?;
            check_fact(p, Field::Now, &fields[1].1, sources, &[])?;
            let (_, trace) = fields.remove(0);
            fields[0].1.push('\n');
            fields[0].1.push_str(&trace);
        }
    }
    if complete && !metric {
        group_examples(p, &mut fields, sources)?;
    }
    if complete && !metric && requires_policy(p) {
        if let [(Field::Now, now), (Field::Fix, fix), (Field::Check, check)] = fields.as_slice() {
            if let Some((rule, change)) = super::recovery::split_rule(p, now, fix, check) {
                fields[1].1 = change;
                fields.insert(1, (Field::Rule, rule));
            }
        }
    }
    let rule = requires_policy(p) || fields.iter().any(|(key, _)| *key == Field::Rule);
    let order = Field::layout(metric, rule);
    // A completed keyed answer has no positional semantics. Canonicalize
    // whole fields only, never individual claims or references. The exact
    // sequence check below still rejects duplicates and wrong schemas.
    if complete {
        fields.sort_by_key(|(key, _)| order.iter().position(|k| k == key));
    }
    if fields.is_empty()
        || (complete && fields.len() != order.len())
        || !order.starts_with(&fields.iter().map(|(key, _)| *key).collect::<Vec<_>>())
    {
        return Err(Rejection::Shape);
    }
    let mut output = Vec::new();
    let change = fields
        .iter()
        .find(|(key, _)| *key == Field::Fix)
        .map(|(_, body)| body.as_str());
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
        let claim = if field == Field::Now {
            fields.iter().find(|(k, _)| *k == Field::Rule)
                .and_then(|(_, rule)| implementation_clause(p, body, rule, sources))
                .unwrap_or(body)
        } else {
            body
        };
        check_fact(p, field, claim, sources, &rule_ids)?;
        if field == Field::Now {
            fact_ids = citation_indices(claim, sources.len());
        } else if field == Field::Rule {
            rule_ids = citation_indices(body, sources.len());
            fact_ids.extend_from_slice(&rule_ids);
        }
        if matches!(field, Field::Now | Field::Check) {
            let source = contracts::entry(p).ok_or(Rejection::Scope)?;
            let proposal = if field == Field::Check { change } else { None };
            if super::arithmetic::check_list(source, body, proposal) == Some(false) {
                return Err(Rejection::Calculation);
            }
        }
        let sep = if body.starts_with("```") || body.starts_with("~~~") {
            "\n"
        } else {
            " "
        };
        output.push(format!("**{}**{sep}{body}", field.label(es)));
        if complete && field == Field::Measure {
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
    Ok(output.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::super::compact;
    use super::*;
    use serde_json::json;

    #[test]
    fn localized_keys_work_inline_and_leave_code_intact() {
        for label in ["Medición", "medicion", "MEDICIÓN"] {
            assert_eq!(Field::parse(label), Some(Field::Measure));
        }
        let raw = "Hoy: `x. Cambio: z` [cite 1] Regla: Suma [cite 2] Solución: resta. Verificación: 2.";
        let fields = field_lines(raw);
        assert_eq!(fields[0], "Hoy: `x. Cambio: z` [cite 1]");
        assert_eq!(fields.iter().map(|line| Field::parse(line.split_once(':').unwrap().0).unwrap())
            .collect::<Vec<_>>(), Field::layout(false, true));
    }

    #[test]
    fn each_contract_round_trips_without_repeated_fields() {
        for metric in [true, false] {
            for rule in [true, false] {
                let fields = Field::layout(metric, rule);
                assert_eq!(fields.len(), if rule { 4 } else { 3 });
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
        assert!(show(&raw.replace("CHECK: `5`", "CHECK: `3`")).is_err());
        assert!(show(&raw.replace("`4` [cite 1]", "`4`")).is_err());
        assert!(show(&raw.replace("`4` [cite 1]", "`4` [cite 2]")).is_err());
        assert!(show(&raw.replace("CHECK: `3`", "CHECK: text")).is_err());
        assert!(show(&raw.replace("RULE:", "RULE: More [cite 2]\nRULE:")).is_err());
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
        let answer = "NOW: Subtracts credits after pricing [cite 1, 2].\nFIX: Deduct the allowance before pricing.\nCHECK: `1` → `0`, `5` → `6`";
        let shown = compact::render(&p, answer, Some("STOP")).unwrap();
        assert!(shown.contains("`fee(1)` = `2`") && shown.contains("`fee(5)` = `26`"));
        assert!(shown.contains("[cite 1, 2]"));
        let prose = "Discount the count before pricing [cite 1, 2].\nUse `return Math.max(0,price(k-4));`. For 1 expect 0, for 5 expect 6.";
        let show = |s: &str| compact::render(&p, s, Some("STOP"));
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
        assert!(render(&p, &reordered, false).is_err());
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
}
