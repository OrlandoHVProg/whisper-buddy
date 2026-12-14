use super::{any, contains_field, has_date, number, words};

// Match units, not payment frequencies such as "hourly" and "monthly".
pub(super) fn time_unit(token: &str) -> bool {
    let singular = token.strip_suffix('s').unwrap_or(token);
    matches!(
        singular,
        "minute"
            | "minuto"
            | "hour"
            | "hora"
            | "second"
            | "segundo"
            | "min"
            | "hr"
            | "day"
            | "dia"
            | "semana"
            | "week"
            | "month"
            | "year"
            | "ano"
    ) || matches!(token, "mes" | "meses")
}

// A field label on a form or a number elsewhere on the page is not
// evidence of a concrete value. Keep explicit denials and pending values.
#[derive(Clone, Copy)]
pub(super) enum Value {
    Compensation,
    Email,
    Phone,
    Identifier,
    Rate,
    Time,
    Duration,
    Frequency,
    Weekday,
    Date,
}

impl Value {
    pub(super) fn requested(q: &str) -> Option<Self> {
        let has = |items: &[&str]| contains_field(q, items);
        if has(&[
            "cada cuanto",
            "con que frecuencia",
            "how often",
            "how frequently",
            "at what intervals",
        ]) {
            return Some(Self::Frequency);
        }
        if has(&[
            "weekday",
            "dia de la semana",
            "dia semanal",
            "day of the week",
        ]) {
            return Some(Self::Weekday);
        }
        if has(&[
            "fecha",
            "date",
            "que ano",
            "which year",
            "what year",
            "what month",
            "que mes",
            "what day",
            "which day",
            "que dia",
        ]) || matches!(words(q).next(), Some("when" | "cuando"))
        {
            return Some(Self::Date);
        }
        if has(&[
            "que hora",
            "what time",
            "start time",
            "hora de",
            "hora exacta",
            "a que hora",
        ]) {
            return Some(Self::Time);
        }
        if has(&[
            "how long",
            "cuanto dura",
            "cuanto duro",
            "cuanto tiempo",
            "how much time",
            "duration",
            "duracion",
            "cuanto tardo",
            "cuanto duraba",
            "cuanto durara",
            "cuanto duraron",
            "cuanto duraban",
            "que duracion",
            "cuanto tardaste",
            "cuanto tardaron",
            "cuanto tarde",
        ]) && !has(super::CONTRACT)
            && !has(&[
                "en que momento",
                "at what point",
                "como se mide",
                "how is",
                "como se calcula",
            ])
        {
            return Some(Self::Duration);
        }
        if has(&["e-mail", "correo", "email"]) {
            return Some(Self::Email);
        }
        if has(&[
            "phone number",
            "telephone number",
            "numero de telefono",
            "telefono de",
            "contact phone",
            "phone at",
        ]) {
            return Some(Self::Phone);
        }
        if has(&[
            "codigo",
            "identifier",
            "identificador",
            "id",
            "serial number",
            "numero de registro",
            "registration number",
            "numero de serie",
            "verification code",
            "reference code",
            "product code",
            "numero de credencial",
            "numero de licencia",
            "license number",
        ]) && !has(&[
            "source code",
            "codigo fuente",
            "code review",
            "revision de codigo",
            "code of",
            "codigo de conducta",
        ]) {
            return Some(Self::Identifier);
        }
        if super::asks_for_money(q)
            || has(&[
                "salari",
                "salary",
                "sueldo",
                "wage",
                "remunera",
                "stipend",
                "retribu",
                "paga",
                "pay range",
                "monthly pay",
                "annual pay",
                "hourly pay",
                "base pay",
                "pay per",
                "pay rate",
                "compensation",
                "compensacion",
                "incentiv",
                "bonus",
                "bono",
                "importe",
                "cuantia",
                "precio",
                "tarifa",
                "fee",
            ])
        {
            return Some(Self::Compensation);
        }
        if (has(&["rate", "cuota", "tarifa"])
            && has(&["pay", "paid", "charge", "wage", "paga", "cobr"]))
            || has(&["how much does", "how much did", "cuanto cuesta"])
                && has(&["cost", "price", "pagar", "cuesta"])
        {
            return Some(Self::Compensation);
        }
        if has(&["porcent", "percent", "por ciento", "rate of", "ratio of"]) {
            return Some(Self::Rate);
        }
        None
    }

    pub(super) fn accepts(self, s: &str) -> bool {
        if any(
            s,
            &[
                "unknown",
                "unspecified",
                "undisclosed",
                "pending",
                "pendient",
                "desconocid",
                "negotiab",
                "negociab",
                "tbd",
                "ningun",
                "none",
            ],
        ) || [
            "not offered",
            "does not offer",
            "does not include",
            "no ofrece",
            "no incluye",
            "no se ofrece",
            "not provided",
            "no consta",
            "not disclosed",
            "not specified",
            "no se indica",
            "no hay",
            "unpaid",
            "sin remuneracion",
            "no bonus",
            "no se ha",
            "no se han",
            "todavia no",
            "aun no",
            "not yet",
            "not assigned",
            "not been assigned",
            "not available",
            "not applicable",
            "no disponible",
            "no aplica",
        ]
        .iter()
        .any(|v| s.contains(v))
        {
            return true;
        }
        let digits = s.chars().filter(char::is_ascii_digit).count();
        let year = |w: &str| w.len() == 4 && matches!(w.parse::<u16>(), Ok(1900..=2100));
        match self {
            Self::Email => s.contains('@'),
            Self::Phone => digits >= 7,
            Self::Identifier => {
                // An isolated count does not identify a document.
                // Accept an explicit label or an alphanumeric reference.
                let label = contains_field(
                    s,
                    &[
                        "code",
                        "codigo",
                        "identifier",
                        "identificador",
                        "id",
                        "serial",
                        "serie",
                        "number",
                        "numero",
                        "reference",
                        "referencia",
                        "registration",
                        "registro",
                        "licencia",
                        "license",
                        "licence",
                    ],
                );
                s.split_whitespace().any(|token| {
                    let part = token.trim_matches(|c: char| !c.is_alphanumeric());
                    part.len() >= 2
                        && !year(part)
                        && part.chars().any(|c| c.is_ascii_digit())
                        && (label || part.chars().any(char::is_alphabetic))
                })
            }
            Self::Compensation => monetary_value(s),
            Self::Rate => {
                (s.contains('%') || any(s, &["percent", "porcent"])) && digits > 0
                    || (words(s).filter(|w| number(w) && !year(w)).count() >= 2
                        && (s.contains('/')
                            || s.contains(':')
                            || any(s, &["of", "de", "among", "entre", "ratio", "total"])))
            }
            Self::Date => has_date(s) || words(s).any(year) || Self::Weekday.accepts(s),
            Self::Weekday => any(
                s,
                &[
                    "lunes",
                    "martes",
                    "miercoles",
                    "jueves",
                    "viernes",
                    "sabado",
                    "domingo",
                    "monday",
                    "tuesday",
                    "wednesday",
                    "thursday",
                    "friday",
                    "saturday",
                    "sunday",
                ],
            ),
            Self::Time => {
                let mut words = s
                    .split_whitespace()
                    .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
                    .peekable();
                let mut previous = "";
                while let Some(t) = words.next() {
                    let suffixes = ["am", "pm", "a.m", "p.m", "h", "oclock"];
                    let attached = suffixes
                        .iter()
                        .find(|suffix| t.ends_with(**suffix))
                        .copied();
                    let suffix =
                        attached.or_else(|| words.peek().copied().filter(|w| suffixes.contains(w)));
                    let clock = attached.and_then(|end| t.strip_suffix(end)).unwrap_or(t);
                    let (hour, minute) = clock
                        .split_once(':')
                        .map_or((clock, None), |(h, m)| (h, Some(m)));
                    let range = if matches!(suffix, Some("am" | "pm" | "a.m" | "p.m")) {
                        1..=12
                    } else {
                        0..=23
                    };
                    if matches!(t, "noon" | "midnight" | "mediodia" | "medianoche")
                        || (minute.is_some()
                            || suffix.is_some()
                            || matches!(previous, "at" | "las"))
                            && hour.parse::<u8>().is_ok_and(|h| range.contains(&h))
                            && minute.is_none_or(|m| {
                                m.len() == 2 && matches!(m.parse::<u8>(), Ok(0..=59))
                            })
                    {
                        return true;
                    }
                    previous = t;
                }
                false
            }
            Self::Frequency => {
                let periodic = [
                    "diari",
                    "semanal",
                    "mensual",
                    "trimestral",
                    "anual",
                    "quincenal",
                    "daily",
                    "weekly",
                    "monthly",
                    "quarterly",
                    "annually",
                    "yearly",
                    "fortnightly",
                ];
                any(s, &periodic)
                    || (any(
                        s,
                        &[
                            "cada", "every", "once", "twice", "veces", "times", "per", "por",
                        ],
                    ) && words(s).any(time_unit))
            }
            Self::Duration => {
                if contains_field(
                    s,
                    &[
                        "half an hour",
                        "half a day",
                        "media hora",
                        "medio dia",
                        "a quarter of an hour",
                        "un cuarto de hora",
                    ],
                ) {
                    return true;
                }
                let mut tokens = words(s);
                let mut previous = tokens.next().unwrap_or_default();
                tokens.any(|t| {
                    let duration = number(previous)
                        && (time_unit(t)
                            || matches!(
                                t,
                                "mornings"
                                    | "afternoons"
                                    | "evenings"
                                    | "nights"
                                    | "noches"
                                    | "mananas"
                                    | "tardes"
                                    | "jornadas"
                            ));
                    previous = t;
                    duration
                })
            }
        }
    }
}

// A figure beside a non-monetary unit is not a salary. Plain amounts in
// salary rows and explicit zeroes remain valid, with or without a symbol.
pub(super) fn priced(s: &str) -> bool {
    if s.contains(['€', '$', '£'])
        || any(
            s,
            &[
                "eur",
                "euro",
                "dollar",
                "dolar",
                "usd",
                "gbp",
                "libra",
                "peso",
                "mxn",
                "chf",
                "free",
                "gratis",
                "unknown",
                "undisclosed",
                "pending",
                "pendient",
                "negociab",
                "negotiab",
                "unpaid",
            ],
        )
    {
        return true;
    }
    let tokens: Vec<_> = words(s).collect();
    tokens.iter().enumerate().any(|(i, w)| {
        w.chars().next().is_some_and(|c| c.is_ascii_digit())
            && (i > 0 && any(tokens[i - 1], super::TRANSACTIONS)
                || i > 1
                    && matches!(tokens[i - 1], "of" | "de" | "was" | "is" | "es" | "fue")
                    && any(tokens[i - 2], super::TRANSACTIONS))
            && (i + 1 == tokens.len()
                || matches!(
                    tokens[i + 1],
                    "a" | "per"
                        | "por"
                        | "al"
                        | "for"
                        | "para"
                        | "each"
                        | "cada"
                        | "and"
                        | "y"
                        | "net"
                        | "gross"
                        | "neto"
                        | "bruto"
                        | "en"
                        | "in"
                ))
    })
}

fn monetary_value(s: &str) -> bool {
    // Keep thousands and decimals together so both share the same unit.
    let parts: Vec<_> = s
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '%'))
        .filter(|w| !w.is_empty())
        .collect();
    let currency = |word: &str| {
        any(
            word,
            &[
                "eur", "euro", "usd", "dollar", "dolar", "gbp", "pound", "libra", "peso", "chf",
                "mxn",
            ],
        )
    };
    parts.iter().enumerate().any(|(i, w)| {
        if !number(w) || w.contains(['/', ':']) {
            return false;
        }
        let next = parts[i + 1..]
            .iter()
            .copied()
            .find(|t| {
                !matches!(
                    *t,
                    "working" | "business" | "calendar" | "paid" | "laborables" | "de"
                )
            })
            .unwrap_or_default();
        let prev = parts.get(i.wrapping_sub(1)).copied().unwrap_or_default();
        if currency(next) || currency(prev) {
            return true;
        }
        if matches!(*w, "un" | "una" | "one" | "media") {
            return false;
        }
        let suffix = w.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ',' | '.'));
        if matches!(
            suffix,
            "h" | "hr" | "hrs" | "min" | "mins" | "s" | "am" | "pm"
        ) {
            return false;
        }
        if time_unit(next)
            || any(
                next,
                &[
                    "people",
                    "person",
                    "employee",
                    "empleado",
                    "trabajador",
                    "project",
                    "proyecto",
                    "times",
                    "veces",
                    "participant",
                    "session",
                    "sesion",
                    "course",
                    "curso",
                    "entreg",
                    "copies",
                    "ejemplar",
                    "page",
                    "pagina",
                    "sites",
                    "client",
                    "cliente",
                ],
            )
        {
            return false;
        }
        !matches!(w.parse::<u16>(), Ok(1900..=2100)) || s.contains(['€', '$', '£'])
    })
}

#[cfg(test)]
mod id_tests {
    use super::Value;

    #[test]
    fn interview_a_quantity_is_not_a_reference_number() {
        assert!(!Value::Identifier.accepts("the archive held 32 volumes"));
        assert!(Value::Identifier.accepts("archive entry st-240"));
        assert!(Value::Identifier.accepts("numero de referencia 512"));
    }
}
