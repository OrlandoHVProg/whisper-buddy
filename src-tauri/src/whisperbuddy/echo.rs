//! Remote speech that the microphone picks up from the speakers.
//!
//! Without headphones the microphone hears the other participants, and the local model
//! transcribes them a second time as the user. The remote track already holds those
//! words, so a microphone turn that repeats them while they are being said is dropped.

use std::collections::VecDeque;

/// Shorter replies are kept even when they match: «sí» and «vale» are said by both sides.
const MIN_WORDS: usize = 4;
/// Share of the microphone words that must appear, in order, in the remote speech.
const MATCH_PERCENT: usize = 70;
/// Clock difference tolerated between the two tracks, and the delay of the room.
const TOLERANCE_MS: i64 = 1_500;
/// An echo starts while the remote words are still being said. Speech that starts later
/// is the user reading them back, which is worth keeping.
const ECHO_START_MS: i64 = 400;
const KEEP_MS: i64 = 45_000;

struct Heard {
    key: String,
    start_ms: i64,
    end_ms: i64,
    words: Vec<String>,
    complete: bool,
}

#[derive(Default)]
pub(super) struct RemoteSpeech {
    turns: VecDeque<Heard>,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['á', 'à', 'ä'], "a")
        .replace(['é', 'è', 'ë'], "e")
        .replace(['í', 'ì', 'ï'], "i")
        .replace(['ó', 'ò', 'ö'], "o")
        .replace(['ú', 'ù', 'ü'], "u")
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Length of the longest run of words of `spoken` found in `heard` in the same order.
fn shared_in_order(spoken: &[String], heard: &[&String]) -> usize {
    let mut best = vec![0usize; heard.len() + 1];
    for word in spoken {
        let mut diagonal = 0;
        for (index, other) in heard.iter().enumerate() {
            let above = best[index + 1];
            best[index + 1] = if word == *other {
                diagonal + 1
            } else {
                above.max(best[index])
            };
            diagonal = above;
        }
    }
    best[heard.len()]
}

impl RemoteSpeech {
    /// Record a provisional or final caption of the remote track.
    pub(super) fn heard(&mut self, key: &str, start_ms: i64, end_ms: i64, text: &str, complete: bool) {
        let words = words(text);
        match self.turns.iter_mut().find(|turn| turn.key == key) {
            Some(turn) => {
                turn.end_ms = turn.end_ms.max(end_ms);
                turn.complete |= complete;
                if !words.is_empty() {
                    turn.words = words;
                }
            }
            None if !words.is_empty() => self.turns.push_back(Heard {
                key: key.to_owned(),
                start_ms,
                end_ms,
                words,
                complete,
            }),
            None => {}
        }
        while self
            .turns
            .front()
            .is_some_and(|turn| turn.end_ms < end_ms - KEEP_MS)
        {
            self.turns.pop_front();
        }
    }

    fn overlapping(&self, start_ms: i64, end_ms: i64) -> impl Iterator<Item = &Heard> {
        self.turns.iter().filter(move |turn| {
            turn.start_ms - TOLERANCE_MS <= end_ms && start_ms <= turn.end_ms + TOLERANCE_MS
        })
    }

    /// Whether the remote side is still saying something during this interval, so its
    /// final caption may bring words that a provisional one lacks.
    pub(super) fn unfinished(&self, start_ms: i64, end_ms: i64) -> bool {
        self.overlapping(start_ms, end_ms).any(|turn| !turn.complete)
    }

    /// Whether microphone speech in this interval repeats what the remote track said.
    pub(super) fn echoes(&self, start_ms: i64, end_ms: i64, text: &str) -> bool {
        let spoken = words(text);
        if spoken.len() < MIN_WORDS {
            return false;
        }
        let heard: Vec<&String> = self
            .overlapping(start_ms, end_ms)
            .filter(|turn| start_ms <= turn.end_ms + ECHO_START_MS)
            .flat_map(|turn| &turn.words)
            .collect();
        shared_in_order(&spoken, &heard) * 100 >= spoken.len() * MATCH_PERCENT
    }
}

#[cfg(test)]
mod tests {
    use super::RemoteSpeech;

    #[test]
    fn drops_only_microphone_speech_that_repeats_the_remote_track_while_it_is_said() {
        let mut remote = RemoteSpeech::default();
        remote.heard("r0:ort_0", 10_000, 11_500, "¿Cuánto cuesta el plan", false);
        assert!(remote.unfinished(10_100, 13_000));
        // The final caption replaces the provisional one under the same key.
        remote.heard("r0:ort_0", 10_000, 13_000, "¿Cuánto cuesta el plan empresarial al mes?", true);
        assert!(!remote.unfinished(10_100, 13_000));

        // The room adds a delay and the model mishears a word of the echo.
        assert!(remote.echoes(10_300, 13_200, "cuanto cuesta el plan empresarial al mez"));
        // The user answers with other words while the remote side is still audible.
        assert!(!remote.echoes(12_500, 15_000, "El plan empresarial cuesta cuarenta dólares"));
        // A short reply is never dropped, even if both said it.
        assert!(!remote.echoes(10_300, 11_000, "el plan empresarial"));
        // Reading the words back once the remote side stopped is the user's own speech.
        assert!(!remote.echoes(13_600, 16_000, "cuánto cuesta el plan empresarial al mes"));
        // The same sentence said by the user later is their own speech.
        assert!(!remote.echoes(20_000, 23_000, "¿Cuánto cuesta el plan empresarial al mes?"));
        // Word order matters: shared vocabulary alone is not an echo.
        assert!(!remote.echoes(10_300, 13_200, "al mes el plan cuesta cuánto"));

        remote.heard("r0:ort_1", 60_000, 62_000, "Otra frase mucho más tarde", true);
        assert!(!remote.echoes(10_300, 13_200, "cuanto cuesta el plan empresarial al mes"));
    }
}
