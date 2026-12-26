//! What the person sees and corrects of what is kept back. Looking and choosing send nothing.
use super::*;
use crate::whisperbuddy::localization::tr;
use memory::private_choices::{self, plain};
use serde::Serialize;
use tauri::State as Managed;

/// Positions in the text of a sentence, counted as JavaScript does.
type Marks = Vec<(usize, usize)>;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Sentence {
    text: String,
    /// What Gemini marked, and what is left here of a sentence that the person hid whole.
    gemini: Marks,
    /// What is kept back after the person decided. Without a decision, nothing here.
    yours: Option<Marks>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewPage {
    /// The number of a page, or when a turn starts.
    place: Option<i64>,
    speaker: Option<String>,
    /// The model whose marks it has.
    reader: Option<&'static str>,
    /// Whether the model that the person chose still has to read it.
    pending: bool,
    sentences: Vec<Sentence>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewDocument {
    id: String,
    name: String,
    /// The brief has none.
    kind: Option<SourceKind>,
    /// Gemini reads it before the answers. Of the others it only gets excerpts.
    ahead: bool,
    pages: Vec<ReviewPage>,
    /// What the person hid and is not there with the same words any more.
    lost: Vec<Lost>,
}

#[derive(Debug, PartialEq, Serialize)]
struct Lost {
    place: Option<i64>,
    sentence: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    reading: bool,
    /// The one that the person chose to read the notes.
    model: &'static str,
    documents: Vec<ReviewDocument>,
    /// The names of the documents that are too long to be read before.
    too_long: Vec<String>,
}

/// A decision about a sentence, or none to go back to what Gemini marked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    document: String,
    place: Option<i64>,
    sentence: String,
    hidden: Option<Marks>,
}

impl Decision {
    fn choice(self) -> Option<(Choice, bool)> {
        let mut at = 0;
        // Where each character that is not a space starts and ends.
        let letters: Vec<_> = self.sentence.chars().filter_map(|c| {
            let start = at;
            at += c.len_utf16();
            (!c.is_whitespace()).then_some((start, at))
        }).collect();
        let hidden: Option<Vec<_>> = self.hidden.iter().flatten().map(|&(start, end)| {
            let first = letters.iter().position(|letter| letter.1 > start)?;
            let last = letters.iter().rposition(|letter| letter.0 < end)?;
            (end <= at && first <= last).then_some(first..last + 1)
        }).collect();
        (!letters.is_empty()).then_some(())?;
        let choice = Choice { document: self.document, page: self.place, sentence: plain(&self.sentence), hidden: hidden? };
        Some((choice, self.hidden.is_some()))
    }

    /// Two copies of a sentence with other line breaks are one, with what is hidden of both.
    fn choices(decisions: Vec<Self>) -> Option<Vec<(Choice, bool)>> {
        let mut choices: Vec<(Choice, bool)> = Vec::new();
        for decision in decisions {
            let (new, decided) = decision.choice()?;
            let same = choices.iter_mut().find(|(known, _)| (&known.document, known.page, &known.sentence) == (&new.document, new.page, &new.sentence));
            if let Some((known, known_decided)) = same {
                known.hidden = joined(known.hidden.drain(..).chain(new.hidden).collect());
                *known_decided |= decided;
            } else {
                choices.push((new, decided));
            }
        }
        Some(choices)
    }
}

/// The parts of `ranges` inside a sentence.
fn marks(text: &str, sentence: &Range<usize>, ranges: &[Range<usize>]) -> Marks {
    let units = |at: usize| text[sentence.start..at].encode_utf16().count();
    ranges.iter().map(|range| range.start.max(sentence.start)..range.end.min(sentence.end))
        .filter(|range| !range.is_empty() && !text[range.clone()].trim().is_empty())
        .map(|range| (units(range.start), units(range.end))).collect()
}

fn page(document: &Document, page: &Page, read: Option<&Read>, choices: &[Choice], model: &str, needed: bool) -> ReviewPage {
    let text = page.text.as_str();
    let marked = read.map_or(&[][..], |read| read.marks(model));
    let choices = about(choices, &document.lasting, page.place);
    let decided: Vec<_> = choices.clone().flat_map(|choice| places(text, &choice.sentence)).map(|place| spanned(&place)).collect();
    let kept = kept(text, marked, choices.clone());
    let marked = by_default(text, marked, choices);
    let sentences = sentences(text).into_iter().map(|range| {
        let words = text[range.clone()].trim();
        let start = range.start + text[range].find(words).unwrap_or_default();
        let range = start..start + words.len();
        Sentence {
            text: words.to_owned(), gemini: marks(text, &range, &marked),
            yours: decided.iter().any(|place| place.start < range.end && range.start < place.end).then(|| marks(text, &range, &kept)),
        }
    }).collect();
    let reader = read.and_then(|read| read.reader(model));
    ReviewPage { place: page.place, speaker: page.speaker.clone(), reader, pending: needed && reader != Some(model), sentences }
}

/// The name of a file without its folders.
fn short(name: &str) -> String {
    name.rsplit(['/', '\\']).next().unwrap_or_default().to_owned()
}

impl PrivateNotes {
    fn review(&self, interview: &str, notes: Notes, choices: &[Choice], read_ahead: bool, model: &str) -> Vec<ReviewDocument> {
        let state = self.state();
        let read = state.read.get(interview);
        let used: HashSet<_> = state.used.get(interview).into_iter().flatten().filter_map(source_key).collect();
        let ahead = |document: &Document| read_ahead || matches!(document.kind, None | Some(SourceKind::Pdf));
        notes.0.iter().map(|document| ReviewDocument {
            id: document.lasting.clone(),
            name: short(&document.name),
            kind: document.kind,
            ahead: ahead(document),
            pages: document.pages.iter().map(|text| {
                let key = key(&document.id, &text.text);
                page(document, text, read.and_then(|read| read.get(&key)), choices, model, ahead(document) || used.contains(&key))
            }).collect(),
            lost: choices.iter().filter(|choice| choice.document == document.lasting && !choice.hidden.is_empty())
                .filter(|choice| document.pages.iter().filter(|page| page.place == choice.page)
                    .all(|page| places(&page.text, &choice.sentence).is_empty() && cut_off(&page.text, choice).is_empty()))
                .map(|choice| Lost { place: choice.page, sentence: choice.sentence.clone() }).collect(),
        }).collect()
    }
}

fn unavailable() -> String {
    tr("Solo se puede revisar en una entrevista con Gemini Flash", "This is only available in an interview with Gemini Flash").into()
}

/// The documents of an interview in full, also the ones of which Gemini only gets excerpts, with
/// what is kept back of each one.
#[tauri::command]
pub async fn wb_private_notes(app: AppHandle, meeting_id: String) -> Result<Review, String> {
    let id = meeting_id.clone();
    let (reading, handle) = (app.state::<Requests>().active.lock().await.contains_key(&request_id(&id)), app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let mut record = memory::meeting_for(&handle, &id)?;
        if !reads(&record) {
            return Err(unavailable());
        }
        let read_ahead = std::mem::replace(&mut record.options.read_ahead, true);
        let private_notes = &handle.state::<Requests>().private_notes;
        let (choices, model) = saved(&handle, &id)?;
        let (unread, read) = private_notes.used(&id, model);
        let material = memory::interview_material(&handle, &record, unread)?;
        let names: Vec<_> = material.iter().filter_map(|source| Some((document_id(source)?, short(&name(source))))).collect();
        let notes = Notes::new(material, record.brief.as_deref());
        let mut too_long: Vec<String> = Vec::new();
        for (document, name) in names {
            if notes.0.iter().all(|known| known.id != document) && !too_long.contains(&name) {
                too_long.push(name);
            }
        }
        // With `read_ahead`, the earlier session is already there in full.
        let notes = notes.with_read(&memory::current_notes(&handle, &record, read));
        Ok(Review { reading, model, documents: private_notes.review(&id, notes, &choices, read_ahead, model), too_long })
    }).await.map_err(|error| error.to_string())?
}

/// Read now what the chosen model has not read. `again` also right after a failure.
#[tauri::command]
pub async fn wb_read_private_notes(
    app: AppHandle, gemini: Managed<'_, GeminiCredential>, meeting_id: String, again: bool,
) -> Result<(), String> {
    if !reads(&memory::meeting_for(&app, &meeting_id)?) {
        return Err(unavailable());
    }
    gemini.authorized_key().await?;
    if again {
        app.state::<Requests>().private_notes.ask_again();
    }
    read(&app, &meeting_id).await
}

/// Keep what the person decided for the next answers. One in progress can carry what they hid.
#[tauri::command]
pub async fn wb_choose_private(app: AppHandle, meeting_id: String, decisions: Vec<Decision>) -> Result<(), String> {
    if memory::meeting_for(&app, &meeting_id)?.profile != memory::Profile::Interview {
        return Err(unavailable());
    }
    let choices = Decision::choices(decisions).ok_or(tr("No se reconoce esa frase", "That sentence is not recognized"))?;
    // An answer is registered before it looks at what is saved.
    let requests = app.state::<Requests>();
    let active = requests.active.lock().await;
    private_choices::choose(&app, &meeting_id, &choices)?;
    if choices.iter().any(|(choice, decided)| !decided || !choice.hidden.is_empty()) {
        for (_, request) in active.iter().filter(|(id, request)| request.meeting_id == meeting_id && **id != request_id(&meeting_id)) {
            let _ = request.cancel.send(true);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
