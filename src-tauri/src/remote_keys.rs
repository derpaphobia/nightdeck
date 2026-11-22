//! Nightdeck's own actions (next profile, open deck, deck actions) can't run
//! on the mouse. A button bound to one is written to type a key nobody else
//! uses, F13–F21, one per button, and Nightdeck listens for that key.

/// Buttons that can carry a Nightdeck action, in F13… order. Left click and
/// the Stream Deck button are handled elsewhere.
pub const REMOTE_BUTTONS: [&str; 9] =
    ["right", "middle", "tiltLeft", "tiltRight", "forward", "back", "profile", "dpiUp", "dpiDown"];

/// HID usage of the key a button types for a Nightdeck action (F13 = 0x68).
pub fn remote_key(button: &str) -> Option<u8> {
    REMOTE_BUTTONS.iter().position(|b| *b == button).map(|i| 0x68 + i as u8)
}
