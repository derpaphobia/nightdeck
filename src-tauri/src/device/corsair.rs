//! The real Nightsword v2.
//!
//! Detection works today. Sending settings waits on the USB captures described
//! in docs/CAPTURE_GUIDE.md. When they're in, the `apply_*` functions below get
//! filled in with the real command bytes; nothing else in the app has to change.

use std::collections::BTreeMap;

use hidapi::{DeviceInfo as HidInfo, HidApi, HidDevice};

use super::{Backend, Connection, DeviceError, DeviceInfo, CORSAIR_VID};
use crate::profiles::{Binding, Lighting, Performance};

/// Product IDs, filled in from the captures (receiver, cable, Bluetooth).
/// Until then, any Corsair device whose name contains "NIGHTSWORD" is accepted.
const KNOWN_PIDS: &[(u16, Connection)] = &[];

/// Corsair's newer devices put their settings protocol on a vendor-defined
/// HID interface. 0xFF42 is what related models use; the captures will confirm.
const VENDOR_USAGE_PAGES: &[u16] = &[0xff42, 0xff1b, 0xffc2];

pub struct Nightsword {
    name: String,
    pid: u16,
    connection: Connection,
    /// The vendor interface, used for settings once the protocol is known.
    #[allow(dead_code)]
    control: Option<HidDevice>,
}

impl Nightsword {
    pub fn find(api: &HidApi) -> Option<Self> {
        let candidates: Vec<&HidInfo> = api
            .device_list()
            .filter(|d| d.vendor_id() == CORSAIR_VID)
            .filter(|d| {
                KNOWN_PIDS.iter().any(|(pid, _)| *pid == d.product_id())
                    || d
                        .product_string()
                        .is_some_and(|s| s.to_ascii_uppercase().contains("NIGHTSWORD"))
            })
            .collect();

        let first = candidates.first()?;
        let pid = first.product_id();
        let name = first.product_string().unwrap_or("Nightsword v2").to_string();
        let connection = KNOWN_PIDS
            .iter()
            .find(|(p, _)| *p == pid)
            .map(|(_, c)| *c)
            .unwrap_or_else(|| guess_connection(&name));

        let control = candidates
            .iter()
            .find(|d| VENDOR_USAGE_PAGES.contains(&d.usage_page()))
            .and_then(|d| d.open_device(api).ok());

        Some(Self { name, pid, connection, control })
    }
}

fn guess_connection(product: &str) -> Connection {
    let p = product.to_ascii_uppercase();
    if p.contains("RECEIVER") || p.contains("DONGLE") || p.contains("SLIPSTREAM") {
        Connection::Receiver
    } else {
        Connection::Cable
    }
}

impl Backend for Nightsword {
    fn info(&mut self) -> DeviceInfo {
        DeviceInfo {
            name: self.name.clone(),
            connection: self.connection,
            vid: CORSAIR_VID,
            pid: self.pid,
            firmware: None,      // TODO(protocol): read firmware version
            protocol_ready: false,
            battery: None,       // TODO(protocol): read battery level
        }
    }

    fn apply_performance(&mut self, _p: &Performance) -> Result<(), DeviceError> {
        // TODO(protocol): DPI stages, active stage, polling rate, lift-off, angle snap.
        // Note: a polling-rate change makes the receiver reconnect (new USB
        // enumeration), so send it last and reopen the device afterwards.
        Err(DeviceError::ProtocolPending)
    }

    fn apply_lighting(&mut self, _l: &Lighting) -> Result<(), DeviceError> {
        // TODO(protocol): hardware effect, colours, brightness.
        Err(DeviceError::ProtocolPending)
    }

    fn apply_buttons(&mut self, _b: &BTreeMap<String, Binding>) -> Result<(), DeviceError> {
        // TODO(protocol): onboard remaps. Software bindings (actions, deck)
        // will be handled by the app listening to the vendor interface.
        Err(DeviceError::ProtocolPending)
    }
}
