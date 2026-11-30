//! Nightdeck's own actions (next profile, open deck, deck actions) can't run
//! on the mouse. A button bound to one is written to type a key nobody else
//! uses, F13–F21, one per button, and Nightdeck listens for that key.

/// Buttons that can carry a Nightdeck action, in F13… order. Left click and
/// the Stream Deck button are handled elsewhere.
pub const REMOTE_BUTTONS: [&str; 9] =
    ["right", "middle", "tiltLeft", "tiltRight", "forward", "back", "profile", "dpiUp", "dpiDown"];

/// What the Stream Deck button types (see `buttons.rs`). Wirelessly Nightdeck
/// follows the button's own event; on the cable that event only comes in
/// host mode, which stops the DPI buttons working, so Nightdeck listens for
/// this key instead.
pub const STREAM_DECK_SHORTCUT: &str = "F24";

/// HID usage of the key a button types for a Nightdeck action (F13 = 0x68).
pub fn remote_key(button: &str) -> Option<u8> {
    REMOTE_BUTTONS.iter().position(|b| *b == button).map(|i| 0x68 + i as u8)
}


/// The key's name as a global shortcut, e.g. "F19".
pub fn shortcut_name(button: &str) -> Option<String> {
    let i = REMOTE_BUTTONS.iter().position(|b| *b == button)?;
    Some(format!("F{}", 13 + i))
}

#[cfg(test)]
pub fn button_for_shortcut(name: &str) -> Option<&'static str> {
    let n: usize = name.strip_prefix('F')?.parse().ok()?;
    REMOTE_BUTTONS.get(n.checked_sub(13)?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_button_is_f19() {
        assert_eq!(remote_key("profile"), Some(0x6e));
        assert_eq!(shortcut_name("profile").as_deref(), Some("F19"));
    }

    #[test]
    fn left_and_streamdeck_have_none() {
        assert_eq!(remote_key("left"), None);
        assert_eq!(remote_key("streamDeck"), None);
        assert_eq!(shortcut_name("streamDeck"), None);
    }

    #[test]
    fn shortcut_roundtrip() {
        for b in REMOTE_BUTTONS {
            let name = shortcut_name(b).unwrap();
            assert_eq!(button_for_shortcut(&name), Some(b));
        }
        assert_eq!(shortcut_name("right").as_deref(), Some("F13"));
        assert_eq!(shortcut_name("dpiDown").as_deref(), Some("F21"));
        assert_eq!(button_for_shortcut("F22"), None);
        assert_eq!(button_for_shortcut("Ctrl+Alt+D"), None);
    }
}
