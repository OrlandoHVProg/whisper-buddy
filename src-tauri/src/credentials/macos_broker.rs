use crate::whisperbuddy::localization::tr;
use std::ffi::{c_char, CString};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use zeroize::Zeroizing;

extern "C" {
    fn wb_require_credential_broker() -> bool;
    fn wb_verify_credential_broker(pid: i32) -> bool;
    fn wb_verify_credential_broker_file(path: *const c_char) -> bool;
}

fn helper_error() -> &'static str {
    tr("No se pudo verificar el servicio de credenciales de WhisperBuddy", "Could not verify the WhisperBuddy credential service")
}

pub(super) enum State {
    Uninitialized,
    Empty,
    Locked,
    Present(Zeroizing<String>),
}

pub(super) fn bundle(provider: &str) -> Option<PathBuf> {
    if provider != "gemini" {
        return None;
    }
    let executable = std::env::current_exe().ok()?;
    let bundle = executable
        .parent()?
        .parent()?
        .join("Helpers/WhisperBuddyCredentials.app");
    (unsafe { wb_require_credential_broker() } || bundle.exists()).then_some(bundle)
}

fn request(bundle: &Path, operation: &str, key: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    let path = CString::new(bundle.as_os_str().as_bytes()).map_err(|_| helper_error())?;
    if !unsafe { wb_verify_credential_broker_file(path.as_ptr()) } {
        return Err(helper_error().into());
    }
    let mut child = Command::new(bundle.join("Contents/MacOS/whisperbuddy-credentials"))
        .arg(operation)
        .env_remove("DYLD_INSERT_LIBRARIES")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| helper_error())?;
    let io_result = (|| {
        let mut input = child.stdin.take().ok_or(helper_error())?;
        let mut output = child.stdout.take().ok_or(helper_error())?;
        let mut hello = [0; 4];
        output.read_exact(&mut hello).map_err(|_| helper_error())?;
        let pid = i32::try_from(child.id()).map_err(|_| helper_error())?;
        if &hello != b"WB1\n" || !unsafe { wb_verify_credential_broker(pid) } {
            return Err(helper_error());
        }
        input
            .write_all(b"!")
            .and_then(|_| input.write_all(key))
            .map_err(|_| helper_error())?;
        drop(input);
        let mut reply = Zeroizing::new(Vec::with_capacity(2_050));
        output
            .take(2_050)
            .read_to_end(&mut reply)
            .map_err(|_| helper_error())?;
        Ok(reply)
    })();
    if io_result.is_err() {
        let _ = child.kill();
    }
    if !child.wait().map_err(|_| helper_error())?.success() {
        return Err(helper_error().into());
    }
    Ok(io_result?)
}

pub(super) fn read(bundle: &Path, interactive: bool) -> Result<State, String> {
    let reply = request(bundle, if interactive { "authorize" } else { "read" }, b"")?;
    match reply.as_slice() {
        b"N" => Ok(State::Uninitialized),
        b"D" => Ok(State::Empty),
        b"L" => Ok(State::Locked),
        [b'V', key @ ..] if !key.is_empty() && key.len() <= 2048 => std::str::from_utf8(key)
            .map(|value| State::Present(Zeroizing::new(value.to_owned())))
            .map_err(|_| tr("La credencial guardada no es UTF-8", "The saved credential is not UTF-8 encoded").into()),
        _ => Err(tr("No se pudo leer la clave en el Llavero", "Could not read the key from Keychain").into()),
    }
}

pub(super) fn write(bundle: &Path, key: Option<&str>) -> Result<(), String> {
    let (operation, bytes) = key.map_or(("forget", b"".as_slice()), |value| {
        ("store", value.as_bytes())
    });
    match request(bundle, operation, bytes)?.as_slice() {
        b"O" => Ok(()),
        b"L" => Err(tr("Desbloquea el Llavero para actualizar la clave de Gemini", "Unlock Keychain to update the Gemini key").into()),
        _ => Err(tr("No se pudo actualizar la clave en el Llavero", "Could not update the key in Keychain").into()),
    }
}
