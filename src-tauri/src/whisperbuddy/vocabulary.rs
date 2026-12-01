use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use super::local_context::Index;
use super::memory::{local_scope, vocabulary_document_names, Meeting, TranscriptionLanguage};
use crate::stt::whisper_cpp::{ContextPrompt, MAX_CONTEXT_BYTES};

const REFRESH_EVERY: Duration = Duration::from_secs(10);

fn project_prompt(project: &str, spanish: bool) -> Option<Arc<str>> {
    let prompt = if spanish {
        format!("{project} es el nombre del proyecto. Esta reunión es del equipo de {project}.")
    } else {
        format!("The meeting is about the {project} project.")
    };
    (prompt.len() <= MAX_CONTEXT_BYTES).then(|| Arc::from(prompt))
}

/// Read indexed candidates out of the audio path. Both tracks share a receiver,
/// including when a track restarts. The task ends when capture drops the last reader.
pub(super) fn prepare(
    app: &AppHandle,
    meeting: &Meeting,
) -> Option<watch::Receiver<Option<ContextPrompt>>> {
    // A hint in the wrong language can bias the whole sentence. Automatic
    // language mode needs a separate policy for choosing the hint per turn.
    let spanish = match meeting.language {
        TranscriptionLanguage::Spanish => true,
        TranscriptionLanguage::English => false,
        TranscriptionLanguage::Auto => return None,
    };
    let index = app.try_state::<Index>()?.inner().clone();
    let app = app.clone();
    let meeting = Arc::new(meeting.clone());
    let (publish, prepared) = watch::channel(None);
    tokio::spawn(async move {
        let mut refresh = tokio::time::interval(REFRESH_EVERY);
        refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = publish.closed() => break,
                _ = refresh.tick() => {}
            }
            let index = index.clone();
            let meeting = meeting.clone();
            let app = app.clone();
            let resolved = tokio::task::spawn_blocking(move || {
                let revision = index.vocabulary_revision();
                let version = revision.load(Ordering::Acquire);
                if version % 2 != 0 {
                    return None;
                }
                // A PDF title corroborates a candidate but never adds one to a
                // caption. Read current attachments, including changes in flight.
                let mut briefing: String = meeting
                    .brief
                    .as_deref()
                    .unwrap_or_default()
                    .chars()
                    .take(224)
                    .collect();
                for name in vocabulary_document_names(&app, &meeting).unwrap_or_default() {
                    briefing.push('\n');
                    briefing.extend(name.chars().take(39));
                }
                let scope = local_scope(&meeting);
                let candidates = index
                    .vocabulary_candidates(scope, &meeting.title, Some(&briefing))
                    .ok()?;
                let candidate = candidates.first()?;
                let text = project_prompt(&candidate.term, spanish)?;
                if !index
                    .authorized(scope, std::slice::from_ref(&candidate.source_id), true)
                    .unwrap_or(false)
                    || revision.load(Ordering::Acquire) != version
                {
                    return None;
                }
                Some(ContextPrompt::scoped(text, revision, version))
            });
            let prompt = tokio::select! {
                _ = publish.closed() => break,
                result = resolved => result.ok().flatten(),
            };
            if publish.send(prompt).is_err() {
                break;
            }
        }
    });
    Some(prepared)
}
