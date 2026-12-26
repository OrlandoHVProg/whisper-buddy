//! Preparation notes mix what a candidate plans to say with what is only for them. Read what an
//! interview can bring to an answer once, before a question waits for it, and remember which
//! passages stay private. Only hashes and positions are kept after that, in memory. What the
//! person decides about a sentence is saved apart and counts more.
use super::{
    audit_result, gemini_request, json, memory, read_text_response, retry_after, sent_text, watch,
    ActiveRequest, GeminiCredential, Generation, Provider, Requests, Source, SourceKind, TextFailure, Value,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use crate::whisperbuddy::local_context::prose;
use memory::private_choices::Choice;
use tauri::{AppHandle, Emitter, Manager};

pub(crate) mod review;

const WAIT: Duration = Duration::from_secs(120);
/// Nobody waits for this reading, so a busy provider gets more time than with a question.
const RETRY_DELAYS: [Duration; 4] = [Duration::from_secs(2), Duration::from_secs(6), Duration::from_secs(15), Duration::from_secs(30)];
const RETRY_AFTER: Duration = Duration::from_secs(120);
/// The provider can ask for a longer rest, but at most until its quota is new.
const LONGEST_REST: Duration = Duration::from_secs(24 * 60 * 60);
/// After this long without another failure, a model starts again as if it had none.
const FAILURES_COUNT: Duration = Duration::from_secs(30 * 60);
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
/// The models that a person can choose to read the notes. The first one is for who did not choose:
/// its free readings last all day. The other one misses fewer private sentences, but has few of them.
pub(in crate::whisperbuddy) const MODELS: [&str; 2] = [RESERVE, "gemini-4-hydrogen"];
/// The one that reads when the chosen one cannot, because it is seldom busy.
const RESERVE: &str = super::DEFAULT_GEMINI_FLASH_MODEL;

fn chosen_model(record: &memory::Meeting) -> &'static str {
    MODELS.into_iter().find(|model| record.options.notes_model.as_deref() == Some(model)).unwrap_or(MODELS[0])
}

/// How long a busy model is asked again, and how long it rests after that. The reserve reads for the
/// others, so they are asked less each time and do not spend their quota while they are busy.
fn patience(model: &str, failures: u32) -> (&'static [Duration], Duration) {
    match failures {
        _ if model == RESERVE => (&RETRY_DELAYS, RETRY_AFTER),
        0 => (&RETRY_DELAYS[..2], RETRY_AFTER),
        _ => (&[], RETRY_AFTER * 2u32.pow(failures.min(4))),
    }
}

#[derive(Default)]
pub(super) struct PrivateNotes(Mutex<State>);

/// The document of a page and the hash of its text.
type Key = (String, [u8; 32]);

/// What each model found private in a page that it read, and every page of its PDF with that text.
#[derive(Default)]
struct Read {
    text: String,
    places: Vec<i64>,
    private: HashMap<&'static str, Vec<Range<usize>>>,
}

impl Read {
    /// The model whose marks count: the chosen one if it read the page, or else the one that did.
    fn reader(&self, chosen: &str) -> Option<&'static str> {
        MODELS.into_iter().filter(|model| self.private.contains_key(model)).min_by_key(|model| *model != chosen)
    }

    fn marks(&self, chosen: &str) -> &[Range<usize>] {
        self.reader(chosen).map_or(&[], |model| &self.private[model])
    }
}

type Pages = HashMap<Key, Read>;

/// By interview, because who listens decides what they may hear.
#[derive(Default)]
struct State {
    read: HashMap<String, Pages>,
    /// What the answers used and is not read beforehand.
    used: HashMap<String, Vec<Source>>,
    /// What the person decided about the sentences, and the model that they chose.
    choices: HashMap<String, Vec<Choice>>,
    chosen: HashMap<String, &'static str>,
    /// How many times something new was found private, or the person changed it.
    found: HashMap<String, usize>,
    /// The models that could not read.
    resting: HashMap<&'static str, Rest>,
}

struct Rest {
    failures: u32,
    until: Instant,
}

impl State {
    fn learn(&mut self, interview: &str, read: Pages) {
        *self.found.entry(interview.to_owned()).or_default() += passages_in(&read);
        add(self.read.entry(interview.to_owned()).or_default(), read);
    }

    fn decide(&mut self, interview: &str, choices: Vec<Choice>) {
        if self.choices.get(interview).map_or(&[][..], Vec::as_slice) != choices {
            *self.found.entry(interview.to_owned()).or_default() += 1;
            self.choices.insert(interview.to_owned(), choices);
        }
    }

    fn choose(&mut self, interview: &str, model: &'static str) {
        if self.chosen.insert(interview.to_owned(), model).is_some_and(|before| before != model) {
            *self.found.entry(interview.to_owned()).or_default() += 1;
        }
    }

    fn chosen(&self, interview: &str) -> &'static str {
        self.chosen.get(interview).copied().unwrap_or(MODELS[0])
    }

    fn failures(&self, model: &str) -> u32 {
        self.resting.get(model).filter(|rest| rest.until.elapsed() < FAILURES_COUNT).map_or(0, |rest| rest.failures)
    }

    fn rest(&mut self, model: &'static str, asked: Option<Duration>) {
        let failures = self.failures(model);
        let time = patience(model, failures).1.max(asked.unwrap_or_default()).min(LONGEST_REST);
        // Two interviews can read at once, and the longest rest counts.
        let until = self.resting.get(model).map_or(Instant::now(), |rest| rest.until).max(Instant::now() + time);
        self.resting.insert(model, Rest { failures: failures + 1, until });
    }

    /// The model could read. If it rests, that is of a later request.
    fn worked(&mut self, model: &str) {
        self.resting.retain(|other, rest| *other != model || rest.until > Instant::now());
    }
}

/// How many private passages there are in some pages.
fn passages_in(pages: &Pages) -> usize {
    pages.values().flat_map(|page| page.private.values()).map(Vec::len).sum()
}

/// What an interview can bring to an answer that may hold something private, by document.
pub(super) struct Notes(Vec<Document>);

/// A PDF, a note, the previous session or the brief.
#[derive(Clone, Debug, PartialEq)]
struct Document {
    /// The brief has none.
    id: String,
    /// The same one after it changes.
    lasting: String,
    name: String,
    kind: Option<SourceKind>,
    /// Without it, there are only the excerpts that the answers used.
    whole: bool,
    pages: Vec<Page>,
}

/// A page, a fragment of a note or a turn: the text of one source.
#[derive(Clone, Debug, PartialEq)]
struct Page {
    place: Option<i64>,
    speaker: Option<String>,
    /// Said by the candidate into the microphone.
    own: bool,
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
        SourceKind::Transcript => source.meeting_id.clone(),
        _ => written(source).map(|(revision, file)| format!("{revision}:{}", file.display())),
    }
}

/// The document whatever its version, for what the person decides about it.
fn lasting_id(source: &Source) -> Option<String> {
    match &source.local {
        Some(_) => written(source).map(|(_, file)| file.display().to_string()),
        None => document_id(source),
    }
}

/// The version of a note and its file. A repository can hold the same note that a linked folder
/// has, and Git keeps the name that it had when it was added, so the disk says which one it is.
fn written(source: &Source) -> Option<(&str, Cow<'_, Path>)> {
    let local = source.local.as_ref()?;
    let file = match source.kind {
        SourceKind::Obsidian => Cow::Borrowed(local.file.as_path()),
        SourceKind::Git if prose(&local.path) => local.file.canonicalize().map_or(Cow::Borrowed(local.file.as_path()), Cow::Owned),
        _ => return None,
    };
    Some((&local.revision, file))
}

/// Where a text is in its document: the page, or when a turn starts. A fragment of a note has none.
fn place(source: &Source) -> Option<i64> {
    source.page.or(source.start_ms)
}

/// A text that an answer can carry, and where it is from.
struct Passage<'a> {
    id: String,
    lasting: String,
    place: Option<i64>,
    text: &'a str,
}

impl<'a> Passage<'a> {
    fn of(source: &'a Source) -> Option<Self> {
        Some(Self { id: document_id(source)?, lasting: lasting_id(source)?, place: place(source), text: sent_text(source) })
    }

    fn brief(text: &'a str) -> Self {
        Self { id: String::new(), lasting: String::new(), place: None, text }
    }
}

/// A passage without what stays private, and that. `sorted` if somebody looked for all of it.
#[derive(Debug, PartialEq)]
struct Split {
    open: String,
    kept: Vec<String>,
    sorted: bool,
}

impl Notes {
    fn new(material: Vec<Source>, brief: Option<&str>) -> Self {
        let mut notes = Self(Vec::new());
        let mut seen = HashSet::new();
        // What an answer used can also come with its whole document.
        for source in material.iter().filter(|source| seen.insert(source.id.as_str())) {
            notes.add(source, true);
        }
        let mut documents = notes.0;
        if let Some(brief) = brief.filter(|text| !text.trim().is_empty()) {
            let page = Page { place: None, speaker: None, own: false, text: brief_sent(brief) };
            documents.push(Document { id: String::new(), lasting: String::new(), name: "Candidate's brief".into(), kind: None, whole: true, pages: vec![page] });
        }
        // A search brings the turns by how much they help, and what surrounds each one matters.
        for document in documents.iter_mut().filter(|document| document.kind == Some(SourceKind::Transcript)) {
            document.pages.sort_by_key(|page| page.place);
        }
        documents.sort_by_key(Document::chars);
        let mut chars = 0;
        documents.retain(|document| {
            chars += document.chars();
            chars <= MOST_READ
        });
        Self(documents)
    }

    /// Add the text of a source to its document. One that does not fit in a request stays unread.
    fn add(&mut self, source: &Source, whole: bool) {
        let Some((id, lasting)) = document_id(source).zip(lasting_id(source)) else { return };
        let speaker = source.speaker.as_ref().map(|name| name.chars().take(SPEAKER_CHARS).collect());
        let page = Page { place: place(source), speaker, own: source.own, text: sent_text(source).to_owned() };
        if page.text.trim().is_empty() || page.size() > REQUEST_CHARS {
            return;
        }
        let at = self.0.iter().position(|document| document.id == id).unwrap_or_else(|| {
            self.0.push(Document { id, lasting, kind: Some(source.kind), whole, pages: Vec::new(), name: name(source) });
            self.0.len() - 1
        });
        // A search can find one passage both as a note and in the repository that holds it.
        if source.local.is_none() || !self.0[at].pages.contains(&page) {
            self.0[at].pages.push(page);
        }
    }

    /// Add what the answers used of the notes, for the person to see it. It takes no room from the documents.
    fn with_used(mut self, notes: &[Source]) -> Self {
        notes.iter().for_each(|note| self.add(note, false));
        self.0.sort_by_key(Document::chars);
        self
    }

    fn contain(&self, documents: &[Document]) -> bool {
        documents.iter().all(|part| self.0.iter().any(|document| {
            document.id == part.id && part.pages.iter().all(|page| document.pages.contains(page))
        }))
    }
}

fn name(source: &Source) -> String {
    let title = source.local.as_ref().map(|local| &local.title);
    source.document_name.as_ref().or(title).or(source.meeting_title.as_ref()).cloned().unwrap_or_default()
}

/// The part of the brief that an answer receives.
pub(super) fn brief_sent(text: &str) -> String {
    text.chars().take(BRIEF_CHARS).collect()
}

fn key(document: &str, text: &str) -> Key {
    (document.to_owned(), Sha256::digest(text).into())
}

fn source_key(source: &Source) -> Option<Key> {
    Some(key(&document_id(source)?, sent_text(source)))
}

fn read_by(pages: Option<&Pages>, key: &Key, model: &str) -> bool {
    pages.and_then(|pages| pages.get(key)).is_some_and(|page| page.private.contains_key(model))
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
        page.text = new.text;
        page.places.extend(new.places);
        for (model, private) in new.private {
            let known = page.private.entry(model).or_default();
            *known = joined(known.drain(..).chain(private).collect());
        }
    }
}

impl PrivateNotes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// What is left to read, and the model that can read it now. What the reserve reads is left again
    /// when the chosen model is back.
    fn unread(&self, interview: &str, notes: Notes, chosen: &'static str) -> Option<(&'static str, Vec<Document>)> {
        let state = self.state();
        let model = [chosen, RESERVE].into_iter().find(|model| state.resting.get(model).is_none_or(|rest| rest.until <= Instant::now()))?;
        let pages = state.read.get(interview);
        let mut unread = notes.0;
        for document in &mut unread {
            document.pages.retain(|page| [chosen, model].iter().all(|model| !read_by(pages, &key(&document.id, &page.text), model)));
        }
        unread.retain(|document| !document.pages.is_empty());
        (!unread.is_empty()).then_some((model, unread))
    }

    /// Remember what an answer uses, to read it for the next ones. A turn can be corrected later.
    fn use_now<'a>(&self, interview: &str, sources: impl IntoIterator<Item = &'a Source>) {
        let mut state = self.state();
        let used = state.used.entry(interview.to_owned()).or_default();
        for source in sources.into_iter().filter(|source| source.kind != SourceKind::Pdf && document_id(source).is_some()) {
            match used.iter_mut().find(|known| known.id == source.id) {
                Some(known) => known.clone_from(source),
                None => used.push(source.clone()),
            }
        }
    }

    fn used(&self, interview: &str) -> Vec<Source> {
        self.state().used.get(interview).cloned().unwrap_or_default()
    }

    /// What the answers used and the chosen model has not read.
    fn used_unread(&self, interview: &str, chosen: &str) -> Vec<Source> {
        let mut used = self.used(interview);
        let state = self.state();
        used.retain(|source| !source_key(source).is_some_and(|key| read_by(state.read.get(interview), &key, chosen)));
        used
    }

    /// Try again now with the models that could not read.
    fn ask_again(&self) {
        self.state().resting.clear();
    }

    /// Leave only the sources that were read.
    pub(super) fn retain_read(&self, interview: &str, sources: &mut Vec<Source>) {
        let state = self.state();
        let pages = state.read.get(interview);
        sources.retain(|source| pages.zip(source_key(source)).is_some_and(|(pages, key)| pages.contains_key(&key)));
    }

    pub(super) fn forget(&self, meeting_id: &str) {
        let mut state = self.state();
        state.read.remove(meeting_id);
        state.used.remove(meeting_id);
        state.choices.remove(meeting_id);
        state.chosen.remove(meeting_id);
        state.found.remove(meeting_id);
        for used in state.used.values_mut() {
            used.retain(|source| source.meeting_id.as_deref() != Some(meeting_id));
        }
    }

    /// What an answer must respect. Only Gemini Flash has notes read before, but what the person
    /// decided counts with any provider. `saved` runs with the state held, so that an answer that
    /// is late does not bring back what was decided before.
    pub(super) fn for_answer(
        &self, provider: Provider, record: &memory::Meeting, saved: impl FnOnce() -> Result<(Vec<Choice>, &'static str), String>,
    ) -> Result<Option<&Self>, String> {
        let mut state = self.state();
        let (choices, chosen) = saved()?;
        let respected = record.profile == memory::Profile::Interview && (provider == Provider::GeminiFlash || !choices.is_empty());
        state.decide(&record.id, choices);
        state.choose(&record.id, chosen);
        Ok(respected.then_some(self))
    }

    /// It changes with what is private. An answer from before can hold it.
    pub(super) fn found(&self, interview: &str) -> usize {
        self.state().found.get(interview).copied().unwrap_or_default()
    }

    /// What an answer sends of a page without its private passages, and those passages. Of an
    /// excerpt of a page with something private, nothing is left. `None` if nothing is known.
    fn split(&self, interview: &str, passage: &Passage) -> Option<Split> {
        let Passage { id, lasting, place, text } = passage;
        if text.trim().is_empty() {
            return Some(Split { open: (*text).to_owned(), kept: Vec::new(), sorted: true });
        }
        let state = self.state();
        let choices = about(state.choices.get(interview).map_or(&[], Vec::as_slice), lasting, *place);
        let chosen = state.chosen(interview);
        let pages = state.read.get(interview);
        let around: Vec<_> = pages.into_iter().flatten()
            .filter(|((document, _), page)| document == id && place.is_some_and(|place| page.places.contains(&place)))
            .map(|(_, page)| page).collect();
        // An excerpt of a page that was read can be all the text of another one.
        let whole = pages.and_then(|pages| pages.get(&key(id, text)))
            .filter(|page| around.is_empty() || around.iter().any(|own| own.text == page.text));
        let (sorted, private) = if let Some(page) = whole {
            (true, kept(text, page.marks(chosen), choices))
        } else {
            // Without the sentence it is an excerpt, which can have a part of it.
            let cut = |choice: &Choice| place.is_some() && !choice.hidden.is_empty() && places(text, &choice.sentence).is_empty();
            let sorted = !around.is_empty();
            if around.iter().any(|page| !kept(&page.text, page.marks(chosen), choices.clone()).is_empty()) || !sorted && choices.clone().any(cut) {
                (sorted, std::iter::once(0..text.len()).collect())
            } else {
                (sorted, kept(text, &[], choices))
            }
        };
        if !sorted && private.is_empty() {
            return None;
        }
        let mut open = String::with_capacity(text.len());
        let mut kept = Vec::new();
        let mut start = 0;
        for range in private {
            open.push_str(&text[start..range.start]);
            kept.push(text[range.clone()].trim().to_owned());
            start = range.end;
        }
        open.push_str(&text[start..]);
        Some(Split { open, kept, sorted })
    }

    fn holds_private(&self, interview: &str, source: &Source) -> bool {
        Passage::of(source).and_then(|passage| self.split(interview, &passage)).is_some_and(|split| !split.kept.is_empty())
    }

    /// A heading repeats in every fragment of its section, and a summary tells the rest of a turn.
    fn mixed(&self, interview: &str, source: &Source) -> bool {
        let Some((id, lasting)) = document_id(source).zip(lasting_id(source)) else { return false };
        let state = self.state();
        let chosen = state.chosen(interview);
        state.read.get(interview).is_some_and(|read| read.iter().any(|((document, _), page)| *document == id && !page.marks(chosen).is_empty()))
            || state.choices.get(interview).into_iter().flatten().any(|choice| choice.document == lasting && !choice.hidden.is_empty())
    }

    /// Whether an answer would carry something that is known to be private.
    pub(super) fn found_in(&self, interview: &str, sources: &[Source], brief: Option<&str>) -> bool {
        brief.and_then(|brief| self.split(interview, &Passage::brief(brief))).is_some_and(|split| !split.kept.is_empty())
            || sources.iter().any(|source| self.holds_private(interview, source))
    }

    /// For the answers without a place for what is kept back, such as the ones about code. A
    /// source with something private stays out whole.
    pub(super) fn leave_out(&self, interview: &str, sources: &mut Vec<Source>, brief: &mut Option<String>) {
        sources.retain_mut(|source| {
            if document_id(source).is_some() && (self.mixed(interview, source) || sent_text(source).len() < source.text.len()) {
                source.summary = None;
                if let Some(local) = &mut source.local {
                    local.heading = None;
                }
            }
            !self.holds_private(interview, source)
        });
        if let Some(split) = brief.as_deref().and_then(|text| self.split(interview, &Passage::brief(&brief_sent(text)))) {
            *brief = Some(split.open).filter(|text| !text.trim().is_empty());
        }
    }

    /// Take the private passages out of the numbered sources and the brief. `None` if nothing is known.
    pub(super) fn keep_back(&self, interview: &str, sources: &[Source], references: &mut [Value], brief: &mut Option<String>) -> Option<KeptBack> {
        let mut kept_back = KeptBack { passages: Vec::new(), not_sorted: Vec::new() };
        let mut known = false;
        // A passage keeps the number of its source, so it is cited like the rest. The brief has none.
        for (source, reference) in sources.iter().zip(references) {
            let Some(passage) = Passage::of(source) else { continue };
            let cite = reference["cite"].clone();
            // Nobody read the end of a long turn, and its summary can tell it.
            if self.mixed(interview, source) || sent_text(source).len() < source.text.len() {
                reference["summary"] = Value::Null;
                if let Some(heading) = reference.pointer_mut("/file/heading") {
                    *heading = Value::Null;
                }
            }
            let split = self.split(interview, &passage);
            if !split.as_ref().is_some_and(|split| split.sorted) {
                kept_back.not_sorted.push(cite.clone());
            }
            if let Some(split) = split {
                known = true;
                reference["text"] = json!(split.open);
                kept_back.passages.extend(split.kept.into_iter().map(|text| json!({"cite": cite, "text": text})));
            }
        }
        if let Some(text) = brief.as_mut().filter(|text| !text.trim().is_empty()) {
            let split = self.split(interview, &Passage::brief(text));
            if !split.as_ref().is_some_and(|split| split.sorted) {
                kept_back.not_sorted.push(json!("brief"));
            }
            if let Some(split) = split {
                known = true;
                *text = split.open;
                kept_back.passages.extend(split.kept.into_iter().map(|text| json!({"text": text})));
            }
        }
        known.then_some(kept_back)
    }

    #[cfg(test)]
    pub(super) fn mark(&self, interview: &str, document: &str, place: Option<i64>, text: &str, private: &[&str]) {
        let private = private.iter().map(|part| {
            let start = text.find(part).unwrap();
            start..start + part.len()
        }).collect();
        let read = Read { text: text.into(), places: place.into_iter().collect(), private: HashMap::from([(MODELS[0], private)]) };
        self.state().learn(interview, HashMap::from([(key(document, text), read)]));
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

/// The characters of a text that are not spaces, because line breaks change between copies.
fn letters(text: &str) -> Vec<(usize, char)> {
    text.char_indices().filter(|(_, c)| !c.is_whitespace()).collect()
}

/// The words of `part` wherever they are in `text`, whatever the line breaks.
fn copies<'a>(text: &'a str, letters: &'a [(usize, char)], part: &'a [char]) -> impl Iterator<Item = &'a [(usize, char)]> {
    let cuts_word = |outside: Option<char>, inside: char| inside.is_alphanumeric() && outside.is_some_and(char::is_alphanumeric);
    letters.windows(part.len().max(1)).filter(move |window| {
        let range = spanned(window);
        window.iter().map(|(_, c)| c).eq(part)
            && !cuts_word(text[..range.start].chars().next_back(), window[0].1)
            && !cuts_word(text[range.end..].chars().next(), window[window.len() - 1].1)
    })
}

/// From the first of these characters to the last one.
fn spanned(letters: &[(usize, char)]) -> Range<usize> {
    match letters {
        [first, .., last] => first.0..last.0 + last.1.len_utf8(),
        [only] => only.0..only.0 + only.1.len_utf8(),
        [] => 0..0,
    }
}

/// Where the words of `part` are in `text`. `None` if they are not there or if they are in more
/// than one place.
fn locate(text: &str, part: &str) -> Option<Range<usize>> {
    let (letters, part) = (letters(text), part.chars().filter(|c| !c.is_whitespace()).collect::<Vec<_>>());
    let mut found = copies(text, &letters, &part).map(spanned);
    found.next().filter(|_| found.next().is_none())
}

/// Every copy of a sentence in a text. The same words inside another sentence are not one.
fn places(text: &str, words: &str) -> Vec<Vec<(usize, char)>> {
    let (letters, sentence) = (letters(text), words.chars().filter(|c| !c.is_whitespace()).collect::<Vec<_>>());
    copies(text, &letters, &sentence).filter(|copy| {
        let Range { start, end } = spanned(copy);
        let (before, after) = (&text[..start], &text[end..]);
        let new_line = |spaces: &str| spaces.contains('\n');
        let starts = before.trim_end().is_empty() || closes(before.trim_end()) || new_line(&before[before.trim_end().len()..]);
        let ends = after.trim_start().is_empty() || closes(&text[start..end]) || new_line(&after[..after.len() - after.trim_start().len()]);
        starts && ends && text[start..end].split_whitespace().eq(words.split_whitespace())
    }).map(<[_]>::to_vec).collect()
}

/// What the person decided about the sentences of one place.
fn about<'a>(choices: &'a [Choice], document: &'a str, place: Option<i64>) -> impl Iterator<Item = &'a Choice> + Clone {
    choices.iter().filter(move |choice| choice.document == document && choice.page == place)
}

/// What the person hid of a sentence that a text only starts or ends with. The fragments of a note
/// are cut by length, so a new line above can leave a sentence between two of them.
fn cut_off(text: &str, choice: &Choice) -> Vec<Range<usize>> {
    if choice.page.is_some() || choice.hidden.is_empty() || !places(text, &choice.sentence).is_empty() {
        return Vec::new();
    }
    let (letters, found) = (letters(text), text.split_whitespace().collect::<Vec<_>>());
    let words: Vec<_> = choice.sentence.split_whitespace().collect();
    let count = |words: &[&str]| words.iter().map(|word| word.chars().count()).sum::<usize>();
    let start = (1..words.len()).find(|&at| found.starts_with(&words[at..])).map(|at| (count(&words[..at]), &letters[..count(&words[at..])]));
    let end = (1..words.len()).rev().find(|&at| found.ends_with(&words[..at])).map(|at| (0, &letters[letters.len() - count(&words[..at])..]));
    start.into_iter().chain(end).flat_map(|(before, part)| choice.hidden.iter().filter_map(move |hidden| {
        part.get(hidden.start.saturating_sub(before)..hidden.end.saturating_sub(before).min(part.len()))
    })).map(spanned).filter(|range| !range.is_empty()).collect()
}

/// What stays private of the sentences without a decision.
fn by_default<'a>(text: &str, marked: &[Range<usize>], choices: impl Iterator<Item = &'a Choice>) -> Vec<Range<usize>> {
    joined(marked.iter().cloned().chain(choices.flat_map(|choice| cut_off(text, choice))).collect())
}

/// What stays private of a text: what Gemini marked, except in the sentences that the person decided.
fn kept<'a>(text: &str, marked: &[Range<usize>], choices: impl Iterator<Item = &'a Choice> + Clone) -> Vec<Range<usize>> {
    let marked = by_default(text, marked, choices.clone());
    let mut private = choices.fold(marked, |private, choice| decided(private, &places(text, &choice.sentence), &choice.hidden));
    private.retain(|range| !text[range.clone()].trim().is_empty());
    private
}

/// What stays private when the person decided about a sentence: of its copies, only what they hid.
fn decided(mut private: Vec<Range<usize>>, places: &[Vec<(usize, char)>], hidden: &[Range<usize>]) -> Vec<Range<usize>> {
    for place in places {
        let Range { start, end } = spanned(place);
        private = private.into_iter().flat_map(|range| [range.start..range.end.min(start), range.start.max(end)..range.end])
            .filter(|range| !range.is_empty()).collect();
        private.extend(hidden.iter().filter_map(|hidden| place.get(hidden.clone())).map(spanned).filter(|range| !range.is_empty()));
    }
    joined(private)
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

/// A numbered sentence: its document, its page with the text, and its position there. In a
/// conversation, also who says it.
struct Sentence<'a> {
    document: usize,
    speaker: Option<&'a str>,
    own: bool,
    page: Key,
    text: &'a str,
    range: Range<usize>,
}

impl Sentence<'_> {
    fn words(&self) -> &str {
        &self.text[self.range.clone()]
    }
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
                let Document { id, lasting, name, kind, whole, .. } = document;
                request.push(Document { id: id.clone(), lasting: lasting.clone(), name: name.clone(), kind: *kind, whole: *whole, pages: Vec::new() });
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
        for Page { speaker, own, text, .. } in &document.pages {
            let page = key(&document.id, text);
            let speaker = speaker.as_deref();
            let who = speaker.map(|name| format!("[{name}] ")).unwrap_or_default();
            for range in sentences(text) {
                let words = text[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
                index.push(Sentence { document: i + 1, speaker, own: *own, page: page.clone(), text, range });
                listed.push(format!("{}. {who}{words}", index.len()));
            }
        }
        let mut entry = json!({"document": i + 1, "name": document.name.rsplit(['/', '\\']).next(), "sentences": listed});
        if document.kind == Some(SourceKind::Transcript) {
            entry["kind"] = json!("transcript of an earlier conversation");
        }
        entry
    }).collect();
    (json!({"documents": documents}), index)
}

/// What somebody else says right before or after a private passage of a conversation, which asks
/// for it or reacts to it and so gives it away. A word or two in between changes nothing.
fn echoes(index: &[Sentence], private: &[bool]) -> HashSet<usize> {
    let mut found = HashSet::new();
    let sentences: Vec<_> = index.iter().zip(private).enumerate().collect();
    for conversation in sentences.chunk_by(|(_, (a, _)), (_, (b, _))| a.document == b.document) {
        // The private matters are of the candidate. Without a microphone, it is who says most of them.
        let mut said: HashMap<&str, usize> = HashMap::new();
        for (_, (sentence, _)) in conversation.iter().filter(|(_, (_, private))| **private) {
            *said.entry(sentence.speaker.unwrap_or_default()).or_default() += sentence.words().len();
        }
        let Some((most, _)) = said.into_iter().max_by_key(|(name, length)| (*length, *name)) else { continue };
        let heard = conversation.iter().any(|(_, (sentence, _))| sentence.own);
        let candidate = |sentence: &Sentence| if heard { sentence.own } else { sentence.speaker.unwrap_or_default() == most };
        let mut look = |sentences: &mut dyn Iterator<Item = &(usize, (&Sentence, &bool))>| {
            let mut near = false;
            for (at, (sentence, private)) in sentences {
                let own = candidate(sentence);
                if near && !own {
                    found.insert(*at);
                }
                near = own && **private || near && sentence.words().split_whitespace().count() <= 2;
            }
        };
        look(&mut conversation.iter());
        look(&mut conversation.iter().rev());
    }
    found
}

/// The passages of each page that a model finds private, and how many sentences it left undecided.
/// Those stay private, because nothing says that they are not. `None` if the output does not decide
/// about these documents.
fn private_ranges(model: &'static str, output: &str, documents: &[Document], index: &[Sentence]) -> Option<(Pages, usize)> {
    let decided: Vec<Decided> = serde_json::from_str(output.trim()).ok()?;
    let mut read = Pages::new();
    let mut private: HashMap<&Key, Vec<Range<usize>>> = HashMap::new();
    for (document, page) in documents.iter().flat_map(|document| document.pages.iter().map(move |page| (document, page))) {
        let read = read.entry(key(&document.id, &page.text)).or_default();
        read.text.clone_from(&page.text);
        // A search brings excerpts of a PDF page. A turn with another text was corrected.
        read.places.extend(page.place.filter(|_| document.kind == Some(SourceKind::Pdf)));
        read.private.entry(model).or_default();
    }
    let mut shared = vec![None; documents.len()];
    let mut missing = vec![true; index.len()];
    let mut found = vec![false; index.len()];
    for document in decided {
        let known = shared.get_mut(document.document.checked_sub(1)?)?;
        let own = index.iter().any(|sentence| sentence.document == document.document);
        // One with something private is not shared, whatever it says.
        let open = document.shared && document.sentences.iter().all(|sentence| sentence.private.is_empty());
        if known.replace(open).is_some() || (!document.shared && own && document.sentences.is_empty()) {
            return None;
        }
        for Decision { id, private: words } in document.sentences {
            let at = id.checked_sub(1)?;
            let sentence = index.get(at).filter(|sentence| sentence.document == document.document)?;
            missing[at] = false;
            if words.contains(char::is_alphanumeric) {
                found[at] = true;
                // Words that are not in one place of the sentence keep all of it back.
                let Range { start, end } = sentence.range;
                let words = locate(&sentence.text[start..end], &words).unwrap_or(0..end - start);
                private.entry(&sentence.page).or_default().push(start + words.start..start + words.end);
            }
        }
    }
    let shared: Vec<bool> = shared.into_iter().collect::<Option<_>>()?;
    let mut undecided = 0;
    for (sentence, _) in index.iter().zip(missing).filter(|(sentence, missing)| *missing && !shared[sentence.document - 1]) {
        undecided += 1;
        private.entry(&sentence.page).or_default().push(sentence.range.clone());
    }
    for sentence in echoes(index, &found).into_iter().map(|at| &index[at]) {
        private.entry(&sentence.page).or_default().push(sentence.range.clone());
    }
    for (page, private) in private {
        read.get_mut(page)?.private.insert(model, joined(private));
    }
    Some((read, undecided))
}

fn body(documents: &Value) -> Value {
    // The model writes the fields in this order, or else in alphabetical order.
    let config = json!({
        "maxOutputTokens": 32768, "responseMimeType": "application/json", "thinkingConfig": {"thinkingLevel": "MEDIUM"},
        "responseJsonSchema": {"type": "array", "items": {
            "type": "object", "required": ["document", "shared", "sentences"], "propertyOrdering": ["document", "shared", "sentences"],
            "properties": {"document": {"type": "integer"}, "shared": {"type": "boolean"}, "sentences": {"type": "array", "items": {
                "type": "object", "required": ["id", "private"], "propertyOrdering": ["id", "private"],
                "properties": {"id": {"type": "integer"}, "private": {"type": "string"}},
            }}},
        }},
    });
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

/// Whether Gemini reads the material of this meeting before it answers.
fn reads(record: &memory::Meeting) -> bool {
    record.profile == memory::Profile::Interview && record.options.provider == Some(Provider::GeminiFlash)
}

/// What the person chose for an interview: about the sentences, and the model that reads them.
pub(super) fn saved(app: &AppHandle, meeting_id: &str) -> Result<(Vec<Choice>, &'static str), String> {
    Ok((memory::private_choices::private_choices(app, meeting_id)?, chosen_model(&memory::meeting_for(app, meeting_id)?)))
}

/// The model chosen now and the material that it can read, away from the threads that answer.
async fn material(app: &AppHandle, meeting_id: &str) -> Result<(&'static str, Notes), String> {
    let (app, id) = (app.clone(), meeting_id.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let record = memory::meeting_for(&app, &id)?;
        let chosen = chosen_model(&record);
        if !reads(&record) {
            return Ok((chosen, Notes(Vec::new())));
        }
        let used = app.state::<Requests>().private_notes.used_unread(&id, chosen);
        Ok((chosen, Notes::new(memory::interview_material(&app, &record, used)?, record.brief.as_deref())))
    }).await.map_err(|error| error.to_string())?
}

async fn unread(app: &AppHandle, meeting_id: &str) -> Result<Option<(&'static str, Vec<Document>)>, String> {
    let (chosen, notes) = material(app, meeting_id).await?;
    Ok(app.state::<Requests>().private_notes.unread(meeting_id, notes, chosen))
}

pub(super) fn request_id(meeting_id: &str) -> String {
    format!("private-notes-{meeting_id}")
}

async fn read(app: &AppHandle, meeting_id: &str) -> Result<(), String> {
    let state = app.state::<Requests>();
    let request_id = request_id(meeting_id);
    let tell = || app.emit("wb-private-notes", json!({"meetingId": meeting_id}));
    // Look again at the end: a question can use something else while the last request finishes.
    while unread(app, meeting_id).await?.is_some() {
        // Registered like a question, so that a deletion stops it. With false, other options leave
        // the request without use, and what is left to read can be something else.
        let (cancel, mut cancelled) = watch::channel(false);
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
            while let Some((model, documents)) = unread(app, meeting_id).await? {
                let next = requests(&documents).into_iter().next().unwrap_or_default();
                if !read_together(app, meeting_id, model, &next).await? {
                    return Ok(false);
                }
                // The next question already uses these marks, so whoever is looking sees them too.
                let _ = tell();
            }
            Ok(true)
        };
        let goes_on: Result<bool, String> = tokio::select! {
            biased;
            _ = cancelled.changed() => Ok(!*cancelled.borrow()),
            result = reading => result,
        };
        state.active.lock().await.remove(&request_id);
        let _ = tell();
        if !goes_on? {
            break;
        }
    }
    Ok(())
}

/// Read some documents with one request, repeated while the provider is busy. False if no model can
/// read now.
async fn read_together(app: &AppHandle, meeting_id: &str, model: &'static str, documents: &[Document]) -> Result<bool, String> {
    let start = Instant::now();
    let (request, index) = numbered(documents);
    let mut attempts: Vec<u64> = Vec::new();
    let size = request.to_string().len();
    let requests = app.state::<Requests>();
    let (delays, _) = patience(model, requests.private_notes.state().failures(model));
    let minute = requests.minutes.of(model);
    let result = loop {
        // The questions go first when little is left of the minute.
        while !minute.take(size, Instant::now()) {
            tokio::time::sleep(NEXT_LOOK).await;
        }
        attempts.push(start.elapsed().as_millis() as u64);
        let result = tokio::time::timeout(WAIT, exchange(app, meeting_id, model, documents, &request)).await
            .unwrap_or_else(|_| Err(TextFailure::new("", "timed_out", 0)));
        let Some(delay) = result.as_ref().err().and_then(|failure| retry_delay(failure, attempts.len(), delays)) else {
            break result;
        };
        tokio::time::sleep(delay).await;
    };
    let mut asked = None;
    let (outcome, status, usage, found, undecided) = match result {
        Err(failure) => {
            asked = failure.retry_after;
            (failure.kind, failure.provider_status.or(failure.http_status), None, None, None)
        }
        Ok(generated) => match private_ranges(model, &generated.text, documents, &index) {
            Some((found, undecided)) => ("read", None, generated.usage, Some(found), Some(undecided)),
            None => ("invalid", None, generated.usage, None, None),
        },
    };
    let marked = found.as_ref().map(passages_in);
    {
        let mut state = requests.private_notes.state();
        if let Some(found) = found {
            state.worked(model);
            state.learn(meeting_id, found);
        } else if !matches!(outcome, "source_changed" | "configuration") {
            state.rest(model, asked);
        }
    }
    audit_result(app, meeting_id, json!({
        "provider": Provider::GeminiFlash, "model": model, "purpose": "private_notes", "outcome": outcome,
        "httpStatus": status, "elapsedMs": start.elapsed().as_millis() as u64, "attemptStartedMs": attempts, "documents": documents.len(),
        "sentences": index.len(), "privatePassages": marked, "undecided": undecided, "usage": usage,
    }))?;
    // When the notes changed there is something else to read, but without a key there is no model.
    Ok(outcome != "configuration")
}

/// The client is the one that answers questions, with a shorter limit than a reading needs.
fn reading_request(client: &reqwest::Client, model: &str, key: &str, request: &Value) -> Result<reqwest::RequestBuilder, String> {
    Ok(gemini_request(client, model, key, body(request))?.timeout(WAIT))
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
    if !material(app, meeting_id).await.map_err(unprepared)?.1.contain(documents) || !app.state::<GeminiCredential>().holds(&key) {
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
fn retry_delay(failure: &TextFailure, attempts: usize, delays: &[Duration]) -> Option<Duration> {
    let busy = matches!(failure.provider_status.or(failure.http_status), Some(500 | 502 | 503 | 504));
    if !busy && !matches!(failure.kind, "connection" | "model_cooldown") {
        return None;
    }
    let delay = *delays.get(attempts.checked_sub(1)?)?;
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
        let pages = pages.iter().zip(1..).map(|(&text, place)| Page { place: Some(place), speaker: None, own: false, text: text.into() }).collect();
        Document { id: id.into(), lasting: id.into(), name: name.into(), kind: Some(SourceKind::Pdf), whole: true, pages }
    }

    /// What goes in the text of a passage that was read, and what is kept back.
    fn split(notes: &PrivateNotes, document: &str, place: Option<i64>, text: &str) -> Option<(String, Vec<String>)> {
        let passage = Passage { id: document.into(), lasting: document.into(), place, text };
        notes.split("now", &passage).map(|split| {
            assert!(split.sorted);
            (split.open, split.kept)
        })
    }

    fn choice(document: &str, page: Option<i64>, sentence: &str, hidden: &[&str]) -> Choice {
        let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).count();
        let hidden = hidden.iter().map(|part| {
            let start = letters(&sentence[..sentence.find(part).unwrap()]);
            start..start + letters(part)
        }).collect();
        Choice { document: document.into(), page, sentence: sentence.into(), hidden }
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
        let split = |document, text: &str| split(&notes, document, None, text);
        let read = |shared: bool, sentences: Value| private_ranges(MODELS[0], &json!([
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
            assert!(private_ranges(MODELS[0], &output.to_string(), &documents, &index).is_none(), "{output}");
        }
    }

    #[test]
    fn a_long_reading_is_not_cut_by_the_limit_of_an_answer() {
        let client = crate::whisperbuddy::providers::http().unwrap();
        let request = reading_request(&client, MODELS[0], "key", &json!({})).unwrap().build().unwrap();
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
        let waits: Vec<_> = (1..=RETRY_DELAYS.len() + 1).map(|attempts| retry_delay(&busy, attempts, &RETRY_DELAYS)).collect();
        assert_eq!(waits[..RETRY_DELAYS.len()], RETRY_DELAYS.map(Some));
        assert_eq!(waits.last(), Some(&None));
        // The reserve does not wait for all of them.
        assert_eq!([2, 3].map(|attempts| retry_delay(&busy, attempts, patience(MODELS[1], 0).0)), [Some(RETRY_DELAYS[1]), None]);
        let retry_delay = |failure: &TextFailure, attempts| retry_delay(failure, attempts, &RETRY_DELAYS);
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
        ], Some("Sound calm.")), MODELS[0]).map_or(Vec::new(), |(_, documents)| documents);
        assert_eq!(unread("now").len(), 3);
        // Of a document that was read in part, only the rest.
        reader.mark("now", "internal-cv", Some(1), "Porter.", &[]);
        assert_eq!(unread("now").iter().map(|document| document.pages.len()).collect::<Vec<_>>(), [1, 1, 1]);
        for (id, text) in [("internal-cv", "Porter."), ("internal-cv", "Gardener."), ("", "Sound calm."), ("internal-cv", "Smile.")] {
            reader.mark("now", id, None, text, &[]);
        }
        assert_eq!(unread("now"), [document("internal-notes", "notes.pdf", &["Smile."])]);
        for model in MODELS { reader.state().rest(model, None); }
        assert!(unread("now").is_empty());
        reader.ask_again();
        reader.mark("now", "internal-notes", Some(1), "Smile.", &["Smile."]);
        assert!(unread("now").is_empty());
        // Somebody else listens in another interview.
        assert_eq!((unread("next").len(), reader.found("now"), reader.found("next")), (3, 1, 0));
        reader.forget("now");
        assert_eq!((unread("now").len(), reader.found("now")), (3, 0));
        assert_eq!(Notes::new(Vec::new(), Some("Sound calm.")).0.len(), 1);
        assert!(Notes::new(Vec::new(), Some(" ")).0.is_empty());
    }

    /// What a model marks in some pages of a document.
    fn learn(reader: &PrivateNotes, model: &'static str, pages: &[(&str, Range<usize>)]) {
        let pages = pages.iter().map(|(text, private)| {
            (key("internal-cv", text), Read { text: (*text).into(), private: HashMap::from([(model, vec![private.clone()])]), ..Default::default() })
        }).collect();
        reader.state().learn("now", pages);
    }

    /// A model that could not read, once its rest is over.
    fn rested(reader: &PrivateNotes, model: &'static str) {
        reader.state().resting.get_mut(model).unwrap().until = Instant::now();
    }

    #[test]
    fn the_reserve_reads_only_while_the_chosen_model_cannot() {
        let [reserve, best] = MODELS;
        let reader = PrivateNotes::default();
        let unread = |chosen| reader.unread("now", Notes::new(vec![
            interview_page("cv", "cv.pdf", 1, "Porter."), interview_page("cv", "cv.pdf", 2, "Gardener."),
        ], None), chosen).map(|(model, documents)| (model, documents.iter().flat_map(|document| &document.pages).count()));
        assert_eq!((unread(best), unread(reserve)), (Some((best, 2)), Some((reserve, 2))));
        reader.state().rest(best, None);
        assert_eq!((unread(best), unread(reserve)), (Some((reserve, 2)), Some((reserve, 2))));
        learn(&reader, reserve, &[("Porter.", 0..6)]);
        assert_eq!(unread(best), Some((reserve, 1)));
        // The chosen one also reads what the reserve did, once it is back or the person asks.
        rested(&reader, best);
        assert_eq!(unread(best), Some((best, 2)));
        learn(&reader, reserve, &[("Gardener.", 0..8)]);
        reader.state().rest(best, None);
        assert_eq!(unread(best), None);
        reader.ask_again();
        assert_eq!(unread(best), Some((best, 2)));
        learn(&reader, best, &[("Porter.", 0..6), ("Gardener.", 0..8)]);
        assert_eq!((unread(best), unread(reserve)), (None, None));
        // Nobody reads while neither can.
        reader.forget("now");
        for model in MODELS { reader.state().rest(model, None); }
        assert_eq!((unread(best), unread(reserve)), (None, None));
    }

    #[test]
    fn each_model_keeps_its_own_marks() {
        let [small, best] = MODELS;
        let reader = PrivateNotes::default();
        let text = "Any day works. Mondays are better.";
        let unread = |chosen| reader.unread("now", Notes::new(vec![interview_page("cv", "cv.pdf", 1, text)], None), chosen).map(|(model, _)| model);
        let kept = |chosen| {
            reader.state().choose("now", chosen);
            split(&reader, "internal-cv", None, text).unwrap().1
        };
        let (any, mondays) = (vec!["Any day works.".to_owned()], vec!["Mondays are better.".to_owned()]);
        learn(&reader, small, &[(text, 0..14)]);
        // Until the chosen one reads it, what the other one found counts.
        assert_eq!((unread(small), unread(best), kept(best)), (None, Some(best), any.clone()));
        learn(&reader, best, &[(text, 15..34)]);
        assert_eq!((kept(best), kept(small)), (mondays.clone(), any.clone()));
        // A request of the other one that ends late changes nothing, and going back needs no request.
        learn(&reader, small, &[(text, 0..3)]);
        assert_eq!((kept(best), kept(small)), (mondays, any));
        assert_eq!(MODELS.map(unread), [None, None]);
        // An answer from before the change can hold what is private now.
        let before = reader.found("now");
        reader.state().choose("now", small);
        assert_eq!(reader.found("now"), before);
        reader.state().choose("now", best);
        assert_eq!(reader.found("now"), before + 1);
    }

    #[test]
    fn a_busy_model_is_asked_less_each_time_and_the_reserve_is_not() {
        let [reserve, best] = MODELS;
        let reader = PrivateNotes::default();
        let minutes = |model, asked: Option<u64>| {
            let mut state = reader.state();
            let retries = patience(model, state.failures(model)).0.len();
            state.rest(model, asked.map(Duration::from_secs));
            let left = state.resting[model].until.duration_since(Instant::now());
            (retries, (left.as_secs() + 30) / 60)
        };
        assert_eq!([(); 6].map(|()| minutes(best, None)), [(2, 2), (0, 4), (0, 8), (0, 16), (0, 32), (0, 32)]);
        assert_eq!([(); 3].map(|()| minutes(reserve, None)), [(4, 2); 3]);
        // What the provider asks for counts when it is longer.
        reader.ask_again();
        assert_eq!([minutes(best, Some(600)), minutes(best, Some(5)), minutes(best, Some(u64::MAX))], [(2, 10), (0, 10), (0, 24 * 60)]);
        // With two readings at once, neither one that worked nor a shorter rest ends the longest one.
        reader.state().worked(best);
        assert_eq!(minutes(best, None), (0, 24 * 60));
        // Long after that, it starts again.
        reader.state().resting.get_mut(best).unwrap().until = Instant::now().checked_sub(FAILURES_COUNT).unwrap();
        assert_eq!(minutes(best, None), (2, 2));
    }

    #[test]
    fn an_interview_without_a_choice_uses_the_first_model() {
        let mut record = tests::prompt_test_meeting();
        let choose = |record: &mut memory::Meeting, model: Option<&str>| {
            record.options.notes_model = model.map(str::to_owned);
            chosen_model(record)
        };
        assert_eq!(choose(&mut record, None), MODELS[0]);
        assert_eq!(MODELS.map(|model| choose(&mut record, Some(model))), MODELS);
        // One that is not offered any more.
        assert_eq!(choose(&mut record, Some("gemini-old")), MODELS[0]);
    }

    #[test]
    fn what_an_answer_used_is_read_for_the_next_one() {
        let turn = |id: &str, meeting: Option<&str>, text: &str| Source {
            id: id.into(), kind: SourceKind::Transcript, document_id: None, document_name: None, page: None,
            meeting_id: meeting.map(str::to_owned), ..interview_page("", "", 0, text)
        };
        let reader = PrivateNotes::default();
        let used_by = |model| reader.used_unread("now", model).into_iter().map(|source| source.id).collect::<Vec<_>>();
        let used = || used_by(MODELS[0]);
        // The documents are read anyway, and the interviewer heard the current conversation.
        reader.use_now("now", &[interview_page("cv", "cv.pdf", 1, "Porter."), turn("1", None, "Hello."), turn("2", Some("before"), "Any day.")]);
        reader.use_now("now", &[turn("2", Some("before"), "Any day."), turn("3", Some("before"), "Not Mondays.")]);
        assert_eq!(used(), ["2", "3"]);
        reader.mark("now", "before", None, "Any day.", &["Any day."]);
        reader.use_now("now", &[turn("2", Some("before"), "Any day.")]);
        // The other model has not read it, if the person chooses that one.
        assert_eq!((used(), used_by(MODELS[1])), (vec!["3".into()], vec!["2".into(), "3".into()]));
        // Only what was read can go in full.
        let mut sources = vec![turn("2", Some("before"), "Any day."), turn("3", Some("before"), "Not Mondays."), turn("1", None, "Hello.")];
        reader.retain_read("now", &mut sources);
        assert_eq!(sources.iter().map(|source| source.id.as_str()).collect::<Vec<_>>(), ["2"]);
        reader.retain_read("next", &mut sources);
        assert!(sources.is_empty());
        // Once corrected, a turn is another text, also for the model that read it.
        let corrected = Source { start_ms: Some(0), ..turn("2", Some("before"), "Any day but Sunday.") };
        reader.use_now("now", [&corrected]);
        assert_eq!(reader.used_unread("now", MODELS[0]).iter().map(|source| source.text.as_str()).collect::<Vec<_>>(), ["Any day but Sunday.", "Not Mondays."]);
        reader.forget("before");
        assert!(used().is_empty());
    }

    #[test]
    fn the_model_names_what_it_decides_about_before_deciding() {
        let schema = &body(&json!({}))["generationConfig"]["responseJsonSchema"]["items"];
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
        assert_eq!(split(&reader, "notes", None, text).unwrap(), (" are better.".into(), vec!["Any day works. Mondays".into()]));
        // An excerpt of a page with something private could be that part, also if two pages say the same.
        for page in [1, 9] {
            assert_eq!(split(&reader, "notes", Some(page), "… Mondays …").unwrap(), (String::new(), vec!["… Mondays …".into()]));
        }
        reader.mark("now", "notes", Some(2), "Bring the badge.", &[]);
        assert_eq!(split(&reader, "notes", Some(2), "the badge").unwrap(), ("the badge".into(), vec![]));
        // The same words can be all the text of a page where they are not private.
        reader.mark("now", "notes", Some(4), "… Mondays …", &[]);
        assert_eq!(split(&reader, "notes", Some(4), "… Mondays …").unwrap().1, [""; 0]);
        assert_eq!(split(&reader, "notes", Some(1), "… Mondays …").unwrap().1, ["… Mondays …"]);
        assert!(split(&reader, "notes", Some(3), "the badge").is_none() && split(&reader, "cv", Some(2), "the badge").is_none());
    }

    #[test]
    fn what_another_person_says_around_something_private_is_private_too() {
        // Who says each sentence, if the model marks it, and if the answers go without it.
        let conversation = [
            ("Leo", "How long have you been there?", false, false),
            ("Ana", "Six years. ", false, false),
            ("Leo", "Good. ", false, false),
            ("Leo", "But the forklift story, that was you, wasn't it?", false, true),
            ("Ana", "Yes. ", false, false),
            ("Ana", "I dropped a whole pallet.", true, true),
            ("Leo", "Wow. ", false, true),
            ("Leo", "A whole pallet. ", false, true),
            ("Leo", "Next one is about the shifts.", false, false),
            ("Ana", "I can work nights from May.", false, false),
            ("Leo", "Never mention your boss.", true, true),
            ("Ana", "I will say that I want to learn.", false, false),
        ];
        let turns: Vec<_> = conversation.chunk_by(|a, b| a.0 == b.0).enumerate().map(|(i, turn)| Page {
            place: Some(i as i64), speaker: Some(turn[0].0.into()), own: false, text: turn.iter().map(|sentence| sentence.1).collect(),
        }).collect();
        let documents = [Document { kind: Some(SourceKind::Transcript), pages: turns, ..document("before", "Rehearsal", &[]) }];
        let (_, index) = numbered(&documents);
        assert_eq!(index.len(), conversation.len());
        let decided = |marked: &dyn Fn(bool) -> bool| {
            let sentences: Vec<_> = conversation.iter().enumerate()
                .map(|(i, (_, words, private, _))| json!({"id": i + 1, "private": if marked(*private) { words.trim() } else { "" }})).collect();
            let output = json!([{"document": 1, "shared": false, "sentences": sentences}]).to_string();
            let (pages, undecided) = private_ranges(MODELS[0], &output, &documents, &index).unwrap();
            assert_eq!(undecided, 0);
            index.iter().map(|sentence| pages[&sentence.page].marks(MODELS[0]).iter()
                .any(|range| range.start < sentence.range.end && sentence.range.start < range.end)).collect::<Vec<_>>()
        };
        assert_eq!(decided(&|private| private), conversation.map(|(.., kept)| kept));
        assert_eq!(decided(&|_| false), [false; 12]);
    }

    #[test]
    fn the_microphone_tells_who_the_candidate_is() {
        // The other person says more about it, a name can be corrected in one turn and a search
        // brings them in any order.
        let turn = |at: i64, speaker: &str, text: &str| Source { id: at.to_string(), kind: SourceKind::Transcript, document_id: None, page: None,
            own: speaker != "Leo", start_ms: Some(at), meeting_id: Some("before".into()), speaker: Some(speaker.into()), ..interview_page("", "", 0, text) };
        let notes = Notes::new(vec![
            turn(3, "Leo", "That is a lot less than now."), turn(1, "Leo", "So you told me that you would accept forty thousand."),
            turn(2, "Ana", "Forty, yes."), turn(5, "Leo", "Next, the shifts."), turn(4, "Tú", "Let us go on."),
        ], None);
        let (_, index) = numbered(&notes.0);
        assert_eq!(index.iter().map(Sentence::words).collect::<Vec<_>>()[1], "Forty, yes.");
        assert_eq!(echoes(&index, &[true, true, false, false, false]), HashSet::from([0, 2]));
        assert_eq!(echoes(&index, &[true, false, false, false, false]), HashSet::new());
    }

    #[test]
    fn a_corrected_turn_is_not_a_part_of_what_was_read() {
        for (kind, known) in [(SourceKind::Pdf, true), (SourceKind::Transcript, false)] {
            let documents = [Document { kind: Some(kind), ..document("before", "Rehearsal", &["Any day works."]) }];
            let (_, index) = numbered(&documents);
            let output = json!([{"document": 1, "shared": true, "sentences": []}]).to_string();
            let reader = PrivateNotes::default();
            reader.state().learn("now", private_ranges(MODELS[0], &output, &documents, &index).unwrap().0);
            let passage = |text| Passage { id: "before".into(), lasting: "before".into(), place: Some(1), text };
            assert!(reader.split("now", &passage("Any day works.")).is_some());
            assert_eq!(reader.split("now", &passage("Any day")).is_some(), known);
        }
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

    #[test]
    fn what_the_person_decides_counts_more_than_what_the_model_marked() {
        let reader = PrivateNotes::default();
        let page = "Ask for 30, never\nunder 27. I left the tap open. Smile.";
        reader.mark("now", "notes", Some(1), page, &["never\nunder 27.", "Smile."]);
        // Part of a sentence, one that can be told after all, and one that nobody marked.
        reader.state().decide("now", vec![
            choice("notes", Some(1), "Ask for 30, never under 27.", &["never", "27"]),
            choice("notes", Some(1), "Smile.", &[]),
            choice("notes", Some(1), "I left the tap open.", &["I left the tap open."]),
        ]);
        assert_eq!(split(&reader, "notes", Some(1), page).unwrap(),
            ("Ask for 30, \nunder .  Smile.".into(), vec!["never".into(), "27".into(), "I left the tap open.".into()]));
        // The last decision about the same words is the one that counts.
        reader.state().decide("now", vec![
            choice("notes", Some(1), "Ask for 30, never under 27. I left the tap open.", &["Ask for 30, never under 27. I left the tap open."]),
            choice("notes", Some(1), "Ask for 30, never under 27.", &[]), choice("notes", Some(1), "Smile.", &[]),
        ]);
        assert_eq!(split(&reader, "notes", Some(1), page).unwrap(), ("Ask for 30, never\nunder 27. Smile.".into(), vec!["I left the tap open.".into()]));
        // It is about that page of that document, in that interview.
        assert_eq!(split(&reader, "notes", Some(2), page).unwrap().1, ["never\nunder 27.", "Smile."]);
        assert!(split(&reader, "copy", Some(1), page).is_none());
        reader.mark("next", "notes", Some(1), page, &[]);
        let passage = Passage { id: "notes".into(), lasting: "notes".into(), place: Some(1), text: page };
        assert!(reader.split("next", &passage).unwrap().kept.is_empty());
    }

    #[test]
    fn what_the_person_hides_does_not_wait_for_the_model() {
        let reader = PrivateNotes::default();
        reader.state().decide("now", vec![choice("notes", Some(1), "I left the tap open.", &["tap"]), choice("notes", Some(2), "Smile.", &[])]);
        let of = |place, text| reader.split("now", &Passage { id: "notes".into(), lasting: "notes".into(), place: Some(place), text });
        let kept = |open: &str, kept: &str| Some(Split { open: open.into(), kept: vec![kept.into()], sorted: false });
        assert_eq!(of(1, "Bring keys. I left the\ntap open."), kept("Bring keys. I left the\n open.", "tap"));
        // An excerpt can have a part of the sentence.
        assert_eq!(of(1, "… left the tap"), kept("", "… left the tap"));
        assert!(of(2, "Smile. Bring keys.").is_none() && of(3, "I left the tap open.").is_none());
        // A note has no pages: each fragment holds its own sentences.
        reader.state().decide("now", vec![choice("plan", None, "Yes", &["Yes"])]);
        let of = |text| reader.split("now", &Passage { id: "7:plan".into(), lasting: "plan".into(), place: None, text });
        assert_eq!(of("Can you?\nYes\nWhen?"), kept("Can you?\n\nWhen?", "Yes"));
        // Not the same words inside another sentence.
        assert!(of("Yes and no").is_none() && of("Bring keys").is_none());
        // With a new line above, the end of a fragment can cut a sentence that did not change.
        let hidden = "I would take 27 but not tell them.";
        reader.state().decide("now", vec![choice("plan", None, hidden, &["take 27", "not tell them."])]);
        assert_eq!(of("Bring keys. I would\ntake"), kept("Bring keys. I would\n", "take"));
        assert_eq!(of("27 but not\ntell them. Smile."), Some(Split { open: " but  Smile.".into(), kept: vec!["27".into(), "not\ntell them.".into()], sorted: false }));
        assert!(of("I would like to know. Bring keys.").is_none());
        // Whole, it is where it was, and what is next to it is not a part.
        assert_eq!(of("not tell them. I would take 27 but not tell them.").unwrap().kept, ["take 27", "not tell them."]);
        reader.state().decide("now", vec![choice("plan", None, hidden, &[])]);
        assert!(of("27 but not\ntell them. Smile.").is_none());
    }

    #[test]
    fn a_change_of_what_is_private_makes_an_earlier_answer_unsafe() {
        let reader = PrivateNotes::default();
        let hide = |part| choice("notes", Some(1), "I left the tap open.", &[part]);
        let found = |choices| {
            reader.state().decide("now", choices);
            reader.found("now")
        };
        // Without its decision, a sentence can be private again.
        assert_eq!([found(vec![]), found(vec![hide("tap")]), found(vec![hide("tap")]), found(vec![hide("open")]), found(vec![])], [0, 1, 1, 2, 3]);
        assert_eq!(reader.found("next"), 0);
    }

    #[test]
    fn a_decision_is_about_those_words_in_that_place() {
        let reader = PrivateNotes::default();
        let page = "Notable.\nNot able.\nBring keys.";
        reader.mark("now", "notes", Some(1), page, &["Not able."]);
        reader.state().decide("now", vec![choice("notes", Some(1), "Notable.", &[])]);
        assert_eq!(split(&reader, "notes", Some(1), page).unwrap().1, ["Not able."]);
        // An excerpt goes out again when nothing of its page is private any more.
        assert_eq!(split(&reader, "notes", Some(1), "Bring keys.").unwrap().1, ["Bring keys."]);
        reader.state().decide("now", vec![choice("notes", Some(1), "Not able.", &[])]);
        assert_eq!(split(&reader, "notes", Some(1), "Bring keys.").unwrap(), ("Bring keys.".into(), vec![]));
        // The same short answer in two turns of the earlier session.
        let turn = |start| Source {
            kind: SourceKind::Transcript, document_id: None, document_name: None, page: None, start_ms: Some(start),
            meeting_id: Some("before".into()), ..interview_page("", "", 0, "Yes.")
        };
        reader.state().decide("now", vec![choice("before", Some(4_000), "Yes.", &["Yes."])]);
        assert!(reader.holds_private("now", &turn(4_000)) && !reader.holds_private("now", &turn(9_000)));
    }

    /// A folder of notes can be inside a linked repository, where Git keeps the name it had when it was added.
    #[test]
    fn a_note_is_the_same_one_in_the_repository_that_holds_it() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("prep")).unwrap();
        std::fs::write(root.join("prep/Story.md"), "").unwrap();
        let from = |kind, path: &str, text: &str| -> Source {
            let mut source: Source = serde_json::from_value(json!({"id": format!("{kind:?}{text}"), "kind": kind, "text": text, "sourceId": "linked",
                "label": "shop", "title": "Story", "path": path, "startLine": 1, "endLine": 1, "revision": "1", "dirty": false})).unwrap();
            source.local.as_mut().unwrap().file = root.join(path);
            source
        };
        let (salary, badge) = ("Ask for 50. I would accept 40.", "Bring the badge.");
        // Only some disks tell the two names apart.
        let name = if root.join("Prep").exists() { "Prep/Story.md" } else { "prep/Story.md" };
        let (note, copy) = (from(SourceKind::Obsidian, "prep/Story.md", salary), from(SourceKind::Git, name, salary));
        assert_eq!((document_id(&copy), lasting_id(&copy)), (document_id(&note), lasting_id(&note)));
        assert!(document_id(&copy).is_some() && document_id(&from(SourceKind::Git, "prep/story.rs", salary)).is_none());

        let reader = PrivateNotes::default();
        reader.mark("now", &document_id(&note).unwrap(), None, salary, &["I would accept 40."]);
        assert!(reader.holds_private("now", &copy));
        let mut sources = vec![copy.clone(), from(SourceKind::Git, name, badge)];
        reader.leave_out("now", &mut sources, &mut None);
        assert_eq!(sources.iter().map(|source| source.text.as_str()).collect::<Vec<_>>(), [badge]);
        // What was not read yet is read for the next answer.
        reader.use_now("now", &sources);
        assert_eq!(reader.used_unread("now", MODELS[0]).len(), 1);
        // Found both ways, it is read once.
        assert_eq!(Notes::new(vec![note.clone(), copy.clone()], None).0.iter().map(|document| document.pages.len()).collect::<Vec<_>>(), [1]);
        // What the person decided about the note counts for its copy.
        let reader = PrivateNotes::default();
        reader.state().decide("now", vec![choice(&lasting_id(&note).unwrap(), None, "I would accept 40.", &["I would accept 40."])]);
        assert!(reader.holds_private("now", &copy));
    }

    #[test]
    fn an_answer_without_a_place_for_it_leaves_out_what_the_person_hid() {
        let reader = PrivateNotes::default();
        reader.state().decide("now", vec![choice("internal-notes", Some(1), "Fridays would do.", &["Fridays"]), choice("", None, "I dislike the uniform.", &["I dislike the uniform."])]);
        let mut brief = Some("Sound calm. I dislike the uniform.".to_owned());
        let mut sources = vec![interview_page("notes", "notes.pdf", 1, "Ask for Mondays off. Fridays would do."), interview_page("notes", "notes.pdf", 2, "Bring the badge.")];
        sources[1].summary = Some("Fridays would do.".into());
        reader.leave_out("now", &mut sources, &mut brief);
        assert_eq!(sources.iter().map(|source| (source.text.as_str(), source.summary.is_some())).collect::<Vec<_>>(), [("Bring the badge.", false)]);
        assert_eq!(brief.as_deref(), Some("Sound calm. "));
    }
}
