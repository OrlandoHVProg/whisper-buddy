//! Evaluate only literal integer arrays and a small set of total operations.
//! No imports, property resolution, runtime or evaluation of user code.
use super::{declaration, eval, identifier, integer, json, Scalar, Value};

fn inputs(question: &str, name: &str) -> Option<Vec<Vec<i64>>> {
    let (prefix, rest) = question.split_once('[')?;
    if !prefix
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
        .any(|w| w == name)
        || prefix.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | ']'))
    {
        return None;
    }
    let mut rows = Vec::new();
    let mut pieces = rest.split('[').peekable();
    while let Some(piece) = pieces.next() {
        let (values, tail) = piece.split_once(']')?;
        if (pieces.peek().is_some()
            && !matches!(
                tail.trim(),
                "," | "and"
                    | "y"
                    | "or"
                    | "o"
                    | ", and"
                    | ", y"
                    | ";"
                    | "` y `"
                    | "` and `"
                    | "`, `"
            ))
            || rows.len() == 6
            || values.len() > 96
            || tail.contains(']')
            || tail
                .strip_prefix('.')
                .is_some_and(|s| s.starts_with(char::is_alphanumeric))
        {
            return None;
        }
        let row: Vec<_> = if values.trim().is_empty() {
            vec![]
        } else {
            values.split(',').map(integer).collect::<Option<_>>()?
        };
        if row.len() > 16 {
            return None;
        }
        rows.push(row);
    }
    Some(rows)
}

fn show(xs: &[i64]) -> String {
    json!(xs).to_string()
}

// Only literal bounds, with the same negative and out-of-range rules as JS.
fn slice<'a>(xs: &'a [i64], op: &str) -> Option<&'a [i64]> {
    let args = op.strip_prefix(".slice(")?.strip_suffix(')')?;
    let bounds = args.split(',').map(|n| integer(n.trim())).collect::<Option<Vec<_>>>()?;
    let len = xs.len() as i64;
    let at = |n: i64| if n < 0 { (len + n).max(0) } else { n.min(len) };
    let (from, to) = match bounds.as_slice() {
        [from] => (at(*from), len),
        [from, to] => (at(*from), at(*to)),
        _ => return None,
    };
    Some(&xs[from as usize..to.max(from) as usize])
}

// Report both the returned value and the state visible to the caller. A
// destructive method on a copy has no observable effect on the input.
pub(super) fn calculate(xs: &[i64], op: &str) -> Option<(String, Vec<i64>)> {
    let mut after = xs.to_vec();
    let result = match op {
        "" => show(xs),
        ".length" => xs.len().to_string(),
        _ if op.starts_with(".slice(") && !op.starts_with(".slice()") => show(slice(xs, op)?),
        _ if op.starts_with('[') => {
            let raw = op.strip_prefix('[')?.strip_suffix(']')?.trim();
            let index = raw.parse::<usize>().ok()?;
            if index.to_string() != raw || index > 4_294_967_294 {
                return None;
            }
            xs.get(index).map_or_else(|| "undefined".to_string(), ToString::to_string)
        }
        _ if op.starts_with(".reverse()") || op.starts_with(".slice().reverse()")
            || op.starts_with(".toReversed()") => {
            let end = op.find('[').or_else(|| op.rfind(".slice(").filter(|&i| i > 0)).unwrap_or(op.len());
            let (method, tail) = op.split_at(end);
            let reversed = match method.trim_end() {
                ".reverse()" => {
                    after.reverse();
                    after.clone()
                }
                ".slice().reverse()" | ".toReversed()" => xs.iter().rev().copied().collect(),
                _ => return None,
            };
            // Only a single literal index may follow the method. Reuse
            // the index grammar, including out-of-bounds and empty arrays.
            calculate(&reversed, tail)?.0
        }
        ".pop()" | ".shift()" if xs.is_empty() => "undefined".to_owned(),
        ".pop()" => after.pop()?.to_string(),
        ".shift()" => after.remove(0).to_string(),
        _ if op.starts_with(".reduce(") => {
            let (params, body) = op
                .strip_prefix(".reduce(")?
                .strip_suffix(')')?
                .trim()
                .strip_prefix('(')?
                .split_once(')')?;
            let (a, b) = params.split_once(',')?;
            let (a, b) = (a.trim(), b.trim());
            if !identifier(a) || !identifier(b) || a == b {
                return None;
            }
            let (expr, start) = body.trim().strip_prefix("=>")?.rsplit_once(',')?;
            let start = integer(start)?;
            eval(expr, &[(a, start), (b, 1)])?.number()?;
            xs.iter()
                .try_fold(start, |acc, &x| eval(expr, &[(a, acc), (b, x)])?.number())?
                .to_string()
        }
        _ => {
            let (method, tail) = op.strip_prefix('.')?.split_once('(')?;
            let count = tail.ends_with(".length");
            let body = tail
                .strip_suffix(".length")
                .unwrap_or(tail)
                .strip_suffix(')')?;
            let (arg, expr) = body.split_once("=>")?;
            let arg = arg.trim();
            let arg = arg
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(arg)
                .trim();
            if !identifier(arg) {
                return None;
            }
            let apply = |x| eval(expr, &[(arg, x)]);
            let predicate = |&x: &i64| match apply(x)? {
                Scalar::Bool(b) => Some(b),
                _ => None,
            };
            // Require a supported expression even for an empty input.
            if method == "map" && !count {
                apply(1)?.number()?;
                show(
                    &xs.iter()
                        .map(|&x| apply(x)?.number())
                        .collect::<Option<Vec<_>>>()?,
                )
            } else {
                predicate(&1)?;
                let flags = xs.iter().map(predicate).collect::<Option<Vec<_>>>()?;
                match (method, count) {
                    ("some", false) => flags.contains(&true).to_string(),
                    ("every", false) => (!flags.contains(&false)).to_string(),
                    ("filter", true) => flags.iter().filter(|&&b| b).count().to_string(),
                    ("filter", false) => show(
                        &xs.iter()
                            .zip(flags)
                            .filter_map(|(&x, b)| b.then_some(x))
                            .collect::<Vec<_>>(),
                    ),
                    _ => return None,
                }
            }
        }
    };
    Some((result, after))
}

// Only numeric comparators with two distinct bound identifiers are
// supported. The default JS sort is lexicographic even on numeric inputs.
pub(super) fn sorted(xs: &[i64], op: &str) -> Option<(String, Vec<i64>)> {
    let (params, rest) = op.strip_prefix(".sort(")?.trim_start().strip_prefix('(')?.split_once(')')?;
    let (a, b) = params.split_once(',')?;
    let (a, b) = (a.trim(), b.trim());
    if !identifier(a) || !identifier(b) || a == b || rest.starts_with(['\n', '\r']) {
        return None;
    }
    let (expr, tail) = rest.trim_start_matches([' ', '\t']).strip_prefix("=>")?.split_once(')')?;
    let (left, right) = expr.split_once('-')?;
    let mut after = xs.to_vec();
    match (left.trim(), right.trim()) {
        (x, y) if x == a && y == b => after.sort_unstable(),
        (x, y) if x == b && y == a => after.sort_unstable_by(|x,y| y.cmp(x)),
        _ => return None,
    }
    let suffix = tail.trim();
    if !suffix.is_empty() && !suffix.starts_with('[') && !suffix.starts_with(".slice(") && suffix != ".length" {
        return None;
    }
    Some((calculate(&after, suffix)?.0, after))
}

/// A short-circuit length guard is a boolean test, not a second traversal.
/// Only accept one explicit comparison and one predicate on the same input.
/// In particular, JS `xs.length && ...` returns a number for empty arrays.
pub(super) fn evaluate(xs: &[i64], arg: &str, expression: &str) -> Option<(String, Vec<i64>)> {
    let expression = expression.trim();
    if let Some(call) = expression.strip_prefix("Math.") {
        let (op, args) = call.split_once('(')?;
        let name = args.strip_suffix(')')?.trim().strip_prefix("...")?.trim();
        if name != arg { return None; }
        let (value, empty) = match op.trim() {
            "max" => (xs.iter().max(), "-Infinity"),
            "min" => (xs.iter().min(), "Infinity"),
            _ => return None,
        };
        return Some((value.map_or_else(|| empty.to_owned(), ToString::to_string), xs.to_vec()));
    }
    // An explicit copy keeps the caller's array intact.
    let copied = expression.strip_prefix("[...").and_then(|s| s.strip_prefix(arg)).and_then(|s| s.strip_prefix(']'))
        .or_else(|| expression.strip_prefix(arg).and_then(|s| s.strip_prefix(".slice()")).filter(|s| s.starts_with(".sort(")));
    if let Some(op) = copied {
        return evaluate(xs, arg, &format!("{arg}{op}")).map(|(value, _)| (value, xs.to_vec()));
    }
    let op = expression.strip_prefix(arg)?.trim_start();
    if let Some(index) = op.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(offset) = index.trim().strip_prefix(arg).and_then(|s| s.strip_prefix(".length")) {
            let n = usize::try_from(integer(offset.trim().strip_prefix('-')?)?).ok()?;
            let result = xs.len().checked_sub(n).and_then(|i| xs.get(i));
            return Some((result.map_or_else(|| "undefined".to_string(), ToString::to_string), xs.to_vec()));
        }
    }
    if op.starts_with(".sort(") {
        return sorted(xs, op);
    }
    if let Some((filter, condition)) = op.rsplit_once(".length") {
        let condition = condition.trim();
        if filter.starts_with(".filter(") && !condition.is_empty() {
            let cmp =
                ["===", "!==", "<=", ">=", "<", ">"].into_iter().find(|cmp| condition.starts_with(cmp))?;
            integer(&condition[cmp.len()..])?;
            let (count, after) = calculate(xs, &format!("{filter}.length"))?;
            let size = integer(&count)?;
            let Scalar::Bool(value) = eval(&format!("size {condition}"), &[("size", size)])? else {
                return None;
            };
            return Some((value.to_string(), after));
        }
    }
    if let Some((guard, predicate)) = op.split_once("&&").or_else(|| op.split_once("||")) {
        if !guard.starts_with(".length") || predicate.contains("&&") || predicate.contains("||") {
            return calculate(xs, op);
        }
        let condition = guard.strip_prefix(".length")?.trim_start();
        let op_len = ["===", "!==", "<=", ">=", "<", ">"]
            .into_iter()
            .find(|cmp| condition.starts_with(cmp))?
            .len();
        integer(&condition[op_len..])?;
        let cond = eval(&format!("size {condition}"), &[("size", xs.len() as i64)])?;
        let Scalar::Bool(matches_guard) = cond else {
            return None;
        };
        let suffix = predicate.trim().strip_prefix(arg)?.trim_start();
        if !suffix.starts_with(".every(") && !suffix.starts_with(".some(") {
            return None;
        }
        let (truth, after) = calculate(xs, suffix)?;
        let value = match truth.as_str() {
            "true" => true,
            "false" => false,
            _ => return None,
        };
        let result = if op.contains("&&") {
            matches_guard && value
        } else {
            matches_guard || value
        };
        return Some((result.to_string(), after));
    }
    calculate(xs, op)
}

fn compute(evidence: &Value) -> Option<(usize, Value)> {
    let [id] = evidence["guide"]["named_code"].as_array()?.as_slice() else {
        return None;
    };
    let i = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
    let src = &evidence["sources"][i];
    if src["kind"] != "git" || src["cite"] != *id {
        return None;
    }
    let (name, args, body) = declaration(src, "number[]")?;
    let [arg] = args.as_slice() else { return None };
    let question = evidence["question"].as_str()?;
    let rows = inputs(question, name)?;
    let checks = rows
        .iter()
        .map(|xs| {
            let (result, after) = evaluate(xs, arg, body)?;
            Some(json!({"input":xs, "result":result,"input_after":after}))
        })
        .collect::<Option<Vec<_>>>()?;
    let checks = json!(checks);
    (checks.to_string().len() <= 600).then_some((i, checks))
}

pub(in crate::whisperbuddy::providers::code_answer) fn add_collections(evidence: &mut Value) {
    if let Some((i, rows)) = compute(evidence) {
        evidence["sources"][i]["array_cases"] = rows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_circuit_guards_are_boolean_and_use_the_correct_receiver() {
        let e = "readings.length > 0 && readings.every(x=>x>=4)";
        for (values, result) in [(&[][..], "false"), (&[5, 3], "false"), (&[4, 6], "true")] {
            assert_eq!(
                evaluate(values, "readings", e),
                Some((result.into(), values.to_vec()))
            );
        }
        assert_eq!(
            evaluate(&[], "a", "a.length === 0 || a.some(x=>x<0)")
                .unwrap()
                .0,
            "true"
        );
        for bad in [
            "a.length && a.every(x=>x>0)",
            "a.length > 0 && b.every(x=>x>0)",
            "a.length > 0 && a.reverse()",
            "a.length > 0 && a.some(x=>x>0) || run()",
        ] {
            assert!(evaluate(&[], "a", bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn extrema_and_sort_preserve_js_empty_results_and_side_effects() {
        let run = |op| evaluate(&[11, 3, -5], "v", op);
        assert_eq!(run("Math.min(...v)"), Some(("-5".into(), vec![11,3,-5])));
        assert_eq!(run("Math.max(...v)").unwrap().0, "11");
        assert_eq!(evaluate(&[], "a", "Math.max(...a)").unwrap().0, "-Infinity");
        assert_eq!(evaluate(&[], "a", "Math.min(...a)").unwrap().0, "Infinity");
        assert_eq!(run("v.sort((i, j) => i - j)[1]"), Some(("3".into(), vec![-5,3,11])));
        assert_eq!(run("v.sort((a,b)=>b-a)[3]"), Some(("undefined".into(), vec![11,3,-5])));
        for bad in ["v.sort()", "v.sort(cmp)", "v.sort((i,j)=>g(i)-j)",
            "v.sort((i,j)=>i-i)", "Math.max(...w)", "Math.min(...v,0)", "v.sort((i,j)=>i-j).pop()"] {
            assert!(run(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn bounded_array_operations_keep_position_and_side_effects() {
        let xs = [4, -2, 4];
        assert_eq!(calculate(&xs, ".reverse()").unwrap().1, xs);
        assert_eq!(calculate(&[4, 3], ".reverse()").unwrap().1, [3, 4]);
        for method in [".reverse()", ".slice().reverse()", ".toReversed()"] {
            let expected = if method == ".reverse()" { vec![9, 8, 2] } else { vec![2, 8, 9] };
            let op = format!("{method}[2]");
            assert_eq!(calculate(&[2, 8, 9], &op), Some(("2".into(), expected)));
            assert_eq!(calculate(&[], &op), Some(("undefined".into(), vec![])));
            for suffix in ["[index]", "[1][0]", "[0] + 1", ".pop()", "[01]"] {
                assert!(calculate(&xs, &format!("{method}{suffix}")).is_none());
            }
        }
        assert_eq!(
            calculate(&[4, 3], ".slice().reverse()").unwrap(),
            ("[3,4]".into(), vec![4, 3])
        );
        assert_eq!(calculate(&xs, ".filter(v => v>0)").unwrap().0, "[4,4]");
        assert_eq!(calculate(&xs, ".map(v=>v+2)").unwrap().0, "[6,0,6]");
        assert_eq!(calculate(&[], ".every(x=>x>2)").unwrap().0, "true");
        assert_eq!(calculate(&xs, ".reduce((s, v) => s+v, 0)").unwrap().0, "6");
        assert_eq!(calculate(&[], ".shift()").unwrap().0, "undefined");
        for bad in [
            ".filter(v=>other(v))",
            ".map(v=>v++)",
            ".reduce((s,v)=>s+v)",
            ".reverse();f()",
        ] {
            assert!(calculate(&xs, bad).is_none());
        }
    }

    #[test]
    fn array_trace_requires_one_known_entry_and_all_literal_inputs() {
        let mut v = json!({"question":"Trace send for [3,0,-1] and []","guide":{"named_code":[1]},
          "sources":[{"cite":1,"kind":"git","file":{"path":"a.ts"},"text":"function send(xs:number[]){return xs.shift();}"}]});
        add_collections(&mut v);
        let rows = &v["sources"][0]["array_cases"];
        assert_eq!(rows[0]["input_after"], json!([0, -1]));
        assert_eq!(rows[0]["result"], "3");
        assert_eq!(rows[1]["result"], "undefined");
        for bad in [
            "Trace send [[2]]",
            "Trace send [x]",
            "Trace send xs[2]",
            "Trace send [1,,2]",
            "Trace send [1][2]",
            "Trace send [1] then expected [2]",
        ] {
            assert!(inputs(bad, "send").is_none());
        }
        v["guide"]["named_code"] = json!([1, 2]);
        assert!(compute(&v).is_none());
    }

    #[test]
    fn a_literal_slice_after_a_sort_reports_the_result_and_the_mutation() {
        let run = |xs: &[i64], e: &str| evaluate(xs, "t", e);
        assert_eq!(run(&[31,28,30], "t.sort((a,b)=>a-b).slice(0, 2)"), Some(("[28,30]".into(), vec![28,30,31])));
        assert_eq!(run(&[31,28,30], "[...t].sort((a,b)=>a-b).slice(0, 2)"), Some(("[28,30]".into(), vec![31,28,30])));
        assert_eq!(run(&[31,28,30], "t.slice().sort((a,b)=>b-a).slice(0,1)"), Some(("[31]".into(), vec![31,28,30])));
        assert_eq!(run(&[1,2,3], "t.reverse().slice(0,2)"), Some(("[3,2]".into(), vec![3,2,1])));
        assert_eq!(run(&[1,2,3], "[...t].reverse().slice(0,2)"), Some(("[3,2]".into(), vec![1,2,3])));
        assert_eq!(run(&[1,2,3], "t.slice(-2)"), Some(("[2,3]".into(), vec![1,2,3])));
        assert_eq!(run(&[1], "t.slice(0, 2)"), Some(("[1]".into(), vec![1])));
        for bad in ["t.slice(n)", "t.slice(0,2,1)", "t.slice(0,2).map(f)", "[...u].sort((a,b)=>a-b)", "t.sort().slice(0,2)", "[...t, 4]"] {
            assert_eq!(run(&[1,2,3], bad), None, "{bad}");
        }
    }
}
