//! Complete the selected passages before they reach the model. Search works on
//! small fragments, so a constant, shared state or a helper in another file may
//! share no word with the question. Follow only what the verified code uses.
use super::{
    definitions, files, graphify, parse_citation, graphify_evidence, index_error, read_candidate, still_allowed, Candidate,
    ContextHit, Index, Kind, LocalSource, Result, SearchScope, CANDIDATE_COLUMNS, GRANT, MAX_DECLARATION_CHARS,
};
use crate::whisperbuddy::{memory::Source, providers};
use rusqlite::{params, Connection};
use std::{
    collections::{HashMap, VecDeque},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_IMPORTERS: usize = 2;
/// What the leading passages use, and what anything else uses.
const MAX_ADDED: [usize; 2] = [6, 4];
pub(in crate::whisperbuddy) const MAX_HITS: usize = 8;
const MAX_TESTS: usize = 3;
/// Two routines can share the name that a question gives. More say too little.
const MAX_NAMED: usize = 2;
/// A name can go through several index files before its declaration.
const MAX_FORWARDS: usize = 3;
const PROJECT_FILES: [&str; 4] = ["tsconfig.json", "jsconfig.json", "tsconfig.app.json", "tsconfig.base.json"];
/// Words before a plain noun, never before the name of a routine.
const DETERMINERS: [&str; 34] = [
    "a", "an", "the", "this", "that", "these", "those", "our", "your", "their", "its", "my", "of", "any", "each",
    "un", "una", "el", "la", "los", "las", "al", "del", "de", "este", "esta", "ese", "esa", "su", "sus", "cada", "para", "por", "con",
];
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

/// Code of any language outside the tests.
fn followed(path: &Path) -> bool {
    files::is_code(path) && !graphify::is_test_path(path)
}

/// `fun backoff(` and `Duration backoff(`, not a type or a value called like that.
fn opens_routine(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(i, _)| {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        !line[..i].ends_with(word) && !line[..i].trim().is_empty() && !line[..i].contains(['(', '=', '.'])
            && line[i + name.len()..].starts_with(['(', '<'])
    })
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

/// A name that cannot be a plain word of the question.
fn compound(name: &str) -> bool {
    name.contains('_') || name.chars().skip(1).any(char::is_uppercase)
}

/// The question says the name of this routine, and it cannot mean anything else.
pub(in crate::whisperbuddy) fn names_routine(question: &str, heading: Option<&str>) -> bool {
    heading.is_some_and(|name| compound(name) && words(question).any(|w| w.eq_ignore_ascii_case(name)))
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
        return if followed(path) { definitions::declared(path, text) } else { Vec::new() };
    }
    graphify_evidence::code_lines(path, text)
        .filter_map(|(_, code)| declaration(&code).map(str::to_owned)).collect()
}

fn declares(code: &str, name: Option<&str>) -> bool {
    name.map_or_else(|| code.starts_with("export default "), |name| declaration(code) == Some(name))
}

pub(super) fn passages(connection: &Connection, source: &str, path: &Path) -> Result<Vec<Candidate>> {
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
    /// Folder of each package of a source, by the name that imports use.
    packages: HashMap<String, Vec<(String, PathBuf)>>,
    added: usize,
    /// Passages that nothing added later may replace.
    fixed: Vec<String>,
}

impl<'a> Completion<'a> {
    fn new(connection: Connection, scope: SearchScope<'a>, question: &'a str, cloud: bool) -> Self {
        Self {
            connection, scope, question, cloud,
            checks: HashMap::new(), aliases: HashMap::new(), packages: HashMap::new(), added: 0, fixed: Vec::new(),
        }
    }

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

    /// Files that the name of another package of the same repository stands for.
    fn package(&mut self, source: &str, specifier: &str) -> Result<Vec<PathBuf>> {
        if specifier.starts_with('.') {
            return Ok(Vec::new());
        }
        if !self.packages.contains_key(source) {
            let found = self.connection
                .prepare_cached(
                    "SELECT f.path, g.text FROM local_sources s JOIN local_files f ON f.source_id=s.root_id
                     JOIN local_fragments g ON g.file_id=f.id
                     WHERE s.id=?1 AND f.path LIKE '%package.json' AND g.start_line=1",
                )
                .map_err(index_error)?
                .query_map([source], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
                .map_err(index_error)?
                .filter_map(|row| {
                    let (path, text) = row.ok()?;
                    let name = text.split_once("\"name\"")?.1.split('"').nth(1)?.to_owned();
                    Some((name, Path::new(&path).parent()?.to_path_buf()))
                })
                .collect();
            self.packages.insert(source.to_owned(), found);
        }
        Ok(self.packages[source].iter()
            .filter_map(|(name, folder)| {
                let inner = specifier.strip_prefix(name.as_str())?;
                (inner.is_empty() || inner.starts_with('/')).then_some((folder, inner.trim_start_matches('/')))
            })
            .flat_map(|(folder, inner)| [folder.join("src").join(inner), folder.join(inner)])
            .filter_map(|path| join(&path, "."))
            .collect())
    }

    /// The passage that declares an imported name, through the modules that only
    /// pass it on.
    fn declared(&mut self, source: &str, importer: &Path, import: &Import, steps: usize) -> Result<Option<Candidate>> {
        let mut modules = resolve(importer, &import.module, self.project(source, importer)?);
        modules.extend(self.package(source, &import.module)?);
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

    /// What these passages use and do not show, in languages without JavaScript
    /// imports: first from their own file, then from the rest of the source.
    fn defined(&mut self, source: &str, path: &Path, text: &str, own: &[Candidate], hits: &[ContextHit], deadline: Instant)
        -> Result<Vec<(Candidate, bool)>> {
        let declarations = definitions::Declarations::of(path, text);
        let mut found = Vec::new();
        let mut seen = Vec::new();
        for used in hits.iter().flat_map(|hit| definitions::used(path, &hit.text)) {
            if seen.contains(&used.name) {
                continue;
            }
            if Instant::now() >= deadline {
                break;
            }
            seen.push(used.name.clone());
            if let Some(line) = declarations.line_of(&used.name) {
                let passage = own.iter().find(|p| (p.hit.start_line..=p.hit.end_line).contains(&line));
                found.extend(passage.map(|passage| (passage.clone(), false)));
            } else if !used.own {
                for row in definitions::elsewhere(&self.connection, source, path, text, &used.name)? {
                    let Some(file) = self.verified(&row)? else { break };
                    let line = definitions::Declarations::of(&row.hit.relative_path, &file.text).line_of(&used.name);
                    if line.is_some_and(|line| (row.hit.start_line..=row.hit.end_line).contains(&line)) {
                        found.push((row, true));
                        break;
                    }
                }
            }
        }
        Ok(found)
    }

    /// Give the leading passages the rest of their routine, whatever its length
    /// or the shape of its signature.
    fn whole_routines(&mut self, hits: &mut Vec<ContextHit>) -> Result<()> {
        for id in self.lead(hits) {
            self.grow(hits, &id)?;
        }
        Ok(())
    }

    /// Extend a passage to the declaration that holds it.
    fn grow(&mut self, hits: &mut Vec<ContextHit>, id: &str) -> Result<()> {
        let Some(i) = hits.iter().position(|h| h.id == id) else { return Ok(()) };
        let (fragment, _) = parse_citation(id)?;
        let Some(mut candidate) = Index::citation_candidate(&self.connection, self.scope, fragment)? else { return Ok(()) };
        let Some(file) = self.verified(&candidate)? else { return Ok(()) };
        if !candidate.align_declaration(&file.text) || !covers(&candidate.hit, &hits[i]) {
            return Ok(());
        }
        candidate.hit.allow_cloud = hits[i].allow_cloud;
        candidate.hit.commit = file.commit;
        candidate.hit.dirty = candidate.hit.commit.is_none();
        let whole = candidate.hit;
        for fixed in self.fixed.iter_mut().filter(|fixed| *fixed == id) {
            fixed.clone_from(&whole.id);
        }
        hits[i] = whole.clone();
        hits.retain(|h| h.id == whole.id || !covers(&whole, h));
        Ok(())
    }

    /// The passages that the question names, or the best match.
    fn lead(&self, hits: &[ContextHit]) -> Vec<String> {
        let code = || hits.iter().filter(|h| h.kind == Kind::Git && files::is_code(&h.relative_path));
        let mut lead: Vec<_> = code().filter(|h| self.asked(h)).collect();
        // `limits` can be a plain word of the question. `readLimits` cannot.
        let exact = |h: &&ContextHit| h.heading.as_deref().is_some_and(compound);
        if lead.iter().any(exact) {
            lead.retain(exact);
        }
        if lead.is_empty() {
            lead.extend(code().next());
        }
        lead.into_iter().map(|h| h.id.clone()).collect()
    }

    /// Join the pieces of a small code file, including any that search left out.
    /// `several` also joins a larger one if more than one of its pieces was found.
    fn whole_files(&mut self, hits: &mut Vec<ContextHit>, several: bool) -> Result<()> {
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
            let several = several && pieces.len() > 1;
            let (heading, allow) = (lead.heading.clone(), lead.allow_cloud);
            let rows = passages(&self.connection, &source, &path)?;
            let Some(mut candidate) = rows.iter().find(|p| p.hit.heading == heading).or(rows.first()).cloned()
            else { continue };
            let Some(file) = self.verified(&candidate)? else { continue };
            if !candidate.align_file(&file.text, several) {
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

    /// The search can miss a routine that the question names, above all if it is
    /// called `backoff` and reads as a plain word. Few routines can have the name,
    /// and nobody says `the backoff` to mean it.
    fn named(&mut self, hits: &mut Vec<ContextHit>) -> Result<()> {
        let found = |hits: &[ContextHit], name: &str|
            hits.iter().any(|h| h.heading.as_deref().is_some_and(|heading| heading.eq_ignore_ascii_case(name)));
        let said: Vec<_> = words(self.question).collect();
        let before = [""].into_iter().chain(said.iter().copied());
        let (exact, plain): (Vec<_>, Vec<_>) = said.iter().copied().zip(before).partition(|(name, _)| compound(name));
        let plain = plain.into_iter().filter(|(name, before)| exact.is_empty() && name.len() >= 4
            && !DETERMINERS.contains(&before.to_lowercase().as_str())
            // `How would you test streams?` names one routine, not two.
            && !definitions::asks_tests(name));
        let mut routines = Vec::new();
        for (name, _) in exact.iter().copied().chain(plain) {
            if found(hits, name) {
                continue;
            }
            let phrase = name.replace(['_', '$'], " ");
            let mut rows: Vec<_> = self.connection
                .prepare_cached(&format!(
                    "SELECT {CANDIDATE_COLUMNS} FROM local_fts JOIN local_fragments g ON local_fts.rowid=g.rowid
                     JOIN local_files f ON f.id=g.file_id JOIN local_sources s ON s.root_id=f.source_id AND s.id={GRANT}
                     WHERE local_fts MATCH ?5 AND lower(g.heading)=lower(?6) AND s.kind='git'
                     ORDER BY g.start_line,g.rowid LIMIT 60"
                ))
                .map_err(index_error)?
                .query_map(
                    params![self.scope.meeting_id, self.scope.profile, self.scope.project, self.cloud,
                        format!("heading : \"{phrase}\""), name],
                    read_candidate,
                )
                .map_err(index_error)?
                .collect::<rusqlite::Result<_>>()
                .map_err(index_error)?;
            rows.retain(|row| followed(&row.hit.relative_path) && row.hit.text.lines().take(60).any(|line| opens_routine(line, name)));
            if !rows.is_empty() {
                routines.push(rows);
            }
        }
        // `How does usable decide?` can match a verb too. The rarest name goes first.
        routines.sort_by_key(Vec::len);
        let mut left = MAX_NAMED;
        for rows in routines {
            if rows.len() > left {
                break;
            }
            left -= rows.len();
            for row in rows {
                if self.add(hits, row, &[], &self.fixed.clone(), true)? {
                    hits.rotate_right(1);
                    self.fixed.push(hits[0].id.clone());
                }
            }
        }
        self.added = 0;
        Ok(())
    }

    /// A question about tests needs the tests that call the routine, or the
    /// table of cases next to it.
    fn tests(&mut self, hits: &mut Vec<ContextHit>, deadline: Instant) -> Result<()> {
        if !definitions::asks_tests(self.question) {
            return Ok(());
        }
        let lead = self.lead(hits);
        self.fixed.extend(lead.iter().cloned());
        let subjects: Vec<_> = hits.iter().filter(|h| lead.contains(&h.id) && followed(&h.relative_path) && self.asked(h))
            .filter_map(|h| Some((h.source_id.clone(), h.relative_path.clone(), h.heading.clone()?))).collect();
        for (source, path, routine) in subjects {
            let mut added = 0;
            for row in definitions::tests_of(&self.connection, &source, &path, &routine)? {
                if added >= MAX_TESTS || Instant::now() >= deadline {
                    break;
                }
                // Search may have found a piece of this test already.
                if let Some(id) = hits.iter().find(|h| covers(h, &row.hit)).map(|h| h.id.clone()) {
                    self.fixed.push(id.clone());
                    self.grow(hits, &id)?;
                    added += 1;
                    continue;
                }
                let fixed = self.fixed.clone();
                if self.add(hits, row, &[], &fixed, true)? {
                    self.fixed.extend(hits.last().map(|hit| hit.id.clone()));
                    added += 1;
                }
            }
        }
        self.added = 0;
        Ok(())
    }

    /// Append a declaration. A full shortlist gives up a passage that would not
    /// be sent. To `replace` one that would, the last match outside the `kept`
    /// files goes first. The `fixed` passages always stay.
    fn add(&mut self, hits: &mut Vec<ContextHit>, mut candidate: Candidate, kept: &[File], fixed: &[String], replace: bool) -> Result<bool> {
        if hits.iter().any(|h| covers(h, &candidate.hit)) {
            return Ok(false);
        }
        let Some(file) = self.verified(&candidate)? else { return Ok(false) };
        candidate.hit.commit = file.commit;
        candidate.hit.dirty = candidate.hit.commit.is_none();
        let start = candidate.hit.start_line;
        let mut whole = candidate.clone();
        if !candidate.align_file(&file.text, false) && !candidate.align_api(&file.text)
            && !candidate.align_routine(&file.text, true) {
            candidate.complete_body(&file.text, start);
        }
        if whole.align_declaration(&file.text) && !covers(&candidate.hit, &whole.hit) {
            candidate = whole;
        }
        if hits.len() >= MAX_HITS {
            let mut sent: Vec<_> = hits.iter().cloned().map(Into::into).collect();
            providers::select_technical_sources(self.question, &mut sent);
            let free = |h: &ContextHit| !fixed.contains(&h.id);
            let replaced = |h: &ContextHit| replace && h.kind == Kind::Git && free(h);
            let Some(i) = hits.iter().rposition(|h| free(h) && !sent.iter().any(|s| s.id == h.id))
                .or_else(|| hits.iter().rposition(|h| replaced(h) && !kept.contains(&file_of(h))))
                .or_else(|| hits.iter().rposition(replaced)) else {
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
        let mut code: Vec<_> = hits.iter().filter(|h| h.kind == Kind::Git && followed(&h.relative_path)).collect();
        let lead = self.lead(hits);
        code.sort_by_key(|h| !lead.contains(&h.id));
        let mut queue: VecDeque<File> = VecDeque::new();
        for file in code.into_iter().map(file_of) {
            if queue.len() < MAX_IMPORTERS && !queue.contains(&file) {
                queue.push_back(file);
            }
        }
        let mut kept = Vec::from(queue.clone());
        let mut fixed = std::mem::take(&mut self.fixed);
        fixed.extend(lead.iter().cloned());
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
            let linked = script(&path);
            let mut own_uses = Vec::new();
            for (line, name) in top_level(&file.text).filter(|_| linked) {
                let Some(leads) = used(hits, name) else { continue };
                if let Some(passage) = own.iter().find(|p| (p.hit.start_line..=p.hit.end_line).contains(&line)) {
                    own_uses.push((leads, passage));
                }
            }
            let imported: Vec<_> = imports(&path, &file.text).into_iter().filter(|_| linked)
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
                if !linked {
                    let users: Vec<_> = hits.iter()
                        .filter(|h| h.source_id == source && h.relative_path == path && lead.contains(&h.id) == leading)
                        .cloned().collect();
                    needed = self.defined(&source, &path, &file.text, &own, &users, deadline)?;
                }
                // A value or a routine changes the answer more often than a type.
                needed.sort_by_key(|(candidate, _)| declares_type(&candidate.hit));
                for (candidate, is_import) in needed {
                    if self.added >= limit || Instant::now() >= deadline {
                        break;
                    }
                    let helper = file_of(&candidate.hit);
                    if self.add(hits, candidate, &kept, &fixed, leading)? {
                        fixed.extend(hits.last().map(|hit| hit.id.clone()));
                        if is_import {
                            kept.push(helper.clone());
                            queue.push_back(helper);
                        }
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
            let mut step = Completion::new(connection, scope, question, cloud);
            step.named(&mut hits)?;
            step.whole_files(&mut hits, false)?;
            step.whole_routines(&mut hits)?;
            step.whole_notes(&mut hits)?;
            step.tests(&mut hits, deadline)?;
            step.dependencies(&mut hits, deadline)
        });
        if let Err(error) = completed {
            log::debug!("The selected passages were not completed: {error}");
        }
        hits
    }
}

/// Leading passages of a search by terms, before what the question found.
const MAX_DESCRIBED: usize = 6;
/// Notes among them. They were found by the subject, which the question does say.
const MAX_DESCRIBED_NOTES: usize = 2;
/// Proposed words find the right file more often than the right routine. The
/// model gets the next candidates too, as it does with the pages of large PDFs.
const MAX_DESCRIBED_CHARS: usize = 45_000;
/// Entire files for one question, about 4,000 lines. A project of that size goes in full.
const MAX_FILES_CHARS: usize = 150_000;
/// The part of that room, a fifth, for the folders that go in full next to a repository that does not
/// fit. A question in another language than the notes does not find them.
const SMALL_SOURCES: usize = 5;
/// Time kept for handing over what was found.
const DESCRIBED_MARGIN: Duration = Duration::from_millis(80);

/// What a search ranked after the passages it chose.
#[derive(Default)]
pub(in crate::whisperbuddy) struct Ranked(Vec<Candidate>);

/// What follows the chosen sources in a request.
#[derive(Default)]
pub(in crate::whisperbuddy) struct More {
    pub hits: Vec<ContextHit>,
    /// Sources with entire files among them.
    pub whole: Vec<String>,
}

impl Extend<More> for More {
    fn extend<T: IntoIterator<Item = More>>(&mut self, parts: T) {
        for part in parts {
            self.hits.extend(part.hits);
            self.whole.extend(part.whole.into_iter().filter(|id| !self.whole.contains(id)).collect::<Vec<_>>());
        }
    }
}

impl Completion<'_> {
    /// Add a candidate with its whole routine, unless it is already there.
    fn describe(&mut self, hits: &mut Vec<ContextHit>, mut row: Candidate) -> Result<()> {
        if hits.iter().any(|hit| covers(hit, &row.hit)) {
            return Ok(());
        }
        let Some(file) = self.verified(&row)? else { return Ok(()) };
        let _ = row.align_declaration(&file.text);
        row.hit.commit = file.commit;
        row.hit.dirty = row.hit.kind == Kind::Git && row.hit.commit.is_none();
        hits.retain(|hit| !covers(&row.hit, hit));
        hits.push(row.hit);
        Ok(())
    }
}

impl Index {
    /// A question that describes code of a large repository without naming it.
    /// Its words seldom match the code, above all in another language.
    pub(in crate::whisperbuddy) fn describes_code(
        &self, scope: SearchScope<'_>, question: &str, cloud: bool, found: &[ContextHit],
    ) -> bool {
        let named = |h: &ContextHit| h.kind == Kind::Git && names_routine(question, h.heading.as_deref());
        found.first().is_some_and(|h| h.kind == Kind::Git) && !found.iter().any(named)
            && files::SearchTerms::new(question).is_some_and(|terms| terms.descriptive)
            && self.open().and_then(|connection| super::large_repository(&connection, scope, cloud)).unwrap_or(false)
    }

    /// Search again with the words that the code is likely to use. None if they find nothing.
    pub(in crate::whisperbuddy) fn described(
        &self,
        scope: SearchScope<'_>,
        question: &str,
        terms: &[String],
        cloud: bool,
        found: Vec<ContextHit>,
        deadline: Instant,
    ) -> Option<(Vec<ContextHit>, Ranked)> {
        let mut hits = Vec::new();
        let (notes, code): (Vec<_>, Vec<_>) = found.into_iter().partition(|h| h.kind == Kind::Obsidian);
        // The code that leaves its place to them is the first to follow the chosen sources.
        let room = MAX_DESCRIBED - notes.len().min(MAX_DESCRIBED_NOTES);
        let searched = self.open().and_then(|mut connection| {
            connection
                .progress_handler(500, Some(move || Instant::now() >= deadline))
                .map_err(index_error)?;
            let rows = definitions::described(&connection, scope, terms, cloud)?;
            let mut step = Completion::new(connection, scope, question, cloud);
            let mut rows = rows.into_iter();
            while hits.len() < room && Instant::now() < deadline {
                let Some(row) = rows.next() else { break };
                step.describe(&mut hits, row)?;
            }
            Ok((step, rows))
        });
        let (mut step, rows) = searched.ok().filter(|_| !hits.is_empty())?;
        // Any of them can be the one described, so what they use only fills the gaps.
        let completed = step.whole_files(&mut hits, true).and_then(|()| {
            hits.extend(notes.iter().take(MAX_DESCRIBED_NOTES).cloned());
            step.fixed = hits.iter().map(|hit| hit.id.clone()).collect();
            step.dependencies(&mut hits, deadline)
        });
        if let Err(error) = completed {
            log::debug!("The described passages were not completed: {error}");
        }
        for hit in notes.iter().cloned().chain(code) {
            if hits.len() < MAX_HITS && !hits.iter().any(|h| covers(h, &hit)) {
                hits.push(hit);
            }
        }
        if let Err(error) = step.whole_files(&mut hits, true).and_then(|()| step.whole_notes(&mut hits)) {
            log::debug!("The described passages were not completed: {error}");
        }
        // The notes go before any more code. Those that end up among the chosen sources are not repeated.
        let next = notes.iter().flat_map(|note| {
            let own = passages(&step.connection, &note.source_id, &note.relative_path).unwrap_or_default();
            own.into_iter().filter(|row| covers(note, &row.hit))
        }).chain(rows).collect();
        Some((hits, Ranked(next)))
    }

    /// What follows the chosen sources, up to `room` characters: entire files where the person
    /// allows them and, elsewhere, the next passages of the search. The question may not need them.
    /// Each file is handed over as soon as it is `ready`, so that running out of time keeps the others.
    pub(in crate::whisperbuddy) fn more(
        &self,
        scope: SearchScope<'_>,
        question: &str,
        chosen: &[Source],
        next: Ranked,
        excluded: &[PathBuf],
        room: usize,
        deadline: Instant,
        mut ready: impl FnMut(More),
    ) {
        let mut room = room.min(MAX_FILES_CHARS);
        let Some(deadline) = deadline.checked_sub(DESCRIBED_MARGIN) else { return };
        let added = self.open().and_then(|mut connection| {
            connection
                .progress_handler(500, Some(move || Instant::now() >= deadline))
                .map_err(index_error)?;
            let mut step = Completion::new(connection, scope, question, true);
            let sources = self.sources(scope)?;
            let open = whole_sources(&sources, scope, chosen);
            // A repository can hold the notes of the interview too. They are the same notes.
            let apart: Vec<_> = sources.iter().filter(|source| !follows(source.kind, scope)).collect();
            let excluded = |path: &Path| excluded.iter().any(|file| file == path)
                || apart.iter().any(|notes| notes.path == path || files::note(path) && path.starts_with(&notes.path));
            let (files, passages): (Vec<_>, Vec<_>) = next.0.into_iter()
                .filter(|row| follows(row.hit.kind, scope) && !excluded(&row.hit.path))
                .partition(|row| open.contains(&row.source.id));
            let added = step.files(&open, chosen, &files, &excluded, &mut room, deadline, &mut ready);
            ready(More { hits: step.passages(chosen, passages, room, deadline), whole: Vec::new() });
            added
        });
        if let Err(error) = added {
            log::debug!("The files of the question were not completed: {error}");
        }
    }

    /// Whether these sources can still send entire files.
    pub(in crate::whisperbuddy) fn sends_files(&self, scope: SearchScope<'_>, sources: &[String]) -> bool {
        self.sources(scope)
            .is_ok_and(|allowed| sources.iter().all(|id| allowed.iter().any(|source| source.whole_files && source.id == *id)))
    }
}

/// The notes of an interview have their own reading, which sets apart what is private. It is taken
/// out of the chosen sources, so nothing else of those notes can go after them.
fn follows(kind: Kind, scope: SearchScope<'_>) -> bool {
    kind == Kind::Git || scope.profile != "interview"
}

/// Sources that can send entire files, if the question is about any of them.
fn whole_sources(sources: &[LocalSource], scope: SearchScope<'_>, chosen: &[Source]) -> Vec<String> {
    let mut open: Vec<_> = sources.iter()
        .filter(|source| source.whole_files && follows(source.kind, scope)).collect();
    // Two permissions of one folder count once, with the one that a search uses.
    open.sort_by_key(|source| (&source.root_id, &source.id));
    open.dedup_by_key(|source| &source.root_id);
    // Their identifiers are random, and a question sends the same in every session.
    open.sort_by_key(|source| (source.kind.as_str(), &source.path));
    let open: Vec<_> = open.into_iter().map(|source| source.id.clone()).collect();
    let asked = chosen.iter().filter_map(|source| source.local.as_ref()).any(|local| open.contains(&local.source_id));
    if asked { open } else { Vec::new() }
}

/// Characters of a passage in a request, with its reference.
fn size(hit: &ContextHit) -> usize {
    hit.text.chars().count() + providers::REFERENCE_CHARS
}

/// This passage already goes among the chosen sources.
fn shown(chosen: &[Source], hit: &ContextHit) -> bool {
    chosen.iter().filter(|source| providers::sent_in_full(source)).any(|source| source.local.as_ref().is_some_and(|local| {
        local.file == hit.path && local.start_line <= hit.start_line && local.end_line >= hit.end_line
            // The pieces of a very long line share its number.
            && source.text.contains(&hit.text)
    }))
}

/// The rest of a file in few passages, so that their references do not take the room of other files.
fn blocks(rows: Vec<Candidate>, text: &str, chosen: &[Source]) -> Vec<ContextHit> {
    let lines: Vec<_> = text.lines().collect();
    let mut blocks: Vec<Candidate> = Vec::new();
    let mut joins = false;
    for row in rows {
        if shown(chosen, &row.hit) {
            joins = false;
        } else if !joins || !blocks.last_mut().is_some_and(|block| block.extend(&lines, row.hit.end_line)) {
            blocks.push(row);
            joins = true;
        }
    }
    blocks.into_iter().map(|block| block.hit).collect()
}

impl Completion<'_> {
    /// Files of the sources that go in full, and whether they are all of them. If all do not
    /// fit, the small ones still do.
    fn in_full(&self, sources: &[String], room: usize) -> Result<(Vec<File>, bool)> {
        let mut found = Vec::new();
        for source in sources {
            found.push(self.every_file(source, room)?);
        }
        let used = |found: &[Option<(Vec<File>, usize)>]| found.iter().flatten().map(|(_, used)| used).sum::<usize>();
        let all = found.iter().all(Option::is_some) && used(&found) <= room;
        while !all && used(&found) > room / SMALL_SOURCES {
            let largest = found.iter_mut().max_by_key(|source| source.as_ref().map(|(_, used)| *used));
            largest.map(Option::take);
        }
        Ok((found.into_iter().flatten().flat_map(|(files, _)| files).collect(), all))
    }

    /// Every file of a source and what they take, if they fit.
    fn every_file(&self, source: &str, room: usize) -> Result<Option<(Vec<File>, usize)>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT f.path,length(g.text),s.kind='git' FROM local_sources s JOIN local_files f ON f.source_id=s.root_id
             JOIN local_fragments g ON g.file_id=f.id WHERE s.id=?1 ORDER BY f.path",
        ).map_err(index_error)?;
        let rows = statement.query_map([source], |row| Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?, row.get::<_, bool>(2)?)))
            .map_err(index_error)?;
        let mut found: Vec<File> = Vec::new();
        let (mut used, mut block) = (0, 0);
        for row in rows {
            let (path, chars, joins) = row.map_err(index_error)?;
            let (path, chars) = (PathBuf::from(path), chars as usize);
            let same = found.last().is_some_and(|(_, last)| *last == path);
            used += chars;
            block += chars;
            if !same || !joins || block > MAX_DECLARATION_CHARS {
                used += providers::REFERENCE_CHARS;
                block = chars;
            }
            if !same {
                found.push((source.to_owned(), path));
            }
            if used > room {
                return Ok(None);
            }
        }
        Ok(Some((found, used)))
    }

    /// Entire files, first those of the chosen passages. Then all the others if they fit, because
    /// the words of a question can lead to a note and not to its code. Otherwise, those of the small
    /// sources and the ones that the search ranked or, without them, the ones that these files use.
    fn files(
        &mut self, open: &[String], chosen: &[Source], ranked: &[Candidate], excluded: &dyn Fn(&Path) -> bool,
        room: &mut usize, deadline: Instant, ready: &mut impl FnMut(More),
    ) -> Result<()> {
        let empty = *room;
        let mut queue: VecDeque<File> = chosen.iter().filter_map(|source| source.local.as_ref())
            .filter(|local| open.contains(&local.source_id))
            .map(|local| (local.source_id.clone(), local.path.clone())).collect();
        let (full, all) = self.in_full(open, empty)?;
        // Until a file that would fit in an empty request no longer does.
        let mut follow = !all && ranked.is_empty();
        queue.extend(full);
        if !all {
            queue.extend(ranked.iter().map(|row| file_of(&row.hit)));
        }
        let mut seen: Vec<File> = Vec::new();
        // The same file can come from two permissions.
        let mut taken: Vec<PathBuf> = Vec::new();
        while let Some(file) = queue.pop_front() {
            if seen.contains(&file) {
                continue;
            }
            if Instant::now() >= deadline {
                break;
            }
            let rows = passages(&self.connection, &file.0, &file.1)?;
            seen.push(file.clone());
            let Some(first) = rows.first().filter(|row| !excluded(&row.hit.path) && !taken.contains(&row.hit.path)) else { continue };
            taken.push(first.hit.path.clone());
            let Some(current) = self.verified(first)? else { continue };
            if follow {
                queue.extend(self.used_by(&file, &current.text, &rows, deadline)?);
            }
            let rest = blocks(rows, &current.text, chosen);
            let chars = rest.iter().map(size).sum::<usize>();
            if chars > *room {
                follow &= chars > empty;
                continue;
            }
            *room -= chars;
            let hits: Vec<_> = rest.into_iter().map(|mut hit| {
                hit.commit.clone_from(&current.commit);
                hit.dirty = hit.kind == Kind::Git && hit.commit.is_none();
                hit
            }).collect();
            if !hits.is_empty() {
                ready(More { hits, whole: vec![file.0] });
            }
        }
        Ok(())
    }

    /// Files that declare what this one uses.
    fn used_by(&mut self, (source, path): &File, text: &str, own: &[Candidate], deadline: Instant) -> Result<Vec<File>> {
        let mut found = Vec::new();
        if script(path) {
            for import in imports(path, text) {
                if Instant::now() >= deadline {
                    break;
                }
                found.extend(self.declared(source, path, &import, MAX_FORWARDS)?.map(|row| file_of(&row.hit)));
            }
        } else if followed(path) {
            let mut whole = own[0].hit.clone();
            text.clone_into(&mut whole.text);
            found.extend(self.defined(source, path, text, own, &[whole], deadline)?.into_iter()
                .filter(|(_, elsewhere)| *elsewhere).map(|(row, _)| file_of(&row.hit)));
        }
        Ok(found)
    }

    /// The next passages of a search, each with its whole routine.
    fn passages(&mut self, chosen: &[Source], rows: Vec<Candidate>, room: usize, deadline: Instant) -> Vec<ContextHit> {
        let chars = |text: &str| text.chars().count();
        let already: usize = chosen.iter().filter(|s| s.local.is_some()).map(|s| chars(&s.text)).sum();
        let mut found: Vec<ContextHit> = Vec::new();
        for row in rows {
            // Many short passages are worth as much as a few long ones. Their references only
            // count for the size of the request.
            if already + found.iter().map(|hit| chars(&hit.text)).sum::<usize>() >= MAX_DESCRIBED_CHARS
                || found.iter().map(size).sum::<usize>() >= room
                || Instant::now() >= deadline || self.describe(&mut found, row).is_err()
            {
                break;
            }
            if found.last().is_some_and(|hit| shown(chosen, hit)) {
                found.pop();
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_compound_name_points_to_a_routine() {
        assert!(names_routine("En settleLoan, ¿qué pasa al final?", Some("settleLoan")));
        assert!(names_routine("what does night_total return?", Some("night_total")));
        assert!(!names_routine("¿Qué límites hay en los settings?", Some("settings")));
        assert!(!names_routine("¿Y settleLoans?", Some("settleLoan")) && !names_routine("settleLoan", None));
    }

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
