use super::{
    files, index_error, params, read_source, Index, Kind, LocalSource, Result, Scope, SearchScope,
    VocabularyCandidate, SCOPE_FILTER,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const MAX_TERMS: usize = 12;
const MAX_NOTE_READS: usize = 6;
const MAX_NOTE_LOOKUPS: usize = 8;

pub(super) struct PermissionChange<'a>(&'a AtomicU64);

impl Drop for PermissionChange<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

impl Index {
    pub(in crate::whisperbuddy) fn vocabulary_revision(&self) -> Arc<AtomicU64> {
        self.vocabulary_revision.clone()
    }

    /// Called with the index writer lock held. An odd generation marks a write in progress.
    pub(super) fn vocabulary_permission_change(&self) -> PermissionChange<'_> {
        self.vocabulary_revision.fetch_add(1, Ordering::AcqRel);
        PermissionChange(&self.vocabulary_revision)
    }

    /// An ASR bias may become part of provider context, so require a current cloud grant.
    /// Use the existing index to select a few notes, then verify their bytes before
    /// reading explicit aliases. This runs in the preparation worker, not the audio loop.
    pub(in crate::whisperbuddy) fn vocabulary_candidates(
        &self,
        scope: SearchScope<'_>,
        title: &str,
        brief: Option<&str>,
    ) -> Result<Vec<VocabularyCandidate>> {
        let revision = self.vocabulary_revision.load(Ordering::Acquire);
        if revision % 2 != 0 || !self.path.exists() {
            return Ok(Vec::new());
        }
        let connection = self.open()?;
        let mut sources = connection
            .prepare(&format!(
                "SELECT s.id,s.kind,s.label,s.path,s.scope_kind,s.scope_id,s.allow_cloud,
                       s.updated_at,s.error,0,s.single_file,s.root_id,s.whole_files
                 FROM local_sources s WHERE {SCOPE_FILTER} AND s.allow_cloud=1 AND s.error IS NULL
                 ORDER BY s.scope_kind='meeting' DESC,s.label,s.id"
            ))
            .map_err(index_error)?
            .query_map(
                params![scope.meeting_id, scope.profile, scope.project],
                read_source,
            )
            .map_err(index_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(index_error)?;

        let title = title.chars().take(160).collect::<String>();
        let brief = brief
            .unwrap_or_default()
            .chars()
            .take(384)
            .collect::<String>();
        let seeds = Seeds::new(&title, &brief);
        sources.sort_by_cached_key(|source| {
            std::cmp::Reverse((
                matches!(source.scope, Scope::Meeting(_)),
                seeds.score(name_prefix(&source.label)),
            ))
        });
        let mut direct_named = sources.iter().filter(|source| {
            matches!(source.scope, Scope::Meeting(_))
                && (source.kind == Kind::Git || source.single_file)
                && valid_name(name_prefix(&source.label))
        });
        let single_direct = direct_named
            .next()
            .filter(|_| direct_named.next().is_none());
        let expression = seeds.expression();
        let mut direct_note = connection
            .prepare_cached("SELECT path,revision FROM local_files WHERE source_id=?1 LIMIT 1")
            .map_err(index_error)?;
        let mut matching_notes = connection
            .prepare_cached(
                "SELECT f.path,f.revision FROM local_fts
             JOIN local_fragments g ON g.rowid=local_fts.rowid
             JOIN local_files f ON f.id=g.file_id
             WHERE local_fts MATCH ?1 AND f.source_id=?2
             ORDER BY bm25(local_fts,5.0,0.0,1.0,0.0) LIMIT ?3",
            )
            .map_err(index_error)?;
        let read_note = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(PathBuf, String)> {
            Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?))
        };
        let mut candidates = Vec::new();
        let mut roots = HashSet::new();
        let mut note_reads = 0usize;
        let mut note_lookups = 0usize;
        let mut git_checks = HashMap::new();

        for source in sources
            .iter()
            .filter(|source| roots.insert(&source.root_id))
        {
            let direct = matches!(source.scope, Scope::Meeting(_));
            let name = name_prefix(&source.label);
            let score = seeds.score(name);
            if score > 0 || single_direct.is_some_and(|only| only.id == source.id) {
                push(&mut candidates, source, name, (score, 2));
            }
            if source.kind != Kind::Obsidian
                || note_reads == MAX_NOTE_READS
                || note_lookups == MAX_NOTE_LOOKUPS
            {
                continue;
            }
            let notes = if source.single_file && (direct || score > 0) {
                direct_note.query_map([&source.root_id], read_note)
            } else if let Some(expression) = &expression {
                matching_notes.query_map(params![expression, source.root_id, 12], read_note)
            } else {
                continue;
            }
            .map_err(index_error)?;
            note_lookups += 1;

            let mut paths = HashSet::new();
            for note in notes {
                let (path, indexed_revision) = note.map_err(index_error)?;
                if !paths.insert(path.clone()) {
                    continue;
                }
                note_reads += 1;
                if let Some(file) = files::verify(source, &path, &mut git_checks)
                    .filter(|file| file.revision == indexed_revision)
                {
                    let names = files::vocabulary_note_names(&path, &file.text);
                    let note_score = names
                        .iter()
                        .map(|name| seeds.score(name))
                        .max()
                        .unwrap_or(0);
                    // An alias needs an anchor even if its note is directly linked.
                    if note_score > 0 {
                        for name in names {
                            push(
                                &mut candidates,
                                source,
                                &name,
                                (seeds.score(&name), 1 + note_score),
                            );
                        }
                    }
                }
                if note_reads == MAX_NOTE_READS {
                    break;
                }
            }
        }

        if self.vocabulary_revision.load(Ordering::Acquire) != revision {
            return Ok(Vec::new());
        }
        candidates.sort_by(|(left, left_score), (right, right_score)| {
            right_score
                .cmp(left_score)
                .then_with(|| left.term.cmp(&right.term))
        });
        let mut seen = HashSet::new();
        Ok(candidates
            .into_iter()
            .map(|(candidate, _)| candidate)
            .filter(|candidate| seen.insert(candidate.term.to_lowercase()))
            .take(MAX_TERMS)
            .collect())
    }
}

pub(super) fn name_prefix(name: &str) -> &str {
    name.split_once(" — ")
        .map_or(name, |(prefix, _)| prefix)
        .trim()
}

fn ignored(word: &str) -> bool {
    matches!(
        word,
        "agenda"
            | "arquitectura"
            | "architecture"
            | "brief"
            | "daily"
            | "design"
            | "diseño"
            | "doc"
            | "docs"
            | "documentación"
            | "documentation"
            | "fuente"
            | "index"
            | "local"
            | "meet"
            | "meeting"
            | "nota"
            | "notas"
            | "notes"
            | "overview"
            | "plan"
            | "product"
            | "producto"
            | "project"
            | "projects"
            | "proyecto"
            | "proyectos"
            | "readme"
            | "repo"
            | "reunión"
            | "reunion"
            | "resumen"
            | "summary"
            | "test"
            | "tests"
    )
}

fn push(
    output: &mut Vec<(VocabularyCandidate, (u8, u8))>,
    source: &LocalSource,
    name: &str,
    priority: (u8, u8),
) {
    let name = name.trim();
    if !valid_name(name) {
        return;
    }
    output.push((
        VocabularyCandidate {
            term: name.to_owned(),
            source_id: source.id.clone(),
        },
        priority,
    ));
}

fn valid_name(name: &str) -> bool {
    name.len() <= 64
        && name.split_whitespace().count() <= 3
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == ' ' || ch == '-')
        && distinctive(name)
}

fn distinctive(name: &str) -> bool {
    words(name).any(|word| {
        word.chars().count() >= 2
            && word.chars().any(char::is_alphabetic)
            && !ignored(&word.to_lowercase())
    })
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn normalized(text: &str) -> String {
    format!(
        " {} ",
        words(text)
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
            .join(" ")
    )
}

struct Seeds {
    title: String,
    brief: String,
    keywords: Vec<String>,
}

impl Seeds {
    fn new(title: &str, brief: &str) -> Self {
        let mut unique = HashSet::new();
        let keywords = words(title)
            .chain(words(brief).filter(|word| word.starts_with(char::is_uppercase)))
            .map(str::to_lowercase)
            .filter(|word| {
                (3..=48).contains(&word.len()) && !ignored(word) && unique.insert(word.clone())
            })
            .take(8)
            .collect();
        Self {
            title: normalized(title),
            brief: normalized(brief),
            keywords,
        }
    }

    fn score(&self, name: &str) -> u8 {
        if !valid_name(name) {
            return 0;
        }
        let name = normalized(name);
        if self.title.contains(&name) {
            4
        } else if self.brief.contains(&name) {
            2
        } else {
            0
        }
    }

    fn expression(&self) -> Option<String> {
        (!self.keywords.is_empty()).then(|| {
            format!(
                "{{title metadata}} : ({})",
                self.keywords
                    .iter()
                    .map(|word| format!("\"{word}\""))
                    .collect::<Vec<_>>()
                    .join(" OR ")
            )
        })
    }
}
