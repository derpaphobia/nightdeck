//! A pretend mouse for tests: files, properties and the command set from
//! PROTOCOL.md, behind a `Scripted` transport.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use super::transport::testing::Scripted;

#[derive(Default)]
pub struct State {
    pub files: BTreeMap<u16, Vec<u8>>,
    /// (target, prop) → value
    pub props: BTreeMap<(u8, u8), u32>,
    /// Every completed write, in order.
    pub writes: Vec<(u16, Vec<u8>)>,
    pub deletes: Vec<u16>,
    /// Every set-property command, in order: (target, prop, value).
    pub sets: Vec<(u8, u8, u32)>,
    /// Every command answered, in order: (target, command).
    pub commands: Vec<(u8, u8)>,
    /// Stop answering once this many commands were answered.
    pub answer_limit: Option<usize>,
    /// Don't answer the first write chunk to this file (a timeout).
    pub fail_write: Option<u16>,
    answered: usize,
    open: Option<u16>,
    read_pos: usize,
    pending: Option<(u16, usize, Vec<u8>)>,
}

pub type Shared = Arc<Mutex<State>>;

fn u16_at(p: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([p[i], p[i + 1]])
}

fn respond(s: &mut State, p: &[u8]) -> Option<Vec<u8>> {
    if let Some(limit) = s.answer_limit {
        if s.answered >= limit {
            return None;
        }
    }
    s.answered += 1;
    let (target, session, cmd) = (p[0], p[2], p[3]);
    s.commands.push((target, cmd));
    // Pieces are as long as the reports they come in (64 or 512 bytes).
    let size = p.len();
    let mut r = vec![target, 0x00, session, cmd, 0x00];
    match cmd {
        0x1b => {
            r[2] = 0;
            r.extend_from_slice(&p[5..9]);
            r.push(0x01);
        }
        0x01 => {
            let v = u32::from_le_bytes([p[6], p[7], p[8], p[9]]);
            s.props.insert((target, p[4]), v);
            s.sets.push((target, p[4], v));
        }
        0x02 => match s.props.get(&(target, p[4])) {
            Some(v) => r.extend_from_slice(&v.to_le_bytes()),
            None => r[4] = 0x05,
        },
        0x0d => {
            s.open = Some(u16_at(p, 5));
            s.read_pos = 0;
        }
        0x09 => {
            // The real mouse reports size 0 unless it's in host mode (prop 03 = 2).
            let host = s.props.get(&(target, 0x03)) == Some(&2);
            let len = if host { s.open.and_then(|id| s.files.get(&id)).map_or(0, |f| f.len()) as u16 } else { 0 };
            r.extend_from_slice(&[0x00, 0x0e]);
            r.extend_from_slice(&len.to_le_bytes());
        }
        0x08 => {
            let file = s.open.and_then(|id| s.files.get(&id)).cloned().unwrap_or_default();
            let end = (s.read_pos + size - 5).min(file.len());
            r.extend_from_slice(&file[s.read_pos..end]);
            s.read_pos = end;
        }
        0x06 if s.open.is_some() && s.open == s.fail_write => return None,
        0x06 => {
            let len = u32::from_le_bytes([p[5], p[6], p[7], p[8]]) as usize;
            let data = p[9..9 + len.min(size - 9)].to_vec();
            s.pending = Some((s.open?, len, data));
        }
        0x07 => {
            if let Some((_, len, data)) = s.pending.as_mut() {
                let take = (*len - data.len()).min(size - 5);
                data.extend_from_slice(&p[5..5 + take]);
            }
        }
        0x05 => {
            if let Some((id, _, data)) = s.pending.take() {
                s.files.insert(id, data.clone());
                s.writes.push((id, data));
            }
            s.open = None;
        }
        0x0c => {
            let id = u16_at(p, 4);
            s.files.remove(&id);
            s.deletes.push(id);
        }
        _ => {}
    }
    Some(r)
}

/// A transport backed by `state`. Keep a clone of `state` to inspect it.
pub fn transport(state: &Shared) -> Scripted {
    let s = state.clone();
    Scripted::new(move |p| respond(&mut s.lock().unwrap(), p))
}

pub fn hex(s: &str) -> Vec<u8> {
    super::transport::testing::hex(s)
}

/// The same mouse on its cable: it answers as target 0 (capture 17), with
/// onboard profile 0 active.
pub fn capture_16_wired() -> Shared {
    let state = capture_16();
    {
        let mut s = state.lock().unwrap();
        s.props = s.props.iter().map(|(&(_, prop), &v)| ((0, prop), v)).collect();
        s.props.insert((0, 0x6e), 0);
    }
    state
}

/// The owner's mouse as seen in capture 16: two profiles, profile 1 active.
pub fn capture_16() -> Shared {
    let mut s = State::default();
    s.files.insert(0x6eee, hex("60 6d 00 00 69 6d 00 00"));
    s.files.insert(0x6d60, hex("1e f1 48 6d 00 6b 61 6d 62 6d 00 00 63 6d 64 6d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 23 00 4e 49 47 48 54 53 57 4f 52 44 20 76 32 20 57 52 4c 20 44 65 66 61 75 6c 74 20 50 72 6f 66 69 6c 65 20 31 00"));
    s.files.insert(0x6d69, hex("1e f1 6c c3 02 6b 70 6d 72 6d 00 00 6f 6d 71 6d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 09 00 50 72 6f 66 69 6c 65 20 31 00 00 00 00 00 00 00 00 00"));
    s.files.insert(0x6d63, hex("69 6c 01 00 08 00 6e 6d"));
    // Profile 1 has no lighting effect yet (read from the owner's mouse, 2026-11-22).
    s.files.insert(0x6d6f, hex("69 6c 00 00"));
    // Profile 0 (capture 11) and profile 1 (capture 16) buttons, flags and actions.
    s.files.insert(0x6d61, hex("3d ac 00 00 07 01 00 00 65 6d 61 00 08 01 00 00 66 6d 01 00 09 01 00 00 67 6d 01 00 0a 01 00 00 68 6d 61 00"));
    s.files.insert(0x6d64, hex(FLAGS));
    s.files.insert(0x6d62, hex("3d d4 0e 00 1f 00 1f 00 00 80 18 00 90 01 00 00 19 00 20 03 00 00 1a 00 b0 04 00 00 1b 00 40 06 00 00 1c 00 80 0c 00 00 1d 00 c8 00 00 00 2f 00 00 00 ff 00 30 00 00 7f ff 00 31 00 00 ff ff 00 32 00 00 ff 00 00 33 00 ff 00 00 00 34 00 80 00 80 00 49 00 ff ff ff 00"));
    s.files.insert(0x6d65, hex("6e 07 04 00 00 00 00 00 06"));
    s.files.insert(0x6d66, hex("6e 07 04 01 00 00 00 00 01"));
    s.files.insert(0x6d67, hex("6e 07 04 01 00 00 00 00 02"));
    s.files.insert(0x6d68, hex("6e 07 01 00 00 00 00 00 03 e0 e2 45"));
    s.files.insert(0x6d70, hex(BUTTONS_16));
    s.files.insert(0x6d71, hex(FLAGS));
    s.files.insert(0x6d6a, hex("6e 07 04 01 00 00 00 00 08"));
    s.files.insert(0x6d6b, hex("6e 07 04 01 00 00 00 00 01"));
    s.files.insert(0x6d6c, hex("6e 07 04 01 00 00 00 00 02"));
    s.files.insert(0x6d6d, hex("6e 07 01 00 00 00 00 00 03 e0 e2 45"));
    s.props.insert((1, 0x6e), 1);
    s.props.insert((1, 0x12), 0x2b1c);
    Arc::new(Mutex::new(s))
}

pub const BUTTONS_16: &str = "3d ac 00 00 07 01 00 00 6a 6d 01 00 08 01 00 00 6b 6d 01 00 09 01 00 00 6c 6d 01 00 0a 01 00 00 6d 6d 61 00";
pub const FLAGS: &str = "af 0b 01 01 01 01 01 01 01 00 00 00 00";
