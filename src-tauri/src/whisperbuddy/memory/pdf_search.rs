//! Rank interview evidence at passage level. Document type is only a ranking
//! hint; identity, permission and physical page always come from SQLite.
use super::{
    context_query, db_error, fold, term_matches, ContextQuery, Meeting, Result, Source, SourceKind,
    TOPIC_WEIGHT,
};
use rusqlite::{params, Connection, Transaction};

const PAGE_LIMIT: usize = 3;
const WINDOW: usize = 112;
const MAX_CHARS: usize = 760;

pub(super) mod encoder;
mod evidence;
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
    multi: bool,
    lookup: bool,
    facts: Facts,
}

mod question;
impl Question {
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

fn without_folio(text: &str, page: i64) -> &str {
    let Some((head, last)) = text.trim_end().rsplit_once('\n') else {
        return text;
    };
    if last.trim().parse::<i64>() == Ok(page) && head.trim_end().ends_with(['.', '!', '?']) {
        head.trim_end()
    } else {
        text
    }
}

fn passage(
    text: &str,
    q: &Question,
    hits: &[(usize, u32)],
    weights: &[usize; 32],
    meaning: semantic::Match,
    compare_peers: bool,
) -> Option<(usize, String)> {
    let tokens: Vec<_> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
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
        let affinity = if q.multi && meaning.boost > 0 && i.abs_diff(meaning.center) <= 32 {
            meaning.boost.min(80) / 4
        } else {
            0
        };
        let score = bonus
            + affinity
            + weight(all, weights)
            + weight(near, weights) * 2
            + weight(tight, weights) * 4;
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
    if q.multi && score > 0 && meaning.boost > 0 {
        let center = meaning.center;
        let outside = center
            .saturating_sub(start + WINDOW - 22)
            .max((start + 22).saturating_sub(center));
        if (1..=80).contains(&outside) {
            window += 48;
            max_chars += 300;
            if center < start + 22 {
                start = start.saturating_sub(48);
            }
            start = start.min(tokens.len().saturating_sub(window));
        }
    }
    // A provisional excerpt can participate in the language comparison.
    // It still needs real lexical or semantic evidence for admission.
    if best.is_none() && !compare_peers && meaning.boost < if q.multi { 1 } else { 14 } {
        return None;
    }
    if best.is_none() || (q.multi && window == WINDOW && meaning.boost >= 36 && score < 20) {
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

// A page can start with a prominent project heading and put the
// requested measurement elsewhere. When the best lexical window lacks
// proof, re-centre it on the best supporting sentence on that same page.
// All the original eligibility and subject checks still apply afterwards.
fn locate_value(text: &str, q: &Question, names: u32) -> Option<String> {
    let topics = q.coverage(&q.intent.topic) & !names;
    let labels = &q.intent.subjects;
    let mut ranked = Vec::new();
    for sentence in text.split(". ").flat_map(|s| s.split(".\n")).map(str::trim) {
        if sentence.is_empty()
            || sentence.chars().count() > MAX_CHARS - 4
            || !q.facts.supports(sentence)
        {
            continue;
        }
        let hits = q.coverage(sentence) & !names;
        let score = (hits & topics).count_ones() * 3
            + hits.count_ones()
            + lookup::entity_mask(sentence, labels).count_ones() * 2;
        if score > 0 {
            ranked.push((score, sentence));
        }
    }
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    ranked.into_iter().take(3).find_map(|(_, sentence)| {
        let span = expand_excerpt(text, sentence, MAX_CHARS)?;
        (q.matches_statement(&span, names) && q.grounded_value(&span, names)).then_some(span)
    })
}

// Names are local disambiguation hints, never evidence. When an employer
// is mentioned on one of the eligible pages, do not borrow a sensitive
// fact from a different offer just because it repeats the job title.
fn named_subjects(query: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = Vec::new();
    for token in query.split_whitespace().chain(std::iter::once("")) {
        let word = lookup::subject_token(token);
        let connector = !current.is_empty() && matches!(word, "de" | "del" | "of" | "la" | "the");
        if connector
            || (word.len() > 1
                && word.starts_with(char::is_uppercase)
                && !matches!(
                    word,
                    "Qué"
                        | "Que"
                        | "Cuál"
                        | "Cuánto"
                        | "Cuántas"
                        | "Cuántos"
                        | "Quién"
                        | "Cómo"
                        | "Who"
                        | "How"
                        | "When"
                        | "Where"
                        | "Why"
                        | "The"
                        | "La"
                        | "El"
                        | "Of"
                        | "En"
                        | "At"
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
    kind(&fold(name)).or_else(|| {
        let header = fold(&text.chars().take(96).collect::<String>());
        let role = kind(&header)?;
        if role == ARCHIVE
            && !any(
                &header
                    .split_whitespace()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" "),
                ARCHIVE,
            )
        {
            return [PREP, JOB, CV].into_iter().find(|r| any(&header, r));
        }
        Some(role)
    })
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

/// How much text of the documents goes together.
struct Room {
    pages: usize,
    chars: usize,
}
/// An answer. With 60,000 characters, one in five of the pages that long documents need stay
/// out, whatever the order. The model reads far more than this, but a free key has 250,000
/// tokens a minute: this leaves room for four questions.
const REQUEST: Room = Room { pages: 150, chars: 200_000 };
/// What is read before a question to find what is only for the candidate. The answers know
/// which documents did not fit.
const NOTES: Room = Room { pages: 60, chars: 60_000 };
/// About as many words as the local model reads at once.
const PIECE_BYTES: usize = 500;
/// Leaves room in the vector cache for the meeting itself.
const MAX_PIECES: usize = 3000;

fn authorized_pages(connection: &Connection, meeting: &Meeting, cloud: bool) -> Result<Vec<Source>> {
    connection
        .prepare_cached(
            "SELECT d.id,d.name,p.page,substr(p.text,1,?3)
         FROM accessible_documents d JOIN pages p ON p.document_id=d.id
         WHERE d.target_id=?1 AND (NOT ?2 OR d.allow_gemini=1) AND length(trim(p.text))>0
         ORDER BY d.name,d.id,p.page",
        )
        .map_err(db_error)?
        .query_map(params![meeting.id, cloud, REQUEST.chars as i64], |r| {
            Ok(source(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(db_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)
}

fn fits(pages: &[Source], room: &Room) -> bool {
    pages.len() <= room.pages && pages.iter().map(|page| page.text.chars().count()).sum::<usize>() <= room.chars
}

/// Pages for an interview answer. A CV, a job posting and some notes usually fit in one
/// request, and then no search can leave out the page that has the answer. With more
/// material, the short documents still go whole and the long ones give the pages that
/// search ranks first, up to the same size. Without a question, only the documents short
/// enough to be notes.
pub(super) fn complete(
    tx: &Transaction<'_>,
    meeting: &Meeting,
    query: &str,
    cloud: bool,
    found: Vec<Source>,
) -> Result<Vec<Source>> {
    let pages = authorized_pages(tx, meeting, cloud)?;
    let sizes: Vec<_> = pages.iter().map(|page| page.text.chars().count()).collect();
    // With a question, half of the request is for the long documents.
    let (room, share) = if query.is_empty() { (NOTES, 1) } else { (REQUEST, 2) };
    if fits(&pages, &room) {
        return Ok(pages);
    }
    let position = |id: &str| pages.iter().position(|page| page.id == id);
    let mut kept = std::collections::BTreeSet::new();
    let mut chars = 0;
    let mut keep = |group: &[usize], share: usize| {
        let added: Vec<_> = group.iter().copied().filter(|i| !kept.contains(i)).collect();
        let size: usize = added.iter().map(|&i| sizes[i]).sum();
        if kept.len() + added.len() <= room.pages / share && chars + size <= room.chars / share {
            chars += size;
            kept.extend(added);
        }
    };
    for source in &found {
        if let Some(i) = position(&source.id) {
            keep(&[i], 1);
        }
    }
    let mut documents: Vec<Vec<usize>> = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        match documents.last_mut() {
            Some(group) if pages[group[0]].document_id == page.document_id => group.push(i),
            _ => documents.push(vec![i]),
        }
    }
    documents.sort_by_key(|group| group.iter().map(|&i| sizes[i]).sum::<usize>());
    for group in &documents {
        keep(group, share);
    }
    if !query.is_empty() {
        let words = ranked(tx, meeting, query, cloud)?.iter().filter_map(|id| position(id)).collect();
        for i in combined(words, by_meaning(query, &pages)) {
            keep(&[i], 1);
        }
    }
    Ok(pages.into_iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, page)| page).collect())
}

/// Pages that share words with the question, best first.
fn ranked(tx: &Transaction<'_>, meeting: &Meeting, query: &str, cloud: bool) -> Result<Vec<String>> {
    let q = Question::new(query);
    if q.terms.terms.is_empty() {
        return Ok(Vec::new());
    }
    tx.prepare_cached(
        "SELECT 'pdf-'||d.id||'-'||p.page FROM page_fts JOIN pages p ON p.rowid=page_fts.rowid
         JOIN accessible_documents d ON d.id=p.document_id
         WHERE page_fts MATCH ?1 AND d.target_id=?2 AND (NOT ?3 OR d.allow_gemini=1)
         ORDER BY bm25(page_fts),d.name,p.page LIMIT 200",
    )
    .map_err(db_error)?
    .query_map(params![q.terms.expression(), meeting.id, cloud], |r| r.get(0))
    .map_err(db_error)?
    .collect::<rusqlite::Result<_>>()
    .map_err(db_error)
}

/// Pieces that the local model can compare with a question.
fn pieces(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match pieces.last_mut() {
            Some(piece) if piece.len() + word.len() < PIECE_BYTES => {
                piece.push(' ');
                piece.push_str(word);
            }
            _ => pieces.push(word.to_owned()),
        }
    }
    pieces
}

/// The pages that do not go whole take seconds to compare by meaning. Do it before a question.
pub(super) fn meanings_to_prepare(connection: &Connection, meeting: &Meeting) -> Result<Vec<String>> {
    let pages = authorized_pages(connection, meeting, true)?;
    if fits(&pages, &REQUEST) {
        return Ok(Vec::new());
    }
    let pieces: Vec<_> = pages.iter().flat_map(|page| pieces(&page.text)).collect();
    Ok(if pieces.len() <= MAX_PIECES { pieces } else { Vec::new() })
}

/// Pages that say something close to the question, best first. A question in one language finds
/// a document in another. Empty if the pages were not prepared.
fn by_meaning(query: &str, pages: &[Source]) -> Vec<usize> {
    let pieces: Vec<_> = pages.iter().enumerate()
        .flat_map(|(i, page)| pieces(&page.text).into_iter().map(move |piece| (i, piece)))
        .collect();
    let texts: Vec<_> = pieces.iter().map(|(_, piece)| piece.as_str()).collect();
    if texts.len() > MAX_PIECES || !encoder::prepared(&texts) {
        return Vec::new();
    }
    let Some(scores) = encoder::scores(&[query], &texts) else {
        return Vec::new();
    };
    let mut best = vec![f32::MIN; pages.len()];
    for ((i, _), score) in pieces.iter().zip(&scores) {
        best[*i] = best[*i].max(score[0]);
    }
    let mut order: Vec<_> = (0..pages.len()).collect();
    order.sort_by(|&a, &b| best[b].total_cmp(&best[a]));
    order
}

/// Reciprocal rank fusion of two orders.
fn combined(words: Vec<usize>, meaning: Vec<usize>) -> Vec<usize> {
    let mut points = std::collections::BTreeMap::new();
    for order in [&words, &meaning] {
        for (rank, &i) in order.iter().enumerate() {
            *points.entry(i).or_insert(0.0) += 1.0 / (20.0 + rank as f64);
        }
    }
    let mut order: Vec<_> = points.into_iter().collect();
    order.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    order.into_iter().map(|(i, _)| i).collect()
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
    let direct = q.strict
        && !q.multi
        && !q.intent.topic.is_empty()
        && !q.facts.constrained()
        && !q.intent.literal;
    let precise = q.strict
        && !q.multi
        && !q.intent.literal
        && q.intent.person.is_none()
        && (!q.intent.topic.is_empty() || q.intent.action && !q.intent.predicates.is_empty());
    if shortlist.len() < 20
        && (precise || (q.compare || !q.roles.is_empty()) && (!q.facts.constrained() || q.multi))
    {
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
    let indexed = counts.iter().enumerate().fold(
        0u32,
        |mask, (i, n)| {
            if *n > 0 {
                mask | (1 << i)
            } else {
                mask
            }
        },
    );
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
    let scope = &q.intent.subjects;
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
    for key in scope {
        for (_, mask) in q.matches(key) {
            name_terms |= mask;
        }
    }
    let mut doc_entities = std::collections::HashMap::<String, u32>::new();
    if !scope.is_empty() {
        for ((id, _, _, text), _) in &shortlist {
            let mask = lookup::entity_mask(text, scope);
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
    let mut checks = encoder::QueryVectors::default();
    let semantic = if !shortlist.is_empty()
        && (direct || (!q.facts.constrained() || q.multi) && (q.compare || !q.roles.is_empty()))
    {
        let texts = shortlist
            .iter()
            .map(|(entry, _)| entry.3.as_str())
            .collect::<Vec<_>>();
        let groups = shortlist
            .iter()
            .map(|(entry, _)| {
                let (id, name, _, text) = entry;
                let role = first_roles
                    .get(id)
                    .copied()
                    .or_else(|| document_role(name, text));
                (q.multi && (q.preferred(role) || !q.lookup && role != Some(ARCHIVE)))
                    .then_some(id.as_str())
            })
            .collect::<Vec<_>>();
        semantic::rank(
            &mut checks,
            query,
            &texts,
            &names,
            if q.compare || direct && q.roles.is_empty() {
                &q.intent.topic
            } else {
                ""
            },
            &groups,
        )
    } else {
        vec![semantic::Match::default(); shortlist.len()]
    };
    // Rank the actual excerpts we can return. An employer on the
    // preceding page or a number outside this excerpt cannot help it.
    let mut ranked: Vec<_> = shortlist
        .into_iter()
        .zip(semantic)
        .filter_map(|(((id, name, page, text), hits), meaning)| {
            let (score, mut passage) = passage(
                &text,
                &q,
                &hits,
                &weights,
                meaning,
                precise || q.multi && !q.lookup,
            )?;
            if q.strict
                && q.facts.constrained()
                && text.len() > passage.len()
                && (!q.facts.supports(&passage)
                    || !q.matches_statement(&passage, name_terms)
                    || !q.grounded_value(&passage, name_terms))
            {
                if let Some(alternate) = locate_value(&text, &q, name_terms) {
                    passage = alternate;
                }
            }
            if q.strict {
                passage.truncate(without_folio(&passage, page).len());
            }
            Some(((id, name, page, text), hits, meaning, score, passage))
        })
        .collect();
    if precise {
        ranked.sort_by_key(|(_, _, m, ..)| std::cmp::Reverse(m.boost));
    }
    let evidence = if precise || q.multi && !q.lookup {
        let pages = ranked
            .iter()
            .map(|(_, _, _, _, s)| s.as_str())
            .collect::<Vec<_>>();
        evidence::evaluate(&mut checks, query, &q, &pages)
    } else {
        vec![evidence::Evidence::default(); ranked.len()]
    };
    let topics = q.coverage(&q.intent.topic) & !name_terms;
    let mut translation_checks = 0;
    let missing = topics & !indexed;
    let mut originals = std::collections::HashMap::new();
    let mut semantic_checks = 0;
    let mut candidates = Vec::new();
    for (((id, name, page, text), hits, meaning, score, passage), signal) in
        ranked.into_iter().zip(evidence)
    {
        if hits.is_empty()
            && meaning.boost == 0
            && !(signal.strong || signal.measured)
            && !(q.multi && !q.lookup && signal.boost >= 5)
        {
            continue;
        }
        let named = linked.contains(&id);
        let scoped = doc_entities.get(&id).copied().unwrap_or_default();
        let role = first_roles
            .get(&id)
            .copied()
            .or_else(|| document_role(&name, &text));
        if q.strict
            && !(q.multi
                && q.lookup
                && !q.intent.literal
                && scoped != 0
                && known.count_ones() > 1
                && !doc_entities.values().any(|&mask| mask == known))
            && known != scoped
            && (q.facts.constrained() || q.intent.literal || known != 0)
            && !(q.roles.len() == 1
                && q.preferred(role)
                && !doc_entities
                    .iter()
                    .any(|(doc, m)| first_roles.get(doc).copied() == role && *m == known))
        {
            continue;
        }
        let page_scope = lookup::entity_mask(&text, scope);
        // Locations and employer names can be on different lines or
        // pages. Reject a partial match to the employer itself rather
        // than mistaking a location for part of its name.
        if q.strict && (q.facts.constrained() || q.intent.person.is_some()) && named {
            let local = lookup::entity_mask(&passage, scope);
            if names.iter().any(|name| {
                let company = lookup::entity_mask(name, scope);
                local & company != 0 && local & company != company
            }) {
                continue;
            }
        }
        if q.strict
            && known != 0
            && scope.len() == 1
            && page_scope == 0
            && q.roles.is_empty()
            && (q.facts.constrained() || q.intent.attribute.is_some())
        {
            continue;
        }
        if (!q.multi || q.lookup) && !q.identifies_person(&passage) {
            continue;
        }
        let action = q.action_statement(&passage, name_terms)
            || direct
                && q.intent.action
                && (q.preferred(role) || named)
                && q.intent.person.is_none()
                && q.supports_focus(&passage)
                && meaning.boost >= 36
                && q.coverage(&passage) & !name_terms != 0
                && semantic::joint_support(&mut checks, query, &q.intent.topic, &passage);
        let same = q.same_language(&passage);
        let cross = q.opposite_language(&passage);
        let strongest = signal
            .statement
            .and_then(|(a, b)| passage.get(a..b))
            .unwrap_or_default();
        let relevant_topic = q.coverage(strongest) & topics;
        // This is a sentence on the original authorized page, never
        // a result synthesized by the encoder. Check the date itself,
        // entity and topic together before relaxing lexical thresholds.
        let local_name = known != 0 && lookup::entity_mask(strongest, scope) == known;
        let page_bound = known != 0
            && named
            && page_scope == known
            && lookup::entity_mask(strongest, scope) == 0
            && (signal.independent || signal.boost >= 32);
        let exact_subject = known == 0 && names.is_empty() || local_name || page_bound;
        // A measurement may be described with different vocabulary. A
        // date must still refer to the named event, not just its employer.
        let topic = relevant_topic != 0 || cross && signal.independent;
        let scoped_value = precise
            && signal.measured
            && exact_subject
            && !q.facts.requires_field()
            && (signal.independent || signal.boost >= 25 || relevant_topic.count_ones() >= 2)
            && (cross || relevant_topic != 0 || local_name || signal.boost >= 38);
        let dated = precise
            && q.facts.calendar()
            && signal.strong
            && (known == 0 || local_name)
            && (signal.independent || relevant_topic != 0)
            && (cross || relevant_topic != 0 || local_name)
            && !signal.mismatch;
        let explicit = precise
            && signal.statement.is_some()
            && q.facts.supports(strongest)
            && exact_subject
            && !signal.mismatch
            && (q.facts.typed_measure() || q.facts.calendar())
            && (signal.independent && signal.boost >= 10 || signal.boost >= 30)
            && (cross || relevant_topic != 0 || local_name);
        let field = precise
            && signal.strong
            && exact_subject
            && !signal.mismatch
            && q.facts.requires_field()
            && q.facts.supports(strongest)
            && (cross && signal.independent || relevant_topic.count_ones() >= 2);
        // A translated or abbreviated date can be anchored to a
        // section heading. Require both the date and a separate match
        // on the event in the same statement.
        let located = precise
            && signal.strong
            && exact_subject
            && !signal.mismatch
            && q.facts.calendar()
            && q.facts.supports(strongest)
            && signal.independent
            && (cross || relevant_topic != 0);
        let aligned = dated
            || located
            || field
            || explicit
            || scoped_value
            || precise
                && signal.strong
                && q.facts.ordinary_measure()
                && (known == 0 || local_name || page_bound)
                && (signal.independent && signal.boost >= 15
                    || relevant_topic != 0 && signal.boost >= 22
                    || local_name && signal.boost >= 25
                    || cross && signal.boost >= 30)
                && (q.roles.is_empty() || q.preferred(role) || role.is_none() || named);
        if precise
            && q.facts.subject_needed()
            && signal.mismatch
            && !aligned
            && !q.facts.requires_field()
            && known == 0
        {
            continue;
        }
        let bound_value = precise
            && signal.strong
            && q.facts.quantitative()
            && !q.facts.requires_field()
            && (known == 0 || local_name || page_bound && q.facts.has_unit())
            && (topic || signal.independent && signal.boost >= 35);
        if precise
            && same
            && q.missing_action(&passage)
            && (!(aligned || bound_value)
                || !q.facts.calendar()
                    && !q.facts.unbound_value()
                    && q.facts.has_unit()
                    && known == 0
                    && !q.preferred(role)
                    && relevant_topic.count_ones() <= 1)
        {
            continue;
        }
        if precise && cross && q.facts.subject_needed() && signal.unrelated && !named && !aligned {
            continue;
        }
        // Don't turn recognition of the employer into proof of a
        // new property of that employer. Require the property in its
        // own language, or independent support in a translation.
        let described = signal.strong
            && signal.independent
            && q.intent.narrative
            && q.intent.action
            && !q.intent.instrument
            && !q.intent.identity
            && signal.boost >= 30;
        if precise
            && known != 0
            && q.intent.attribute.is_some()
            && !q.supports_focus(&passage)
            && signal.statement.is_some()
            && !(cross && q.intent.action && signal.independent && signal.distinctive)
            && !(signal.specific && signal.strong && q.intent.action && !q.intent.instrument)
            && !(described && (cross || relevant_topic != 0))
            && !(q.intent.narrative
                && !q.intent.instrument
                && signal.strong
                && relevant_topic.count_ones() >= 2
                && signal.independent)
        {
            continue;
        }
        // If a known title is the only link, the question needs an
        // independently supported action or evidence of the missing label.
        if precise
            && known != 0
            && same
            && !q.facts.constrained()
            && q.intent.action
            && !q.intent.narrative
            && signal.statement.is_some()
            && !signal.independent
            && q.coverage(strongest) & q.coverage(&q.intent.predicates) == 0
        {
            continue;
        }
        if precise
            && q.intent.identity
            && !q.identifies_party(strongest)
            && signal.statement.is_some()
        {
            continue;
        }
        if precise
            && q.intent.instrument
            && !q.facts.constrained()
            && !q.supports_focus(&passage)
            && !(cross && signal.independent && q.intent.action || signal.distinctive && !same)
            && !(signal.specific && signal.strong && q.intent.action && signal.independent)
            && signal.statement.is_some()
        {
            continue;
        }
        if precise
            && !q.facts.constrained()
            && q.intent.attribute.is_some()
            && !q.intent.narrative
            && signal.statement.is_some()
            && !q.supports_focus(&passage)
            && !(cross && signal.independent && signal.distinctive && signal.boost >= 35)
            && !(q.intent.action
                && !q.intent.instrument
                && !q.intent.identity
                && signal.independent
                && signal.strong
                && (cross && signal.focus || relevant_topic.count_ones() >= 2))
        {
            continue;
        }
        // A verb about the right employer can still concern a completely
        // different object. For same-language requests, look for a noun
        // separate from the proper name before trusting that action.
        if precise
            && same
            && signal.statement.is_some()
            && !q.facts.constrained()
            && !q.nouns_supported(strongest, name_terms)
            && !q.supports_focus(&passage)
            && !described
        {
            continue;
        }
        if precise
            && q.intent.selection
            && signal.statement.is_some()
            && !q.facts.constrained()
            && !q.supports_focus(&passage)
            && !signal.specific
            && (q.intent.instrument
                || !q.intent.narrative
                || same && relevant_topic.count_ones() < 2)
            && !(cross && signal.independent && signal.distinctive && !q.intent.instrument)
            && !(q.intent.narrative
                && !q.intent.instrument
                && signal.strong
                && q.coverage(strongest) & q.coverage(&q.intent.predicates) != 0)
        {
            continue;
        }
        // Do not infer the requested object from a related event.
        // Confirm an explicit selection on the same sentence as the
        // action. A translation needs an independent focus signal.
        if precise
            && signal.statement.is_some()
            && !q.facts.constrained()
            && q.intent.selection
            && !q.supports_focus(strongest)
        {
            let translated_object = cross && signal.independent && signal.specific && signal.focus;
            if (q.intent.identification || q.intent.instrument)
                && !translated_object
                && !(same && q.supports_focus(&passage) && q.intent.action)
            {
                continue;
            }
            if same && !q.supports_focus(&passage) {
                let (asked, matched) = q.object_count(strongest, name_terms);
                if asked >= 2
                    && matched <= 1
                    && !signal.specific
                    && q.coverage(strongest) & q.coverage(&q.intent.predicates) == 0
                {
                    continue;
                }
            }
        }
        let paraphrase = q.intent.narrative
            && !q.intent.identity
            && !q.facts.constrained()
            && (signal.boost >= 18 || meaning.boost >= 45 || q.preferred(role))
            && (!same || relevant_topic != 0 || meaning.boost >= 50 || signal.boost >= 40);
        // Presence of the same unit is not enough to assign a subtask
        // or a time interval to a project. Require the additional detail
        // whenever it can be checked in the same language.
        if precise
            && same
            && q.facts.ordinary_measure()
            && !q.intent.predicates.is_empty()
            && signal.statement.is_some()
            && topics.count_ones() >= 3
            && !q.nouns_supported(strongest, name_terms)
            && relevant_topic.count_ones() <= 1
            && !local_name
        {
            continue;
        }
        // A missing object accompanied only by a matching verb can
        // otherwise pass via a topical heading. Keep open questions
        // eligible when the verb and object are both paraphrased.
        if precise
            && same
            && signal.statement.is_some()
            && missing != 0
            && !q.facts.constrained()
            && !q.intent.narrative
            && !q.nouns_supported(strongest, name_terms)
            && !signal.distinctive
        {
            continue;
        }
        let verified = aligned
            || precise
                && q.intent.selection
                && !q.facts.constrained()
                && signal.specific
                && signal.strong
                && signal.independent
                && (cross || relevant_topic != 0)
            || precise
                && signal.strong
                && (paraphrase
                    || bound_value
                    || cross
                        && (q.intent.attribute.is_none()
                            || q.supports_focus(strongest)
                            || signal.focus
                            || q.preferred(role)
                            || q.intent.action && signal.boost >= 16)
                    || same
                        && q.supports_focus(strongest)
                        && (q.nouns_supported(strongest, name_terms) || q.facts.quantitative())
                        && (relevant_topic.count_ones() >= 2
                            || signal.boost >= 30 && relevant_topic != 0
                            || q.facts.quantitative()
                                && signal.boost >= 22
                                && (relevant_topic != 0
                                    || q.preferred(role)
                                    || signal.boost >= 48)))
                && (known == 0 || scoped != 0)
                && (q.roles.is_empty()
                    || q.preferred(role)
                    || role.is_none()
                    || named
                    || !same
                    || signal.boost >= 40
                    || paraphrase && meaning.boost >= 50);
        if q.strict && !action && !verified && !q.matches_statement(&passage, name_terms) {
            continue;
        }
        let on_topic = q.explicit_subject(&passage, name_terms, q.preferred(role));
        // A specific number, unit or name must still be found in the
        // text. Semantic evidence is only used for the surrounding
        // language, never as the value itself.
        let lexical_scope = q.coverage(&passage) & !name_terms;
        let translated = direct
            && !same
            && meaning.boost >= 36
            && (!q.roles.is_empty() || named || lexical_scope != 0)
            && semantic::sentence_support(
                &mut checks,
                q.intent.attribute.as_deref().unwrap_or(&q.intent.topic),
                &passage,
            );
        let attributed = verified
            || direct
                && !translated
                && (!same || q.supports_focus(&passage) && q.intent.action)
                && q.intent.person.is_none()
                && meaning.boost >= 14
                && (known == 0 || scoped != 0)
                && (q.roles.is_empty() || role.is_none() || q.preferred(role))
                && semantic_checks < 3
                && {
                    semantic_checks += 1;
                    semantic::joint_support(
                        &mut checks,
                        query,
                        q.intent.attribute.as_deref().unwrap_or(&q.intent.topic),
                        &passage,
                    )
                };
        let topical_hits = topics & lexical_scope;
        let object_supported = attributed
            || (translated || on_topic || action)
                && q.supported_object(
                    &passage,
                    name_terms,
                    indexed,
                    q.preferred(role) || named,
                    translated,
                );
        // A shared employer and a verb are not evidence of an absent
        // object. Keep open-ended prompts and comparisons out of this gate.
        if direct
            && !verified
            && same
            && missing != 0
            && (!q.nouns_supported(&passage, name_terms)
                || !q.supports_focus(&passage) && topical_hits.count_ones() < 2)
        {
            continue;
        }
        let missing_attribute = direct
            && !same
            && !q.supports_focus(&passage)
            && missing != 0
            && !attributed
            && !translated;
        let mut supported = attributed;
        let unanchored = precise && hits.is_empty() && meaning.boost < 14 && !verified;
        if !object_supported || missing_attribute || unanchored {
            // Reserve the extra work for actual translations. A short or
            // language-neutral title alone cannot justify a missing field.
            if q.multi
                || !q.strict
                || q.intent.literal
                || q.intent.person.is_some()
                || !q.opposite_language(&passage)
                || known != 0 && scoped == 0
                || !q.roles.is_empty() && role.is_some() && !q.preferred(role)
                || q.facts.constrained()
                    && (!q.facts.unbound_value() || !q.facts.supports(&passage))
                || translation_checks == 4
            {
                continue;
            }
            translation_checks += 1;
            if !semantic::corroborates(&mut checks, query, &q, &passage, name_terms) {
                continue;
            }
            supported = true;
        }
        if q.strict && !q.facts.constrained() && !action && !supported {
            let topical = lexical_scope;
            let focus = topics;
            let matches = topical_hits;
            let contextual = topical.count_ones() >= 2 && (matches != 0 || focus == 0);
            let topical_translation = translated
                || !q.intent.literal
                    && (matches != 0 || q.intent.attribute.is_none())
                    && (q.preferred(role) || named)
                    && meaning.boost >= 36
                    && (!same || q.intent.attribute.is_none());
            // The action and object can identify evidence even when
            // the answer names an instrument rather than its category.
            let evidence = contextual
                && (q.intent.head.is_none()
                    || q.intent.action && same && matches != 0
                    || matches.count_ones() >= 2);
            // A broad action may appear in several files. Require a
            // second concept when the source has not been specified.
            if !q.multi
                && !topical_translation
                && !named
                && (q.roles.is_empty() || !same && !q.preferred(role) && topical.count_ones() < 2)
                && focus.count_ones() >= 2
                && matches.count_ones() < 2
                && !(q.intent.action
                    && topical & q.coverage(&q.intent.predicates) != 0
                    && (matches != 0 || q.preferred(role)))
            {
                continue;
            }
            if !q.supports_focus(&passage)
                && (q.intent.literal || !evidence && !topical_translation)
            {
                continue;
            }
            if !topical_translation && (topical == 0 || (focus != 0 && matches == 0)) {
                continue;
            }
            if q.intent.literal && !scope.is_empty() && scoped == 0 {
                continue;
            }
            if q.intent.literal && focus.count_ones() >= 3 && matches.count_ones() < 2 {
                continue;
            }
        }
        // The two sources may express either side in different units
        // or supply distinct parts. Never require both to contain the
        // requested result of a calculation.
        let backed = q.grounded_value(&passage, name_terms)
            || aligned
            || bound_value && exact_subject
            || verified
                && known == 0
                && names.is_empty()
                && q.facts.constrained()
                && !q.facts.requires_field()
                && !q.facts.metric()
                && (cross || relevant_topic != 0 || signal.boost >= 48)
            || (q.strict
                && named
                && role.is_some_and(|r| r == JOB || r == PREP)
                && q.facts.constrained()
                && q.intent.person.is_none()
                && known == scoped
                && q.facts.supports(&passage)
                && q.has_scoped_statement(&passage, name_terms));
        if !backed && (!q.multi || q.lookup) {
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
        if !q.multi
            && (q.facts.constrained() || q.strict && q.intent.literal)
            && !names.is_empty()
            && !named
            && !personal_side
        {
            continue;
        }
        if !q.multi
            && (q.facts.constrained() || q.strict && q.intent.literal)
            && !q.compare
            && q.roles.len() == 1
            && role.is_some()
            && !q.preferred(role)
            && !(aligned
                && cross
                && known == 0
                && !first_roles.values().any(|r| q.preferred(Some(r))))
            && !(named && role == Some(CV) && q.roles.contains(&PREP))
        {
            continue;
        }
        // Prefer the named organization at the document level. Repeating
        // its heading on every line does not earn extra passage points.
        let bonus = 20 * usize::from(q.preferred(role))
            + 36 * usize::from(q.compare && named)
            + 16 * page_scope.count_ones() as usize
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
        let field_evidence = q.multi
            && (q.facts.constrained() || q.intent.attribute.is_some())
            && backed
            && q.supports_focus(&passage);
        let score =
            score + 72 * usize::from(field_evidence) + signal.boost + 36 * usize::from(verified);
        let mut clauses = meaning.clauses;
        if q.multi && !q.lookup && (signal.strong || signal.boost >= 10) {
            clauses |= 1 << 7;
        }
        let selected = source(id, name, page, passage);
        if (q.multi || q.strict && !q.facts.constrained() && !q.intent.literal)
            && text.len() > selected.text.len()
        {
            originals.insert(selected.id.clone(), text);
        }
        candidates.push((
            (score + bonus)
                .saturating_sub(usize::from(role == Some(ARCHIVE) && !q.historical) * 46),
            selected,
            role,
            entities,
            clauses,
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
                // Prioritize distinct original sources over a second page
                // of the same file when more than one document is needed.
                let current = *role == Some(CV) || *role == Some(JOB) || *role == Some(PREP);
                let missing = current && !selected.iter().any(|(_, _, r, ..)| r == role);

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
                    + 168 * usize::from(new_role)
                    + 116
                        * usize::from(
                            q.multi
                                && missing
                                && !q.multiple
                                && !q.historical
                                && (preferred
                                    || *role != Some(PREP)
                                    || related
                                    || q.roles.len() < 2),
                        )
                    + 65 * usize::from(q.multi && new_doc && !current && *role != Some(ARCHIVE))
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
    // Do not fill the context with the next N pages indiscriminately.
    // Keep the original three in order. A compound question can use a
    // complementary excerpt or a close alternative for an ambiguous role.
    // Let close alternatives keep their own short excerpts without
    // displacing the sentence around a primary piece of evidence.
    // A longer cross-language comparison can involve three different
    // topic windows. Never increase a direct lookup's context budget.
    let max_evidence = if q.multi && !q.lookup { 7200 } else { 4200 };
    const MAX_SUPPLEMENTARY: usize = 5;
    let mut result = Vec::<Source>::new();
    let mut covered = 0u32;
    let mut size = 0;
    let mut best_by_role = std::collections::HashMap::new();
    for (i, (score, source, role, _, clauses)) in candidates.into_iter().enumerate() {
        let terms = q
            .matches(&source.text)
            .iter()
            .fold(0, |mask, (_, m)| mask | m);
        let len = source.text.chars().count();
        if i >= PAGE_LIMIT {
            if !q.multi || result.len() >= PAGE_LIMIT + MAX_SUPPLEMENTARY {
                break;
            }
            // Preserve a second relevant span in a compound comparison,
            // even if an extra source has already supplied a first span.
            // Do not let a long file monopolize the remaining budget.
            if result.len() >= 5 {
                let mut counts = std::collections::HashMap::new();
                for s in result.iter().chain(std::iter::once(&source)) {
                    *counts.entry(&s.document_id).or_insert(0) += 1;
                }
                if q.lookup || counts.len() < 3 || counts.values().any(|&n| n > 2) {
                    continue;
                }
                // A fourth source may contribute independent evidence.
                // Beyond six excerpts require a clause match or a topical
                // link to an already selected file. Keep the same budget.
                if result.len() >= 6
                    && (counts.len() < 4
                        || clauses == 0
                            && score < 10
                            && !(terms & !name_terms != 0
                                && (q.preferred(role) || counts[&source.document_id] == 2)))
                {
                    continue;
                }
            }
            if size + len > max_evidence
                || role == Some(ARCHIVE) && !q.historical
                || result.iter().any(|s| s.text == source.text)
            {
                continue;
            }
            let fills_gap = terms & !covered & !name_terms != 0;
            let competitive = best_by_role
                .get(&role)
                .is_some_and(|best| score * 4 >= *best);
            let complementary_source = score > 0
                && (!q.lookup
                    && !result
                        .iter()
                        .any(|other| other.document_id == source.document_id)
                    || role.is_some_and(|r| r == JOB || r == CV || r == PREP)
                        && !best_by_role.contains_key(&role));
            let peer = !q.lookup
                && result.iter().any(|other| {
                    source.document_id == other.document_id && source.page != other.page
                });
            let supported = !q.lookup && terms & !name_terms != 0 && score > 0;
            let alternative = !q.lookup && clauses != 0
                || supported
                || complementary_source
                || peer && score > 0 && (competitive || q.preferred(role) || terms != 0)
                || !q.lookup
                    && score > 0
                    && q.preferred(role)
                    && result
                        .iter()
                        .all(|other| other.document_id != source.document_id)
                || competitive
                    && (q.preferred(role)
                        || role.is_some_and(|r| r == JOB || r == CV || r == PREP));
            if !fills_gap && !alternative {
                continue;
            }
        }
        best_by_role.entry(role).or_insert(score);
        size += len;
        covered |= terms;
        result.push(source);
    }
    // File names and a shared role can support topical ranking, not a
    // requested attribute. Allow a translation of a general subject
    // only with independent semantic support in two different PDFs.
    // A computed difference need not exist in the source material,
    // but a named field (e.g. salary or visa) must still occur there.
    if q.multi
        && !q.lookup
        && q.facts.requires_field()
        && !q.intent.separate_predicates
        && !result.iter().any(|s| q.facts.mentions_field(&s.text))
    {
        result.clear();
    }
    if q.multi && q.lookup {
        if let Some(topic) = q.intent.attribute.as_deref() {
            if !result.iter().any(|page| q.supports_focus(&page.text)) {
                let excerpts: Vec<_> = result
                    .iter()
                    .filter_map(|s| Some((s.document_id.as_deref()?, s.text.as_str())))
                    .collect();
                if q.intent.literal
                    || q.facts.constrained()
                    || !semantic::translated_topic(topic, &excerpts)
                {
                    result.clear();
                }
            }
        }
    }
    // Spend unused room on context around the selected evidence, not
    // extra files. Expanding after validation cannot satisfy an absent
    // field with an unrelated number from the edge of the page.
    if (q.multi
        && result
            .iter()
            .any(|page| page.document_id != result[0].document_id))
        || (q.strict && !q.facts.constrained() && !q.intent.literal)
    {
        let mut remaining = max_evidence.saturating_sub(size);
        let count = result.len();
        for (i, page) in result.iter_mut().enumerate() {
            let Some(original) = originals.get(&page.id) else {
                continue;
            };
            let old = page.text.chars().count();
            // Single lookups retain their original per-passage limit.
            let cap = if count == 1 { MAX_CHARS } else { 1400 };
            let limit = (old + remaining / (count - i)).min(cap);
            if limit <= old {
                continue;
            }
            let longer = expand_excerpt(original, &page.text, limit);
            if let Some(longer) = longer {
                remaining -= longer.chars().count() - old;
                page.text = longer;
            }
        }
    }
    Ok(result)
}

// Always preserve the exact, already ranked excerpt, including UTF-8
// boundaries. Distribute context on either side, then use any spare
// space when one side reaches the page edge.
fn expand_excerpt(text: &str, excerpt: &str, limit: usize) -> Option<String> {
    let core = excerpt.strip_prefix("… ").unwrap_or(excerpt);
    let core = core.strip_suffix(" …").unwrap_or(core);
    let (left, right) = text.split_once(core)?;
    if left.contains(core) || right.contains(core) {
        return None;
    }
    let old = excerpt.chars().count();
    let room = limit.checked_sub(core.chars().count() + 4)?;
    if room < 12 {
        return None;
    }
    if text.chars().count() <= limit {
        return Some(text.to_owned());
    }
    let before = left.chars().count();
    let after = right.chars().count();
    let extra_left = before.min((room / 2).max(room.saturating_sub(after)));
    let extra_right = after.min(room - extra_left);
    let start = left
        .char_indices()
        .nth(before - extra_left)
        .map_or(left.len(), |(n, _)| n);
    let end = right
        .char_indices()
        .nth(extra_right)
        .map_or(right.len(), |(n, _)| n);
    let prefix = if start == 0 {
        left
    } else {
        left[start..]
            .split_once(char::is_whitespace)
            .map_or("", |(_, tail)| tail)
    };
    let suffix = if end == right.len() {
        right
    } else {
        right[..end]
            .rsplit_once(char::is_whitespace)
            .map_or("", |(head, _)| head)
    };
    let a = if start == 0 { "" } else { "… " };
    let b = if end == right.len() { "" } else { " …" };
    let expanded = format!("{a}{prefix}{core}{suffix}{b}");
    (expanded.chars().count() > old).then_some(expanded)
}

#[cfg(test)]
mod context_tests {
    use super::expand_excerpt;
    #[test]
    fn interview_value_search_recentres_on_evidence_and_respects_the_text_limit() {
        let q = super::Question::new("What is the annual salary?");
        let page = format!(
            "Annual salary review. {} Annual salary is 37000 EUR. {}",
            "Background information. ".repeat(100),
            "More background. ".repeat(100)
        );
        let excerpt = super::locate_value(&page, &q, 0).unwrap();
        assert!(excerpt.contains("Annual salary is 37000 EUR"));
        assert!(excerpt.chars().count() <= super::MAX_CHARS);
        assert!(page.contains(excerpt.trim_matches('…').trim()));
        let no_amount = page.replace("37000 EUR", "reviewed every 6 months");
        assert!(super::locate_value(&no_amount, &q, 0).is_none());
    }

    #[test]
    fn interview_english_possessives_preserve_the_full_organization() {
        for word in ["Vale's", "Vale’s"] {
            let question = format!("What is Cedar {word} training budget?");
            assert_eq!(super::named_subjects(&question), ["cedar vale"]);
            assert_eq!(super::lookup::entities(&question), ["cedar", "vale"]);
        }
    }

    #[test]
    fn interview_context_preserves_utf8_and_the_selected_span() {
        let text = "Árbol 🧭 validación mensual. Las cifras de revisión incluyen 68 plazas para el grupo de tarde.";
        let quote = "… Las cifras de revisión …";
        for limit in 0..110 {
            if let Some(excerpt) = expand_excerpt(text, quote, limit) {
                assert!(excerpt.chars().count() <= limit);
                assert!(excerpt.contains("Las cifras de revisión"));
                assert!(text.contains(excerpt.trim_start_matches("… ").trim_end_matches(" …")));
            }
        }
        assert_eq!(expand_excerpt(text, quote, 100).as_deref(), Some(text));
        assert!(expand_excerpt("Una vez. Una vez.", "… Una vez. …", 60).is_none());
    }

    #[test]
    fn interview_an_empty_page_cannot_score_even_as_a_translation() {
        let q = super::Question::new("¿Cómo organizamos las guardias?");
        assert!(super::passage(
            "  \n\t ",
            &q,
            &[],
            &[1; 32],
            super::semantic::Match::default(),
            true
        )
        .is_none());
        let provisional = super::passage(
            "Several staff worked overnight.",
            &q,
            &[],
            &[1; 32],
            super::semantic::Match::default(),
            true,
        )
        .unwrap();
        assert_eq!(provisional.0, 0);
    }
    #[test]
    fn interview_a_past_event_in_the_body_does_not_make_an_archived_document() {
        assert_ne!(
            super::document_role(
                "brief.pdf",
                "Project brief for the new team. The former owner worked remotely."
            ),
            Some(super::ARCHIVE)
        );
        assert_eq!(
            super::document_role("archived.pdf", "Current team"),
            Some(super::ARCHIVE)
        );
    }

    #[test]
    fn two_orders_agree_before_either_wins_alone() {
        assert_eq!(super::combined(vec![4, 2], vec![2, 7]), [2, 4, 7]);
        assert_eq!(super::combined(vec![4, 2], Vec::new()), [4, 2]);
        let text = "word ".repeat(250);
        let pieces = super::pieces(&text);
        assert_eq!(pieces.join(" "), text.trim_end());
        assert!(pieces.len() == 3 && pieces.iter().all(|piece| piece.len() <= super::PIECE_BYTES));
    }

    #[test]
    fn interview_a_folio_is_not_a_measurement() {
        assert_eq!(
            super::without_folio("Capacity unknown.\n3", 3),
            "Capacity unknown."
        );
        assert_eq!(super::without_folio("Capacity:\n3", 3), "Capacity:\n3");
        assert_eq!(
            super::without_folio("Cost confirmed.\n125", 3),
            "Cost confirmed.\n125"
        );
    }
}
