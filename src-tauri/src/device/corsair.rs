//! The real Nightsword v2, over the SLIPSTREAM v2 receiver.
//!
//! The protocol is documented in docs/PROTOCOL.md. In short: 64-byte reports
//! on the receiver's vendor interface (usage page 0xFF42, usage 1), addressed
//! either to the receiver (target 0) or to the mouse behind it (target 1).
//! Settings live in small files on the mouse that are read, patched and
//! written back, exactly like Corsair Web Hub does.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hidapi::{HidApi, HidDevice};

use super::{Backend, Battery, Connection, DeviceError, DeviceInfo, CORSAIR_VID};
use crate::profiles::{Binding, DpiStage, Effect, Lighting, LiftOff, Performance, Profile};

pub const RECEIVER_PID: u16 = 0x2b1b;
pub const VENDOR_PAGE: u16 = 0xff42;
/// The interface that carries events, such as the Stream Deck button.
pub const EVENT_USAGE: u16 = 0x02;
const COMMAND_USAGE: u16 = 0x01;

const RECEIVER: u8 = 0x00;
const MOUSE: u8 = 0x01;

// Commands
const SESSION: u8 = 0x1b;
const SET: u8 = 0x01;
const GET: u8 = 0x02;
const CLOSE: u8 = 0x05;
const WRITE: u8 = 0x06;
const WRITE_MORE: u8 = 0x07;
const READ: u8 = 0x08;
const SIZE: u8 = 0x09;
const OPEN: u8 = 0x0d;

// Properties
const P_MODE: u8 = 0x03;
const P_BRIGHTNESS: u8 = 0x02;
const P_LIFT_OFF: u8 = 0x06;
const P_ANGLE_SNAP: u8 = 0x07;
const P_BATTERY: u8 = 0x0f;
const P_BATTERY_STATE: u8 = 0x10;
const P_PID: u8 = 0x12;
const P_DPI_STAGE: u8 = 0x4f;

const MODE_ONBOARD: u32 = 1;
const MODE_HOST: u32 = 2;

// Files
const F_PROFILE: u16 = 0x6d60;
const F_DPI: u16 = 0x6d62;
const F_LIGHT_INDEX: u16 = 0x6d63;
const F_LIGHT: u16 = 0x6d6e;

/// Web Hub's Low and High are 2 and 4 (capture 07). Medium is assumed to be 3.
fn lift_off_value(l: LiftOff) -> u32 {
    match l {
        LiftOff::Low => 2,
        LiftOff::Medium => 3,
        LiftOff::High => 4,
    }
}

#[derive(Debug, thiserror::Error)]
enum Proto {
    #[error("USB: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("the mouse didn't answer (is it switched on and in range?)")]
    Timeout,
    #[error("the mouse refused command {cmd:#04x} {arg:#04x} (status {status:#04x})")]
    Status { cmd: u8, arg: u8, status: u8 },
}

impl From<Proto> for DeviceError {
    fn from(e: Proto) -> Self {
        match e {
            Proto::Hid(h) => DeviceError::Hid(h),
            other => DeviceError::Protocol(other.to_string()),
        }
    }
}

pub struct Nightsword {
    dev: HidDevice,
    session: bool,
    /// What was last written, so unchanged settings aren't written again.
    last_dpi: Option<Vec<u8>>,
    last_light: Option<Vec<u8>>,
    last_props: BTreeMap<u8, u32>,
    battery: Option<(Instant, Option<Battery>)>,
}

impl Nightsword {
    pub fn find(api: &HidApi) -> Option<Self> {
        let info = api.device_list().find(|d| {
            d.vendor_id() == CORSAIR_VID
                && d.product_id() == RECEIVER_PID
                && d.usage_page() == VENDOR_PAGE
                && (d.usage() == COMMAND_USAGE || d.interface_number() == 1)
        })?;
        let dev = info.open_device(api).ok()?;
        let mut me = Self {
            dev,
            session: false,
            last_dpi: None,
            last_light: None,
            last_props: BTreeMap::new(),
            battery: None,
        };
        // Only claim the receiver if a Nightsword is paired to it.
        match me.get(MOUSE, P_PID) {
            Ok(pid) if pid == 0x2b1c => Some(me),
            Ok(_) => None,
            // The mouse may be asleep; the receiver is still ours.
            Err(_) => Some(me),
        }
    }

    // ---------- Transport ----------

    fn transact(&mut self, target: u8, cmd: u8, args: &[u8]) -> Result<[u8; 64], Proto> {
        if !self.session {
            self.open_session()?;
        }
        self.send(target, 0x01, cmd, args)
    }

    fn send(&mut self, target: u8, session: u8, cmd: u8, args: &[u8]) -> Result<[u8; 64], Proto> {
        let mut out = [0u8; 65]; // byte 0 is the (absent) report id
        out[1] = target;
        out[2] = 0x01;
        out[3] = session;
        out[4] = cmd;
        out[5..5 + args.len()].copy_from_slice(args);
        self.dev.write(&out)?;

        let deadline = Instant::now() + Duration::from_millis(800);
        let mut buf = [0u8; 64];
        while Instant::now() < deadline {
            let n = self.dev.read_timeout(&mut buf, 100)?;
            if n >= 5 && buf[0] == target && buf[3] == cmd {
                if buf[4] != 0 {
                    let arg = args.first().copied().unwrap_or(0);
                    return Err(Proto::Status { cmd, arg, status: buf[4] });
                }
                return Ok(buf);
            }
        }
        Err(Proto::Timeout)
    }

    /// Same order as Web Hub (capture 01): put the receiver in host mode,
    /// open the session, then host mode again inside the session. Without
    /// this the mouse refuses settings with status 0x03.
    fn open_session(&mut self) -> Result<(), Proto> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
            .unwrap_or(0x2c6754f4)
            .to_le_bytes();
        let host_mode = [P_MODE, 0x00, MODE_HOST as u8];
        self.send(RECEIVER, 0x00, SET, &host_mode)?;
        self.send(RECEIVER, 0x00, SESSION, &[0x01, nonce[0], nonce[1], nonce[2], nonce[3]])?;
        self.send(RECEIVER, 0x01, SET, &host_mode)?;
        self.session = true;
        Ok(())
    }

    fn set(&mut self, target: u8, prop: u8, value: u32) -> Result<(), Proto> {
        let v = value.to_le_bytes();
        self.transact(target, SET, &[prop, 0x00, v[0], v[1], v[2], v[3]])?;
        Ok(())
    }

    fn get(&mut self, target: u8, prop: u8) -> Result<u32, Proto> {
        let r = self.transact(target, GET, &[prop])?;
        Ok(u32::from_le_bytes([r[5], r[6], r[7], r[8]]))
    }

    fn read_file(&mut self, res: u16) -> Result<Vec<u8>, Proto> {
        let [lo, hi] = res.to_le_bytes();
        self.transact(MOUSE, OPEN, &[0x00, lo, hi])?;
        let result = (|| {
            let size = self.transact(MOUSE, SIZE, &[0x00])?;
            let len = u16::from_le_bytes([size[7], size[8]]) as usize;
            let mut data = Vec::with_capacity(len);
            while data.len() < len {
                let chunk = self.transact(MOUSE, READ, &[0x00])?;
                let take = (len - data.len()).min(59);
                data.extend_from_slice(&chunk[5..5 + take]);
            }
            Ok(data)
        })();
        let _ = self.transact(MOUSE, CLOSE, &[0x01, 0x00]);
        result
    }

    fn write_file(&mut self, res: u16, data: &[u8]) -> Result<(), Proto> {
        let [lo, hi] = res.to_le_bytes();
        self.transact(MOUSE, OPEN, &[0x00, lo, hi])?;
        let result = (|| {
            let len = (data.len() as u32).to_le_bytes();
            let first = data.len().min(55);
            let mut args = vec![0x00, len[0], len[1], len[2], len[3]];
            args.extend_from_slice(&data[..first]);
            self.transact(MOUSE, WRITE, &args)?;
            for chunk in data[first..].chunks(59) {
                let mut args = vec![0x00];
                args.extend_from_slice(chunk);
                self.transact(MOUSE, WRITE_MORE, &args)?;
            }
            Ok(())
        })();
        let _ = self.transact(MOUSE, CLOSE, &[0x01, 0x00]);
        result
    }

    /// Runs `f` with the mouse in host mode, and always hands control back
    /// to the mouse afterwards, like Web Hub does.
    fn with_host_mode<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Proto>) -> Result<T, Proto> {
        self.set(MOUSE, P_MODE, MODE_HOST)?;
        let result = f(self);
        let back = self.set(MOUSE, P_MODE, MODE_ONBOARD);
        let value = result?;
        back?;
        Ok(value)
    }

    /// Web Hub updates the profile's "last changed" time after every change.
    fn touch_profile(&mut self) -> Result<(), Proto> {
        let mut header = self.read_file(F_PROFILE)?;
        if header.len() >= 6 {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
            header[2..6].copy_from_slice(&now.to_le_bytes());
            self.write_file(F_PROFILE, &header)?;
        }
        Ok(())
    }

    fn set_if_changed(&mut self, prop: u8, value: u32) -> Result<(), Proto> {
        if self.last_props.get(&prop) != Some(&value) {
            self.set(MOUSE, prop, value)?;
            self.last_props.insert(prop, value);
        }
        Ok(())
    }

    fn read_battery(&mut self) -> Option<Battery> {
        let fresh = self.battery.as_ref().is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(30));
        if !fresh {
            let level = self.get(MOUSE, P_BATTERY).ok();
            let state = self.get(MOUSE, P_BATTERY_STATE).ok();
            let battery = level.map(|permille| Battery {
                percent: (permille / 10).min(100) as u8,
                // 2 is what it reports on battery; charging needs a capture to confirm.
                charging: matches!(state, Some(1)),
            });
            self.battery = Some((Instant::now(), battery));
        }
        self.battery.as_ref().and_then(|(_, b)| b.clone())
    }
}

// ---------- Settings files ----------

fn hex_to_bgr(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).unwrap_or(0);
    [(n & 0xff) as u8, ((n >> 8) & 0xff) as u8, ((n >> 16) & 0xff) as u8]
}

/// Patches the DPI file read from the mouse with the profile's stages,
/// keeping everything Nightdeck doesn't know about.
fn patch_dpi(mut file: Vec<u8>, p: &Performance) -> Vec<u8> {
    let mut i = 4;
    while i + 6 <= file.len() {
        let key = u16::from_le_bytes([file[i], file[i + 1]]);
        let val = &mut file[i + 2..i + 6];
        match key {
            0x1f => {
                let old = u32::from_le_bytes([val[0], val[1], val[2], val[3]]);
                let mut mask = old & !0x1f;
                for (n, s) in p.dpi_stages.iter().enumerate().take(5) {
                    if s.enabled {
                        mask |= 1 << n;
                    }
                }
                val.copy_from_slice(&mask.to_le_bytes());
            }
            0x18..=0x1c => {
                if let Some(s) = p.dpi_stages.get((key - 0x18) as usize) {
                    val.copy_from_slice(&s.dpi.to_le_bytes());
                }
            }
            0x1d => val.copy_from_slice(&p.sniper_dpi.to_le_bytes()),
            0x2f..=0x33 => {
                if let Some(s) = p.dpi_stages.get((key - 0x2f) as usize) {
                    let [b, g, r] = hex_to_bgr(&s.color);
                    val.copy_from_slice(&[b, g, r, 0]);
                }
            }
            _ => {}
        }
        i += 6;
    }
    file
}

fn bgr_to_hex(b: u8, g: u8, r: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The reverse of `patch_dpi`: fills in stages from the mouse's DPI file.
fn read_dpi(file: &[u8], p: &mut Performance) {
    let mut stages: Vec<DpiStage> = (0..5)
        .map(|n| p.dpi_stages.get(n).cloned().unwrap_or(DpiStage { dpi: 800, color: "#ffffff".into(), enabled: true }))
        .collect();
    let mut i = 4;
    while i + 6 <= file.len() {
        let key = u16::from_le_bytes([file[i], file[i + 1]]);
        let v = &file[i + 2..i + 6];
        let value = u32::from_le_bytes([v[0], v[1], v[2], v[3]]);
        match key {
            0x1f => {
                for (n, s) in stages.iter_mut().enumerate() {
                    s.enabled = value & (1 << n) != 0;
                }
            }
            0x18..=0x1c => stages[(key - 0x18) as usize].dpi = value,
            0x1d => p.sniper_dpi = value,
            0x2f..=0x33 => stages[(key - 0x2f) as usize].color = bgr_to_hex(v[0], v[1], v[2]),
            _ => {}
        }
        i += 6;
    }
    p.dpi_stages = stages;
}

fn read_light(file: &[u8], l: &mut Lighting) {
    if file.len() < 2 {
        return;
    }
    let effect = match u16::from_le_bytes([file[0], file[1]]) {
        0x207e => Effect::Static,
        0xa402 => Effect::Rainbow,
        0xa5fa => Effect::ColorShift,
        0xad4f => Effect::ColorPulse,
        0x0022 => Effect::Watercolor,
        0x0065 => Effect::Horizon,
        _ => return, // an effect Nightdeck doesn't know; leave the profile alone
    };
    l.effect = effect;
    if matches!(effect, Effect::Static | Effect::Watercolor) && file.len() >= 11 && file[6] == 1 {
        l.color = bgr_to_hex(file[8], file[9], file[10]);
    }
}

const ZONES: [u8; 4] = [0x03, 0x00, 0x01, 0x02];

fn light_file(l: &Lighting) -> Vec<u8> {
    let [b, g, r] = hex_to_bgr(&l.color);
    let mut f = match l.effect {
        Effect::Static | Effect::Off => vec![0x7e, 0x20, 0x01, 0x00, 0x00, 0x00, 0x01, 0xff, b, g, r],
        Effect::Rainbow => vec![0x02, 0xa4, 0x02, 0x03, 0x00, 0x00, 0x00],
        Effect::ColorShift => vec![0xfa, 0xa5, 0x02, 0x03, 0x00, 0x00, 0x00],
        Effect::ColorPulse => vec![0x4f, 0xad, 0x02, 0x03, 0x00, 0x00, 0x00],
        Effect::Watercolor => vec![0x22, 0x00, 0x03, 0x03, 0x00, 0x00, 0x01, 0xff, b, g, r],
        Effect::Horizon => vec![0x65, 0x00, 0x02, 0x04, 0x04, 0x00, 0x00],
    };
    f.extend_from_slice(&ZONES);
    f
}

impl Backend for Nightsword {
    fn connection(&self) -> Connection {
        Connection::Receiver
    }

    fn info(&mut self) -> DeviceInfo {
        DeviceInfo {
            name: "Nightsword v2".into(),
            connection: Connection::Receiver,
            vid: CORSAIR_VID,
            pid: RECEIVER_PID,
            firmware: None,
            protocol_ready: true,
            battery: self.read_battery(),
        }
    }

    fn apply_performance(&mut self, p: &Performance) -> Result<(), DeviceError> {
        self.with_host_mode(|me| {
            let current = me.read_file(F_DPI)?;
            let wanted = patch_dpi(current.clone(), p);
            let mut wrote = false;
            if wanted != current && me.last_dpi.as_ref() != Some(&wanted) {
                me.write_file(F_DPI, &wanted)?;
                wrote = true;
            }
            me.last_dpi = Some(wanted);
            me.set_if_changed(P_DPI_STAGE, p.active_stage.min(4) as u32)?;
            me.set_if_changed(P_ANGLE_SNAP, p.angle_snap as u32)?;
            me.set_if_changed(P_LIFT_OFF, lift_off_value(p.lift_off))?;
            if wrote {
                me.touch_profile()?;
            }
            Ok(())
        })?;
        // Polling rate: the set command still needs a capture (see PROTOCOL.md).
        // Report "pending" only if it differs from what the receiver has.
        let polling_index = |hz: u32| match hz {
            125 => 1,
            250 => 2,
            500 => 3,
            1000 => 4,
            2000 => 5,
            4000 => 6,
            _ => 7,
        };
        match self.get(RECEIVER, 0x01) {
            Ok(v) if v == polling_index(p.polling_hz) => Ok(()),
            _ => Err(DeviceError::PartlyPending("polling rate".into())),
        }
    }

    fn apply_lighting(&mut self, l: &Lighting) -> Result<(), DeviceError> {
        self.with_host_mode(|me| {
            let file = light_file(l);
            if me.last_light.as_ref() != Some(&file) {
                me.write_file(F_LIGHT, &file)?;
                me.write_file(F_LIGHT_INDEX, &[0x69, 0x6c, 0x01, 0x00, 0x08, 0x00, 0x6e, 0x6d])?;
                me.last_light = Some(file);
                me.touch_profile()?;
            }
            let brightness = if l.effect == Effect::Off { 0 } else { l.brightness.min(100) as u32 * 10 };
            me.set_if_changed(P_BRIGHTNESS, brightness)?;
            Ok(())
        })?;
        Ok(())
    }

    fn import(&mut self, p: &mut Profile) -> bool {
        let Ok(dpi) = self.read_file(F_DPI) else { return false };
        read_dpi(&dpi, &mut p.performance);
        if let Ok(stage) = self.get(MOUSE, P_DPI_STAGE) {
            p.performance.active_stage = (stage as usize).min(p.performance.dpi_stages.len().saturating_sub(1));
        }
        if let Ok(v) = self.get(MOUSE, P_LIFT_OFF) {
            p.performance.lift_off = match v {
                0..=2 => LiftOff::Low,
                3 => LiftOff::Medium,
                _ => LiftOff::High,
            };
        }
        if let Ok(snap) = self.get(MOUSE, P_ANGLE_SNAP) {
            p.performance.angle_snap = snap != 0;
        }
        if let Ok(light) = self.read_file(F_LIGHT) {
            read_light(&light, &mut p.lighting);
        }
        if let Ok(b) = self.get(MOUSE, P_BRIGHTNESS) {
            p.lighting.brightness = (b / 10).min(100) as u8;
        }
        // Remember what's on the mouse so the first save doesn't rewrite it.
        self.last_dpi = Some(dpi);
        self.last_light = self.read_file(F_LIGHT).ok();
        true
    }

    fn apply_buttons(&mut self, b: &BTreeMap<String, Binding>) -> Result<(), DeviceError> {
        // Onboard remaps aren't decoded yet. The Stream Deck button is handled
        // in software, so it only counts as pending if something else changed.
        let only_deck = b.iter().all(|(k, v)| k == "streamDeck" || matches!(v, Binding::Default));
        if only_deck {
            Ok(())
        } else {
            Err(DeviceError::ProtocolPending)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::Performance;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    // The DPI file as read from the mouse in capture 01.
    const FACTORY: &str = "3d d4 0e 00 1f 00 1f 00 00 80 18 00 90 01 00 00 19 00 20 03 00 00 1a 00 b0 04 00 00 1b 00 40 06 00 00 1c 00 80 0c 00 00 1d 00 c8 00 00 00 2f 00 00 00 ff 00 30 00 00 7f ff 00 31 00 00 ff ff 00 32 00 00 ff 00 00 33 00 ff 00 00 00 34 00 80 00 80 00 49 00 ff ff ff 00";

    #[test]
    fn factory_profile_round_trips() {
        // Nightdeck's defaults are the factory settings, so patching changes nothing.
        let file = hex(FACTORY);
        assert_eq!(patch_dpi(file.clone(), &Performance::default()), file);
    }

    #[test]
    fn matches_web_hub_stage1_800() {
        // Capture 02: stage 1 set to 800.
        let mut p = Performance::default();
        p.dpi_stages[0].dpi = 800;
        let out = patch_dpi(hex(FACTORY), &p);
        assert_eq!(&out[10..16], &hex("18 00 20 03 00 00")[..]);
    }

    #[test]
    fn matches_web_hub_stage2_disabled() {
        // Capture 05: stage 2 disabled gives mask 0x8000001d.
        let mut p = Performance::default();
        p.dpi_stages[1].enabled = false;
        let out = patch_dpi(hex(FACTORY), &p);
        assert_eq!(&out[4..10], &hex("1f 00 1d 00 00 80")[..]);
    }

    #[test]
    fn matches_web_hub_stage1_green() {
        // Capture 04: stage 1 colour set to green.
        let mut p = Performance::default();
        p.dpi_stages[0].color = "#00ff00".into();
        let out = patch_dpi(hex(FACTORY), &p);
        assert_eq!(&out[46..52], &hex("2f 00 00 ff 00 00")[..]);
    }

    #[test]
    fn reads_factory_stages() {
        let mut p = Performance::default();
        p.dpi_stages.truncate(2);
        read_dpi(&hex(FACTORY), &mut p);
        let dpis: Vec<u32> = p.dpi_stages.iter().map(|s| s.dpi).collect();
        assert_eq!(dpis, vec![400, 800, 1200, 1600, 3200]);
        assert_eq!(p.dpi_stages[0].color, "#ff0000");
        assert_eq!(p.dpi_stages[1].color, "#ff7f00");
        assert_eq!(p.sniper_dpi, 200);
    }

    #[test]
    fn reads_static_light() {
        let mut l = Lighting::default();
        read_light(&hex("7e 20 01 00 00 00 01 ff fc 00 00 03 00 01 02"), &mut l);
        assert_eq!(l.effect, Effect::Static);
        assert_eq!(l.color, "#0000fc");
    }

    #[test]
    fn static_red_matches_web_hub() {
        // Capture 08/10: static red (Web Hub's picker gives 0xfc).
        let l = Lighting { effect: Effect::Static, color: "#fc0000".into(), ..Lighting::default() };
        assert_eq!(light_file(&l), hex("7e 20 01 00 00 00 01 ff 00 00 fc 03 00 01 02"));
    }
}
