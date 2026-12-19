//! Extend a cited fragment inside the same verified file. Only accept small,
//! routines with a complete body and an unambiguous end.
use super::{files::{self, MAX_FRAGMENT_CHARS}, graphify, graphify_evidence, ContextHit, Kind};
use std::path::Component;

const MAX_LINES: usize = 42;
pub(in crate::whisperbuddy) const MAX_DECLARATION_CHARS: usize = 4_000;
const MAX_DECLARATION_LINES: usize = 160;

pub(super) fn align(hit: &mut ContextHit, source: &str, include_docs: bool) -> bool {
    let Some((start, end, text, name)) = passage(hit, source, include_docs) else {
        return false;
    };
    hit.start_line = start;
    hit.end_line = end;
    hit.text = text;
    // A local constant may have ranked ahead of the routine's signature.
    // Once aligned, expose the verified routine name for caller matching.
    hit.heading = Some(name);
    true
}

// A local declaration creates its own index entry, even inside a branch.
// Extend a verified signature only to its matching close, never past it.
pub(super) fn complete_body(hit: &mut ContextHit, source: &str, declaration: usize) -> bool {
    if hit.kind != Kind::Git || hit.heading.is_none() || !hit.text.contains('{') {
        return false;
    }
    let Some((end, text)) = continued(hit, source, declaration) else {
        return false;
    };
    hit.end_line = end;
    hit.text = text;
    true
}

/// Replace a piece with the smallest declaration that holds it. Formatted code
/// closes a declaration at its own indentation, whatever the language and however
/// many lines its signature takes.
pub(super) fn whole(hit: &mut ContextHit, source: &str) -> bool {
    if hit.kind != Kind::Git {
        return false;
    }
    let tests = graphify::is_test_path(&hit.relative_path);
    let extension = hit.relative_path.extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    let lines: Vec<_> = source.lines().collect();
    let range = hit.start_line.saturating_sub(1)..hit.end_line;
    let Some(piece) = lines.get(range.clone()) else { return false };
    // Comments can open the piece, and those of the next declaration can end it.
    let prose = |line: &&str| line.trim().is_empty() || line.trim_start().starts_with(['/', '*', '#', '@']);
    let Some(first) = piece.iter().position(|line| !prose(line)) else { return false };
    let last = range.start + piece.iter().rposition(|line| !prose(line)).unwrap_or(first);
    let first = range.start + first;
    for start in (first.saturating_sub(MAX_DECLARATION_LINES)..=first).rev() {
        if !(tests && opens_test(lines[start])) && (files::symbol(lines[start], &extension).is_none()
            // A value inside a test is only its setup.
            || tests && lines[start].starts_with(char::is_whitespace) && lines[start].trim_start().starts_with("const ")) {
            continue;
        }
        let end = declaration_end(&hit.relative_path, &lines[start..(start + MAX_DECLARATION_LINES).min(lines.len())]);
        // The close of the type can end the piece of its last routine.
        let closes = |line: &&str| prose(line) || line.trim().chars().all(|c| matches!(c, '}' | ')' | ']' | ';' | ','));
        let Some(end) = end.map(|len| start + len)
            .filter(|end| *end > last || (*end > first && lines[*end..=last].iter().all(closes))) else { continue };
        let end = end.max(last + 1);
        let docs = lines[..start].iter().rev().take_while(|line| !line.trim().is_empty() && prose(line)).count();
        let start = (start - docs).min(range.start);
        let text = lines[start..end].join("\n");
        if text.chars().count() > MAX_DECLARATION_CHARS || (start == range.start && end <= range.end) {
            return false;
        }
        hit.start_line = start + 1;
        hit.end_line = end;
        hit.text = text;
        return true;
    }
    false
}

/// `it('rounds up', () => {` and `test.each(cases)(…`.
fn opens_test(line: &str) -> bool {
    let line = line.trim_start();
    ["it", "test"].iter().any(|word| line.strip_prefix(word).is_some_and(|rest| rest.starts_with(['(', '.'])))
}

/// Lines of the declaration that opens a passage. None if it does not end there.
fn declaration_end(path: &std::path::Path, lines: &[&str]) -> Option<usize> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let own = indent(lines.first()?);
    let text = lines.join("\n");
    let mut last = 0;
    for (i, (_, code)) in graphify_evidence::code_lines(path, &text).enumerate().skip(1) {
        let text = code.trim();
        if text.is_empty() {
            continue;
        }
        if indent(lines[i]) <= own {
            // `): Promise<Rate> {` ends a signature, not the declaration.
            let opens = text.ends_with(['{', '(', '[', ',', ':', '=']) || text.ends_with("=>");
            if text.starts_with([')', ']', '}', '>']) && !opens {
                return Some(i + 1);
            }
            if !opens || !text.starts_with([')', ']', '}', '>', '{']) {
                return Some(last + 1);
            }
        }
        last = i;
    }
    (lines.len() < MAX_DECLARATION_LINES).then_some(last + 1)
}

fn continued(hit: &ContextHit, source: &str, declaration: usize) -> Option<(usize, String)> {
    let rust = language(hit)?;
    let first = hit.start_line.checked_sub(1)?;
    let header = declaration.checked_sub(hit.start_line)?;
    let len = hit.end_line.checked_sub(first)?;
    if header >= len || len >= MAX_LINES {
        return None;
    }
    let lines: Vec<_> = source.lines().skip(first).take(MAX_LINES).collect();
    let next = lines.get(len)?.trim_start();
    if !(next.starts_with("const ") || (rust && next.starts_with("static ")))
        || lines[..len].join("\n").trim() != hit.text.trim()
    {
        return None;
    }
    let line = lines[header];
    let indent = &line[..line.len() - line.trim_start().len()];
    let decl = without_export(line.trim_start(), rust);
    let decl = decl.strip_prefix("async ").unwrap_or(decl);
    let (name, tail) = name_and_tail(decl.strip_prefix(if rust { "fn " } else { "function " })?)?;
    if hit.heading.as_deref() != Some(name) || !tail.starts_with(['(', '<']) {
        return None;
    }
    let offset = (line.as_ptr() as usize).checked_sub(source.as_ptr() as usize)?;
    let prefix = source.get(..offset)?;
    if prefix.rfind("/*") > prefix.rfind("*/") || (!rust && prefix.matches('`').count() % 2 != 0) {
        return None;
    }
    let mut depth = 0usize;
    let mut tokens = Vec::new();
    for (i, line) in lines.iter().enumerate().skip(header) {
        if line.trim().is_empty() {
            continue;
        }
        let body = line.strip_prefix(indent)?.trim_end();
        if line.len() > MAX_FRAGMENT_CHARS * 4 || body.contains("@example")
            || body.trim_start().starts_with("///") || body.trim_start().starts_with("#[test")
            || body.contains("```") || body.contains("~~~") || (i == len && depth == 0)
        {
            return None;
        }
        let boundary = matches!(body, "}" | "};") || (depth == 0 && matches!(body, "where" | "{"));
        if i > header && !body.starts_with(char::is_whitespace) && !boundary {
            return None;
        }
        let from = tokens.len();
        tokenize(body, &mut tokens)?;
        for token in &tokens[from..] {
            match *token {
                "{" => depth += 1,
                ";" if depth == 0 => return None,
                "}" => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        let excerpt = &lines[..=i];
                        return (i >= len && matches!(body, "}" | "};") && fits(excerpt))
                            .then(|| (first + i + 1, excerpt.join("\n")));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn language(hit: &ContextHit) -> Option<bool> {
    let path = &hit.relative_path;
    if hit.kind != Kind::Git
        || graphify::is_test_path(path)
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || path.iter().any(|part| {
            matches!(
                part.to_str().and_then(|s| s.split('.').next()),
                Some("example" | "examples")
            )
        })
    {
        return None;
    }
    match path.extension()?.to_str()? {
        "rs" => Some(true),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(false),
        _ => None,
    }
}

fn passage(hit: &ContextHit, source: &str, include_docs: bool) -> Option<(usize, usize, String, String)> {
    let rust = language(hit)?;
    let first = hit.start_line.checked_sub(1)?;
    let len = hit.end_line.checked_sub(first)?;
    if !(1..=MAX_LINES).contains(&len) || hit.end_line > source.len() {
        return None;
    }

    // Only keep the lines within reach of the citation. All slice indices
    // below are relative to this bounded window, not to an external row.
    let base = first.saturating_sub(MAX_LINES);
    let at = first - base;
    let end = at + len;
    let lines: Vec<_> = source.lines().skip(base).take(at + MAX_LINES).collect();
    let original = lines.get(at..end)?;
    if !fits(original) || original.join("\n").trim() != hit.text.trim() {
        return None;
    }

    let mut start = header(&lines[..=at])?;
    let declaration = start;
    let routine = Routine::parse(&lines[start..], rust)?;
    let close = start + routine.len;
    if close <= at || (end > close && lines[close..end].iter().any(|s| !s.trim().is_empty())) {
        return None;
    }
    // A blank line sometimes belongs to the last indexed fragment.
    let stop = end.max(close);
    if !fits(&lines[start..stop]) {
        return None;
    }

    let mut helper = None;
    while let Some(prev) = lines[..start]
        .iter()
        .rposition(|line| !line.trim().is_empty())
    {
        let line = lines[prev];
        if !fits(&lines[prev..stop]) {
            break;
        }
        if let Some(name) = constant(line, rust) {
            if !routine.references(name, false)
                && !helper
                    .as_ref()
                    .is_some_and(|r: &Routine<'_>| r.references(name, false))
            {
                break;
            }
            start = prev;
            continue;
        }
        // Never skip an intervening item to reach another declaration.
        // Include at most one directly invoked free function, not its callers.
        if helper.is_some() {
            break;
        }
        let limit = if matches!(line.trim_end(), "}" | "};") {
            prev
        } else {
            prev + 1
        };
        let Some(index) = header(&lines[..limit]) else {
            break;
        };
        if !fits(&lines[index..stop]) {
            break;
        }
        let Some(other) = Routine::parse(&lines[index..=prev], rust) else {
            break;
        };
        if index + other.len != prev + 1 || !routine.references(other.name, true) {
            break;
        }
        helper = Some(other);
        start = index;
    }

    // Never attach an adjacent helper's documentation to the requested routine.
    if include_docs && start == declaration {
        if let Some(first) = prose_start(&lines[..start]) {
            if fits(&lines[first..stop]) {
                start = first;
            }
        }
    }
    if start == at && stop == end {
        return None;
    }
    let excerpt = &lines[start..stop];
    // Flush-left text inside a comment or a template can look like code.
    let offset = (lines[start].as_ptr() as usize).checked_sub(source.as_ptr() as usize)?;
    let prefix = source.get(..offset)?;
    if prefix.rfind("/*") > prefix.rfind("*/")
        || (!rust && prefix.matches('`').count() % 2 != 0)
        || prefix
            .lines()
            .rev()
            .take(MAX_LINES)
            .find(|line| !line.trim().is_empty())
            .is_some_and(|line| {
                let code = line.trim_end();
                code.contains("@example")
                    || code.starts_with("#[test")
                    || code.starts_with(char::is_whitespace)
                    || !(code.ends_with([';', '}', ']', ')'])
                        || code.starts_with("//")
                        || code.ends_with("*/"))
            })
        || excerpt
            .iter()
            .any(|line| line.contains("@example") || line.contains("```") || line.contains("~~~"))
    {
        return None;
    }
    Some((
        base.checked_add(start + 1)?,
        base.checked_add(stop)?,
        excerpt.join("\n"),
        routine.name.to_owned(),
    ))
}

// Plain line comments only. Reject the entire block if it looks like a
// directive, example, or disabled code. Never skip a blank or another item.
fn prose_start(before: &[&str]) -> Option<usize> {
    let mut start = before.len();
    for line in before.iter().rev().take_while(|line| line.starts_with("//")) {
        let text = line.strip_prefix("// ")?;
        if before.len() - start >= 3
            || text.len() > MAX_FRAGMENT_CHARS * 4
            || !text.starts_with(char::is_alphabetic)
            || !text.chars().all(|c| c.is_alphanumeric() || " .,:%-'".contains(c))
            || text.split_whitespace().count() < 3
            || text.split(|c: char| !c.is_alphabetic()).any(|word| {
                matches!(word.to_ascii_lowercase().as_str(),
                    "example" | "examples" | "ejemplo" | "ejemplos" | "todo" | "fixme"
                    | "copyright" | "license" | "import" | "export" | "return" | "throw"
                    | "const" | "var" | "let" | "fn")
            })
        {
            return None;
        }
        start -= 1;
    }
    (start < before.len()).then_some(start)
}

fn fits(lines: &[&str]) -> bool {
    if lines.is_empty() || lines.len() > MAX_LINES {
        return false;
    }
    let mut left = MAX_FRAGMENT_CHARS - (lines.len() - 1);
    for line in lines {
        let Some(rest) = left.checked_sub(line.chars().take(left + 1).count()) else {
            return false;
        };
        left = rest;
    }
    true
}

fn header(lines: &[&str]) -> Option<usize> {
    lines
        .iter()
        .rposition(|line| !line.is_empty() && !line.starts_with(char::is_whitespace))
}

fn without_export(line: &str, rust: bool) -> &str {
    if rust {
        line.strip_prefix("pub ")
            .or_else(|| line.strip_prefix("pub(crate) "))
            .or_else(|| line.strip_prefix("pub(super) "))
            .unwrap_or(line)
    } else {
        line.strip_prefix("export ").unwrap_or(line)
    }
}

fn name_and_tail(text: &str) -> Option<(&str, &str)> {
    let len = text
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    if len == 0 || text.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    Some((&text[..len], text[len..].trim_start()))
}

fn constant(line: &str, rust: bool) -> Option<&str> {
    let text = without_export(line, rust).strip_prefix("const ")?;
    let (name, tail) = name_and_tail(text)?;
    let (ty, value) = tail.split_once('=')?;
    if !ty.is_empty() && !ty.starts_with(':') {
        return None;
    }
    let value = value.trim().strip_suffix(';').unwrap_or(value.trim());
    if value.is_empty()
        || value.contains([';', '{', '}', '(', ')', '`', ','])
        || value.contains("=>")
        || value.ends_with(['+', '-', '*', '/', '=', '\\'])
    {
        return None;
    }
    Some(name)
}

struct Routine<'a> {
    name: &'a str,
    len: usize,
    tokens: Vec<&'a str>,
    body: usize,
}

impl<'a> Routine<'a> {
    fn parse(lines: &[&'a str], rust: bool) -> Option<Self> {
        let line = without_export(lines.first()?, rust);
        let line = line.strip_prefix("default ").unwrap_or(line);
        let line = line.strip_prefix("async ").unwrap_or(line);
        let (name, tail) =
            if let Some(text) = line.strip_prefix(if rust { "fn " } else { "function " }) {
                name_and_tail(text)?
            } else if !rust && line.contains("=>") {
                let (name, tail) = name_and_tail(line.strip_prefix("const ")?)?;
                let args = tail.strip_prefix('=')?.trim_start();
                (name, args.strip_prefix("async ").unwrap_or(args))
            } else {
                return None;
            };
        let signature = tail.split_once('{')?.0;
        if !signature.starts_with('(') || !signature.contains(')') || signature.contains(';') {
            return None;
        }
        let mut tokens = Vec::new();
        let mut budget = MAX_FRAGMENT_CHARS;
        let mut depth = 0usize;
        let mut body = None;
        for (i, line) in lines.iter().take(MAX_LINES).enumerate() {
            if line.len() > MAX_FRAGMENT_CHARS * 4 {
                return None;
            }
            budget = budget.checked_sub(line.chars().count() + usize::from(i != 0))?;
            if i != 0
                && !line.is_empty()
                && !line.starts_with(char::is_whitespace)
                && !matches!(line.trim_end(), "}" | "};")
            {
                return None;
            }
            let before = tokens.len();
            tokenize(line, &mut tokens)?;
            for (j, token) in tokens.iter().enumerate().skip(before) {
                match *token {
                    "{" => {
                        body.get_or_insert(j);
                        depth += 1;
                    }
                    "}" => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            if !matches!(&tokens[j + 1..], [] | [";"])
                                || (i != 0 && !matches!(line.trim_end(), "}" | "};"))
                            {
                                return None;
                            }
                            return Some(Self {
                                name,
                                len: i + 1,
                                tokens,
                                body: body?,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn references(&self, name: &str, call: bool) -> bool {
        // A parameter or a local binding can shadow an adjacent declaration.
        if self.tokens[..self.body].contains(&name) {
            return false;
        }
        let mut found = false;
        for (i, token) in self.tokens.iter().enumerate().skip(self.body + 1) {
            if *token != name {
                continue;
            }
            let prev = self.tokens[i - 1];
            let next = self.tokens.get(i + 1).copied();
            if matches!(prev, "let" | "const" | "var" | "fn" | "function" | "mut")
                || next == Some("=") && self.tokens.get(i + 2) == Some(&">")
            {
                return false;
            }
            if !matches!(prev, "." | ":") && next != Some(":") && (!call || next == Some("(")) {
                found = true;
            }
        }
        found
    }
}

// Limit lexical recognition to plain statements. Strip strings and line
// comments before inspecting names and braces. Decline ambiguous syntax.
fn tokenize<'a>(mut text: &'a str, out: &mut Vec<&'a str>) -> Option<()> {
    while !text.trim_start().is_empty() {
        text = text.trim_start();
        if text.starts_with("//") {
            break;
        }
        let first = text.chars().next()?;
        if first == '`' || text.starts_with("/*") {
            return None;
        }
        if first == '/'
            && !text.starts_with("/>")
            && !out.last().is_some_and(|token| {
                matches!(*token, "<" | ")" | "]")
                    || (*token != "return" && token.starts_with(|c: char| c.is_alphanumeric()))
            })
        {
            return None;
        }
        if first == '"' || first == '\'' {
            let mut chars = text[1..].chars();
            loop {
                match chars.next()? {
                    '\\' => {
                        chars.next()?;
                    }
                    c if c == first => break,
                    _ => {}
                }
            }
            text = chars.as_str();
            out.push("");
        } else {
            let n = if first.is_alphanumeric() || matches!(first, '_' | '$') {
                text.find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
                    .unwrap_or(text.len())
            } else {
                first.len_utf8()
            };
            out.push(&text[..n]);
            text = &text[n..];
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn align(hit: &mut ContextHit, source: &str) -> bool {
        super::align(hit, source, true)
    }

    fn fragment(path: &str, source: &str, start: usize, end: usize) -> ContextHit {
        ContextHit {
            id: "original".into(),
            source_id: "source".into(),
            kind: Kind::Git,
            label: String::new(),
            title: String::new(),
            path: path.into(),
            relative_path: path.into(),
            heading: None,
            block: None,
            text: source
                .lines()
                .skip(start - 1)
                .take(end - start + 1)
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned(),
            start_line: start,
            end_line: end,
            revision: "checked".into(),
            commit: None,
            dirty: false,
            allow_cloud: false,
        }
    }

    #[test]
    fn enclosing_routine_replaces_a_local_heading_only_after_verified_alignment() {
        let source = "export function rebate(n: number) {\n  const rate = 0.1;\n  return n * rate;\n}";
        let mut hit = fragment("prices.ts", source, 2, 4);
        hit.heading = Some("rate".into());
        assert!(!align(&mut hit, &source.replace("0.1", "0.2")));
        assert_eq!(hit.heading.as_deref(), Some("rate"));
        assert!(align(&mut hit, source));
        assert_eq!(hit.heading.as_deref(), Some("rebate"));
        assert_eq!(hit.text, source);
    }

    #[test]
    fn body_continuation_requires_a_closed_local_scope_within_both_limits() {
        let open = "export function read() {\n  if (ok) {\n";
        let tail = "    const value = '}';\n    return value;\n  }\n}";
        for (path, body) in [
            ("src/read.ts", "    const n = 1;\n  }".to_owned()),
            ("src/read.ts", "    const n = 1;\n  }\nfunction other() {}\n}".to_owned()),
            ("src/read.ts", "    const n = `x`;\n  }\n}".to_owned()),
            ("src/read.ts", format!("    const n = '{}';\n  }}\n}}", "a".repeat(MAX_FRAGMENT_CHARS))),
            ("src/read.ts", format!("    const n = 1;\n{}  }}\n}}", "\n".repeat(MAX_LINES))),
            ("src/read.test.ts", tail.to_owned()),
            ("examples/read.ts", tail.to_owned()),
        ] {
            let source = format!("{open}{body}");
            let mut hit = fragment(path, &source, 1, 2);
            hit.heading = Some("read".into());
            assert!(!complete_body(&mut hit, &source, 1));
            assert_eq!(hit.end_line, 2);
        }
        let source = format!("{open}{tail}\nfunction other() {{}}");
        let mut hit = fragment("src/read.ts", &source, 1, 2);
        hit.heading = Some("read".into());
        assert!(complete_body(&mut hit, &source, 1));
        assert_eq!(hit.text, format!("{open}{tail}"));
    }

    #[test]
    fn complete_routine_includes_only_its_immediate_prose() {
        let body = "export function duration() { return 45; }";
        let source = format!("function other() {{ return 1; }}\n// Clock ticks per cycle.\n// Time is in seconds.\n{body}");
        let mut hit = fragment("src/clock.ts", &source, 4, 4);
        assert!(!super::align(&mut hit, &source, false));
        assert!(align(&mut hit, &source));
        assert_eq!((hit.start_line, hit.end_line), (2, 4));
        assert_eq!(hit.text, source.split_once('\n').unwrap().1);
        for prefix in [
            "// Not attached to the function.\n",
            "  // Not at the declaration level.",
            "// return previous value",
            "// const saved = getValue();",
            "// oldRule(value);\n// Time is in seconds.",
            "// Example input in seconds.",
            "// Ejemplo de una consulta.",
            "// @example\n// Time is in seconds.",
            "// ```ts\n// Time is in seconds.",
            "/*\n// Time is in seconds.",
            "const s = `\n// Time is in seconds.",
            "// See the other method.\nconst OTHER = 0;",
        ] {
            let source = format!("{prefix}\n{body}");
            let at = source.lines().count();
            let mut hit = fragment("src/clock.ts", &source, at, at);
            assert!(!align(&mut hit, &source), "{prefix}");
            assert_eq!(hit.text, body);
        }
        for path in ["examples/clock.ts", "src/clock.test.ts", "docs/clock.md"] {
            let mut hit = fragment(path, &source, 4, 4);
            assert!(!align(&mut hit, &source), "{path}");
        }
    }

    #[test]
    fn extra_prose_never_displaces_the_verified_body() {
        let body = format!("function f() {{\n{}}}", "  run();\n".repeat(40));
        let source = format!("// Time is in seconds.\n{body}");
        let mut hit = fragment("clock.js", &source, 3, 3);
        assert!(align(&mut hit, &source));
        assert_eq!((hit.start_line, hit.end_line), (2, 43));
        assert_eq!(hit.text, body);
        let body = "function f() { return 1; }";
        let source = format!("// Count is in {}.\n{body}", "a".repeat(MAX_FRAGMENT_CHARS));
        let mut hit = fragment("clock.js", &source, 2, 2);
        assert!(!align(&mut hit, &source));
        assert_eq!(hit.text, body);
    }

    #[test]
    fn internal_declaration_gets_caller_helper_and_only_its_referenced_constant() {
        let source = concat!(
            "const OTHER = 0;\n",
            "const MAX_GAP = 3;\n",
            "\n",
            "export function accepts(a: number, b: number): boolean {\n",
            "  return a + MAX_GAP < b;\n",
            "}\n",
            "\n",
            "export async function inspect(batch: Batch) {\n",
            "  if (!batch.ready) return false;\n",
            "  const samples = await batch.read();\n",
            "  return samples.some(s => accepts(s.min, s.max));\n",
            "}\n",
            "function unrelated() { return 0; }",
        );
        for (start, end) in [(8, 9), (10, 12)] {
            let mut hit = fragment("src/check.ts", source, start, end);
            assert!(align(&mut hit, source));
            assert_eq!((hit.start_line, hit.end_line), (2, 12));
            assert_eq!(
                hit.text,
                source
                    .lines()
                    .skip(1)
                    .take(11)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            assert_eq!(hit.id, "original");
            assert_eq!(hit.revision, "checked");
            assert!(!hit.allow_cloud);
            assert!(!align(&mut hit, source));
        }
    }

    #[test]
    fn rust_uses_only_the_adjacent_called_function() {
        let source = concat!(
            "fn spare() -> u32 { 99 }\n",
            "pub const WIDTH: u32 = 8;\n",
            "fn scale(n: u32) -> u32 { n * WIDTH }\n",
            "pub(crate) fn render(value: u32) -> u32 {\n",
            "    const OFFSET: u32 = 2;\n",
            "    scale(value) + OFFSET\n",
            "}",
        );
        let mut hit = fragment("src/pixel.rs", source, 5, 7);
        assert!(align(&mut hit, source));
        assert_eq!((hit.start_line, hit.end_line), (2, 7));
        assert_eq!(hit.text, source.split_once('\n').unwrap().1);
    }

    #[test]
    fn ignores_strings_comments_fields_and_similarly_named_symbols() {
        let source = concat!(
            "function read() { return 0; }\n",
            "export const calculate = (obj) => {\n",
            "  const label = 'read() }'; // read()\n",
            "  return obj.read(label) + reread();\n",
            "};",
        );
        for path in ["src/app.js", "src/app.tsx", "src/app.jsx"] {
            let mut hit = fragment(path, source, 3, 5);
            assert!(align(&mut hit, source));
            assert_eq!((hit.start_line, hit.end_line), (2, 5));
        }
    }

    #[test]
    fn ambiguous_or_partial_source_is_never_rewritten() {
        for (path, source) in [
            ("docs/page.md", "function f() {\n  const n = 1;\n}"),
            ("examples/demo.ts", "function f() {\n  const n = 1;\n}"),
            ("src/x.ts", "function f() {\n  const n = 1;"),
            (
                "src/x.ts",
                "function f() {\n  const n = 1;\n} function g() {}",
            ),
            ("src/x.ts", "function f() {\n  const n = `multi\nline`;\n}"),
            ("src/x.ts", "/*\nfunction f() {\n  const n = 1;\n}\n*/"),
        ] {
            let at = if source.starts_with("/*") { 3 } else { 2 };
            let mut hit = fragment(path, source, at, at);
            let before = hit.text.clone();
            assert!(!align(&mut hit, source));
            assert_eq!((hit.start_line, hit.end_line, hit.text), (at, at, before));
        }
        let source = "function f() {\n  const n = 1;\n}";
        let mut hit = fragment("app.ts", source, 2, 2);
        hit.text.truncate(6);
        assert!(!align(&mut hit, source));
        hit.start_line = usize::MAX;
        hit.end_line = usize::MAX;
        assert!(!align(&mut hit, source));
    }

    #[test]
    fn entire_routine_must_fit_both_limits() {
        for (count, ok) in [(40, true), (41, false)] {
            let source = format!("function f() {{\n{}}}", "  run();\n".repeat(count));
            let mut hit = fragment("app.js", &source, 2, 2);
            assert_eq!(align(&mut hit, &source), ok);
        }
        for (size, ok) in [(MAX_FRAGMENT_CHARS, true), (MAX_FRAGMENT_CHARS + 1, false)] {
            let prefix = "function f() {\n  const s = '";
            let suffix = "';\n}";
            let source = format!(
                "{prefix}{}{suffix}",
                "ç".repeat(size - prefix.len() - suffix.len())
            );
            let mut hit = fragment("app.js", &source, 2, 2);
            assert_eq!(align(&mut hit, &source), ok);
        }
    }

    #[test]
    fn a_piece_grows_to_the_declaration_that_holds_it() {
        let typescript = "const tag = `${on ? `<b>` : ''}`;\n\n// Seats of one table.\nexport async function seats(\n  table: string,\n\
            \x20 options: { late?: boolean } = {},\n): Promise<number> {\n  const rows = await load(table);\n\n\
            \x20 return rows.length;\n}\n\nexport const LIMIT = 4;\nexport const RATES = {\n  low: 1,\n};";
        let python = "def total(\n    rows,\n):\n    subtotal = sum(rows)\n\n    return subtotal\n\n\ndef other():\n    pass";
        let kotlin = "class Desk {\n    fun open(id: Int): Boolean {\n        val row = find(id)\n        return row != null\n    }\n\n    fun close() {}\n}";
        let cases = "it('counts', () => {\n  const table = open();\n  expect(seats(table)).toBe(4);\n});\n\nit('closes', () => {});";
        for (path, source, piece, whole) in [
            ("a.ts", typescript, (4, 7), Some((3, 11))),
            ("a.ts", typescript, (8, 10), Some((3, 11))),
            ("a.ts", typescript, (14, 15), Some((14, 16))),
            ("a.ts", typescript, (13, 13), None),
            ("a.test.ts", typescript, (4, 7), Some((3, 11))),
            ("a.test.ts", cases, (2, 3), Some((1, 4))),
            ("a.py", python, (1, 3), Some((1, 6))),
            ("a.kt", kotlin, (3, 4), Some((2, 5))),
        ] {
            let mut hit = fragment(path, source, piece.0, piece.1);
            assert_eq!(super::whole(&mut hit, source), whole.is_some(), "{path} {piece:?}");
            let (start, end) = whole.unwrap_or(piece);
            assert_eq!((hit.start_line, hit.end_line), (start, end), "{path} {piece:?}");
            let lines: Vec<_> = source.lines().skip(start - 1).take(end - start + 1).collect();
            assert_eq!(hit.text.trim(), lines.join("\n").trim());
        }
        let long = format!("function f(\n) {{\n{}}}", "  // Counts the seats of every table again.\n".repeat(120));
        assert!(!super::whole(&mut fragment("a.ts", &long, 1, 2), &long));
    }
}
