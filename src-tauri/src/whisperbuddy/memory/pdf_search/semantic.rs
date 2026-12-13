//! Rank short spans instead of embedding a whole page. Separate clauses
//! can be supported by different documents, in different languages.
use super::{any, encoder, fold, CV, GENERIC, JOB, PREP};

const WIDTH: usize = 64;
const STRIDE: usize = 48;
const MAX_SPANS: usize = 48;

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

fn clauses(text: &str) -> Vec<&str> {
    let mut parts = vec![text];
    // Preserve the whole question alongside the parts so pronouns keep
    // their antecedent. Limit the number of encoder passes per query.
    let mut split = Vec::new();
    for sentence in text.split(['?', ';', '¿']) {
        let mut rest = sentence;
        for sep in [
            ", and ",
            ", y ",
            " and what ",
            " y que ",
            " y como ",
            " and how ",
        ] {
            if let Some((a, b)) = rest.split_once(sep) {
                if a.split_whitespace().count() >= 4 && b.split_whitespace().count() >= 4 {
                    split.push(a);
                    rest = b;
                    break;
                }
            }
        }
        if rest.split_whitespace().count() >= 4 {
            split.push(rest);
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
        let stop = (start + WIDTH).min(words.len());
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
        start += STRIDE;
    }
    parts
}

pub(super) fn rank(query: &str, pages: &[&str], names: &[String]) -> Vec<Match> {
    let mut result = vec![Match::default(); pages.len()];
    let mut all: Vec<_> = pages.iter().enumerate().map(|(i, p)| spans(p, i)).collect();
    // Round-robin allocation keeps one long file from consuming the budget.
    // Sample the whole page when there is not room for every span.
    let mut batch = Vec::new();
    for (i, p) in all.iter_mut().enumerate() {
        let available = MAX_SPANS / pages.len() + usize::from(i < MAX_SPANS % pages.len());
        if p.len() <= available {
            batch.append(p);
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
    let subject = clean
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| {
            t.len() >= 3
                && ![CV, JOB, PREP, GENERIC].iter().any(|set| any(t, set))
                && !any(
                    t,
                    &[
                        "como", "que", "para", "por", "una", "del", "con", "las", "los", "mis",
                        "cual", "the", "and", "for", "from", "does", "can", "how", "what", "with",
                        "that", "which", "this", "our", "would", "compare", "compar", "contrast",
                        "encaj", "match", "fit", "align", "requisit", "requir", "between",
                    ],
                )
        })
        .collect::<Vec<_>>()
        .join(" ");
    if qs.len() < 3 && subject.split_whitespace().count() >= 2 && subject != clean {
        qs.push(&subject);
    }
    let snippets: Vec<_> = batch.iter().map(|s| s.text).collect();
    let Some(matrix) = encoder::scores(&qs, &snippets) else {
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
        let background = ordered[(ordered.len().saturating_sub(3)) / 2];
        let best = ordered[ordered.len() - 1];
        for (span, row) in batch.iter().zip(&matrix) {
            let hit = &mut result[span.page];
            let boost = ((row[col] - background).max(0.0) * 1800.).min(125.) as usize;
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
