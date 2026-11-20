//! Things a deck key or a mouse button can do.

use std::{process::Command, thread, time::Duration};

use enigo::{Button, Direction, Enigo, Key, Keyboard, Mouse, Settings as EnigoSettings};
use serde::{Deserialize, Serialize};

use crate::profiles::ObsSettings;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    Mute,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum ObsOp {
    SetScene { scene: String },
    ToggleRecord,
    ToggleStream,
    ToggleMute { input: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    None,
    Launch { path: String, args: Vec<String> },
    OpenUrl { url: String },
    Hotkey { keys: Vec<String> },
    Text { text: String },
    Media { key: MediaKey },
    Command { command: String },
    Obs { action: ObsOp },
    SwitchProfile { id: String },
    Sequence { steps: Vec<Action>, delay_ms: u64 },
}

#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    #[error("couldn't start {0}: {1}")]
    Launch(String, std::io::Error),
    #[error("keyboard input failed: {0}")]
    Input(String),
    #[error("unknown key \"{0}\"")]
    UnknownKey(String),
    #[error("OBS: {0}")]
    Obs(String),
}

/// Side effects the action runner can't do itself and hands back to the app.
pub enum Followup {
    None,
    SwitchProfile(String),
}

pub async fn run(action: &Action, obs: &ObsSettings) -> Result<Followup, ActionError> {
    match action {
        Action::None => {}
        Action::Launch { path, args } => {
            Command::new(path)
                .args(args)
                .spawn()
                .map_err(|e| ActionError::Launch(path.clone(), e))?;
        }
        Action::OpenUrl { url } => {
            open::that_detached(url).map_err(|e| ActionError::Launch(url.clone(), e))?;
        }
        Action::Hotkey { keys } => press_combo(keys)?,
        Action::Text { text } => {
            let mut enigo = enigo()?;
            enigo.text(text).map_err(|e| ActionError::Input(e.to_string()))?;
        }
        Action::Media { key } => {
            let k = match key {
                MediaKey::PlayPause => Key::MediaPlayPause,
                MediaKey::Next => Key::MediaNextTrack,
                MediaKey::Previous => Key::MediaPrevTrack,
                MediaKey::VolumeUp => Key::VolumeUp,
                MediaKey::VolumeDown => Key::VolumeDown,
                MediaKey::Mute => Key::VolumeMute,
            };
            enigo()?.key(k, Direction::Click).map_err(|e| ActionError::Input(e.to_string()))?;
        }
        Action::Command { command } => {
            shell(command).spawn().map_err(|e| ActionError::Launch(command.clone(), e))?;
        }
        Action::Obs { action } => run_obs(action, obs).await?,
        Action::SwitchProfile { id } => return Ok(Followup::SwitchProfile(id.clone())),
        Action::Sequence { steps, delay_ms } => {
            let mut followup = Followup::None;
            for (i, step) in steps.iter().enumerate() {
                if i > 0 {
                    tokio::time::sleep(Duration::from_millis(*delay_ms)).await;
                }
                if let Followup::SwitchProfile(id) = Box::pin(run(step, obs)).await? {
                    followup = Followup::SwitchProfile(id);
                }
            }
            return Ok(followup);
        }
    }
    Ok(Followup::None)
}

fn enigo() -> Result<Enigo, ActionError> {
    Enigo::new(&EnigoSettings::default()).map_err(|e| ActionError::Input(e.to_string()))
}

#[cfg(windows)]
fn shell(command: &str) -> Command {
    let mut c = Command::new("cmd");
    c.args(["/C", command]);
    c
}

#[cfg(not(windows))]
fn shell(command: &str) -> Command {
    let mut c = Command::new("sh");
    c.args(["-c", command]);
    c
}

/// Parses names like "Ctrl", "Shift", "F5", "A", "Escape".
pub fn parse_key(name: &str) -> Result<Key, ActionError> {
    let k = match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Key::Control,
        "shift" => Key::Shift,
        "alt" => Key::Alt,
        "meta" | "win" | "super" | "cmd" => Key::Meta,
        "enter" | "return" => Key::Return,
        "tab" => Key::Tab,
        "space" => Key::Space,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "up" => Key::UpArrow,
        "down" => Key::DownArrow,
        "left" => Key::LeftArrow,
        "right" => Key::RightArrow,
        "f1" => Key::F1, "f2" => Key::F2, "f3" => Key::F3, "f4" => Key::F4,
        "f5" => Key::F5, "f6" => Key::F6, "f7" => Key::F7, "f8" => Key::F8,
        "f9" => Key::F9, "f10" => Key::F10, "f11" => Key::F11, "f12" => Key::F12,
        "f13" => Key::F13, "f14" => Key::F14, "f15" => Key::F15, "f16" => Key::F16,
        "f17" => Key::F17, "f18" => Key::F18, "f19" => Key::F19, "f20" => Key::F20,
        _ => {
            let mut chars = name.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Unicode(c.to_ascii_lowercase()),
                _ => return Err(ActionError::UnknownKey(name.into())),
            }
        }
    };
    Ok(k)
}

fn press_combo(keys: &[String]) -> Result<(), ActionError> {
    let parsed = keys.iter().map(|k| parse_key(k)).collect::<Result<Vec<_>, _>>()?;
    let mut enigo = enigo()?;
    let err = |e: enigo::InputError| ActionError::Input(e.to_string());
    let Some((last, mods)) = parsed.split_last() else { return Ok(()) };
    for m in mods {
        enigo.key(*m, Direction::Press).map_err(err)?;
    }
    enigo.key(*last, Direction::Click).map_err(err)?;
    thread::sleep(Duration::from_millis(10));
    for m in mods.iter().rev() {
        enigo.key(*m, Direction::Release).map_err(err)?;
    }
    Ok(())
}

async fn run_obs(op: &ObsOp, cfg: &ObsSettings) -> Result<(), ActionError> {
    let e = |e: obws::error::Error| ActionError::Obs(e.to_string());
    let password = (!cfg.password.is_empty()).then_some(cfg.password.as_str());
    let client = obws::Client::connect(cfg.host.as_str(), cfg.port, password)
        .await
        .map_err(e)?;
    match op {
        ObsOp::SetScene { scene } => {
            client.scenes().set_current_program_scene(scene.as_str()).await.map_err(e)?
        }
        ObsOp::ToggleRecord => {
            client.recording().toggle().await.map_err(e)?;
        }
        ObsOp::ToggleStream => {
            client.streaming().toggle().await.map_err(e)?;
        }
        ObsOp::ToggleMute { input } => {
            client.inputs().toggle_mute(input.as_str().into()).await.map_err(e)?;
        }
    }
    Ok(())
}

/// Clicks a mouse button by name: left, right, middle, back, forward.
pub fn click_mouse(name: &str) -> Result<(), ActionError> {
    let button = match name {
        "left" => Button::Left,
        "right" => Button::Right,
        "middle" => Button::Middle,
        "back" => Button::Back,
        "forward" => Button::Forward,
        other => return Err(ActionError::UnknownKey(other.into())),
    };
    enigo()?.button(button, Direction::Click).map_err(|e| ActionError::Input(e.to_string()))
}
