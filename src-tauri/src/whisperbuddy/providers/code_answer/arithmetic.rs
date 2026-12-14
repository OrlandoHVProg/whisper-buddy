//! Deliberately tiny, total evaluator. Only a complete expression in the
//! supported grammar can yield a result. It never interprets arbitrary code,
//! opens files, resolves imports or calls a function supplied by a repository.
use serde_json::{json, Value};

const SAFE: i64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scalar {
    Int(i64),
    Bool(bool),
}
impl Scalar {
    fn number(self) -> Option<i64> {
        if let Self::Int(x) = self {
            Some(x)
        } else {
            None
        }
    }
    fn label(self) -> String {
        match self {
            Self::Int(x) => x.to_string(),
            Self::Bool(b) => b.to_string(),
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
    binding: Option<(&'a str, i64)>,
}

impl Parser<'_> {
    fn take(&mut self, chars: &str) -> bool {
        if let Some(after) = self.rest.trim_start().strip_prefix(chars) {
            self.rest = after;
            true
        } else {
            false
        }
    }

    fn value(&mut self, min: u8, depth: u8) -> Option<Scalar> {
        if depth > 16 {
            return None;
        }
        let mut left = if self.take("(") {
            let v = self.value(0, depth + 1)?;
            self.take(")").then_some(v)?
        } else {
            let token = self
                .rest
                .trim_start()
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()?;
            if !token.is_empty() && self.take(token) {
                match (token, self.binding) {
                    ("true", _) => Scalar::Bool(true),
                    ("false", _) => Scalar::Bool(false),
                    (name, Some((param, v))) if name == param => Scalar::Int(v),
                    _ => Scalar::Int(integer(token)?),
                }
            } else if self.take("-") {
                Scalar::Int(-self.value(5, depth + 1)?.number()?)
            } else {
                return None;
            }
        };
        loop {
            let Some((op, priority)) = [
                ("===", 2),
                ("!==", 2),
                ("<=", 2),
                (">=", 2),
                ("<", 2),
                (">", 2),
                ("+", 3),
                ("-", 3),
                ("*", 4),
                ("/", 4),
                ("%", 4),
            ]
            .into_iter()
            .find(|(op, _)| self.rest.trim_start().starts_with(op)) else {
                break;
            };
            if priority < min {
                break;
            }
            self.take(op);
            let right = self.value(priority + 1, depth + 1)?;
            let (x, y) = (left.number()?, right.number()?);
            left = match op {
                "===" => Scalar::Bool(x == y),
                "!==" => Scalar::Bool(x != y),
                "<" => Scalar::Bool(x < y),
                ">" => Scalar::Bool(x > y),
                "<=" => Scalar::Bool(x <= y),
                ">=" => Scalar::Bool(x >= y),
                "+" => Scalar::Int(x.checked_add(y)?),
                "-" => Scalar::Int(x.checked_sub(y)?),
                "*" => Scalar::Int(x.checked_mul(y)?),
                "/" if x.checked_rem(y)? == 0 => Scalar::Int(x.checked_div(y)?),
                "%" => Scalar::Int(x.checked_rem(y)?),
                _ => return None,
            };
            if matches!(left,Scalar::Int(n) if n.unsigned_abs()>SAFE as u64) {
                return None;
            }
        }
        if min == 0 && self.take("?") {
            let Scalar::Bool(b) = left else { return None };
            let yes = self.value(0, depth + 1)?;
            if !self.take(":") {
                return None;
            }
            let no = self.value(0, depth + 1)?;
            left = if b { yes } else { no };
        }
        Some(left)
    }
}

fn integer(s: &str) -> Option<i64> {
    let s = s.trim();
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.len() > 1 && digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>()
        .ok()
        .filter(|n| n.unsigned_abs() <= SAFE as u64)
}

fn eval(s: &str, binding: Option<(&str, i64)>) -> Option<Scalar> {
    if s.len() > 192 || s.contains("++") || s.contains("--") {
        return None;
    }
    let mut parser = Parser { rest: s, binding };
    let x = parser.value(0, 0)?;
    parser.rest.trim().is_empty().then_some(x)
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

// Only a full JS/TS function with a single numeric argument and one
// return statement. No coercions, floating point, side effects or calls.
fn function(source: &Value) -> Option<(&str, &str, &str)> {
    let path = source["file"]["path"].as_str()?;
    if !path.ends_with(".ts") && !path.ends_with(".js") {
        return None;
    }
    let s = source["text"].as_str()?.trim();
    let (name, tail) = s
        .strip_prefix("export ")
        .unwrap_or(s)
        .strip_prefix("function ")?
        .split_once('(')?;
    let (param, body) = tail.split_once(')')?;
    let param = param
        .trim()
        .strip_suffix(": number")
        .or_else(|| param.trim().strip_suffix(":number"))
        .unwrap_or(param)
        .trim();
    if !identifier(param) || !identifier(name.trim()) || matches!(param, "true" | "false") {
        return None;
    }
    let body = body
        .trim()
        .strip_prefix('{')?
        .strip_suffix('}')?
        .trim()
        .strip_prefix("return ")?;
    if body
        .trim_start_matches([' ', '\t'])
        .starts_with(['\n', '\r'])
    {
        return None;
    }
    Some((name.trim(), param, body.trim().trim_end_matches(';')))
}

pub(super) fn add_examples(evidence: &mut Value) {
    let Some(q) = evidence["question"].as_str().map(str::to_owned) else {
        return;
    };
    let Some(src) = evidence["sources"].as_array_mut() else {
        return;
    };
    let names = src
        .iter()
        .filter(|s| s["kind"] == "git")
        .filter_map(|s| function(s).map(|(n, _, _)| n.to_owned()))
        .collect::<Vec<_>>();
    for source in src.iter_mut().filter(|s| s["kind"] == "git") {
        let Some((name, param, body)) = function(source) else {
            continue;
        };
        if names.iter().filter(|n| n.as_str() == name).count() != 1 {
            continue;
        }
        let mut checks = Vec::new();
        for (i, _) in q.match_indices(&format!("{name}(")) {
            if q[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | '$' | '_')) {
                continue;
            }
            let Some((input, _)) = q[i + name.len() + 1..].split_once(')') else {
                continue;
            };
            let Some(value) = integer(input) else {
                continue;
            };
            if let Some(output) = eval(body, Some((param, value))) {
                checks.push(json!({"call":format!("{name}({value})"),"result":output.label()}));
                if checks.len() == 6 {
                    break;
                }
            }
        }
        if !checks.is_empty() {
            source["checked_examples"] = json!(checks)
        }
    }
}

// Inspect only explicit assertions, not a quoted condition (which may be
// false by design), free text, an assignment or an example of a future rule.
fn false_equation(s: &str, refs: &[usize], sources: &[Value]) -> bool {
    let Some((left, right)) = s
        .split_once(" = ")
        .or_else(|| s.split_once(" → "))
        .or_else(|| s.split_once(" => "))
    else {
        return false;
    };
    let expected = match right.trim() {
        "true" | "verdadero" => "true".into(),
        "false" | "falso" => "false".into(),
        rhs => match integer(rhs) {
            Some(n) => n.to_string(),
            None => return false,
        },
    };
    if let Some(value) = eval(left, None) {
        return value.label() != expected;
    }
    let call = left.split_whitespace().collect::<String>();
    refs.iter()
        .filter_map(|n| sources.get(n - 1))
        .filter_map(|s| s["checked_examples"].as_array())
        .flatten()
        .any(|ex| ex["call"] == call && ex["result"] != expected)
}

pub(super) fn contradiction(text: &str, refs: &[usize], sources: &[Value]) -> bool {
    text.lines().any(|line| {
        let line = line.trim().trim_end_matches('.');
        false_equation(line, refs, sources)
            || line
                .split('`')
                .skip(1)
                .step_by(2)
                .any(|code| false_equation(code, refs, sources))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_precedence_bounds_and_unsupported_operations() {
        assert_eq!(eval("4+2*3", None), Some(Scalar::Int(10)));
        assert_eq!(eval("(4+2)*3", None), Some(Scalar::Int(18)));
        assert_eq!(
            eval("a <= 2 ? 10 : 9", Some(("a", 2))),
            Some(Scalar::Int(10))
        );
        for s in [
            "2/3",
            "3/0",
            "1--1",
            "1.1 + 1",
            "foo()",
            "1;2",
            "1 + n",
            "9007199254740991 * 4",
            "((((((((((((((((((((1))))))))))))))))))))",
            "1 + 2 *",
            "5 % 0",
            "1 === '1'",
        ] {
            assert_eq!(eval(s, None), None, "{s}");
        }
    }
    #[test]
    fn restricted_calls_and_false_equations() {
        let mut e = json!({"question":"fee(12) fee(13) otherfee(1) fee(a) x.fee(7)","sources":[
            {"kind":"git","text":"export function fee(n: number) { return n > 12 ? 4 : 0; }","file":{"path":"a.ts"}},
            {"kind":"git","text":"function f(n) { return read(n); }","file":{"path":"x.js"}}]});
        add_examples(&mut e);
        let sources = e["sources"].as_array().unwrap();
        assert_eq!(
            sources[0]["checked_examples"],
            json!([{"call":"fee(12)","result":"0"},{"call":"fee(13)","result":"4"}])
        );
        assert!(contradiction("Ahora `fee(12) = 4`.", &[1], sources));
        assert!(contradiction("`50 > 50 = true`", &[], sources));
        assert!(!contradiction(
            "`50 > 50` es falso. `50 + 5 = 55`",
            &[],
            sources
        ));
        assert!(!contradiction("`fee(12) = 4`", &[], sources));
        assert!(contradiction("5 + 6 = 19", &[], sources));
    }
}
