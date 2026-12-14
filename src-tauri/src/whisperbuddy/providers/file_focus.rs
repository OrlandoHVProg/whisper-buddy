//! Ephemeral controls over the already authorized shortlist. Paths supplied
//! by the UI are only compared for equality. They never reach a filesystem API.
use super::{Ask, Provider, ResponseLength, Source, SourceKind, DEFAULT_GEMINI_FLASH_MODEL};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Prefer,
    Exclude,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Choice {
    source_id: String,
    path: PathBuf,
    action: Action,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Consulted {
    source_id: String,
    path: PathBuf,
    kind: SourceKind,
    cited: bool,
}

impl Choice {
    fn matches(&self, s: &Source) -> bool {
        s.local
            .as_ref()
            .is_some_and(|f| f.source_id == self.source_id && f.path == self.path)
    }
}

pub(super) fn allowed(ask: &Ask, model: &str) -> bool {
    ask.file_focus.is_empty()
        || (ask.file_focus.len() <= 8
            && ask.provider == Provider::GeminiFlash
            && model == DEFAULT_GEMINI_FLASH_MODEL
            && !ask.automatic
            && ask.focus_segment_id.is_none()
            && ask.response_length == ResponseLength::Standard
            && ask.previous_reply_id.is_none()
            && ask.file_focus.iter().all(|c| {
                !c.source_id.is_empty()
                    && c.path.is_relative()
                    && c.path
                        .components()
                        .all(|p| matches!(p, std::path::Component::Normal(_)))
            }))
}

pub(super) fn select(question: &str, choices: &[Choice], sources: &mut Vec<Source>) {
    let matches = |s: &Source, action| choices.iter().any(|c| c.action == action && c.matches(s));
    if !choices.is_empty() {
        sources.retain(|s| !matches(s, Action::Exclude));
    }
    let preferred: Vec<_> = sources
        .iter()
        .filter(|s| matches(s, Action::Prefer))
        .cloned()
        .collect();
    super::memory::select_technical_sources(question, sources);
    for s in preferred {
        if !sources.iter().any(|other| other.id == s.id) {
            sources.push(s)
        }
    }
    if !choices.is_empty() {
        sources.sort_by_key(|s| !matches(s, Action::Prefer));
    }
}

pub(super) fn consulted(sources: &[Source], cited: &[Source]) -> Vec<Consulted> {
    let mut files = Vec::<Consulted>::new();
    for s in sources {
        let Some(f) = &s.local else { continue };
        if !matches!(s.kind, SourceKind::Git | SourceKind::Obsidian)
            || f.path.is_absolute()
            || files
                .iter()
                .any(|c| c.source_id == f.source_id && c.path == f.path)
        {
            continue;
        }
        files.push(Consulted {
            source_id: f.source_id.clone(),
            path: f.path.clone(),
            kind: s.kind,
            cited: cited.iter().any(|x| {
                x.local
                    .as_ref()
                    .is_some_and(|c| c.source_id == f.source_id && c.path == f.path)
            }),
        });
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn focus_does_not_add_files_or_mix_two_repositories() {
        let source = |id: &str| {
            serde_json::from_value::<Source>(json!({"id":id,"kind":"git","text":"return 1",
          "sourceId":id,"label":"repo","title":"demo","path":"src/same.ts","startLine":1,"endLine":1,"revision":"1","dirty":false})).unwrap()
        };
        let mut sources = vec![source("a"), source("b"), source("c")];
        let files = consulted(&sources, &sources[1..2]);
        assert_eq!(files.len(), 3);
        assert!(files[1].cited && !files[0].cited);
        let choose = |id: &str, action| Choice {
            source_id: id.into(),
            path: "src/same.ts".into(),
            action,
        };
        select(
            "return",
            &[
                choose("missing", Action::Prefer),
                choose("b", Action::Prefer),
                choose("b", Action::Exclude),
                choose("c", Action::Prefer),
            ],
            &mut sources,
        );
        assert_eq!(
            sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["c", "a"]
        );
    }
}
