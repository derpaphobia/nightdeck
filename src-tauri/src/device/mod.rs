//! The mouse. `Backend` is what the rest of the app talks to; `corsair` is
//! the real device (protocol still being decoded), `mock` is a stand-in.

pub mod corsair;
pub mod lab;
pub mod mock;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::profiles::{Binding, Lighting, Performance, Profile};

pub const CORSAIR_VID: u16 = 0x1b1c;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    Simulated,
    Receiver,
    Cable,
    #[allow(dead_code)] // wired up once the Bluetooth PID is known
    Bluetooth,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    /// The mouse's firmware, e.g. "8.4.46".
    pub firmware: Option<String>,
    /// False when the firmware is one Nightdeck hasn't been tested with.
    pub firmware_tested: bool,
    /// False until the protocol for this device has been decoded.
    pub protocol_ready: bool,
    pub battery: Option<Battery>,
    /// The receiver's polling rate right now, in Hz.
    pub polling_hz: Option<u32>,
    /// The receiver is there but the mouse is asleep or switched off.
    pub asleep: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("this setting can't be sent to the mouse yet; it's saved and will apply once the protocol is decoded")]
    ProtocolPending,
    #[error("USB error: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("{0}")]
    Protocol(String),
}

/// Result of pushing one group of settings to the mouse.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum SendStatus {
    Sent,
    Pending,
    Failed { message: String },
}

impl From<Result<(), DeviceError>> for SendStatus {
    fn from(r: Result<(), DeviceError>) -> Self {
        match r {
            Ok(()) => SendStatus::Sent,
            Err(DeviceError::ProtocolPending) => SendStatus::Pending,
            Err(e) => SendStatus::Failed { message: e.to_string() },
        }
    }
}

pub trait Backend: Send {
    fn info(&mut self) -> DeviceInfo;
    /// Cheap: no USB traffic.
    fn connection(&self) -> Connection;
    fn apply_performance(&mut self, p: &Performance) -> Result<(), DeviceError>;
    fn apply_lighting(&mut self, l: &Lighting) -> Result<(), DeviceError>;
    fn apply_buttons(&mut self, b: &BTreeMap<String, Binding>) -> Result<(), DeviceError>;
    /// Performance, lighting and buttons together, in that order.
    fn apply_profile(&mut self, p: &Profile) -> [Result<(), DeviceError>; 3] {
        [self.apply_performance(&p.performance), self.apply_lighting(&p.lighting), self.apply_buttons(&p.buttons)]
    }
    /// The polling rate the receiver uses now, in Hz.
    fn polling(&mut self) -> Option<u32> {
        None
    }
    /// Changes the polling rate. On the real receiver this resets it, so the
    /// backend has to be found again afterwards (see `reconnect`).
    /// Hands the mouse and the receiver back to onboard mode, on quit.
    fn release(&mut self) {}
    fn set_polling(&mut self, _hz: u32) -> Result<(), DeviceError> {
        Err(DeviceError::ProtocolPending)
    }
    /// Copies the mouse's current settings into `p`. Returns false if it can't.
    /// Copies only the button bindings on the mouse into `p`.
    /// False while the mouse is asleep or switched off (the receiver says so).
    fn mouse_present(&mut self) -> bool {
        true
    }
    /// Stricter than `mouse_present`: the mouse itself answered just now.
    /// After the receiver resets it's back on USB seconds before the mouse
    /// has found it again, and nothing may be sent to the mouse in between.
    fn mouse_answers(&mut self) -> bool {
        true
    }
    /// The DPI stage the mouse is on (its DPI buttons change it), 0-based.
    fn dpi_stage(&mut self) -> Option<usize> {
        None
    }
    fn import_buttons(&mut self, _p: &mut Profile) -> bool {
        false
    }
    fn import(&mut self, _p: &mut Profile) -> bool {
        false
    }
    /// Every file of the mouse's onboard profiles, for a backup.
    fn backup(&mut self) -> Result<BTreeMap<u16, Vec<u8>>, DeviceError> {
        Err(DeviceError::ProtocolPending)
    }
    /// Writes back the files of a backup that differ from the mouse's.
    /// Returns how many were written.
    fn restore(&mut self, _files: &BTreeMap<u16, Vec<u8>>) -> Result<usize, DeviceError> {
        Err(DeviceError::ProtocolPending)
    }
}

/// Picks the real mouse if one is plugged in, otherwise the simulated one.
pub fn detect(api: &hidapi::HidApi, force_mock: bool) -> Box<dyn Backend> {
    if !force_mock {
        if let Some(dev) = corsair::Nightsword::find(api) {
            return Box::new(dev);
        }
    }
    Box::new(mock::MockMouse::default())
}

/// Calls `find` every `step` until it returns a device or `wait` has passed.
/// Used after a polling change, while the receiver resets.
pub fn reconnect(
    mut find: impl FnMut() -> Option<Box<dyn Backend>>,
    wait: std::time::Duration,
    step: std::time::Duration,
) -> Option<Box<dyn Backend>> {
    let deadline = std::time::Instant::now() + wait;
    loop {
        if let Some(dev) = find() {
            return Some(dev);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(step);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn reconnect_gives_up() {
        let start = Instant::now();
        let found = reconnect(|| None, Duration::from_millis(50), Duration::from_millis(10));
        assert!(found.is_none());
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(50) && took < Duration::from_millis(200), "{took:?}");
    }

    #[test]
    fn reconnect_returns_when_back() {
        let mut calls = 0;
        let found = reconnect(
            || {
                calls += 1;
                (calls == 3).then(|| Box::new(mock::MockMouse::default()) as Box<dyn Backend>)
            },
            Duration::from_secs(1),
            Duration::from_millis(1),
        );
        assert!(found.is_some());
        assert_eq!(calls, 3);
    }
}
