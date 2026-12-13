//! Separate the requested attribute from the entity and narrative.
//! POS tags are hints, not answer data. Missing tags leave lexical search intact.
use super::{any, fold, term_matches, Question, CV, GENERIC, JOB, PREP};
use crate::whisperbuddy::integrations::word_classes;

pub(super) struct Intent {
    pub topic: String,
    pub literal: bool,
    pub attribute: Option<String>,
    pub person: Option<String>,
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
    let useful = |w: &str| {
        w.len() >= 3
            && !broad(w)
            && !label(w)
            && !names.iter().any(|n| n.split_whitespace().any(|t| t == w))
    };
    let topic = words
        .iter()
        .filter(|(_, tag)| matches!(tag.as_str(), "Noun" | "Adjective"))
        .map(|(w, _)| fold(w))
        .filter(|w| useful(w))
        .take(12)
        .collect::<Vec<_>>()
        .join(" ");
    let mut keys = Vec::new();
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
                keys.push(w);
            }
        }
    }
    let q = fold(&bounded);
    let person = any(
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
    ) && !any(&q, &["phone", "correo", "email", "telefono", "extension"]);
    Intent {
        topic,
        person: person.then_some(q),
        literal: words.iter().any(|(w, _)| label(&fold(w))),
        attribute: (!keys.is_empty()).then(|| keys.join(" ")),
    }
}

impl Question {
    pub(super) fn coverage(&self, text: &str) -> u32 {
        self.matches(text).iter().fold(0, |mask, (_, m)| mask | m)
    }

    // Test the qualifier against the sentence that provides the value,
    // not every unrelated detail in a 100-word neighbourhood. Ignore
    // names and generic units when identifying the subject of the value.
    pub(super) fn grounded_value(&self, passage: &str, names: u32) -> bool {
        if !self.facts.supports(passage) {
            return false;
        }
        if !self.strict || !self.facts.metric() {
            return true;
        }
        let units=self.coverage("total time duration date fecha month mes year ano hour hora minute minuto day dia week semana exact percent porcentaje amount number euro euros dollar precio how many cuantos cantidad");
        let topics = self.coverage(&self.intent.topic) & !(units | names);
        if topics == 0 {
            return true;
        }
        let matched = self.coverage(passage) & topics;
        let mut previous = 0;
        for sentence in passage.split(". ").flat_map(|s| s.split(".\n")) {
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
            if evidence != 0
                && evidence.count_ones() >= matched.count_ones().min(2)
                && self.facts.supports(sentence)
            {
                return true;
            }
            previous = current;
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

    pub(super) fn supports_focus(&self, passage: &str) -> bool {
        let Some(focus) = &self.intent.attribute else {
            return true;
        };
        let wanted = self.matches(focus).iter().fold(0, |m, (_, v)| m | v);
        self.matches(passage).iter().any(|(_, v)| v & wanted != 0)
            || focus.split_whitespace().any(|key| {
                fold(passage)
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| term_matches(w, key))
            })
    }
}

// A place, product or project can distinguish two offers from the same
// employer. Only impose co-occurrence for entities seen in the allowed set.
pub(super) fn entities(raw: &str) -> Vec<String> {
    let mut labels = Vec::new();
    for token in raw.split_whitespace().skip(1) {
        let w = token.trim_matches(|c: char| !c.is_alphanumeric());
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
