//! Preparation notes mix what a candidate plans to say with what is only for them. Read what an
//! interview can bring to an answer once, before a question waits for it, and remember which
//! passages stay private. Only hashes and positions are kept after that, in memory.
use super::{
    audit_result, flash_lite, gemini_request, json, memory, read_text_response, response_model, retry_after, sent_text, watch,
    ActiveRequest, GeminiCredential, Generation, Provider, Requests, Source, SourceKind, TextFailure, Value,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const WAIT: Duration = Duration::from_secs(120);
/// Nobody waits for this reading, so a busy provider gets more time than with a question.
const RETRY_DELAYS: [Duration; 4] = [Duration::from_secs(2), Duration::from_secs(6), Duration::from_secs(15), Duration::from_secs(30)];
const RETRY_AFTER: Duration = Duration::from_secs(120);
const NEXT_LOOK: Duration = Duration::from_secs(5);
const BRIEF_CHARS: usize = 3000;
/// What is read at most for one interview, the short documents first. As much as an answer takes.
const MOST_READ: usize = memory::MOST_CHARS;
/// What goes in one request: its characters, and those of the decision about each sentence. The
/// output fits too, because at most it copies the text.
const REQUEST_CHARS: usize = 90_000;
const DECISION_CHARS: usize = 50;
/// The speaker goes with each sentence.
const SPEAKER_CHARS: usize = 40;
const INSTRUCTIONS: &str = include_str!("private_notes.txt");

#[derive(Default)]
pub(super) struct PrivateNotes(Mutex<State>);

/// The document of a page and the hash of its text.
type Key = (String, [u8; 32]);

/// The private passages of a page that was read, and every page of its document with that text.
#[derive(Default)]
struct Read {
    numbers: Vec<i64>,
    private: Vec<Range<usize>>,
}

type Pages = HashMap<Key, Read>;

/// By interview, because who listens decides what they may hear.
#[derive(Default)]
struct State {
    read: HashMap<String, Pages>,
    /// What an answer used before it was read.
    used: HashMap<String, Vec<Source>>,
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

impl Page {
    /// What it takes of a request.
    fn size(&self) -> usize {
        let speaker = self.speaker.as_ref().map_or(0, |name| name.chars().count());
        self.text.chars().count() + (DECISION_CHARS + speaker) * sentences(&self.text).len()
    }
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
/// screenshots and the current conversation have none. A note that changed is another one, because
/// what surrounds a passage can decide whether it is private.
pub(super) fn document_id(source: &Source) -> Option<String> {
    match source.kind {
        SourceKind::Pdf => source.document_id.clone(),
        SourceKind::Obsidian => source.local.as_ref().map(|local| format!("{}:{}", local.revision, local.file.display())),
        SourceKind::Transcript => source.meeting_id.clone(),
        _ => None,
    }
}

impl Notes {
    fn new(material: Vec<Source>, brief: Option<&str>) -> Self {
        let mut documents: Vec<Document> = Vec::new();
        let mut seen = HashSet::new();
        for source in material {
            let Some(id) = document_id(&source) else { continue };
            let speaker = source.speaker.as_ref().map(|name| name.chars().take(SPEAKER_CHARS).collect());
            let page = Page { number: source.page, speaker, text: sent_text(&source).to_owned() };
            // What an answer used can also come with its whole document. A page that does not fit in
            // one request stays unread.
            if page.text.trim().is_empty() || page.size() > REQUEST_CHARS || !seen.insert(source.id) {
                continue;
            }
            let at = documents.iter().position(|document| document.id == id).unwrap_or_else(|| {
                let title = source.local.map(|local| local.title);
                documents.push(Document {
                    id, spoken: source.kind == SourceKind::Transcript, pages: Vec::new(),
                    name: source.document_name.or(title).or(source.meeting_title).unwrap_or_default(),
                });
                documents.len() - 1
            });
            documents[at].pages.push(page);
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
}

/// The part of the brief that an answer receives.
pub(super) fn brief_sent(text: &str) -> String {
    text.chars().take(BRIEF_CHARS).collect()
}

fn key(document: &str, text: &str) -> Key {
    (document.to_owned(), Sha256::digest(text).into())
}

fn was_read(pages: Option<&Pages>, source: &Source) -> bool {
    pages.zip(document_id(source)).is_some_and(|(pages, id)| pages.contains_key(&key(&id, sent_text(source))))
}

/// Passages in order, without repeating what two of them share.
fn joined(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    ranges.dedup_by(|next, last| {
        let joined = next.start <= last.end;
        if joined {
            last.end = last.end.max(next.end);
        }
        joined
    });
    ranges
}

/// Add what a request decided. A text that appears twice keeps back what either decision does.
fn add(pages: &mut Pages, read: Pages) {
    for (key, new) in read {
        let page = pages.entry(key).or_default();
        page.numbers.extend(new.numbers);
        page.private = joined(page.private.drain(..).chain(new.private).collect());
    }
}

impl PrivateNotes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn unread(&self, interview: &str, notes: Notes) -> Vec<Document> {
        let state = self.state();
        if state.failed.is_some_and(|at| at.elapsed() < RETRY_AFTER) {
            return Vec::new();
        }
        let mut unread = notes.0;
        if let Some(read) = state.read.get(interview) {
            for document in &mut unread {
                document.pages.retain(|page| !read.contains_key(&key(&document.id, &page.text)));
            }
            unread.retain(|document| !document.pages.is_empty());
        }
        unread
    }

    /// Remember what an answer uses that was not read, to read it for the next ones.
    fn use_now<'a>(&self, interview: &str, sources: impl IntoIterator<Item = &'a Source>) {
        let mut state = self.state();
        let State { read, used, .. } = &mut *state;
        let used = used.entry(interview.to_owned()).or_default();
        used.extend(sources.into_iter().filter(|source| source.kind != SourceKind::Pdf && document_id(source).is_some()).cloned());
        let mut seen = HashSet::new();
        used.retain(|source| !was_read(read.get(interview), source) && seen.insert(source.id.clone()));
    }

    /// Leave only the sources that were read.
    pub(super) fn retain_read(&self, interview: &str, sources: &mut Vec<Source>) {
        let state = self.state();
        sources.retain(|source| was_read(state.read.get(interview), source));
    }

    pub(super) fn forget(&self, meeting_id: &str) {
        let mut state = self.state();
        state.read.remove(meeting_id);
        state.used.remove(meeting_id);
        for used in state.used.values_mut() {
            used.retain(|source| source.meeting_id.as_deref() != Some(meeting_id));
        }
    }

    /// How many private passages are known. An answer from when there were fewer can hold one.
    pub(super) fn found(&self, interview: &str) -> usize {
        self.state().read.get(interview).into_iter().flat_map(HashMap::values).map(|page| page.private.len()).sum()
    }

    /// What an answer sends of a page without its private passages, and those passages. Of an
    /// excerpt of a page with something private, nothing is left. `None` if it was not read.
    fn split(&self, interview: &str, document: &str, number: Option<i64>, text: &str) -> Option<(String, Vec<String>)> {
        if text.trim().is_empty() {
            return Some((text.to_owned(), Vec::new()));
        }
        let state = self.state();
        let read = state.read.get(interview)?;
        let Some(page) = read.get(&key(document, text)) else {
            let number = number?;
            let mut same = read.iter().filter(|((id, _), page)| id == document && page.numbers.contains(&number))
                .map(|(_, page)| !page.private.is_empty()).peekable();
            same.peek()?;
            let text = text.to_owned();
            return Some(if same.any(|private| private) { (String::new(), vec![text]) } else { (text, Vec::new()) });
        };
        let mut open = String::with_capacity(text.len());
        let mut kept = Vec::new();
        let mut start = 0;
        for range in &page.private {
            open.push_str(&text[start..range.start]);
            kept.push(text[range.clone()].trim().to_owned());
            start = range.end;
        }
        open.push_str(&text[start..]);
        Some((open, kept))
    }

    fn holds_private(&self, interview: &str, source: &Source) -> bool {
        document_id(source).and_then(|id| self.split(interview, &id, source.page, sent_text(source)))
            .is_some_and(|(_, private)| !private.is_empty())
    }

    /// A heading repeats in every fragment of its section, and a summary tells the rest of a turn.
    fn mixed(&self, interview: &str, document: &str) -> bool {
        self.state().read.get(interview)
            .is_some_and(|read| read.iter().any(|((id, _), page)| id == document && !page.private.is_empty()))
    }

    /// Whether an answer would carry something that is known to be private.
    pub(super) fn found_in(&self, interview: &str, sources: &[Source], brief: Option<&str>) -> bool {
        brief.and_then(|brief| self.split(interview, "", None, brief)).is_some_and(|(_, private)| !private.is_empty())
            || sources.iter().any(|source| self.holds_private(interview, source))
    }

    /// For the answers without a place for what is kept back, such as the ones about code. A
    /// source with something private stays out whole.
    pub(super) fn leave_out(&self, interview: &str, sources: &mut Vec<Source>, brief: &mut Option<String>) {
        sources.retain_mut(|source| {
            if document_id(source).is_some_and(|id| self.mixed(interview, &id) || sent_text(source).len() < source.text.len()) {
                source.summary = None;
                if let Some(local) = &mut source.local {
                    local.heading = None;
                }
            }
            !self.holds_private(interview, source)
        });
        if let Some((open, _)) = brief.as_deref().and_then(|text| self.split(interview, "", None, &brief_sent(text))) {
            *brief = Some(open).filter(|text| !text.trim().is_empty());
        }
    }

    /// Take the private passages out of the numbered sources and the brief. `None` if none was read.
    pub(super) fn keep_back(&self, interview: &str, sources: &[Source], references: &mut [Value], brief: &mut Option<String>) -> Option<KeptBack> {
        let mut kept_back = KeptBack { passages: Vec::new(), not_sorted: Vec::new() };
        let mut read = false;
        // A passage keeps the number of its source, so it is cited like the rest. The brief has none.
        for (source, reference) in sources.iter().zip(references) {
            let Some(id) = document_id(source) else { continue };
            let cite = reference["cite"].clone();
            // Nobody read the end of a long turn, and its summary can tell it.
            if self.mixed(interview, &id) || sent_text(source).len() < source.text.len() {
                reference["summary"] = Value::Null;
                if let Some(heading) = reference.pointer_mut("/file/heading") {
                    *heading = Value::Null;
                }
            }
            let Some((open, private)) = self.split(interview, &id, source.page, sent_text(source)) else {
                kept_back.not_sorted.push(cite);
                continue;
            };
            read = true;
            reference["text"] = json!(open);
            kept_back.passages.extend(private.into_iter().map(|text| json!({"cite": cite, "text": text})));
        }
        if let Some(text) = brief.as_mut().filter(|text| !text.trim().is_empty()) {
            if let Some((open, private)) = self.split(interview, "", None, text) {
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
    pub(super) fn mark(&self, interview: &str, document: &str, number: Option<i64>, text: &str, private: &[&str]) {
        let private = private.iter().map(|part| {
            let start = text.find(part).unwrap();
            start..start + part.len()
        }).collect();
        add(self.state().read.entry(interview.into()).or_default(), HashMap::from([(key(document, text), Read { numbers: number.into_iter().collect(), private })]));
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

/// Where the words of `part` are in `text`, whatever the line breaks. `None` if they are not there
/// or if they are in more than one place.
fn locate(text: &str, part: &str) -> Option<Range<usize>> {
    let part: Vec<char> = part.chars().filter(|c| !c.is_whitespace()).collect();
    let (first, last) = (*part.first()?, *part.last()?);
    let letters: Vec<_> = text.char_indices().filter(|(_, c)| !c.is_whitespace()).collect();
    let cuts_word = |outside: Option<char>, inside: char| inside.is_alphanumeric() && outside.is_some_and(char::is_alphanumeric);
    let mut found = letters.windows(part.len()).filter(|window| window.iter().zip(&part).all(|((_, a), b)| a == b))
        .map(|window| window[0].0..window[window.len() - 1].0 + last.len_utf8())
        .filter(|range| !cuts_word(text[..range.start].chars().next_back(), first) && !cuts_word(text[range.end..].chars().next(), last));
    found.next().filter(|_| found.next().is_none())
}

/// What the interviewer must not learn from a sentence, in its own words. Empty if it is nothing.
#[derive(Deserialize)]
struct Decision {
    id: usize,
    private: String,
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
    page: Key,
    text: &'a str,
    range: Range<usize>,
}

/// The requests of a reading. Only a document that does not fit in one is cut.
fn requests(documents: &[Document]) -> Vec<Vec<Document>> {
    let mut requests: Vec<Vec<Document>> = Vec::new();
    let mut left = 0;
    for document in documents {
        let sizes: Vec<_> = document.pages.iter().map(Page::size).collect();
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
            let page = key(&document.id, text);
            let speaker = speaker.as_ref().map(|name| format!("[{name}] ")).unwrap_or_default();
            for range in sentences(text) {
                let words = text[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
                index.push(Sentence { document: i + 1, page: page.clone(), text, range });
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
/// private, because nothing says that they are not. `None` if the output does not decide
/// about these documents.
fn private_ranges(output: &str, documents: &[Document], index: &[Sentence]) -> Option<(Pages, usize)> {
    let decided: Vec<Decided> = serde_json::from_str(output.trim()).ok()?;
    let mut read = Pages::new();
    for (document, page) in documents.iter().flat_map(|document| document.pages.iter().map(move |page| (document, page))) {
        read.entry(key(&document.id, &page.text)).or_default().numbers.extend(page.number);
    }
    let mut shared = vec![None; documents.len()];
    let mut missing: Vec<bool> = index.iter().map(|_| true).collect();
    for document in decided {
        let known = shared.get_mut(document.document.checked_sub(1)?)?;
        let own = index.iter().any(|sentence| sentence.document == document.document);
        // One with something private is not shared, whatever it says.
        let open = document.shared && document.sentences.iter().all(|sentence| sentence.private.is_empty());
        if known.replace(open).is_some() || (!document.shared && own && document.sentences.is_empty()) {
            return None;
        }
        for Decision { id, private } in document.sentences {
            let at = id.checked_sub(1)?;
            let sentence = index.get(at).filter(|sentence| sentence.document == document.document)?;
            missing[at] = false;
            if private.contains(char::is_alphanumeric) {
                // Words that are not in one place of the sentence keep all of it back.
                let Range { start, end } = sentence.range;
                let words = locate(&sentence.text[start..end], &private).unwrap_or(0..end - start);
                read.entry(sentence.page.clone()).or_default().private.push(start + words.start..start + words.end);
            }
        }
    }
    let shared: Vec<bool> = shared.into_iter().collect::<Option<_>>()?;
    let mut undecided = 0;
    for (sentence, _) in index.iter().zip(missing).filter(|(sentence, missing)| *missing && !shared[sentence.document - 1]) {
        undecided += 1;
        read.entry(sentence.page.clone()).or_default().private.push(sentence.range.clone());
    }
    for page in read.values_mut() {
        page.private = joined(std::mem::take(&mut page.private));
    }
    Some((read, undecided))
}

fn body(model: &str, documents: &Value) -> Value {
    // The model writes the fields in this order, or else in alphabetical order.
    let mut config = json!({
        "maxOutputTokens": 32768, "responseMimeType": "application/json",
        "responseJsonSchema": {"type": "array", "items": {
            "type": "object", "required": ["document", "shared", "sentences"], "propertyOrdering": ["document", "shared", "sentences"],
            "properties": {"document": {"type": "integer"}, "shared": {"type": "boolean"}, "sentences": {"type": "array", "items": {
                "type": "object", "required": ["id", "private"], "propertyOrdering": ["id", "private"],
                "properties": {"id": {"type": "integer"}, "private": {"type": "string"}},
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

/// Read what is left to read, without delaying the caller. `used` is what an answer sent.
pub(super) fn read_in_background<'a>(app: &AppHandle, meeting_id: &str, used: impl IntoIterator<Item = &'a Source>) {
    app.state::<Requests>().private_notes.use_now(meeting_id, used);
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = read(&app, &id).await {
            log::warn!("Could not read the interview documents: {error}");
        }
    });
}

/// The material that Gemini can read now, away from the threads that answer.
async fn material(app: &AppHandle, meeting_id: &str) -> Result<Notes, String> {
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let record = memory::meeting_for(&app, &id)?;
        if record.profile != memory::Profile::Interview || record.options.provider != Some(Provider::GeminiFlash) {
            return Ok(Notes(Vec::new()));
        }
        let used = app.state::<Requests>().private_notes.state().used.get(&id).cloned().unwrap_or_default();
        Ok(Notes::new(memory::interview_material(&app, &record, used)?, record.brief.as_deref()))
    }).await.map_err(|error| error.to_string())?
}

async fn unread(app: &AppHandle, meeting_id: &str) -> Result<Vec<Document>, String> {
    Ok(app.state::<Requests>().private_notes.unread(meeting_id, material(app, meeting_id).await?))
}

pub(super) fn request_id(meeting_id: &str) -> String {
    format!("private-notes-{meeting_id}")
}

async fn read(app: &AppHandle, meeting_id: &str) -> Result<(), String> {
    let state = app.state::<Requests>();
    let request_id = request_id(meeting_id);
    // Look again at the end: a question can use something else while the last request finishes.
    while !unread(app, meeting_id).await?.is_empty() {
        // Registered like a question, so a change of provider or a deletion also cancels it.
        let (cancel, mut cancelled) = watch::channel(false);
        let model = response_model(Provider::GeminiFlash, memory::meeting_for(app, meeting_id)?.options.response_model.as_deref());
        let previous_meeting_id = memory::authorized_previous_meeting(app, meeting_id, true)?;
        {
            let mut active = state.active.lock().await;
            if active.contains_key(&request_id) {
                return Ok(());
            }
            active.insert(request_id.clone(), ActiveRequest {
                meeting_id: meeting_id.to_owned(), previous_meeting_id, automatic: false, has_audio: false, cancel,
            });
        }
        let reading = async {
            let model = model?;
            while let Some(documents) = requests(&unread(app, meeting_id).await?).into_iter().next() {
                if !read_together(app, meeting_id, &model, &documents).await? {
                    break;
                }
            }
            Ok(())
        };
        let result: Option<Result<(), String>> = tokio::select! {
            biased;
            _ = cancelled.changed() => None,
            result = reading => Some(result),
        };
        state.active.lock().await.remove(&request_id);
        match result {
            Some(result) => result?,
            None => break,
        }
    }
    Ok(())
}

/// Read some documents with one request, repeated while the provider is busy. False if it failed.
async fn read_together(app: &AppHandle, meeting_id: &str, model: &str, documents: &[Document]) -> Result<bool, String> {
    let start = Instant::now();
    let (request, index) = numbered(documents);
    let mut attempts: Vec<u64> = Vec::new();
    let size = request.to_string().len();
    let result = loop {
        // The questions go first when little is left of the minute.
        while !app.state::<Requests>().minute.take(size, Instant::now()) {
            tokio::time::sleep(NEXT_LOOK).await;
        }
        attempts.push(start.elapsed().as_millis() as u64);
        let result = tokio::time::timeout(WAIT, exchange(app, meeting_id, model, documents, &request)).await
            .unwrap_or_else(|_| Err(TextFailure::new("", "timed_out", 0)));
        let Some(delay) = result.as_ref().err().and_then(|failure| retry_delay(failure, attempts.len())) else {
            break result;
        };
        tokio::time::sleep(delay).await;
    };
    let (outcome, status, usage, found, undecided) = match result {
        Err(failure) => (failure.kind, failure.provider_status.or(failure.http_status), None, None, None),
        Ok(generated) => match private_ranges(&generated.text, documents, &index) {
            Some((found, undecided)) => ("read", None, generated.usage, Some(found), Some(undecided)),
            None => ("invalid", None, generated.usage, None, None),
        },
    };
    let read = found.is_some();
    let passages = found.as_ref().map(|found| found.values().map(|page| page.private.len()).sum::<usize>());
    {
        let requests = app.state::<Requests>();
        let mut state = requests.private_notes.state();
        state.failed = found.is_none().then(Instant::now);
        add(state.read.entry(meeting_id.to_owned()).or_default(), found.unwrap_or_default());
    }
    app.state::<Requests>().private_notes.use_now(meeting_id, &[]);
    audit_result(app, meeting_id, json!({
        "provider": Provider::GeminiFlash, "model": model, "purpose": "private_notes", "outcome": outcome,
        "httpStatus": status, "elapsedMs": start.elapsed().as_millis() as u64, "attemptStartedMs": attempts, "documents": documents.len(),
        "sentences": index.len(), "privatePassages": passages, "undecided": undecided, "usage": usage,
    }))?;
    Ok(read)
}

/// The client is the one that answers questions, with a shorter limit than a reading needs.
fn reading_request(client: &reqwest::Client, model: &str, key: &str, request: &Value) -> Result<reqwest::RequestBuilder, String> {
    Ok(gemini_request(client, model, key, body(model, request))?.timeout(WAIT))
}

/// One request, with the permissions checked again.
async fn exchange(
    app: &AppHandle, meeting_id: &str, model: &str, documents: &[Document], request: &Value,
) -> Result<Generation, TextFailure> {
    let state = app.state::<Requests>();
    let start = Instant::now();
    let _gate = state.flash_availability.begin(model, start)?;
    let unprepared = |message: String| TextFailure::new(message, "configuration", 0);
    let key = app.state::<GeminiCredential>().authorized_key().await.map_err(unprepared)?;
    let client = state.flash_http().map_err(unprepared)?;
    if !material(app, meeting_id).await.map_err(unprepared)?.contain(documents) || !app.state::<GeminiCredential>().holds(&key) {
        return Err(TextFailure::new("", "source_changed", 0));
    }
    let response = reading_request(&client, model, &key, request).map_err(unprepared)?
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
    use crate::whisperbuddy::providers::tests;

    fn interview_page(id: &str, name: &str, page: i64, text: &str) -> Source {
        Source { id: format!("{id}-{page}"), ..tests::interview_page(id, name, page, text) }
    }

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
    fn keeps_back_the_private_words_and_what_was_not_decided() {
        let page = "Ask for the late shift, but the early\none would do. Mention the boat licence. Smile!";
        let documents = [document("cv", "/files/cv.pdf", &["Porter."]), document("notes", "/private/notes.pdf", &[page])];
        let (request, index) = numbered(&documents);
        assert_eq!(request["documents"][1], json!({"document": 2, "name": "notes.pdf", "sentences": [
            "2. Ask for the late shift, but the early one would do.", "3. Mention the boat licence.", "4. Smile!"]}));
        let notes = PrivateNotes::default();
        let split = |document, text: &str| notes.split("now", document, None, text);
        let read = |shared: bool, sentences: Value| private_ranges(&json!([
            {"document": 2, "shared": shared, "sentences": sentences}, {"document": 1, "shared": true, "sentences": []},
        ]).to_string(), &documents, &index);
        let open = |id: usize| json!({"id": id, "private": ""});
        let private = |id: usize, words: &str| json!({"id": id, "private": words});
        for (sentences, left_open, kept, left) in [
            (json!([private(2, "but the early one would do."), open(3), open(4)]),
                "Ask for the late shift,  Mention the boat licence. Smile!", vec!["but the early\none would do."], 0),
            (json!([open(2), private(3, "Mention the boat licence."), open(4)]),
                "Ask for the late shift, but the early\none would do.  Smile!", vec!["Mention the boat licence."], 0),
            // Words that the sentence does not have keep all of it back.
            (json!([open(2), private(3, "the plane licence"), open(4)]),
                "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 0),
            // Neither do words that are there twice, or inside another one.
            (json!([private(2, "the"), private(3, "boa"), open(4)]), " Smile!",
                vec!["Ask for the late shift, but the early\none would do. Mention the boat licence."], 0),
            // Two decisions about one sentence add up.
            (json!([open(2), private(3, "boat"), private(3, "licence"), open(3), open(4)]),
                "Ask for the late shift, but the early\none would do. Mention the  . Smile!", vec!["boat", "licence"], 0),
            // A sentence that the model skipped is not taken as open.
            (json!([open(2), open(4)]), "Ask for the late shift, but the early\none would do. Smile!", vec!["Mention the boat licence."], 1),
            (json!([open(2), open(3), private(4, "-")]), page, vec![], 0),
        ] {
            let (private, undecided) = read(false, sentences).unwrap();
            notes.state().read = HashMap::from([("now".into(), private)]);
            assert_eq!(split("notes", page).unwrap(), (left_open.to_owned(), kept.into_iter().map(str::to_owned).collect()));
            assert_eq!((undecided, split("cv", "Porter.").unwrap().1.len()), (left, 0));
        }
        notes.state().read = HashMap::from([("now".into(), read(true, json!([])).unwrap().0)]);
        assert_eq!(split("notes", page).unwrap(), (page.to_owned(), vec![]));
        // A shared document with something private is not shared.
        let (private, undecided) = read(true, json!([private(3, "boat")])).unwrap();
        notes.state().read = HashMap::from([("now".into(), private)]);
        assert_eq!((split("notes", page).unwrap().0.as_str(), undecided), (" Mention the  licence.", 2));
        assert!(split("notes", "Another page").is_none() && split("cv", page).is_none());
        // Own notes without decisions, a sentence of another document or one that does not exist.
        for sentences in [json!([]), json!([open(1)]), json!([open(5)]), json!([open(0)]), json!([{"id": 2}])] {
            assert!(read(false, sentences.clone()).is_none(), "{sentences}");
        }
        // A document that is missing, repeated or unknown.
        let shared = |n: usize| json!({"document": n, "shared": true, "sentences": []});
        for output in [json!([]), json!([shared(1)]), json!([shared(1), shared(2), shared(2)]), json!([shared(1), shared(3)]), json!("None.")] {
            assert!(private_ranges(&output.to_string(), &documents, &index).is_none(), "{output}");
        }
    }

    #[test]
    fn a_long_reading_is_not_cut_by_the_limit_of_an_answer() {
        let client = crate::whisperbuddy::providers::http().unwrap();
        let request = reading_request(&client, "gemini-test", "key", &json!({})).unwrap().build().unwrap();
        assert_eq!(request.timeout(), Some(&WAIT));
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
        let reader = PrivateNotes::default();
        let unread = |interview| reader.unread(interview, Notes::new(vec![
            interview_page("cv", "cv.pdf", 1, "Porter."), interview_page("cv", "cv.pdf", 2, "Gardener."),
            interview_page("cv", "cv.pdf", 3, " \n"), interview_page("notes", "notes.pdf", 1, "Smile."),
        ], Some("Sound calm.")));
        assert_eq!(unread("now").len(), 3);
        // Of a document that was read in part, only the rest.
        reader.mark("now", "internal-cv", Some(1), "Porter.", &[]);
        assert_eq!(unread("now").iter().map(|document| document.pages.len()).collect::<Vec<_>>(), [1, 1, 1]);
        for (id, text) in [("internal-cv", "Porter."), ("internal-cv", "Gardener."), ("", "Sound calm."), ("internal-cv", "Smile.")] {
            reader.mark("now", id, None, text, &[]);
        }
        assert_eq!(unread("now"), [document("internal-notes", "notes.pdf", &["Smile."])]);
        reader.state().failed = Some(Instant::now());
        assert!(unread("now").is_empty());
        reader.state().failed = None;
        reader.mark("now", "internal-notes", Some(1), "Smile.", &["Smile."]);
        assert!(unread("now").is_empty());
        // Somebody else listens in another interview.
        assert_eq!((unread("next").len(), reader.found("now"), reader.found("next")), (3, 1, 0));
        reader.forget("now");
        assert_eq!((unread("now").len(), reader.found("now")), (3, 0));
        assert_eq!(Notes::new(Vec::new(), Some("Sound calm.")).0.len(), 1);
        assert!(Notes::new(Vec::new(), Some(" ")).0.is_empty());
    }

    #[test]
    fn what_an_answer_used_is_read_for_the_next_one() {
        let turn = |id: &str, meeting: Option<&str>, text: &str| Source {
            id: id.into(), kind: SourceKind::Transcript, document_id: None, document_name: None, page: None,
            meeting_id: meeting.map(str::to_owned), ..interview_page("", "", 0, text)
        };
        let reader = PrivateNotes::default();
        let used = || reader.state().used.get("now").into_iter().flatten().map(|source| source.id.clone()).collect::<Vec<_>>();
        // The documents are read anyway, and the interviewer heard the current conversation.
        reader.use_now("now", &[interview_page("cv", "cv.pdf", 1, "Porter."), turn("1", None, "Hello."), turn("2", Some("before"), "Any day.")]);
        reader.use_now("now", &[turn("2", Some("before"), "Any day."), turn("3", Some("before"), "Not Mondays.")]);
        assert_eq!(used(), ["2", "3"]);
        reader.mark("now", "before", None, "Any day.", &["Any day."]);
        reader.use_now("now", &[turn("2", Some("before"), "Any day.")]);
        assert_eq!(used(), ["3"]);
        // Only what was read can go in full.
        let mut sources = vec![turn("2", Some("before"), "Any day."), turn("3", Some("before"), "Not Mondays."), turn("1", None, "Hello.")];
        reader.retain_read("now", &mut sources);
        assert_eq!(sources.iter().map(|source| source.id.as_str()).collect::<Vec<_>>(), ["2"]);
        reader.retain_read("next", &mut sources);
        assert!(sources.is_empty());
        reader.forget("before");
        assert!(used().is_empty());
    }

    #[test]
    fn the_model_names_what_it_decides_about_before_deciding() {
        let schema = &body("gemini-3.5-flash-lite", &json!({}))["generationConfig"]["responseJsonSchema"]["items"];
        for (object, order) in [
            (schema, json!(["document", "shared", "sentences"])),
            (&schema["properties"]["sentences"]["items"], json!(["id", "private"])),
        ] {
            assert_eq!(object["propertyOrdering"], order);
            assert_eq!(object["properties"].as_object().unwrap().len(), order.as_array().unwrap().len());
        }
    }

    #[test]
    fn a_second_decision_about_the_same_text_never_opens_what_the_first_one_closed() {
        let reader = PrivateNotes::default();
        let text = "Any day works. Mondays are better.";
        reader.mark("now", "notes", Some(1), text, &["Any day works."]);
        reader.mark("now", "notes", Some(9), text, &[]);
        reader.mark("now", "notes", Some(9), text, &["works. Mondays"]);
        assert_eq!(reader.split("now", "notes", None, text).unwrap(), (" are better.".into(), vec!["Any day works. Mondays".into()]));
        // An excerpt of a page with something private could be that part, also if two pages say the same.
        for page in [1, 9] {
            assert_eq!(reader.split("now", "notes", Some(page), "… Mondays …").unwrap(), (String::new(), vec!["… Mondays …".into()]));
        }
        reader.mark("now", "notes", Some(2), "Bring the badge.", &[]);
        assert_eq!(reader.split("now", "notes", Some(2), "the badge").unwrap(), ("the badge".into(), vec![]));
        assert!(reader.split("now", "notes", Some(3), "the badge").is_none() && reader.split("now", "cv", Some(2), "the badge").is_none());
    }

    #[test]
    fn a_long_document_is_read_by_parts_and_the_short_ones_first() {
        let line = "Water the seedlings before nine. ";
        let long: Vec<_> = (1..=60).map(|n| interview_page("book", "book.pdf", n, &format!("{n}. {}", line.repeat(60)))).collect();
        let size = |pages: &[Source]| pages.iter().map(|page| page.text.chars().count()).sum::<usize>();
        let mut material = long.clone();
        material.push(interview_page("notes", "notes.pdf", 1, "Smile."));
        let mut turn = interview_page("", "", 0, "Yes.");
        // One that would not fit in a request with its decisions stays unread.
        material.push(interview_page("export", "export.pdf", 1, &line.repeat(1500)));
        turn = Source { kind: SourceKind::Transcript, document_id: None, document_name: None, page: None,
            meeting_id: Some("rehearsal".into()), meeting_title: Some("Rehearsal".into()), speaker: Some("Ana".into()), ..turn };
        material.push(turn.clone());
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
        let half = |id| document(id, id, &vec![line.repeat(60).as_str(); 12]);
        let parts = super::requests(&[half("a"), half("b")]);
        assert_eq!(parts.iter().map(|request| request.len()).collect::<Vec<_>>(), [1, 1]);
        // With too much material, what stays out is the longest document.
        let more: Vec<_> = (1..=120).map(|n| interview_page("manual", "manual.pdf", n, &line.repeat(60))).collect();
        material.extend(more);
        assert_eq!(Notes::new(material, None).0.iter().map(|document| document.name.as_str()).collect::<Vec<_>>(), ["Rehearsal", "notes.pdf", "book.pdf"]);
        // Of a long turn, only the part that an answer sends.
        let turn = Source { text: line.repeat(100), speaker: Some("Ana ".repeat(50)), ..turn };
        let page = &Notes::new(vec![turn.clone()], None).0[0].pages[0];
        assert_eq!((page.text.as_str(), page.speaker.as_ref().unwrap().len()), (sent_text(&turn), SPEAKER_CHARS));
        assert!(page.text.len() < turn.text.len());
        // The permission can change before the request.
        assert!(notes.contain(&requests[1]) && !Notes::new(long[1..].to_vec(), None).contain(&requests[0]));
    }

    #[test]
    fn an_answer_about_something_else_goes_without_the_private_pages() {
        let page = |id, n, text| interview_page(id, "notes.pdf", n, text);
        let reader = PrivateNotes::default();
        reader.mark("now", "internal-notes", Some(1), "Ask for Mondays off. Fridays would do.", &["Fridays would do."]);
        reader.mark("now", "internal-notes", Some(2), "Bring the badge.", &[]);
        reader.mark("now", "", None, "Sound calm. I dislike the uniform.", &["I dislike the uniform."]);
        let mut brief = Some("Sound calm. I dislike the uniform.".to_owned());
        let mut code = page("notes", 1, "fn main() {}");
        code.kind = SourceKind::Git;
        // The search brings excerpts, not whole pages.
        let mut sources = vec![code, page("notes", 1, "Fridays"), page("notes", 2, "the badge"), page("cv", 1, "Porter.")];
        for source in &mut sources {
            source.summary = Some("Fridays would do.".into());
        }
        reader.leave_out("now", &mut sources, &mut brief);
        assert_eq!(sources.iter().map(|source| (source.text.as_str(), source.summary.is_some())).collect::<Vec<_>>(),
            [("fn main() {}", true), ("the badge", false), ("Porter.", true)]);
        assert_eq!(brief.as_deref(), Some("Sound calm. "));
        // A brief that was not read stays as it is.
        let mut brief = Some("Another one.".to_owned());
        reader.leave_out("now", &mut sources, &mut brief);
        assert_eq!((sources.len(), brief.as_deref()), (3, Some("Another one.")));
    }
}
