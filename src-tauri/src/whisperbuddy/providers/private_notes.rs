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
const BRIEF_CHARS: usize = 3000;
const INSTRUCTIONS: &str = include_str!("private_notes.txt");

#[derive(Default)]
pub(super) struct PrivateNotes(Mutex<State>);

/// The private passages of each page that was read, by the hash of its document and its text.
type Passages = HashMap<[u8; 32], Vec<Range<usize>>>;

#[derive(Default)]
struct State {
    read: Passages,
    failed: Option<Instant>,
}

/// The pages and the brief of one interview, grouped by document.
pub(super) struct Notes {
    pages: Vec<Source>,
    documents: Vec<Document>,
}

#[derive(Clone, Debug, PartialEq)]
struct Document {
    /// The brief has none.
    id: String,
    name: String,
    pages: Vec<String>,
}

impl Document {
    fn hashes(&self) -> impl Iterator<Item = [u8; 32]> + '_ {
        self.pages.iter().map(|page| hash(&self.id, page))
    }
}

/// What was taken out of the evidence of an answer.
pub(super) struct KeptBack {
    pub(super) passages: Vec<Value>,
    /// The sources that were not read beforehand, by their cite.
    pub(super) not_sorted: Vec<Value>,
}

impl Notes {
    /// The authorized documents that are short enough to be preparation notes.
    pub(super) fn load(app: &AppHandle, record: &memory::Meeting) -> Result<Self, String> {
        Ok(Self::new(memory::interview_pages(app, record, "", true, Vec::new())?, record.brief.as_deref()))
    }

    fn new(pages: Vec<Source>, brief: Option<&str>) -> Self {
        let mut documents: Vec<Document> = Vec::new();
        for page in &pages {
            let id = page.document_id.clone().unwrap_or_default();
            match documents.last_mut() {
                Some(document) if document.id == id => document.pages.push(page.text.clone()),
                _ => documents.push(Document { id, name: page.document_name.clone().unwrap_or_default(), pages: vec![page.text.clone()] }),
            }
        }
        if let Some(brief) = brief.filter(|text| !text.trim().is_empty()) {
            documents.push(Document { id: String::new(), name: "Candidate's brief".into(), pages: vec![brief_sent(brief)] });
        }
        Self { pages, documents }
    }
}

/// The part of the brief that an answer receives.
pub(super) fn brief_sent(text: &str) -> String {
    text.chars().take(BRIEF_CHARS).collect()
}

/// The same page can mean something else in another document.
fn hash(document: &str, text: &str) -> [u8; 32] {
    Sha256::new().chain_update(document).chain_update([0]).chain_update(text).finalize().into()
}

impl PrivateNotes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn unread(&self, notes: &Notes) -> Vec<Document> {
        let state = self.state();
        if state.failed.is_some_and(|at| at.elapsed() < RETRY_AFTER) {
            return Vec::new();
        }
        notes.documents.iter()
            .filter(|document| document.hashes().any(|page| !state.read.contains_key(&page)))
            .cloned().collect()
    }

    /// The text without its private passages, and those passages. `None` if it was not read.
    fn split(&self, document: &str, text: &str) -> Option<(String, Vec<String>)> {
        let mut open = String::with_capacity(text.len());
        let mut kept = Vec::new();
        let mut start = 0;
        for range in self.state().read.get(&hash(document, text))? {
            open.push_str(&text[start..range.start]);
            kept.push(text[range.clone()].trim().to_owned());
            start = range.end;
        }
        open.push_str(&text[start..]);
        Some((open, kept))
    }

    pub(super) fn holds_private(&self, document: &str, text: &str) -> bool {
        self.split(document, text).is_some_and(|(_, private)| !private.is_empty())
    }

    /// For the answers without a place for what is kept back, such as the ones about code.
    /// An excerpt goes out with its page, because nothing says where it was cut.
    pub(super) fn leave_out(&self, notes: &Notes, sources: &mut Vec<Source>, brief: &mut Option<String>) {
        sources.retain(|source| source.kind != SourceKind::Pdf || !notes.pages.iter().any(|page| {
            page.document_id == source.document_id && page.page == source.page
                && self.holds_private(page.document_id.as_deref().unwrap_or_default(), &page.text)
        }));
        if let Some((open, _)) = brief.as_deref().and_then(|text| self.split("", &brief_sent(text))) {
            *brief = Some(open).filter(|text| !text.trim().is_empty());
        }
    }

    /// Take the private passages out of the numbered pages and the brief. `None` if none was read.
    pub(super) fn keep_back(&self, sources: &[Source], references: &mut [Value], brief: &mut Option<String>) -> Option<KeptBack> {
        let mut kept_back = KeptBack { passages: Vec::new(), not_sorted: Vec::new() };
        let mut read = false;
        // A passage keeps the number of its page, so it is cited like the rest. The brief has none.
        for (source, reference) in sources.iter().zip(references) {
            let sorted = match source.kind {
                SourceKind::Pdf => self.split(source.document_id.as_deref().unwrap_or_default(), &source.text),
                // Notes from other places are not read beforehand.
                SourceKind::Obsidian => None,
                _ => continue,
            };
            let cite = reference["cite"].clone();
            let Some((open, private)) = sorted else {
                kept_back.not_sorted.push(cite);
                continue;
            };
            read = true;
            reference["text"] = json!(open);
            kept_back.passages.extend(private.into_iter().map(|text| json!({"cite": cite, "text": text})));
        }
        if let Some(text) = brief.as_mut().filter(|text| !text.trim().is_empty()) {
            if let Some((open, private)) = self.split("", text) {
                read = true;
                *text = open;
                kept_back.passages.extend(private.into_iter().map(|text| json!({"text": text})));
            } else {
                kept_back.not_sorted.push(json!("brief"));
            }
        }
        read.then_some(kept_back)
    }

    #[cfg(test)]
    pub(super) fn mark(&self, document: &str, text: &str, private: &[&str]) {
        let ranges = private.iter().map(|part| {
            let start = text.find(part).unwrap();
            start..start + part.len()
        }).collect();
        self.state().read.insert(hash(document, text), ranges);
    }
}

/// Sentences, list items and headings of a page, in order. Each one ends where the next starts.
/// A page with hardly any punctuation is a list of lines.
fn sentences(text: &str) -> Vec<Range<usize>> {
    let found = passages(text, false);
    let marked = found.iter().filter(|range| closes(text[(*range).clone()].trim_end())).count();
    if marked * 3 < text.lines().filter(|line| !line.trim().is_empty()).count() { passages(text, true) } else { found }
}

fn closes(text: &str) -> bool {
    text.trim_end_matches(['"', '»', '”', ')']).ends_with(['.', '!', '?', '…', ';'])
}

fn passages(text: &str, by_line: bool) -> Vec<Range<usize>> {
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
        if by_line || short || lines.get(i + 1).is_none_or(|next| next.trim().is_empty() || starts_item(next)) {
            end(offset);
        }
    }
    // A number at the end is not the start of an item.
    if !text[start..].trim().is_empty() {
        found.push(start..text.len());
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

/// What the interviewer may hear of a sentence.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Hear {
    All,
    Part,
    None,
}

#[derive(Deserialize, PartialEq)]
struct Decision {
    id: usize,
    hear: Hear,
    #[serde(default)]
    say: String,
}

#[derive(Deserialize)]
struct Decided {
    document: usize,
    shared: bool,
    sentences: Vec<Decision>,
}

/// A numbered sentence: its document, its page with the text, and its position there.
struct Sentence<'a> {
    document: usize,
    page: [u8; 32],
    text: &'a str,
    range: Range<usize>,
}

/// The request text, and each numbered sentence.
fn numbered(documents: &[Document]) -> (Value, Vec<Sentence<'_>>) {
    let mut index = Vec::new();
    let documents: Vec<_> = documents.iter().enumerate().map(|(i, document)| {
        let mut listed = Vec::new();
        for (text, page) in document.pages.iter().zip(document.hashes()) {
            for range in sentences(text) {
                let words = text[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
                index.push(Sentence { document: i + 1, page, text, range });
                listed.push(format!("{}. {words}", index.len()));
            }
        }
        json!({"document": i + 1, "name": document.name.rsplit(['/', '\\']).next(), "sentences": listed})
    }).collect();
    (json!({"documents": documents}), index)
}

/// The private passages of each page, and how many sentences were left undecided. Those stay
/// private, because nothing says that they can be heard. `None` if the output does not decide
/// about these documents.
fn private_ranges(output: &str, documents: usize, index: &[Sentence]) -> Option<(Passages, usize)> {
    let decided: Vec<Decided> = serde_json::from_str(output.trim()).ok()?;
    let mut shared = vec![None; documents];
    let mut decisions: Vec<Option<Decision>> = index.iter().map(|_| None).collect();
    for document in decided {
        let known = shared.get_mut(document.document.checked_sub(1)?)?;
        let own = index.iter().any(|sentence| sentence.document == document.document);
        if known.replace(document.shared).is_some() || (!document.shared && own && document.sentences.is_empty()) {
            return None;
        }
        for decision in document.sentences {
            let at = decision.id.checked_sub(1)?;
            if index.get(at)?.document != document.document {
                return None;
            }
            // Two decisions about one sentence: only what both let hear.
            decisions[at] = Some(match decisions[at].take() {
                Some(last) if last == decision || decision.hear == Hear::All => last,
                Some(last) if last.hear != Hear::All => Decision { hear: Hear::None, ..decision },
                _ => decision,
            });
        }
    }
    let shared: Vec<bool> = shared.into_iter().collect::<Option<_>>()?;
    let mut private: Passages = index.iter().map(|sentence| (sentence.page, Vec::new())).collect();
    let mut undecided = 0;
    for (sentence, decision) in index.iter().zip(decisions) {
        let Range { start, end } = sentence.range;
        let (nothing, all) = (end..end, start..end);
        let kept = match &decision {
            Some(Decision { hear: Hear::All, .. }) => [nothing.clone(), nothing],
            // A quote that is not literal keeps the whole sentence back.
            Some(Decision { hear: Hear::Part, say, .. }) => match locate(&sentence.text[start..end], say) {
                Some(open) => [start..start + open.start, start + open.end..end],
                None => [all, nothing],
            },
            Some(_) => [all, nothing],
            None if shared[sentence.document - 1] => [nothing.clone(), nothing],
            None => {
                undecided += 1;
                [all, nothing]
            }
        };
        private.entry(sentence.page).or_default()
            .extend(kept.into_iter().filter(|range| sentence.text[range.clone()].contains(char::is_alphanumeric)));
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
    Some((private, undecided))
}

fn body(model: &str, documents: &Value) -> Value {
    let mut config = json!({
        "maxOutputTokens": 32768, "responseMimeType": "application/json",
        "responseJsonSchema": {"type": "array", "items": {
            "type": "object", "required": ["document", "shared", "sentences"],
            "properties": {"document": {"type": "integer"}, "shared": {"type": "boolean"}, "sentences": {"type": "array", "items": {
                "type": "object", "required": ["id", "hear"],
                "properties": {"id": {"type": "integer"}, "hear": {"type": "string", "enum": ["all", "part", "none"]}, "say": {"type": "string"}},
            }}},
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
    // Most questions find everything read. They do not hold the other requests to check it.
    if state.private_notes.unread(&Notes::load(app, &memory::meeting_for(app, meeting_id)?)?).is_empty() {
        return Ok(());
    }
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
    let Some(result) = result else {
        state.active.lock().await.remove(&request_id);
        return Ok(());
    };
    let (outcome, status, usage, private, undecided) = match result {
        Err(failure) => (failure.kind, failure.provider_status.or(failure.http_status), None, None, None),
        Ok(generated) => match private_ranges(&generated.text, documents.len(), &index) {
            Some((private, undecided)) => ("read", None, generated.usage, Some(private), Some(undecided)),
            None => ("invalid", None, generated.usage, None, None),
        },
    };
    let passages = private.as_ref().map(|private| private.values().map(Vec::len).sum::<usize>());
    {
        let mut state = state.private_notes.state();
        state.failed = private.is_none().then(Instant::now);
        state.read.extend(private.into_iter().flatten());
    }
    // Only now, so that a question in between does not read the same again.
    state.active.lock().await.remove(&request_id);
    audit_result(app, meeting_id, json!({
        "provider": Provider::GeminiFlash, "model": model, "purpose": "private_notes", "outcome": outcome,
        "httpStatus": status, "elapsedMs": start.elapsed().as_millis() as u64, "attemptStartedMs": attempts, "documents": documents.len(),
        "sentences": index.len(), "privatePassages": passages, "undecided": undecided, "usage": usage,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisperbuddy::providers::tests::interview_page;

    fn document(id: &str, name: &str, pages: &[&str]) -> Document {
        Document { id: id.into(), name: name.into(), pages: pages.iter().map(|&page| page.to_owned()).collect() }
    }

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
        // A number that ends a page is not the start of an item.
        assert_eq!(pieces("My lowest fee\n42."), ["My lowest fee", "42."]);
    }

    #[test]
    fn each_line_is_a_passage_when_notes_have_no_punctuation() {
        let page = "ask for the late shift every week\nthe early shift would also be fine\nnever mention the broken window\nTwo days to hand over the keys";
        assert_eq!(pieces(page), page.lines().collect::<Vec<_>>());
        // Wrapped sentences stay whole, also when a name starts the next line.
        let page = "I asked the manager of the shop to talk with\nMarta about the shifts, and we agreed on a new\ntable. It worked.";
        assert_eq!(pieces(page).len(), 2);
    }

    #[test]
    fn keeps_back_what_is_not_decided_as_heard() {
        let page = "Ask for the late shift, but the early\none would do. Mention the boat licence. Smile!";
        let documents = [document("cv", "/files/cv.pdf", &["Porter."]), document("notes", "/private/notes.pdf", &[page])];
        let (request, index) = numbered(&documents);
        assert_eq!(request["documents"][1], json!({"document": 2, "name": "notes.pdf", "sentences": [
            "2. Ask for the late shift, but the early one would do.", "3. Mention the boat licence.", "4. Smile!"]}));
        let notes = PrivateNotes::default();
        let read = |shared: bool, sentences: Value| private_ranges(&json!([
            {"document": 2, "shared": shared, "sentences": sentences}, {"document": 1, "shared": true, "sentences": []},
        ]).to_string(), documents.len(), &index);
        let all = |id: usize| json!({"id": id, "hear": "all"});
        for (sentences, open, kept, left) in [
            (json!([{"id": 2, "hear": "part", "say": "Ask for the late shift"}, all(3), all(4)]),
                "Ask for the late shift Mention the boat licence. Smile!", vec![", but the early\none would do."], 0),
            (json!([all(2), {"id": 3, "hear": "part", "say": "the plane licence"}, all(4)]),
                "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 0),
            // The full stop that is left out of a quote is not a private passage.
            (json!([{"id": 2, "hear": "part", "say": "Ask for the late shift, but the early one would do"}, all(3), all(4)]), page, vec![], 0),
            (json!([all(2), {"id": 3, "hear": "none"}, all(3), all(4)]),
                "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 0),
            (json!([all(2), all(3), {"id": 3, "hear": "none"}, all(4)]),
                "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 0),
            // Two quotes that differ do not add up.
            (json!([{"id": 2, "hear": "part", "say": "Ask for the late shift"}, {"id": 2, "hear": "part", "say": "the early one would do"}, all(3), all(4)]),
                " Mention the boat licence. Smile!", vec!["Ask for the late shift, but the early\none would do."], 0),
            (json!([{"id": 2, "hear": "part", "say": "Ask for the late shift"}, all(2), {"id": 2, "hear": "part", "say": "Ask for the late shift"}, all(3), all(4)]),
                "Ask for the late shift Mention the boat licence. Smile!", vec![", but the early\none would do."], 0),
            // A sentence that the model skipped is not taken as one that can be heard.
            (json!([all(2), all(4)]), "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 1),
            (json!([all(2), all(3), all(4)]), page, vec![], 0),
        ] {
            let (private, undecided) = read(false, sentences).unwrap();
            notes.state().read = private;
            assert_eq!(notes.split("notes", page).unwrap(), (open.to_owned(), kept.into_iter().map(str::to_owned).collect()));
            assert_eq!((undecided, notes.split("cv", "Porter.").unwrap().1.len()), (left, 0));
        }
        notes.state().read = read(true, json!([])).unwrap().0;
        assert_eq!(notes.split("notes", page).unwrap(), (page.to_owned(), vec![]));
        assert!(notes.split("notes", "Another page").is_none() && notes.split("cv", page).is_none());
        // Own notes without decisions, a sentence of another document or one that does not exist.
        for sentences in [json!([]), json!([all(1)]), json!([all(5)]), json!([all(0)]), json!([{"id": 2, "hear": "maybe"}])] {
            assert!(read(false, sentences.clone()).is_none(), "{sentences}");
        }
        // A document that is missing, repeated or unknown.
        let shared = |n: usize| json!({"document": n, "shared": true, "sentences": []});
        for output in [json!([]), json!([shared(1)]), json!([shared(1), shared(2), shared(2)]), json!([shared(1), shared(3)]), json!("None.")] {
            assert!(private_ranges(&output.to_string(), documents.len(), &index).is_none(), "{output}");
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
        assert_eq!(reader.unread(&notes).len(), 3);
        for (id, text) in [("internal-cv", "Porter."), ("internal-cv", "Gardener."), ("", "Sound calm."), ("internal-cv", "Smile.")] {
            reader.mark(id, text, &[]);
        }
        assert_eq!(reader.unread(&notes), [document("internal-notes", "notes.pdf", &["Smile."])]);
        reader.state().failed = Some(Instant::now());
        assert!(reader.unread(&notes).is_empty());
        reader.state().failed = None;
        reader.mark("internal-notes", "Smile.", &["Smile."]);
        assert!(reader.unread(&notes).is_empty());
        assert_eq!(Notes::new(Vec::new(), Some("Sound calm.")).documents.len(), 1);
        assert!(Notes::new(Vec::new(), Some(" ")).documents.is_empty());
    }

    #[test]
    fn an_answer_about_something_else_goes_without_the_private_pages() {
        let page = |id, n, text| interview_page(id, "notes.pdf", n, text);
        let notes = Notes::new(vec![
            page("notes", 1, "Ask for Mondays off. Fridays would do."), page("notes", 2, "Bring the badge."), page("cv", 1, "Porter."),
        ], None);
        let reader = PrivateNotes::default();
        reader.mark("internal-notes", "Ask for Mondays off. Fridays would do.", &["Fridays would do."]);
        reader.mark("internal-notes", "Bring the badge.", &[]);
        reader.mark("", "Sound calm. I dislike the uniform.", &["I dislike the uniform."]);
        let mut brief = Some("Sound calm. I dislike the uniform.".to_owned());
        let mut code = page("notes", 1, "fn main() {}");
        code.kind = SourceKind::Git;
        // The search brings excerpts, not whole pages.
        let mut sources = vec![code, page("notes", 1, "Fridays"), page("notes", 2, "the badge"), page("cv", 1, "Porter.")];
        reader.leave_out(&notes, &mut sources, &mut brief);
        assert_eq!(sources.iter().map(|source| source.text.as_str()).collect::<Vec<_>>(), ["fn main() {}", "the badge", "Porter."]);
        assert_eq!(brief.as_deref(), Some("Sound calm. "));
        // A brief that was not read stays as it is.
        let mut brief = Some("Another one.".to_owned());
        reader.leave_out(&notes, &mut sources, &mut brief);
        assert_eq!((sources.len(), brief.as_deref()), (3, Some("Another one.")));
    }
}
