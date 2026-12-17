//! Recover a complete, independently checkable proposal from prose.
//! Neither source nor model text is executed. Do not copy unverified
//! assertions into a fact field or infer new evidence from a bare number.
use super::super::super::{citation_indices, strip_proposal};
use super::super::{contracts, flash_code, ProviderPrompt};
use super::{
    arguments, call_label, collections, decimal_literal, declaration, eval, function, helper_call,
    identifier, input_rows, scale, transform, Value,
};

struct Example {
    input: String,
    old: String,
    new: String,
}

struct Proof {
    expr: String,
    examples: Vec<Example>,
    unchanged_input: bool,
}

pub(in crate::whisperbuddy::providers::code_answer) fn quoted_rule(src: &Value) -> Option<&str> {
    // Present the selected excerpt only as quoted data. Multiline or
    // formatted passages need ordinary attribution.
    let passage = src["text"].as_str()?.trim();
    let rule = if passage.starts_with('#') { passage.split_once('\n')?.1.trim() } else { passage };
    if rule.is_empty()
        || rule.len() > 350
        || rule.chars().any(char::is_control)
        || rule.contains("://")
        || rule.contains(['[', ']', '`', '<', '>', '\n', '*', '\\', '#', '|'])
    {
        return None;
    }
    Some(rule)
}

// A bad list of current values need not discard a sound replacement.
// Only replace a *whole* list, with no prose or other dependencies, after
// recomputing both expressions for exactly the requested inputs. Never
// derive the proposed implementation from expected outputs.
pub(in crate::whisperbuddy::providers::code_answer) fn corrected_trace(
    source: &Value,
    current: &str,
    fix: &str,
    check: &str,
) -> Option<String> {
    let rows = source["input_series"].as_array()?;
    let (name, args, old) = function(source)?;
    let [param] = args.as_slice() else { return None };
    let id = source["cite"].as_u64()? as usize;
    let (bare, ids) = explicit_refs(current, &[id])?;
    if ids != [id] || rows.len() < 2 || rows.len() > 6 {
        return None;
    }
    let expr = super::numeric_patch(source, fix)?;
    if compact(&expr) == compact(old) {
        return None;
    }
    let expected = super::asserted_inputs(source, check)?;
    let mut parts = bare.split('`');
    let mut trace = Vec::new();
    for (row, input) in rows.iter().zip(&expected) {
        let [n] = input.as_slice() else { return None };
        let call = call_label(name, input);
        let sep = parts.next()?.trim().trim_matches([',', ';', '.']).trim();
        if !matches!(sep, "" | "and" | "y" | "Git")
            || super::example_input(source, parts.next()?)? != *input
            || !matches!(parts.next()?.trim(), "→" | "->")
            || super::scalar_label(parts.next()?)?.real().is_none()
            || row["call"] != call
        {
            return None;
        }
        let value = super::parse(old, &[(*param, *n)], true)?;
        value.real()?;
        if row["result"] != value.label() {
            return None;
        }
        trace.push(format!("`{call}` → `{}`", value.label()));
    }
    if !matches!(parts.next()?.trim().trim_end_matches('.').trim(), "" | "Git")
        || parts.next().is_some() || expected.len() != rows.len()
        || super::check_list(source, check, Some(&format!("`return {expr};`"))) != Some(true)
    {
        return None;
    }
    Some(format!("{} · `{old}` [cite {id}]", trace.join(", ")))
}

impl Proof {
    fn fields(&self, code: &str, rule: &str, note: u64, old: &str, es: bool) -> String {
        let pairs = |after: bool| {
            self.examples
                .iter()
                .map(|row| {
                    let value = if after { &row.new } else { &row.old };
                    format!("`{}` → `{value}`", row.input)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let state = match (self.unchanged_input, es) {
            (false, _) => "",
            (true, true) => ". La entrada queda intacta",
            (true, false) => ". Input remains unchanged",
        };
        format!("NOW: {} · `{old}` [cite {code}]\nRULE: «{rule}» [cite {note}]\nFIX: `return {};`\nCHECK: {}{state}",
            pairs(false), self.expr, pairs(true))
    }
}

pub(in crate::whisperbuddy::providers::code_answer) fn reconstruct(
    p: &ProviderPrompt,
    raw: &str,
) -> Option<String> {
    let goals = flash_code::design_objectives(p)?;
    if goals.measure || !goals.change || raw.len() > 4096 || p.evidence.get("prior_exchange").is_some() {
        return None;
    }
    let sources = p.evidence["sources"].as_array()?;
    let root = contracts::entry(p)?;
    let id = root["cite"].as_u64()?;
    let guide = &p.evidence["guide"];
    let [policy] = guide["check_policy"].as_array()?.as_slice() else { return None };
    let note = policy.as_u64()?;
    let src = sources.get(usize::try_from(note.checked_sub(1)?).ok()?)?;
    if src["kind"] != "obsidian" || src["cite"] != note {
        return None;
    }
    let rule = quoted_rule(src)?;
    let text = strip_proposal(raw.trim()).unwrap_or(raw).trim();
    if ["NOW:", "FIX:", "CHECK:", "RULE:", "MEASURE:", "GAP:"].iter().any(|key| text.contains(key))
        || text.contains(['~', '\\'])
        || text.matches("```").count() % 2 != 0
    {
        return None;
    }
    let helper = if let Some(edges) = guide["check_calls"].as_array() {
        let [edge] = edges.as_slice() else { return None };
        if edge[0] != id {
            return None;
        }
        let n = edge[1].as_u64()?;
        let def = sources.get(usize::try_from(n.checked_sub(1)?).ok()?)?;
        if def["kind"] != "git" || def["cite"] != n {
            return None;
        }
        Some(def)
    } else {
        None
    };
    let mut required = vec![id as usize, note as usize];
    let mut code = id.to_string();
    if let Some(def) = helper {
        let key = def["cite"].as_u64()?;
        required.push(key as usize);
        code.push_str(&format!(", {key}"));
    }
    let (body, refs) = explicit_refs(text, &required)?;
    if refs.len() != required.len() || !required.iter().all(|n| refs.contains(n)) {
        return None;
    }
    let q = p.evidence["question"].as_str()?;
    let (name, args, old) =
        ["number", "string", "number[]", "string[]"].iter().find_map(|ty| declaration(root, ty))?;
    if !q.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == name)
        || old.contains(['`', '\n', ';', '{', '}'])
    {
        return None;
    }
    let split = |s| split_proposal(s).or_else(|| threshold_change(s, old).map(|(parts, _)| parts));
    let (before, change) = split(&body)?;
    let (claims, proposed) = split(text)?;
    if !citation_indices(claims, usize::MAX).contains(&(id as usize)) {
        return None;
    }
    // A recommendation cannot assign proposed test results to the old code.
    // Nor can an implementation claim be supported solely by a note.
    for sentence in claims.split(". ") {
        if let Some((head, _)) = sentence.rsplit_once(&format!("[cite {note}]")) {
            let tail = head.rsplit_once(']').map_or(head, |(_, s)| s);
            if tail.chars().any(|c| c.is_ascii_digit())
                && super::super::flash_code::words(tail).split_whitespace().any(|w| {
                    matches!(
                        w,
                        "yielding"
                            | "outputs"
                            | "returns"
                            | "devuelve"
                            | "retorna"
                            | "produces"
                            | "produce"
                    )
                })
            {
                return None;
            }
        }
    }
    for sentence in proposed.split(". ") {
        let start = sentence.trim().to_lowercase();
        if ["result", "expected", "salida"].iter().any(|s| start.starts_with(s))
            && sentence.contains(&format!("[cite {id}]"))
            && !sentence.contains(&format!("[cite {note}]"))
        {
            return None;
        }
    }
    let mut proof = None;
    let mut candidates = replacements(change, name, &args, old);
    if candidates.is_empty() {
        if let Some((_, expr)) = threshold_change(&body, old) {
            candidates.push(expr);
        }
    }
    for expr in candidates {
        if expr.len() > 192
            || expr.contains([';', '`', '\n', '\\', '{', '}'])
            || compact(&expr) == compact(old)
        {
            continue;
        }
        let Some(candidate) = prove(root, helper, q, name, &args, old, &expr) else { continue };
        // An expression presented as already present in Git must not
        // silently become the proposed fix.
        if claims.contains(&format!("`{expr}` [cite {id}]")) {
            return None;
        }
        if !valid_calls(change, name, &candidate) || !witnesses(before, change, &candidate) {
            continue;
        }
        if let Some(def) = helper {
            if !verified_adjustment(old, &expr, def, rule) {
                continue;
            }
        }
        if proof.is_some() {
            return None;
        }
        proof = Some(candidate);
    }
    let es = super::super::language(p) == Some(whatlang::Lang::Spa);
    Some(proof?.fields(&code, rule, note, old, es))
}

// Only an explicit Markdown citation outside code contributes a source.
// A literal array in the answer is left in the text, never an ID.
fn explicit_refs(text: &str, required: &[usize]) -> Option<(String, Vec<usize>)> {
    let mut markup = String::new();
    let mut seen = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once("[cite ") {
        if head.ends_with(['!', '\\', '[']) {
            return None;
        }
        // Disambiguate array punctuation from citations in the Markdown
        // check. No bare bracketed value is ever used to supply an ID.
        markup.push_str(&head.replace(['[', ']'], " "));
        out.push_str(head);
        let (group, end) = tail.split_once(']')?;
        if end.starts_with(['(', '[']) || out.matches('`').count() % 2 != 0 {
            return None;
        }
        markup.push_str(&format!("[cite {group}]"));
        for item in group.split(',') {
            let n = item.trim().parse::<usize>().ok()?;
            if !required.contains(&n) {
                return None;
            }
            seen.push(n);
        }
        out.push(' ');
        rest = end;
    }
    seen.sort_unstable();
    seen.dedup();
    markup.push_str(&rest.replace(['[', ']'], " "));
    let mut ids = citation_indices(&markup, usize::MAX);
    ids.sort_unstable();
    ids.dedup();
    if seen != ids {
        return None;
    }
    out.push_str(rest);
    Some((out, ids))
}

// Split on a request to change logic, not the name of the implementation
// or a delimiter within its code. Keep byte offsets in the original text.
fn split_proposal(text: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, c) in text.char_indices() {
        if !quoted && text[i..].starts_with("```") && i > 0 {
            return Some(text.split_at(i));
        }
        if c == '`' {
            quoted = !quoted;
        }
        if quoted || i == 0 || !text[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let word = text[i..].split(|c: char| !c.is_alphabetic()).next()?;
        if matches!(
            word.to_lowercase().as_str(),
            "recommendation"
                | "suggestion"
                | "recommend"
                | "change"
                | "fix"
                | "replace"
                | "recomendación"
                | "sugerencia"
                | "recomiendo"
                | "cambio"
                | "cambiar"
                | "corrección"
                | "ajuste"
                | "sustituir"
                | "reemplazar"
        ) || text[i..].starts_with("export function ")
        {
            return Some(text.split_at(i));
        }
    }
    None
}

// A single inclusion/exclusion boundary can be supplied as an
// inequality instead of a whole replacement predicate. Keep the operand,
// threshold and all enclosing operations fixed.
fn threshold_change<'a>(s: &'a str, old: &str) -> Option<((&'a str, &'a str), String)> {
    let (prefix, body) = old.split_once(".filter(")?;
    let (parameter, predicate) = body.split_once("=>")?;
    let parameter = parameter.trim();
    if !identifier(parameter) {
        return None;
    }
    let comparison = predicate.trim().strip_prefix(parameter)?.trim().strip_suffix(").length")?.trim();
    let (op, replacement) = [(">=", ">"), ("<=", "<"), (">", ">="), ("<", "<=")]
        .into_iter()
        .find(|(op, _)| comparison.starts_with(op))?;
    let n = super::integer(comparison.strip_prefix(op)?.trim())?;
    let phrase = format!(" {replacement} {n} ");
    let mut hits = s.match_indices(&phrase);
    let at = hits.next()?.0;
    if hits.next().is_some() || !s[..at].contains(']') {
        return None;
    }
    Some((
        s.split_at(at),
        format!("{prefix}.filter({parameter} => {parameter} {replacement} {n}).length"),
    ))
}

fn compact(s: &str) -> String {
    s.split_whitespace().collect()
}

// Consider an explicit return or an inline expression. There must be a
// single provable replacement, even if the answer repeats it in a block.
fn replacements(text: &str, name: &str, args: &[&str], old: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |expr: &str| {
        let expr = expr.trim().trim_end_matches(';').trim();
        if !expr.is_empty() && !out.iter().any(|s| compact(s) == compact(expr)) {
            out.push(expr.to_owned());
        }
    };
    for (i, _) in text.match_indices("return ") {
        let prefix = &text[..i];
        let tail = &text[i + 7..];
        if let Some((stmt, rest)) = tail.lines().next().and_then(|line| line.split_once(';')) {
            let suffix = rest.trim_start();
            if !stmt.contains('`') && !suffix.is_empty() && !suffix.starts_with(['}', '`']) {
                return Vec::new();
            }
        }
        if let Some((_, signature)) = prefix.rsplit_once("function ") {
            if let Some((header, body)) = signature.split_once('{') {
                if !body.trim().is_empty() || !header.starts_with(&format!("{name}(")) {
                    return Vec::new();
                }
                let params =
                    header.split_once('(').and_then(|(_, s)| s.split_once(')')).map(|(list, _)| list);
                if !params.is_some_and(|s| {
                    s.split(',')
                        .map(|p| p.split(':').next().unwrap_or("").trim())
                        .eq(args.iter().copied())
                }) {
                    return Vec::new();
                }
            }
        }
        let expr = tail
            .split(". ")
            .next()
            .unwrap_or("")
            .split([';', '\n', '`', '}'])
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches('.');
        add(expr.strip_prefix("to ").unwrap_or(expr));
    }
    let terms = text.split_whitespace().collect::<Vec<_>>();
    for step in terms.windows(3) {
        if matches!(step[1], "to" | "with" | "por" | "a")
            && step[0].starts_with("Math.")
            && step[2].starts_with("Math.")
            && old.matches(step[0]).count() == 1
            && matches!(step[2], "Math.ceil" | "Math.floor" | "Math.trunc" | "Math.round")
        {
            add(&old.replacen(step[0], step[2], 1));
        }
    }
    let mut previous = "";
    let spans: Vec<_> = text.split('`').collect();
    for (pos, expr) in spans.iter().enumerate().skip(1).step_by(2).take(32) {
        let expr = expr.trim();
        if matches!(spans[pos - 1].trim(), "to" | "with" | "a" | "por")
            && !previous.is_empty()
            && previous.chars().all(|c| "<>!=".contains(c))
            && expr.chars().all(|c| "<>!=".contains(c))
            && !old.contains(previous)
        {
            return vec![];
        }
        if !expr.contains(['\n', '{', '}']) {
            add(expr.strip_prefix("return ").unwrap_or(expr));
            if !previous.is_empty()
                && old.matches(previous).count() == 1
                && !identifier(previous)
                && previous.chars().any(|c| "+-*/<>=".contains(c))
                && expr.chars().any(|c| "+-*/<>=".contains(c))
            {
                add(&old.replacen(previous, expr, 1));
            }
        }
        previous = expr;
    }
    out
}

fn prove(
    root: &Value,
    helper: Option<&Value>,
    q: &str,
    name: &str,
    args: &[&str],
    old: &str,
    new: &str,
) -> Option<Proof> {
    let mut examples = vec![];
    let mut unchanged_input = false;
    if function(root).is_some() {
        if args.contains(&new) {
            return None;
        }
        if !args
            .iter()
            .any(|arg| new.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == *arg))
        {
            return None;
        }
        let inputs =
            input_rows(q, name, args.len()).or_else(|| super::repeated_calls(q, name, args.len()));
        if let Some(inputs) = inputs {
            for row in inputs {
                let bindings: Vec<_> = args.iter().copied().zip(row.iter().copied()).collect();
                let calculate = |s: &str| scalar(s, &bindings, helper);
                examples.push(Example {
                    input: call_label(name, &row),
                    old: calculate(old)?,
                    new: calculate(new)?,
                });
            }
        } else {
            // An unambiguous series of decimal measurements with one unit.
            let [arg] = args else { return None };
            if helper.is_some() || !q.contains('.') || q.contains(['[', '(', '%', ',', '-']) {
                return None;
            }
            let nums: Vec<_> =
                q.split_whitespace().filter(|w| w.contains(|c: char| c.is_ascii_digit())).collect();
            let [x, y] = nums.as_slice() else { return None };
            if !q.contains(&format!(" {x} and {y} ")) && !q.contains(&format!(" {x} y {y} ")) {
                return None;
            }
            for num in nums {
                let value = decimal_literal(num)?;
                examples.push(Example {
                    input: format!("{name}({num})"),
                    old: scale(old, arg, value)?.to_string(),
                    new: scale(new, arg, value)?.to_string(),
                });
            }
        }
    } else if declaration(root, "string").is_some() {
        let [arg] = args else { return None };
        if q.contains(['[', '\\', '`']) || q.matches('"').count() % 2 != 0 {
            return None;
        }
        for input in q.split('"').skip(1).step_by(2) {
            if input.len() > 96 || !input.is_ascii() {
                return None;
            }
            let calc = |s: &str| transform(input.to_string(), arg, s).map(|v| format!("\"{v}\""));
            examples.push(Example { input: format!("\"{input}\""), old: calc(old)?, new: calc(new)? });
        }
    } else {
        let [arg] = args else { return None };
        let numeric = declaration(root, "number[]").is_some();
        let mut tail = q;
        while let Some((_, rest)) = tail.split_once('[') {
            let (literal, after) = rest.split_once(']')?;
            if literal.len() > 96 || literal.contains(['[', '`', '\\']) || after.starts_with('[') {
                return None;
            }
            tail = after;
            let xs: Vec<Value> = serde_json::from_str(&format!("[{literal}]")).ok()?;
            if xs.len() > 16
                || xs.iter().any(|v| {
                    if numeric {
                        v.as_i64().is_none_or(|n| n.unsigned_abs() > super::SAFE as u64)
                    } else {
                        v.as_str().is_none_or(|s| !s.chars().all(char::is_alphanumeric))
                    }
                })
            {
                return None;
            }
            let (a, b) = array(&xs, arg, old)?;
            let (value, state) = array(&xs, arg, new)?;
            if state != xs {
                return None;
            }
            unchanged_input |= b != xs;
            examples.push(Example { input: Value::Array(xs).to_string(), old: a, new: value });
        }
    }
    if examples.is_empty()
        || examples.len() > 6
        || !unchanged_input && examples.iter().all(|x| x.old == x.new)
    {
        return None;
    }
    Some(Proof { expr: new.to_string(), examples, unchanged_input })
}

// Altering an offset *before* a scaling helper changes its units. An
// unchanged call shape needs explicit evidence for the resulting offset.
fn verified_adjustment(old: &str, new: &str, def: &Value, rule: &str) -> bool {
    let Some((helper, parameters, body)) = function(def) else {
        return false;
    };
    let [param] = parameters.as_slice() else {
        return true;
    };
    let Some((_, before, _)) = helper_call(old, helper) else {
        return false;
    };
    let Some((_, after, _)) = helper_call(new, helper) else {
        return false;
    };
    let ([prior], [next]) = (before.as_slice(), after.as_slice()) else {
        return false;
    };
    if prior == next || !prior.contains(['+', '-']) || !next.contains(['+', '-']) {
        return true;
    }
    let Some((_, amount)) = next.split_once(['+', '-']) else {
        return false;
    };
    let Some(offset) = decimal_literal(amount).and_then(|n| scale(body, param, n)) else {
        return false;
    };
    rule.split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|word| decimal_literal(word.trim_end_matches('.')) == Some(offset))
}

pub(super) fn scalar(expr: &str, bindings: &[(&str, i64)], helper: Option<&Value>) -> Option<String> {
    if let Some(def) = helper {
        let (name, params, body) = function(def)?;
        let (prefix, args, suffix) = helper_call(expr, name)?;
        if args.len() != params.len() {
            return None;
        }
        if let ([param], [input], [(var, n)]) = (params.as_slice(), args.as_slice(), bindings) {
            if let Some((arg, delta)) = input.split_once('+').filter(|(_, s)| s.contains('.')) {
                if arg.trim() != *var {
                    return None;
                }
                let adjusted = *n as f64 + decimal_literal(delta)?;
                let scaled = scale(body, param, adjusted)?;
                if scaled.fract() != 0.0 {
                    return None;
                }
                return eval(&format!("{prefix}({scaled}){suffix}"), bindings).map(|n| n.label());
            }
        }
        let values: Vec<_> = params
            .into_iter()
            .zip(args)
            .map(|(key, s)| Some((key, eval(s, bindings)?.number()?)))
            .collect::<Option<_>>()?;
        let n = eval(body, &values)?.number()?;
        return eval(&format!("{prefix}({n}){suffix}"), bindings).map(|n| n.label());
    }
    if let Some(r) = super::parse(expr, bindings, true) {
        return Some(r.label());
    }
    let [(arg, n)] = bindings else { return None };
    Some(scale(expr, arg, *n as f64)?.to_string())
}

fn array(xs: &[Value], arg: &str, expr: &str) -> Option<(String, Vec<Value>)> {
    if let Some(op) = expr.strip_prefix(arg) {
        for method in [".slice(", ".splice("] {
            if let Some(args) = op.strip_prefix(method).and_then(|s| s.strip_suffix(')')) {
                let args = arguments(args)?;
                let start = super::relative_index(*args.first()?, xs.len());
                let end = match args.as_slice() {
                    [_] => xs.len(),
                    [_, n] if method == ".slice(" => super::relative_index(*n, xs.len()).max(start),
                    [_, n] => start.saturating_add(usize::try_from(*n).ok()?).min(xs.len()),
                    _ => return None,
                };
                let mut after = xs.to_vec();
                if method == ".splice(" {
                    after.drain(start..end);
                }
                return Some((Value::Array(xs[start..end].to_vec()).to_string(), after));
            }
        }
    }
    let ints: Vec<i64> = xs.iter().map(Value::as_i64).collect::<Option<_>>()?;
    if let Some(op) = expr.strip_prefix(&format!("[...{arg}]")) {
        if !op.starts_with(".sort(") {
            return None;
        }
        return Some((collections::sorted(&ints, op)?.0, xs.to_vec()));
    }
    let (result, state) = collections::evaluate(&ints, arg, expr)?;
    Some((result, state.into_iter().map(Value::from).collect()))
}

// Check values in order. Never use a numeral inside an input, an equation
// or a citation as the only witness for a replacement result.
fn witnesses(before: &str, change: &str, proof: &Proof) -> bool {
    let output = change
        .rsplit_once(';')
        .filter(|(_, end)| end.contains('\n') && end.trim_start().starts_with('}'))
        .map_or(change, |(_, end)| end);
    let (observed, output) =
        ["corrected output", "expected results", "salida corregida", "resultado corregido"]
            .iter()
            .filter_map(|s| before.to_lowercase().rfind(s))
            .max()
            .and_then(|i| before.get(..i).zip(before.get(i..)))
            .unwrap_or((before, output));
    let observed = observed.replace('`', "").replace(", ", ",");
    let corrected = output.replace('`', "").replace(", ", ",");
    // A two-column table can present the current and proposed results
    // side-by-side, without repeating the original results in the prose.
    let pair_rows: Vec<_> = corrected
        .lines()
        .rev()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(proof.examples.len())
        .collect();
    if pair_rows.len() == proof.examples.len()
        && pair_rows.iter().rev().zip(&proof.examples).all(|(line, e)| {
            line.split_once(',').is_some_and(|(a, b)| a.trim() == e.old && b.trim() == e.new)
        })
    {
        return true;
    }
    if let [proposed, current] = pair_rows.as_slice() {
        let series = |after: bool| {
            proof
                .examples
                .iter()
                .map(|r| if after { r.new.as_str() } else { r.old.as_str() })
                .collect::<Vec<_>>()
                .join(",")
        };
        if *current == series(false) && *proposed == series(true) {
            return true;
        }
    }
    let mut a = observed.as_str();
    let mut b = corrected.as_str();
    for row in &proof.examples {
        let Some(next) = find_value(a, &row.old) else {
            return false;
        };
        a = next;
        let Some(next) = find_value(b, &row.new) else {
            return false;
        };
        b = next;
    }
    true
}

fn find_value<'a>(s: &'a str, value: &str) -> Option<&'a str> {
    for (pos, _) in s.match_indices(value) {
        let pre = s[..pos].trim_end();
        let tail = &s[pos + value.len()..];
        let word = |c: char| c.is_alphanumeric() || c == '_';
        if !value.starts_with('[') && pre.rfind('[') > pre.rfind(']') {
            continue;
        }
        if s[..pos].ends_with(word)
            || tail.starts_with(word)
            || pre.ends_with(['(', '*', '/', '+', '-', '<'])
            || s[..pos].ends_with('.')
            || tail.trim_start().starts_with("->")
            || tail.starts_with([')', ':', '*', '/'])
        {
            continue;
        }
        if let Some(decimal) = tail.strip_prefix('.') {
            let digits = &decimal[..decimal.bytes().take_while(u8::is_ascii_digit).count()];
            if !digits.bytes().all(|b| b == b'0') {
                continue;
            }
        }
        return Some(tail);
    }
    None
}

// Where a result is explicitly assigned to a named call, require the
// inputs to be original and unique. A repeated example cannot replace a
// missing one, even when both calls return the same value.
fn valid_calls(change: &str, name: &str, proof: &Proof) -> bool {
    let mut seen = vec![];
    for line in change.lines() {
        let line = line.trim_start_matches(['-', ' ', '`']);
        let Some((call, result)) = line.split_once(')') else { continue };
        let Some((label, nums)) = call.split_once('(') else { continue };
        let Some(inputs) = arguments(nums) else { continue };
        let result = result.trim_start_matches(['`', ' ']);
        if !identifier(label)
            || !result.starts_with(':') && !result.starts_with("->") && !result.starts_with('→')
        {
            continue;
        }
        let key = call_label(name, &inputs);
        let Some(row) = proof.examples.iter().find(|row| row.input == key) else {
            return false;
        };
        if label != name || seen.contains(&key) {
            return false;
        }
        // For a calculation chain the last link is the asserted result.
        let result =
            result.rsplit(['→', '>']).next().unwrap_or(result).trim_start_matches([':', ' ', '`']);
        let label = result.split(['`', ' ', ',', ';']).next().unwrap_or("").trim_end_matches('.');
        if (super::scalar_label(label).is_some() || decimal_literal(label).is_some())
            && label != row.new
            && !decimal_literal(label).is_some_and(|n| Some(n) == decimal_literal(&row.new))
        {
            return false;
        }
        seen.push(key);
    }
    seen.is_empty() || seen.len() == proof.examples.len()
}
