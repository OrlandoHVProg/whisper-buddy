#[cfg(target_os = "macos")]
pub mod answer_shortcut;
pub mod capture;
mod echo;
pub mod integrations;
pub mod local_context;
pub(crate) mod localization;
pub mod memory;
pub mod overlay;
pub mod privacy;
pub mod providers;
pub mod summary_export;
pub mod summary;
mod transcript_context;
mod vocabulary;
pub mod updates;
