//! Deliberately tiny, total evaluator. Only a complete expression in the
//! supported grammar can yield a result. It never interprets arbitrary code,
//! opens files, resolves imports or calls a function supplied by a repository.
use serde_json::{json, Value};

mod collections;
mod verified;
pub(super) use verified::{corrected_trace, quoted_rule, reconstruct};
pub(super) use collections::add_collections;

const SAFE: i64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scalar {
    Int(i64),
    Decimal(f64),
    Bool(bool),
}
impl Scalar {
    // Keep numbers in the range we can read back from an answer. Do not
    // round a JS result to match a claim or silently lose negative zero.
    fn decimal(n: f64) -> Option<Self> {
        if !n.is_finite() || n.abs() > SAFE as f64 || n == 0.0 && n.is_sign_negative() {
            return None;
        }
        if n.fract() == 0.0 {
            return Some(Self::Int(n as i64));
        }
        (decimal_literal(&n.to_string()) == Some(n)).then_some(Self::Decimal(n))
    }

    fn real(self) -> Option<f64> {
        match self {
            Self::Int(n) => Some(n as f64),
            Self::Decimal(n) => Some(n),
            Self::Bool(_) => None,
        }
    }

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
            Self::Decimal(x) => x.to_string(),
            Self::Bool(b) => b.to_string(),
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
    bindings: &'a [(&'a str, i64)],
    decimals: bool,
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
                if self.decimals && self.rest.starts_with('.') && integer(token).is_some() {
                    let digits = self.rest[1..].bytes().take_while(u8::is_ascii_digit).count();
                    if digits == 0 {
                        return None;
                    }
                    let (fraction, rest) = self.rest.split_at(1 + digits);
                    self.rest = rest;
                    Scalar::decimal(decimal_literal(&format!("{token}{fraction}"))?)?
                } else {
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
                }
            } else if self.take("-") {
                match self.value(7, depth + 1)? {
                    Scalar::Decimal(n) => Scalar::Decimal(-n),
                    v => Scalar::Int(-v.number()?),
                }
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
            if matches!(left, Scalar::Decimal(_)) || matches!(right, Scalar::Decimal(_)) {
                let (x, y) = (left.real()?, right.real()?);
                left = Scalar::decimal(match op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    "/" if y != 0.0 => x / y,
                    _ => return None,
                })?;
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
    parse(s, bindings, false)
}

// Only example calculations opt in to decimal literals. The integer
// evaluator still owns array indices, predicates and helper arguments.
fn parse(s: &str, bindings: &[(&str, i64)], decimals: bool) -> Option<Scalar> {
    if s.len() > 192 || s.contains("++") || s.contains("--") {
        return None;
    }
    let mut parser = Parser { rest: s, bindings, decimals };
    let x = parser.value(0, 0)?;
    parser.rest.trim().is_empty().then_some(x)
}

// Labels in simple conditional returns are values, not expressions.
// Preserve the quotes to distinguish a string from a boolean or number.
fn example_label(expr: &str, bindings: &[(&str, i64)]) -> Option<String> {
    if !expr.contains(['\'', '"']) {
        return parse(expr, bindings, true).map(Scalar::label);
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
// return statement. Only bounded numeric expressions, booleans and whitelisted Math operations.
pub(super) fn function(source: &Value) -> Option<(&str, Vec<&str>, &str)> {
    declaration(source, "number")
}

pub(super) fn declaration<'a>(source: &'a Value, param_type: &str) -> Option<(&'a str, Vec<&'a str>, &'a str)> {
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
            Some((param, ty)) if ts && ty.trim() == param_type => {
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
        if !ts || !(matches!(ty, "number" | "boolean") || ty == param_type) {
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

// Single-argument string transforms. Preserving spaces and quotes matters
// more than coverage. Non-ASCII values, locale rules and JS escapes are
// outside this evaluator. Never execute text from a source or a reply.
fn relative_index(offset: i64, size: usize) -> usize {
    if offset < 0 { size.saturating_sub(offset.unsigned_abs() as usize) }
    else { size.min(offset as usize) }
}

fn transform(mut value: String, arg: &str, expression: &str) -> Option<String> {
    let mut ops = expression.strip_prefix(arg)?.trim();
    if !value.is_ascii() || value.bytes().any(|b| b.is_ascii_control()) {
        return None;
    }
    for _ in 0..4 {
        if ops.is_empty() {
            return Some(value);
        }
        if let Some(slice) = ops.strip_prefix(".slice(") {
            let (args, rest) = slice.split_once(')')?;
            let args = arguments(args)?;
            let start = relative_index(*args.first()?, value.len());
            let end = match args.as_slice() {
                [_] => value.len(),
                [_, n] => relative_index(*n, value.len()).max(start),
                _ => return None,
            };
            value = value[start..end].to_owned();
            ops = rest.trim();
            continue;
        }
        let (op, rest) = ops.strip_prefix('.')?.split_once("()")?;
        value = match op {
            "trim" => value.trim().to_owned(),
            "trimStart" => value.trim_start().to_owned(),
            "trimEnd" => value.trim_end().to_owned(),
            "toUpperCase" => value.to_ascii_uppercase(),
            "toLowerCase" => value.to_ascii_lowercase(),
            _ => return None,
        };
        ops = rest.trim();
    }
    ops.is_empty().then_some(value)
}

fn literal_inputs(evidence: &Value) -> Option<(usize, Value)> {
    let [id] = evidence["guide"]["named_code"].as_array()?.as_slice() else { return None };
    let i = usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?;
    let src = evidence["sources"].get(i)?;
    if src["kind"] != "git" || src["cite"] != *id {
        return None;
    }
    let (name, args, body) = declaration(src, "string")?;
    let [arg] = args.as_slice() else { return None };
    let q = evidence["question"].as_str()?;
    if q.contains(['\\', '[', ']']) || !q.contains(name) || q.matches('"').count() % 2 != 0 {
        return None;
    }
    let mut rows = Vec::new();
    for input in q.split('"').skip(1).step_by(2) {
        if input.len() > 96 || rows.len() == 6 {
            return None;
        }
        let result = transform(input.to_owned(), arg, body)?;
        rows.push(json!({"input":input,"result":result}));
    }
    (!rows.is_empty()).then_some((i, Value::Array(rows)))
}

pub(super) fn add_literals(evidence: &mut Value) {
    if let Some((index, rows)) = literal_inputs(evidence) {
        evidence["sources"][index]["literal_cases"] = rows;
    }
}

fn literal_assertions(source: &Value, claim: &str, replacement: Option<&str>) -> Option<bool> {
    let rows = source["literal_cases"].as_array()?;
    let (_, args, _) = declaration(source, "string")?;
    let [arg] = args.as_slice() else { return None };
    // A chain can show intermediate steps or compare before and after.
    // Only check standalone input/output pairs in their own field.
    let arrow =
        |part: &str| matches!(part.trim(), "→" | "->" | "returns" | "devuelve" | "gives" | "da" | "=");
    let parts: Vec<_> = claim.split('`').collect();
    for p in parts.windows(5).step_by(2) {
        if !arrow(p[2]) || arrow(p[0]) || arrow(p[4]) {
            continue;
        }
        let Ok(input) = serde_json::from_str::<String>(p[1]) else { continue };
        // A quoted input and a single bare inline word after the arrow
        // still assert a result. Compare literally, without stripping spaces.
        let result = match serde_json::from_str::<String>(p[3]) {
            Ok(value) => value,
            Err(_) if !p[3].is_empty() && p[3].bytes().all(|c| c.is_ascii_alphanumeric()) => p[3].to_owned(),
            Err(_) => continue,
        };
        let Some(row) = rows.iter().find(|r| r["input"] == input) else { continue };
        let expected = match replacement {
            Some(expr) => transform(input, arg, expr)?,
            None => row["result"].as_str()?.to_owned(),
        };
        if result != expected {
            return Some(false);
        }
    }
    None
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
    let mut previous = prefix.split_whitespace().rev();
    let mut marker = previous.next()?.to_ascii_lowercase();
    if matches!(marker.as_str(), "are" | "son") {
        marker = previous.next()?.to_lowercase();
        if !matches!(marker.as_str(), "values" | "valores" | "inputs" | "entradas"
            | "índices" | "indices" | "indexes" | "positions" | "posiciones") {
            return None;
        }
    }
    if !matches!(
        marker.as_str(),
        "índices" | "indices" | "indexes" | "positions" | "posiciones"
            | "para"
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
    ) && !prefix.to_lowercase().ends_with(" a los")
        && !(marker == "a" && prefix.split_whitespace().rev().nth(1) == Some(name))
    {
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

// The caller of a helper may be named once per input. Accept only
// an uninterrupted list of bare, literal calls to that same declaration.
fn repeated_calls(q: &str, name: &str, arity: usize) -> Option<Vec<Vec<i64>>> {
    let outside = |s: &str| {
        s.chars().any(|c| c.is_ascii_digit() || matches!(c, '(' | ')' | '[' | ']' | '%' | '+' | '*' | '/' | '='))
    };
    let marker = format!("{name}(");
    let mut previous = 0;
    let mut rows = Vec::new();
    for (i, _) in q.match_indices(&marker) {
        let separator = q.get(previous..i)?.trim().trim_matches('`').trim();
        if previous != 0 && !matches!(separator, "," | "and" | "y" | ", and" | ", y") {
            return None;
        }
        let (values, tail) = q[i + marker.len()..].split_once(')')?;
        let inputs = arguments(values)?;
        if inputs.len() != arity || rows.len() == 6 || !standalone_call(&q[..i], tail) {
            return None;
        }
        if previous == 0 && (outside(separator) || separator.ends_with('-')) {
            return None;
        }
        rows.push(inputs);
        previous = q.len() - tail.len();
    }
    let suffix = q[previous..].trim_start_matches('`').trim_start();
    (rows.len() >= 2 && !outside(suffix) && !suffix.starts_with('-')).then_some(rows)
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

// When the question names both ends of a call, the same list can describe
// either declaration only if the caller passes every parameter unchanged.
// An edge by itself is not proof: check the declarations and the call site.
fn shared_inputs<'a>(evidence: &'a Value, a: &str, b: &str) -> Option<&'a str> {
    let (root, target) = super::contracts::named_call(evidence)?;
    let (caller, params, body) = function(root)?;
    let (helper, arguments, _) = function(target)?;
    if !((caller == a && helper == b) || (caller == b && helper == a))
        || arguments.len() != params.len() || params.contains(&helper)
    {
        return None;
    }
    let (_, args, _) = helper_call(body, helper)?;
    args.iter().map(|arg| arg.trim()).eq(params).then_some(caller)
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
    let (name, shared) = match (subjects.next(), subjects.next(), subjects.next()) {
        (Some(name), None, _) if unique(name) => (name, false),
        (Some(a), Some(b), None) if unique(a) && unique(b) => {
            let Some(name) = shared_inputs(evidence, a, b) else { return };
            (name, true)
        }
        _ => return,
    };
    let Some((index, (_, params, body))) = src
        .iter()
        .enumerate()
        .filter(|(_, s)| s["kind"] == "git" && s.get("checked_examples").is_none())
        .filter_map(|(i, s)| Some((i, function(s)?)))
        .find(|(_, f)| f.0 == name)
    else {
        return;
    };
    let Some(rows) = input_rows(q, name, params.len())
        .or_else(|| repeated_calls(q, name, params.len())) else {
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
    if !shared {
        if let Some(values) = labels(&params, body, name, &rows) {
            evidence["sources"][index]["input_series"] = json!(values);
            return;
        }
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
    if shared && !limits_change_to(q, name, helper) {
        // We know both results but not which declaration the user intends
        // to edit. Keep them out of source fields that choose the answer
        // contract. A shared input never authorizes a change to the caller.
        evidence["guide"]["current_calls"] = json!([values, caller]);
    } else {
        evidence["sources"][index]["input_series"] = json!(caller);
        evidence["sources"][target]["input_series"] = json!(values);
    }
}

// Shared inputs do not say which end of the call to edit. Only an explicit
// limit in the question selects the caller and its answer contract.
fn limits_change_to(question: &str, caller: &str, helper: &str) -> bool {
    let words = |s: &str| super::flash_code::words(s);
    let q = format!(" {} ", words(question));
    let (caller, helper) = (words(caller), words(helper));
    let has = |s: String| q.contains(&format!(" {s} "));
    let only = |target: &str| ["only", "just", "solo", "unicamente"].iter().any(|w| has(format!("{w} {target}")));
    let keep = |target: &str| ["without changing", "without touching", "without modifying", "do not change", "don t change",
        "sin cambiar", "sin tocar", "sin modificar", "no cambies", "no toques"].iter().any(|w| has(format!("{w} {target}")));
    let chosen = only("the caller") || only("la funcion que llama") || only("la que llama") || only(&caller)
        || keep("the helper") || keep("el auxiliar") || keep("la auxiliar") || keep(&helper);
    let other = only("the helper") || only("el auxiliar") || only("la auxiliar") || only(&helper)
        || keep("the caller") || keep("la funcion que llama") || keep(&caller);
    chosen && !other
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

// A bare FIX that reproduces a checked arithmetic expression is not an
// edit. Explanations, multiple snippets, signature changes and ambiguous
// tokens are outside this check. Never interpret a proposed function.
pub(super) fn repeats_return(source: &Value, fix: &str) -> Option<bool> {
    let snippet = fix.trim().trim_end_matches('.').trim().strip_prefix('`')?.strip_suffix('`')?.trim();
    if snippet.contains(['`', '\n', '\r']) {
        return None;
    }
    let (_, _, old) = function(source)?;
    let new = if let Some(expr) = snippet.strip_prefix("return ") {
        expr.trim().strip_suffix(';').unwrap_or(expr).trim()
    } else {
        let (header, _) = source["text"].as_str()?.split_once('{')?;
        let (replacement, body) = snippet.split_once('{')?;
        if header.trim() != replacement.trim() {
            return None;
        }
        body.strip_suffix('}')?.trim().strip_prefix("return ")?.trim_end_matches(';').trim()
    };
    fn tokens(s: &str) -> Option<Vec<&str>> {
        let mut rest = s.trim();
        let mut out = Vec::new();
        while !rest.is_empty() {
            if ["++", "--", "**", "/*", "//"].iter().any(|op| rest.starts_with(op)) {
                return None;
            }
            let n = if rest.starts_with(['+', '-', '*', '/', '%', '(', ')', ',']) {
                1
            } else {
                rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count()
            };
            if n == 0 { return None; }
            out.push(&rest[..n]);
            rest = rest[n..].trim_start();
        }
        Some(out)
    }
    Some(tokens(old)? == tokens(new)?)
}

// Bind explicit helper invocations in a current calculation to the
// caller on that same clause. A total alone can hide a wrong explanation.
pub(super) fn wrong_helper_calls(source: &Value, def: &Value, text: &str) -> bool {
    let (Some((caller, _, _)), Some((helper, _, _))) = (function(source), function(def)) else {
        return false;
    };
    let (Some(actual), Some(inner)) = (source["input_series"].as_array(), def["input_series"].as_array()) else {
        return false;
    };
    let observed = text.split("return ").next().unwrap_or_default();
    for clause in observed.split([';', '\n']).flat_map(|line| line.split(". ")) {
        let calls = |name: &str| clause.match_indices(&format!("{name}(")).filter_map(|(i, _)| {
            if clause[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.')) {return None;}
            let nums = clause[i + name.len() + 1..].split_once(')')?.0;
            Some(call_label(name, &arguments(nums)?))
        }).collect::<Vec<_>>();
        let roots = calls(caller);
        let nested = calls(helper);
        if let ([root], [call]) = (roots.as_slice(), nested.as_slice()) {
            if let Some((_, expected)) = actual.iter().zip(inner).find(|(r, _)| r["call"] == *root) {
                if expected["call"] != *call { return true; }
            }
        }
    }
    false
}

// For a change involving a helper function, require a single
// quoted change to the caller. Reuse the same bounded evaluator on a copy
// without old traces. A different signature or unsupported operation fails
// closed. Generated text never becomes a source of current behaviour.
pub(super) fn helper_change(
    evidence: &Value, source: &Value, def: &Value, text: &str, assertions: Option<&str>,
) -> Option<Value> {
    let root = usize::try_from(source["cite"].as_u64()?.checked_sub(1)?).ok()?;
    let helper = usize::try_from(def["cite"].as_u64()?.checked_sub(1)?).ok()?;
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
    // A spoken quantity need not have an input_series. Check explicit
    // assertions in the proposed tests independently. These temporary
    // rows must never populate a prompt, preview or original trace.
    if source.get("input_series").is_none() {
        let inputs = asserted_inputs(source, assertions?)?;
        if inputs.is_empty() || inputs.len() > 6 { return None; }
        let mut rows = vec![];
        for input in inputs {
            if params.len() != input.len() { return None; }
            let bindings: Vec<_> = params.iter().copied().zip(input.iter().copied()).collect();
            let result = verified::scalar(new, &bindings, Some(def))?;
            rows.push(json!({"call":call_label(name, &input), "result":result}));
        }
        let mut proposed = changed["sources"][root].clone();
        proposed["checked_examples"] = json!(rows);
        return Some(proposed);
    }
    if source["input_series"].as_array()?.is_empty() || def["input_series"].as_array()?.is_empty() {
        return None;
    }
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
            let Some((label, mut claim)) = line.split_once(':') else {
                continue;
            };
            let value = match label.trim().to_lowercase().as_str() {
                "now" | "current" | "actual" | "hoy" | "before" | "antes" => &now,
                "fix" | "cambio" | "solución" | "solucion" => {
                    let Some(results) = proposed_results(claim) else { continue };
                    claim = results;
                    &then
                }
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
        rhs if rhs.contains('.') && !rhs.ends_with('.') => Scalar::decimal(decimal_literal(rhs)?),
        rhs => integer(rhs).map(Scalar::Int),
    }
}

// A change description can also quote the old value or a failing test.
// Check only a result directly attributed to the replacement expression.
fn proposed_results(claim: &str) -> Option<&str> {
    let (_, tail) = claim.trim_start().strip_prefix("`return ")?.split_once('`')?;
    let (lead, rest) = tail.split_once('`')?;
    let cue = lead.trim_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    if !matches!(cue.to_lowercase().as_str(), "" | "result" | "output" | "so" | "thus"
        | "this gives" | "this yields" | "resultado" | "salida" | "así" | "por tanto"
        | "entonces" | "esto da" | "se obtiene")
    {
        return None;
    }
    tail.get(lead.len()..).filter(|_| !rest.trim_end().ends_with('?'))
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
        matches!(v, Scalar::Bool(_)) == matches!(expected, Scalar::Bool(_)) && v != expected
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

fn proposed_assertion(change: &str, lhs: &str, rhs: &str, refs: &[usize], sources: &[Value]) -> Option<bool> {
    let source = refs.iter()
        .filter_map(|n| sources.get(n.checked_sub(1)?))
        .find(|s| ["checked_examples", "input_series"].into_iter().any(|key|
            s[key].as_array().is_some_and(|rows| rows.iter().any(|v| v["call"] == lhs))))?;
    scalar_label(rhs)?;
    // Reuse the same checker as the displayed trace. It validates the
    // original value and the proposed one for the same argument bindings.
    let result = replay(source, &format!("FIX:{change}\nCHECK: {lhs} = {rhs}"))?;
    Some(result.is_ok())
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
    let mut fix = None;
    for line in text.lines() {
        let Some((label, body)) = line.split_once(':') else {
            continue;
        };
        let label_key = label.trim().to_lowercase();
        if label_key == "fix" {
            fix = Some(body);
        }
        // An unqualified output following FIX may describe the replacement.
        // Override the current value only for a cited, checked call whose
        // new value can be evaluated from the single return expression.
        if matches!(label_key.as_str(), "resultado" | "output" | "result") {
            if let (Some(change), Some((lhs, rhs))) = (fix, assertion(body)) {
                if let Some(matches) = proposed_assertion(change, lhs, rhs, refs, sources) {
                    if !matches { return true; }
                    continue;
                }
            }
        }
        if matches!(
            label_key.as_str(),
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

// A full function must bind the same parameters as the source. Never
// extract an arbitrary return from a larger, potentially impure patch.
fn numeric_patch(source: &Value, fix: &str) -> Option<String> {
    let snippet = fix.trim().trim_end_matches('.').trim().strip_prefix('`')?.strip_suffix('`')?;
    if snippet.contains(['`', '\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    if let Some(body) = snippet.strip_prefix("return ") {
        return Some(body.strip_suffix(';')?.trim().to_owned());
    }
    let (name, args, _) = function(source)?;
    let candidate = json!({"text":snippet,"file":source["file"]});
    let (target, params, body) = function(&candidate)?;
    (target == name && params == args).then(|| body.to_owned())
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

// Bind a complete proposed function to the original signature. Never
// call it. Compute both the returned value and the observable input.
pub(super) fn proposed_array(source: &Value, fix: &str) -> Option<Value> {
    let rows = source["array_cases"].as_array()?;
    let (name, args, _) = declaration(source, "number[]")?;
    let [param] = args.as_slice() else { return None };
    let snippet = fix.trim().trim_end_matches('.').strip_prefix('`')?.strip_suffix('`')?;
    let proposed = json!({"file":source["file"], "text":snippet});
    let body = if let Some(expr) = single_return(fix) {
        expr
    } else {
        let (new_name, params, body) = declaration(&proposed, "number[]")?;
        if new_name != name || params != args {return None;}
        body
    };
    let mut result = source.clone();
    for (i, row) in rows.iter().enumerate() {
        let input: Vec<i64> = serde_json::from_value(row["input"].clone()).ok()?;
        let (output, after) = collections::evaluate(&input, param, body)?;
        result["array_cases"][i]["result"] = json!(output);
        result["array_cases"][i]["input_after"] = json!(after);
    }
    Some(result)
}

fn array_assertions(source: &Value, claim: &str, expression: Option<&str>) -> Option<bool> {
    let rows = source["array_cases"].as_array()?;
    let (_, args, _) = declaration(source, "number[]")?;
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
    if let ([param], Some((label, value))) = (args.as_slice(), raw.split_once(':')) {
        if label.trim() == *param {
            return Some(vec![integer(value)?]);
        }
    }
    let inputs = arguments(raw.trim().strip_prefix(name)?.trim_start()
        .strip_prefix('(')?.strip_suffix(')')?)?;
    (inputs.len() == args.len()).then_some(inputs)
}

// A bare tuple has meaning only on the input side of an explicit pair.
fn pair_input(source: &Value, input: &str) -> Option<Vec<i64>> {
    if !input.starts_with('(') {
        return example_input(source, input);
    }
    let (_, params, _) = function(source)?;
    let args = arguments(input.strip_prefix('(')?.strip_suffix(')')?)?;
    (params.len() == args.len()).then_some(args)
}

/// Only an unambiguous list of scalar pairs claims to enumerate the
/// examples. Leave prose, expressions and partially parsed lists alone.
fn asserted_inputs(source: &Value, claim: &str) -> Option<Vec<Vec<i64>>> {
    // A delimiter inside a quoted argument list belongs to the call.
    let mut quoted = false;
    claim
        .split(|c| {
            if c == '`' {
                quoted = !quoted;
            }
            !quoted && matches!(c, ',' | ';' | '\n')
        })
        .map(|pair| {
            let (input, rest) = pair.trim().strip_prefix('`')?.split_once('`')?;
            let rest = rest.trim_start();
            let value = rest.strip_prefix('→').or_else(|| rest.strip_prefix("->"))?;
            let result = value.trim().trim_end_matches('.').strip_prefix('`')?.strip_suffix('`')?;
            scalar_label(result)?;
            pair_input(source, input)
        })
        .collect()
}

// Only infer a missing label when the full ordered list can be checked
// against the quoted replacement. No free text, guesses or extra inputs.
pub(super) fn verified_examples(source: &Value, fix: &str, examples: &str) -> bool {
    let Some(calls) = source["input_series"].as_array() else { return false };
    let Some(inputs) = asserted_inputs(source, examples) else { return false };
    !calls.is_empty() && calls.len() == inputs.len()
        && calls.iter().zip(inputs).all(|(call, input)| {
            call["call"].as_str().and_then(|s| example_input(source, s)).as_ref() == Some(&input)
        })
        && check_list(source, examples, Some(fix)) == Some(true)
}

pub(super) fn covers_inputs(source: &Value, claim: &str) -> Option<bool> {
    let calls = source["input_series"].as_array().filter(|rows| rows.len() > 1)?;
    let inputs = asserted_inputs(source, claim)?;
    for row in calls {
        let input = example_input(source, row["call"].as_str()?)?;
        if !inputs.contains(&input) {
            return Some(false);
        }
    }
    Some(true)
}

// Strict ranges exclude their endpoints. Only compare explicit scalar
// outputs of the replacement, not arguments or values in the old trace.
pub(super) fn outside_strict_interval(rule: &str, check: &str) -> bool {
    let rule = rule.to_lowercase().replace('`', "");
    let Some((head, tail)) = ["strictly between ", "estrictamente entre "].iter()
        .find_map(|s| rule.split_once(s)) else {return false;};
    let subject = head.rsplit(['.', ';', '\n']).next().unwrap_or_default();
    if subject.split_whitespace().any(|w| matches!(w, "not" | "no" | "never" | "nunca"
        | "input" | "inputs" | "argument" | "arguments" | "parameter" | "parameters"
        | "entrada" | "entradas" | "argumento" | "argumentos" | "parámetro" | "parámetros")) {
        return false;
    }
    let mut parts = tail.split_whitespace();
    let Some(low) = parts.next().and_then(decimal_literal) else {return false;};
    if !matches!(parts.next(), Some("and" | "y")) {return false;}
    let Some(high) = parts.next().and_then(|v| decimal_literal(v.trim_end_matches(['.',',',';']))) else {return false;};
    if low >= high {return false;}
    let pieces: Vec<_> = check.split('`').collect();
    pieces.windows(5).step_by(2).any(|row| matches!(row[2].trim(),"→"|"->")
        && decimal_literal(row[3]).is_some_and(|v| v <= low || v >= high))
}

fn decimal_literal(s: &str) -> Option<f64> {
    let token = s.trim();
    let unsigned = token.strip_prefix('-').unwrap_or(token);
    let whole = unsigned.split_once('.').map_or(unsigned, |(left, _)| left);
    integer(whole)?;
    if token.len() > 16 || !unsigned.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let n: f64 = token.parse().ok()?;
    (n.is_finite() && n.abs() <= SAFE as f64).then_some(n)
}

// JS numbers are binary64. Only compare an exact assertion on one
// literal scaling operation, never infer a rounding or display policy.
pub(super) fn scale(expr: &str, param: &str, value: f64) -> Option<f64> {
    let eval_atom = |term: &str| {
        if term.trim() == param { Some(value) } else { decimal_literal(term) }
    };
    let (a, b, divide) = if let Some((a, b)) = expr.split_once('/') {
        (a, b, true)
    } else {
        let (a, b) = expr.split_once('*')?;
        (a, b, false)
    };
    if (a.trim() == param) == (b.trim() == param) { return None; }
    let (a, b) = (eval_atom(a)?, eval_atom(b)?);
    let result = if divide { a / b } else { a * b };
    (result.is_finite() && result.abs() <= SAFE as f64
        && !(result == 0.0 && result.is_sign_negative())).then_some(result)
}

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
        if !prefix.is_empty() && !prefix.ends_with([',', ';', ':', '\n', '/'])
            && !matches!(prefix.trim(), "and" | "y" | ", and" | ", y")
            && !(prefix.ends_with("].") && prefix.contains("[cite "))
        {
            continue;
        }
        let rest = pair[4].trim_start();
        if rest.starts_with(['+', '-', '*', '%', '=', '→']) || rest.starts_with('/') && !rest.starts_with("/ ") {
            continue;
        }
        let (Some(input), Some(result)) = (pair_input(source, pair[1]), scalar_label(pair[3])) else {
            continue;
        };
        if input.len() != params.len() { continue; }
        for (i, row) in rows.iter().enumerate() {
            if example_input(source, row["call"].as_str()?)? != input { continue; }
            let expected = if let Some(expr) = expression {
                let bindings: Vec<_> = params.iter().copied().zip(input.iter().copied()).collect();
                parse(expr, &bindings, true)
            } else {
                scalar_label(row["result"].as_str()?)
            };
            if let (None, Some(expr), [param], [arg], Scalar::Int(asserted)) =
                (expected, expression, params.as_slice(), input.as_slice(), result)
            {
                if expr.contains('.') && scale(expr, param, *arg as f64)
                    .is_some_and(|value| value != asserted as f64)
                {
                    return Some(false);
                }
            }
            let Some(expected) = expected else { continue; };
            if expected != result { return Some(false); }
            matched[i] = true;
        }
    }
    (!rows.is_empty() && matched.into_iter().all(|m| m)).then_some(true)
}

// Check explicit pairs first, then a complete list of quoted results.
pub(super) fn check_list(source: &Value, claim: &str, change: Option<&str>) -> Option<bool> {
    let formula = change.filter(|fix| fix.contains("function ")).and_then(|fix| numeric_patch(source, fix));
    let replacement = match change {
        Some(fix) => Some(formula.as_deref().or_else(|| single_return(fix)).or_else(|| {
            // A single quoted array expression is also unambiguous. The
            // bounded evaluator must consume its entire contents.
            let (_, rest) = fix.split_once('`')?;
            let (expr, end) = rest.split_once('`')?;
            (source["array_cases"].is_array() && !end.contains('`')).then_some(expr)
        })?),
        None => None,
    };
    if let Some(result) = literal_assertions(source, claim, replacement)
        .or_else(|| scalar_assertions(source, claim, replacement))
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
                let (_, params, _) = declaration(source, "number[]")?;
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
                parse(expr, &bindings, true)?.label()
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
    fn decimal_examples_respect_js_precedence_and_do_not_guess_rounding() {
        let value = |s| example_label(s, &[("n", 11)]);
        for (expr, result) in [
            ("n * 0.25 - 1", "1.75"),
            ("-0.5 * (n + 4)", "-7.5"),
            ("Math.floor(n/3) * 1.5", "4.5"),
            ("0.75 + 3.5 / 2", "2.5"),
            ("(n - 3) * 0.125", "1"),
        ] {
            assert_eq!(value(expr).as_deref(), Some(result), "{expr}");
        }
        for expr in [
            "1.2e4", "n * 00.4", "n.3", "n*1.25; other()", "n * 0.3.2",
            "0.1+0.2", "0.5/0", "0.25 * -1 * 0", "2.5 * 9007199254740991",
        ] {
            assert!(value(expr).is_none(), "{expr}");
        }
        assert_eq!(scalar_label("3.50"), scalar_label("3.5"));
        assert_eq!(scalar_label("3.0"), scalar_label("3"));
        assert_ne!(scalar_label("0.75"), scalar_label("75"));
    }

    #[test]
    fn repairing_a_trace_requires_a_complete_independently_verified_patch() {
        let mut data = json!({"question":"Correct exposure for 3 and 7 steps.",
            "sources":[{"kind":"git","cite":1,"file":{"path":"camera.ts"},
                "text":"function exposure(n:number){return n*0.5-1;}"}]});
        add_series(&mut data);
        let src = &data["sources"][0];
        let now = "`n: 3` → `1.5` [cite 1]. `n: 7` → `3.5` [cite 1].";
        let fix = "`return (n-1)*0.5;`";
        let tests = "`3` → `1.0`, `7` → `3.00`.";
        let replay = |a: &str, b: &str, c: &str| corrected_trace(src, a, b, c);
        assert_eq!(check_list(src, now, None), Some(false));
        let result = replay(now, fix, tests).unwrap();
        assert!(result.contains("`exposure(3)` → `0.5`") && result.contains("`exposure(7)` → `2.5`"));
        assert!(result.contains("[cite 1]"));
        let full = "`function exposure(n:number){return (n-1)*0.5;}`";
        assert!(replay(now, full, tests).is_some());
        assert_eq!(check_list(src, tests, Some(full)), Some(true));
        assert_eq!(check_list(src, &tests.replace("3.00", "3.25"), Some(full)), Some(false));
        for bad in [now.replace("n:", "k:"), now.replace("cite 1", "cite 2"),
            now.replace("n: 7", "n: 3"), format!("{now} An additional claim.")] {
            assert!(replay(&bad, fix, tests).is_none(), "{bad}");
        }
        for bad in ["`return n*0.5;`", "`return mutate(n);`", "`return n; log(n);`",
            "`function different(n:number){return (n-1)*0.5;}`"] {
            assert!(replay(now, bad, tests).is_none(), "{bad}");
        }
        for bad in ["`3` → `1`", "`3` → `1`, `7` → `4`", "`7` → `3`, `3` → `1`"] {
            assert!(replay(now, fix, bad).is_none(), "{bad}");
        }
    }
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
        for cue in ["Result:", "Por tanto", "This yields"] {
            let answer = format!("FIX: `return t*2;` {cue} `fee(3)` → `7`.");
            assert_eq!(replay(&source, &answer), Some(Err(super::super::Rejection::Calculation)));
        }
        for cue in ["Previous value", "No debe dar", "Avoid the failing case"] {
            let answer = format!("FIX: `return t*2;` {cue} `fee(3)` → `7`.");
            assert!(replay(&source, &answer).unwrap().is_ok());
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
            "load at positions 2, 5 and 7",
            "Usa load para los índices 2, 5 y 7",
            "Muestra load a los 2, 5 y 7 minutos",
        ] {
            assert_eq!(series(q, "load").unwrap(), [2, 5, 7], "{q}");
        }
        for q in [
            "load a los 2 minutos y 7 segundos",
            "load para los índices 2.5 y 3.5",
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
    fn shared_inputs_require_a_unique_call_with_unchanged_arguments() {
        let run = |question: &str, body: &str, calls: Value| {
            let mut e = json!({"question":question,"guide":{"check_calls":calls,"named_code":[1,2]},
                "sources":[
                    {"kind":"git","cite":1,"file":{"path":"base.ts"},"text":"function base(u:number){return u*3;}"},
                    {"kind":"git","cite":2,"file":{"path":"total.ts"},"text":format!("function total(x:number){{return {body};}}")}
                ]});
            add_series(&mut e);
            e
        };
        let q = "How does total use base for 7 and 9?";
        let edge = json!([[2,1]]);
        for text in [q, "Para 7 y 9, compara base y total."] {
            let e = run(text, "base( x ) - 2", edge.clone());
            assert!(e["sources"].as_array().unwrap().iter().all(|s| s.get("input_series").is_none()));
            assert_eq!(e["guide"]["current_calls"][0][0], json!({"call":"base(7)","result":"21"}));
            assert_eq!(e["guide"]["current_calls"][1][1], json!({"call":"total(9)","result":"25"}));
        }
        for body in ["base(x+1)", "base(4)", "base(x)+base(x)", "x ? base(x) : 1", "obj.base(x)", "base(x)+unknown"] {
            assert!(run(q, body, edge.clone())["guide"]["current_calls"].is_null(), "{body}");
        }
        for invalid in [json!([]), json!([[1,2]]), json!([[2,1],[1,2]]), json!([[2,0]])] {
            assert!(run(q, "base(x)", invalid)["guide"]["current_calls"].is_null());
        }
    }

    #[test]
    fn explicit_calls_keep_their_own_helper_arguments() {
        let run = |question: &str| {
            let mut e = json!({"question":question,"guide":{"check_calls":[[1,2]]},
                "sources":[
                    {"kind":"git","cite":1,"file":{"path":"travel.ts"},"text":"function trip(x:number){return miles(x+2);}"},
                    {"kind":"git","cite":2,"file":{"path":"convert.ts"},"text":"function miles(x:number){return x*5;}"}
                ]});
            add_series(&mut e);
            e
        };
        let explicit = run("Compare trip(2) and trip(6).");
        assert_eq!(explicit["sources"],run("Compare trip for 2 and 6.")["sources"]);
        assert_eq!(explicit["sources"][0]["input_series"][0]["result"],"20");
        assert_eq!(explicit["sources"][1]["input_series"][1]["call"],"miles(8)");
        for q in ["other.trip(1) and trip(4)", "trip(4) + trip(5)", "trip(2) and trip(x)",
                  "trip(2) and trip(6) plus 4", "trip(2) and trip(6) % cap",
                  "10 - trip(4) and trip(5)", "trip(1) and trip(2) and miles(4)", "trip(2) and trip(7).total"] {
            assert!(run(q)["sources"][0]["input_series"].is_null(), "{q}");
        }
    }

    #[test]
    fn check_generic_results_against_a_verifiable_preceding_fix() {
        let sources = [json!({"kind":"git","cite":1,"file":{"path":"fee.ts"},
            "text":"function fee(x:number){return x+1;}",
            "checked_examples":[{"call":"fee(5)","result":"6"}]})];
        let check = |text: &str| contradiction(text, &[1], &sources);
        for label in ["Resultado", "Output", "Result"] {
            let answer = format!("NOW: `fee(5) = 6`\nFIX: `return x+7;`\n{label}: `fee(5) = 12`");
            assert!(!check(&answer));
            assert!(check(&answer.replace("12", "13")));
            assert!(check(&answer.replace("12", "6")));
            assert!(check(&answer.replace(label, "Actual")));
        }
        assert!(check("Resultado: `fee(5) = 12`\nFIX: `return x+7;`"));
        assert!(check("FIX: use a different fee\nOutput: `fee(5) = 12`"));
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
    fn coverage_respects_quoted_tuples_and_partial_checks() {
        let src = json!({"kind":"git","text":"function spread(x,y){return x-y;}","file":{"path":"v.js"},
            "input_series":[{"call":"spread(4,-2)","result":"6"},{"call":"spread(8,0)","result":"8"}]});
        let first = "`spread(4, -2)` → `2`";
        assert_eq!(covers_inputs(&src, first), Some(false));
        assert_eq!(covers_inputs(&src, &format!("{first}, {first}")), Some(false));
        for tail in ["; `spread(8,0)` -> `8`.", "\n`(8,0)` → `8`", ", `(8, 0)` → `8`"] {
            let both = format!("{first}{tail}");
            assert_eq!(covers_inputs(&src, &both), Some(true));
            assert_eq!(check_list(&src, &both, Some("`return x+y;`")), Some(true));
            assert_eq!(check_list(&src, &both.replace("`8`", "`3`"), Some("`return x+y;`")), Some(false));
        }
        assert_eq!(covers_inputs(&src, "For example, `(4,-2)` → `2`."), None);
        assert_eq!(covers_inputs(&src, "`other(4,-2)` → `2`"), None);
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
