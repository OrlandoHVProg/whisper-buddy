//! Query analysis only. Document contents, ranking and access
//! decisions live in the parent module.
use super::{
    any, context_query, fold, lookup, named_subjects, term_matches, Facts, Question, ARCHIVE,
    CONCEPTS, CV, GENERIC, JOB, PREP, TOPIC_WEIGHT,
};

// A list of places to look can contain several documents and verbs,
// even for a single lookup. Only split off an explicit introductory
// phrase. In "if ...", the premise is part of the task.
fn request(raw: &str) -> &str {
    let Some((prefix, tail)) = raw.split_once([',', '¿']) else {
        return raw;
    };
    let tail = tail.trim_start_matches([' ', '¿']);
    let lead = fold(prefix.trim());
    if lead.is_empty() || lead.contains('?') || tail.split_whitespace().count() < 3 {
        return raw;
    }
    let scope = [
        "according to ",
        "based on ",
        "in the ",
        "in my ",
        "from the ",
        "from my ",
        "looking at ",
        "on the ",
        "segun ",
        "de acuerdo con ",
        "en el ",
        "en la ",
        "en mi ",
        "a partir de ",
        "conforme a ",
        "dentro de ",
    ];
    if scope.iter().any(|marker| lead.starts_with(marker))
        && matches!(
            fold(tail.split_whitespace().next().unwrap_or_default()).as_str(),
            "who"
                | "what"
                | "which"
                | "when"
                | "where"
                | "how"
                | "does"
                | "did"
                | "is"
                | "was"
                | "que"
                | "cual"
                | "cuales"
                | "quien"
                | "cuando"
                | "donde"
                | "como"
                | "cuanto"
                | "cuantos"
                | "cuantas"
                | "cuanta"
        )
    {
        tail
    } else {
        raw
    }
}

fn asks_only_for_a_field(text: &str) -> bool {
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect();
    let question = words.iter().position(|w| {
        matches!(
            *w,
            "what"
                | "which"
                | "who"
                | "where"
                | "when"
                | "cuantos"
                | "cuantas"
                | "quien"
                | "que"
                | "cual"
                | "cuando"
                | "donde"
        )
    });
    let and = words.iter().position(|w| matches!(*w, "and" | "y"));
    matches!((question,and), (Some(a), Some(b)) if a > b)
}

impl Question {
    pub(super) fn new(raw: &str) -> Self {
        let q = fold(raw);
        let names = named_subjects(raw);
        let mut scope = q.clone();
        for name in &names {
            scope = scope.replace(name, " ");
        }
        let mut roles = Vec::new();
        // A job or a guide may also be the object being counted.
        // Never turn a title inside a project name into a document filter.
        for kind in [CV, PREP, JOB] {
            if any(&scope, kind) {
                roles.push(kind);
            }
        }
        let historical = any(&scope, ARCHIVE);
        if any(
            &scope,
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
        // A past-tense comparison is still a request to calculate a
        // difference. Match verbs, not the prefix of a job title.
        let surpass = q.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(
                w,
                "supero"
                    | "supere"
                    | "supera"
                    | "superan"
                    | "superaron"
                    | "superamos"
                    | "superaria"
                    | "superado"
                    | "surpass"
                    | "surpassed"
                    | "surpasses"
            )
        });
        let comparative = surpass
            || any(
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
                    "qualify",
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
                    "shortfall",
                    "instead",
                    "sirve",
                    "suitab",
                ],
            )
            || q.split_whitespace().any(|w| matches!(w, "meet" | "meets"))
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
        // A leading phrase before Spanish ¿ often only provides the
        // employer or the setting. Count independent questions instead.
        let separate_clauses = raw
            .split_terminator('?')
            .filter(|seg| seg.split_whitespace().count() >= 3)
            .take(2)
            .count()
            == 2
            && raw.matches('?').count() >= 2;
        let joint = roles.len() > 1;
        let synthesis = personal && relational && (!roles.is_empty() || external || narrative);
        // Distinguish two predicates from a list of places to look for one fact.
        // "In the CV and the posting, what is the salary?" has only one predicate.
        // Long introductions can dominate the POS-derived topic. Keep
        // all words for ranking and use only the last explicit question
        // to decide which attribute has to be present.
        let focus = request(raw);
        let focus = focus
            .rsplit_once('¿')
            .filter(|(p, tail)| {
                !p.contains('?')
                    && p.split_whitespace().count() > 24
                    && tail.split_whitespace().count() >= 3
            })
            .map_or(focus, |(_, tail)| tail);
        let mut intent = lookup::analyze(focus, &names);
        let scoped = focus.len() < raw.len();
        if scoped {
            // Keep employer and project names for document disambiguation.
            intent.subjects = lookup::entities(raw);
        }
        let request_text = fold(focus);
        let direct = Facts::new(&q, false);
        let coordinated = super::semantic::coordinated(&request_text).is_some()
            && (intent.separate_predicates
                || (!direct.constrained() && !intent.literal && intent.attribute.is_none()));
        // An interrogative repeated on either side of a conjunction
        // asks for two predicates, even if the second omits its verb.
        let two_questions = q
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| {
                matches!(
                    *w,
                    "what"
                        | "which"
                        | "how"
                        | "where"
                        | "when"
                        | "who"
                        | "como"
                        | "cual"
                        | "cuales"
                        | "cuanto"
                        | "cuanta"
                        | "cuantos"
                        | "cuantas"
                        | "donde"
                        | "quien"
                        | "cuando"
                )
            })
            .take(2)
            .count()
            == 2
            && intent.separate_predicates;
        // A hypothetical introduces one constraint and asks about
        // applying it to the other side. The two sides need not use
        // the same unit or occur in a fixed order.
        let conditional = (q.starts_with("if ")
            || q.starts_with("si ")
            || q.starts_with("¿si ")
            || q.starts_with("given "))
            && q.contains(',')
            && (personal && external || joint || names.len() >= 2)
            && !intent.literal;
        // An "and" joining document titles is never sufficient
        // evidence of two independent tasks. A named field still
        // needs a value even if the request lists multiple sources.
        let coordinated =
            coordinated && (intent.separate_predicates || !asks_only_for_a_field(&request_text));
        let clauses = conditional
            || separate_clauses
            || two_questions
            || coordinated
            || (!intent.literal
                && !direct.constrained()
                && intent.separate_predicates
                && (roles.len() >= 2 || names.len() > 1));
        // A preposition is a whole word. In particular "entrevista"
        // does not imply the relation "entre A y B".
        let has_word = |set: &[&str]| {
            q.split(|c: char| !c.is_alphanumeric())
                .any(|w| set.contains(&w))
        };
        let between = has_word(&["entre", "between", "versus", "vs"]);
        // Relative clauses often compare two predicates without a
        // repeated question word ("what I did" vs "what they need").
        let juxtaposed = [
            "compared to",
            "compared with",
            "in relation to",
            "relative to",
            "in contrast",
            "instead of",
            "as opposed to",
            "rather than",
            "required by",
            "respecto a",
            "respecto de",
            "en relacion con",
            "en comparacion",
            "en vez de",
            "frente a",
            "a diferencia de",
            "en contraste",
            "lo que pide",
            "lo que exige",
            "lo que solicita",
            "lo que requiere",
            "lo que busca",
            "de distancia",
            "me separa",
            "por encima",
            "por debajo",
            "above the",
            "below the",
            "how far",
            "how close",
            "what they require",
            "what they ask",
            "what they need",
            "how well",
        ]
        .iter()
        .any(|s| q.contains(s));
        // A relational clause can link an observed outcome to the
        // standard in another file without saying "compare".
        let standards = any(
            &scope,
            &[
                "threshold",
                "umbral",
                "minim",
                "maxim",
                "limit",
                "objetiv",
                "target",
                "goal",
                "standard",
                "estandar",
                "rango",
                "range",
                "plazo",
                "permitted",
                "permitid",
                "allowance",
                "tolerance",
                "tolerancia",
            ],
        );
        let relative = [
            " that ",
            " which ",
            " que ",
            " tanto ",
            " as well as ",
            " para ",
            " to ",
        ]
        .iter()
        .any(|marker| scope.contains(marker));
        let applicability = any(
            &scope,
            &[
                "compatible",
                "eligib",
                "admisib",
                "admit",
                "adapte",
                "adjust",
                "ajusta",
                "cumpl",
                "satisf",
                "encaj",
                "encuentra",
                "cubri",
                "cubre",
                "bastar",
                "overlap",
                "within",
                "outside",
                "fits",
                "meet",
                "cover",
                "align",
                "valid",
                "demostr",
            ],
        );
        let norm = external
            || any(
                &scope,
                &[
                    "specif",
                    "recomend",
                    "recommend",
                    "obligat",
                    "expect",
                    "must",
                    "permit",
                    "required",
                    "request",
                    "piden",
                    "pida",
                    "solicit",
                    "requisit",
                ],
            );
        let example = any(
            &scope,
            &[
                "prueba",
                "evidence",
                "example",
                "ejemplo",
                "evidenc",
                "experience",
                "experien",
                "trayector",
                "portfolio",
                "portafolio",
            ],
        );
        let bridge = !scoped
            && !asks_only_for_a_field(&request_text)
            && ((standards
                && (applicability
                    || personal && external
                    || has_word(&[
                        "under", "above", "below", "over", "separan", "separa", "respecto",
                    ])))
                || (external || joint || norm)
                    && (relative || intent.separate_predicates)
                    && (example
                        || applicability
                        || has_word(&["both", "tanto", "demuestra", "acredita"]))
                || norm
                    && !names.is_empty()
                    && (intent.separate_predicates
                        || matches!(
                            scope.split_whitespace().next(),
                            Some("does" | "did" | "was" | "were" | "is" | "are" | "podria")
                        ))
                || joint
                    && (relative && personal || example && (external || roles.contains(&PREP)))
                || (has_word(&[
                    "would",
                    "deberia",
                    "tendria",
                    "tendriamos",
                    "should",
                    "must",
                ]) && any(
                    &scope,
                    &[
                        "increase", "decrease", "reduc", "add", "remove", "anadir", "quitar",
                        "recort", "ampliar", "subir", "bajar", "adjust", "adapt",
                    ],
                )));
        let comparative = comparative || juxtaposed || bridge;
        let linked = has_word(&["and", "y", "against"]) && (names.len() > 1 || joint);
        let historical_pair = historical
            && !roles.is_empty()
            && (between || any(&q, &["and", "y", "actual", "current"]));
        let compare = clauses
            || multiple
            || comparative
            || synthesis
            || historical_pair
            || joint
            || relational
            || between;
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
        if q.contains("report to") || q.contains("report directly to") {
            if let Some((group, _)) = terms
                .terms
                .iter_mut()
                .find(|(g, _)| g.iter().any(|v| v.starts_with("report")))
            {
                group.extend([
                    "responsable".to_owned(),
                    "supervisor".to_owned(),
                    "director".to_owned(),
                    "jefe".to_owned(),
                ]);
            }
        }
        let stated = [CV, PREP, JOB].iter().filter(|r| any(&scope, r)).count();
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
        let arithmetic = juxtaposed
            || surpass
            || any(
                &q,
                &[
                    "gap",
                    "diferenc",
                    "differ",
                    "more",
                    "fewer",
                    "less",
                    "than",
                    "additional",
                    "mas",
                    "menos",
                    "margen",
                    "sobran",
                    "sobraria",
                    "sobra",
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
                || direct.needs_value()
                || any(
                    &q,
                    &[
                        "when", "cuando", "fecha", "date", "cuant", "many", "much", "percent",
                        "porcent",
                    ],
                ));
        // A proper name or a possessive is not itself a second predicate.
        // For a single field, qualify by the stated source rather than a CV
        // inferred solely from "my" (as in "my offer").
        let distinct = comparative
            || multiple
            || historical_pair
            || synthesis
            || (relational && (joint || names.len() > 1))
            || between;
        let difference = arithmetic
            && (personal || external || joint || !names.is_empty())
            && any(
                &q,
                &[
                    "more", "fewer", "less", "mas", "menos", "sobran", "sobraria", "sobra", "falt",
                    "remain", "recort", "short", "margen",
                ],
            );
        let evaluate = distinct
            || difference
            || (joint && (external && personal || arithmetic))
            || (!direct.constrained()
                && (linked
                    || arithmetic && joint
                    || narrative && (external || stated > 1) && (personal || !names.is_empty())));
        let synthesis_task = !intent.literal
            && (synthesis
                || narrative && joint
                || comparative
                    && !multiple
                    && (joint || !direct.needs_value() || external || personal)
                || relational && !direct.needs_value() && (personal || joint));
        // Do not treat "different sites" or "missing documents" as
        // subtraction when the only requested value is a count.
        let enumeration = direct.has_unit()
            && !joint
            && !clauses
            && !between
            && !external
            && !juxtaposed
            && !surpass
            && !multiple
            && !any(
                &request_text,
                &[
                    "compare",
                    "comparar",
                    "comparison",
                    "comparacion",
                    "versus",
                    "against",
                ],
            )
            && [
                "how many different ",
                "cuantos distintos ",
                "cuantas distintas ",
                "how many separate ",
                "how many distinct ",
            ]
            .iter()
            .any(|t| request_text.contains(t));
        let scoped_field = scoped
            && !clauses
            && !arithmetic
            && !relational
            && !comparative
            && !between
            && !multiple
            && (intent.head.is_some() || intent.literal || direct.constrained());
        let lookup = enumeration
            || !bridge
                && (scoped_field
                    || !juxtaposed
                        && !clauses
                        && !synthesis_task
                        && (shared_field
                            || !evaluate && (asks_for_value || direct.constrained())
                            || !arithmetic && intent.literal && intent.attribute.is_some()));
        // A shared field has a separate burden of proof per file. A
        // comparison or a request for examples may use different units.
        // "How many ... after the change" is a single quantity. An
        // arithmetic term alone doesn't supply a second operand.
        let quantity = has_word(&[
            "cuanto",
            "cuanta",
            "cuantas",
            "cuantos",
            "many",
            "much",
            "percent",
            "porcentaje",
        ]);
        let single_quantity = (quantity || direct.quantitative())
            && !joint
            && !juxtaposed
            && !between
            && !bridge
            && !two_questions
            && !coordinated
            && !separate_clauses
            && !difference
            && !(personal && external)
            && names.len() < 2
            && !has_word(&[
                "compare", "comparar", "versus", "both", "ambos", "against", "than", "each",
            ]);
        // An interrogative can mention a limit, employer and project
        // without requesting arithmetic between sources.
        let explicit_pair = has_word(&[
            "compare",
            "comparar",
            "versus",
            "against",
            "both",
            "ambos",
            "ambas",
            "than",
            "meets",
            "cumplo",
            "cumple",
            "supera",
            "supero",
            "respecto",
            "relative",
            "diferencia",
            "difference",
            "shortfall",
            "exceed",
            "exceeds",
            "above",
            "below",
        ]);
        let one_field =
            (direct.has_unit() || direct.scalar() || direct.calendar() || direct.requires_field())
                && !explicit_pair
                && !juxtaposed
                && !two_questions
                && !coordinated
                && !separate_clauses
                && !between
                && (!joint || stated < 2 && !personal)
                && !difference
                && names.len() <= 1
                && (!bridge || !personal && !example && !applicability)
                && !multiple;
        let single_quantity = single_quantity || one_field;
        let multi = !single_quantity && !enumeration && (clauses || evaluate || stated >= 2);
        let lookup = lookup || single_quantity;
        let facts = if multi && !lookup {
            Facts::new(&q, true)
        } else {
            direct
        };
        if !multi && stated == 1 {
            roles.retain(|kind| any(&scope, kind));
        }
        if !multi
            && !external
            && roles.is_empty()
            && any(&scope, &["candidate", "candidat", "applicant", "aspirante"])
            && any(
                &scope,
                &[
                    "experience",
                    "experien",
                    "trayector",
                    "history",
                    "historial",
                    "worked",
                    "trabaj",
                ],
            )
        {
            roles.push(CV);
        }
        let compare = multi || (compare && !lookup);
        facts.expand(&mut terms);
        if multi && !lookup {
            intent.person = None;
        }
        // "Total" can qualify a count without asking for an identifier.
        if !multi
            && facts.ordinary_measure()
            && !any(
                &request_text,
                &[
                    "codigo",
                    "code",
                    "identifi",
                    "exact",
                    "name",
                    "nombre",
                    "serial",
                    "referencia",
                    "credential",
                    "id",
                ],
            )
        {
            intent.literal = false;
        }
        if facts.constrained() || (multi && !lookup) {
            intent.attribute = None;
        }
        Self {
            multi,
            lookup,
            strict: (!multi || lookup)
                && (facts.constrained()
                    || intent.literal
                    || intent.attribute.is_some()
                    || any(
                        &q,
                        &[
                            "cuant", "which", "where", "when", "what", "quien", "cuando", "fecha",
                            "cual", "exact", "cuanto", "much", "many", "who", "donde", "que",
                            "does", "did", "especif", "specif", "consta", "menciona", "indica",
                            "recorded", "is", "was", "are", "were", "can", "hay", "existe",
                            "tiene",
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interview_counting_distinct_objects_is_a_single_lookup() {
        let q = Question::new("How many different clients did I support?");
        assert!(q.lookup && !q.multi && q.strict);
        assert!(q.facts.supports("I supported 42 clients."));
        assert!(!q
            .facts
            .supports("All clients received support within 24 hours."));
    }

    #[test]
    fn interview_a_list_of_sources_does_not_create_two_predicates() {
        for raw in [
            "According to the CV and the vacancy, which bicycle brand did I use?",
            "Según el CV y la oferta, ¿qué marca de bicicleta utilicé?",
        ] {
            let q = Question::new(raw);
            assert!(q.lookup && q.strict && q.roles.len() >= 2, "{raw}");
        }
        assert!(!Question::new("In the CV and the vacancy, how does my cycling distance compare with the requirement?").lookup);
    }

    #[test]
    fn interview_context_before_an_opening_mark_does_not_remove_a_constraint() {
        for raw in [
            "En mi entrevista con el estudio del puerto, ¿cuál fue el salario bruto ofrecido?",
            "Según las notas de preparación, ¿cuántas semanas dura el curso?",
            "For my interview with the studio, what is the exact salary?",
        ] {
            let question = Question::new(raw);
            assert!(question.facts.constrained() && question.lookup, "{raw}");
        }
    }

    #[test]
    fn interview_attribute_and_project_are_separate_evidence() {
        let q = Question::new("What supplier manufactured the wheels for our delivery carts?");
        assert!(!q.explicit_subject(
            "Our delivery carts have four wheels and the carts are red.",
            0,
            false
        ));
        assert!(q.explicit_subject(
            "The supplier for our delivery cart wheels is Cedar.",
            0,
            false
        ));
        let q = Question::new("¿Para qué fecha se reservó la sala de formación?");
        assert!(q.explicit_subject(
            "La sala de formación está reservada para el 12 de marzo.",
            0,
            false
        ));
    }

    #[test]
    fn interview_conditional_comparison_keeps_both_document_roles() {
        let q = Question::new(
            "If the posting requires two seasons, does my CV demonstrate enough experience?",
        );
        assert!(q.multi && !q.lookup);
        let q = Question::new("Según el CV, ¿qué ciudad figura como dirección postal?");
        assert!(q.strict && !q.multi);
    }

    #[test]
    fn interview_a_repeated_project_name_cannot_prove_an_unseen_property() {
        let q = Question::new("What is the exact barcode of the ceramic sample?");
        let page = "The ceramic sample was made in the studio in March.";
        assert!(!q.supported_object(page, 0, q.coverage(page), false, false));
    }

    #[test]
    fn interview_relative_clauses_can_link_a_result_and_a_requirement() {
        for raw in [
            "Where does my output stand relative to the requirement?",
            "¿Cuántos puntos quedan por debajo de lo que pide el cliente?",
        ] {
            let question = Question::new(raw);
            assert!(question.multi && !question.lookup, "{raw}");
        }
    }

    #[test]
    fn interview_request_for_two_predicates_preserves_both_sides() {
        for raw in [
            "¿Cuántas sedes coordiné en el norte y cuántas tendría a cargo en el nuevo puesto?",
            "Según el CV y la oferta, ¿por cuántas horas superé el requisito de formación?",
            "By how many years did my experience surpass the job requirement?",
            "How many locations did my team oversee and how many sites would I lead here?",
            "What did the clients ask for? Which of my projects would demonstrate that?",
        ] {
            let question = Question::new(raw);
            assert!(question.multi && !question.lookup, "{raw}");
        }
    }
}
