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
const P_LIFT_OFF: u8 = 0x06;
const P_ANGLE_SNAP: u8 = 0x07;
const P_BATTERY: u8 = 0x0f;
const P_BATTERY_STATE: u8 = 0x10;
const P_PID: u8 = 0x12;
const P_DPI_STAGE: u8 = 0x4f;
/// On the receiver (target 0).
const P_POLLING: u8 = 0x01;

const MODE_ONBOARD: u32 = 1;
const MODE_HOST: u32 = 2;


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
    /// The active onboard profile's files, re-read before every change.
    tree: Option<ProfileTree>,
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
            tree: None,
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
        let tree = ProfileTree::resolve(&mut self.link)?;
        if self.tree.as_ref() != Some(&tree) {
            self.last_dpi = None;
            self.last_light = None;
            self.last_props.clear();
            self.tree = Some(tree.clone());
        }
        Ok(tree)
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
        let current = self.read_file(tree.header.dpi)?;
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
        let brightness = if l.effect == Effect::Off { 0 } else { l.brightness.min(100) as u32 * 10 };
        self.set_if_changed(P_BRIGHTNESS, brightness)?;
        Ok(())
    }

    /// Button remaps. Runs in host mode. Returns what couldn't be sent.
    fn buttons_in(&mut self, tree: &ProfileTree, b: &BTreeMap<String, Binding>) -> Result<Vec<String>, Proto> {
        buttons::apply(&mut self.link, tree, b)
    }

    /// Web Hub updates the profile's "last changed" time after every change.
    fn touch_profile(&mut self, tree: &ProfileTree) -> Result<(), Proto> {
        let mut header = self.read_file(tree.header_id)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        touch_header(&mut header, now);
        self.write_file(tree.header_id, &header)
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

    fn info(&mut self) -> DeviceInfo {
        let wired = self.link.is_wired();
        DeviceInfo {
            name: "Nightsword v2".into(),
            connection: self.connection(),
            vid: CORSAIR_VID,
            pid: if wired { MOUSE_PID } else { RECEIVER_PID },
            firmware: None,
            protocol_ready: true,
            battery: self.read_battery(),
            polling_hz: self.polling(),
        }
    }

    fn apply_performance(&mut self, p: &Performance) -> Result<(), DeviceError> {
        self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            me.performance_in(&tree, p)
        })?;
        Ok(())
    }

    fn apply_lighting(&mut self, l: &Lighting) -> Result<(), DeviceError> {
        self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            me.lighting_in(tree, l)
        })?;
        Ok(())
    }

    /// One host-mode session and one look-up of the profile's files for
    /// everything, instead of one each: switching profiles is quicker.
    fn apply_profile(&mut self, p: &Profile) -> [Result<(), DeviceError>; 3] {
        let mut parts = [Ok(()), Ok(()), Ok(())];
        let session = self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            parts[0] = me.performance_in(&tree, &p.performance).map_err(DeviceError::from);
            parts[1] = me.lighting_in(tree.clone(), &p.lighting).map_err(DeviceError::from);
            parts[2] = buttons_result(me.buttons_in(&tree, &p.buttons));
            Ok(())
        });
        if let Err(e) = session {
            // Couldn't start (or end) the session: report it on every part
            // that didn't fail by itself.
            let message = DeviceError::from(e).to_string();
            for part in parts.iter_mut().filter(|r| r.is_ok()) {
                *part = Err(DeviceError::Protocol(message.clone()));
            }
        }
        parts
    }

    /// Files read as empty unless the mouse is in host mode.
    fn import(&mut self, p: &mut Profile) -> bool {
        self.with_host_mode(|me| Ok(me.import_settings(p))).unwrap_or(false)
    }

    fn release(&mut self) {
        let _ = self.set(MOUSE, P_MODE, MODE_ONBOARD);
        let _ = self.set(RECEIVER, P_MODE, MODE_ONBOARD);
    }

    fn import_buttons(&mut self, p: &mut Profile) -> bool {
        self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            buttons::import(&mut me.link, &tree, p)
        })
        .is_ok()
    }

    fn dpi_stage(&mut self) -> Option<usize> {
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
        buttons_result(self.with_host_mode(|me| {
            let tree = me.refresh_tree()?;
            me.buttons_in(&tree, b)
        }))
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
