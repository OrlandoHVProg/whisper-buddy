//! Validate an explicit proposal, never a description of a bug in the existing code.
use super::{flash_code::Constraints, ProviderPrompt, Rejection, Value};

// A single directed call between the only two named definitions. Both
// the calculator and the answer reader must agree on which one is the caller.
pub(super) fn named_call(evidence: &Value) -> Option<(&Value, &Value)> {
    let guide = &evidence["guide"];
    let [edge] = guide["check_calls"].as_array()?.as_slice() else { return None };
    let [from, to] = edge.as_array()?.as_slice() else { return None };
    let [x, y] = guide["named_code"].as_array()?.as_slice() else { return None };
    if from == to || !((from == x && to == y) || (from == y && to == x)) {
        return None;
    }
    let resolve = |id: &Value| {
        let i = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
        let s = evidence["sources"].get(i)?;
        (s["kind"] == "git" && s["cite"] == *id).then_some(s)
    };
    Some((resolve(from)?, resolve(to)?))
}

pub(super) fn entry(p: &ProviderPrompt) -> Option<&Value> {
    match p.evidence["guide"]["named_code"].as_array()?.as_slice() {
        [id] => {
            let i = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
            let src = p.evidence["sources"].get(i)?;
            (src["kind"] == "git" && src["cite"] == *id).then_some(src)
        }
        [_, _] => {
            let (caller, helper) = named_call(&p.evidence)?;
            for s in [caller, helper] {
                if s["input_series"].as_array()?.is_empty() {
                    return None;
                }
            }
            Some(caller)
        }
        _ => None,
    }
}

fn array_name(src: &Value) -> Option<&str> {
    let file = src["file"]["path"].as_str()?;
    if !file.ends_with(".ts") && !file.ends_with(".js") {
        return None;
    }
    let decl = src["text"].as_str()?.split_once("function ")?.1;
    let args = decl.split_once('(')?.1.split_once(')')?.0;
    let (param, typ) = args.split_once(':')?;
    let name = param.trim();
    (matches!(
        typ.trim(),
        "number[]" | "string[]" | "readonly number[]" | "readonly string[]"
    ) && !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    .then_some(name)
}

// Recognise a direct operation on the input. Reject only a known violation,
// not an unfamiliar algorithm. In particular a pair of walks can be O(n).
fn violates(body: &str, name: &str, c: Constraints) -> bool {
    if body.len() > 1024
        || body.contains(['"', '\'', '`', '?'])
        || body.contains("//")
        || body.contains("/*")
    {
        return false;
    }
    let body = body.trim().strip_prefix("return ").unwrap_or(body.trim());
    if c.no_spread {
        // Only direct arguments or array elements. A rest parameter or
        // destructuring expression also uses three dots.
        let expr: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
        if (expr.starts_with('[') || expr.starts_with("Math.max(") || expr.starts_with("Math.min("))
            && !expr.contains("=>")
            && expr.match_indices("...").any(|(i, _)| {
                expr[..i].ends_with(['(', ',', '['])
                    && expr[i + 3..].starts_with(|ch: char| ch.is_alphabetic() || ch == '_')
            })
        {
            return true;
        }
    }
    let Some(op) = body
        .strip_prefix(name)
        .and_then(|s| s.trim_start().strip_prefix('.'))
    else {
        return false;
    };
    let op: String = op.chars().filter(|ch| !ch.is_whitespace()).collect();
    if c.immutable
        && [
            "sort(",
            "reverse(",
            "splice(",
            "pop(",
            "push(",
            "shift(",
            "unshift(",
            "fill(",
            "copyWithin(",
        ]
        .iter()
        .any(|method| op.starts_with(method))
    {
        return true;
    }
    if c.stable && (op == "reverse()" || op == "toReversed()" || op == "slice().reverse()") {
        return true;
    }
    if (c.linear || c.no_sort)
        && (op.starts_with("sort(") || op.starts_with("toSorted(") || op.starts_with("slice().sort("))
    {
        return true;
    }
    let Some((method, callback)) = op.split_once('(') else {
        return false;
    };
    if !matches!(
        method,
        "filter" | "map" | "reduce" | "forEach" | "some" | "every" | "find"
    ) {
        return false;
    }
    if c.single_pass
        && [
            ").filter(",
            ").map(",
            ").reduce(",
            ").forEach(",
            ").sort(",
            ").reverse(",
        ]
        .iter()
        .any(|next| callback.contains(next))
    {
        return true;
    }
    if !c.linear || !matches!(method, "filter" | "map" | "reduce" | "forEach") {
        return false;
    }
    let Some((params, expr)) = callback.split_once("=>") else {
        return false;
    };
    let shadowed = params
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .any(|p| p == name);
    !shadowed
        && ["includes", "indexOf", "lastIndexOf", "findIndex", "find"]
            .iter()
            .any(|scan| {
                expr.match_indices(&format!("{name}.{scan}("))
                    .any(|(i, _)| {
                        !expr[..i].ends_with(|ch: char| {
                            ch.is_alphanumeric() || matches!(ch, '_' | '$' | '.')
                        })
                    })
            })
}

// An observed value and a proposed result are different claims. Limit
// semantic checks to one declaration and its unambiguous linked rule.
fn policy(p: &ProviderPrompt) -> Option<&str> {
    if p.evidence.get("prior_exchange").is_some() {
        return None;
    }
    let [id] = p.evidence["guide"]["check_policy"].as_array()?.as_slice() else { return None };
    let n = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
    let note = p.evidence["sources"].get(n)?;
    if note["kind"] != "obsidian" || note["cite"] != *id {
        return None;
    }
    note["text"].as_str()
}

fn words(text: &str) -> String {
    format!(" {} ", super::flash_code::words(text))
}

// A direct quotient has a different scale from a percentage. Require a
// conversion only for contract tests of an unambiguous linked output rule.
pub(in crate::whisperbuddy::providers) fn percentage_plan(p: &ProviderPrompt) -> bool {
    // Comparing a trace with its policy and designing a test for it
    // require the same units.
    if p.flash_mode != Some(super::Mode::Trace) && !super::flash_code::test_plan(p) {
        return false;
    }
    let Some(note) = policy(p) else { return false };
    let Some(source) = entry(p) else { return false };
    let Some((_, params, body)) = super::arithmetic::function(source) else { return false };
    let [a, b] = params.as_slice() else { return false };
    let Some((n, d)) = body.split_once('/') else { return false };
    if (n.trim(), d.trim()) != (*a, *b) {
        return false;
    }
    let q = words(p.evidence["question"].as_str().unwrap_or_default());
    let rule = words(note)
        .replace(" not a fraction ", " ")
        .replace(" no una fraccion ", " ");
    if [
        " characterization ",
        " characterisation ",
        " caracterizacion ",
        " current behavior only ",
        " solo el comportamiento actual ",
        " solo la salida actual ",
        " only the current output ",
    ]
    .iter()
    .any(|term| q.contains(term))
        || [
            " fraction ",
            " fraccion ",
            " normalized ",
            " normalizado ",
            " display only ",
            " solo en pantalla ",
            " not a percentage ",
            " not as a percentage ",
            " not return ",
            " no es ",
            " pendiente ",
            " draft ",
            " borrador ",
        ]
        .iter()
        .any(|term| rule.contains(term))
    {
        return false;
    }
    [
        " as a percentage ",
        " as percentages ",
        " in percent ",
        " as percent ",
        " return the percentage ",
        " return a percentage ",
        " report the percentage ",
        " como porcentaje ",
        " en porcentaje ",
        " devolver el porcentaje ",
        " devuelve el porcentaje ",
        " informar el porcentaje ",
        " se informa el porcentaje ",
        " como porcentajes ",
        " expressed as a percent ",
    ]
    .iter()
    .any(|term| rule.contains(term))
}

// Restrict comparison to adjacent observed/expected pairs. Half of the
// last displayed decimal accounts for rounding on either side of the pair.
#[derive(Clone, Copy)]
struct Reading {
    value: f64,
    tolerance: f64,
}

fn reading(raw: &str) -> Option<Reading> {
    let n = raw.trim_end_matches(['.', ';', ',', ':']).trim_matches(['(', ')']);
    let decimal = |s: &str| {
        if s.len() > 15
            || !s.contains(|c: char| c.is_ascii_digit())
            || !s.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b','))
        {
            return None;
        }
        let text = s.replace(',', ".");
        let digits = text.split_once('.').map(|(_, rest)| rest.len() as i32);
        Some(Reading { value: text.parse().ok()?, tolerance: digits.map_or(0.0, |d| 0.5 * 10_f64.powi(-d)) })
    };
    if let Some((a, b)) = n.split_once('/') {
        let (a, b) = (decimal(a)?, decimal(b)?);
        return (b.value > 0.0).then(|| Reading { value: a.value / b.value, tolerance: 0.0 });
    }
    decimal(n)
}

// Resolve only an adjacent observation, never an arbitrary number earlier
// in the answer. A count pair refers to a ratio, not its denominator.
fn observed(tokens: &[&str], name: &str) -> Option<Reading> {
    let (&last, rest) = tokens.split_last()?;
    if let [.., num, "de" | "of"] = rest {
        // Counts with ambiguous grouping separators are not safe decimals.
        if [*num, last].iter().any(|s| s.trim_end_matches(['.', ',']).contains([',', '.'])) {
            return None;
        }
        return reading(&format!("{num}/{last}"));
    }
    if matches!(rest.last(), Some(&("total" | "denominator" | "denominador"))) {
        return None;
    }
    if last.ends_with(')') {
        let args = last.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')?;
        let (num, den) = args.split_once(',')?;
        if den.contains(',') {
            return None;
        }
        return reading(&format!("{num}/{den}"));
    }
    reading(last)
}

fn percentage_evidence(answer: &str, name: &str) -> Result<(), Rejection> {
    let mut text = answer.to_lowercase().replace('`', "").replace("**", "");
    // A reference can occur between a value and the next assertion.
    let mut rest = text.as_str();
    let mut clean = String::new();
    while let Some((before, tail)) = rest.split_once("[cite ") {
        let Some((_, end)) = tail.split_once(']') else { break };
        clean.push_str(before);
        rest = end;
    }
    clean.push_str(rest);
    text = clean
        .replace("->", "→")
        .replace('→', " → ")
        .replace('%', " % ")
        .replace("por ciento", "percent")
        .replace("se espera", "expected")
        .replace("required output is", "required")
        .replace("expected output is", "expected")
        .replace("the policy requires", "required")
        .replace("resultado esperado", "esperado")
        .replace("expected percentage", "expected")
        .replace("porcentaje esperado", "esperado")
        .replace("toequal(", " ")
        .replace("tobe(", " ");
    let mut observed_fraction = false;
    let mut target = false;
    for line in text.lines() {
        let mut line_fraction = false;
        let mut line_target = false;
        let tokens: Vec<_> = line
            .split_whitespace()
            .map(|s| s.trim_matches([':', ';', '|']))
            .filter(|s| !matches!(*s, "" | "." | "," | "–" | "—"))
            .collect();
        for (i, s) in tokens.iter().enumerate() {
            let Some(number) = reading(s) else { continue };
            let unit = tokens
                .get(i + 1)
                .is_some_and(|s| matches!(s.trim_end_matches(['.', ',']), "%" | "percent" | "porcentaje"));
            let marker = i.checked_sub(1).and_then(|j| tokens.get(j)).copied().unwrap_or_default();
            if i >= 2
                && (marker != "→" || unit)
                && matches!(
                    marker,
                    "→" | "expected" | "required" | "esperado" | "esperada" | "exigido" | "exigida"
                )
            {
                let mut prefix = &tokens[..i - 1];
                if prefix.last() == Some(&"→") {
                    prefix = &prefix[..prefix.len() - 1];
                }
                if let Some(actual) = observed(prefix, name) {
                    // An unlabeled integer could be a sample count.
                    let explicit_ratio = prefix.last().is_some_and(|s| s.contains(['.', ',', '/']));
                    if actual.value >= 0.0 && (actual.value <= 1.0 || explicit_ratio) {
                        let error = (100.0 * actual.value - number.value).abs();
                        if error > 100.0 * actual.tolerance + number.tolerance + 1e-8 {
                            return Err(Rejection::Calculation);
                        }
                        line_target = true;
                    }
                }
            }
            if unit {
                line_target = true;
            } else if number.value > 0.0 && number.value < 1.0 {
                line_fraction = true;
            } else if number.value >= 1.0
                && matches!(marker, "expected" | "required" | "esperado" | "esperada")
            {
                line_target = true;
            }
        }
        // Rows with explicit assertions stand alone. Do not let a valid
        // percentage on one row cover a missing conversion on the next.
        if line_fraction
            && !line_target
            && tokens.iter().any(|word| {
                matches!(*word, "expected" | "required" | "esperado" | "esperada" | "exigido" | "exigida")
            })
            && !scale_expression(line)
        {
            return Err(Rejection::Constraint);
        }
        observed_fraction |= line_fraction;
        target |= line_target;
    }
    if observed_fraction && !target && !scale_expression(answer) {
        return Err(Rejection::Constraint);
    }
    Ok(())
}

fn scale_expression(answer: &str) -> bool {
    let tight = answer.replace(char::is_whitespace, "");
    ["*100", "100*", "×100", "100×"].iter().any(|s| tight.contains(s))
}

// Distinct observations cannot be counted by dividing two unqualified
// totals. Require an operational counting rule in the method itself.
pub(super) fn check_population(p: &ProviderPrompt, method: &str) -> Result<(), Rejection> {
    let Some(rule) = policy(p).map(words) else { return Ok(()) };
    let percent = [" percent ", " percentage ", " por ciento ", " porcentaje "];
    let distinct = [" once per ", " una vez por ", " distinct ", " distintos ", " distintas "];
    if percent.iter().any(|k| rule.contains(k)) && distinct.iter().any(|k| rule.contains(k)) {
        let body = words(method);
        let dedup = [" distinct ", " unique ", " once ", " dedup", " sin repetir ", " sin duplic",
            " unicos ", " unicas ", " una vez ", " agrupa", " group by ", " diferentes ", " agrupando "];
        if !dedup.iter().any(|k| body.contains(k)) {
            return Err(Rejection::Constraint);
        }
    }
    Ok(())
}

// A model may repeat a request to check a decision as an obligation for
// the project. Test the positive claim against the evidence, including
// when it appears after the last assertion or in a different language.
fn invented_approval(p: &ProviderPrompt, text: &str, ids: &[usize]) -> bool {
    let mentions = |s: &str| [" approv", " aprob", " autoriz", " authoriz", " sign off ", " visto bueno "]
        .iter().any(|term| words(s).contains(term));
    if mentions(p.evidence["question"].as_str().unwrap_or_default())
        || ids.iter().any(|&id| mentions(p.evidence["sources"][id - 1]["text"].as_str().unwrap_or_default()))
    {
        return false;
    }
    text.split(['.', '\n', ';']).any(|sentence| {
        let s = words(sentence);
        mentions(sentence)
            && [" requires ", " required ", " must be approved ", " mandatory ", " necesita ", " requiere ", " requerida ", " requerido ", " obligatorio ", " obligatoria ", " debe aprobar"]
                .iter().any(|term| s.contains(term))
            && ![" no ", " not ", " never ", " if ", " si ", " should ", " recommend ", " recomiendo ", " propuesta "]
                .iter().any(|term| s.contains(term))
    })
}

pub(super) fn check_support(p: &ProviderPrompt, text: &str, ids: &[usize]) -> Result<(), Rejection> {
    let q = p.evidence["question"].as_str().unwrap_or_default();
    if matches!(p.flash_mode, Some(super::Mode::Design | super::Mode::Trace)) && invented_approval(p, text, ids) {
        return Err(Rejection::WrongKind);
    }
    if let Some(super::Mode::Discussion(topic)) = p.flash_mode {
        if topic.contradicts_invariant(text) || topic.missing_race_outcome(q, text) {
            return Err(Rejection::Constraint);
        }
        if !topic.race_proposal() {
            return Ok(());
        }
        if topic.requests_race_test(q) {
            let a = words(text);
            let mentions = |s: &str, terms: &[&str]| terms.iter().any(|k| s.contains(k));
            let paired = |s: &str| mentions(s, &[" pair ", " pairs ", " pareja ", " combinacion ", " clave compuesta ", " composite key ", " tuple ", " tupla "]);
            // Checking the number of successful requests alone cannot
            // prove uniqueness in a store keyed by multiple components.
            let unique_pair = ids.iter().map(|&id| &p.evidence["sources"][id - 1]).any(|src| {
                let rule = words(src["text"].as_str().unwrap_or_default());
                src["kind"] == "obsidian" && paired(&rule)
                    && mentions(&rule, &[" once ", " una vez ", " unique ", " unica ", " unico "])
            });
            if unique_pair && mentions(&a, &[" concurr", " simultan", " overlap", " compet", " race ", " paralel", " solap"])
                && !paired(&a) && !mentions(&a, &[" final state ", " final shared ", " estado final ", " one entry ", " one record ", " una fila ", " un registro "])
            {
                return Err(Rejection::Constraint);
            }
        }
        // An assertion about a simulated postcondition is not a recorded fact.
        // Leave a cited requirement intact if it actually states the outcome.
        for sentence in text.split(['.', '\n']) {
            let claim = words(sentence);
            if !(claim.contains(" final state ") || claim.contains(" estado final ")
                || claim.contains(" final shared state ")) { continue; }
            for &id in ids {
                let src = &p.evidence["sources"][id - 1];
                if src["kind"] == "obsidian" && sentence.contains(&format!("[cite {id}]"))
                    && !words(src["text"].as_str().unwrap_or_default()).contains(" final ")
                    && [" muestra ", " shows ", " queda ", " ends with "].iter().any(|t| claim.contains(t))
                {
                    return Err(Rejection::WrongKind);
                }
            }
        }
    }
    if p.flash_mode == Some(super::Mode::Trace) {
        // An open decision comes from the linked note. Saying that something
        // is undecided without citing it presents a gap in the code as a fact.
        if let Some(rule) = policy(p).map(words) {
            let pending = [" pending ", " undecided ", " to be determined ", " not decided ",
                " por determinar ", " pendiente ", " sin definir ", " sin decidir "];
            let open = |s: &str| pending.iter().any(|term| s.contains(term));
            if open(&rule) && open(&words(text))
                && !ids.iter().any(|&id| p.evidence["guide"]["check_policy"][0] == id)
            {
                return Err(Rejection::MissingRefs);
            }
        }
        // A boolean identity by itself cannot explain what a flag means.
        // For a known flag plus an undecided requirement the affirmative
        // interpretation needs a note, not just the citation for the gap.
        let Some(source) = entry(p) else { return Ok(()) };
        let Some((_, params, expr)) = super::arithmetic::declaration(source, "boolean") else { return Ok(()) };
        if params.as_slice() != [expr.trim()] || !q.contains("(true)") && !q.contains("(false)") {
            return Ok(());
        }
        let Some(note) = ids.iter().map(|&id| &p.evidence["sources"][id - 1])
            .find(|src| src["kind"] == "obsidian") else { return Ok(()) };
        let policy = words(note["text"].as_str().unwrap_or_default());
        let target = note["cite"].as_u64().unwrap_or(0) as usize;
        let pending = [" pending ", " undecided ", " not decided ", " falta decidir ",
            " pendiente ", " no se ha acordado ", " sin decidir "];
        if !pending.iter().any(|term| policy.contains(term)) {
            return Ok(());
        }
        let asks_meaning = [" garantiza ", " indica ", " significa ", " mean ", " guarantee "]
            .iter().any(|s| words(q).contains(s));
        let mut meaning = false;
        for sentence in text.split(". ") {
            if !super::super::citation_indices(sentence, usize::MAX).contains(&target) { continue; }
            let claim = words(sentence);
            // Approval requirements cannot be inferred from a missing decision.
            if [" explicit approval", " aprobacion expresa ", " aprobacion explicita "]
                .iter().any(|term| claim.contains(term) && !policy.contains(term)) {
                return Err(Rejection::WrongKind);
            }
            if !pending.iter().any(|term| claim.contains(term)) {
                meaning = true;
            }
        }
        if asks_meaning && !meaning {
            return Err(Rejection::MissingRefs);
        }
    }
    Ok(())
}

// Check only a contradiction in the answer itself. A plan for a
// future test is not a report of an observed passing test.
pub(super) fn check_claims(p: &ProviderPrompt, rule: &str, fix: &str, check: &str) -> Result<(), Rejection> {
    let Some(source) = entry(p) else {return Ok(())};
    let reports_run = check.split(['.', ';', '\n']).any(|sentence| {
        let written = words(sentence);
        if [" if ", " si ", " when ", " cuando ", " would ", " should ", " deberian ", " no ", " not ",
            " could ", " must ", " podrian "].iter().any(|s| written.contains(s)) {return false;}
        let tokens: Vec<_> = written.split_whitespace().collect();
        tokens.iter().enumerate().any(|(i, word)| {
            matches!(*word, "tests" | "pruebas" | "specs" | "checks")
                && tokens[i+1..].iter().take(3).any(|s| matches!(*s,
                    "confirm" | "confirmed" | "passed" | "succeeded" | "verified" |
                    "confirman" | "confirmaron" | "pasaron" | "superadas" | "verificaron"))
        })
    });
    if reports_run {
        return Err(Rejection::Constraint);
    }
    if super::arithmetic::outside_strict_interval(rule, check) {
        return Err(Rejection::Constraint);
    }
    // Array insertion returns the new length, not an array. Returning
    // a copy preserves the argument type, but changes the return type.
    if let Some((_, args, expr)) = super::arithmetic::declaration(source, "number[]") {
        let stable = [" same return type ", " preserves the return type ", " preserving types ",
            " unchanged return type ", " mismo tipo de retorno ", " conserva los tipos ", " preservando tipos "];
        let promises_same_type = fix.split('`').step_by(2).any(|prose| {
            let claim = words(prose);
            stable.iter().any(|phrase| claim.split_once(phrase).is_some_and(|(before, _)| {
                !before.split_whitespace().rev().take(4).any(|w|
                    matches!(w, "no" | "not" | "never" | "without" | "sin" | "nunca"))
            }))
        });
        if let [arg] = args.as_slice() {
            if [".push(", ".unshift("].iter().any(|method| expr.starts_with(&format!("{arg}{method}")) && expr.ends_with(')'))
                && promises_same_type && fix.split('`').skip(1).step_by(2).any(|s| {
                    let s = s.trim().trim_end_matches(';');
                    s.starts_with("return [") && s.ends_with(']') || s.starts_with(&format!("return {arg}.concat("))
                })
            {
                return Err(Rejection::Constraint);
            }
        }
    }
    Ok(())
}

// Comparisons of a name or of nothing with a literal. A literal on the left
// is one case written out, not the limit. Skip arrows.
fn limits(text: &str) -> Vec<(&'static str, f64)> {
    let mut found = Vec::new();
    let mut rest = text;
    let mut before = String::new();
    while let Some(i) = rest.find(['<', '>', '≤', '≥']) {
        before.push_str(&rest[..i]);
        let tail = &rest[i..];
        let (op, size) = [("<=", "<="), (">=", ">="), ("≤", "<="), ("≥", ">="), ("<", "<"), (">", ">")]
            .into_iter().find_map(|(sign, op)| tail.starts_with(sign).then_some((op, sign.len())))
            .unwrap_or(("<", 1));
        let after = &tail[size..];
        let digits: String = after.trim_start().chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
        let value = digits.trim_end_matches(['.', ',']).replace(',', ".").parse::<f64>();
        let instance = before.trim_end().ends_with(|c: char| c.is_ascii_digit());
        if let (Ok(value), false, false) = (value, instance, before.ends_with(['-', '='])) {
            if !found.contains(&(op, value)) {
                found.push((op, value));
            }
        }
        before.push_str(&tail[..size]);
        rest = after;
    }
    found
}

// The answer states one limit and then a required value for each case. Those
// values must follow that limit or its opposite. Neither comes from the note
// here, so this only finds an answer that contradicts itself.
fn contradicts_own_limit(p: &ProviderPrompt, answer: &str) -> bool {
    let Some(source) = entry(p) else { return false };
    let Some((name, params, expr)) = super::arithmetic::function(source) else { return false };
    if params.len() != 1 {
        return false;
    }
    let current = limits(expr);
    let mut stated = limits(answer);
    stated.retain(|limit| !current.contains(limit));
    let [(op, bound)] = stated.as_slice() else { return false };
    let call = format!("{name}(");
    let mut rows = Vec::new();
    for line in answer.lines() {
        let line = line.replace(['`', '*'], "");
        let Some((_, tail)) = line.split_once(&call) else { continue };
        let Some((input, tail)) = tail.split_once(')') else { continue };
        let Ok(input) = input.trim().parse::<f64>() else { continue };
        let tail = words(tail);
        let tokens = tail.split_whitespace().skip_while(|word| !matches!(*word,
            "exigido" | "exigida" | "esperado" | "requerido" | "required" | "expected"));
        let Some(required) = tokens.skip(1).take(3)
            .find_map(|word| word.parse::<bool>().ok()) else { continue };
        let inside = match *op {
            "<" => input < *bound,
            "<=" => input <= *bound,
            ">" => input > *bound,
            _ => input >= *bound,
        };
        rows.push(inside == required);
    }
    rows.contains(&true) && rows.contains(&false)
}

pub(super) fn check_test_plan(p: &ProviderPrompt, answer: &str, ids: &[usize]) -> Result<(), Rejection> {
    let prose_only = matches!(p.flash_mode, Some(super::Mode::Discussion(topic)) if !topic.code_requested);
    if (prose_only || super::flash_code::test_plan(p)) && super::fields::contains_patch(answer) {
        return Err(Rejection::Constraint);
    }
    if super::flash_code::test_plan(p) && contradicts_own_limit(p, answer) {
        return Err(Rejection::Calculation);
    }
    if !percentage_plan(p) {
        return Ok(());
    }
    let note = &p.evidence["guide"]["check_policy"][0];
    if !ids.iter().any(|id| note == *id) {
        return Err(Rejection::MissingRefs);
    }
    let Some((name, _, _)) = entry(p).and_then(super::arithmetic::function) else { return Ok(()) };
    if super::flash_code::test_plan(p) {
        let q = p.evidence["question"].as_str().unwrap_or_default();
        let supplied = q.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).count();
        let assertions = answer.split("[cite ").enumerate()
            .map(|(i, part)| if i == 0 { part } else { part.split_once(']').map_or("", |v| v.1) });
        if supplied >= 2 && !assertions.into_iter().any(|s| s.contains(|c: char| c.is_ascii_digit())) {
            return Err(Rejection::Constraint);
        }
    }
    percentage_evidence(answer, &name.to_lowercase())
}

// A scalar count and a tuple containing that count are incompatible.
// Do not infer the result shape from an array input or from a sample alone.
fn changes_count_shape(p: &ProviderPrompt, source: &Value, change: &str) -> Option<bool> {
    let (name, params, body) = super::arithmetic::function(source)?;
    let rule = words(policy(p)?);
    let q = words(p.evidence["question"].as_str()?);
    // An input may also be a count. Only an explicit output instruction
    // establishes the return type. Multiple outputs are outside this check.
    let output = [
        " return ",
        " returns ",
        " report ",
        " reports ",
        " devuelve ",
        " devolver ",
        " se informa ",
        " informar ",
    ]
    .iter()
    .filter_map(|verb| rule.split_once(verb).map(|(_, rest)| rest))
    .find(|rest| {
        let noun = rest.split_once(' ').map_or(*rest, |(first, tail)| {
            if matches!(first, "the" | "a" | "el" | "la") {
                tail
            } else {
                *rest
            }
        });
        ["number of ", "count of ", "numero de ", "cantidad de "]
            .iter()
            .any(|prefix| noun.starts_with(prefix))
    })?;
    if output.contains(" and ")
        || output.contains(" y ")
        || [
            " array ",
            " tuple ",
            " list ",
            " pair of ",
            " return both ",
            " also return ",
            " object ",
            " arreglo ",
            " tupla ",
            " lista ",
            " vector ",
            " devuelve ambos ",
            " objeto ",
        ]
        .iter()
        .any(|term| rule.contains(term) || q.contains(term))
    {
        return None;
    }
    // A direct arithmetic return has scalar shape even when integer
    // evaluation cannot represent one of the resulting fractions.
    let numeric = |term: &str| params.contains(&term.trim()) || term.trim().parse::<i64>().is_ok();
    if !['+', '-', '*', '/', '%']
        .iter()
        .any(|&op| body.split_once(op).is_some_and(|(a, b)| numeric(a) && numeric(b)))
    {
        return None;
    }
    let mut codes = change.split('`').skip(1).step_by(2).filter(|s| s.contains("return "));
    let code = codes.next()?.trim();
    if codes.next().is_some() {
        return None;
    }
    let expr = if let Some(s) = code.strip_prefix("return ") {
        s.trim().trim_end_matches(';')
    } else {
        let snippet = serde_json::json!({"file":source["file"], "text":code});
        let (target, args, expression) = super::arithmetic::function(&snippet)?;
        if target != name || args != params {
            return None;
        }
        return Some(expression.starts_with('[') && expression.ends_with(']'));
    };
    Some(expr.starts_with('[') && expr.ends_with(']'))
}

// If the input is events per period, the interval in a named time unit
// must have the corresponding number of those units in the numerator.
// Do not guess the old unit just because the patch names a target unit.
pub(super) fn wrong_duration(p: &ProviderPrompt, source: &Value, claim: &str) -> Option<bool> {
    let (_, params, expr) = super::arithmetic::function(source)?;
    let [param] = params.as_slice() else { return None };
    let (k, divisor) = expr.split_once('/')?;
    if divisor.trim() != *param || !source["input_series"].is_array() {
        return None;
    }
    let numerator: u64 = k.trim().parse().ok()?;
    let rule = words(policy(p)?);
    if ![
        " seconds ",
        " milliseconds ",
        " minutes ",
        " hours ",
        " segundos ",
        " milisegundos ",
        " minutos ",
        " horas ",
    ]
    .iter()
    .any(|unit| rule.contains(unit))
    {
        return None;
    }
    let periods = [
        ([" per second ", " por segundo "], 1_000u64),
        ([" per minute ", " por minuto "], 60_000),
        ([" per hour ", " por hora "], 3_600_000),
    ];
    let mut periods = periods.iter().filter(|(terms, _)| terms.iter().any(|s| rule.contains(s)));
    let period = periods.next()?.1;
    if periods.next().is_some() {
        return None;
    }
    let prose = words(&claim.split('`').step_by(2).collect::<Vec<_>>().join(" "));
    if [" if ", " si ", " assuming ", " suponiendo ", " when ", " cuando ", " would ", " should "]
        .iter()
        .any(|condition| prose.contains(condition))
    {
        return None;
    }
    for verb in [" returns ", " returning ", " yields ", " devuelve ", " devuelve en ", " da como resultado "]
    {
        let Some((before, after)) = prose.split_once(verb) else { continue };
        if before.ends_with(" not") || before.ends_with(" no") || before.ends_with(" never") {
            continue;
        }
        let unit = match after.split_whitespace().next()? {
            "milliseconds" | "milisegundos" | "ms" => 1,
            "seconds" | "segundos" => 1_000,
            "minutes" | "minutos" => 60_000,
            "hours" | "horas" => 3_600_000,
            _ => continue,
        };
        return Some(numerator.checked_mul(unit)? != period);
    }
    None
}

pub(super) fn check_change(p: &ProviderPrompt, change: &str) -> Result<(), Rejection> {
    let Some(source) = entry(p) else { return Ok(()) };
    if source["input_series"].as_array().is_some_and(|rows| !rows.is_empty())
        && policy(p).is_some()
        && super::arithmetic::repeats_return(source, change) == Some(true)
    {
        let q = words(p.evidence["question"].as_str().unwrap_or_default());
        let repair = [" fix ", " correct ", " repair ", " corrige ", " arregla ", " ajusta "];
        let optional = [" if ", " si ", " whether ", " without ", " sin ", " no ", " not "];
        if repair.iter().any(|word| q.contains(word)) && !optional.iter().any(|word| q.contains(word)) {
            return Err(Rejection::Constraint);
        }
    }
    if changes_count_shape(p, source, change) == Some(true) {
        return Err(Rejection::Constraint);
    }
    let Some(name) = array_name(source) else {
        return Ok(());
    };
    let c = Constraints::parse(p.evidence["question"].as_str().unwrap_or_default());
    if !c.constrained() {
        return Ok(());
    }
    let mut snippets = change
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .filter(|s| s.starts_with("return ") || s.starts_with(&format!("{name}."))
            || c.no_spread && (s.starts_with("Math.max(") || s.starts_with("Math.min(")));
    let Some(code) = snippets.next() else {
        return Ok(());
    };
    if snippets.next().is_none() && violates(code.trim_end_matches(';'), name, c) {
        return Err(Rejection::Constraint);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_review_instruction_does_not_create_a_project_requirement() {
        let mut p = ProviderPrompt {
            flash_mode: Some(super::super::Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: serde_json::json!({"question":"Update the export process.",
                "sources":[{"kind":"obsidian","cite":1,"text":"Send a CSV to each subscriber."}]}),
        };
        assert!(invented_approval(&p, "Manager approval is required. [cite 1]", &[1]));
        assert!(invented_approval(&p, "Se necesita autorización del responsable.", &[1]));
        p.flash_mode = Some(super::super::Mode::Trace);
        assert!(check_support(&p, "Autorización requerida para proceder.", &[1]).is_err());
        for valid in ["No se requiere aprobación.", "If approval is required, ask a manager.",
            "Approval is not documented.", "The file must be sent to each subscriber."] {
            assert!(!invented_approval(&p, valid, &[1]), "{valid}");
        }
        p.evidence["sources"][0]["text"] = serde_json::json!("Se necesita el visto bueno del responsable.");
        assert!(!invented_approval(&p, "Manager approval is required.", &[1]));
    }

    #[test]
    fn forbidden_operations_are_checked_only_on_explicit_proposals() {
        let c = Constraints::parse("Compute without sorting. Avoid spread syntax.");
        for body in ["return Math.min(...values)", "Math.max(0, ...copy)", "return [...values]",
                     "values.toSorted()", "values.slice().sort()"] {
            assert!(violates(body, "values", c), "{body}");
        }
        for body in ["values.reduce((a,b)=>Math.max(a,b))", "Math.max(0, limit)", "fn(...args)"] {
            assert!(!violates(body, "values", c), "{body}");
        }
        assert!(!violates("return Math.min(...values)", "values", Constraints::default()));
    }

    #[test]
    fn separate_cost_traversal_aliases_and_copy() {
        let c = Constraints::parse("Time linear in the input, without mutating the input");
        let twice = "return items.filter(x=>x>0).map(x=>x+1)";
        assert!(violates("items.reverse()", "items", c));
        assert!(violates(
            "items.filter((x,i)=>items.indexOf(x)===i)",
            "items",
            c
        ));
        assert!(!violates("items.map(items=>items.indexOf(x))", "items", c));
        assert!(!violates("items.map(x=>otheritems.indexOf(x))", "items", c));
        assert!(!violates("items.slice().reverse()", "items", c));
        assert!(!violates(twice, "items", c));
        assert!(violates(
            twice,
            "items",
            Constraints::parse("En una única pasada")
        ));
    }
}
