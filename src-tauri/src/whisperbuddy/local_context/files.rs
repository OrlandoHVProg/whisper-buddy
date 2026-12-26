use super::content_policy::sensitive_content;
use crate::whisperbuddy::localization::tr;
use super::{hexadecimal, Kind, LocalSource, RepoHint, Result};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_FILES: usize = 20_000;
const MAX_FILE: u64 = 512 * 1024;
const MAX_SOURCE_BYTES: usize = 96 * 1024 * 1024;
pub(super) const MAX_FRAGMENT_CHARS: usize = 1_450;
const WRAPPED_LINES: &str = "lines2:";
const SPLIT_IDENTIFIERS: &str = "words3:";
/// Languages whose methods open a passage of their own since this version.
const METHODS: &str = "methods1:";

pub(super) fn is_code(path: &Path) -> bool {
    !matches!(
        path.extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(),
        "md" | "txt" | "rst" | "json" | "toml" | "yaml" | "yml" | "css" | "scss" | "html" | "xml" | ""
    )
}

fn code_version(path: &Path) -> &'static str {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase();
    if typed_signature(&extension) || matches!(extension.as_str(), "kt" | "kts" | "go") { METHODS } else { SPLIT_IDENTIFIERS }
}

/// A routine is declared by its return type, without a word such as `fun`.
fn typed_signature(extension: &str) -> bool {
    matches!(extension, "java" | "dart" | "scala" | "cs" | "c" | "cc" | "cpp" | "h" | "hpp" | "m" | "mm")
}

/// Revisit old code missing split identifiers or declaration docs, and long lines
/// missing their tails, even when the file's content hash still matches.
pub(super) fn needs_reindex(path: &Path, stamp: Option<&str>, text: &str) -> bool {
    if is_code(path) {
        return !stamp.is_some_and(|stamp| stamp.starts_with(code_version(path)));
    }
    text.len() > MAX_FRAGMENT_CHARS
        && !stamp.is_some_and(|stamp| stamp.starts_with(WRAPPED_LINES))
        && text.lines().any(|line| line.chars().nth(MAX_FRAGMENT_CHARS).is_some())
}

pub(super) struct IndexedFile {
    pub text: String,
    pub revision: String,
    pub commit: Option<String>,
}

pub(super) struct Fragment {
    pub key: String,
    pub title: String,
    pub heading: Option<String>,
    pub block: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub metadata: String,
    pub text: String,
}

#[derive(Default)]
pub(super) struct GitInfo {
    tracked: HashSet<PathBuf>,
    head: Option<String>,
    blobs: HashMap<PathBuf, String>,
}

pub(super) struct Scan {
    pub paths: Vec<PathBuf>,
    git: Option<Arc<GitInfo>>,
}

impl Scan {
    pub fn load(&self, source: &LocalSource, path: &Path) -> Option<IndexedFile> {
        load(source, path, self.git.as_deref())
    }

    /// The commit checked out when the files were listed.
    pub fn head(&self) -> Option<String> {
        self.git.as_ref().and_then(|git| git.head.clone())
    }

    pub fn is_at(&self, commit: &str) -> bool {
        self.git.as_ref().and_then(|git| git.head.as_deref()) == Some(commit)
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct FileStamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl FileStamp {
    pub fn read(path: &Path) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        Some(Self {
            len: metadata.len(),
            modified: metadata.modified().ok()?,
            #[cfg(unix)]
            identity: (metadata.dev(), metadata.ino(), metadata.ctime(), metadata.ctime_nsec()),
        })
    }

    pub fn len(&self) -> usize {
        usize::try_from(self.len).unwrap_or(usize::MAX)
    }

    /// Text that changes whenever the file is rewritten, replaced or touched.
    pub fn token(&self, path: &Path) -> String {
        let version = if is_code(path) { code_version(path) }
            else if self.len() > MAX_FRAGMENT_CHARS { WRAPPED_LINES } else { "" };
        let modified = self
            .modified
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        #[cfg(unix)]
        return format!(
            "{version}{}:{modified}:{}:{}:{}:{}",
            self.len, self.identity.0, self.identity.1, self.identity.2, self.identity.3
        );
        #[cfg(not(unix))]
        format!("{version}{}:{modified}", self.len)
    }
}

#[derive(Default)]
pub(super) struct CheckoutStamp(Vec<(PathBuf, FileStamp)>);

impl CheckoutStamp {
    pub fn insert(&mut self, relative: &Path, stamp: FileStamp) {
        self.0.push((relative.to_owned(), stamp));
    }

    pub fn unchanged(&self, root: &Path) -> bool {
        self.0.iter().all(|(path, stamp)| FileStamp::read(&root.join(path)).as_ref() == Some(stamp))
    }
}

fn forbidden_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with('.')
        || matches!(
            name.as_str(),
            "secrets"
                | "node_modules"
                | "vendor"
                | "target"
                | "dist"
                | "build"
                | "coverage"
                | "graphify-out"
                | "__pycache__"
                | "id_rsa"
                | "id_ed25519"
                | "id_dsa"
                | "id_ecdsa"
                | "cargo.lock"
                | "package-lock.json"
                | "yarn.lock"
                | "pnpm-lock.yaml"
                | "bun.lock"
        )
        || name.starts_with("secret.")
        || name.starts_with("secrets.")
        || name.starts_with("credentials.")
        || name.ends_with(".encrypted")
        || name.ends_with(".enc.md")
}

fn protected_path(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::Normal(name) => name.to_str().is_none_or(forbidden_name),
        Component::ParentDir | Component::CurDir => true,
        Component::RootDir | Component::Prefix(_) => false,
    })
}

/// What the disk knows a file by. Git keeps the name that it had when it was added, and most Macs
/// open it with another case or another way to write its accents.
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    path.metadata().ok().map(|file| (file.dev(), file.ino()))
}

/// Whether two paths of linked sources are one file.
pub(in crate::whisperbuddy) fn same(a: &Path, b: &Path) -> bool {
    a == b || identity(a).is_some_and(|file| identity(b) == Some(file))
}

/// Tells the files that were left out, with any name. Saving one can make it another file on the disk,
/// so its name counts too. One that is gone cannot be told, and stays out.
pub(super) fn left_out(files: &[PathBuf]) -> impl Fn(&Path) -> bool + '_ {
    let known: Vec<_> = files.iter().filter_map(|file| identity(file)).collect();
    move |path| files.iter().any(|file| file == path)
        || !known.is_empty() && identity(path).is_none_or(|file| known.contains(&file))
}

/// Whether a linked folder of notes would read this file.
pub(super) fn note(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// Whether someone wrote this file for people to read, and not for a program.
pub(in crate::whisperbuddy) fn prose(path: &Path) -> bool {
    let extension = path.extension().map(|extension| extension.to_ascii_lowercase());
    match extension.as_ref().and_then(|extension| extension.to_str()) {
        Some(extension) => matches!(extension, "md" | "txt" | "rst"),
        None => matches!(path.file_name().and_then(|name| name.to_str()), Some("README" | "LICENSE")),
    }
}

pub(super) fn allowed_file(kind: Kind, path: &Path) -> bool {
    // Only tracked files are read. Generated output is not tracked, so a tracked
    // `build` folder holds the scripts that a team writes.
    let written = |part: &Component| kind == Kind::Git && part.as_os_str() == "build";
    if path.is_absolute() || protected_path(&path.components().filter(|part| !written(part)).collect::<PathBuf>()) {
        return false;
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match kind {
        Kind::Obsidian => note(path),
        Kind::Git => {
            matches!(
                extension.as_str(),
                "md" | "txt"
                    | "rst"
                    | "rs"
                    | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "mjs"
                    | "cjs"
                    | "py"
                    | "go"
                    | "java"
                    | "kt"
                    | "kts"
                    | "scala"
                    | "dart"
                    | "swift"
                    | "m"
                    | "mm"
                    | "h"
                    | "c"
                    | "cpp"
                    | "cc"
                    | "hpp"
                    | "cs"
                    | "rb"
                    | "php"
                    | "ex"
                    | "exs"
                    | "sh"
                    | "zsh"
                    | "lua"
                    | "sql"
                    | "graphql"
                    | "gql"
                    | "proto"
                    | "html"
                    | "css"
                    | "scss"
                    | "sass"
                    | "less"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "json"
                    | "xml"
                    | "vue"
                    | "svelte"
            ) || matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("Dockerfile" | "Makefile" | "Justfile" | "README" | "LICENSE")
            )
        }
    }
}

pub(super) fn registration_path(kind: Kind, path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || protected_path(path) || path.parent().is_none() {
        return Err(tr("Elige un archivo o una carpeta de fuentes permitida", "Choose an allowed file or source folder").into());
    }
    let metadata =
        fs::symlink_metadata(path).map_err(|_| tr("La fuente elegida no está disponible", "The selected source is unavailable"))?;
    if metadata.file_type().is_symlink() {
        return Err(tr("Elige la fuente directamente, sin un enlace simbólico", "Choose the source directly instead of a symbolic link").into());
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| tr("La fuente elegida no está disponible", "The selected source is unavailable"))?;
    if protected_path(&canonical) {
        return Err(tr("La ruta pertenece a una carpeta excluida del índice", "This path is in a folder excluded from the index").into());
    }
    match kind {
        Kind::Obsidian
            if metadata.is_dir()
                || (metadata.is_file()
                    && allowed_file(
                        kind,
                        Path::new(canonical.file_name().unwrap_or_default()),
                    )) =>
        {
            Ok(canonical)
        }
        Kind::Git if metadata.is_dir() => {
            if repository_root(&canonical).as_ref() != Some(&canonical) {
                return Err(tr("Elige la raíz de un checkout local de Git", "Choose the root of a local Git repository").into());
            }
            Ok(canonical)
        }
        Kind::Obsidian => Err(tr("Elige una nota Markdown o una carpeta de notas", "Choose a Markdown note or a folder of notes").into()),
        Kind::Git => Err(tr("Elige la raíz de un checkout local de Git", "Choose the root of a local Git repository").into()),
    }
}

pub(super) fn absolute_path(source: &LocalSource, relative: &Path) -> PathBuf {
    if source.single_file && source.path.file_name() == Some(relative.as_os_str()) {
        source.path.clone()
    } else {
        source.path.join(relative)
    }
}

fn roots_match(source: &LocalSource) -> bool {
    source
        .path
        .canonicalize()
        .is_ok_and(|canonical| canonical == source.path)
}

pub(super) fn enumerate(source: &LocalSource) -> Result<Scan> {
    if !roots_match(source) {
        return Err(tr("La fuente cambió de ubicación o ya no está disponible", "The source has moved or is no longer available").into());
    }
    match source.kind {
        Kind::Git => {
            let git = cached_git_info(&source.path)?;
            let mut paths: Vec<_> = git.tracked.iter().cloned().collect();
            paths.sort_unstable();
            if paths.len() > MAX_FILES {
                return Err(tr("El repositorio supera el límite de archivos indexables", "The repository exceeds the file indexing limit").into());
            }
            Ok(Scan {
                paths,
                git: Some(git),
            })
        }
        Kind::Obsidian if source.single_file => Ok(Scan {
            paths: vec![PathBuf::from(source.path.file_name().unwrap_or_default())],
            git: None,
        }),
        Kind::Obsidian => {
            let mut pending = vec![source.path.clone()];
            let mut paths = Vec::new();
            while let Some(directory) = pending.pop() {
                let children = fs::read_dir(&directory)
                    .map_err(|_| tr("Una carpeta de la fuente ya no está disponible", "A folder in the source is no longer available"))?;
                for entry in children.filter_map(std::result::Result::ok) {
                    let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    if forbidden_name(&name) {
                        continue;
                    }
                    let Ok(kind) = entry.file_type() else {
                        continue;
                    };
                    if kind.is_symlink() {
                        continue;
                    }
                    let path = entry.path();
                    if kind.is_dir() {
                        pending.push(path);
                    } else if kind.is_file() {
                        let relative = path
                            .strip_prefix(&source.path)
                            .map_err(|_| tr("Ruta de nota no válida", "Invalid note path"))?;
                        if allowed_file(source.kind, relative) {
                            paths.push(relative.to_owned());
                        }
                        if paths.len() > MAX_FILES {
                            return Err(tr("La carpeta supera el límite de notas indexables", "The folder exceeds the note indexing limit").into());
                        }
                    }
                }
            }
            paths.sort_unstable();
            Ok(Scan { paths, git: None })
        }
    }
}

pub(super) fn verify(
    source: &LocalSource,
    path: &Path,
    git_checks: &mut HashMap<String, Option<Arc<GitInfo>>>,
) -> Option<IndexedFile> {
    if !roots_match(source) {
        return None;
    }
    let git = if source.kind == Kind::Git {
        if !git_checks.contains_key(&source.id) {
            git_checks.insert(source.id.clone(), cached_git_info(&source.path).ok());
        }
        Some(git_checks.get(&source.id)?.as_deref()?)
    } else {
        None
    };
    load(source, path, git)
}

pub(super) fn prepare_git_checks(
    candidates: impl IntoIterator<Item = (LocalSource, PathBuf)>,
) -> HashMap<String, Option<Arc<GitInfo>>> {
    let mut roots: HashMap<String, PathBuf> = HashMap::new();
    for (source, relative) in candidates {
        if source.kind == Kind::Git && allowed_file(source.kind, &relative) {
            roots.entry(source.id).or_insert(source.path);
        }
    }
    roots
        .into_iter()
        .map(|(id, root)| (id, cached_git_info(&root).ok()))
        .collect()
}

type GitStamp = Vec<Option<FileStamp>>;

/// The files Git rewrites when the checked-out commit, the branch it follows or the
/// set of tracked files changes. A linked worktree keeps them elsewhere and is read
/// from Git every time.
fn git_stamp(root: &Path) -> Option<GitStamp> {
    let git = root.join(".git");
    if !fs::symlink_metadata(&git).is_ok_and(|meta| meta.is_dir()) {
        return None;
    }
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let branch = head
        .strip_prefix("ref: ")
        .map(str::trim)
        .filter(|name| Path::new(name).components().all(|part| matches!(part, Component::Normal(_))))
        .map(|name| git.join(name));
    Some(vec![
        FileStamp::read(&git.join("HEAD")),
        FileStamp::read(&git.join("index")),
        branch.and_then(|path| FileStamp::read(&path)),
        FileStamp::read(&git.join("packed-refs")),
    ])
}

/// Tracked files, HEAD and its blobs for a checkout. Running Git costs tens of
/// milliseconds per repository, which a question asked during a call cannot spare, so
/// the answer is reused until the repository changes.
fn cached_git_info(root: &Path) -> Result<Arc<GitInfo>> {
    static CACHE: LazyLock<Mutex<HashMap<PathBuf, (GitStamp, Arc<GitInfo>)>>> =
        LazyLock::new(Mutex::default);
    let Some(stamp) = git_stamp(root) else {
        return git_info(root, &[]).map(Arc::new);
    };
    if let Some((cached, info)) = CACHE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .get(root)
    {
        if *cached == stamp {
            return Ok(Arc::clone(info));
        }
    }
    let info = Arc::new(git_info(root, &[])?);
    // Keep the answer only if the repository stayed still while Git read it.
    if git_stamp(root).as_ref() == Some(&stamp) {
        CACHE
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .insert(root.to_owned(), (stamp, Arc::clone(&info)));
    }
    Ok(info)
}

fn load(source: &LocalSource, relative: &Path, git: Option<&GitInfo>) -> Option<IndexedFile> {
    if !allowed_file(source.kind, relative)
        || git.is_some_and(|git| !git.tracked.contains(relative))
    {
        return None;
    }
    let path = absolute_path(source, relative);
    let text = read_text(&path).ok()?;
    if sensitive_content(&text) {
        return None;
    }
    let revision = hexadecimal(&Sha256::digest(text.as_bytes()));
    let commit = git.and_then(|git| {
        let head = git.head.as_ref()?;
        let blob = git.blobs.get(relative)?;
        if blob_matches(blob, text.as_bytes()) {
            Some(head.clone())
        } else {
            None
        }
    });
    Some(IndexedFile {
        text,
        revision,
        commit,
    })
}

fn blob_matches(blob: &str, bytes: &[u8]) -> bool {
    let header = format!("blob {}\0", bytes.len());
    if blob.len() == 40 {
        let mut sha = sha1::Sha1::new();
        sha.update(header.as_bytes());
        sha.update(bytes);
        hexadecimal(&sha.finalize()) == blob
    } else if blob.len() == 64 {
        let mut sha = Sha256::new();
        sha.update(header.as_bytes());
        sha.update(bytes);
        hexadecimal(&sha.finalize()) == blob
    } else {
        false
    }
}

#[cfg(unix)]
pub(super) fn safe_open(path: &Path) -> std::io::Result<File> {
    use rustix::fs::{open, openat, Mode, OFlags};

    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut directory = open("/", flags | OFlags::DIRECTORY, Mode::empty())?;
    let mut components = path.components().peekable();
    while let Some(component) = components.next() {
        let Component::Normal(component) = component else {
            continue;
        };
        if components.peek().is_none() {
            // NONBLOCK prevents a race with a device or FIFO from blocking a scan.
            return Ok(File::from(openat(
                &directory,
                component,
                flags | OFlags::NONBLOCK,
                Mode::empty(),
            )?));
        }
        directory = openat(
            &directory,
            component,
            flags | OFlags::DIRECTORY,
            Mode::empty(),
        )?;
    }
    Err(std::io::Error::other("Invalid file path"))
}

#[cfg(not(unix))]
pub(super) fn safe_open(path: &Path) -> std::io::Result<File> {
    if path.canonicalize()? != path {
        return Err(std::io::Error::other("Symbolic link not supported"));
    }
    File::open(path)
}

fn read_text(path: &Path) -> Result<String> {
    let file =
        safe_open(path).map_err(|_| tr("No se pudo abrir el archivo local sin seguir enlaces", "Could not open the local file without following links"))?;
    let metadata = file
        .metadata()
        .map_err(|_| tr("No se pudo comprobar el archivo local", "Could not check the local file"))?;
    if !metadata.is_file() || metadata.len() > MAX_FILE {
        return Err(tr("El archivo local no es texto o supera el límite de tamaño", "The local file is not text or exceeds the size limit").into());
    }
    let mut buffer = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| tr("No se pudo leer el archivo local", "Could not read the local file"))?;
    if buffer.len() as u64 > MAX_FILE || buffer.contains(&0) {
        return Err(tr("El archivo local no es texto o supera el límite de tamaño", "The local file is not text or exceeds the size limit").into());
    }
    String::from_utf8(buffer).map_err(|_| tr("El archivo local no está en UTF-8", "The local file is not UTF-8 encoded").into())
}

fn git_command(root: &Path) -> Command {
    #[cfg(target_os = "macos")]
    let binary = "/usr/bin/git";
    #[cfg(not(target_os = "macos"))]
    let binary = "git";
    let mut git = Command::new(binary);
    for key in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_CONFIG",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_NAMESPACE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        git.env_remove(key);
    }
    git.arg("-C")
        .arg(root)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    git
}

fn git_output(root: &Path, args: &[&str], filters: &[PathBuf]) -> Option<Output> {
    let mut command = git_command(root);
    command.args(args);
    if !filters.is_empty() {
        command.arg("--").args(filters);
    }
    let result = command.output().ok()?;
    if result.status.success() && result.stdout.len() < 24 * 1024 * 1024 {
        Some(result)
    } else {
        None
    }
}

pub(super) fn checkout_matches(root: &Path, commit: &str) -> bool {
    // Compare staged entries only. Reading the worktree with Git can invoke
    // repository-specific clean filters, so the files are checked in Rust.
    git_output(
        root,
        &[
            "diff-index",
            "--cached",
            "--name-only",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=all",
            commit,
            "--",
        ],
        &[],
    )
    .is_some_and(|output| output.stdout.is_empty())
}

fn repository_root(path: &Path) -> Option<PathBuf> {
    let output = git_output(path, &["rev-parse", "--show-toplevel"], &[])?;
    let resolved = std::str::from_utf8(&output.stdout)
        .ok()?
        .trim_end_matches(['\r', '\n']);
    PathBuf::from(resolved).canonicalize().ok()
}

fn git_info(root: &Path, filters: &[PathBuf]) -> Result<GitInfo> {
    let git_dir = root.join(".git");
    if !fs::symlink_metadata(git_dir)
        .is_ok_and(|meta| !meta.file_type().is_symlink() && (meta.is_file() || meta.is_dir()))
    {
        return Err(tr("La raíz de Git ya no está disponible", "The Git root is no longer available").into());
    }
    let listing = git_output(root, &["ls-files", "--stage", "-z"], filters)
        .ok_or(tr("No se pudo leer la lista de archivos rastreados por Git", "Could not list the files tracked by Git"))?;
    let tracked = path_entries(&listing.stdout)
        .filter_map(|(meta, path)| {
            let mut columns = meta.split_ascii_whitespace();
            let mode = columns.next()?;
            columns.next()?;
            let stage = columns.next()?;
            (matches!(mode, "100644" | "100755") && stage == "0" && allowed_file(Kind::Git, &path))
                .then_some(path)
        })
        .collect();
    let head = git_output(root, &["rev-parse", "--verify", "HEAD"], &[])
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|head| head.trim().to_owned())
        .filter(|head| {
            matches!(head.len(), 40 | 64) && head.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
    let blobs = head
        .as_deref()
        .and_then(|head| git_output(root, &["ls-tree", "-r", "-z", "--full-tree", head], filters))
        .map(|output| {
            path_entries(&output.stdout)
                .filter_map(|(meta, path)| {
                    let mut columns = meta.split_ascii_whitespace();
                    if !matches!(columns.next()?, "100644" | "100755") || columns.next()? != "blob"
                    {
                        return None;
                    }
                    Some((path, columns.next()?.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(GitInfo {
        tracked,
        head,
        blobs,
    })
}

fn path_entries(output: &[u8]) -> impl Iterator<Item = (&str, PathBuf)> {
    output.split(|byte| *byte == 0).filter_map(|line| {
        let (metadata, path) = std::str::from_utf8(line).ok()?.split_once('\t')?;
        if path.chars().any(char::is_control) {
            return None;
        }
        Some((metadata, PathBuf::from(path)))
    })
}

fn frontmatter_end(lines: &[&str]) -> Option<usize> {
    if !lines
        .first()
        .is_some_and(|line| line.trim_start_matches('\u{feff}').trim() == "---")
    {
        return None;
    }
    lines
        .iter()
        .enumerate()
        .skip(1)
        .take(120)
        .find_map(|(index, line)| matches!(line.trim(), "---" | "...").then_some(index))
}

fn frontmatter(lines: &[&str]) -> (HashMap<String, String>, usize) {
    let Some(close) = frontmatter_end(lines) else {
        return (HashMap::new(), 0);
    };
    let mut fields = HashMap::<String, String>::new();
    let mut list_key = String::new();
    for line in &lines[1..close] {
        if let Some(value) = line.trim().strip_prefix("- ") {
            if let Some(values) = fields.get_mut(&list_key) {
                values.push(' ');
                values.push_str(value);
            }
        } else if let Some((key, value)) = line.split_once(':') {
            list_key = key.trim().to_ascii_lowercase();
            fields.insert(
                list_key.clone(),
                value.trim().trim_matches(['\'', '"']).to_owned(),
            );
        }
    }
    (fields, close + 1)
}

pub(super) fn vocabulary_note_names(path: &Path, text: &str) -> Vec<String> {
    fn value(raw: &str) -> &str {
        raw.trim().trim_matches(['\'', '"']).trim()
    }

    let mut names = Vec::new();
    if let Some(filename) = path.file_stem().and_then(|part| part.to_str()) {
        names.push(super::vocabulary::name_prefix(filename).to_owned());
    }
    let lines: Vec<_> = text.lines().take(121).collect();
    let Some(close) = frontmatter_end(&lines) else {
        return names;
    };
    let mut alias_list = false;
    let mut alias_indent = None;
    for line in &lines[1..close] {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(alias) = trimmed.strip_prefix("- ") {
            if alias_list {
                let indent = line.len() - trimmed.len();
                if *alias_indent.get_or_insert(indent) != indent {
                    alias_list = false;
                } else if alias.len() <= 64 {
                    names.push(value(alias).to_owned());
                }
            }
        } else {
            alias_list = false;
            alias_indent = None;
            if line.len() != trimmed.len() {
                continue;
            }
            let Some((key, raw)) = line.split_once(':') else { continue; };
            let key = key.trim().to_ascii_lowercase();
            let raw = raw.trim();
            if raw.len() > 512 {
                continue;
            }
            match key.as_str() {
                "title" | "titulo" => names.push(super::vocabulary::name_prefix(value(raw)).to_owned()),
                "alias" | "aliases" if raw.is_empty() => alias_list = true,
                "alias" | "aliases" => {
                    if let Some(items) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                        let mut start = 0;
                        let mut quote = None;
                        for (index, ch) in items.char_indices() {
                            match quote {
                                Some(open) if ch == open => quote = None,
                                None if matches!(ch, '\'' | '"') => quote = Some(ch),
                                None if ch == ',' => {
                                    names.push(value(&items[start..index]).to_owned());
                                    start = index + 1;
                                }
                                _ => {}
                            }
                            if names.len() >= 8 {
                                break;
                            }
                        }
                        if quote.is_none() && names.len() < 8 {
                            names.push(value(&items[start..]).to_owned());
                        }
                    } else {
                        names.push(value(raw).to_owned());
                    }
                }
                _ => {}
            }
        }
        if names.len() >= 8 {
            names.truncate(8);
            break;
        }
    }
    names
}

pub(super) fn suggest_repo(path: &Path) -> Result<Option<RepoHint>> {
    let path = registration_path(Kind::Obsidian, path)?;
    if !path.is_file() {
        return Ok(None);
    }
    let note = read_text(&path)?;
    if sensitive_content(&note) {
        return Ok(None);
    }
    let (mut fields, _) = frontmatter(&note.lines().collect::<Vec<_>>());
    let Some(raw) = fields.remove("ruta").filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let path = if let Some(relative) = raw.strip_prefix("~/") {
        let Some(home) = std::env::var_os("HOME") else {
            return Ok(None);
        };
        PathBuf::from(home).join(relative)
    } else {
        PathBuf::from(raw)
    };
    let Ok(path) = registration_path(Kind::Git, &path) else {
        return Ok(None);
    };
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Repositorio")
        .to_owned();
    Ok(Some(RepoHint { path, label }))
}

pub(super) fn wiki_links(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("[[").skip(1).filter_map(|part| {
        let note = part.split_once("]]")?.0;
        let target = note.split(['|', '#']).next()?.trim();
        let name = target.rsplit('/').next()?.trim_end_matches(".md");
        (!name.is_empty() && name.chars().count() <= 100).then(|| name.to_owned())
    })
}

fn heading(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let hashes = line.bytes().take_while(|&byte| byte == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let name = line[hashes..]
        .strip_prefix(' ')?
        .trim()
        .trim_end_matches('#')
        .trim_end();
    (!name.is_empty()).then_some(name)
}

fn block_id(line: &str) -> Option<&str> {
    let token = line.split_whitespace().next_back()?.strip_prefix('^')?;
    (!token.is_empty()
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
    .then_some(token)
}

pub(super) fn symbol(line: &str, extension: &str) -> Option<String> {
    if line.trim_start().starts_with(['/', '#', '*']) {
        return None;
    }
    let words: Vec<_> = line
        .split(|character: char| !(character.is_alphanumeric() || matches!(character, '_' | '$')))
        .filter(|word| !word.is_empty())
        .take(12)
        .collect();
    let declaration = match extension {
        "rs" => &[
            "fn", "struct", "enum", "trait", "type", "const", "static", "mod", "impl",
        ][..],
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            &["function", "class", "interface", "type", "const", "enum"][..]
        }
        "py" | "rb" => &["def", "class"][..],
        "go" | "swift" => &["func", "type", "struct", "protocol", "class", "enum"][..],
        "kt" | "kts" => &["fun", "class", "interface", "object"][..],
        "dart" => &["class", "enum", "mixin", "extension", "typedef"][..],
        _ => &["class", "struct", "enum", "interface", "function"][..],
    };
    // `func (r *Repo) Save(` and `fun <T> List<T>.second(` name the routine last.
    let routine = match extension {
        "go" => line.trim_start().strip_prefix("func (").and_then(|rest| rest.split_once(')')).map(|(_, rest)| rest),
        "kt" | "kts" => line.split_once("fun ").map(|(_, rest)| rest)
            .filter(|rest| rest.split('(').next().is_some_and(|name| name.contains(['<', '.']))),
        _ => None,
    };
    let name = match routine.and_then(|rest| last_word(rest.split('(').next()?)) {
        Some(name) => name,
        None => words.windows(2).find_map(|pair| declaration.contains(&pair[0]).then_some(pair[1]))
            .or_else(|| typed_signature(extension).then(|| method(line)).flatten())?,
    };
    if name
        .chars()
        .next()
        .is_none_or(|first| !(first.is_alphabetic() || matches!(first, '_' | '$')))
    {
        return None;
    }
    Some(name.to_owned())
}

fn last_word(text: &str) -> Option<&str> {
    text.trim_end().rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$'))).next().filter(|word| !word.is_empty())
}

/// Name of a routine declared as `Duration timeout(int tries) {`. A call has no
/// type before its name, and an expression has something else before it.
fn method(line: &str) -> Option<&str> {
    let line = line.trim();
    let (before, after) = line.split_once('(')?;
    let name = last_word(before)?;
    let before = before.strip_suffix(name)?.trim_end_matches("::");
    let kind = before.trim_end();
    let kind_word = last_word(kind.trim_end_matches(['>', '?', '*', '&', ']', '[']))?;
    let plain = before.ends_with([' ', '*', '&', ':']) && !before.replace("::", "").contains([':', '=', '"', '\'', '+', '-', '!', '{', '}', ')'])
        && !kind.ends_with([',', '.', '<'])
        && !before.split(|c: char| !c.is_alphanumeric()).any(|word| matches!(word, "return" | "throw" | "new" | "else"
            | "await" | "yield" | "case" | "if" | "for" | "while" | "switch" | "catch" | "assert" | "delete" | "using" | "in" | "import"))
        && !matches!(kind_word, "const" | "final" | "static" | "late" | "var" | "required" | "public" | "private"
            | "protected" | "async" | "extends" | "implements" | "with" | "super" | "this" | "default" | "operator");
    // A prototype ends here. Its body is somewhere else.
    (plain && !after.ends_with(';') || plain && after.contains("=>")).then_some(name)
}

/// Split oversized paragraphs without changing physical line numbers. Prefer
/// a nearby word boundary, but make progress even on unbroken UTF-8 input.
fn passages(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let end = match text.char_indices().nth(MAX_FRAGMENT_CHARS) {
            Some((end, _)) => text[..end].char_indices().rev().take(128)
                .find(|(_, ch)| ch.is_whitespace())
                .map_or(end, |(offset, ch)| offset + ch.len_utf8()),
            None => text.len(),
        };
        let (part, rest) = text.split_at(end);
        text = rest;
        Some(part)
    })
}

// Documentation immediately before a declaration belongs to its API. Index
// only its leading prose, leaving citation text, line ranges and IDs intact.
// Skip example code and never follow a link outside the authorized file.
fn declaration_docs(lines: &[&str]) -> String {
    let count = lines.iter().rev().take(64).take_while(|line| {
        let line = line.trim();
        line.starts_with("///") || line.starts_with("#[")
            || line.starts_with("/**") || line.starts_with("* ") || line == "*/"
    }).count();
    let mut result = String::new();
    for line in &lines[lines.len() - count..] {
        let line = line.trim();
        if line.starts_with("#[") { continue; }
        let prose = line.trim_matches(['/', '*', ' ']);
        if prose.starts_with(['#', '`']) || prose.starts_with("@example") { break; }
        if !prose.is_empty() {
            if !result.is_empty() { result.push(' '); }
            result.extend(prose.chars().take(320usize.saturating_sub(result.len())));
        }
        if result.len() >= 320 { break; }
    }
    result
}

pub(super) fn fragments(source: &LocalSource, path: &Path, text: &str) -> Vec<Fragment> {
    let lines: Vec<_> = text.lines().collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let markdown = extension == "md";
    let (fields, start) = if markdown {
        frontmatter(&lines)
    } else {
        (HashMap::new(), 0)
    };
    let file_title = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(&source.label);
    let title = fields
        .get("title")
        .or_else(|| fields.get("titulo"))
        .filter(|title| !title.is_empty())
        .map(String::as_str)
        .unwrap_or(file_title);
    let tags = ["aliases", "alias", "tags", "proyecto", "project"]
        .iter()
        .filter_map(|key| fields.get(*key))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let mut boundaries = vec![(start, None::<String>)];
    let mut code_fence = None;
    for (index, line) in lines.iter().enumerate().skip(start) {
        let label = if markdown {
            let trimmed = line.trim_start();
            if let Some(fence) = ["```", "~~~"]
                .into_iter()
                .find(|fence| trimmed.starts_with(fence))
            {
                if code_fence == Some(fence) {
                    code_fence = None;
                } else if code_fence.is_none() {
                    code_fence = Some(fence);
                }
                None
            } else if code_fence.is_none() {
                heading(line).map(|name| name.chars().take(MAX_FRAGMENT_CHARS).collect())
            } else {
                None
            }
        } else if line.len() <= 300 {
            symbol(line, &extension)
        } else {
            None
        };
        if let Some(label) = label {
            if index == boundaries.last().map_or(usize::MAX, |(start, _)| *start) {
                boundaries.last_mut().expect("initial boundary").1 = Some(label);
            } else {
                boundaries.push((index, Some(label)));
            }
        }
    }
    boundaries.push((lines.len(), None));
    let mut chunks = Vec::new();
    let mut occurrences = HashMap::<String, usize>::new();
    let mut enclosing = Vec::<(usize, String)>::new();
    for bounds in boundaries.windows(2) {
        let (start, label) = &bounds[0];
        let end = bounds[1].0;
        // A local declaration (especially a JS const) starts a citation of
        // its own. Preserve the enclosing routine as a retrieval hint only.
        // Never join passages or change the source location of the citation.
        let mut parent = None;
        let mut docs = String::new();
        if !markdown && is_code(path) && *start < lines.len() {
            let line = lines[*start];
            let indent = line.len() - line.trim_start().len();
            enclosing.retain(|(depth, _)| *depth < indent);
            parent = enclosing.last().map(|(_, words)| words.clone());
            if let Some(name) = label {
                let routine = line.split_whitespace().take(6).any(|word| {
                    matches!(word, "fn" | "function" | "func" | "fun" | "def" | "class")
                }) || line.contains("=> {") || typed_signature(&extension);
                if routine { docs = declaration_docs(&lines[..*start]); }
                if routine && !line.trim_end().ends_with('}') {
                    enclosing.push((indent, lexical_words(name).join(" ")));
                }
            }
        }
        let label_key = label.as_deref().unwrap_or("").to_lowercase();
        let occurrence = occurrences.entry(label_key.clone()).or_default();
        *occurrence += 1;
        let mut chunk_start = *start;
        let mut ordinal = 0;
        while chunk_start < end {
            let mut chunk_end = chunk_start;
            let mut text = String::new();
            while chunk_end < end && chunk_end < chunk_start + 42 {
                let line = lines[chunk_end];
                if !text.is_empty()
                    && text.chars().count() + line.chars().count() + 1 > MAX_FRAGMENT_CHARS
                {
                    break;
                }
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(line);
                chunk_end += 1;
            }
            let block = markdown
                .then(|| lines[chunk_start..chunk_end].iter().find_map(|line| block_id(line)))
                .flatten()
                .map(str::to_owned);
            for (part, passage) in passages(&text).enumerate() {
                let body = passage.trim().to_owned();
                if body.is_empty() {
                    continue;
                }
                let links = if markdown {
                    wiki_links(&body).collect::<Vec<_>>().join(" ")
                } else {
                    String::new()
                };
                let mut symbols = if markdown {
                    String::new()
                } else {
                    label
                        .as_deref()
                        .map(|symbol| lexical_words(symbol).join(" "))
                        .unwrap_or_default()
                };
                // FTS splits on underscores but not on case changes. Index just
                // the additional words in calls and expressions, never changing
                // the cited body, its line boundaries or its stable key.
                if is_code(path) {
                    if let Some(words) = &parent {
                        symbols.push(' ');
                        symbols.push_str(words);
                    }
                    let mut seen = HashSet::new();
                    for word in body.split(|ch: char| !ch.is_alphanumeric()) {
                        if word.len() > 160 || !word.bytes().any(|b| b.is_ascii_uppercase()) {
                            continue;
                        }
                        for part in case_parts(word).filter(|word| word.len() >= 3) {
                            if seen.len() < 64 && seen.insert(part) {
                                symbols.push(' ');
                                symbols.push_str(part);
                            }
                        }
                        if seen.len() == 64 {
                            break;
                        }
                    }
                }
                if ordinal == 0 && part == 0 && !docs.is_empty() {
                    symbols.push_str("\n@doc ");
                    symbols.push_str(&docs);
                }
                let mut key = if let Some(block) = &block {
                    format!("block:{block}:{occurrence}:{ordinal}")
                } else {
                    format!("section:{label_key}:{occurrence}:{ordinal}")
                };
                // Preserve both the original anchor and the ordinals of later lines.
                if part > 0 {
                    key.push_str(&format!(":part:{part}"));
                }
                chunks.push(Fragment {
                    key,
                    title: title.to_owned(),
                    heading: label.clone(),
                    block: block.clone(),
                    start_line: chunk_start + 1,
                    end_line: chunk_end,
                    metadata: format!(
                        "{} {} {tags} {links} {symbols}",
                        path.display(),
                        source.label
                    ),
                    text: body,
                });
            }
            chunk_start = chunk_end;
            ordinal += 1;
        }
    }
    chunks
}

// Only emit extra components for compound names, e.g. CSVBuffer → CSV, Buffer.
fn case_parts(word: &str) -> impl Iterator<Item = &str> {
    let mut previous = None::<char>;
    let mut start = 0;
    let mut chars = word.char_indices().peekable();
    std::iter::from_fn(move || {
        while let Some((offset, current)) = chars.next() {
            let last = previous.replace(current);
            if current.is_uppercase()
                && last.is_some_and(|last| {
                    last.is_lowercase() || last.is_numeric()
                        || (last.is_uppercase() && chars.peek().is_some_and(|(_, next)| next.is_lowercase()))
                })
            {
                let part = &word[start..offset];
                start = offset;
                return Some(part);
            }
        }
        (start > 0 && start < word.len()).then(|| {
            let part = &word[start..];
            start = word.len();
            part
        })
    })
}

fn lexical_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for word in text
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        words.push(word.to_lowercase());
        words.extend(case_parts(word).map(str::to_lowercase));
    }
    words
}

#[derive(Clone, Copy)]
enum CodeIntent {
    Production,
    Tests,
}

// A test requested as a deliverable does not identify a source file. Keep
// searching for the implementation and its helpers unless there is a separate
// reference to an existing test, mock or fixture.
fn references_tests(words: &[String]) -> bool {
    words.iter().enumerate().any(|(i, word)| match word.as_str() {
        "mock" | "mocks" | "fixture" | "fixtures" => true,
        "test" | "tests" | "prueba" | "pruebas" => {
            let verb = words[..i].iter().rev().take(4).map(String::as_str)
                .find(|w| !matches!(*w,
                    "a" | "an" | "one" | "new" | "unit" | "regression" | "integration"
                    | "concrete" | "failing" | "boundary" | "positive" | "negative"
                    | "una" | "unas" | "nueva" | "nuevas"));
            // The request can coordinate two deliverables under one verb,
            // for example "propose a fix and a regression test".
            let coordinated = matches!(verb, Some("and" | "y"))
                && words[..i].iter().rev().take(12).any(|w| matches!(w.as_str(),
                    "fix" | "patch" | "correction" | "change" | "solution" | "replacement"
                    | "cambio" | "corrección" | "correccion" | "solución" | "solucion" | "parche"))
                && words[..i].iter().rev().take(12).any(|w|matches!(w.as_str(),
                    "propose" | "suggest" | "write" | "give" | "provide" | "design"
                    | "propón" | "propon" | "sugiere" | "dame" | "escribe" | "diseña"));
            !coordinated && !matches!(verb, Some(
                "write" | "add" | "create" | "give" | "propose" | "include" | "suggest" | "provide"
                | "escribe" | "añade" | "anade" | "crea" | "da" | "propón" | "propon"
                | "incluye" | "sugiere" | "dame"
            ))
        }
        _ => false,
    })
}

pub(super) struct SearchTerms {
    operations: super::semantic::Operations,
    pub expression: String,
    pub precise_expression: Option<String>,
    group_count: usize,
    // Narrow the hot prefix loop to one ASCII initial (or non-letter bucket).
    prefixes: [Vec<(String, u32)>; 27],
    code_intent: Option<CodeIntent>,
    caller_symbols: Vec<String>,
    named_symbols: Vec<String>,
    implementation: bool,
    api_lookup: bool,
    behavior: bool,
    conditional: bool,
    sequence: bool,
    normalization: bool,
    technical: bool,
    quantity: bool,
    creation: bool,
    mutation: bool,
    duration: bool,
    shortcut_lookup: bool,
    pub(super) descriptive: bool,
    exact: Vec<String>,
    full: String,
}

impl SearchTerms {
    fn bucket(word: &str) -> usize {
        word.as_bytes().first().filter(|b| b.is_ascii_lowercase())
            .map_or(26, |b| usize::from(b - b'a'))
    }

    pub fn new(query: &str) -> Option<Self> {
        let stop_words = [
            "about",
            "al",
            "are",
            "could",
            "como",
            "cómo",
            "con",
            "cual",
            "cuál",
            "de",
            "del",
            "do",
            "does",
            "donde",
            "dónde",
            "el",
            "en",
            "es",
            "esta",
            "este",
            "exactamente",
            "for",
            "from",
            "how",
            "if",
            "is",
            "it",
            "la",
            "las",
            "los",
            "many",
            "of",
            "para",
            "por",
            "que",
            "qué",
            "se",
            "segun",
            "según",
            "sobre",
            "that",
            "the",
            "un",
            "una",
            "what",
            "when",
            "where",
            "which",
            "who",
            "will",
            "with",
            "would", "and", "can", "my", "or", "to", "this", "there", "your", "its", "into",
            "each", "both", "was", "did", "happens", "happen", "been", "have", "be", "an",
            "has", "after", "before", "another", "by", "should", "during", "them", "at", "may",
            "puedo", "puede", "podemos", "si", "sin", "otra", "otro", "cada", "mi", "alguien",
            "tengo", "antes", "después", "despues", "cuando", "cuándo", "parte", "part", "ser",
            "son", "sea", "sean", "nos", "dijo", "entre", "está", "cuánto", "cuanto",
            "app", "without", "while", "still", "already", "must",
            "desde", "pasa", "ocurre", "aplicación", "aplicacion", "sigue", "hace",
        ];
        let literal_words = lexical_words(query);
        // A symbol can contain words like "test" or "production". Keep
        // those parts for lexical recall, but only standalone terms and
        // path components can request a particular kind of source.
        let scope_words: Vec<_> = query
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .collect();
        let production = scope_words.iter().any(|word| {
            matches!(
                word.as_str(),
                "prod" | "producción" | "produccion" | "production"
            )
        });
        let tests = references_tests(&scope_words)
            || query.split_whitespace().any(|token| {
                let file = std::path::Path::new(token.trim_matches(|c: char| !c.is_alphanumeric()));
                file.extension().is_some() && is_code(file) && super::graphify::is_test_path(file)
            });
        let code_intent = match (production, tests) {
            (true, false) => Some(CodeIntent::Production),
            (false, true) => Some(CodeIntent::Tests),
            _ => None,
        };
        let mut tokens = HashSet::<String>::new();
        let words: Vec<String> = query
            .split(|character: char| !character.is_alphanumeric() && character != '_')
            .filter(|term| term.chars().count() >= 2 && term.chars().count() <= 80)
            .map(str::to_lowercase)
            .filter(|term| !stop_words.contains(&term.as_str()))
            .filter(|term| tokens.insert(term.clone()))
            .take(22)
            .collect();
        if words.is_empty() {
            return None;
        }
        // Preserve the literal route for named lookups. A descriptive query
        // can refer to an English identifier using Spanish nouns, or vice versa.
        // Match a family once, even in a bilingual passage.
        let lower = query.to_lowercase();
        let identifiers: Vec<_> = query.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .filter(|s| (3..=80).contains(&s.len()))
            .filter(|s| s.contains('_') || s.as_bytes().windows(2)
                .any(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase()))
            .take(4)
            .map(str::to_owned)
            .collect();
        let descriptive = words.len() >= 2
            && !lower.contains('/')
            && (identifiers.is_empty() || (words.len() >= 4
                && identifiers.iter().all(|word| !word.contains('_') && (word.starts_with(char::is_uppercase)
                    || word.as_bytes().iter().rev().take_while(|b| b.is_ascii_uppercase()).count() >= 2))
                && super::graph_direction(query).is_none()));
        let implementation = descriptive && [
            "where ", "how does ", "which part", "what part", "in the code", "which function",
            "dónde ", "donde ", "en qué archivo", "which file", "what file", "cómo ", "como ", "qué parte", "que parte",
            "implement", "en el código", "en el codigo", "qué función", "que funcion",
        ].iter().any(|cue| lower.contains(cue));
        let api_lookup = descriptive && literal_words.iter().any(|w| matches!(w.as_str(),
            "método" | "metodo" | "función" | "funcion" | "function" | "method" | "api" | "biblioteca"));
        let documentation = literal_words.iter().any(|word| matches!(word.as_str(),
            "history" | "changelog" | "docs" | "documentation" | "documentación" | "documentacion"
                | "historial" | "release" | "translation" | "traducción" | "i18n"
                | "requirement" | "requirements" | "requisito" | "requisitos" | "policy" | "política"));
        let documentation = documentation || lower.contains("user manual") || lower.contains("el manual");
        let behavior = descriptive && !documentation && (implementation || query.contains('?')
            || literal_words.iter().any(|word| matches!(word.as_str(),
                "when" | "if" | "why" | "does" | "can" | "si" | "cuando" | "cuándo" | "puede" | "puedo")));
        let duration = ["how long", "how often", "cuánto tiempo", "cuanto tiempo", "cada cuánto",
            "cada cuanto", "cuántos segundos", "how many seconds", "timeout", "duration", "intervalo"]
            .iter().any(|phrase| lower.contains(phrase));
        let creation = behavior && literal_words.iter().any(|w| matches!(w.as_str(),
            "crear" | "crea" | "inicial" | "nueva" | "nuevo" | "newly" | "create" | "creates" | "initialize" | "initial" | "new"));
        let mutation = behavior && literal_words.iter().any(|w| {
            ["extraig", "extraer", "extract", "recort", "trim", "truncate",
                "cancel", "duplic", "dedup", "desapare"].iter().any(|stem| w.starts_with(stem))
        });
        let quantity = behavior && literal_words.iter().any(|word| matches!(word.as_str(),
            "cuántos" | "cuantos" | "cuántas" | "cuantas" | "límite" | "limite" | "maximum" | "limit"));
        let sequence = behavior && literal_words.iter().any(|w| matches!(w.as_str(),
            "antes" | "después" | "despues" | "luego" | "mientras" | "primero" |
            "before" | "after" | "then" | "while" | "first"));
        let normalization = behavior && literal_words.iter().any(|word| {
            ["mayúscul", "mayuscul", "minúscul", "minuscul", "accent", "acent", "tilde",
                "diacri", "normaliz", "case", "uppercase", "lowercase"]
                .iter().any(|stem| word.starts_with(stem))
        });
        let conditional = literal_words.iter().any(|w| matches!(w.as_str(),
            "if" | "when" | "unless" | "why" | "si" | "cuando" | "cuándo" | "cómo" | "como" |
            "happens" | "pasa" | "ocurre" | "which" | "cuál" | "cual" | "depende" | "condición"
            | "condicion" | "condition" | "impide" | "evita" | "requires" | "requiere"))
            || lower.contains("how does") || lower.contains("por qué") || lower.contains("por que")
            || lower.trim_start_matches('¿').starts_with("al ")
            || literal_words.iter().any(|w| matches!(w.as_str(), "durante" | "whether"));
        let shortcut_lookup = descriptive && !implementation && code_intent.is_none()
            && literal_words.iter().any(|w| matches!(w.as_str(),
                "atajo" | "atajos" | "hotkey" | "shortcut" | "keybind" | "keybinding"))
            && literal_words.iter().any(|w| matches!(w.as_str(),
                "what" | "which" | "qué" | "que" | "cuál" | "cual"))
            && !literal_words.iter().any(|w| matches!(w.as_str(),
                "if" | "when" | "why" | "si" | "cuando" | "cuándo" | "happens" | "pasa" | "ocurre"));
        const DESCRIPTIVE_TERMS: &[&[&str]] = &[
            &["guard", "save", "saving", "writ", "persist"],
            &["copy", "copi", "clipboard", "portapapel"],
            &["lectur", "leer", "read", "carg", "load"],
            // A draft is a document, not a request to delete one.
            &["borrador", "draft"],
            &["borr", "elimin", "delet", "remov"],
            &["archivo", "file", "fichero"],
            &["busca", "búsque", "busque", "encuentr", "encontr", "search", "lookup", "find"],
            &["enví", "envia", "enviad", "send", "submit", "sent", "transmit"],
            &["valid", "verific", "comprueb", "comprob", "check"],
            &["descarg", "download"],
            &["tempor", "tmp"],
            &["coincid", "match", "mismatch"],
            &["sustitu", "reemplaz", "sobrescri", "replac", "overwrit"],
            &["mayúscul", "mayuscul", "minúscul", "minuscul", "lowercase", "uppercase", "casefold"],
            &["agrup", "group"],
            &["motor", "engine"],
            &["directo", "live", "streaming"],
            &["permis", "permission", "access", "acceso", "consent"],
            &["activ", "enabl", "habilit"],
            &["paus", "suspend"],
            &["cerr", "close", "dismiss", "termin", "finish", "releas", "liber"],
            &["dispositiv", "device"],
            &["entrada", "input"],
            &["salida", "output"],
            &["captur", "record", "grabac"],
            &["reunio", "reunió", "meeting"],
            &["bibliotec", "librar"],
            &["recuent", "conteo", "contar", "cuentan", "count", "statistic"],
            &["filtr", "filter", "where"],
            &["petici", "solicit", "request", "ask"],
            &["cambi", "modific", "chang", "switch", "edit", "actualiz", "updat"],
            &["idioma", "lengua", "language", "locale"],
            &["títul", "titul", "title"],
            &["tilde", "acent", "accent", "diacri"],
            &["manual", "mano"],
            &["eleg", "elig", "seleccion", "select", "choos", "current"],
            &["model"],
            &["ventana", "window"],
            &["principal", "main"],
            &["aplicaci", "application"],
            &["conflict", "contradic", "discrep", "difer", "differ", "distint"],
            &["compara", "compar", "contrast"],
            &["confirm", "aprob", "aprueb", "approv"],
            &["cifra", "númer", "numer", "number", "figure"],
            &["intervenci", "segment", "turn"],
            &["correg", "corrij", "correc"],
            &["entregab", "deliverab"],
            &["transcrip", "transcrib"],
            &["pantalla", "screen", "display"],
            &["restaur", "restor", "revert"],
            &["privac", "privad", "privat"],
            &["sesió", "sesion", "session"],
            &["pista", "track"],
            &["perfil", "profile"],
            &["defecto", "predetermin", "default"],
            &["anterior", "previo", "previous", "prior", "snapshot"],
            &["límite", "limite", "limit", "maximum", "máxim"],
            &["día", "dias", "day"],
            &["horas", "hours"],
            &["fecha", "date"],
            &["mensaj", "message"],
            &["alert", "warning", "avis", "notice", "notif"],
            &["teclado", "keyboard"],
            &["tecla", "key"],
            &["puls", "presion", "press", "held", "hold"],
            &["flech", "arrow"],
            &["pestañ", "pestan", "tab"],
            &["enfoq", "foco", "focus"],
            &["botón", "boton", "button"],
            &["primer", "first"],
            &["últim", "ultim", "last", "latest"],
            &["inicio", "inici", "empiez", "empez", "start", "begin"],
            &["solap", "superpon", "overlap"],
            &["calendari", "calendar"],
            &["evento", "event", "occurrence", "ocurrencia"],
            &["diálogo", "dialog", "modal"],
            &["privaci", "privacy", "privad", "private"],
            &["protecci", "proteg", "protect"],
            &["interfaz", "interface"],
            &["párrafo", "parrafo", "paragraph"],
            &["horario", "schedule"],
            &["prefer", "favou", "favori"],
            &["admitid", "soport", "support", "compatib"],
            &["sistema", "system"],
            &["permit", "autoriz", "authoriz", "allow"],
            &["hered", "inherit", "legacy", "legad", "antigu", "older"],
            &["abri", "abro", "abre", "open"],
            &["compart", "share"],
            &["adjunt", "attachment", "attach"],
            &["descart", "ignore", "discard", "skip", "dismiss"],
            &["automáti", "automati", "auto"],
            &["repet", "repit", "repeat", "duplic", "dedup"],
            &["nube", "cloud", "remot"],
            &["contenid", "content", "payload"],
            &["mism", "same", "identic", "idéntic"],
            &["nombre", "name"],
            &["págin", "pagin", "page"],
            &["escane", "scan"],
            &["imagen", "image"],
            &["reconoc", "recogni", "ocr"],
            &["texto", "text"],
            &["encabez", "heading", "header"],
            &["bloque", "block"],
            &["comentari", "comment"],
            &["muestr", "sample"],
            &["voz", "voice", "speech"],
            &["sonido", "sound", "audio"],
            &["altav", "speaker", "habl", "talker"],
            &["silencio", "silence", "silent"],
            &["ruido", "noise"],
            &["segund", "second"],
            &["tiempo", "time"],
            &["recient", "recent"],
            &["consulta", "query", "queries"],
            &["frase", "utterance", "sentence", "phrase"],
            &["reabr", "reopen"],
            &["enlac", "link"],
            &["añad", "agreg", "add", "insert", "attach"],
            &["omit", "ausent", "missing", "unplaced"],
            &["carpet", "folder", "director"],
            &["nota", "note"],
            &["contrat", "contract"],
            &["cancel", "anul"],
            &["cliente", "customer", "client"],
            &["responsab", "owner", "contact", "encarg", "quién", "quien"],
            &["trabajador", "worker"],
            &["versi", "snapshot", "revision"],
            &["precio", "price", "coste", "cost"],
            &["vigent", "current"],
            &["renov", "renew"],
            &["caduc", "caduqu", "expir", "vencim"],
            &["cuenta", "account"],
            &["fall", "fail", "error", "caída", "disconnect", "desconect"],
            &["revis", "review", "unreviewed"],
            &["asunt", "tema", "topic"],
            &["plazo", "period", "duraci", "duration"],
            &["ajust", "setting", "configur"],
            &["prepar", "setup"],
            &["fuente", "source"],
            &["cita", "citati", "referenc"],
            &["pregunt", "question"],
            &["respuesta", "answer", "reply"],
            &["resum", "summar"],
            &["decisi", "acuerd", "agreed"],
            &["document"],
            &["micrófono", "microfono", "microphone", "mic"],
        ];
        // A spoken Spanish term may map to a type, a standard abbreviation
        // or an operation. Expand in that direction only. A plain identifier
        // or an English word such as "map" keeps its literal lookup.
        const CODE_TERMS: &[(&str, &[&str])] = &[
            // Spoken operations, input formats and error handling. Use
            // whole word families, never app-specific symbols or paths.
            ("mutable", &["mut"]), ("modific", &["mut", "modify", "change"]),
            ("contien", &["contains", "has"]), ("contener", &["contains", "has"]),
            ("pertenec", &["belongs", "contains"]), ("opcional", &["option", "none"]),
            ("escritor", &["writer", "write"]), ("lectura", &["read", "input"]),
            ("guardado", &["stored", "saved"]),
            ("encontrad", &["found"]), ("ausencia", &["absent", "none"]),
            ("comparar", &["compare", "cmp"]), ("igualdad", &["equal", "eq"]),
            ("coincide", &["matches", "match"]), ("intercambi", &["swap", "exchange"]),
            ("unir", &["join", "merge"]), ("concaten", &["concat", "join"]),
            ("incorpora", &["append", "extend"]), ("inserta", &["insert"]),
            ("búsqueda", &["find", "search"]), ("quita", &["remove", "drop"]),
            ("repetid", &["duplicate", "repeat"]), ("subcadena", &["substring", "slice"]),
            ("divid", &["split", "divide"]), ("vaciar", &["clear", "empty"]),
            ("transform", &["transform", "convert"]), ("deriva", &["derive"]),
            ("resultado", &["result", "output"]),
            ("proveedor", &["provider", "vendor"]), ("etiquet", &["label", "tag"]),
            ("parámetro", &["parameter", "param"]), ("parametro", &["parameter", "param"]),
            ("argumento", &["argument", "arg"]), ("componente", &["component", "segment"]),
            ("tramo", &["segment"]), ("relativ", &["relative", "join"]),
            ("absolut", &["absolute"]), ("dominio", &["domain", "host"]),
            ("servidor", &["server", "host"]), ("puerto", &["port"]),
            ("protocolo", &["protocol", "scheme"]), ("esquema", &["scheme", "schema"]),
            ("enlace", &["link", "url"]), ("vista", &["view"]), ("menú", &["menu"]),
            ("válid", &["valid"]), ("marca", &["mark", "tag"]),
            ("recuper", &["get", "retrieve", "recover"]), ("texto", &["text"]),
            ("mantien", &["retain", "keep"]),
            ("consum", &["consume", "into"]),
            ("fragmento", &["fragment"]), ("origen", &["origin", "source"]),
            ("usuario", &["user"]), ("anfitri", &["host"]), ("redirec", &["redirect"]),
            ("analiz", &["parse", "analyze"]), ("resolv", &["resolve", "join"]),
            ("especif", &["specif"]), ("explícit", &["explicit"]),
            ("raíz", &["root"]), ("raiz", &["root"]),
            ("aclar", &["clarif"]), ("recomiend", &["recommend"]), ("recomend", &["recommend"]),
            ("español", &["spanish"]), ("inglés", &["english"]), ("ingles", &["english"]),
            ("actualizaci", &["update", "upgrade"]), ("arran", &["startup", "launch", "boot"]),
            ("vincul", &["link", "scope", "bind"]), ("sincron", &["sync"]),
            ("detector", &["detect"]),
            ("dispar", &["trigger", "fire"]), ("escucha", &["listen", "channel"]),
            ("interlocutor", &["speaker", "remote"]), ("flujo", &["stream", "flow"]),
            ("secuenc", &["sequence", "seq"]), ("bytes", &["byte"]),
            ("conviert", &["convert"]), ("hexadec", &["hex", "radix"]), ("representa", &["represent", "format"]),
            ("codific", &["encod"]), ("escritura", &["write", "writer"]), ("decodific", &["decode", "deserialize"]),
            ("imprim", &["print", "display"]),
            ("generad", &["generate", "output"]), ("omitid", &["skip", "missing"]), ("enumeraci", &["enum"]),
            ("barra", &["slash", "escape"]), ("comilla", &["quote"]), ("coma", &["comma", "trailingcomma"]),
            ("separador", &["separator", "delimiter"]),
            ("dígito", &["digit"]), ("signo", &["sign"]), ("símbolo", &["symbol"]),
            ("cabecera", &["header", "magic", "signature"]), ("prefij", &["prefix", "starts"]), ("sufij", &["suffix"]),
            ("reservad", &["reserved"]), ("puntero", &["pointer"]), ("rang", &["range", "bounds"]),
            ("desbord", &["overflow"]), ("redonde", &["round"]), ("fracción", &["fraction"]),
            ("vacía", &["empty"]), ("vacio", &["empty"]), ("vacia", &["empty"]),
            ("contenedor", &["container"]), ("colecci", &["collection"]),
            ("estructur", &["struct"]), ("matriz", &["array"]), ("diccionari", &["dict", "map"]),
            ("iterad", &["iterator", "iter"]), ("recorr", &["iter", "traverse"]),
            ("ordenad", &["sorted", "order"]), ("tamano", &["size", "len", "length"]),
            ("tamaño", &["size", "len", "length"]), ("longitud", &["len", "length"]),
            ("contador", &["counter", "count"]), ("acumul", &["accum", "sum"]),
            ("instante", &["instant", "timestamp"]),
            ("espera", &["wait", "timeout"]),
            ("faltant", &["missing", "absent"]), ("desconocid", &["unknown"]),
            ("malform", &["malformed", "invalid"]), ("inválid", &["invalid"]),
            ("acept", &["accept", "allow"]), ("requier", &["require"]),
            ("devuelv", &["return"]), ("devolver", &["return"]),
            ("distingu", &["distinguish", "detect"]),
            ("priorid", &["priority", "prefer"]),
            ("retroced", &["back", "rewind"]),
            ("reanud", &["resume"]), ("reinic", &["restart", "reset"]),
            ("deten", &["stop", "halt"]), ("interrump", &["interrupt", "abort"]),
            ("cierre", &["close", "shutdown"]),
            ("recurso", &["resource"]), ("bloqueo", &["lock", "block"]),
            ("almacen", &["storage", "store"]), ("memoria", &["memory"]),
            ("bruto", &["raw"]), ("crudo", &["raw"]), ("binari", &["binary"]), ("búfer", &["buffer"]),
            ("comprim", &["compress"]), ("paquete", &["package", "packet"]),
            ("direcci", &["address"]), ("conexi", &["connect"]),
            ("extraig", &["extract", "take"]), ("extraer", &["extract", "take"]), ("desapare", &["remove", "replace"]),
            ("reutiliz", &["reuse"]), ("lugar", &["place"]),
            ("exist", &["present"]), ("legib", &["pretty", "readable"]),
            ("sangr", &["indent"]), ("espacio", &["space", "whitespace"]),
            ("sobrant", &["trailing", "extra"]), ("final", &["end", "trailing"]),
            ("rechaz", &["reject", "invalid"]), ("caracter", &["char"]),
            ("pendient", &["pending", "queue", "unattended", "unanswered"]), ("contexto", &["context"]),
            ("utiliz", &["use"]), ("izquierd", &["left", "leading", "starts"]), ("crea", &["create", "new", "init"]),
            ("ocult", &["hide", "hidden"]),
            ("flotant", &["floating", "overlay"]),
            ("valor", &["value"]), ("tipado", &["type", "kind"]),
            ("cadena", &["string", "str"]), ("carácter", &["char"]), ("salto", &["newline", "break"]),
            ("entero", &["integer", "int"]), ("decimal", &["float", "f32", "f64"]),
            ("negativ", &["negative", "neg"]), ("positiv", &["positive", "pos"]),
            ("infinit", &["infinite", "infinity"]), ("finit", &["finite"]),
            ("boolean", &["bool"]), ("nulo", &["null", "none"]), ("vacío", &["empty"]),
            ("opción", &["option"]), ("opcion", &["option"]),
            ("objeto", &["object", "struct"]), ("propiedad", &["property", "field", "key"]),
            ("campo", &["field"]), ("clave", &["key"]), ("mapa", &["map"]),
            ("lista", &["list", "array", "vec"]), ("elemento", &["element", "item"]),
            ("cero", &["zero"]), ("índice", &["index", "idx"]), ("indice", &["index", "idx"]),
            ("corchet", &["bracket", "index"]), ("ruta", &["path", "pointer"]),
            ("orden", &["order", "sort"]), ("posici", &["position", "offset"]),
            ("columna", &["column", "col"]), ("línea", &["line"]), ("linea", &["line"]),
            ("anidad", &["nested", "nesting"]), ("profund", &["depth"]),
            ("lector", &["read", "reader"]), ("serializ", &["serialize"]),
            ("deserializ", &["deserialize"]), ("sintaxi", &["syntax"]),
            ("clasific", &["classif", "category"]), ("convert", &["convert", "cast"]),
            ("recort", &["trim", "truncate", "remove"]), ("punto", &["point"]),
            ("estado", &["state", "status"]), ("conserv", &["keep", "preserve", "retain"]),
            ("precisi", &["precision", "float", "fp32", "fp64"]), ("variante", &["variant"]),
            ("estéreo", &["stereo", "channel", "mono"]), ("estereo", &["stereo", "channel", "mono"]),
            ("canal", &["channel"]), ("mezcl", &["mix"]), ("frecuenc", &["frequency", "rate"]),
            ("reprodu", &["playback"]), ("cercan", &["near", "nearby"]),
            ("entrevist", &["interview"]), ("conversa", &["conversation"]),
            ("técnic", &["technical"]), ("términ", &["term"]), ("format", &["format"]),
            ("interval", &["interval", "delay", "duration"]), ("reintent", &["retry", "reopen"]), ("demor", &["delay"]),
            ("temporizador", &["timer", "timeout"]),
        ];
        const EQUIVALENTS: &[&[&str]] = &[
            &["atajo", "shortcut", "hotkey", "keybind"],
            &["retenc", "reten", "retain", "conserv"],
            &["recibo", "receipt"],
            &["acord", "agree", "aprob", "approv", "decid"],
            &[
                "propon", "propuest", "propos", "pendient", "pending", "suggest",
            ],
            &["plazo", "period", "duration"],
            &["factur", "invoice", "billing"],
            &["reintent", "retry", "attempt"],
            &["micrófono", "microfono", "microphone"],
            &["falla", "fail", "caída", "disconnect", "desconect"],
            &["activo", "active", "available", "disponib"],
            &["delimitador", "delimiter"],
            &["cobro", "pago", "payment"],
            &["recuper", "recover"],
            &["export"],
            &["archivo", "filename"],
            &["producción", "produccion", "production"],
        ];
        let mut seen_roots = HashSet::new();
        // Match a width only when the user explicitly names it in bits.
        // Unrelated numbers (a count, year or timeout) are not type names.
        let bit_width = literal_words.windows(2).find_map(|pair| {
            if !matches!(pair[1].as_str(), "bit" | "bits") { return None; }
            match pair[0].as_str() {
                "ocho" | "eight" => Some("8"),
                n @ ("8" | "16" | "32" | "64" | "128") => Some(n),
                _ => None,
            }
        });
        let mut technical = false;
        let calendar = words.iter().any(|w| w.starts_with("calendar"));
        let consent = literal_words.iter().any(|w| matches!(w.as_str(),
            "consent" | "permission" | "allow" | "without" | "autorizar" | "permiso" | "consentimiento"));
        let startup = ["al abrir", "al arrancar", "al iniciar", "on launch", "on startup", "at startup"]
            .iter().any(|term| lower.contains(term));
        let groups: Vec<Vec<String>> = words
            .iter()
            .filter_map(|word| {
                if identifiers.iter().any(|name| name.to_lowercase() == *word) {
                    return Some(vec![word.clone()]);
                }
                if descriptive {
                    // Avoid expanding short conversational words into unrelated
                    // identifiers such as load, handle and version.
                    if matches!(word.as_str(), "lo" | "yo" | "han" | "hay" | "ya" | "va" | "pero"
                        | "estoy" | "dos" | "más" | "todavía" | "than" | "none" | "me" | "le"
                        | "no" | "había" | "habia" | "tienen" | "tiene"
                        | "te" | "les" | "nosotros" | "durante" | "podría" | "podria" | "pueden") {
                        return None;
                    }
                    // A revision can refer to a stored version or to a
                    // review. The verb "revisar" retains its action sense.
                    if matches!(word.as_str(), "revisión" | "revision" | "revisiones" | "revisions") {
                        return seen_roots.insert("revis").then(|| vec![
                            "revis".into(), "review".into(), "version".into()]);
                    }
                    if calendar && word.starts_with("cita") {
                        return Some(vec!["event".into(), "appointment".into()]);
                    }
                    if matches!(word.as_str(), "lectura" | "escritura") && lower.contains("lectura") && lower.contains("escritura") {
                        return seen_roots.insert("io").then(|| vec!["io".into(), "read".into(), "write".into()]);
                    }
                    if calendar && (word.starts_with("meeting") || word.starts_with("reuni")) {
                        return seen_roots.insert("event").then(|| vec![
                            "meeting".into(), "reuni".into(), "event".into(), "occurrence".into()]);
                    }
                    if consent && (word.starts_with("agree") || word.starts_with("consent")) {
                        return seen_roots.insert("consent").then(|| vec![
                            "consent".into(), "autoriz".into(), "allow".into(), "authoriz".into(), "permission".into()]);
                    }
                    if lower.contains("fall back") && matches!(word.as_str(), "fall" | "back") {
                        return seen_roots.insert("fallback").then(|| vec!["fallback".into(), "default".into()]);
                    }
                    if startup && matches!(word.as_str(), "abrir" | "arrancar" | "iniciar" | "launch" | "startup") {
                        return Some(vec![word.clone(), "startup".into(), "launch".into()]);
                    }
                    // A setup assistant is often called a wizard. A visible
                    // assistant is normally a tool, a panel or a view.
                    if word.starts_with("asistent") && !lower.contains("asistente de ") {
                        return Some(vec!["asistent".into(), "assistant".into()]);
                    }
                    if word.starts_with("motor") && words.iter().any(|w| w.starts_with("transcri") || w.starts_with("model")) {
                        return Some(vec!["motor".into(), "engine".into(), "model".into()]);
                    }
                    if word.starts_with("paus") && mutation {
                        return Some(vec!["paus".into(), "suspend".into(), "stop".into()]);
                    }
                    if word.starts_with("consulta") && words.iter().any(|w| w.starts_with("cancel") || w.starts_with("pendient")) {
                        return Some(vec!["consulta".into(), "request".into(), "query".into()]);
                    }
                    if word.starts_with("pendient") && mutation {
                        return Some(vec!["pending".into(), "queue".into(), "unattended".into(), "active".into(), "outstanding".into()]);
                    }
                    if let Some(&(stem, aliases)) = CODE_TERMS.iter().find(|(stem, _)| word.starts_with(stem) && (*stem != "coma" || matches!(word.as_str(), "coma" | "comas"))) {
                        technical = true;
                        if !seen_roots.insert(stem) { return None; }
                        let mut terms: Vec<_> = std::iter::once(stem)
                            .chain(aliases.iter().copied()).map(str::to_owned).collect();
                        if let ("entero", Some(bits)) = (stem, bit_width) {
                            terms.extend([format!("i{bits}"), format!("u{bits}")]);
                        }
                        return Some(terms);
                    }
                }
                // Only expand the complete word, never an unrelated "economy".
                if descriptive && matches!(word.as_str(), "eco" | "echo") {
                    return seen_roots.insert("echo").then(|| vec!["eco".into(), "echo".into()]);
                }
                let alternatives = DESCRIPTIVE_TERMS
                    .iter()
                    .filter(|_| descriptive)
                    .chain(EQUIVALENTS)
                    .find(|group| group.iter().any(|term| word.starts_with(term)));
                match alternatives {
                    Some(group) if seen_roots.insert(group[0]) => {
                        Some(group.iter().map(|term| (*term).to_owned()).collect())
                    }
                    Some(_) => None,
                    None if descriptive && word.chars().all(char::is_alphabetic) => {
                        // Only trim productive endings from longer words. The
                        // prefix is used identically by FTS and local ranking.
                        let stem = ["iendo", "ando", "ados", "adas", "ing", "ed", "es", "s"]
                            .iter().find_map(|suffix| word.strip_suffix(suffix)
                                .filter(|stem| stem.chars().count() >= 5))
                            // Keep a final e when stripping -ed would make
                            // the remaining prefix too short (e.g. cached).
                            .or_else(|| word.ends_with("ed").then(|| word.strip_suffix('d')).flatten()
                                .filter(|stem| stem.chars().count() >= 5))
                            .unwrap_or(word);
                        Some(vec![stem.to_owned()])
                    }
                    None => Some(vec![word.clone()]),
                }
            })
            .collect();
        let expression = groups
            .iter()
            .flatten()
            .map(|term| format!("\"{term}\"*"))
            .collect::<Vec<_>>()
            .join(" OR ");
        let group_count = groups.len();
        if group_count == 0 { return None; }
        let mut prefixes = std::array::from_fn(|_| Vec::new());
        for (index, group) in groups.into_iter().enumerate() {
            for term in group {
                prefixes[Self::bucket(&term)].push((term, 1 << index));
            }
        }
        // A user often gives the symbol at the end of a long question.
        // Generic words can fill the short exact pass before its declaration
        // is even considered. Keep the broad pass as the fallback.
        let precise_words = if !descriptive && !identifiers.is_empty() {
            &identifiers
        } else {
            &words
        };
        let precise = precise_words
            .iter()
            .filter(|word| word.chars().count() >= 4)
            .take(6)
            .map(|word| format!("\"{word}\""))
            .collect::<Vec<_>>();
        let exact = query
            .split_whitespace()
            .map(|term| {
                term.trim_matches([
                    '.', '?', '¿', '!', '¡', '`', '\'', '"', ',', ';', '(', ')', '[', ']',
                ])
            })
            .filter(|term| term.chars().count() >= 2)
            .map(str::to_lowercase)
            .take(20)
            .collect();
        let full = query
            .trim_matches(['?', '¿', '!', '¡', '`', '\'', '"'])
            .trim()
            .to_lowercase();
        let named_symbols = identifiers.iter().map(|name| name.to_lowercase()).collect();
        let caller_symbols = if matches!(super::graph_direction(query), Some((super::graphify::Direction::Incoming, 1))) {
            identifiers
        } else {
            Vec::new()
        };
        Some(Self {
            operations: if behavior && !tests {
                super::semantic::Operations::from_query(&literal_words, duration)
            } else {
                super::semantic::Operations::default()
            },
            expression,
            precise_expression: (!precise.is_empty()).then(|| precise.join(" OR ")),
            group_count,
            prefixes,
            code_intent,
            caller_symbols,
            named_symbols,
            implementation,
            api_lookup,
            behavior: behavior && !shortcut_lookup,
            conditional,
            sequence,
            normalization,
            technical,
            quantity,
            creation,
            mutation,
            duration,
            shortcut_lookup,
            descriptive,
            exact,
            full,
        })
    }

    pub fn prefers_tests(&self) -> bool {
        matches!(self.code_intent, Some(CodeIntent::Tests))
    }

    pub fn caller_expression(&self) -> Option<String> {
        (!self.caller_symbols.is_empty()).then(|| {
            self.caller_symbols.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(" OR ")
        })
    }

    pub fn title_expression(note: &str) -> Option<String> {
        let tokens = note
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(12)
            .collect::<Vec<_>>();
        (!tokens.is_empty()).then(|| format!("title : \"{}\"", tokens.join(" ")))
    }

    // At most 22 independent query concepts. Count distinct concepts, not
    // repetitions of the same word or translations of that word.
    fn coverage(&self, text: &str) -> (u32, i32, i32) {
        self.coverage_in(text, &mut [0; 16], &mut 0)
    }

    fn ascii_mask(&self, word: &str) -> u32 {
        let bytes = word.as_bytes();
        let bucket = bytes[0].to_ascii_lowercase().wrapping_sub(b'a').min(26);
        let mut mask = 0;
        for (prefix, bit) in &self.prefixes[usize::from(bucket)] {
            if bytes.get(..prefix.len()).is_some_and(|s| s.eq_ignore_ascii_case(prefix.as_bytes())) {
                mask |= bit;
            }
        }
        mask
    }

    // Keep proximity across line breaks when scanning executable prefixes,
    // but report only the terms tested by the current line.
    fn coverage_in(&self, text: &str, window: &mut [u32; 16], cursor: &mut usize) -> (u32, i32, i32) {
        let mut covered = 0u32;
        let mut nearest = 0;
        let mut compound = 0;
        let words = text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty());
        for token in words {
            let mut mask = 0;
            for word in token.split('_').filter(|w| w.len() >= 2) {
                if word.is_ascii() {
                    // Most words in source and its metadata are lowercase.
                    // Avoid Unicode decomposition and temporary strings for
                    // those, while preserving case boundaries in identifiers.
                    mask |= self.ascii_mask(word);
                    if !word.as_bytes().iter().skip(1).any(u8::is_ascii_uppercase) {
                        continue;
                    }
                }
                let whole = (!word.is_ascii()).then_some(word);
                for part in whole.into_iter().chain(case_parts(word)).filter(|s| s.len() >= 2) {
                    if part.is_ascii() {
                        mask |= self.ascii_mask(part);
                        continue;
                    }
                    let folded = part.to_lowercase();
                    for (prefix, bit) in &self.prefixes[Self::bucket(&folded)] {
                        if folded.starts_with(prefix) {
                            mask |= bit;
                        }
                    }
                }
            }
            covered |= mask;
            window[*cursor] = mask;
            *cursor = (*cursor + 1) % window.len();
            if mask != 0 {
                let local = window.iter().fold(0u32, |acc, word| acc | word);
                nearest = nearest.max(local.count_ones() as i32);
                compound = compound.max(mask.count_ones() as i32);
            }
        }
        (covered, nearest, compound)
    }

    pub fn body_score(&self, hit: &super::ContextHit) -> i32 {
        self.coverage(&hit.text).0.count_ones() as i32
    }

    // A definition, its guard and its fallback may be separate passages.
    // Keep the normal diversity limit for notes, tests and generic matches.
    pub fn supporting_code(&self, hit: &super::ContextHit) -> bool {
        if !self.behavior || hit.kind != Kind::Git || !is_code(&hit.relative_path)
            || super::graphify::is_test_path(&hit.relative_path) {
            return false;
        }
        let matches = self.body_score(hit);
        matches >= 4 || (matches > 0 && (self.coverage(&hit.title).0 != 0
            || hit.heading.as_deref().is_some_and(|s| self.coverage(s).0 != 0)))
    }

    pub fn qualifies_for_precise_search(&self, hit: &super::ContextHit) -> bool {
        self.exact_score(hit) >= 5 || self.body_score(hit) >= self.group_count.min(2) as i32
    }

    pub fn relevance(&self, hit: &super::ContextHit) -> i32 {
        self.evidence(hit).1
    }

    fn behavior_signal(&self, hit: &super::ContextHit) -> i32 {
        if !self.behavior || hit.kind != Kind::Git {
            return 0;
        }
        let title = hit.title.to_ascii_lowercase();
        if title.starts_with("changelog") || title.starts_with("release-notes")
            || matches!(title.as_str(), "translations" | "strings")
            || hit.relative_path.components().any(|part| matches!(
                part.as_os_str().to_str(), Some("locales" | "translations" | "i18n")
            ))
        {
            return -12;
        }
        if super::graphify::is_test_path(&hit.relative_path) {
            return if self.code_intent.is_none() { -12 } else { 0 };
        }
        if !is_code(&hit.relative_path) {
            return 0;
        }
        // A label repeating the question is weaker than a condition or
        // operation involving the requested concepts. Keep the original text
        // eligible (e.g. validation errors, SQL), and score executable names
        // separately without counting labels as identifiers.
        let mut names = 0u32;
        let mut near = false;
        let mut window = [0; 16];
        let mut cursor = 0;
        let mut branch = false;
        let mut guards = 0;
        let mut tested = 0u32;
        let mut interval = false;
        let mut predicate = false;
        let mut operation = 0;
        let mut concrete_limit = false;
        for line in hit.text.lines().map(str::trim_start) {
            if line.starts_with(['/', '#', '<', '"', '\'', '`'])
                || line.starts_with("* ") || line.starts_with("*/")
                || line.starts_with("import ") || line.starts_with("use ")
            {
                continue;
            }
            // String-valued enum arms in a conditional describe behavior too.
            // Count them only in a decision, not a stand-alone UI label.
            if self.conditional && line.contains(['"', '\'']) && line.contains(" ? ") && line.contains(" : ") && line.contains("return ") {
                let on_line = self.coverage(line).0;
                if on_line.count_ones() >= 2 {
                    names |= on_line;
                    operation = operation.max(12 * on_line.count_ones().min(4) as i32);
                }
            }
            let prefix = line.split(['"', '\'', '`']).next().unwrap_or_default();
            let prefix = prefix.split_once("//").map_or(prefix, |(code, _)| code);
            let (covered, nearby, _) = self.coverage_in(prefix, &mut window, &mut cursor);
            names |= covered;
            near |= nearby > 1;
            // A single expression connecting different concepts is stronger
            // evidence than the same names spread over unrelated UI fields.
            // Count the strongest such operation once, regardless of length.
            let concepts = covered.count_ones();
            // Prefer a state change, a collection operation or an assignment
            // of a default only when that action matches the question.
            if self.conditional && concepts >= 2 && prefix.contains(" ? ")
                && (prefix.contains(" : undefined") || prefix.contains(" : null")) {
                operation = operation.max(16);
            }
            if self.sequence && concepts > 0 && (prefix.contains("(undefined)") || prefix.contains("(null)")) {
                operation = operation.max(16);
            }
            if self.sequence && concepts > 0 && (prefix.contains(" += ") || prefix.contains(" -= ") || prefix.contains(" = 0")) {
                operation = operation.max(38);
            }
            if self.mutation && concepts > 0 && (prefix.contains(".remove(") || prefix.contains(".replace(")
                || prefix.contains("::replace(") || prefix.contains(".filter(")) {
                operation = operation.max(18 * concepts.min(3) as i32);
            }
            if self.quantity && concepts > 0 && prefix.bytes().any(|b| b.is_ascii_digit())
                && (prefix.contains("const ") || prefix.contains("static ") || prefix.contains(": ")) {
                concrete_limit = true;
            }
            if self.mutation && prefix.contains(".filter(") && (prefix.contains("!=") || prefix.contains("==")) {
                operation = operation.max(38);
            }
            if self.technical && concepts > 0 && (prefix.contains(".sum(") || prefix.contains(".sum::<"))
                && prefix.contains(" / ") {
                operation = operation.max(42);
            }
            if self.conditional && concepts > 0 && (prefix.contains(".starts_with(") || prefix.contains(".ends_with(")) {
                operation = operation.max(24);
            }
            if concepts > 0 && !self.duration && self.conditional && line.contains(" ? ") && line.contains(" : ") && line.contains(" = ")
                && line.contains(" === ") && (line.contains("||") || line.matches(" === ").nth(1).is_some()) {
                // A conditional initializer often chooses between current and replacement values.
                operation = operation.max(24 + 6 * self.coverage(line).0.count_ones().min(3) as i32);
            }
            if concepts >= 2 && !self.duration {
                let initial = [": false", ": true", ": None", ": null", " = false", " = true"]
                    .iter().any(|value| prefix.contains(value));
                if initial && self.creation {
                    operation = operation.max(16 * concepts.min(4) as i32);
                }
            }
            if (self.technical || self.creation) && self.conditional && !self.duration && line.contains(": ") && line.contains(',') {
                // In object initializers a quoted literal may precede the field that
                // gets a default. Require a matching field outside the label.
                let mut fields = 0u32;
                let mut initial = false;
                for property in line.split(',') {
                    let Some((key, value)) = property.rsplit_once(':') else { continue };
                    let key = key.split_whitespace().last().unwrap_or_default();
                    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') { continue; }
                    fields |= self.coverage(key).0;
                    initial |= matches!(value.trim_start().split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next(),
                        Some("false" | "true"));
                }
                let spread = line.contains("...") && (line.contains("return {") || line.contains("({") || line.contains("[..."));
                if initial && fields != 0 && (spread || (self.creation && self.coverage("default").0 != 0)) {
                    operation = operation.max(28 * self.coverage(line).0.count_ones().min(3) as i32);
                }
            }
            if self.technical && self.conditional && line.contains("?.") && line.contains('(')
                && self.coverage(line.rsplit_once("?.").map_or("", |(_, call)| call.split('(').next().unwrap_or_default())).0 != 0 {
                operation = operation.max(22);
            }
            if self.normalization && concepts > 0 && [
                ".normalize(", ".replace(", "lowercase(", "uppercase(", "LowerCase(",
                "UpperCase(", "casefold(", "ignore_ascii_case(",
            ].iter().any(|operation| prefix.contains(operation)) {
                operation = operation.max(16);
            }
            if concepts >= 2 && !self.duration {
                let returns = prefix.contains("return ") && (prefix.contains(" ? ")
                    || prefix.contains("&&") || prefix.contains("||") || prefix.starts_with("if "));
                let applies = self.implementation && concepts >= 3 && prefix.contains('(')
                    && (prefix.contains('.') || prefix.contains("::"));
                let awaited = self.sequence && (prefix.contains("await ") || prefix.contains(".await"));
                if returns || awaited || applies {
                    operation = operation.max(3 * concepts.min(4) as i32 + if awaited { 6 } else { 0 });
                }
            }
            if self.duration && line.bytes().any(|b| b.is_ascii_digit()) {
                let lower = prefix.to_ascii_lowercase();
                interval |= ["ms", "duration", "second", "interval", "timeout", "millis"]
                    .iter().any(|unit| lower.contains(unit))
                    || (prefix.contains("saturating_sub(") && (prefix.contains("now") || prefix.contains("time")));
            } else if self.conditional && (prefix.starts_with("if ") || prefix.starts_with("match ")
                || prefix.contains("else if ")
                || ["==", "!=", " => ", " > ", " < ", " >= ", " <= ", " ? ", "&&", "||"]
                    .iter().any(|op| prefix.contains(op))) {
                guards += 1;
                tested |= covered;
                // A comparison that computes a result is often the answer to
                // the question; callers and labels can mention the same terms.
                predicate |= covered != 0 && (prefix.contains(" = ") || prefix.contains(": ")
                    || prefix.contains("else if ") || prefix.contains("return "));
            }
            branch |= prefix.starts_with("if ") || prefix.starts_with("match ")
                || prefix.contains("return ") || prefix.contains(" ? ")
                || prefix.contains("throw ") || prefix.contains("await ");
        }
        if names == 0 { return -5; }
        let relationship = if near && branch { 6 } else if near { 2 } else { 0 };
        if self.duration {
            return relationship + if interval { 20 } else { 0 };
        }
        let decision = 5 * guards.min(3) + 5 * tested.count_ones().min(2) as i32;
        relationship + decision + operation + 18 * i32::from(concrete_limit) + 8 * i32::from(predicate)
    }

    fn evidence(&self, hit: &super::ContextHit) -> (u32, i32) {
        let (body, nearby, compound) = self.coverage(&hit.text);
        let matches = body.count_ones() as i32;
        let repository = hit.kind == Kind::Git;
        let code = repository && is_code(&hit.relative_path);
        if !code && hit.text.starts_with('#') && !hit.text.contains('\n') {
            return (0, -1);
        }
        if matches == 0 {
            return (body, matches);
        }
        let test_path = repository && super::graphify::is_test_path(&hit.relative_path);
        let matches_intent = match self.code_intent {
            Some(CodeIntent::Production) => !test_path,
            Some(CodeIntent::Tests) => test_path,
            None => false,
        };
        let intent = if repository && matches_intent { 3 } else { 0 };
        if !self.descriptive {
            // Same declaration in a fixture and in the product. Prefer the
            // real one unless the question explicitly targeted tests.
            let fixture = i32::from(test_path && !self.prefers_tests());
            return (body, matches + intent - fixture);
        }
        // A short passage can legitimately rely on the enclosing symbol or
        // note title for its subject. Still require terms in the actual body.
        let title = self.coverage(&hit.title).0;
        let heading = hit.heading.as_deref().map_or(0, |h| self.coverage(h).0);
        let anchors = title | heading;
        let mut score = 3 * matches + 3 * nearby + 3 * intent
            + 2 * anchors.count_ones() as i32
            + 2 * (anchors & !body).count_ones() as i32;
        if !repository {
            // A note section describes the specific decision or pending item.
            // Its parent title applies to every sibling, including old ones.
            score += 4 * (heading & body).count_ones() as i32;
        }
        let named = code && !test_path && self.behavior && anchors != 0;
        if named {
            score += 5 * title.count_ones().min(2) as i32 + 3 * heading.count_ones().min(2) as i32;
            if heading & title != 0 { score += 8; }
        }
        if code && !test_path && !self.shortcut_lookup && (matches >= 2 || named) {
            score += if self.implementation { 12 } else { 5 };
            score += 6 * (compound - 1);
            let imports = hit.text.lines().all(|line| {
                let line = line.trim();
                line.is_empty() || line.starts_with("import ") || line.starts_with("use ")
                    || line.ends_with(',') && line.contains("::") && !line.contains('(')
            });
            // Dense tables of quoted alternatives often repeat the query
            // without implementing the operation described by its terms.
            let table = self.behavior && hit.text.lines().filter(|line| {
                line.matches("\", \"").count() >= 2 || line.matches("\".into()").count() >= 3
            }).take(3).count() == 3;
            if imports || table {
                score /= 5;
            } else if hit.text.len() < 520 && hit.text.contains('(') {
                // Compact calls and guards often carry a relation that the
                // surrounding UI or an import list only refers to.
                score += 7;
            }
            if hit.text.contains("Err(") || hit.text.contains("throw new ") {
                score += 3;
            }
            if self.behavior && hit.text.contains("SELECT ")
                && (hit.text.contains(" WHERE ") || hit.text.contains(" IS NULL")) {
                score += 10;
                // SQL can define a filter in a computed column rather than
                // the WHERE clause itself. Reward matching predicates, not
                // every reference to the same table in a statement.
                let predicates = hit.text.lines().filter(|line| {
                    line.contains(" AND ") || line.contains(" OR ") || line.contains(" IN (")
                        || line.contains(" CASE WHEN ")
                }).fold(0u32, |seen, line| seen | self.coverage(line).0);
                if predicates.count_ones() >= 2 {
                    score += 5 * predicates.count_ones().min(4) as i32;
                }
            }
            if self.behavior && self.conditional && hit.text.contains("=>")
                && hit.text.contains("Err(") && hit.text.contains("Ok(") {
                score += 18;
            }
            if self.quantity && hit.text.len() <= 180 && heading.count_ones() >= 2
                && hit.text.contains("const ") && hit.text.contains('=') && hit.text.bytes().any(|b| b.is_ascii_digit()) {
                score += 24;
            }
            if self.behavior && self.duration && hit.text.len() < 200
                && hit.text.chars().any(|c| c.is_ascii_digit()) && heading & body != 0
                && (hit.text.contains('=') || hit.text.contains(':')) {
                score += 12;
            }
            if !self.prefers_tests() && (hit.text.contains("assert!(") || hit.text.contains("assert_eq!(")) {
                score -= 6;
            }
        }
        // Keyboard glyphs aren't searchable tokens in FTS5. For a direct
        // lookup, reward an actual binding on the same line as the action.
        if self.shortcut_lookup && !test_path {
            let shortcut = self.coverage("shortcut").0;
            let specificity = hit.text.lines().filter_map(|line| {
                let keys = line.contains(['⌘', '⌥', '⇧', '⌃']) || {
                    let ascii = line.to_ascii_lowercase();
                    ["ctrl+", "cmd+", "alt+", "shift+", "command+"].iter().any(|m| ascii.contains(m))
                };
                keys.then(|| (self.coverage(line).0 & !shortcut).count_ones())
            }).max().unwrap_or(0);
            // An action bound directly to a key is stronger than both words
            // appearing somewhere in a long paragraph.
            if hit.text.split("**").skip(1).step_by(2).any(|label| {
                label.len() <= 60 && label.contains(['⌘', '⌥', '⇧', '⌃'])
                    && self.coverage(label).0 & !shortcut != 0
            }) {
                score += 22;
            }
            if specificity > 0 {
                score += 12 + 6 * specificity.min(3) as i32;
            }
        }
        // A question heading or a TODO is weaker than an actual answer.
        if hit.text.trim_end().ends_with('?') || hit.text.starts_with("TODO") {
            score -= 4;
        }
        // Keep semantic evidence when the independently verified note and
        // code lists are ranked together for the assistant.
        let covered = if named { body | anchors } else { body };
        if covered.count_ones() >= 2 {
            score += self.operations.score(hit);
        }
        (covered, score + self.behavior_signal(hit))
    }

    // A compact explanation can answer a behavior question more directly
    // than a call site. Count each concept once across adjacent comment
    // lines, using only the authorized shortlist to estimate specificity.
    fn reference_score(&self, text: &str, frequencies: &[usize], total: usize) -> i32 {
        let mut best = 0;
        let mut previous = 0;
        let mut prose = 0u32;
        let mut example = 0u32;
        let mut fenced = false;
        let mut illustrated = false;
        for line in text.lines().map(str::trim_start) {
            if !line.starts_with("///") && !line.starts_with("//!") && !line.starts_with("* ") {
                previous = 0;
                prose = 0;
                example = 0;
                fenced = false;
                continue;
            }
            if line.contains("```") {
                fenced = !fenced;
                example = 0;
            }
            let words = self.coverage(line).0;
            if fenced {
                example |= words;
                // An example illustrating the prose adds evidence when it
                // repeats multiple concepts and also covers another aspect.
                illustrated |= (example & prose).count_ones() >= 2 && example & !prose != 0;
            } else {
                prose |= words;
            }
            let nearby = words | previous;
            previous = words;
            let concepts = nearby.count_ones();
            if concepts < 2 { continue; }
            let mut rare = 0;
            let mut remaining = nearby;
            while remaining != 0 {
                let count = frequencies[remaining.trailing_zeros() as usize];
                if count > 0 && count * 5 <= total { rare += 1; }
                remaining &= remaining - 1;
            }
            best = best.max(8 * concepts.min(5) as i32 + 16 * rare.min(3));
        }
        best + 28 * i32::from(illustrated)
    }

    // A receiver describes what an operation can do more reliably than
    // names in adjacent examples. Match a property in the method name,
    // require executable evidence, and leave literal queries untouched.
    fn receiver_score(&self, hit: &super::ContextHit, sample: Option<u8>) -> i32 {
        let Some(name) = hit.heading.as_deref() else { return 0 };
        let first = hit.text.lines().next().unwrap_or_default().trim_start();
        if !first.split_once("fn ").is_some_and(|(_, declaration)| declaration.starts_with(name)) {
            return 0;
        }
        let body = hit.text.split("///").next().unwrap_or_default();
        let mut score = 0;
        if let Some(first_digit) = sample {
            // If given a sample number, prefer a parser's branch selecting
            // its first character over a general reference to the type.
            if body.contains("Err(") && body.lines().any(|line| {
                line.split_once("=>").is_some_and(|(pattern, _)| {
                    let token = pattern.trim();
                    !token.contains("..") && token.as_bytes().ends_with(&[b'\'', first_digit, b'\''])
                })
            }) {
                // Prefer a value-producing conversion over a validation
                // pass that only returns unit for the same branch.
                let returns_value = first.split_once("-> Result<")
                    .is_some_and(|(_, result)| !result.starts_with("()"));
                score = 34 + 14 * i32::from(returns_value);
            }
        }
        let property = self.coverage(name).0;
        if property == 0 { return score; }
        if first.contains("(&mut self") {
            if first.contains("-> &mut ") && (self.creation || self.mutation) { score = 46; }
            if first.starts_with("pub ") && body.contains("return Err(")
                && (self.coverage("change modify").0 != 0 || sample.is_some()) {
                score = score.max(64);
            }
        } else if first.contains("(&self)") && self.coverage("read").0 != 0
            && name.split('_').all(|part| self.coverage(part).0 != 0)
            && body.contains("match ") && body.contains("-> ") {
            score = score.max(26);
        }
        score
    }

    // Public conversions often differ only by direction or return type.
    // Require a concept in the function name, not merely in its comments.
    fn accessor_score(&self, hit: &super::ContextHit) -> i32 {
        let Some(name) = hit.heading.as_deref() else { return 0 };
        let first = hit.text.lines().next().unwrap_or_default().trim_start();
        if !first.starts_with("pub fn ") || !first.contains(name) || self.coverage(name).0 == 0 {
            return 0;
        }
        let query = |s: &str| self.coverage(s).0 != 0;
        let predicate = first.contains("-> bool");
        let matches_direction = (name.starts_with("from_") && query("read load input"))
            || (name.starts_with("to_") && query("write output"))
            || (name.starts_with("as_") && query("read get"))
            || (name.starts_with("is_") && predicate && self.api_lookup);
        let mut score = if self.api_lookup && self.technical { 12 } else { 0 };
        if matches_direction && (self.api_lookup || (query("read") && name.starts_with("as_"))) {
            score += 74;
        }
        if predicate && self.api_lookup { score += 15; }
        if self.technical && query("integer number") && first.split_once("-> ").is_some_and(|(_, ty)| {
            ty.starts_with(['i', 'u']) && ty.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        }) {
            score += 66;
        }
        score
    }

    /// Reward distinctions present in just a few *permitted* passages. Using
    /// the shortlist avoids a second database scan and cannot count documents
    /// behind another meeting's grants. Require more than a lone rare word.
    pub fn rank(
        &self,
        candidates: Vec<super::Candidate>,
        deadline: Option<std::time::Instant>,
    ) -> Vec<super::Candidate> {
        let mut frequencies = vec![0usize; self.group_count];
        let mut ranked = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            // Leave time for the mandatory file revision and grant checks.
            // The input is already ordered by BM25, so a partial shortlist
            // still contains the highest-ranked lexical candidates.
            if !ranked.is_empty() && deadline.is_some_and(|end| {
                end.saturating_duration_since(std::time::Instant::now()) <= super::INDEX_READ_TIMEOUT
            }) {
                break;
            }
            let (body, score) = self.evidence(&candidate.hit);
            for (i, count) in frequencies.iter_mut().enumerate() {
                *count += usize::from(body & (1 << i) != 0);
            }
            ranked.push((candidate, body, score));
        }
        let total = ranked.len();
        // Aggregate only the candidates already selected under this query's
        // grants. Nearby declarations are stronger context than a distant
        // match in a large file. No neighbour is itself treated as evidence.
        let mut context = HashMap::<_, u32>::new();
        if self.behavior {
            for (candidate, mask, _) in &ranked {
                let hit = &candidate.hit;
                if hit.kind == Kind::Git && is_code(&hit.relative_path) {
                    for offset in [0, 24] {
                        *context.entry((hit.path.clone(), offset, (hit.start_line + offset) / 48)).or_default() |= mask;
                    }
                }
            }
        }
        // A token such as a numeric prefix, type width or format version
        // is much more specific than a shared operation like read or write.
        let literals: Vec<_> = self.exact.iter().filter(|word| {
            word.bytes().any(|b| b.is_ascii_digit()) && word.bytes().any(|b| b.is_ascii_alphabetic())
        }).take(3).collect();
        let encoding = self.behavior && self.exact.iter().any(|w| w.starts_with("codifica") || w.starts_with("encod"));
        // Concrete type conversions and mutations are best answered by an
        // implementation. For descriptive questions about a public protocol,
        // documentation and its examples can themselves be the evidence.
        let reference_query = self.behavior && !self.creation && !self.mutation
            && self.coverage("serialize write encode export integer number index bool").0 == 0;
        let sample = if self.behavior && !self.quantity {
            self.exact.iter().find(|word| word.len() > 1 && word.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|word| word.bytes().next())
        } else { None };
        let default = if self.behavior {
            self.coverage("default").0
        } else { 0 };
        for (candidate, mask, weight) in &mut ranked {
            if self.descriptive && mask.count_ones() >= 2 {
                for (i, count) in frequencies.iter().enumerate() {
                    if *mask & (1 << i) != 0 {
                        let rarity = (total / count).ilog2().min(4) as i32;
                        *weight += 3 * rarity;
                        // Only the permitted shortlist contributes frequencies.
                        // A rare technical term disambiguates a common type.
                        if self.technical && self.behavior && rarity >= 3 && candidate.hit.kind == Kind::Git {
                            *weight += 2 * rarity;
                        }
                    }
                }
            }
            let hit = &candidate.hit;
            // Preserve a specific documented default even when surrounding
            // call sites repeat the feature's name more often.
            if default & *mask != 0 && mask.count_ones() >= 3 && hit.kind == Kind::Git
                && !super::graphify::is_test_path(&hit.relative_path) {
                let sentence = hit.text.lines().filter(|s| {
                    let s = s.trim_start();
                    s.starts_with("///") || s.starts_with("//!") || !is_code(&hit.relative_path)
                }).map(|line| self.coverage(line).0)
                    .any(|words| words & default != 0 && words.count_ones() >= 3);
                if sentence { *weight += 26; }
            }
            if self.behavior && *mask != 0 && hit.kind == Kind::Git && is_code(&hit.relative_path) {
                if encoding && mask.count_ones() >= 2 && hit.text.lines().any(|line| {
                    let line = line.trim_start();
                    !line.starts_with(['/', '#', '*']) && (line.contains(".encode") || line.contains(".to_bytes("))
                }) { *weight += 30; }
                let near = [0, 24].into_iter().fold(0, |seen, offset| {
                    let key = (hit.path.clone(), offset, (hit.start_line + offset) / 48);
                    seen | context.get(&key).copied().unwrap_or(0)
                });
                let identifiers = self.coverage(&candidate.metadata).0;
                if !self.prefers_tests() && !self.duration && !super::graphify::is_test_path(&hit.relative_path) {
                    *weight += self.receiver_score(hit, sample);
                }
                if !self.prefers_tests() && !super::graphify::is_test_path(&hit.relative_path)
                    && mask.count_ones() >= 2 && !self.duration && !self.shortcut_lookup {
                    // A declaration can already receive a boost from its own
                    // indexed prose below. Separately consider literal examples
                    // where no expansion to preceding docs is possible.
                    if reference_query && (!candidate.metadata.contains("\n@doc ") || hit.text.contains("/// ```")) {
                        *weight += self.reference_score(&hit.text, &frequencies, total);
                    }
                    *weight += self.accessor_score(hit);
                }
                // Public API discovery differs from following callers. Match
                // the requested operation on the declaration itself. Do not
                // reward a file for merely repeating the package name.
                if self.api_lookup && !super::graphify::is_test_path(&hit.relative_path) {
                    let name = hit.heading.as_deref().unwrap_or_default();
                    let first = hit.text.lines().next().unwrap_or_default();
                    if !name.is_empty() && first.contains(name) && first.contains('(')
                        && first.split_whitespace().take(6).any(|s| matches!(s,
                            "fn" | "func" | "def" | "function" | "fun" | "public" | "export")) {
                        let matched = self.coverage(name).0.count_ones();
                        let docs = candidate.metadata.split_once("\n@doc ")
                            .map_or(0, |(_, docs)| self.coverage(docs).0.count_ones());
                        if matched > 0 && (*mask).count_ones() >= 2 {
                            *weight += (16 * matched.min(3) + 6 * docs.min(4)) as i32;
                        }
                    }
                }
                if !literals.is_empty() && !super::graphify::is_test_path(&hit.relative_path)
                    && hit.text.split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|token| literals.iter().any(|word| token.eq_ignore_ascii_case(word))) {
                    *weight += 30;
                }
                // A definition whose own name and body cover the request can
                // be buried by call sites or UI strings elsewhere.
                let symbol = hit.heading.as_deref().map_or(0, |name| self.coverage(name).0);
                if symbol != 0 && !super::graphify::is_test_path(&hit.relative_path) {
                    let density = symbol.count_ones();
                    if density > 1 && hit.text.len() <= 700 {
                        *weight += (density.min(4) as i32 - 1) * 7;
                    }
                }
                if let Some((_, docs)) = candidate.metadata.split_once("\n@doc ") {
                    let documented = self.coverage(docs).0;
                    if self.technical && documented.count_ones() >= 3 && !super::graphify::is_test_path(&hit.relative_path) {
                        *weight += 10 * documented.count_ones().min(5) as i32;
                        let heading = hit.heading.as_deref().map_or(0, |name| self.coverage(name).0);
                        if heading & documented != 0 { *weight += 18; }
                        if documented & default != 0 { *weight += 12; }
                        if self.quantity && hit.text.split('"').skip(1).step_by(2)
                            .any(|value| !value.is_empty() && value.trim().is_empty()) {
                            *weight += 16;
                        }
                    }
                }
                *weight += (near & !*mask).count_ones().min(2) as i32;
                *weight += 2 * (identifiers & !*mask).count_ones().min(2) as i32;
            }
        }
        // A declaration can end just before its guard or fallback. Prefer
        // complementary evidence at that exact boundary, without joining
        // fragments or fetching any passage outside the authorised shortlist.
        if self.behavior && (self.conditional || self.sequence) && !self.duration && !self.prefers_tests() {
            let mut boundaries = HashMap::new();
            for (index, (candidate, mask, _)) in ranked.iter().enumerate() {
                let hit = &candidate.hit;
                if *mask != 0 && hit.kind == Kind::Git && is_code(&hit.relative_path)
                    && !super::graphify::is_test_path(&hit.relative_path) {
                    boundaries.insert((&hit.source_id, &hit.relative_path, hit.end_line), index);
                }
            }
            let mut boosts = Vec::new();
            for (i, (candidate, mask, _)) in ranked.iter().enumerate() {
                let hit = &candidate.hit;
                if *mask == 0 || hit.kind != Kind::Git { continue; }
                let key = (&hit.source_id, &hit.relative_path, hit.start_line.saturating_sub(1));
                let Some(&prior) = boundaries.get(&key) else { continue };
                let previous = ranked[prior].1;
                if previous & mask == 0 { continue; }
                let extra = (previous & !mask).count_ones();
                // A sequence question needs both steps. Match concepts in
                // the awaited calls themselves, not just in their file names.
                if self.sequence {
                    let awaited = |line: &str| {
                        let prefix = line.split(['"', '\'', '`']).next().unwrap_or_default().trim_start();
                        if !prefix.starts_with(['/', '#', '*']) && (prefix.contains("await ") || prefix.contains(".await")) {
                            self.coverage(prefix).0
                        } else { 0 }
                    };
                    let before = ranked[prior].0.hit.text.lines().next_back().map_or(0, awaited);
                    let after = hit.text.lines().next().map_or(0, awaited);
                    if before & after != 0 && before != after {
                        let bonus = 7 * (before | after).count_ones().min(4) as i32;
                        boosts.push((prior, bonus));
                        boosts.push((i, bonus));
                        continue;
                    }
                }
                if extra != 0 && self.conditional && hit.text.lines().any(|line| {
                    let line = line.trim_start();
                    line.starts_with("if ") || line.starts_with("return ") || line.starts_with("else ")
                }) {
                    boosts.push((i, 5 * extra.min(2) as i32));
                }
            }
            for (i, boost) in boosts {
                ranked[i].2 += boost;
            }
        }
        // Preserve the best documented contract as an independent signal.
        // Control-flow density strongly favors large handlers. A short public
        // accessor or a module-level sentence can answer the same question
        // without any guard or arithmetic. Use permitted frequencies only.
        if self.behavior && self.technical && !self.prefers_tests() && !self.duration {
            let mut contracts = Vec::new();
            for (i, (candidate, _, _)) in ranked.iter().enumerate() {
                let hit = &candidate.hit;
                if hit.kind != Kind::Git || !is_code(&hit.relative_path)
                    || super::graphify::is_test_path(&hit.relative_path) { continue; }
                let mut best = 0;
                let mut support = |words: u32, symbol: u32| {
                    let matched = words | symbol;
                    if matched.count_ones() < 3 || words.count_ones() < 2 { return; }
                    let mut score = 0;
                    for (n, &frequency) in frequencies.iter().enumerate() {
                        if matched & (1 << n) == 0 { continue; }
                        let rarity = (total / frequency.max(1)).ilog2().min(4);
                        score += 1 + rarity;
                        if symbol & (1 << n) != 0 { score += 2; }
                    }
                    best = best.max(score);
                };
                if let Some((_, doc)) = candidate.metadata.split_once("\n@doc ") {
                    let symbol = hit.heading.as_deref().map_or(0, |name| self.coverage(name).0);
                    support(self.coverage(doc).0, symbol);
                }
                let mut previous = 0;
                for line in hit.text.lines() {
                    let line = line.trim_start();
                    if !line.starts_with("//") && !line.starts_with("* ") {
                        previous = 0;
                        continue;
                    }
                    if line.contains("```") || line.contains("assert") { break; }
                    let here = self.coverage(line).0;
                    support(previous | here, 0);
                    previous = here;
                }
                if best >= 11 { contracts.push((i, best)); }
            }
            contracts.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
            let mut floor: Vec<_> = ranked.iter().map(|(_, _, weight)| *weight).collect();
            floor.sort_unstable_by(|a, b| b.cmp(a));
            if let Some(&cutoff) = floor.get(3) {
                for (i, score) in contracts.into_iter().take(2) {
                    let weight = &mut ranked[i].2;
                    *weight = (*weight).max(cutoff + (score as i32 - 10).min(8));
                }
            }
        }
        ranked.sort_by_cached_key(|(candidate, _, weight)| {
            std::cmp::Reverse((self.exact_score(&candidate.hit), *weight))
        });
        // Follow a direct call into a local implementation when two or
        // more concepts are supported there. Restrict promotion to nearby
        // scores and real code, preserving exact matches and their order.
        if self.behavior && self.technical && !self.duration && !self.prefers_tests() && ranked.len() > 5 {
            let caller = &ranked[0].0.hit;
            let body = caller.text.split("///").next().unwrap_or_default();
            if caller.kind == Kind::Git && is_code(&caller.relative_path) && self.exact_score(caller) == 0
                && !body.trim_start().starts_with('<') {
                let cutoff = ranked[3].2;
                let direct = ranked.iter().enumerate().skip(4).take_while(|(_, (_, _, score))| *score + 28 >= cutoff)
                    .find(|(_, (candidate, mask, _))| {
                        let hit = &candidate.hit;
                        hit.path == caller.path && hit.source_id == caller.source_id && mask.count_ones() >= 2
                            && hit.heading.as_deref().is_some_and(|name| name.len() >= 5
                                && hit.text.lines().next().is_some_and(|line| {
                                    line.contains(name) && line.contains('(') && line.split_whitespace()
                                        .take(5).any(|s| matches!(s, "fn" | "function" | "func" | "def" | "fun"))
                                })
                                && super::graphify_evidence::mentions_call(&hit.relative_path, body, name))
                    }).map(|(i, _)| i);
                if let Some(i) = direct {
                    ranked[i].2 = (cutoff + 1).min(ranked[2].2);
                    ranked[3..=i].rotate_right(1);
                }
            }
        }
        if self.descriptive {
            // Among close alternatives, prefer covering a missing facet over
            // returning the same group of terms from several similar excerpts.
            let mut used = 0u32;
            for i in 0..ranked.len().min(5) {
                if i > 0 && self.exact_score(&ranked[i].0.hit) == 0 {
                    let mut best = i;
                    let mut best_score = i32::MIN;
                    for (j, (_, mask, score)) in ranked.iter().enumerate().skip(i) {
                        if *score + 7 < ranked[i].2 { break; }
                        let boost = if mask.count_ones() >= 2 && mask & !used != 0 { 7 } else { 0 };
                        let hit = &ranked[j].0.hit;
                        let linked = hit.kind == Kind::Git && hit.heading.as_deref().is_some_and(|name| {
                            name.len() >= 5 && ranked[..i].iter().any(|(earlier, _, _)| {
                                earlier.hit.path == hit.path && super::graphify_evidence::mentions_call(
                                    &hit.relative_path, &earlier.hit.text, name,
                                )
                            })
                        });
                        let boost = boost + if linked { 2 } else { 0 };
                        if score + boost > best_score {
                            best = j;
                            best_score = score + boost;
                        }
                    }
                    ranked[i..=best].rotate_right(1);
                }
                used |= ranked[i].1;
            }
        }
        ranked.into_iter().map(|(candidate, _, _)| candidate).collect()
    }

    pub fn implementation_anchor<'a>(&self, candidates: &'a [super::Candidate]) -> Option<(&'a str, &'a str)> {
        if !self.implementation || self.prefers_tests() { return None; }
        candidates.iter().take(6).rev().filter_map(|candidate| {
            let hit = &candidate.hit;
            let name = hit.heading.as_deref()?;
            if hit.kind != Kind::Git || !is_code(&hit.relative_path)
                || super::graphify::is_test_path(&hit.relative_path)
                || !(5..=80).contains(&name.len())
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
                || (!name.contains('_') && case_parts(name).next().is_none())
            {
                return None;
            }
            let matched = self.coverage(name).0.count_ones();
            (matched > 0 && self.body_score(hit) >= 2)
                .then_some((matched, candidate.source.root_id.as_str(), name))
        }).max_by_key(|(matched, ..)| *matched).map(|(_, root, name)| (root, name))
    }

    pub fn exact_score(&self, candidate: &super::ContextHit) -> i32 {
        let relative = candidate
            .relative_path
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase();
        let file = candidate
            .relative_path
            .file_name()
            .and_then(|part| part.to_str())
            .unwrap_or("")
            .to_lowercase();
        let heading = candidate.heading.as_deref().unwrap_or("").to_lowercase();
        let title = candidate.title.to_lowercase();
        if candidate.kind == Kind::Git && !self.caller_symbols.is_empty() {
            // In "who calls foo_bar", a helper literally named "calls" is
            // not the declaration to follow. Preserve explicit file scope.
            if self.caller_symbols.iter().any(|name| name.to_lowercase() == heading) {
                return if self.exact.contains(&relative) { 11 } else { 10 };
            }
            if self.caller_symbols.iter().any(|name| {
                super::graphify_evidence::mentions_call(&candidate.relative_path, &candidate.text, name)
            }) {
                return if self.prefers_tests() == super::graphify::is_test_path(&candidate.relative_path) { 9 } else { 8 };
            }
        }
        if !self.full.is_empty() && (self.full == heading || self.full == title) {
            return 8;
        }
        // A named declaration outranks a local variable whose name is also
        // an ordinary word in the question. Keep an explicit file in scope.
        if candidate.kind == Kind::Git && self.named_symbols.contains(&heading) {
            return if self.exact.contains(&relative) || self.exact.contains(&file) { 8 } else { 7 };
        }
        if self
            .exact
            .iter()
            .any(|term| !relative.is_empty() && term == &relative)
        {
            return 7;
        }
        // A plain identifier may also be a common noun. Require an exact
        // filename, declaration and an execution request before promoting it.
        if self.descriptive && !self.prefers_tests() && candidate.kind == Kind::Git
            && heading.len() >= 3
            && candidate.relative_path.file_stem().and_then(|v| v.to_str())
                .is_some_and(|stem| stem.eq_ignore_ascii_case(&heading))
            && self.exact.windows(2).any(|p| p[1] == heading && matches!(p[0].as_str(),
                "trace" | "run" | "execute" | "call" | "does" | "invoke" | "evaluate"
                | "función" | "function" | "devuelve" | "retorna" | "hace" | "muestra"
                | "marca" | "da" | "calcula" | "produce" | "ejecuta" | "evalúa"
                | "aplica" | "invoca" | "ejecutar" | "llamar"))
            && candidate.text.lines().any(|line| {
                let Some((before, after)) = line.split_once(candidate.heading.as_deref().unwrap_or_default())
                    else { return false };
                matches!(before.split_whitespace().last(), Some("function" | "fn" | "def" | "func" | "fun"))
                    && after.trim_start().starts_with(['(', '<'])
            })
        {
            return 6;
        }
        // Inline code is a stronger reference to a file than sharing its
        // extension or mentioning the same words elsewhere in the note.
        if candidate.kind == Kind::Obsidian && self.exact.iter().any(|term| {
            term.rsplit_once('.').is_some_and(|(stem, ext)| {
                !stem.is_empty() && ext.chars().any(char::is_alphabetic)
            }) && candidate.text.to_lowercase().contains(&format!("`{term}`"))
        }) {
            return 5;
        }
        // In a natural question, a single common noun is not an explicit
        // reference to an equally named heading or source file.
        if self.descriptive && !self.exact.contains(&file) {
            return 0;
        }
        if self.exact.iter().any(|term| {
            !heading.is_empty()
                && (term == &heading || term.rsplit("::").next() == Some(heading.as_str()))
        }) {
            return 6;
        }
        if self
            .exact
            .iter()
            .any(|term| !file.is_empty() && term == &file)
        {
            return 5;
        }
        if !heading.is_empty() && heading.len() > 3 && self.full.contains(&heading) {
            return 4;
        }
        if !title.is_empty() && title.len() > 3 && self.full.contains(&title) {
            return 3;
        }
        0
    }
}

#[cfg(target_os = "macos")]
pub(super) fn obsidian_note_url(
    path: &Path,
    block: Option<&str>,
    heading: Option<&str>,
) -> Option<url::Url> {
    let vault = path
        .ancestors()
        .skip(1)
        .find(|directory| directory.join(".obsidian").is_dir())?;
    let name = vault.file_name()?.to_str()?;
    let relative = path.strip_prefix(vault).ok()?.to_str()?;
    let anchor = block
        .map(|block| format!("#^{block}"))
        .or_else(|| heading.map(|heading| format!("#{heading}")))
        .unwrap_or_default();
    let mut uri = url::Url::parse("obsidian://open").ok()?;
    uri.query_pairs_mut()
        .append_pair("vault", name)
        .append_pair("file", &format!("{relative}{anchor}"));
    Some(uri)
}

#[cfg(target_os = "macos")]
fn open_with_macos(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

pub(super) fn open_target(hit: &super::ContextHit) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("/usr/bin/open");
        if hit.kind == Kind::Obsidian {
            if let Some(uri) =
                obsidian_note_url(&hit.path, hit.block.as_deref(), hit.heading.as_deref())
            {
                if open_with_macos(Command::new("/usr/bin/open").arg(uri.as_str())) {
                    return Ok(());
                }
            }
            command.arg("-t").arg(&hit.path);
        } else {
            let vscode = Path::new("/Applications/Visual Studio Code.app");
            if vscode.is_dir() {
                let mut uri = url::Url::parse("vscode://file/")
                    .map_err(|_| tr("No se pudo preparar el enlace al código", "Could not prepare the link to the code"))?;
                let mut segments = uri
                    .path_segments_mut()
                    .map_err(|_| tr("No se pudo preparar el enlace al código", "Could not prepare the link to the code"))?;
                segments.pop_if_empty();
                let mut path = hit
                    .path
                    .iter()
                    .filter_map(|name| name.to_str())
                    .filter(|name| *name != "/")
                    .peekable();
                while let Some(name) = path.next() {
                    if path.peek().is_some() {
                        segments.push(name);
                    } else {
                        segments.push(&format!("{name}:{}:1", hit.start_line));
                    }
                }
                drop(segments);
                command.arg("-a").arg(vscode).arg(uri.as_str());
            } else {
                command.args(["-a", "TextEdit"]).arg(&hit.path);
            }
        }
        if open_with_macos(&mut command) {
            Ok(())
        } else {
            Err(tr("macOS no pudo abrir la fuente local", "macOS could not open the local source").into())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = hit;
        Err(tr("Abre el archivo desde su ruta local", "Open the file from its local path").into())
    }
}

pub(super) fn source_byte_limit() -> usize {
    MAX_SOURCE_BYTES
}

impl SearchTerms {
    pub(super) fn operation_score(&self, hit: &super::ContextHit) -> i32 {
        self.operations.score(hit)
    }

    pub(super) fn wants_implementation(&self) -> bool {
        self.behavior && !self.prefers_tests()
    }

    pub(super) fn concepts(&self, text: &str) -> u32 {
        self.coverage(text).0
    }
}
