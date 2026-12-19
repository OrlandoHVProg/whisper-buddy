//! Rank short spans instead of embedding a whole page. Separate clauses
//! can be supported by different documents, in different languages.
use super::{encoder, fold};

const WIDTH: usize = 64;
const STRIDE: usize = 48;
const MAX_SPANS: usize = 48;
pub(super) const GENERIC_PAGES: [&str; 2] = [
    "General information about the document.",
    "Información general sobre el documento.",
];

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Match {
    pub center: usize,
    pub boost: usize,
    pub clauses: u8,
}

struct Span<'a> {
    page: usize,
    center: usize,
    text: &'a str,
}

// Keep one balanced split, preserving the interrogative on either side.
// A conjunction in a short list of sources or in an introductory phrase
// does not express a second question.
pub(super) fn coordinated(text: &str) -> Option<(&str, &str)> {
    [" and ", " y "]
        .into_iter()
        .flat_map(|sep| {
            text.match_indices(sep)
                .map(|(i, _)| (&text[..i], &text[i + sep.len()..]))
        })
        .filter_map(|(left, right)| {
            let a = left.rsplit_once(',').map_or(left, |(_, tail)| {
                if tail.trim().is_empty() {
                    left
                } else {
                    tail
                }
            });
            let b = right.split_once(',').map_or(right, |(head, _)| head);
            let len = a
                .split_whitespace()
                .count()
                .min(b.split_whitespace().count());
            let repeated = matches!(
                right.split_whitespace().next(),
                Some(
                    "what"
                        | "which"
                        | "how"
                        | "where"
                        | "when"
                        | "who"
                        | "que"
                        | "como"
                        | "cual"
                        | "cuanto"
                        | "cuanta"
                        | "cuantos"
                        | "cuantas"
                        | "donde"
                        | "quien"
                        | "cuando"
                )
            );
            (len >= 4 || (repeated && len >= 2)).then_some((len, left, right))
        })
        .max_by_key(|x| x.0)
        .map(|(_, a, b)| (a, b))
}

fn clauses(text: &str) -> Vec<&str> {
    let mut parts = vec![text];
    // Preserve the whole question alongside the parts so pronouns keep
    // their antecedent. Limit the number of encoder passes per query.
    let mut split = Vec::new();
    for sentence in text.split(['?', ';', '¿']) {
        if let Some((a, b)) = coordinated(sentence) {
            split.extend([a, b]);
        } else if sentence.split_whitespace().count() >= 4 {
            split.push(sentence);
        }
    }
    if split.len() >= 2 {
        parts.push(split[0]);
        parts.push(split[split.len() - 1]);
    }
    parts
}

fn spans(text: &str, page: usize) -> Vec<Span<'_>> {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut parts = Vec::new();
    let mut start = 0;
    while start < words.len() {
        let limit = (start + WIDTH).min(words.len());
        // Align the end with an actual sentence to avoid mixing two
        // unrelated requirements. Keep overlap for OCR without punctuation.
        let stop = if limit == words.len() {
            limit
        } else {
            (start + STRIDE..limit)
                .rev()
                .find(|&j| words[j].ends_with(['.', '!', '?']))
                .map_or(limit, |j| j + 1)
        };
        let offset = |i: usize| {
            words
                .get(i)
                .map_or(text.len(), |s| s.as_ptr() as usize - text.as_ptr() as usize)
        };
        parts.push(Span {
            page,
            center: (start + stop) / 2,
            text: text[offset(start)..offset(stop)].trim(),
        });
        if stop == words.len() {
            break;
        }
        start = stop - (WIDTH - STRIDE);
    }
    parts
}

// Round-robin allocation keeps one long file from consuming the budget.
// Sample the whole page when there is not room for every span.
fn sample<'a>(pages: &[&'a str]) -> Vec<Span<'a>> {
    let mut batch = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let mut p = spans(page, i);
        let available = MAX_SPANS / pages.len() + usize::from(i < MAX_SPANS % pages.len());
        if p.len() <= available {
            batch.append(&mut p);
        } else {
            for j in 0..available {
                let idx = j * (p.len() - 1) / (available - 1).max(1);
                batch.push(Span {
                    page: i,
                    center: p[idx].center,
                    text: p[idx].text,
                });
            }
        }
    }
    batch
}

/// The closest span of each page and its similarity, closest page first.
pub(super) fn nearest(query: &str, pages: &[&str]) -> Option<Vec<(usize, usize, f32)>> {
    let batch = sample(pages);
    let snippets: Vec<_> = batch.iter().map(|span| span.text).collect();
    let scores = encoder::scores(&[query], &snippets)?;
    let mut best: Vec<(usize, usize, f32)> = Vec::new();
    for (span, row) in batch.iter().zip(scores) {
        match best.iter_mut().find(|(page, ..)| *page == span.page) {
            Some(hit) if hit.2 >= row[0] => {}
            Some(hit) => *hit = (span.page, span.center, row[0]),
            None => best.push((span.page, span.center, row[0])),
        }
    }
    best.sort_by(|a, b| b.2.total_cmp(&a.2));
    Some(best)
}

pub(super) fn rank(
    cache: &mut encoder::QueryVectors,
    query: &str,
    pages: &[&str],
    names: &[String],
    topic: &str,
    groups: &[Option<&str>],
) -> Vec<Match> {
    let mut result = vec![Match::default(); pages.len()];
    let batch = sample(pages);
    let raw = fold(query);
    let mut clean = raw.clone();
    for name in names {
        clean = clean.replace(name, " ");
    }
    let mut qs = clauses(&raw);
    if clean != raw && clean.split_whitespace().count() >= 5 && qs.len() == 1 {
        qs.push(&clean);
    }
    // A translated CV may have no exact matches and no explicit reference
    // to the job. Score the topic separately from the wording of the request.
    if !topic.is_empty() && topic != clean {
        qs.push(topic);
    }
    let mut snippets: Vec<_> = batch.iter().map(|s| s.text).collect();
    // A single short page has no comparison group. Score against
    // generic descriptions in both supported languages. These are
    // baseline vectors only, never returned as candidate passages.
    let isolated = snippets.len() == 1;
    if isolated {
        snippets.extend(GENERIC_PAGES);
    }
    let Some(matrix) = cache.scores(&qs, &snippets) else {
        return result;
    };
    // Relative contrast is more stable than a fixed cosine cutoff across
    // unrelated subjects. The semantic score never proves an attribute.
    for col in 0..qs.len() {
        let mut ordered: Vec<_> = matrix.iter().map(|row| row[col]).collect();
        ordered.sort_by(f32::total_cmp);
        // With two or three spans the median excludes one side of a
        // comparison by construction. Estimate background from the low
        // end for small inputs and approach the median on larger batches.
        let background = if isolated {
            matrix[1][col].max(matrix[2][col])
        } else {
            ordered[(ordered.len().saturating_sub(3)) / 2]
        };
        let best = ordered[ordered.len() - 1];
        // Some languages score lower for the same topic. Compare spans
        // within an explicitly requested document as well. A small lift
        // is enough to rescue a translation, never to prove a fact.
        let mut local = std::collections::HashMap::<&str, Vec<f32>>::new();
        for (span, row) in batch.iter().zip(&matrix) {
            if let Some(id) = groups[span.page] {
                local.entry(id).or_default().push(row[col]);
            }
        }
        for scores in local.values_mut() {
            scores.sort_by(f32::total_cmp);
        }
        for (span, row) in batch.iter().zip(&matrix) {
            let hit = &mut result[span.page];
            let global = ((row[col] - background).max(0.0) * 1800.).min(125.) as usize;
            let contrast = groups[span.page]
                .and_then(|id| local.get(id))
                .map_or(0, |scores| {
                    let delta = row[col] - scores[(scores.len() - 1) / 2];
                    if delta > 0.008 && row[col] >= best - 0.09 {
                        (delta * 1450.).min(66.) as usize
                    } else if row[col] == scores[scores.len() - 1]
                        && row[col] >= background - 0.035
                        && (scores.len() == 1 || delta > 0.0)
                    {
                        // Give the best passage of a specifically requested
                        // source a chance, including one-span attachments.
                        // A weak translation must never override a hard fact.
                        1
                    } else {
                        0
                    }
                });
            let boost = global.max(contrast);
            let boost = if qs[col] == topic {
                boost * 5 / 4
            } else {
                boost
            };
            if boost > hit.boost {
                hit.center = span.center;
                hit.boost = boost;
            }
            if row[col] >= best - 0.012 && boost >= 25 {
                hit.clauses |= 1 << col;
            }
        }
    }
    result
}

// Compare a proposed translation with unrelated text and with the
// *rest of the same passage*. A set of pages about one employer can
// have almost identical full-query scores. The missing attribute
// should not gain support just because the employer matches.
pub(super) fn sentence_support(
    cache: &mut encoder::QueryVectors,
    topic: &str,
    passage: &str,
) -> bool {
    if topic.trim().is_empty() {
        return false;
    }
    let mut parts = GENERIC_PAGES.to_vec();
    parts.extend(
        super::facts::clauses(passage)
            .map(str::trim)
            .filter(|s| s.split_whitespace().count() >= 3)
            .take(8),
    );
    if parts.len() == GENERIC_PAGES.len() {
        return false;
    }
    let Some(scores) = cache.scores(&[topic], &parts) else {
        return false;
    };
    let background = scores[0][0].max(scores[1][0]);
    let mut hits = scores[2..].iter().map(|row| row[0]).collect::<Vec<_>>();
    hits.sort_by(f32::total_cmp);
    let best = hits[hits.len() - 1];
    best > background + 0.035 && (hits.len() == 1 || best > hits[(hits.len() - 1) / 2] + 0.012)
}

// A question may have no literal overlap with a translated source.
// Require the whole question and the requested topic to agree on a
// specific sentence. Generic text and the rest of the passage supply
// two baselines, so an employer name alone cannot rescue a page.
pub(super) fn joint_support(
    cache: &mut encoder::QueryVectors,
    query: &str,
    topic: &str,
    passage: &str,
) -> bool {
    if topic.trim().is_empty() || topic == query {
        return false;
    }
    let mut parts = GENERIC_PAGES.to_vec();
    parts.extend(
        super::facts::clauses(passage)
            .map(str::trim)
            .filter(|s| s.split_whitespace().count() >= 4)
            .take(10),
    );
    if parts.len() == GENERIC_PAGES.len() {
        return false;
    }
    let Some(rows) = cache.scores(&[query, topic], &parts) else {
        return false;
    };
    let floor = thresholds(&rows, [0.045; 2], [0.012; 2]);
    rows[GENERIC_PAGES.len()..]
        .iter()
        .any(|r| r[0] > floor[0] && r[1] > floor[1])
}

// Contrast both the question and its object with generic text and with the
// lower median of this passage. The second check rejects repeated headings.
fn thresholds(rows: &[Vec<f32>], generic: [f32; 2], local: [f32; 2]) -> [f32; 2] {
    std::array::from_fn(|col| {
        let mut values: Vec<_> = rows[GENERIC_PAGES.len()..].iter().map(|r| r[col]).collect();
        let base = rows[0][col].max(rows[1][col]) + generic[col];
        if values.len() < 2 {
            return base;
        }
        values.sort_by(f32::total_cmp);
        base.max(values[(values.len() - 1) / 2] + local[col])
    })
}

// PDFKit can wrap one sentence across several lines. Compare the original
// clauses without splitting at line breaks, decimal points or e-mail dots.
// Unanchored translations require agreement on the same clause, including
// a verified value there when one is requested.
pub(super) fn corroborates(
    cache: &mut encoder::QueryVectors,
    query: &str,
    q: &super::Question,
    passage: &str,
    names: u32,
) -> bool {
    let topic = q.intent.attribute.as_deref().unwrap_or(&q.intent.topic);
    if topic.trim().is_empty() || topic == query {
        return false;
    }
    let mut parts = GENERIC_PAGES.to_vec();
    parts.extend(
        super::facts::clauses(passage)
            .map(str::trim)
            .filter(|s| s.split_whitespace().count() >= 3)
            .take(10),
    );
    if parts.len() == GENERIC_PAGES.len() {
        return false;
    }
    let Some(rows) = cache.scores(&[query, topic], &parts) else {
        return false;
    };
    // On the bundled multilingual E5 model translated subjects are less
    // similar than exact labels. A concrete attribute still needs a margin.
    let margin = if q.intent.attribute.is_some() {
        [0.025; 2]
    } else {
        [0.0; 2]
    };
    let floor = thresholds(&rows, margin, [0.025, 0.010]);
    parts
        .iter()
        .zip(&rows)
        .skip(GENERIC_PAGES.len())
        .any(|(s, r)| r[0] > floor[0].max(0.79) && r[1] > floor[1] && q.grounded_value(s, names))
}

// A question that explicitly connects two documents may name its topic
// in neither document's wording. Check the actual excerpts, never the
// untrimmed pages. Do not use this fallback to validate a requested value.
pub(super) fn translated_topic(topic: &str, excerpts: &[(&str, &str)]) -> bool {
    if topic.is_empty() || excerpts.len() < 2 {
        return false;
    }
    let mut snippets = GENERIC_PAGES.to_vec();
    snippets.extend(excerpts.iter().map(|(_, text)| *text));
    let Some(scores) = encoder::scores(&[topic], &snippets) else {
        return false;
    };
    let background = scores[0][0].max(scores[1][0]);
    let mut matched = scores[2..]
        .iter()
        .zip(excerpts)
        .filter_map(|(row, (doc, _))| (row[0] > background + 0.035).then_some(doc));
    let Some(first) = matched.next() else {
        return false;
    };
    matched.any(|doc| doc != first)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires staged E5 assets and ONNX Runtime"]
    fn interview_requires_the_topic_and_action_in_a_translated_sentence() {
        let page = "El equipo instaló un sistema de riego automático en los jardines. Durante la reunión se presentó la agenda del día siguiente.";
        assert!(super::joint_support(
            &mut Default::default(),
            "How were the gardens watered?",
            "garden irrigation",
            page
        ));
        assert!(!super::joint_support(
            &mut Default::default(),
            "Which insurance did the gardening team have?",
            "health insurance",
            page
        ));
    }

    #[test]
    #[ignore = "requires staged E5 assets and ONNX Runtime"]
    fn interview_encoder_checks_the_actual_translated_subject() {
        use super::translated_topic;
        let sources = [
            (
                "posting",
                "La oferta exige hacer un pronóstico del tiempo para la lluvia de mañana.",
            ),
            (
                "cv",
                "Predicción meteorológica de lluvias intensas en el norte.",
            ),
        ];
        assert!(super::sentence_support(
            &mut Default::default(),
            "rainfall forecasting",
            sources[0].1
        ));
        assert!(!super::sentence_support(
            &mut Default::default(),
            "vacation allowance",
            sources[0].1
        ));
        assert!(translated_topic("rainfall forecasting", &sources));
        assert!(!translated_topic("vacation allowance", &sources));
        assert!(!translated_topic("rainfall forecasting", &sources[..1]));
        assert!(!translated_topic(
            "rainfall forecasting",
            &[sources[0], sources[0]]
        ));
    }

    #[test]
    fn interview_retrieval_checks_the_same_clause_and_keeps_wrapped_values() {
        let s = "We spent 1.25 hours\non layout. Contact a.b@example.org.\nNo fees.";
        assert_eq!(
            super::super::facts::clauses(s).collect::<Vec<_>>(),
            [
                "We spent 1.25 hours\non layout",
                "Contact a.b@example.org",
                "No fees."
            ]
        );
        // Each column has a winner, but they point at different statements.
        let rows = vec![
            vec![0.7, 0.7],
            vec![0.7, 0.7],
            vec![0.9, 0.7],
            vec![0.7, 0.9],
        ];
        let floor = super::thresholds(&rows, [0.025; 2], [0.02; 2]);
        assert!(!rows[2..].iter().any(|r| r[0] > floor[0] && r[1] > floor[1]));
    }

    #[test]
    #[ignore = "requires staged E5 assets and ONNX Runtime"]
    fn interview_retrieval_only_credits_the_supported_translation() {
        let page = "El equipo instaló un sistema de riego automático\nen los jardines. Durante la reunión se presentó la agenda del día siguiente.";
        let mut cache = Default::default();
        for (raw, expected) in [
            ("How were the gardens watered?", true),
            ("What health insurance covered the garden workers?", false),
        ] {
            let question = super::super::Question::new(raw);
            assert!(question.opposite_language(page));
            assert_eq!(
                super::corroborates(&mut cache, raw, &question, page, 0),
                expected,
                "{raw}"
            );
        }
    }
}
