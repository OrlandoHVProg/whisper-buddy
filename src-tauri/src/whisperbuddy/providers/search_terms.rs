//! A question can describe code without naming it, often in another language
//! than the code. Ask the same model for the words that the code would use and
//! search again on this Mac. Only the question is sent, never a passage.
use super::{flash_lite, gemini_request, json, read_text_response, IncompleteReason, Provider, TextAttempt, Value};
use serde::Serialize;
use std::{future::Future, time::{Duration, Instant}};

/// The answer still has to be written. After this wait, what was found stands.
const WAIT: Duration = Duration::from_millis(2_500);
/// The words usually arrive within a second. The ones that do not rarely arrive in time, and a
/// second request still can.
const SECOND_AFTER: Duration = Duration::from_millis(1_000);
const MAX_TERMS: usize = 12;
const MAX_TERM_CHARS: usize = 60;
const INSTRUCTIONS: &str = "A question, asked aloud in any language, is about a program or about the work that the program does. People often \
describe that work without mentioning the program. Its source code is written in English. Guess the words most likely to appear in the name, \
comments or body of the routine that calculates, decides, stores or shows what the question describes: names a programmer would give it, \
its verbs, the data it handles. Translate every concept into English and leave out the names of people. Most specific first, up to 12. \
Output only a JSON array of English words. Output [] only if no program could take part in what is asked.";

/// What the extra request did, without the question or the words.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub outcome: &'static str,
    pub terms: usize,
    pub usage: Option<Value>,
    pub attempts: Vec<TextAttempt>,
}

pub(super) fn body(model: &str, question: &str) -> Value {
    // Guessing names needs no reasoning. The larger models reject the lowest level.
    let level = if flash_lite(model) { "MINIMAL" } else { "LOW" };
    json!({
        "systemInstruction": {"parts": [{"text": INSTRUCTIONS}]},
        "contents": [{"role": "user", "parts": [{"text": question}]}],
        "generationConfig": {
            "thinkingConfig": {"thinkingLevel": level}, "maxOutputTokens": 512,
            "responseMimeType": "application/json",
            "responseJsonSchema": {"type": "array", "maxItems": MAX_TERMS, "items": {"type": "string", "description": "an English word, or a name as code writes it"}},
        },
    })
}

/// Words to search for, if the reply is a list. They are never shown or sent back as evidence.
fn terms(text: &str) -> Option<Vec<String>> {
    Some(serde_json::from_str::<Vec<String>>(text.trim()).ok()?.into_iter()
        .map(|term| term.trim().to_owned())
        .filter(|term| !term.is_empty() && term.chars().count() <= MAX_TERM_CHARS)
        .take(MAX_TERMS).collect())
}

pub(super) fn request(client: &reqwest::Client, model: &str, key: &str, question: &str) -> Result<reqwest::RequestBuilder, String> {
    gemini_request(client, model, key, body(model, question))
}

/// The words of one complete reply. An empty list is a reply. A failure or a cut text is not.
async fn reply(
    sent: impl Future<Output = Result<reqwest::Response, reqwest::Error>>, attempt: &mut TextAttempt, start: Instant,
) -> Option<(Vec<String>, Option<Value>)> {
    let response = sent.await.ok()?;
    attempt.headers(&response, start);
    let read = read_text_response(response, Provider::GeminiFlash, |_| {}, start).await;
    attempt.response_read_end_ms = Some(start.elapsed().as_millis() as u64);
    match read {
        Ok(generated) if generated.finish.as_deref() == Some("STOP") => return Some((terms(&generated.text)?, generated.usage)),
        Ok(generated) => attempt.incomplete_reason = Some(IncompleteReason::of(generated.finish.as_deref())),
        Err(failure) => {
            attempt.provider_status = failure.provider_status;
            attempt.incomplete_reason = failure.incomplete_reason;
        }
    }
    None
}

/// Up to two requests within the same wait, and the first complete reply counts. The caller says
/// whether the second can go. Without words, the first search stays as it was.
pub(super) async fn propose<Sent>(
    request: reqwest::RequestBuilder, start: Instant, may_repeat: impl Fn() -> bool, send: impl Fn(reqwest::RequestBuilder) -> Sent,
) -> (Vec<String>, Report)
where
    Sent: Future<Output = Result<reqwest::Response, reqwest::Error>>,
{
    let (mut one, mut two) = (TextAttempt::started(start), None);
    let exchange = async {
        let again = request.try_clone();
        let first = reply(send(request), &mut one, start);
        tokio::pin!(first);
        if let Ok(done) = tokio::time::timeout(SECOND_AFTER, &mut first).await {
            return done;
        }
        let Some(again) = again.filter(|_| may_repeat()) else { return first.await };
        let second = reply(send(again), two.insert(TextAttempt::started(start)), start);
        tokio::pin!(second);
        tokio::select! {
            done = &mut first => if done.is_some() { done } else { second.await },
            done = &mut second => if done.is_some() { done } else { first.await },
        }
    };
    let (outcome, found, usage) = match tokio::time::timeout(WAIT, exchange).await {
        Err(_) => ("timed_out", Vec::new(), None),
        Ok(None) => ("failed", Vec::new(), None),
        Ok(Some((found, usage))) => (if found.is_empty() { "empty" } else { "found" }, found, usage),
    };
    let report = Report { outcome, terms: found.len(), usage, attempts: std::iter::once(one).chain(two).collect() };
    (found, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_only_the_question_and_accepts_only_short_words() {
        let sent = body(super::super::DEFAULT_GEMINI_FLASH_MODEL, "¿Cómo evitamos avisos repetidos?");
        assert_eq!(sent["contents"][0]["parts"], json!([{"text": "¿Cómo evitamos avisos repetidos?"}]));
        let level = |model| body(model, "¿Cómo evitamos avisos repetidos?")["generationConfig"]["thinkingConfig"]["thinkingLevel"].clone();
        assert_eq!([super::super::DEFAULT_GEMINI_FLASH_MODEL, "gemini-3.8-flash"].map(level), ["MINIMAL", "LOW"]);
        assert_eq!(terms(" [\"dedupe\", \" notifyOnce \", \"\"] ").unwrap(), ["dedupe", "notifyOnce"]);
        assert!(terms("Here are the words: dedupe").is_none() && terms("{\"terms\":[\"dedupe\"]}").is_none() && terms("[]").unwrap().is_empty());
        let many: Vec<_> = (0..30).map(|i| format!("word{i}")).chain(["x".repeat(80)]).collect();
        assert_eq!(terms(&serde_json::to_string(&many).unwrap()).unwrap().len(), MAX_TERMS);
        assert!(terms(&json!(["x".repeat(80)]).to_string()).unwrap().is_empty());
    }
}
