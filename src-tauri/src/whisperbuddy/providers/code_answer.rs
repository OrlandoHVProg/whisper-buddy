//! Evidence, current behavior and a proposed change have different contracts.
//! No model-supplied Markdown is trusted as a citation or a source identifier.
use super::{
    flash_code::{self, Mode},
    Ask, ProviderPrompt, ResponseLength,
};
use serde_json::Value;

mod contracts;
mod declaration;
pub(super) use contracts::percentage_plan;
mod fields;
mod measurement;
pub(super) mod compact;

/// The same decision controls the prompt, generation settings, streaming,
/// source revalidation and final reader. Choose from the actual evidence,
/// not an approximation of it before the authorized context is assembled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contract {
    Plain,
    Compact,
}

impl Contract {
    pub(super) fn select(model: &str, p: &ProviderPrompt, ask: &Ask) -> Self {
        if ask.provider != super::Provider::GeminiFlash
            || !super::flash_lite(model)
            || ask.automatic
            || ask.focus_segment_id.is_some()
            || ask.response_length == ResponseLength::Detailed
            || p.lookup.is_some()
            || !super::standalone_code_context(p)
        {
            Self::Plain
        } else {
            Self::Compact
        }
    }

    pub(super) fn prepare(self, p: &mut ProviderPrompt) {
        match self {
            Self::Plain => {}
            Self::Compact => compact::prepare(p),
        }
    }
}

/// Whether the answer about a change has a field for each part: the question names one function.
pub(super) fn fixed_fields(p: &ProviderPrompt) -> bool {
    fields::entry(p).is_some()
}

fn language(p: &ProviderPrompt) -> Option<whatlang::Lang> {
    flash_code::answer_language(p.evidence["question"].as_str().unwrap_or_default())
}

fn has_notes(p: &ProviderPrompt) -> bool {
    p.evidence["sources"]
        .as_array()
        .is_some_and(|s| s.iter().any(|v| v["kind"] == "obsidian" && substantive(v)))
}

fn substantive(source: &Value) -> bool {
    source["text"]
        .as_str()
        .is_some_and(|s| s.chars().any(char::is_alphanumeric))
}

pub(super) fn imports_only(text: &str) -> bool {
    let mut found = false;
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let statement = line.trim_end_matches(';');
        if statement.contains(';')
            || !(statement.starts_with("import ")
                || (statement.starts_with("from ") && statement.contains(" import ")))
        {
            return false;
        }
        found = true;
    }
    found
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum Rejection {
    Incomplete,
    Shape,
    Empty,
    MissingRefs,
    InvalidId,
    WrongKind,
    Scope,
    Embedded,
    InlineNumericGroup,
    Layout,
    Calculation,
    Constraint,
}

impl Rejection {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Incomplete => "incomplete_stream",
            Self::Shape => "invalid_fields",
            Self::Empty => "empty_claim",
            Self::MissingRefs => "missing_references",
            Self::InvalidId => "invalid_reference",
            Self::WrongKind => "wrong_source_type",
            Self::Scope => "operation_mismatch",
            Self::Embedded => "inline_reference",
            Self::InlineNumericGroup => "inline_numeric_group",
            Self::Layout => "rendered_references",
            Self::Constraint => "constraint_mismatch",
            Self::Calculation => "calculation_mismatch",
        }
    }

    pub(super) fn message(self, p: &ProviderPrompt) -> String {
        let (es,en)=match self {
            Self::Constraint=>("La solución incumple una restricción de recorrido, orden o mutación de la entrada.","The solution breaks an input traversal, ordering or mutation constraint."),
            Self::Calculation=>("El cálculo contradice una comprobación local. Revisa las operaciones en las fuentes.","The calculation conflicts with a local check. Review the operations in the sources."),
            Self::Incomplete=>("Gemini no terminó la respuesta. Vuelve a pedirla.","Gemini did not finish the answer. Ask again."),
            Self::Shape|Self::Empty=>("Gemini devolvió una respuesta incompleta. Prueba con una pregunta más concreta.","Gemini returned an incomplete answer. Try a more specific question."),
            _=>("No pude vincular la respuesta con los fragmentos citados. Revisa las fuentes de la reunión.","I couldn't match the answer to its cited excerpts. Check the meeting sources."),
        };
        match language(p) {
            Some(whatlang::Lang::Spa) => es,
            Some(whatlang::Lang::Eng) => en,
            _ => super::tr(es, en),
        }
        .to_owned()
    }
}

// Diagnostic only. Called exclusively after clean has rejected the original
// field. A numeric group may be a list OR a citation. Never infer which.
// Count only unambiguous shapes. A competing label, tag or singleton anywhere
// (even inside a code span) keeps the generic reason.
fn inline_diagnostic(text: &str) -> Rejection {
    if text.starts_with(super::MEETING_QUESTION_MARKER) || super::strip_proposal(text).is_some() {
        return Rejection::Embedded;
    }
    let mut grouped = false;
    for part in text.split('[').skip(1) {
        if part
            .trim_start()
            .get(..4)
            .is_some_and(|tag| tag.eq_ignore_ascii_case("cite"))
        {
            return Rejection::Embedded;
        }
        let Some((body, _)) = part.split_once(']') else {
            continue;
        };
        let Some(numbers) = super::citation_group(body) else {
            continue;
        };
        if numbers.len() < 2 {
            return Rejection::Embedded;
        }
        grouped = true;
    }
    if grouped {
        Rejection::InlineNumericGroup
    } else {
        Rejection::Embedded
    }
}

fn clean(text: &str) -> Result<&str, Rejection> {
    let s = text.trim();
    if s.is_empty() {
        return Err(Rejection::Empty);
    }
    // Validate each field before adding labels. A leading proposal label can
    // otherwise hide an opening fence from the line-based Markdown reader.
    let mut fence = None;
    for line in s.lines().map(str::trim) {
        if let Some(marker) = fence {
            if line == marker {
                fence = None;
            }
        } else {
            fence = ["```", "~~~"].into_iter().find(|m| line.starts_with(m));
        }
    }
    if fence.is_some() {
        return Err(Rejection::Layout);
    }
    if !super::citation_indices(s, usize::MAX).is_empty()
        || !super::citation_indices(&format!("field {s}"), usize::MAX).is_empty()
        || s.to_ascii_lowercase().contains("[cite ")
        || s.starts_with(super::MEETING_QUESTION_MARKER)
        || super::strip_proposal(s).is_some()
    {
        return Err(inline_diagnostic(s));
    }
    Ok(s)
}

// A named function in the explanation must not be attributed to an
// unrelated file when its definition is in a different supplied excerpt.
fn wrong_symbol(text: &str, sources: &[Value], refs: &[usize]) -> bool {
    sources.iter().enumerate().any(|(i, source)| {
        let Some(symbol) = source.pointer("/file/heading").and_then(Value::as_str) else {
            return false;
        };
        if source["kind"] != "git"
            || refs.contains(&(i + 1))
            || symbol.len() < 3
            || !symbol
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
        {
            return false;
        }
        let named = text.match_indices(symbol).any(|(pos, _)| {
            let rest = &text[pos + symbol.len()..];
            !text[..pos].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'))
                && rest.starts_with('(')
        });
        named
            && !refs.iter().any(|&id| {
                let cited = &sources[id - 1];
                cited["text"].as_str().is_some_and(|s| s.contains(symbol))
                    || cited["file"]["path"]
                        .as_str()
                        .is_some_and(|path| source["file"]["path"] == path)
            })
    })
}
