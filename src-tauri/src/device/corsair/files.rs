//! Files on the mouse: open, read, write, delete, and finding the files of
//! the onboard profile that's active.

use super::codec::Header;
use super::transport::{Link, Proto, Transport};

use std::collections::{BTreeMap, BTreeSet};

use super::codec::{light_effect_file, parse_buttons, parse_header, parse_profile_list};
use super::transport::MOUSE;

const GET: u8 = 0x02;
const CLOSE: u8 = 0x05;
const WRITE: u8 = 0x06;
const WRITE_MORE: u8 = 0x07;
const READ: u8 = 0x08;
const SIZE: u8 = 0x09;
const DELETE: u8 = 0x0c;
const OPEN: u8 = 0x0d;

/// Which onboard profile is active (0-based).
pub const P_ACTIVE_PROFILE: u8 = 0x6e;
pub const F_PROFILE_LIST: u16 = 0x6eee;

pub fn read_file<T: Transport>(link: &mut Link<T>, res: u16) -> Result<Vec<u8>, Proto> {
    let [lo, hi] = res.to_le_bytes();
    link.call(MOUSE, OPEN, &[0x00, lo, hi])?;
    let result = (|| {
        let size = link.call(MOUSE, SIZE, &[0x00])?;
        let len = u16::from_le_bytes([size[7], size[8]]) as usize;
        let mut data = Vec::with_capacity(len);
        while data.len() < len {
            let chunk = link.call(MOUSE, READ, &[0x00])?;
            let take = (len - data.len()).min(link.read_chunk());
            data.extend_from_slice(&chunk[5..5 + take]);
        }
        Ok(data)
    })();
    let _ = link.call(MOUSE, CLOSE, &[0x01, 0x00]);
    result
}

pub fn write_file<T: Transport>(link: &mut Link<T>, res: u16, data: &[u8]) -> Result<(), Proto> {
    let [lo, hi] = res.to_le_bytes();
    link.call(MOUSE, OPEN, &[0x00, lo, hi])?;
    let result = (|| {
        let len = (data.len() as u32).to_le_bytes();
        let first = data.len().min(link.first_write_chunk());
        let mut args = vec![0x00, len[0], len[1], len[2], len[3]];
        args.extend_from_slice(&data[..first]);
        link.call(MOUSE, WRITE, &args)?;
        for chunk in data[first..].chunks(link.write_chunk()) {
            let mut args = vec![0x00];
            args.extend_from_slice(chunk);
            link.call(MOUSE, WRITE_MORE, &args)?;
        }
        Ok(())
    })();
    let _ = link.call(MOUSE, CLOSE, &[0x01, 0x00]);
    result
}

/// Files as last read from or written to the mouse, so a change doesn't
/// read them again: every read and write happens in host mode, and host mode
/// turns the lights white. Cleared whenever the mouse may have changed
/// behind Nightdeck's back (another onboard profile, a restore, an error).
#[derive(Default)]
pub struct Known(BTreeMap<u16, Vec<u8>>);

impl Known {
    pub fn read<T: Transport>(&mut self, link: &mut Link<T>, res: u16) -> Result<Vec<u8>, Proto> {
        if let Some(f) = self.0.get(&res) {
            return Ok(f.clone());
        }
        let f = read_file(link, res)?;
        self.0.insert(res, f.clone());
        Ok(f)
    }

    pub fn write<T: Transport>(&mut self, link: &mut Link<T>, res: u16, data: &[u8]) -> Result<(), Proto> {
        // Unknown until the write has gone through.
        self.0.remove(&res);
        write_file(link, res, data)?;
        self.0.insert(res, data.to_vec());
        Ok(())
    }

    pub fn delete<T: Transport>(&mut self, link: &mut Link<T>, res: u16) -> Result<(), Proto> {
        self.0.remove(&res);
        delete_file(link, res)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// `0c lo hi`, seen when Web Hub restores a button (capture 11).
pub fn delete_file<T: Transport>(link: &mut Link<T>, res: u16) -> Result<(), Proto> {
    let [lo, hi] = res.to_le_bytes();
    link.call(MOUSE, DELETE, &[lo, hi])?;
    Ok(())
}

/// The files of the onboard profile the mouse is using right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileTree {
    pub slot: u32,
    pub header_id: u16,
    pub header: Header,
    /// None when the profile has no lighting effect file yet (a profile Web
    /// Hub created: its lighting index is `69 6c 00 00`).
    pub light_effect: Option<u16>,
}

impl ProfileTree {
    pub fn resolve<T: Transport>(link: &mut Link<T>) -> Result<Self, Proto> {
        let r = link.call(MOUSE, GET, &[P_ACTIVE_PROFILE]);
        let slot = match r {
            Ok(r) => u32::from_le_bytes([r[5], r[6], r[7], r[8]]),
            // Not supported: assume the first profile.
            Err(Proto::Status { .. }) => 0,
            Err(e) => return Err(e),
        };
        let file = read_file(link, F_PROFILE_LIST)?;
        if file.is_empty() {
            return Err(Proto::NoProfileList);
        }
        let list = parse_profile_list(&file);
        let header_id = *list.get(slot as usize).or(list.first()).ok_or(Proto::Malformed("profile list"))?;
        let header = parse_header(&read_file(link, header_id)?).ok_or(Proto::Malformed("profile header"))?;
        let light_effect = light_effect_file(&read_file(link, header.light_index)?);
        Ok(Self { slot, header_id, header, light_effect })
    }
}

/// Every file id either onboard profile uses, so a new one can't clash.
pub fn used_ids<T: Transport>(link: &mut Link<T>, list: &[u8]) -> Result<BTreeSet<u16>, Proto> {
    let mut used = BTreeSet::from([F_PROFILE_LIST]);
    for header_id in parse_profile_list(list) {
        used.insert(header_id);
        // Fail closed: an unreadable profile's files can't be avoided.
        let h = parse_header(&read_file(link, header_id)?).ok_or(Proto::Malformed("profile header"))?;
        used.extend([h.buttons, h.dpi, h.light_index, h.flags]);
        used.extend(light_effect_file(&read_file(link, h.light_index)?));
        used.extend(parse_buttons(&read_file(link, h.buttons)?).iter().map(|e| e.action));
    }
    Ok(used)
}

#[cfg(test)]
mod tests {
    use super::super::fake;
    use super::super::transport::Link;
    use super::*;

    #[test]
    fn resolves_active_profile_1() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x03), 2);
        let mut link = Link::new(fake::transport(&state));
        let tree = ProfileTree::resolve(&mut link).unwrap();
        assert_eq!(tree.slot, 1);
        assert_eq!(tree.header_id, 0x6d69);
        assert_eq!(tree.header.dpi, 0x6d72);
        assert_eq!(tree.light_effect, None);
    }

    #[test]
    fn resolves_profile_0_when_slot_is_0() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x03), 2);
        state.lock().unwrap().props.insert((1, 0x6e), 0);
        let mut link = Link::new(fake::transport(&state));
        let tree = ProfileTree::resolve(&mut link).unwrap();
        assert_eq!((tree.header_id, tree.light_effect), (0x6d60, Some(0x6d6e)));
    }

    #[test]
    fn factory_reset_mouse_has_no_profile_list() {
        // Read from the owner's mouse on 2026-12-01: empty 6eee, while 6d60
        // ("Default Profile 1") was there. Nothing is guessed or written.
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x03), 2);
        state.lock().unwrap().files.insert(F_PROFILE_LIST, vec![]);
        let mut link = Link::new(fake::transport(&state));
        assert!(matches!(ProfileTree::resolve(&mut link), Err(Proto::NoProfileList)));
    }

    #[test]
    fn write_then_read_long_file() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x03), 2);
        let mut link = Link::new(fake::transport(&state));
        let data: Vec<u8> = (0..130u8).collect();
        write_file(&mut link, 0x6d80, &data).unwrap();
        assert_eq!(read_file(&mut link, 0x6d80).unwrap(), data);
    }

    #[test]
    fn delete_sends_resource_id() {
        let state = fake::capture_16();
        state.lock().unwrap().props.insert((1, 0x03), 2);
        let mut link = Link::new(fake::transport(&state));
        delete_file(&mut link, 0x6d73).unwrap();
        assert_eq!(state.lock().unwrap().deletes, vec![0x6d73]);
    }
}
