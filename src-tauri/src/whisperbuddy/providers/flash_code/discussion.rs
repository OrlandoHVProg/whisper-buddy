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
    code_requested: bool,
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
        let implementation = asks(&[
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
        } else if prose {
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
        if explicit_edit && !mixed && !prose {
            return None;
        }
        let suggestion = asks(&[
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
            (_, false) => "Explain the requested facts or concepts. Separate documented decisions from open questions and avoid unsolicited changes. ",
        }
    }

    pub(in crate::whisperbuddy::providers) fn instruct(self, output: &mut String) {
        output.push_str(self.guidance());
        output.push_str(if self.code_requested {
            "Also include the explicitly requested implementation, clearly separated from the rationale. "
        } else {
            "Answer in prose. No code, patches or forced test template. "
        });
    }
}
