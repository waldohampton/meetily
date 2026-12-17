//! Windows endpoint tracking for the capture maintenance loop.
//!
//! WASAPI loopback (system audio) and microphone capture are bound to a
//! specific endpoint plus the format the stream was opened with. On Windows
//! that binding breaks whenever the default device changes (Bluetooth headset
//! connected/disconnected) or the endpoint's shared-mode mix format changes
//! (a Bluetooth headset flipping between A2DP 48 kHz stereo and hands-free
//! 16 kHz mono). Meetily opens one cpal stream at recording start and never
//! notices either change: the stream either delivers silence or errors out.
//!
//! This module records the identity of the active streams so the recording
//! device-event processor can compare it with the endpoints Windows has right
//! now and rebuild the stream when they disagree.

#![cfg(target_os = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use cpal::traits::{DeviceTrait, HostTrait};

/// Identity of an active capture stream: the endpoint it reads and the stream
/// format it was opened with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamSignature {
    pub device: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Slot 0 = microphone, slot 1 = system audio (loopback).
const SLOTS: usize = 2;

static ACTIVE: [Mutex<Option<StreamSignature>>; SLOTS] = [Mutex::new(None), Mutex::new(None)];
static BROKEN: [AtomicBool; SLOTS] = [AtomicBool::new(false), AtomicBool::new(false)];

fn slot(microphone: bool) -> usize {
    if microphone {
        0
    } else {
        1
    }
}

fn wasapi_host() -> Option<cpal::Host> {
    cpal::host_from_id(cpal::HostId::Wasapi).ok()
}

/// Record the stream a capture is now running on. Clears any "broken" mark:
/// the stream that just started is healthy by definition.
pub fn mark_active(microphone: bool, signature: StreamSignature) {
    let index = slot(microphone);
    if let Ok(mut active) = ACTIVE[index].lock() {
        *active = Some(signature);
    }
    BROKEN[index].store(false, Ordering::SeqCst);
}

/// Note that the stream for this role reported a runtime error and must be
/// rebuilt. The maintenance loop consults this on its next tick.
pub fn mark_broken(microphone: bool) {
    BROKEN[slot(microphone)].store(true, Ordering::SeqCst);
}

pub fn is_broken(microphone: bool) -> bool {
    BROKEN[slot(microphone)].load(Ordering::SeqCst)
}

/// Signature of the stream this role is currently running, if any.
pub fn active(microphone: bool) -> Option<StreamSignature> {
    ACTIVE[slot(microphone)]
        .lock()
        .ok()
        .and_then(|active| active.clone())
}

/// Current signature of a named endpoint, using the endpoint's *current*
/// shared-mode default config. `None` when the endpoint no longer exists.
pub fn device_signature(microphone: bool, name: &str) -> Option<StreamSignature> {
    let host = wasapi_host()?;
    if microphone {
        for device in host.input_devices().ok()? {
            if device.name().ok().as_deref() == Some(name) {
                let config = device.default_input_config().ok()?;
                return Some(StreamSignature {
                    device: name.to_string(),
                    sample_rate: config.sample_rate().0,
                    channels: config.channels(),
                });
            }
        }
    } else {
        for device in host.output_devices().ok()? {
            if device.name().ok().as_deref() == Some(name) {
                let config = device.default_output_config().ok()?;
                return Some(StreamSignature {
                    device: name.to_string(),
                    sample_rate: config.sample_rate().0,
                    channels: config.channels(),
                });
            }
        }
    }
    None
}

/// Current signature of Windows' default endpoint for the role, or `None`
/// when no default endpoint exists (all devices gone, transient state).
pub fn default_signature(microphone: bool) -> Option<StreamSignature> {
    let host = wasapi_host()?;
    if microphone {
        let device = host.default_input_device()?;
        let name = device.name().ok()?;
        let config = device.default_input_config().ok()?;
        Some(StreamSignature {
            device: name,
            sample_rate: config.sample_rate().0,
            channels: config.channels(),
        })
    } else {
        let device = host.default_output_device()?;
        let name = device.name().ok()?;
        let config = device.default_output_config().ok()?;
        Some(StreamSignature {
            device: name,
            sample_rate: config.sample_rate().0,
            channels: config.channels(),
        })
    }
}

/// Forget every recorded stream (called when a recording session ends).
#[allow(dead_code)]
pub fn reset() {
    for index in 0..SLOTS {
        if let Ok(mut active) = ACTIVE[index].lock() {
            *active = None;
        }
        BROKEN[index].store(false, Ordering::SeqCst);
    }
}
