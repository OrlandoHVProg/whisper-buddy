use super::{excerpt, fold, key, phrase_in, uncertain, Channel, Point, Segment, Status, FINAL_POINTS};

const COMMIT_PREFIXES: &[&str] = &[
    "voy a ",
    "me comprometo a ",
    "i will ",
    "i'll ",
    "i’ll ",
    "i am going to ",
    "i'm going to ",
    "i’m going to ",
    "we will ",
];

const TASK_VERBS: &[&str] = &[
    "actualizar",
    "agregar",
    "agregarlo",
    "agregarlos",
    "analizar",
    "comprobar",
    "confirmar",
    "corregir",
    "crear",
    "dejar",
    "desplegar",
    "documentar",
    "enviar",
    "implementar",
    "investigar",
    "preparar",
    "presentar",
    "probar",
    "publicar",
    "revisar",
    "subir",
    "validar",
    "add",
    "analyse",
    "analyze",
    "check",
    "confirm",
    "deploy",
    "document",
    "fix",
    "implement",
    "investigate",
    "prepare",
    "present",
    "publish",
    "review",
    "send",
    "share",
    "test",
    "update",
    "upload",
    "validate",
];

const ACCESS: &[(&str, &str)] = &[
    ("tengo permiso", "no tengo permiso"),
    ("tenemos permiso", "no tenemos permiso"),
    ("tengo acceso", "no tengo acceso"),
    ("tenemos acceso", "no tenemos acceso"),
    ("i have permission", "i don t have permission"),
    ("we have permission", "we don t have permission"),
    ("i have access", "i don t have access"),
    ("we have access", "we don t have access"),
];

pub(super) struct Evidence {
    commitments: Vec<Point>,
    corrections: Vec<Point>,
    wrap_up: Option<i64>,
}

impl Evidence {
    pub(super) fn gather(segments: &[Segment]) -> Self {
        let normalized: Vec<_> = segments.iter().map(|row| fold(&row.capture.text)).collect();
        let commitments = segments
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let text = &row.capture.text;
                let words = &normalized[index];
                if row.reviewed
                    || uncertain(words)
                    || ["eventualmente", "eventually"]
                        .iter()
                        .any(|phrase| phrase_in(phrase, words))
                {
                    return None;
                }
                let (title, quote) = explicit_commitment(text)?;
                let owner = row.capture.speaker.clone().filter(|name| {
                    !matches!(
                        fold(name).as_str(),
                        "" | "tu" | "yo" | "invitado" | "guest" | "you"
                    )
                });
                let mut turns = vec![index + 1];
                // The earlier petition explains what a later «haré esa revisión» refers to.
                if ["esa revision", "that review"]
                    .iter()
                    .any(|phrase| phrase_in(phrase, words))
                {
                    let related = (0..index).rev().take(4).find(|previous| {
                        row.capture.start_ms - segments[*previous].capture.start_ms <= 30_000
                            && row.capture.channel != segments[*previous].capture.channel
                            && ["revisen", "revisar", "revision", "review"]
                                .iter()
                                .any(|term| phrase_in(term, &normalized[*previous]))
                    });
                    if let Some(related) = related {
                        turns.push(related + 1);
                    }
                }
                Some(Point {
                    status: Status::Action,
                    text: title,
                    turns,
                    quote: Some(quote),
                    owner,
                    due: None,
                })
            })
            .collect();

        let corrections = segments
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let words = &normalized[index];
                let &(before, after) = ACCESS.iter().find(|(_, after)| phrase_in(after, words))?;
                let earlier = (0..index).rev().take(6).find(|previous| {
                    let prior = &segments[*previous];
                    row.capture.start_ms - prior.capture.start_ms <= 45_000
                        && same_speaker(row, prior)
                        && phrase_in(before, &normalized[*previous])
                        && !phrase_in(after, &normalized[*previous])
                })?;
                Some(Point {
                    status: Status::Unreviewed,
                    text: "La tarea quedó bloqueada al comprobar que faltaban permisos.".into(),
                    turns: vec![index + 1, earlier + 1],
                    quote: Some(after.into()),
                    owner: None,
                    due: None,
                })
            })
            .collect();

        let wrap_up = segments.last().and_then(|last| {
            segments
                .iter()
                .zip(&normalized)
                .rev()
                .take_while(|(row, _)| last.capture.start_ms - row.capture.start_ms <= 150_000)
                .find(|(_, words)| {
                    [
                        "eso es todo por hoy",
                        "damos por cerrada la reunion",
                        "cerramos la reunion",
                        "that s all for today",
                        "let s wrap up",
                    ]
                    .iter()
                    .any(|phrase| phrase_in(phrase, words))
                        || (words.starts_with("ya ")
                            && words.ends_with(" estariamos")
                            && words.split_whitespace().count() <= 8)
                })
                .map(|(row, _)| row.capture.start_ms + 15_000)
        });
        Self {
            commitments,
            corrections,
            wrap_up,
        }
    }

    pub(super) fn reconcile(&self, points: &mut Vec<Point>, segments: &[Segment]) {
        points.retain(|point| {
            let primary = point.turns[0];
            let blocked = point.status == Status::Action
                && self
                    .corrections
                    .iter()
                    .any(|correction| correction.turns[1] == primary);
            let post_close = matches!(
                point.status,
                Status::Unreviewed | Status::Proposed | Status::Question
            ) && self.wrap_up.is_some_and(|end| {
                point
                    .turns
                    .iter()
                    .all(|id| segments[id - 1].capture.start_ms > end)
            });
            !blocked && !post_close
        });
    }

    pub(super) fn join(&self, points: &mut Vec<Point>, segments: &[Segment]) {
        self.reconcile(points, segments);
        for point in self.corrections.iter().chain(&self.commitments) {
            // Prefer a model's synthesis of the same commitment or blocker to its literal fallback.
            let primary = point.turns[0];
            if let Some(existing) = points.iter_mut().find(|existing| {
                existing.status == point.status && existing.turns.contains(&primary)
            }) {
                if point.status == Status::Unreviewed
                    && point
                        .quote
                        .as_deref()
                        .is_some_and(|quote| fold(quote) == fold(&existing.text))
                {
                    existing.text.clone_from(&point.text);
                }
                for id in &point.turns {
                    if existing.turns.len() < 3 && !existing.turns.contains(id) {
                        existing.turns.push(*id);
                    }
                }
            } else {
                points.push(point.clone());
            }
        }
        self.reconcile(points, segments);
    }

    pub(super) fn finish(&self, points: &mut Vec<Point>, segments: &[Segment]) {
        self.join(points, segments);
        // Preserve decisions and actions when a provider used the whole output space for topics.
        while points.len() > FINAL_POINTS {
            let passive = points.iter().rposition(|point| {
                point.status == Status::Unreviewed && !self.corrections.contains(point)
            });
            points.remove(passive.unwrap_or(points.len() - 1));
        }
    }
}

fn same_speaker(left: &Segment, right: &Segment) -> bool {
    left.capture.channel == right.capture.channel
        && (left.capture.channel == Channel::Mic
            || left
                .capture
                .speaker
                .as_ref()
                .is_some_and(|name| right.capture.speaker.as_ref() == Some(name)))
}

fn explicit_commitment(text: &str) -> Option<(String, String)> {
    let ascii = text.to_ascii_lowercase();
    for prefix in COMMIT_PREFIXES {
        for (index, _) in ascii.match_indices(prefix) {
            if index != 0
                && ascii[..index]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric)
            {
                continue;
            }
            // Spanish «sí voy a» is an explicit affirmation. Folding accents
            // here would turn it into the conditional «si voy a».
            let before = key(&text[..index]);
            if ["no", "not", "si", "if"]
                .contains(&before.split_whitespace().last().unwrap_or_default())
            {
                continue;
            }
            let start = index + prefix.len();
            let tail = text[start..].trim_start();
            let start = text.len() - tail.len();
            let tail = tail.split([',', '.', '?', '!', ';']).next()?.trim_end();
            let end = [" y ahi ", " y ahí ", " ah ", " a ver que ", " a ver qué "]
                .iter()
                .filter_map(|part| tail.to_ascii_lowercase().find(part))
                .min()
                .unwrap_or(tail.len());
            let tail = tail[..end].trim().trim_end_matches(',');
            let words = fold(tail);
            let verb = words.split_whitespace().next()?;
            let follow_up = ["hacer esa revision", "do that review"]
                .iter()
                .any(|phrase| words.starts_with(phrase));
            if !(TASK_VERBS.contains(&verb) || follow_up) || words.split_whitespace().count() < 3 {
                continue;
            }
            let mut previous = "";
            let cleaned = tail
                .split_whitespace()
                .filter(|word| {
                    let retain = *word != previous;
                    previous = word;
                    retain
                })
                .collect::<Vec<_>>()
                .join(" ");
            let title = if let Some(rest) = cleaned.strip_prefix("presentar eso ") {
                format!("Presentar lo discutido {rest}")
            } else {
                let mut chars = cleaned.chars();
                format!("{}{}", chars.next()?.to_uppercase(), chars.as_str())
            };
            let quote = excerpt(&text[index..start + tail.len()], 210);
            return Some((excerpt(&title, 260), quote));
        }
    }
    None
}
