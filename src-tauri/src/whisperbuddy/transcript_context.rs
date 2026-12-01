//! Preserve technical spellings already present in the current conversation.

use std::collections::VecDeque;

pub(super) const RECENT_TURNS: u64 = 16;
const MAX_TERMS: usize = 24;
const MAX_TERM_BYTES: usize = 40;
const MAX_OBSERVED_BYTES: usize = 2_048;
const MAX_JOINED_WORDS: usize = 3;
const MIN_APPROXIMATE_LETTERS: usize = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpellingKind {
    Technical,
    Acronym,
    Name,
}

#[derive(Clone)]
struct Spelling {
    key: String,
    form: String,
    kind: SpellingKind,
    repeated: bool,
    last_seen: u64,
    conflict_until: u64,
}

impl Spelling {
    fn trusted(&self, turn: u64) -> bool {
        turn >= self.conflict_until && (self.kind == SpellingKind::Technical || self.repeated)
    }
}

#[derive(Clone, Default)]
pub(super) struct TranscriptContext {
    turn: u64,
    spellings: VecDeque<Spelling>,
}

impl TranscriptContext {
    /// Learn from an independently decoded, accepted final, never from a provisional.
    pub(super) fn observe(&mut self, text: &str) {
        self.observe_spelling(text, false, true);
    }

    pub(super) fn observe_reviewed(&mut self, text: &str) {
        self.observe_spelling(text, true, true);
    }

    /// Old finals carry their text but not the decoder confidence used for names.
    pub(super) fn observe_history(&mut self, text: &str) {
        self.observe_spelling(text, false, false);
    }

    fn observe_spelling(&mut self, text: &str, reviewed: bool, allow_names: bool) {
        self.turn += 1;
        self.spellings
            .retain(|spelling| self.turn - spelling.last_seen < RECENT_TURNS);
        let recent_words =
            words(text).take_while(|(start, word)| start + word.len() <= MAX_OBSERVED_BYTES);
        for (start, word) in recent_words {
            let Some(kind) = distinctive(word).or_else(|| {
                allow_names
                    .then(|| name_inside_sentence(text, start, word))
                    .flatten()
            }) else {
                continue;
            };
            let key = spelling_key(word);
            let previous = self
                .spellings
                .iter()
                .position(|entry| entry.key == key)
                .and_then(|index| self.spellings.remove(index));
            let mut spelling = Spelling {
                key,
                form: word.to_owned(),
                kind,
                repeated: reviewed,
                last_seen: self.turn,
                conflict_until: 0,
            };
            if let Some(previous) = previous {
                spelling.conflict_until = previous.conflict_until;
                if previous.form == spelling.form {
                    spelling.repeated |= previous.repeated || previous.last_seen != self.turn;
                } else {
                    // Wait until the competing spelling would have aged out.
                    spelling.conflict_until = previous.last_seen + RECENT_TURNS;
                }
            }
            self.spellings.push_front(spelling);
            if self.spellings.len() > MAX_TERMS {
                let oldest_name = self
                    .spellings
                    .iter()
                    .rposition(|entry| entry.kind == SpellingKind::Name);
                self.spellings.remove(oldest_name.unwrap_or(MAX_TERMS));
            }
        }
    }

    #[cfg(test)]
    fn terms(&self) -> impl Iterator<Item = &str> {
        self.spellings
            .iter()
            .filter(|entry| entry.trusted(self.turn))
            .map(|entry| entry.form.as_str())
    }

    /// Restore casing or word boundaries only when the recognized letters and digits match.
    #[cfg(test)]
    pub(super) fn restore(&self, text: &str) -> Option<String> {
        self.restore_with_preview(text, None)
    }

    /// An independent provisional match at the same phrase can resolve a small
    /// spelling error in a recent technical name, including in Spanish speech.
    pub(super) fn restore_with_preview(&self, text: &str, preview: Option<&str>) -> Option<String> {
        if self.spellings.is_empty() {
            return None;
        }
        let preview_words = preview.map(|text| words(text).collect::<Vec<_>>());
        let words: Vec<_> = words(text).collect();
        let mut output = String::new();
        let mut written = 0;
        let mut index = 0;
        while index < words.len() {
            let (start, first) = words[index];
            let mut end = start + first.len();
            let mut key = spelling_key(first);
            let mut replacement = self.find(&key, false).map(|form| (index + 1, end, form));
            if replacement.is_none() && key.chars().count() >= MIN_APPROXIMATE_LETTERS {
                if let (Some(preview), Some(preview_words)) = (preview, preview_words.as_deref()) {
                    let mut close = self.spellings.iter().filter(|entry| {
                        entry.kind != SpellingKind::Acronym
                            && entry.trusted(self.turn)
                            && entry.key.chars().count() >= MIN_APPROXIMATE_LETTERS
                            && one_edit_apart(&entry.key, &key)
                            && preview_confirms_slot(
                                preview,
                                preview_words,
                                &entry.key,
                                &words,
                                index,
                            )
                    });
                    if let Some(entry) = close.next().filter(|_| close.next().is_none()) {
                        replacement = Some((index + 1, end, entry.form.as_str()));
                    }
                }
            }
            for (offset, &(next, word)) in words[index + 1..]
                .iter()
                .take(MAX_JOINED_WORDS - 1)
                .enumerate()
            {
                if !spaces_only(&text[end..next]) {
                    break;
                }
                key.push_str(&spelling_key(word));
                if key.len() > MAX_TERM_BYTES {
                    break;
                }
                end = next + word.len();
                if let Some(form) = self.find(&key, true) {
                    replacement = Some((index + offset + 2, end, form));
                }
            }
            if let Some((after, end, form)) = replacement {
                if text[start..end] != *form {
                    output.push_str(&text[written..start]);
                    output.push_str(form);
                    written = end;
                }
                index = after;
            } else {
                index += 1;
            }
        }
        if written == 0 {
            return None;
        }
        output.push_str(&text[written..]);
        Some(output)
    }

    fn find(&self, key: &str, joined: bool) -> Option<&str> {
        self.spellings
            .iter()
            .find(|entry| {
                entry.key == key
                    && entry.kind != SpellingKind::Name
                    && entry.trusted(self.turn)
                    && (!joined || (entry.kind != SpellingKind::Acronym && key.len() >= 5))
            })
            .map(|entry| entry.form.as_str())
    }
}

fn spaces_only(gap: &str) -> bool {
    gap.chars().all(|ch| ch == ' ' || ch == '\t')
}

fn preview_confirms_slot(
    text: &str,
    preview: &[(usize, &str)],
    target: &str,
    final_words: &[(usize, &str)],
    final_index: usize,
) -> bool {
    let neighboring_words_match = |left: Option<&(usize, &str)>, right: Option<&(usize, &str)>| {
        left.zip(right).is_some_and(|((_, left), (_, right))| {
            left.chars().filter(|ch| ch.is_alphabetic()).count() >= 4
                && spelling_key(left) == spelling_key(right)
        })
    };
    for (index, &(start, _)) in preview.iter().enumerate() {
        // A provisional may omit a short lead-in. Distant occurrences do not
        // corroborate the same word in the final utterance.
        if index.abs_diff(final_index) > 2 {
            continue;
        }
        let mut end = start;
        let mut key = String::new();
        for (offset, &(start, word)) in preview[index..].iter().take(MAX_JOINED_WORDS).enumerate() {
            if !spaces_only(&text[end..start]) {
                break;
            }
            key.push_str(&spelling_key(word));
            let after = index + offset + 1;
            if key == target
                && (neighboring_words_match(
                    final_index.checked_sub(1).and_then(|i| final_words.get(i)),
                    index.checked_sub(1).and_then(|i| preview.get(i)),
                ) || neighboring_words_match(
                    final_words.get(final_index + 1),
                    preview.get(after),
                ))
            {
                return true;
            }
            if !target.starts_with(&key) {
                break;
            }
            end = start + word.len();
        }
    }
    false
}

fn one_edit_apart(left: &str, right: &str) -> bool {
    let left: Vec<_> = left.chars().collect();
    let right: Vec<_> = right.chars().collect();
    if left.len().abs_diff(right.len()) > 1 {
        return false;
    }
    let common = left
        .iter()
        .zip(&right)
        .take_while(|(left, right)| left == right)
        .count();
    let left = &left[common..];
    let right = &right[common..];
    match (left, right) {
        ([extra, tail @ ..], shorter) if left.len() > right.len() => {
            extra.is_alphabetic() && tail == shorter
        }
        (shorter, [extra, tail @ ..]) if right.len() > left.len() => {
            extra.is_alphabetic() && tail == shorter
        }
        ([l, left_tail @ ..], [r, right_tail @ ..]) if l.is_alphabetic() && r.is_alphabetic() => {
            left_tail == right_tail
                || (left_tail.first() == Some(r)
                    && right_tail.first() == Some(l)
                    && left_tail[1..] == right_tail[1..])
        }
        _ => false,
    }
}

fn name_inside_sentence(text: &str, start: usize, word: &str) -> Option<SpellingKind> {
    (word.len() <= MAX_TERM_BYTES
        && word.chars().count() >= MIN_APPROXIMATE_LETTERS
        && word.chars().next().is_some_and(char::is_uppercase)
        && word.chars().skip(1).all(char::is_lowercase)
        && text[..start]
            .trim_end()
            .chars()
            .last()
            .is_some_and(char::is_alphanumeric))
    .then_some(SpellingKind::Name)
}

fn distinctive(word: &str) -> Option<SpellingKind> {
    if word.len() > MAX_TERM_BYTES {
        return None;
    }
    let letters = word.chars().filter(|ch| ch.is_alphabetic()).count();
    let has_lowercase = word.chars().any(char::is_lowercase);
    let acronym = (3..=8).contains(&letters)
        && !has_lowercase
        && word
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit());
    let mixed_case = letters >= 3 && has_lowercase && word.chars().skip(1).any(char::is_uppercase);
    let identifier = letters >= 5 && word.contains('_');
    if acronym {
        Some(SpellingKind::Acronym)
    } else {
        (mixed_case || identifier).then_some(SpellingKind::Technical)
    }
}

fn spelling_key(word: &str) -> String {
    word.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let joiner = |ch| matches!(ch, '_' | '.' | '-');
    let mut start = None;
    text.char_indices()
        .chain(std::iter::once((text.len(), ' ')))
        .filter_map(move |(end, ch)| {
            if ch.is_alphanumeric() || joiner(ch) {
                start.get_or_insert(end);
                return None;
            }
            let offset = start.take()?;
            let fragment = &text[offset..end];
            let fragment_start = fragment.trim_start_matches(joiner);
            let word = fragment_start.trim_end_matches(joiner);
            (!word.is_empty()).then_some((offset + fragment.len() - fragment_start.len(), word))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_exact_technical_words_across_languages() {
        let mut context = TranscriptContext::default();
        context.observe("Pensemos en OpenTelemetry, GitHub y el identificador retry_invoice.");
        assert_eq!(
            context.terms().collect::<Vec<_>>(),
            ["retry_invoice", "GitHub", "OpenTelemetry"]
        );
        assert_eq!(
            context
                .restore("We could use Open Telemetry with github, sin tocar retry invoice.")
                .as_deref(),
            Some("We could use OpenTelemetry with GitHub, sin tocar retry_invoice.")
        );
        assert_eq!(
            context.restore("Open, telemetry. Un open\ntelemetry."),
            None
        );
        assert_eq!(context.restore("OpenTelemetry y GitHub."), None);
    }

    #[test]
    fn does_not_learn_ordinary_casing_or_replace_different_words() {
        let mut context = TranscriptContext::default();
        context.observe("Esta vez VekTaro se integra con SQLite.");
        assert_eq!(context.restore("esta vez vector y sequel light"), None);
        assert_eq!(context.restore("—sqlite—"), Some("—SQLite—".into()));
        assert_eq!(context.restore(""), None);
    }

    #[test]
    fn acronyms_need_distinct_turns_and_expire() {
        let mut context = TranscriptContext::default();
        context.observe("La API y la API.");
        assert_eq!(context.restore("the api"), None);
        context.observe("We agreed on the API yesterday.");
        assert_eq!(context.restore("la api"), Some("la API".into()));
        for _ in 0..RECENT_TURNS {
            context.observe("Other topic.");
        }
        assert_eq!(context.restore("la api"), None);
    }

    #[test]
    fn competing_spellings_are_suppressed() {
        let mut context = TranscriptContext::default();
        context.observe("We call it DataHub.");
        assert_eq!(context.restore("data hub"), Some("DataHub".into()));
        context.observe("Next we discussed dataHub.");
        assert_eq!(context.restore("data hub"), None);
        assert_eq!(context.terms().next(), None);
    }

    #[test]
    fn corrects_one_letter_only_with_matching_provisional_and_recent_spelling() {
        let mut context = TranscriptContext::default();
        context.observe("We use OpenTelemetry for metrics.");
        assert_eq!(
            context
                .restore_with_preview(
                    "Podemos usar OpenTelemetri.",
                    Some("Podemos usar Open Telemetry")
                )
                .as_deref(),
            Some("Podemos usar OpenTelemetry.")
        );
        assert_eq!(
            context.restore_with_preview("Opentelemetri", Some("Open Telemetry")),
            None
        );
        assert_eq!(
            context.restore_with_preview("OpenTelemetrix", Some("Open Telemetry")),
            None
        );
        assert_eq!(
            context.restore_with_preview("OpenTelemetri", Some("Open, Telemetry")),
            None
        );
        assert_eq!(context.restore_with_preview("OpenTelemetri", None), None);
        assert_eq!(
            context.restore_with_preview("Podemos usar otra cosa", Some("OpenTelemetry")),
            None
        );
    }

    #[test]
    fn different_supported_near_matches_remain_ambiguous() {
        let mut context = TranscriptContext::default();
        context.observe("Probemos TelemetryPack y TelemetryPock.");
        assert_eq!(
            context.restore_with_preview(
                "Usamos TelemetryPick ahora.",
                Some("Usamos TelemetryPack ahora TelemetryPock ahora"),
            ),
            None
        );
    }

    #[test]
    fn spanish_context_requires_independent_name_evidence_and_an_aligned_preview() {
        let mut context = TranscriptContext::default();
        context.observe("Hoy desplegamos Kubernetes al entorno de pruebas.");
        let preview = "Podemos actualizar Kubernetes mañana";
        let final_text = "Podemos actualizar kuberenetes mañana.";
        assert_eq!(
            context.restore_with_preview(final_text, Some(preview)),
            None
        );
        context.observe("También revisamos Kubernetes en el otro entorno.");
        assert_eq!(
            context
                .restore_with_preview(final_text, Some(preview))
                .as_deref(),
            Some("Podemos actualizar Kubernetes mañana.")
        );
        assert_eq!(
            context.restore_with_preview(final_text, Some("Revisamos Kubernetes ayer")),
            None
        );
        assert_eq!(context.restore_with_preview(
            "Podemos actualizar otras dependencias importantes y finalmente actualizar kuberenetes mañana.",
            Some(preview),
        ), None);
        assert_eq!(context.restore_with_preview(final_text, None), None);
        assert_eq!(context.restore("Actualizar kubernetes mañana."), None);
        assert_eq!(
            context.restore_with_preview("Podemos probar Kubernetes", Some(preview)),
            None
        );
    }

    #[test]
    fn stores_a_reviewed_word_without_requiring_another_live_turn() {
        let mut context = TranscriptContext::default();
        context.observe_reviewed("La migración usa Proxmox desde abril.");
        assert_eq!(
            context
                .restore_with_preview(
                    "Usamos progmox desde abril.",
                    Some("Usamos Proxmox desde abril")
                )
                .as_deref(),
            Some("Usamos Proxmox desde abril.")
        );
        assert_eq!(
            context.restore_with_preview(
                "Usamos proxmox3 desde abril.",
                Some("Usamos Proxmox desde abril")
            ),
            None
        );
    }

    #[test]
    fn unreviewed_old_finals_do_not_train_plain_names_without_confidence() {
        let mut context = TranscriptContext::default();
        context.observe_history("La migración usa Proxmox desde abril.");
        context.observe_history("El destino sigue siendo Proxmox.");
        assert_eq!(
            context.restore_with_preview(
                "Usamos progmox desde abril.",
                Some("Usamos Proxmox desde abril")
            ),
            None
        );
    }

    #[test]
    fn uncertain_plain_words_and_numbers_are_not_rewritten() {
        let mut context = TranscriptContext::default();
        context.observe("Primero resolvemos despliegues y dependencias.");
        context.observe("Despliegues después de la validación.");
        assert_eq!(
            context.restore_with_preview(
                "Primero resolvemos desplieges y dependencias.",
                Some("Primero resolvemos despliegues y dependencias"),
            ),
            None
        );
        assert!(one_edit_apart("kubernetes", "kubernetse"));
        assert!(one_edit_apart("kubernetes", "kuberntes"));
        assert!(!one_edit_apart("server23", "server32"));
        assert!(!one_edit_apart("server2", "server3"));
    }
}
