//! Complete the selected passages before they reach the model. Search works on
//! small fragments, so a constant, shared state or a helper in another file may
//! share no word with the question. Follow only what the verified code uses.
use super::{
    files, graphify, parse_citation, graphify_evidence, index_error, read_candidate, still_allowed, Candidate,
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
/// What the leading passages use, and what anything else uses.
const MAX_ADDED: [usize; 2] = [6, 4];
const MAX_HITS: usize = 8;
/// A name can go through several index files before its declaration.
const MAX_FORWARDS: usize = 3;
const PROJECT_FILES: [&str; 4] = ["tsconfig.json", "jsconfig.json", "tsconfig.app.json", "tsconfig.base.json"];
const EXTENSIONS: [&str; 5] = ["ts", "tsx", "js", "jsx", "mjs"];

#[derive(Debug, PartialEq)]
struct Import {
    /// Name exported by the module. None stands for its default export.
    exported: Option<String>,
    local: String,
    /// The name of the module as the code writes it.
    module: String,
}

fn script(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| EXTENSIONS.contains(&s))
        && !graphify::is_test_path(path)
}

fn join(folder: &Path, specifier: &str) -> Option<PathBuf> {
    let mut path = folder.to_path_buf();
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

/// Where a project says that a name like `@/lib/rates` lives.
#[derive(Debug, PartialEq)]
struct Alias {
    prefix: String,
    suffix: String,
    /// Folder of the project file and the pattern to fill in.
    target: (PathBuf, String),
}

/// `paths` and `baseUrl` of a TypeScript or JavaScript project file.
fn aliases(folder: &Path, text: &str) -> Vec<Alias> {
    let Ok(project) = serde_json::from_str::<serde_json::Value>(&plain_json(text)) else {
        return Vec::new();
    };
    let options = &project["compilerOptions"];
    let base = options["baseUrl"].as_str();
    let folder = base.and_then(|base| join(folder, base)).unwrap_or_else(|| folder.to_path_buf());
    let alias = |pattern: &str, target: &str| {
        let (prefix, suffix) = pattern.split_once('*').unwrap_or((pattern, ""));
        Alias { prefix: prefix.into(), suffix: suffix.into(), target: (folder.clone(), target.into()) }
    };
    let mut found: Vec<_> = options["paths"].as_object().into_iter().flatten()
        .flat_map(|(pattern, targets)| targets.as_array().into_iter().flatten()
            .filter_map(|target| Some(alias(pattern, target.as_str()?))))
        .collect();
    found.sort_by_key(|alias| std::cmp::Reverse(alias.prefix.len()));
    if base.is_some() {
        found.push(alias("*", "*"));
    }
    found
}

/// Project files allow comments and trailing commas.
fn plain_json(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let skipped = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |i| i + 2)
        } else if c == '"' {
            let mut escaped = false;
            let end = rest.char_indices().skip(1)
                .find(|(_, c)| {
                    let closes = *c == '"' && !escaped;
                    escaped = *c == '\\' && !escaped;
                    closes
                })
                .map_or(rest.len(), |(i, _)| i + 1);
            plain.push_str(&rest[..end]);
            end
        } else {
            if matches!(c, '}' | ']') && plain.trim_end().ends_with(',') {
                plain.truncate(plain.trim_end().len() - 1);
            }
            plain.push(c);
            c.len_utf8()
        };
        rest = &rest[skipped..];
    }
    plain
}

/// Files that a module name can stand for, without extension.
fn resolve(importer: &Path, specifier: &str, aliases: &[Alias]) -> Vec<PathBuf> {
    if specifier.starts_with("./") || specifier.starts_with("../") || matches!(specifier, "." | "..") {
        return importer.parent().and_then(|folder| join(folder, specifier)).into_iter().collect();
    }
    aliases.iter().filter_map(|alias| {
        let name = specifier.strip_prefix(&alias.prefix)?.strip_suffix(&alias.suffix)?;
        join(&alias.target.0, &alias.target.1.replacen('*', name, 1))
    }).collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$')).filter(|w| !w.is_empty())
}

/// Names and module of each `import` or `export … from` statement.
fn statements(path: &Path, text: &str, opening: &[&str]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut statement = String::new();
    for (line, code) in graphify_evidence::code_lines(path, text) {
        if statement.is_empty() && !opening.iter().any(|word| code.starts_with(word)) {
            continue;
        }
        statement.push_str(line);
        statement.push(' ');
        // The module name is the only string in the statement.
        if let Some((names, rest)) = statement.split_once(" from ") {
            if let Some(module) = rest.split(['\'', '"']).nth(1) {
                let names = names.split_once(' ').map_or("", |(_, names)| names).trim();
                found.push((names.to_owned(), module.to_owned()));
            }
            statement.clear();
        } else if statement.len() > files::MAX_FRAGMENT_CHARS || code.contains(';')
            || (opening.contains(&"export {") && code.contains('}'))
        {
            statement.clear();
        }
    }
    found
}

/// Each name between braces: exported, local and whether it is only a type.
fn named(names: &str, only_types: bool) -> Vec<(String, String, bool)> {
    let Some((_, names)) = names.split_once('{') else { return Vec::new() };
    names.trim_end_matches('}').split(',').filter_map(|name| {
        let parts: Vec<_> = words(name).collect();
        let (parts, is_type) = match &parts[..] {
            ["type", rest @ ..] if !rest.is_empty() => (rest, true),
            all => (all, only_types),
        };
        match *parts {
            [name] => Some((name.into(), name.into(), is_type)),
            [name, "as", local] => Some((name.into(), local.into(), is_type)),
            _ => None,
        }
    }).collect()
}

/// Imports in source order, values first. An imported type can be the contract
/// that the code relies on, such as the methods of a store it receives.
fn imports(path: &Path, text: &str) -> Vec<Import> {
    let mut found = Vec::new();
    let mut types = Vec::new();
    for (names, module) in statements(path, text, &["import "]) {
        let (names, only_types) = names.strip_prefix("type ").map_or((&names[..], false), |names| (names, true));
        let default = names.split_once('{').map_or(names, |(default, _)| default).trim().trim_end_matches(',').trim();
        if !default.is_empty() && words(default).eq([default]) {
            let import = Import { exported: None, local: default.into(), module: module.clone() };
            if only_types { &mut types } else { &mut found }.push(import);
        }
        for (exported, local, is_type) in named(names, only_types) {
            let import = Import { exported: Some(exported), local, module: module.clone() };
            if is_type { &mut types } else { &mut found }.push(import);
        }
    }
    found.append(&mut types);
    found
}

/// Where a module that only passes a name on takes it from.
fn forwarded(path: &Path, text: &str, name: &str) -> Vec<Import> {
    let mut everything = Vec::new();
    let mut found = Vec::new();
    for (names, module) in statements(path, text, &["export {", "export type {", "export * "]) {
        if names == "*" {
            everything.push(Import { exported: Some(name.into()), local: name.into(), module });
        } else if let Some((exported, ..)) = named(&names, false).into_iter().find(|(_, local, _)| local == name) {
            let exported = (exported != "default").then_some(exported);
            found.push(Import { exported, local: name.into(), module });
        }
    }
    found.extend(imports(path, text).into_iter().filter(|import| import.local == name));
    found.append(&mut everything);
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

fn declares_type(hit: &ContextHit) -> bool {
    hit.text.lines().find(|line| declaration(line).is_some())
        .is_some_and(|line| words(line).find(|w| !matches!(*w, "export" | "default" | "declare"))
            .is_some_and(|word| matches!(word, "interface" | "type")))
}

/// Lines of a file that declare something for the whole module.
fn top_level(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().filter_map(|(i, line)| Some((i + 1, declaration(line)?)))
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

fn declares(code: &str, name: Option<&str>) -> bool {
    name.map_or_else(|| code.starts_with("export default "), |name| declaration(code) == Some(name))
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

type File = (String, PathBuf);

fn file_of(hit: &ContextHit) -> File {
    (hit.source_id.clone(), hit.relative_path.clone())
}

type Checks = HashMap<String, Option<Arc<files::GitInfo>>>;

struct Completion<'a> {
    connection: Connection,
    scope: SearchScope<'a>,
    question: &'a str,
    cloud: bool,
    checks: Checks,
    aliases: HashMap<File, Vec<Alias>>,
    added: usize,
}

impl Completion<'_> {
    /// The question names what this passage declares.
    fn asked(&self, hit: &ContextHit) -> bool {
        hit.heading.as_deref().is_some_and(|name| words(self.question).any(|w| w.eq_ignore_ascii_case(name)))
    }

    /// Current text of an authorized file, if the index still describes it.
    fn verified(&mut self, candidate: &Candidate) -> Result<Option<files::IndexedFile>> {
        if still_allowed(&self.connection, &candidate.source.id, self.scope, self.cloud)?.is_none() {
            return Ok(None);
        }
        Ok(files::verify(&candidate.source, &candidate.hit.relative_path, &mut self.checks)
            .filter(|file| file.revision == candidate.hit.revision))
    }

    /// Aliases of the closest project file that defines any.
    fn project(&mut self, source: &str, importer: &Path) -> Result<&[Alias]> {
        let key = (source.to_owned(), importer.parent().unwrap_or(Path::new("")).to_path_buf());
        if !self.aliases.contains_key(&key) {
            let mut found = Vec::new();
            'folders: for folder in key.1.ancestors() {
                for name in PROJECT_FILES {
                    let rows = passages(&self.connection, source, &folder.join(name))?;
                    let Some(row) = rows.first() else { continue };
                    if let Some(file) = self.verified(row)? {
                        found = aliases(folder, &file.text);
                    }
                    if !found.is_empty() {
                        break 'folders;
                    }
                }
            }
            self.aliases.insert(key.clone(), found);
        }
        Ok(&self.aliases[&key])
    }

    /// The passage that declares an imported name, through the modules that only
    /// pass it on.
    fn declared(&mut self, source: &str, importer: &Path, import: &Import, steps: usize) -> Result<Option<Candidate>> {
        let modules = resolve(importer, &import.module, self.project(source, importer)?);
        for path in modules {
            let rows = module(&self.connection, source, &path)?;
            let Some(first) = rows.first().filter(|p| script(&p.hit.relative_path)) else { continue };
            let path = first.hit.relative_path.clone();
            let Some(file) = self.verified(first)? else { continue };
            let line = file.text.lines().position(|line| declares(line, import.exported.as_deref()));
            if let Some(line) = line {
                return Ok(rows.into_iter().find(|p| (p.hit.start_line..=p.hit.end_line).contains(&(line + 1))));
            }
            let Some(name) = import.exported.as_deref().filter(|_| steps > 0) else { continue };
            for next in forwarded(&path, &file.text, name) {
                if let Some(found) = self.declared(source, &path, &next, steps - 1)? {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    /// Give the leading passages the rest of their routine, whatever its length
    /// or the shape of its signature.
    fn whole_routines(&mut self, hits: &mut Vec<ContextHit>) -> Result<()> {
        for id in self.lead(hits) {
            let Some(i) = hits.iter().position(|h| h.id == id) else { continue };
            let (fragment, _) = parse_citation(&id)?;
            let Some(mut candidate) = Index::citation_candidate(&self.connection, self.scope, fragment)? else { continue };
            let Some(file) = self.verified(&candidate)? else { continue };
            if !candidate.align_declaration(&file.text) || !covers(&candidate.hit, &hits[i]) {
                continue;
            }
            candidate.hit.allow_cloud = hits[i].allow_cloud;
            candidate.hit.commit = file.commit;
            candidate.hit.dirty = candidate.hit.commit.is_none();
            let whole = candidate.hit;
            hits[i] = whole.clone();
            hits.retain(|h| h.id == whole.id || !covers(&whole, h));
        }
        Ok(())
    }

    /// The passages that the question names, or the best match.
    fn lead(&self, hits: &[ContextHit]) -> Vec<String> {
        let code = || hits.iter().filter(|h| h.kind == Kind::Git && files::is_code(&h.relative_path));
        let mut lead: Vec<_> = code().filter(|h| self.asked(h)).collect();
        // `limits` can be a plain word of the question. `readLimits` cannot.
        let compound = |h: &&ContextHit| h.heading.as_deref()
            .is_some_and(|name| name.contains('_') || name.chars().skip(1).any(char::is_uppercase));
        if lead.iter().any(compound) {
            lead.retain(compound);
        }
        if lead.is_empty() {
            lead.extend(code().next());
        }
        lead.into_iter().map(|h| h.id.clone()).collect()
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
            let pieces: Vec<_> = hits.iter()
                .filter(|h| h.source_id == source && h.relative_path == path).collect();
            let lead = pieces.iter().find(|h| self.asked(h))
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

    /// Append a declaration. A full shortlist gives up a passage that would not
    /// be sent, or the last match that is not among the `kept` files.
    fn add(&mut self, hits: &mut Vec<ContextHit>, mut candidate: Candidate, kept: Option<&[File]>) -> Result<bool> {
        if hits.iter().any(|h| covers(h, &candidate.hit)) {
            return Ok(false);
        }
        let Some(file) = self.verified(&candidate)? else { return Ok(false) };
        candidate.hit.commit = file.commit;
        candidate.hit.dirty = candidate.hit.commit.is_none();
        let start = candidate.hit.start_line;
        let mut whole = candidate.clone();
        if !candidate.align_file(&file.text) && !candidate.align_api(&file.text)
            && !candidate.align_routine(&file.text, true) {
            candidate.complete_body(&file.text, start);
        }
        if whole.align_declaration(&file.text) && !covers(&candidate.hit, &whole.hit) {
            candidate = whole;
        }
        if hits.len() >= MAX_HITS {
            let mut sent: Vec<_> = hits.iter().cloned().map(Into::into).collect();
            providers::select_technical_sources(self.question, &mut sent);
            let unrelated = |h: &ContextHit| h.kind == Kind::Git && kept.is_some_and(|kept| !kept.contains(&file_of(h)));
            let Some(i) = hits.iter().rposition(|h| !sent.iter().any(|s| s.id == h.id))
                .or_else(|| hits.iter().rposition(unrelated)) else {
                return Ok(false);
            };
            hits.remove(i);
        }
        hits.push(candidate.hit);
        self.added += 1;
        Ok(true)
    }

    /// Add what the leading files use and do not show: their own constants and
    /// state, what they import, and then what those helpers import. What the
    /// leading passages use matters more than the last matches of the search.
    fn dependencies(&mut self, hits: &mut Vec<ContextHit>, deadline: Instant) -> Result<()> {
        let mut code: Vec<_> = hits.iter().filter(|h| h.kind == Kind::Git && script(&h.relative_path)).collect();
        let lead = self.lead(hits);
        code.sort_by_key(|h| !lead.contains(&h.id));
        let mut queue: VecDeque<File> = VecDeque::new();
        for file in code.into_iter().map(file_of) {
            if queue.len() < MAX_IMPORTERS && !queue.contains(&file) {
                queue.push_back(file);
            }
        }
        let mut kept = Vec::from(queue.clone());
        while let Some((source, path)) = queue.pop_front() {
            let own = passages(&self.connection, &source, &path)?;
            let Some(first) = own.first() else { continue };
            let Some(file) = self.verified(first)? else { continue };
            // Some(true) for the leading passages, Some(false) for the others of the file.
            let used = |hits: &[ContextHit], name: &str| hits.iter()
                .filter(|h| h.source_id == source && h.relative_path == path && uses(&path, &h.text, name))
                .map(|h| lead.contains(&h.id)).max();
            // Read the file, not the passage: a stored passage loses the indentation
            // of its first line, and a variable of a routine would pass for a constant.
            let mut own_uses = Vec::new();
            for (line, name) in top_level(&file.text) {
                let Some(leads) = used(hits, name) else { continue };
                if let Some(passage) = own.iter().find(|p| (p.hit.start_line..=p.hit.end_line).contains(&line)) {
                    own_uses.push((leads, passage));
                }
            }
            let imported: Vec<_> = imports(&path, &file.text).into_iter()
                .filter_map(|import| Some((used(hits, &import.local)?, import))).collect();
            for (leading, limit) in [true, false].into_iter().zip(MAX_ADDED) {
                let mut needed: Vec<_> = own_uses.iter().filter(|(leads, _)| *leads == leading)
                    .map(|(_, passage)| ((*passage).clone(), false)).collect();
                for (_, import) in imported.iter().filter(|(leads, _)| *leads == leading) {
                    if Instant::now() >= deadline {
                        break;
                    }
                    if let Some(candidate) = self.declared(&source, &path, import, MAX_FORWARDS)? {
                        needed.push((candidate, true));
                    }
                }
                // A value or a routine changes the answer more often than a type.
                needed.sort_by_key(|(candidate, _)| declares_type(&candidate.hit));
                for (candidate, is_import) in needed {
                    if self.added >= limit || Instant::now() >= deadline {
                        break;
                    }
                    let helper = file_of(&candidate.hit);
                    if self.add(hits, candidate, leading.then_some(&kept))? && is_import {
                        kept.push(helper.clone());
                        queue.push_back(helper);
                    }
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
            let mut step = Completion { connection, scope, question, cloud, checks: HashMap::new(), aliases: HashMap::new(), added: 0 };
            step.whole_files(&mut hits)?;
            step.whole_routines(&mut hits)?;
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
        let names: Vec<_> = found.iter().map(|i| (i.exported.as_deref(), i.local.as_str(), i.module.as_str())).collect();
        assert_eq!(names, [
            (Some("round"), "round", "./money"), (Some("MAX"), "TOP", "./money"),
            (Some("label"), "label", "../text/label.js"), (None, "rates", "./rates"), (Some("z"), "z", "zod"),
            (Some("Unit"), "Unit", "./money"), (Some("Box"), "Box", "./box"),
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
            assert_eq!(code.lines().any(|line| declares(line, name)), yes, "{code}");
        }
    }

    #[test]
    fn resolves_relative_names_and_project_aliases() {
        let project = aliases(Path::new("web"), "{\n  // Vite\n  \"compilerOptions\": { /* all */\n    \"paths\": {\n      \
            \"@/*\": [\"./src/*\"], \"@ui/*\": [\"./kit/*\", \"./old/*\"], \"~config\": [\"./config.ts\"],\n    },\n  },\n}");
        let from = |name: &str| resolve(Path::new("web/src/cart/total.ts"), name, &project)
            .iter().map(|p| p.to_str().unwrap().to_owned()).collect::<Vec<_>>();
        assert_eq!(from("@/lib/rates"), ["web/src/lib/rates"]);
        assert_eq!(from("@ui/row.js"), ["web/kit/row", "web/old/row"]);
        assert_eq!(from("~config"), ["web/config"]);
        assert_eq!(from("../money"), ["web/src/money"]);
        assert_eq!(from("./round.ts"), ["web/src/cart/round"]);
        assert!(from("react").is_empty() && from("@scope/kit").is_empty());
        let based = aliases(Path::new(""), "{\"compilerOptions\":{\"baseUrl\":\"src\"}}");
        assert_eq!(resolve(Path::new("a.ts"), "lib/rates", &based), [PathBuf::from("src/lib/rates")]);
    }

    #[test]
    fn follows_a_name_through_an_index_file() {
        let path = Path::new("lib/index.ts");
        let text = "export * from './money';\nexport { round as tidy, default as Row } from './round';\nexport { LIMIT };\n\
            import { LIMIT } from './limits';\nexport const own = 1;";
        let next = |name: &str| forwarded(path, text, name).into_iter()
            .map(|i| (i.exported, i.module)).collect::<Vec<_>>();
        let money = |name: &str| (Some(name.to_owned()), "./money".to_owned());
        assert_eq!(next("tidy"), [(Some("round".into()), "./round".into()), money("tidy")]);
        assert_eq!(next("Row"), [(None, "./round".into()), money("Row")]);
        assert_eq!(next("LIMIT"), [(Some("LIMIT".into()), "./limits".into()), money("LIMIT")]);
        assert_eq!(next("cost"), [money("cost")]);
    }
}
