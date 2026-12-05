//! A simulated Nightsword so the whole app can be used before the real
//! protocol is known.

use std::{collections::BTreeMap, time::Instant};

use super::{Backend, Battery, Connection, DeviceError, DeviceInfo};
use crate::profiles::{Binding, Lighting, Performance};

pub struct MockMouse {
    started: Instant,
    polling: u32,
}

impl Default for MockMouse {
    fn default() -> Self {
        Self { started: Instant::now(), polling: 1000 }
    }
}

impl Backend for MockMouse {
    fn connection(&self) -> Connection {
        Connection::Simulated
    }

    fn info(&mut self, _ask_mouse: bool) -> DeviceInfo {
        // Drains slowly so the battery readout has something to show.
        let drained = (self.started.elapsed().as_secs() / 600) as u8;
        DeviceInfo {
            name: "Nightsword v2 (simulated)".into(),
            connection: Connection::Simulated,
            vid: super::CORSAIR_VID,
            pid: 0,
            firmware: None,
            firmware_tested: true,
            protocol_ready: true,
            battery: Some(Battery { percent: 86u8.saturating_sub(drained), charging: false }),
            polling_hz: Some(self.polling),
            asleep: false,
            factory_reset: false,
        }
    }

    fn apply_performance(&mut self, _: &Performance) -> Result<(), DeviceError> {
        Ok(())
    }

    fn apply_lighting(&mut self, _: &Lighting) -> Result<(), DeviceError> {
        Ok(())
    }

    fn polling(&mut self) -> Option<u32> {
        Some(self.polling)
    }

    fn set_polling(&mut self, hz: u32) -> Result<(), DeviceError> {
        self.polling = hz;
        Ok(())
    }

    fn apply_buttons(&mut self, _: &BTreeMap<String, Binding>) -> Result<(), DeviceError> {
        Ok(())
    }
}
