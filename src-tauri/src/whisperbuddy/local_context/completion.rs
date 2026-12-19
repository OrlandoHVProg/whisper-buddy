//! Complete the selected passages before they reach the model. Search works on
//! small fragments, so a constant, shared state or a helper in another file may
//! share no word with the question. Follow only what the verified code uses.
use super::{
    files, graphify, graphify_evidence, index_error, read_candidate, still_allowed, Candidate,
    ContextHit, Index, Kind, Result, SearchScope, CANDIDATE_COLUMNS,
};
use crate::whisperbuddy::providers;
use rusqlite::{params, Connection};
use std::{
    collections::{HashMap, VecDeque},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Instant,
};

const MAX_IMPORTERS: usize = 2;
const MAX_ADDED: usize = 4;
const MAX_HITS: usize = 8;
const EXTENSIONS: [&str; 5] = ["ts", "tsx", "js", "jsx", "mjs"];

#[derive(Debug, PartialEq)]
struct Import {
    /// Name exported by the module. None stands for its default export.
    exported: Option<String>,
    local: String,
    /// Path inside the repository, without extension.
    module: PathBuf,
}

fn script(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| EXTENSIONS.contains(&s))
        && !graphify::is_test_path(path)
}

fn resolve(importer: &Path, specifier: &str) -> Option<PathBuf> {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return None;
    }
    let mut path = importer.parent()?.to_path_buf();
    for part in Path::new(specifier).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !path.pop() {
                    return None;
                }
            }
            Component::Normal(name) => path.push(name),
            _ => return None,
        }
    }
    if path.extension().and_then(|s| s.to_str()).is_some_and(|s| EXTENSIONS.contains(&s)) {
        path.set_extension("");
    }
    Some(path)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$')).filter(|w| !w.is_empty())
}

/// Imports in source order, values first. An imported type can be the contract
/// that the code relies on, such as the methods of a store it receives.
fn imports(path: &Path, text: &str) -> Vec<Import> {
    let mut found = Vec::new();
    let mut types = Vec::new();
    let mut statement = String::new();
    for (line, code) in graphify_evidence::code_lines(path, text) {
        if statement.is_empty() && !code.starts_with("import ") {
            continue;
        }
        statement.push_str(line);
        statement.push(' ');
        // The module name is the only string in an import statement.
        let Some((names, rest)) = statement.split_once(" from ") else {
            if statement.len() > files::MAX_FRAGMENT_CHARS || code.contains(';') {
                statement.clear();
            }
            continue;
        };
        let module = rest.split(['\'', '"']).nth(1).and_then(|s| resolve(path, s));
        let names = names.trim_start_matches("import ").trim();
        if let Some(module) = module {
            let (names, only_types) = names.strip_prefix("type ").map_or((names, false), |names| (names, true));
            let (default, named) = names.split_once('{').unwrap_or((names, ""));
            let default = default.trim().trim_end_matches(',').trim();
            if !default.is_empty() && words(default).eq([default]) {
                let import = Import { exported: None, local: default.into(), module: module.clone() };
                if only_types { &mut types } else { &mut found }.push(import);
            }
            for name in named.trim_end_matches('}').split(',') {
                let parts: Vec<_> = words(name).collect();
                let (parts, is_type) = match &parts[..] {
                    ["type", rest @ ..] if !rest.is_empty() => (rest, true),
                    all => (all, only_types),
                };
                let (exported, local) = match *parts {
                    [name] => (name, name),
                    [name, "as", local] => (name, local),
                    _ => continue,
                };
                let import = Import {
                    exported: Some(exported.into()), local: local.into(), module: module.clone(),
                };
                if is_type { &mut types } else { &mut found }.push(import);
            }
        }
        statement.clear();
    }
    found.append(&mut types);
    found
}

/// A call, a constant and a function passed as a value are all uses.
fn uses(path: &Path, text: &str, name: &str) -> bool {
    let mut importing = false;
    graphify_evidence::code_lines(path, text).any(|(_, code)| {
        importing |= code.starts_with("import ");
        let used = !importing && code.match_indices(name).any(|(i, _)| {
            let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
            !code[..i].ends_with(word) && !code[i + name.len()..].starts_with(word)
                && (!code[..i].ends_with('.') || code[..i].ends_with("..."))
        });
        importing &= !code.contains(" from ") && !code.contains(';');
        used
    })
}

/// Name declared by a line at the top level of a JS/TS module.
fn declaration(code: &str) -> Option<&str> {
    // Declarations inside a routine belong to it, not to the module.
    if code.starts_with(char::is_whitespace) {
        return None;
    }
    let mut words = words(code)
        .skip_while(|w| matches!(*w, "export" | "default" | "declare" | "abstract" | "async"));
    matches!(words.next(), Some("function" | "const" | "let" | "var" | "class" | "enum" | "interface" | "type"))
        .then(|| words.next()).flatten()
}

/// Everything a passage declares for the rest of its module or its importers.
pub(in crate::whisperbuddy) fn declarations(path: &Path, text: &str) -> Vec<String> {
    if !script(path) {
        return Vec::new();
    }
    graphify_evidence::code_lines(path, text)
        .filter_map(|(_, code)| declaration(&code).map(str::to_owned)).collect()
}

fn declares(path: &Path, text: &str, name: Option<&str>) -> bool {
    graphify_evidence::code_lines(path, text).any(|(_, code)| match name {
        Some(name) => declaration(&code) == Some(name),
        None => code.starts_with("export default "),
    })
}

fn passages(connection: &Connection, source: &str, path: &Path) -> Result<Vec<Candidate>> {
    connection
        .prepare_cached(&format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_sources s
             JOIN local_files f ON f.source_id=s.root_id JOIN local_fragments g ON g.file_id=f.id
             WHERE s.id=?1 AND f.path=?2 ORDER BY g.start_line,g.rowid"
        ))
        .map_err(index_error)?
        .query_map(params![source, path.to_str()], read_candidate)
        .map_err(index_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(index_error)
}

fn module(connection: &Connection, source: &str, module: &Path) -> Result<Vec<Candidate>> {
    for base in [module.to_path_buf(), module.join("index")] {
        for extension in EXTENSIONS {
            let mut path = base.clone().into_os_string();
            path.push(".");
            path.push(extension);
            let rows = passages(connection, source, Path::new(&path))?;
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
    }
    Ok(Vec::new())
}

fn covers(hit: &ContextHit, other: &ContextHit) -> bool {
    hit.source_id == other.source_id && hit.path == other.path
        && hit.start_line <= other.start_line && hit.end_line >= other.end_line
}

type Checks = HashMap<String, Option<Arc<files::GitInfo>>>;

struct Completion<'a> {
    connection: Connection,
    scope: SearchScope<'a>,
    question: &'a str,
    cloud: bool,
    checks: Checks,
    added: usize,
}

impl Completion<'_> {
    /// Current text of an authorized file, if the index still describes it.
    fn verified(&mut self, candidate: &Candidate) -> Result<Option<files::IndexedFile>> {
        if still_allowed(&self.connection, &candidate.source.id, self.scope, self.cloud)?.is_none() {
            return Ok(None);
        }
        Ok(files::verify(&candidate.source, &candidate.hit.relative_path, &mut self.checks)
            .filter(|file| file.revision == candidate.hit.revision))
    }

    /// Join the pieces of a small code file, including any that search left out.
    fn whole_files(&mut self, hits: &mut Vec<ContextHit>) -> Result<()> {
        let mut i = 0;
        while i < hits.len() {
            let (source, path) = (hits[i].source_id.clone(), hits[i].relative_path.clone());
            i += 1;
            if hits[i - 1].kind != Kind::Git || !files::is_code(&path) {
                continue;
            }
            // Keep the identity of the piece that the question is about.
            let asked = |h: &ContextHit| h.heading.as_deref()
                .is_some_and(|name| words(self.question).any(|w| w.eq_ignore_ascii_case(name)));
            let pieces: Vec<_> = hits.iter()
                .filter(|h| h.source_id == source && h.relative_path == path).collect();
            let lead = pieces.iter().find(|h| asked(h))
                .or_else(|| pieces.iter().find(|h| h.text.contains("return ") || h.text.contains("=>")))
                .unwrap_or(&pieces[0]);
            let (heading, allow) = (lead.heading.clone(), lead.allow_cloud);
            let rows = passages(&self.connection, &source, &path)?;
            let Some(mut candidate) = rows.iter().find(|p| p.hit.heading == heading).or(rows.first()).cloned()
            else { continue };
            let Some(file) = self.verified(&candidate)? else { continue };
            if !candidate.align_file(&file.text) {
                continue;
            }
            candidate.hit.allow_cloud = allow;
            candidate.hit.commit = file.commit;
            candidate.hit.dirty = candidate.hit.commit.is_none();
            hits[i - 1] = candidate.hit;
            let mut position = 0;
            hits.retain(|h| {
                position += 1;
                position == i || h.source_id != source || h.relative_path != path
            });
        }
        Ok(())
    }

    /// The other sections of a small note may hold its exception or its draft.
    fn whole_notes(&mut self, hits: &mut Vec<ContextHit>) -> Result<()> {
        let mut files: Vec<_> = hits.iter().filter(|h| h.kind == Kind::Obsidian)
            .map(|h| (h.source_id.clone(), h.relative_path.clone())).collect();
        files.dedup();
        for (source, path) in files {
            let rows = passages(&self.connection, &source, &path)?;
            if rows.iter().map(|p| p.hit.text.chars().count()).sum::<usize>() > files::MAX_FRAGMENT_CHARS {
                continue;
            }
            for row in rows {
                if hits.len() < MAX_HITS && !hits.iter().any(|h| covers(h, &row.hit)) {
                    if let Some(file) = self.verified(&row)? {
                        let mut hit = row.hit;
                        hit.commit = file.commit;
                        let after = hits.iter().rposition(|h| h.source_id == source && h.relative_path == path)
                            .map_or(hits.len(), |i| i + 1);
                        hits.insert(after, hit);
                    }
                }
            }
        }
        Ok(())
    }

    /// Append a declaration. A full shortlist only gives up passages that
    /// would not be sent.
    fn add(&mut self, hits: &mut Vec<ContextHit>, mut candidate: Candidate) -> Result<bool> {
        if hits.iter().any(|h| covers(h, &candidate.hit)) {
            return Ok(false);
        }
        let Some(file) = self.verified(&candidate)? else { return Ok(false) };
        candidate.hit.commit = file.commit;
        candidate.hit.dirty = candidate.hit.commit.is_none();
        let start = candidate.hit.start_line;
        if !candidate.align_file(&file.text) && !candidate.align_api(&file.text)
            && !candidate.align_routine(&file.text, true) {
            candidate.complete_body(&file.text, start);
        }
        if hits.len() >= MAX_HITS {
            let mut sent: Vec<_> = hits.iter().cloned().map(Into::into).collect();
            providers::select_technical_sources(self.question, &mut sent);
            let Some(i) = hits.iter().rposition(|h| !sent.iter().any(|s| s.id == h.id)) else {
                return Ok(false);
            };
            hits.remove(i);
        }
        hits.push(candidate.hit);
        self.added += 1;
        Ok(true)
    }

    /// Add what the leading files use and do not show: their own constants and
    /// state, what they import, and then what those helpers import.
    fn dependencies(&mut self, hits: &mut Vec<ContextHit>, deadline: Instant) -> Result<()> {
        let mut queue: VecDeque<(String, PathBuf)> = VecDeque::new();
        for hit in hits.iter().filter(|h| h.kind == Kind::Git && script(&h.relative_path)) {
            let file = (hit.source_id.clone(), hit.relative_path.clone());
            if queue.len() < MAX_IMPORTERS && !queue.contains(&file) {
                queue.push_back(file);
            }
        }
        while let Some((source, path)) = queue.pop_front() {
            let own = passages(&self.connection, &source, &path)?;
            let Some(first) = own.first() else { continue };
            let Some(file) = self.verified(first)? else { continue };
            let used = |hits: &[ContextHit], name: &str| hits.iter()
                .any(|h| h.source_id == source && h.relative_path == path && uses(&path, &h.text, name));
            let local = own.into_iter().filter(|p| p.hit.heading.as_deref()
                .is_some_and(|name| declares(&path, &p.hit.text, Some(name)) && used(hits, name)));
            for candidate in local.collect::<Vec<_>>() {
                if self.added == MAX_ADDED || Instant::now() >= deadline {
                    return Ok(());
                }
                self.add(hits, candidate)?;
            }
            for import in imports(&path, &file.text) {
                if self.added == MAX_ADDED || Instant::now() >= deadline {
                    return Ok(());
                }
                if !used(hits, &import.local) {
                    continue;
                }
                let Some(candidate) = module(&self.connection, &source, &import.module)?.into_iter()
                    .find(|p| script(&p.hit.relative_path)
                        && declares(&p.hit.relative_path, &p.hit.text, import.exported.as_deref()))
                else { continue };
                let helper = candidate.hit.relative_path.clone();
                if self.add(hits, candidate)? {
                    queue.push_back((source.clone(), helper));
                }
            }
        }
        Ok(())
    }
}

impl Index {
    /// Whatever is ready before the deadline is kept.
    pub(in crate::whisperbuddy) fn complete(
        &self,
        scope: SearchScope<'_>,
        question: &str,
        cloud: bool,
        mut hits: Vec<ContextHit>,
        supplement: bool,
        deadline: Instant,
    ) -> Vec<ContextHit> {
        if supplement {
            if let Ok(Some(enriched)) = self.supplement(scope, question, cloud, hits.clone(), deadline) {
                hits = enriched;
            }
        }
        let completed = self.open().and_then(|mut connection| {
            connection
                .progress_handler(500, Some(move || Instant::now() >= deadline))
                .map_err(index_error)?;
            let mut step = Completion { connection, scope, question, cloud, checks: HashMap::new(), added: 0 };
            step.whole_files(&mut hits)?;
            step.whole_notes(&mut hits)?;
            step.dependencies(&mut hits, deadline)
        });
        if let Err(error) = completed {
            log::debug!("The selected passages were not completed: {error}");
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_value_imports_and_the_names_that_code_uses() {
        let path = Path::new("shop/core/quote.ts");
        let text = "import { round, type Unit, MAX as TOP } from './money';\nimport type { Box } from './box';\n\
            import {\n  label,\n} from \"../text/label.js\";\nimport rates from './rates';\nimport { z } from 'zod';\n\
            // import { old } from './old';\nexport function cost(n: number) {\n  const step = rates.step;\n\
            \x20 return [n].map(round).filter(v => v < TOP).concat(box.label(n));\n}";
        let found = imports(path, text);
        let names: Vec<_> = found.iter().map(|i| (i.exported.as_deref(), i.local.as_str(), i.module.to_str().unwrap())).collect();
        assert_eq!(names, [
            (Some("round"), "round", "shop/core/money"), (Some("MAX"), "TOP", "shop/core/money"),
            (Some("label"), "label", "shop/text/label"), (None, "rates", "shop/core/rates"),
            (Some("Unit"), "Unit", "shop/core/money"), (Some("Box"), "Box", "shop/core/box"),
        ]);
        let used: Vec<_> = found.iter().filter(|i| uses(path, text, &i.local)).map(|i| i.local.as_str()).collect();
        assert_eq!(used, ["round", "TOP", "rates"]);
        for (code, name, yes) in [
            ("export async function load(id) {}", Some("load"), true),
            ("export const LIMIT = 4;", Some("LIMIT"), true),
            ("export function f() {\n  const LIMIT = 4;\n}", Some("LIMIT"), false),
            ("export interface Load { id: string }", Some("Load"), true),
            ("export default { step: 4 };", None, true),
        ] {
            assert_eq!(declares(path, code, name), yes, "{code}");
        }
    }
}
