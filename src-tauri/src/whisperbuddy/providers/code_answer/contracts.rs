//! Validate an explicit proposal, never a description of a bug in the existing code.
use super::{flash_code::Constraints, ProviderPrompt, Rejection, Value};

pub(super) fn entry(p: &ProviderPrompt) -> Option<&Value> {
    let [id] = p.evidence["guide"]["named_code"].as_array()?.as_slice() else {
        return None;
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
    if c.linear && (op.starts_with("sort(") || op.starts_with("toSorted(")) {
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
        .filter(|s| s.starts_with("return ") || s.starts_with(&format!("{name}.")));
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
