//! Present an API declaration with its own docs after revision verification.
//! No changes to the indexed fragment, its identity, or its access policy.
use super::{files::MAX_FRAGMENT_CHARS, ContextHit, Kind};

const MAX_LINES: usize = 42;

pub(super) fn align(hit: &mut ContextHit, source: &str) -> bool {
    if hit.kind != Kind::Git {
        return false;
    }
    let Some((start, end, text)) = aligned(hit, source) else {
        return false;
    };
    hit.start_line = start;
    hit.end_line = end;
    hit.text = text;
    true
}

fn aligned(hit: &ContextHit, source: &str) -> Option<(usize, usize, String)> {
    let first = hit.start_line.checked_sub(1)?;
    let len = hit.end_line.checked_sub(first)?;
    if !(1..=MAX_LINES).contains(&len) || hit.end_line > source.len() {
        return None;
    }
    // A window of one passage on either side suffices. One additional
    // line verifies that a trailing doc block precedes another declaration.
    let base = first.saturating_sub(MAX_LINES);
    let at = first - base;
    let end = at + len;
    let lines: Vec<_> = source.lines().skip(base).take(end + 1).collect();
    let original = lines.get(at..end)?;
    // A single long line may span several separately citable fragments.
    // Never let one of those fragments claim the rest of the physical line.
    if original.join("\n").trim() != hit.text.trim() {
        return None;
    }
    let start = doc_start(&lines[..at])?;
    if (start == 0 && base > 0) || !declaration(lines[at]) {
        return None;
    }
    let mut stop = end;
    if let Some(next) = doc_start(original) {
        let body = &original[..next];
        let last = body.iter().rposition(|line| !line.trim().is_empty())?;
        let closing = body[last];
        let indent = |line: &str| line.len() - line.trim_start().len();
        let same_level = indent(closing) == indent(lines[at]);
        let closed = matches!(closing.trim(), "}" | "};")
            || (last == 0
                && closing.contains('{')
                && closing.trim_end().trim_end_matches(';').ends_with('}'));
        if !same_level || !closed || !declaration(lines.get(end)?) {
            return None;
        }
        stop = at + last + 1;
    } else if original.iter().any(|line| {
        let line = line.trim_start();
        line.starts_with("///") || line.starts_with("/**")
    }) {
        // An incomplete second doc block, or a nested documented helper.
        return None;
    }
    let excerpt = &lines[start..stop];
    if excerpt.len() > MAX_LINES
        || excerpt
            .iter()
            .any(|line| line.contains("```") || line.contains("~~~") || line.contains("@example"))
    {
        return None;
    }
    let text = excerpt.join("\n");
    if text.chars().nth(MAX_FRAGMENT_CHARS).is_some() {
        return None;
    }
    Some((base.checked_add(start + 1)?, base.checked_add(stop)?, text))
}

fn declaration(line: &str) -> bool {
    let line = line.trim_start();
    !line.starts_with(['/', '*', '#', '}'])
        && (line.contains('(')
            || line
                .split_whitespace()
                .take(6)
                .any(|w| matches!(w, "class" | "fn" | "function")))
}

// Walk backwards through complete line comments and single-line attributes,
// or one complete JSDoc block. Refuse to guess at partial block boundaries.
fn doc_start(lines: &[&str]) -> Option<usize> {
    let mut start = lines.len();
    let mut documented = false;
    while start != 0 {
        let line = lines[start - 1].trim();
        if line.starts_with("///") && !line.starts_with("////") {
            documented = true;
        } else if !(line.starts_with("#[") && line.ends_with(']') && !line.contains(';')) {
            break;
        }
        start -= 1;
    }
    if documented {
        return Some(start);
    }
    let last = lines.get(start.checked_sub(1)?)?.trim();
    if !last.ends_with("*/") {
        return None;
    }
    while start > 0 {
        start -= 1;
        let line = lines[start].trim();
        let contents = if start + 1 == lines.len() {
            line.strip_suffix("*/")?
        } else {
            line
        };
        if contents.contains("*/") {
            return None;
        }
        if contents.starts_with("/**") {
            return Some(start);
        }
        if contents.contains("/*") {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(source: &str, from: usize, to: usize) -> ContextHit {
        ContextHit {
            id: "original".into(),
            source_id: "authorized".into(),
            kind: Kind::Git,
            label: String::new(),
            title: String::new(),
            text: source
                .lines()
                .skip(from - 1)
                .take(to - from + 1)
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned(),
            path: "src/lib.rs".into(),
            relative_path: "src/lib.rs".into(),
            heading: None,
            block: None,
            start_line: from,
            end_line: to,
            revision: "verified".into(),
            commit: None,
            dirty: false,
            allow_cloud: false,
        }
    }

    #[test]
    fn rust_attributes_follow_their_own_method() {
        let source = concat!(
            "impl Meter {\n",
            "    /// Current count.\n",
            "    #[inline]\n",
            "    pub fn count(&self) -> u32 {\n",
            "        self.count\n",
            "    }\n\n",
            "    /// Clear the meter.\n",
            "    #[inline]\n",
            "    pub fn clear(&mut self) { self.count = 0; }\n",
            "}\n",
        );
        let mut first = passage(source, 4, 9);
        let mut second = passage(source, 10, 11);
        assert!(align(&mut first, source));
        assert_eq!((first.start_line, first.end_line), (2, 6));
        assert_eq!(
            first.text,
            source
                .lines()
                .skip(1)
                .take(5)
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert!(!first.text.contains("Clear"));
        assert_eq!((&*first.id, &*first.revision), ("original", "verified"));
        assert!(!align(&mut first, source));
        assert!(align(&mut second, source));
        assert_eq!((second.start_line, second.end_line), (8, 11));
        assert!(second
            .text
            .starts_with("    /// Clear the meter.\n    #[inline]"));
    }

    #[test]
    fn javascript_multiline_docs_keep_original_lines() {
        let source = "/**\r\n * First line.\r\n * Second line.\r\n */\r\nexport function one() {\r\n  return 1;\r\n}\r\n/** Next. */\r\nfunction two() {}";
        let mut hit = passage(source, 5, 8);
        assert!(align(&mut hit, source));
        assert_eq!((hit.start_line, hit.end_line), (1, 7));
        assert_eq!(
            hit.text,
            "/**\n * First line.\n * Second line.\n */\nexport function one() {\n  return 1;\n}"
        );
    }

    #[test]
    fn bounds_are_inclusive_and_never_cut_implementation() {
        for (size, fits) in [(MAX_FRAGMENT_CHARS, true), (MAX_FRAGMENT_CHARS + 1, false)] {
            let code = "\nfn item() {}";
            let source = format!("/// {}{code}", "ñ".repeat(size - code.len() - 4));
            let mut hit = passage(&source, 2, 2);
            assert_eq!(align(&mut hit, &source), fits);
            assert_eq!(hit.text, if fits { source.as_str() } else { code.trim() });
        }
        for docs in [41, 42] {
            let source = format!("{}fn item() {{}}", "/// ok\n".repeat(docs));
            let mut hit = passage(&source, docs + 1, docs + 1);
            assert_eq!(align(&mut hit, &source), docs == 41);
            assert_eq!(hit.end_line, docs + 1);
        }
    }

    #[test]
    fn rejects_examples_partial_lines_and_unclosed_bodies() {
        for source in [
            "/// ```\nfn item() {}",
            "/** @example value */\nfn item() {}",
            "/// First\nfn item() {\n/// Nested\nfn nested() {}",
        ] {
            let mut hit = passage(source, 2, if source.contains("Nested") { 3 } else { 2 });
            let before = hit.text.clone();
            assert!(!align(&mut hit, source));
            assert_eq!(hit.text, before);
            assert_eq!(hit.start_line, 2);
        }
        let source = "/// First\nfn item() {}";
        let mut hit = passage(source, 2, 2);
        hit.text.truncate(4);
        assert!(!align(&mut hit, source));
        hit.start_line = usize::MAX;
        hit.end_line = usize::MAX;
        assert!(!align(&mut hit, source));
        hit.start_line = 0;
        assert!(!align(&mut hit, source));
    }
}
