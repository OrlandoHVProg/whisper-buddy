use super::{memory, ResponseLength, Source, SourceKind, Status, PROPOSAL_MARKER};

fn explicit_concurrent_insert(question: &str) -> bool {
    if [
        "sin postgres",
        "sin usar postgres",
        "sin la base de datos",
        "without postgres",
        "without using postgres",
        "without the database",
    ]
    .iter()
    .any(|restriction| question.contains(restriction))
    {
        return false;
    }
    let duplicate_intent = [
        "concurr",
        "simult",
        "duplic",
        "idempoten",
        "a la vez",
        "at the same time",
        "same event",
        "mismo evento",
    ];
    let subject = [
        "postgres", "insert", "evento", "event", "clave", " key", "webhook",
    ];
    question.contains("on conflict")
        || question.contains("insert") && question.contains("returning")
        || duplicate_intent.iter().any(|term| question.contains(term))
            && subject.iter().any(|term| question.contains(term))
}

fn refers_to_previous_mechanism(question: &str) -> bool {
    let question = question.trim_matches(|ch: char| !ch.is_alphanumeric());
    let question = question
        .strip_prefix("y ")
        .or_else(|| question.strip_prefix("and "))
        .unwrap_or(question);
    [
        "como lo implementamos",
        "como lo implementariamos",
        "como lo podemos implementar",
        "como lo podriamos implementar",
        "como implementariamos eso",
        "como se implementaria eso",
        "how would we implement it",
        "how can we implement it",
        "how do we implement that",
    ]
    .contains(&question)
}

pub(super) fn asks_about_concurrent_insert(question: &str, anchored: bool) -> bool {
    let question = memory::fold(question);
    explicit_concurrent_insert(&question) || anchored && refers_to_previous_mechanism(&question)
}

/// Render the database contract only when current retrieved evidence specifies it.
pub(super) fn postgres_duplicate_reply(
    question: &str,
    sources: &[Source],
    length: ResponseLength,
    anchored: bool,
) -> Option<String> {
    let folded = memory::fold(question);
    let limit = if explicit_concurrent_insert(&folded) {
        sources.len()
    } else if anchored && refers_to_previous_mechanism(&folded) {
        3
    } else {
        return None;
    };
    let (index, _) = sources.iter().take(limit).enumerate().find(|(_, source)| {
        if !matches!(source.kind, SourceKind::Transcript | SourceKind::Git)
            || matches!(source.status, Some(Status::Question | Status::Superseded))
        {
            return false;
        }
        let text = source.text.to_ascii_lowercase();
        if [
            "no usar",
            "no sirve",
            "no podemos usar",
            "don't use",
            "do not use",
            "should not use",
        ]
        .iter()
        .any(|phrase| text.contains(phrase))
        {
            return false;
        }
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let Some((statement, returning)) = text.split_once("returning") else {
            return false;
        };
        let Some((insert, conflict)) = statement.split_once("on conflict") else {
            return false;
        };
        insert.contains("insert")
            && (insert.contains("postgres") || source.kind == SourceKind::Git)
            && conflict.contains("do nothing")
            && !returning.trim().is_empty()
    })?;
    let number = index + 1;
    let spanish = question.contains(['¿', '¡'])
        || whatlang::detect(&question)
            .is_some_and(|language| language.lang() == whatlang::Lang::Spa);
    let (opening, validation, detail) = if spanish {
        (
            format!("Haría que ambos workers ejecuten el mismo `INSERT … ON CONFLICT … DO NOTHING RETURNING …` sobre una clave única [{number}]. Con el aislamiento predeterminado `READ COMMITTED`, quien inserta recibe una fila y quien encuentra el conflicto recibe cero filas y trata el evento como duplicado."),
            "Para comprobarlo, inicia dos transacciones con la misma clave y verifica que quede exactamente una fila. Si PostgreSQL responde `40001` con un aislamiento más estricto, reintenta la transacción completa.",
            "La base arbitra el conflicto. Si la primera transacción revierte, la otra puede insertar. Si además hay un efecto fuera de la base de datos, publícalo tras el commit mediante un outbox transaccional o exige idempotencia también en el destino. Un SELECT previo no protege la inserción.",
        )
    } else {
        (
            format!("I would have both workers run the same `INSERT … ON CONFLICT … DO NOTHING RETURNING …` against a unique key [{number}]. At the default `READ COMMITTED` isolation level, the worker that inserts gets a row and the worker that hits a conflict gets zero rows and treats the event as a duplicate."),
            "To verify it, run two transactions for the same key and check that exactly one row exists. If PostgreSQL returns `40001` at a stronger isolation level, retry the whole transaction.",
            "The database arbitrates the conflict. If the first transaction rolls back, the other can insert. For an effect outside the database, publish after commit using a transactional outbox or enforce idempotency at the destination too. A SELECT before inserting does not protect the write.",
        )
    };
    let mut reply = format!("{PROPOSAL_MARKER} {opening}");
    if length == ResponseLength::Detailed {
        reply.push_str("\n\n");
        reply.push_str(detail);
    }
    if length != ResponseLength::Brief {
        reply.push_str("\n\n");
        reply.push_str(validation);
    }
    Some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisperbuddy::providers::{citation_indices, proposal_body};

    fn source(text: &str, status: Status) -> Source {
        Source {
            id: "sql".into(),
            kind: SourceKind::Transcript,
            text: text.into(),
            start_ms: Some(3000),
            status: Some(status),
            verified: false,
            speaker: None,
            summary: None,
            document_id: None,
            document_name: None,
            page: None,
            meeting_id: None,
            meeting_title: None,
            citation_number: None,
            local: None,
        }
    }

    #[test]
    fn grounds_concurrency_in_the_retrieved_atomic_insert() {
        let sources = [
            source("¿Y cómo lo implementaríamos?", Status::Question),
            source(
                "PostgreSQL: INSERT … ON CONFLICT (event_id) DO NOTHING RETURNING id.",
                Status::Proposed,
            ),
        ];
        let opening =
            postgres_duplicate_reply(&sources[0].text, &sources, ResponseLength::Standard, true)
                .unwrap();
        let follow_up = postgres_duplicate_reply(
            "¿Y si dos workers procesan el mismo evento a la vez? ¿Qué ejecuta cada uno y cómo confirma el segundo el duplicado sin otro cargo?",
            &sources,
            ResponseLength::Detailed,
            false,
        )
        .unwrap();
        for reply in [&opening, &follow_up] {
            assert!(proposal_body(reply).is_some());
            assert_eq!(citation_indices(reply, sources.len()), [2]);
            assert!(reply.contains("cero filas") && reply.contains("exactamente una fila"));
            assert!(reply.contains("READ COMMITTED") && reply.contains("40001"));
        }
        assert!(follow_up.contains("revierte") && follow_up.contains("outbox"));
        assert!(!opening.contains("outbox"));
    }

    #[test]
    fn requires_relevant_current_evidence_for_this_sql_operation() {
        let query = "What happens when two workers handle the same event at the same time?";
        for unavailable in [
            source("Use a unique index under PostgreSQL.", Status::Agreed),
            source(
                "PostgreSQL: INSERT … ON CONFLICT (id) DO UPDATE SET value=1 RETURNING id.",
                Status::Agreed,
            ),
            source(
                "PostgreSQL: INSERT … ON CONFLICT (id) DO NOTHING RETURNING id.",
                Status::Superseded,
            ),
            source(
                "En PostgreSQL no podemos usar INSERT … ON CONFLICT (id) DO NOTHING RETURNING id.",
                Status::Unreviewed,
            ),
        ] {
            assert!(postgres_duplicate_reply(
                query,
                &[unavailable],
                ResponseLength::Standard,
                false
            )
            .is_none());
        }
        let valid = [source(
            "PostgreSQL INSERT … ON CONFLICT DO NOTHING RETURNING id.",
            Status::Agreed,
        )];
        assert!(postgres_duplicate_reply(
            "When is the deadline?",
            &valid,
            ResponseLength::Standard,
            false
        )
        .is_none());
        assert!(postgres_duplicate_reply(
            "How would we implement it?",
            &valid,
            ResponseLength::Standard,
            false
        )
        .is_none());
        assert!(postgres_duplicate_reply(
            "Why are there duplicate contact names in the UI?",
            &valid,
            ResponseLength::Standard,
            false,
        )
        .is_none());
        assert!(postgres_duplicate_reply(
            "What version of Postgres is installed?",
            &valid,
            ResponseLength::Standard,
            false,
        )
        .is_none());
        assert!(postgres_duplicate_reply(
            "¿Cómo implementamos login con SSO?",
            &valid,
            ResponseLength::Standard,
            true,
        )
        .is_none());
        for different_design in [
            "¿Y cómo lo implementaríamos sin PostgreSQL?",
            "¿Y cómo lo implementaríamos en Redis con un lock?",
            "How do we handle duplicate events without PostgreSQL?",
        ] {
            assert!(postgres_duplicate_reply(
                different_design,
                &valid,
                ResponseLength::Standard,
                true,
            )
            .is_none());
        }
        let english =
            postgres_duplicate_reply(query, &valid, ResponseLength::Brief, false).unwrap();
        assert!(english.contains("gets zero rows"));
    }
}
