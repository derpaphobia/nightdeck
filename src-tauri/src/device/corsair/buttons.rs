//! Button bindings on the mouse: which action file each button runs.
//! Write order follows Web Hub (captures 11, 12, 16): action file, profile
//! list, flags file, buttons file, header. Deleting an unused action file
//! comes last, so a remap cut short never leaves a dangling reference.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{SystemTime, UNIX_EPOCH},
};

use super::codec::{
    action_file, entry_flag, free_resource_id, parse_action, parse_buttons,
    patch_buttons, patch_flags, touch_header, OnboardAction,
};
use super::files::{delete_file, read_file, used_ids, write_file, ProfileTree, F_PROFILE_LIST};
use super::hid_keys::{hid_usage, key_name};
use super::transport::{Link, Proto, Transport};
use crate::profiles::{Binding, Profile};
use crate::remote_keys::remote_key;

/// Nightdeck's button names (src/lib/mouse.ts), the mouse's button ids and
/// the names the UI shows. 5, 7, 8, 9, 10 are from the captures; 1–4 and 6
/// were confirmed on the mouse by binding each to a letter.
pub const BUTTON_IDS: [(&str, u8, &str); 11] = [
    ("left", 0, "Left click"),
    ("right", 1, "Right click"),
    ("middle", 2, "Wheel click"),
    ("tiltLeft", 3, "Wheel tilt left"),
    ("tiltRight", 4, "Wheel tilt right"),
    ("forward", 5, "Side, front"),
    ("back", 6, "Side, back"),
    ("profile", 7, "Profile button"),
    ("dpiUp", 8, "DPI up"),
    ("dpiDown", 9, "DPI down"),
    ("streamDeck", 10, "Stream Deck button"),
];

#[cfg(test)]
pub fn button_id(name: &str) -> Option<u8> {
    BUTTON_IDS.iter().find(|(n, _, _)| *n == name).map(|(_, id, _)| *id)
}

/// Mouse(1) … Mouse(5).
const MOUSE_NAMES: [&str; 5] = ["left", "right", "middle", "back", "forward"];

/// What the Stream Deck button types: F24, which nothing listens for.
const STREAM_DECK_KEY: u8 = 0x73;
/// What a disabled button types: F22, which nothing listens for.
const DISABLED_KEY: u8 = 0x71;

enum Wanted {
    /// Not Nightdeck's to write (left click).
    Skip,
    /// The button's own function: no entry in the buttons file.
    Native,
    Action(OnboardAction),
}

/// What a binding means on the mouse. `Err` is a message for the user.
fn wanted(button: &str, label: &str, b: &Binding) -> Result<Wanted, String> {
    if button == "left" {
        return Ok(Wanted::Skip);
    }
    if button == "streamDeck" && !stream_deck_on_mouse(b) {
        // Nightdeck runs this binding from the button's own event. Out of
        // the box the button also types Ctrl+Alt+F12, which toggles things
        // in games, so it types a key nothing uses instead.
        return Ok(Wanted::Action(OnboardAction::Keys { modifiers: vec![], key: STREAM_DECK_KEY }));
    }
    let factory = || match button {
        "profile" => Wanted::Action(OnboardAction::Factory { sub: 1, value: 8 }),
        "dpiUp" => Wanted::Action(OnboardAction::Factory { sub: 1, value: 1 }),
        "dpiDown" => Wanted::Action(OnboardAction::Factory { sub: 1, value: 2 }),
        _ => Wanted::Native,
    };
    let remote = || {
        remote_key(button)
            .map(|key| Wanted::Action(OnboardAction::Keys { modifiers: vec![], key }))
            .ok_or_else(|| format!("{label} can't run Nightdeck actions."))
    };
    Ok(match b {
        Binding::Default => factory(),
        // Web Hub has no "off" action, so the button types a key nobody uses.
        Binding::Disabled => Wanted::Action(OnboardAction::Keys { modifiers: vec![], key: DISABLED_KEY }),
        Binding::Mouse { button: m } => {
            let n = MOUSE_NAMES
                .iter()
                .position(|x| x == m)
                .ok_or_else(|| format!("{label}: \"{m}\" isn't a mouse button."))?;
            Wanted::Action(OnboardAction::Mouse(n as u8 + 1))
        }
        Binding::Hotkey { keys } => {
            let usages = keys
                .iter()
                .map(|k| hid_usage(k).ok_or_else(|| format!("{label}: the mouse can't type \"{k}\".")))
                .collect::<Result<Vec<u8>, String>>()?;
            match usages.split_last() {
                // No keys picked yet: leave the mouse as it is.
                None => Wanted::Skip,
                Some((key, mods)) => Wanted::Action(OnboardAction::Keys { modifiers: mods.to_vec(), key: *key }),
            }
        }
        // 01 is up, 02 down: checked on the mouse 2026-11-30 (#5).
        Binding::DpiUp => Wanted::Action(OnboardAction::Dpi(1)),
        Binding::DpiDown => Wanted::Action(OnboardAction::Dpi(2)),
        Binding::DpiCycle => Wanted::Action(OnboardAction::Dpi(6)),
        Binding::DpiShift { .. } => Wanted::Action(OnboardAction::Dpi(3)),
        Binding::OpenDeck | Binding::NextProfile | Binding::Action { .. } => remote()?,
    })
}

/// Whether the Stream Deck button's binding is written to the mouse, which
/// then holds keys and the sniper DPI for as long as the button is held.
/// Nightdeck runs the rest from the button's event when it's let go:
/// Nightdeck's own actions, and keys the mouse can't type. Key combinations
/// with Ctrl, Shift or Alt stay with Nightdeck too, because the mouse holds
/// only one per profile (see `refused_combos`) and the other buttons get it.
pub fn stream_deck_on_mouse(b: &Binding) -> bool {
    match b {
        Binding::Default | Binding::OpenDeck | Binding::NextProfile | Binding::Action { .. } => false,
        Binding::Hotkey { keys } => {
            keys.len() == 1 && keys.iter().all(|k| hid_usage(k).is_some_and(|u| !(0xe0..=0xe7).contains(&u)))
        }
        Binding::Disabled
        | Binding::Mouse { .. }
        | Binding::DpiUp
        | Binding::DpiDown
        | Binding::DpiCycle
        | Binding::DpiShift { .. } => true,
    }
}

fn is_combo(a: &OnboardAction) -> bool {
    matches!(a, OnboardAction::Keys { modifiers, .. } if !modifiers.is_empty())
}

/// The file ids the profile list holds for profile number `slot`.
fn listed_files(list: &[u8], slot: u32) -> Vec<u16> {
    let (mut i, mut n) = (0, 0);
    while i + 4 <= list.len() && !(list[i] == 0 && list[i + 1] == 0) {
        let count = u16::from_le_bytes([list[i + 2], list[i + 3]]) as usize;
        if n == slot {
            return list
                .get(i + 4..i + 4 + 2 * count)
                .unwrap_or_default()
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
        }
        i += 4 + 2 * count;
        n += 1;
    }
    Vec::new()
}

/// The profile list with the active profile's file list set to `combo` (the
/// action file of its one key combination, if any). See the 6eee note in the
/// design doc.
fn with_combo(list: &[u8], slot: u32, combo: Option<u16>) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut i, mut n) = (0, 0);
    while i + 4 <= list.len() {
        if list[i] == 0 && list[i + 1] == 0 {
            break;
        }
        let count = u16::from_le_bytes([list[i + 2], list[i + 3]]) as usize;
        out.extend_from_slice(&list[i..i + 2]);
        if n == slot {
            let ids: Vec<u8> = combo.iter().flat_map(|c| c.to_le_bytes()).collect();
            out.extend_from_slice(&((ids.len() / 2) as u16).to_le_bytes());
            out.extend_from_slice(&ids);
        } else {
            out.extend_from_slice(&list[i + 2..(i + 4 + 2 * count).min(list.len())]);
        }
        i += 4 + 2 * count;
        n += 1;
    }
    out
}

/// Writes the bindings that differ from what's on the mouse. Returns
/// messages for bindings that couldn't be sent; everything else was.
pub fn apply<T: Transport>(
    link: &mut Link<T>,
    tree: &ProfileTree,
    bindings: &BTreeMap<String, Binding>,
) -> Result<Vec<String>, Proto> {
    let buttons_file = read_file(link, tree.header.buttons)?;
    let flags_file = read_file(link, tree.header.flags)?;
    let list_file = read_file(link, F_PROFILE_LIST)?;
    let entries = parse_buttons(&buttons_file);
    let (mut buttons, mut flags) = (buttons_file.clone(), flags_file.clone());
    let mut used: Option<BTreeSet<u16>> = None;
    let mut combo: Option<u16> = None;
    let mut refused_combos: Vec<&str> = Vec::new();
    let mut problems = Vec::new();
    let mut deletes = Vec::new();
    let mut wrote = false;

    // A key combination that's already on the mouse (and listed) keeps its
    // place, so moving one never leaves two combinations with one listed.
    let listed = listed_files(&list_file, tree.slot);
    let keep: Option<u8> = BUTTON_IDS.iter().find_map(|(name, id, label)| {
        let e = entries.iter().find(|e| e.button == *id && listed.contains(&e.action))?;
        let b = bindings.get(*name).unwrap_or(&Binding::Default);
        match wanted(name, label, b) {
            Ok(Wanted::Action(a)) if is_combo(&a) => Some(e.button),
            _ => None,
        }
    });

    for (name, id, label) in BUTTON_IDS {
        let binding = bindings.get(name).unwrap_or(&Binding::Default);
        let entry = entries.iter().find(|e| e.button == id).copied();
        let action = match wanted(name, label, binding) {
            Err(msg) => {
                problems.push(msg);
                continue;
            }
            Ok(Wanted::Skip) => continue,
            Ok(Wanted::Native) => {
                if let Some(e) = entry {
                    buttons = patch_buttons(buttons, id, None);
                    flags = patch_flags(flags, id, true);
                    deletes.push(e.action);
                }
                continue;
            }
            Ok(Wanted::Action(a)) => a,
        };
        if is_combo(&action) && (combo.is_some() || keep.is_some_and(|k| k != id)) {
            refused_combos.push(label);
            continue;
        }
        let file_id = match entry {
            Some(e) => e.action,
            None => {
                if used.is_none() {
                    used = Some(used_ids(link, &list_file)?);
                }
                let set = used.as_mut().expect("filled above");
                let fresh = free_resource_id(set);
                set.insert(fresh);
                fresh
            }
        };
        if is_combo(&action) {
            combo = Some(file_id);
        }
        let current = match entry {
            Some(_) => read_file(link, file_id).ok().and_then(|f| parse_action(&f)),
            None => None,
        };
        if current.as_ref() != Some(&action) {
            write_file(link, file_id, &action_file(&action))?;
            wrote = true;
        }
        buttons = patch_buttons(buttons, id, Some((file_id, entry_flag(&action))));
        if entry.is_none() {
            flags = patch_flags(flags, id, false);
        }
    }

    let list = with_combo(&list_file, tree.slot, combo);
    for (file_id, new, old) in [
        (F_PROFILE_LIST, &list, &list_file),
        (tree.header.flags, &flags, &flags_file),
        (tree.header.buttons, &buttons, &buttons_file),
    ] {
        if new != old {
            write_file(link, file_id, new)?;
            wrote = true;
        }
    }
    if wrote {
        let mut header = read_file(link, tree.header_id)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        touch_header(&mut header, now);
        write_file(link, tree.header_id, &header)?;
    }
    for d in deletes {
        delete_file(link, d)?;
    }

    if !refused_combos.is_empty() {
        let verb = if refused_combos.len() == 1 { "wasn't" } else { "weren't" };
        problems.push(format!(
            "Only one button can use a key combination with Ctrl, Shift or Alt for now. {} {verb} sent.",
            refused_combos.join(", ")
        ));
    }
    Ok(problems)
}

/// Copies the bindings on the mouse into `p`. Buttons that type F13–F24 keep
/// their Nightdeck binding; anything unreadable is left alone.
pub fn import<T: Transport>(link: &mut Link<T>, tree: &ProfileTree, p: &mut Profile) -> Result<(), Proto> {
    let entries = parse_buttons(&read_file(link, tree.header.buttons)?);
    for (name, id, _) in BUTTON_IDS {
        if name == "left" || name == "streamDeck" {
            continue;
        }
        let Some(e) = entries.iter().find(|e| e.button == id) else {
            p.buttons.remove(name);
            continue;
        };
        let Some(action) = read_file(link, e.action).ok().and_then(|f| parse_action(&f)) else { continue };
        let binding = match action {
            // The profile button's factory action switches the mouse's own
            // onboard profile; in Nightdeck it switches Nightdeck profiles.
            OnboardAction::Factory { .. } if name == "profile" => Binding::NextProfile,
            OnboardAction::Factory { .. } => {
                p.buttons.remove(name);
                continue;
            }
            OnboardAction::Mouse(n) => match MOUSE_NAMES.get((n as usize).wrapping_sub(1)) {
                Some(m) => Binding::Mouse { button: m.to_string() },
                None => continue,
            },
            OnboardAction::Keys { ref modifiers, key } if modifiers.is_empty() && (0x68..=0x73).contains(&key) => {
                continue
            }
            OnboardAction::Keys { modifiers, key } => {
                let names: Option<Vec<String>> =
                    modifiers.iter().chain([&key]).map(|u| key_name(*u).map(str::to_string)).collect();
                match names {
                    Some(keys) => Binding::Hotkey { keys },
                    None => continue,
                }
            }
            OnboardAction::Dpi(1) => Binding::DpiUp,
            OnboardAction::Dpi(2) => Binding::DpiDown,
            OnboardAction::Dpi(6) => Binding::DpiCycle,
            OnboardAction::Dpi(3) => Binding::DpiShift { dpi: p.performance.sniper_dpi },
            OnboardAction::Dpi(_) => continue,
        };
        p.buttons.insert(name.to_string(), binding);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::{fake, Nightsword};
    use super::*;
    use crate::device::{Backend, DeviceError};
    use crate::profiles::{Binding, Profile};

    /// Capture 16's mouse after Nightdeck's first apply: the Stream Deck
    /// button types F24 instead of the factory Ctrl+Alt+F12.
    fn fresh() -> fake::Shared {
        let state = fake::capture_16();
        {
            let mut s = state.lock().unwrap();
            s.files.insert(0x6d6d, fake::hex("6e 07 01 00 00 00 00 00 01 73"));
            s.files.insert(0x6d70, fake::hex(&buttons_16_f24()));
        }
        state
    }

    fn buttons_16_f24() -> String {
        fake::BUTTONS_16.replace("6d 6d 61 00", "6d 6d 41 00")
    }

    fn mouse(state: &fake::Shared) -> Nightsword {
        Nightsword::with_transport(Box::new(fake::transport(state)))
    }

    fn binds(list: &[(&str, Binding)]) -> BTreeMap<String, Binding> {
        list.iter().map(|(k, b)| (k.to_string(), b.clone())).collect()
    }

    fn hotkey(keys: &[&str]) -> Binding {
        Binding::Hotkey { keys: keys.iter().map(|k| k.to_string()).collect() }
    }

    fn written(state: &fake::Shared) -> Vec<u16> {
        state.lock().unwrap().writes.iter().map(|(id, _)| *id).collect()
    }

    #[test]
    fn bind_profile_button_to_b_writes_like_web_hub() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("profile", hotkey(&["B"]))])).unwrap();
        let s = state.lock().unwrap();
        let ids: Vec<u16> = s.writes.iter().map(|(id, _)| *id).collect();
        // Action file, buttons file (frame 32577), header. 6eee and flags are unchanged.
        assert_eq!(ids, vec![0x6d6a, 0x6d70, 0x6d69]);
        assert_eq!(s.writes[0].1, fake::hex("6e 07 01 00 00 00 00 00 01 05"));
        assert_eq!(
            s.writes[1].1,
            fake::hex("3d ac 00 00 07 01 00 00 6a 6d 41 00 08 01 00 00 6b 6d 01 00 09 01 00 00 6c 6d 01 00 0a 01 00 00 6d 6d 41 00")
        );
        // Handed back to the mouse at the end.
        assert_eq!(s.sets.last(), Some(&(1, 0x03, 1)));
    }

    #[test]
    fn unchanged_bindings_write_nothing() {
        let state = fresh();
        let b = binds(&[("profile", hotkey(&["B"])), ("back", Binding::Mouse { button: "middle".into() })]);
        mouse(&state).apply_buttons(&b).unwrap();
        let before = written(&state).len();
        mouse(&state).apply_buttons(&b).unwrap();
        assert_eq!(written(&state).len(), before);
    }

    #[test]
    fn factory_state_writes_nothing() {
        let state = fresh();
        mouse(&state).apply_buttons(&BTreeMap::new()).unwrap();
        assert!(written(&state).is_empty());
    }

    #[test]
    fn restore_profile_button_default() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("profile", hotkey(&["B"]))])).unwrap();
        mouse(&state).apply_buttons(&BTreeMap::new()).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6a], fake::hex("6e 07 04 01 00 00 00 00 08"));
        assert_eq!(s.files[&0x6d70], fake::hex(&buttons_16_f24()));
    }

    #[test]
    fn native_button_gets_new_action_file_and_flag() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("forward", hotkey(&["A"]))])).unwrap();
        let s = state.lock().unwrap();
        // Lowest id nobody uses: both profiles' trees end at 0x6d72, 0x6d75 is profile 1's lighting.
        assert_eq!(s.files[&0x6d73], fake::hex("6e 07 01 00 00 00 00 00 01 04"));
        assert_eq!(s.files[&0x6d71], fake::hex("af 0b 01 01 01 01 01 00 01 00 00 00 00"));
        assert!(s.files[&0x6d70].ends_with(&fake::hex("05 01 00 00 73 6d 41 00")));
    }

    #[test]
    fn native_button_back_to_default_deletes_its_action() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("forward", hotkey(&["A"]))])).unwrap();
        mouse(&state).apply_buttons(&BTreeMap::new()).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d70], fake::hex(&buttons_16_f24()));
        assert_eq!(s.files[&0x6d71], fake::hex(fake::FLAGS));
        assert_eq!(s.deletes, vec![0x6d73]);
        // The delete comes after the buttons file stopped pointing at it.
        assert_eq!(s.writes.last().map(|(id, _)| *id), Some(0x6d69));
    }

    #[test]
    fn dpi_up_is_01_and_down_is_02() {
        // Checked on the mouse (#5): 01 raises the stage, 02 lowers it.
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("forward", Binding::DpiUp), ("back", Binding::DpiDown)])).unwrap();
        let s = state.lock().unwrap();
        let up = s.writes.iter().find(|(_, f)| f.starts_with(&fake::hex("6e 07 04 00"))).map(|(_, f)| f.clone());
        assert_eq!(up, Some(fake::hex("6e 07 04 00 00 00 00 00 01")));
        assert!(s.writes.iter().any(|(_, f)| *f == fake::hex("6e 07 04 00 00 00 00 00 02")));
    }

    #[test]
    fn nightdeck_action_types_f19_on_profile_button() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("profile", Binding::NextProfile)])).unwrap();
        assert_eq!(state.lock().unwrap().files[&0x6d6a], fake::hex("6e 07 01 00 00 00 00 00 01 6e"));
    }

    #[test]
    fn stream_deck_button_types_plain_f24_instead_of_ctrl_alt_f12() {
        // Ctrl+Alt+F12 toggles things in games (League overlays). Nightdeck
        // opens the deck from the button's own event, so the key is unused.
        let state = fake::capture_16();
        mouse(&state).apply_buttons(&binds(&[("streamDeck", Binding::OpenDeck)])).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6d], fake::hex("6e 07 01 00 00 00 00 00 01 73"));
        assert!(s.files[&0x6d70].ends_with(&fake::hex("0a 01 00 00 6d 6d 41 00")));
    }

    #[test]
    fn stream_deck_button_key_goes_on_the_mouse_so_it_can_be_held() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("streamDeck", hotkey(&["Q"]))])).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6d], fake::hex("6e 07 01 00 00 00 00 00 01 14"));
    }

    #[test]
    fn stream_deck_button_can_be_a_sniper_button() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("streamDeck", Binding::DpiShift { dpi: 400 })])).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(parse_action(&s.files[&0x6d6d]), Some(OnboardAction::Dpi(3)));
    }

    #[test]
    fn stream_deck_button_back_to_the_deck_types_f24_again() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("streamDeck", hotkey(&["Q"]))])).unwrap();
        mouse(&state).apply_buttons(&binds(&[("streamDeck", Binding::OpenDeck)])).unwrap();
        assert_eq!(state.lock().unwrap().files[&0x6d6d], fake::hex("6e 07 01 00 00 00 00 00 01 73"));
    }

    #[test]
    fn stream_deck_button_combinations_stay_with_nightdeck() {
        // The one combination slot belongs to the other buttons.
        let state = fresh();
        let b = binds(&[("streamDeck", hotkey(&["Ctrl", "Q"])), ("profile", hotkey(&["Ctrl", "B"]))]);
        let problems = mouse(&state).apply_buttons(&b);
        assert!(problems.is_ok());
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6d], fake::hex("6e 07 01 00 00 00 00 00 01 73"));
        assert!(!stream_deck_on_mouse(&hotkey(&["Ctrl", "Q"])));
        assert!(!stream_deck_on_mouse(&hotkey(&["MediaPlayPause"])));
        assert!(stream_deck_on_mouse(&hotkey(&["Å"])));
        assert!(!stream_deck_on_mouse(&hotkey(&["Shift"])));
        assert!(stream_deck_on_mouse(&hotkey(&["F"])));
    }

    #[test]
    fn stream_deck_button_without_a_binding_also_drops_ctrl_alt() {
        let state = fake::capture_16();
        mouse(&state).apply_buttons(&BTreeMap::new()).unwrap();
        assert_eq!(state.lock().unwrap().files[&0x6d6d], fake::hex("6e 07 01 00 00 00 00 00 01 73"));
    }

    #[test]
    fn disabled_button_types_f22_which_nothing_uses() {
        // Web Hub has no "off" action, so an unused key stands in for it.
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("profile", Binding::Disabled)])).unwrap();
        assert_eq!(state.lock().unwrap().files[&0x6d6a], fake::hex("6e 07 01 00 00 00 00 00 01 71"));
    }

    #[test]
    fn modifier_combo_is_listed_in_profile_list() {
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("profile", hotkey(&["Ctrl", "B"]))])).unwrap();
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6a], fake::hex("6e 07 01 00 00 00 00 00 02 e0 05"));
        assert_eq!(s.files[&0x6eee], fake::hex("60 6d 00 00 69 6d 01 00 6a 6d"));
    }

    #[test]
    fn second_modifier_combo_is_refused() {
        let state = fresh();
        let b = binds(&[("profile", hotkey(&["Ctrl", "B"])), ("dpiUp", hotkey(&["Ctrl", "C"]))]);
        let r = mouse(&state).apply_buttons(&b);
        let Err(DeviceError::Protocol(msg)) = r else { panic!("{r:?}") };
        assert!(msg.contains("DPI up"), "{msg}");
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6a], fake::hex("6e 07 01 00 00 00 00 00 02 e0 05"));
        assert_eq!(s.files[&0x6d6b], fake::hex("6e 07 04 01 00 00 00 00 01"));
    }

    #[test]
    fn timeout_mid_remap_leaves_onboard_mode() {
        let state = fresh();
        state.lock().unwrap().fail_write = Some(0x6d70);
        let r = mouse(&state).apply_buttons(&binds(&[("profile", hotkey(&["B"]))]));
        assert!(r.is_err());
        let s = state.lock().unwrap();
        assert!(!s.writes.iter().any(|(id, _)| *id == 0x6d69), "header must not be written");
        assert_eq!(s.sets.last(), Some(&(1, 0x03, 1)));
    }

    #[test]
    fn import_reads_bindings() {
        let state = fresh();
        state.lock().unwrap().files.insert(0x6d6a, fake::hex("6e 07 02 00 00 00 00 00 02"));
        let mut p = Profile::new("a".into(), "A".into());
        assert!(mouse(&state).import(&mut p));
        assert!(matches!(p.buttons.get("profile"), Some(Binding::Mouse { button }) if button == "right"));
        assert!(matches!(p.buttons.get("dpiUp"), None | Some(Binding::Default)));
        // The Stream Deck button keeps its software binding.
        assert!(matches!(p.buttons.get("streamDeck"), Some(Binding::OpenDeck)));
    }

    #[test]
    fn import_keeps_nightdeck_actions() {
        let state = fresh();
        state.lock().unwrap().files.insert(0x6d6a, fake::hex("6e 07 01 00 00 00 00 00 01 6e"));
        let mut p = Profile::new("a".into(), "A".into());
        mouse(&state).import(&mut p);
        assert!(matches!(p.buttons.get("profile"), Some(Binding::NextProfile)));
    }

    #[test]
    fn import_keeps_next_profile_over_the_factory_profile_switch() {
        // The mouse's factory action switches its own onboard profile, which
        // Nightdeck replaces with switching Nightdeck profiles.
        let state = fresh();
        state.lock().unwrap().files.insert(0x6d6a, fake::hex("6e 07 04 01 00 00 00 00 08"));
        let mut p = Profile::new("a".into(), "A".into());
        mouse(&state).import(&mut p);
        assert!(matches!(p.buttons.get("profile"), Some(Binding::NextProfile)));
    }

    #[test]
    fn button_ids_cover_every_button() {
        assert_eq!(BUTTON_IDS.len(), 11);
        assert_eq!(button_id("profile"), Some(7));
        assert_eq!(button_id("streamDeck"), Some(10));
    }

    #[test]
    fn combo_already_on_mouse_keeps_its_place() {
        // DPI up already has Ctrl+C on the mouse. Giving the profile button
        // (lower id) Ctrl+B must not leave two combinations with one listed.
        let state = fresh();
        mouse(&state).apply_buttons(&binds(&[("dpiUp", hotkey(&["Ctrl", "C"]))])).unwrap();
        let b = binds(&[("dpiUp", hotkey(&["Ctrl", "C"])), ("profile", hotkey(&["Ctrl", "B"]))]);
        let r = mouse(&state).apply_buttons(&b);
        let Err(DeviceError::Protocol(msg)) = r else { panic!("{r:?}") };
        assert!(msg.contains("Profile button"), "{msg}");
        let s = state.lock().unwrap();
        assert_eq!(s.files[&0x6d6b], fake::hex("6e 07 01 00 00 00 00 00 02 e0 06"));
        assert_eq!(s.files[&0x6d6a], fake::hex("6e 07 04 01 00 00 00 00 08"));
        assert_eq!(s.files[&0x6eee], fake::hex("60 6d 00 00 69 6d 01 00 6b 6d"));
    }

    #[test]
    fn unreadable_other_profile_blocks_new_files() {
        // If the other profile's header can't be read, its files can't be
        // avoided, so no new action file may be created.
        let state = fresh();
        state.lock().unwrap().files.insert(0x6d60, fake::hex("00 00 00 00"));
        let r = mouse(&state).apply_buttons(&binds(&[("forward", hotkey(&["A"]))]));
        assert!(r.is_err());
        assert!(!state.lock().unwrap().files.contains_key(&0x6d73));
    }

    #[test]
    fn import_buttons_only_touches_bindings() {
        let state = fresh();
        state.lock().unwrap().files.insert(0x6d6a, fake::hex("6e 07 02 00 00 00 00 00 02"));
        let mut p = Profile::new("a".into(), "A".into());
        p.performance.sniper_dpi = 777;
        assert!(mouse(&state).import_buttons(&mut p));
        assert!(matches!(p.buttons.get("profile"), Some(Binding::Mouse { button }) if button == "right"));
        assert_eq!(p.performance.sniper_dpi, 777);
    }
}
