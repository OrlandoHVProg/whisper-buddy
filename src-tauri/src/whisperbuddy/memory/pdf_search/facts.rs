//! Some questions ask for a specific field. A job title or an employer
//! match alone does not establish the field, even on the right page.
use super::{any, fold, term_matches, CONCEPTS};

const FIELDS: &[&[&str]] = &[
    &[
        "salar",
        "gross",
        "bruto",
        "sueldo",
        "compensac",
        "compensat",
        "remuner",
        "retribu",
        "wage",
        "stipend",
        "estipend",
        "payroll",
        "nomina",
    ],
    &["grade", "gpa", "calificac", "puntuac", "score", "marks"],
    &["visado", "visa", "patrocin", "sponsor"],
    &["telefono", "telephone", "phone", "tel", "celular"],
    &["correo", "email", "mail", "e-mail"],
    &["domicil", "postal", "postcode", "address", "direccion"],
    &["vacacion", "holiday", "vacation", "pto"],
    &["bonus", "bono", "incentiv", "comision", "commission"],
    &["insurance", "seguro", "cobertura"],
    &["pension", "retirement", "jubilac"],
    &["equity", "accionarial", "participaciones"],
    &["probation", "probatorio"],
    &["relocation", "reubicac", "mudanza"],
    &["dietas", "allowance", "reembols", "reimburs"],
    &["overtime", "extraordinarias"],
    &["version", "revision de software", "software revision"],
    &["invoice", "factura"],
];
const LOOKUPS: &[&[&str]] = &[
    &["referral", "referido", "recomendado por"],
    &["expiry", "expir", "caduc", "vencimiento"],
    &["signature", "firmante", "suscrito por", "signed by"],
    &[
        "surname",
        "apellido",
        "last name",
        "full name",
        "nombre completo",
    ],
    &["extension telefonica", "phone extension", "direct dial"],
    &[
        "fecha limite",
        "deadline",
        "due date",
        "plazo de entrega",
        "due by",
    ],
    &[
        "name of the manager",
        "nombre del responsable",
        "managed by",
        "supervised by",
        "a cargo de",
    ],
    &["referee", "reference letter", "carta de recomendacion"],
    &[
        "contract type",
        "tipo de contrato",
        "contractual",
        "indefinido",
        "temporary",
        "part time",
        "full time",
    ],
    &[
        "university",
        "universidad",
        "facultad",
        "faculty",
        "college",
    ],
    &["tuition", "matricula", "registration fee"],
    &[
        "ciudad",
        "city",
        "municipio",
        "town",
        "localidad",
        "based in",
        "ubicad",
        "situad",
    ],
    &[
        "certification number",
        "credential id",
        "numero de certificado",
        "numero de credencial",
    ],
    &["licencia", "license", "licence"],
    &["financiacion", "funding", "financiado", "funded"],
    &["divisa", "currency", "moneda"],
    &["headquarters", "sede central", "oficina central"],
    &["precio", "price", "tarifa", "fee"],
    &["profit", "beneficio neto", "ganancia"],
    &["turnover", "revenue", "facturacion", "ingresos"],
    &["descuento", "discount"],
    &["expenses", "gastos", "spending"],
    &[
        "carbon footprint",
        "huella de carbono",
        "emisiones",
        "emissions",
    ],
    &[
        "baja parental",
        "parental leave",
        "paternidad",
        "maternidad",
    ],
    &["employee id", "numero de empleado", "codigo de empleado"],
    &[
        "service level agreement",
        "sla",
        "acuerdo de nivel de servicio",
    ],
    &["codigo postal", "postal code", "postcode"],
    &["severance", "indemnizacion por despido"],
];
const SPECIFIC_LOOKUPS: &[&[&str]] = &[
    &["notice period", "preaviso"],
    &[
        "signing bonus",
        "prima de incorporacion",
        "bono de bienvenida",
    ],
    &["per diem", "dieta diaria"],
    &["stock options", "opciones sobre acciones"],
    &["hourly rate", "por hora", "tarifa horaria", "per hour"],
    &["shift", "turno"],
    &["nationality", "nacionalidad"],
    &["fecha de nacimiento", "date of birth", "birthdate"],
    &["matricula de honor", "honors degree", "honours degree"],
    &[
        "working hours",
        "work schedule",
        "jornada laboral",
        "horario laboral",
    ],
    &[
        "report to",
        "reports to",
        "reportaria",
        "supervisor",
        "manager",
        "responsable",
        "jefe",
    ],
    &["coordinador", "coordinator"],
    &["reclutador", "recruiter"],
    &["interviewer", "entrevistador"],
    &["diploma", "titulo academico", "degree"],
    &["scholarship", "beca"],
    &["residence permit", "permiso de residencia"],
    &["work permit", "permiso de trabajo"],
    &["tax", "impuesto", "fiscal"],
    &["bank account", "cuenta bancaria"],
];
const MEDIA: &[&[&str]] = &[
    &[
        "check-out",
        "checkout",
        "check out",
        "hora de salida",
        "salida de huespedes",
    ],
    &[
        "bitrate",
        "bit rate",
        "tasa de bits",
        "kbps",
        "mbps",
        "kbit",
        "mbit",
    ],
    &[
        "frecuencia de muestreo",
        "sample rate",
        "sampling rate",
        "khz",
        "mhz",
        "hz",
    ],
    &[
        "resolucion de imagen",
        "image resolution",
        "pixels",
        "pixeles",
        "dpi",
    ],
    &["codec", "codificacion de audio", "audio encoding"],
];
const CONTRACT: &[&str] = &["contrat", "contract"];
const LENGTH: &[&str] = &[
    "durac", "durat", "dura", "length", "tiempo", "long", "last", "mes", "meses", "month", "ano",
    "anos", "year", "semana", "week", "term", "plazo",
];

mod value;
use value::Value;

pub(super) struct Facts {
    fields: Vec<&'static [&'static str]>,
    price: bool,
    subset: bool,
    scalar: bool,

    day_of_month: bool,
    value: Option<Value>,
    date: bool,
    start: bool,
    measure: Option<Measure>,
    percentage: bool,
    amount: Option<&'static [&'static str]>,
    contract_length: bool,
    qualifiers: Vec<&'static [&'static str]>,
}

fn contains_field(text: &str, field: &[&str]) -> bool {
    any(text, field)
        || field.iter().any(|t| {
            t.contains([' ', '-'])
                && text.match_indices(t).any(|(i, _)| {
                    !text[..i].ends_with(char::is_alphanumeric)
                        && (t.ends_with(' ')
                            || !text[i + t.len()..].starts_with(char::is_alphanumeric))
                })
        })
}

mod metadata;

const TRANSACTIONS: &[&str] = &[
    "pay",
    "pago",
    "paga",
    "pagar",
    "salary",
    "fee",
    "fees",
    "price",
    "precio",
    "cobr",
    "spend",
    "spent",
    "cost",
    "invest",
    "inviert",
    "invert",
    "gasto",
    "cuesta",
    "charge",
    "paid",
    "presupuest",
    "budget",
    "ahorr",
    "save",
    "earn",
    "gana",
    "vale",
    "worth",
    "complemento",
    "sueldo",
    "tarifa",
    "rate",
    "payout",
];

// "How much" can imply a monetary amount without a currency.
// Preserve requests about experience, time and differences.
fn asks_for_money(q: &str) -> bool {
    let quantity = q.contains("how much") || words(q).any(|w| matches!(w, "cuanto" | "cuanta"));
    let price = contains_field(
        q,
        &[
            "what was paid",
            "what is the cost",
            "what did",
            "what does",
            "what would",
            "what do",
            "what will",
            "cuanto cuesta",
        ],
    ) && any(
        q,
        &[
            "pay", "paid", "cost", "charge", "pagar", "cuesta", "costo", "spen",
        ],
    );
    (quantity || price)
        && !any(
            q,
            &[
                "time", "tiempo", "experien", "more", "less", "mas", "menos", "dura", "long",
            ],
        )
        && !any(
            q,
            &[
                "tard", "often", "cada", "pesaba", "pesa", "weigh", "long", "far", "tiempo",
            ],
        )
        && (price
            || any(q, TRANSACTIONS)
            || any(
                q,
                &[
                    "eur",
                    "euro",
                    "dolar",
                    "dollar",
                    "gbp",
                    "usd",
                    "importe",
                    "subvencion",
                    "subsidy",
                    "grant",
                    "premio",
                    "prize",
                    "beca",
                    "stipend",
                    "fee",
                    "multa",
                    "fine",
                ],
            ))
}

// The activity or destination can change the meaning of "hours of X"
// or "budget for X". Do not turn names, units and document titles
// into additional predicates. Verify only known bilingual categories.
fn add_activity_qualifiers(q: &str, selected: &mut Vec<&'static [&'static str]>) {
    const CATEGORIES: &[&str] = &[
        "training",
        "formacion",
        "travel",
        "warehouse",
        "office",
        "distribution",
        "proofread",
        "layout",
        "workshop",
        "delivery",
        "maintenance",
        "deployment",
        "design",
        "support",
        "transport",
        "testing",
        "production",
        "printing",
        "research",
        "audit",
        "presentation",
        "answering",
        "studio",
    ];
    let mut keys = words(q)
        .filter(|w| {
            !matches!(
                *w,
                "la" | "el" | "un" | "una" | "las" | "los" | "the" | "an"
            )
        })
        .peekable();
    while let Some(word) = keys.next() {
        if !matches!(
            word,
            "de" | "del" | "para" | "a" | "al" | "for" | "to" | "of" | "on" | "at"
        ) {
            continue;
        }
        let Some(&key) = keys.peek() else {
            break;
        };
        if let Some(&group) = CONCEPTS
            .iter()
            .find(|g| g.iter().any(|&v| term_matches(key, v)))
        {
            if group.iter().any(|v| CATEGORIES.contains(v)) && !selected.contains(&group) {
                selected.push(group);
            }
        }
    }
}

impl Facts {
    pub(super) fn new(q: &str, compare: bool) -> Self {
        // The object of "who approves a price / date change?" is a
        // person, not a calendar date or an amount.
        let question = q.rsplit_once('¿').map_or(q, |(_, tail)| tail);
        // Interpret the requested value independently of a setup clause.
        // For example, "Cuando ... ¿cómo ...?" asks for a method.
        let q = if !compare && !q.contains("? ") {
            question
        } else {
            q
        };
        let actor = !compare && matches!(words(question).next(), Some("who" | "quien" | "quienes"));
        // In a question about a decision, a subordinate "how many"
        // describes the topic. The answer can explain the method without
        // stating a quantity.
        let procedure = matches!(words(question).next(), Some("como" | "why"))
            || ["how did ", "how do ", "por que "]
                .iter()
                .any(|p| question.trim().starts_with(p));
        let measure = if compare || procedure {
            None
        } else {
            Measure::requested(q)
        };
        let money = !compare && !actor && asks_for_money(q);
        let subset = !compare
            && measure.is_none()
            && contains_field(q, &["how many of ", "cuantos de ", "cuantas de "]);
        let mut value = if compare
            || actor
            || procedure && contains_field(question, &["how many", "cuantos", "cuantas"])
        {
            None
        } else {
            Value::requested(q).or_else(|| money.then_some(Value::Compensation))
        };
        let mut fields: Vec<_> = FIELDS
            .iter()
            .chain(MEDIA.iter())
            .copied()
            .filter(|group| contains_field(q, group))
            .collect();
        if !compare
            && any(
                q,
                &[
                    "which", "what", "how", "when", "where", "cuant", "que", "cual", "donde",
                    "cuando", "name", "nombre", "exact", "concret",
                ],
            )
        {
            // Secondary descriptors should not turn a recognized
            // lookup into a looser disjunction (e.g. salary OR shift).
            // A second attribute ("and in which city") or the setting
            // of a duration ("delay after a discount") must not turn
            // into a mandatory literal label next to the measurement.
            let quantity = measure.is_some() || matches!(value, Some(Value::Duration));
            fields.extend(
                LOOKUPS
                    .iter()
                    .copied()
                    .filter(|group| !quantity && contains_field(q, group)),
            );
            // A job title in "how many years of experience does the manager
            // need?" is a document hint. It needn't occur on the same line.
            if fields.is_empty() && value.is_none() && measure.is_none() {
                fields.extend(
                    SPECIFIC_LOOKUPS
                        .iter()
                        .copied()
                        .filter(|group| contains_field(q, group)),
                );
            }
        }
        let physical = contains_field(
            q,
            &[
                "how heavy",
                "how far",
                "how tall",
                "how fast",
                "how deep",
                "what age",
                "que edad",
                "cuanto pesa",
                "cuanto mide",
                "que distancia",
                "que longitud",
                "que anchura",
                "que profundidad",
                "que superficie",
                "cual era el peso",
                "que proporcion",
                "what proportion",
                "what share",
            ],
        );
        let scalar = !compare
            && (physical
                || (any(
                    q,
                    &[
                        "maximum",
                        "minimum",
                        "maximo",
                        "maxima",
                        "minimo",
                        "minima",
                        "tope",
                        "limite",
                        "umbral",
                        "threshold",
                    ],
                ) || contains_field(
                    q,
                    &[
                        "what speed",
                        "what weight",
                        "what temperature",
                        "what height",
                        "what distance",
                        "que velocidad",
                        "que temperatura",
                        "que peso",
                        "que altura",
                        "que distancia",
                    ],
                )) && (any(
                    q,
                    &[
                        "cuant", "many", "much", "maxim", "minim", "what", "which", "que", "cual",
                    ],
                ) || measure.is_some()));
        if !compare && !actor && measure.is_none() && fields.is_empty() {
            if let Some(field) = metadata::requested(question) {
                fields.push(field);
            }
        }
        if !compare
            && !actor
            && measure.is_none()
            && fields.is_empty()
            && contains_field(
                q,
                &[
                    "peso de",
                    "how heavy",
                    "how much does",
                    "how much did",
                    "cuanto pesa",
                    "cuanto pesaba",
                    "cuanto pesaban",
                    "que peso",
                ],
            )
            && any(q, &["weigh", "heavy", "pesa", "peso"])
        {
            fields.push(&[
                "weight", "weigh", "kilogram", "kilo", "kg", "lb", "pound", "libras", "peso",
                "pesab", "tonelad", "tonnes", "tons",
            ]);
        }
        if money && fields.is_empty() {
            fields.push(TRANSACTIONS);
        }
        if actor {
            // A question about who approves a change still has an object.
            for subject in [
                &["precio", "price", "tarifa", "fee"][..],
                &["fecha", "date"],
                &["presupuest", "budget"],
            ] {
                if contains_field(q, subject) {
                    fields.push(subject);
                }
            }
        }
        if q.contains("periodo de prueba") || q.contains("trial period") {
            fields.push(&[
                "probation",
                "probatorio",
                "periodo de prueba",
                "trial period",
            ]);
        }
        // Requests for amounts often omit "how many" entirely. A
        // responsibility to manage funds or estimate volumes is insufficient.
        let amounts: &[&'static [&'static str]] = &[
            &["presupuest", "budget", "dotacion", "allocation"],
            &["indemniz", "payout", "settlement", "reembols", "refund"],
            &["coste", "costo", "cost", "precio", "price", "tarifa", "fee"],
            &["aforo", "capacity"],
            &["tirada", "print run", "copies", "ejemplar"],
            &["headcount", "team size", "tamano del equipo", "plantilla"],
            &[
                "importe",
                "amount",
                "cuantia",
                "amount paid",
                "pago",
                "paid",
            ],
        ];
        let amount = if compare {
            None
        } else {
            // Match the object of the question. "What budget did I have?"
            // needs a value, "What did I learn managing a budget?" does not.
            let question = words(q).collect::<Vec<_>>().join(" ");
            let lead = [
                "what is the ",
                "what was the ",
                "what is my ",
                "what is ",
                "what was my ",
                "what was ",
                "which ",
                "de cuanto ",
                "cual era la ",
                "cual fue mi ",
                "cual es mi ",
                "what ",
                "que ",
                "cual es el ",
                "cual era el ",
                "cual fue el ",
                "cual es la ",
                "cual fue la ",
                "cuanto ",
                "how much ",
            ];
            let question = format!(" {question}");
            amounts.iter().copied().find(|field| {
                lead.iter().any(|prefix| {
                    question
                        .split_once(&format!(" {prefix}"))
                        .is_some_and(|(_, tail)| {
                            field.iter().any(|t| {
                                let tail = ["annual ", "total ", "exact ", "maximum ", "minimum "]
                                    .iter()
                                    .find_map(|p| tail.strip_prefix(p))
                                    .unwrap_or(tail);
                                tail.starts_with(t)
                            })
                        })
                })
            })
        };
        // Incidental words in a process question describe its context.
        // They do not require a separate address, invoice, or other field.
        let leading = words(question).take(4).collect::<Vec<_>>().join(" ");
        let method = procedure
            || matches!(words(question).next(), Some("donde" | "where"))
            || leading.starts_with("de donde ")
            || leading.starts_with("con que ")
            || leading.starts_with("ante quien ");
        if method
            && amount.is_none()
            && (value.is_none()
                || matches!(value, Some(Value::Email))
                    && !any(
                        question,
                        &["direccion", "address", "contact", "envi", "send"],
                    ))
        {
            fields.clear();
            value = None;
        }
        let qualifiers = if compare {
            Vec::new()
        } else {
            // Require a qualifier only where it changes the requested
            // value. A minimum cannot support a maximum or vice versa.
            const QUALIFIERS: &[&[&str]] = &[
                &[
                    "minimo",
                    "minima",
                    "minimum",
                    "at least",
                    "como poco",
                    "al menos",
                    "no fewer",
                ],
                &[
                    "maximo",
                    "maxima",
                    "maximum",
                    "at most",
                    "como mucho",
                    "up to",
                    "tope",
                    "no more",
                    "no longer than",
                    "not exceed",
                    "como maximo",
                    "cannot exceed",
                    "upper bound",
                    "deepest",
                    "highest",
                    "longest",
                ],
                &["remote", "teletrabaj", "remot", "from home", "desde casa"],
                &[
                    "presencial",
                    "on site",
                    "on-site",
                    "onsite",
                    "in person",
                    "in-person",
                    "in the office",
                    "en la oficina",
                ],
                &["night shift", "night", "nocturn", "noche"],
                &["primavera", "spring"],
                &["verano", "summer"],
                &["otono", "autumn", "the fall"],
                &["invierno", "winter"],
                &[
                    "factur", "invoiced", "charged", "billed", "cobro", "cobraron", "charge",
                ],
                &[
                    "shallowest",
                    "least deep",
                    "menos profundo",
                    "menor profundidad",
                ],
                &["neto", "net", "neta"],
                &["gross", "bruto", "bruta"],
            ];
            let mut selected: Vec<_> = QUALIFIERS
                .iter()
                .copied()
                .filter(|u| contains_field(q, u))
                .collect();
            if money || matches!(value, Some(Value::Compensation)) {
                for period in [
                    &["mensual", "al mes", "monthly", "per month", "a month"][..],
                    &["anual", "al ano", "annual", "yearly", "per year", "a year"],
                    &["por hora", "hourly", "per hour", "an hour"],
                ] {
                    if contains_field(q, period) {
                        selected.push(period);
                    }
                }
            }
            if any(q, &["ahorr", "saving", "saved", "economiz"]) {
                selected.push(&[
                    "ahorr", "saving", "saved", "economiz", "cut", "reduc", "recort",
                ]);
            }
            if measure.is_some() || amount.is_some() || value.is_some() {
                add_activity_qualifiers(q, &mut selected);
            }
            selected
        };
        Self {
            scalar,
            price: money,
            day_of_month: !compare
                && contains_field(q, &["dia del mes", "day of the month", "day of each month"]),
            subset,
            value,
            qualifiers,
            fields,
            amount,
            start: any(
                q,
                &[
                    "incorpor", "start", "comienz", "inicio", "comenz", "iniciara", "joining",
                ],
            ),
            percentage: !compare
                && any(q, &["porcent", "percent"])
                && !any(
                    q,
                    &["ahorr", "saving", "increas", "reduc", "crecim", "cambio"],
                ),
            measure,
            date: !actor && any(q, &["fecha", "date"]) && !any(q, &["period", "rango", "range"]),
            contract_length: any(q, CONTRACT) && any(q, LENGTH),
        }
    }

    // A translated field must be searchable as well as validated.
    pub(super) fn expand(&self, terms: &mut super::ContextQuery) {
        for field in self.fields.iter().copied().chain(self.amount) {
            let mut words: Vec<String> = field
                .iter()
                .flat_map(|t| t.split([' ', '-']))
                .filter(|t| t.len() >= 3)
                .map(str::to_owned)
                .collect();
            if let Some((group, _)) = terms.terms.iter_mut().find(|(g, _)| {
                g.iter().any(|v| {
                    words
                        .iter()
                        .any(|w| term_matches(v, w) || term_matches(w, v))
                })
            }) {
                words.retain(|w| !group.contains(w));
                group.extend(words);
            } else if terms.terms.len() < 32 && !words.is_empty() {
                terms.terms.push((words, super::TOPIC_WEIGHT));
            }
        }
    }

    pub(super) fn requires_field(&self) -> bool {
        !self.fields.is_empty()
    }

    pub(super) fn mentions_field(&self, text: &str) -> bool {
        let lower = fold(text);
        self.fields
            .iter()
            .any(|f| contains_field(&lower, f) || f.contains(&"email") && lower.contains('@'))
    }

    pub(super) fn needs_value(&self) -> bool {
        self.value.is_some() || self.amount.is_some() || self.measure.is_some()
    }

    pub(super) fn has_unit(&self) -> bool {
        self.measure.is_some() || !self.qualifiers.is_empty()
    }

    // A unit on its own cannot identify the thing being measured.
    pub(super) fn unbound_value(&self) -> bool {
        self.value.is_some()
            && self.fields.is_empty()
            && self.amount.is_none()
            && !self.has_unit()
            && !self.contract_length
    }

    pub(super) fn metric(&self) -> bool {
        self.percentage || self.date
    }

    // When a count has no dictionary entry, verify its unit against
    // the noun directly following a real number in a translation.
    pub(super) fn translated_count(
        &self,
        s: &str,
        cache: &mut super::encoder::QueryVectors,
    ) -> bool {
        let Some(m) = &self.measure else {
            return false;
        };
        if m.context.is_some()
            || self.value.is_some()
            || self.amount.is_some()
            || self.subset
            || self.metric()
            || self.contract_length
            || !self.fields.is_empty()
            || self.price
            || m.units().is_some()
            || m.count_units().is_some()
        {
            return false;
        }
        let lower = fold(s);
        if !self.qualifiers.iter().all(|u| contains_field(&lower, u)) {
            return false;
        }
        let tokens: Vec<_> = words(&lower).collect();
        let mut phrases = Vec::new();
        for (i, w) in tokens.iter().enumerate() {
            if !count_token(w, false) || matches!(*w, "un" | "una" | "media") {
                continue;
            }
            let mut phrase = String::new();
            for noun in tokens[i + 1..].iter().take(3) {
                if value::time_unit(noun)
                    || number(noun)
                    || matches!(
                        *noun,
                        "de" | "del"
                            | "en"
                            | "of"
                            | "the"
                            | "in"
                            | "per"
                            | "por"
                            | "a"
                            | "to"
                            | "with"
                            | "para"
                            | "con"
                            | "and"
                            | "y"
                            | "euros"
                            | "euro"
                            | "dollars"
                            | "usd"
                            | "eur"
                            | "percent"
                            | "porcentaje"
                    )
                {
                    break;
                }
                if !phrase.is_empty() {
                    phrase.push(' ');
                }
                phrase.push_str(noun);
                phrases.push(phrase.clone());
            }
            if phrases.len() >= 6 {
                break;
            }
        }
        if phrases.is_empty() {
            return false;
        }
        let mut parts = vec!["objects", "objetos", "people", "personas"];
        parts.extend(phrases.iter().map(String::as_str));
        let Some(rows) = cache.scores(&[&m.unit], &parts) else {
            return false;
        };
        let base = rows[..4].iter().map(|r| r[0]).fold(0., f32::max);
        rows[4..].iter().any(|r| r[0] >= 0.79 && r[0] >= base)
    }

    pub(super) fn scalar(&self) -> bool {
        self.scalar
            && !self.price
            && self.fields.is_empty()
            && self.amount.is_none()
            && !self.contract_length
            && self.value.is_none()
    }
    pub(super) fn calendar(&self) -> bool {
        matches!(self.value, Some(Value::Date | Value::Weekday | Value::Time))
            && self.fields.is_empty()
            && !self.contract_length
    }
    pub(super) fn ordinary_measure(&self) -> bool {
        self.fields.is_empty()
            && self.amount.is_none()
            && !self.price
            && !self.contract_length
            && !self.subset
            && (self.measure.is_some()
                || matches!(
                    self.value,
                    Some(Value::Duration | Value::Time | Value::Frequency)
                )
                || self.percentage)
    }
    pub(super) fn typed_measure(&self) -> bool {
        self.measure
            .as_ref()
            .is_some_and(|m| m.units().is_some() || m.count_units().is_some())
    }
    pub(super) fn subject_needed(&self) -> bool {
        self.price || self.measure.is_some() || self.unbound_value()
    }
    pub(super) fn quantitative(&self) -> bool {
        self.scalar || self.needs_value() || self.metric() || self.contract_length
    }
    pub(super) fn constrained(&self) -> bool {
        self.date
            || self.scalar
            || self.subset
            || self.value.is_some()
            || self.amount.is_some()
            || self.percentage
            || self.contract_length
            || !self.fields.is_empty()
            || self.measure.is_some()
    }

    pub(super) fn supports(&self, passage: &str) -> bool {
        if !self.constrained() {
            return true;
        }
        // A line break in a scan is not a new field. Preserve sentence
        // punctuation, including decimals, while normalizing soft wraps.
        let text = fold(passage)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !self.qualifiers.iter().all(|u| contains_field(&text, u)) {
            return false;
        }
        if self.scalar
            && !clauses(&text).any(|s| {
                words(s).any(|w| count_token(w, false) && !matches!(w, "un" | "una" | "media"))
                    && (self.fields.is_empty() || self.fields.iter().any(|f| contains_field(s, f)))
                    && self.qualifiers.iter().all(|u| contains_field(s, u))
            })
        {
            return false;
        }
        if self.subset && !clauses(&text).any(partition) {
            return false;
        }
        if let Some(value) = self.value {
            let present = clauses(&text).any(|s| {
                self.qualifiers.iter().all(|u| contains_field(s, u))
                    && (self.fields.is_empty()
                        || self.fields.iter().any(|f| {
                            contains_field(s, f) || f.contains(&"email") && s.contains('@')
                        }))
                    && (!self.day_of_month || day_number(s))
                    && value.accepts(s)
                    && (!self.price || value::priced(s))
            });
            if !present {
                return false;
            }
        }
        if self.value.is_some()
            && self.fields.is_empty()
            && !self.date
            && self.amount.is_none()
            && !self.percentage
            && !self.contract_length
            && self.measure.is_none()
        {
            return true;
        }
        if let Some(field) = self.amount {
            let count = field.contains(&"capacity")
                || field.contains(&"headcount")
                || field.contains(&"copies");
            return clauses(&text).any(|s| {
                contains_field(s, field)
                    && self.qualifiers.iter().all(|u| contains_field(s, u))
                    && if count {
                        words(s).any(|w| number(w) && !matches!(w, "un" | "una" | "one" | "media"))
                            || any(
                                s,
                                &[
                                    "unknown",
                                    "unspecified",
                                    "undisclosed",
                                    "pending",
                                    "pendient",
                                    "desconocid",
                                    "ningun",
                                    "sin",
                                    "no",
                                    "not",
                                ],
                            )
                    } else {
                        Value::Compensation.accepts(s)
                    }
            });
        }
        if self.percentage {
            return text.split(['.', ';', '!', '?']).any(|s| {
                let digits = words(s)
                    .filter(|w| w.starts_with(|c: char| c.is_ascii_digit()))
                    .count();
                (digits >= 2
                    && [
                        " out of ", " de ", " of ", " sobre ", " entre ", " from ", " to ",
                    ]
                    .iter()
                    .any(|r| s.contains(r)))
                    || (digits >= 1
                        && (any(s, &["porcent", "percent"])
                            || s.contains('%')
                            || s.contains("por ciento")))
            });
        }
        if let Some(measure) = &self.measure {
            if !self.contract_length && !self.date {
                // Do not borrow the unit from a different benefit or schedule.
                // Keep abbreviations and decimal values inside their sentence.
                return clauses(&text).any(|s| {
                    (self.fields.is_empty() || self.fields.iter().any(|f| contains_field(s, f)))
                        && self.qualifiers.iter().all(|u| contains_field(s, u))
                        && measure.supports(s)
                });
            }
        }
        // "Date of X" needs a date tied to X; a date or X alone
        // elsewhere on the page is insufficient. Preserve explicit denials.
        if self.date && !self.fields.is_empty() {
            return text.split(['.', ';', '!', '?']).any(|s| {
                self.fields.iter().any(|f| contains_field(s, f))
                    && (has_date(s)
                        || any(
                            s,
                            &[
                                "unspecified",
                                "undisclosed",
                                "pending",
                                "pendient",
                                "desconocid",
                            ],
                        ))
            });
        }
        if (self.subset || self.scalar)
            && self.fields.is_empty()
            && self.value.is_none()
            && !self.date
            && !self.contract_length
        {
            return true;
        }
        // Keep supported parts of compound questions and explicit negatives.
        self.fields.iter().any(|field| {
            contains_field(&text, field) || (field.contains(&"email") && text.contains('@'))
        }) || (self.date
            && text.split(['.', ';', '!', '?']).any(|s| {
                has_date(s)
                    && !(self.start
                        && any(s, &["candidatur", "application", "deadline", "solicitud"])
                        && !any(s, &["fecha", "date"]))
                    && (!self.start
                        || any(
                            s,
                            &[
                                "incorpor", "start", "comienz", "inicio", "empiez", "comenz",
                                "joining", "begins", "iniciara", "commenc",
                            ],
                        ))
            }))
            || (self.contract_length
                && text.split(['.', ';', '!', '?']).any(|s| {
                    any(s, CONTRACT)
                        && (any(s, LENGTH)
                            || any(
                                s,
                                &[
                                    "indefinid",
                                    "temporal",
                                    "permanent",
                                    "temporary",
                                    "pending",
                                    "pendient",
                                    "tbd",
                                    "unspecified",
                                    "fijo",
                                    "renovable",
                                    "renewable",
                                ],
                            )
                            || has_date(s))
                }))
    }
}

// Preserve decimals, e-mail addresses and thousands separators.
pub(super) fn clauses(text: &str) -> impl Iterator<Item = &str> {
    text.split(". ")
        .flat_map(|s| s.split(".\n"))
        .flat_map(|s| s.split([';', '!', '?']))
}

fn partition(s: &str) -> bool {
    let count = |v: &str| words(v).any(|w| count_token(w, false) && !matches!(w, "un" | "una"));
    [
        " of the ",
        " out of ",
        " de los ",
        " de las ",
        " among ",
        " including ",
        " incluidos ",
        " incluidas ",
        " incluyendo ",
    ]
    .iter()
    .any(|sep| s.split_once(sep).is_some_and(|(a, b)| count(a) && count(b)))
}
fn day_number(s: &str) -> bool {
    let mut prior = "";
    for token in words(s) {
        if matches!(token.parse::<u8>(), Ok(1..=31))
            && (matches!(prior, "dia" | "on" | "el" | "day") || has_date(s))
        {
            return true;
        }
        prior = token;
    }
    false
}
fn has_date(text: &str) -> bool {
    if any(
        text,
        &[
            "enero",
            "febrer",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiem",
            "octubr",
            "noviem",
            "diciem",
            "january",
            "february",
            "march",
            "april",
            "june",
            "july",
            "august",
            "september",
            "october",
            "november",
            "december",
            "tomorrow",
            "manana",
            "tbd",
        ],
    ) || text.contains("in may")
        || text.contains("next week")
        || text.contains("semana que viene")
    {
        return true;
    }
    text.split_whitespace().any(|token| {
        let digits = token.trim_matches(|c: char| !c.is_ascii_digit());
        let parts: Vec<_> = digits.split(['-', '/']).collect();
        (parts.len() == 3
            || (parts.len() == 2 && (digits.contains('/') || parts.iter().any(|n| n.len() == 4))))
            && parts
                .iter()
                .all(|n| !n.is_empty() && n.len() <= 4 && n.chars().all(|c| c.is_ascii_digit()))
            && parts
                .iter()
                .any(|n| n.len() <= 2 && matches!(n.parse::<u8>(), Ok(1..=12)))
    }) || text
        .split_once("may ")
        .is_some_and(|(_, tail)| tail.starts_with(|c: char| c.is_ascii_digit()))
}

// Keep a value bound to its unit. A year, page number or time elsewhere
// in the paragraph is not a head count. Comparative questions can ask
// the model to compute a difference from different units, so only gate
// direct lookups here.
struct Measure {
    unit: String,
    exact: bool,
    context: Option<&'static [&'static str]>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '%')
        .filter(|w| !w.is_empty())
}

pub(super) fn number(word: &str) -> bool {
    const NUMBERS: &str = "doscientos doscientas trescientos trescientas cuatrocientos cuatrocientas quinientos quinientas seiscientos seiscientas setecientos setecientas ochocientos ochocientas novecientos novecientas ciento docena zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety dozen hundred thousand half cero un una dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa cien mil media ningun ninguna none";
    word.starts_with(|c: char| c.is_ascii_digit())
        || word.starts_with("veinti")
        || word.starts_with("dieci")
        || NUMBERS.split_ascii_whitespace().any(|n| n == word)
}

// Do not treat a reference code or a year in a heading as a count.
fn count_token(token: &str, adjacent: bool) -> bool {
    number(token)
        && (!token.starts_with(|c: char| c.is_ascii_digit())
            || token.chars().all(|c| c.is_ascii_digit())
                && (adjacent || !matches!(token.parse::<u16>(), Ok(1900..=2100))))
}

impl Measure {
    fn requested(q: &str) -> Option<Self> {
        let terms: Vec<_> = words(q).collect();
        // An explicitly requested scale belongs to the answer, even
        // without "how many". Do not infer it from a nearby date.
        let scale = terms.windows(2).find_map(|pair| match pair {
            ["en" | "in", unit @ ("dias" | "horas" | "minutos" | "semanas" | "meses" | "anos"
            | "days" | "hours" | "minutes" | "weeks" | "months" | "years")] if
                any(q, &["duracion","duration","cuanto","long","length","plazo","tiempo"]) => Some(*unit),
            ["en" | "in" | "de" | "of", unit @ ("palabras" | "words" | "lines" | "lineas"
            | "characters" | "caracteres" | "paginas" | "pages")] if
                any(q, &["limite","limit","length","extension","number","numero","maxim","minim"]) => Some(*unit),
            _=>None,
        });
        let noun = terms
            .iter()
            .position(|t| matches!(*t, "cuantas" | "cuantos" | "many"))
            .and_then(|i| {
                // In "how many paid vacation days", days is the unit.
                // Keep the modifier as a separate field or qualifier.
                let following = &terms[i + 1..];
                if let Some(unit) = following
                    .iter()
                    .take(4)
                    .copied()
                    .take_while(|w| {
                        !matches!(
                            *w,
                            "in" | "en"
                                | "of"
                                | "de"
                                | "per"
                                | "por"
                                | "a"
                                | "for"
                                | "are"
                                | "is"
                                | "do"
                                | "did"
                        )
                    })
                    .find(|w| {
                        matches!(
                            *w,
                            "hours"
                                | "days"
                                | "weeks"
                                | "months"
                                | "years"
                                | "minutes"
                                | "seconds"
                                | "horas"
                                | "dias"
                                | "semanas"
                                | "meses"
                                | "anos"
                                | "minutos"
                                | "segundos"
                        )
                    })
                {
                    return Some(unit);
                }
                following
                    .iter()
                    .take(3)
                    .copied()
                    .take_while(|t| {
                        !matches!(
                            *t,
                            "of" | "de"
                                | "to"
                                | "for"
                                | "per"
                                | "por"
                                | "are"
                                | "is"
                                | "do"
                                | "does"
                                | "did"
                                | "were"
                                | "was"
                                | "en"
                                | "in"
                        )
                    })
                    .find(|t| {
                        matches!(
                            *t,
                            "copies"
                                | "reports"
                                | "articles"
                                | "sessions"
                                | "meetings"
                                | "teams"
                                | "pages"
                                | "projects"
                                | "documents"
                                | "events"
                                | "members"
                                | "participants"
                                | "sites"
                                | "employees"
                                | "courses"
                                | "workshops"
                        )
                    })
                    .or_else(|| {
                        following.iter().copied().find(|t| {
                            !matches!(
                                *t,
                                "working"
                                    | "business"
                                    | "full"
                                    | "total"
                                    | "different"
                                    | "distinct"
                                    | "separate"
                                    | "exactly"
                                    | "distintos"
                                    | "distintas"
                                    | "diferentes"
                            )
                        })
                    })
            })
            .or(scale)
            .or_else(|| {
                // In "number of printed pages" the first plural before
                // the verb or preposition is usually the unit.
                let at = terms
                    .windows(2)
                    .position(|p| matches!(p, ["number", "of"] | ["numero", "de"]))?;
                terms[at + 2..]
                    .iter()
                    .take(3)
                    .copied()
                    .take_while(|w| {
                        !matches!(
                            *w,
                            "of" | "de"
                                | "to"
                                | "for"
                                | "per"
                                | "por"
                                | "are"
                                | "is"
                                | "do"
                                | "does"
                                | "did"
                                | "were"
                                | "was"
                                | "en"
                                | "in"
                        )
                    })
                    .find(|w| w.len() > 3 && w.ends_with('s'))
            })?;
        // In "how many of the rooms are accessible?" a room total
        // does not establish a count for the requested subset.
        let noun = if matches!(noun, "of" | "de") {
            let at = terms
                .iter()
                .position(|t| matches!(*t, "son" | "eran" | "fueron" | "are" | "were"))?;
            *terms.get(at + 1)?
        } else {
            noun
        };
        if any(
            q,
            &[
                "mas", "menos", "more", "fewer", "left", "quedan", "faltan", "porcent", "percent",
                "than",
            ],
        ) || matches!(noun, "times" | "veces" | "of" | "de" | "other")
        {
            return None;
        }
        let subjects: &[&'static [&'static str]] = &[
            &["entrevist", "interview"],
            &["taller", "workshop"],
            &["curso", "course"],
            &["ensayo", "rehears", "practice", "practic"],
            &["decisi", "resoluc"],
        ];
        let context = if any(
            noun,
            &[
                "hora", "hour", "minut", "segund", "second", "day", "days", "dias", "seman", "week",
            ],
        ) {
            // The interview may be the source of a question about a
            // different activity. Prefer the one attached to the measure.
            let field = terms
                .iter()
                .position(|t| matches!(*t, "cuantas" | "cuantos" | "many"))
                .map(|i| terms[i + 1..].join(" "))
                .unwrap_or_default();
            subjects
                .iter()
                .copied()
                .find(|group| any(&field, group))
                .or_else(|| subjects.iter().copied().find(|group| any(q, group)))
        } else {
            None
        };
        Some(Self {
            unit: noun.to_owned(),
            exact: any(q, &["exact"]),
            context,
        })
    }

    fn family(&self) -> Option<&'static [&'static str]> {
        CONCEPTS
            .iter()
            .copied()
            .find(|group| group.iter().any(|t| term_matches(&self.unit, t)))
    }
    fn units(&self) -> Option<&'static [&'static str]> {
        [
            &["minuto", "minut", "mins", "min"][..],
            &["palabra", "word"],
            &["hora", "hour", "hr", "hrs"],
            &["jornada", "day", "dias", "dia"],
            &["linea", "line", "row", "track"],
            &["tonelad", "tonnes", "tons"],
            &["hectarea", "hectare"],
            &["campana", "campaign", "survey"],
            &["character", "caracter"],
            &["registro", "record", "entry", "entries"],
            &["pagina", "page"],
            &["tarea", "task"],
            &["documento", "document"],
            &["archivo", "file"],
            &["miembro", "integrante", "member", "colleague"],
            &["mensaje", "message"],
            &["formulari", "form"],
            &["visita", "salida", "visit"],
            &["kilometr", "kilomet", "km"],
            &["metro", "metre", "meter"],
            &["kilogram", "kilo", "kg"],
            &["ejemplar", "copia", "copies", "copy"],
            &["etiquet", "label"],
            &["guide", "guia"],
            &["informe", "report"],
            &["articul", "article"],
            &["project", "proyecto"],
            &["second", "segundo", "secs"],
            &["anos", "ano", "year", "yrs"],
            &["mes", "meses", "month"],
            &["semana", "week"],
            &["people", "personas", "asistentes", "attendees"],
            &["trabajador", "emplead", "employee", "workers", "staff"],
            &["cliente", "client", "customer"],
            &["usuario", "user"],
            &["euro", "euros", "eur"],
            &["dolares", "dollars", "usd"],
            &["libra", "pounds", "gbp"],
        ]
        .into_iter()
        .find(|u| any(&self.unit, u))
    }
    fn count_units(&self) -> Option<[&'static str; 4]> {
        // A plural question may have a singular answer in either language.
        // Match whole nouns so e.g. a count of teammates cannot count teams.
        [
            ["equipo", "equipos", "team", "teams"],
            ["sede", "sedes", "site", "sites"],
            ["miembro", "miembros", "member", "members"],
            ["curso", "cursos", "course", "courses"],
            ["taller", "talleres", "workshop", "workshops"],
            [
                "participante",
                "participantes",
                "participant",
                "participants",
            ],
            ["sesion", "sesiones", "session", "sessions"],
            ["reunion", "reuniones", "meeting", "meetings"],
            ["entrega", "entregas", "delivery", "deliveries"],
            ["registro", "registros", "record", "records"],
            ["evento", "eventos", "event", "events"],
            ["documento", "documentos", "document", "documents"],
        ]
        .into_iter()
        .find(|group| group.contains(&self.unit.as_str()))
    }
    fn supports(&self, text: &str) -> bool {
        let family = self.family();
        let units = self.units();
        let count_units = self.count_units();
        let matches_unit = |w: &str| {
            if let Some(group) = &count_units {
                return group.contains(&w);
            }
            if let Some(units) = units {
                return any(w, units);
            }
            w == self.unit
                || w.len() >= 4
                    && (self.unit.strip_suffix('s') == Some(w)
                        || self.unit.strip_suffix("es") == Some(w)
                        || w.strip_suffix('s') == Some(&self.unit))
                || family.is_some_and(|group| group.iter().any(|t| term_matches(w, t)))
        };
        clauses(text).any(|s| {
            if self.context.is_some_and(|ctx| !any(s, ctx)) {
                return false;
            }
            let tokens: Vec<_> = words(s).collect();
            tokens.iter().enumerate().any(|(i, w)| {
                matches_unit(w)
                    && (tokens[..i]
                        .iter()
                        .rev()
                        .take(3)
                        .take_while(|t| {
                            // A count before a possessive phrase belongs to
                            // the other noun ("tres integrantes del equipo").
                            let boundary = count_units.is_some()
                                && matches!(**t, "de" | "del" | "por" | "of" | "per" | "in" | "en");
                            !(boundary
                                || value::time_unit(t)
                                || any(
                                    t,
                                    &["eur", "euro", "dollar", "dolar", "porcent", "percent"],
                                ))
                        })
                        .enumerate()
                        .any(|(offset, t)| {
                            count_token(t, offset == 0)
                                && (!matches!(*t, "un" | "una")
                                    || (!self.exact && tokens[i - 1] == *t))
                        })
                        || tokens.get(i + 1).is_some_and(|t| count_token(t, false))
                        || tokens.get(i + 1).is_some_and(|t| {
                            matches!(
                                *t,
                                "son"
                                    | "fueron"
                                    | "eran"
                                    | "is"
                                    | "are"
                                    | "were"
                                    | "was"
                                    | "totaled"
                                    | "sumaron"
                            )
                        }) && tokens.get(i + 2).is_some_and(|t| count_token(t, false))
                        || any(
                            s,
                            &[
                                "unknown",
                                "unspecified",
                                "pending",
                                "tbd",
                                "pendiente",
                                "desconocid",
                                "indefinid",
                                "undisclosed",
                            ],
                        ))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{fold, Facts};

    fn accepts(q: &str, passage: &str) -> bool {
        let facts = Facts::new(&fold(q), false);
        assert!(facts.constrained(), "{q}");
        facts.supports(passage)
    }

    #[test]
    fn interview_weekday_requires_a_day_name() {
        let q = "¿Qué día de la semana cierra la oficina?";
        assert!(!accepts(q, "La oficina cerró en agosto de 2024."));
        assert!(accepts(q, "The office closes on Monday."));
        assert!(accepts(
            "What weekday is the shift?",
            "El turno es el lunes."
        ));
    }

    #[test]
    fn interview_embedded_quantity_allows_an_explanation() {
        let q = Facts::new(&fold("¿Cómo calculaste cuántos turnos ofrecer?"), false);
        assert!(q.supports("Primero estimé la demanda con el historial."));
        assert!(!accepts("¿Cuántos turnos ofreciste?", "Estimé la demanda."));
    }

    #[test]
    fn interview_values_bind_scale_and_pay_period() {
        let q = "¿Cuánto duró la fase en semanas?";
        assert!(!accepts(q, "La fase duró 4 horas."));
        assert!(accepts(q, "La fase duró 3 semanas."));
        let q = "What was the number of printed pages?";
        assert!(!accepts(q, "We printed 21 copies."));
        assert!(accepts(q, "We printed 21 pages."));
        let q = "What is the monthly salary?";
        assert!(!accepts(q, "The annual salary is 36000 euros."));
        assert!(accepts(q, "The monthly salary is 3000 euros."));
    }

    #[test]
    fn interview_a_decimal_measure_stays_with_its_activity() {
        let measure = super::Measure::requested("how many hours was the workshop").unwrap();
        assert!(measure.supports("the workshop lasted 1.5 hours"));
        assert!(!measure.supports("the workshop closed. the next meeting lasted 1.5 hours"));
    }
    #[test]
    fn interview_measure_uses_activity_not_document_label() {
        let measure = super::Measure::requested(
            "according to the interview notes how many hours did the workshop last",
        )
        .unwrap();
        assert!(measure.supports("the workshop lasted 3 hours"));
        assert!(!measure.supports("the interview lasted 3 hours"));
    }

    #[test]
    fn interview_counts_do_not_cross_unit_boundaries() {
        let q = "How many clients were enrolled?";
        assert!(!accepts(q, "In 2023 we enrolled clients."));
        assert!(!accepts(q, "We spent 45 hours enrolling clients."));
        assert!(accepts(q, "The team enrolled 2000 clients."));
        assert!(accepts(q, "Captamos 19 clientes nuevos."));
    }

    #[test]
    fn interview_time_of_day_and_elapsed_time_have_distinct_units() {
        let at = "What time does the event start?";
        assert!(accepts(at, "Doors open at 9:30am."));
        assert!(accepts(at, "La actividad empieza a las 09:30h."));
        assert!(!accepts(at, "Doors open at 19:45 PM."));
        assert!(!accepts(at, "Doors open at 9:78am."));

        let clock = "¿A qué hora comienza la actividad?";
        let length = "How long is the activity?";
        assert!(accepts(clock, "The activity starts at 2 pm."));
        assert!(accepts(clock, "Empieza a las 18:30."));
        assert!(!accepts(clock, "La actividad dura 2 horas."));
        assert!(accepts(length, "La actividad dura 2 horas."));
        assert!(!accepts(length, "The activity starts at 2 pm."));
        assert!(!accepts(length, "10 participants were present."));
    }

    #[test]
    fn interview_monetary_amounts_exclude_staffing_and_hours() {
        let budget = "¿Cuál es el presupuesto?";
        assert!(!accepts(budget, "Budget for 3,200 employees."));
        assert!(accepts(budget, "Annual budget of 12500."));
        let salary = "What is the salary?";
        assert!(!accepts(salary, "Salary review after 12 working days."));
        assert!(!accepts(salary, "Salario según convenio para 37,5 horas."));
        assert!(accepts(salary, "Salario de 29.500,00 euros."));
        assert!(accepts(salary, "Salary 41000 for 32 working hours."));
        assert!(accepts(salary, "Base salary 3400 monthly."));
    }

    #[test]
    fn interview_restricts_measurements_to_the_qualified_clause() {
        let count = "How many employees joined in summer?";
        assert!(!accepts(
            count,
            "Verano sin contrataciones; en invierno se sumaron 14 empleados."
        ));
        assert!(accepts(count, "En verano se sumaron 14 empleados."));
        let years = "How many years of experience does the supervisor role require?";
        assert!(accepts(years, "Se exigen cinco años de experiencia."));
    }

    #[test]
    fn interview_retrieval_distinguishes_people_from_sessions() {
        let count = super::Measure::requested("how many sessions did the project include").unwrap();
        assert!(count.supports("organizamos 12 sesiones"));
        assert!(!count.supports("organizamos sesiones. asistieron 12 participantes"));
        assert!(!count.supports("12 horas de sesiones"));
    }
    #[test]
    fn interview_retrieval_counts_singular_answers_in_both_languages() {
        let count = super::Measure::requested("cuantos talleres hubo").unwrap();
        assert!(count.supports("there was 1 workshop"));
        assert!(count.supports("hubo 1 taller"));
        let teams = super::Measure::requested("how many teams attended").unwrap();
        assert!(teams.supports("1 team"));
        assert!(teams.supports("1 equipo"));
        assert!(!teams.supports("3 teammates"));
        assert!(!teams.supports("3 integrantes del equipo"));
        assert!(!teams.supports("3 members per team"));
    }

    #[test]
    fn interview_context_and_partial_words_do_not_imply_a_calendar_request() {
        for input in [
            "Cuando abrimos la sede, ¿cómo elegimos al equipo?",
            "¿Qué anotaciones guardaba el parte?",
        ] {
            let facts = Facts::new(&fold(input), false);
            assert!(!facts.metric() && !facts.needs_value(), "{input}");
        }
        assert!(!accepts(
            "¿En qué año abrió la sede?",
            "La sede funciona desde hace seis meses."
        ));
    }
    #[test]
    fn interview_a_charge_and_a_measurement_require_their_own_units() {
        assert!(!accepts(
            "¿Cuánto costó el alquiler?",
            "El alquiler duró 14 días."
        ));
        assert!(!accepts(
            "What is the maximum distance?",
            "The distance was measured on site. We used 12 vehicles."
        ));
        assert!(accepts(
            "What is the maximum distance?",
            "La distancia máxima es de 14 km."
        ));
    }
    #[test]
    fn interview_attribute_does_not_follow_from_a_similar_object() {
        assert!(!accepts(
            "What brand of headphones was ordered?",
            "We ordered ten headphones."
        ));
        assert!(accepts(
            "What brand of headphones was ordered?",
            "Los auriculares eran de la marca Vento."
        ));
    }
    #[test]
    fn interview_total_does_not_identify_a_subset() {
        assert!(!accepts(
            "¿Cuántos de los equipos viajaron?",
            "Los 15 equipos se reunieron."
        ));
        assert!(accepts(
            "¿Cuántos de los equipos viajaron?",
            "Viajaron 7 de los 15 equipos."
        ));
    }

    #[test]
    fn interview_measurement_does_not_convert_a_foreign_date_to_a_count() {
        assert!(!accepts(
            "¿Cuántas páginas revisaron?",
            "The review was in 2024. The pages are available."
        ));
        assert!(accepts(
            "¿Cuántas páginas revisaron?",
            "I checked thirty pages."
        ));
        assert!(accepts(
            "How many weeks did the contract last?",
            "El contrato tuvo una duración de tres semanas."
        ));
        assert!(!accepts(
            "How many documents were reviewed?",
            "We stored the documents for 4 months."
        ));
    }
    #[test]
    fn interview_periodic_and_elapsed_time_are_different() {
        assert!(!accepts(
            "How often do the teams meet?",
            "The meeting took twenty minutes."
        ));
        assert!(accepts(
            "How often do the teams meet?",
            "El equipo se reúne cada dos semanas."
        ));
        assert!(accepts(
            "¿Cuánto tiempo duró el ensayo?",
            "The rehearsal took half an hour."
        ));
    }
}
