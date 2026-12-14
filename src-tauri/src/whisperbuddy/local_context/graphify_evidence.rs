use super::{files::MAX_FRAGMENT_CHARS, graphify::Location};
use std::path::Path;

/// Keep the scanner across lines so a comment, template string or docstring
/// cannot contribute a spurious call. Original byte offsets stay intact.
pub(super) fn code_lines<'a>(path: &Path, passage: &'a str) -> impl Iterator<Item = (&'a str, String)> {
    let dialect = Dialect::for_path(path);
    let mut scanner = Scanner { dialect, block_depth: 0, quote: None };
    passage.lines().filter_map(move |line| {
        let mut visible = vec![b' '; line.len()];
        scanner.scan(line.as_bytes(), Some(&mut visible));
        String::from_utf8(visible).ok().map(|code| (line, code))
    })
}

/// Lexical ranking hint for a passage when a graph is unavailable. Only
/// matches on actual source lines, never on a path or heading alone.
pub(super) fn mentions_call(path: &Path, passage: &str, symbol: &str) -> bool {
    !symbol.is_empty() && passage.contains(symbol)
        && code_lines(path, passage).any(|(_, code)| calls_in_code(path, &code, symbol))
}

// Named imports bind free functions. A method with the same spelling is
// not a reference to that binding. Only use on scanner-cleared code lines.
pub(super) fn direct_call(path: &Path, code: &str, name: &str) -> bool {
    !name.is_empty() && code.match_indices(name).any(|(i, _)| {
        let before = &code[..i];
        !before.chars().next_back().is_some_and(identifier)
            && !before.trim_end().ends_with('.')
            && invocation(before, &code[i + name.len()..], Dialect::for_path(path))
    })
}

pub(super) fn calls_in_code(path: &Path, code: &str, symbol: &str) -> bool {
    let dialect = Dialect::for_path(path);
    if symbol.is_empty() || dialect == Dialect::Other {
        return false;
    }
    if matches_symbol(code, symbol, true, dialect) {
        return true;
    }
    if !matches!(path.extension().and_then(|s| s.to_str()), Some("jsx" | "tsx"))
        || !symbol.starts_with(char::is_uppercase) {
        return false;
    }
    // A component is invoked by its opening tag. Exclude generic arguments,
    // closing tags and prefixes of a different component name.
    code.match_indices(symbol).any(|(i, _)| {
        let Some(before) = code[..i].strip_suffix('<') else { return false };
        let after = &code[i + symbol.len()..];
        !before.chars().next_back().is_some_and(identifier)
            && (after.starts_with('>') || after.trim_start().starts_with("/>")
                || after.starts_with(char::is_whitespace)
                    && (after.contains('=') || after.contains("{...")))
    })
}

pub(super) fn matches(text: &str, location: &Location) -> bool {
    let Some(symbol) = location.expected_symbol.as_deref() else {
        return false;
    };
    if location.line == 1
        && !location.is_callsite
        && location.path.file_name().and_then(|name| name.to_str()) == Some(symbol)
    {
        return text
            .lines()
            .next()
            .is_some_and(|line| !line.trim().is_empty());
    }

    let dialect = Dialect::for_path(&location.path);
    if location.is_callsite && dialect == Dialect::Other {
        return false;
    }
    let mut scanner = Scanner {
        dialect,
        block_depth: 0,
        quote: None,
    };
    let mut lines = text.lines();
    for _ in 1..location.line {
        let Some(line) = lines.next() else {
            return false;
        };
        scanner.scan(line.as_bytes(), None);
    }
    let Some(line) = lines.next().filter(|_| location.line > 0) else {
        return false;
    };
    // The index bounds each line in a fragment. A citation can only support
    // an invocation whose name and opening parenthesis appear in that text.
    let line = line
        .char_indices()
        .nth(MAX_FRAGMENT_CHARS)
        .map_or(line, |(end, _)| &line[..end]);
    let mut visible = vec![b' '; line.len()];
    scanner.scan(line.as_bytes(), Some(&mut visible));
    let Ok(code) = std::str::from_utf8(&visible) else {
        return false;
    };
    matches_symbol(code, symbol, location.is_callsite, dialect)
}

fn matches_symbol(code: &str, symbol: &str, is_callsite: bool, dialect: Dialect) -> bool {
    code.match_indices(symbol).any(|(offset, _)| {
        let before = &code[..offset];
        let after = &code[offset + symbol.len()..];
        !before.chars().next_back().is_some_and(identifier)
            && !after.chars().next().is_some_and(identifier)
            && (!is_callsite || invocation(before, after, dialect))
    })
}

fn identifier(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '$')
}

fn invocation(before: &str, after: &str, dialect: Dialect) -> bool {
    let before = before.trim_end_matches([' ', '\t', '*', '&']);
    let previous = before
        .rsplit(|ch| !identifier(ch))
        .next()
        .unwrap_or_default();
    if ["def", "fn", "func", "function", "fun", "sub", "macro_rules"].contains(&previous) {
        return false;
    }
    let Some(args) = after.trim_start().strip_prefix('(') else {
        return false;
    };
    let mut depth = 1;
    for (offset, ch) in args.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let rest = args[offset + 1..].trim_start();
                    // A bare method signature can omit its declaration keyword.
                    // Control flow and member calls are expressions, including
                    // when an opening block follows the closing parenthesis.
                    // The colon after a JavaScript conditional's true branch
                    // separates its two values, unlike a TS return annotation.
                    let conditional = dialect == Dialect::JavaScript
                        && before.ends_with('?')
                        && !before.ends_with("??")
                        && rest.starts_with(':');
                    let expression = conditional || before.ends_with(['.', '>', '=', '(', ',', '!'])
                        || ["if", "while", "when", "switch", "await", "return", "new"]
                            .contains(&previous);
                    let c_prototype = dialect == Dialect::CLike
                        && rest.starts_with(';')
                        && !before.is_empty()
                        && before.chars().all(|ch| {
                            identifier(ch) || ch.is_whitespace() || ":&*<>,[]".contains(ch)
                        });
                    return expression
                        || !c_prototype
                            && !rest.starts_with(['{', ':'])
                            && !rest.starts_with("->");
                }
            }
            _ => {}
        }
    }
    // The arguments can continue on the next line.
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Python,
    JavaScript,
    Rust,
    Go,
    Triple,
    CLike,
    Other,
}

impl Dialect {
    fn for_path(path: &Path) -> Self {
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("py" | "pyi") => Self::Python,
            Some("js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs") => Self::JavaScript,
            Some("rs") => Self::Rust,
            Some("go") => Self::Go,
            Some("java" | "kt" | "kts" | "swift") => Self::Triple,
            Some("c" | "cpp" | "cc" | "h" | "hpp" | "m" | "mm" | "cs") => Self::CLike,
            _ => Self::Other,
        }
    }
}

struct Scanner {
    dialect: Dialect,
    block_depth: usize,
    quote: Option<Quote>,
}

#[derive(Clone, Copy)]
struct Quote {
    marker: u8,
    repeats: usize,
    hashes: usize,
    escaped: bool,
    multiline: bool,
}

impl Quote {
    fn end(self, remaining: &[u8]) -> Option<usize> {
        let length = self.repeats + self.hashes;
        let prefix = remaining.get(..length)?;
        (prefix[..self.repeats].iter().all(|b| *b == self.marker)
            && prefix[self.repeats..].iter().all(|b| *b == b'#'))
        .then_some(length)
    }
}

impl Scanner {
    fn scan(&mut self, bytes: &[u8], mut visible: Option<&mut [u8]>) {
        let mut offset = 0;
        let mut previous = None;
        while let Some(&byte) = bytes.get(offset) {
            let rest = &bytes[offset..];
            if let Some(quote) = self.quote {
                if quote.escaped && byte == b'\\' {
                    if rest.len() == 1 {
                        return;
                    }
                    offset += 2;
                    continue;
                }
                if let Some(length) = quote.end(rest) {
                    self.quote = None;
                    previous = Some(quote.marker);
                    offset += length;
                } else {
                    offset += 1;
                }
                continue;
            }
            if self.block_depth > 0 {
                if rest.starts_with(b"*/") {
                    self.block_depth -= 1;
                    offset += 2;
                } else if rest.starts_with(b"/*") && self.dialect == Dialect::Rust {
                    self.block_depth += 1;
                    offset += 2;
                } else {
                    offset += 1;
                }
                continue;
            }
            if self.dialect == Dialect::Python && byte == b'#'
                || self.dialect != Dialect::Python && rest.starts_with(b"//")
            {
                break;
            }
            if self.dialect != Dialect::Python && rest.starts_with(b"/*") {
                self.block_depth = 1;
                offset += 2;
                continue;
            }
            if self.dialect == Dialect::JavaScript
                && byte == b'/'
                && (previous.is_none_or(|previous| b"=([{,:;!&|?".contains(&previous))
                    || [b"return".as_slice(), b"throw", b"yield", b"case"]
                        .iter()
                        .any(|keyword| preceding_keyword(&bytes[..offset], keyword)))
            {
                offset += javascript_regex_length(rest);
                previous = Some(b'/');
                continue;
            }
            let adjacent = offset
                .checked_sub(1)
                .and_then(|index| bytes.get(index).copied());
            if let Some((quote, length)) = self.quote_start(rest, adjacent) {
                self.quote = Some(quote);
                offset += length;
                continue;
            }
            if let Some(code) = visible.as_deref_mut() {
                code[offset] = byte;
            }
            if !byte.is_ascii_whitespace() {
                previous = Some(byte);
            }
            offset += 1;
        }
        if self.quote.is_some_and(|quote| !quote.multiline) {
            self.quote = None;
        }
    }

    fn quote_start(&self, rest: &[u8], adjacent: Option<u8>) -> Option<(Quote, usize)> {
        let marker = *rest.first()?;
        if self.dialect == Dialect::Rust && marker == b'r' {
            let hashes = rest[1..].iter().take_while(|b| **b == b'#').count();
            if rest.get(hashes + 1) == Some(&b'"')
                && !adjacent.is_some_and(|prev| prev.is_ascii_alphanumeric() && prev != b'b')
            {
                return Some((
                    Quote {
                        marker: b'"',
                        repeats: 1,
                        hashes,
                        escaped: false,
                        multiline: true,
                    },
                    hashes + 2,
                ));
            }
        }
        if marker == b'`' && matches!(self.dialect, Dialect::JavaScript | Dialect::Go) {
            return Some((
                Quote {
                    marker,
                    repeats: 1,
                    hashes: 0,
                    escaped: self.dialect != Dialect::Go,
                    multiline: true,
                },
                1,
            ));
        }
        if !matches!(marker, b'\'' | b'"') {
            return None;
        }
        // A bare apostrophe in Rust can begin a lifetime. A character
        // literal closes after one codepoint or a backslash escape.
        if marker == b'\'' && self.dialect == Dialect::Rust {
            let initial = *rest.get(1)?;
            let length = match initial {
                0..=0x7F => 1,
                0xC0..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF7 => 4,
                _ => return None,
            };
            if initial != b'\\' && rest.get(1 + length) != Some(&b'\'') {
                return None;
            }
        }
        let triple = rest
            .get(..3)
            .is_some_and(|bytes| bytes.iter().all(|b| *b == marker))
            && (self.dialect == Dialect::Python
                || self.dialect == Dialect::Triple && marker == b'"');
        let repeats = if triple { 3 } else { 1 };
        let multiline = triple || self.dialect == Dialect::Rust && marker == b'"';
        Some((
            Quote {
                marker,
                repeats,
                hashes: 0,
                escaped: true,
                multiline,
            },
            repeats,
        ))
    }
}

fn preceding_keyword(prefix: &[u8], keyword: &[u8]) -> bool {
    let end = prefix
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(0, |i| i + 1);
    let Some(before) = prefix[..end].strip_suffix(keyword) else {
        return false;
    };
    before
        .last()
        .is_none_or(|byte| !byte.is_ascii_alphanumeric() && !matches!(byte, b'_' | b'$' | b'.'))
}

fn javascript_regex_length(bytes: &[u8]) -> usize {
    let mut offset = 1;
    let mut character_class = false;
    while let Some(&byte) = bytes.get(offset) {
        match byte {
            b'\\' => offset += 1,
            b'[' => character_class = true,
            b']' => character_class = false,
            b'/' if !character_class => return offset + 1,
            _ => {}
        }
        offset += 1;
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn call(path: &str, line: usize) -> Location {
        Location {
            path: PathBuf::from(path),
            line,
            expected_symbol: Some("lookup".into()),
            is_callsite: true,
        }
    }

    #[test]
    fn excludes_multiline_comment_and_string_contents() {
        assert!(!matches("/* outside\nlookup()\n*/", &call("app.ts", 2)));
        assert!(!matches(
            "/* outer\n/* nested */ lookup()\n*/",
            &call("lib.rs", 2)
        ));
        assert!(!matches(
            "\"\"\" docs\nlookup()\n\"\"\"",
            &call("app.py", 2)
        ));
        assert!(!matches(
            "const query = `\nlookup()\n`;",
            &call("app.ts", 2)
        ));
        assert!(!matches(
            "let query = r##\"\n\"#lookup()\n\"##;",
            &call("lib.rs", 2)
        ));
        assert!(matches(
            "/* outside\n*/ lookup(nested());",
            &call("app.ts", 2)
        ));
    }

    #[test]
    fn declarations_and_literals_are_not_calls() {
        assert!(!matches("def lookup(arg):", &call("app.py", 1)));
        assert!(!matches(
            "pub async fn lookup(x: i32) -> i32 {",
            &call("lib.rs", 1)
        ));
        assert!(!matches(
            "export function lookup(arg) {",
            &call("app.ts", 1)
        ));
        assert!(!matches(
            "async lookup(arg: () => number): Promise<number> {",
            &call("app.ts", 1)
        ));
        assert!(!matches(
            "const x = 'lookup()'; // lookup()",
            &call("app.ts", 1)
        ));
        assert!(!matches("const regexp = /lookup()/;", &call("app.ts", 1)));
        assert!(!matches("int lookup(void);", &call("app.c", 1)));
        assert!(!matches("// lookup()\n", &call("app.ts", 1)));
        assert!(!matches("# lookup()\n", &call("app.py", 1)));
    }

    #[test]
    fn checks_javascript_conditional_calls_without_accepting_type_declarations() {
        for path in ["view.tsx", "view.ts", "view.js"] {
            for source in [
                "const values = current ? lookup(current.turns) : [];",
                "return ready?lookup(nested(1, 2)):null;",
                "const x = enabled ? /* choose */ lookup(arg) : fallback();",
            ] {
                assert!(matches(source, &call(path, 1)));
                assert!(mentions_call(Path::new(path), source, "lookup"));
            }
            for source in [
                "interface API { lookup(arg: string): Result; }",
                "interface API { lookup?(): Result; }",
                "const x = 'ready ? lookup() : null';",
                "// ready ? lookup() : null",
            ] {
                assert!(!matches(source, &call(path, 1)));
                assert!(!mentions_call(Path::new(path), source, "lookup"));
            }
        }
    }

    #[test]
    fn verifies_exact_lines_and_invocations() {
        let source = "const wrong = true;\nreturn ctx.lookup(nested(1, 2), 'a)');";
        assert!(matches(source, &call("app.ts", 2)));
        assert!(!matches(source, &call("app.ts", 1)));
        assert!(!matches(source, &call("app.ts", 0)));
        assert!(matches("if lookup(nested()):", &call("app.py", 1)));
        assert!(matches("3 // lookup()", &call("app.py", 1)));
        assert!(matches(
            "return lookup(\n  nested(),\n)",
            &call("app.ts", 1)
        ));
        assert!(!matches("different_lookup()", &call("app.ts", 1)));
        let truncated = format!("{} lookup()", "x".repeat(MAX_FRAGMENT_CHARS));
        assert!(!matches(&truncated, &call("app.ts", 1)));
        let mut file = call("src/app.ts", 1);
        file.expected_symbol = Some("app.ts".into());
        file.is_callsite = false;
        assert!(matches("// generated module", &file));
        file.line = 2;
        assert!(!matches("// generated module\nmodule.exports = {}", &file));
    }
}
