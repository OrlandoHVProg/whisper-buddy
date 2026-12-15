//! Validate an explicit proposal, never a description of a bug in the existing code.
use super::{flash_code::Constraints, ProviderPrompt, Rejection, Value};

pub(super) fn entry(p: &ProviderPrompt) -> Option<&Value> {
    let guide = &p.evidence["guide"];
    let id = match guide["named_code"].as_array()?.as_slice() {
        [id] => id,
        // Both the caller and helper may be named. Only select the caller if
        // the evaluator proved the whole chain for the given inputs.
        [a, b] if a != b => {
            let [edge] = guide["check_calls"].as_array()?.as_slice() else { return None };
            let [root, target] = edge.as_array()?.as_slice() else { return None };
            if !((root == a && target == b) || (root == b && target == a)) {
                return None;
            }
            for n in [root, target] {
                let i = usize::try_from(n.as_u64()?.checked_sub(1)?).ok()?;
                let src = p.evidence["sources"].get(i)?;
                if src["cite"] != *n || src["kind"] != "git" || src["input_series"].as_array()?.is_empty() {
                    return None;
                }
            }
            root
        }
        _ => return None,
    };
    let i = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
    let src = p.evidence["sources"].get(i)?;
    (src["kind"] == "git" && src["cite"] == *id).then_some(src)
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

pub(super) fn check_change(p: &ProviderPrompt, change: &str) -> Result<(), Rejection> {
    let Some(name) = entry(p).and_then(array_name) else {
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
