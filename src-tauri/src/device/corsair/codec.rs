//! Pure encoders and decoders for the files on the mouse. No USB here, so
//! everything is tested against bytes from the Web Hub captures.

use crate::profiles::{DpiStage, Effect, Lighting, Performance, POLLING_RATES};

pub fn hex_to_bgr(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).unwrap_or(0);
    [(n & 0xff) as u8, ((n >> 8) & 0xff) as u8, ((n >> 16) & 0xff) as u8]
}

/// Patches the DPI file read from the mouse with the profile's stages,
/// keeping everything Nightdeck doesn't know about.
pub fn patch_dpi(mut file: Vec<u8>, p: &Performance) -> Vec<u8> {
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

pub fn bgr_to_hex(b: u8, g: u8, r: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The reverse of `patch_dpi`: fills in stages from the mouse's DPI file.
pub fn read_dpi(file: &[u8], p: &mut Performance) {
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

pub fn read_light(file: &[u8], l: &mut Lighting) {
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

pub fn light_file(l: &Lighting) -> Vec<u8> {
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

// ---------- Profile tree ----------

fn u16_at(f: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*f.get(i)?, *f.get(i + 1)?]))
}

/// The file ids a profile header points to (see PROTOCOL.md, "Two onboard
/// profiles"). The header itself is `1e f1 [u32 time] …`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub buttons: u16,
    pub dpi: u16,
    pub light_index: u16,
    pub flags: u16,
}

pub fn parse_header(file: &[u8]) -> Option<Header> {
    if file.get(..2)? != [0x1e, 0xf1] {
        return None;
    }
    Some(Header {
        buttons: u16_at(file, 6)?,
        dpi: u16_at(file, 8)?,
        light_index: u16_at(file, 12)?,
        flags: u16_at(file, 14)?,
    })
}

/// File 0x6eee: one entry per onboard profile, `[header id] [count]` followed
/// by `count` file ids (seen once, for a key combination; capture 16).
pub fn parse_profile_list(file: &[u8]) -> Vec<u16> {
    let mut ids = Vec::new();
    let mut i = 0;
    while let (Some(id), Some(count)) = (u16_at(file, i), u16_at(file, i + 2).or(Some(0))) {
        if id == 0 {
            break;
        }
        ids.push(id);
        i += 4 + 2 * count as usize;
    }
    ids
}

/// The lighting index (`69 6c [count] 08 00 [effect id]`) names the effect
/// file; a count of 0 (`69 6c 00 00`) means there is none yet.
pub fn light_effect_file(index: &[u8]) -> Option<u16> {
    if u16_at(index, 2)? == 0 {
        return None;
    }
    u16_at(index, 6).filter(|&id| id != 0)
}

/// The lighting index pointing at `effect`: one entry `08 00 [id]`.
pub fn light_index_with(index: &[u8], effect: u16) -> Vec<u8> {
    let [lo, hi] = effect.to_le_bytes();
    let magic = index.get(..2).unwrap_or(&[0x69, 0x6c]);
    let mut out = magic.to_vec();
    out.extend_from_slice(&[0x01, 0x00, 0x08, 0x00, lo, hi]);
    out
}

/// Web Hub stores the time of the last change in the header.
pub fn touch_header(file: &mut [u8], unix: u32) {
    if file.len() >= 6 {
        file[2..6].copy_from_slice(&unix.to_le_bytes());
    }
}

// ---------- Polling ----------

/// The receiver's prop 0x01: 1 = 125 Hz … 7 = 8000 Hz (capture 16).
pub fn polling_value(hz: u32) -> Option<u8> {
    POLLING_RATES.iter().position(|&r| r == hz).map(|i| i as u8 + 1)
}

pub fn polling_hz(value: u32) -> Option<u32> {
    POLLING_RATES.get((value as usize).checked_sub(1)?).copied()
}

// ---------- Buttons ----------

/// What a button does on the mouse itself. Files are
/// `6e 07 [type] [sub] 00 00 00 00 [data]` (captures 11, 12, 16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnboardAction {
    /// 1 left, 2 right, 3 middle, 4 back, 5 forward.
    Mouse(u8),
    /// HID usages; modifiers are 0xe0–0xe7.
    Keys { modifiers: Vec<u8>, key: u8 },
    /// 1 and 2 are DPI down/up (which is which is unconfirmed), 6 cycle, 3 sniper.
    Dpi(u8),
    /// The factory actions of the profile and DPI buttons (`04 01 …`).
    Factory { sub: u8, value: u8 },
}

const ACTION_MAGIC: [u8; 2] = [0x6e, 0x07];

pub fn action_file(a: &OnboardAction) -> Vec<u8> {
    let (kind, sub, data): (u8, u8, Vec<u8>) = match a {
        OnboardAction::Mouse(n) => (0x02, 0, vec![*n]),
        OnboardAction::Keys { modifiers, key } => {
            let mut d = vec![modifiers.len() as u8 + 1];
            d.extend_from_slice(modifiers);
            d.push(*key);
            (0x01, 0, d)
        }
        OnboardAction::Dpi(v) => (0x04, 0, vec![*v]),
        OnboardAction::Factory { sub, value } => (0x04, *sub, vec![*value]),
    };
    let mut f = vec![ACTION_MAGIC[0], ACTION_MAGIC[1], kind, sub, 0, 0, 0, 0];
    f.extend_from_slice(&data);
    f
}

pub fn parse_action(file: &[u8]) -> Option<OnboardAction> {
    if file.get(..2)? != ACTION_MAGIC {
        return None;
    }
    let (kind, sub, data) = (*file.get(2)?, *file.get(3)?, file.get(8..)?);
    match (kind, sub) {
        (0x02, _) => Some(OnboardAction::Mouse(*data.first()?)),
        (0x01, _) => {
            let count = *data.first()? as usize;
            let keys = data.get(1..1 + count)?;
            let (key, modifiers) = keys.split_last()?;
            Some(OnboardAction::Keys { modifiers: modifiers.to_vec(), key: *key })
        }
        (0x04, 0) => Some(OnboardAction::Dpi(*data.first()?)),
        (0x04, sub) => Some(OnboardAction::Factory { sub, value: *data.first()? }),
        _ => None,
    }
}

/// The byte after the action id in a buttons-file entry. Its meaning is
/// unknown; these are the values Web Hub wrote (see the design doc's table).
pub fn entry_flag(a: &OnboardAction) -> u8 {
    match a {
        OnboardAction::Keys { modifiers, .. } if modifiers.is_empty() => 0x41,
        OnboardAction::Factory { .. } => 0x01,
        _ => 0x61,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonEntry {
    pub button: u8,
    pub action: u16,
    pub flag: u8,
}

/// Buttons file: `3d ac 00 00`, then `[button] 01 00 00 [action u16] [flag] 00`.
pub fn parse_buttons(file: &[u8]) -> Vec<ButtonEntry> {
    file.get(4..)
        .unwrap_or_default()
        .chunks_exact(8)
        .map(|e| ButtonEntry { button: e[0], action: u16::from_le_bytes([e[4], e[5]]), flag: e[6] })
        .collect()
}

/// Sets, adds (at the end) or removes the entry for `button`.
pub fn patch_buttons(mut file: Vec<u8>, button: u8, entry: Option<(u16, u8)>) -> Vec<u8> {
    let at = (4..file.len()).step_by(8).find(|&i| i + 8 <= file.len() && file[i] == button);
    match (at, entry) {
        (Some(i), Some((action, flag))) => {
            file[i + 4..i + 6].copy_from_slice(&action.to_le_bytes());
            file[i + 6] = flag;
        }
        (None, Some((action, flag))) => {
            let [lo, hi] = action.to_le_bytes();
            file.extend_from_slice(&[button, 0x01, 0x00, 0x00, lo, hi, flag, 0x00]);
        }
        (Some(i), None) => {
            file.drain(i..i + 8);
        }
        (None, None) => {}
    }
    file
}

/// Flags file: `af 0b`, then per button id `01` = native, `00` = has an entry.
pub fn patch_flags(mut file: Vec<u8>, button: u8, native: bool) -> Vec<u8> {
    if let Some(b) = file.get_mut(2 + button as usize) {
        *b = native as u8;
    }
    file
}

/// The lowest file id above the first profile header that nothing uses.
pub fn free_resource_id(used: &std::collections::BTreeSet<u16>) -> u16 {
    (0x6d61..).find(|id| !used.contains(id)).unwrap_or(0xffff)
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

    // Profile header 0x6d69 read in capture 16 (frame 3437).
    const HEADER_1: &str = "1e f1 6c c3 02 6b 70 6d 72 6d 00 00 6f 6d 71 6d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 09 00 50 72 6f 66 69 6c 65 20 31 00 00 00 00 00 00 00 00 00";
    // Profile header 0x6d60 read in capture 11 (frames 25 and 29).
    const HEADER_0: &str = "1e f1 48 6d 00 6b 61 6d 62 6d 00 00 63 6d 64 6d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 23 00 4e 49 47 48 54 53 57 4f 52 44 20 76 32 20 57 52 4c 20 44 65 66 61 75 6c 74 20 50 72 6f 66 69 6c 65 20 31 00";

    #[test]
    fn parses_header_profile_1() {
        let h = parse_header(&hex(HEADER_1)).unwrap();
        assert_eq!(h, Header { buttons: 0x6d70, dpi: 0x6d72, light_index: 0x6d6f, flags: 0x6d71 });
    }

    #[test]
    fn parses_header_profile_0() {
        let h = parse_header(&hex(HEADER_0)).unwrap();
        assert_eq!(h, Header { buttons: 0x6d61, dpi: 0x6d62, light_index: 0x6d63, flags: 0x6d64 });
    }

    #[test]
    fn rejects_non_header() {
        assert_eq!(parse_header(&hex("3d ac 00 00 07 01 00 00 6a 6d 01 00 08 01 00 00")), None);
    }

    #[test]
    fn parses_profile_list() {
        assert_eq!(parse_profile_list(&hex("60 6d 00 00 69 6d 00 00")), vec![0x6d60, 0x6d69]);
        assert_eq!(parse_profile_list(&hex("60 6d 00 00 69 6d 01 00 6a 6d")), vec![0x6d60, 0x6d69]);
    }

    #[test]
    fn light_index_points_to_effect() {
        assert_eq!(light_effect_file(&hex("69 6c 01 00 08 00 6e 6d")), Some(0x6d6e));
    }

    #[test]
    fn touch_header_matches_web_hub() {
        // Capture 16 frame 13961 writes the same header with time 0x6b02c4cf.
        let mut h = hex(HEADER_1);
        touch_header(&mut h, 0x6b02c4cf);
        assert_eq!(&h[..6], &hex("1e f1 cf c4 02 6b")[..]);
        assert_eq!(&h[6..], &hex(HEADER_1)[6..]);
    }

    #[test]
    fn polling_values_match_web_hub() {
        // Capture 16: 500 → 3, 125 → 1, 2000 → 5, 1000 → 4.
        assert_eq!(polling_value(125), Some(1));
        assert_eq!(polling_value(500), Some(3));
        assert_eq!(polling_value(1000), Some(4));
        assert_eq!(polling_value(2000), Some(5));
        assert_eq!(polling_value(8000), Some(7));
        assert_eq!(polling_value(300), None);
        assert_eq!(polling_hz(4), Some(1000));
        assert_eq!(polling_hz(0), None);
    }

    // ---------- Buttons (captures 11 and 16) ----------

    // Buttons file 0x6d70 read in capture 16 (frame 12849).
    const BUTTONS_16: &str = "3d ac 00 00 07 01 00 00 6a 6d 01 00 08 01 00 00 6b 6d 01 00 09 01 00 00 6c 6d 01 00 0a 01 00 00 6d 6d 61 00";
    // Buttons file 0x6d61 read in capture 11 (frame 53).
    const BUTTONS_11: &str = "3d ac 00 00 07 01 00 00 65 6d 61 00 08 01 00 00 66 6d 01 00 09 01 00 00 67 6d 01 00 0a 01 00 00 68 6d 61 00";
    const FLAGS: &str = "af 0b 01 01 01 01 01 01 01 00 00 00 00";

    fn check(a: OnboardAction, file: &str, flag: u8) {
        assert_eq!(action_file(&a), hex(file), "{a:?}");
        assert_eq!(entry_flag(&a), flag, "{a:?}");
        assert_eq!(parse_action(&hex(file)), Some(a));
    }

    #[test]
    fn mouse_button_actions() {
        // Capture 16 frames 13439, 17325, 20761, 23963, 27571.
        for n in 1..=5u8 {
            check(OnboardAction::Mouse(n), &format!("6e 07 02 00 00 00 00 00 {n:02x}"), 0x61);
        }
    }

    #[test]
    fn key_b_action() {
        // Frame 32393; the buttons entry got flag 41 (frame 32577).
        check(OnboardAction::Keys { modifiers: vec![], key: 0x05 }, "6e 07 01 00 00 00 00 00 01 05", 0x41);
    }

    #[test]
    fn ctrl_b_action() {
        // Frame 41267.
        check(OnboardAction::Keys { modifiers: vec![0xe0], key: 0x05 }, "6e 07 01 00 00 00 00 00 02 e0 05", 0x61);
    }

    #[test]
    fn dpi_actions() {
        // Frames 48189 (up), 51797 (down), 55191 (cycle), 59981 (sniper).
        for v in [2u8, 1, 6, 3] {
            check(OnboardAction::Dpi(v), &format!("6e 07 04 00 00 00 00 00 {v:02x}"), 0x61);
        }
    }

    #[test]
    fn factory_profile_button() {
        check(OnboardAction::Factory { sub: 1, value: 8 }, "6e 07 04 01 00 00 00 00 08", 0x01);
    }

    #[test]
    fn stream_deck_factory_action_parses() {
        let a = parse_action(&hex("6e 07 01 00 00 00 00 00 03 e0 e2 45"));
        assert_eq!(a, Some(OnboardAction::Keys { modifiers: vec![0xe0, 0xe2], key: 0x45 }));
        assert_eq!(parse_action(&hex("3d ac 00 00")), None);
    }

    #[test]
    fn parses_buttons_file() {
        let e = parse_buttons(&hex(BUTTONS_16));
        assert_eq!(e.len(), 4);
        assert_eq!(e[0], ButtonEntry { button: 7, action: 0x6d6a, flag: 0x01 });
        assert_eq!(e[3], ButtonEntry { button: 10, action: 0x6d6d, flag: 0x61 });
    }

    #[test]
    fn buttons_update_existing_entry() {
        // Frame 32577: the profile button's entry gets flag 41 for key B.
        let out = patch_buttons(hex(BUTTONS_16), 7, Some((0x6d6a, 0x41)));
        assert_eq!(out, hex("3d ac 00 00 07 01 00 00 6a 6d 41 00 08 01 00 00 6b 6d 01 00 09 01 00 00 6c 6d 01 00 0a 01 00 00 6d 6d 61 00"));
    }

    #[test]
    fn buttons_append_entry() {
        // Capture 11 frame 407: button 5 → new action file 0x6d73.
        let out = patch_buttons(hex(BUTTONS_11), 5, Some((0x6d73, 0x41)));
        assert_eq!(out, hex(&format!("{BUTTONS_11} 05 01 00 00 73 6d 41 00")));
    }

    #[test]
    fn buttons_drop_entry() {
        let with = hex(&format!("{BUTTONS_11} 05 01 00 00 73 6d 41 00"));
        assert_eq!(patch_buttons(with, 5, None), hex(BUTTONS_11));
    }

    #[test]
    fn flags_remap_button_5() {
        // Capture 11 frame 387.
        assert_eq!(patch_flags(hex(FLAGS), 5, false), hex("af 0b 01 01 01 01 01 00 01 00 00 00 00"));
        assert_eq!(patch_flags(hex("af 0b 01 01 01 01 01 00 01 00 00 00 00"), 5, true), hex(FLAGS));
    }

    #[test]
    fn free_id_skips_used() {
        let used: std::collections::BTreeSet<u16> = (0x6d60..=0x6d72).chain([0x6eee]).collect();
        assert_eq!(free_resource_id(&used), 0x6d73);
        let gap: std::collections::BTreeSet<u16> = [0x6d60, 0x6d61, 0x6d63].into();
        assert_eq!(free_resource_id(&gap), 0x6d62);
    }

    #[test]
    fn empty_lighting_index_has_no_effect() {
        // Profile 6d69 on the owner's mouse (2026-11-22).
        assert_eq!(light_effect_file(&hex("69 6c 00 00")), None);
    }

    #[test]
    fn lighting_index_for_new_effect() {
        // Same shape as profile 0's index, which points at 6d6e.
        assert_eq!(light_index_with(&hex("69 6c 00 00"), 0x6d73), hex("69 6c 01 00 08 00 73 6d"));
        assert_eq!(light_index_with(&hex("69 6c 01 00 08 00 6e 6d"), 0x6d6e), hex("69 6c 01 00 08 00 6e 6d"));
    }
}
