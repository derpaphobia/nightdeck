//! The real Nightsword v2, over the SLIPSTREAM v2 receiver.
//!
//! The protocol is documented in docs/PROTOCOL.md. In short: 64-byte reports
//! on the receiver's vendor interface (usage page 0xFF42, usage 1), addressed
//! either to the receiver (target 0) or to the mouse behind it (target 1).
//! Settings live in small files on the mouse that are read, patched and
//! written back, exactly like Corsair Web Hub does.

mod buttons;
pub use buttons::stream_deck_on_mouse;
pub mod codec;
#[cfg(test)]
mod fake;
mod files;
mod hid_keys;
pub mod transport;

use std::{
    collections::BTreeMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hidapi::HidApi;

use super::{Backend, Battery, Connection, DeviceError, DeviceInfo, CORSAIR_VID};
use crate::profiles::{Binding, Effect, Lighting, LiftOff, Performance, Profile};
use codec::{light_file, patch_dpi, polling_hz, polling_value, read_dpi, read_light, touch_header};
use files::ProfileTree;
use transport::{Link, Proto, Transport, MOUSE, RECEIVER};

pub const RECEIVER_PID: u16 = 0x2b1b;
/// The mouse itself: on its cable, and what the receiver reports for it.
pub const MOUSE_PID: u16 = 0x2b1c;
const MOUSE_PID_U32: u32 = MOUSE_PID as u32;
pub const VENDOR_PAGE: u16 = 0xff42;
/// The interface that carries events, such as the Stream Deck button.
pub const EVENT_USAGE: u16 = 0x02;
const COMMAND_USAGE: u16 = 0x01;

// Commands
const SET: u8 = 0x01;
const GET: u8 = 0x02;

// Properties
const P_MODE: u8 = 0x03;
const P_BRIGHTNESS: u8 = 0x02;
/// Web Hub's "Power saving mode": lights off and the shorter sleep time, 0/1
/// (captures 22 and 25).
const P_POWER_SAVING: u8 = 0x0b;
const P_LIFT_OFF: u8 = 0x06;
const P_ANGLE_SNAP: u8 = 0x07;
/// Sleep Time on/off and its time in ms (capture 24).
const P_SLEEP: u8 = 0x0d;
const P_SLEEP_MS: u8 = 0x0e;
/// Sleep time in ms while power saving mode is on (capture 22, 25).
const P_POWER_SAVING_SLEEP_MS: u8 = 0x37;
/// Web Hub's "Motion sense power saving" (capture 25).
const P_MOTION_SENSE: u8 = 0xd7;

/// Web Hub's box takes whole minutes.
fn minutes_ms(m: u32) -> u32 {
    m.clamp(1, 120) * 60_000
}
const P_BATTERY: u8 = 0x0f;
const P_BATTERY_STATE: u8 = 0x10;
const P_PID: u8 = 0x12;
/// Firmware version: `00 [major] [minor] [patch]` through the receiver
/// (capture 01: `00 08 01 21` = 8.1.33 on the mouse, 8.1.35 on the
/// receiver), `[major] [minor] [patch] 00` on the cable (2026-12-05:
/// `08 04 2e 00` = 8.4.46).
const P_FIRMWARE: u8 = 0x13;

/// Firmware versions Nightdeck has been used with. Others get a notice.
pub const TESTED_FIRMWARE: [&str; 2] = ["8.1.33", "8.4.46"];

/// `get(P_FIRMWARE)` as a version string.
fn firmware_version(value: u32) -> String {
    let [major, minor, patch] = match value.to_le_bytes() {
        [0, major, minor, patch] => [major, minor, patch],
        [major, minor, patch, _] => [major, minor, patch],
    };
    format!("{major}.{minor}.{patch}")
}
const P_DPI_STAGE: u8 = 0x4f;
/// On the receiver (target 0).
const P_POLLING: u8 = 0x01;
/// On the receiver: is the mouse there? 2 = yes, 0 = asleep or off (capture
/// 20; it also comes as an event on interface 2).
const P_MOUSE_STATE: u8 = 0x36;

const MODE_ONBOARD: u32 = 1;
const MODE_HOST: u32 = 2;


/// Brightness prop value: 0–1000, 0 when lighting is off.
fn brightness_value(l: &Lighting) -> u32 {
    if l.effect == Effect::Off {
        0
    } else {
        l.brightness.min(100) as u32 * 10
    }
}

/// Web Hub's Low and High are 2 and 4 (capture 07). Medium is assumed to be 3.
fn lift_off_value(l: LiftOff) -> u32 {
    match l {
        LiftOff::Low => 2,
        LiftOff::Medium => 3,
        LiftOff::High => 4,
    }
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
    link: Link<Box<dyn Transport>>,
    /// What was last written, so unchanged settings aren't written again.
    last_dpi: Option<Vec<u8>>,
    last_light: Option<Vec<u8>>,
    last_props: BTreeMap<u8, u32>,
    battery: Option<(Instant, Option<Battery>)>,
    /// The mouse's firmware version, read once per connection.
    firmware: Option<String>,
    /// The active onboard profile's files. Kept between changes and read
    /// again when the mouse's active onboard profile changes.
    tree: Option<ProfileTree>,
    /// Files as last read or written (the header, the button files).
    known: files::Known,
    /// The bindings last sent (as JSON), so unchanged buttons aren't sent again.
    last_buttons: Option<String>,
    /// The last look at the profile list found it empty: the mouse reset
    /// itself to factory settings (docs/PROTOCOL.md).
    factory_reset: bool,
}
impl Nightsword {
    /// The mouse on its cable if it's plugged in (it then talks over the
    /// cable, not the receiver), otherwise the receiver.
    pub fn find(api: &HidApi) -> Option<Self> {
        Self::find_wired(api).or_else(|| Self::find_receiver(api))
    }

    fn command_interface(api: &HidApi, pid: u16) -> Option<hidapi::HidDevice> {
        api.device_list()
            .find(|d| {
                d.vendor_id() == CORSAIR_VID
                    && d.product_id() == pid
                    && d.usage_page() == VENDOR_PAGE
                    && (d.usage() == COMMAND_USAGE || d.interface_number() == 1)
            })?
            .open_device(api)
            .ok()
    }

    fn find_wired(api: &HidApi) -> Option<Self> {
        let dev = Self::command_interface(api, MOUSE_PID)?;
        let mut me = Self::with_link(Link::wired(Box::new(dev)));
        match me.get(MOUSE, P_PID) {
            Ok(MOUSE_PID_U32) => Some(me),
            _ => None,
        }
    }

    fn find_receiver(api: &HidApi) -> Option<Self> {
        let dev = Self::command_interface(api, RECEIVER_PID)?;
        let mut me = Self::with_transport(Box::new(dev));
        // Only claim the receiver if a Nightsword is paired to it.
        match me.get(MOUSE, P_PID) {
            Ok(MOUSE_PID_U32) => Some(me),
            Ok(_) => None,
            // The mouse may be asleep; the receiver is still ours.
            Err(_) => Some(me),
        }
    }

    fn with_transport(t: Box<dyn Transport>) -> Self {
        Self::with_link(Link::new(t))
    }

    fn with_link(link: Link<Box<dyn Transport>>) -> Self {
        Self {
            link,
            last_dpi: None,
            last_light: None,
            last_props: BTreeMap::new(),
            battery: None,
            firmware: None,
            tree: None,
            known: files::Known::default(),
            last_buttons: None,
            factory_reset: false,
        }
    }

    // ---------- Transport ----------

    fn transact(&mut self, target: u8, cmd: u8, args: &[u8]) -> Result<Vec<u8>, Proto> {
        self.link.call(target, cmd, args)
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
        files::read_file(&mut self.link, res)
    }

    fn write_file(&mut self, res: u16, data: &[u8]) -> Result<(), Proto> {
        files::write_file(&mut self.link, res, data)
    }

    /// Finds the active onboard profile's files. If the mouse switched
    /// profiles since last time, what was cached belongs to the other one.
    fn refresh_tree(&mut self) -> Result<ProfileTree, Proto> {
        let tree = ProfileTree::resolve(&mut self.link);
        self.factory_reset = matches!(tree, Err(Proto::NoProfileList));
        let tree = tree?;
        if self.tree.as_ref() != Some(&tree) {
            self.forget();
            self.tree = Some(tree.clone());
        }
        Ok(tree)
    }

    /// Drops everything remembered about the mouse's files.
    fn forget(&mut self) {
        self.tree = None;
        self.known.clear();
        self.last_dpi = None;
        self.last_light = None;
        self.last_props.clear();
        self.last_buttons = None;
    }

    /// While the mouse is in host mode its lights are white, so changes keep
    /// host mode short: what Nightdeck already read is kept, and the files
    /// are only read again when the active onboard profile changed (the
    /// profile button) or can't be checked. Asked outside host mode.
    fn check_slot(&mut self) {
        let Some(cached) = self.tree.as_ref().map(|t| t.slot) else { return };
        match self.get(MOUSE, files::P_ACTIVE_PROFILE) {
            Ok(slot) if slot == cached => {}
            _ => self.forget(),
        }
    }

    /// The cached files, or read them (in host mode).
    fn tree_in(&mut self) -> Result<ProfileTree, Proto> {
        match &self.tree {
            Some(t) => Ok(t.clone()),
            None => self.refresh_tree(),
        }
    }

    /// Whether `p` would change anything on the mouse. True when unsure.
    fn performance_differs(&self, p: &Performance) -> bool {
        let Some(dpi) = &self.last_dpi else { return true };
        patch_dpi(dpi.clone(), p) != *dpi
            || [
                (P_DPI_STAGE, p.active_stage.min(4) as u32),
                (P_ANGLE_SNAP, p.angle_snap as u32),
                (P_LIFT_OFF, lift_off_value(p.lift_off)),
                (P_SLEEP, p.sleep_after.is_some() as u32),
            ]
            .iter()
            .any(|(prop, v)| self.last_props.get(prop) != Some(v))
    }

    fn lighting_differs(&self, l: &Lighting) -> bool {
        let has_effect = self.tree.as_ref().is_some_and(|t| t.light_effect.is_some());
        !has_effect
            || self.last_light.as_ref() != Some(&light_file(l))
            || self.last_props.get(&P_BRIGHTNESS) != Some(&brightness_value(l))
            || self.last_props.get(&P_POWER_SAVING) != Some(&(l.off_on_battery as u32))
            || self.last_props.get(&P_POWER_SAVING_SLEEP_MS) != Some(&minutes_ms(l.power_saving_sleep))
            || self.last_props.get(&P_MOTION_SENSE) != Some(&(l.motion_sense as u32))
    }

    fn buttons_differ(&self, b: &BTreeMap<String, Binding>) -> bool {
        self.last_buttons.is_none() || self.last_buttons != serde_json::to_string(b).ok()
    }

    /// Sends the parts given, in one host-mode session, and only the ones
    /// that would change something; with nothing to send it doesn't enter
    /// host mode at all.
    fn apply_parts(
        &mut self,
        perf: Option<&Performance>,
        light: Option<&Lighting>,
        buttons: Option<&BTreeMap<String, Binding>>,
    ) -> [Result<(), DeviceError>; 3] {
        if !self.mouse_present() {
            // Saved in Nightdeck; sent when the mouse wakes (lib.rs, device watcher).
            return [Err(DeviceError::ProtocolPending), Err(DeviceError::ProtocolPending), Err(DeviceError::ProtocolPending)];
        }
        self.check_slot();
        let perf = perf.filter(|p| self.performance_differs(p));
        let light = light.filter(|l| self.lighting_differs(l));
        let buttons = buttons.filter(|b| self.buttons_differ(b));
        let mut parts = [Ok(()), Ok(()), Ok(())];
        if perf.is_none() && light.is_none() && buttons.is_none() {
            return parts;
        }
        let (started, before, cached) = (Instant::now(), self.link.sent(), self.tree.is_some());
        let session = self.with_host_mode(|me| {
            let tree = me.tree_in()?;
            if let Some(p) = perf {
                parts[0] = me.performance_in(&tree, p).map_err(DeviceError::from);
            }
            if let Some(l) = light {
                parts[1] = me.lighting_in(tree.clone(), l).map_err(DeviceError::from);
            }
            if let Some(b) = buttons {
                let sent = me.buttons_in(&tree, b);
                if matches!(&sent, Ok(problems) if problems.is_empty()) {
                    me.last_buttons = serde_json::to_string(b).ok();
                } else {
                    me.last_buttons = None;
                }
                parts[2] = buttons_result(sent);
            }
            Ok(())
        });
        let after = self.link.sent();
        let what: Vec<&str> = [(perf.is_some(), "performance"), (light.is_some(), "lighting"), (buttons.is_some(), "buttons")]
            .into_iter()
            .filter_map(|(sent, name)| sent.then_some(name))
            .collect();
        crate::log::nlog!(
            "save: {} in {} ms of host mode, {} commands, {} reads{}",
            what.join(" + "),
            started.elapsed().as_millis(),
            after.0 - before.0,
            after.1 - before.1,
            if cached { "" } else { " (files read first)" }
        );
        if let Err(e) = session {
            // Couldn't start (or end) the session: report it on every part
            // that didn't fail by itself, and read everything next time.
            self.forget();
            let message = DeviceError::from(e).to_string();
            for part in parts.iter_mut().filter(|r| r.is_ok()) {
                *part = Err(DeviceError::Protocol(message.clone()));
            }
        }
        parts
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

    /// DPI stages, lift-off and angle snap. Runs in host mode.
    fn performance_in(&mut self, tree: &ProfileTree, p: &Performance) -> Result<(), Proto> {
        let current = match self.last_dpi.clone() {
            Some(dpi) => dpi,
            None => self.read_file(tree.header.dpi)?,
        };
        let wanted = patch_dpi(current.clone(), p);
        let mut wrote = false;
        if wanted != current && self.last_dpi.as_ref() != Some(&wanted) {
            self.write_file(tree.header.dpi, &wanted)?;
            wrote = true;
        }
        self.last_dpi = Some(wanted);
        self.set_if_changed(P_DPI_STAGE, p.active_stage.min(4) as u32)?;
        self.set_if_changed(P_ANGLE_SNAP, p.angle_snap as u32)?;
        self.set_if_changed(P_LIFT_OFF, lift_off_value(p.lift_off))?;
        // Web Hub's order: the switch, then the time (capture 24).
        self.set_if_changed(P_SLEEP, p.sleep_after.is_some() as u32)?;
        if let Some(m) = p.sleep_after {
            self.set_if_changed(P_SLEEP_MS, minutes_ms(m))?;
        }
        if wrote {
            self.touch_profile(tree)?;
        }
        Ok(())
    }

    /// The lighting effect and brightness. Runs in host mode.
    fn lighting_in(&mut self, tree: ProfileTree, l: &Lighting) -> Result<(), Proto> {
        let file = light_file(l);
        match tree.light_effect {
            Some(effect) => {
                if self.last_light.is_none() {
                    self.last_light = self.read_file(effect).ok();
                }
                if self.last_light.as_ref() != Some(&file) {
                    self.write_file(effect, &file)?;
                    self.last_light = Some(file);
                    self.touch_profile(&tree)?;
                }
            }
            // A profile Web Hub made has no effect file yet: add one and
            // point the lighting index at it, like profile 0's.
            None => {
                let list = self.read_file(files::F_PROFILE_LIST)?;
                let effect = codec::free_resource_id(&files::used_ids(&mut self.link, &list)?);
                self.write_file(effect, &file)?;
                let index = self.read_file(tree.header.light_index)?;
                self.write_file(tree.header.light_index, &codec::light_index_with(&index, effect))?;
                self.touch_profile(&tree)?;
                self.last_light = Some(file);
                self.tree = Some(ProfileTree { light_effect: Some(effect), ..tree });
            }
        }
        self.set_if_changed(P_BRIGHTNESS, brightness_value(l))?;
        self.set_if_changed(P_POWER_SAVING, l.off_on_battery as u32)?;
        self.set_if_changed(P_POWER_SAVING_SLEEP_MS, minutes_ms(l.power_saving_sleep))?;
        self.set_if_changed(P_MOTION_SENSE, l.motion_sense as u32)?;
        Ok(())
    }

    /// Button remaps. Runs in host mode. Returns what couldn't be sent.
    fn buttons_in(&mut self, tree: &ProfileTree, b: &BTreeMap<String, Binding>) -> Result<Vec<String>, Proto> {
        buttons::apply(&mut self.link, &mut self.known, tree, b)
    }

    /// Web Hub updates the profile's "last changed" time after every change.
    fn touch_profile(&mut self, tree: &ProfileTree) -> Result<(), Proto> {
        let mut header = self.known.read(&mut self.link, tree.header_id)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        touch_header(&mut header, now);
        self.known.write(&mut self.link, tree.header_id, &header)
    }

    /// `import` without the host-mode wrapper.
    fn import_settings(&mut self, p: &mut Profile) -> bool {
        let Ok(tree) = self.refresh_tree() else { return false };
        let Ok(dpi) = self.read_file(tree.header.dpi) else { return false };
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
        let light = tree.light_effect.and_then(|e| self.read_file(e).ok());
        if let Some(light) = &light {
            read_light(light, &mut p.lighting);
        }
        if let Ok(b) = self.get(MOUSE, P_BRIGHTNESS) {
            p.lighting.brightness = (b / 10).min(100) as u8;
        }
        if let Ok(v) = self.get(MOUSE, P_POWER_SAVING) {
            p.lighting.off_on_battery = v != 0;
        }
        if let Ok(ms) = self.get(MOUSE, P_POWER_SAVING_SLEEP_MS) {
            p.lighting.power_saving_sleep = (ms / 60_000).max(1);
        }
        if let Ok(v) = self.get(MOUSE, P_MOTION_SENSE) {
            p.lighting.motion_sense = v != 0;
        }
        if let (Ok(on), Ok(ms)) = (self.get(MOUSE, P_SLEEP), self.get(MOUSE, P_SLEEP_MS)) {
            p.performance.sleep_after = (on != 0).then_some((ms / 60_000).max(1));
        }
        // Remember what's on the mouse so the first save doesn't rewrite it.
        self.last_dpi = Some(dpi);
        self.last_light = light;
        // Bindings are best effort: settings above are already copied.
        let _ = buttons::import(&mut self.link, &tree, p);
        true
    }

    fn set_if_changed(&mut self, prop: u8, value: u32) -> Result<(), Proto> {
        if self.last_props.get(&prop) != Some(&value) {
            self.set(MOUSE, prop, value)?;
            self.last_props.insert(prop, value);
        }
        Ok(())
    }

    /// Asked once; a sleeping mouse is asked again next time.
    fn firmware(&mut self) -> Option<String> {
        if self.firmware.is_none() {
            self.firmware = self.get(MOUSE, P_FIRMWARE).ok().map(firmware_version);
        }
        self.firmware.clone()
    }

    fn read_battery(&mut self) -> Option<Battery> {
        let fresh = self.battery.as_ref().is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(30));
        if !fresh {
            let level = self.get(MOUSE, P_BATTERY).ok();
            let state = self.get(MOUSE, P_BATTERY_STATE).ok();
            let battery = level.map(|permille| Battery {
                percent: (permille / 10).min(100) as u8,
                // 2 is what it reports on battery; charging needs a capture
                // to confirm. On the cable it reported 3 at 100 %.
                charging: matches!(state, Some(1)) || self.link.is_wired(),
            });
            self.battery = Some((Instant::now(), battery));
        }
        self.battery.as_ref().and_then(|(_, b)| b.clone())
    }
}


impl Backend for Nightsword {
    fn connection(&self) -> Connection {
        if self.link.is_wired() {
            Connection::Cable
        } else {
            Connection::Receiver
        }
    }

    fn info(&mut self, ask_mouse: bool) -> DeviceInfo {
        let wired = self.link.is_wired();
        let present = self.mouse_present();
        let battery = match (present, ask_mouse) {
            (false, _) => None,
            (true, true) => self.read_battery(),
            // Quiet: the last reading, however old.
            (true, false) => self.battery.as_ref().and_then(|(_, b)| b.clone()),
        };
        DeviceInfo {
            name: "Nightsword v2".into(),
            connection: self.connection(),
            vid: CORSAIR_VID,
            pid: if wired { MOUSE_PID } else { RECEIVER_PID },
            firmware: if present && ask_mouse { self.firmware() } else { self.firmware.clone() },
            firmware_tested: self.firmware.as_ref().is_none_or(|f| TESTED_FIRMWARE.contains(&f.as_str())),
            protocol_ready: true,
            battery,
            polling_hz: self.polling(),
            asleep: !present,
            factory_reset: self.factory_reset,
        }
    }

    fn apply_performance(&mut self, p: &Performance) -> Result<(), DeviceError> {
        let [r, _, _] = self.apply_parts(Some(p), None, None);
        r
    }

    fn apply_lighting(&mut self, l: &Lighting) -> Result<(), DeviceError> {
        let [_, r, _] = self.apply_parts(None, Some(l), None);
        r
    }

    /// One host-mode session and one look-up of the profile's files for
    /// everything, instead of one each: switching profiles is quicker.
    fn apply_profile(&mut self, p: &Profile) -> [Result<(), DeviceError>; 3] {
        self.apply_parts(Some(&p.performance), Some(&p.lighting), Some(&p.buttons))
    }

    /// Files read as empty unless the mouse is in host mode.
    fn import(&mut self, p: &mut Profile) -> bool {
        self.with_host_mode(|me| Ok(me.import_settings(p))).unwrap_or(false)
    }

    fn release(&mut self) {
        let _ = self.set(MOUSE, P_MODE, MODE_ONBOARD);
        let _ = self.set(RECEIVER, P_MODE, MODE_ONBOARD);
    }

    fn backup(&mut self) -> Result<BTreeMap<u16, Vec<u8>>, DeviceError> {
        Ok(self.with_host_mode(|me| {
            let list = me.read_file(files::F_PROFILE_LIST)?;
            // A copy of a reset mouse can't be restored, and would only
            // push the good backups down the list.
            me.factory_reset = list.is_empty();
            if list.is_empty() {
                return Err(Proto::NoProfileList);
            }
            let ids = files::used_ids(&mut me.link, &list)?;
            ids.into_iter().map(|id| Ok((id, me.read_file(id)?))).collect()
        })?)
    }

    /// Content files first, then the profile list, then the headers, so the
    /// mouse never points at a file that isn't back yet. Files that already
    /// match aren't written (every write goes to flash).
    fn restore(&mut self, backup: &BTreeMap<u16, Vec<u8>>) -> Result<usize, DeviceError> {
        let list = backup
            .get(&files::F_PROFILE_LIST)
            .ok_or_else(|| DeviceError::Protocol("This backup has no profile list, so it can't be restored.".into()))?;
        let headers = codec::parse_profile_list(list);
        if headers.is_empty() || headers.iter().any(|h| !backup.contains_key(h)) {
            return Err(DeviceError::Protocol("This backup is missing a profile, so it can't be restored.".into()));
        }
        let rank = |id: &u16| match id {
            &files::F_PROFILE_LIST => 1,
            id if headers.contains(id) => 2,
            _ => 0,
        };
        let mut order: Vec<(&u16, &Vec<u8>)> = backup.iter().filter(|(_, data)| !data.is_empty()).collect();
        order.sort_by_key(|(id, _)| (rank(id), **id));
        let written = self.with_host_mode(|me| {
            let mut n = 0;
            for (id, data) in order {
                if me.read_file(*id).ok().as_ref() != Some(data) {
                    me.write_file(*id, data)?;
                    n += 1;
                }
            }
            Ok(n)
        });
        // Whatever happened, what Nightdeck remembered may be wrong now.
        self.forget();
        Ok(written?)
    }

    fn import_buttons(&mut self, p: &mut Profile) -> bool {
        self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            buttons::import(&mut me.link, &tree, p)
        })
        .is_ok()
    }

    /// Only the receiver can be asleep-or-not; on the cable the mouse is
    /// either there or not plugged in. Unknown counts as there.
    fn mouse_present(&mut self) -> bool {
        if self.link.is_wired() {
            return true;
        }
        !matches!(self.get(RECEIVER, P_MOUSE_STATE), Ok(0))
    }

    fn recent_commands(&self) -> Vec<String> {
        self.link.recent()
    }

    fn looks_reset(&self) -> bool {
        self.factory_reset
    }

    /// Unknown doesn't count here: the receiver must say the mouse is there,
    /// and the mouse must answer a read of its own.
    fn mouse_answers(&mut self) -> bool {
        if !self.link.is_wired() && !matches!(self.get(RECEIVER, P_MOUSE_STATE), Ok(s) if s != 0) {
            return false;
        }
        self.get(MOUSE, files::P_ACTIVE_PROFILE).is_ok()
    }

    fn dpi_stage(&mut self) -> Option<usize> {
        if !self.mouse_present() {
            return None;
        }
        let stage = self.get(MOUSE, P_DPI_STAGE).ok()?;
        // What the mouse has is what a save would write: don't write it again.
        self.last_props.insert(P_DPI_STAGE, stage);
        Some(stage as usize)
    }

    fn polling(&mut self) -> Option<u32> {
        polling_hz(self.get(RECEIVER, P_POLLING).ok()?)
    }

    /// Same order as Web Hub (capture 16). The receiver answers, then drops
    /// off USB for about 5 s; both sessions are gone after that.
    /// On the cable both targets are the mouse: host mode twice, then the
    /// rate, exactly as Web Hub does it there (capture 18). The mouse then
    /// resets its USB connection for under a second.
    fn set_polling(&mut self, hz: u32) -> Result<(), DeviceError> {
        let value = polling_value(hz).ok_or_else(|| DeviceError::Protocol(format!("{hz} Hz isn't a rate the mouse supports")))?;
        self.set(MOUSE, P_MODE, MODE_HOST)?;
        self.set(RECEIVER, P_MODE, MODE_HOST)?;
        self.set(RECEIVER, P_POLLING, value as u32)?;
        self.link.invalidate();
        Ok(())
    }

    fn apply_buttons(&mut self, b: &BTreeMap<String, Binding>) -> Result<(), DeviceError> {
        let [_, _, r] = self.apply_parts(None, None, Some(b));
        r
    }
}

/// Buttons that couldn't be sent become one error message.
fn buttons_result(r: Result<Vec<String>, Proto>) -> Result<(), DeviceError> {
    let problems = r?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(DeviceError::Protocol(problems.join(" ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mouse(state: &fake::Shared) -> Nightsword {
        Nightsword::with_transport(Box::new(fake::transport(state)))
    }

    fn wired(state: &fake::Shared) -> Nightsword {
        Nightsword::with_link(Link::wired(Box::new(fake::transport(state))))
    }

    #[test]
    fn cable_writes_a_file_in_one_report_like_web_hub() {
        // Capture 17 (frame 30383): Web Hub on the cable sets DPI stage 1 to
        // 800. The whole 88-byte DPI file goes in one 512-byte report.
        let state = fake::capture_16_wired();
        let mut m = wired(&state);
        let mut p = Profile::new("a".into(), "A".into());
        assert!(m.import(&mut p));
        p.performance.dpi_stages[0].dpi = 800;
        m.apply_performance(&p.performance).unwrap();
        let s = state.lock().unwrap();
        let dpi = s.writes.iter().find(|(id, _)| *id == 0x6d62).expect("DPI file written");
        assert_eq!(
            dpi.1,
            fake::hex("3d d4 0e 00 1f 00 1f 00 00 80 18 00 20 03 00 00 19 00 20 03 00 00 1a 00 b0 04 00 00 1b 00 40 06 00 00 1c 00 80 0c 00 00 1d 00 c8 00 00 00 2f 00 00 00 ff 00 30 00 00 7f ff 00 31 00 00 ff ff 00 32 00 00 ff 00 00 33 00 ff 00 00 00 34 00 80 00 80 00 49 00 ff ff ff 00")
        );
        // Then the header, as Web Hub does; no "write more", only target 0.
        assert_eq!(s.writes.last().map(|(id, _)| *id), Some(0x6d60));
        assert!(!s.commands.contains(&(0, 0x07)));
        assert!(s.commands.iter().all(|(t, _)| *t == 0));
    }

    #[test]
    fn cable_reads_a_whole_file_in_one_reply() {
        let state = fake::capture_16_wired();
        let mut p = Profile::new("a".into(), "A".into());
        assert!(wired(&state).import(&mut p));
        // Stage 3's colour sits past byte 59, where 64-byte reads used to stop.
        assert_eq!(p.performance.dpi_stages[2].color, "#ffff00");
        let reads = state.lock().unwrap().commands.iter().filter(|c| **c == (0, 0x08)).count();
        let opens = state.lock().unwrap().commands.iter().filter(|c| **c == (0, 0x0d)).count();
        // At most one read per file opened: none needs a second piece.
        assert!(reads <= opens, "{reads} reads for {opens} files");
    }

    #[test]
    fn unchanged_profile_doesnt_enter_host_mode() {
        // Host mode turns the lights white, so a save that changes nothing
        // only asks which onboard profile is active.
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let p = Profile::new("a".into(), "A".into());
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let before = state.lock().unwrap().commands.len();
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let s = state.lock().unwrap();
        let after = &s.commands[before..];
        assert!(after.iter().all(|(_, c)| *c == 0x02), "{after:02x?}");
    }

    #[test]
    fn colour_change_only_writes_while_in_host_mode() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        let mut m = mouse(&state);
        let mut p = Profile::new("a".into(), "A".into());
        p.lighting.effect = Effect::Static;
        p.lighting.color = "#00ff00".into();
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let before = state.lock().unwrap().commands.len();
        p.lighting.color = "#0000ff".into();
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let s = state.lock().unwrap();
        let after = &s.commands[before..];
        // No reads at all: the effect file and the header are written from memory.
        assert!(!after.iter().any(|(_, c)| *c == 0x08 || *c == 0x09), "{after:02x?}");
        assert_eq!(after.iter().filter(|(_, c)| *c == 0x06).count(), 2);
        let ids: Vec<u16> = s.writes.iter().rev().take(2).map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![0x6d60, 0x6d6e]);
    }

    #[test]
    fn button_change_reads_nothing_the_second_time() {
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let mut p = Profile::new("a".into(), "A".into());
        p.buttons.insert("forward".into(), Binding::Hotkey { keys: vec!["A".into()] });
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let before = state.lock().unwrap().commands.len();
        p.buttons.insert("forward".into(), Binding::Hotkey { keys: vec!["B".into()] });
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let s = state.lock().unwrap();
        let after = &s.commands[before..];
        assert!(!after.iter().any(|(_, c)| *c == 0x08), "{after:02x?}");
        // The front side button's action file now holds B.
        assert_eq!(s.writes.iter().filter(|(_, f)| *f == fake::hex("6e 07 01 00 00 00 00 00 01 05")).count(), 1);
    }

    #[test]
    fn profile_button_switch_reads_the_files_again() {
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let mut p = Profile::new("a".into(), "A".into());
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        // The mouse's own profile button moves it to onboard profile 0.
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        p.lighting.color = "#123456".into();
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        // The change lands in profile 0's files, not the remembered profile 1's.
        let s = state.lock().unwrap();
        assert_eq!(s.writes.last().map(|(id, _)| *id), Some(0x6d60));
    }

    #[test]
    fn backup_reads_every_file_of_both_profiles() {
        let state = fake::capture_16();
        let files = mouse(&state).backup().unwrap();
        let expected = state.lock().unwrap().files.clone();
        // Every file the fake mouse has is in some profile, so all are backed
        // up. Extra ones are listed but missing from the fake (read as empty).
        for (id, data) in &expected {
            assert_eq!(files.get(id), Some(data), "{id:04x}");
        }
        for (id, data) in &files {
            assert!(expected.contains_key(id) || data.is_empty(), "{id:04x}");
        }
        assert!(state.lock().unwrap().writes.is_empty());
    }

    #[test]
    fn restore_writes_only_what_changed_headers_last() {
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let backup = m.backup().unwrap();
        let mut p = Profile::new("a".into(), "A".into());
        p.performance.dpi_stages[0].dpi = 1600;
        p.buttons.insert("profile".into(), Binding::Hotkey { keys: vec!["B".into()] });
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let changed: std::collections::BTreeSet<u16> = state.lock().unwrap().writes.iter().map(|(id, _)| *id).collect();
        state.lock().unwrap().writes.clear();

        let written = m.restore(&backup).unwrap();
        let s = state.lock().unwrap();
        let ids: Vec<u16> = s.writes.iter().map(|(id, _)| *id).collect();
        assert_eq!(written, ids.len());
        assert!(ids.iter().all(|id| changed.contains(id)), "{ids:04x?} not in {changed:04x?}");
        assert_eq!(ids.last(), Some(&0x6d69), "header last");
        for (id, data) in &backup {
            if !data.is_empty() {
                assert_eq!(s.files.get(id), Some(data), "{id:04x} restored");
            }
        }
    }

    #[test]
    fn restore_refuses_a_backup_without_its_profiles() {
        let state = fake::capture_16();
        let mut backup = mouse(&state).backup().unwrap();
        backup.remove(&0x6d69);
        assert!(mouse(&state).restore(&backup).is_err());
        assert!(state.lock().unwrap().writes.is_empty());
    }

    #[test]
    fn whole_profile_is_sent_in_one_host_mode_session() {
        // Switching profiles: one round of host mode, not one per part.
        let state = fake::capture_16();
        let p = Profile::new("a".into(), "A".into());
        let [perf, light, buttons] = mouse(&state).apply_profile(&p);
        assert!(perf.is_ok() && light.is_ok() && buttons.is_ok());
        let host = state.lock().unwrap().sets.iter().filter(|s| **s == (1, P_MODE, MODE_HOST)).count();
        assert_eq!(host, 1);
        // Handed back to the mouse at the end.
        assert_eq!(state.lock().unwrap().props.get(&(1, P_MODE)), Some(&MODE_ONBOARD));
    }

    #[test]
    fn tree_change_clears_caches() {
        let state = fake::capture_16();
        // refresh_tree runs inside host mode in the app.
        state.lock().unwrap().props.insert((1, 0x03), 2);
        let mut m = mouse(&state);
        m.refresh_tree().unwrap();
        m.last_dpi = Some(vec![1, 2, 3]);
        m.last_props.insert(P_LIFT_OFF, 2);
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        m.refresh_tree().unwrap();
        assert_eq!(m.last_dpi, None);
        assert!(m.last_props.is_empty());
    }


    #[test]
    fn set_polling_bytes() {
        let state = fake::capture_16();
        let mut m = mouse(&state);
        m.set_polling(500).unwrap();
        let s = state.lock().unwrap();
        // Mouse host mode, receiver host mode, then the rate (capture 16 frame 74565).
        // (Opening the receiver session adds host-mode sets of its own.)
        let n = s.sets.len();
        assert_eq!(&s.sets[n - 2..], &[(0, 0x03, 2), (0, 0x01, 3)]);
        assert!(s.sets[..n - 2].contains(&(1, 0x03, 2)));
    }

    #[test]
    fn cable_polling_bytes() {
        // Capture 18 frames 19943-19963: host mode twice, then 2000 Hz (5).
        let state = fake::capture_16_wired();
        wired(&state).set_polling(2000).unwrap();
        let s = state.lock().unwrap();
        let n = s.sets.len();
        assert_eq!(&s.sets[n - 3..], &[(0, 0x03, 2), (0, 0x03, 2), (0, 0x01, 5)]);
        assert!(s.commands.iter().all(|(t, _)| *t == 0));
    }

    #[test]
    fn firmware_version_from_capture_01() {
        // Frame 77: the mouse's reply to 02 13 is 00 08 01 21.
        assert_eq!(firmware_version(u32::from_le_bytes([0x00, 0x08, 0x01, 0x21])), "8.1.33");
        assert_eq!(firmware_version(u32::from_le_bytes([0x00, 0x08, 0x04, 0x2e])), "8.4.46");
    }

    #[test]
    fn firmware_version_on_the_cable() {
        // nightdeck.log 2026-12-05 20:34:51, on the cable: 02 13 -> 08 04 2e 00.
        assert_eq!(firmware_version(u32::from_le_bytes([0x08, 0x04, 0x2e, 0x00])), "8.4.46");
    }

    #[test]
    fn untested_firmware_is_flagged() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x13), u32::from_le_bytes([0x00, 0x08, 0x04, 0x2e]));
        let info = mouse(&state).info(true);
        assert_eq!(info.firmware.as_deref(), Some("8.4.46"));
        assert!(info.firmware_tested);
        state.lock().unwrap().props.insert((1, 0x13), u32::from_le_bytes([0x00, 0x09, 0x00, 0x01]));
        let info = mouse(&state).info(true);
        assert_eq!(info.firmware.as_deref(), Some("9.0.1"));
        assert!(!info.firmware_tested);
    }

    #[test]
    fn power_saving_is_prop_0b() {
        // Capture 22 at 119.32 s: Web Hub turned Power saving on with 01 0b 00 01.
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let l = Lighting { off_on_battery: true, ..Lighting::default() };
        m.apply_lighting(&l).unwrap();
        assert!(state.lock().unwrap().sets.contains(&(1, 0x0b, 1)));
        let mut p = Profile::new("a".into(), "A".into());
        assert!(m.import(&mut p));
        assert!(p.lighting.off_on_battery);
    }

    #[test]
    fn asleep_mouse_isnt_asked_anything() {
        // Capture 20: the receiver's prop 36 is 0 while the mouse sleeps.
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((0, 0x36), 0);
        let mut m = mouse(&state);
        assert!(!m.mouse_present());
        assert_eq!(m.dpi_stage(), None);
        let info = m.info(true);
        assert!(info.asleep);
        assert!(info.battery.is_none());
        let p = Profile::new("a".into(), "A".into());
        assert!(m.apply_profile(&p).iter().all(|r| matches!(r, Err(DeviceError::ProtocolPending))));
        let s = state.lock().unwrap();
        assert!(s.commands.iter().all(|(t, _)| *t == 0), "nothing sent to the mouse: {:?}", s.commands);
    }

    #[test]
    fn quiet_info_asks_the_mouse_nothing() {
        // While no window is open the battery isn't read (2026-12-05: the
        // mouse reset itself mid-game with only reads going to it).
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let _ = m.info(false);
        let s = state.lock().unwrap();
        assert!(s.commands.iter().all(|(t, _)| *t == 0), "nothing to the mouse: {:?}", s.commands);
    }

    #[test]
    fn quiet_info_keeps_the_last_battery_reading() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x0f), 930);
        let mut m = mouse(&state);
        assert_eq!(m.info(true).battery.map(|b| b.percent), Some(93));
        assert_eq!(m.info(false).battery.map(|b| b.percent), Some(93));
    }

    #[test]
    fn factory_reset_mouse_is_flagged_and_not_backed_up() {
        // 2026-12-01 and 2026-12-05: after the mouse reset itself, 6eee read
        // as empty on the cable.
        let state = fake::capture_16();
        state.lock().unwrap().files.insert(files::F_PROFILE_LIST, vec![]);
        let mut m = mouse(&state);
        assert!(!m.looks_reset());
        let p = Profile::new("a".into(), "A".into());
        assert!(m.apply_profile(&p).iter().all(|r| r.is_err()));
        assert!(m.looks_reset());
        assert!(m.info(false).factory_reset);
        assert!(m.backup().is_err(), "a copy of a reset mouse is useless");
    }

    #[test]
    fn mouse_answers_only_when_the_receiver_says_its_there() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((0, 0x36), 0);
        assert!(!mouse(&state).mouse_answers());
        assert!(state.lock().unwrap().commands.iter().all(|(t, _)| *t == 0), "the mouse wasn't asked");
        state.lock().unwrap().props.insert((0, 0x36), 2);
        assert!(mouse(&state).mouse_answers());
    }

    #[test]
    fn awake_mouse_is_present() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((0, 0x36), 2);
        assert!(mouse(&state).mouse_present());
        // A receiver that doesn't answer prop 36 counts as present, as before.
        assert!(mouse(&fake::capture_16()).mouse_present());
    }

    #[test]
    fn sleep_and_power_saving_props_like_web_hub() {
        // Capture 24: Sleep Time on with 5 minutes is 0d = 1, then 0e = 300000.
        // Capture 25: power saving mode 0b, motion sense d7. Capture 22: the
        // power-saving sleep time 37 = 60000 for 1 minute.
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let mut p = Profile::new("a".into(), "A".into());
        p.performance.sleep_after = Some(5);
        p.lighting.off_on_battery = true;
        p.lighting.motion_sense = true;
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        let sets = state.lock().unwrap().sets.clone();
        let at = |prop: u8, v: u32| sets.iter().position(|s| *s == (1, prop, v));
        assert!(at(0x0d, 1).unwrap() < at(0x0e, 300_000).unwrap(), "switch before time");
        assert!(at(0x0b, 1).is_some() && at(0x37, 60_000).is_some() && at(0xd7, 1).is_some());

        p.performance.sleep_after = None;
        assert!(m.apply_profile(&p).iter().all(|r| r.is_ok()));
        assert_eq!(state.lock().unwrap().sets.last(), Some(&(1, 0x03, 1)));
        assert!(state.lock().unwrap().sets.contains(&(1, 0x0d, 0)));

        let mut back = Profile::new("b".into(), "B".into());
        assert!(m.import(&mut back));
        assert_eq!(back.performance.sleep_after, None);
        assert!(back.lighting.off_on_battery && back.lighting.motion_sense);
        assert_eq!(back.lighting.power_saving_sleep, 1);
    }

    #[test]
    fn reads_polling_rate() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((0, 0x01), 4);
        assert_eq!(mouse(&state).polling(), Some(1000));
    }

    #[test]
    fn release_returns_both_to_onboard() {
        let state = fake::capture_16();
        let mut m = mouse(&state);
        m.release();
        let s = state.lock().unwrap();
        let n = s.sets.len();
        // Opening the receiver session sets host mode first; onboard comes last.
        assert_eq!(s.sets[n - 1], (0, 0x03, 1));
        assert!(s.sets.contains(&(1, 0x03, 1)));
    }
    #[test]
    fn lighting_creates_effect_file_when_profile_has_none() {
        // Profile 1 on the owner's mouse has an empty lighting index.
        let state = fake::capture_16();
        let mut m = mouse(&state);
        let l = Lighting { effect: Effect::Static, color: "#fc0000".into(), ..Lighting::default() };
        m.apply_lighting(&l).unwrap();
        let s = state.lock().unwrap();
        let ids: Vec<u16> = s.writes.iter().map(|(id, _)| *id).collect();
        // New effect file (lowest free id), the index pointing at it, the header.
        assert_eq!(ids, vec![0x6d73, 0x6d6f, 0x6d69]);
        assert_eq!(s.files[&0x6d73], fake::hex("7e 20 01 00 00 00 01 ff 00 00 fc 03 00 01 02"));
        assert_eq!(s.files[&0x6d6f], fake::hex("69 6c 01 00 08 00 73 6d"));
    }

    #[test]
    fn lighting_goes_to_existing_effect_file() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        let mut m = mouse(&state);
        let l = Lighting { effect: Effect::Static, color: "#fc0000".into(), ..Lighting::default() };
        m.apply_lighting(&l).unwrap();
        let ids: Vec<u16> = state.lock().unwrap().writes.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![0x6d6e, 0x6d60]);
    }

    #[test]
    fn import_reads_files_in_host_mode() {
        // The mouse reports every file as empty outside host mode.
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        let mut p = Profile::new("a".into(), "A".into());
        p.performance.sniper_dpi = 1;
        assert!(mouse(&state).import(&mut p));
        assert_eq!(p.performance.sniper_dpi, 200, "DPI file 6d62 wasn't read");
        assert_eq!(state.lock().unwrap().sets.last(), Some(&(1, 0x03, 1)));
    }

    #[test]
    fn dpi_stage_read_is_remembered() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, P_DPI_STAGE), 2);
        let mut m = mouse(&state);
        assert_eq!(m.dpi_stage(), Some(2));
        // Saving the same stage afterwards writes nothing.
        let before = state.lock().unwrap().sets.len();
        m.set_if_changed(P_DPI_STAGE, 2).unwrap();
        assert_eq!(state.lock().unwrap().sets.len(), before);
    }
}
