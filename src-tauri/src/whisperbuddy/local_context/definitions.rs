//! Find where a passage's names are declared in languages whose files are not
//! linked by JavaScript imports. Formatted code shows with its indentation what
//! belongs to a module or a type, so no parser per language is needed.
use super::{
    files, graphify, graphify_evidence, index_error, read_candidate, Candidate, Result, SearchScope, CANDIDATE_COLUMNS, GRANT,
};
use rusqlite::{params, Connection};
use std::path::Path;

const DECLARING: [&str; 25] = [
    "fn", "fun", "func", "function", "def", "class", "struct", "enum", "trait", "type", "typedef", "interface",
    "protocol", "object", "record", "mixin", "extension", "union", "const", "static", "val", "var", "let", "mut", "final",
];
const TYPES: [&str; 15] = [
    "class", "object", "interface", "struct", "trait", "impl", "mod", "enum", "extension", "mixin", "record",
    "namespace", "protocol", "union", "companion",
];
const STATEMENTS: [&str; 12] =
    ["return", "throw", "new", "else", "await", "yield", "case", "if", "for", "while", "in", "import"];

#[derive(Debug, PartialEq)]
pub(super) struct Use {
    pub name: String,
    /// `self.limit` is in the same file, and a bare `limit` says too little to
    /// look for it in others.
    pub own: bool,
}

pub(super) fn extension(path: &Path) -> String {
    path.extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase()
}

/// Files that can call each other without a bridge.
fn family(extension: &str) -> &str {
    match extension {
        "kt" | "kts" | "java" | "scala" => "jvm",
        "c" | "h" | "cpp" | "cc" | "hpp" | "m" | "mm" => "c",
        "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "vue" | "svelte" => "js",
        other => other,
    }
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn words(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split(|c: char| !word(c)).filter(|w| !w.is_empty())
}

/// This line of code declares the name, as a routine, a type or a value.
fn declares(code: &str, name: &str, extension: &str) -> bool {
    if files::symbol(code, extension).as_deref() == Some(name) {
        return true;
    }
    code.match_indices(name).any(|(i, _)| {
        let (before, after) = (&code[..i], &code[i + name.len()..]);
        if before.ends_with(word) || after.starts_with(word) || before.contains('=') {
            return false;
        }
        let before = before.trim().trim_start_matches("pub(crate)").trim_start_matches("pub(super)");
        let after = after.trim_start();
        let assigned = after.starts_with('=') && !after.starts_with("==");
        if before.contains(['(', '.']) || words(before).any(|w| STATEMENTS.contains(&w)) {
            return false;
        }
        match words(before).next_back() {
            Some(last) if DECLARING.contains(&last) => true,
            // `Duration timeout = …` and `int retries;`
            Some(_) => matches!(extension, "java" | "dart" | "cs" | "c" | "h" | "cpp" | "cc" | "hpp" | "m" | "mm")
                && (assigned || after.starts_with(';')),
            None => matches!(extension, "py" | "rb") && before.is_empty()
                && (assigned || after.starts_with(':') && after.contains('=')),
        }
    })
}

/// A value inside a routine belongs to it. Anything else belongs to the file.
fn shared(lines: &[&str], line: usize) -> bool {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let own = indent(lines[line]);
    if own == 0 {
        return true;
    }
    lines[..line].iter().rev()
        .find(|line| {
            let text = line.trim_start();
            !text.is_empty() && indent(line) < own && !text.starts_with([')', '}', ']', '/', '*', '#', '@'])
        })
        .is_none_or(|owner| words(owner).any(|w| TYPES.contains(&w)))
}

/// A file read once to look up several names.
pub(super) struct Declarations<'a> {
    extension: String,
    lines: Vec<&'a str>,
    code: Vec<String>,
}

impl<'a> Declarations<'a> {
    pub fn of(path: &Path, text: &'a str) -> Self {
        let (lines, code) = graphify_evidence::code_lines(path, text).unzip();
        Self { extension: extension(path), lines, code }
    }

    /// Line that declares a name for the whole file.
    pub fn line_of(&self, name: &str) -> Option<usize> {
        self.code.iter().enumerate()
            .position(|(i, code)| code.contains(name) && declares(code, name, &self.extension) && shared(&self.lines, i))
            .map(|i| i + 1)
    }
}

/// Every name that a passage declares.
pub(super) fn declared(path: &Path, text: &str) -> Vec<String> {
    let extension = extension(path);
    graphify_evidence::code_lines(path, text).filter_map(|(_, code)| {
        files::symbol(&code, &extension).or_else(|| {
            let name = words(code.split(['=', ';']).next()?.split(':').next()?).next_back()?;
            declares(&code, name, &extension).then(|| name.to_owned())
        })
    }).collect()
}

fn distinctive(name: &str) -> bool {
    name.trim_start_matches('_').chars().skip(1).any(|c| c == '_' || c.is_uppercase())
}

/// Names that a passage takes from outside itself, in order.
pub(super) fn used(path: &Path, text: &str) -> Vec<Use> {
    let extension = extension(path);
    let code: Vec<_> = graphify_evidence::code_lines(path, text).map(|(_, code)| code).collect();
    let header = code.iter().position(|line| line.trim_end().ends_with(['{', ':', '='])).map_or(1, |i| i + 1);
    let mut found: Vec<Use> = Vec::new();
    for line in &code {
        let mut offset = 0;
        for name in line.split(|c: char| !word(c)) {
            let start = offset;
            offset += name.len();
            let (before, after) = (&line[..start], &line[offset..]);
            offset += after.chars().next().map_or(0, char::len_utf8);
            if name.len() < 3 || name.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let capital = name.trim_start_matches('_').starts_with(char::is_uppercase);
            let called = after.starts_with(['(', '<']) || after.starts_with("::<") || before.ends_with("::");
            let receiver = before.strip_suffix('.')
                .map(|before| words(before).next_back().filter(|w| before.ends_with(*w)).unwrap_or_default());
            let own = match receiver {
                Some("self" | "this" | "cls") => true,
                Some(_) if !capital => continue,
                // `kMaxTries` and `defaultRates` are distinctive enough to look further.
                _ => !capital && !called && !distinctive(name),
            };
            // `retries = 3` inside a call names an argument.
            if own && receiver.is_none() && after.trim_start().starts_with('=') && !after.trim_start().starts_with("==") {
                continue;
            }
            if !found.iter().any(|u| u.name == name) {
                found.push(Use { name: name.to_owned(), own });
            }
        }
    }
    let parameter = |name: &str| code[..header.min(code.len())].iter().any(|line| words(line).any(|w| w == name));
    found.retain(|u| !code.iter().any(|line| line.contains(&u.name) && declares(line, &u.name, &extension))
        && !(parameter(&u.name) && !u.name.starts_with(char::is_uppercase) && !text.contains(&format!("{}(", u.name)) && !text.contains(&format!("self.{}", u.name)) && !text.contains(&format!("this.{}", u.name))));
    found
}

/// How clearly the importing file points to this path: by the import that brings
/// the name, and then by how close both files are.
fn closeness(importer: &Path, imports: &[&str], name: &str, path: &Path) -> (usize, usize) {
    let stem = |part: &std::ffi::OsStr| part.to_str().unwrap_or_default().split('.').next().unwrap_or_default().to_owned();
    let parts: Vec<_> = path.iter().map(stem).collect();
    let file = parts.last().map(String::as_str).unwrap_or_default();
    let imported = imports.iter().filter(|line| words(line).any(|w| w == name || w == file))
        .map(|line| parts.iter().filter(|part| words(line).any(|w| w == part.as_str())).count()).max().unwrap_or(0);
    (imported, importer.iter().zip(path).take_while(|(a, b)| a == b).count())
}

fn matching(connection: &Connection, source: &str, expression: &str, text: &str, limit: usize) -> Result<Vec<Candidate>> {
    connection.prepare_cached(&format!(
        "SELECT {CANDIDATE_COLUMNS} FROM local_fts JOIN local_fragments g ON local_fts.rowid=g.rowid
         JOIN local_files f ON f.id=g.file_id JOIN local_sources s ON s.root_id=f.source_id
         WHERE s.id=?1 AND local_fts MATCH ?2 AND instr(g.text,?3) ORDER BY g.rowid LIMIT ?4"
    )).map_err(index_error)?
        .query_map(params![source, expression, text, limit as i64], read_candidate).map_err(index_error)?
        .collect::<rusqlite::Result<Vec<_>>>().map_err(index_error)
}

/// What a question about tests calls them, and how teams name a table of cases.
const CASES: [&str; 22] = [
    "test", "tests", "tested", "testing", "spec", "specs", "case", "cases", "fixture", "fixtures", "coverage", "covered",
    "prueba", "pruebas", "probamos", "probando", "probar", "probado", "caso", "casos", "cobertura", "cubierto",
];

pub(super) fn asks_tests(question: &str) -> bool {
    words(question).any(|word| CASES.contains(&word.to_lowercase().as_str()))
}

fn parts(name: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for c in name.chars() {
        if !c.is_alphanumeric() || c.is_uppercase() && parts.last().is_some_and(|part| part.ends_with(char::is_lowercase)) {
            parts.push(String::new());
        }
        if c.is_alphanumeric() {
            parts.last_mut().expect("first part").extend(c.to_lowercase());
        }
    }
    parts
}

/// A table of cases next to the code it checks, such as `casos-alerta` for
/// `alertaHumedad`: same folder, a name that says so and a shared word.
pub(in crate::whisperbuddy) fn cases_of(path: &Path, code: &Path, routine: &str) -> bool {
    let stem = |path: &Path| parts(path.file_stem().and_then(|s| s.to_str()).unwrap_or_default());
    let name = stem(path);
    let mut subject = parts(routine);
    subject.extend(stem(code));
    path != code && path.parent() == code.parent() && name.iter().any(|word| CASES.contains(&word.as_str()))
        && name.iter().any(|word| word.len() >= 4 && !CASES.contains(&word.as_str()) && subject.contains(word))
}

/// Passages of the tests that call a routine, the file closest to it first.
pub(super) fn tests_of(connection: &Connection, source: &str, code: &Path, routine: &str) -> Result<Vec<Candidate>> {
    let phrase = parts(routine).join(" ");
    let literal = words(routine).flat_map(|w| w.split('_')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut rows = matching(connection, source, &format!("text : \"{literal}\""), routine, 300)?;
    rows.retain(|row| {
        let path = &row.hit.relative_path;
        graphify::is_test_path(path) && family(&extension(path)) == family(&extension(code))
            && graphify_evidence::code_lines(path, &row.hit.text).any(|(_, code)| code.match_indices(routine)
                .any(|(i, _)| !code[..i].ends_with(word) && code[i + routine.len()..].trim_start().starts_with(['(', '<'])))
    });
    let stem = |path: &Path| path.file_name().and_then(|s| s.to_str()).unwrap_or_default().split('.').next().unwrap_or_default().to_lowercase();
    let calls = |path: &Path| rows.iter().filter(|row| row.hit.relative_path == path).count();
    let rank = |path: &Path| {
        let name = stem(path);
        (name.contains(&stem(code)) || name.replace(['_', '-'], " ").contains(&phrase), calls(path),
            path.iter().zip(code).take_while(|(a, b)| a == b).count())
    };
    let mut ranked: Vec<_> = rows.iter().map(|row| rank(&row.hit.relative_path)).zip(rows.iter().cloned()).collect();
    ranked.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.hit.relative_path.cmp(&right.hit.relative_path))
        .then_with(|| left.hit.start_line.cmp(&right.hit.start_line)));
    if rows.is_empty() {
        let folder = code.parent().and_then(|folder| folder.to_str()).unwrap_or_default();
        let mut near = connection.prepare_cached(&format!(
            "SELECT {CANDIDATE_COLUMNS} FROM local_sources s JOIN local_files f ON f.source_id=s.root_id
             JOIN local_fragments g ON g.file_id=f.id WHERE s.id=?1 AND substr(f.path,1,length(?2))=?2
             AND instr(substr(f.path,length(?2)+2),'/')=0 ORDER BY f.path,g.start_line,g.rowid LIMIT 400"
        )).map_err(index_error)?
            .query_map(params![source, folder], read_candidate).map_err(index_error)?
            .collect::<rusqlite::Result<Vec<_>>>().map_err(index_error)?;
        near.retain(|row| files::is_code(&row.hit.relative_path) && cases_of(&row.hit.relative_path, code, routine));
        return Ok(near);
    }
    Ok(ranked.into_iter().map(|(_, row)| row).collect())
}

/// Code passages that use these words, the best match first.
pub(super) fn described(connection: &Connection, scope: SearchScope<'_>, terms: &[String], cloud: bool) -> Result<Vec<Candidate>> {
    let mut seen = Vec::new();
    for word in terms.iter().flat_map(|term| parts(term)).filter(|word| word.chars().count() >= 3) {
        // `flushing` and `flushed` look for `flush`.
        let stem = ["ing", "ed", "es", "s"].iter().find_map(|end| word.strip_suffix(end))
            .filter(|stem| stem.chars().count() >= 4).unwrap_or(&word);
        let expression = if stem.chars().count() >= 4 { format!("\"{stem}\"*") } else { format!("\"{stem}\"") };
        if seen.len() < 32 && !seen.contains(&expression) {
            seen.push(expression);
        }
    }
    if seen.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = connection.prepare_cached(&format!(
        "SELECT {CANDIDATE_COLUMNS} FROM local_fts JOIN local_fragments g ON local_fts.rowid=g.rowid
         JOIN local_files f ON f.id=g.file_id JOIN local_sources s ON s.root_id=f.source_id AND s.id={GRANT}
         WHERE local_fts MATCH ?5 AND s.kind='git'
         ORDER BY bm25(local_fts,4.0,4.0,2.0,1.0),g.rowid LIMIT 400"
    )).map_err(index_error)?
        .query_map(params![scope.meeting_id, scope.profile, scope.project, cloud, seen.join(" OR ")], read_candidate)
        .map_err(index_error)?
        .collect::<rusqlite::Result<Vec<_>>>().map_err(index_error)?;
    rows.retain(|row| files::is_code(&row.hit.relative_path) && !graphify::is_test_path(&row.hit.relative_path));
    Ok(rows)
}

/// Passages that may declare a name in another file, the likeliest first. None
/// if two files are equally likely: a wrong definition is worse than a gap.
pub(super) fn elsewhere(connection: &Connection, source: &str, importer: &Path, text: &str, name: &str) -> Result<Vec<Candidate>> {
    let phrase = words(name).flat_map(|w| w.split('_')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if phrase.is_empty() {
        return Ok(Vec::new());
    }
    let own = extension(importer);
    let eligible = |row: &Candidate| {
        let path = &row.hit.relative_path;
        let other = extension(path);
        path != importer && family(&other) == family(&own) && !graphify::is_test_path(path)
            && row.hit.text.lines().any(|line| line.contains(name) && declares(line, name, &other))
    };
    let mut rows = matching(connection, source, &format!("heading : \"{phrase}\""), name, 100)?;
    rows.retain(eligible);
    // A constant has no heading of its own. Only a distinctive name is worth reading the text for.
    if rows.is_empty() && distinctive(name) {
        rows = matching(connection, source, &format!("text : \"{phrase}\""), name, 200)?;
        rows.retain(eligible);
    }
    let imports: Vec<_> = text.lines().map(str::trim_start)
        .filter(|line| ["import ", "from ", "use ", "pub use ", "using ", "#include", "#import", "require", "part "]
            .iter().any(|word| line.starts_with(word))).collect();
    let rank = |row: &Candidate| closeness(importer, &imports, name, &row.hit.relative_path);
    rows.sort_by_cached_key(|row| std::cmp::Reverse(rank(row)));
    let tied = rows.iter().skip(1).find(|row| row.hit.relative_path != rows[0].hit.relative_path)
        .is_some_and(|other| rank(other) == rank(&rows[0]));
    if tied {
        rows.clear();
    } else if let Some(path) = rows.first().map(|row| row.hit.relative_path.clone()) {
        rows.retain(|row| row.hit.relative_path == path);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_what_a_file_declares_in_each_language() {
        for (path, text, name, line) in [
            ("Quota.kt", "class Quota(\n    private val store: Store,\n) : Base() {\n    private val limit = 4\n    fun left(used: Int): Int {\n        val limit = 2\n        return limit\n    }\n}", "limit", Some(4)),
            ("Quota.kt", "fun <T> List<T>.second(): T = this[1]", "second", Some(1)),
            ("Quota.kt", "fun left() {\n    val step = 2\n}", "step", None),
            ("Quota.java", "class Quota {\n    private static final int MAX_USES = 4;\n    int left(int used) {\n        return MAX_USES - used;\n    }\n}", "MAX_USES", Some(2)),
            ("Quota.java", "class Quota {\n    int left(int used) {\n        return used(left(1));\n    }\n}", "left", Some(2)),
            ("quota.dart", "const kMaxUses = 4;\nint left(int used) => kMaxUses - used;", "kMaxUses", Some(1)),
            ("quota.dart", "const kMaxUses = 4;\nint left(int used) => kMaxUses - used;", "left", Some(2)),
            ("quota.py", "MAX_USES: int = 4\n\ndef left(used):\n    total = MAX_USES\n    return total - used", "MAX_USES", Some(1)),
            ("quota.py", "def left(used):\n    total = 4\n    return total - used", "total", None),
            ("quota.rs", "impl Quota {\n    pub(crate) const MAX: u8 = 4;\n    fn left(&self) -> u8 { Self::MAX }\n}", "MAX", Some(2)),
            ("quota.go", "func (q *Quota) Left(used int) int {\n\treturn 4 - used\n}", "Left", Some(1)),
            ("Quota.cs", "class Quota {\n    public int Left(int used)\n    {\n        return 4 - used;\n    }\n}", "Left", Some(2)),
        ] {
            assert_eq!(Declarations::of(Path::new(path), text).line_of(name), line, "{path} {name}");
            assert!(declared(Path::new(path), text).iter().any(|n| n == name), "{path} {name}");
        }
    }

    #[test]
    fn relates_a_table_of_cases_to_the_code_it_checks() {
        let code = Path::new("repo/alerts/humidity-alert.ts");
        for (path, yes) in [
            ("repo/alerts/alert-cases.ts", true), ("repo/alerts/casosHumidity.ts", true),
            ("repo/alerts/cases.ts", false), ("repo/alerts/alert-text.ts", false), ("repo/other/alert-cases.ts", false),
        ] {
            assert_eq!(cases_of(Path::new(path), code, "humidityAlert"), yes, "{path}");
        }
        assert!(asks_tests("¿Qué test nos falta?") && asks_tests("Con qué casos lo probamos") && !asks_tests("What does it return?"));
    }

    #[test]
    fn lists_the_names_that_a_passage_takes_from_outside() {
        let names = |path: &str, text: &str| used(Path::new(path), text).into_iter()
            .map(|u| (u.name, u.own)).collect::<Vec<_>>();
        let kotlin = names("Quota.kt", "fun left(used: Int): Int {\n    val cap = readCap(MAX_USES)\n    // ignored(this)\n    \
            log.debug(\"text\")\n    return this.limit + cap - used\n}");
        for (name, own) in [("readCap", false), ("MAX_USES", false), ("limit", true)] {
            assert!(kotlin.contains(&(name.into(), own)), "{name}: {kotlin:?}");
        }
        for name in ["left", "used", "cap", "ignored", "debug", "text"] {
            assert!(!kotlin.iter().any(|(n, _)| n == name), "{name}: {kotlin:?}");
        }
        let python = names("quota.py", "def left(self, used):\n    step = self.limit\n    return floor(step, base=2) - used");
        assert!(python.contains(&("floor".into(), false)) && python.contains(&("limit".into(), true)));
        assert!(!python.iter().any(|(n, _)| n == "base" || n == "step" || n == "used"));
    }
}
