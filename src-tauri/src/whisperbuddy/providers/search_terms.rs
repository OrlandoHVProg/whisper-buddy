//! A question can describe code without naming it, often in another language
//! than the code. Ask the same model for the words that the code would use and
//! search again on this Mac. Only the question is sent, never a passage.
use super::{gemini_request, json, read_text_response, Generation, Provider, TextAttempt, TextFailure, Value};
use serde::Serialize;
use std::time::{Duration, Instant};

/// The answer still has to be written. After this wait, what was found stands.
const WAIT: Duration = Duration::from_millis(2_500);
const MAX_TERMS: usize = 12;
const MAX_TERM_CHARS: usize = 60;
const INSTRUCTIONS: &str = "A spoken question asks about the source code of a program. Guess the English words most likely to \
appear in the name, comments or body of the routine that answers it: names a programmer would give it, its verbs, the data it \
handles. Most specific first, up to 12 words or names. Translate the concepts if the question is in another language. Output only \
a JSON array of strings. If the question is not about how a program works, output [].";

/// What the extra request did, without the question or the words.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub outcome: &'static str,
    pub terms: usize,
    pub usage: Option<Value>,
    pub attempts: Vec<TextAttempt>,
}

pub(super) fn body(question: &str) -> Value {
    json!({
        "systemInstruction": {"parts": [{"text": INSTRUCTIONS}]},
        "contents": [{"role": "user", "parts": [{"text": question}]}],
        "generationConfig": {
            "thinkingConfig": {"thinkingLevel": "LOW"}, "maxOutputTokens": 512,
            "responseMimeType": "application/json",
            "responseJsonSchema": {"type": "array", "maxItems": MAX_TERMS, "items": {"type": "string"}},
        },
    })
}

/// Words to search for. They are never shown or sent back as evidence.
fn terms(text: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(text.trim()).unwrap_or_default().into_iter()
        .map(|term| term.trim().to_owned())
        .filter(|term| !term.is_empty() && term.chars().count() <= MAX_TERM_CHARS)
        .take(MAX_TERMS).collect()
}

/// One attempt. A failure leaves the first search as it was.
pub(super) async fn propose(
    client: &reqwest::Client, model: &str, key: &str, question: &str, start: Instant,
) -> (Vec<String>, Report) {
    let mut attempt = TextAttempt::started(start);
    let exchange = async {
        let request = gemini_request(client, model, key, body(question))
            .map_err(|message| TextFailure::new(message, "configuration", 0))?;
        let response = request.send().await.map_err(|_| TextFailure::new("", "connection", 0))?;
        attempt.headers_received_ms = Some(start.elapsed().as_millis() as u64);
        attempt.http_status = Some(response.status().as_u16());
        read_text_response(response, Provider::GeminiFlash, |_| {}, start).await
    };
    let result: Option<Result<Generation, TextFailure>> = tokio::time::timeout(WAIT, exchange).await.ok();
    let (outcome, found, usage) = match result {
        None => ("timed_out", Vec::new(), None),
        Some(Err(failure)) => {
            attempt.provider_status = failure.provider_status;
            ("failed", Vec::new(), None)
        }
        Some(Ok(generated)) => {
            attempt.response_read_end_ms = Some(start.elapsed().as_millis() as u64);
            let found = terms(&generated.text);
            (if found.is_empty() { "empty" } else { "found" }, found, generated.usage)
        }
    };
    let report = Report { outcome, terms: found.len(), usage, attempts: vec![attempt] };
    (found, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_only_the_question_and_accepts_only_short_words() {
        let sent = body("¿Cómo evitamos avisos repetidos?");
        assert_eq!(sent["contents"][0]["parts"], json!([{"text": "¿Cómo evitamos avisos repetidos?"}]));
        assert_eq!(terms(" [\"dedupe\", \" notifyOnce \", \"\"] "), ["dedupe", "notifyOnce"]);
        assert!(terms("Here are the words: dedupe").is_empty() && terms("[]").is_empty());
        let many: Vec<_> = (0..30).map(|i| format!("word{i}")).chain(["x".repeat(80)]).collect();
        assert_eq!(terms(&serde_json::to_string(&many).unwrap()).len(), MAX_TERMS);
        assert!(terms(&json!(["x".repeat(80)]).to_string()).is_empty());
    }
}
