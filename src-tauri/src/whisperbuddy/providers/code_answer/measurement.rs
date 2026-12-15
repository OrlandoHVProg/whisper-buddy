//! Derived calendar hints are not observations or names in a log schema.
use super::{ProviderPrompt, Value};
use serde_json::json;

const MONTHS: [(&str, &str); 12] = [
    ("january", "enero"),
    ("february", "febrero"),
    ("march", "marzo"),
    ("april", "abril"),
    ("may", "mayo"),
    ("june", "junio"),
    ("july", "julio"),
    ("august", "agosto"),
    ("september", "septiembre"),
    ("october", "octubre"),
    ("november", "noviembre"),
    ("december", "diciembre"),
];

fn calendar_month(q: &str) -> Option<(u32, usize)> {
    let q = q.to_lowercase();
    let words: Vec<_> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if words
        .iter()
        .filter(|w| w.contains(|c: char| c.is_ascii_digit()))
        .count()
        != 1
        || words.iter().any(|w| {
            matches!(
                *w,
                "since"
                    | "until"
                    | "before"
                    | "after"
                    | "through"
                    | "week"
                    | "weeks"
                    | "day"
                    | "days"
                    | "quarter"
                    | "desde"
                    | "hasta"
                    | "antes"
                    | "después"
                    | "semana"
                    | "semanas"
                    | "día"
                    | "días"
                    | "trimestre"
                    | "local"
                    | "pst"
                    | "pdt"
                    | "cet"
                    | "cest"
                    | "est"
                    | "edt"
            )
        })
    {
        return None;
    }
    let mut months = words.iter().enumerate().filter_map(|(i, w)| {
        MONTHS
            .iter()
            .position(|(en, es)| w == en || w == es)
            .map(|month| (i, month + 1))
    });
    let (i, month) = months.next()?;
    if months.next().is_some() {
        return None;
    }
    let following = words.get(i + 1..)?;
    let year = following
        .strip_prefix(&["de"])
        .unwrap_or(following)
        .first()?
        .parse()
        .ok()?;
    (1000..=9998).contains(&year).then_some((year, month))
}

pub(super) fn period(p: &ProviderPrompt) -> Option<Value> {
    let question = p.evidence["question"].as_str()?;
    let (year, month) = calendar_month(question)?;
    let [id] = p.evidence["guide"]["check_policy"].as_array()?.as_slice() else {
        return None;
    };
    let source = p.evidence["sources"].get(usize::try_from(id.as_u64()?.checked_sub(1)?).ok()?)?;
    if source["kind"] != "obsidian" || source["cite"] != *id {
        return None;
    }
    let note = source["text"].as_str()?.to_ascii_lowercase();
    let question = question.to_ascii_lowercase();
    if !note
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|w| w == "utc")
        || [
            "utc+", "utc-", "utc +", "utc -", "utc−", "utc −", "utc /", "utc/", "europe/",
            "america/",
        ]
        .iter()
        .any(|s| note.contains(s) || question.contains(s))
    {
        return None;
    }
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    Some(json!({"start_utc":format!("{year}-{month:02}-01"),
                "end_exclusive_utc":format!("{ny}-{nm:02}-01")}))
}

/// Only supplement a missing date window. If the model supplied a date,
/// avoid attaching another range to a potentially contradictory method.
pub(super) fn window_label(p: &ProviderPrompt, body: &str, es: bool) -> Option<String> {
    let range = p.evidence.get("calendar_hint")?;
    let start = range["start_utc"].as_str()?;
    let end = range["end_exclusive_utc"].as_str()?;
    if body.contains(start)
        || body.contains(end)
        || body
            .split(|ch: char| !ch.is_ascii_digit())
            .any(|part| part.len() == 4)
    {
        return None;
    }
    let label = if es {
        "Intervalo calculado localmente"
    } else {
        "Locally calculated interval"
    };
    Some(format!("**{label}** `[{start}, {end})` UTC"))
}

// An unfamiliar column-like name in a proposed calculation can be a useful
// placeholder, but is not evidence that a particular database field exists.
pub(super) fn clarify(p: &ProviderPrompt, body: &str, es: bool) -> Option<String> {
    let sources = p.evidence["sources"].as_array()?;
    let mut unknown = Vec::new();
    for token in body
        .split('`')
        .skip(1)
        .step_by(2)
        .flat_map(|code| code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
    {
        let column =
            token.as_bytes().windows(3).any(|s| {
                s[0].is_ascii_alphanumeric() && s[1] == b'_' && s[2].is_ascii_alphabetic()
            }) || token
                .as_bytes()
                .windows(2)
                .any(|s| s[0].is_ascii_lowercase() && s[1].is_ascii_uppercase());
        if matches!(token, "NaN" | "calendar_hint" | "array_cases")
            || !column
            || token.len() > 64
            || !token.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            continue;
        }
        let declared = |text: &str| {
            text.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|s| s == token)
        };
        if !declared(p.evidence["question"].as_str()?)
            && !sources
                .iter()
                .any(|s| s["text"].as_str().is_some_and(declared))
            && !unknown.contains(&token)
        {
            unknown.push(token);
        }
    }
    if unknown.is_empty() {
        return None;
    }
    let names = unknown
        .iter()
        .take(4)
        .map(|v| format!("`{v}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(if es {
        format!("Nombres de ejemplo sin confirmar en las fuentes — {names}.")
    } else {
        format!("Example names unconfirmed by the sources — {names}.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> ProviderPrompt {
        ProviderPrompt {
            flash_mode: None,
            lookup: None,
            instructions: String::new(),
            evidence: json!({"question":"Average duration for December 2024?",
                "guide":{"check_policy":[2]},
                "sources":[{"kind":"git","cite":1,"text":"function mean(records) {}"},
                {"kind":"obsidian","cite":2,"text":"Use finalization time in UTC, exclude simulated jobs. job_id identifies a job."}]}),
        }
    }

    #[test]
    fn exact_calendar_limits_only_for_one_known_utc_month() {
        let mut p = example();
        assert_eq!(period(&p).unwrap()["end_exclusive_utc"], "2025-01-01");
        p.evidence["question"] = json!("¿Cuál fue la duración media de febrero de 2024?");
        assert_eq!(
            period(&p).unwrap(),
            json!({"start_utc":"2024-02-01","end_exclusive_utc":"2024-03-01"})
        );
        for q in [
            "Since April 2024",
            "May 10, 2024",
            "última semana de julio de 2024",
            "May and June 2024",
            "February 2024 CET",
            "Compare 2023 with March 2024",
        ] {
            assert!(calendar_month(q).is_none());
        }
        p.evidence["sources"][1]["text"] = json!("Monthly UTC+04:00");
        assert!(period(&p).is_none());
        p.evidence["sources"][1]["text"] = json!("Monthly on completion");
        assert!(period(&p).is_none());
    }

    #[test]
    fn proposed_schema_labels_must_not_look_observed() {
        let p = example();
        let text = clarify(
            &p,
            "Group by `job_id` and `end_time`, then use `sum(waitTime)`.",
            true,
        )
        .unwrap();
        assert!(!text.contains("job_id"));
        assert!(clarify(&p, "Result `NaN`.", false).is_none());
        assert!(text.contains("end_time") && text.contains("waitTime"));
        assert!(clarify(&p, "Use `job_id` and `mean(records)`.", false).is_none());
    }
}
