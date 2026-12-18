//! The requested deliverable decides the form of the answer. A retrieved
//! implementation is evidence, not an instruction to rewrite it.
use super::{has, words};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Topic {
    Architecture,
    Requirements,
    Ideas,
    Explanation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::whisperbuddy::providers) struct Discussion {
    topic: Topic,
    pub proposal: bool,
    pub(in crate::whisperbuddy::providers) code_requested: bool,
    concurrent: bool,
}

impl Discussion {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let q = format!(" {} ", words(text));
        let asks = |phrases: &[&str]| has(&q, phrases);
        let no_code = asks(&[
            " sin codigo ",
            " no incluyas codigo ",
            " evita el codigo ",
            " without any code ",
            " no snippets ",
            " sin escribir codigo ",
            " sin entrar en codigo ",
            " nada de codigo ",
            " no quiero codigo ",
            " sin implementar ",
            " sin programar ",
            " no hace falta codigo ",
            " sin ejemplos de codigo ",
            " no implementation ",
            " no implementes ",
            " do not implement ",
            " don t implement ",
            " no escribas codigo ",
            " without code ",
            " no code ",
            " without writing code ",
            " don t write code ",
            " do not write code ",
        ]);
        let prose = no_code
            || asks(&[
                " en palabras ",
                " a alto nivel ",
                " a nivel conceptual ",
                " conceptualmente ",
                " in plain english ",
                " in words ",
                " high level ",
                " conceptually ",
            ]);
        // Excluding an edit is not itself a request for a conceptual
        // explanation. Leave the comparison and test routes available.
        let no_patch = asks(&[" no patch ", " without a patch ", " sin parche "]);
        let implementation = !no_patch && asks(&[
            " implementa ",
            " implementalo ",
            " implement ",
            " codifica ",
            " patch ",
            " escribe el codigo ",
            " escribe una funcion ",
            " write code ",
            " write a function ",
            " show code ",
            " with code ",
            " con codigo ",
            " code sample ",
            " snippet ",
            " ejemplo de codigo ",
            " pseudocod",
            " diff ",
            " incluye codigo ",
            " include code ",
            " include a code ",
            " codigo de ejemplo ",
        ]);
        // An approved requirement can constrain a brainstorm without
        // being the requested deliverable. Prefer an explicit request for
        // options over incidental mentions of architecture or requirements.
        let first = text.split(['.', '?', '!', ';', '\n']).next().unwrap_or(text);
        let first = format!(" {} ", words(first));
        let options =
            has(&first, &[" ideas ", " alternativas ", " alternatives ", " options ", " opciones "])
                && has(
                    &first,
                    &[
                        " dame ",
                        " give me ",
                        " suggest ",
                        " propon ",
                        " proponga ",
                        " generate ",
                        " genera ",
                        " brainstorm",
                        " recommend",
                        " recomienda",
                    ],
                );
        // A race test is a schedule and an invariant, not a series of
        // independent calls. Concurrency alone does not imply a design task.
        let concurrent = asks(&[
            " concurr", " simultan", " a la vez ", " al mismo tiempo ", " at once ",
            " at the same time ", " in parallel ", " en paralelo ", " race condition",
            " race test", " data race", " de carrera ", " race between ",
            " competing writes ", " competing updates ", " competing clients ",
            " compete for ", " competing ", " compitiendo ", " compiten por ",
            " que carrera ", " riesgo de carrera ", " what race ",
        ]);
        // A request for a design can include a qualifier before the noun.
        // Keep the verb and its object together: "give a test for the
        // existing design" must not request a new design.
        let requested_design = text.split(['.', '?', '!', ';', ':', '\n']).any(|clause| {
            let normalized = words(clause);
            let parts: Vec<_> = normalized.split_whitespace().collect();
            (0..parts.len()).any(|i| {
                if i > 0 && matches!(parts[i-1], "not" | "no" | "never") { return false; }
                match &parts[i..] {
                    ["give" | "outline" | "provide" | "sketch", "a" | "an", tail @ ..] =>
                        matches!(tail, ["design" | "architecture", ..] | [_, "design" | "architecture", ..]),
                    ["dame" | "danos" | "plantea" | "esboza", "un" | "una", tail @ ..] =>
                        matches!(tail, ["diseno" | "arquitectura", ..] | [_, "diseno" | "arquitectura", ..]),
                    _ => false,
                }
            })
        });
        let proposes_design = requested_design || asks(&[
            " propon ", " proponga", " recomienda ", " recommend", " suggest ", " propose ",
            " plantea ", " disena ", " design a ", " design an ", " how would ", " como haria",
        ]);
        let design = requested_design || asks(&[
            " un diseno ", " el diseno ", " a design ", " the design ",
            " disena ", " design a ", " design an ",
        ]);
        let coordination = concurrent && (proposes_design || asks(&[
            " how to prevent ", " como evitar", " how to coordinate ", " como coordinar ",
        ]));
        let topic = if options {
            Topic::Ideas
        } else if asks(&[
            " arquitectura ",
            " architecture ",
            " architectural ",
            " system design ",
            " diseno del sistema ",
            " diseno de sistemas ",
            " topology ",
            " topologia ",
            " trade off",
            " tradeoff",
            " monolito ",
            " monolith ",
            " microservicios ",
            " microservices ",
            " limites de servicio",
            " service boundaries ",
            " separarias ",
            " como estructurarias ",
            " how would you structure ",
            " como escalarias ",
            " como organizarias ",
            " como disenarias ",
            " responsabilidades de ",
            " diseno de la arquitectura ",
            " arquitectura de software ",
            " how would you scale ",
            " que componentes ",
            " which components ",
        ]) {
            Topic::Architecture
        } else if asks(&[
            " criterios de aceptacion ",
            " criterio de aceptacion ",
            " acceptance criteria ",
            " acceptance criterion ",
            " functional requirement",
            " requisitos ",
            " requirements ",
            " user story ",
            " user stories ",
            " historias de usuario ",
            " historia de usuario ",
            " requisito falta ",
            " user requirement ",
            " que garantias exig",
            " que tendria que garantizar ",
            " what guarantees should ",
            " what invariant would ",
            " que garantia pedir",
        ]) {
            Topic::Requirements
        } else if asks(&[
            " ideas ",
            " brainstorm",
            " lluvia de ideas ",
            " alternativas ",
            " alternatives ",
            " que opciones ",
            " que alternativa ",
            " opciones de diseno ",
            " design options ",
            " que idea ",
            " any ideas ",
            " approaches to ",
            " what options ",
            " que enfoques ",
            " what approaches ",
            " ventajas y desventajas ",
            " pros and cons ",
            " pros y contras ",
            " que estrategia ",
            " what strategy ",
            " que enfoque ",
            " which approach ",
        ]) {
            Topic::Ideas
        } else if coordination || (design && proposes_design) {
            Topic::Architecture
        } else if prose {
            // Asking for tests without a patch still requires concrete cases.
            // Keep conceptual design, requirements and races on their own path.
            if !concurrent && super::Objectives::parse(text).tests_only() {
                return None;
            }
            Topic::Explanation
        } else {
            return None;
        };
        // Running an example against a specification is still a trace.
        if !prose
            && !implementation
            && asks(&[
                " que devuelve ",
                " que retorna ",
                " what does the code return ",
                " trace ",
                " evalua ",
                " calculate ",
                " what does the function return ",
            ])
            && !asks(&[" propone ", " propon ", " suggest ", " recommend ", " alternativas ", " ideas "])
        {
            return None;
        }
        // A target criterion alone does not turn a concrete patch into a discussion.
        let explicit_edit = implementation
            || asks(&[
                " corrige ",
                " adapta ",
                " adjust ",
                " adapt ",
                " fix ",
                " repair ",
                " modifica ",
                " change only ",
                " reemplaza ",
                " refactor ",
                " rewrite ",
                " sustituye ",
                " arregla ",
            ]);
        let mixed = asks(&[
            " y luego ",
            " y despues ",
            " y escribe ",
            " e implementa ",
            " y corrige ",
            " y muestra ",
            " e incluye ",
            " and include ",
            " then show ",
            " escribe una funcion ",
            " write a function ",
            " and then ",
            " and implement ",
            " then implement ",
            " and write ",
            " and show ",
            " and fix ",
            " con codigo ",
            " with code ",
            " pseudocod",
            " snippet ",
        ]);
        // Asking for a way to resolve a race need not mean editing
        // a particular function. Keep explicit implementations on that path.
        let conceptual_fix = coordination && !implementation && asks(&[
            " propose a fix ", " suggest a fix ", " recommend a fix ", " design a fix ",
            " propon una solucion ", " propone una solucion ", " disena una solucion ",
            " disena una correccion ",
        ]);
        if explicit_edit && !mixed && !prose && !conceptual_fix {
            return None;
        }
        let suggestion = ((coordination || requested_design) && topic == Topic::Architecture) || asks(&[
            " propose ",
            " propon ",
            " proponga",
            " proponme ",
            " proponemos ",
            " recomienda",
            " recommend",
            " suggest",
            " brainstorm",
            " disena ",
            " design a ",
            " design an ",
            " would you ",
            " should we ",
            " could we ",
            " would work ",
            " deberia",
            " podriamos ",
            " nos conviene ",
            " convendria ",
            " elegiri",
            " escoger",
            " plante",
            " define ",
            " escribe ",
            " desarrolla ",
            " refin",
            " draft a ",
            " draft the ",
            " draft acceptance ",
            " redacta ",
            " clarify ",
            " aclara ",
            " especifica ",
            " prioritize ",
            " prioriza ",
            " sugiere ",
            " genera ",
            " generate ",
            " necesitamos ",
            " se te ocurre",
            " falta",
            " missing ",
            " deberiamos ",
            " how to ",
            " opciones tenemos ",
            " como disenarias ",
            " como estructurarias ",
            " como organizarias ",
            " como escalarias ",
            " separarias ",
            " usarias ",
            " propondrias ",
            " sugeririas ",
            " recomendarias ",
            " definirias ",
            " pedirias ",
            " exigirias ",
            " tendria que garantizar ",
            " would you enforce ",
            " should the ",
            " faltan ",
            " brainstorm",
            " design the ",
        ]);
        let historical = asks(&[
            " ya se ",
            " acord",
            " aprob",
            " agreed ",
            " approved ",
            " current ",
            " actual ",
            " today ",
            " hoy ",
            " vigente",
            " existing ",
            " documented ",
            " documentad",
            " se propusieron ",
            " mentioned ",
            " discussed ",
            " decided ",
            " se discutieron ",
            " ya tenemos ",
        ]);
        let proposal = (explicit_edit && (mixed || prose))
            || suggestion
            || (options
                && !has(
                    &first,
                    &[
                        " documentad",
                        " aprob",
                        " approved ",
                        " mentioned ",
                        " discussed ",
                        " discut",
                        " acord",
                        " agreed ",
                    ],
                ))
            || (!historical
                && (asks(&[" dame ", " give me "]) || matches!(topic, Topic::Ideas))
                && !asks(&[" describe ", " explica ", " explain ", " enumera ", " list the "]));
        Some(Self {
            topic,
            proposal,
            code_requested: !no_code && (implementation || (explicit_edit && mixed)),
            concurrent,
        })
    }

    pub(in crate::whisperbuddy::providers) fn label(self) -> &'static str {
        match self.topic {
            Topic::Architecture => "architecture",
            Topic::Requirements => "requirements",
            Topic::Ideas => "ideas",
            Topic::Explanation => "explanation",
        }
    }

    pub(in crate::whisperbuddy::providers) fn guidance(self) -> &'static str {
        match (self.topic, self.proposal) {
            (Topic::Architecture, true) => "Recommend a design. Explain component responsibilities, data flow, the main trade-off and a way to validate the decision. ",
            (Topic::Requirements, true) => "Distinguish confirmed needs from proposed requirements. Give observable acceptance criteria and identify unresolved assumptions. ",
            (Topic::Ideas, true) => "Give distinct feasible options, explain their trade-offs and how to choose or test one. Respect the requested number of ideas. ",
            (Topic::Explanation, true) => "Describe the approach, why it works and its limits in plain language. ",
            (_, false) => "Explain the requested facts or concepts. Separate documented decisions from open questions. If asked for a correction, state the precise change in words. Otherwise avoid unsolicited changes. ",
        }
    }

    pub(in crate::whisperbuddy::providers) fn race_proposal(self) -> bool {
        self.concurrent && self.proposal && self.topic == Topic::Architecture
    }

    pub(in crate::whisperbuddy::providers) fn requests_race_test(self, q: &str) -> bool {
        let request = format!(" {} ", words(q));
        self.race_proposal()
            && has(&request, &[" test ", " tests ", " prueba ", " pruebas ", " verifica ", " verify "])
            && !has(&request, &[" no test", " without test", " sin prueba", " no incluyas prueba"])
    }

    // A proposed race test needs a falsifiable observation. Do not apply
    // this to explanations, protocol choices or an analysis of the old race.
    pub(in crate::whisperbuddy::providers) fn missing_race_outcome(self, q: &str, answer: &str) -> bool {
        if !self.requests_race_test(q) {
            return false;
        }
        let a = format!(" {} ", words(answer));
        let schedule = has(&a, &[" simultan", " concurr", " overlap", " compet", " race ", " paralel",
            " parallel", " compit", " a la vez ", " solap", " at once ", " same time ", " interleav"]);
        let outcome = has(&a, &[" success", " succeed", " fail", " reject", " denied ", " wins ", " loses ",
            " commits ", " assert", " final state ", " final shared state ", " exactly one ", " only one ",
            " true ", " false ", " exito", " triunf", " rechaz", " gana ", " pierde ", " se acepta ",
            " solo un", " exactamente un", " una sola ", " estado final ", " prevalec", " debe quedar ",
            " affected row", " filas afectadas ", " 409 ", " conflict "]);
        // An interleaving that ends with a broken invariant illustrates
        // the old bug. It does not verify the proposed coordination.
        let failure = [" violating the invariant ", " violates the invariant ",
            " violando el invariante ", " viola el invariante "].iter()
            .filter_map(|s| a.rfind(s)).max();
        let ends_in_failure = failure.is_some_and(|i| {
            !has(&a[i..], &[" only one ", " exactly one ", " one succeeds ", " one fails ",
                " solo un", " una sola ", " un exito ", " invariant holds ", " se cumple "])
        });
        // A table of isolated return values cannot exercise a race.
        // Leave conceptual prose without an example to the design path.
        let sequential = answer.matches('→').count() + answer.matches("->").count() >= 2
            || has(&a, &[" sequentially ", " one at a time ", " en secuencia ", " por separado "]);
        if !schedule {
            return sequential;
        }
        !outcome || ends_in_failure
    }

    // Compare an explicit postcondition with the invariant declared for
    // the same two variables. A trace of the original bug is not a claim
    // about the post-fix state, and a later successful control supersedes it.
    pub(in crate::whisperbuddy::providers) fn contradicts_invariant(self, answer: &str) -> bool {
        if !self.race_proposal() {
            return false;
        }
        // Keep operators intact. Ignore citations, formatting and any
        // earlier interleaving illustrating the unfixed implementation.
        let plain = answer.to_lowercase().replace(['`', '*'], "");
        let Some((_, rest)) = ["invariant:", "invariante:", "invariant is ", "invariante es "]
            .iter().filter_map(|s| plain.rsplit_once(s)).max_by_key(|(head, _)| head.len())
        else { return false; };
        let Some((before, after)) = ["final state:", "final shared state:", "estado final:", "estado compartido final:"]
            .iter().filter_map(|s| rest.rsplit_once(s)).max_by_key(|(head, _)| head.len())
        else { return false; };
        if has(before, &["without the fix", "before the fix", "before correction", "original code",
            "antes del cambio", "antes de corregir", "sin el cambio", "código original"]) {
            return false;
        }
        fn clause(text: &str) -> &str {
            text.split(['.', ';', ',', '\n', '[']).next().unwrap_or("").trim()
        }
        fn relation(s: &str) -> Option<(&str, &str, &str)> {
            for op in ["<=", ">=", "≤", "≥", "==", "<", ">", "=", " equals ", " igual a ",
                       " exceeds ", " supera ", " below ", " under ", " above ", " por debajo de "] {
                if let Some((lhs, rhs)) = s.split_once(op) {
                    let lhs = lhs.trim();
                    let rhs = rhs.trim();
                    let name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
                    if name(lhs) && name(rhs) && lhs != rhs {
                        return Some((lhs,op.trim(),rhs));
                    }
                }
            }
            None
        }
        let bound = clause(before);
        let state = clause(after);
        if let (Some((a,op,b)),Some((left,post,right))) = (relation(bound),relation(state)) {
            if a != left || b != right { return false; }
            let equal = matches!(post,"="|"=="|"equals"|"igual a");
            return match op {
                "<"|"below"|"under"|"por debajo de" => equal || matches!(post,">"|"above"|"exceeds"|"supera"),
                ">"|"above" => equal || matches!(post,"<"|"below"|"under"),
                "<="|"≤" => matches!(post,">"|"above"|"exceeds"|"supera"),
                ">="|"≥" => matches!(post,"<"|"below"|"under"),
                _ => false,
            };
        }
        // A strict verbal upper bound also excludes reaching that same
        // bound. Match the noun, not an unrelated success or a threshold.
        [" under ", " below ", " por debajo de "].iter().any(|op| {
            let Some((_,rhs)) = bound.split_once(op) else {return false;};
            let noun = rhs.trim_start_matches("the ").trim_start_matches("el ");
            if !matches!(noun,"limit"|"cap"|"maximum"|"límite"|"tope"|"máximo"){return false;}
            state == format!("{noun} reached") || state == format!("reached the {noun}")
                || state == format!("se alcanza el {noun}") || state == format!("{noun} alcanzado")
        })
    }

    pub(in crate::whisperbuddy::providers) fn instruct(self, question: &str, output: &mut String) {
        if self.race_proposal() {
            output.push_str(
                "Cite the current behavior and the documented invariant separately. State where the current state lives and whether the participants share it. \
                 If each participant keeps its own copy, the cause is that nobody sees what the others recorded, so it fails even when they act one after the other. Do not blame timing or the order of the checks. \
                 Only if they share the same state, show the overlap that breaks the invariant. \
                 In a separate uncited proposal, name the atomic operation, its scope (full key if relevant) and why it preserves the invariant. ",
            );
            if self.requests_race_test(question) {
                output.push_str(
                    "For the test, start from a concrete shared state and overlap competing operations on the proposed design. \
                     Respect each actor's role. For each possible winner, state what each actor observes and the final shared state. \
                     Check what must be blocked and what must still be allowed. Do not cite hypothetical outcomes. ",
                );
            }
        } else {
            output.push_str(self.guidance());
            if self.concurrent && self.proposal {
                output.push_str("Identify the atomic operation and the invariant it protects. ");
            }
        }
        output.push_str(if self.code_requested {
            "Also include the explicitly requested implementation, clearly separated from the rationale. "
        } else {
            "Answer in prose. No code, patches or forced test template. "
        });
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_design_request_is_distinct_from_a_test_of_an_existing_design() {
        for q in ["Outline a scalable design for simultaneous requests. Include a test.",
                  "Danos un diseño para dos procesos en paralelo y una prueba."] {
            assert!(Discussion::parse(q).unwrap().requests_race_test(q));
        }
        for q in ["Give a test for the existing design. No code.",
                  "Describe the approved architecture. Do not provide a new design."] {
            assert!(!Discussion::parse(q).is_some_and(|topic| topic.proposal), "{q}");
        }
    }

    #[test]
    fn race_test_describes_an_observation_but_design_alone_needs_no_test() {
        for (q, setup, assertion) in [
            ("Two tasks are competing for a slot. Recommend a design and race test.",
             "Simulate two concurrent writers.", " Only one succeeds."),
            ("Hay dos procesos compitiendo. Propón un diseño y una prueba.",
             "Simular dos operaciones en paralelo.", " Una gana y la otra se rechaza."),
        ] {
            let topic = Discussion::parse(q).unwrap();
            let mut instructions = String::new();
            topic.instruct(q, &mut instructions);
            assert!(instructions.contains("each possible winner"));
            assert!(instructions.contains("must still be allowed"));
            for design in ["Describe the design without tests.", "Solo el diseño, sin pruebas."] {
                let mut instructions = String::new();
                topic.instruct(design, &mut instructions);
                assert!(instructions.contains("atomic operation"));
                assert!(!instructions.contains("overlap competing"));
            }
            assert!(topic.missing_race_outcome(q, setup));
            assert!(!topic.missing_race_outcome(q, &format!("{setup}{assertion}")));
            assert!(!topic.missing_race_outcome("Discuss coordination only.", setup));
            let broken = "Two competing requests succeed, violating the invariant.";
            assert!(topic.missing_race_outcome(q, broken));
            assert!(!topic.missing_race_outcome(q, &format!("{broken} After the fix only one succeeds.")));
        }
    }

    // Two actors with private copies fail even one after the other. Asking for
    // an interleaving makes the answer describe a race the code cannot have.
    #[test]
    fn a_race_explanation_first_establishes_what_is_shared() {
        for q in ["Two tasks are competing for a slot. Recommend a design without code.",
                  "Hay dos procesos compitiendo. Propón un diseño sin código y una prueba."] {
            let mut instructions = String::new();
            Discussion::parse(q).unwrap().instruct(q, &mut instructions);
            assert!(instructions.contains("whether the participants share it"), "{instructions}");
            assert!(!instructions.contains("interleaving"), "{instructions}");
            assert!(instructions.contains("one after the other"), "{instructions}");
            assert!(instructions.contains("Only if they share the same state, show the overlap"), "{instructions}");
        }
    }

    #[test]
    fn compare_the_same_bound_before_and_after_a_race() {
        let topic = Discussion::parse("Design a shared counter and a race test.").unwrap();
        for contradiction in [
            "Invariant: count < quota [cite 1]. Final shared state: count equals quota.",
            "Invariant is total below the cap. Final state: cap reached.",
            "Invariante: usos < cupo. Estado final: usos igual a cupo.",
        ] {
            assert!(topic.contradicts_invariant(contradiction), "{contradiction}");
        }
        for ok in [
            "Invariant: count <= quota. Final state: count equals quota.",
            "Invariant: count < quota. Final state: other equals quota.",
            "Invariant: count < quota. Final state: count below quota.",
        ] {
            assert!(!topic.contradicts_invariant(ok), "{ok}");
        }
    }
}
