use crate::whisperbuddy::localization::{tr, tr_format};
use super::memory::{meeting_for, Meeting};
use chrono::{DateTime, Local};
use serde::Deserialize;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SummaryFormat {
    Pdf,
    Markdown,
    #[serde(rename = "obsidian")]
    MarkdownFolder,
}

impl SummaryFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Markdown | Self::MarkdownFolder => "md",
        }
    }
}

#[tauri::command]
pub(crate) async fn wb_export_summary(
    app: AppHandle,
    window: WebviewWindow,
    meeting_id: String,
    markdown: String,
    format: SummaryFormat,
) -> Result<Option<String>, String> {
    if markdown.trim().is_empty() {
        return Err(tr("Escribe un resumen antes de guardar.", "Write a summary before saving.").into());
    }
    #[cfg(not(target_os = "macos"))]
    if matches!(format, SummaryFormat::Pdf) {
        return Err(tr("El guardado en PDF está disponible en macOS.", "Saving as PDF is available on macOS.").into());
    }
    if markdown.len() > 512 * 1024 {
        return Err(tr("El resumen supera el tamaño máximo de 512 KB.", "The summary exceeds the 512 KB limit.").into());
    }
    let meeting = meeting_for(&app, &meeting_id)?;
    if meeting.ended_at.is_none() {
        return Err(tr("Finaliza la reunión antes de guardar el resumen.", "End the meeting before saving its summary.").into());
    }
    let name = prepared_name(&meeting)?;
    let (send, receive) = oneshot::channel();
    let dialog = app.dialog().file().set_parent(&window);
    let selected = move |path| {
        let _ = send.send(path);
    };
    match format {
        SummaryFormat::MarkdownFolder => dialog
            .set_title(tr("Elige una carpeta para el resumen", "Choose a folder for the summary"))
            .pick_folder(selected),
        SummaryFormat::Markdown | SummaryFormat::Pdf => {
            let extension = format.extension();
            let label = if extension == "md" { "Markdown" } else { "PDF" };
            dialog
                .set_title(tr_format!("Guardar resumen en {label}", "Save summary as {label}"))
                .set_file_name(format!("{}.{}", name.stem, extension))
                .add_filter(label, &[extension])
                .save_file(selected);
        }
    }
    let Some(selected) = receive
        .await
        .map_err(|_| tr("Se interrumpió el selector de destino.", "The save dialog was interrupted."))?
    else {
        return Ok(None);
    };
    let path = selected
        .into_path()
        .map_err(|_| tr("Elige un destino local.", "Choose a local destination."))?;
    tauri::async_runtime::spawn_blocking(move || export(&path, format, &name, &meeting, &markdown))
        .await
        .map_err(|error| error.to_string())?
        .map(|saved| Some(saved.to_string_lossy().into_owned()))
}

struct ExportName {
    date: String,
    stem: String,
}

fn prepared_name(meeting: &Meeting) -> Result<ExportName, String> {
    let date = DateTime::parse_from_rfc3339(&meeting.created_at)
        .map_err(|_| tr("La reunión tiene una fecha inválida.", "The meeting date is invalid."))?
        .with_timezone(&Local)
        .format("%Y-%m-%d")
        .to_string();
    let id =
        Uuid::parse_str(&meeting.id).map_err(|_| tr("La reunión tiene un identificador inválido.", "The meeting identifier is invalid."))?;
    let title: String = meeting
        .title
        .chars()
        .map(|ch| {
            if ch.is_control()
                || matches!(
                    ch,
                    '/' | '\\' | ':' | '|' | '*' | '?' | '"' | '<' | '>' | '[' | ']' | '#' | '^'
                )
            {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(['.', ' '])
        .chars()
        .scan(0, |size, ch| {
            *size += ch.len_utf8();
            (*size <= 128).then_some(ch)
        })
        .collect();
    let title = if title.is_empty() {
        "reunión"
    } else {
        title.trim_end()
    };
    let stem = format!(
        "{date} — Resumen de {title} · {}",
        &id.simple().to_string()[..8]
    );
    Ok(ExportName { date, stem })
}

fn export(
    path: &Path,
    format: SummaryFormat,
    name: &ExportName,
    meeting: &Meeting,
    markdown: &str,
) -> Result<PathBuf, String> {
    let io_error = |error: io::Error| tr_format!("No se pudo guardar el resumen. {error}", "Could not save the summary. {error}");
    match format {
        SummaryFormat::MarkdownFolder => {
            let folder = markdown_folder(path)?;
            let note = format!(
                "---\ntipo: informe\ntags:\n  - informe/reunion\nfecha: {}\norigen: WhisperBuddy\nwhisperbuddy_reunion: \"{}\"\n---\n\n{markdown}",
                name.date, meeting.id,
            );
            save_note(&folder, &name.stem, note.as_bytes()).map_err(io_error)
        }
        SummaryFormat::Markdown | SummaryFormat::Pdf => {
            let path = file_destination(path, format.extension())?;
            let pdf;
            let contents = if matches!(format, SummaryFormat::Pdf) {
                pdf = render_pdf(markdown, &meeting.title)?;
                &pdf[..]
            } else {
                markdown.as_bytes()
            };
            save_file(&path, contents).map_err(io_error)?;
            Ok(path)
        }
    }
}

fn markdown_folder(path: &Path) -> Result<PathBuf, String> {
    let folder = path
        .canonicalize()
        .map_err(|_| tr("La carpeta elegida no está disponible.", "The selected folder is unavailable."))?;
    if !folder.is_dir() {
        return Err(tr("Elige una carpeta para guardar el resumen.", "Choose a folder to save the summary.").into());
    }
    if [path, folder.as_path()]
        .into_iter()
        .flat_map(Path::components)
        .any(|component| component.as_os_str().eq_ignore_ascii_case(".obsidian"))
    {
        return Err(tr("Elige una carpeta fuera de la configuración de Obsidian.", "Choose a folder outside the Obsidian configuration folder.").into());
    }
    Ok(folder)
}

fn file_destination(path: &Path, extension: &str) -> Result<PathBuf, String> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(tr_format!("Elige un archivo local con extensión .{extension}.", "Choose a local file ending in .{extension}."
        ));
    }
    let directory = path
        .parent()
        .and_then(|parent| parent.canonicalize().ok())
        .ok_or(tr("La carpeta elegida no está disponible.", "The selected folder is unavailable."))?;
    let path = directory.join(path.file_name().ok_or(tr("Falta el nombre del archivo.", "Enter a file name."))?);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => Ok(path),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(path),
        _ => Err(tr("Elige un archivo normal para guardar el resumen.", "Choose a regular file to save the summary.").into()),
    }
}

fn stage(directory: &Path, contents: &[u8]) -> io::Result<PathBuf> {
    let path = directory.join(format!(".whisperbuddy-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path)?;
    if let Err(error) = file.write_all(contents).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(path)
}

fn save_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let staged = stage(
        path.parent().expect("validated absolute output path"),
        contents,
    )?;
    let result = fs::rename(&staged, path);
    if result.is_err() {
        let _ = fs::remove_file(staged);
    }
    result
}

fn save_note(folder: &Path, stem: &str, contents: &[u8]) -> io::Result<PathBuf> {
    let staged = stage(folder, contents)?;
    let result = publish_note(folder, stem, contents, &staged);
    let _ = fs::remove_file(staged);
    result
}

fn publish_note(folder: &Path, stem: &str, contents: &[u8], staged: &Path) -> io::Result<PathBuf> {
    for revision in 1.. {
        let filename = if revision == 1 {
            format!("{stem}.md")
        } else {
            format!("{stem} · {revision}.md")
        };
        let note = folder.join(filename);
        // A hard link publishes a complete file atomically and cannot replace an existing note.
        match fs::hard_link(staged, &note) {
            Ok(()) => return Ok(note),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if fs::symlink_metadata(&note)
                    .is_ok_and(|entry| entry.is_file() && entry.len() == contents.len() as u64)
                    && fs::read(&note).is_ok_and(|existing| existing == contents)
                {
                    return Ok(note);
                }
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the revision sequence is unbounded")
}

#[cfg(target_os = "macos")]
fn render_pdf(markdown: &str, title: &str) -> Result<Vec<u8>, String> {
    use std::ffi::{c_char, c_void, CString};

    extern "C" {
        fn wb_native_render_summary_pdf(
            markdown: *const c_char,
            title: *const c_char,
            receive: extern "C" fn(*mut c_void, *const u8, usize),
            context: *mut c_void,
        ) -> i32;
    }
    extern "C" fn receive(context: *mut c_void, bytes: *const u8, len: usize) {
        // The synchronous native caller keeps the bytes alive for this callback.
        let output = unsafe { &mut *context.cast::<Vec<u8>>() };
        output.extend_from_slice(unsafe { std::slice::from_raw_parts(bytes, len) });
    }
    let markdown =
        CString::new(markdown).map_err(|_| tr("El resumen contiene un carácter inválido.", "The summary contains an invalid character."))?;
    let title = CString::new(title).map_err(|_| tr("El título contiene un carácter inválido.", "The title contains an invalid character."))?;
    let mut output = Vec::new();
    let result = unsafe {
        wb_native_render_summary_pdf(
            markdown.as_ptr(),
            title.as_ptr(),
            receive,
            (&mut output as *mut Vec<u8>).cast(),
        )
    };
    match result {
        0 if !output.is_empty() => Ok(output),
        2 => Err(tr("El resumen no contiene texto para el PDF.", "The summary has no text to save as PDF.").into()),
        _ => Err(tr("No se pudo generar el PDF del resumen.", "Could not export the summary as PDF.").into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn render_pdf(_markdown: &str, _title: &str) -> Result<Vec<u8>, String> {
    Err(tr("El guardado en PDF está disponible en macOS.", "Saving as PDF is available on macOS.").into())
}

#[cfg(test)]
mod tests {
    use super::super::memory::{Profile, TranscriptionLanguage};
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("wb-summary-test-{}", Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn meeting() -> Meeting {
        Meeting {
            id: "bb800a27-1623-4ae7-b9b5-838a67349a89".into(),
            title: "Reunión Aster / Retención".into(),
            profile: Profile::Meeting,
            created_at: "2026-11-16T12:00:00+00:00".into(),
            calendar_event: None,
            brief: None,
            ended_at: Some("2026-11-16T13:00:00+00:00".into()),
            capture_started_ms: None,
            language: TranscriptionLanguage::Auto,
            previous_meeting_id: None,
            series_id: None,
            series_title: None,
            calendar_series: None,
            calendar_occurrence: None,
            use_previous_context: false,
            allow_previous_context_in_gemini: false,
            options: Default::default(),
        }
    }

    #[test]
    fn saves_the_reviewed_markdown_in_plain_folders_and_vaults() {
        let scratch = Scratch::new();
        let vault = scratch.0.join("Test Vault");
        let folder = vault.join("Reuniones");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::create_dir(&folder).unwrap();
        let record = meeting();
        let name = prepared_name(&record).unwrap();
        let reviewed = "# Resumen\n\n- **03:00 · Ana** Revisado: retención de 30 días.\n";
        let md = scratch.0.join("reviewed.md");
        assert_eq!(
            export(&md, SummaryFormat::Markdown, &name, &record, reviewed).unwrap(),
            md
        );
        assert_eq!(fs::read_to_string(md).unwrap(), reviewed);

        let folder_format = serde_json::from_str::<SummaryFormat>(r#""obsidian""#).unwrap();
        let save =
            |selected: &Path, text: &str| export(selected, folder_format, &name, &record, text);
        assert!(save(&vault.join(".obsidian"), reviewed).is_err());
        let note = save(&folder, reviewed).unwrap();
        let original = fs::read_to_string(&note).unwrap();
        let plain_note = save(&scratch.0, reviewed).unwrap();
        assert_eq!(plain_note.parent(), Some(scratch.0.as_path()));
        assert_eq!(plain_note.file_name(), note.file_name());
        assert_eq!(fs::read_to_string(plain_note).unwrap(), original);
        assert!(note.starts_with(&folder));
        assert!(note
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains("Resumen de Reunión Aster Retención · bb800a27"));
        assert!(original.starts_with("---\ntipo: informe\ntags:\n  - informe/reunion\nfecha: "));
        assert!(original.contains(&record.id));
        assert!(original.ends_with(reviewed));
        assert_eq!(note, save(&folder, reviewed).unwrap());

        let changed = reviewed.replace("Revisado", "Segunda revisión");
        let revision = save(&folder, &changed).unwrap();
        assert!(revision.to_string_lossy().ends_with(" · 2.md"));
        assert!(fs::read_to_string(revision).unwrap().ends_with(&changed));
        assert_eq!(original, fs::read_to_string(note).unwrap());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_config_directories_and_never_overwrites_symlinks() {
        use std::os::unix::fs::symlink;

        let scratch = Scratch::new();
        let vault = scratch.0.join("Vault");
        let external = scratch.0.join("External");
        fs::create_dir_all(vault.join(".obsidian/plugins")).unwrap();
        fs::create_dir(&external).unwrap();
        symlink(&external, vault.join("Out")).unwrap();
        assert_eq!(markdown_folder(&vault.join("Out")).unwrap(), external);
        symlink(vault.join(".obsidian"), external.join(".obsidian")).unwrap();
        symlink(vault.join(".obsidian/plugins"), external.join("Config")).unwrap();
        assert_eq!(markdown_folder(&external).unwrap(), external);
        assert!(markdown_folder(&external.join(".obsidian")).is_err());
        assert!(markdown_folder(&external.join("Config")).is_err());
        assert!(file_destination(&scratch.0.join("wrong.csv"), "md").is_err());
        let real = scratch.0.join("real.md");
        fs::write(&real, "user's file").unwrap();
        let redirected = external.join("summary.md");
        symlink(&real, &redirected).unwrap();
        assert!(file_destination(&redirected, "md").is_err());
        let saved = save_note(&external, "summary", b"new summary").unwrap();
        assert_eq!(saved, external.join("summary · 2.md"));
        assert_eq!(fs::read_to_string(saved).unwrap(), "new summary");
        assert!(fs::symlink_metadata(redirected).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(real).unwrap(), "user's file");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_pdf_preserves_unicode_citations_and_last_page() {
        let mut body = String::from("# Reunión Aster\n\n## Acuerdos\n\n- **03:00 · Ana** Retención de 30 días. <!-- wb:ficticio -->\n\n## Propuestas pendientes\n\n- 90 días.\n\n");
        for _ in 0..54 {
            body.push_str("- Revisión del calendario bilingüe. English and español.\n");
        }
        body.push_str("\nConfirmado al cierre en 59:30.\n");
        let pdf = render_pdf(&body, "Reunión Aster").unwrap();
        let pages = pdf_extract::extract_text_from_mem_by_pages(&pdf).unwrap();
        assert!(pages.len() > 1);
        assert!(pages[0].contains("Reunión Aster"));
        assert!(pages[0].contains("03:00"));
        assert!(pages[0].contains("Retención de 30 días"));
        assert!(pages[0].contains("Propuestas pendientes"));
        assert!(!pages[0].contains("wb:ficticio"));
        assert!(pages
            .last()
            .unwrap()
            .contains("Confirmado al cierre en 59:30"));
        assert!(render_pdf("<!-- wb:ficticio -->", "Vacío").is_err());
    }
}
