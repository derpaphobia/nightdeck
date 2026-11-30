//! Key names as `KeyCapture.svelte` writes them, and their HID usage ids
//! (USB HID usage tables, keyboard page 0x07), which the mouse's keyboard
//! actions use.

const NAMED: &[(&str, u8)] = &[
    ("Enter", 0x28),
    ("Escape", 0x29),
    ("Backspace", 0x2a),
    ("Tab", 0x2b),
    ("Space", 0x2c),
    ("-", 0x2d),
    ("=", 0x2e),
    ("[", 0x2f),
    ("]", 0x30),
    ("\\", 0x31),
    (";", 0x33),
    ("'", 0x34),
    ("`", 0x35),
    (",", 0x36),
    (".", 0x37),
    ("/", 0x38),
    ("CapsLock", 0x39),
    ("PrintScreen", 0x46),
    ("ScrollLock", 0x47),
    ("Pause", 0x48),
    ("Insert", 0x49),
    ("Home", 0x4a),
    ("PageUp", 0x4b),
    ("Delete", 0x4c),
    ("End", 0x4d),
    ("PageDown", 0x4e),
    ("Right", 0x4f),
    ("Left", 0x50),
    ("Down", 0x51),
    ("Up", 0x52),
    // Swedish/Finnish letters, where a Nordic layout has them: the mouse
    // sends the key's position, and Windows turns it into the letter. After
    // the US names, so a binding read back from the mouse shows those.
    ("Å", 0x2f),
    ("Ä", 0x34),
    ("Ö", 0x33),
    ("Ctrl", 0xe0),
    ("Shift", 0xe1),
    ("Alt", 0xe2),
    ("Meta", 0xe3),
];

const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "1234567890";
const F_KEYS: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15", "F16", "F17",
    "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];

pub fn hid_usage(name: &str) -> Option<u8> {
    if let Some((_, u)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(*u);
    }
    let upper = name.to_ascii_uppercase();
    if upper.len() == 1 {
        if let Some(i) = LETTERS.find(&upper) {
            return Some(0x04 + i as u8);
        }
        if let Some(i) = DIGITS.find(&upper) {
            return Some(0x1e + i as u8);
        }
    }
    let f = F_KEYS.iter().position(|k| *k == upper)? as u8;
    Some(if f < 12 { 0x3a + f } else { 0x68 + f - 12 })
}

pub fn key_name(usage: u8) -> Option<&'static str> {
    match usage {
        0x04..=0x1d => Some(&LETTERS[(usage - 0x04) as usize..][..1]),
        0x1e..=0x27 => Some(&DIGITS[(usage - 0x1e) as usize..][..1]),
        0x3a..=0x45 => Some(F_KEYS[(usage - 0x3a) as usize]),
        0x68..=0x73 => Some(F_KEYS[(usage - 0x68 + 12) as usize]),
        _ => NAMED.iter().find(|(_, u)| *u == usage).map(|(n, _)| *n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hid_names() {
        assert_eq!(hid_usage("B"), Some(0x05));
        assert_eq!(hid_usage("b"), Some(0x05));
        assert_eq!(hid_usage("1"), Some(0x1e));
        assert_eq!(hid_usage("0"), Some(0x27));
        assert_eq!(hid_usage("F12"), Some(0x45));
        assert_eq!(hid_usage("F13"), Some(0x68));
        assert_eq!(hid_usage("F24"), Some(0x73));
        assert_eq!(hid_usage("Ctrl"), Some(0xe0));
        assert_eq!(hid_usage("Shift"), Some(0xe1));
        assert_eq!(hid_usage("Alt"), Some(0xe2));
        assert_eq!(hid_usage("Meta"), Some(0xe3));
        assert_eq!(hid_usage("Space"), Some(0x2c));
        assert_eq!(hid_usage("Left"), Some(0x50));
        assert_eq!(hid_usage("MediaPlayPause"), None);
    }

    #[test]
    fn nordic_letters_are_their_keys_positions() {
        assert_eq!(hid_usage("Å"), Some(0x2f));
        assert_eq!(hid_usage("Ä"), Some(0x34));
        assert_eq!(hid_usage("Ö"), Some(0x33));
        assert_eq!(key_name(0x2f), Some("["));
    }

    #[test]
    fn names_round_trip() {
        for name in ["A", "Z", "5", "F1", "F13", "Enter", "Escape", "Tab", "Up", "PageDown", "-", "/", "Ctrl", "Alt"] {
            assert_eq!(key_name(hid_usage(name).unwrap()), Some(name), "{name}");
        }
    }
}
