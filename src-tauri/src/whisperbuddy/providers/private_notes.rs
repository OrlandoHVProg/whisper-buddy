//! Preparation notes mix what a candidate plans to say with what is only for them. Read the
//! documents of an interview once, before a question waits for them, and remember which
//! passages stay private. Only hashes and positions are kept, in memory.
use super::{
    audit_result, flash_lite, gemini_request, json, memory, read_text_response, response_model, retry_after, watch,
    ActiveRequest, GeminiCredential, Generation, Provider, Requests, Source, SourceKind, TextFailure, Value,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const WAIT: Duration = Duration::from_secs(60);
/// Nobody waits for this reading, so a busy provider gets more time than with a question.
const RETRY_DELAYS: [Duration; 4] = [Duration::from_secs(2), Duration::from_secs(6), Duration::from_secs(15), Duration::from_secs(30)];
const RETRY_AFTER: Duration = Duration::from_secs(120);
/// The part of the brief that an answer receives.
pub(super) const BRIEF_CHARS: usize = 3000;
const INSTRUCTIONS: &str = include_str!("private_notes.txt");

#[derive(Default)]
pub(super) struct PrivateNotes(Mutex<State>);

#[derive(Default)]
struct State {
    read: HashMap<[u8; 32], Vec<Range<usize>>>,
    failed: Option<Instant>,
}

/// The pages and the brief of one interview, grouped by document.
pub(super) struct Notes {
    pages: Vec<Source>,
    documents: Vec<(String, Vec<String>)>,
}

impl Notes {
    /// The authorized documents that an answer receives whole. A document that is too long
    /// for that is not preparation notes.
    pub(super) fn load(app: &AppHandle, record: &memory::Meeting) -> Result<Self, String> {
        Ok(Self::new(memory::interview_pages(app, record, "", true, Vec::new())?, record.brief.as_deref()))
    }

    fn new(pages: Vec<Source>, brief: Option<&str>) -> Self {
        let mut documents: Vec<(String, Vec<String>)> = Vec::new();
        let mut last = None;
        for page in &pages {
            if last != Some(&page.document_id) {
                documents.push((page.document_name.clone().unwrap_or_default(), Vec::new()));
                last = Some(&page.document_id);
            }
            if let Some((_, texts)) = documents.last_mut() {
                texts.push(page.text.clone());
            }
        }
        if let Some(brief) = brief.filter(|text| !pages.is_empty() && !text.trim().is_empty()) {
            documents.push(("Candidate's brief".into(), vec![brief.chars().take(BRIEF_CHARS).collect()]));
        }
        Self { pages, documents }
    }
}

fn hash(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

impl PrivateNotes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(super) fn covers(&self, notes: &Notes) -> bool {
        let state = self.state();
        notes.documents.iter().flat_map(|(_, texts)| texts).all(|text| state.read.contains_key(&hash(text)))
    }

    fn unread(&self, notes: &Notes) -> Vec<(String, Vec<String>)> {
        let state = self.state();
        if state.failed.is_some_and(|at| at.elapsed() < RETRY_AFTER) {
            return Vec::new();
        }
        notes.documents.iter()
            .filter(|(_, texts)| texts.iter().any(|text| !state.read.contains_key(&hash(text))))
            .cloned().collect()
    }

    /// The text without its private passages, and those passages.
    fn split(&self, text: &str) -> (String, Vec<String>) {
        let mut open = String::with_capacity(text.len());
        let mut kept = Vec::new();
        let mut start = 0;
        for range in self.state().read.get(&hash(text)).into_iter().flatten() {
            open.push_str(&text[start..range.start]);
            kept.push(text[range.clone()].trim().to_owned());
            start = range.end;
        }
        open.push_str(&text[start..]);
        (open, kept)
    }

    /// Take the private passages out of the numbered pages and the brief.
    pub(super) fn keep_back(&self, sources: &[Source], references: &mut [Value], brief: &mut Option<String>) -> Vec<Value> {
        let mut kept_back = Vec::new();
        // A passage keeps the number of its page, so it is cited like the rest. The brief has none.
        let mut keep = |text: &str, cite: Option<Value>| {
            let (open, private) = self.split(text);
            kept_back.extend(private.into_iter().map(|text| match &cite {
                Some(cite) => json!({"cite": cite, "text": text}),
                None => json!({"text": text}),
            }));
            open
        };
        for (source, reference) in sources.iter().zip(references).filter(|(source, _)| source.kind == SourceKind::Pdf) {
            reference["text"] = json!(keep(&source.text, Some(reference["cite"].clone())));
        }
        *brief = brief.take().map(|text| keep(&text, None));
        kept_back
    }

    #[cfg(test)]
    pub(super) fn mark(&self, text: &str, private: &[&str]) {
        let ranges = private.iter().map(|part| {
            let start = text.find(part).unwrap();
            start..start + part.len()
        }).collect();
        self.state().read.insert(hash(text), ranges);
    }
}

/// Sentences, list items and headings of a page, in order. Each one ends where the next starts.
fn sentences(text: &str) -> Vec<Range<usize>> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let width = lines.iter().map(|line| line.trim_end().chars().count()).max().unwrap_or(0);
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    let mut end = |at: usize| {
        let piece = &text[start..at];
        if piece.trim().is_empty() {
            if let Some(last) = found.last_mut() {
                last.end = at;
                start = at;
            }
        } else if !list_number(piece.trim()) {
            found.push(start..at);
            start = at;
        }
    };
    let mut offset = 0;
    for (i, line) in lines.iter().enumerate() {
        let mut chars = line.char_indices().peekable();
        let mut closing = false;
        while let Some((at, c)) = chars.next() {
            closing = matches!(c, '.' | '!' | '?' | '…' | ';') || closing && matches!(c, '"' | '»' | '”' | ')');
            if closing && chars.peek().is_none_or(|(_, next)| next.is_whitespace()) {
                end(offset + at + c.len_utf8());
            }
        }
        offset += line.len();
        // A line that stops short, or that a blank line or a new item follows, ends a passage.
        let short = line.trim_end().chars().count() * 5 < width * 3;
        if short || lines.get(i + 1).is_none_or(|next| next.trim().is_empty() || starts_item(next)) {
            end(offset);
        }
    }
    found
}

fn list_number(text: &str) -> bool {
    let digits = text.trim_end_matches(['.', ')']);
    digits.len() < text.len() && (1..=2).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

fn starts_item(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|word| matches!(word, "-" | "–" | "•" | "*") || list_number(word))
}

/// Where the words of `part` are in `text`, whatever the line breaks.
fn locate(text: &str, part: &str) -> Option<Range<usize>> {
    let part: Vec<char> = part.chars().filter(|c| !c.is_whitespace()).collect();
    if part.is_empty() {
        return None;
    }
    let letters: Vec<_> = text.char_indices().filter(|(_, c)| !c.is_whitespace()).collect();
    let found = letters.windows(part.len()).find(|window| window.iter().zip(&part).all(|((_, a), b)| a == b))?;
    let (last, c) = found[found.len() - 1];
    Some(found[0].0..last + c.len_utf8())
}

#[derive(Deserialize)]
struct Mark {
    sentence: usize,
    #[serde(default)]
    part: String,
}

/// The request text, and the position of each numbered sentence in its page.
fn numbered(documents: &[(String, Vec<String>)]) -> (Value, Vec<(&str, Range<usize>)>) {
    let mut index = Vec::new();
    let documents: Vec<_> = documents.iter().map(|(name, texts)| {
        let mut listed = Vec::new();
        for text in texts {
            for range in sentences(text) {
                let words = text[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
                index.push((text.as_str(), range));
                listed.push(format!("{}. {words}", index.len()));
            }
        }
        json!({"document": name.rsplit(['/', '\\']).next(), "sentences": listed})
    }).collect();
    (json!({"documents": documents}), index)
}

/// `None` if the output does not refer to these sentences.
fn private_ranges(output: &str, index: &[(&str, Range<usize>)]) -> Option<HashMap<[u8; 32], Vec<Range<usize>>>> {
    let marks: Vec<Mark> = serde_json::from_str(output.trim()).ok()?;
    let mut private: HashMap<[u8; 32], Vec<Range<usize>>> =
        index.iter().map(|(text, _)| (hash(text), Vec::new())).collect();
    for mark in marks {
        let (text, range) = index.get(mark.sentence.checked_sub(1)?)?;
        // A quote that is not literal keeps the whole sentence back.
        let part = locate(&text[range.clone()], &mark.part)
            .map_or(range.clone(), |part| range.start + part.start..range.start + part.end);
        private.entry(hash(text)).or_default().push(part);
    }
    for ranges in private.values_mut() {
        ranges.sort_by_key(|range| (range.start, range.end));
        ranges.dedup_by(|next, last| {
            let joined = next.start <= last.end;
            if joined {
                last.end = last.end.max(next.end);
            }
            joined
        });
    }
    Some(private)
}

fn body(model: &str, documents: &Value) -> Value {
    let mut config = json!({
        "maxOutputTokens": 8192, "responseMimeType": "application/json",
        "responseJsonSchema": {"type": "array", "items": {
            "type": "object", "required": ["sentence", "part"],
            "properties": {"sentence": {"type": "integer"}, "part": {"type": "string"}},
        }},
    });
    if flash_lite(model) || model == "gemini-3.8-flash" {
        config["thinkingConfig"] = json!({"thinkingLevel": "MEDIUM"});
    }
    json!({
        "systemInstruction": {"parts": [{"text": INSTRUCTIONS.trim()}]},
        "contents": [{"role": "user", "parts": [{"text": documents.to_string()}]}],
        "generationConfig": config,
    })
}

/// Read what is left to read, without delaying the caller.
pub(super) fn read_in_background(app: &AppHandle, meeting_id: &str) {
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = read(&app, &id).await {
            log::warn!("Could not read the interview documents: {error}");
        }
    });
}

async fn read(app: &AppHandle, meeting_id: &str) -> Result<(), String> {
    let state = app.state::<Requests>();
    // Registered like a question, so a change of provider or a deletion also cancels it.
    let request_id = format!("private-notes-{meeting_id}");
    let (model, notes, documents, mut cancelled) = {
        let mut requests = state.active.lock().await;
        let record = memory::meeting_for(app, meeting_id)?;
        if requests.contains_key(&request_id) || record.profile != memory::Profile::Interview
            || record.options.provider != Some(Provider::GeminiFlash)
        {
            return Ok(());
        }
        let model = response_model(Provider::GeminiFlash, record.options.response_model.as_deref())?;
        let notes = Notes::load(app, &record)?;
        let documents = state.private_notes.unread(&notes);
        if documents.is_empty() {
            return Ok(());
        }
        let (cancel, cancelled) = watch::channel(false);
        requests.insert(request_id.clone(), ActiveRequest {
            meeting_id: meeting_id.to_owned(), previous_meeting_id: None, automatic: false, has_audio: false, cancel,
        });
        (model, notes, documents, cancelled)
    };
    let start = Instant::now();
    let (request, index) = numbered(&documents);
    let mut attempts: Vec<u64> = Vec::new();
    let reading = async {
        loop {
            attempts.push(start.elapsed().as_millis() as u64);
            let result = tokio::time::timeout(WAIT, exchange(app, meeting_id, &model, &notes, &request)).await
                .unwrap_or_else(|_| Err(TextFailure::new("", "timed_out", 0)));
            let Some(delay) = result.as_ref().err().and_then(|failure| retry_delay(failure, attempts.len())) else {
                return result;
            };
            tokio::time::sleep(delay).await;
        }
    };
    let result = tokio::select! {
        biased;
        _ = cancelled.changed() => None,
        result = reading => Some(result),
    };
    state.active.lock().await.remove(&request_id);
    let Some(result) = result else { return Ok(()) };
    let (outcome, status, usage, private) = match result {
        Err(failure) => (failure.kind, failure.provider_status.or(failure.http_status), None, None),
        Ok(generated) => match private_ranges(&generated.text, &index) {
            Some(private) => ("read", None, generated.usage, Some(private)),
            None => ("invalid", None, generated.usage, None),
        },
    };
    let passages = private.as_ref().map(|private| private.values().map(Vec::len).sum::<usize>());
    {
        let mut state = state.private_notes.state();
        state.failed = private.is_none().then(Instant::now);
        state.read.extend(private.into_iter().flatten());
    }
    audit_result(app, meeting_id, json!({
        "provider": Provider::GeminiFlash, "model": model, "purpose": "private_notes", "outcome": outcome,
        "httpStatus": status, "elapsedMs": start.elapsed().as_millis() as u64, "attemptStartedMs": attempts, "documents": documents.len(),
        "sentences": index.len(), "privatePassages": passages, "usage": usage,
    }))
}

/// One request, with the permissions checked again.
async fn exchange(app: &AppHandle, meeting_id: &str, model: &str, notes: &Notes, request: &Value) -> Result<Generation, TextFailure> {
    let state = app.state::<Requests>();
    let start = Instant::now();
    let _gate = state.flash_availability.begin(model, start)?;
    let unprepared = |message: String| TextFailure::new(message, "configuration", 0);
    let key = app.state::<GeminiCredential>().authorized_key().await.map_err(unprepared)?;
    let mut attachments = memory::attachments::Attachments::default();
    attachments.include(&notes.pages);
    if !attachments.authorized(app, meeting_id, true) {
        return Err(TextFailure::new("", "source_changed", 0));
    }
    let client = state.flash_http().map_err(unprepared)?;
    let response = gemini_request(&client, model, &key, body(model, request)).map_err(unprepared)?
        .send().await.map_err(|_| TextFailure::new("", "connection", 0))?;
    let hint = retry_after(response.headers());
    read_text_response(response, Provider::GeminiFlash, |_| {}, start).await.map_err(|mut failure| {
        failure.retry_after = hint;
        failure
    })
}

/// How long to wait before asking again. `None` if another request would fail the same way.
fn retry_delay(failure: &TextFailure, attempts: usize) -> Option<Duration> {
    let busy = matches!(failure.provider_status.or(failure.http_status), Some(500 | 502 | 503 | 504));
    if !busy && !matches!(failure.kind, "connection" | "model_cooldown") {
        return None;
    }
    let delay = *RETRY_DELAYS.get(attempts.checked_sub(1)?)?;
    Some(delay.max(failure.retry_after.unwrap_or_default())).filter(|delay| *delay <= WAIT)
}

/// Notes from other places are not read beforehand.
pub(super) fn only_from(sources: &[Source]) -> bool {
    sources.iter().all(|source| match source.kind {
        SourceKind::Obsidian => false,
        SourceKind::Pdf => source.meeting_id.is_none(),
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisperbuddy::providers::tests::interview_page;

    fn pieces(text: &str) -> Vec<&str> {
        sentences(text).into_iter().map(|range| text[range].trim()).collect()
    }

    #[test]
    fn splits_wrapped_lines_lists_and_headings_without_losing_text() {
        let page = "Salary\nAsk for 41.200 euros, which is what the\nadvert says; that is the figure. Under 38.000 I\nwould not move!\n\n1. Bring the badge\n2. Say \"I like it here.\" Then stop\n- ¿Preguntar por los turnos? Sí";
        assert_eq!(pieces(page), [
            "Salary", "Ask for 41.200 euros, which is what the\nadvert says;", "that is the figure.",
            "Under 38.000 I\nwould not move!", "1. Bring the badge", "2. Say \"I like it here.\"", "Then stop",
            "- ¿Preguntar por los turnos?", "Sí",
        ]);
        let joined: String = sentences(page).into_iter().map(|range| &page[range]).collect();
        assert_eq!(joined, page);
        assert!(sentences("").is_empty() && sentences(" \n ").is_empty());
    }

    #[test]
    fn keeps_back_the_marked_part_or_the_whole_sentence() {
        let page = "Ask for the late shift, but the early\none would do. Mention the boat licence.";
        let documents = [("/private/notes.pdf".to_owned(), vec![page.to_owned()])];
        let (request, index) = numbered(&documents);
        assert_eq!(request["documents"][0], json!({"document": "notes.pdf", "sentences": [
            "1. Ask for the late shift, but the early one would do.", "2. Mention the boat licence."]}));
        let notes = PrivateNotes::default();
        for (output, open, kept) in [
            (json!([{"sentence": 1, "part": "but the early one would do"}]),
                "Ask for the late shift, . Mention the boat licence.", vec!["but the early\none would do"]),
            (json!([{"sentence": 2, "part": "the plane licence"}]),
                "Ask for the late shift, but the early\none would do.", vec!["Mention the boat licence."]),
            (json!([]), page, vec![]),
        ] {
            notes.state().read = private_ranges(&output.to_string(), &index).unwrap();
            assert_eq!(notes.split(page), (open.to_owned(), kept.into_iter().map(str::to_owned).collect()));
        }
        assert_eq!(notes.split("Another page").1.len(), 0);
        for output in ["[{\"sentence\": 3, \"part\": \"\"}]", "[{\"sentence\": 0, \"part\": \"\"}]", "None.", ""] {
            assert!(private_ranges(output, &index).is_none(), "{output}");
        }
    }

    #[test]
    fn asks_again_only_while_the_provider_is_busy() {
        let failed = |kind, status: Option<u16>, wait: Option<u64>| {
            let mut failure = TextFailure::new("", kind, 0);
            failure.http_status = status;
            failure.retry_after = wait.map(Duration::from_secs);
            failure
        };
        let busy = failed("http", Some(503), None);
        let waits: Vec<_> = (1..=RETRY_DELAYS.len() + 1).map(|attempts| retry_delay(&busy, attempts)).collect();
        assert_eq!(waits[..RETRY_DELAYS.len()], RETRY_DELAYS.map(Some));
        assert_eq!(waits.last(), Some(&None));
        assert_eq!(retry_delay(&failed("http", Some(503), Some(20)), 1), Some(Duration::from_secs(20)));
        assert_eq!(retry_delay(&failed("http", Some(503), Some(600)), 1), None);
        assert!(retry_delay(&failed("connection", None, None), 1).is_some());
        for failure in [failed("http", Some(429), Some(5)), failed("http", Some(400), None), failed("http", Some(403), None),
            failed("source_changed", None, None), failed("configuration", None, None), failed("timed_out", None, None)] {
            assert_eq!(retry_delay(&failure, 1), None, "{}", failure.kind);
        }
        // An error inside an accepted stream carries the status of the provider.
        let mut inside = failed("provider_event", Some(200), None);
        inside.provider_status = Some(503);
        assert!(retry_delay(&inside, 2).is_some());
    }

    #[test]
    fn reads_each_document_once_and_waits_after_a_failure() {
        let notes = Notes::new(vec![
            interview_page("cv", "cv.pdf", 1, "Porter."), interview_page("cv", "cv.pdf", 2, "Gardener."),
            interview_page("notes", "notes.pdf", 1, "Smile."),
        ], Some("Sound calm."));
        let reader = PrivateNotes::default();
        assert!(!reader.covers(&notes));
        assert_eq!(reader.unread(&notes).len(), 3);
        for text in ["Porter.", "Gardener.", "Sound calm."] {
            reader.mark(text, &[]);
        }
        assert_eq!(reader.unread(&notes), [("notes.pdf".to_owned(), vec!["Smile.".to_owned()])]);
        reader.state().failed = Some(Instant::now());
        assert!(reader.unread(&notes).is_empty() && !reader.covers(&notes));
        reader.mark("Smile.", &["Smile."]);
        assert!(reader.covers(&notes));
        assert!(Notes::new(Vec::new(), Some("Sound calm.")).documents.is_empty());
    }
}
