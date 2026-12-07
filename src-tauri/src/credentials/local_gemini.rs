//! Opt-in Gemini storage encrypted with a password supplied by the user.
//! The file remains authoritative when locked or empty, so an older Keychain
//! value cannot silently replace a credential the user removed here.

use crate::whisperbuddy::localization::tr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::CredentialRead;

const VERSION: u8 = 1;
const MAX_FILE_BYTES: usize = 32 * 1024;
const MAX_KEY_BYTES: usize = 2048;
const AAD: &[u8] = b"WhisperBuddy Gemini credential vault v1";
fn storage_error() -> &'static str {
    tr("No se pudo acceder al almacén local de Gemini", "Could not access the local Gemini vault")
}
fn unlock_error() -> &'static str {
    tr("La contraseña no es correcta o el almacén local está dañado", "The password is incorrect or the local vault is damaged")
}
fn locked_error() -> &'static str {
    tr("Desbloquea la clave local de Gemini en Ajustes", "Unlock the local Gemini key in Settings")
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    salt: [u8; 16],
    nonce: [u8; 24],
    ciphertext: Vec<u8>,
}

struct Session {
    key: Zeroizing<[u8; 32]>,
    value: Zeroizing<String>,
    salt: [u8; 16],
    envelope: Vec<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalGeminiStatus {
    pub enabled: bool,
    pub unlocked: bool,
}

pub struct LocalGemini {
    path: PathBuf,
    session: Option<Session>,
}

impl LocalGemini {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            session: None,
        }
    }

    pub fn status(&mut self) -> Result<LocalGeminiStatus, String> {
        let current = self.current()?;
        Ok(LocalGeminiStatus {
            enabled: current.is_some(),
            unlocked: self.session.is_some(),
        })
    }

    /// None means the user has never opted in. Every existing vault, including
    /// a locked or empty one, takes precedence over the old credential backend.
    pub fn read(&mut self) -> Result<Option<CredentialRead>, String> {
        if self.current()?.is_none() {
            return Ok(None);
        }
        Ok(Some(match &self.session {
            None => CredentialRead::Locked,
            Some(session) if session.value.is_empty() => CredentialRead::Missing,
            Some(session) => CredentialRead::Ready(Zeroizing::new(session.value.to_string())),
        }))
    }

    pub fn configure(&mut self, passphrase: &str, value: &str) -> Result<(), String> {
        validate_passphrase(passphrase)?;
        validate_key(value)?;
        if self.current()?.is_some() {
            return Err(tr("Ya existe una clave local. Desbloquéala para cambiarla", "A local key already exists. Unlock it to replace it").into());
        }
        let mut salt = [0; 16];
        getrandom::fill(&mut salt).map_err(|_| storage_error())?;
        let key = derive_key(passphrase, &salt)?;
        let encoded = encrypt(&key, salt, value)?;
        let check = decrypt(&key, &decode(&encoded)?)?;
        if check.as_str() != value {
            return Err(storage_error().into());
        }
        write_atomic(&self.path, &encoded, false)?;
        self.session = Some(Session {
            key,
            salt,
            value: Zeroizing::new(value.to_owned()),
            envelope: encoded,
        });
        Ok(())
    }

    pub fn unlock(&mut self, passphrase: &str) -> Result<(), String> {
        if passphrase.is_empty() || passphrase.len() > 1024 {
            return Err(unlock_error().into());
        }
        let encoded = self
            .current()?
            .ok_or("No hay una clave local configurada")?;
        let envelope = decode(&encoded)?;
        let key = derive_key(passphrase, &envelope.salt)?;
        let value = decrypt(&key, &envelope)?;
        self.session = Some(Session {
            key,
            value,
            salt: envelope.salt,
            envelope: encoded,
        });
        Ok(())
    }

    pub fn lock(&mut self) {
        self.session = None;
    }

    /// Writing an empty encrypted value records an explicit removal. The vault
    /// stays present and keeps the previous Keychain item out of new requests.
    pub fn write(&mut self, value: Option<&str>) -> Result<(), String> {
        let value = value.unwrap_or("");
        if !value.is_empty() {
            validate_key(value)?;
        }
        if self.current()?.is_none() {
            return Err(tr("Configura primero el almacén local de Gemini", "Set up the local Gemini vault first").into());
        }
        let session = self.session.as_mut().ok_or(locked_error())?;
        let encoded = encrypt(&session.key, session.salt, value)?;
        write_atomic(&self.path, &encoded, true)?;
        session.value = Zeroizing::new(value.to_owned());
        session.envelope = encoded;
        Ok(())
    }

    fn current(&mut self) -> Result<Option<Vec<u8>>, String> {
        let current = read_file(&self.path);
        if current.as_ref().is_err()
            || self.session.as_ref().is_some_and(|session| {
                current.as_ref().ok().and_then(Option::as_ref) != Some(&session.envelope)
            })
        {
            self.session = None;
        }
        let current = current?;
        if let Some(encoded) = &current {
            decode(encoded)?;
        }
        Ok(current)
    }
}

pub(crate) fn validate_passphrase(passphrase: &str) -> Result<(), String> {
    if passphrase.chars().count() < 12 || passphrase.len() > 1024 {
        return Err(tr("Usa una contraseña de al menos 12 caracteres y hasta 1.024 bytes", "Use a password of at least 12 characters and at most 1,024 bytes").into());
    }
    Ok(())
}

fn validate_key(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_KEY_BYTES || value.chars().any(char::is_control) {
        return Err(tr("Formato de clave de Gemini no válido", "Invalid Gemini key format").into());
    }
    Ok(())
}

fn derive_key(passphrase: &str, salt: &[u8; 16]) -> Result<Zeroizing<[u8; 32]>, String> {
    // Fixed parameters form part of version 1. File contents cannot raise KDF
    // resource use. This derivation runs only on configure or explicit unlock.
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|_| storage_error())?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0; 32]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|_| storage_error())?;
    Ok(key)
}

fn encrypt(key: &[u8; 32], salt: [u8; 16], value: &str) -> Result<Vec<u8>, String> {
    let mut nonce = [0; 24];
    getrandom::fill(&mut nonce).map_err(|_| storage_error())?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let ciphertext = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: value.as_bytes(),
                aad: AAD,
            },
        )
        .map_err(|_| storage_error())?;
    serde_json::to_vec(&Envelope {
        version: VERSION,
        salt,
        nonce,
        ciphertext,
    })
    .map_err(|_| storage_error().into())
}

fn decode(encoded: &[u8]) -> Result<Envelope, String> {
    let envelope: Envelope = serde_json::from_slice(encoded).map_err(|_| unlock_error())?;
    if envelope.version != VERSION
        || envelope.ciphertext.len() > MAX_KEY_BYTES + 16
        || envelope.ciphertext.len() < 16
    {
        return Err(unlock_error().into());
    }
    Ok(envelope)
}

fn decrypt(key: &[u8; 32], envelope: &Envelope) -> Result<Zeroizing<String>, String> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let bytes = Zeroizing::new(
        cipher
            .decrypt(
                &XNonce::from(envelope.nonce),
                Payload {
                    msg: &envelope.ciphertext,
                    aad: AAD,
                },
            )
            .map_err(|_| unlock_error())?,
    );
    let text = std::str::from_utf8(&bytes).map_err(|_| unlock_error())?;
    if !text.is_empty() {
        validate_key(text).map_err(|_| unlock_error())?;
    }
    Ok(Zeroizing::new(text.to_owned()))
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    if let Some(directory) = path.parent() {
        match fs::symlink_metadata(directory) {
            Ok(metadata) if !metadata.is_dir() => return Err(storage_error().into()),
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(storage_error().into())
            }
            _ => {}
        }
    }
    let metadata = match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        value => value.map_err(|_| storage_error())?,
    };
    if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES as u64 {
        return Err(storage_error().into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(storage_error().into());
        }
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    let mut encoded = Vec::new();
    options
        .open(path)
        .and_then(|file| {
            file.take((MAX_FILE_BYTES + 1) as u64)
                .read_to_end(&mut encoded)
        })
        .map_err(|_| storage_error())?;
    if encoded.len() > MAX_FILE_BYTES {
        return Err(storage_error().into());
    }
    Ok(Some(encoded))
}

fn write_atomic(path: &Path, bytes: &[u8], replace: bool) -> Result<(), String> {
    let directory = path.parent().ok_or(storage_error())?;
    fs::create_dir_all(directory).map_err(|_| storage_error())?;
    if !fs::symlink_metadata(directory)
        .map_err(|_| storage_error())?
        .is_dir()
    {
        return Err(storage_error().into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
            .map_err(|_| storage_error())?;
    }
    let staged = directory.join(format!(".gemini-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&staged).map_err(|_| storage_error())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| storage_error())?;
        if replace {
            fs::rename(&staged, path).map_err(|_| storage_error())?;
        } else {
            fs::hard_link(&staged, path).map_err(|_| storage_error())?;
        }
        // The atomic change has completed. A directory-sync failure cannot
        // be rolled back safely and must not report the old value as current.
        if File::open(directory)
            .and_then(|file| file.sync_all())
            .is_err()
        {
            log::warn!("Could not sync the local Gemini credential directory");
        }
        Ok(())
    })();
    let _ = fs::remove_file(staged);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "correct test passphrase";
    const KEY: &str = "fictional-gemini-key-for-unit-test";

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("wb-local-key-{}", uuid::Uuid::new_v4())))
        }
        fn store(&self) -> LocalGemini {
            LocalGemini::new(self.0.join("credentials/gemini-v1.json"))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn encrypted_key_survives_relaunch_and_requires_the_passphrase() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        assert!(store.read().unwrap().is_none());
        store.configure(PASSWORD, KEY).unwrap();
        let saved = fs::read(&store.path).unwrap();
        assert!(!saved.windows(KEY.len()).any(|part| part == KEY.as_bytes()));
        assert!(!saved
            .windows(PASSWORD.len())
            .any(|part| part == PASSWORD.as_bytes()));
        assert!(matches!(
            store.read().unwrap(),
            Some(CredentialRead::Ready(_))
        ));
        let mut reopened = scratch.store();
        assert!(matches!(
            reopened.read().unwrap(),
            Some(CredentialRead::Locked)
        ));
        assert!(reopened.unlock("wrong test password").is_err());
        reopened.unlock(PASSWORD).unwrap();
        let Some(CredentialRead::Ready(value)) = reopened.read().unwrap() else {
            panic!("expected unlocked key")
        };
        assert_eq!(value.as_str(), KEY);
        reopened.lock();
        assert!(!reopened.status().unwrap().unlocked);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&store.path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn replacement_and_removal_keep_an_authoritative_encrypted_vault() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.configure(PASSWORD, KEY).unwrap();
        let first = decode(&fs::read(&store.path).unwrap()).unwrap();
        store.write(Some("fictional replacement key")).unwrap();
        let next = decode(&fs::read(&store.path).unwrap()).unwrap();
        assert_ne!(first.nonce, next.nonce);
        assert!(store.configure(PASSWORD, "another key").is_err());
        store.write(None).unwrap();
        assert!(matches!(
            store.read().unwrap(),
            Some(CredentialRead::Missing)
        ));
        store.lock();
        assert!(store.write(Some(KEY)).is_err());
        store.unlock(PASSWORD).unwrap();
        assert!(matches!(
            store.read().unwrap(),
            Some(CredentialRead::Missing)
        ));
        store.write(Some(KEY)).unwrap();
    }

    #[test]
    fn tampering_and_file_replacement_discard_the_unlocked_session() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.configure(PASSWORD, KEY).unwrap();
        let mut envelope = decode(&fs::read(&store.path).unwrap()).unwrap();
        envelope.ciphertext[0] ^= 1;
        fs::write(&store.path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(matches!(
            store.read().unwrap(),
            Some(CredentialRead::Locked)
        ));
        assert!(store.unlock(PASSWORD).is_err());
        assert!(!store.status().unwrap().unlocked);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_paths_and_world_readable_vaults_are_rejected() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.configure(PASSWORD, KEY).unwrap();
        fs::set_permissions(&store.path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(store.read().is_err());
        fs::set_permissions(&store.path, fs::Permissions::from_mode(0o600)).unwrap();
        let target = scratch.0.join("copy.json");
        fs::rename(&store.path, &target).unwrap();
        symlink(&target, &store.path).unwrap();
        assert!(store.read().is_err());
        assert!(store.configure(PASSWORD, KEY).is_err());
    }
}
