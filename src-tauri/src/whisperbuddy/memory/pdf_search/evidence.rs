//! Compare candidate statements against other pages written in the same
//! language. A page in the question's language otherwise has a large head
//! start over a translation, even when it only mentions the subject.
use super::{encoder::QueryVectors, facts, lookup, Question};

#[derive(Default, Clone, Copy)]
pub(super) struct Evidence {
    pub strong: bool,
    pub measured: bool,
    pub focus: bool,
    pub independent: bool,
    pub distinctive: bool,
    pub specific: bool,
    pub boost: usize,
    pub mismatch: bool,
    pub statement: Option<(usize, usize)>,
    pub unrelated: bool,
}

#[derive(Clone, Copy)]
struct Peak {
    similarity: f32,
    topic: f32,
    focus: f32,
    // The full question versus the same question with the requested
    // property removed. An exact repeated title contributes to both.
    residual: f32,
    independent: f32,
    eligible: bool,
    distance: Option<f32>,
    statement: (usize, usize),
    language: i32,
}

// PDFKit and OCR disagree on line breaks. Ignore a short banner
// when ranking prose, preserving the original offsets for the quote.
fn prose(text: &str) -> &str {
    let mut body = text;
    for _ in 0..2 {
        let Some((line, rest)) = body.split_once('\n') else {
            break;
        };
        let words = line.split_whitespace().count();
        let folio = words <= 12
            && line
                .split_whitespace()
                .last()
                .is_some_and(|s| s.parse::<u16>().is_ok_and(|n| n < 1000))
            && line
                .split_whitespace()
                .filter(|w| w.len() >= 2 && w.chars().all(char::is_uppercase))
                .count()
                >= 1;
        if words > 6 && !folio
            || line.ends_with(['.', '!', '?', ':'])
            || rest.split_whitespace().take(16).count() < 16
        {
            break;
        }
        let heading = folio
            || line
                .chars()
                .filter(|c| c.is_alphabetic())
                .all(|c| c.is_uppercase())
            || words <= 4
                && !line.chars().any(|c| c.is_ascii_digit())
                && line
                    .split_whitespace()
                    .next()
                    .is_some_and(|s| s.starts_with(char::is_uppercase));
        if !heading {
            break;
        }
        body = rest;
    }
    body
}

pub(super) fn evaluate(
    cache: &mut QueryVectors,
    query: &str,
    q: &Question,
    pages: &[&str],
) -> Vec<Evidence> {
    const MAX_CLAUSES: usize = 96;
    let mut result = vec![Evidence::default(); pages.len()];
    if pages.is_empty()
        || q.intent.topic.is_empty() && (q.multi || q.intent.predicates.is_empty())
        || q.intent.literal
        || q.intent.person.is_some()
    {
        return result;
    }
    let mut clauses = super::semantic::GENERIC_PAGES.to_vec();
    let mut groups = Vec::new();
    for page in pages {
        let start = clauses.len();
        clauses.extend(
            facts::clauses(prose(page))
                .map(str::trim)
                .filter(|s| s.split_whitespace().count() >= 3)
                .take((MAX_CLAUSES / pages.len()).min(12)),
        );
        groups.push(start..clauses.len());
    }
    let topic = if q.intent.topic.is_empty() {
        q.intent.predicates.as_str()
    } else {
        q.intent.topic.as_str()
    };
    let focus = q.intent.attribute.as_deref().unwrap_or(topic);
    // A project name repeated verbatim can dominate the query score.
    // Ask the encoder to also rank the request without proper names.
    let clean = query
        .split_whitespace()
        .filter(|w| {
            !q.intent
                .subjects
                .contains(&super::fold(lookup::subject_token(w)))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let background = if q.intent.selection && !q.facts.constrained() && !q.multi {
        let terms = q.coverage(focus);
        let stripped = query
            .split_whitespace()
            .filter(|w| {
                let token = super::fold(lookup::subject_token(w));
                q.coverage(w) & terms == 0 && !focus.split_whitespace().any(|k| k == token)
            })
            .collect::<Vec<_>>()
            .join(" ");
        if stripped.split_whitespace().count() >= 3 {
            stripped
        } else {
            query.to_owned()
        }
    } else {
        query.to_owned()
    };
    let Some(rows) = cache.scores(&[query, topic, focus, &clean, &background], &clauses) else {
        return result;
    };
    let mut peaks = Vec::new();
    for (page, group) in pages.iter().zip(groups) {
        let numeric = q.facts.ordinary_measure() || q.facts.calendar() || q.facts.scalar();
        // Compare both forms before picking the statement. A repeated
        // heading can otherwise win before we even look for the value.
        let relevance = |i: usize| {
            if numeric {
                0.4 * rows[i][0] + 0.6 * rows[i][3]
            } else {
                rows[i][0]
            }
        };
        let mut ordered = group.collect::<Vec<_>>();
        ordered.sort_by(|&a, &b| relevance(b).total_cmp(&relevance(a)));
        let Some(&raw) = ordered.first() else {
            peaks.push(None);
            continue;
        };
        let mut supported = ordered
            .iter()
            .copied()
            .find(|&i| q.facts.supports(clauses[i]));
        if numeric && supported.is_none() && q.facts.ordinary_measure() && q.opposite_language(page)
        {
            supported = ordered.iter().take(3).copied().find(|&i| {
                relevance(i) >= relevance(raw) - 0.035
                    && q.facts.translated_count(clauses[i], cache)
            });
        }
        let distance = supported
            .filter(|_| q.facts.constrained())
            .map(|i| relevance(raw) - relevance(i));
        let index = supported
            .filter(|&i| {
                let gap = relevance(raw) - relevance(i);
                gap <= 0.012 && (rows[i][1] >= rows[raw][1] - 0.01 || rows[i][3] >= rows[raw][3])
                    || !q.multi
                        && q.facts.requires_field()
                        && gap <= 0.035
                        && rows[i][3] >= rows[raw][3] - 0.015
                    || numeric && gap <= 0.05 && rows[i][1] >= rows[raw][1] - 0.035
            })
            .unwrap_or(raw);
        let row = &rows[index];
        let start = clauses[index].as_ptr() as usize - page.as_ptr() as usize;
        let eligible = supported == Some(index);
        peaks.push(Some(Peak {
            statement: (start, start + clauses[index].len()),
            language: lookup::language(page),
            similarity: row[0],
            topic: row[1],
            focus: row[2],
            residual: row[0] - row[4],
            independent: row[3],
            eligible,
            distance,
        }));
    }
    for (peak, signal) in peaks.iter().zip(&mut result) {
        let Some(peak) = peak else {
            continue;
        };
        if peak.language == 0 {
            continue;
        }
        let mut peers: Vec<_> = peaks
            .iter()
            .flatten()
            .filter(|p| p.language == peak.language)
            .collect();
        signal.statement = Some(peak.statement);
        // Use the other pages as controls. A focus word that merely
        // changes the scores of every page equally supplies no evidence.
        peers.sort_by(|a, b| a.residual.total_cmp(&b.residual));
        signal.specific = peak.residual - peers[(peers.len() - 1) / 2].residual >= 0.005
            && peak.residual >= peers.last().unwrap().residual - 0.004;
        let isolated = peers.len() == 1;
        let center = (peers.len() - 1) / 2;
        peers.sort_by(|a, b| a.independent.total_cmp(&b.independent));
        let cleaned = peak.independent - peers[center].independent;
        signal.independent =
            cleaned >= 0.012 && peak.independent >= peers.last().unwrap().independent - 0.007;
        peers.sort_by(|a, b| a.focus.total_cmp(&b.focus));
        let focus_gain = peak.focus - peers[center].focus;
        let focus_base = peak.focus - rows[0][2].max(rows[1][2]);
        peers.sort_by(|a, b| a.topic.total_cmp(&b.topic));
        let topic_gain = peak.topic
            - if isolated {
                rows[0][1].max(rows[1][1])
            } else {
                peers[center].topic
            };
        peers.sort_by(|a, b| a.similarity.total_cmp(&b.similarity));
        let gain = peak.similarity
            - if isolated {
                rows[0][0].max(rows[1][0])
            } else {
                peers[center].similarity
            };
        let best = peers.last().unwrap().similarity;
        signal.distinctive = focus_base >= 0.024 || focus_gain >= 0.012;
        signal.boost = (gain.max(0.) * 1200.).min(65.) as usize;
        signal.unrelated = !isolated
            && (peak.distance.is_some_and(|d| d > 0.012)
                || gain < 0.005 && topic_gain <= 0.005 && peak.similarity < best);
        signal.mismatch = !isolated
            && (peak.distance.is_some_and(|d| d > 0.018)
                || peak.similarity < best - 0.045 && gain <= 0.);
        let relevant = peak.similarity >= best - 0.012
            && gain >= 0.007
            && peak.similarity >= 0.765
            && (topic_gain >= 0.0 || gain >= 0.014);
        // A repeated subject can be very relevant even when it lacks
        // the specific property the user asked for.
        signal.focus = focus_base >= 0.02
            || !isolated && focus_gain >= 0.006
            || gain >= 0.033 && topic_gain >= 0.012;

        let clear_topic = q.intent.narrative
            && !q.facts.constrained()
            && gain >= 0.016
            && peak.similarity >= best - 0.017;
        let alternative = (q.intent.narrative || q.facts.quantitative())
            && signal.independent
            && gain >= 0.005
            && peak.similarity >= best - 0.025;
        signal.measured = peak.eligible
            && !isolated
            && (q.facts.ordinary_measure() || q.facts.calendar() || q.facts.scalar())
            && peak.similarity >= 0.76
            && (gain >= 0.012 && (topic_gain >= 0. || gain >= 0.025) || signal.independent);
        let measured = (q.facts.ordinary_measure() || q.facts.calendar())
            && peak.similarity >= best - 0.017
            && (gain >= 0.012 || topic_gain >= 0.015 && gain >= 0.);
        signal.strong = peak.eligible
            && (relevant || clear_topic || alternative || measured)
            && (!isolated || gain > 0.04 && topic_gain > 0.025);
    }
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn interview_wraps_preserve_the_original_quote() {
        let quote="La lámpara funcionó durante cinco horas en el taller. Al terminar el turno anoté el resultado y lo entregué al responsable del proyecto.";
        let text = format!("Informe\n{quote}");
        assert_eq!(super::prose(&text), quote);
        let short = "Aforo:\n24 plazas.";
        assert_eq!(super::prose(short), short);
    }
}
