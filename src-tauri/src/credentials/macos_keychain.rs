//! macOS Keychain-backed credential storage.
//!
//! Uses the Security framework directly (generic-password items), so secrets
//! never appear on a command line. Key naming matches the Windows backend:
//! service `com.orlandohurtado.whisperbuddy:{provider}`, account `{provider}`.

use crate::whisperbuddy::localization::tr;
use std::sync::{Mutex, MutexGuard, TryLockError};

use security_framework::item::{ItemClass, ItemSearchOptions};
use security_framework::os::macos::keychain::{KeychainUserInteractionLock, SecKeychain};
use security_framework::os::macos::passwords::find_generic_password;
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};
use zeroize::Zeroizing;

use super::{macos_broker as broker, CredentialRead};

/// `errSecItemNotFound`.
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25308;
const ERR_SEC_AUTH_FAILED: i32 = -25293;

// The legacy file-based Keychain's UI setting is process-wide. Serialize all
// WhisperBuddy lookups and updates so a quiet read cannot suppress an explicit request.
static KEYCHAIN_OPERATIONS: Mutex<()> = Mutex::new(());

fn keychain_operation() -> Result<MutexGuard<'static, ()>, String> {
    KEYCHAIN_OPERATIONS
        .lock()
        .map_err(|_| tr("No se pudo abrir el Llavero", "Could not open Keychain").into())
}

fn interaction_disabled() -> Result<Option<KeychainUserInteractionLock>, String> {
    let allowed = SecKeychain::user_interaction_allowed()
        .map_err(|error| format!("No se pudo consultar el Llavero: {error}"))?;
    if allowed {
        SecKeychain::disable_user_interaction()
            .map(Some)
            .map_err(|error| format!("No se pudo consultar el Llavero sin mostrar avisos: {error}"))
    } else {
        Ok(None)
    }
}

fn service_name(provider: &str) -> String {
    format!("com.orlandohurtado.whisperbuddy:{}", provider)
}

/// Check metadata without requesting password data or its access prompt.
pub fn credential_exists(provider: &str) -> Result<bool, String> {
    if let Some(bundle) = broker::bundle(provider) {
        return match broker::read(&bundle, false)? {
            broker::State::Uninitialized => legacy_exists(provider),
            broker::State::Empty => Ok(false),
            broker::State::Locked | broker::State::Present(_) => Ok(true),
        };
    }
    legacy_exists(provider)
}

fn legacy_exists(provider: &str) -> Result<bool, String> {
    let _operation = keychain_operation()?;
    let _quiet = interaction_disabled()?;
    match ItemSearchOptions::new()
        .class(ItemClass::generic_password())
        .service(&service_name(provider))
        .account(provider)
        .load_attributes(true)
        .skip_authenticated_items(true)
        .search()
    {
        Ok(items) => Ok(!items.is_empty()),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(false),
        Err(error) => Err(format!("Keychain lookup failed for {provider}: {error}")),
    }
}

/// Write (or update) a credential.
pub fn credential_write(provider: &str, key: &str) -> Result<(), String> {
    if let Some(bundle) = broker::bundle(provider) {
        return broker::write(&bundle, Some(key));
    }
    let _operation = keychain_operation()?;
    set_generic_password(&service_name(provider), provider, key.as_bytes())
        .map_err(|e| format!("Keychain write failed for {}: {}", provider, e))
}

/// Read a credential. Returns None if it does not exist.
pub fn credential_read(provider: &str) -> Result<Option<String>, String> {
    if let Some(bundle) = broker::bundle(provider) {
        match broker::read(&bundle, true)? {
            broker::State::Present(key) => return Ok(Some(key.to_string())),
            broker::State::Empty => return Ok(None),
            broker::State::Locked => {
                return Err(tr("Autoriza el acceso a la clave de Gemini en Ajustes", "Authorize access to the Gemini key in Settings").into())
            }
            broker::State::Uninitialized => {
                let Some(key) = legacy_read(provider)?.map(Zeroizing::new) else {
                    return Ok(None);
                };
                // The existing item was unlocked by an explicit Settings action.
                // Keep it available to previous versions during a rollback.
                broker::write(&bundle, Some(key.as_str()))?;
                return Ok(Some(key.to_string()));
            }
        }
    }
    legacy_read(provider)
}

fn legacy_read(provider: &str) -> Result<Option<String>, String> {
    let _operation = keychain_operation()?;
    match get_generic_password(&service_name(provider), provider) {
        Ok(bytes) => {
            let value = String::from_utf8(bytes)
                .map_err(|_| format!("Keychain item for {} is not valid UTF-8", provider))?;
            Ok(if value.is_empty() { None } else { Some(value) })
        }
        Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(e) => Err(format!("Keychain read failed for {}: {}", provider, e)),
    }
}

pub fn credential_read_quietly(provider: &str) -> Result<CredentialRead, String> {
    if let Some(bundle) = broker::bundle(provider) {
        return match broker::read(&bundle, false)? {
            broker::State::Present(key) => Ok(CredentialRead::Ready(key)),
            broker::State::Empty => Ok(CredentialRead::Missing),
            broker::State::Locked => Ok(CredentialRead::Locked),
            broker::State::Uninitialized if legacy_exists(provider)? => Ok(CredentialRead::Locked),
            broker::State::Uninitialized => Ok(CredentialRead::Missing),
        };
    }
    let _operation = match KEYCHAIN_OPERATIONS.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::WouldBlock) => return Ok(CredentialRead::Locked),
        Err(TryLockError::Poisoned(_)) => return Err(tr("No se pudo abrir el Llavero", "Could not open Keychain").into()),
    };
    let _quiet = interaction_disabled()?;
    // The current items live in the legacy Keychain. Use its matching API so
    // the process-level no-interaction setting covers the password read.
    match find_generic_password(None, &service_name(provider), provider) {
        Ok((bytes, _)) if bytes.is_empty() => Ok(CredentialRead::Missing),
        Ok((bytes, _)) => std::str::from_utf8(&bytes)
            .map(|key| CredentialRead::Ready(Zeroizing::new(key.to_owned())))
            .map_err(|_| format!("Keychain item for {provider} is not valid UTF-8")),
        Err(error) => match error.code() {
            ERR_SEC_ITEM_NOT_FOUND => Ok(CredentialRead::Missing),
            ERR_SEC_INTERACTION_NOT_ALLOWED | ERR_SEC_AUTH_FAILED => Ok(CredentialRead::Locked),
            _ => Err(format!("Keychain read failed for {provider}: {error}")),
        },
    }
}

/// Delete a credential. Deleting a missing item is not an error.
pub fn credential_delete(provider: &str) -> Result<(), String> {
    if let Some(bundle) = broker::bundle(provider) {
        // This Settings action removes the previous copy as well as the live
        // value. Report failure if either store cannot complete removal.
        legacy_delete(provider)?;
        return broker::write(&bundle, None);
    }
    legacy_delete(provider)
}

fn legacy_delete(provider: &str) -> Result<(), String> {
    let _operation = keychain_operation()?;
    match delete_generic_password(&service_name(provider), provider) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        Err(e) => Err(format!("Keychain delete failed for {}: {}", provider, e)),
    }
}
