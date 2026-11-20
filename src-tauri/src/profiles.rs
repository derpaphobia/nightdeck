//! Profiles and app settings, persisted as one JSON file in the OS config dir.

use std::{collections::BTreeMap, fs, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::actions::Action;

// ---------- Performance ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiStage {
    pub dpi: u32,
    pub color: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LiftOff {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance {
    pub dpi_stages: Vec<DpiStage>,
    pub active_stage: usize,
    pub sniper_dpi: u32,
    pub polling_hz: u32,
    pub lift_off: LiftOff,
    pub angle_snap: bool,
}

impl Default for Performance {
    fn default() -> Self {
        let stage = |dpi, color: &str| DpiStage { dpi, color: color.into(), enabled: true };
        Self {
            dpi_stages: vec![
                // The mouse's factory settings.
                stage(400, "#ff0000"),
                stage(800, "#ff7f00"),
                stage(1200, "#ffff00"),
                stage(1600, "#00ff00"),
                stage(3200, "#0000ff"),
            ],
            active_stage: 1,
            sniper_dpi: 200,
            polling_hz: 1000,
            lift_off: LiftOff::Low,
            angle_snap: false,
        }
    }
}

// ---------- Lighting ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    Static,
    Rainbow,
    ColorShift,
    #[serde(alias = "breathing")]
    ColorPulse,
    Watercolor,
    Horizon,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lighting {
    pub effect: Effect,
    pub color: String,
    pub color2: String,
    /// 0–100
    pub brightness: u8,
    /// 0–100
    pub speed: u8,
    /// Turn lighting off when running on battery.
    pub off_on_battery: bool,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            effect: Effect::Static,
            color: "#3fa7ff".into(),
            color2: "#ff5b4f".into(),
            brightness: 70,
            speed: 50,
            off_on_battery: false,
        }
    }
}

// ---------- Buttons ----------

/// What a physical button does. `Default` leaves the factory behaviour alone.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Binding {
    Default,
    Disabled,
    Mouse { button: String },
    Hotkey { keys: Vec<String> },
    DpiCycle,
    DpiShift { dpi: u32 },
    OpenDeck,
    Action { action: Action },
}

// ---------- Deck ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckKey {
    pub label: String,
    /// One or two characters or an emoji shown large on the key.
    pub glyph: String,
    pub color: String,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckPage {
    pub name: String,
    pub keys: Vec<Option<DeckKey>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub cols: u8,
    pub rows: u8,
    pub pages: Vec<DeckPage>,
}

impl Default for Deck {
    fn default() -> Self {
        let cols = 5u8;
        let rows = 3u8;
        let mut keys: Vec<Option<DeckKey>> = vec![None; (cols * rows) as usize];
        let key = |label: &str, glyph: &str, color: &str, action| {
            Some(DeckKey { label: label.into(), glyph: glyph.into(), color: color.into(), action })
        };
        use crate::actions::MediaKey::*;
        keys[0] = key("Play / pause", "⏯", "#3fa7ff", Action::Media { key: PlayPause });
        keys[1] = key("Previous", "⏮", "#3fa7ff", Action::Media { key: Previous });
        keys[2] = key("Next", "⏭", "#3fa7ff", Action::Media { key: Next });
        keys[3] = key("Mute", "🔇", "#ff5b4f", Action::Media { key: Mute });
        keys[5] = key("Screenshot", "✂", "#ffc23d", Action::Hotkey {
            keys: vec!["Meta".into(), "Shift".into(), "S".into()],
        });
        keys[6] = key("Task manager", "⚙", "#9b7bff", Action::Hotkey {
            keys: vec!["Ctrl".into(), "Shift".into(), "Escape".into()],
        });
        Self { cols, rows, pages: vec![DeckPage { name: "Main".into(), keys }] }
    }
}

// ---------- Profile ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub performance: Performance,
    pub lighting: Lighting,
    /// Keyed by button id, see `BUTTONS` in src/lib/mouse.ts.
    pub buttons: BTreeMap<String, Binding>,
    pub deck: Deck,
    /// Program file names (e.g. "Warframe.x64.exe") that switch to this profile.
    #[serde(default)]
    pub apps: Vec<String>,
}

impl Profile {
    pub fn new(id: String, name: String) -> Self {
        let mut buttons = BTreeMap::new();
        buttons.insert("streamDeck".into(), Binding::OpenDeck);
        Self {
            id,
            name,
            performance: Performance::default(),
            lighting: Lighting::default(),
            buttons,
            deck: Deck::default(),
            apps: Vec::new(),
        }
    }
}

// ---------- Settings ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSettings {
    pub host: String,
    pub port: u16,
    pub password: String,
}

impl Default for ObsSettings {
    fn default() -> Self {
        Self { host: "localhost".into(), port: 4455, password: String::new() }
    }
}

/// A raw HID report that opens the deck. Recorded in the Lab until the
/// real Stream Deck button protocol is decoded.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportTrigger {
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    /// Needed when several interfaces share a usage page, like 0xFF42 on the receiver.
    #[serde(default)]
    pub usage: Option<u16>,
    /// Hex bytes the report must start with, e.g. "03 01 7f".
    pub prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub deck_shortcut: String,
    pub close_to_tray: bool,
    pub obs: ObsSettings,
    pub deck_trigger: Option<ReportTrigger>,
    /// Use the simulated mouse even if a real one is plugged in.
    pub force_mock: bool,
    /// Switch profiles when a linked app comes to the front.
    pub auto_switch: bool,
    /// Profile to go back to when no linked app is in front. None = first profile.
    pub fallback_profile: Option<String>,
    /// Set once the mouse's own settings have been copied into the active profile.
    pub mouse_imported: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            deck_shortcut: "Ctrl+Alt+D".into(),
            close_to_tray: true,
            obs: ObsSettings::default(),
            deck_trigger: None,
            force_mock: false,
            auto_switch: true,
            fallback_profile: None,
            mouse_imported: false,
        }
    }
}

// ---------- Store ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    pub settings: Settings,
    pub active_profile: String,
    pub profiles: Vec<Profile>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            active_profile: "default".into(),
            profiles: vec![Profile::new("default".into(), "Everyday".into())],
        }
    }
}

impl Store {
    pub fn load(path: &PathBuf) -> Self {
        let mut store: Store = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if store.profiles.is_empty() {
            store = Store::default();
        }
        if !store.profiles.iter().any(|p| p.id == store.active_profile) {
            store.active_profile = store.profiles[0].id.clone();
        }
        store
    }

    pub fn save(&self, path: &PathBuf) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Write to a temp file first so a crash never leaves a half-written config.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(tmp, path)
    }

    /// The profile linked to a program, matched on file name without case.
    pub fn profile_for_app(&self, exe: &str) -> Option<&Profile> {
        let exe = normalize_app(exe);
        self.profiles.iter().find(|p| p.apps.iter().any(|a| normalize_app(a) == exe))
    }

    pub fn fallback_id(&self) -> String {
        self.settings
            .fallback_profile
            .clone()
            .filter(|id| self.profiles.iter().any(|p| &p.id == id))
            .unwrap_or_else(|| self.profiles[0].id.clone())
    }

    pub fn active(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile)
            .unwrap_or(&self.profiles[0])
    }
}

/// "C:\\Games\\Warframe.x64.exe" and "warframe.x64.exe" both become "warframe.x64.exe".
pub fn normalize_app(name: &str) -> String {
    name.trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_lowercase()
}
