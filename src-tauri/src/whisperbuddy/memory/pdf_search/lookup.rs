//! Locate the object of a direct question separately from the employer,
//! the document and the rest of the narrative. Only gate a short, concrete
//! noun phrase. Advice, comparisons and requests to explain stay open.
use super::{any, fold, term_matches, Question, CV, GENERIC, JOB, PREP};

const FUNCTION: &str = "actual an completa complete completo concreta concreto de del el exact exacta exacto full her his its la las literal los mi mis my named our particular precisa preciso siguiente specific su sus the their un una your";
const BOUNDARY: &str = "about according al and aparece appears applies are as at available by can como con consta could cuando da de debo del describe did do does during en era eran es especifica establece exige figura for from fue given ha habia had han has have hay he i in included indica indicated is it listed menciona mentioned mi might must necesita o of offered ofrece on or para per pide piden por provided puedo que recoge recomienda requiere required se segun she should shown solicita son specified stated sugiere tengo tenia that they tiene tienen to trabajo tuve under usa usaba use used utilice utilizaba utilizo was we were will with would y you";
const OPEN: &str = "acciones action actions advice approach cambio cambios changes clase dato datos deberia debo decir destacar detail details detalle detalles diferencia difference differences diria ejemplo ejemplos evidence evidencia example examples experience experiences experiencia fit forma hacer historia how ideas informacion information kind manera mejor motivo options part parte partes parts paso pasos peor podria point points preguntas profile proof propongo puedo punto puntos question questions razon relacion relation requirement requirements requisito requisitos result resultado resultados results seria skill skills sort story strengths tengo tipo type types valor valores value values way ways weaknesses why";
fn has(list: &str, w: &str) -> bool {
    list.split_ascii_whitespace().any(|t| t == w)
}

pub(super) fn focus(text: &str) -> Option<String> {
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let at = words
        .iter()
        .position(|w| matches!(*w, "what" | "which" | "que" | "cual" | "cuales"))?;
    let mut rest = &words[at + 1..];
    if matches!(
        rest.first(),
        Some(&("is" | "was" | "are" | "were" | "es" | "era" | "fue" | "son" | "eran"))
    ) {
        rest = &rest[1..];
    }
    while rest.first().is_some_and(|t| has(FUNCTION, t)) {
        rest = &rest[1..];
    }
    let head = *rest.first()?;
    if head.len() < 3
        || has(BOUNDARY, head)
        || has(OPEN, head)
        || any(
            head,
            &[
                "experien",
                "accion",
                "pregunt",
                "histor",
                "logro",
                "ejempl",
                "reto",
                "consej",
                "solucion",
                "sugges",
                "fortal",
                "problem",
                "summar",
                "princip",
                "major",
                "main",
                "primer",
                "best",
                "highlight",
                "resume",
                "cambio",
                "aspect",
                "segund",
                "reason",
                "why",
                "learn",
                "aprend",
                "feedback",
            ],
        )
        || [CV, JOB, PREP, GENERIC].iter().any(|g| any(head, g))
    {
        return None;
    }
    let n = rest
        .iter()
        .position(|t| has(BOUNDARY, t))
        .unwrap_or(rest.len());
    if n == 0 || n > 4 {
        return None;
    }
    Some(rest[..n].join(" "))
}

impl Question {
    pub(super) fn supports_focus(&self, passage: &str) -> bool {
        let Some(focus) = &self.focus else {
            return true;
        };
        let wanted = self.matches(focus).iter().fold(0, |m, (_, v)| m | v);
        let text = fold(passage);
        // Keep the bilingual vocabulary shared with FTS. An acronym or
        // a proper noun may have been stripped as a stop word.
        self.matches(&text).iter().any(|(_, v)| v & wanted != 0)
            || focus.split_whitespace().any(|key| {
                text.split(|c: char| !c.is_alphanumeric())
                    .any(|w| term_matches(w, key))
            })
    }
}
