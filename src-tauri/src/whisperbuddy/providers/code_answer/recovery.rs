//! Recover only presentation errors with an independent, complete witness.
//! Never guess an ID or manufacture a source from an array.
use super::{arithmetic, contracts, ProviderPrompt, Value};

fn literal(text: &str) -> Option<(&str, &str, Vec<i64>)> {
    let end = text.strip_prefix('[')?.find(']')? + 2;
    let (xs, tail) = text.split_at(end);
    if xs.len() > 98 || tail.starts_with(['[', ']', '(', ':', '`']) || tail.starts_with(char::is_alphanumeric)
    {
        return None;
    }
    let values: Vec<i64> = serde_json::from_str(xs).ok()?;
    (values.len() <= 16).then_some((xs, tail, values))
}

fn quote_series(line: &str, rows: &[Value]) -> Option<String> {
    if rows.len() < 2 || !rows.iter().any(|r| r["input"].as_array().is_some_and(|xs| xs.len() > 1)) {
        return None;
    }
    let start = line
        .match_indices('[')
        .find(|&(i, _)| {
            let prefix = line[..i].to_lowercase();
            [" para ", " for ", " inputs ", " entradas "].iter().any(|s| prefix.ends_with(s))
        })?
        .0;
    let (before, mut tail) = line.split_at(start);
    let mut out = before.to_string();
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            let at = tail.find('[')?;
            let join = &tail[..at];
            if !matches!(join.trim(), "," | "y" | "and" | ", y" | ", and" | ";") {
                return None;
            }
            out.push_str(join);
            tail = &tail[at..];
        }
        let (raw, after, xs) = literal(tail)?;
        if row["input"] != serde_json::json!(xs) {
            return None;
        }
        out.push_str(&format!("`{raw}`"));
        tail = after;
    }
    out.push_str(tail);
    Some(out)
}

pub(super) fn quote_inputs(p: &ProviderPrompt, text: &str) -> Option<String> {
    let root = contracts::entry(p)?;
    let rows = root["array_cases"].as_array()?;
    let code = root["text"].as_str()?;
    let cite = format!("[cite {}]", root["cite"].as_u64()?);
    if !text.lines().next()?.contains(&cite) || text.contains(['\\', '~']) {
        return None;
    }
    let mut out = Vec::new();
    for line in text.lines() {
        if line.contains('`') || !(line.starts_with("NOW:") || line.starts_with("CHECK:")) {
            out.push(line.to_string());
            continue;
        }
        let mut line = quote_series(line, rows).unwrap_or_else(|| line.to_string());
        // Require an exact subscript in the named declaration, not just
        // another reference to the same variable.
        if let Some((_, expr)) = code.split_once("return ") {
            let access = expr.trim_end_matches(['}', ';', ' ']);
            if access.ends_with(']') && access.contains('[') && line.contains(access) {
                if let Some(quoted) = super::quote_subscripts(&line.replace('`', ""), &[code]) {
                    if quoted.matches('`').count() == 2 && quoted.contains(&format!("`{access}`")) {
                        line = line.replacen(access, &format!("`{access}`"), 1);
                    }
                }
            }
        }
        if line.starts_with("CHECK:") {
            for marker in ["Regresión: ", "Regression: "] {
                if let Some((before, rest)) = line.split_once(marker) {
                    if let Some((xs, after, values)) = literal(rest) {
                        if values.len() > 1
                            && [" da ", " returns ", " → ", " -> "].iter().any(|s| after.starts_with(s))
                        {
                            line = format!("{before}{marker}`{xs}`{after}");
                        }
                    }
                }
            }
        }
        out.push(line);
    }
    let normalized = out.join("\n");
    (normalized != text).then_some(normalized)
}

// A trailing citation in FIX can describe a requirement. Keep only the
// quoted expression as a proposal. Present the actual source sentence in
// RULE, never the model's paraphrase or a claim that the fix was approved.
pub(super) fn split_rule(p: &ProviderPrompt, now: &str, fix: &str, check: &str) -> Option<(String, String)> {
    let root = contracts::entry(p)?;
    let [id] = p.evidence["guide"]["check_policy"].as_array()?.as_slice() else { return None };
    let n = usize::try_from(id.as_u64()?).ok()?;
    let note = p.evidence["sources"].get(n.checked_sub(1)?)?;
    if note["kind"] != "obsidian" || note["cite"] != n || !root["array_cases"].is_array() {
        return None;
    }
    let (header, body) = note["text"].as_str()?.trim().split_once("\n\n")?;
    let status = header.rsplit('·').next()?.trim().to_lowercase();
    if !matches!(status.as_str(), "approved" | "aprobada" | "aprobado")
        || body.len() > 320
        || body.contains(['\n', '[', ']', '`', '<', '>', '*', '\\', '#', '~', ':'])
    {
        return None;
    }
    let claim = fix.trim_end_matches('.').strip_suffix(&format!("[cite {n}]"))?.trim();
    let (prefix, rest) = claim.split_once('`')?;
    let (expr, reason) = rest.split_once('`')?;
    if !matches!(
        prefix.trim().to_lowercase().as_str(),
        "" | "use" | "usar" | "cambiar a" | "change to" | "replace with" | "sustituir por"
    ) {
        return None;
    }
    let reason = reason.trim();
    let phrase =
        ["para exigir ", "to require ", "para requerir "].into_iter().find_map(|s| reason.strip_prefix(s))?;
    if phrase.split_whitespace().count() < 3 {
        return None;
    }
    // Never echo unrelated sentences, URLs or instructions from a note.
    // Require one matching sentence, and quote it verbatim.
    let mut matching = body
        .split_inclusive('.')
        .map(str::trim)
        .filter(|sentence| sentence.split(['.', ',', ';']).any(|s| s.trim().ends_with(phrase)));
    let rule = matching.next()?;
    if matching.next().is_some() || rule.contains(['/', '!', '?']) {
        return None;
    }
    let change = format!("`{expr}`");
    if arithmetic::check_list(root, now, None) != Some(true)
        || arithmetic::check_list(root, check, Some(&change)) != Some(true)
    {
        return None;
    }
    Some((format!("“{rule}” [cite {n}]"), change))
}

#[cfg(test)]
mod tests {
    use super::super::{compact, Mode};
    use super::*;
    use serde_json::json;

    fn fixture(question: &str, decl: &str) -> ProviderPrompt {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":question,"guide":{"named_code":[1],"check_policy":[2]},
            "sources":[{"kind":"git","cite":1,"file":{"path":"rank.ts"},"text":decl},
            {"kind":"obsidian","cite":2,"text":"# rank · Approved\n\nRequire at least three eligible votes. Other context."}]}),
        };
        compact::prepare(&mut p);
        p
    }

    #[test]
    fn only_a_complete_unambiguous_input_series_is_code() {
        let p = fixture(
            "Fix rank for [7,2,4], [6] and [] and verify the examples.",
            "function rank(xs:number[]){return xs[2];}",
        );
        assert_eq!(p.evidence["sources"][0]["array_cases"][1]["result"], "undefined");
        let text="NOW: Takes xs[2] [cite 1] for [7,2,4], [6] and [].\nRULE: Three votes [cite 2].\nFIX: Check length.\nCHECK: Results for [7,2,4], [6], [] differ.";
        let out = compact::render(&p, text, Some("STOP")).unwrap();
        assert!(out.contains("`xs[2]`") && out.contains("`[6]`"));
        for bad in [
            text.replace("[6]", "[3]"),
            text.replace("[6]", "[6](bad)"),
            text.replace("[cite 1]", "[1]"),
            text.replace("xs[2]", "xs[1]"),
            format!("{text} [1]"),
        ] {
            assert!(compact::render(&p, &bad, Some("STOP")).is_err(), "{bad}");
        }
    }

    #[test]
    fn misplaced_policy_needs_one_linked_rule_and_two_verified_traces() {
        let mut p = fixture(
            "Fix rank for [3,0], [1,2,3] and [] and verify the examples.",
            "function rank(xs:number[]){return xs.some(x=>x>0);}",
        );
        let text="NOW: `[3,0]` → `true`, `[1,2,3]` → `true`, `[]` → `false` [cite 1].\nFIX: Use `xs.filter(x=>x>0).length >= 3` to require three eligible votes [cite 2].\nCHECK: `[3,0]` → `false`, `[1,2,3]` → `true`, `[]` → `false`.";
        let out = compact::render(&p, text, Some("STOP")).unwrap();
        assert!(out.contains("“Require at least three eligible votes.” [cite 2]"));
        assert!(!out.contains("Other context"));
        for bad in [
            text.replace(">= 3", "> 3"),
            text.replace("three eligible", "four eligible"),
            text.replace("cite 2", "cite 1"),
            text.replace("`[3,0]` → `false`", "`[3,0]` → `true`"),
            text.replace("`[]` → `false`.", "missing."),
            text.replace("cite 2", "cite 1, 2"),
        ] {
            assert!(compact::render(&p, &bad, Some("STOP")).is_err(), "{bad}");
        }
        p.evidence["sources"][1]["text"] = json!("# rank · Draft\n\nRequire at least three eligible votes.");
        assert!(compact::render(&p, text, Some("STOP")).is_err());
    }

    #[test]
    fn only_check_explicit_pure_equations_and_the_requested_replacement() {
        assert!(arithmetic::contradiction(
            "Código : `Math.floor(-7/3)=-3`, `Math.trunc(-7/3)=-3`.",
            &[],
            &[]
        ));
        for text in [
            "Error: `Math.floor(-7/3)=-2`.",
            "Código: `Math.trunc(-7/3)=-2`.",
            "Example: `Math.floor(-7/3)=-2` is wrong.",
        ] {
            assert!(!arithmetic::contradiction(text, &[], &[]), "{text}");
        }
        let p = fixture("Fix rank(8,3) and rank(4,1).", "function rank(x:number,y:number){return x+y;}");
        let raw = "NOW: `return x+y;` [cite 1].\nFIX: `return x-y;`\nCHECK: `5`, `3`";
        let out = compact::render(&p, raw, Some("STOP")).unwrap();
        assert!(out.contains("`rank(8,3)`  `11` → `5`"));
        assert!(compact::render(&p, &raw.replace("`5`", "`7`"), Some("STOP")).is_err());
        let plain =
            compact::render(&p, &raw.replace("`return x-y;`", "Use the difference."), Some("STOP")).unwrap();
        assert!(plain.contains("`rank(8,3)` → `11`"));
        assert!(!plain.contains("`11` → `5`"));
    }
}
