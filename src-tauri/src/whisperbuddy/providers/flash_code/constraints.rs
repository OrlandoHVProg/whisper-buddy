//! Parse resource requirements once for routing, instructions and local checks.
use super::{has, words};

#[derive(Default, Debug, Clone, Copy)]
pub(in crate::whisperbuddy::providers) struct Constraints {
    pub single_pass: bool,
    pub linear: bool,
    pub immutable: bool,
    pub stable: bool,
}

impl Constraints {
    pub fn parse(question: &str) -> Self {
        let q = format!(" {} ", words(question));
        let single_pass = has(
            &q,
            &[
                " one pass ",
                " single pass ",
                " one traversal ",
                " single traversal ",
                " one scan ",
                " single scan ",
                " scan once ",
                " una pasada ",
                " una sola pasada ",
                " una unica pasada ",
                " un recorrido ",
                " un solo recorrido ",
                " un unico recorrido ",
                " un solo barrido ",
                " una sola vuelta ",
            ],
        );
        let linear = has(&q, &[" linear ", " lineal ", " o n "])
            && !has(
                &q,
                &[
                    " linear search ",
                    " busqueda lineal ",
                    " linear regression ",
                    " regresion lineal ",
                ],
            );
        let immutable = has(
            &q,
            &[
                " without mutating ",
                " without mutation ",
                " without mutations ",
                " avoid mutation ",
                " do not mutate ",
                " unchanged input ",
                " non mutating ",
                " without changing the input ",
                " preserve the input ",
                " leave the input unchanged ",
                " without modifying the input ",
                " sin mutar ",
                " sin mutaciones ",
                " sin mutacion ",
                " no mutar ",
                " sin modificar la entrada ",
                " sin alterar la entrada ",
                " sin cambiar la entrada ",
                " entrada intacta ",
                " sin modificar el original ",
                " sin alterar el original ",
            ],
        );
        let stable = has(
            &q,
            &[
                " stable order ",
                " preserve order ",
                " preserve the order ",
                " preserve input order ",
                " keep the order ",
                " keep input order ",
                " same order ",
                " orden estable ",
                " mismo orden ",
                " conserva el orden ",
                " mantener el orden ",
                " sin reordenar ",
            ],
        );
        Self {
            single_pass,
            linear,
            immutable,
            stable,
        }
    }

    pub fn constrained(self) -> bool {
        self.linear || self.single_pass || self.immutable || self.stable
    }

    pub fn instruct(self, output: &mut String) {
        if self.linear || self.single_pass {
            output
                .push_str("Justify the requested time bound including setup and data structures. Avoid nested scans. ");
        }
        if self.single_pass {
            output.push_str("Count traversals. Fuse filtering and updates in one loop. ");
        }
        if self.immutable {
            output.push_str("Do not mutate the input. Check it after the call. ");
        }
        if self.stable {
            output.push_str("Preserve relative order and verify it on the example. ");
        }
    }
}

// A rule applied to sample data alone need not imply a change in the implementation.
pub(super) fn implement_rule(tokens: &[&str], question: &str) -> bool {
    let mut clause = tokens;
    while let ["please" | "then" | "ahora" | "luego", rest @ ..] = clause {
        clause = rest;
    }
    let ["apply" | "aplica" | "cumple" | "follow" | "respeta" | "enforce" | "honor", tail @ ..] =
        clause
    else {
        return false;
    };
    // A documented behavior can name the contract without using the
    // word "policy". Do not promote requests about current behavior.
    let subject = &tail[..tail.len().min(6)];
    let specified_behavior = subject
        .iter()
        .any(|w| matches!(*w, "behavior" | "behaviour" | "comportamiento" | "conducta"))
        && subject.iter().any(|w| {
            matches!(
                *w,
                "approved"
                    | "documented"
                    | "specified"
                    | "required"
                    | "aprobado"
                    | "aprobada"
                    | "documentado"
                    | "documentada"
                    | "especificado"
                    | "especificada"
            )
        });
    if !specified_behavior
        && !tail.iter().take(5).any(|w| {
            matches!(
                *w,
                "policy"
                    | "rule"
                    | "rules"
                    | "agreement"
                    | "contract"
                    | "spec"
                    | "specification"
                    | "norma"
                    | "regla"
                    | "reglas"
                    | "acuerdo"
                    | "contrato"
                    | "politica"
                    | "especificacion"
            )
        })
    {
        return false;
    }
    Constraints::parse(&tail.join(" ")).constrained()
        || has(
            question,
            &[
                "without changing ",
                "without editing ",
                "sin modificar ",
                "sin tocar ",
            ],
        )
}

#[cfg(test)]
mod tests {
    use super::super::Objectives;
    use super::*;

    #[test]
    fn constrained_policy_and_check_are_independent() {
        for q in [
            "Aplica el contrato en un único recorrido y verifica la salida.",
            "Please follow the spec in one traversal and test both cases.",
            "Cumple la política en una sola pasada y comprueba el ejemplo.",
            "Apply the rule in a single scan and check the result.",
        ] {
            let goals = Objectives::parse(q);
            assert!(goals.change && !goals.tests_only(), "{q}");
            assert!(Constraints::parse(q).single_pass);
        }
        for q in [
            "Apply the agreement to these examples and verify the outputs.",
            "Aplica la regla a estas entradas y compara.",
            "Does the current code apply the policy in a single pass?",
            "Test the current one-pass solution.",
        ] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
        for q in [
            "Follow the documented behaviour without mutations.",
            "Respeta el comportamiento especificado sin mutación.",
            "Honor the approved behavior in one pass.",
            "Aplica la conducta aprobada sin modificar la entrada.",
        ] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        for q in [
            "Apply the current behavior to the sample without mutations.",
            "Aplica el comportamiento documentado a estos datos y compara.",
            "Does the function follow the approved behaviour without mutation?",
        ] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
        let c = Constraints::parse("Cumple el contrato en O(n) sin mutar la entrada");
        assert!(c.linear && c.immutable && !c.single_pass);
    }
}
