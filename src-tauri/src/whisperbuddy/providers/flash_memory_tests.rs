//! Exercise Flash response handling without network or credentials. The separate
//! loopback suite still covers HTTP framing, transport failures and connection reuse.
use super::*;
use std::cell::{Cell, RefCell};
use std::io;

fn request() -> reqwest::RequestBuilder {
    let prompt = meeting_prompt(
        "How long?",
        &prompt_test_meeting(),
        &[transcript("s", "30 days.", 1)],
    );
    gemini_text_request(
        &http().unwrap(),
        DEFAULT_GEMINI_FLASH_MODEL,
        "synthetic",
        &prompt,
        gemini_generation_config(&prompt, 256),
    )
    .unwrap()
}

fn stream(chunks: Vec<io::Result<Vec<u8>>>) -> reqwest::Response {
    tauri::http::Response::builder()
        .status(200)
        .header("content-type", "text/event-stream")
        .body(reqwest::Body::wrap_stream(futures::stream::iter(chunks)))
        .unwrap()
        .into()
}

fn status(code: u16) -> reqwest::Response {
    tauri::http::Response::builder()
        .status(code)
        .body("")
        .unwrap()
        .into()
}

#[tokio::test]
async fn fragmented_utf8_and_truncated_streams_have_distinct_outcomes() {
    let first = flash_event("30 días", None);
    let split = first.find('í').unwrap() + 1;
    let mut chunks = vec![
        Ok(b": heartbeat\r\n\r\n".to_vec()),
        Ok(first.as_bytes()[..split].to_vec()),
        Ok(first.as_bytes()[split..].to_vec()),
        Ok(flash_event(" [1].", Some(16)).into_bytes()),
        Ok(br#"data: {"candidates":[{"finishReason":"STOP"}]}"#.to_vec()),
    ];
    let progress = RefCell::new(Vec::new());
    let mut timing = TextTiming::default();
    let result = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |text| progress.borrow_mut().push(text.to_owned()),
        Instant::now(),
        &mut timing,
        || true,
        |_| std::future::ready(Ok(stream(std::mem::take(&mut chunks)))),
    )
    .await
    .unwrap();
    assert_eq!(result.text, "30 días [1].");
    assert_eq!(result.usage.unwrap()["totalTokenCount"], 16);
    assert_eq!(result.finish.as_deref(), Some("STOP"));
    assert_eq!(progress.into_inner(), ["30 días", "30 días [1]."]);
    let attempt = &timing.attempts[0];
    assert!(attempt.first_text_ms.is_some());
    assert!(attempt.first_text_ms >= attempt.headers_received_ms);
    assert_eq!(timing.preparation_ms, Some(attempt.request_started_ms));

    let interrupted = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |_| {},
        Instant::now(),
        &mut TextTiming::default(),
        || true,
        |_| {
            std::future::ready(Ok(stream(vec![
                Ok(flash_event("partial", None).into_bytes()),
                Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            ])))
        },
    )
    .await
    .err()
    .unwrap();
    assert_eq!(interrupted.kind, "stream");
    assert_eq!(interrupted.retries, 0);
}

#[tokio::test]
async fn retries_reuse_authorized_body_and_clear_partial_output() {
    let partial = format!(
        "{}data: {}\n\n",
        flash_event("Parcial", None),
        json!({"error":{"status":"UNAVAILABLE"}})
    );
    let mut responses = VecDeque::from([
        status(503),
        stream(vec![Ok(partial.into_bytes())]),
        stream(vec![Ok(flash_event("Completa [1].", None).into_bytes())]),
    ]);
    let mut previous = None;
    let progress = RefCell::new(Vec::new());
    let checks = Cell::new(0);
    let mut timing = TextTiming::default();
    let result = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |text| progress.borrow_mut().push(text.to_owned()),
        Instant::now(),
        &mut timing,
        || {
            checks.set(checks.get() + 1);
            true
        },
        |request| {
            let req = request.build().unwrap();
            let body = req.body().unwrap().as_bytes().unwrap();
            assert!(req.headers()["x-goog-api-key"].is_sensitive());
            assert_eq!(
                previous.get_or_insert_with(|| body.to_vec()).as_slice(),
                body
            );
            std::future::ready(Ok(responses.pop_front().unwrap()))
        },
    )
    .await
    .unwrap();
    assert_eq!(checks.get(), 2);
    assert_eq!(result.retries, 2);
    assert_eq!(result.text, "Completa [1].");
    assert_eq!(progress.into_inner(), ["Parcial", "", "Completa [1]."]);
    assert_eq!(timing.attempts.len(), 3);
    assert_eq!(timing.attempts[0].http_status, Some(503));
    assert_eq!(timing.attempts[1].provider_status, Some(503));
    assert_eq!(timing.attempts[2].http_status, Some(200));
}

#[tokio::test]
async fn revoked_source_prevents_replaying_the_request() {
    let mut attempts = 0;
    let mut timing = TextTiming::default();
    let failure = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |_| {},
        Instant::now(),
        &mut timing,
        || false,
        |_| {
            attempts += 1;
            std::future::ready(Ok(status(503)))
        },
    )
    .await
    .err()
    .unwrap();
    assert_eq!(attempts, 1);
    assert_eq!(failure.kind, "authorization");
    assert_eq!(failure.retries, 0);
    assert_eq!(timing.attempts.len(), 1);
}

#[tokio::test]
async fn cancelling_during_retry_delay_drops_the_request() {
    let mut timing = TextTiming::default();
    let mut attempts = 0;
    let pending = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |_| {},
        Instant::now(),
        &mut timing,
        || true,
        |_| {
            attempts += 1;
            std::future::ready(Ok(status(503)))
        },
    );
    // The immediate first response is consumed before the timer is polled.
    tokio::select! {
        biased;
        _ = pending => panic!("a failed request should be waiting for retry"),
        _ = std::future::ready(()) => {}
    }
    assert_eq!(attempts, 1);
    assert_eq!(timing.attempts.len(), 1);
    assert_eq!(timing.attempts[0].http_status, Some(503));
}

#[tokio::test]
async fn retry_budget_and_terminal_errors_are_enforced() {
    for (response, kind) in [
        (
            tauri::http::Response::builder()
                .status(503)
                .header("Retry-After", "120")
                .body("")
                .unwrap()
                .into(),
            "http",
        ),
        (status(403), "http"),
        (status(429), "http"),
        (
            stream(vec![Ok(
                br#"data: {"error":{"code":403,"message":"private"}}"#.to_vec(),
            )]),
            "provider_event",
        ),
        (
            stream(vec![Ok(
                br#"data: {"promptFeedback":{"blockReason":"SAFETY"}}"#.to_vec(),
            )]),
            "content_blocked",
        ),
    ] {
        let mut response = Some(response);
        let failure = send_text_with_transport(
            request(),
            Provider::GeminiFlash,
            |_| {},
            Instant::now(),
            &mut TextTiming::default(),
            || true,
            |_| std::future::ready(Ok(response.take().expect("terminal failure retried"))),
        )
        .await
        .err()
        .unwrap();
        assert_eq!(failure.kind, kind);
        assert_eq!(failure.retries, 0);
        assert!(!failure.message.contains("private"));
    }
    let mut attempts = 0;
    let failure = send_text_with_transport(
        request(),
        Provider::GeminiFlash,
        |_| {},
        Instant::now(),
        &mut TextTiming::default(),
        || true,
        |_| {
            attempts += 1;
            std::future::ready(Ok(status(503)))
        },
    )
    .await
    .err()
    .unwrap();
    assert_eq!(failure.retries, 2);
    assert_eq!(attempts, 3);
}

#[tokio::test]
async fn quick_code_never_spends_an_attempt_on_a_late_retry_or_a_rate_limit() {
    assert!(code_retry_fits(Duration::from_millis(300), Duration::from_millis(500)));
    assert!(!code_retry_fits(Duration::from_millis(408), Duration::from_millis(500)));
    for (code, elapsed, count) in [(429,0,1), (503,980,1), (503,0,2)] {
        let mut timing = TextTiming {quick_code:true, ..Default::default()};
        let mut sent = 0;
        let failure = send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {},
            Instant::now()-Duration::from_millis(elapsed),
            &mut timing, || true, |_| {
                sent += 1;
                let mut r = status(code);
                r.headers_mut().insert(reqwest::header::RETRY_AFTER, "0".parse().unwrap());
                std::future::ready(Ok(r))
            }
        ).await.err().unwrap();
        assert_eq!(sent, count);
        assert_eq!(timing.attempts.len(), count);
        assert_eq!(failure.retries, count-1);
    }
}
