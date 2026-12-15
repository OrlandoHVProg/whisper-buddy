//! Deliberately tiny, total evaluator. Only a complete expression in the
//! supported grammar can yield a result. It never interprets arbitrary code,
//! opens files, resolves imports or calls a function supplied by a repository.
use serde_json::{json, Value};

mod collections;
pub(super) use collections::add_collections;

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
    bindings: &'a [(&'a str, i64)],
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

    // No dispatch to a repository function. For rounding, accept a
    // quotient of two atoms only. Parentheses can group their operands.
    fn math(&mut self, depth: u8) -> Option<Scalar> {
        let (op, tail) = self.rest.split_once('(')?;
        let op = op.trim();
        self.rest = tail;
        if matches!(op, "max" | "min" | "abs") {
            let a = self.value(0, depth + 1)?.number()?;
            let n = if op == "abs" {
                a.checked_abs()?
            } else {
                if !self.take(",") {
                    return None;
                }
                let b = self.value(0, depth + 1)?.number()?;
                if op == "min" {
                    a.min(b)
                } else {
                    a.max(b)
                }
            };
            return self.take(")").then_some(Scalar::Int(n));
        }
        if !matches!(op, "floor" | "ceil" | "trunc" | "round") {
            return None;
        }
        let a = self.value(7, depth + 1)?.number()?;
        if !self.take("/") {
            return None;
        }
        let b = self.value(7, depth + 1)?.number()?;
        if b == 0 || !self.take(")") {
            return None;
        }
        let x = a as f64 / b as f64;
        let rounded = match op {
            "floor" => x.floor(),
            "ceil" => x.ceil(),
            "trunc" => x.trunc(),
            // JavaScript half ties go towards positive infinity.
            _ if x - x.floor() >= 0.5 => x.ceil(),
            _ => x.floor(),
        };
        if rounded == 0.0 && x.is_sign_negative() {
            return None;
        }
        Some(Scalar::Int(rounded as i64))
    }

    fn value(&mut self, min: u8, depth: u8) -> Option<Scalar> {
        if depth > 16 {
            return None;
        }
        let mut left = if self.take("Math.") {
            self.math(depth)?
        } else if self.take("!") {
            let Scalar::Bool(b) = self.value(7, depth + 1)? else {
                return None;
            };
            Scalar::Bool(!b)
        } else if self.take("(") {
            let v = self.value(0, depth + 1)?;
            self.take(")").then_some(v)?
        } else {
            let token = self
                .rest
                .trim_start()
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()?;
            if !token.is_empty() && self.take(token) {
                match token {
                    "true" => Scalar::Bool(true),
                    "false" => Scalar::Bool(false),
                    _ => Scalar::Int(
                        self.bindings
                            .iter()
                            .find_map(|&(name, v)| (name == token).then_some(v))
                            .or_else(|| integer(token))?,
                    ),
                }
            } else if self.take("-") {
                Scalar::Int(-self.value(7, depth + 1)?.number()?)
            } else {
                return None;
            }
        };
        loop {
            let Some((op, priority)) = [
                ("||", 1),
                ("&&", 2),
                ("===", 3),
                ("!==", 3),
                ("<=", 4),
                (">=", 4),
                ("<", 4),
                (">", 4),
                ("+", 5),
                ("-", 5),
                ("*", 6),
                ("/", 6),
                ("%", 6),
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
            if matches!(op, "&&" | "||") {
                let (Scalar::Bool(x), Scalar::Bool(y)) = (left, right) else {
                    return None;
                };
                left = Scalar::Bool(if op == "&&" { x && y } else { x || y });
                continue;
            }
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

fn eval(s: &str, bindings: &[(&str, i64)]) -> Option<Scalar> {
    if s.len() > 192 || s.contains("++") || s.contains("--") {
        return None;
    }
    let mut parser = Parser { rest: s, bindings };
    let x = parser.value(0, 0)?;
    parser.rest.trim().is_empty().then_some(x)
}

// Labels in simple conditional returns are values, not expressions.
// Preserve the quotes to distinguish a string from a boolean or number.
fn example_label(expr: &str, bindings: &[(&str, i64)]) -> Option<String> {
    if !expr.contains(['\'', '"']) {
        return eval(expr, bindings).map(Scalar::label);
    }
    fn label(s: &str) -> Option<&str> {
        let s = s.trim();
        let q = s.chars().next()?;
        if !matches!(q, '\'' | '"') {
            return None;
        }
        let inner = s.strip_prefix(q)?.strip_suffix(q)?;
        (inner.len() <= 32
            && inner
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-')))
        .then_some(s)
    }
    let (condition, rest) = expr.split_once('?')?;
    let (yes, no) = rest.split_once(':')?;
    let (yes, no) = (label(yes)?, label(no)?);
    let Scalar::Bool(predicate) = eval(condition, bindings)? else {
        return None;
    };
    Some(if predicate { yes } else { no }.to_owned())
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !matches!(
            s,
            "true" | "false" | "null" | "this" | "arguments" | "eval" | "super"
        )
}

const MAX_PARAMS: usize = 3;

// Only a full JS/TS function with one to three numeric parameters and one
// return statement. Only integer results, booleans and whitelisted Math operations.
fn function(source: &Value) -> Option<(&str, Vec<&str>, &str)> {
    declaration(source, false)
}

fn declaration(source: &Value, array: bool) -> Option<(&str, Vec<&str>, &str)> {
    let path = source["file"]["path"].as_str()?;
    let ts = path.ends_with(".ts");
    if !ts && !path.ends_with(".js") {
        return None;
    }
    let s = source["text"].as_str()?.trim();
    let (name, tail) = s
        .strip_prefix("export ")
        .unwrap_or(s)
        .strip_prefix("function ")?
        .split_once('(')?;
    let name = name.trim();
    if !identifier(name) {
        return None;
    }
    let (params, body) = tail.split_once(')')?;
    let mut names = Vec::new();
    for param in params.split(',') {
        let param = match param.split_once(':') {
            Some((param, ty)) if ts && ty.trim() == if array { "number[]" } else { "number" } => {
                param.trim()
            }
            Some(_) => return None,
            None => param.trim(),
        };
        if names.len() == MAX_PARAMS
            || !identifier(param)
            || param == "Math"
            || name == "Math"
            || param == name
            || names.contains(&param)
        {
            return None;
        }
        names.push(param);
    }
    let (annotation, body) = body.split_once('{')?;
    if !annotation.trim().is_empty() {
        let ty = annotation.trim().strip_prefix(':')?.trim();
        if !ts || !(matches!(ty, "number" | "boolean") || array && ty == "number[]") {
            return None;
        }
    }
    let body = body
        .trim()
        .strip_suffix('}')?
        .trim()
        .strip_prefix("return ")?;
    // A JS line terminator here ends the return statement.
    if body
        .chars()
        .take_while(|c| c.is_whitespace())
        .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
    {
        return None;
    }
    let body = body.trim();
    Some((name, names, body.strip_suffix(';').unwrap_or(body)))
}

fn arguments(input: &str) -> Option<Vec<i64>> {
    let mut args = Vec::new();
    for arg in input.split(',') {
        if args.len() == MAX_PARAMS {
            return None;
        }
        args.push(integer(arg)?);
    }
    Some(args)
}

fn call_label(name: &str, args: &[i64]) -> String {
    let args = args
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    format!("{name}({args})")
}

fn standalone_call(before: &str, after: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '$' | '_' | '#');
    !before.ends_with(word)
        && !before.trim_end().ends_with('.')
        && !before.trim_end().ends_with("::")
        && before.trim_end().rsplit(|c: char| !word(c)).next() != Some("new")
        && !after.starts_with(word)
        && !after.starts_with(['(', '['])
        && !after.starts_with("?.")
        && !after.strip_prefix('.').is_some_and(|s| s.starts_with(word))
}

// Count potential definitions independently of the evaluator. Even a clipped
// declaration or an unsupported implementation can make a bare call ambiguous.
fn declared_names(text: &str) -> impl Iterator<Item = &str> {
    let tokens = text
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
        .filter(|s| !s.is_empty());
    tokens
        .clone()
        .zip(tokens.skip(1))
        .filter_map(|(keyword, name)| {
            matches!(keyword, "function" | "const" | "let" | "var" | "class").then_some(name)
        })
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
        .filter_map(|s| s["text"].as_str())
        .flat_map(declared_names)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for source in src.iter_mut().filter(|s| s["kind"] == "git") {
        let Some((name, params, body)) = function(source) else {
            continue;
        };
        if names.iter().filter(|n| n.as_str() == name).count() != 1 {
            continue;
        }
        let mut checks = Vec::new();
        for (i, _) in q.match_indices(&format!("{name}(")) {
            let Some((input, after)) = q[i + name.len() + 1..].split_once(')') else {
                continue;
            };
            if !standalone_call(&q[..i], after) {
                continue;
            }
            let Some(args) = arguments(input).filter(|args| args.len() == params.len()) else {
                continue;
            };
            let bindings = params
                .iter()
                .copied()
                .zip(args.iter().copied())
                .collect::<Vec<_>>();
            if let Some(output) = example_label(body, &bindings) {
                checks.push(json!({"call":call_label(name, &args),"result":output}));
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

// Only infer a contiguous list for one named, single-argument function.
// Never split a decimal comma, a date, an interval or a literal array.
fn series(q: &str, name: &str) -> Option<Vec<i64>> {
    let q = q.replace('`', " ");
    if q.contains(['[', ']', '(', ')', '%', '/', '\\', '#', '$', '=', ':'])
        || !q
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| w == name)
    {
        return None;
    }
    let numeric = |c: char| c.is_ascii_digit();
    let mut start = q.find(numeric)?;
    if q[..start].ends_with('-') {
        start -= 1;
    }
    let prefix = q[..start].trim_end();
    let marker = prefix.split_whitespace().next_back()?.to_ascii_lowercase();
    if !matches!(
        marker.as_str(),
        "para"
            | "con"
            | "for"
            | "at"
            | "with"
            | "on"
            | "inputs"
            | "recibir"
            | "recibe"
            | "passing"
            | "pasar"
            | "values"
            | "valores"
            | "entradas"
            | "de"
            | "of"
    ) {
        return None;
    }
    let end = q.rfind(numeric)? + 1;
    if q[end..].starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '+' | '-')) {
        return None;
    }
    let mut items = Vec::new();
    let mut rest = &q[start..end];
    loop {
        let digits = rest.strip_prefix('-').unwrap_or(rest);
        let width = digits.bytes().take_while(u8::is_ascii_digit).count();
        let size = rest.len() - digits.len() + width;
        items.push(integer(&rest[..size])?);
        if items.len() > 6 {
            return None;
        }
        rest = &rest[size..];
        if rest.is_empty() {
            break;
        }
        let more = rest.strip_prefix(", ").or_else(|| rest.strip_prefix("; "));
        rest = more.or_else(|| rest.strip_prefix(' '))?.trim_start();
        let joined = rest
            .strip_prefix("y ")
            .or_else(|| rest.strip_prefix("and "));
        if more.is_none() && joined.is_none() {
            return None;
        }
        rest = joined.unwrap_or(rest);
    }
    (items.len() >= 2).then_some(items)
}

// Bind positional tuples only as a complete list, without other numeric
// quantities or embedded calls. A single tuple can be a range or coordinate.
fn input_rows(q: &str, name: &str, arity: usize) -> Option<Vec<Vec<i64>>> {
    if arity == 1 {
        return Some(series(q, name)?.into_iter().map(|n| vec![n]).collect());
    }
    let q = q.replace('`', " ");
    if q.contains(['[', ']', '%', '$', '#', '/', '=', '\\', ':'])
        || !q
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| w == name)
    {
        return None;
    }
    let (prefix, mut rest) = q.split_once('(')?;
    if prefix.contains(|c: char| c.is_ascii_digit() || c == ')')
        || !matches!(
            prefix
                .split_whitespace()
                .next_back()?
                .to_ascii_lowercase()
                .as_str(),
            "con" | "para" | "on" | "for" | "at" | "with" | "inputs" | "entradas"
        )
    {
        return None;
    }
    let mut rows = Vec::new();
    loop {
        let (row, tail) = rest.split_once(')')?;
        let args = arguments(row)?;
        if args.len() != arity || rows.len() >= 6 {
            return None;
        }
        rows.push(args);
        let Some((sep, next)) = tail.split_once('(') else {
            return (rows.len() >= 2 && !tail.contains(|c: char| c.is_ascii_digit() || c == ')'))
                .then_some(rows);
        };
        if !matches!(sep.trim(), "," | ";" | "y" | "and" | ", and") {
            return None;
        }
        rest = next;
    }
}

// Bind the list to a declaration before checking whether we can evaluate it.
// A failed evaluation of the caller never makes its inputs the callee's.
pub(super) fn add_series(evidence: &mut Value) {
    let Some(q) = evidence["question"].as_str() else {
        return;
    };
    let Some(src) = evidence["sources"].as_array() else {
        return;
    };
    let named = |text: &str, name: &str| {
        text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
            .any(|w| w == name)
    };
    let declarations: Vec<_> = src
        .iter()
        .filter(|s| s["kind"] == "git")
        .filter_map(|s| s["text"].as_str())
        .flat_map(declared_names)
        .collect();
    let unique = |name: &str| declarations.iter().filter(|&&n| n == name).count() == 1;
    let prefix = q
        .split_once(|c: char| c.is_ascii_digit())
        .map_or(q, |(s, _)| s);
    let before: Vec<_> = declarations
        .iter()
        .filter(|&&name| named(prefix, name))
        .collect();
    let mut subjects = declarations
        .iter()
        .copied()
        .filter(|name| named(if before.is_empty() { q } else { prefix }, name));
    let Some(name) = subjects.next() else { return };
    if subjects.next().is_some() || !unique(name) {
        return;
    }
    let Some((index, (_, params, body))) = src
        .iter()
        .enumerate()
        .filter(|(_, s)| s["kind"] == "git" && s.get("checked_examples").is_none())
        .filter_map(|(i, s)| Some((i, function(s)?)))
        .find(|(_, f)| f.0 == name)
    else {
        return;
    };
    let Some(rows) = input_rows(q, name, params.len()) else {
        return;
    };
    let labels = |params: &[&str], body: &str, name: &str, rows: &[Vec<i64>]| {
        rows.iter()
            .map(|args| {
                let bindings: Vec<_> = params.iter().copied().zip(args.iter().copied()).collect();
                let result = example_label(body, &bindings)?;
                Some(json!({"call":call_label(name,args),"result":result}))
            })
            .collect::<Option<Vec<_>>>()
    };
    if let Some(values) = labels(&params, body, name, &rows) {
        evidence["sources"][index]["input_series"] = json!(values);
        return;
    }
    // A single resolved edge supplies the only permitted helper. Parse the
    // enclosing expression too, so min/max, rounding and offsets cannot
    // accidentally become part of the arguments passed to the callee.
    let Some(edges) = evidence["guide"]["check_calls"].as_array() else { return };
    let mut calls = edges.iter().filter(|edge| edge[0] == index + 1).filter_map(|edge| {
        let target = usize::try_from(edge[1].as_u64()?.checked_sub(1)?).ok()?;
        let source = src.get(target)?;
        if source["kind"] != "git" || source.get("checked_examples").is_some() {
            return None;
        }
        let (helper, arguments, expression) = function(source)?;
        if helper == name || !unique(helper) || params.contains(&helper) {
            return None;
        }
        Some((target, arguments, expression, helper_call(body, helper)?, helper))
    });
    let Some((target, arguments, expression, (prefix, args, suffix), helper)) = calls.next() else {
        return;
    };
    if calls.next().is_some() || args.len() != arguments.len() {
        return;
    }
    let bindings = |row: &[i64]| params.iter().copied().zip(row.iter().copied()).collect::<Vec<_>>();
    let mapped = rows.iter().map(|row| {
        let vars = bindings(row);
        args.iter().map(|expr| eval(expr, &vars)?.number()).collect::<Option<Vec<_>>>()
    }).collect::<Option<Vec<_>>>();
    let Some(mapped) = mapped else { return };
    let Some(values) = labels(&arguments, expression, helper, &mapped) else { return };
    let mut caller = values.clone();
    for (row, inputs) in caller.iter_mut().zip(&rows) {
        row["call"] = json!(call_label(name, inputs));
        if !prefix.is_empty() || !suffix.is_empty() {
            let Some(n) = row["result"].as_str().and_then(integer) else { return };
            let Some(value) = eval(&format!("{prefix}({n}){suffix}"), &bindings(inputs)) else { return };
            row["result"] = json!(value.label());
        }
    }
    evidence["sources"][index]["input_series"] = json!(caller);
    evidence["sources"][target]["input_series"] = json!(values);
}

// Only unconditional calls can provide a trace for every input. Both the
// arguments and the full remaining expression must pass the bounded parser.
fn helper_call<'a>(expr: &'a str, name: &str) -> Option<(&'a str, Vec<&'a str>, &'a str)> {
    if expr.len() > 192 || expr.contains(['?', '|', '&', '"', '\'']) {
        return None;
    }
    let mut starts = expr.match_indices(name).filter_map(|(i, _)| {
        let prefix = &expr[..i];
        let tail = expr[i + name.len()..].trim_start().strip_prefix('(')?;
        if prefix.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'))
            || prefix.trim_end().ends_with('.') {
            return None;
        }
        Some((prefix, tail))
    });
    let (prefix, tail) = starts.next()?;
    if starts.next().is_some() {
        return None;
    }
    let mut depth = 0;
    let mut start = 0;
    let mut args = Vec::new();
    for (i, ch) in tail.char_indices() {
        match ch {
            '(' => depth += 1,
            ',' | ')' if depth == 0 => {
                if args.len() == MAX_PARAMS { return None; }
                args.push(&tail[start..i]);
                start = i + 1;
                if ch == ')' {
                    return Some((prefix.trim_end(), args, tail[start..].trim_start()));
                }
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

// For an unlabelled answer about two named functions, require a single
// quoted change to the caller. Reuse the same bounded evaluator on a copy
// without old traces. A different signature or unsupported operation fails
// closed. Generated text never becomes a source of current behaviour.
pub(super) fn helper_change(evidence: &Value, root: usize, helper: usize, text: &str) -> Option<Value> {
    let source = evidence["sources"].get(root)?;
    let (name, params, old) = function(source)?;
    let mut snippets = text.split('`').skip(1).step_by(2)
        .map(str::trim).filter(|s| s.contains("return "));
    let snippet = snippets.next()?;
    if snippets.next().is_some() || snippet.contains(['\n', '\r']) { return None; }
    let mut changed = evidence.clone();
    for src in changed["sources"].as_array_mut()? {
        src.as_object_mut()?.remove("input_series");
    }
    let declaration = if let Some(expr) = snippet.strip_prefix("return ") {
        format!("function {name}({}){{return {expr}}}", params.join(","))
    } else {
        snippet.to_owned()
    };
    changed["sources"][root]["text"] = json!(declaration);
    let (target, args, new) = function(&changed["sources"][root])?;
    if target != name || params != args || old == new { return None; }
    add_series(&mut changed);
    let proposed = &changed["sources"][root];
    if changed["sources"][helper]["input_series"].as_array()?.is_empty()
        || !source["input_series"].as_array()?.iter().map(|r| &r["call"])
            .eq(proposed["input_series"].as_array()?.iter().map(|r| &r["call"]))
    {
        return None;
    }
    Some(proposed.clone())
}

// Check a single replacement returned by the model. Never run model or
// repository code: only the bounded scalar grammar above can produce a row.
pub(super) fn replay(source: &Value, answer: &str) -> Option<Result<String, super::Rejection>> {
    let (name, params, original) = function(source)?;
    if answer.contains("``") || answer.contains("\\`") || answer.matches('`').count() % 2 != 0 {
        return None;
    }
    let fields = super::fields::field_lines(answer);
    let mut fixes = fields.iter().filter_map(|line| {
        let (key, body) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case("FIX").then_some(body)
    });
    let fix = fixes.next().unwrap_or(answer);
    if fixes.next().is_some() {return None;}
    let mut expressions = fix
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|s| s.trim().strip_prefix("return "));
    let first = expressions.next()?;
    if expressions.next().is_some() || first.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let replacement = first.trim().strip_suffix(';')?.trim();
    if replacement == original.trim() {
        return None;
    }
    let mut rows = Vec::new();
    let examples = source["input_series"]
        .as_array()
        .or_else(|| source["checked_examples"].as_array())?;
    for c in examples {
        let call = c["call"].as_str()?;
        let inputs = arguments(
            call.strip_prefix(name)?
                .strip_prefix('(')?
                .strip_suffix(')')?,
        )?;
        if inputs.len() != params.len() || call_label(name, &inputs) != call {
            return None;
        }
        let bindings: Vec<_> = params.iter().copied().zip(inputs).collect();
        let now = example_label(original, &bindings)?;
        let then = example_label(replacement, &bindings)?;
        if now != c["result"].as_str()? {
            return None;
        }
        // Only a clearly labelled, affirmative, single result may override
        // display of a trace. Do not equate an expected rule with the fix.
        for line in &fields {
            let Some((label, claim)) = line.split_once(':') else {
                continue;
            };
            let value = match label.trim().to_lowercase().as_str() {
                "now" | "current" | "actual" | "hoy" | "before" | "antes" => &now,
                "check" | "after" | "después" | "after the fix" | "tras el cambio" | "proposed"
                | "propuesto" => &then,
                _ => continue,
            };
            // Check every explicit call/result arrow in a labelled list,
            // not just its first equation. Ignore surrounding prose.
            for pair in claim
                .split('`')
                .skip(1)
                .collect::<Vec<_>>()
                .windows(3)
                .step_by(2)
            {
                if matches!(pair[1].trim(), "→" | "->")
                    && pair[0].split_whitespace().collect::<String>() == call
                    && scalar_label(pair[2]).is_some_and(|got| {
                        scalar_label(value).is_some_and(|expected| expected != got)
                    })
                {
                    return Some(Err(super::Rejection::Calculation));
                }
            }
            let Some((lhs, rhs)) = assertion(claim) else {
                continue;
            };
            if lhs == call
                && scalar_label(rhs)
                    .is_some_and(|got| scalar_label(value).is_some_and(|v| got != v))
            {
                return Some(Err(super::Rejection::Calculation));
            }
        }
        rows.push(format!("`{call}`  `{now}` → `{then}`"));
    }
    (!rows.is_empty()).then(|| Ok(rows.join("  \n")))
}

fn scalar_label(s: &str) -> Option<Scalar> {
    match s.trim() {
        "true" | "verdadero" => Some(Scalar::Bool(true)),
        "false" | "falso" => Some(Scalar::Bool(false)),
        rhs => integer(rhs).map(Scalar::Int),
    }
}

// Read only affirmative, standalone results. A quoted counterexample,
// predicate or a hypothetical is not a claim about the current program.
fn assertion(line: &str) -> Option<(&str, &str)> {
    let line = line.trim().trim_end_matches('.').trim();
    let line = if let Some((label, quoted)) = line.split_once('`') {
        if !matches!(
            label
                .trim()
                .trim_end_matches(':')
                .trim()
                .to_lowercase()
                .as_str(),
            "" | "ahora"
                | "hoy"
                | "actualmente"
                | "resultado"
                | "salida"
                | "actual"
                | "now"
                | "today"
                | "currently"
                | "result"
                | "output"
                | "current"
        ) {
            return None;
        }
        let quoted = quoted.strip_suffix('`')?;
        for sep in ["` returns `", "` devuelve `", "` da `"] {
            if let Some((call, value)) = quoted.split_once(sep) {
                return Some((call, value));
            }
        }
        if quoted.contains('`') {
            return None;
        }
        quoted
    } else {
        line
    };
    let (a, b) = line.rsplit_once('=')?;
    if a.ends_with(['=', '!', '<', '>']) {
        return None;
    }
    Some((a.trim(), b.trim()))
}

// Sum of integer contributions with optional input annotations. Only accept
// complete terms and integer annotations, never arbitrary prose or JS.
fn contributions(expr: &str) -> Option<Scalar> {
    if expr.len() > 512 || !expr.contains(" + ") {
        return None;
    }
    let mut total = 0_i64;
    for term in expr.split(" + ") {
        let n = if let Some((n, note)) = term.split_once(" (") {
            let label = note.strip_suffix(')')?;
            integer(
                label
                    .strip_prefix("for ")
                    .or_else(|| label.strip_prefix("para "))?,
            )?;
            integer(n)?
        } else {
            integer(term)?
        };
        total = total.checked_add(n)?;
        if total.unsigned_abs() > SAFE as u64 {
            return None;
        }
    }
    Some(Scalar::Int(total))
}

fn contradicts(left: &str, right: &str, refs: &[usize], sources: &[Value]) -> bool {
    let Some(expected) = scalar_label(right) else {
        return false;
    };
    let differs = |v| {
        matches!(
            (v, expected),
            (Scalar::Bool(_), Scalar::Bool(_)) | (Scalar::Int(_), Scalar::Int(_))
        ) && v != expected
    };
    if scalar_label(left).is_some() {
        return false;
    }
    if let Some(value) = eval(left, &[]).or_else(|| contributions(left)) {
        return differs(value);
    }
    let Some((name, input)) = left.strip_suffix(')').and_then(|s| s.split_once('(')) else {
        return false;
    };
    let Some(args) = arguments(input) else {
        return false;
    };
    let call = call_label(name.trim(), &args);
    refs.iter()
        .filter_map(|n| sources.get(n.checked_sub(1)?))
        .flat_map(|s| {
            ["checked_examples", "input_series"]
                .into_iter()
                .filter_map(move |key| s[key].as_array())
        })
        .flatten()
        .filter(|ex| ex["call"] == call)
        .filter_map(|ex| scalar_label(ex["result"].as_str()?))
        .any(differs)
}

// A subsequent recommendation does not qualify the result that preceded it.
// Stay conservative when the surrounding sentences could negate the example.
fn first_result(text: &str) -> Option<&str> {
    let (first, rest) = text.split_once('.').or_else(|| text.split_once('\n'))?;
    let next = rest
        .split_whitespace()
        .next()?
        .trim_end_matches(':')
        .to_lowercase();
    matches!(
        next.as_str(),
        "fix"
            | "use"
            | "replace"
            | "change"
            | "apply"
            | "instead"
            | "propose"
            | "cambia"
            | "sustituye"
            | "reemplaza"
            | "usa"
            | "propongo"
            | "corrige"
            | "propuesta"
            | "proposal"
    )
    .then_some(first)
}

// An opening "`call` returns `n` by calling ..." makes a concrete claim.
// Never scan arbitrary substrings: the same words following a negation,
// counterexample or proposed change need not refer to current code.
fn opening_claim(text: &str) -> Option<(&str, &str)> {
    let (intro, rest) = text.trim_start().split_once('`')?;
    if !matches!(
        intro.trim().trim_end_matches(':').to_lowercase().as_str(),
        "" | "currently" | "current" | "actualmente" | "hoy" | "actual"
    ) {
        return None;
    }
    let (call, rest) = rest.split_once('`')?;
    let (verb, rest) = rest.split_once('`')?;
    if !matches!(
        verb.trim(),
        "returns" | "produces" | "yields" | "devuelve" | "produce" | "da"
    ) {
        return None;
    }
    let (result, suffix) = rest.split_once('`')?;
    let tail = suffix.trim_start();
    if tail.is_empty()
        || tail.starts_with(". ")
        || tail == "."
        || [
            " by calling ",
            " invoking ",
            " via ",
            " al llamar ",
            " invocando ",
            " mediante ",
        ]
        .iter()
        .any(|phrase| suffix.starts_with(phrase))
    {
        return Some((call, result));
    }
    None
}

// A single inline span can contain several results. Walk whole calls so
// commas inside argument lists are never interpreted as row separators.
// Reject the parse, including earlier rows, if any qualifier is ambiguous.
fn wrong_opening_series(text: &str, refs: &[usize], sources: &[Value]) -> Option<bool> {
    let (mut series, tail) = text.trim_start().strip_prefix('`')?.split_once('`')?;
    let tail = tail.trim_start();
    if series.len() > 1024 || !(tail.is_empty() || tail == "." || tail.starts_with(". ")) {
        return None;
    }
    let mut wrong = false;
    let mut count = 0;
    loop {
        let end = series.find(')')? + 1;
        let (call, rest) = series.split_at(end);
        let (name, args) = call.strip_suffix(')')?.split_once('(')?;
        if !identifier(name.trim()) {
            return None;
        }
        arguments(args)?;
        let value = rest.trim_start().strip_prefix([':', '='])?;
        let (raw, next) = value.split_once([',', ';']).unwrap_or((value, ""));
        scalar_label(raw.trim())?;
        wrong |= contradicts(call, raw.trim(), refs, sources);
        count += 1;
        if next.is_empty() {
            return (count > 1).then_some(wrong);
        }
        series = next.trim_start();
    }
}

// A complete labelled list of pure equations. Keep the decimal point in
// Math.* and avoid interpreting a quoted mistake, question or conditional.
fn wrong_equations(line: &str) -> Option<bool> {
    let (label, body) = line.split_once(':')?;
    if !matches!(
        label.trim().to_lowercase().as_str(),
        "codigo"
            | "código"
            | "code"
            | "cálculo"
            | "calculation"
            | "actual"
            | "current"
            | "now"
            | "rule"
            | "regla"
            | "nota"
            | "policy"
            | "note"
            | "resultado"
            | "output"
    ) {
        return None;
    }
    let mut tail = body.trim().trim_end_matches('.').trim();
    let mut wrong = false;
    loop {
        let (expr, rest) = tail.strip_prefix('`')?.split_once('`')?;
        let (lhs, rhs) = assertion(expr)?;
        eval(lhs, &[])?;
        scalar_label(rhs)?;
        wrong |= contradicts(lhs, rhs, &[], &[]);
        if rest.is_empty() {
            return Some(wrong);
        }
        tail = rest.trim_start().strip_prefix([',', ';'])?.trim_start();
    }
}

pub(super) fn contradiction(text: &str, refs: &[usize], sources: &[Value]) -> bool {
    if text.lines().any(|line| wrong_equations(line) == Some(true))
        || wrong_opening_series(text, refs, sources) == Some(true)
    {
        return true;
    }
    let wrong = |(a, b)| contradicts(a, b, refs, sources);
    if opening_claim(text).is_some_and(wrong) {
        return true;
    }
    if first_result(text).and_then(assertion).is_some_and(wrong) {
        return true;
    }
    // Explicit current/result labels remain assertions alongside an
    // explanation. Require annotation syntax when reading individual sums.
    for line in text.lines() {
        let Some((label, body)) = line.split_once(':') else {
            continue;
        };
        if matches!(
            label.trim().to_lowercase().as_str(),
            "current" | "actual" | "hoy" | "currently" | "resultado" | "output"
        ) && assertion(body).is_some_and(wrong)
        {
            return true;
        }
        if (label.trim().starts_with("For `[") || label.trim().starts_with("Para `["))
            && assertion(body).is_some_and(|(a, b)| contributions(a).is_some() && wrong((a, b)))
        {
            return true;
        }
    }
    // A standalone arithmetic result attributed to a rule can still be
    // impossible. Never compare a rule's hypothetical function result to Git.
    for sentence in text.split(['.', '\n']) {
        if let Some((_, body)) = sentence.split_once(':').filter(|(label, _)| {
            matches!(
                label.trim().to_lowercase().as_str(),
                "policy" | "rule" | "regla" | "norma" | "arithmetic" | "cálculo"
            )
        }) {
            if let Some((a, b)) = assertion(body) {
                if contradicts(a, b, &[], &[]) {
                    return true;
                }
            }
        }
    }
    let statements = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(assertion);
    // Do not detach a multiline example from a qualifying lead-in or verdict.
    statements.clone().all(|s| s.is_some()) && statements.flatten().any(wrong)
}

fn single_return(fix: &str) -> Option<&str> {
    let mut snippets = fix
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|s| s.trim().strip_prefix("return "));
    let expr = snippets.next()?.trim_end_matches(';');
    (snippets.next().is_none() && !expr.contains(['\n', '\r'])).then_some(expr)
}

fn result_label(raw: &str) -> Option<String> {
    if matches!(raw, "undefined" | "Infinity" | "-Infinity") {
        return Some(raw.to_owned());
    }
    if let Some(value) = scalar_label(raw) {
        Some(value.label())
    } else {
        Some(json!(serde_json::from_str::<Vec<i64>>(raw).ok()?).to_string())
    }
}

pub(super) fn trace_result(row: &Value) -> Option<String> {
    match &row["result"] {
        Value::String(label) => Some(label.clone()),
        v @ (Value::Bool(_) | Value::Number(_) | Value::Array(_)) => Some(v.to_string()),
        _ => None,
    }
}

// Bind input/output assertions to the actual arguments before comparing
// values. Never treat a bracketed number as a reference or evaluate prose.
fn array_assertions(source: &Value, claim: &str, expression: Option<&str>) -> Option<bool> {
    let rows = source["array_cases"].as_array()?;
    let (_, args, _) = declaration(source, true)?;
    let mut matched = vec![false; rows.len()];
    for line in claim.lines() {
        let mut line = line.trim().trim_start_matches("- ").trim_start();
        while let Some((input, tail)) = line.strip_prefix('`').and_then(|s| s.split_once('`')) {
            let arrow = tail.trim_start();
            let Some(result) = arrow.strip_prefix('→').or_else(|| arrow.strip_prefix("->"))
            else {
                break;
            };
            let (raw, rest) = result.trim_start().strip_prefix('`')?.split_once('`')?;
            let rest = rest.trim_start();
            if !rest.is_empty() && !rest.starts_with([',', ';', '.']) && !rest.starts_with("[cite ")
            {
                break;
            }
            line = rest.trim_start_matches([',', ';', '.']).trim_start();
            let xs = serde_json::from_str::<Vec<i64>>(input).ok()?;
            let input = json!(xs);
            // Explicit pairs may be restated in any order.
            for (i, row) in rows.iter().enumerate().filter(|(_, r)| r["input"] == input) {
                let actual = if let Some(expr) = expression {
                    collections::evaluate(&xs, args.first()?, expr)?.0
                } else {
                    trace_result(row)?
                };
                if actual != result_label(raw)? {
                    return Some(false);
                }
                matched[i] = true;
            }
        }
    }
    matched.into_iter().all(|m| m).then_some(true)
}

// Bind a name or a single bare argument to this exact declaration. Use
// the same key for duplicate detection and numeric consistency checks.
pub(super) fn example_input(source: &Value, raw: &str) -> Option<Vec<i64>> {
    if let Some(n) = integer(raw) {
        return Some(vec![n]);
    }
    let (name, args, _) = function(source)?;
    let inputs = arguments(raw.trim().strip_prefix(name)?.trim_start()
        .strip_prefix('(')?.strip_suffix(')')?)?;
    (inputs.len() == args.len()).then_some(inputs)
}

// An explicit input/result pair is checkable independently of the order
// or presence of other examples. Leave unknown inputs and prose alone.
fn scalar_assertions(source: &Value, claim: &str, expression: Option<&str>) -> Option<bool> {
    let rows = source["input_series"].as_array().or_else(|| source["checked_examples"].as_array())?;
    let (_, params, _) = function(source)?;
    let mut matched = vec![false; rows.len()];
    let parts: Vec<_> = claim.split('`').collect();
    for pair in parts.windows(5).step_by(2) {
        if !matches!(pair[2].trim(), "→" | "->") {
            continue;
        }
        let prefix = pair[0].trim_end_matches([' ', '\t']);
        if !prefix.is_empty() && !prefix.ends_with([',', ';', ':', '\n', '/']) {
            continue;
        }
        let rest = pair[4].trim_start();
        if rest.starts_with(['+', '-', '*', '%', '=', '→']) || rest.starts_with('/') && !rest.starts_with("/ ") {
            continue;
        }
        let (Some(input), Some(result)) = (example_input(source, pair[1]), scalar_label(pair[3])) else {
            continue;
        };
        if input.len() != params.len() { continue; }
        for (i, row) in rows.iter().enumerate() {
            if example_input(source, row["call"].as_str()?)? != input { continue; }
            let expected = if let Some(expr) = expression {
                let bindings: Vec<_> = params.iter().copied().zip(input.iter().copied()).collect();
                eval(expr, &bindings)
            } else {
                scalar_label(row["result"].as_str()?)
            };
            let Some(expected) = expected else { continue; };
            if expected != result { return Some(false); }
            matched[i] = true;
        }
    }
    (!rows.is_empty() && matched.into_iter().all(|m| m)).then_some(true)
}

// Check explicit pairs first, then a complete list of quoted results.
pub(super) fn check_list(source: &Value, claim: &str, change: Option<&str>) -> Option<bool> {
    let replacement = match change {
        Some(fix) => Some(single_return(fix).or_else(|| {
            // A single quoted array expression is also unambiguous. The
            // bounded evaluator must consume its entire contents.
            let (_, rest) = fix.split_once('`')?;
            let (expr, end) = rest.split_once('`')?;
            (source["array_cases"].is_array() && !end.contains('`')).then_some(expr)
        })?),
        None => None,
    };
    if let Some(result) = scalar_assertions(source, claim, replacement)
        .or_else(|| array_assertions(source, claim, replacement)) {
        return Some(result);
    }
    let claim = claim
        .split_once("[cite ")
        .map_or(claim, |(before, _)| before)
        .trim()
        .trim_end_matches('.')
        .trim();
    let mut values = Vec::new();
    let mut tail = claim;
    loop {
        let (value, rest) = tail.strip_prefix('`')?.split_once('`')?;
        values.push(result_label(value)?);
        if rest.is_empty() {
            break;
        }
        tail = rest.trim_start().strip_prefix(',')?.trim_start();
    }
    let rows = source["array_cases"]
        .as_array()
        .or_else(|| source["input_series"].as_array())
        .or_else(|| source["checked_examples"].as_array())?;
    if source["checked_examples"].is_array() && values.len() != rows.len() {
        return None;
    }
    let mut expected = Vec::new();
    for row in rows {
        let value = match replacement {
            None => trace_result(row)?,
            Some(expr) if row["input"].is_array() => {
                let (_, params, _) = declaration(source, true)?;
                let xs: Vec<i64> = serde_json::from_value(row["input"].clone()).ok()?;
                collections::evaluate(&xs, params.first()?, expr)?.0
            }
            Some(expr) => {
                let (name, params, _) = function(source)?;
                let args = arguments(
                    row["call"]
                        .as_str()?
                        .strip_prefix(name)?
                        .strip_prefix('(')?
                        .strip_suffix(')')?,
                )?;
                if args.len() != params.len() {
                    return None;
                }
                let bindings: Vec<_> = params.into_iter().zip(args).collect();
                eval(expr, &bindings)?.label()
            }
        };
        expected.push(value);
    }
    Some(values == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conditional_labels_cannot_call_functions_or_add_markup() {
        let q = "k>1 ? 'true' : '0'";
        assert_eq!(example_label(q, &[("k", 1)]).unwrap(), "'0'");
        assert_eq!(example_label(q, &[("k", 2)]).unwrap(), "'true'");
        for bad in [
            "k ? 'a':'b'",
            "k>1?'a':f()",
            "true?'a':'[cite 1]'",
            "false?'a':'`b`'",
            "true?'a':foo()",
            "false?'a':'b'+1",
            "true?'a\\n':'b'",
        ] {
            assert!(example_label(bad, &[("k", 1)]).is_none());
        }
    }

    #[test]
    fn tuple_examples_are_positional_and_all_or_nothing() {
        let src = json!({"kind":"git","text":"function cost(a,b) { return Math.ceil((b-a)/3); }","file":{"path":"cost.js"}});
        let mut e = json!({"question":"Trace cost for (1, 4), (0, 7) and (5, 6).","sources":[src]});
        add_series(&mut e);
        let v = &e["sources"][0]["input_series"];
        assert_eq!(v[0], json!({"call":"cost(1,4)","result":"1"}));
        assert_eq!(v[1]["result"], "3");
        assert_eq!(v[2]["result"], "1");
        for bad in [
            "cost for (0, 2)",
            "cost for (0, 1) and (2, 3, 4)",
            "cost for (0, 1) and other(3, 9)",
            "cost for (0, 1) and (3, 9) in 2024",
            "cost for (0, 1) and (3, f())",
        ] {
            assert!(input_rows(bad, "cost", 2).is_none());
        }
    }

    #[test]
    fn replay_needs_one_complete_replacement_and_matching_original() {
        let mut source = json!({"file":{"path":"fee.js"},"text":"function fee(t) { return t+1; }",
            "checked_examples":[{"call":"fee(3)","result":"4"}]});
        assert!(replay(&source, "Fix `return t*2;`")
            .unwrap()
            .unwrap()
            .contains("`4` → `6`"));
        for bad in [
            "`return t+1;`",
            "`return t*2;",
            "`return t*2;` or `return t*3;`",
            "```return t*2;```",
            "`return helper(t);`",
            "`return \nt*2;`",
            "`return t/0;`",
        ] {
            assert_eq!(replay(&source, bad), None, "{bad}");
        }
        assert_eq!(
            replay(
                &source,
                "FIX: `return t*2;`\nCHECK: `fee(2)` → `4`, `fee(3)` -> `5`"
            ),
            Some(Err(super::super::Rejection::Calculation))
        );
        let inline = "NOW: `fee(3)` -> `4`. FIX: `return t*2;`. CHECK: `fee(3)` -> `6`.";
        assert!(replay(&source, inline).unwrap().is_ok());
        assert!(replay(&source, &inline.replace("`6`", "`4`"))
            .unwrap()
            .is_err());
        source["checked_examples"][0]["result"] = json!("3");
        assert!(replay(&source, "`return t*2;`").is_none());
    }

    #[test]
    fn integer_series_are_conditional_and_reject_mixed_quantities() {
        let q = "¿Qué devuelve carga para -4, 0 y 19 minutos?";
        assert_eq!(series(q, "carga").unwrap(), [-4, 0, 19]);
        assert_eq!(
            series("Check load for 2, 5, and 7.", "load").unwrap(),
            [2, 5, 7]
        );
        for q in [
            "load of 1,25",
            "load at 10:30",
            "load with [3, 5]",
            "load at 2025-11-10",
            "load with 12 users and 4 requests",
            "load with 1, 2, 3, 4, 5, 6, 7",
            "unload for 3 and 4",
            "load at 1.5 and 2.5",
        ] {
            assert_eq!(series(q, "load"), None, "{q}");
        }
        let src = json!({"kind":"git","text":"function carga(t:number) { return Math.max(0, Math.ceil(t/5)); }","file":{"path":"a.ts"}});
        let mut e = json!({"question":q,"sources":[src]});
        add_series(&mut e);
        // Math.ceil(-4/5) is negative zero. Partial lists are unsafe.
        assert!(e["sources"][0].get("input_series").is_none());
        let q = "¿Qué devuelve carga para -6, 0 y 19 minutos?";
        e["question"] = json!(q);
        add_series(&mut e);
        assert_eq!(
            e["sources"][0]["input_series"][2],
            json!({"call":"carga(19)","result":"4"})
        );
        assert!(e["sources"][0].get("checked_examples").is_none());
        let mut ambiguous = json!({"question":q,"sources":[src,src]});
        add_series(&mut ambiguous);
        assert!(ambiguous["sources"][0].get("input_series").is_none());
    }

    #[test]
    fn only_supported_math_and_boolean_operators_are_folded() {
        for (expr, n) in [
            ("Math.floor(-9/4)", -3),
            ("Math.ceil(-9/4)", -2),
            ("Math.round(-5/2)", -2),
            ("Math.trunc(23/8)", 2),
            ("Math.abs(-5)", 5),
            ("Math.min(18, Math.ceil((12+5)/4))", 5),
        ] {
            assert_eq!(eval(expr, &[]), Some(Scalar::Int(n)), "{expr}");
        }
        assert_eq!(
            eval("4 < 8 || 3 < 1 && false", &[]),
            Some(Scalar::Bool(true))
        );
        for e in [
            "Math.random()",
            "Math.floor(4/0)",
            "Math.ceil(1/2*3)",
            "Math.round(f(3)/7)",
            "Math.abs(1,2)",
            "true || 1",
            "3 && 1",
            "Math.round(-1/4)",
        ] {
            assert_eq!(eval(e, &[]), None, "{e}");
        }
    }

    #[test]
    fn integer_precedence_bounds_and_unsupported_operations() {
        assert_eq!(eval("4+2*3", &[]), Some(Scalar::Int(10)));
        assert_eq!(eval("(4+2)*3", &[]), Some(Scalar::Int(18)));
        assert_eq!(eval("a <= 2 ? 10 : 9", &[("a", 2)]), Some(Scalar::Int(10)));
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
            assert_eq!(eval(s, &[]), None, "{s}");
        }
    }
    #[test]
    fn transformations_predicates_and_counterexamples_are_not_assertions() {
        for text in [
            "12 → 0",
            "`3 => 6`",
            "2 + 3 → 9",
            "3 = 6",
            "1 + 1 = true",
            "2 > 3 = 0",
            "1 + 2 = 3 = 4",
            "Es falso que `1 + 1 = 3`.",
            "`1 + 1 = 3` is incorrect.",
            "Si `1 + 1 = 3`, falla la prueba.",
            "Don't return `2 * 3 = 7`.",
            "Counterexample:\n`2 + 2 = 5`",
            "`2 + 2 = 5`\nes incorrecto.",
            "La condición `3 = 6` resulta falsa.",
            "x = 5",
        ] {
            assert!(!contradiction(text, &[], &[]), "{text}");
        }
    }

    #[test]
    fn affirmative_equations_still_detect_wrong_results() {
        for text in [
            "For `[2,0,-1]`: `1 + 1 (for 2) + 0 (for 0) + 1 (for -1) = 4`.",
            "2 + 2 = 5",
            "Resultado: `3 + 6 = 8`.",
            "Currently `3 > 2 = false`.",
            "4 + 2 = 6\n`4 * 3 = 11`",
            "`-2 > 0 = verdadero`",
        ] {
            assert!(contradiction(text, &[], &[]), "{text}");
        }
    }

    #[test]
    fn multi_argument_checks_are_positional_and_scoped_to_the_cited_example() {
        let mut e = json!({"question":"delta(7, -3) delta(-3,7) fits(2, 5, 11).","sources":[
            {"kind":"git","text":"function delta(x,y) { return x-y; }","file":{"path":"a.js"}},
            {"kind":"git","text":"export function fits(x: number, y:number, cap: number): boolean { return x*y <= cap; }","file":{"path":"b.ts"}}]});
        add_examples(&mut e);
        let sources = e["sources"].as_array().unwrap();
        assert_eq!(
            sources[0]["checked_examples"],
            json!([
                {"call":"delta(7,-3)","result":"10"},
                {"call":"delta(-3,7)","result":"-10"}
            ])
        );
        assert_eq!(
            sources[1]["checked_examples"],
            json!([{"call":"fits(2,5,11)","result":"true"}])
        );
        assert!(contradiction("delta( 7, -3 ) = -10", &[1], sources));
        assert!(contradiction(
            "Resultado: `fits(2, 5, 11) = falso`.",
            &[2],
            sources
        ));
        assert!(!contradiction("delta(7,-3) = -10", &[2], sources));
        for text in [
            "delta(-3, 7) = -10",
            "delta(1,2) = 4",
            "delta(7) = 8",
            "delta(7, -3) = true",
            "other.delta(7,-3) = 2",
            "No es `delta(7,-3) = 2`",
        ] {
            assert!(!contradiction(text, &[1], sources), "{text}");
        }
    }

    #[test]
    fn series_check_requires_a_complete_affirmative_list_of_calls() {
        let sources = [json!({"input_series":[
            {"call":"inside(1,2)","result":"true"}, {"call":"inside(5,2)","result":"false"}
        ]})];
        let bad = "`inside(1, 2): true, inside(5, 2): true`";
        assert!(contradiction(
            &format!("{bad} . Next, fix the predicate."),
            &[1],
            &sources
        ));
        assert!(contradiction(
            "`inside(1,2)=false; inside(5,2)=false`.",
            &[1],
            &sources
        ));
        assert!(!contradiction(bad, &[], &sources));
        for other in [
            format!("After: {bad}"),
            format!("{bad} is incorrect."),
            format!("{bad}\\nes incorrecto."),
            "`inside(1,2): false, if the policy were applied`".into(),
            "`inside(1,2): true, inside(5,2): false`.".into(),
        ] {
            assert!(!contradiction(&other, &[1], &sources), "{other}");
        }
    }

    #[test]
    fn rejects_inconsistent_opening_trace_but_not_qualified_claims() {
        let refs = [json!({"input_series":[{"call":"read(4)","result":"16"}]})];
        for s in [
            "`read(4)` returns `8` by calling `area(4)`. The trace gives 16.",
            "`read(4)` da `8` invocando `area(4)`.",
            "Rule: `12-4=3`. Different.",
        ] {
            assert!(contradiction(s, &[1], &refs), "{s}");
        }
        for s in [
            "After: `read(4)` returns `8`.",
            "`read(4)` returns `8` only after the fix.",
            "Incorrect: `read(4)` returns `8`.",
            "Rule: `read(4)=8`.",
            "`read(4)` returns `16` via `area(4)`.",
        ] {
            assert!(!contradiction(s, &[1], &refs), "{s}");
        }
    }

    #[test]
    fn only_complete_unambiguous_safe_integer_calls_are_checked() {
        let mut e = json!({"question":concat!(
            "sum(2) sum(1,2,3) sum(2,) sum(,2) sum(1,1+2) sum(1,0xF) sum(1,01) ",
            "sum(1,1.2) sum(1,foo()) sum(1,9007199254740992) sum(9007199254740991,1) ",
            "ns.sum(1,2) ns?. sum(1,2) #sum(1,2) $sum(1,2) _sum(1,2) new sum(1,2) ",
            "sum(1,2)abc sum(1,2).other sum(1,2)(3) sum(1,2)[0] sum(1,2"
        ),"sources":[{"kind":"git","text":"function sum(x,y) { return x+y; }","file":{"path":"a.js"}}]});
        add_examples(&mut e);
        assert!(e["sources"][0]["checked_examples"].is_null());
        e["question"] = json!("sum(1,2) sum(1,2,3,4)");
        for code in [
            "function sum(x,x) { return x; }",
            "function sum(x,y,z,w) { return x+y+z+w; }",
            "function sum(x, y=0) { return x+y; }",
            "function sum(x, y) { return x+y;",
            "function sum(x, y) { return x+y; return x; }",
            "function sum(x, y) { return \u{2028}x+y; }",
            "function sum(x, y) { return x+z; }",
            "function sum(x, y) { return x/y; }",
            "function sum(x, y) { return x+read(y); }",
            "function outer() { function sum(x,y) { return x+y; } }",
        ] {
            e["sources"][0]["text"] = json!(code);
            add_examples(&mut e);
            assert!(e["sources"][0]["checked_examples"].is_null(), "{code}");
        }
    }

    #[test]
    fn another_definition_blocks_checks_even_if_it_cannot_be_evaluated() {
        for other in [
            "function sum(x,y) { return x-y; }",
            "function sum(x,y) { log(x); return x+y; }",
            "export function sum(x,y) { return read(x, y);",
            "function outer() { function sum(a,b) { return a*b; } }",
            "const sum = (x,y) => x*y;",
        ] {
            let mut e = json!({"question":"sum(1,2)", "sources":[
                {"kind":"git","text":"function sum(x,y) { return x+y; }","file":{"path":"a.js"}},
                {"kind":"git","text":other,"file":{"path":"b.js"}}
            ]});
            add_examples(&mut e);
            assert!(
                e["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|s| s["checked_examples"].is_null()),
                "{other}"
            );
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
        assert!(contradiction("Now `fee( 12 ) = 4`.", &[1], sources));
        for text in [
            "Ahora no se cumple `fee(12) = 4`.",
            "We must avoid `fee(12) = 4`.",
            "`fee(12) = 4` would be the intended change.",
            "`fee(12) → 4`",
            "fee(1 2) = 4",
            "f ee(12) = 4",
        ] {
            assert!(!contradiction(text, &[1], sources), "{text}");
        }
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
