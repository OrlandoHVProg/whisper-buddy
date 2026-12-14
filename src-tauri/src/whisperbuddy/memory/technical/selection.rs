//! Re-rank only the verified shortlist. Do this before assigning cite numbers.
//! The query vocabulary, symbol links and word masks never leave this module.
use super::{
    call_hints, excerpts, fold, git_excerpts, local_context, term_matches, Excerpt, FocusTopic,
    LocalCitation, Source, SourceKind,
};

fn mentions_file(text: &str, file: &LocalCitation) -> bool {
    file.path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-' | '.'))
                .any(|token| token.trim_end_matches('.').eq_ignore_ascii_case(name))
        })
}

fn token(text: &str, name: &str) -> bool {
    name.chars().count() > 2
        && text
            .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
            .any(|part| part == name)
}

fn identifier(word: &str) -> bool {
    word.contains('_')
        || word
            .as_bytes()
            .windows(2)
            .any(|p| p[0].is_ascii_lowercase() && p[1].is_ascii_uppercase())
}

fn stem(file: &LocalCitation) -> &str {
    file.path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
}

/// Include both the original spelling and identifier components. Sharing
/// the leading directory, the unit of a number, or a status isn't evidence
/// that a policy governs this code.
fn concepts(topic: &FocusTopic, text: &str) -> u32 {
    let mut expanded = format!("{text} ");
    let mut lower = false;
    for ch in text.chars() {
        if lower && ch.is_uppercase() {
            expanded.push(' ');
        }
        expanded.push(ch);
        lower = ch.is_lowercase();
    }
    let folded = fold(&expanded);
    let words: Vec<_> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    topic
        .0
        .terms
        .iter()
        .take(32)
        .enumerate()
        .fold(0, |mask, (i, (terms, _))| {
            if terms
                .iter()
                .any(|term| words.iter().any(|word| term_matches(word, term)))
            {
                mask | (1 << i)
            } else {
                mask
            }
        })
}

pub(super) struct Subject {
    topic: Option<FocusTopic>,
    question: String,
    operations: u32,
    asks_notes: bool,
}

impl Subject {
    pub(super) fn new(question: &str) -> Self {
        let topic = FocusTopic::from_turn(question).and_then(|mut topic| {
            topic.0.terms.retain(|(terms, _)| {
                terms.iter().any(|term| term.chars().count() >= 4)
                    && !terms.iter().any(|term| {
                        [
                            "code", "codigo", "func", "prog", "aplic", "appr", "poli", "regl",
                            "rule", "regla", "diseno", "vault", "brief", "conven", "norm", "decis",
                            "prop", "pend", "proy", "proj", "team", "equip", "result", "salida",
                            "output", "return", "devuel", "actual", "curren", "numero", "number",
                            "string", "valor", "value", "minut", "second", "segund", "tiempo",
                            "time", "version", "archiv", "file",
                        ]
                        .iter()
                        .any(|prefix| term.starts_with(prefix))
                    })
            });
            (!topic.0.terms.is_empty()).then_some(topic)
        });
        let operations = local_context::technical_operations(question);
        let question = fold(question);
        const POLICY_REQUEST: &[&str] = &[
            "acuerd",
            "acord",
            "aprob",
            "propuest",
            "politic",
            "norma",
            "criteri",
            "requisit",
            "decis",
            "debe",
            "segun",
            "exig",
            "contrat",
            "nota",
            "borrador",
            "observacion",
            "agree",
            "approv",
            "propos",
            "policy",
            "policies",
            "rule",
            "regla",
            "diseno",
            "vault",
            "brief",
            "conven",
            "require",
            "draft",
            "plan",
            "contract",
            "spec",
            "guideline",
            "mandat",
            "design",
            "document",
            "note",
            "obsidian",
        ];
        let asks_notes = question.contains(".md")
            || question
                .split(|c: char| !c.is_alphabetic())
                .any(|word| POLICY_REQUEST.iter().any(|prefix| word.starts_with(prefix)));
        Self {
            topic,
            question,
            operations,
            asks_notes,
        }
    }

    /// Only exclude decisions when the question asks about the current
    /// output. A conditional verb, comparison with a rule or requested
    /// change can make the authorized notes relevant after all.
    fn execution_only(&self) -> bool {
        if self.asks_notes || self.topic.is_none() {
            return false;
        }
        let mut trace = false;
        for word in self.question.split(|c: char| !c.is_alphabetic()) {
            let starts = |roots: &[&str]| roots.iter().any(|r| word.starts_with(r));
            let conditional = word.len() > 5
                && ["aria", "arias", "eria", "erias", "iria", "irias", "riamos"]
                    .iter()
                    .any(|ending| word.ends_with(ending));
            if conditional
                || starts(&[
                    "fix",
                    "chang",
                    "patch",
                    "implement",
                    "should",
                    "would",
                    "improv",
                    "correct",
                    "instead",
                    "ensure",
                    "prevent",
                    "avoid",
                    "suggest",
                    "test",
                    "solv",
                    "guarantee",
                    "cambi",
                    "arregl",
                    "correg",
                    "ajust",
                    "solucion",
                    "evit",
                    "imped",
                    "mejor",
                    "garant",
                    "propon",
                    "prueb",
                    "necesit",
                    "quier",
                    "probar",
                    "alter",
                    "modific",
                    "compar",
                    "defin",
                    "permit",
                    "autoriz",
                    "allow",
                    "forbid",
                    "except",
                    "pending",
                    "pendient",
                    "recomend",
                    "recommend",
                    "expect",
                    "esperad",
                    "document",
                    "cumpl",
                ])
            {
                return false;
            }
            trace |= starts(&[
                "result", "retur", "print", "output", "happen", "count", "actual", "today", "now",
                "current", "code", "execute", "devuel", "muestra", "salida", "cuant", "recib",
                "codigo", "ahora", "pasar", "ocurre", "ejecut", "obtien", "queda", "entreg",
            ]) || matches!(word, "many" | "much" | "hoy" | "da" | "dan");
        }
        trace
    }

    fn scores(&self, text: &str) -> (u32, u32) {
        (
            self.topic.as_ref().map_or(0, |topic| concepts(topic, text)),
            self.operations & local_context::technical_operations(text),
        )
    }

    fn rank(&self, (_, source, file): Excerpt<'_>) -> (bool, u32, bool) {
        let name = file.heading.as_deref().unwrap_or_default();
        let symbol = fold(name);
        let explicit = mentions_file(&self.question, file)
            || (token(&self.question, &symbol)
                && (identifier(name)
                    || self.question.contains(&format!("{symbol}("))
                    || self.question.contains(&format!("`{symbol}`"))));
        let (words, operations) = self.scores(&source.text);
        let (labels, actions) = self.scores(&format!("{} {}", stem(file), name));
        let score = (words | labels).count_ones()
            + 2 * (actions | operations).count_ones()
            + (labels & words).count_ones();
        let executable = ["return ", "=>", " if ", "match ", "->"]
            .iter()
            .any(|s| source.text.contains(s));
        (explicit, score, executable)
    }

    pub(super) fn lead<'a>(&self, code: &[Excerpt<'a>]) -> Excerpt<'a> {
        // Keep the original ranking when the evidence ties.
        code.iter()
            .rev()
            .copied()
            .max_by_key(|item| self.rank(*item))
            .expect("nonempty code shortlist")
    }

    /// The strongest match is an exact symbol or an explicit link to the
    /// code file. Otherwise require a shared concept across all three texts.
    pub(super) fn related(
        &self,
        (_, code, file): Excerpt<'_>,
        (_, note, meta): Excerpt<'_>,
    ) -> bool {
        let text = format!(
            "{} {}",
            meta.heading.as_deref().unwrap_or_default(),
            note.text
        );
        let symbol = file.heading.as_deref().unwrap_or_default();
        if mentions_file(&text, file)
            || (identifier(symbol) && token(&text, symbol) && token(&code.text, symbol))
        {
            return true;
        }
        let (terms, ops) = self.scores(&code.text);
        let (mentioned, actions) = self.scores(&text);
        let shared = terms & mentioned;
        let same_operation = ops & actions != 0;
        if same_operation {
            return true;
        }
        if shared == 0 {
            return false;
        }
        // In long queries a single common noun is often the whole project,
        // not the operation. Avoid presenting a weak match as a policy.
        shared.count_ones() >= 2
            || self
                .topic
                .as_ref()
                .is_some_and(|topic| topic.0.terms.len() <= 4)
            || token(&text, symbol)
            || (stem(file).len() >= 4 && stem(file).eq_ignore_ascii_case(stem(meta)))
    }

    fn keep_note(&self, lead: Excerpt<'_>, note: Excerpt<'_>) -> bool {
        // Retrieval must stay recall-oriented when a policy is requested,
        // including a separate file with a decision, exception or dissent.
        // Keep uncertain candidates available without endorsing them.
        if self.asks_notes || self.topic.is_none() {
            return true;
        }
        let (_, source, meta) = note;
        let (words, ops) = self.scores(&format!(
            "{} {} {}",
            stem(meta),
            meta.heading.as_deref().unwrap_or_default(),
            source.text
        ));
        // Avoid introducing a note into a pure execution trace merely
        // because it names the same project. An explicit dependency,
        // multilingual operation or two independent terms are stronger.
        words.count_ones() >= 2 || ops != 0 || stem(meta) == stem(lead.2)
    }
}

/// Keep every code candidate. A short signature, caller or literal from a
/// different file can be essential even if the body has the best score.
pub(in crate::whisperbuddy) fn select_technical_sources(question: &str, sources: &mut Vec<Source>) {
    if sources.iter().any(|s| {
        !matches!(s.kind, SourceKind::Git | SourceKind::Obsidian)
            || s.meeting_id.is_some()
            || s.citation_number.is_some()
    }) {
        return;
    }
    let mut local = excerpts(sources);
    if local.len() != sources.len() || !sources.iter().any(|s| s.kind == SourceKind::Git) {
        return;
    }
    // A long physical line can have multiple independently citable chunks.
    // Suppress only exact duplicate ranges and bodies in the same revision.
    let mut seen = std::collections::HashSet::new();
    local.retain(|&(_, source, file)| {
        seen.insert((
            source.kind == SourceKind::Git,
            &file.source_id,
            &file.path,
            &file.revision,
            file.start_line,
            file.end_line,
            &source.text,
        ))
    });
    let code = git_excerpts(&local);
    let subject = Subject::new(question);
    let lead = subject.lead(&code);
    let links = call_hints(&code);
    let execution_only = subject.execution_only();
    let mut priorities = Vec::with_capacity(local.len());
    for item @ (n, source, file) in local {
        let priority = if source.kind == SourceKind::Obsidian {
            if execution_only {
                continue;
            }
            if subject.related(lead, item) {
                2
            } else if subject.keep_note(lead, item) {
                4
            } else {
                continue;
            }
        } else if n == lead.0 {
            0
        } else if (file.source_id == lead.2.source_id && file.path == lead.2.path)
            || links.contains(&[lead.0, n])
            || links.contains(&[n, lead.0])
        {
            1
        } else {
            3
        };
        priorities.push((priority, n));
    }
    priorities.sort_unstable();
    let mut original: Vec<_> = sources.drain(..).map(Some).collect();
    for (_, n) in priorities {
        sources.push(original[n - 1].take().expect("unique source position"));
    }
}
