//! Global meeting shortcuts, registered exclusively during a live capture.

use crate::whisperbuddy::localization::{tr_format};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const HOTKEY_PRESSED: u32 = 5;
const HOTKEY_RELEASED: u32 = 6;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOTKEY_ID_TYPE: u32 = u32::from_be_bytes(*b"hkid");
const SIGNATURE: u32 = u32::from_be_bytes(*b"WbAn");
const RETURN_KEY: u32 = 0x24;
const COMMAND_KEY: u32 = 1 << 8;
const SHIFT_KEY: u32 = 1 << 9;
const EXCLUSIVE: u32 = 1;
const NOT_HANDLED: i32 = -9874;
const ALREADY_REGISTERED: i32 = -9878;

type CarbonRef = *mut c_void;

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> CarbonRef;
    fn InstallEventHandler(
        target: CarbonRef,
        handler: unsafe extern "C" fn(CarbonRef, CarbonRef, *mut c_void) -> i32,
        count: usize,
        types: *const EventType,
        user_data: *mut c_void,
        reference: *mut CarbonRef,
    ) -> i32;
    fn RemoveEventHandler(handler: CarbonRef) -> i32;
    fn GetEventKind(event: CarbonRef) -> u32;
    fn GetEventParameter(
        event: CarbonRef,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        output: *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyId,
        target: CarbonRef,
        options: u32,
        reference: *mut CarbonRef,
    ) -> i32;
    fn UnregisterEventHotKey(reference: CarbonRef) -> i32;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Shortcut {
    Answer,
    Screenshot,
}

impl Shortcut {
    fn event(self) -> &'static str {
        match self {
            Self::Answer => "wb-answer-latest",
            Self::Screenshot => "wb-screenshot-shortcut",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Answer => "⌘↩",
            Self::Screenshot => "⌘⇧↩",
        }
    }

    fn modifiers(self) -> u32 {
        match self {
            Self::Answer => COMMAND_KEY,
            Self::Screenshot => COMMAND_KEY | SHIFT_KEY,
        }
    }
}

struct RegisteredKey {
    action: Shortcut,
    id: u32,
    pressed: bool,
    hotkey: CarbonRef,
}

struct Registration {
    app: AppHandle,
    meeting_id: String,
    keys: [Option<RegisteredKey>; 2],
    handler: CarbonRef,
}

pub(super) struct Availability {
    pub answer: Result<(), String>,
    pub screenshot: Result<(), String>,
}

impl Availability {
    pub(super) fn unavailable(error: String) -> Self {
        Self {
            answer: Err(error.clone()),
            screenshot: Err(error),
        }
    }
}

// Carbon's event registration, callback, and teardown all run on the main thread.
thread_local! {
    static ACTIVE: RefCell<Option<Registration>> = const { RefCell::new(None) };
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
}

impl RegisteredKey {
    fn action_on(&mut self, kind: u32) -> Option<Shortcut> {
        match kind {
            HOTKEY_PRESSED if !std::mem::replace(&mut self.pressed, true) => Some(self.action),
            HOTKEY_RELEASED => {
                self.pressed = false;
                None
            }
            _ => None,
        }
    }
}

unsafe extern "C" fn on_hotkey(_: CarbonRef, event: CarbonRef, _: *mut c_void) -> i32 {
    let mut hotkey = HotKeyId::default();
    let status = GetEventParameter(
        event,
        DIRECT_OBJECT,
        HOTKEY_ID_TYPE,
        ptr::null_mut(),
        size_of::<HotKeyId>(),
        ptr::null_mut(),
        (&mut hotkey as *mut HotKeyId).cast(),
    );
    if status != 0 || hotkey.signature != SIGNATURE {
        return NOT_HANDLED;
    }
    let kind = GetEventKind(event);
    let matched = ACTIVE.with_borrow_mut(|active| {
        let registration = active.as_mut()?;
        let key = registration
            .keys
            .iter_mut()
            .flatten()
            .find(|key| key.id == hotkey.id)?;
        Some(key.action_on(kind).map(|action| {
            (
                action,
                registration.app.clone(),
                registration.meeting_id.clone(),
            )
        }))
    });
    let Some(dispatch) = matched else {
        return NOT_HANDLED;
    };
    if let Some((action, app, meeting_id)) = dispatch {
        if let Err(error) = app.emit_to(
            "launcher",
            action.event(),
            serde_json::json!({ "meetingId": meeting_id }),
        ) {
            log::warn!(
                "Could not deliver global shortcut {}: {error}",
                action.label()
            );
        }
    }
    0
}

fn register_key(target: CarbonRef, action: Shortcut) -> Result<RegisteredKey, String> {
    let id = NEXT_ID.with(|next| next.replace(next.get().wrapping_add(1)));
    let mut hotkey = ptr::null_mut();
    let status = unsafe {
        RegisterEventHotKey(
            RETURN_KEY,
            action.modifiers(),
            HotKeyId {
                signature: SIGNATURE,
                id,
            },
            target,
            EXCLUSIVE,
            &mut hotkey,
        )
    };
    if status == 0 {
        return Ok(RegisteredKey {
            action,
            id,
            pressed: false,
            hotkey,
        });
    }
    let label = action.label();
    Err(if status == ALREADY_REGISTERED {
        tr_format!("Otra aplicación está usando {label}.", "Another app is using {label}.")
    } else {
        format!("No se pudo activar {label} fuera de WhisperBuddy ({status}).")
    })
}

fn register_on_main(app: AppHandle, meeting_id: String) -> Availability {
    unregister_on_main();
    let types = [
        EventType {
            class: KEYBOARD,
            kind: HOTKEY_PRESSED,
        },
        EventType {
            class: KEYBOARD,
            kind: HOTKEY_RELEASED,
        },
    ];
    let mut handler = ptr::null_mut();
    // The target lives for the app's lifetime. The handler and individual keys
    // are only stored after registration and are released on the main thread.
    let target = unsafe { GetApplicationEventTarget() };
    let status = unsafe {
        InstallEventHandler(
            target,
            on_hotkey,
            types.len(),
            types.as_ptr(),
            ptr::null_mut(),
            &mut handler,
        )
    };
    if status != 0 {
        return Availability::unavailable(format!(
            "No se pudieron activar los atajos globales ({status})."
        ));
    }
    let mut answer_key = None;
    let mut screenshot_key = None;
    let answer = register_key(target, Shortcut::Answer).map(|key| answer_key = Some(key));
    let screenshot =
        register_key(target, Shortcut::Screenshot).map(|key| screenshot_key = Some(key));
    let keys = [answer_key, screenshot_key];
    if keys.iter().any(Option::is_some) {
        ACTIVE.replace(Some(Registration {
            app,
            meeting_id,
            keys,
            handler,
        }));
    } else {
        unsafe { RemoveEventHandler(handler) };
    }
    Availability { answer, screenshot }
}

pub(super) fn register(
    app: &AppHandle,
    meeting_id: String,
) -> Result<oneshot::Receiver<Availability>, String> {
    let handle = app.clone();
    let (result, completion) = oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = result.send(register_on_main(handle, meeting_id));
    })
    .map_err(|error| error.to_string())?;
    Ok(completion)
}

pub(super) fn unregister(app: &AppHandle) {
    if let Err(error) = app.run_on_main_thread(unregister_on_main) {
        log::warn!("Could not release global shortcuts: {error}");
    }
}

pub(crate) fn unregister_on_main() {
    if let Some(registration) = ACTIVE.take() {
        // These references were created on this thread and haven't been freed.
        for key in registration.keys.into_iter().flatten() {
            let status = unsafe { UnregisterEventHotKey(key.hotkey) };
            if status != 0 {
                log::warn!(
                    "Could not release global shortcut {} ({status})",
                    key.action.label()
                );
            }
        }
        let status = unsafe { RemoveEventHandler(registration.handler) };
        if status != 0 {
            log::warn!("Could not remove global shortcut handler ({status})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_fire_independently_once_until_released() {
        let mut answer = RegisteredKey {
            action: Shortcut::Answer,
            id: 1,
            pressed: false,
            hotkey: ptr::null_mut(),
        };
        let mut screenshot = RegisteredKey {
            action: Shortcut::Screenshot,
            id: 2,
            pressed: false,
            hotkey: ptr::null_mut(),
        };
        assert_eq!(answer.action_on(HOTKEY_PRESSED), Some(Shortcut::Answer));
        assert_eq!(
            screenshot.action_on(HOTKEY_PRESSED),
            Some(Shortcut::Screenshot)
        );
        assert_eq!(answer.action_on(HOTKEY_PRESSED), None);
        assert_eq!(screenshot.action_on(HOTKEY_PRESSED), None);
        assert_eq!(screenshot.action_on(HOTKEY_RELEASED), None);
        assert_eq!(
            screenshot.action_on(HOTKEY_PRESSED),
            Some(Shortcut::Screenshot)
        );
        assert_eq!(answer.action_on(HOTKEY_PRESSED), None);
        assert_eq!(answer.action_on(HOTKEY_RELEASED), None);
        assert_eq!(answer.action_on(HOTKEY_PRESSED), Some(Shortcut::Answer));
    }
}
