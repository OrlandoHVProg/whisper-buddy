//! Read the shape of a one-line JS or TS function. Nothing is evaluated.
use super::Value;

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
// return statement.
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
