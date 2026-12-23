//! A free Gemini key accepts a number of tokens and of requests a minute, and a question with long
//! documents can take a third of the tokens. Share the minute, so that the next questions also fit.
use super::memory::{FEWEST_CHARS, MOST_CHARS};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MINUTE: Duration = Duration::from_secs(60);
/// 250,000 tokens. The requests of an interview have between 3.7 and 4.2 characters in each.
const CHARS: usize = 850_000;
/// 15 requests. The last three are for one more question with its retries.
const REQUESTS: usize = 12;

#[derive(Debug, Default)]
pub(super) struct Minute(Mutex<VecDeque<(Instant, usize)>>);

/// Google counts each model apart.
#[derive(Default)]
pub(super) struct Minutes(Mutex<HashMap<String, Arc<Minute>>>);

impl Minutes {
    pub(super) fn of(&self, model: &str) -> Arc<Minute> {
        let mut minutes = self.0.lock().unwrap_or_else(|error| error.into_inner());
        minutes.entry(model.to_owned()).or_default().clone()
    }
}

fn left(sent: &VecDeque<(Instant, usize)>) -> usize {
    if sent.len() < REQUESTS { CHARS.saturating_sub(sent.iter().map(|(_, chars)| chars).sum()) } else { 0 }
}

impl Minute {
    fn sent(&self, now: Instant) -> MutexGuard<'_, VecDeque<(Instant, usize)>> {
        let mut sent = self.0.lock().unwrap_or_else(|error| error.into_inner());
        sent.retain(|(at, _)| now.saturating_duration_since(*at) < MINUTE);
        sent
    }

    pub(super) fn spend(&self, chars: usize, now: Instant) {
        self.sent(now).push_back((now, chars));
    }

    /// Spend them only if they fit.
    pub(super) fn take(&self, chars: usize, now: Instant) -> bool {
        let mut sent = self.sent(now);
        let fits = left(&sent) >= chars;
        if fits {
            sent.push_back((now, chars));
        }
        fits
    }

    pub(super) fn left(&self, now: Instant) -> usize {
        left(&self.sent(now))
    }

    /// Characters of documents for one question: at most half of what is left.
    pub(super) fn for_documents(&self, now: Instant) -> usize {
        (self.left(now) / 2).clamp(FEWEST_CHARS, MOST_CHARS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_leaves_room_for_the_next_ones() {
        let (minute, start) = (Minute::default(), Instant::now());
        let mut sent = Vec::new();
        for _ in 0..5 {
            let room = minute.for_documents(start);
            minute.spend(room, start);
            sent.push(room);
        }
        assert_eq!(sent, [300_000, 275_000, 137_500, 68_750, FEWEST_CHARS]);
        assert!(sent.iter().sum::<usize>() <= CHARS);
        assert_eq!(minute.for_documents(start + Duration::from_secs(59)), FEWEST_CHARS);
        assert_eq!((minute.for_documents(start + MINUTE), minute.left(start + MINUTE)), (MOST_CHARS, CHARS));
        assert!(minute.take(CHARS - 5, start + MINUTE) && !minute.take(6, start + MINUTE) && minute.take(5, start + MINUTE));
        // Small requests also count.
        let minute = Minute::default();
        assert_eq!((0..20).filter(|_| minute.take(10, start)).count(), REQUESTS);
        assert_eq!((minute.left(start), minute.left(start + MINUTE)), (0, CHARS));
    }

    #[test]
    fn a_long_reading_with_one_model_takes_nothing_from_the_others() {
        let (minutes, start) = (Minutes::default(), Instant::now());
        minutes.of("reader").spend(CHARS, start);
        assert_eq!((minutes.of("reader").left(start), minutes.of("answers").left(start)), (0, CHARS));
    }
}
