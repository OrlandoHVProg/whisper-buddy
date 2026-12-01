// Sub-PRD 3: Audio device enumeration and monitoring

use cpal::traits::{DeviceTrait, HostTrait};

#[cfg(not(target_os = "macos"))]
use super::AudioDevice;
use super::AudioDeviceList;

/// Enumerate all available audio input and output devices.
/// Returns an AudioDeviceList with input devices (microphones) and
/// output devices (speakers/headphones, relevant for system audio loopback).
pub fn enumerate_devices() -> Result<AudioDeviceList, String> {
    #[cfg(target_os = "macos")]
    let list = super::system_capture::list_macos_devices()?;
    #[cfg(not(target_os = "macos"))]
    let list = enumerate_cpal_devices();

    log::info!(
        "Enumerated {} input and {} output devices",
        list.inputs.len(),
        list.outputs.len()
    );
    Ok(list)
}

#[cfg(not(target_os = "macos"))]
fn enumerate_cpal_devices() -> AudioDeviceList {
    let host = cpal::default_host();

    // Get default devices for marking
    let default_input_name = host.default_input_device().and_then(|d| d.name().ok());

    let default_output_name = host.default_output_device().and_then(|d| d.name().ok());

    // Enumerate input devices
    let mut inputs = Vec::new();
    match host.input_devices() {
        Ok(devices) => {
            for device in devices {
                let name = match device.name() {
                    Ok(n) => n,
                    Err(e) => {
                        log::warn!("Failed to get input device name: {}", e);
                        continue;
                    }
                };

                let is_default = default_input_name
                    .as_ref()
                    .map(|d| d == &name)
                    .unwrap_or(false);

                inputs.push(AudioDevice {
                    id: name.clone(),
                    name: name.clone(),
                    is_input: true,
                    is_default,
                });
            }
        }
        Err(e) => {
            log::warn!("Failed to enumerate input devices: {}", e);
        }
    }

    // Enumerate output devices
    let mut outputs = Vec::new();
    match host.output_devices() {
        Ok(devices) => {
            for device in devices {
                let name = match device.name() {
                    Ok(n) => n,
                    Err(e) => {
                        log::warn!("Failed to get output device name: {}", e);
                        continue;
                    }
                };

                let is_default = default_output_name
                    .as_ref()
                    .map(|d| d == &name)
                    .unwrap_or(false);

                outputs.push(AudioDevice {
                    id: name.clone(),
                    name: name.clone(),
                    is_input: false,
                    is_default,
                });
            }
        }
        Err(e) => {
            log::warn!("Failed to enumerate output devices: {}", e);
        }
    }

    AudioDeviceList { inputs, outputs }
}

/// Find a cpal input device by its name/ID.
/// If device_id is "default" or empty, returns the default input device.
pub fn find_input_device(device_id: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();

    if device_id.is_empty() || device_id == "default" {
        return host
            .default_input_device()
            .ok_or_else(|| "No default input device available".to_string());
    }

    #[cfg(target_os = "macos")]
    {
        find_macos_device(&host, device_id, true)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut devices = host
            .input_devices()
            .map_err(|e| format!("Failed to enumerate input devices: {}", e))?;
        devices
            .find(|device| device.name().is_ok_and(|name| name == device_id))
            .ok_or_else(|| format!("Input device '{device_id}' not found"))
    }
}

/// Find a cpal output device by its name/ID.
/// If device_id is "default" or empty, returns the default output device.
pub fn find_output_device(device_id: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();

    if device_id.is_empty() || device_id == "default" {
        return host
            .default_output_device()
            .ok_or_else(|| "No default output device available".to_string());
    }

    #[cfg(target_os = "macos")]
    {
        find_macos_device(&host, device_id, false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut devices = host
            .output_devices()
            .map_err(|e| format!("Failed to enumerate output devices: {}", e))?;
        devices
            .find(|device| device.name().is_ok_and(|name| name == device_id))
            .ok_or_else(|| format!("Output device '{device_id}' not found"))
    }
}

#[cfg(target_os = "macos")]
fn find_macos_device(
    host: &cpal::Host,
    device_id: &str,
    is_input: bool,
) -> Result<cpal::Device, String> {
    let direction = if is_input { "Input" } else { "Output" };
    let missing = || format!("{direction} device '{device_id}' not found");
    let list = super::system_capture::list_macos_devices()?;
    let available = if is_input { list.inputs } else { list.outputs };
    if !available.iter().any(|device| device.id == device_id) {
        return Err(missing());
    }

    let mut matches = host
        .devices()
        .map_err(|error| format!("Failed to enumerate audio devices: {error}"))?
        .filter(|device| device.name().is_ok_and(|name| name == device_id))
        .peekable();
    let first = matches.next().ok_or_else(missing)?;
    if matches.peek().is_none() {
        return Ok(first);
    }

    // Names are the persisted IDs. If names collide, probe only those devices
    // to preserve the first supported matching direction.
    std::iter::once(first)
        .chain(matches)
        .find(|device| {
            if is_input {
                device.supports_input()
            } else {
                device.supports_output()
            }
        })
        .ok_or_else(missing)
}
