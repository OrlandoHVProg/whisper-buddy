//! Query analysis only. Document contents, ranking and access
//! decisions live in the parent module.
use super::{
    any, context_query, fold, lookup, named_subjects, term_matches, Facts, Question, ARCHIVE,
    CONCEPTS, CV, GENERIC, JOB, PREP, TOPIC_WEIGHT,
};

impl Question {
    pub(super) fn new(raw: &str) -> Self {
        let q = fold(raw);
        let mut roles = Vec::new();
        for kind in [CV, PREP, JOB] {
            if any(&q, kind) {
                roles.push(kind);
            }
        }
        let historical = any(&q, ARCHIVE);
        if any(
            &q,
            &[
                "notes",
                "nota",
                "apuntes",
                "borrador",
                "draft",
                "ensayar",
                "rehearsal",
                "script",
                "guion",
                "cuaderno",
                "practicar",
            ],
        ) && !roles.contains(&PREP)
        {
            roles.push(PREP);
        }
        let each_job = [
            "each employer",
            "each job",
            "both roles",
            "both companies",
            "both offers",
            "cada empresa",
            "cada oferta",
            "ambas ofertas",
            "cada puesto",
        ]
        .iter()
        .any(|t| q.contains(t));
        let multiple = each_job
            || ["the other ", "la otra ", "el otro "]
                .iter()
                .any(|phrase| q.contains(phrase));
        if !roles.contains(&JOB)
            && (each_job
                || any(
                    &q,
                    &[
                        "requisit",
                        "requir",
                        "obligatori",
                        "exige",
                        "exigen",
                        "employer",
                    ],
                )
                || (any(&q, &["minim"])
                    && any(&q, &["our", "nuestro", "cumpl", "meet", "alcanz", "supero"])))
        {
            roles.push(JOB);
        }
        // A comparison can ask about "my work" versus a requirement
        // without using the word "resume".
        if roles.contains(&JOB)
            && !each_job
            && !roles.contains(&CV)
            && any(
                &q,
                &[
                    "your",
                    "tus",
                    "tu",
                    "acredito",
                    "declar",
                    "my",
                    "i",
                    "mis",
                    "mi",
                    "use",
                    "utilice",
                    "hice",
                    "tengo",
                    "trabaje",
                    "experien",
                    "trayector",
                    "cumpl",
                    "built",
                    "worked",
                ],
            )
        {
            roles.push(CV);
        }
        let comparative = any(
            &q,
            &[
                "compar",
                "against",
                "respecto",
                "equivale",
                "respalda",
                "relaciona",
                "encaja",
                "relevant",
                "concord",
                "justify",
                "justific",
                "ilustra",
                "correspon",
                "contrast",
                "frente",
                "versus",
                "both",
                "ambos",
                "cumpl",
                "exceed",
                "fewer",
                "alcanz",
                "brecha",
                "gap",
                "sobran",
                "than",
                "sufficient",
                "suficient",
                "qualif",
                "encaj",
                "servir",
                "cambiari",
                "same",
                "differ",
                "diferenc",
                "coincid",
                "ajustar",
                "basta",
                "match",
                "adapta",
                "correspond",
                "align",
                "relate",
                "enough",
                "equival",
                "similar",
                "fit",
                "margen",
                "shortfall",
                "supero",
                "instead",
                "sirve",
                "suitab",
            ],
        ) || q.split_whitespace().any(|w| matches!(w, "meet" | "meets"))
            || [
                "pasar de",
                "switch from",
                "change from",
                "still need",
                "me faltan",
                "me quedan",
                "y cual en",
                "and which in",
            ]
            .iter()
            .any(|t| q.contains(t));
        let compound = any(&q, &["and", "y"])
            && any(
                &q,
                &[
                    "also", "ademas", "guia", "practic", "rehears", "sheet", "manual", "mock",
                    "ensay", "workbook", "notes", "notas", "cuaderno", "posting", "vacante",
                    "resume", "cv", "oferta",
                ],
            );
        let personal = any(
            &q,
            &[
                "mi",
                "my",
                "i",
                "mis",
                "me",
                "hice",
                "acredito",
                "llevo",
                "nuestro",
                "trabaje",
                "tengo",
                "dirigi",
                "utilice",
                "use",
                "realice",
                "gestione",
                "logre",
                "reduje",
                "consegui",
                "implemente",
                "maneje",
                "delivered",
                "achieved",
            ],
        );
        let external = any(
            &q,
            &[
                "pide",
                "piden",
                "solicit",
                "exig",
                "requier",
                "require",
                "busca",
                "required",
                "seeks",
                "desired",
                "wants",
                "asking",
                "expects",
                "esperan",
                "necesitan",
                "demands",
                "anuncio",
                "solicitan",
                "necesita",
            ],
        );
        if external && personal && !roles.contains(&JOB) {
            roles.push(JOB);
        }
        if external && personal && !roles.contains(&CV) {
            roles.push(CV);
        }
        let relational = any(
            &q,
            &[
                "vincul",
                "relationship",
                "connect",
                "compagin",
                "concili",
                "relacion",
                "ejemplificar",
                "justificar",
                "justif",
                "acredit",
                "demuest",
                "demostr",
                "respalda",
                "satisface",
                "satisfy",
                "satisfies",
                "demonstrate",
                "bridge",
                "address",
                "qualify",
                "proof",
                "evidence",
                "link",
                "usaria",
                "ilustrar",
                "argumentar",
                "defender",
                "defend",
                "tie",
                "meets",
                "meet",
                "mejorar",
                "adapt",
                "aline",
                "align",
                "excede",
                "sobra",
                "llego",
                "falta",
                "faltaria",
                "suficient",
                "supera",
                "superaria",
                "overlap",
                "adjust",
                "difference",
                "shorter",
                "longer",
                "excess",
                "how close",
                "gap",
                "stretch",
                "satisfac",
                "shortfall",
            ],
        );
        // An example from my history to illustrate an employer's
        // requirement has two sides even without "compare" or "versus".
        let illustrate = personal
            && external
            && any(
                &q,
                &[
                    "experience",
                    "experien",
                    "histori",
                    "example",
                    "ejemplo",
                    "trayector",
                    "logro",
                    "project",
                    "proyecto",
                    "achievement",
                    "demonstr",
                    "evidenc",
                ],
            );
        let relational = relational || illustrate;
        let narrative = any(
            &q,
            &[
                "response",
                "respuesta",
                "stories",
                "historia",
                "example",
                "ejemplo",
                "talk",
                "contar",
                "pitch",
                "ejercicio",
                "presentation",
                "presentacion",
                "rehears",
                "prepare",
                "ensayo",
                "practica",
                "interview",
                "entrevista",
                "guion",
                "script",
            ],
        );
        if (comparative || relational)
            && narrative
            && personal
            && !roles.contains(&PREP)
            && !multiple
        {
            roles.push(PREP);
        }
        let separate_clauses = raw
            .split(['?', ';', '¿'])
            .filter(|seg| seg.split_whitespace().count() >= 3)
            .take(2)
            .count()
            == 2;
        let joint = roles.len() > 1;
        let synthesis = personal && relational && (!roles.is_empty() || external || narrative);
        let compare = separate_clauses
            || synthesis
            || multiple
            || comparative
            || historical
                && !roles.is_empty()
                && any(&q, &["entre", "between", "and", "y", "actual", "current"])
            || roles.len() > 1
            || named_subjects(raw).len() > 1
            || compound;
        // A posting can use "my" without requiring the candidate's history.
        // Separate genuine arithmetic from the choice to diversify sources.
        let derived = comparative
            || synthesis
            || roles.len() >= 2
                && !any(
                    &q,
                    &[
                        "exact", "specific", "cuant", "how many", "how much", "fecha", "date",
                        "when",
                    ],
                )
            || compare && (compound || external && personal || historical)
            || compare
                && any(
                    &q,
                    &[
                        "mas",
                        "menos",
                        "over",
                        "under",
                        "still",
                        "sobran",
                        "falta",
                        "margen",
                        "left",
                        "short",
                        "recortar",
                        "remaining",
                        "exceso",
                    ],
                );
        if compare && (external || historical) && !roles.contains(&JOB) {
            roles.push(JOB);
        }
        if compare
            && !roles.contains(&CV)
            && any(
                &q,
                &[
                    "my",
                    "mis",
                    "tu",
                    "your",
                    "mi",
                    "i",
                    "me",
                    "nuestro",
                    "mine",
                    "previous",
                    "logro",
                    "trabaje",
                    "dirigi",
                    "usaba",
                    "hice",
                    "realice",
                    "used",
                    "worked",
                    "managed",
                    "led",
                    "delivered",
                    "achieved",
                ],
            )
        {
            roles.push(CV);
        }
        // Preserve the tail of long spoken questions. These often end
        // with the project or skill the interviewer actually asks about.
        let words: Vec<_> = raw.split_whitespace().collect();
        let mut terms = if words.len() > 32 {
            // Combine the beginning, middle and end *after* tokenization.
            let mut query = context_query(raw);
            let tail = context_query(&words[words.len() - 16..].join(" "));
            query.terms.truncate(20);
            for (term, weight) in tail.terms {
                if query.terms.len() == 32 {
                    break;
                }
                if !query.terms.iter().any(|(t, _)| t == &term) {
                    query.terms.push((term, weight));
                }
            }
            query
        } else {
            context_query(raw)
        };
        // Keep exact search terms as well as the existing bilingual family.
        // Match a family once regardless of how often the question repeats it.
        let mut strong = Vec::new();
        for (mut alternatives, _) in terms.terms.clone() {
            // Stop words are prefixes, but a longer compound may
            // itself name a concrete, translatable concept.
            if alternatives.iter().all(|w| {
                [CV, PREP, JOB, GENERIC].iter().any(|set| any(w, set))
                    && !CONCEPTS
                        .iter()
                        .any(|g| g.contains(&w.as_str()) && g.iter().all(|v| !GENERIC.contains(v)))
            }) {
                continue;
            }
            if let Some(group) = CONCEPTS.iter().find(|g| {
                alternatives.iter().any(|w| {
                    g.iter()
                        .any(|v| term_matches(w, v) || (w.len() >= 4 && v.starts_with(w)))
                })
            }) {
                for &word in *group {
                    if !alternatives.iter().any(|w| w == word) {
                        alternatives.push(word.into());
                    }
                }
            }
            if !strong
                .iter()
                .any(|(prev, _): &(Vec<String>, i64)| prev.iter().any(|v| alternatives.contains(v)))
            {
                strong.push((alternatives, TOPIC_WEIGHT));
            }
        }
        if !strong.is_empty() {
            terms.terms = strong;
        }
        let stated = [CV, PREP, JOB].iter().filter(|r| any(&q, r)).count();
        let direct = Facts::new(&q, false);
        // "My" can mean my prospective job or my application. An
        // inferred CV must not turn a single field into a comparison.
        let personal_lookup = stated < 2
            && !joint
            && !compound
            && !separate_clauses
            && !comparative
            && !multiple
            && !relational
            && (direct.constrained()
                || any(
                    &q,
                    &[
                        "when", "where", "who", "quien", "cuando", "cual", "cuant", "what",
                        "which", "exact",
                    ],
                ));
        let multi = compare
            && !personal_lookup
            && (derived || joint && relational || stated >= 2 || multiple || separate_clauses);
        let mut intent = lookup::analyze(raw, &named_subjects(raw));
        // Mentioning several files is not necessarily a request for a
        // difference. A direct lookup still needs an explicit value on
        // at least one of the returned pages.
        let asks_for_value = intent.literal
            || any(
                &q,
                &[
                    "what", "which", "where", "when", "cuant", "cual", "quien", "cuando", "fecha",
                    "much", "many", "que",
                ],
            );
        // "Both" can mark the scope of a lookup, not a difference.
        // Preserve the actual numeric constraint unless the question
        // is asking us to compute a value from the two sides.
        let arithmetic = any(
            &q,
            &[
                "gap",
                "diferenc",
                "differ",
                "more",
                "fewer",
                "less",
                "than",
                "extra",
                "additional",
                "mas",
                "menos",
                "margen",
                "sobr",
                "falt",
                "short",
                "enough",
                "alcanz",
                "cumpl",
                "exceed",
                "reduc",
                "aument",
                "increase",
                "remain",
                "recort",
                "cambio",
                "change",
            ],
        );
        let shared_field = !arithmetic
            && direct.constrained()
            && (intent.literal
                || intent.person.is_some()
                || any(
                    &q,
                    &[
                        "when", "cuando", "fecha", "date", "cuant", "many", "much", "percent",
                        "porcent",
                    ],
                ));
        let lookup = asks_for_value
            && !separate_clauses
            && (shared_field || !comparative && !synthesis && !multiple);
        let facts = if multi && !lookup {
            Facts::new(&q, true)
        } else {
            direct
        };
        if personal_lookup && stated == 1 {
            roles.retain(|kind| any(&q, kind));
        }
        let compare = compare && !personal_lookup;
        facts.expand(&mut terms);
        if multi && !lookup {
            intent.person = None;
        }
        if facts.constrained() || (multi && !lookup) {
            intent.attribute = None;
        }
        Self {
            multi,
            strict: !multi
                && (facts.constrained()
                    || intent.literal
                    || intent.attribute.is_some()
                    || any(
                        &q,
                        &[
                            "cuant", "which", "where", "when", "what", "quien", "cuando", "fecha",
                            "cual", "exact", "cuanto", "much", "many",
                        ],
                    )),
            facts,
            historical,
            intent,
            multiple,
            timed: any(
                &q,
                &[
                    "tiempo", "time", "length", "long", "minut", "segundo", "second", "hora",
                    "hour", "durac", "durat",
                ],
            ),
            terms,
            roles,
            compare,
        }
    }
}
