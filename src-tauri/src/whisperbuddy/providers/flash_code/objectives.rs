//! Identify the deliverables of a written request independently. Asking for an
//! explanation first doesn't cancel a later request to change, measure or test.
use super::{design_clause, estimate_request, has, words};

#[derive(Default)]
pub(super) struct Objectives {
    pub change: bool,
    pub measure: bool,
    pub verify: bool,
    pub compare: bool,
}

impl Objectives {
    pub fn parse(question: &str) -> Self {
        let mut goals = Self::default();
        // A prediction qualifier belongs to its own clause. Keep an initial
        // "what would you see today" from masking a subsequent design request.
        let folded = question.to_lowercase();
        let clauses = folded
            .split(['.', '?', '!', ';', ':', ',', '\n', '¿', '¡'])
            .flat_map(|clause| clause.split(" and "))
            .flat_map(|clause| clause.split(" y "))
            .flat_map(|clause| clause.split(" but "))
            .flat_map(|clause| clause.split(" pero "));
        for clause in clauses {
            let q = format!(" {} ", words(clause));
            let tokens: Vec<_> = q.split_whitespace().collect();
            if tokens.is_empty() {
                continue;
            }
            goals.compare |= has(
                &q,
                &[
                    " compar",
                    " contrast",
                    " contract",
                    " agreement",
                    " approved ",
                    " policy ",
                    " acuerdo",
                    " contrat",
                    " aprobad",
                    " politica",
                    " segun ",
                    " according to ",
                ],
            );

            // A modal can ask for today's output, even in the second person.
            let predict = has(
                &q,
                &[
                    " today ",
                    " now ",
                    " current",
                    " existing ",
                    " unchanged ",
                    " hoy ",
                    " actual",
                ],
            ) && has(
                &q,
                &[
                    " would you log ",
                    " would you return ",
                    " would you print ",
                    " would you see ",
                    " would you get ",
                    " devolverias ",
                    " registrarias ",
                ],
            );
            let method = has(
                &q,
                &[
                    " medirias ",
                    " mediriamos ",
                    " registrarias ",
                    " instrumentarias ",
                    " cuantificarias ",
                    " estimarias ",
                    " should we track ",
                    " should we log ",
                    " would you measure ",
                    " would you track ",
                    " would you instrument ",
                ],
            );
            let design = design_clause(clause) && !predict;
            let measure = !predict && (method || (design && estimate_request(clause)));
            goals.measure |= measure;
            let mut action = Self::default();
            for (i, &token) in tokens.iter().enumerate() {
                // A short syntactic window covers adjectives between a noun and
                // its modal, without pairing unrelated words across the turn.
                let tail = &tokens[i + 1..tokens.len().min(i + 10)];
                if matches!(
                    &tokens[..i],
                    [] | [
                        ..,
                        "then" | "luego" | "please" | "favor" | "tambien" | "ahora"
                    ] | [.., "can" | "could" | "would", "you"]
                ) {
                    action.command(token, tail);
                }
                if matches!(token, "which" | "what" | "how" | "que" | "cual" | "como") {
                    action.interrogative(token, tail);
                }
            }
            goals.verify |= action.verify;
            goals.change |= action.change || (design && !measure && !action.verify);
        }
        goals
    }

    fn command(&mut self, verb: &str, tail: &[&str]) {
        self.change |= matches!(
            verb,
            "fix"
                | "patch"
                | "implement"
                | "correct"
                | "refactor"
                | "corrige"
                | "corrigelo"
                | "corrigela"
                | "arregla"
                | "arreglalo"
                | "arreglala"
                | "modifica"
                | "implementa"
        );
        if matches!(
            verb,
            "give"
                | "provide"
                | "write"
                | "put"
                | "add"
                | "include"
                | "dame"
                | "da"
                | "escribe"
                | "incluye"
                | "anade"
                | "plantea"
        ) {
            self.change |= tail.iter().any(|w| design_noun(w));
            self.verify |= tail.iter().any(|w| test_noun(w));
        }
    }

    fn interrogative(&mut self, question: &str, tail: &[&str]) {
        if matches!(question, "que" | "cual") && tail.iter().any(|w| design_noun(w)) {
            self.change |= tail.iter().any(|w| {
                w.ends_with("arias")
                    || w.ends_with("irias")
                    || matches!(*w, "cumpliria" | "permitiria" | "garantizaria" | "haria")
            });
        }
        let Some(idx) = tail.iter().position(|w| {
            matches!(
                *w,
                "would" | "could" | "should" | "must" | "can" | "podria" | "deberia" | "debe"
            )
        }) else {
            return;
        };
        let subject = &tail[..idx];
        let predicate = &tail[idx + 1..];
        if !subject
            .iter()
            .any(|w| matches!(*w, "current" | "existing" | "actual" | "approved"))
            && !matches!(
                predicate,
                [] | [
                    "return" | "output" | "print" | "show" | "devolver" | "mostrar",
                    ..
                ]
            )
        {
            self.change |= subject.iter().any(|w| design_noun(w));
            self.verify |= subject.iter().any(|w| test_noun(w));
        }
        if subject.is_empty() {
            self.change |= matches!(predicate, ["change" | "cambiar", ..])
                || (matches!(question, "how" | "como") && predicate.contains(&"change"))
                || (predicate.iter().any(|w| design_noun(w)) && predicate.contains(&"do"));
        }
        self.verify |= predicate.iter().any(|w| test_noun(w))
            && predicate.iter().any(|w| {
                matches!(
                    *w,
                    "verify" | "assert" | "cover" | "verificar" | "comprobar" | "cubrir"
                )
            });
    }

    pub fn needs_proposal(&self) -> bool {
        self.change || self.measure || self.verify
    }
}

fn design_noun(word: &str) -> bool {
    matches!(
        word,
        "implementation"
            | "algorithm"
            | "design"
            | "solution"
            | "patch"
            | "fix"
            | "change"
            | "approach"
            | "condition"
            | "guard"
            | "check"
            | "predicate"
            | "implementacion"
            | "algoritmo"
            | "diseno"
            | "solucion"
            | "parche"
            | "correccion"
            | "cambio"
            | "ajuste"
            | "condicion"
            | "validacion"
            | "estrategia"
    )
}

fn test_noun(word: &str) -> bool {
    matches!(
        word,
        "test" | "tests" | "assertion" | "prueba" | "pruebas" | "asercion"
    )
}
