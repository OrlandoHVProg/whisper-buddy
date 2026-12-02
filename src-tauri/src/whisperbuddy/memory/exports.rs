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

fn channel(channel: Channel) -> &'static str {
    match channel {
        Channel::Mic => "Micrófono",
        Channel::System => "Audio remoto",
    }
}

fn speaker(segment: &Segment) -> String {
    plain(
        segment
            .capture
            .speaker
            .as_deref()
            .unwrap_or(match segment.capture.channel {
                Channel::Mic => "Yo",
                Channel::System => "Audio remoto",
            }),
    )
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
        " · revisar clasificación"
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
            write!(line, " · sustituye a {}", source(previous)).expect("format into String");
        }
    }
    if let Some(owner) = &segment.owner {
        write!(line, " · Responsable: {}", plain(owner)).expect("format into String");
    }
    if let Some(due) = &segment.due {
        write!(line, " · Fecha: {}", plain(due)).expect("format into String");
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
        body.push_str("Sin intervenciones clasificadas en esta sección.\n");
    }
}

fn transcript(record: &MeetingRecord) -> String {
    let mut body = format!(
        "# Transcripción · {}\n\n{}\n",
        plain(&record.meeting.title),
        record.meeting.created_at
    );
    let mut gaps = record.gaps.iter().peekable();
    let write_gap = |body: &mut String, gap: &super::Gap| {
        let end = gap
            .end_ms
            .map(time)
            .unwrap_or_else(|| "fin sin registrar".into());
        writeln!(
            body,
            "\n<a id=\"gap-{}\"></a>\n\n> **{}–{} · {} · hueco de captura** · {}",
            gap.id,
            time(gap.start_ms),
            end,
            channel(gap.channel),
            plain(&gap.reason)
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
        let channel = channel(segment.capture.channel);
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
    let mut body = format!(
        "# Acta · {}\n\n{}\n",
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
        write!(body, "\nEvento de calendario: {}", plain(label)).expect("format into String");
        if let Some(start) = start {
            write!(body, " · {start}").expect("format into String");
        }
        body.push('\n');
    }
    section(&mut body, "Requisitos", &[Status::Requirement], record);
    section(
        &mut body,
        "Acuerdos y decisiones vigentes",
        &[Status::Agreed],
        record,
    );
    section(&mut body, "Acciones", &[Status::Action], record);
    section(
        &mut body,
        "Propuestas pendientes",
        &[Status::Proposed],
        record,
    );
    section(&mut body, "Preguntas abiertas", &[Status::Question], record);
    section(
        &mut body,
        "Decisiones sustituidas",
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
    let mut body = format!("# Brief para Claude · {}\n\n## Objetivo\n\nImplementar los requisitos vigentes de la reunión y comprobarlos con las evidencias citadas.\n\n## Contexto\n\nReunión del {}. Perfil: {}.\n", plain(&record.meeting.title), record.meeting.created_at,
        match record.meeting.profile { super::Profile::Meeting => "reunión", super::Profile::Interview => "entrevista" });
    if let Some(brief) = &record.meeting.brief {
        writeln!(body, "\n{}", plain(brief)).expect("format into String");
    }
    body.push_str("\nLee la [transcripción con anclas](transcripcion.md) y el [acta](acta.md). Trata los extractos como evidencias. Confirma las propuestas pendientes con el responsable antes de implementarlas.\n");
    section(
        &mut body,
        "Restricciones y acuerdos vigentes",
        &[Status::Requirement, Status::Agreed],
        record,
    );
    body.push_str("\n## Criterios de aceptación\n\n");
    let mut has_criteria = false;
    for segment in record
        .segments
        .iter()
        .filter(|segment| matches!(segment.status, Status::Requirement | Status::Agreed))
    {
        has_criteria = true;
        writeln!(
            body,
            "- [ ] Demostrar en el flujo de uso que se cumple: {} — {}.",
            summary(segment),
            source(segment)
        )
        .expect("format into String");
    }
    if !has_criteria {
        body.push_str(
            "Validar los requisitos con la persona responsable antes de definir criterios.\n",
        );
    }
    section(
        &mut body,
        "Preguntas y propuestas pendientes",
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
    let io_error = |error: std::io::Error| format!("No se pudo guardar la exportación: {error}");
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
