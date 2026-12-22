//! Preparation notes mix what a candidate plans to say with what is only for them. Read what an
//! interview can bring to an answer once, before a question waits for it, and remember which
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

const WAIT: Duration = Duration::from_secs(120);
/// Nobody waits for this reading, so a busy provider gets more time than with a question.
const RETRY_DELAYS: [Duration; 4] = [Duration::from_secs(2), Duration::from_secs(6), Duration::from_secs(15), Duration::from_secs(30)];
const RETRY_AFTER: Duration = Duration::from_secs(120);
const BRIEF_CHARS: usize = 3000;
/// What is read at most for one interview, the short documents first. As much as an answer takes.
const MOST_READ: usize = memory::MOST_CHARS;
/// What goes in one request: its characters, and those of the decision about each sentence.
const REQUEST_CHARS: usize = 90_000;
const DECISION_CHARS: usize = 50;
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

/// What an interview can bring to an answer that may hold something private, by document.
pub(super) struct Notes(Vec<Document>);

/// A PDF, a note, the previous session or the brief.
#[derive(Clone, Debug, PartialEq)]
struct Document {
    /// The brief has none.
    id: String,
    name: String,
    /// Said in the previous session, not written.
    spoken: bool,
    pages: Vec<Page>,
}

/// A page, a fragment of a note or a turn: the text of one source.
#[derive(Clone, Debug, PartialEq)]
struct Page {
    number: Option<i64>,
    speaker: Option<String>,
    text: String,
}

impl Document {
    fn chars(&self) -> usize {
        self.pages.iter().map(|page| page.text.chars().count()).sum()
    }
}

/// What was taken out of the evidence of an answer.
pub(super) struct KeptBack {
    pub(super) passages: Vec<Value>,
    /// The sources that were not read beforehand, by their cite.
    pub(super) not_sorted: Vec<Value>,
}

/// The document of a source that the candidate may have written or said for themselves. Code,
/// screenshots and the current conversation have none.
pub(super) fn document_id(source: &Source) -> Option<String> {
    match source.kind {
        SourceKind::Pdf => source.document_id.clone(),
        SourceKind::Obsidian => source.local.as_ref().map(|local| format!("{}/{}", local.source_id, local.path.display())),
        SourceKind::Transcript => source.meeting_id.clone(),
        _ => None,
    }
}

impl Notes {
    /// The authorized material. Of a large folder, only the notes in `used`.
    pub(super) fn load(app: &AppHandle, record: &memory::Meeting, used: &[Source]) -> Result<Self, String> {
        Ok(Self::new(memory::interview_material(app, record, used)?, record.brief.as_deref()))
    }

    fn new(material: Vec<Source>, brief: Option<&str>) -> Self {
        let mut documents: Vec<Document> = Vec::new();
        for source in material {
            let Some(id) = document_id(&source) else { continue };
            if documents.last().is_none_or(|document| document.id != id) {
                let title = source.local.map(|local| local.title);
                documents.push(Document {
                    id, spoken: source.kind == SourceKind::Transcript, pages: Vec::new(),
                    name: source.document_name.or(title).or(source.meeting_title).unwrap_or_default(),
                });
            }
            if let Some(document) = documents.last_mut() {
                document.pages.push(Page { number: source.page, speaker: source.speaker, text: source.text });
            }
        }
        if let Some(brief) = brief.filter(|text| !text.trim().is_empty()) {
            let page = Page { number: None, speaker: None, text: brief_sent(brief) };
            documents.push(Document { id: String::new(), name: "Candidate's brief".into(), spoken: false, pages: vec![page] });
        }
        documents.sort_by_key(Document::chars);
        let mut chars = 0;
        documents.retain(|document| {
            chars += document.chars();
            chars <= MOST_READ
        });
        Self(documents)
    }

    fn contain(&self, documents: &[Document]) -> bool {
        documents.iter().all(|part| self.0.iter().any(|document| {
            document.id == part.id && part.pages.iter().all(|page| document.pages.contains(page))
        }))
    }

    /// The text of the page that a source comes from, which can be an excerpt.
    fn page<'a>(&'a self, id: &str, source: &'a Source) -> &'a str {
        self.0.iter().filter(|document| document.id == id).flat_map(|document| &document.pages)
            .find(|page| page.number.is_some() && page.number == source.page)
            .map_or(&source.text, |page| &page.text)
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
        let mut unread = notes.0.clone();
        for document in &mut unread {
            document.pages.retain(|page| !state.read.contains_key(&hash(&document.id, &page.text)));
        }
        unread.retain(|document| !document.pages.is_empty());
        unread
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

    /// Whether an answer would carry something that is known to be private.
    pub(super) fn found_in(&self, sources: &[Source], brief: Option<&str>) -> bool {
        brief.is_some_and(|brief| self.holds_private("", brief))
            || sources.iter().any(|source| document_id(source).is_some_and(|id| self.holds_private(&id, &source.text)))
    }

    /// For the answers without a place for what is kept back, such as the ones about code. A
    /// source with something private stays out whole, and an excerpt with its page.
    pub(super) fn leave_out(&self, notes: &Notes, sources: &mut Vec<Source>, brief: &mut Option<String>) {
        sources.retain(|source| document_id(source).is_none_or(|id| !self.holds_private(&id, notes.page(&id, source))));
        if let Some((open, _)) = brief.as_deref().and_then(|text| self.split("", &brief_sent(text))) {
            *brief = Some(open).filter(|text| !text.trim().is_empty());
        }
    }

    /// Take the private passages out of the numbered sources and the brief. `None` if none was read.
    pub(super) fn keep_back(&self, sources: &[Source], references: &mut [Value], brief: &mut Option<String>) -> Option<KeptBack> {
        let mut kept_back = KeptBack { passages: Vec::new(), not_sorted: Vec::new() };
        let mut read = false;
        // A passage keeps the number of its source, so it is cited like the rest. The brief has none.
        for (source, reference) in sources.iter().zip(references) {
            let Some(id) = document_id(source) else { continue };
            let cite = reference["cite"].clone();
            let Some((open, private)) = self.split(&id, &source.text) else {
                kept_back.not_sorted.push(cite);
                continue;
            };
            read = true;
            if private.is_empty() {
                continue;
            }
            reference["text"] = json!(open);
            // These repeat words of the text.
            reference["summary"] = Value::Null;
            if let Some(heading) = reference.pointer_mut("/file/heading") {
                *heading = Value::Null;
            }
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

/// The requests of a reading. Only a document that does not fit in one is cut.
fn requests(documents: &[Document]) -> Vec<Vec<Document>> {
    let mut requests: Vec<Vec<Document>> = Vec::new();
    let mut left = 0;
    for document in documents {
        let sizes: Vec<_> = document.pages.iter()
            .map(|page| page.text.chars().count() + DECISION_CHARS * sentences(&page.text).len()).collect();
        let mut needed = Some(sizes.iter().sum()).filter(|size| *size <= REQUEST_CHARS).unwrap_or(0);
        let mut started = false;
        for (page, size) in document.pages.iter().zip(sizes) {
            if requests.is_empty() || size.max(needed) > left {
                requests.push(Vec::new());
                left = REQUEST_CHARS;
                started = false;
            }
            needed = 0;
            left = left.saturating_sub(size);
            let Some(request) = requests.last_mut() else { continue };
            if !started {
                request.push(Document { id: document.id.clone(), name: document.name.clone(), spoken: document.spoken, pages: Vec::new() });
                started = true;
            }
            if let Some(part) = request.last_mut() {
                part.pages.push(page.clone());
            }
        }
    }
    requests
}

/// The request text, and each numbered sentence.
fn numbered(documents: &[Document]) -> (Value, Vec<Sentence<'_>>) {
    let mut index = Vec::new();
    let documents: Vec<_> = documents.iter().enumerate().map(|(i, document)| {
        let mut listed = Vec::new();
        for Page { speaker, text, .. } in &document.pages {
            let page = hash(&document.id, text);
            let speaker = speaker.as_ref().map(|name| format!("[{name}] ")).unwrap_or_default();
            for range in sentences(text) {
                let words = text[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
                index.push(Sentence { document: i + 1, page, text, range });
                listed.push(format!("{}. {speaker}{words}", index.len()));
            }
        }
        let mut entry = json!({"document": i + 1, "name": document.name.rsplit(['/', '\\']).next(), "sentences": listed});
        if document.spoken {
            entry["kind"] = json!("transcript of an earlier conversation");
        }
        entry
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

/// Read what is left to read, without delaying the caller. `used` is what an answer needed now.
pub(super) fn read_in_background(app: &AppHandle, meeting_id: &str, used: Vec<Source>) {
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = read(&app, &id, &used).await {
            log::warn!("Could not read the interview documents: {error}");
        }
    });
}

async fn read(app: &AppHandle, meeting_id: &str, used: &[Source]) -> Result<(), String> {
    let state = app.state::<Requests>();
    let load = |record: &memory::Meeting| Notes::load(app, record, used);
    // Most questions find everything read. They do not hold the other requests to check it.
    if state.private_notes.unread(&load(&memory::meeting_for(app, meeting_id)?)?).is_empty() {
        return Ok(());
    }
    // Registered like a question, so a change of provider or a deletion also cancels it.
    let request_id = format!("private-notes-{meeting_id}");
    let (model, unread, mut cancelled) = {
        let mut active = state.active.lock().await;
        let record = memory::meeting_for(app, meeting_id)?;
        if active.contains_key(&request_id) || record.profile != memory::Profile::Interview
            || record.options.provider != Some(Provider::GeminiFlash)
        {
            return Ok(());
        }
        let model = response_model(Provider::GeminiFlash, record.options.response_model.as_deref())?;
        let unread = state.private_notes.unread(&load(&record)?);
        if unread.is_empty() {
            return Ok(());
        }
        let (cancel, cancelled) = watch::channel(false);
        active.insert(request_id.clone(), ActiveRequest {
            meeting_id: meeting_id.to_owned(), previous_meeting_id: memory::authorized_previous_meeting(app, meeting_id, true)?,
            automatic: false, has_audio: false, cancel,
        });
        (model, unread, cancelled)
    };
    let reading = async {
        for documents in requests(&unread) {
            if !read_together(app, meeting_id, &model, &documents, used).await? {
                break;
            }
        }
        Ok(())
    };
    let result = tokio::select! {
        biased;
        _ = cancelled.changed() => Ok(()),
        result = reading => result,
    };
    // Only now, so that a question in between does not read the same again.
    state.active.lock().await.remove(&request_id);
    result
}

/// Read some documents with one request, repeated while the provider is busy. False if it failed.
async fn read_together(app: &AppHandle, meeting_id: &str, model: &str, documents: &[Document], used: &[Source]) -> Result<bool, String> {
    let start = Instant::now();
    let (request, index) = numbered(documents);
    let mut attempts: Vec<u64> = Vec::new();
    let result = loop {
        attempts.push(start.elapsed().as_millis() as u64);
        let result = tokio::time::timeout(WAIT, exchange(app, meeting_id, model, documents, used, &request)).await
            .unwrap_or_else(|_| Err(TextFailure::new("", "timed_out", 0)));
        let Some(delay) = result.as_ref().err().and_then(|failure| retry_delay(failure, attempts.len())) else {
            break result;
        };
        tokio::time::sleep(delay).await;
    };
    let (outcome, status, usage, private, undecided) = match result {
        Err(failure) => (failure.kind, failure.provider_status.or(failure.http_status), None, None, None),
        Ok(generated) => match private_ranges(&generated.text, documents.len(), &index) {
            Some((private, undecided)) => ("read", None, generated.usage, Some(private), Some(undecided)),
            None => ("invalid", None, generated.usage, None, None),
        },
    };
    let read = private.is_some();
    let passages = private.as_ref().map(|private| private.values().map(Vec::len).sum::<usize>());
    {
        let requests = app.state::<Requests>();
        let mut state = requests.private_notes.state();
        state.failed = private.is_none().then(Instant::now);
        state.read.extend(private.into_iter().flatten());
    }
    audit_result(app, meeting_id, json!({
        "provider": Provider::GeminiFlash, "model": model, "purpose": "private_notes", "outcome": outcome,
        "httpStatus": status, "elapsedMs": start.elapsed().as_millis() as u64, "attemptStartedMs": attempts, "documents": documents.len(),
        "sentences": index.len(), "privatePassages": passages, "undecided": undecided, "usage": usage,
    }))?;
    Ok(read)
}

/// One request, with the permissions checked again.
async fn exchange(
    app: &AppHandle, meeting_id: &str, model: &str, documents: &[Document], used: &[Source], request: &Value,
) -> Result<Generation, TextFailure> {
    let state = app.state::<Requests>();
    let start = Instant::now();
    let _gate = state.flash_availability.begin(model, start)?;
    let unprepared = |message: String| TextFailure::new(message, "configuration", 0);
    let key = app.state::<GeminiCredential>().authorized_key().await.map_err(unprepared)?;
    let current = memory::meeting_for(app, meeting_id).and_then(|record| Notes::load(app, &record, used)).map_err(unprepared)?;
    if !current.contain(documents) {
        return Err(TextFailure::new("", "source_changed", 0));
    }
    let client = state.flash_http().map_err(unprepared)?;
    state.minute.spend(request.to_string().len(), start);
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
        let pages = pages.iter().zip(1..).map(|(&text, number)| Page { number: Some(number), speaker: None, text: text.into() }).collect();
        Document { id: id.into(), name: name.into(), spoken: false, pages }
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
        // Of a document that was read in part, only the rest.
        reader.mark("internal-cv", "Porter.", &[]);
        assert_eq!(reader.unread(&notes).iter().map(|document| document.pages.len()).collect::<Vec<_>>(), [1, 1, 1]);
        for (id, text) in [("internal-cv", "Porter."), ("internal-cv", "Gardener."), ("", "Sound calm."), ("internal-cv", "Smile.")] {
            reader.mark(id, text, &[]);
        }
        assert_eq!(reader.unread(&notes), [document("internal-notes", "notes.pdf", &["Smile."])]);
        reader.state().failed = Some(Instant::now());
        assert!(reader.unread(&notes).is_empty());
        reader.state().failed = None;
        reader.mark("internal-notes", "Smile.", &["Smile."]);
        assert!(reader.unread(&notes).is_empty());
        assert_eq!(Notes::new(Vec::new(), Some("Sound calm.")).0.len(), 1);
        assert!(Notes::new(Vec::new(), Some(" ")).0.is_empty());
    }

    #[test]
    fn a_long_document_is_read_by_parts_and_the_short_ones_first() {
        let line = "Water the seedlings before nine. ";
        let long: Vec<_> = (1..=60).map(|n| interview_page("book", "book.pdf", n, &format!("{n}. {}", line.repeat(60)))).collect();
        let size = |pages: &[Source]| pages.iter().map(|page| page.text.chars().count()).sum::<usize>();
        let mut material = long.clone();
        material.push(interview_page("notes", "notes.pdf", 1, "Smile."));
        let mut turn = interview_page("", "", 0, "Yes.");
        turn = Source { kind: SourceKind::Transcript, document_id: None, document_name: None, page: None,
            meeting_id: Some("rehearsal".into()), meeting_title: Some("Rehearsal".into()), speaker: Some("Ana".into()), ..turn };
        material.push(turn);
        let notes = Notes::new(material.clone(), None);
        assert_eq!(notes.0.iter().map(|document| document.name.as_str()).collect::<Vec<_>>(), ["Rehearsal", "notes.pdf", "book.pdf"]);
        let requests = requests(&notes.0);
        assert!(requests.len() > 2 && size(&long) < MOST_READ, "{}", requests.len());
        assert_eq!(requests[0].len(), 3);
        // Nothing is lost or repeated.
        for (i, document) in notes.0.iter().enumerate() {
            let read: Vec<_> = requests.iter().flatten().filter(|part| part.id == document.id).flat_map(|part| part.pages.clone()).collect();
            assert_eq!(read, document.pages, "{i}");
        }
        for request in &requests {
            let (body, index) = numbered(request);
            assert!(body.to_string().len() + DECISION_CHARS * index.len() < REQUEST_CHARS * 11 / 10);
        }
        assert_eq!(numbered(&requests[0]).0["documents"][0], json!({
            "document": 1, "name": "Rehearsal", "kind": "transcript of an earlier conversation", "sentences": ["1. [Ana] Yes."]}));
        // A document that fits in one request is not cut to fill the previous one.
        let half = |id| document(id, id, &vec![line.repeat(60).as_str(); 18]);
        let parts = super::requests(&[half("a"), half("b")]);
        assert_eq!(parts.iter().map(|request| request.len()).collect::<Vec<_>>(), [1, 1]);
        // With too much material, what stays out is the longest document.
        let more: Vec<_> = (1..=120).map(|n| interview_page("manual", "manual.pdf", n, &line.repeat(60))).collect();
        material.extend(more);
        assert_eq!(Notes::new(material, None).0.iter().map(|document| document.name.as_str()).collect::<Vec<_>>(), ["Rehearsal", "notes.pdf", "book.pdf"]);
        // The permission can change before the request.
        assert!(notes.contain(&requests[1]) && !Notes::new(long[1..].to_vec(), None).contain(&requests[0]));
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
