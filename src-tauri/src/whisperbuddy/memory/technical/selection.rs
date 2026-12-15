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

struct Ranked<'a> {
    item: Excerpt<'a>,
    explicit: bool,
    addressed: bool,
    named: bool,
    subject: bool,
    strength: u32,
    executable: bool,
}

// Only promote a declaration in the syntactic position of the requested
// operation. A name inside a condition ("an empty balance") is weaker.
fn object_of_request(question: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    question.split(['.', '?', '!', ';', ':', ',', '\n']).any(|clause| {
        let terms: Vec<_> = clause
            .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
            .filter(|t| !t.is_empty()).collect();
        terms.iter().enumerate().any(|(i, term)| {
            *term == name && matches!(&terms[..i],
                [.., "explain" | "trace" | "run" | "evaluate" | "describe" | "fix" | "implement"
                | "compare" | "explica" | "ejecuta" | "evalua" | "corrige" | "compara"
                | "calcula" | "devuelve" | "retorna" | "produce" | "hace" | "funciona" | "imprime"
                | "function" | "funcion" | "metodo" | "method"]
                | [.., "what" | "how" | "why", "does" | "would" | "will"])
        })
    })
}

fn same_file(a: &LocalCitation, b: &LocalCitation) -> bool {
    a.source_id == b.source_id && a.path == b.path
}

/// A type can repeat more question words than its consumer. Preserve that file
/// as the topic for note matching, but show executable logic first if it uses
/// the type. For a standalone comment require an unambiguous implementation.
fn implementation(ranked: &[Ranked<'_>]) -> usize {
    let (n, source, file) = ranked[0].item;
    if ranked[0].executable {
        return n;
    }
    let symbol = file.heading.as_deref().unwrap_or_default();
    let mut bodies = ranked
        .iter()
        .filter(|r| r.executable && same_file(file, r.item.2))
        .map(|r| r.item);
    if symbol.is_empty()
        && source
            .text
            .lines()
            .all(|l| l.trim_start().starts_with("//"))
    {
        if let (Some((i, _, _)), None) = (bodies.next(), bodies.next()) {
            return i;
        }
    }
    bodies
        .find(|(_, candidate, _)| token(&candidate.text, symbol))
        .map_or(n, |(i, _, _)| i)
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
            "pauta",
            "directriz",
            "directrices",
            "lineamiento",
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
        let mut words = question.split(|c: char| !c.is_alphabetic());
        // "Hoy" can describe the input to a comparison. A contrast with
        // what is in force needs notes even when the user omits "policy".
        // Status alone ("código vigente") can still be a pure execution trace.
        let effective = words.clone().any(|w| matches!(w, "vigente" | "vigentes"))
            || question.contains("en vigor");
        let asks_notes = question.contains(".md")
            || words.any(|word| {
                POLICY_REQUEST.iter().any(|prefix| word.starts_with(prefix))
                    || (effective
                        && ["discrep", "contradic", "difier", "coincid", "contrast", "ajusta"]
                            .iter()
                            .any(|prefix| word.starts_with(prefix)))
            });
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
            if conditional || super::edit_command(word) || matches!(word, "completa" | "complete")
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
                    "measur",
                    "metric",
                    "medicion",
                    "procedur",
                    "procedimiento",
                    "cambi",
                    "arregl",
                    "correg",
                    "corrig",
                    "corrij",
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
            ]) || matches!(word, "many" | "much" | "hoy" | "da" | "dan" | "produce" | "producen");
        }
        trace
    }

    fn scores(&self, text: &str) -> (u32, u32) {
        (
            self.topic.as_ref().map_or(0, |topic| concepts(topic, text)),
            self.operations & local_context::technical_operations(text),
        )
    }

    /// A plural noun can be a file stem, or the name of a type used by
    /// another operation. Do not ground a solution on that match alone.
    pub(super) fn unambiguous_name(&self, item: Excerpt<'_>) -> bool {
        let rank = self.rank(item);
        rank.explicit || rank.named || (rank.executable
            && rank.item.2.heading.as_deref().is_some_and(|name| {
                let name = fold(name);
                token(&self.question, &name) && object_of_request(&self.question, &name)
            }))
    }

    fn rank<'a>(&self, item @ (_, source, file): Excerpt<'a>) -> Ranked<'a> {
        let name = file.heading.as_deref().unwrap_or_default();
        let symbol = fold(name);
        let mentioned = token(&self.question, &symbol);
        let addressed = mentions_file(&self.question, file)
            || (mentioned && (self.question.contains(&format!("{symbol}("))
                || self.question.contains(&format!("`{symbol}`"))));
        let explicit = addressed || (mentioned && identifier(name));
        let (words, operations) = self.scores(&source.text);
        let (labels, actions) = self.scores(&format!("{} {}", stem(file), name));
        let score = (words | labels).count_ones()
            + 2 * (actions | operations).count_ones()
            + (labels & words).count_ones();
        let executable = ["return ", "=>", " if ", "match ", "->"]
            .iter()
            .any(|s| source.text.contains(s));
        let named = self.named_entry(item);
        Ranked {
            item,
            explicit,
            addressed,
            named,
            subject: named && object_of_request(&self.question, &symbol),
            strength: score,
            executable,
        }
    }

    fn ranked<'a>(&self, code: &[Excerpt<'a>]) -> Vec<Ranked<'a>> {
        let mut ranked: Vec<_> = code.iter().map(|&item| self.rank(item)).collect();
        // An explicit path or invocation comes first. Otherwise, when the
        // question names both the public entry and a helper to edit, spelling
        // the helper in camelCase must not hide the caller's policy.
        ranked.sort_by_key(|r| std::cmp::Reverse((
            r.addressed, r.subject, r.explicit, r.named, r.strength, r.executable,
        )));
        ranked
    }

    // Two equally plausible declarations in different files are not a
    // reason to discard evidence or offer an arbitrary entry point.
    fn ambiguous(ranked: &[Ranked<'_>]) -> bool {
        let first = &ranked[0];
        ranked[1..].iter().any(|r| {
            (first.named || first.explicit)
                && (first.addressed, first.explicit, first.subject, first.named)
                    == (r.addressed, r.explicit, r.subject, r.named)
                && !same_file(first.item.2, r.item.2)
                && first.item.2.heading == r.item.2.heading
        })
    }

    pub(super) fn lead<'a>(&self, code: &[Excerpt<'a>]) -> Option<Excerpt<'a>> {
        let ranked = self.ranked(code);
        (!Self::ambiguous(&ranked)).then_some(ranked[0].item)
    }

    /// Distinguish an entry point named in the question from an incidental
    /// match on a variable, type or directory. An explicit file lookup can
    /// still be a request to compare several functions inside that file.
    fn named_entry(&self, (_, source, file): Excerpt<'_>) -> bool {
        let Some(name) = file.heading.as_deref() else {
            return false;
        };
        if !token(&self.question, &fold(name)) || mentions_file(&self.question, file) {
            return false;
        }
        source.text.lines().any(|line| {
            let Some((before, after)) = line.split_once(name) else {
                return false;
            };
            matches!(
                before.split_whitespace().last(),
                Some("function" | "fn" | "def" | "func" | "fun")
            ) && after.trim_start().starts_with(['(', '<'])
        })
    }

    /// Filter entire unrelated files only on a strong topic match. Keep
    /// definitions, constants, call chains and ambiguous or named files.
    fn unrelated(
        &self,
        file: &LocalCitation,
        ranked: &[Ranked<'_>],
        links: &[[usize; 2]],
        named: bool,
    ) -> bool {
        let lead = &ranked[0];
        // Four points require at least two corroborated concepts or operations.
        if (!named && lead.strength < 4) || lead.item.2.source_id != file.source_id {
            return false;
        }
        let mut has_body = false;
        for r in ranked {
            let (n, source, meta) = r.item;
            if !same_file(file, meta) {
                continue;
            }
            has_body |= r.executable;
            let name = meta.heading.as_deref().unwrap_or_default();
            if r.explicit
                || (!named && r.strength >= 2)
                || token(&self.question, &fold(name))
                || links.iter().any(|pair| pair.contains(&n))
                || ranked.iter().any(|candidate| {
                    let (_, other, peer) = candidate.item;
                    peer.source_id == file.source_id
                        && peer.path != file.path
                        && (token(&other.text, name)
                            || token(&source.text, peer.heading.as_deref().unwrap_or_default())
                            || mentions_file(&other.text, file))
                })
            {
                return false;
            }
        }
        has_body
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

/// Avoid introducing a different topic when both the named operation
/// and its governing note are already available.
pub(in crate::whisperbuddy) fn evidence_scope(question: &str, sources: &[Source]) -> EvidenceScope {
    let local = excerpts(sources);
    let code = git_excerpts(&local);
    let subject = Subject::new(question);
    let named = code.iter().any(|&item| subject.unambiguous_name(item));
    let grounded = named && local.iter().any(|&item| {
        item.1.kind == SourceKind::Obsidian && super::note_topics(item.2, &item.1.text).0
            && code.iter().any(|&entry| subject.related(entry, item))
    });
    EvidenceScope { named, notes: subject.asks_notes && !grounded }
}

pub(in crate::whisperbuddy) struct EvidenceScope {
    pub named: bool,
    pub notes: bool,
}

/// Keep the selected implementation alongside its declaration and helpers.
pub(in crate::whisperbuddy) enum NoteScope {
    Automatic,
    Linked,
    CodeOnly,
}

pub(in crate::whisperbuddy) fn select_technical_sources(
    question: &str, sources: &mut Vec<Source>, scope: NoteScope,
) {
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
    let ranked = subject.ranked(&code);
    if Subject::ambiguous(&ranked) {
        let keep: Vec<_> = local.iter().map(|(n, _, _)| *n).collect();
        let mut positions = keep.into_iter().peekable();
        let mut i = 0;
        sources.retain(|_| {
            i += 1;
            positions.next_if_eq(&i).is_some()
        });
        return;
    }
    let lead = ranked[0].item;
    let body = implementation(&ranked);
    let links = call_hints(&code);
    let named = ranked[0].named;
    let execution_only = match scope {
        NoteScope::Automatic => subject.execution_only(),
        NoteScope::Linked => false,
        NoteScope::CodeOnly => named || subject.execution_only(),
    };
    // Keep the broad shortlist when no note can be tied to the entry point
    // (e.g. a policy in another language). Once linked, prefer that topic,
    // preserving decisions and drafts about the same operation or a helper.
    let linked_note = |item: Excerpt<'_>| {
        let (_, note, meta) = item;
        code.iter().any(|&entry @ (n, _, file)| {
            (same_file(file, lead.2) || links.contains(&[body, n]))
                && ((stem(file).len() >= 4 && stem(file).eq_ignore_ascii_case(stem(meta)))
                    || token(&note.text, file.heading.as_deref().unwrap_or_default())
                    || subject.related(entry, item))
        })
    };
    let focused = named
        && !execution_only
        && local
            .iter()
            .any(|&item| item.1.kind == SourceKind::Obsidian && linked_note(item));
    let bilingual = std::cell::OnceCell::new();
    let vocabulary = || bilingual.get_or_init(|| local_context::EvidenceQuery::new(question));
    let translated = |note: &Source| {
        if !subject.asks_notes {
            return false;
        }
        let query = vocabulary();
        let words = query.signals(&note.text);
        let heading = lead.2.heading.as_deref().unwrap_or_default();
        words.translated.count_ones() >= 2
            || words.translated & query.signals(heading).direct != 0
    };
    // When the user has not named an entry, two independent literal
    // concepts in the path and implementation can corroborate another file.
    let corroborated = |file: &LocalCitation, source: &Source| {
        if named {
            return false;
        }
        let query = vocabulary();
        let body = query.signals(&source.text).direct;
        let path = query.signals(&file.path.to_string_lossy()).direct;
        body != 0 && path != 0 && (body | path).count_ones() >= 2
    };
    let mut priorities = Vec::with_capacity(local.len());
    for item @ (n, source, file) in local {
        let priority = if source.kind == SourceKind::Obsidian {
            if execution_only {
                continue;
            }
            if subject.related(lead, item) {
                2
            } else if focused {
                if !linked_note(item)
                    && !mentions_file(&subject.question, file)
                    && !translated(source)
                    && !token(&subject.question, &fold(stem(file)))
                {
                    continue;
                }
                2
            } else if subject.keep_note(lead, item) || translated(source) {
                4
            } else {
                continue;
            }
        } else if n == body {
            0
        } else if same_file(file, lead.2)
            || links.contains(&[body, n])
            || links.contains(&[n, body])
        {
            1
        } else if subject.unrelated(file, &ranked, &links, named) && !corroborated(file, source) {
            continue;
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
