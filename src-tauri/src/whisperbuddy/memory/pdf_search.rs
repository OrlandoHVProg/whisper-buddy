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

mod encoder;
mod facts;
mod lookup;
mod semantic;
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
    intent: lookup::Intent,
    historical: bool,
    strict: bool,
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
        let historical = any(&q, ARCHIVE);
        if any(
            &q,
            &[
                "notes",
                "nota",
                "apuntes",
                "borrador",
                "draft",
                "ensayar",
                "rehearsal",
                "script",
                "guion",
                "cuaderno",
                "practicar",
            ],
        ) && !roles.contains(&PREP)
        {
            roles.push(PREP);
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
        let comparative = any(
            &q,
            &[
                "compar",
                "against",
                "respecto",
                "equivale",
                "respalda",
                "relaciona",
                "encaja",
                "relevant",
                "concord",
                "justify",
                "justific",
                "ilustra",
                "correspon",
                "contrast",
                "frente",
                "versus",
                "both",
                "ambos",
                "cumpl",
                "exceed",
                "fewer",
                "alcanz",
                "brecha",
                "gap",
                "sobran",
                "than",
                "sufficient",
                "suficient",
                "qualif",
                "encaj",
                "servir",
                "cambiari",
                "same",
                "differ",
                "diferenc",
                "coincid",
                "ajustar",
                "basta",
                "match",
                "adapta",
                "correspond",
                "align",
                "relate",
                "enough",
                "equival",
                "similar",
                "fit",
                "margen",
                "shortfall",
                "supero",
                "instead",
                "sirve",
                "suitab",
            ],
        ) || q.split_whitespace().any(|w| matches!(w, "meet" | "meets"))
            || [
                "pasar de",
                "switch from",
                "change from",
                "still need",
                "me faltan",
                "me quedan",
                "y cual en",
                "and which in",
            ]
            .iter()
            .any(|t| q.contains(t));
        let compound = any(&q, &["and", "y"])
            && any(
                &q,
                &[
                    "also", "ademas", "guia", "practic", "rehears", "sheet", "manual", "mock",
                    "ensay", "workbook", "notes", "notas", "cuaderno", "posting", "vacante",
                    "resume", "cv", "oferta",
                ],
            );
        let personal = any(
            &q,
            &[
                "mi",
                "my",
                "i",
                "mis",
                "me",
                "hice",
                "acredito",
                "llevo",
                "nuestro",
                "trabaje",
                "tengo",
                "dirigi",
                "utilice",
                "use",
                "realice",
                "gestione",
                "logre",
                "reduje",
                "consegui",
                "implemente",
                "maneje",
                "delivered",
                "achieved",
            ],
        );
        let external = any(
            &q,
            &[
                "pide",
                "piden",
                "solicit",
                "exig",
                "requier",
                "require",
                "busca",
                "required",
                "seeks",
                "desired",
                "wants",
                "asking",
                "expects",
                "esperan",
                "necesitan",
                "demands",
                "anuncio",
                "solicitan",
                "necesita",
            ],
        );
        if external && personal && !roles.contains(&JOB) {
            roles.push(JOB);
        }
        if external && personal && !roles.contains(&CV) {
            roles.push(CV);
        }
        let compare = multiple
            || comparative
            || historical
                && !roles.is_empty()
                && any(&q, &["entre", "between", "and", "y", "actual", "current"])
            || roles.len() > 1
            || named_subjects(raw).len() > 1
            || compound;
        // A posting can use "my" without requiring the candidate's history.
        // Separate genuine arithmetic from the choice to diversify sources.
        let derived = comparative
            || roles.len() >= 2
                && !any(
                    &q,
                    &[
                        "exact", "specific", "cuant", "how many", "how much", "fecha", "date",
                        "when",
                    ],
                )
            || compare && (compound || external && personal || historical)
            || compare
                && any(
                    &q,
                    &[
                        "mas",
                        "menos",
                        "over",
                        "under",
                        "still",
                        "sobran",
                        "falta",
                        "margen",
                        "left",
                        "short",
                        "recortar",
                        "remaining",
                        "exceso",
                    ],
                );
        if compare && (external || historical) && !roles.contains(&JOB) {
            roles.push(JOB);
        }
        if compare
            && !roles.contains(&CV)
            && any(
                &q,
                &[
                    "my",
                    "mis",
                    "tu",
                    "your",
                    "mi",
                    "i",
                    "me",
                    "nuestro",
                    "mine",
                    "previous",
                    "logro",
                    "trabaje",
                    "dirigi",
                    "usaba",
                    "hice",
                    "realice",
                    "used",
                    "worked",
                    "managed",
                    "led",
                    "delivered",
                    "achieved",
                ],
            )
        {
            roles.push(CV);
        }
        // Preserve the tail of long spoken questions. These often end
        // with the project or skill the interviewer actually asks about.
        let words: Vec<_> = raw.split_whitespace().collect();
        let mut terms = if words.len() > 32 {
            // Combine the beginning, middle and end *after* tokenization.
            let mut query = context_query(raw);
            let tail = context_query(&words[words.len() - 16..].join(" "));
            query.terms.truncate(20);
            for (term, weight) in tail.terms {
                if query.terms.len() == 32 {
                    break;
                }
                if !query.terms.iter().any(|(t, _)| t == &term) {
                    query.terms.push((term, weight));
                }
            }
            query
        } else {
            context_query(raw)
        };
        // Keep exact search terms as well as the existing bilingual family.
        // Match a family once regardless of how often the question repeats it.
        let mut strong = Vec::new();
        for (mut alternatives, _) in terms.terms.clone() {
            // Stop words are prefixes, but a longer compound may
            // itself name a concrete, translatable concept.
            if alternatives.iter().all(|w| {
                [CV, PREP, JOB, GENERIC].iter().any(|set| any(w, set))
                    && !CONCEPTS
                        .iter()
                        .any(|g| g.contains(&w.as_str()) && g.iter().all(|v| !GENERIC.contains(v)))
            }) {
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
        let facts = Facts::new(&q, derived);
        facts.expand(&mut terms);
        let mut intent = lookup::analyze(raw, &named_subjects(raw));
        if facts.constrained()
            || comparative
            || multiple
            || (compare && roles.len() >= 2 && (personal && external || compound))
        {
            intent.attribute = None;
        }
        Self {
            strict: !derived
                && (facts.constrained()
                    || intent.attribute.is_some()
                    || any(
                        &q,
                        &[
                            "cuant", "which", "where", "when", "what", "quien", "cuando", "fecha",
                            "cual", "exact", "cuanto", "much", "many",
                        ],
                    )),
            facts,
            historical,
            intent,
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
    q: &Question,
    hits: &[(usize, u32)],
    weights: &[usize; 32],
    meaning: semantic::Match,
) -> Option<(usize, String)> {
    let tokens: Vec<_> = text.split_whitespace().collect();
    // A concrete time is better evidence for a duration question than
    // "meeting time" in an unrelated section, especially after OCR.
    let durations: Vec<_> = if q.timed {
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
    let score = best.unwrap_or_default();
    // A requirement and its numerical qualification can straddle two
    // spans. Extend only toward a second signal in a comparison and never
    // across a large gap. Ordinary lookups keep the shorter excerpt.
    let mut window = WINDOW;
    let mut max_chars = MAX_CHARS;
    if q.compare && score > 0 && meaning.boost >= 28 {
        let center = meaning.center;
        let outside = center
            .saturating_sub(start + WINDOW - 22)
            .max((start + 22).saturating_sub(center));
        if (1..=64).contains(&outside) {
            window += 48;
            max_chars += 300;
            if center < start + 22 {
                start = start.saturating_sub(48);
            }
            start = start.min(tokens.len().saturating_sub(window));
        }
    }
    if best.is_none() && meaning.boost < 14 {
        return None;
    }
    if best.is_none() || (window == WINDOW && meaning.boost >= 36 && score < 20) {
        start = meaning
            .center
            .saturating_sub(WINDOW / 2)
            .min(tokens.len().saturating_sub(WINDOW));
    }
    // Rescue a translated page without displacing a tight cluster of
    // literal evidence. Score increases with agreement between signals.
    let score = if score < 20 {
        score + meaning.boost.min(110) / 2
    } else {
        score + meaning.boost.min(90) / if q.roles.len() >= 3 { 2 } else { 5 }
    };
    // split_whitespace returns slices of the original string. Keep its
    // punctuation and line breaks rather than synthesizing a quotation.
    let first = tokens[start].as_ptr() as usize - text.as_ptr() as usize;
    // Avoid ending immediately before the figure or qualification in
    // the last sentence. The character budget still applies.
    let mut stop = (start + window).min(tokens.len());
    while stop < tokens.len()
        && stop < start + window + 24
        && !tokens[stop - 1].ends_with(['.', '!', '?'])
    {
        stop += 1;
    }
    let end = tokens
        .get(stop)
        .map_or(text.len(), |t| t.as_ptr() as usize - text.as_ptr() as usize);
    let slice = &text[first..end];
    let mut body: String = slice.chars().take(max_chars).collect();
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
const ARCHIVE: &[&str] = &[
    "archive",
    "archivad",
    "antigua",
    "anterior",
    "outdated",
    "former",
    "superseded",
    "old",
    "obsolet",
    "expirada",
    "expired",
];
fn document_role(name: &str, text: &str) -> Option<&'static [&'static str]> {
    let kind = |s: &str| {
        [ARCHIVE, PREP, JOB, CV]
            .into_iter()
            .find(|role| any(s, role))
    };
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
    for row in rows {
        let entry = row.map_err(db_error)?;
        let hits = q.matches(&entry.3);
        shortlist.push((entry, hits));
    }
    // FTS can have zero overlap between a question and its translation.
    // Fetch missing pages through the exact same consent view. This is
    // bounded even for scans with hundreds of pages.
    if shortlist.len() < 20 && (q.compare || !q.roles.is_empty()) && !q.facts.constrained() {
        let mut extra = tx
            .prepare_cached(
                "SELECT d.id,d.name,p.page,substr(p.text,1,16000)
          FROM accessible_documents d JOIN pages p ON p.document_id=d.id
          WHERE d.target_id=?1 AND (NOT ?2 OR d.allow_gemini=1) AND length(trim(p.text))>0
          ORDER BY p.page,d.name,d.id LIMIT 20",
            )
            .map_err(db_error)?;
        let rows = extra
            .query_map(params![meeting.id, cloud], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(db_error)?;
        for row in rows {
            let item = row.map_err(db_error)?;
            if shortlist
                .iter()
                .any(|((id, _, page, _), _)| *page == item.2 && *id == item.0)
            {
                continue;
            }
            let hits = q.matches(&item.3);
            shortlist.push((item, hits));
            if shortlist.len() == 20 {
                break;
            }
        }
    }
    let mut counts = [0usize; 32];
    for (_, hits) in &shortlist {
        let mask = hits.iter().fold(0, |acc, (_, m)| acc | m);
        for (i, n) in counts.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *n += 1;
            }
        }
    }
    let relevant = shortlist
        .iter()
        .filter(|(_, hits)| !hits.is_empty())
        .count();
    let mut weights = counts.map(|n| 2 + relevant / (1 + n));
    // Domain nouns carry more information than boilerplate about a
    // job interview. Keep document frequency for ranking within a topic.
    for (_, mask) in q.matches(&q.intent.topic).into_iter().filter(|_| q.compare) {
        for (i, w) in weights.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *w += 1;
            }
        }
    }
    // A repeated header can contain several words of a proper name.
    // Keep those terms for page selection without letting them drown
    // out the actual question in a distant paragraph.
    let names = named_subjects(query);
    let scope = lookup::entities(query);
    let mut name_terms = 0u32;
    for name in &names {
        for (_, mask) in q.matches(name) {
            name_terms |= mask;
            for (i, w) in weights.iter_mut().enumerate() {
                if (q.compare || !q.roles.is_empty()) && mask & (1 << i) != 0 {
                    *w = 1;
                }
            }
        }
    }
    for key in &scope {
        for (_, mask) in q.matches(key) {
            name_terms |= mask;
        }
    }
    let mut doc_entities = std::collections::HashMap::<String, u32>::new();
    if !scope.is_empty() {
        for ((id, _, _, text), _) in &shortlist {
            let mask = lookup::entity_mask(text, &scope);
            *doc_entities.entry(id.clone()).or_default() |= mask;
        }
    }
    let known = doc_entities.values().fold(0u32, |a, n| a | *n);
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
    let semantic =
        if !q.facts.constrained() && (q.compare || !q.roles.is_empty()) && shortlist.len() > 1 {
            semantic::rank(
                query,
                &shortlist
                    .iter()
                    .map(|(entry, _)| entry.3.as_str())
                    .collect::<Vec<_>>(),
                &names,
                if q.compare { &q.intent.topic } else { "" },
            )
        } else {
            vec![semantic::Match::default(); shortlist.len()]
        };
    let mut candidates = Vec::new();
    for (((id, name, page, text), hits), meaning) in shortlist.into_iter().zip(semantic) {
        let Some((score, passage)) = passage(&text, &q, &hits, &weights, meaning) else {
            continue;
        };

        let named = linked.contains(&id);
        let scoped = doc_entities.get(&id).copied().unwrap_or_default();
        let role = first_roles
            .get(&id)
            .copied()
            .or_else(|| document_role(&name, &text));
        if q.strict
            && known != scoped
            && (q.facts.constrained() || q.intent.literal || known.count_ones() >= 2)
            && !(q.roles.len() == 1
                && q.preferred(role)
                && !doc_entities
                    .iter()
                    .any(|(doc, m)| first_roles.get(doc).copied() == role && *m == known))
        {
            continue;
        }
        if q.strict && !q.supports_focus(&passage) {
            let other = q.matches(&passage).iter().fold(0, |m, (_, v)| m | v) & !name_terms;
            // Recover a paraphrase only when there are two independent
            // concept families besides the named entity.
            if other.count_ones() < 2 || q.intent.literal {
                continue;
            }
        }
        if !q.facts.supports(&passage) {
            continue;
        }
        // Superseded material is not a source for the current terms.
        // An explicitly named past project is still searchable.
        if role == Some(ARCHIVE)
            && !q.historical
            && (!q.compare || q.strict)
            && (known == 0
                || scoped == 0
                || doc_entities
                    .iter()
                    .any(|(doc, m)| doc != &id && m & scoped == scoped))
        {
            continue;
        }
        // A comparison with the candidate can also use their own CV, but
        // a competing employer cannot supply the requested field.
        let personal_side = q.compare && role == Some(CV) && q.roles.contains(&CV);
        if (q.facts.constrained() || q.strict && q.intent.literal)
            && !names.is_empty()
            && !named
            && !personal_side
        {
            continue;
        }
        if (q.facts.constrained() || q.strict && q.intent.literal)
            && !q.compare
            && q.roles.len() == 1
            && role.is_some()
            && !q.preferred(role)
        {
            continue;
        }
        // Prefer the named organization at the document level. Repeating
        // its heading on every line does not earn extra passage points.
        let bonus = 20 * usize::from(q.preferred(role))
            + 36 * usize::from(q.compare && named)
            + 16 * lookup::entity_mask(&text, &scope).count_ones() as usize
            + 48 * usize::from(q.historical && role == Some(ARCHIVE));
        let body = fold(&text).split_whitespace().collect::<Vec<_>>().join(" ");
        let entities = names
            .iter()
            .take(32)
            .enumerate()
            .fold(0u32, |mask, (i, n)| {
                if body.contains(n) {
                    mask | (1 << i)
                } else {
                    mask
                }
            });
        candidates.push((
            (score + bonus)
                .saturating_sub(usize::from(role == Some(ARCHIVE) && !q.historical) * 46),
            source(id, name, page, passage),
            role,
            entities,
            meaning.clauses,
        ));
    }
    // Evaluate the connection in both directions, before locking in the
    // first page. It must distinguish pages of the two documents.
    if q.roles.contains(&PREP) && q.roles.contains(&CV) {
        let mut related = vec![0usize; candidates.len()];
        for (i, (_, left, role, ..)) in candidates.iter().enumerate() {
            if *role != Some(CV) {
                continue;
            }
            for (j, (_, right, kind, ..)) in candidates.iter().enumerate() {
                if *kind == Some(PREP) && lookup::cross_reference(&left.text, &right.text) {
                    related[i] += 1;
                    related[j] += 1;
                }
            }
        }
        for ((score, ..), links) in candidates.iter_mut().zip(related) {
            if links == 1 {
                *score += 32;
            }
        }
    }
    candidates.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    if let Some(&(top, ..)) = candidates.first() {
        candidates.retain(|(score, ..)| q.compare || *score * 3 >= top);
    }
    if q.compare {
        let mut entities = 0u32;
        let mut clauses = 0u8;
        for next in 0..candidates.len().min(PAGE_LIMIT) {
            let (selected, rest) = candidates.split_at_mut(next);
            let mut best = 0;
            let mut high = 0;
            for (i, (score, source, role, mask, covered)) in rest.iter().enumerate() {
                let new_doc = !selected
                    .iter()
                    .any(|(_, s, ..)| s.document_id == source.document_id);
                let new_role = (q.preferred(*role) || q.historical && *role == Some(ARCHIVE))
                    && new_doc
                    && ((q.multiple && *role == Some(JOB))
                        || !selected.iter().any(|(_, _, r, ..)| r == role));
                let preferred = q.preferred(*role);
                // When a preparation note names the project but not the
                // result, use that reference to locate it in the CV.
                let related = if preferred && (*role == Some(CV) || *role == Some(PREP)) {
                    selected.iter().any(|(_, other, r, ..)| {
                        ((*r == Some(CV) && *role == Some(PREP))
                            || (*r == Some(PREP) && *role == Some(CV)))
                            && lookup::cross_reference(&source.text, &other.text)
                    })
                } else {
                    false
                };
                let gain = score
                    + 16 * usize::from(preferred)
                    + 56 * usize::from(related)
                    + 48 * usize::from(new_role && q.historical && *role == Some(JOB))
                    + 40 * (mask & !entities).count_ones() as usize
                    + 8 * (covered & !clauses).count_ones() as usize
                    + 140 * usize::from(new_role)
                    + 38 * usize::from(new_doc && (next == 1 || q.multiple));
                if gain > high {
                    best = i;
                    high = gain;
                }
            }
            rest[..=best].rotate_right(1);
            entities |= rest[0].3;
            clauses |= rest[0].4;
        }
    }
    Ok(candidates
        .into_iter()
        .take(PAGE_LIMIT)
        .map(|(_, s, ..)| s)
        .collect())
}
