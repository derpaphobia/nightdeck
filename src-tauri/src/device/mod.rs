//! The mouse. `Backend` is what the rest of the app talks to; `corsair` is
//! the real device (protocol still being decoded), `mock` is a stand-in.

pub mod corsair;
pub mod lab;
pub mod mock;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::profiles::{Binding, Lighting, Performance};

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
    pub firmware: Option<String>,
    /// False until the protocol for this device has been decoded.
    pub protocol_ready: bool,
    pub battery: Option<Battery>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("this setting can't be sent to the mouse yet; it's saved and will apply once the protocol is decoded")]
    ProtocolPending,
    #[error("USB error: {0}")]
    Hid(#[from] hidapi::HidError),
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
    fn apply_performance(&mut self, p: &Performance) -> Result<(), DeviceError>;
    fn apply_lighting(&mut self, l: &Lighting) -> Result<(), DeviceError>;
    fn apply_buttons(&mut self, b: &BTreeMap<String, Binding>) -> Result<(), DeviceError>;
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
