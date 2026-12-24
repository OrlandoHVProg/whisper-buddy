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
        stream(vec![Ok(flash_completed("Completa [1].", None).into_bytes())]),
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
async fn quick_code_retries_a_late_503_once_but_never_other_late_errors_or_a_rate_limit() {
    assert!(quick_retry_fits(Duration::from_millis(300), Duration::from_millis(500), false));
    assert!(!quick_retry_fits(Duration::from_millis(408), Duration::from_millis(500), false));
    // A late answer is better than none. Only the deadline of the question ends it.
    assert!(quick_retry_fits(Duration::from_millis(1650), Duration::from_millis(500), true));
    assert!(quick_retry_fits(Duration::from_millis(9800), Duration::from_millis(625), true));
    assert!(quick_retry_fits(Duration::from_millis(42_499), Duration::from_millis(500), true));
    assert!(!quick_retry_fits(Duration::from_millis(42_500), Duration::from_millis(500), true));
    for (code, elapsed, count) in [
        (429, 0, 1), (500, 980, 1), (502, 980, 1), (504, 980, 1),
        (503, 980, 2), (503, 9800, 2), (503, 42_600, 1), (503, 0, 2),
    ] {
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

#[tokio::test(start_paused = true)]
async fn a_request_without_answer_shares_the_wait_with_a_second_one() {
    // Seconds that each request takes and its status, then who answers and how many are sent.
    // The paused clock only counts the waits.
    for (requests, status_of, text, sent) in [
        (vec![(4, 200)], vec![Some(200)], Some("0"), 1),
        (vec![(9, 200)], vec![Some(200)], Some("0"), 1),
        (vec![(600, 200), (2, 200)], vec![None, Some(200)], Some("1"), 2),
        (vec![(11, 200), (9, 200)], vec![Some(200), None], Some("0"), 2),
        // An error in one of the two waits for the other.
        (vec![(600, 200), (2, 503)], vec![None, Some(503)], None, 2),
        (vec![(14, 200), (2, 503)], vec![Some(200), Some(503)], Some("0"), 2),
        (vec![(11, 503), (5, 200)], vec![Some(503), Some(200)], Some("1"), 2),
        // Both fail, and the last retry is still there.
        (vec![(11, 503), (5, 503), (1, 200)], vec![Some(503), Some(503), Some(200)], Some("2"), 3),
        // There are never more than three requests.
        (vec![(1, 503), (600, 200), (600, 200)], vec![Some(503), None, None], None, 3),
    ] {
        let mut timing = TextTiming { second: Some(second(10)), ..Default::default() };
        let count = Cell::new(0);
        let started = RefCell::new(Vec::new());
        let begin = tokio::time::Instant::now();
        let result = tokio::time::timeout(ASK_TIMEOUT, send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {}, Instant::now(), &mut timing, || true,
            |_| {
                let n = count.replace(count.get() + 1);
                started.borrow_mut().push(begin.elapsed().as_secs());
                let (seconds, code) = requests[n];
                async move {
                    tokio::time::sleep(Duration::from_secs(seconds)).await;
                    Ok(if code == 200 { stream(vec![Ok(flash_completed(&n.to_string(), None).into_bytes())]) } else { status(code) })
                }
            },
        )).await;
        // Without an answer, the wait lasts until the deadline of the question.
        assert_eq!(result.is_err(), text.is_none(), "{requests:?}");
        // The second one goes out after 10 s of silence, or at once after an error.
        let second = if requests[0].0 > 10 { 10 } else { 1 };
        assert!(started.borrow().get(1).is_none_or(|&at| at == second), "{requests:?} {started:?}");
        let answer = result.ok().and_then(Result::ok);
        assert_eq!(answer.as_ref().map(|answer| answer.text.as_str()), text, "{requests:?}");
        assert_eq!(timing.attempts.iter().map(|a| a.http_status).collect::<Vec<_>>(), status_of, "{requests:?}");
        assert_eq!(count.get(), sent, "{requests:?}");
        if let Some(answer) = answer {
            assert_eq!(answer.retries, sent - 1);
            assert!(begin.elapsed() < Duration::from_secs(20), "{requests:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn when_both_requests_fail_the_longest_pause_is_respected() {
    // Seconds, status and Retry-After of each request, whichever answers first.
    for requests in [[(11, 503, Some(120)), (5, 500, None)], [(16, 500, None), (3, 503, Some(120))], [(11, 503, Some(120)), (5, 503, Some(1))]] {
        let mut timing = TextTiming { second: Some(second(10)), ..Default::default() };
        let count = Cell::new(0);
        let failure = send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {}, Instant::now(), &mut timing, || true,
            |_| {
                let (seconds, code, pause) = requests[count.replace(count.get() + 1)];
                async move {
                    tokio::time::sleep(Duration::from_secs(seconds)).await;
                    let mut response = status(code);
                    if let Some(pause) = pause {
                        response.headers_mut().insert(reqwest::header::RETRY_AFTER, u64::to_string(&pause).parse().unwrap());
                    }
                    Ok(response)
                }
            },
        ).await.err().unwrap();
        assert_eq!((failure.http_status, count.get()), (Some(503), 2), "{requests:?}");
        assert!(failure.retry_after.is_some_and(|pause| pause > Duration::from_secs(110)), "{requests:?}");
        assert_eq!(timing.attempts.iter().map(|a| a.http_status).collect::<Vec<_>>(), requests.map(|(_, code, _)| Some(code)));
    }
}

#[tokio::test(start_paused = true)]
async fn the_second_request_needs_the_same_permission_as_a_retry_and_room_in_the_minute() {
    // The other questions can take the minute while the first request waits.
    for (second, allowed, taken) in [(Some(second(5)), false, 0), (None, true, 0), (Some(second(5)), true, 840_000)] {
        let count = Cell::new(0);
        let minute = second.as_ref().map(|second| second.minute.clone());
        let mut timing = TextTiming { second, ..Default::default() };
        let result = send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {}, Instant::now(), &mut timing, || allowed,
            |_| {
                count.set(count.get() + 1);
                if let Some(minute) = &minute {
                    minute.spend(taken, Instant::now());
                }
                async {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    Ok(stream(vec![Ok(flash_completed("late", None).into_bytes())]))
                }
            },
        ).await.unwrap();
        assert_eq!((result.text.as_str(), count.get()), ("late", 1), "{allowed} {taken}");
    }
}

fn second(after: u64) -> SecondRequest {
    SecondRequest { after: Duration::from_secs(after), size: 10_000, minute: Default::default() }
}

#[test]
fn an_answer_that_reasons_more_gets_more_time_before_the_second_request() {
    let after = |level: Option<&str>| second_request_after(&json!({"thinkingConfig": {"thinkingLevel": level}})).as_secs();
    assert_eq!([None, Some("LOW"), Some("MEDIUM"), Some("HIGH")].map(after), [5, 5, 10, 10]);
    assert_eq!(second_request_after(&json!({})).as_secs(), 5);
}

#[tokio::test]
async fn expired_http_503_backoff_is_not_applied_again_when_retry_budget_runs_out() {
    let mut timing = TextTiming { quick_code: true, ..Default::default() };
    let mut response = status(503);
    response.headers_mut().insert(reqwest::header::RETRY_AFTER, "1".parse().unwrap());
    let mut response = Some(response);
    let failure = {
        let pending = send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {}, Instant::now() - Duration::from_millis(41_500), &mut timing, || true,
            |_| std::future::ready(Ok(response.take().expect("unexpected second request"))),
        );
        tokio::pin!(pending);
        // Poll once to consume the HTTP 503 and start its one-second wait.
        tokio::select! {
            biased;
            _ = &mut pending => panic!("the initial retry should fit"),
            _ = std::future::ready(()) => {}
        }
        // Resume after the retry cutoff, as after a scheduler stall.
        tokio::time::sleep(Duration::from_millis(2200)).await;
        pending.await.err().unwrap()
    };
    assert_eq!(timing.attempts.len(), 1);
    assert_eq!(failure.http_status, Some(503));
    assert_eq!(failure.retry_after, Some(Duration::ZERO));
    assert_eq!(failure.retries, 0);
}

#[tokio::test]
async fn quick_code_handles_sse_unavailable_after_first_text_with_one_shared_clock() {
    // Split a multi-line error across HTTP chunks, including a split CRLF.
    // The failed draft must be cleared before the permission check or exit.
    for (elapsed, retry) in [(0, true), (980, true), (4000, true), (9800, true), (42_600, false)] {
        let partial = stream(vec![
            Ok(flash_event("partial", None).into_bytes()),
            Ok(b"event: error\r\ndata: {\"error\":\r".to_vec()),
            Ok(b"\n: heartbeat\r\ndata: {\"code\":503,\"message\":\"private\"}}\r\n\r\n".to_vec()),
        ]);
        let mut responses = VecDeque::from([
            partial,
            stream(vec![Ok(flash_completed("complete", None).into_bytes())]),
        ]);
        let mut timing = TextTiming { quick_code: true, ..Default::default() };
        let progress = RefCell::new(Vec::new());
        let result = send_text_with_transport(
            request(),
            Provider::GeminiFlash,
            |text| progress.borrow_mut().push(text.to_owned()),
            Instant::now() - Duration::from_millis(elapsed),
            &mut timing,
            || {
                assert_eq!(*progress.borrow(), ["partial", ""]);
                true
            },
            |_| std::future::ready(Ok(responses.pop_front().unwrap())),
        ).await;
        assert_eq!(timing.attempts[0].http_status, Some(200));
        assert_eq!(timing.attempts[0].provider_status, Some(503));
        assert!(timing.attempts[0].first_text_ms.is_some());
        if retry {
            let answer = result.unwrap();
            assert_eq!(answer.retries, 1);
            assert_eq!(answer.text, "complete");
            assert_eq!(timing.attempts.len(), 2);
            assert_eq!(progress.into_inner(), ["partial", "", "complete"]);
        } else {
            let failure = result.err().unwrap();
            assert_eq!(failure.provider_status, Some(503));
            assert_eq!(failure.retries, 0);
            assert!(!failure.message.contains("private"));
            assert_eq!(timing.attempts.len(), 1);
            assert_eq!(progress.into_inner(), ["partial", ""]);
        }
    }
}

fn interrupted_code(code: u16) -> reqwest::Response {
    stream(vec![
        Ok(flash_event("partial", None).into_bytes()),
        Ok(format!("data: {}\n\n", json!({"error":{"code":code}})).into_bytes()),
    ])
}

#[tokio::test]
async fn quick_code_sse_503_honors_retry_after_and_preserves_other_error_budgets() {
    for (code, elapsed, hint) in [
        (503, 41_500, 2), (429, 0, 0), (500, 980, 0), (502, 980, 0), (504, 980, 0),
    ] {
        let mut response = interrupted_code(code);
        response.headers_mut().insert(reqwest::header::RETRY_AFTER, hint.to_string().parse().unwrap());
        let mut timing = TextTiming { quick_code: true, ..Default::default() };
        let mut response = Some(response);
        let failure = send_text_with_transport(
            request(), Provider::GeminiFlash, |_| {},
            Instant::now() - Duration::from_millis(elapsed),
            &mut timing, || panic!("unexpected retry"),
            |_| std::future::ready(Ok(response.take().unwrap())),
        ).await.err().unwrap();
        assert_eq!(failure.provider_status, Some(code));
        assert_eq!(failure.retries, 0);
        assert_eq!(timing.attempts.len(), 1);
        if code == 503 {
            assert!(failure.retry_after.is_some_and(|delay| !delay.is_zero()));
        }
    }
}

#[tokio::test]
async fn quick_code_rechecks_source_access_after_an_interrupted_stream() {
    let mut timing = TextTiming { quick_code: true, ..Default::default() };
    let mut response = Some(interrupted_code(503));
    let progress = RefCell::new(Vec::new());
    let failure = send_text_with_transport(
        request(), Provider::GeminiFlash, |text| progress.borrow_mut().push(text.to_owned()),
        Instant::now() - Duration::from_millis(980), &mut timing,
        || {
            assert_eq!(*progress.borrow(), ["partial", ""]);
            false
        },
        |_| std::future::ready(Ok(response.take().expect("revoked source sent twice"))),
    ).await.err().unwrap();
    assert_eq!(failure.kind, "authorization");
    assert_eq!(failure.retries, 0);
    assert_eq!(timing.attempts.len(), 1);
}

#[tokio::test]
async fn cancelling_quick_code_during_sse_503_backoff_prevents_replay() {
    let mut timing = TextTiming { quick_code: true, ..Default::default() };
    let mut response = Some(interrupted_code(503));
    let pending = send_text_with_transport(
        request(), Provider::GeminiFlash, |_| {},
        Instant::now() - Duration::from_millis(980), &mut timing,
        || panic!("cancelled request should not check permissions"),
        |_| std::future::ready(Ok(response.take().expect("cancelled request replayed"))),
    );
    tokio::select! {
        biased;
        _ = pending => panic!("the first 503 should be waiting for retry"),
        _ = std::future::ready(()) => {}
    }
    assert_eq!(timing.attempts.len(), 1);
    assert_eq!(timing.attempts[0].http_status, Some(200));
    assert_eq!(timing.attempts[0].provider_status, Some(503));
}

#[tokio::test]
async fn flash_does_not_accept_a_truncated_or_overlong_answer() {
    for tail in [
        String::new(),
        "data: [DONE]\n\n".into(),
        "data: {\"candidates\":[{\"finishReason\":\"MAX_TOKENS\"}]}\n\n".into(),
        flash_completed(&"x".repeat(MAX_REPLY_BYTES), None),
    ] {
        let progress = RefCell::new(Vec::new());
        let mut response = Some(stream(vec![
            Ok(flash_event("partial", None).into_bytes()),
            Ok(tail.into_bytes()),
        ]));
        let failure = send_text_with_transport(
            request(),
            Provider::GeminiFlash,
            |text| progress.borrow_mut().push(text.to_owned()),
            Instant::now(),
            &mut TextTiming::default(),
            || true,
            |_| std::future::ready(Ok(response.take().expect("incomplete response retried"))),
        ).await.err().unwrap();
        assert_eq!(failure.kind, "incomplete_stream");
        assert_eq!(failure.retries, 0);
        assert_eq!(progress.into_inner(), ["partial", ""]);
    }
}

#[tokio::test]
async fn flash_joins_data_fields_and_keeps_ollama_line_based() {
    let response = stream(vec![
        Ok(b"\xef\xbb\xbfdata: {\"candidates\":[\r: comment\rdata: {\"content\":{\"parts\":[{\"text\":\"ok\"}]},\r".to_vec()),
        Ok(b"data: \"finishReason\":\"STOP\"}]}\r\r".to_vec()),
    ]);
    let answer = read_text_response(response, Provider::GeminiFlash, |_| {}, Instant::now()).await.unwrap();
    assert_eq!(answer.text, "ok");
    assert_eq!(answer.finish.as_deref(), Some("STOP"));
    let ollama = stream(vec![Ok(
        b"{\"message\":{\"content\":\"a\"}}\n{\"message\":{\"content\":\"b\"},\"done\":true}".to_vec()
    )]);
    let result = read_text_response(ollama, Provider::Ollama, |_| {}, Instant::now()).await.unwrap();
    assert_eq!(result.text, "ab");
    assert_eq!(result.finish.as_deref(), Some("stop"));
}

#[test]
fn quick_code_replays_the_41_public_field_attempts_on_a_manual_clock() {
    // The diagnostic CSV lists the 29 resumed questions. The earlier 429
    // belongs to a different build. Both files report times from wb_ask.
    let diagnostic = include_str!("../../../tests/fixtures/technical-recorded/diagnostico-gemini-0.1.52.csv");
    let results = include_str!("../../../tests/fixtures/technical-recorded/gemini-field-0.1.52.csv");
    let mut attempts = 0;
    let mut unavailable = 0;
    let mut questions = 0;
    let mut bounds = [0, 0];
    let mut completed = [0, 0];
    for line in diagnostic.lines().filter(|row| row.starts_with("field,")) {
        let case = line.split(',').nth(2).unwrap();
        let last_ms = line.rsplit(',').next().unwrap().parse::<u64>().unwrap();
        let row = results.lines().find(|r| r.split(',').nth(4) == Some(case)).unwrap();
        // These fields are outside the quoted, comma-containing grading text.
        let end_ms = row.split(',').nth(10).unwrap().parse::<u64>().unwrap();
        let statuses: Vec<u16> = row.rsplit(',').nth(2).unwrap().split_whitespace()
            .map(|code| code.parse().unwrap()).collect();
        let retries = row.split(',').nth(14).unwrap().parse::<usize>().unwrap();
        assert_eq!(statuses.len(), retries + 1);
        assert!(last_ms <= end_ms && retries <= 2);
        assert!(statuses[..retries].iter().all(|&s| s == 503));
        assert!(matches!(statuses[retries], 200 | 503));
        questions += 1;
        attempts += statuses.len();
        unavailable += statuses.iter().filter(|&&s| s == 503).count();

        // The last start is known. When there were three attempts the
        // intermediate timestamp is absent. Bound it by the earliest possible
        // backoff and the last start minus the next backoff. Neither bound
        // claims an observed time. Quick code never sends a third request.
        let last = Duration::from_millis(last_ms);
        let clocks = if retries == 2 {
            [last - FLASH_RETRY_DELAYS[1], FLASH_RETRY_DELAYS[0]]
        } else {
            [last, last]
        };
        for (scenario, now) in clocks.into_iter().enumerate() {
            let retry = retries > 0 && quick_retry_fits(now, Duration::ZERO, statuses[0] == 503);
            bounds[scenario] += 1 + usize::from(retry);
            completed[scenario] += usize::from(statuses[usize::from(retry)] == 200);
        }
    }
    assert_eq!((questions, attempts, unavailable), (29, 41, 13));
    // Every first 503 now gets its single retry, whenever it arrived.
    assert_eq!(bounds, [36, 36]);
    assert_eq!(completed, [24, 24]);
}

#[tokio::test(start_paused = true)]
async fn the_words_of_a_described_question_get_a_second_request_within_the_same_wait() {
    const NEVER: u64 = 60_000;
    let words = r#"["dedupe"]"#;
    // Milliseconds until the headers and until the text, status and text of each request, whether
    // the second can go, and the outcome, the requests sent and when it ended.
    for (requests, allowed, outcome, sent, ended) in [
        ([(600, 0, 200, words), (0, 0, 200, words)], true, "found", 1, 600),
        ([(NEVER, 0, 200, words), (700, 0, 200, words)], true, "found", 2, 1_700),
        ([(1_900, 0, 200, words), (NEVER, 0, 200, words)], true, "found", 2, 1_900),
        // The first complete reply counts, not the first headers, and a failure leaves the other.
        ([(1_800, 0, 200, words), (100, NEVER, 200, words)], true, "found", 2, 1_800),
        ([(1_200, 0, 503, ""), (900, 0, 200, words)], true, "found", 2, 1_900),
        ([(1_900, 0, 200, words), (100, 0, 500, "")], true, "found", 2, 1_900),
        ([(1_200, 0, 503, ""), (900, 0, 503, "")], true, "failed", 2, 1_900),
        ([(NEVER, 0, 200, words), (NEVER, 0, 200, words)], true, "timed_out", 2, 2_500),
        ([(NEVER, 0, 200, words), (700, 0, 200, words)], false, "timed_out", 1, 2_500),
        ([(600, 0, 200, "[]"), (0, 0, 200, words)], true, "empty", 1, 600),
        // An error before the second is due is not repeated.
        ([(300, 0, 429, ""), (0, 0, 200, words)], true, "failed", 1, 300),
        ([(300, 0, 503, ""), (0, 0, 200, words)], true, "failed", 1, 300),
    ] {
        let count = Cell::new(0);
        let begin = tokio::time::Instant::now();
        let (terms, report) = search_terms::propose(request(), Instant::now(), || allowed, |_| {
            let (headers, body, code, text) = requests[count.replace(count.get() + 1)];
            async move {
                tokio::time::sleep(Duration::from_millis(headers)).await;
                let late = futures::stream::once(async move {
                    tokio::time::sleep(Duration::from_millis(body)).await;
                    io::Result::Ok(flash_completed(text, None).into_bytes())
                });
                Ok(if code == 200 {
                    tauri::http::Response::builder().status(200).body(reqwest::Body::wrap_stream(late)).unwrap().into()
                } else {
                    status(code)
                })
            }
        }).await;
        assert_eq!((report.outcome, count.get(), report.attempts.len()), (outcome, sent, sent), "{requests:?}");
        assert_eq!(terms, if outcome == "found" { vec!["dedupe"] } else { vec![] }, "{requests:?}");
        assert!(begin.elapsed().as_millis().abs_diff(ended) <= 5, "{requests:?} {:?}", begin.elapsed());
    }
}

#[tokio::test]
async fn words_cut_at_the_limit_are_a_failure_and_not_an_empty_list() {
    let cut = format!("data: {}\n\n", json!({"candidates":[{"content":{"parts":[{"text":"[\"dedupe\", \"no"}]},"finishReason":"MAX_TOKENS"}]}));
    let (terms, report) = search_terms::propose(request(), Instant::now(), || false,
        |_| std::future::ready(Ok(stream(vec![Ok(cut.clone().into_bytes())])))).await;
    assert!(terms.is_empty());
    assert_eq!(report.outcome, "failed");
    assert_eq!(serde_json::to_value(&report).unwrap()["attempts"][0]["incompleteReason"], "token_limit");
}
