//! Separate the requested attribute from the entity and narrative.
//! POS tags are hints, not answer data. Missing tags leave lexical search intact.
use super::{any, facts, fold, term_matches, Question, CV, GENERIC, JOB, PREP};
use crate::whisperbuddy::integrations::word_classes;

// A missing noun is a much stronger signal when the question and
// evidence are in the same language. Only use this with a clear
// majority of function words. Uncertain and mixed text stay eligible.
pub(super) fn language(text: &str) -> i32 {
    let mut votes = 0i32;
    for token in fold(text).split(|c: char| !c.is_alphabetic()) {
        votes += match token {
            "which" | "what" | "who" | "where" | "when" | "how" | "the" | "did" | "of" | "by"
            | "from" | "and" | "with" | "for" | "was" | "does" | "have" | "our" | "we" | "my"
            | "were" | "to" | "this" | "their" | "his" | "her" | "in" => 1,
            "que" | "cual" | "cuando" | "cuantos" | "cuantas" | "quien" | "donde" | "el"
            | "los" | "las" | "un" | "de" | "del" | "con" | "por" | "para" | "en" | "fue"
            | "al" | "su" | "mi" | "desde" | "como" | "nuestro" | "la" | "se" | "y" => -1,
            _ => 0,
        };
    }
    if votes.abs() >= 2 {
        votes.signum()
    } else {
        0
    }
}

// A short question may have just one language cue. Never infer
// language from isolated values, headings, or neutral snippets.
fn question_language(raw: &str) -> i32 {
    let vote = language(raw);
    if vote != 0 {
        return vote;
    }
    let lower = fold(raw);
    match lower
        .split(|c: char| !c.is_alphabetic())
        .find(|s| !s.is_empty())
    {
        Some(
            "que" | "cual" | "cuales" | "como" | "cuanto" | "cuanta" | "cuantos" | "cuantas"
            | "donde" | "cuando" | "quien" | "quienes",
        ) => -1,
        Some("how" | "when" | "what" | "where" | "which" | "who") => 1,
        _ if raw.contains('¿') => -1,
        _ => 0,
    }
}

pub(super) struct Intent {
    pub topic: String,
    nouns: String,
    pub literal: bool,
    pub attribute: Option<String>,
    pub head: Option<String>,
    language: i32,
    pub person: Option<String>,
    pub subjects: Vec<String>,
    pub separate_predicates: bool,
    pub action: bool,
    pub narrative: bool,
    pub identity: bool,
    pub instrument: bool,
    pub selection: bool,
    pub identification: bool,
    pub predicates: String,
}

fn broad(w: &str) -> bool {
    [CV, JOB, PREP, GENERIC].iter().any(|g| any(w, g))
        || any(
            w,
            &[
                "question",
                "pregunt",
                "proof",
                "eviden",
                "acredita",
                "dato",
                "informacion",
                "information",
                "task",
                "point",
                "punto",
                "accion",
                "action",
                "reto",
                "challenge",
                "type",
                "tipo",
                "kind",
                "story",
                "idea",
                "situation",
                "situac",
                "ejemplo",
                "requisit",
                "requirement",
                "reason",
                "advice",
                "step",
                "paso",
                "approach",
                "fortalez",
                "strength",
                "skill",
                "habilid",
                "perfil",
                "profile",
                "part",
                "section",
                "apartad",
                "logro",
                "achievement",
                "option",
                "opcion",
                "detail",
                "detalle",
                "resultado",
                "result",
                "aspect",
                "caso",
                "case",
                "work",
                "forma",
                "manera",
                "cambio",
                "change",
                "company",
                "empresa",
                "actual",
                "main",
                "best",
                "my",
                "the",
                "personal",
                "ejercici",
                "scenario",
                "escenario",
                "actividad",
                "problem",
                "problema",
                "criterio",
                "criterion",
                "metodo",
                "method",
                "tecnica",
                "technique",
                "estrateg",
                "strateg",
                "decision",
                "objetivo",
                "objetiv",
                "goal",
                "dificultad",
                "difficulty",
                "solucion",
                "solution",
                "tarea",
                "razon",
                "motivo",
                "riesgo",
                "risk",
                "example",
            ],
        )
}
fn label(w: &str) -> bool {
    any(
        w,
        &[
            "nombre",
            "name",
            "number",
            "numero",
            "amount",
            "total",
            "codigo",
            "code",
            "value",
            "valor",
            "exact",
            "specific",
            "particular",
            "concret",
            "precis",
            "literal",
            "completo",
            "full",
            "oficial",
            "official",
        ],
    )
}

pub(super) fn analyze(raw: &str, names: &[String]) -> Intent {
    let bounded: String = raw
        .chars()
        .rev()
        .take(1000)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let words = word_classes(&bounded);
    // Auxiliary verbs are not independent actions.
    let predicates = words
        .iter()
        .filter(|(_, tag)| tag == "Verb")
        .map(|(w, _)| fold(w))
        .filter(|w| {
            !matches!(
                w.as_str(),
                "did"
                    | "do"
                    | "does"
                    | "can"
                    | "could"
                    | "would"
                    | "should"
                    | "will"
                    | "am"
                    | "is"
                    | "are"
                    | "was"
                    | "were"
                    | "be"
                    | "has"
                    | "had"
                    | "have"
                    | "es"
                    | "son"
                    | "fue"
                    | "era"
                    | "ser"
                    | "hay"
                    | "tiene"
                    | "tienen"
                    | "figura"
                    | "indica"
                    | "aparece"
                    | "consta"
                    | "menciona"
                    | "says"
                    | "mentions"
                    | "lists"
            )
        })
        .take(8)
        .collect::<Vec<_>>()
        .join(" ");
    let action = !predicates.is_empty();
    let separate_predicates = words.iter().enumerate().any(|(i, (w, _))| {
        if !matches!(fold(w).as_str(), "and" | "y") {
            return false;
        }
        let right = &words[i + 1..];
        let asks = right.iter().take(3).any(|(w, _)| {
            matches!(
                fold(w).as_str(),
                "who"
                    | "what"
                    | "which"
                    | "where"
                    | "when"
                    | "how"
                    | "que"
                    | "cual"
                    | "quien"
                    | "cuando"
                    | "donde"
                    | "como"
                    | "cuanto"
                    | "cuantos"
                    | "cuantas"
            )
        });
        asks || words[..i].iter().any(|(_, t)| t == "Verb")
            && right.iter().any(|(_, t)| t == "Verb")
    });
    let useful = |w: &str| {
        w.len() >= 3
            && !broad(w)
            && !label(w)
            && !names.iter().any(|n| n.split_whitespace().any(|t| t == w))
    };
    let nouns = words
        .iter()
        .filter(|(_, tag)| tag == "Noun")
        .map(|(w, _)| fold(w))
        .filter(|w| {
            useful(w)
                && !any(
                    w,
                    &[
                        "time",
                        "tiempo",
                        "duration",
                        "duracion",
                        "date",
                        "fecha",
                        "year",
                        "ano",
                        "hora",
                        "hour",
                        "day",
                        "dia",
                        "person",
                        "persona",
                        "name",
                        "nombre",
                        "cantidad",
                        "amount",
                        "value",
                        "valor",
                        "tool",
                        "herramient",
                        "metodo",
                        "method",
                        "way",
                        "forma",
                        "company",
                        "empresa",
                        "project",
                        "proyecto",
                    ],
                )
        })
        .take(10)
        .collect::<Vec<_>>()
        .join(" ");
    let topic = words
        .iter()
        .filter(|(_, tag)| matches!(tag.as_str(), "Noun" | "Adjective"))
        .map(|(w, _)| fold(w))
        .filter(|w| useful(w))
        .take(12)
        .collect::<Vec<_>>()
        .join(" ");
    let mut keys = Vec::new();
    let mut head = None;
    if let Some(i) = words.iter().position(|(w, _)| {
        matches!(
            fold(w).as_str(),
            "which" | "what" | "que" | "cual" | "cuales"
        )
    }) {
        for (original, tag) in words.iter().skip(i + 1).take(9) {
            let w = fold(original);
            if label(&w)
                || (keys.is_empty()
                    && matches!(
                        w.as_str(),
                        "is" | "was"
                            | "are"
                            | "were"
                            | "es"
                            | "son"
                            | "fue"
                            | "era"
                            | "en"
                            | "of"
                            | "de"
                            | "del"
                            | "el"
                            | "la"
                            | "the"
                            | "my"
                            | "mi"
                            | "your"
                            | "sus"
                            | "su"
                            | "para"
                    ))
            {
                continue;
            }
            if tag == "Noun" && broad(&w) {
                break;
            }
            if tag == "Verb" || tag == "Preposition" || tag == "Pronoun" || tag == "Conjunction" {
                break;
            }
            if (tag == "Noun" || tag == "Adjective" && keys.is_empty() && w.len() > 4) && useful(&w)
            {
                let english = matches!(fold(&words[i].0).as_str(), "which" | "what");
                if tag == "Noun" && (english || head.is_none()) {
                    head = Some(w.clone());
                }
                keys.push(w);
            }
        }
    }
    let q = fold(&bounded);
    let person = (any(
        &q,
        &["name", "nombre", "apellido", "surname", "quien", "who"],
    ) && any(
        &q,
        &[
            "manager",
            "director",
            "supervisor",
            "interviewer",
            "entrevistador",
            "jefe",
            "jefa",
            "recruiter",
            "reclutador",
            "mentor",
            "responsable",
            "contacto",
            "contact",
            "interlocutor",
            "hiring",
            "coordinator",
            "coordinador",
            "tutor",
            "firmante",
            "referee",
            "referrer",
            "person",
            "persona",
        ],
    ) && !any(&q, &["phone", "correo", "email", "telefono", "extension"]))
        || any(&q, &["who", "quien"]) && any(&q, &["name", "nombre", "apellido", "surname"])
        || q.contains("como se llama la persona")
        || [
            "como se llama el ",
            "como se llama la ",
            "como se llamaba el ",
            "como se llamaba la ",
        ]
        .iter()
        .any(|s| q.contains(s));
    // Distinguish an invitation to describe an action from a field
    // lookup. A paraphrased answer need not repeat the category noun.
    let lead = q.rsplit_once('¿').map_or(q.as_str(), |(_, s)| s).trim();
    let narrative = (action || lead.starts_with("como ") || lead.starts_with("how "))
        && !any(
            lead,
            &[
                "exact",
                "especific",
                "concret",
                "identifica",
                "name",
                "nombre",
            ],
        )
        && ([
            "como ",
            "how ",
            "por que ",
            "why ",
            "de donde ",
            "donde ",
            "where ",
            "que ",
            "what ",
            "con que ",
            "en que ",
            "a que ",
            "cual ",
            "cuales ",
        ]
        .iter()
        .any(|s| lead.starts_with(s))
            || lead.contains(" did ")
            || lead.contains(" would "));
    let identity = [
        "what company",
        "which company",
        "which organisation",
        "which organization",
        "que empresa",
        "que organizacion",
        "que entidad",
        "quien del ",
        "who on ",
        "which member",
        "que miembro",
        "who was the",
        "who is the",
        "which vendor",
        "which supplier",
        "quien fue el",
        "quien fue la",
    ]
    .iter()
    .any(|s| lead.starts_with(s));
    // Asking for the identity of a particular item is different
    // from asking for a description of a procedure. In the first
    // case the item itself needs corroboration.
    let selection = head.is_some()
        && (lead.starts_with("which ")
            || lead.starts_with("cual ")
            || lead.starts_with("cuales ")
            || lead.starts_with("what ")
            || lead.starts_with("que ")
            || lead.starts_with("con que ")
            || lead.starts_with("en que "));
    Intent {
        selection,
        // A request to pick a specific entity has a stronger
        // evidentiary burden than an invitation to describe a process.
        identification: selection
            && (lead.starts_with("which ")
                || lead.starts_with("cual ")
                || lead.starts_with("cuales ")
                || any(
                    lead,
                    &[
                        "exact",
                        "specific",
                        "concret",
                        "identific",
                        "nombre",
                        "name",
                    ],
                )),
        instrument: head.is_some()
            && (any(
                lead,
                &[
                    "use",
                    "used",
                    "utiliz",
                    "usaba",
                    "empleo",
                    "empleaba",
                    "utilic",
                    "eligio",
                    "elegist",
                    "escog",
                    "chose",
                    "choose",
                    "selected",
                    "compr",
                    "bought",
                    "purchase",
                    "manufactur",
                ],
            ) || lead.starts_with("which ")
                || lead.starts_with("what kind of "))
            && !any(
                head.as_deref().unwrap_or_default(),
                &[
                    "metod",
                    "method",
                    "tecnic",
                    "technique",
                    "herramient",
                    "tool",
                    "approach",
                    "criteri",
                    "recurso",
                    "material",
                    "ejemplo",
                    "example",
                    "estrateg",
                    "strateg",
                    "solucion",
                    "solution",
                    "process",
                    "procedim",
                    "proceso",
                ],
            ),
        identity,
        narrative,
        topic,
        nouns,
        subjects: entities(raw),
        separate_predicates,
        action,
        predicates,
        person: person.then_some(q),
        literal: words.iter().any(|(w, _)| label(&fold(w))),
        head,
        language: question_language(&bounded),
        attribute: (!keys.is_empty()).then(|| keys.join(" ")),
    }
}

impl Question {
    // A reference to the task alone does not identify a participant.
    pub(super) fn identifies_party(&self, s: &str) -> bool {
        let role = any(
            &fold(s),
            &[
                "manager",
                "director",
                "supplier",
                "vendor",
                "supervisor",
                "specialist",
                "assist",
                "coordinat",
                "responsable",
                "asistent",
                "especialista",
                "encargad",
                "proveedor",
                "coordinad",
                "departament",
                "department",
                "agency",
                "agencia",
            ],
        );
        role || s.split_whitespace().skip(1).map(subject_token).any(|w| {
            w.len() >= 3
                && w.starts_with(char::is_uppercase)
                && !self.intent.subjects.contains(&fold(w))
        })
    }

    // If a question names an action, a count of the same object
    // under another verb is not the answer. Preserve paraphrases with
    // no clear action, and allow role or name answers to "who".
    pub(super) fn missing_action(&self, passage: &str) -> bool {
        if !self.facts.subject_needed() {
            return false;
        }
        let verbs = self
            .intent
            .predicates
            .split_whitespace()
            .filter(|s| s.chars().count() >= 4)
            .filter(|s| {
                !matches!(
                    *s,
                    "have"
                        | "does"
                        | "need"
                        | "needs"
                        | "require"
                        | "requires"
                        | "required"
                        | "include"
                        | "includes"
                        | "included"
                        | "last"
                        | "lasted"
                        | "take"
                        | "took"
                        | "debe"
                        | "debo"
                        | "tengo"
                        | "tiene"
                        | "tienen"
                        | "dura"
                        | "duro"
                        | "durar"
                        | "hizo"
                        | "haber"
                        | "tener"
                        | "hacer"
                        | "exige"
                        | "pide"
                        | "requiere"
                        | "permite"
                        | "seria"
                        | "puedo"
                )
            })
            .collect::<Vec<_>>();
        let [verb] = verbs.as_slice() else {
            return false;
        };
        let wanted = self.coverage(verb);
        if wanted == 0 {
            return false;
        }
        !facts::clauses(passage).any(|s| self.coverage(s) & wanted != 0 && self.facts.supports(s))
    }

    // When the head and the subject are both missing, an employer
    // or a generic activity shared by several pages is not sufficient.
    pub(super) fn object_count(&self, passage: &str, names: u32) -> (u32, u32) {
        let objects = self.coverage(&self.intent.nouns) & !names;
        (
            objects.count_ones(),
            (self.coverage(passage) & objects).count_ones(),
        )
    }

    pub(super) fn nouns_supported(&self, passage: &str, names: u32) -> bool {
        let (asked, matched) = self.object_count(passage, names);
        asked == 0 || matched != 0
    }

    pub(super) fn coverage(&self, text: &str) -> u32 {
        self.matches(text).iter().fold(0, |mask, (_, m)| mask | m)
    }

    // A single-company posting or preparation sheet may name the
    // employer only in the header. Require two independent topical
    // matches in the statement before accepting an implicit subject.
    pub(super) fn has_scoped_statement(&self, passage: &str, names: u32) -> bool {
        let topics = self.coverage(&self.intent.topic) & !names;
        if topics.count_ones() < 2 {
            return false;
        }
        passage.split(". ").flat_map(|s| s.split(".\n")).any(|s| {
            (self.coverage(s) & topics).count_ones() >= 2
                && !starts_with_name(s, self)
                && self.facts.supports(s)
        })
    }

    // A project and a number elsewhere on the page do not establish a
    // connection. Check the same statement for name, qualifier and value.
    pub(super) fn grounded_value(&self, passage: &str, names: u32) -> bool {
        if !self.facts.supports(passage) {
            return false;
        }
        if !self.strict {
            return true;
        }
        let subjects = &self.intent.subjects;
        let wanted = entity_mask(passage, subjects);
        let metric = self.facts.metric()
            || self.facts.unbound_value() && self.intent.literal && !self.same_language(passage);
        if self.facts.constrained() && !metric && !self.facts.has_unit() && !self.multi {
            let focus = self.coverage(&self.intent.topic) & !names;
            let matched = self.coverage(passage) & focus;
            // Do not infer the requested object from a unit, date or an
            // organization alone. Require a second concept for a specific
            // multi-part lookup such as a service's monthly revenue.
            if focus.count_ones() >= 3 && matched.count_ones() < 2 {
                return false;
            }
        }
        if !metric && (!self.facts.constrained() || wanted == 0) && self.intent.person.is_none() {
            return true;
        }
        let units = self.coverage(
            "total time duration date fecha month mes year ano hour hora minute minuto day dia \
             week semana exact percent porcentaje amount number euro euros dollar precio how many cuantos cantidad",
        );
        let topics = self.coverage(&self.intent.topic) & !(units | names);
        let matched = self.coverage(passage) & topics;
        if metric && topics != 0 && matched == 0 {
            return false;
        }
        let mut previous = 0;
        let mut previous_subject = 0;
        let mut heading = false;
        for sentence in passage
            .split(". ")
            .flat_map(|s| s.split(".\n"))
            .flat_map(|s| s.split([';', '!', '?']))
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let subject = entity_mask(sentence, subjects);
            let named = wanted != 0 && subject == wanted;
            // A short standalone heading governs the following lines
            // until a different heading or subject takes over.
            let title = is_title(sentence);
            let switched = !named && (subject != 0 || title || starts_with_name(sentence, self));
            if title || switched || named && wanted.count_ones() > 1 {
                heading = named;
            }
            let current = self.coverage(sentence) & topics;
            // Keep a single explicit coreference, e.g. "of these" or
            // "de ellas", without merging arbitrary adjacent sentences.
            let lower = fold(sentence);
            let refers = [
                "of these",
                "of those",
                "of which",
                "among them",
                "these ",
                "this ",
                "de ellos",
                "de ellas",
                "de estos",
                "de estas",
                "entre ellos",
                "entre ellas",
                "de los cuales",
                "de las cuales",
            ]
            .iter()
            .any(|lead| lower.trim_start().starts_with(lead));
            let evidence = if refers { previous | current } else { current };
            // Multi-word employer names often introduce the next line
            // ("Blue River is hiring. Salary ..."). Never carry them
            // past a competing title or a partial name match.
            let continuation = previous_subject == wanted && !switched && (refers || current != 0);
            if (wanted == 0 || named || heading || continuation)
                && (evidence.count_ones() >= matched.count_ones().min(2)
                    || !metric
                        && self.facts.constrained()
                        && (heading || continuation || named && self.facts.has_unit()))
                && self.facts.supports(sentence)
                && self.identifies_person(sentence)
            {
                return true;
            }
            previous = current;
            previous_subject = subject;
        }
        false
    }

    // A named contact is different from the name of the company asking
    // for a reference. Ignore names already supplied in the question.
    pub(super) fn identifies_person(&self, passage: &str) -> bool {
        let Some(query) = self.intent.person.as_deref() else {
            return true;
        };
        let lower = fold(passage);
        if any(
            &lower,
            &[
                "pendiente",
                "pending",
                "unknown",
                "tbd",
                "unnamed",
                "desconocid",
            ],
        ) || [
            "not assigned",
            "no consta",
            "not disclosed",
            "sin asignar",
            "no se indica",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            return true;
        }
        let mut start = true;
        for chunk in passage.split_whitespace() {
            let word = chunk.trim_matches(|c: char| !c.is_alphabetic());
            let normalized = fold(word);
            if !start
                && word.starts_with(char::is_uppercase)
                && word.len() > 2
                && word.chars().any(char::is_lowercase)
                && !query
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|q| q == normalized)
                && !broad(&normalized)
                && !matches!(
                    normalized.as_str(),
                    "monday"
                        | "tuesday"
                        | "wednesday"
                        | "thursday"
                        | "friday"
                        | "saturday"
                        | "sunday"
                        | "january"
                        | "february"
                        | "march"
                        | "april"
                        | "may"
                        | "june"
                        | "july"
                        | "august"
                        | "september"
                        | "october"
                        | "november"
                        | "december"
                )
            {
                return true;
            }
            start = chunk.ends_with(['.', '?', '!']);
        }
        false
    }

    pub(super) fn matches_statement(&self, passage: &str, names: u32) -> bool {
        if !self.same_language(passage) {
            return true;
        }
        let topics = self.coverage(&self.intent.topic) & !names;
        let wanted = topics.count_ones();
        if wanted == 0 {
            return true;
        }
        let minimum = wanted.div_ceil(2).min(3);
        let supported_topics = (self.coverage(passage) & topics).count_ones();
        // A named project or a concrete quantity may be introduced
        // by a short heading before its supporting sentence.
        let mut previous = 0u32;
        passage.split(". ").flat_map(|s| s.split(".\n")).any(|s| {
            let hits = self.coverage(s) & topics;
            let evidence = previous | hits;
            previous =
                if is_title(s) || s.split_whitespace().count() <= 6 && !self.facts.supports(s) {
                    hits
                } else {
                    0
                };
            // The sentence may use fewer words than the question. A
            // verified field with its value, or the actual head noun,
            // carries more information than incidental modifiers.
            let core = self.intent.head.is_some() && self.supports_focus(s)
                || self.facts.has_unit()
                || self.facts.needs_value() && !self.facts.unbound_value();
            let verified = self.facts.supports(s);
            // A measured action can be introduced with a short
            // description, followed by its numeric result.
            if verified
                && self.facts.has_unit()
                && !self.facts.metric()
                && self.intent.action
                && !self.intent.literal
                && supported_topics >= minimum
                && evidence != 0
            {
                return true;
            }
            verified
                && hits != 0
                && (evidence.count_ones() >= minimum
                    || core
                        && (!self.facts.metric() || !self.intent.subjects.is_empty())
                        && (supported_topics >= minimum
                            || self.facts.has_unit() && !self.facts.metric())
                        && self.intent.action
                        && !self.intent.literal)
        })
    }

    // A reference to a project, organization or event can occur on
    // many pages that never state the requested property. Check the
    // informative part of a direct question independently of its scope.
    pub(super) fn explicit_subject(&self, passage: &str, names: u32, preferred: bool) -> bool {
        if self.multi || !self.strict {
            return true;
        }
        if self.facts.requires_field() && !self.facts.mentions_field(passage) {
            return false;
        }
        let intent = &self.intent;
        let topics = self.coverage(&intent.topic) & !names;
        let matches = self.coverage(passage) & topics;
        let same = self.same_language(passage);
        // An explicitly requested source can describe a tool or
        // method by its name. Preserve an answer about an action with
        // independent lexical support. Never infer a specific value.
        if preferred
            && intent.action
            && !intent.literal
            && !self.facts.constrained()
            && matches != 0
            && (self.coverage(passage) & !names).count_ones() >= 2
        {
            return true;
        }
        if let Some(head) = intent.head.as_deref() {
            let category = any(
                head,
                &[
                    "date",
                    "fecha",
                    "year",
                    "ano",
                    "day",
                    "dia",
                    "hora",
                    "time",
                    "porcentaje",
                    "percentage",
                    "cantidad",
                    "amount",
                    "tool",
                    "herramient",
                    "metodo",
                    "method",
                    "forma",
                    "manner",
                    "manera",
                    "way",
                    "use",
                    "uso",
                    "responsable",
                    "persona",
                    "person",
                ],
            );
            let key = self.coverage(head) & !names;
            if !category
                && key != 0
                && key & matches == 0
                && (same || intent.literal || !intent.action)
                && !self.facts.has_unit()
                && (!self.facts.constrained() || self.facts.unbound_value() || intent.literal)
            {
                return false;
            }
        }
        if !self.facts.constrained()
            && intent.attribute.is_none()
            && topics.count_ones() >= 2
            && matches.count_ones() < 2
            && (same || intent.literal)
            && intent.subjects.is_empty()
        {
            return false;
        }
        true
    }

    // A project and an action can occur in many passages. Compare the
    // requested object's words against the text of the authorized
    // documents, not just against the best-scoring page. This separates
    // a topic found elsewhere from a property that has no textual support.
    pub(super) fn supported_object(
        &self,
        passage: &str,
        names: u32,
        indexed: u32,
        preferred: bool,
        translated: bool,
    ) -> bool {
        if (self.multi && !self.lookup) || !self.strict || self.intent.person.is_some() {
            return true;
        }
        let nouns = self.coverage(&self.intent.nouns) & !names;
        if nouns == 0 {
            return true;
        }
        let present = self.coverage(passage) & !names;
        let matched = present & nouns;
        let missing = nouns & !indexed;
        let named = entity_mask(passage, &self.intent.subjects) != 0;
        // When an explicit object is absent everywhere, matching the
        // project and a verb is insufficient evidence of this fact.
        if self.intent.head.is_some()
            && self.intent.attribute.is_some()
            && !self.facts.constrained()
            && !self.supports_focus(passage)
            && !translated
            && missing != 0
            && self.same_language(passage)
            && (!self.intent.action || self.intent.literal || matched.count_ones() < 2)
        {
            return false;
        }
        if named && self.intent.action && !self.intent.literal && matched != 0 {
            return true;
        }
        let predicate = present & self.coverage(&self.intent.predicates);
        // Keep units and typed attributes tied to their statement.
        // A missing incidental modifier need not invalidate these.
        if self.facts.has_unit() || self.facts.constrained() && !self.facts.unbound_value() {
            return true;
        }
        if self.intent.head.is_some() && self.supports_focus(passage) && matched != 0 {
            return true;
        }
        if translated && (preferred || matched != 0) {
            return true;
        }
        if self.intent.literal && missing != 0 {
            return false;
        }
        if missing != 0
            && matched.count_ones() < 2
            && !preferred
            && (predicate == 0 || !self.intent.action)
        {
            return false;
        }
        matched != 0 || preferred && predicate != 0
    }

    // A concrete action and its object in the same statement can
    // support a paraphrase even when the instrument is named directly.
    // The pair is never evidence for a number, identity or exact field.
    pub(super) fn action_statement(&self, passage: &str, names: u32) -> bool {
        if !self.strict
            || self.multi
            || self.intent.literal
            || self.facts.constrained()
            || self.intent.person.is_some()
            || !self.intent.action
        {
            return false;
        }
        let verbs = self.coverage(&self.intent.predicates) & !names;
        let nouns = self.coverage(&self.intent.nouns) & !(verbs | names);
        if verbs == 0 || nouns == 0 {
            return false;
        }
        passage.split(['.', '!', '?', ';', '\n']).any(|s| {
            let hits = self.coverage(s);
            hits & verbs != 0
                && hits & nouns != 0
                && (self.supports_focus(s)
                    || self.intent.attribute.is_none()
                    || (hits & nouns).count_ones() >= 2)
        })
    }

    pub(super) fn opposite_language(&self, text: &str) -> bool {
        self.intent.language != 0 && language(text) == -self.intent.language
    }

    pub(super) fn same_language(&self, text: &str) -> bool {
        self.intent.language != 0 && language(text) == self.intent.language
    }

    pub(super) fn supports_focus(&self, passage: &str) -> bool {
        let Some(focus) = &self.intent.attribute else {
            return true;
        };
        // A modifier alone ("annual" in "annual allowance") must
        // not validate the requested noun. English heads tend to be
        // final, Spanish heads initial. Preserve translated families.
        let wanted = self.coverage(focus);
        let covered = self.coverage(passage);
        let mut words = focus.split_whitespace();
        let lower = fold(passage);
        let supported = |key: &str| {
            covered & self.coverage(key) != 0
                || lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| term_matches(w, key))
        };
        if let Some(key) = self.intent.head.as_deref() {
            return supported(key);
        }
        wanted & covered != 0 || words.any(supported)
    }
}

fn is_title(sentence: &str) -> bool {
    sentence.starts_with(char::is_uppercase)
        && sentence.split_whitespace().count() <= 6
        && sentence.split_whitespace().all(|word| {
            word.starts_with(char::is_uppercase)
                || matches!(word, "de" | "del" | "of" | "the" | "la")
        })
}

fn starts_with_name(sentence: &str, question: &Question) -> bool {
    let mut tokens = sentence.split_whitespace();
    let first = tokens.next().unwrap_or_default();
    let second = tokens.next().unwrap_or_default();
    first.starts_with(char::is_uppercase)
        && second.starts_with(char::is_uppercase)
        && !matches!(first, "The" | "La" | "El" | "At" | "En" | "In")
        // "Annual Salary" can introduce the figure for the same company.
        && question.coverage(first) == 0
        && question.coverage(second) == 0
}

// Keep organization phrases and individual labels in the same form.
pub(super) fn subject_token(token: &str) -> &str {
    let w = token.trim_matches(|c: char| !c.is_alphanumeric());
    w.strip_suffix("'s")
        .or_else(|| w.strip_suffix("’s"))
        .unwrap_or(w)
}

// A place, product or project can distinguish two offers from the same
// employer. Only impose co-occurrence for entities seen in the allowed set.
pub(super) fn entities(raw: &str) -> Vec<String> {
    let mut labels = Vec::new();
    for token in raw.split_whitespace().skip(1) {
        let w = subject_token(token);
        if w.len() < 3 || !w.starts_with(char::is_uppercase) || w == "PDF" {
            continue;
        }
        let key = fold(w);
        if !broad(&key) && !labels.contains(&key) {
            labels.push(key);
        }
        if labels.len() == 32 {
            break;
        }
    }
    labels
}
pub(super) fn entity_mask(text: &str, labels: &[String]) -> u32 {
    if labels.is_empty() {
        return 0;
    }
    let mut mask = 0;
    for w in fold(text).split(|c: char| !c.is_alphanumeric()) {
        if let Some(i) = labels.iter().position(|k| k == w) {
            mask |= 1 << i;
        }
    }
    mask
}

// Restrict links to plausible internal proper nouns. Do not treat
// sentence starts, all-capital page headings or common roles as links.
pub(super) fn cross_reference(a: &str, b: &str) -> bool {
    fn names(s: &str) -> Vec<&str> {
        let mut start = true;
        let mut keys = Vec::new();
        for token in s.split_whitespace() {
            let w = token.trim_matches(|c: char| !c.is_alphanumeric());
            if !start
                && w.len() >= 4
                && w.starts_with(char::is_uppercase)
                && w.chars().any(char::is_lowercase)
                && !broad(&fold(w))
            {
                keys.push(w);
            }
            start = token.ends_with(['.', '!', '?', ':']);
        }
        keys
    }
    let left = names(a);
    !left.is_empty() && names(b).iter().any(|w| left.contains(w))
}

#[cfg(test)]
mod tests {
    use super::Question;

    #[test]
    fn interview_employer_headings_cannot_lend_pay_to_the_next_employer() {
        let q = Question::new("What is the salary at Cedar Vale?");
        let names = q.coverage("Cedar Vale");
        assert!(q.grounded_value("Cedar Vale. Salario anual de 40000 euros.", names));
        assert!(q.grounded_value("Cedar Vale. Annual Salary 40000 euros.", names));
        assert!(!q.grounded_value(
            "Cedar Vale. Hiring paused. Willow Park offers a salary of 40000 euros.",
            names,
        ));
        assert!(!q.grounded_value(
            "Cedar Vale is hiring. Willow Vale offers a salary of 40000 euros.",
            names,
        ));
    }

    #[test]
    fn interview_a_name_in_another_sentence_does_not_identify_a_recruiter() {
        let q = Question::new("What is the name of the recruiter at Cedar Vale?");
        let names = q.coverage("Cedar Vale");
        assert!(q.grounded_value("Cedar Vale. La reclutadora es Eva Prado.", names));
        assert!(!q.grounded_value(
            "Cedar Vale. Our recruiter will be in touch. The web designer is Eva Prado.",
            names,
        ));
    }

    #[test]
    fn interview_retrieval_requires_both_languages_to_be_known() {
        let q = super::Question::new("What was the price of the new service?");
        assert!(q.opposite_language("El precio del servicio se aprobó ayer."));
        assert!(!q.opposite_language("EUR 52.00"));
        assert!(!q.opposite_language("The service was approved by the manager."));
        let short = super::Question::new("Costs?");
        assert!(!short.opposite_language("El precio del servicio se aprobó ayer."));
    }

    #[test]
    fn interview_short_interrogatives_do_not_relax_ambiguous_evidence() {
        let q = super::Question::new("¿Cuánto duró?");
        assert!(q.opposite_language("The visit lasted for two hours."));
        assert!(!q.opposite_language("2 h"));
        assert!(!super::Question::new("QA?").opposite_language("The visit lasted for two hours."));
    }
}
