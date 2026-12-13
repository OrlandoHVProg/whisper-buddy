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

mod facts;
mod terms;
use facts::Facts;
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
    multiple: bool,
    timed: bool,
    facts: Facts,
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
        let each_job = [
            "each employer",
            "each job",
            "both roles",
            "both companies",
            "both offers",
            "cada empresa",
            "cada oferta",
            "ambas ofertas",
            "cada puesto",
        ]
        .iter()
        .any(|t| q.contains(t));
        let multiple = each_job
            || ["the other ", "la otra ", "el otro "]
                .iter()
                .any(|phrase| q.contains(phrase));
        if !roles.contains(&JOB)
            && (each_job
                || any(
                    &q,
                    &[
                        "requisit",
                        "requir",
                        "obligatori",
                        "exige",
                        "exigen",
                        "employer",
                    ],
                )
                || (any(&q, &["minim"])
                    && any(&q, &["our", "nuestro", "cumpl", "meet", "alcanz", "supero"])))
        {
            roles.push(JOB);
        }
        // A comparison can ask about "my work" versus a requirement
        // without using the word "resume".
        if roles.contains(&JOB)
            && !each_job
            && !roles.contains(&CV)
            && any(
                &q,
                &[
                    "your",
                    "tus",
                    "tu",
                    "acredito",
                    "declar",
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
        let compare = multiple
            || roles.len() > 1
            || (any(&q, &["sirve", "servir", "qualif", "suitab"])
                && any(&q, &["caso", "entrevist", "example", "interview"]))
            || q.contains("y cual en")
            || q.contains("and which in")
            || q.contains("pasar de")
            || q.contains("switch from")
            || q.contains("change from")
            || q.contains("still need")
            || q.contains("me faltan")
            || any(
                &q,
                &[
                    "compar",
                    "contrast",
                    "diferenc",
                    "differ",
                    "frente",
                    "versus",
                    "both",
                    "ambos",
                    "coincid",
                    "match",
                    "fit",
                    "encaj",
                    "brecha",
                    "gap",
                    "margen",
                    "sobran",
                    "shortfall",
                    "exceed",
                    "supero",
                    "meet",
                    "cumpl",
                    "alcanza",
                    "encaja",
                    "than",
                    "instead",
                    "necesitar",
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
        Self {
            facts: Facts::new(&q, compare),
            multiple,
            timed: any(
                &q,
                &[
                    "tiempo", "time", "length", "long", "minut", "segundo", "second", "hora",
                    "hour", "durac", "durat",
                ],
            ),
            terms,
            roles,
            compare,
        }
    }

    fn preferred(&self, role: Option<&[&str]>) -> bool {
        role.is_some_and(|r| self.roles.contains(&r))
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

fn passage(
    text: &str,
    timed: bool,
    hits: &[(usize, u32)],
    weights: &[usize; 32],
) -> Option<(usize, String)> {
    let tokens: Vec<_> = text.split_whitespace().collect();
    // A concrete time is better evidence for a duration question than
    // "meeting time" in an unrelated section, especially after OCR.
    let durations: Vec<_> = if timed {
        tokens
            .iter()
            .enumerate()
            .filter_map(|(i, word)| {
                let w = fold(word);
                (any(&w, &["minut", "segundo", "second", "hora", "hour"])
                    && (w.starts_with(|c: char| c.is_ascii_digit())
                        || (i > 0 && facts::number(&fold(tokens[i - 1])))))
                .then_some(i)
            })
            .collect()
    } else {
        Vec::new()
    };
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
        let duration = durations.partition_point(|j| *j < i.saturating_sub(12));
        let bonus = if durations.get(duration).is_some_and(|j| j.abs_diff(i) <= 12) {
            24
        } else {
            0
        };
        let score =
            bonus + weight(all, weights) + weight(near, weights) * 2 + weight(tight, weights) * 4;
        if best.is_none_or(|b| score > b) {
            best = Some(score);
            start = from;
        }
    }
    let score = best?;
    // split_whitespace returns slices of the original string. Keep its
    // punctuation and line breaks rather than synthesizing a quotation.
    let first = tokens[start].as_ptr() as usize - text.as_ptr() as usize;
    // Avoid ending immediately before the figure or qualification in
    // the last sentence. The character budget still applies.
    let mut stop = (start + WINDOW).min(tokens.len());
    while stop < tokens.len()
        && stop < start + WINDOW + 24
        && !tokens[stop - 1].ends_with(['.', '!', '?'])
    {
        stop += 1;
    }
    let end = tokens
        .get(stop)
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
        let connector = !current.is_empty() && matches!(word, "de" | "del" | "of" | "la" | "the");
        if connector
            || (word.len() > 1
                && word.starts_with(char::is_uppercase)
                && !matches!(
                    word,
                    "En" | "At"
                        | "Does"
                        | "Is"
                        | "Did"
                        | "For"
                        | "From"
                        | "In"
                        | "Según"
                        | "CV"
                        | "PDF"
                        | "What"
                        | "Which"
                ))
        {
            current.push(word);
        } else {
            while current
                .last()
                .is_some_and(|s: &&str| s.starts_with(char::is_lowercase))
            {
                current.pop();
            }
            if current.len() >= 2 {
                names.push(fold(&current.join(" ")));
            }
            current.clear();
        }
    }
    names
}

// A file name is a hint for ranking only. Reading the role from the
// clipped passage can misclassify a vacancy that mentions a resume.
fn document_role(name: &str, text: &str) -> Option<&'static [&'static str]> {
    let kind = |s: &str| [PREP, JOB, CV].into_iter().find(|role| any(s, role));
    kind(&fold(name)).or_else(|| kind(&fold(&text.chars().take(96).collect::<String>())))
}

// A named employer plus a specific requested field can imply the
// attached posting even when the question never says "PDF".
pub(in crate::whisperbuddy) fn interview_fact_request(task: &str) -> bool {
    let q = fold(task);
    Facts::new(&q, false).constrained()
        && (!named_subjects(task).is_empty()
            || [
                "mi taller",
                "mi curso",
                "my course",
                "my workshop",
                "mi contrato",
                "my contract",
                "my interview",
                "mi entrevista",
            ]
            .iter()
            .any(|phrase| q.contains(phrase)))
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
    // Diversify before applying the 20-page limit as well. A single
    // repeated listing must not crowd a short resume out of the shortlist.
    let mut statement = tx
        .prepare_cached(
            "WITH ranked AS MATERIALIZED (
             SELECT d.id,d.name,p.page,bm25(page_fts) AS relevance,CASE WHEN length(p.text)<=16000 THEN p.text
             ELSE snippet(page_fts,0,'','',' … ',64) END AS body
         FROM page_fts JOIN pages p ON p.rowid=page_fts.rowid
         JOIN accessible_documents d ON d.id=p.document_id
         WHERE page_fts MATCH ?1 AND d.target_id=?2 AND (NOT ?3 OR d.allow_gemini=1)
         ORDER BY relevance,d.name,p.page,d.id LIMIT 100
         ), diverse AS (
            SELECT *,row_number() OVER (PARTITION BY id ORDER BY relevance,page) AS pos FROM ranked
         )
         SELECT id,name,page,body FROM diverse
         ORDER BY CASE WHEN ?4 AND pos=1 THEN 0 ELSE 1 END,relevance,name,page,id LIMIT 20",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map(
            params![q.terms.expression(), meeting.id, cloud, q.compare],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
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
    let mut weights = counts.map(|n| 2 + shortlist.len() / (1 + n));
    // A repeated header can contain several words of a proper name.
    // Keep those terms for page selection without letting them drown
    // out the actual question in a distant paragraph.
    let names = named_subjects(query);
    for name in names.iter().filter(|_| q.compare || !q.roles.is_empty()) {
        for (_, mask) in q.matches(name) {
            for (i, w) in weights.iter_mut().enumerate() {
                if mask & (1 << i) != 0 {
                    *w = 1;
                }
            }
        }
    }
    let mut linked = std::collections::HashSet::new();
    if !names.is_empty() {
        for ((id, _, _, text), _) in &shortlist {
            let body = fold(text).split_whitespace().collect::<Vec<_>>().join(" ");
            if names.iter().any(|n| body.contains(n)) {
                linked.insert(id.clone());
            }
        }
    }
    let first_roles: std::collections::HashMap<_, _> = shortlist
        .iter()
        .filter(|((_, _, page, _), _)| *page == 1)
        .filter_map(|((id, name, _, text), _)| document_role(name, text).map(|r| (id.clone(), r)))
        .collect();
    let mut candidates = Vec::new();
    for ((id, name, page, text), hits) in shortlist {
        let Some((score, passage)) = passage(&text, q.timed, &hits, &weights) else {
            continue;
        };
        let named = linked.contains(&id);
        if !q.facts.supports(&passage) {
            continue;
        }
        let role = first_roles
            .get(&id)
            .copied()
            .or_else(|| document_role(&name, &text));
        // A comparison with the candidate can also use their own CV, but
        // a competing employer cannot supply the requested field.
        let personal_side = q.compare && role == Some(CV) && q.roles.contains(&CV);
        if q.facts.constrained() && !names.is_empty() && !named && !personal_side {
            continue;
        }
        if q.facts.constrained()
            && !q.compare
            && q.roles.len() == 1
            && role.is_some()
            && !q.preferred(role)
        {
            continue;
        }
        // Prefer the named organization at the document level. Repeating
        // its heading on every line does not earn extra passage points.
        let bonus = 16 * usize::from(q.preferred(role)) + 36 * usize::from(q.compare && named);
        candidates.push((score + bonus, source(id, name, page, passage), role));
    }
    candidates.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    if let Some(&(top, ..)) = candidates.first() {
        candidates.retain(|(score, ..)| q.compare || *score * 3 >= top);
    }
    // Preserve the best evidence for each requested role before spending
    // the remaining slots on another page or on a second offer.
    if q.compare {
        let mut next = 1;
        while next < candidates.len().min(PAGE_LIMIT) {
            let (selected, rest) = candidates.split_at_mut(next);
            let fresh_doc = |s: &Source| {
                !selected
                    .iter()
                    .any(|(_, other, _)| other.document_id == s.document_id)
            };
            let index = rest
                .iter()
                .position(|(_, source, role)| {
                    q.preferred(*role)
                        && fresh_doc(source)
                        && ((q.multiple && *role == Some(JOB))
                            || !selected.iter().any(|(_, _, r)| r == role))
                })
                .or_else(|| {
                    if selected.len() == 1 || q.multiple {
                        rest.iter().position(|(_, s, _)| fresh_doc(s))
                    } else {
                        None
                    }
                });
            if let Some(i) = index {
                rest[..=i].rotate_right(1);
            }
            next += 1;
        }
    }
    Ok(candidates
        .into_iter()
        .take(PAGE_LIMIT)
        .map(|(_, s, _)| s)
        .collect())
}
