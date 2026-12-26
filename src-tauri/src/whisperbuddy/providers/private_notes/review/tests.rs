use super::*;
use crate::whisperbuddy::providers::tests::interview_page;

fn decision(sentence: &str, hidden: Option<Marks>) -> Option<(Choice, bool)> {
    Decision { document: "notes".into(), place: Some(1), sentence: sentence.into(), hidden }.choice()
}

#[test]
fn a_selection_is_saved_by_letters() {
    // The emoji takes two units in JavaScript, and the selection can start in a space.
    let saved = |hidden| Choice { document: "notes".into(), page: Some(1), sentence: "Ask 🙂 for 30, never under 27.".into(), hidden };
    let text = "Ask 🙂 for\n30, never under 27.";
    assert_eq!(decision(text, Some(vec![(14, 20)])), Some((saved(vec![10..15]), true)));
    assert_eq!(decision(text, Some(vec![(0, 30)])), Some((saved(vec![0..23]), true)));
    assert_eq!(decision(text, Some(vec![])), Some((saved(vec![]), true)));
    assert_eq!(decision(text, None), Some((saved(vec![]), false)));
    for hidden in [(3, 99), (3, 4), (40, 41), (9, 2)] {
        assert_eq!(decision(text, Some(vec![hidden])), None, "{hidden:?}");
    }
    assert_eq!(decision(" ", Some(vec![])), None);
}

#[test]
fn copies_with_other_line_breaks_are_one_decision() {
    let decision = |sentence: &str, hidden| Decision { document: "notes".into(), place: Some(1), sentence: sentence.into(), hidden };
    let saved = Decision::choices(vec![
        decision("Review it\nbefore noon.", Some(vec![(10, 22)])), decision("Smile.", None), decision("Review it before noon.", Some(vec![(0, 6)])),
    ]).unwrap();
    assert_eq!(saved.iter().map(|(choice, decided)| (choice.sentence.as_str(), choice.hidden.clone(), *decided)).collect::<Vec<_>>(),
        [("Review it before noon.", vec![0..6, 8..19], true), ("Smile.", vec![], false)]);
    assert!(Decision::choices(vec![decision("Smile.", None), decision("Smile.", Some(vec![(0, 9)]))]).is_none());
}

#[test]
fn a_note_that_changed_shows_what_is_left_of_a_hidden_sentence() {
    let reader = PrivateNotes::default();
    let hide = |sentence: &str| Decision { document: "plan".into(), place: None, sentence: sentence.into(), hidden: Some(vec![(0, sentence.len())]) }.choice().unwrap().0;
    let page = |text: &str| Page { place: None, speaker: None, own: false, text: text.into() };
    let notes = |pages| Notes(vec![Document { id: "2:plan".into(), lasting: "plan".into(), name: "plan.md".into(), kind: Some(SourceKind::Obsidian), pages }]);
    let choices = [hide("I would take 27."), hide("I am tired.")];
    let shown = reader.review("now", notes(vec![page("Bring keys. I would"), page("take 27. Smile.")]), &choices, false, MODELS[0]).remove(0);
    let marks: Vec<_> = shown.pages.iter().flat_map(|page| &page.sentences).map(|sentence| (sentence.text.as_str(), sentence.gemini.clone(), sentence.yours.clone())).collect();
    assert_eq!(marks, [("Bring keys.", vec![], None), ("I would", vec![(0, 7)], None), ("take 27.", vec![(0, 8)], None), ("Smile.", vec![], None)]);
    assert_eq!(shown.lost, [Lost { place: None, sentence: "I am tired.".into() }]);
}

#[test]
fn shows_what_gemini_marked_and_what_is_kept_back() {
    let reader = PrivateNotes::default();
    let text = "Ask for 30, never under 27. 🙂 Smile. Bring the badge.";
    reader.mark("now", "internal-page", Some(1), text, &["never under 27. ", "Bring the badge."]);
    let (hide, _) = Decision { document: "internal-page".into(), place: Some(1), sentence: "🙂 Smile.".into(), hidden: Some(vec![(3, 8)]) }.choice().unwrap();
    let (open, _) = Decision { document: "internal-page".into(), place: Some(1), sentence: "Bring the badge.".into(), hidden: Some(vec![]) }.choice().unwrap();
    let (hide_old, _) = Decision { document: "internal-page".into(), place: Some(1), sentence: "Never under 25.".into(), hidden: Some(vec![(0, 5)]) }.choice().unwrap();
    let (open_old, _) = Decision { document: "internal-page".into(), place: Some(1), sentence: "Take the bus.".into(), hidden: Some(vec![]) }.choice().unwrap();
    let pages = vec![interview_page("page", "/files/notes.pdf", 1, text), Source { id: "2".into(), ..interview_page("page", "/files/notes.pdf", 2, "Later.") }];
    let documents = reader.review("now", Notes::new(pages, Some("Sound calm.")), &[hide, open, hide_old, open_old], false, MODELS[0]);
    let sentence = |text: &str, gemini: Marks, yours: Option<Marks>| Sentence { text: text.into(), gemini, yours };
    assert_eq!(documents[0], ReviewDocument { id: String::new(), name: "Candidate's brief".into(), kind: None, ahead: true,
        pages: vec![ReviewPage { place: None, speaker: None, reader: None, pending: true, sentences: vec![sentence("Sound calm.", vec![], None)] }], lost: vec![] });
    assert_eq!(documents[1], ReviewDocument { id: "internal-page".into(), name: "notes.pdf".into(), kind: Some(SourceKind::Pdf), ahead: true, pages: vec![
        ReviewPage { place: Some(1), speaker: None, reader: Some(MODELS[0]), pending: false, sentences: vec![
            sentence("Ask for 30, never under 27.", vec![(12, 27)], None),
            sentence("🙂 Smile.", vec![], Some(vec![(3, 8)])),
            sentence("Bring the badge.", vec![(0, 16)], Some(vec![])),
        ] },
        ReviewPage { place: Some(2), speaker: None, reader: None, pending: true, sentences: vec![sentence("Later.", vec![], None)] },
    ], lost: vec![Lost { place: Some(1), sentence: "Never under 25.".into() }] });
}

#[test]
fn tells_whose_marks_a_page_has_and_what_the_chosen_model_has_to_read() {
    let reader = PrivateNotes::default();
    let note = |id: &str, text: &str| Source {
        id: id.into(), kind: SourceKind::Transcript, document_id: None, document_name: None, page: None, meeting_id: Some("before".into()), ..interview_page("", "", 0, text)
    };
    let material = [interview_page("cv", "cv.pdf", 1, "Porter."), note("1", "Any day."), note("2", "Not Mondays.")];
    let pages = |model| reader.review("now", Notes::new(material.to_vec(), None), &[], false, model).into_iter()
        .flat_map(|document| document.pages).map(|page| (page.sentences[0].text.clone(), page.reader, page.pending)).collect::<Vec<_>>();
    reader.mark("now", "internal-cv", Some(1), "Porter.", &[]);
    // Of an earlier session, only what an answer used is read.
    reader.use_now("now", &material[1..2]);
    let [best, small] = MODELS;
    assert_eq!(pages(best), [("Porter.".into(), Some(best), false), ("Any day.".into(), None, true), ("Not Mondays.".into(), None, false)]);
    assert_eq!(pages(small), [("Porter.".into(), Some(best), true), ("Any day.".into(), None, true), ("Not Mondays.".into(), None, false)]);
}

#[test]
fn a_text_of_a_repository_stays_after_it_is_read_and_hides_no_document() {
    let reader = PrivateNotes::default();
    let from = |text: &str| -> Source { serde_json::from_value(json!({"id": text, "kind": "git", "text": text, "sourceId": "shop",
        "label": "shop", "title": "README", "path": "README.md", "startLine": 1, "endLine": 1, "revision": "1", "dirty": false})).unwrap() };
    let texts = [from("I would accept 40."), from("Bring the badge.")];
    let long: Vec<_> = (1..=4).map(|page| Source { id: page.to_string(), ..interview_page("cv", "cv.pdf", page, &"word ".repeat(MOST_READ / 20 - 3)) }).collect();
    let shown = || {
        let (unread, read) = reader.used("now", MODELS[0]);
        let notes = Notes::new([long.clone(), unread].concat(), None).with_read(&read);
        reader.review("now", notes, &[], false, MODELS[0]).into_iter()
            .map(|document| (document.name, document.pages.iter().filter(|page| page.pending).count(), document.pages.len())).collect::<Vec<_>>()
    };
    reader.use_now("now", &texts);
    assert_eq!(shown(), [("README".into(), 2, 2), ("cv.pdf".into(), 4, 4)]);
    for text in &texts {
        reader.mark("now", &document_id(text).unwrap(), None, &text.text, &[]);
    }
    assert_eq!(shown(), [("README".into(), 0, 2), ("cv.pdf".into(), 4, 4)]);
    // Everything together is over the limit now, but what was read does not count.
    let more = from(&"One more word. ".repeat(10));
    reader.use_now("now", [&more]);
    reader.mark("now", &document_id(&more).unwrap(), None, &more.text, &[]);
    assert_eq!(shown(), [("README".into(), 0, 3), ("cv.pdf".into(), 4, 4)]);
}

/// What the screen shows as kept back is exactly what an answer takes out.
#[test]
fn the_screen_and_the_answers_agree() {
    let reader = PrivateNotes::default();
    let text = "- Ask for 30, never under 27\n- Ramiro: say he is fine. Change the subject!\n- Bring the badge\n1. Smile";
    reader.mark("now", "internal-page", Some(1), text, &["never under 27\n", "say he is fine. Change the subject!\n- Bring"]);
    let source = interview_page("page", "notes.pdf", 1, text);
    let sentences: Vec<_> = reader.review("now", Notes::new(vec![source.clone()], None), &[], false, MODELS[0]).remove(0).pages.remove(0).sentences;
    let choose = |i: usize, hidden: Marks| Decision { document: "internal-page".into(), place: Some(1), sentence: sentences[i].text.clone(), hidden: Some(hidden) }.choice().unwrap().0;
    for choices in [vec![], vec![choose(0, vec![(2, 8)])], vec![choose(1, vec![]), choose(3, vec![(0, 5)])], vec![choose(4, vec![(3, 8)]), choose(2, vec![])]] {
        let shown: String = reader.review("now", Notes::new(vec![source.clone()], None), &choices, false, MODELS[0])[0].pages[0].sentences.iter().flat_map(|sentence| {
            sentence.yours.as_ref().unwrap_or(&sentence.gemini).iter().map(|&(a, b)| sentence.text[a..b].to_owned()).collect::<Vec<_>>()
        }).collect();
        reader.state().decide("now", choices);
        let kept = reader.split("now", &Passage::of(&source).unwrap()).unwrap().kept.concat();
        let letters = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(letters(&shown), letters(&kept));
    }
}

/// `api.ts` declares the same names.
#[test]
fn the_screen_and_the_app_use_the_same_names() {
    let review = Review { reading: true, model: MODELS[1], too_long: vec!["manual.pdf".into()], documents: vec![ReviewDocument {
        id: "cv".into(), name: "cv.pdf".into(), kind: Some(SourceKind::Pdf), ahead: true,
        pages: vec![ReviewPage { place: Some(1), speaker: None, reader: Some(MODELS[0]), pending: true, sentences: vec![Sentence { text: "Smile.".into(), gemini: vec![(0, 5)], yours: None }] }],
        lost: vec![Lost { place: Some(2), sentence: "Wave.".into() }],
    }] };
    assert_eq!(serde_json::to_value(review).unwrap(), json!({"reading": true, "model": MODELS[1], "tooLong": ["manual.pdf"], "documents": [{
        "id": "cv", "name": "cv.pdf", "kind": "pdf", "ahead": true,
        "pages": [{"place": 1, "speaker": null, "reader": MODELS[0], "pending": true, "sentences": [{"text": "Smile.", "gemini": [[0, 5]], "yours": null}]}],
        "lost": [{"place": 2, "sentence": "Wave."}],
    }]}));
    let decision = |hidden| serde_json::from_value::<Decision>(json!({"document": "cv", "place": null, "sentence": "Smile.", "hidden": hidden})).unwrap().choice();
    let choice = |hidden| Choice { document: "cv".into(), page: None, sentence: "Smile.".into(), hidden };
    assert_eq!(decision(json!([[0, 5]])), Some((choice(vec![0..5]), true)));
    assert_eq!(decision(json!(null)), Some((choice(vec![]), false)));
}
