use super::{Channel, MeetingRecord, Result, Segment, Status};
use crate::whisperbuddy::localization::{channel_label, gap_reason, speaker_label, tr, tr_format};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Exports {
    pub transcript: String,
    pub minutes: String,
    pub tickets: String,
    pub brief: String,
}

const FILENAMES: [&str; 4] = [
    "transcripcion.md",
    "acta.md",
    "tickets.md",
    "brief-claude.md",
];

fn plain(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut escaped = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '&' => escaped.push_str("&amp;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '|' | '~' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            ch => escaped.push(ch),
        }
    }
    escaped
}

fn time(ms: i64) -> String {
    let seconds = ms / 1_000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn speaker(segment: &Segment) -> String {
    if segment.capture.channel == Channel::Mic && segment.capture.speaker.is_none() {
        return tr("Yo", "You").into();
    }
    plain(speaker_label(
        segment.capture.channel,
        segment.capture.speaker.as_deref(),
    ))
}

fn source(segment: &Segment) -> String {
    format!(
        "[{} · {}](transcripcion.md#segment-{})",
        time(segment.capture.start_ms),
        speaker(segment),
        segment.capture.id
    )
}

fn summary(segment: &Segment) -> String {
    // Keep a previous paraphrase editable, but do not display a stale figure
    // ahead of a corrected transcript while the classification awaits review.
    let reviewed = segment.summary.as_deref().filter(|_| segment.reviewed);
    plain(reviewed.unwrap_or(&segment.capture.text))
}

fn review_marker(segment: &Segment) -> &'static str {
    if segment.legacy_review {
        tr(" · revisión previa", " · previous review")
    } else if segment.reviewed {
        ""
    } else {
        tr(" · revisar clasificación", " · review classification")
    }
}

fn source_item(record: &MeetingRecord, segment: &Segment) -> String {
    let mut line = format!(
        "- {} — {}{}",
        summary(segment),
        source(segment),
        review_marker(segment)
    );
    if segment.status == Status::Proposed && super::denies_decision(&segment.capture.text) {
        line.push_str(tr(" · sin aprobación", " · not approved"));
    }
    if let Some(topic) = &segment.topic {
        write!(line, " · {}", plain(topic)).expect("format into String");
    }
    if let Some(reply) = segment
        .possible_reply_id
        .as_ref()
        .and_then(|id| record.segments.iter().find(|row| row.capture.id == *id))
    {
        write!(
            line,
            " · {} {}",
            tr("posible respuesta", "possible reply"),
            source(reply)
        )
        .expect("format into String");
    }
    if let Some(previous) = &segment.supersedes_id {
        if let Some(previous) = record
            .segments
            .iter()
            .find(|candidate| candidate.capture.id == *previous)
        {
            write!(
                line,
                " · {} {}",
                tr("sustituye a", "replaces"),
                source(previous)
            )
            .expect("format into String");
        }
    }
    if let Some(owner) = &segment.owner {
        write!(line, " · {}: {}", tr("Responsable", "Owner"), plain(owner))
            .expect("format into String");
    }
    if let Some(due) = &segment.due {
        write!(line, " · {}: {}", tr("Fecha", "Due"), plain(due)).expect("format into String");
    }
    line
}

// A reviewer may promote one statement out of a mixed turn. Preserve the other
// proposals as context at the same timestamp, outside every implementation criterion.
fn other_claims(body: &mut String, record: &MeetingRecord) {
    let mut found = false;
    for segment in record
        .segments
        .iter()
        .filter(|row| row.reviewed && matches!(row.status, Status::Agreed | Status::Requirement))
    {
        for claim in segment.claims.iter().filter(|claim| {
            matches!(claim.status, Status::Proposed | Status::Question)
                && segment
                    .summary
                    .as_deref()
                    .is_some_and(|summary| summary != claim.text)
        }) {
            if !found {
                writeln!(
                    body,
                    "\n## {}\n",
                    tr(
                        "Otras afirmaciones de la misma intervención · fuera de alcance",
                        "Other statements from the same turn · out of scope",
                    )
                )
                .expect("format into String");
                found = true;
            }
            writeln!(body, "- {} — {}", plain(&claim.text), source(segment))
                .expect("format into String");
        }
    }
}

fn section(body: &mut String, title: &str, statuses: &[Status], record: &MeetingRecord) {
    let mut found = false;
    for segment in &record.segments {
        if !statuses.contains(&segment.status) {
            continue;
        }
        if segment.pending_review()
            && matches!(
                segment.status,
                Status::Agreed | Status::Requirement | Status::Action
            )
        {
            continue;
        }
        if !found {
            writeln!(body, "\n## {title}\n").expect("format into String");
        }
        writeln!(body, "{}", source_item(record, segment)).expect("format into String");
        found = true;
    }
}

fn transcript(record: &MeetingRecord) -> String {
    let mut body = tr_format!(
        "# Transcripción · {}\n\n{}\n",
        "# Transcript · {}\n\n{}\n",
        plain(&record.meeting.title),
        record.meeting.created_at
    );
    let mut gaps = record.gaps.iter().peekable();
    let write_gap = |body: &mut String, gap: &super::Gap| {
        let end = gap
            .end_ms
            .map(time)
            .unwrap_or_else(|| tr("fin sin registrar", "end not recorded").into());
        writeln!(
            body,
            "\n<a id=\"gap-{}\"></a>\n\n> **{}–{} · {} · {}** · {}",
            gap.id,
            time(gap.start_ms),
            end,
            channel_label(gap.channel),
            tr("hueco de captura", "capture gap"),
            plain(gap_reason(&gap.reason))
        )
        .expect("format into String");
    };
    for segment in &record.segments {
        while gaps
            .peek()
            .is_some_and(|gap| gap.start_ms <= segment.capture.start_ms)
        {
            write_gap(&mut body, gaps.next().expect("gap was peeked"));
        }
        let language = segment
            .capture
            .language
            .as_deref()
            .map(|value| format!(" · {}", plain(value)))
            .unwrap_or_default();
        let speaker = speaker(segment);
        let channel = channel_label(segment.capture.channel);
        let track = if speaker == channel {
            String::new()
        } else {
            format!(" · {channel}")
        };
        writeln!(
            body,
            "\n<a id=\"segment-{}\"></a>\n\n**{} · {speaker}**{track}{language}\n\n{}",
            segment.capture.id,
            time(segment.capture.start_ms),
            plain(&segment.capture.text)
        )
        .expect("format into String");
    }
    for gap in gaps {
        write_gap(&mut body, gap);
    }
    body
}

fn minutes(record: &MeetingRecord) -> String {
    let mut body = tr_format!(
        "# Acta · {}\n\n{}\n",
        "# Minutes · {}\n\n{}\n",
        plain(&record.meeting.title),
        record.meeting.created_at
    );
    if let Some(event) = &record.meeting.calendar_event {
        let calendar = serde_json::from_str::<serde_json::Value>(event).ok();
        let label = calendar
            .as_ref()
            .and_then(|value| value["title"].as_str())
            .unwrap_or(event);
        let start = calendar
            .as_ref()
            .and_then(|value| value["startMs"].as_i64())
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|value| {
                value
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M %Z")
                    .to_string()
            });
        write!(
            body,
            "\n{}: {}",
            tr("Evento de calendario", "Calendar event"),
            plain(label)
        )
        .expect("format into String");
        if let Some(start) = start {
            write!(body, " · {start}").expect("format into String");
        }
        body.push('\n');
    }
    section(
        &mut body,
        tr("Requisitos", "Requirements"),
        &[Status::Requirement],
        record,
    );
    section(
        &mut body,
        tr(
            "Acuerdos y decisiones vigentes",
            "Current agreements and decisions",
        ),
        &[Status::Agreed],
        record,
    );
    section(
        &mut body,
        tr("Acciones", "Actions"),
        &[Status::Action],
        record,
    );
    section(
        &mut body,
        tr("Propuestas pendientes", "Pending proposals"),
        &[Status::Proposed],
        record,
    );
    section(
        &mut body,
        tr("Preguntas abiertas", "Open questions"),
        &[Status::Question],
        record,
    );
    section(
        &mut body,
        tr("Decisiones sustituidas", "Superseded decisions"),
        &[Status::Superseded],
        record,
    );
    let mut pending = record
        .segments
        .iter()
        .filter(|row| {
            row.pending_review()
                && matches!(
                    row.status,
                    Status::Requirement | Status::Agreed | Status::Action
                )
        })
        .peekable();
    if pending.peek().is_some() {
        writeln!(body, "\n## {}\n", tr("Por revisar", "Needs review")).expect("format into String");
        for segment in pending {
            writeln!(body, "{}", source_item(record, segment)).expect("format into String");
        }
    }
    other_claims(&mut body, record);
    if !body.contains("\n## ") {
        body.push_str(tr(
            "\nRevisa la [transcripción](transcripcion.md) para clasificar intervenciones.\n",
            "\nReview the [transcript](transcripcion.md) to classify turns.\n",
        ));
    }
    body
}

fn tickets(record: &MeetingRecord) -> String {
    use std::collections::HashMap;
    let mut body = format!(
        "# Draft tickets · {}\n\n> Review {} · Confirm the scope before filing.\n",
        plain(&record.meeting.title),
        record.revision
    );
    // Keep chronological order, fold whitespace/case only in a user-assigned topic.
    // Two unrelated turns are never merged just because their classifier labels match.
    let mut topics = HashMap::new();
    let mut groups: Vec<Vec<&Segment>> = Vec::new();
    for segment in record.segments.iter().filter(|row| row.selected()) {
        let index = segment.topic.as_ref().map_or(groups.len(), |topic| {
            *topics.entry(topic.to_lowercase()).or_insert(groups.len())
        });
        if index == groups.len() {
            groups.push(Vec::new());
        }
        groups[index].push(segment);
    }
    if groups.is_empty() {
        body.push_str("\nNo confirmed decisions were selected for tickets.\n");
    }
    for decisions in groups {
        let first = decisions[0];
        let title = first
            .topic
            .as_deref()
            .map(plain)
            .unwrap_or_else(|| summary(first));
        writeln!(body, "\n## {title}\n\n### Acceptance Criteria\n").expect("format into String");
        for (index, segment) in decisions.iter().enumerate() {
            write!(
                body,
                "- [ ] **AC{}** · {} — {}",
                index + 1,
                summary(segment),
                source(segment)
            )
            .expect("format into String");
            if let Some(owner) = &segment.owner {
                write!(body, " · Owner: {}", plain(owner)).expect("format into String");
            }
            if let Some(due) = &segment.due {
                write!(body, " · Due: {}", plain(due)).expect("format into String");
            }
            body.push('\n');
        }
        if let Some(topic) = first.topic.as_deref() {
            let mut questions = record
                .segments
                .iter()
                .filter(|row| {
                    row.status == Status::Question
                        && row
                            .topic
                            .as_deref()
                            .is_some_and(|other| other.to_lowercase() == topic.to_lowercase())
                })
                .peekable();
            if questions.peek().is_some() {
                body.push_str("\n### Clarify before filing\n\n");
                for row in questions {
                    writeln!(body, "- {} — {}", summary(row), source(row))
                        .expect("format into String");
                }
            }
        }
    }
    body
}

fn interview(record: &MeetingRecord) -> String {
    let mut body = tr_format!(
        "# Repaso de entrevista · {}\n",
        "# Interview review · {}\n",
        plain(&record.meeting.title)
    );
    // Mirror the review UI. Show nearby microphone turns as evidence, never as
    // proof that the answer was complete or that a suggested example actually happened.
    let mut count = 0;
    let mut question_end: Option<i64> = None;
    let mut has_reply = false;
    let follow_up = tr(
        "\nRevisa la conversación o prepara un ejemplo verificable para esta pregunta.\n",
        "\nReview the conversation or prepare a verifiable example for this question.\n",
    );
    for row in &record.segments {
        if row.capture.channel == Channel::System
            && (row.status == Status::Question || row.capture.text.contains(['?', '¿']))
        {
            if question_end.is_some() && !has_reply {
                body.push_str(follow_up);
            }
            count += 1;
            question_end = Some(row.capture.end_ms);
            has_reply = false;
            writeln!(body, "\n## {}\n\n{}", summary(row), source(row)).expect("format into String");
        } else if row.capture.channel == Channel::Mic
            && question_end.is_some_and(|end| row.capture.start_ms <= end.saturating_add(120_000))
        {
            if !has_reply {
                writeln!(
                    body,
                    "\n{}\n",
                    tr("Intervenciones propias cercanas", "Nearby microphone turns")
                )
                .expect("format into String");
            }
            has_reply = true;
            writeln!(body, "- {} — {}", plain(&row.capture.text), source(row))
                .expect("format into String");
        }
    }
    if question_end.is_some() && !has_reply {
        body.push_str(follow_up);
    }
    if count == 0 {
        body.push_str(tr(
            "\nNo se han identificado preguntas del entrevistador.\n",
            "\nNo interviewer questions identified.\n",
        ));
    }
    section(
        &mut body,
        tr("Seguimiento", "Follow-up"),
        &[Status::Action, Status::Proposed],
        record,
    );
    body
}

fn brief(record: &MeetingRecord) -> String {
    if record.meeting.profile == super::Profile::Interview {
        return interview(record);
    }
    let mut body = tr_format!(
        "# Brief para Claude · {}\n\n## Alcance confirmado\n",
        "# Brief for Claude · {}\n\n## Confirmed scope\n",
        plain(&record.meeting.title)
    );
    let mut selected = record
        .segments
        .iter()
        .filter(|row| row.selected())
        .peekable();
    if selected.peek().is_some() {
        body.push_str(tr(
            "\nComprueba las citas en la [transcripción](transcripcion.md). Implementa únicamente los criterios seleccionados. Si faltan datos sobre el alcance, pregunta antes de cambiar el código.\n\n",
            "\nCheck the evidence in the [transcript](transcripcion.md). Implement only the selected criteria. If scope is unclear, ask before changing code.\n\n",
        ));
        for segment in selected {
            writeln!(body, "- [ ] {} — {}", summary(segment), source(segment))
                .expect("format into String");
        }
    } else {
        body.push_str(tr(
            "\nNo hay trabajo autorizado. Aclara las preguntas antes de proponer cambios.\n",
            "\nNo work has been authorized. Clarify open questions before proposing changes.\n",
        ));
    }
    if let Some(brief) = &record.meeting.brief {
        writeln!(
            body,
            "\n## {}\n\n> {}",
            tr("Contexto de preparación", "Preparation context"),
            plain(brief)
        )
        .expect("format into String");
    }
    section(
        &mut body,
        tr(
            "Preguntas y propuestas pendientes · fuera de alcance",
            "Open questions and pending proposals · out of scope",
        ),
        &[Status::Question, Status::Proposed],
        record,
    );
    other_claims(&mut body, record);
    body
}

pub(super) fn render(record: &MeetingRecord) -> Exports {
    let stamp = |mut body: String| {
        let line = body.find('\n').unwrap_or(body.len());
        body.insert_str(
            line,
            &format!("\n\n> {} {}", tr("Revisión", "Review"), record.revision),
        );
        body
    };
    Exports {
        transcript: stamp(transcript(record)),
        minutes: stamp(minutes(record)),
        tickets: tickets(record),
        brief: stamp(brief(record)),
    }
}

pub(super) fn save_snapshot(
    directory: &Path,
    meeting_id: &str,
    exports: &Exports,
) -> Result<Vec<String>> {
    let io_error = |error: std::io::Error| {
        tr_format!(
            "No se pudo guardar la exportación: {error}",
            "Could not save the export: {error}"
        )
    };
    let directory = directory.canonicalize().map_err(io_error)?;
    let suffix = Uuid::new_v4().to_string();
    let staged = directory.join(format!(".whisperbuddy-{suffix}.tmp"));
    let snapshot = directory.join(format!(
        "WhisperBuddy-{}-{}-{suffix}",
        &meeting_id[..8],
        Utc::now().format("%Y%m%d-%H%M%S")
    ));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&staged).map_err(io_error)?;
    let result: std::io::Result<()> = (|| {
        let values = [
            &exports.transcript,
            &exports.minutes,
            &exports.tickets,
            &exports.brief,
        ];
        for (filename, body) in FILENAMES.iter().zip(values) {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(staged.join(filename))?;
            file.write_all(body.as_bytes())?;
            file.sync_all()?;
        }
        #[cfg(unix)]
        File::open(&staged)?.sync_all()?;
        fs::rename(&staged, &snapshot)?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staged);
        return Err(io_error(error));
    }
    #[cfg(unix)]
    File::open(&directory)
        .and_then(|file| file.sync_all())
        .map_err(io_error)?;
    Ok(FILENAMES
        .iter()
        .map(|filename| snapshot.join(filename).to_string_lossy().into_owned())
        .collect())
}
