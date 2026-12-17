//! Local protection for manual and automatic Flash answers. Count final
//! requests, never individual attempts. No model names, keys or bodies survive.
use super::{tr_format, SourceCounts, TextFailure};
use serde_json::{json, Value};
use std::collections::{hash_map::RandomState, HashMap};
use std::hash::BuildHasher;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex, MutexGuard,
};
use std::time::{Duration, Instant};

const COOLDOWN: Duration = Duration::from_secs(30);
const STRIKE_TTL: Duration = Duration::from_secs(300);
const MAX_MODELS: usize = 32;
const PAUSED: &str = "model_cooldown";

#[derive(Default)]
pub(super) struct Availability {
    salt: RandomState,
    models: Mutex<HashMap<u64, Window>>,
}

struct Window {
    at: Instant,
    delay: Duration,
    first: bool,
}

impl Window {
    fn remaining(&self, now: Instant) -> Duration {
        self.delay
            .saturating_sub(now.saturating_duration_since(self.at))
    }

    fn active(&self, now: Instant) -> bool {
        let age = now.saturating_duration_since(self.at);
        age < self.delay || (self.first && age.saturating_sub(self.delay) < STRIKE_TTL)
    }
}

impl Availability {
    fn windows(&self, now: Instant) -> MutexGuard<'_, HashMap<u64, Window>> {
        let mut models = self.models.lock().unwrap_or_else(|e| e.into_inner());
        models.retain(|_, window| window.active(now));
        models
    }

    fn remaining(&self, key: u64, now: Instant) -> Duration {
        self.windows(now)
            .get(&key)
            .map_or(Duration::ZERO, |w| w.remaining(now))
    }

    pub(super) fn begin(&self, model: &str, now: Instant) -> Result<Gate<'_>, TextFailure> {
        let key = self.salt.hash_one(model);
        let wait = self.remaining(key, now);
        if !wait.is_zero() {
            return Err(paused(wait, 0));
        }
        Ok(Gate {
            owner: self,
            key,
            blocked_retry: AtomicU64::new(0),
        })
    }
}

pub(super) struct Gate<'a> {
    owner: &'a Availability,
    key: u64,
    // Preserve the reason for a denied retry across the transport's boolean
    // permission callback. Never hold a mutex across a network await.
    blocked_retry: AtomicU64,
}

impl Gate<'_> {
    pub(super) fn can_retry(&self, now: Instant) -> bool {
        let wait = self.owner.remaining(self.key, now);
        self.blocked_retry.store(seconds(wait), Ordering::Relaxed);
        wait.is_zero()
    }

    pub(super) fn finish(self, failure: Option<&mut TextFailure>, repeated: bool, now: Instant) {
        let blocked = self.blocked_retry.load(Ordering::Relaxed);
        if blocked > 0 {
            if let Some(error) = failure {
                *error = paused(Duration::from_secs(blocked), error.retries);
            }
            return;
        }

        let mut models = self.owner.windows(now);
        let Some(error) = failure.filter(|error| error.unavailable()) else {
            // Success, a network error, quota exhaustion or a different
            // provider status breaks the streak. An overlapping request
            // cannot shorten an already promised Retry-After.
            if let Some(window) = models.get_mut(&self.key) {
                window.first = false;
                if window.remaining(now).is_zero() {
                    models.remove(&self.key);
                }
            }
            return;
        };

        let previous = models.get(&self.key);
        let first = previous.is_none() && !repeated;
        let mut wait = error.retry_after.unwrap_or_default();
        if repeated || previous.is_some_and(|window| window.first) {
            wait = wait.max(COOLDOWN);
        }
        if let Some(window) = previous {
            wait = wait.max(window.remaining(now));
        }
        if previous.is_none() && models.len() >= MAX_MODELS {
            // Evict the oldest single strike first, then the earliest expiry.
            if let Some(&key) = models
                .iter()
                .min_by_key(|(_, w)| (w.remaining(now), w.at))
                .map(|(key, _)| key)
            {
                models.remove(&key);
            }
        }
        models.insert(
            self.key,
            Window {
                at: now,
                delay: wait,
                first,
            },
        );
        if !wait.is_zero() {
            error.message = message(wait);
            error.retry_after = Some(wait);
        }
    }
}

fn seconds(wait: Duration) -> u64 {
    wait.as_secs()
        .saturating_add(u64::from(wait.subsec_nanos() > 0))
}

fn message(wait: Duration) -> String {
    let n = seconds(wait);
    tr_format!(
        "Gemini no está disponible (503). Espera {n} s o cambia de modelo.",
        "Gemini is unavailable (503). Wait {n} s or switch models."
    )
}

fn paused(wait: Duration, retries: usize) -> TextFailure {
    let mut failure = TextFailure::new(message(wait), PAUSED, retries);
    failure.retry_after = Some(wait);
    failure
}

impl TextFailure {
    pub(super) fn unavailable(&self) -> bool {
        self.http_status == Some(503) || self.provider_status == Some(503)
    }

    pub(super) fn audit_pause(&self, audit: &mut Value, no_attempt: bool) {
        if let Some(wait) = self.retry_after.filter(|w| !w.is_zero()) {
            audit["retryAfterSeconds"] = json!(seconds(wait));
        }
        if self.kind == PAUSED {
            audit["blockedByStatus"] = json!(503);
            if no_attempt {
                audit["sources"] = json!(0);
                audit["contextByKind"] = json!(SourceCounts::default());
                audit["flashRequest"] = Value::Null;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisperbuddy::providers::{send_text_with_transport, Provider, TextTiming};

    fn http(code: u16) -> TextFailure {
        TextFailure::http(
            Provider::GeminiFlash,
            reqwest::StatusCode::from_u16(code).unwrap(),
            1,
        )
    }

    fn fail(state: &Availability, now: Instant, mut error: TextFailure) -> TextFailure {
        state
            .begin("one", now)
            .unwrap()
            .finish(Some(&mut error), false, now);
        error
    }

    #[test]
    fn two_final_failures_pause_only_that_model_and_count_down() {
        let now = Instant::now();
        let state = Availability::default();
        let first = fail(&state, now, http(503));
        assert!(first.message.contains("(503)"));
        assert_eq!(first.retries, 1);
        assert!(first.retry_after.is_none());
        let event = TextFailure::event(
            Provider::GeminiFlash,
            &json!({"status":"UNAVAILABLE","message":"private payload"}),
        );
        assert!(event.message.contains("(503)"));
        let second = fail(&state, now, event);
        assert_eq!(second.provider_status, Some(503));
        assert!(!second.message.contains("private"));
        assert!(second.message.contains("30 s"));
        assert!(state.begin("two", now).is_ok());
        let blocked = state
            .begin("one", now + Duration::from_millis(28_750))
            .err()
            .unwrap();
        assert_eq!(blocked.kind, PAUSED);
        assert_eq!((blocked.http_status, blocked.provider_status), (None, None));
        assert!(blocked.message.contains("(503)") && blocked.message.contains("2 s"));
        let mut audit = json!({"flashRequest":{"structuredCode":true},"sources":6});
        blocked.audit_pause(&mut audit, true);
        assert_eq!(audit["retryAfterSeconds"], 2);
        assert_eq!(audit["blockedByStatus"], 503);
        assert_eq!(audit["sources"], 0);
        assert!(audit["flashRequest"].is_null());
        assert!(state.begin("one", now + COOLDOWN).is_ok());
        assert!(fail(&state, now + COOLDOWN, http(503))
            .retry_after
            .is_none());
    }

    #[test]
    fn other_final_outcomes_and_stale_failures_break_a_streak() {
        let now = Instant::now();
        for mut outcome in [
            None,
            Some(http(429)),
            Some(http(500)),
            Some(TextFailure::new("network", "connection", 0)),
        ] {
            let state = Availability::default();
            fail(&state, now, http(503));
            state
                .begin("one", now)
                .unwrap()
                .finish(outcome.as_mut(), false, now);
            assert!(fail(&state, now, http(503)).retry_after.is_none());
            assert!(fail(&state, now + STRIKE_TTL, http(503))
                .retry_after
                .is_none());
            assert!(state.begin("one", now + STRIKE_TTL).is_ok());
        }
        assert!(!http(429).message.contains("(503)"));
    }

    #[test]
    fn a_concurrent_pause_stops_replay_without_extending_the_wait() {
        let now = Instant::now();
        let state = Availability::default();
        let other = state.begin("one", now).unwrap();
        fail(&state, now, http(503));
        fail(&state, now, http(503));
        let later = now + Duration::from_secs(8);
        assert!(!other.can_retry(later));
        let mut failure = TextFailure::new("stopped", "authorization", 0);
        other.finish(Some(&mut failure), false, later);
        assert_eq!(failure.kind, PAUSED);
        assert!(failure.message.contains("22 s"));
        assert!(state.begin("one", now + COOLDOWN).is_ok());
    }

    #[tokio::test]
    async fn cooldown_counts_consecutive_http_and_stream_replies_even_in_one_click() {
        for first in [503, 502] {
            let state = Availability::default();
            let now = Instant::now();
            let gate = state.begin("one", now).unwrap();
            let mut timing = TextTiming { quick_code: true, ..Default::default() };
            let mut statuses = [first, 200].into_iter();
            let mut error = send_text_with_transport(
                reqwest::Client::new().post("http://localhost/"),
                Provider::GeminiFlash, |_| {}, now, &mut timing, || true,
                |_| {
                    let response = tauri::http::Response::builder()
                        .status(statuses.next().unwrap() as u16)
                        .body("data: {\"error\":{\"code\":503}}\n\n")
                        .unwrap();
                    std::future::ready(Ok(response.into()))
                },
            ).await.err().unwrap();
            assert_eq!(timing.attempts.len(), 2);
            assert_eq!(error.provider_status, Some(503));
            let finished = Instant::now();
            gate.finish(Some(&mut error), timing.repeated_unavailable(), finished);
            if first == 503 {
                assert_eq!(error.retry_after, Some(COOLDOWN));
                let blocked = state.begin("one", finished).err().unwrap();
                assert_eq!(blocked.kind, PAUSED);
                assert!(blocked.message.contains("30 s"));
            } else {
                assert!(error.retry_after.is_none());
                assert!(state.begin("one", finished).is_ok());
            }
            assert!(state.begin("two", finished).is_ok());
            assert!(state.begin("one", finished + COOLDOWN).is_ok());
        }
    }

    #[tokio::test]
    async fn longer_retry_after_on_http_or_sse_is_honored_without_using_provider_text() {
        for status in [503_u16, 200] {
            let state = Availability::default();
            let now = Instant::now();
            fail(&state, now, http(503));
            let gate = state.begin("one", now).unwrap();
            let mut timing = TextTiming::default();
            let mut error = send_text_with_transport(
                reqwest::Client::new().post("http://localhost/"),
                Provider::GeminiFlash,
                |_| {},
                now,
                &mut timing,
                || true,
                |_| {
                    let response = tauri::http::Response::builder()
                        .status(status)
                        .header("Retry-After", "120")
                        .body(
                            "data: {\"error\":{\"code\":503,\"message\":\"private payload\"}}\n\n",
                        )
                        .unwrap();
                    std::future::ready(Ok(response.into()))
                },
            )
            .await
            .err()
            .unwrap();
            assert_eq!(timing.attempts.len(), 1);
            gate.finish(Some(&mut error), timing.repeated_unavailable(), now);
            assert_eq!(error.http_status, (status == 503).then_some(503));
            assert_eq!(error.provider_status, (status == 200).then_some(503));
            assert!(error.message.contains("(503)") && !error.message.contains("private"));
            assert!(state.begin("one", now + Duration::from_secs(110)).is_err());
            assert!(state.begin("one", now + Duration::from_secs(120)).is_ok());
        }
    }

    #[test]
    fn a_long_provider_directive_applies_even_on_the_first_response_and_storage_is_bounded() {
        let state = Availability::default();
        let now = Instant::now();
        let mut error = http(503);
        error.retry_after = Some(Duration::from_secs(90));
        fail(&state, now, error);
        for i in 0..MAX_MODELS * 2 {
            state
                .begin(&format!("other-{i}"), now)
                .unwrap()
                .finish(Some(&mut http(503)), false, now);
        }
        assert_eq!(state.windows(now).len(), MAX_MODELS);
        assert!(state.begin("one", now + COOLDOWN).is_err());
        assert!(state.begin("one", now + Duration::from_secs(90)).is_ok());
    }
}
