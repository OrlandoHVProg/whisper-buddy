//! Rank interview evidence at passage level. Document type is only a ranking
//! hint; identity, permission and physical page always come from SQLite.
use super::{
    context_query, db_error, fold, term_matches, ContextQuery, Meeting, Result, Source, SourceKind,
    TOPIC_WEIGHT,
};
use rusqlite::{params, Transaction};

const PAGE_LIMIT: usize = 3;
const WINDOW: usize = 112;
const MAX_CHARS: usize = 760;

mod terms;
use terms::{CONCEPTS, CV, GENERIC, JOB, PREP};

fn any(text: &str, terms: &[&str]) -> bool {
    text.split(|c: char| !c.is_alphanumeric()).any(|w| {
        terms.iter().any(|t| {
            if *t == "star" {
                w == "star"
            } else {
                term_matches(w, t)
            }
        })
    })
}

struct Question {
    terms: ContextQuery,
    roles: Vec<&'static [&'static str]>,
    compare: bool,
    scheduled: bool,
    required: Vec<&'static [&'static str]>,
}

impl Question {
    fn new(raw: &str) -> Self {
        let q = fold(raw);
        let mut roles = Vec::new();
        for kind in [CV, PREP, JOB] {
            if any(&q, kind) {
                roles.push(kind);
            }
        }
        // A comparison can ask about "my work" versus a requirement
        // without using the word "resume".
        if roles.contains(&JOB)
            && !roles.contains(&CV)
            && any(
                &q,
                &[
                    "my",
                    "i",
                    "mis",
                    "mi",
                    "use",
                    "utilice",
                    "hice",
                    "tengo",
                    "trabaje",
                    "experien",
                    "trayector",
                    "cumpl",
                    "built",
                    "worked",
                ],
            )
        {
            roles.push(CV);
        }
        let compare = roles.len() > 1
            || any(
                &q,
                &[
                    "compar", "contrast", "diferenc", "differ", "frente", "versus", "both",
                    "ambos", "coincid", "match", "fit", "encaj", "brecha", "gap",
                ],
            );
        // Preserve the tail of long spoken questions. These often end
        // with the project or skill the interviewer actually asks about.
        let words: Vec<_> = raw.split_whitespace().collect();
        let mut terms = if words.len() > 32 {
            context_query(&format!(
                "{} {}",
                words[..12].join(" "),
                words[words.len() - 20..].join(" ")
            ))
        } else {
            context_query(raw)
        };
        // Keep exact search terms as well as the existing bilingual family.
        // Match a family once regardless of how often the question repeats it.
        let mut strong = Vec::new();
        for (mut alternatives, _) in terms.terms.clone() {
            if alternatives
                .iter()
                .any(|w| [CV, PREP, JOB, GENERIC].iter().any(|set| any(w, set)))
            {
                continue;
            }
            if let Some(group) = CONCEPTS.iter().find(|g| {
                alternatives.iter().any(|w| {
                    g.iter()
                        .any(|v| term_matches(w, v) || (w.len() >= 4 && v.starts_with(w)))
                })
            }) {
                for &word in *group {
                    if !alternatives.iter().any(|w| w == word) {
                        alternatives.push(word.into());
                    }
                }
            }
            if !strong
                .iter()
                .any(|(prev, _): &(Vec<String>, i64)| prev.iter().any(|v| alternatives.contains(v)))
            {
                strong.push((alternatives, TOPIC_WEIGHT));
            }
        }
        if !strong.is_empty() {
            terms.terms = strong;
        }
        // A matching employer, school or interview is insufficient for
        // sensitive, specific attributes. Keep explicit negatives too.
        let attributes: &[&'static [&'static str]] = &[
            &[
                "salary",
                "salar",
                "sueldo",
                "compensac",
                "compensat",
                "remuner",
                "retribu",
                "wage",
                "salario",
                "gross",
                "bruto",
            ],
            &["grade", "gpa", "calificac", "puntuac", "score", "marks"],
            &["visado", "visa", "patrocin", "sponsor"],
            &["telefono", "telephone"],
            &["domicil", "postal", "postcode"],
        ];
        let required = attributes
            .iter()
            .copied()
            .filter(|group| any(&q, group))
            .collect();
        Self {
            required,
            scheduled: any(&q, &["fecha", "date"])
                && any(
                    &q,
                    &[
                        "incorpor",
                        "start",
                        "comienz",
                        "entrevist",
                        "interview",
                        "schedul",
                        "programad",
                    ],
                ),
            terms,
            roles,
            compare,
        }
    }

    fn preferred(&self, name: &str, text: &str) -> bool {
        if self.roles.is_empty() {
            return false;
        }
        let head = fold(&format!(
            "{} {}",
            name,
            text.chars().take(96).collect::<String>()
        ));
        self.roles.iter().any(|kind| any(&head, kind))
    }

    fn supports_attribute(&self, text: &str) -> bool {
        if self.required.is_empty() && !self.scheduled {
            return true;
        }
        let text = fold(text);
        if !self.required.is_empty() && !self.required.iter().any(|terms| any(&text, terms)) {
            return false;
        }
        // Availability, a round's duration and office hours are not a date.
        !self.scheduled
            || any(
                &text,
                &[
                    "fecha",
                    "date",
                    "enero",
                    "febrer",
                    "marzo",
                    "abril",
                    "mayo",
                    "junio",
                    "julio",
                    "agosto",
                    "septiem",
                    "octubr",
                    "noviem",
                    "diciem",
                    "january",
                    "february",
                    "march",
                    "april",
                    "june",
                    "july",
                    "august",
                    "september",
                    "october",
                    "november",
                    "december",
                    "tomorrow",
                    "manana",
                    "proxim",
                    "next",
                    "tbd",
                    "pendiente",
                ],
            )
            || text.contains("in may")
            || text.split_whitespace().any(|token| {
                let digits = token.trim_matches(|c: char| !c.is_ascii_digit());
                let parts: Vec<_> = digits.split(['-', '/']).collect();
                matches!(parts.len(), 2 | 3)
                    && parts.iter().all(|n| {
                        !n.is_empty() && n.len() <= 4 && n.chars().all(|c| c.is_ascii_digit())
                    })
            })
    }

    fn matches(&self, text: &str) -> Vec<(usize, u32)> {
        let mut hits = Vec::new();
        for (i, t) in text.split_whitespace().enumerate() {
            let word = fold(t);
            let mut mask = 0u32;
            for token in word
                .split(|ch: char| !ch.is_alphanumeric())
                .filter(|w| !w.is_empty())
            {
                for (index, (terms, _)) in self.terms.terms.iter().enumerate() {
                    if terms.iter().any(|term| term_matches(token, term)) {
                        mask |= 1 << index;
                    }
                }
            }
            if mask != 0 {
                hits.push((i, mask));
            }
        }
        hits
    }
}

// Use document frequency within the authorized candidate set. Counting
// distinct concepts prevents a repeated heading from outweighing a rare
// product name. A nearby cluster beats terms scattered across the page.
fn weight(mut mask: u32, weights: &[usize; 32]) -> usize {
    let mut total = 0;
    while mask != 0 {
        total += weights[mask.trailing_zeros() as usize];
        mask &= mask - 1;
    }
    total
}

fn passage(text: &str, hits: &[(usize, u32)], weights: &[usize; 32]) -> Option<(usize, String)> {
    let tokens: Vec<_> = text.split_whitespace().collect();
    let mut best = None;
    let mut start = 0;
    for &(i, _) in hits {
        let from = i
            .saturating_sub(WINDOW / 3)
            .min(tokens.len().saturating_sub(WINDOW));
        let offset = hits.partition_point(|(j, _)| *j < from);
        let mut all = 0;
        let mut near = 0;
        let mut tight = 0;
        for &(j, mask) in hits[offset..]
            .iter()
            .take_while(|(j, _)| *j < from + WINDOW)
        {
            all |= mask;
            if j.abs_diff(i) < 26 {
                near |= mask;
            }
            if j.abs_diff(i) < 10 {
                tight |= mask;
            }
        }
        let score = weight(all, weights) + weight(near, weights) * 2 + weight(tight, weights) * 4;
        if best.is_none_or(|b| score > b) {
            best = Some(score);
            start = from;
        }
    }
    let score = best?;
    // split_whitespace returns slices of the original string. Keep its
    // punctuation and line breaks rather than synthesizing a quotation.
    let first = tokens[start].as_ptr() as usize - text.as_ptr() as usize;
    let end = tokens
        .get(start + WINDOW)
        .map_or(text.len(), |t| t.as_ptr() as usize - text.as_ptr() as usize);
    let slice = &text[first..end];
    let mut body: String = slice.chars().take(MAX_CHARS).collect();
    if body.len() < slice.len() {
        if let Some(at) = body.rfind(char::is_whitespace) {
            body.truncate(at);
        }
    }
    let before = if first > 0 { "… " } else { "" };
    let after = if first + body.len() < text.len() {
        " …"
    } else {
        ""
    };
    Some((score, format!("{before}{}{after}", body.trim())))
}

// Names are local disambiguation hints, never evidence. When an employer
// is mentioned on one of the eligible pages, do not borrow a sensitive
// fact from a different offer just because it repeats the job title.
fn named_subjects(query: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = Vec::new();
    for token in query.split_whitespace().chain(std::iter::once("")) {
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        if word.len() > 1 && word.starts_with(char::is_uppercase) {
            current.push(word);
        } else {
            if current.len() >= 2 {
                names.push(fold(&current.join(" ")));
            }
            current.clear();
        }
    }
    names
}

fn source(id: String, name: String, page: i64, text: String) -> Source {
    Source {
        id: format!("pdf-{id}-{page}"),
        kind: SourceKind::Pdf,
        text,
        start_ms: None,
        speaker: None,
        status: None,
        verified: false,
        summary: None,
        document_id: Some(id),
        document_name: Some(name),
        page: Some(page),
        local: None,
        meeting_id: None,
        meeting_title: None,
        citation_number: None,
    }
}

fn asks_for_background(query: &str) -> bool {
    let q = fold(query);
    q.split_whitespace().count() <= 12
        && [
            "tell me about yourself",
            "walk me through your resume",
            "walk me through your cv",
            "summarize my resume",
            "summarise my cv",
            "introduce yourself",
            "your professional background",
            "hablame de ti",
            "cuentame sobre ti",
            "presentate",
            "resume mi cv",
            "resume mi curriculum",
            "resumen de mi cv",
            "mi trayectoria profesional",
            "repasa tu trayectoria",
        ]
        .iter()
        .any(|phrase| q.contains(phrase))
}

// An opening question can have no search terms in common with the CV.
// Keep the introduction to its first two nonblank pages and never fill
// that slot with a practice script from another attachment.
fn introduction(tx: &Transaction<'_>, meeting: &Meeting, cloud: bool) -> Result<Vec<Source>> {
    let mut stmt = tx
        .prepare_cached(
            "SELECT d.id,d.name,p.page,substr(p.text,1,700)
         FROM accessible_documents d JOIN pages p ON p.document_id=d.id
         WHERE d.target_id=?1 AND (NOT ?2 OR d.allow_gemini=1) AND length(trim(p.text))>0
         ORDER BY d.name,d.id,p.page",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![meeting.id, cloud], |r| {
            Ok(source(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(db_error)?;
    let mut pages: Vec<Source> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let page = row.map_err(db_error)?;
        if let Some(first) = pages.first() {
            if first.document_id != page.document_id {
                break;
            }
        } else {
            if !seen.insert(page.document_id.clone()) {
                continue;
            }
            let heading = fold(&format!(
                "{} {}",
                page.document_name.as_deref().unwrap_or_default(),
                page.text.chars().take(100).collect::<String>()
            ));
            if any(&heading, PREP) || any(&heading, JOB) || !any(&heading, CV) {
                continue;
            }
        }
        pages.push(page);
        if pages.len() == 2 {
            break;
        }
    }
    Ok(pages)
}

pub(super) fn interview(
    tx: &Transaction<'_>,
    meeting: &Meeting,
    query: &str,
    cloud: bool,
) -> Result<Vec<Source>> {
    let allowed: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM accessible_documents
          WHERE target_id=?1 AND (NOT ?2 OR allow_gemini=1))",
            params![meeting.id, cloud],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if !allowed {
        return Ok(Vec::new());
    }
    if asks_for_background(query) {
        return introduction(tx, meeting, cloud);
    }
    let q = Question::new(query);
    if q.terms.terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = tx
        .prepare_cached(
            "SELECT d.id,d.name,p.page,CASE WHEN length(p.text)<=16000 THEN p.text
             ELSE snippet(page_fts,0,'','',' … ',64) END
         FROM page_fts JOIN pages p ON p.rowid=page_fts.rowid
         JOIN accessible_documents d ON d.id=p.document_id
         WHERE page_fts MATCH ?1 AND d.target_id=?2 AND (NOT ?3 OR d.allow_gemini=1)
         ORDER BY bm25(page_fts),d.name,p.page,d.id LIMIT 20",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(params![q.terms.expression(), meeting.id, cloud], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(db_error)?;
    let mut shortlist = Vec::new();
    let mut counts = [0usize; 32];
    for row in rows {
        let entry = row.map_err(db_error)?;
        let hits = q.matches(&entry.3);
        let mask = hits.iter().fold(0, |acc, (_, m)| acc | m);
        for (i, n) in counts.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *n += 1;
            }
        }
        shortlist.push((entry, hits));
    }
    let weights = counts.map(|n| 2 + shortlist.len() / (1 + n));
    let names = if q.scheduled || !q.required.is_empty() {
        named_subjects(query)
    } else {
        Vec::new()
    };
    let mut linked = std::collections::HashSet::new();
    if !names.is_empty() {
        for ((id, _, _, text), _) in &shortlist {
            let body = fold(text).split_whitespace().collect::<Vec<_>>().join(" ");
            if names.iter().any(|n| body.contains(n)) {
                linked.insert(id.clone());
            }
        }
    }
    let mut candidates = Vec::new();
    for ((id, name, page, text), hits) in shortlist {
        let Some((score, passage)) = passage(&text, &hits, &weights) else {
            continue;
        };
        if (!names.is_empty() && !linked.contains(&id)) || !q.supports_attribute(&passage) {
            continue;
        }
        let bonus = if q.preferred(&name, &text) { 16 } else { 0 };
        candidates.push((score + bonus, source(id, name, page, passage)));
    }
    candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    if let Some(&(top, _)) = candidates.first() {
        candidates.retain(|(score, _)| q.compare || *score * 3 >= top);
    }
    if q.compare && candidates.len() > 1 {
        let id = &candidates[0].1.document_id;
        let other = candidates
            .iter()
            .position(|(_, s)| {
                s.document_id != *id
                    && q.preferred(s.document_name.as_deref().unwrap_or_default(), &s.text)
            })
            .or_else(|| candidates.iter().position(|(_, s)| s.document_id != *id));
        if let Some(i) = other {
            let other = candidates.remove(i);
            candidates.insert(1, other);
        }
    }
    Ok(candidates
        .into_iter()
        .take(PAGE_LIMIT)
        .map(|(_, s)| s)
        .collect())
}
