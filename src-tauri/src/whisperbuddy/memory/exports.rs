use crate::whisperbuddy::localization::{channel_label, gap_reason, speaker_label, tr, tr_format};
use super::{Channel, MeetingRecord, Result, Segment, Status};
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
        segment.reviewed,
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
    plain(segment.summary.as_deref().unwrap_or(&segment.capture.text))
}

fn review_marker(segment: &Segment) -> &'static str {
    if segment.reviewed {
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
    if let Some(previous) = &segment.supersedes_id {
        if let Some(previous) = record
            .segments
            .iter()
            .find(|candidate| candidate.capture.id == *previous)
        {
            write!(line, " · {} {}", tr("sustituye a", "replaces"), source(previous)).expect("format into String");
        }
    }
    if let Some(owner) = &segment.owner {
        write!(line, " · {}: {}", tr("Responsable", "Owner"), plain(owner)).expect("format into String");
    }
    if let Some(due) = &segment.due {
        write!(line, " · {}: {}", tr("Fecha", "Due"), plain(due)).expect("format into String");
    }
    line
}

fn section(body: &mut String, title: &str, statuses: &[Status], record: &MeetingRecord) {
    writeln!(body, "\n## {title}\n").expect("format into String");
    let mut found = false;
    let answered = super::answered_questions(&record.segments);
    for (_, segment) in record
        .segments
        .iter()
        .enumerate()
        .filter(|(index, segment)| statuses.contains(&segment.status) && !answered.contains(index))
    {
        writeln!(body, "{}", source_item(record, segment)).expect("format into String");
        found = true;
    }
    if !found {
        body.push_str(tr("Sin intervenciones clasificadas en esta sección.\n", "No entries classified in this section.\n"));
    }
}

fn transcript(record: &MeetingRecord) -> String {
    let mut body = tr_format!("# Transcripción · {}\n\n{}\n", "# Transcript · {}\n\n{}\n",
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
        let track = if speaker == channel { String::new() } else { format!(" · {channel}") };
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
    let mut body = tr_format!("# Acta · {}\n\n{}\n", "# Minutes · {}\n\n{}\n",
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
        write!(body, "\n{}: {}", tr("Evento de calendario", "Calendar event"), plain(label)).expect("format into String");
        if let Some(start) = start {
            write!(body, " · {start}").expect("format into String");
        }
        body.push('\n');
    }
    section(&mut body, tr("Requisitos", "Requirements"), &[Status::Requirement], record);
    section(
        &mut body,
        tr("Acuerdos y decisiones vigentes", "Current agreements and decisions"),
        &[Status::Agreed],
        record,
    );
    section(&mut body, tr("Acciones", "Actions"), &[Status::Action], record);
    section(
        &mut body,
        tr("Propuestas pendientes", "Pending proposals"),
        &[Status::Proposed],
        record,
    );
    section(&mut body, tr("Preguntas abiertas", "Open questions"), &[Status::Question], record);
    section(
        &mut body,
        tr("Decisiones sustituidas", "Superseded decisions"),
        &[Status::Superseded],
        record,
    );
    body
}

fn tickets(record: &MeetingRecord) -> String {
    let mut body = format!(
        "# Draft tickets · {}\n\nReview these drafts with the meeting owner before filing.\n",
        plain(&record.meeting.title)
    );
    let mut count = 0;
    for segment in record
        .segments
        .iter()
        .filter(|segment| matches!(segment.status, Status::Requirement | Status::Agreed))
    {
        count += 1;
        let title = segment.summary.as_deref().map(plain).unwrap_or_else(|| {
            format!(
                "Implement meeting requirement from {}",
                time(segment.capture.start_ms)
            )
        });
        let evidence = source(segment);
        let behavior = segment
            .summary
            .as_deref()
            .map(plain)
            .unwrap_or_else(|| "the behavior specified in the cited requirement".into());
        writeln!(body, "\n---\n\n# {title}\n\n## Description\n\n> As a **user affected by this requirement**,\n> I want **the cited behavior to be implemented**,\n> so that **the agreed requirement is met**.\n\nBusiness requirement: {behavior}. Evidence: {evidence}.\n\n## Technical Value\n\nMake the cited behavior explicit and verifiable at its user-facing entry point. Preserve the scope and constraints in the source.\n\n## Acceptance Criteria\n\n- [ ] **AC1:** Verify that the normal user flow exhibits {behavior}. (proof: e2e)\n- [ ] **AC2:** Verify that behavior outside the scope stated in the source is preserved. (proof: manual on staging)\n\n## Tasks\n\n1. Implement the behavior and scope specified in the source (Backend | Frontend; AC1).\n2. Verify the cited behavior and its scope (Testing; AC1, AC2).\n\n## Technical Notes\n\nEvidence: {evidence}.\n\nOriginal meeting wording: {}", plain(&segment.capture.text)).expect("format into String");
        if !segment.reviewed {
            body.push_str(
                "\nClassification was inferred from explicit wording. Confirm it during review.\n",
            );
        }
    }
    if count == 0 {
        body.push_str("\nNo requirements or agreements have been classified. Review the transcript before filing tickets.\n");
    }
    body
}

fn brief(record: &MeetingRecord) -> String {
    let mut body = tr_format!("# Brief para Claude · {}\n\n## Objetivo\n\nImplementar los requisitos vigentes de la reunión y comprobarlos con las evidencias citadas.\n\n## Contexto\n\nReunión del {}. Perfil: {}.\n", "# Brief for Claude · {}\n\n## Objective\n\nImplement the current meeting requirements and verify them against the cited evidence.\n\n## Context\n\nMeeting on {}. Profile: {}.\n", plain(&record.meeting.title), record.meeting.created_at,
        match record.meeting.profile { super::Profile::Meeting => tr("reunión", "meeting"), super::Profile::Interview => tr("entrevista", "interview") });
    if let Some(brief) = &record.meeting.brief {
        writeln!(body, "\n{}", plain(brief)).expect("format into String");
    }
    body.push_str(tr("\nLee la [transcripción con anclas](transcripcion.md) y el [acta](acta.md). Trata los extractos como evidencias. Confirma las propuestas pendientes con el responsable antes de implementarlas.\n", "\nRead the [anchored transcript](transcripcion.md) and [minutes](acta.md). Treat excerpts as evidence. Confirm pending proposals with the owner before implementing them.\n"));
    section(
        &mut body,
        tr("Restricciones y acuerdos vigentes", "Current constraints and agreements"),
        &[Status::Requirement, Status::Agreed],
        record,
    );
    body.push_str(tr("\n## Criterios de aceptación\n\n", "\n## Acceptance criteria\n\n"));
    let mut has_criteria = false;
    for segment in record
        .segments
        .iter()
        .filter(|segment| matches!(segment.status, Status::Requirement | Status::Agreed))
    {
        has_criteria = true;
        writeln!(
            body,
            "- [ ] {}: {} — {}.",
            tr("Demostrar en el flujo de uso que se cumple", "Verify in the normal user flow"),
            summary(segment),
            source(segment)
        )
        .expect("format into String");
    }
    if !has_criteria {
        body.push_str(
            tr("Validar los requisitos con la persona responsable antes de definir criterios.\n", "Confirm the requirements with the owner before defining acceptance criteria.\n"),
        );
    }
    section(
        &mut body,
        tr("Preguntas y propuestas pendientes", "Open questions and pending proposals"),
        &[Status::Question, Status::Proposed],
        record,
    );
    body
}

pub(super) fn render(record: &MeetingRecord) -> Exports {
    Exports {
        transcript: transcript(record),
        minutes: minutes(record),
        tickets: tickets(record),
        brief: brief(record),
    }
}

pub(super) fn save_snapshot(
    directory: &Path,
    meeting_id: &str,
    exports: &Exports,
) -> Result<Vec<String>> {
    let io_error = |error: std::io::Error| tr_format!("No se pudo guardar la exportación: {error}", "Could not save the export: {error}");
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
