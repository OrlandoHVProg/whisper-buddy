//! Flash 3.5 can cite an entire short excerpt directly. Longer excerpts
//! still require an explicit choice of span in the structured response.
use super::super::{
    citation_group, citation_indices, strip_proposal, technical_citations,
    DEFAULT_GEMINI_FLASH_MODEL,
};
use super::{arithmetic, clean, imports_only, substantive, Mode, ProviderPrompt, Rejection};

pub(in crate::whisperbuddy::providers) fn eligible(model: &str, p: &ProviderPrompt) -> bool {
    model == DEFAULT_GEMINI_FLASH_MODEL
        && p.evidence["sources"].as_array().is_some_and(|sources| {
            !sources.is_empty()
                && sources.iter().enumerate().all(|(i, s)| {
                    s["cite"] == i + 1
                        && substantive(s)
                        && s["text"].as_str().is_some_and(|t| t.lines().count() <= 12)
                })
        })
}

pub(in crate::whisperbuddy::providers) fn prepare(p: &mut ProviderPrompt) {
    arithmetic::add_examples(&mut p.evidence);
    p.instructions.push_str("Use backticks around arrays and code. Use parentheses for lists. Only [cite N] for citations. ");
}

// Only explicit source tags count. A bracketed value in the output must
// never acquire authority just because its number is in range.
pub(in crate::whisperbuddy::providers) fn render(
    p: &ProviderPrompt,
    raw: &str,
    finish: Option<&str>,
) -> Result<String, Rejection> {
    if finish != Some("STOP") {
        return Err(Rejection::Incomplete);
    }
    let sources = p.evidence["sources"].as_array().ok_or(Rejection::Shape)?;
    let raw = raw.trim();
    let text = technical_citations(strip_proposal(raw).unwrap_or(raw).trim(), sources.len());
    let mut prose = String::new();
    let mut ids = Vec::new();
    let mut rest = text.as_str();
    while let Some((before, tail)) = rest.split_once("[cite ") {
        let (body, after) = tail.split_once(']').ok_or(Rejection::Embedded)?;
        if body.contains(['[', '\n'])
            || before.ends_with(['\\', '!', '['])
            || after.starts_with(['(', '[']) && !after.starts_with("[cite ")
        {
            return Err(Rejection::Embedded);
        }
        let numbers = citation_group(body).ok_or(Rejection::InvalidId)?;
        for n in numbers {
            if n == 0 || n > sources.len() || sources[n - 1]["cite"] != n {
                return Err(Rejection::InvalidId);
            }
            if !ids.contains(&n) {
                ids.push(n);
            }
        }
        prose.push_str(before);
        prose.push(' ');
        rest = after;
    }
    prose.push_str(rest);
    let checked = clean(&prose)?;
    if !checked.chars().any(char::is_alphanumeric) {
        return Err(Rejection::Empty);
    }
    if ids.is_empty() || citation_indices(&text, usize::MAX) != ids {
        return Err(Rejection::Layout);
    }
    if !ids.iter().any(|&n| {
        let s = &sources[n - 1];
        s["kind"] == "git" && s["text"].as_str().is_some_and(|t| !imports_only(t))
    }) {
        return Err(Rejection::MissingRefs);
    }
    if super::wrong_symbol(checked, sources, &ids) {
        return Err(Rejection::Scope);
    }
    if arithmetic::contradiction(checked, &ids, sources) {
        return Err(Rejection::Calculation);
    }
    Ok(if p.flash_mode == Some(Mode::Design) {
        format!("PROPUESTA: {text}")
    } else {
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn short_prose_requires_an_explicit_unambiguous_code_source() {
        let mut p = ProviderPrompt {
            flash_mode: Some(Mode::Design),
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"How would you fix the count?", "sources":[
                {"kind":"git","cite":1,"text":"function count() { return 1; }"},
                {"kind":"obsidian","cite":2,"text":"Approved: count should return two."},
                {"kind":"git","cite":3,"text":"import { count } from './count';"}
            ]}),
        };
        assert!(eligible(DEFAULT_GEMINI_FLASH_MODEL, &p));
        let show = |s| render(&p, s, Some("STOP"));
        let answer = show("PROPOSAL: Returns `[1]` [cite 1]. Expected `[2]` [cite 2].").unwrap();
        assert_eq!(citation_indices(&answer, 3), vec![1, 2]);
        for bad in [
            "Result [1]",
            "Result [cite 2]",
            "Result [cite 3]",
            "Result [cite 0,1]",
            "Result [cite 1,4]",
            "Result [cite 1](invalid)",
            "Result [1,2] [cite 1]",
            "Result [cite 1] [cite x]",
            "```js\nx [cite 1]\n```",
            "Result `x [cite 1]`",
            "[cite 1]",
        ] {
            assert!(show(bad).is_err(), "{bad}");
        }
        assert!(render(&p, "Result [cite 1]", Some("MAX_TOKENS")).is_err());
        p.evidence["sources"][0]["text"] = json!("line\n".repeat(13));
        assert!(!eligible(DEFAULT_GEMINI_FLASH_MODEL, &p));
    }
}
