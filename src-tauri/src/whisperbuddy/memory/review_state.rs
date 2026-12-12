//! Local verification state is independent of speech recognition, edits and export selection.
use super::{db_error, denies_decision, initial_status, tr, Connection, Result, Segment, Status};
use rusqlite::{params, Transaction};
use serde::Serialize;
use std::collections::HashSet;

pub(super) fn migrate(tx: &Transaction<'_>) -> Result<()> {
    // A previous "review" could have been just a speaker edit. Keep all existing edits
    // and labels, but never silently give them permission to produce work.
    for (table, field, definition) in [
        ("meetings", "review_revision", "INTEGER NOT NULL DEFAULT 1"),
        ("meeting_summary_drafts", "review_revision", "TEXT"),
        ("meeting_answers", "source_revisions", "TEXT"),
        ("segments", "review_edited", "INTEGER NOT NULL DEFAULT 0"),
        ("segments", "review_topic", "TEXT"),
        (
            "segments",
            "include_in_tickets",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        ("segments", "supersession_backup", "TEXT"),
        ("segments", "legacy_review", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
                params![table, field],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !exists {
            tx.execute_batch(&format!(
                "ALTER TABLE {table} ADD COLUMN {field} {definition}"
            ))
            .map_err(db_error)?;
            if field == "legacy_review" {
                tx.execute(
                    "UPDATE segments SET legacy_review=1, review_edited=1 WHERE reviewed=1",
                    [],
                )
                .map_err(db_error)?;
            }
        }
    }
    Ok(())
}

pub(super) fn revision(connection: &Connection, meeting: &str) -> Result<String> {
    connection
        .query_row(
            "SELECT 'r' || review_revision FROM meetings WHERE id=?1",
            [meeting],
            |row| row.get(0),
        )
        .map_err(db_error)
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Claim {
    pub text: String,
    pub status: Status,
}

/// Preserve the original turn and its timestamp. Suggest separate statements only for
/// mixed turns. Decimal points, versions and abbreviations inside a word are not boundaries.
pub(super) fn mixed_claims(text: &str) -> Vec<Claim> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, ch) in text.char_indices() {
        // ASR often joins two clauses with a conjunction instead of a period.
        // Keep the text of both claims, including the negation on the second.
        if ch == ' '
            && [" pero ", " but ", " sin embargo ", " however "]
                .iter()
                .any(|cue| {
                    text[index..]
                        .get(..cue.len())
                        .is_some_and(|s| s.eq_ignore_ascii_case(cue))
                })
        {
            parts.push(text[start..index].trim().trim_end_matches(','));
            start = index + 1;
        } else if matches!(ch, '.' | '!' | '?' | ';' | '\n') {
            let end = index + ch.len_utf8();
            if ch == '.' && text[end..].starts_with(|ch: char| !ch.is_whitespace()) {
                continue;
            }
            parts.push(text[start..end].trim());
            start = end;
        }
    }
    if !text[start..].trim().is_empty() {
        parts.push(text[start..].trim());
    }
    if parts.len() < 2 {
        return vec![];
    }
    let claims: Vec<_> = parts
        .into_iter()
        .filter_map(|part| {
            let status = initial_status(part);
            (status != Status::Unreviewed).then(|| Claim {
                text: part.to_owned(),
                status,
            })
        })
        .collect();
    if claims.iter().any(|claim| claim.status != claims[0].status) {
        claims
    } else {
        vec![]
    }
}

// Match the spoken counts used by the topic review, only in front of a
// duration unit. In particular "un" elsewhere is usually an article.
fn spoken_count(words: &[&str]) -> Option<usize> {
    const SMALL: [&str; 2] = [
        "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen \
         fifteen sixteen seventeen eighteen nineteen",
        "cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince \
         dieciseis diecisiete dieciocho diecinueve veinte veintiuno veintidos veintitres veinticuatro \
         veinticinco veintiseis veintisiete veintiocho veintinueve",
    ];
    let number = |word: &str| match word {
        "un" | "una" => Some(1),
        "veintiun" | "veintiuna" => Some(21),
        "cien" => Some(100),
        _ => SMALL
            .iter()
            .find_map(|list| list.split_whitespace().position(|w| w == word)),
    };
    let tens = |word: &str| {
        [
            "twenty thirty forty fifty sixty seventy eighty ninety",
            "veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa",
        ]
        .iter()
        .find_map(|list| list.split_whitespace().position(|w| w == word))
        .map(|index| (index + 2) * 10)
    };
    let (&last, rest) = words.split_last()?;
    if last == "hundred" && rest.last() == Some(&"one") {
        return Some(100);
    }
    // Refuse to read the tail of "one hundred and thirty" as "thirty".
    if rest
        .iter()
        .rev()
        .take(4)
        .any(|s| matches!(*s, "hundred" | "ciento" | "mil" | "thousand"))
    {
        return None;
    }
    let value = number(last).or_else(|| tens(last))?;
    let prefix = rest.strip_suffix(&["y"]).unwrap_or(rest);
    if (1..=9).contains(&value) {
        if let Some(base) = prefix.last().and_then(|s| tens(s)) {
            return Some(base + value);
        }
    }
    Some(value)
}

fn durations(text: &str) -> HashSet<(&'static str, String)> {
    let text = super::fold(text);
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | ','))
        .map(|s| s.trim_matches(['.', ',']))
        .filter(|s| !s.is_empty())
        .collect();
    let mut result = HashSet::new();
    for (i, word) in words.iter().enumerate().skip(1) {
        let unit = match *word {
            "day" | "days" | "dia" | "dias" => "d",
            "hour" | "hours" | "hora" | "horas" => "h",
            "week" | "weeks" | "semana" | "semanas" => "w",
            "month" | "months" | "mes" | "meses" => "m",
            _ => continue,
        };
        let digits = words[i - 1].replace(',', ".");
        if digits.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
            result.insert((unit, digits));
        } else if let Some(count) = spoken_count(&words[..i]) {
            result.insert((unit, count.to_string()));
        }
    }
    result
}

/// Check durations by unit, so a separate "90 hours" cannot substantiate
/// "90 days". Also keep the digit check for percentages, versions and dates.
pub(in crate::whisperbuddy) fn conflicting_figures(evidence: &str, statement: &str) -> bool {
    let figures = |text: &str| {
        text.split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ','))
            .map(|s| s.trim_matches(['.', ',']))
            .filter(|s| !s.is_empty())
            .map(|s| s.replace(',', "."))
            .collect::<HashSet<_>>()
    };
    let periods = durations(evidence);
    if !periods.is_empty() && !durations(statement).is_subset(&periods) {
        return true;
    }
    let mut digits = figures(evidence);
    if digits.is_empty() {
        return false;
    }
    digits.extend(periods.into_iter().map(|(_, amount)| amount));
    !figures(statement).is_subset(&digits)
}

/// A separate summary is useful for translation, but is not evidence that an
/// objection was approved. For a disputed turn the reviewer can select the
/// agreed clause, or correct the underlying transcript and review it again.
pub(super) fn validate_decision(text: &str, summary: Option<&str>) -> Result<()> {
    let claims = mixed_claims(text);
    let disputed = denies_decision(text)
        || claims
            .iter()
            .any(|claim| !matches!(claim.status, Status::Agreed | Status::Requirement));
    if disputed
        && !claims.iter().any(|claim| {
            matches!(claim.status, Status::Agreed | Status::Requirement)
                && summary == Some(claim.text.as_str())
                && !denies_decision(&claim.text)
        })
    {
        return Err(tr(
            "Selecciona la afirmación acordada o corrige la transcripción. Una propuesta o una objeción no confirma un acuerdo.",
            "Select the agreed statement or correct the transcript. A proposal or objection does not confirm an agreement.",
        ).into());
    }
    if !claims.is_empty() && summary.is_none_or(|s| s == text) {
        return Err(tr(
            "Elige la decisión que quieres confirmar entre las afirmaciones de esta intervención.",
            "Choose the decision to confirm from the statements in this turn.",
        )
        .into());
    }
    if summary
        .is_some_and(|statement| denies_decision(statement) || conflicting_figures(text, statement))
    {
        return Err(tr(
            "El resumen del acta contradice la intervención. Revisa las cifras y las negaciones antes de confirmar.",
            "The minutes summary conflicts with this turn. Check the numbers and negations before confirming.",
        ).into());
    }
    Ok(())
}

/// Proximity can suggest a reply, never close an open question. Stop at a new question
/// or an explicit non-answer so that an unrelated reply cannot be attached to it.
pub(super) fn suggest_replies(segments: &mut [Segment]) {
    for index in 0..segments.len() {
        let (before, after) = segments.split_at_mut(index + 1);
        let question = &mut before[index];
        if question.status != Status::Question {
            continue;
        }
        let Some(reply) = after
            .iter()
            .take(3)
            .take_while(|reply| {
                reply.status != Status::Question
                    && reply.capture.start_ms <= question.capture.end_ms.saturating_add(45_000)
            })
            .find(|reply| {
                reply.capture.channel != question.capture.channel
                    || reply.capture.speaker != question.capture.speaker
            })
        else {
            continue;
        };
        let text = super::fold(&reply.capture.text);
        let words = text.trim_matches(|ch: char| !ch.is_alphanumeric());
        if words.is_empty()
            || [
                "no se",
                "no lo se",
                "no estoy seguro",
                "no estoy segura",
                "ni idea",
                "se corta",
                "no te oigo",
                "no te escucho",
                "depende",
                "no sabemos",
                "no lo sabemos",
                "i don't know",
                "don't know",
                "i do not know",
                "i'm not sure",
                "not sure",
                "no idea",
                "i can't hear",
                "i cannot hear",
                "you're breaking up",
                "you are breaking up",
            ]
            .iter()
            .any(|cue| {
                words
                    .strip_prefix(cue)
                    .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
            })
        {
            continue;
        }
        question.possible_reply_id = Some(reply.capture.id.clone());
    }
}

pub(super) fn restore(tx: &Transaction<'_>, meeting: &str, old: &str) -> Result<()> {
    // Old releases kept no snapshot of the displaced label. Restore those as pending
    // instead of inventing validation. Edits to the displaced content also clear its backup.
    let updated = tx
        .execute(
            "UPDATE segments SET
            status=coalesce(json_extract(supersession_backup,'$.status'),'unreviewed'),
            reviewed=coalesce(json_extract(supersession_backup,'$.reviewed'),0),
            legacy_review=coalesce(json_extract(supersession_backup,'$.legacy'),0),
            include_in_tickets=coalesce(json_extract(supersession_backup,'$.tickets'),0),
            supersession_backup=NULL
         WHERE meeting_id=?1 AND id=?2 AND status='superseded'",
            params![meeting, old],
        )
        .map_err(db_error)?;
    if updated != 1 {
        return Err(tr(
            "No se pudo restaurar la decisión anterior",
            "Could not restore the previous decision",
        )
        .into());
    }
    Ok(())
}

pub(super) fn displace(tx: &Transaction<'_>, meeting: &str, old: &str, new: &str) -> Result<()> {
    let updated = tx
        .execute(
            "UPDATE segments SET
            supersession_backup=json_object('status',status,'reviewed',reviewed,
                'legacy',legacy_review,'tickets',include_in_tickets),
            status='superseded', reviewed=1, review_edited=1, legacy_review=0, include_in_tickets=0
         WHERE meeting_id=?1 AND id=?2 AND status IN ('agreed','requirement','superseded')
           AND start_ms < (SELECT start_ms FROM segments WHERE meeting_id=?1 AND id=?3)
           AND NOT EXISTS (SELECT 1 FROM segments replacement WHERE replacement.meeting_id=?1
                AND replacement.supersedes_id=?2 AND replacement.id<>?3)",
            params![meeting, old, new],
        )
        .map_err(db_error)?;
    if updated != 1 {
        return Err(tr(
            "La decisión sustituida no está disponible en esta reunión",
            "The replaced decision is not available in this meeting",
        )
        .into());
    }
    Ok(())
}
