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
    /// Polling rate while a program linked to this profile runs. None = same as normal.
    #[serde(default)]
    pub polling_hz: Option<u32>,
    pub lift_off: LiftOff,
    pub angle_snap: bool,
    /// Minutes without use before the mouse sleeps; None = never (Web Hub's
    /// Sleep Time). The factory value is 15.
    #[serde(default = "factory_sleep")]
    pub sleep_after: Option<u32>,
}

fn factory_sleep() -> Option<u32> {
    Some(15)
}

fn factory_power_saving_sleep() -> u32 {
    1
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
            polling_hz: None,
            lift_off: LiftOff::Low,
            angle_snap: false,
            sleep_after: factory_sleep(),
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

/// Colour shift and colour pulse: the mouse's own colours, or two of yours.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    #[default]
    Random,
    Alternating,
}

/// Which way Horizon runs.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
    Left,
    #[default]
    Right,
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
    /// Web Hub's "Power saving mode": lights off, and the mouse sleeps after
    /// `power_saving_sleep` minutes instead of `sleep_after`. Named for what
    /// an earlier version thought it did; the JSON key stays.
    pub off_on_battery: bool,
    /// Minutes before the mouse sleeps while power saving is on (factory: 1).
    #[serde(default = "factory_power_saving_sleep")]
    pub power_saving_sleep: u32,
    /// Web Hub's "Motion sense power saving": lights off while the mouse moves.
    #[serde(default)]
    pub motion_sense: bool,
    /// Colour shift and colour pulse: random colours, or `color` and `color2`.
    #[serde(default)]
    pub color_mode: ColorMode,
    /// Horizon only.
    #[serde(default)]
    pub direction: Direction,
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
            power_saving_sleep: factory_power_saving_sleep(),
            motion_sense: false,
            color_mode: ColorMode::Random,
            direction: Direction::Right,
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
    DpiUp,
    DpiDown,
    DpiCycle,
    /// Switch to the next Nightdeck profile and send it to the mouse.
    NextProfile,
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
        buttons.insert("profile".into(), Binding::NextProfile);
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

/// The rates Web Hub offers; the receiver takes them as 1–7.
pub const POLLING_RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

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
    /// Set once the bindings on the mouse have been copied in (0.1.1 never did).
    #[serde(default)]
    pub buttons_imported: bool,
    /// The normal polling rate. None only in files from before 0.2 (see `Store::migrate`).
    #[serde(default)]
    pub polling_hz: Option<u32>,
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
            buttons_imported: false,
            polling_hz: Some(1000),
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
        store.migrate();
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
    /// Brings a file from 0.1.1 up to date. Safe to run twice.
    pub fn migrate(&mut self) {
        // Only files from 0.1.1 lack the normal rate; after this they have it,
        // so the rest runs once and never touches later edits.
        if self.settings.polling_hz.is_some() {
            return;
        }
        let normal = Some(self.active().performance.polling_hz.unwrap_or(1000));
        self.settings.polling_hz = normal;
        for p in self.profiles.iter_mut() {
            if p.performance.polling_hz == normal {
                p.performance.polling_hz = None;
            }
            for b in p.buttons.values_mut() {
                match b {
                    // The mouse has one sniper DPI per profile.
                    Binding::DpiShift { dpi } => p.performance.sniper_dpi = *dpi,
                    // Web Hub has no "off" action, so it can't be sent.
                    Binding::Disabled => *b = Binding::Default,
                    _ => {}
                }
            }
        }
    }

    pub fn profile_for_app(&self, exe: &str) -> Option<&Profile> {
        let exe = normalize_app(exe);
        self.profiles.iter().find(|p| p.apps.iter().any(|a| normalize_app(a) == exe))
    }

    /// The mouse's DPI buttons changed the stage: follow it in the active
    /// profile. Returns true if something changed (and needs saving).
    pub fn sync_dpi_stage(&mut self, stage: usize) -> bool {
        let id = self.active().id.clone();
        let Some(p) = self.profiles.iter_mut().find(|p| p.id == id) else { return false };
        if stage >= p.performance.dpi_stages.len() || p.performance.active_stage == stage {
            return false;
        }
        p.performance.active_stage = stage;
        true
    }

    /// The profile after the active one, wrapping around.
    pub fn next_profile_id(&self) -> String {
        let i = self.profiles.iter().position(|p| p.id == self.active_profile).unwrap_or(0);
        self.profiles[(i + 1) % self.profiles.len()].id.clone()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A nightdeck.json as 0.1.1 wrote it: numeric pollingHz per profile,
    /// none in settings, a dpiShift and a disabled binding.
    fn store_0_1_1() -> Store {
        let mut a = Profile::new("a".into(), "Everyday".into());
        let mut b = Profile::new("b".into(), "Warframe".into());
        a.buttons.clear();
        b.buttons.clear();
        let mut v = serde_json::to_value(Store {
            settings: Settings::default(),
            active_profile: "a".into(),
            profiles: vec![a, b],
        })
        .unwrap();
        v["settings"].as_object_mut().unwrap().remove("pollingHz");
        v["profiles"][0]["performance"]["pollingHz"] = 1000.into();
        v["profiles"][1]["performance"]["pollingHz"] = 500.into();
        v["profiles"][1]["buttons"]["back"] = serde_json::json!({ "type": "dpiShift", "dpi": 400 });
        v["profiles"][1]["buttons"]["forward"] = serde_json::json!({ "type": "disabled" });
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn migrates_0_1_1_store() {
        let mut s = store_0_1_1();
        s.migrate();
        assert_eq!(s.settings.polling_hz, Some(1000));
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(s.profiles[0].performance.polling_hz, None);
        assert_eq!(s.profiles[1].performance.polling_hz, Some(500));
        assert_eq!(s.profiles[1].performance.sniper_dpi, 400);
        assert!(matches!(s.profiles[1].buttons.get("forward"), Some(Binding::Default)));
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut once = store_0_1_1();
        once.migrate();
        let mut twice = once.clone();
        twice.migrate();
        assert_eq!(serde_json::to_value(&once).unwrap(), serde_json::to_value(&twice).unwrap());
    }

    #[test]
    fn new_profile_binds_profile_button_to_next_profile() {
        let p = Profile::new("x".into(), "X".into());
        assert!(matches!(p.buttons.get("profile"), Some(Binding::NextProfile)));
    }

    #[test]
    fn next_profile_wraps() {
        let mut s = store_0_1_1();
        assert_eq!(s.next_profile_id(), "b");
        s.active_profile = "b".into();
        assert_eq!(s.next_profile_id(), "a");
    }

    #[test]
    fn migrate_keeps_override_equal_to_normal_after_upgrade() {
        // Already migrated: normal 1000, Warframe has its own 1000. Keep it, so
        // raising the normal rate later still leaves Warframe at 1000.
        let mut s = store_0_1_1();
        s.migrate();
        s.profiles[1].performance.polling_hz = Some(1000);
        s.migrate();
        assert_eq!(s.profiles[1].performance.polling_hz, Some(1000));
    }

    #[test]
    fn migrate_keeps_sniper_dpi_edited_later() {
        let mut s = store_0_1_1();
        s.migrate();
        s.profiles[1].performance.sniper_dpi = 600;
        s.migrate();
        assert_eq!(s.profiles[1].performance.sniper_dpi, 600);
    }

    #[test]
    fn old_store_still_needs_button_import() {
        // 0.1.1 set mouseImported but never read bindings from the mouse.
        let mut v = serde_json::to_value(store_0_1_1()).unwrap();
        v["settings"]["mouseImported"] = true.into();
        v["settings"].as_object_mut().unwrap().remove("buttonsImported");
        let s: Store = serde_json::from_value(v).unwrap();
        assert!(s.settings.mouse_imported);
        assert!(!s.settings.buttons_imported);
    }

    #[test]
    fn dpi_stage_from_the_mouse_updates_active_profile() {
        let mut s = store_0_1_1();
        assert!(s.sync_dpi_stage(3));
        assert_eq!(s.active().performance.active_stage, 3);
        assert!(!s.sync_dpi_stage(3), "no change, nothing to save");
        // Out of range (fewer stages in this profile): ignored.
        assert!(!s.sync_dpi_stage(9));
    }
}
