#[cfg(target_os = "macos")]
mod macos_broker;
#[cfg(target_os = "macos")]
mod macos_keychain;

#[cfg(not(target_os = "macos"))]
mod fallback_cred;

pub mod local_gemini;

use zeroize::Zeroizing;

#[cfg(target_os = "macos")]
use self::macos_keychain as backend;

#[cfg(not(target_os = "macos"))]
use self::fallback_cred as backend;

/// Credential manager for secure API key storage.
/// Delegates to the macOS Keychain.
pub struct CredentialManager;

pub enum CredentialRead {
    Missing,
    Locked,
    Ready(Zeroizing<String>),
}

impl Default for CredentialManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialManager {
    pub fn new() -> Self {
        Self
    }

    /// Store an API key for the given provider.
    pub fn store_key(&self, provider: &str, key: &str) -> Result<(), String> {
        let provider = Self::normalize_provider(provider);
        backend::credential_write(&provider, key)
    }

    /// Retrieve an API key for the given provider. Returns None if not stored.
    pub fn get_key(&self, provider: &str) -> Result<Option<String>, String> {
        let provider = Self::normalize_provider(provider);
        backend::credential_read(&provider)
    }

    /// Retrieve an API key using an existing authorization. Never opens the Keychain dialog.
    pub fn get_key_without_prompt(&self, provider: &str) -> Result<CredentialRead, String> {
        backend::credential_read_quietly(&Self::normalize_provider(provider))
    }

    /// Delete the API key for the given provider.
    pub fn delete_key(&self, provider: &str) -> Result<(), String> {
        let provider = Self::normalize_provider(provider);
        backend::credential_delete(&provider)
    }

    /// Check whether an API key exists for the given provider.
    #[cfg(target_os = "macos")]
    pub fn has_key(&self, provider: &str) -> Result<bool, String> {
        backend::credential_exists(&Self::normalize_provider(provider))
    }

    #[cfg(not(target_os = "macos"))]
    pub fn has_key(&self, provider: &str) -> Result<bool, String> {
        let provider = Self::normalize_provider(provider);
        let key = backend::credential_read(&provider)?;
        Ok(key.is_some())
    }

    /// Normalize provider name to lowercase for consistent key naming.
    fn normalize_provider(provider: &str) -> String {
        provider.to_lowercase().trim().to_string()
    }
}
