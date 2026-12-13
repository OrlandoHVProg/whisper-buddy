use super::{any, contains_field, has_date, number, words};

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
    Date,
}

impl Value {
    pub(super) fn requested(q: &str) -> Option<Self> {
        let has = |items: &[&str]| contains_field(q, items);
        if has(&[
            "fecha",
            "date",
            "que ano",
            "which year",
            "what year",
            "what month",
            "que mes",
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
                "sueldo",
            ])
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
                words(s).any(|w| w.chars().any(|c| c.is_ascii_digit()) && !year(w) && w.len() >= 2)
            }
            Self::Compensation => {
                // A currency sign or percentage placeholder on a form
                // is not a value. A concrete zero is valid.
                words(s)
                    .any(|w| !year(w) && number(w) && !matches!(w, "one" | "un" | "una" | "media"))
            }
            Self::Rate => {
                s.contains('%') && digits > 0
                    || any(s, &["percent", "porcent"]) && digits > 0
                    || words(s).filter(|w| number(w) && !year(w)).count() >= 2
            }
            Self::Date => {
                has_date(s)
                    || words(s).any(year)
                    || any(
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
                    )
            }
            Self::Time => {
                s.split_whitespace()
                    .any(|t| t.contains(':') && t.chars().filter(char::is_ascii_digit).count() >= 3)
                    || digits > 0 && any(s, &["am", "pm", "horas", "hora", "hour", "oclock"])
            }
        }
    }
}
